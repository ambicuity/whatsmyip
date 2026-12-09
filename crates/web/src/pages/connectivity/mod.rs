// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Connectivity". Opening it measures: a ping beacon to our API every 2.5 s, the
//! IPv4-only host, Cloudflare STUN (UDP and the other address family) and the page load's
//! handshake, DNS and protocol. Rows a browser cannot measure say so.

mod cards;

use crate::net::get_json;
use crate::pages::values::NA;
use crate::probe::stun::{self, Gathered};
use crate::probe::timing::{self, Timing};
use crate::probe::{rtt, sleep};
use crate::visitor::{Load, VisitorCtx, use_results, use_visitor};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::IpInfo;
use shared::connectivity::{addresses, ipv4_origin, reachability, stack_label};
use shared::netstats::{LatencyStats, summary};
use shared::results::ConnResult;
use shared::webrtc::{Kind, parse, public_ips};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const CONNECTIVITY: &str = "Connectivity Test";
/// Gap between beacon pings, as the design's refresh.
const BEACON_MS: i32 = 2500;
/// Beacon attempts kept for the stats and sparklines.
const BEACON_KEEP: usize = 20;
/// Longest STUN gathering.
const STUN_DEADLINE_MS: f64 = 4000.0;
const HEALTH: &str = "/api/health";

thread_local! {
    static BEACONS: Cell<usize> = const { Cell::new(0) };
}

/// Ping beacons still running (for tests: each must stop on unmount).
pub fn active_beacons() -> usize {
    BEACONS.with(Cell::get)
}

/// Everything the page measured; set by `start`, or directly by tests.
#[derive(Clone, Copy)]
pub struct ConnState {
    /// Beacon attempts, oldest first.
    pub rtts: RwSignal<Vec<Option<f64>>>,
    /// The address the IPv4-only host saw, when it answered.
    pub v4_seen: RwSignal<Option<String>>,
    /// Whether the IPv4-only host answered; `None` where there is none (local runs).
    pub v4_host: RwSignal<Option<bool>>,
    /// `None` while gathering.
    pub stun: RwSignal<Option<Gathered>>,
    pub timing: RwSignal<Timing>,
}

impl ConnState {
    pub fn new() -> Self {
        Self {
            rtts: RwSignal::new(Vec::new()),
            v4_seen: RwSignal::new(None),
            v4_host: RwSignal::new(None),
            stun: RwSignal::new(None),
            timing: RwSignal::new(Timing::default()),
        }
    }

    /// Starts every measurement; they stop when the calling component unmounts.
    fn start(self) {
        let alive = Arc::new(AtomicBool::new(true));
        let stop = alive.clone();
        on_cleanup(move || stop.store(false, Ordering::Relaxed));
        self.timing.set(timing::page_load());
        let host = web_sys::window().and_then(|w| w.location().hostname().ok());
        if let Some(origin) = host.as_deref().and_then(ipv4_origin) {
            spawn_local(async move {
                let got = get_json::<IpInfo>(&format!("{origin}/api/ip")).await;
                let _ = self.v4_host.try_set(Some(got.is_ok()));
                let _ = self.v4_seen.try_set(got.ok().map(|i| i.ip));
            });
        }
        let gate = alive.clone();
        spawn_local(async move {
            let got = stun::gather(STUN_DEADLINE_MS, &gate).await;
            let _ = self.stun.try_set(Some(got));
        });
        spawn_local(self.beacon(alive));
    }

    async fn beacon(self, alive: Arc<AtomicBool>) {
        BEACONS.with(|b| b.set(b.get() + 1));
        while alive.load(Ordering::Relaxed) {
            let rtt = rtt::ping(HEALTH).await;
            let kept = self.rtts.try_update(|list| {
                list.push(rtt);
                let extra = list.len().saturating_sub(BEACON_KEEP);
                list.drain(..extra);
            });
            if kept.is_none() {
                break;
            }
            sleep(BEACON_MS).await;
        }
        BEACONS.with(|b| b.set(b.get() - 1));
    }
}

impl Default for ConnState {
    fn default() -> Self {
        Self::new()
    }
}

/// What the cards show, derived from the state and the visitor.
#[derive(Clone, PartialEq)]
pub(crate) struct Facts {
    pub v4: Option<String>,
    pub v6: Option<String>,
    pub stats: LatencyStats,
    /// `None` while gathering; `Some(None)` when WebRTC is missing.
    pub udp: Option<Option<bool>>,
    pub timing: Timing,
    pub reachable: (u8, u8),
    pub info: Option<IpInfo>,
}

impl Facts {
    fn result(&self) -> ConnResult {
        ConnResult {
            v4: self.v4.clone(),
            v6: self.v6.clone(),
            rtt: self.stats,
            handshake_ms: self.timing.handshake_ms,
            dns_ms: self.timing.dns_ms,
            protocol: self.timing.protocol.clone(),
            udp: self.udp.flatten(),
            reachable: self.reachable,
        }
    }

    pub fn header(&self) -> String {
        // STUN may still find the other address family.
        if self.udp.is_none() {
            return "IP: CHECKING…".into();
        }
        format!("IP: {}", stack_label(self.v4.is_some(), self.v6.is_some()))
    }
}

fn udp_of(g: &Gathered) -> Option<bool> {
    let srflx = g
        .candidates
        .iter()
        .filter_map(|c| parse(c))
        .any(|c| c.kind == Kind::Srflx);
    g.supported.then_some(srflx)
}

fn facts(state: ConnState, visitor: VisitorCtx) -> Facts {
    let info = visitor.info.with(|l| match l {
        Load::Ready(i) => Some(i.clone()),
        _ => None,
    });
    let gathered = state.stun.get();
    let cands: Vec<_> = gathered
        .iter()
        .flat_map(|g| g.candidates.iter().filter_map(|c| parse(c)))
        .collect();
    let main = info.as_ref().map(|i| i.ip.clone());
    let (v4, v6) = addresses(
        main.as_deref(),
        state.v4_seen.get().as_deref(),
        &public_ips(&cands),
    );
    let rtts = state.rtts.get();
    let udp = gathered.as_ref().map(udp_of);
    let main_ok = (!rtts.is_empty()).then(|| rtts.iter().any(Option::is_some));
    Facts {
        v4,
        v6,
        stats: summary(&rtts),
        udp,
        timing: state.timing.get(),
        reachable: reachability(main_ok, state.v4_host.get(), udp.flatten()),
        info,
    }
}

/// `12ms`-style whole milliseconds, or "not available".
pub(crate) fn whole_ms(v: Option<f64>) -> String {
    v.map_or_else(|| NA.to_string(), |v| format!("{v:.0}ms"))
}

/// Shortest gap between two writes of the shared Connectivity result.
const RESULT_EVERY_MS: f64 = 30_000.0;

#[component]
pub fn ConnectivityPage(
    #[prop(into)] tool: Signal<String>,
    /// Tests pass a state they fill themselves; the page then measures nothing.
    #[prop(optional)]
    state: Option<ConnState>,
) -> impl IntoView {
    let _ = tool;
    let state = state.unwrap_or_else(|| {
        let s = ConnState::new();
        s.start();
        s
    });
    let visitor = use_visitor();
    let results = use_results();
    let facts = Memo::new(move |_| facts(state, visitor));
    // Snapshots and the report read this; a beacon every 2.5 s must not rewrite storage
    // each time, so the result is written when STUN ends and then at most every 30 s.
    let last_write = StoredValue::new(None::<f64>);
    Effect::new(move |_| {
        facts.with(|f| {
            let now = crate::probe::now_ms();
            let due = match (last_write.get_value(), now) {
                (None, _) => true,
                (Some(at), Some(now)) => now - at >= RESULT_EVERY_MS,
                (Some(_), None) => false,
            };
            if f.udp.is_some() && due {
                last_write.set_value(Some(now.unwrap_or_default()));
                results.connectivity.set(Some(f.result()));
            }
        })
    });
    let jitter_samples = Signal::derive(move || state.rtts.with(|r| cards::jitter_series(r)));
    let rtt_samples = Signal::derive(move || state.rtts.with(|r| cards::rtt_series(r)));
    view! {
        <div class="cn-page">
            <div class="cn-head">
                <span class="cn-title">"IP INFOS & CONNECTIVITY"</span>
                <span class="cn-stack">{move || facts.with(Facts::header)}</span>
            </div>
            {cards::identity(facts)}
            {cards::stage(facts)}
            <div class="cn-row">
                {cards::tcp(facts, rtt_samples)}
                {cards::udp(facts, jitter_samples)}
                {cards::telemetry(facts)}
                {cards::cli()}
            </div>
        </div>
    }
}
