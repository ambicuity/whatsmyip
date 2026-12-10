// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! MTR Test and Rule / Routing Test, one page as in the design. The trace runs on the
//! server (`/api/mtr`) and starts only on "Run New Test" or Enter. The Ping Test page uses
//! the same tracer on the server (`/api/ping`).

mod ping;
mod routing;
mod stage;
mod table;

pub use ping::{PING, PingPage, ping_tiles};

use crate::components::icon::Icon;
use crate::net::get_json_cancellable;
use crate::pages::values::{NA, copy_flash};
use crate::probe::routing::RoutingRun;
use crate::probe::sleep;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use shared::api::MtrReport;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const MTR: &str = "MTR Test (Traceroute)";
pub const ROUTING: &str = "Rule / Routing Test";

/// Probe rounds when Settings › MTR packets is not available (UI-UX.md: the real count).
const DEFAULT_PACKETS: u16 = 10;
/// Longer than the server's 60 s limit, so its own timeout message arrives first.
const DEADLINE: Duration = Duration::from_secs(75);
const DEFAULT_TARGET: &str = "riteshrana.engineer";

/// The trace's state: idle until `run`.
#[derive(Clone, Copy)]
pub struct MtrState {
    pub target: RwSignal<String>,
    pub running: RwSignal<bool>,
    /// Whole seconds since the running trace started.
    pub elapsed_s: RwSignal<u32>,
    /// The last finished trace. A new trace of another target clears it; a failed retrace
    /// of the same target keeps it beside the error.
    pub report: RwSignal<Option<MtrReport>>,
    /// Probe rounds from Settings › MTR packets.
    pub packets: Signal<u16>,
    pub error: RwSignal<Option<String>>,
    /// The last Rule / Routing check, and whether one is running.
    pub routing: RwSignal<Option<RoutingRun>>,
    pub checking: RwSignal<bool>,
    alive: StoredValue<Arc<AtomicBool>>,
    /// The running trace's request, aborted when the page closes so its server slot frees.
    request: StoredValue<Option<web_sys::AbortController>, LocalStorage>,
    /// Counts runs, so a finished run's seconds counter stops even if another starts at once.
    run_id: StoredValue<u32>,
}

/// Settings › MTR packets, when the app provides settings.
fn chosen_packets() -> Signal<u16> {
    let theme = use_context::<ThemeCtx>();
    Signal::derive(move || {
        theme
            .and_then(|t| t.settings.with(|s| s.packets.parse().ok()))
            .unwrap_or(DEFAULT_PACKETS)
    })
}

impl MtrState {
    pub fn new() -> Self {
        Self {
            target: RwSignal::new(DEFAULT_TARGET.into()),
            running: RwSignal::new(false),
            elapsed_s: RwSignal::new(0),
            report: RwSignal::new(None),
            packets: chosen_packets(),
            error: RwSignal::new(None),
            routing: RwSignal::new(None),
            checking: RwSignal::new(false),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
            request: StoredValue::new_local(None),
            run_id: StoredValue::new(0),
        }
    }

    /// The target as typed, or the design's default when the box is empty.
    pub fn shown_target(self) -> String {
        let t = self.target.get();
        let t = t.trim();
        if t.is_empty() {
            DEFAULT_TARGET.into()
        } else {
            t.to_string()
        }
    }

    fn count_seconds(self, alive: Arc<AtomicBool>, run: u32) {
        let current = move || {
            alive.load(Ordering::Relaxed)
                && self.run_id.try_get_value() == Some(run)
                && self.running.try_get_untracked() == Some(true)
        };
        leptos::task::spawn_local(async move {
            while current() {
                sleep(1000).await;
                if current() {
                    let _ = self.elapsed_s.try_update(|s| *s += 1);
                }
            }
        });
    }

    /// Clears the shown route when it belongs to another target.
    fn forget_other_target(self, target: &str) {
        let other = self.report.with_untracked(|r| {
            r.as_ref()
                .is_some_and(|r| !r.target.eq_ignore_ascii_case(target))
        });
        if other {
            self.report.set(None);
        }
    }

    /// Marks the page closed and cancels a running trace.
    fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
        self.request
            .with_value(|r| r.as_ref().map(web_sys::AbortController::abort));
    }

    /// Starts a trace; ignored while one runs.
    pub fn run(self) {
        if self.running.get_untracked() {
            return;
        }
        let target = self.shown_target();
        self.forget_other_target(&target);
        self.running.set(true);
        self.error.set(None);
        self.elapsed_s.set(0);
        let alive = self.alive.get_value();
        let run = self.run_id.get_value().wrapping_add(1);
        self.run_id.set_value(run);
        self.count_seconds(alive.clone(), run);
        let Ok(controller) = web_sys::AbortController::new() else {
            self.error.set(Some(NA.into()));
            self.running.set(false);
            return;
        };
        self.request.set_value(Some(controller.clone()));
        leptos::task::spawn_local(async move {
            let path = format!(
                "/api/mtr/{}?packets={}",
                js_sys::encode_uri_component(&target),
                self.packets.get_untracked()
            );
            let got = get_json_cancellable::<MtrReport>(&path, DEADLINE, &controller).await;
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            match got {
                Ok(r) => {
                    let _ = self.report.try_set(Some(r));
                }
                Err(e) => {
                    let _ = self.error.try_set(Some(e.user_text()));
                }
            }
            let _ = self.running.try_set(false);
        });
    }

    fn status(self) -> (String, &'static str) {
        if self.running.get() {
            return (format!("Running… {}s", self.elapsed_s.get()), "var(--cyan)");
        }
        if let Some(e) = self.error.get() {
            return (e, "var(--red)");
        }
        let text = self.report.with(|r| match r {
            None => "Not run".to_string(),
            Some(r) if !r.reached => "Target not reached".into(),
            Some(r) if r.loss_pct == 0.0 => "Completed (No Packet Loss)".into(),
            Some(r) => format!("Completed ({:.1}% loss at target)", r.loss_pct),
        });
        (text, "var(--text-label)")
    }
}

impl Default for MtrState {
    fn default() -> Self {
        Self::new()
    }
}

fn header(state: MtrState) -> impl IntoView {
    let ip = move || {
        state
            .report
            .with(|r| r.as_ref().map_or(NA.to_string(), |r| r.ip.clone()))
    };
    let packets = move || {
        state
            .report
            .with(|r| r.as_ref().map(|r| r.packets))
            .unwrap_or_else(|| state.packets.get())
    };
    let status = move || state.status();
    view! {
        <div class="mt-head-text">
            <span class="mt-title">"MTR TEST & RULE ROUTING INSPECTOR "<Icon id="i-arrow" size=16 /></span>
            <div class="mt-line">
                <span>"Target:"</span>
                <input class="mt-target" prop:value=move || state.target.get()
                    on:input=move |e| state.target.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                <span class="mt-ip">{move || format!("[{}]", ip())}</span>
                <span class="mt-sep">"·"</span><span>{move || format!("{} Packets", packets())}</span>
                <span class="mt-sep">"·"</span><span>"IPv4 ICMP from server"</span>
                <span class="mt-sep">"·"</span>
                <span>"Status: "<span style:color=move || status().1>{move || status().0}</span></span>
            </div>
        </div>
    }
}

fn actions(state: MtrState, routing_tool: Signal<bool>) -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let shared = move || copied.get() == Some("share");
    let export = move |_| {
        if let Some(r) = state.report.get_untracked() {
            let name = format!("mtr-{}.csv", r.target);
            let _ = crate::download::save(&name, &shared::mtr::csv(&r), "text/csv");
        }
    };
    let share = move |_| {
        if let Some(href) = web_sys::window().and_then(|w| w.location().href().ok()) {
            copy_flash(&href, "share", copied);
        }
    };
    view! {
        <div class="mt-actions">
            <button class="mt-btn mt-run" on:click=move |_| {
                state.run();
                if routing_tool.get_untracked() {
                    state.check_routing();
                }
            }>
                <Icon id="i-refresh" size=15 />{move || if state.running.get() { "Tracing…" } else { "Run New Test" }}
            </button>
            <button class="mt-btn mt-csv" disabled=move || state.report.with(Option::is_none) on:click=export>
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 15V3"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path><path d="m7 10 5 5 5-5"></path></svg>
                "Export CSV"
            </button>
            <button class="mt-btn" style:color=move || if shared() { "var(--green-text)" } else { "var(--text)" } on:click=share>
                <Icon id="i-share" size=15 />{move || if shared() { "Link copied" } else { "Share Report" }}
            </button>
        </div>
    }
}

#[component]
pub fn MtrPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let state = MtrState::new();
    on_cleanup(move || state.close());
    let active = move |t: &'static str| Signal::derive(move || tool.get() == t);
    // Opening Rule / Routing runs its check (it uses STUN); the MTR tool never does.
    Effect::new(move |_| {
        let idle = state.routing.with(Option::is_none) && !state.checking.get();
        if tool.get() == ROUTING && idle {
            state.check_routing();
        }
    });
    view! {
        <div class="mt-page">
            <div class="mt-head">
                {header(state)}
                {actions(state, active(ROUTING))}
            </div>
            {stage::globe_stage(state)}
            <div class="mt-grid">
                {table::hop_card(state, active(MTR))}
                {routing::card(state, active(ROUTING))}
            </div>
        </div>
    }
}
