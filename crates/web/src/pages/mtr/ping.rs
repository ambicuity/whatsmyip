// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Ping Test: the server pings a host (`/api/ping`) on "Run" or Enter, never on open. Built
//! from the Research card and the calculator's tiles; the last result is kept per target.

use crate::components::icon::Icon;
use crate::net::get_json_cancellable;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::PingReport;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use shared::catalogue::PING;

/// Probes per run: the API's default.
const COUNT: u16 = 5;
/// Longer than the server's 60 s limit, so its own timeout message arrives first.
const DEADLINE: Duration = Duration::from_secs(75);
const DEFAULT_TARGET: &str = "riteshrana.engineer";
const NO_REPLY: &str = "No reply from the target (it may block ping)";
const EMPTY: &str = "Enter a host name or public IPv4 address and run the test.";

fn ms(v: Option<f64>) -> String {
    v.map_or_else(|| NA.to_string(), |v| format!("{v:.1} ms"))
}

/// The five result tiles: `(label, value)`.
pub fn ping_tiles(r: &PingReport) -> [(&'static str, String); 5] {
    let worst = match (r.worst_ms, r.stdev_ms) {
        (Some(w), Some(s)) => format!("{w:.1} ms ± {s:.1}"),
        (w, _) => ms(w),
    };
    [
        ("Sent / Received", format!("{} / {}", r.sent, r.recv)),
        ("Loss", format!("{:.1}%", r.loss_pct)),
        ("Best", ms(r.best_ms)),
        ("Average", ms(r.avg_ms)),
        ("Worst ± stdev", worst),
    ]
}

/// Lower-case key for the per-target results.
fn key(target: &str) -> String {
    target.trim().to_ascii_lowercase()
}

#[derive(Clone, Copy)]
struct PingState {
    input: RwSignal<String>,
    running: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    reports: RwSignal<HashMap<String, PingReport>>,
    alive: StoredValue<Arc<AtomicBool>>,
    request: StoredValue<Option<web_sys::AbortController>, LocalStorage>,
}

impl PingState {
    fn new() -> Self {
        Self {
            input: RwSignal::new(DEFAULT_TARGET.into()),
            running: RwSignal::new(false),
            error: RwSignal::new(None),
            reports: RwSignal::new(HashMap::new()),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
            request: StoredValue::new_local(None),
        }
    }

    fn target(self) -> String {
        let t = self.input.get_untracked();
        let t = t.trim();
        if t.is_empty() {
            DEFAULT_TARGET.into()
        } else {
            t.to_string()
        }
    }

    /// The kept result for the target in the box.
    fn shown(self) -> Option<PingReport> {
        let k = key(&self.input.get());
        self.reports.with(|m| m.get(&k).cloned())
    }

    fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
        self.request
            .with_value(|r| r.as_ref().map(web_sys::AbortController::abort));
    }

    /// Starts a ping; ignored while one runs.
    fn run(self) {
        if self.running.get_untracked() {
            return;
        }
        let Ok(controller) = web_sys::AbortController::new() else {
            self.error.set(Some(NA.into()));
            return;
        };
        let target = self.target();
        self.running.set(true);
        self.error.set(None);
        self.request.set_value(Some(controller.clone()));
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            let path = format!(
                "/api/ping/{}?count={COUNT}",
                js_sys::encode_uri_component(&target)
            );
            let got = get_json_cancellable::<PingReport>(&path, DEADLINE, &controller).await;
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            match got {
                Ok(r) => {
                    let _ = self.reports.try_update(|m| m.insert(key(&target), r));
                }
                Err(e) => {
                    let _ = self.error.try_set(Some(e.user_text()));
                }
            }
            let _ = self.running.try_set(false);
        });
    }
}

fn badge(r: &PingReport) -> (&'static str, &'static str) {
    if r.reached {
        ("REACHED", "rs-badge green")
    } else {
        ("NO REPLY", "rs-badge red")
    }
}

fn result_view(r: PingReport) -> impl IntoView {
    let (word, class) = badge(&r);
    let title = format!("Ping from our server · {} [{}]", r.target, r.ip);
    let tiles = ping_tiles(&r)
        .into_iter()
        .map(|(k, v)| view! { <div class="cb-tile"><span class="cb-tile-k">{k}</span><span class="cb-tile-v">{v}</span></div> })
        .collect_view();
    view! {
        <div class="rs-bar"><span class="rs-bar-title">{title}</span><span class=class>{word}</span></div>
        <div class="rs-mac-body">
            <div class="cb-tiles">{tiles}</div>
            {(!r.reached).then(|| view! { <span class="rs-note">{NO_REPLY}</span> })}
        </div>
    }
}

fn body(state: PingState) -> impl IntoView {
    move || {
        let note = match (state.running.get(), state.error.get()) {
            (true, _) => {
                Some(view! { <span class="rs-note">"Pinging from our server…"</span> }.into_any())
            }
            (false, Some(e)) => {
                Some(view! { <span class="rs-note" style:color="var(--red)">{e}</span> }.into_any())
            }
            (false, None) => None,
        };
        match state.shown() {
            Some(r) => view! { {result_view(r)}{note.map(|n| view! { <div class="rs-mac-body">{n}</div> })} }.into_any(),
            None => view! {
                <div class="rs-bar"><span class="rs-bar-title">"Ping from our server"</span></div>
                <div class="rs-mac-body">{note.unwrap_or_else(|| view! { <span class="rs-note">{EMPTY}</span> }.into_any())}</div>
            }
            .into_any(),
        }
    }
}

fn intro() -> impl IntoView {
    view! {
        <div class="rs-intro">
            <span class="rs-crumb">"Advanced Tools "<span class="rs-sep">"/"</span>" "<span class="rs-here">"Ping Test"</span></span>
            <h1 class="rs-title">"PING TEST"</h1>
            <p class="rs-lead">"ICMP echo from our server to a host: loss and round-trip times, IPv4 only."</p>
        </div>
    }
}

#[component]
pub fn PingPage() -> impl IntoView {
    let state = PingState::new();
    on_cleanup(move || state.close());
    view! {
        <div class="rs" data-screen="ping">
            {intro()}
            <div class="rs-card active" data-part="ping">
                <div class="rs-query">
                    <span class="rs-head"><Icon id="i-activity" size=16 />"PING FROM SERVER"</span>
                    <div class="rs-form">
                        <input class="rs-input" aria-label="Host or IPv4 address" prop:value=move || state.input.get()
                            on:input=move |e| state.input.set(event_target_value(&e))
                            on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                        <button class="rs-btn" data-action="ping" on:click=move |_| state.run()>
                            <Icon id="i-refresh" size=15 />{move || if state.running.get() { "PINGING…" } else { "RUN PING" }}
                        </button>
                    </div>
                </div>
                {body(state)}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_show_timings_or_not_available() {
        let r = PingReport {
            sent: 5,
            recv: 4,
            loss_pct: 20.0,
            best_ms: Some(4.1),
            avg_ms: Some(4.27),
            worst_ms: Some(4.6),
            stdev_ms: Some(0.21),
            reached: true,
            ..PingReport::default()
        };
        let t = ping_tiles(&r);
        assert_eq!(t[0].1, "5 / 4");
        assert_eq!(t[3].1, "4.3 ms");
        assert_eq!(t[4].1, "4.6 ms ± 0.2");
        let silent = ping_tiles(&PingReport {
            sent: 5,
            loss_pct: 100.0,
            ..PingReport::default()
        });
        assert_eq!(silent[1].1, "100.0%");
        assert!(silent[2..].iter().all(|(_, v)| v == NA));
        assert_eq!(key(" One.Example "), "one.example");
    }
}
