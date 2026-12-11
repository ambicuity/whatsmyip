// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.24 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! whatsmyip API: the router and everything it serves.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod anon;
pub mod busy;
pub mod censorship;
pub mod client_ip;
pub mod config;
pub mod db;
pub mod dns;
pub mod dnsbl;
pub mod dnssec;
pub mod error;
pub mod format;
pub mod geo;
pub mod leak;
pub mod mtr;
pub mod oui;
pub mod portcheck;
pub mod random;
pub mod rate_limit;
pub mod rdap;
pub mod reach;
pub mod reports;
pub mod resolvers;
pub mod ripe;
mod routes;
pub mod speed;
pub mod status;
pub mod tls;
pub mod whois43;

use axum::Router;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_http::cors::CorsLayer;

pub use error::ApiError;

/// Longest wait for DNS or RDAP (ARCHITECTURE.md / plan).
pub const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(8);

/// Everything the handlers share. Cheap to clone.
#[derive(Clone)]
pub struct State {
    pub geo: Arc<geo::GeoDb>,
    pub dns: Arc<dyn dns::DnsLookup>,
    pub rdap: Arc<dyn rdap::Rdap>,
    /// WHOIS over port 43, for top-level domains with no RDAP service.
    pub whois43: Arc<dyn whois43::Whois43>,
    /// Announced prefixes from RIPEstat, for ASN Profile Lookup.
    pub ripe: Arc<ripe::Ripe>,
    /// IANA referrals per top-level domain, remembered for a day.
    pub whois_referrals: Arc<whois43::Referrals>,
    /// One port-43 lookup per visitor at a time.
    pub whois_visitors: Arc<busy::Visitors>,
    pub oui: Arc<oui::OuiTable>,
    /// Longest wait for a resolver or registry before answering 503.
    pub upstream_timeout: Duration,
    pub origin_secret: Option<String>,
    pub limiter: Arc<rate_limit::Limiter>,
    /// Bytes each client may move through the speed test per minute.
    pub speed: Arc<speed::SpeedBudget>,
    pub started: Instant,
    pub tracer: Arc<dyn mtr::Tracer>,
    /// Free trace slots; at most `mtr::MTR_SLOTS` run at once.
    pub mtr_slots: Arc<tokio::sync::Semaphore>,
    pub mtr_timeout: Duration,
    /// Visitors with a trace running (one each).
    pub mtr_visitors: Arc<busy::Visitors>,
    /// DNSSEC status for `/api/dns` (the AD bit from the chosen resolver).
    pub dnssec: Arc<dyn dnssec::Dnssec>,
    /// Timed resolver queries for `/api/resolvers` and `/api/censorship`.
    pub probe: Arc<dyn resolvers::ResolverProbe>,
    /// Overall limit for one resolver, censorship or blocklist check.
    pub probe_timeout: Duration,
    /// Free check slots, shared by the resolver, censorship and blocklist checks.
    pub probe_slots: Arc<tokio::sync::Semaphore>,
    /// Visitors with a resolver comparison running (one each).
    pub resolver_visitors: Arc<busy::Visitors>,
    /// HTTPS reach for `/api/censorship`.
    pub reach: Arc<dyn reach::Reach>,
    /// Visitors with a censorship check running (one each).
    pub censorship_visitors: Arc<busy::Visitors>,
    /// Resolver for blocklist zones (the system's own, see `dnsbl`).
    pub dnsbl: Arc<dyn dns::DnsLookup>,
    /// Longest wait for one blocklist's answer.
    pub dnsbl_query_timeout: Duration,
    /// Spamhaus DQS key; `None`: Spamhaus ZEN through its public zone.
    pub dnsbl_dqs_key: Option<dnsbl::DqsKey>,
    /// Visitors with a blocklist check running (one each).
    pub blocklist_visitors: Arc<busy::Visitors>,
    /// The DNS leak zone and its runs; `None` when the listener is not configured.
    pub leak: Option<Arc<leak::LeakZone>>,
    /// SQLite; `None` without `DATA_DIR` or when it cannot be opened.
    pub db: Option<Arc<db::Db>>,
    /// Requests per minute, for Service Status.
    pub requests: Arc<status::Requests>,
    /// Share-link creates per client per hour.
    pub report_quota: Arc<reports::Quota>,
    /// Handshakes for `/api/tls`.
    pub tls: Arc<dyn tls::TlsProbe>,
    /// Limit for one TLS check, DNS included.
    pub tls_timeout: Duration,
    /// Visitors with a TLS check running (one each).
    pub tls_visitors: Arc<busy::Visitors>,
    /// TCP connects for `/api/port`, only ever to the visitor's own address.
    pub ports: Arc<dyn portcheck::Connector>,
    /// Longest wait for one port.
    pub port_wait: Duration,
    /// Visitors with a Port Check running (one each).
    pub port_visitors: Arc<busy::Visitors>,
    /// Tor exit list and hosting ASNs for `privacy` in `/api/ip`.
    pub anon: Arc<anon::Anon>,
}

/// Checks (resolver, censorship, blocklist) that may run at once on the server.
pub const PROBE_SLOTS: usize = 6;
/// Longest a resolver or censorship check may take before answering 504.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

impl State {
    /// A state with no data files and no secret, for tests and local runs.
    pub fn for_tests() -> Self {
        Self {
            geo: Arc::new(geo::GeoDb::empty()),
            dns: Arc::new(dns::NoDns),
            rdap: Arc::new(rdap::NoRdap),
            whois43: Arc::new(whois43::NoWhois43),
            ripe: Arc::new(ripe::Ripe::new(Arc::new(ripe::NoRipe))),
            whois_referrals: Arc::new(whois43::Referrals::default()),
            whois_visitors: Arc::new(busy::Visitors::default()),
            oui: Arc::new(oui::OuiTable::empty()),
            upstream_timeout: UPSTREAM_TIMEOUT,
            origin_secret: None,
            limiter: Arc::new(rate_limit::Limiter::new(
                rate_limit::LIMIT,
                rate_limit::WINDOW,
            )),
            speed: Arc::new(speed::SpeedBudget::default()),
            started: Instant::now(),
            tracer: Arc::new(mtr::NoTracer),
            mtr_slots: Arc::new(tokio::sync::Semaphore::new(mtr::MTR_SLOTS)),
            mtr_timeout: mtr::MTR_TIMEOUT,
            mtr_visitors: Arc::new(busy::Visitors::default()),
            dnssec: Arc::new(dnssec::NoDnssec),
            probe: Arc::new(resolvers::NoProbe),
            probe_timeout: PROBE_TIMEOUT,
            probe_slots: Arc::new(tokio::sync::Semaphore::new(PROBE_SLOTS)),
            resolver_visitors: Arc::new(busy::Visitors::default()),
            reach: Arc::new(reach::NoReach),
            censorship_visitors: Arc::new(busy::Visitors::default()),
            dnsbl: Arc::new(dns::NoDns),
            dnsbl_query_timeout: dnsbl::QUERY_TIMEOUT,
            dnsbl_dqs_key: None,
            blocklist_visitors: Arc::new(busy::Visitors::default()),
            leak: None,
            db: None,
            requests: Arc::new(status::Requests::default()),
            report_quota: Arc::new(reports::Quota::default()),
            tls: Arc::new(tls::NoTls),
            tls_timeout: tls::TLS_TIMEOUT,
            tls_visitors: Arc::new(busy::Visitors::default()),
            ports: Arc::new(portcheck::NoConnector),
            port_wait: portcheck::PORT_WAIT,
            port_visitors: Arc::new(busy::Visitors::default()),
            anon: Arc::new(anon::Anon::builtin()),
        }
    }
}

/// Browsers must take every answer as the type it declares (text, CSV, a shared report).
async fn no_sniff(mut res: axum::response::Response) -> axum::response::Response {
    res.headers_mut().insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    res
}

/// The whole API: routes, CORS `*`, `nosniff`, and the uniform 404.
pub fn app(state: State) -> Router {
    routes::router()
        .fallback(|| async { ApiError::NotFound("No such endpoint".into()) })
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit::limit,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            status::count_requests,
        ))
        .layer(axum::middleware::from_fn(format::format_errors))
        .layer(CorsLayer::permissive())
        .layer(axum::middleware::map_response(no_sniff))
        .with_state(state)
}
