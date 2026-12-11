// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.2.15 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! whatsmyip API server. Logs start-up and data-file status only: never request data.

use api::config::Config;
use api::db::Db;
use api::dns::HickoryDns;
use api::geo::GeoDb;
use api::leak::LeakZone;
use api::mtr::MtrCommand;
use api::oui::OuiTable;
use api::rdap::ReqwestRdap;
use api::{State, UPSTREAM_TIMEOUT};
use std::error::Error;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// How often GeoLite2 files are checked for a newer copy.
const GEO_CHECK_EVERY: Duration = Duration::from_secs(10 * 60);

#[tokio::main]
async fn main() -> ExitCode {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("whatsmyip-api: {e}");
            return ExitCode::from(2);
        }
    };
    match run(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("whatsmyip-api: {e}");
            ExitCode::FAILURE
        }
    }
}

fn build_state(c: &Config) -> Result<State, Box<dyn Error>> {
    let geo = GeoDb::open_dirs(&c.geoip_dir, &c.dbip_dir);
    let (city, asn) = geo.builds();
    eprintln!(
        "geoip: city {city:?}, asn {asn:?} from {}; dbip {:?}, ipinfo {:?} from {}",
        c.geoip_dir.display(),
        geo.fallback_build(),
        geo.ipinfo_build(),
        c.dbip_dir.display()
    );
    let oui = OuiTable::load(&c.oui_path).unwrap_or_else(|e| {
        eprintln!("oui: {e}; MAC lookups will answer not_found");
        OuiTable::empty()
    });
    eprintln!("oui: {} vendor prefixes", oui.len());
    // Whether a key is set, never the key.
    let dqs = if c.spamhaus_dqs_key.is_some() {
        "through DQS"
    } else {
        "public zone"
    };
    eprintln!("spamhaus: {dqs}");
    if c.origin_secret.is_none() {
        eprintln!("origin secret: not set; X-Client-IP is ignored (loopback-only run)");
    }
    Ok(State {
        geo: Arc::new(geo),
        dns: Arc::new(HickoryDns::new()?),
        rdap: Arc::new(ReqwestRdap::new(UPSTREAM_TIMEOUT)?),
        whois43: Arc::new(api::whois43::TcpWhois43::new(UPSTREAM_TIMEOUT / 2)),
        ripe: Arc::new(api::ripe::Ripe::new(Arc::new(api::ripe::RipeStat::new()?))),
        oui: Arc::new(oui),
        origin_secret: c.origin_secret.clone(),
        tracer: Arc::new(MtrCommand::new(&c.mtr_bin)),
        dnssec: Arc::new(api::dnssec::AdQuery),
        probe: Arc::new(api::resolvers::HickoryProbe),
        reach: Arc::new(api::reach::ReqwestReach),
        dnsbl: Arc::new(api::dnsbl::SystemDns::new()?),
        dnsbl_dqs_key: c.spamhaus_dqs_key.clone(),
        tls: tls_probe(),
        ports: Arc::new(api::portcheck::TcpConnector),
        anon: Arc::new(api::anon::Anon::builtin()),
        ..State::for_tests()
    })
}

/// The TLS checker, or none (logged once) when the server has no CA bundle to trust.
fn tls_probe() -> Arc<dyn api::tls::TlsProbe> {
    match api::tls::RustlsProbe::new() {
        Ok(p) => Arc::new(p),
        Err(e) => {
            eprintln!("tls: {e}; the SSL / TLS checker answers not available");
            Arc::new(api::tls::NoTls)
        }
    }
}

/// Downloads the Tor exit list in the background, now and hourly; start-up never waits
/// for it and a failure only leaves `tor` false.
fn spawn_tor_refresh(anon: Arc<api::anon::Anon>) {
    eprintln!("hosting networks: {} ASNs", anon.hosting_len());
    match api::anon::ReqwestExitList::new() {
        Ok(list) => {
            tokio::spawn(api::anon::refresher(anon, Arc::new(list)));
        }
        Err(e) => eprintln!("tor exit list: no HTTP client ({e}); tor reads false"),
    }
}

fn spawn_geo_reload(geo: Arc<GeoDb>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(GEO_CHECK_EVERY);
        tick.tick().await; // the first tick fires at once; files were just opened
        loop {
            tick.tick().await;
            if geo.reload_if_changed() {
                let (city, asn) = geo.builds();
                let (dbip, ipinfo) = (geo.fallback_build(), geo.ipinfo_build());
                eprintln!(
                    "geoip: reloaded, city {city:?}, asn {asn:?}, dbip {dbip:?}, ipinfo {ipinfo:?}"
                );
            }
        }
    });
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! { () = ctrl_c => {}, () = term => {} }
    eprintln!("whatsmyip-api: shutting down");
}

/// Binds the DNS leak listener when configured. A listener that cannot bind leaves the
/// leak tests "not available" rather than issuing runs nothing would record.
/// The database, or `None` (logged once): the API runs on without history and links.
fn open_db(c: &Config) -> Option<Arc<Db>> {
    let dir = c.data_dir.as_ref()?;
    match Db::open(dir) {
        Ok(db) => {
            eprintln!("database: {}", dir.join(api::db::FILE).display());
            Some(Arc::new(db))
        }
        Err(e) => {
            eprintln!("database off ({e}); status history and share links read not available");
            None
        }
    }
}

async fn start_leak(c: &Config) -> Option<Arc<LeakZone>> {
    let l = c.leak.as_ref()?;
    let zone = Arc::new(LeakZone::new(&l.zone, &l.ns)?);
    let bound = tokio::try_join!(
        tokio::net::UdpSocket::bind(l.addr),
        tokio::net::TcpListener::bind(l.addr)
    );
    match bound {
        Ok((udp, tcp)) => {
            eprintln!(
                "dns leak: answering for {} on {} (udp, tcp)",
                l.zone, l.addr
            );
            tokio::spawn(api::leak::listener::serve(udp, tcp, zone.clone()));
            Some(zone)
        }
        Err(e) => {
            eprintln!(
                "dns leak: cannot listen on {}: {e}; the leak tests are off",
                l.addr
            );
            None
        }
    }
}

async fn run(c: Config) -> Result<(), Box<dyn Error>> {
    let state = State {
        leak: start_leak(&c).await,
        db: open_db(&c),
        ..build_state(&c)?
    };
    spawn_geo_reload(state.geo.clone());
    spawn_tor_refresh(state.anon.clone());
    if let Some(db) = state.db.clone() {
        tokio::spawn(api::status::sampler(db));
    }
    let listener = tokio::net::TcpListener::bind(c.bind).await?;
    eprintln!(
        "whatsmyip-api {} listening on {}",
        env!("CARGO_PKG_VERSION"),
        c.bind
    );
    let service = api::app(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}
