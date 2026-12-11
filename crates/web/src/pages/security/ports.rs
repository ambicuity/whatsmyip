// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Port Check: our server tries the ports you choose on your own address (`/api/port`), on
//! "Run" only. There is no target field. The list is checked here with the same parser the
//! API uses, so an invalid list is never sent. Built from the Research card, the MTR chips
//! and the calculator's table.

use crate::components::icon::Icon;
use crate::net::get_json_cancellable;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::{PortReport, PortState};
use shared::ports::{PRESETS, parse_list};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use shared::catalogue::PORT_CHECK;

/// Longer than the server's 2 s per port (all run at once), with room for the network.
const DEADLINE: Duration = Duration::from_secs(10);
const MEANING: &str = "open means our server could connect to this port on your public address.";
const EMPTY: &str = "Pick a preset or type up to 10 ports, then run the check.";
const MAIL_NOTE: &str = "Some hosting providers block outbound mail ports; a filtered result on 25, 465 or 587 can come from our side.";
/// The port table's three columns: Port, State (the result, kept visible on phones), Service.
const COLUMNS: &str = ".6fr .9fr 1.3fr";

/// A preset's ports as the field shows them.
fn joined(ports: &[u16]) -> String {
    ports
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The state's colour: open stands out, closed is a refusal, filtered is the quiet default.
fn tone(state: &str) -> &'static str {
    match state {
        "open" => "var(--green-text)",
        "closed" => "var(--red)",
        _ => "var(--text-2)",
    }
}

#[derive(Clone, Copy)]
struct PortsState {
    input: RwSignal<String>,
    running: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    report: RwSignal<Option<PortReport>>,
    alive: StoredValue<Arc<AtomicBool>>,
    request: StoredValue<Option<web_sys::AbortController>, LocalStorage>,
}

impl PortsState {
    fn new() -> Self {
        Self {
            input: RwSignal::new(joined(PRESETS[0].1)),
            running: RwSignal::new(false),
            error: RwSignal::new(None),
            report: RwSignal::new(None),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
            request: StoredValue::new_local(None),
        }
    }

    fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
        self.request
            .with_value(|r| r.as_ref().map(web_sys::AbortController::abort));
    }

    /// Checks the list, then asks the server; ignored while a check runs.
    fn run(self) {
        if self.running.get_untracked() {
            return;
        }
        let ports = match parse_list(&self.input.get_untracked()) {
            Ok(p) => p,
            Err(e) => {
                self.error.set(Some(e.to_string()));
                return;
            }
        };
        let Ok(controller) = web_sys::AbortController::new() else {
            self.error.set(Some(NA.into()));
            return;
        };
        self.running.set(true);
        self.error.set(None);
        self.request.set_value(Some(controller.clone()));
        let alive = self.alive.get_value();
        let list: Vec<String> = ports.iter().map(u16::to_string).collect();
        leptos::task::spawn_local(async move {
            let path = format!("/api/port?ports={}", list.join(","));
            let got = get_json_cancellable::<PortReport>(&path, DEADLINE, &controller).await;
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
}

/// The state as shown: "unknown" means the connect failed on our side, so nothing was measured.
fn state_text(state: &str) -> String {
    match state {
        "unknown" => NA.to_string(),
        s => s.to_string(),
    }
}

fn port_row(p: PortState) -> impl IntoView {
    let color = tone(&p.state);
    view! {
        <div class="cb-tr" style:grid-template-columns=COLUMNS>
            <span>{p.port}</span>
            <span style:color=color style:font-weight="600">{state_text(&p.state)}</span>
            <span>{p.service.unwrap_or_else(|| NA.to_string())}</span>
        </div>
    }
}

fn result_view(r: PortReport) -> impl IntoView {
    view! {
        <div class="rs-bar">
            <span class="rs-bar-title">"Your address · "<span class="mt-ip">{r.ip}</span></span>
        </div>
        <div class="rs-mac-body">
            <div class="cb-table" data-part="port-rows">
                // Three short columns fit a phone; no sideways scroll needed.
                <div class="cb-table-inner" style:min-width="0">
                    <div class="cb-th" style:grid-template-columns=COLUMNS>
                        <span>"Port"</span><span>"State"</span><span>"Service"</span>
                    </div>
                    {r.ports.into_iter().map(port_row).collect_view()}
                </div>
            </div>
            <span class="rs-note">{MEANING}</span>
            <span class="rs-note">{MAIL_NOTE}</span>
        </div>
    }
}

fn body(state: PortsState) -> impl IntoView {
    move || {
        let note = match (state.running.get(), state.error.get()) {
            (true, _) => Some(
                view! { <span class="rs-note">"Connecting from our server…"</span> }.into_any(),
            ),
            (false, Some(e)) => {
                Some(view! { <span class="rs-note" style:color="var(--red)">{e}</span> }.into_any())
            }
            (false, None) => None,
        };
        match state.report.get() {
            Some(r) => view! { {result_view(r)}{note.map(|n| view! { <div class="rs-mac-body">{n}</div> })} }.into_any(),
            None => view! {
                <div class="rs-bar"><span class="rs-bar-title">"Your address"</span></div>
                <div class="rs-mac-body">{note.unwrap_or_else(|| view! { <span class="rs-note">{EMPTY}</span> }.into_any())}</div>
            }
            .into_any(),
        }
    }
}

fn presets(state: PortsState) -> impl IntoView {
    let chips = PRESETS
        .iter()
        .map(|(label, ports)| {
            let value = joined(ports);
            view! {
                <button class="mt-chip" data-preset=*label on:click=move |_| {
                    state.input.set(value.clone());
                    state.error.set(None);
                }>{*label}</button>
            }
        })
        .collect_view();
    view! { <div class="rs-pair">{chips}</div> }
}

fn intro() -> impl IntoView {
    view! {
        <div class="rs-intro">
            <span class="rs-crumb">"Security & Audit "<span class="rs-sep">"/"</span>" "<span class="rs-here">{PORT_CHECK}</span></span>
            <h1 class="rs-title">"PORT CHECK"</h1>
            <p class="rs-lead">"Which ports on your own public address accept a connection from our server. Only your address is checked."</p>
        </div>
    }
}

#[component]
pub fn PortsPage() -> impl IntoView {
    let state = PortsState::new();
    on_cleanup(move || state.close());
    view! {
        <div class="rs" data-screen="ports">
            {intro()}
            <div class="rs-card active" data-part="ports">
                <div class="rs-query">
                    <span class="rs-head"><Icon id="i-radio" size=16 />"CHECK MY PORTS"</span>
                    {presets(state)}
                    <div class="rs-form">
                        <input class="rs-input" aria-label="Ports, separated by commas" prop:value=move || state.input.get()
                            on:input=move |e| state.input.set(event_target_value(&e)) />
                        <button class="rs-btn" data-action="ports" on:click=move |_| state.run()>
                            <Icon id="i-refresh" size=15 />{move || if state.running.get() { "CHECKING…" } else { "RUN CHECK" }}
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
    fn presets_are_shown_as_typed_lists() {
        assert_eq!(joined(PRESETS[0].1), "80, 443, 8080, 8443");
        assert_eq!(
            parse_list(&joined(PRESETS[3].1)),
            Ok(vec![25565, 27015, 3074])
        );
        assert_eq!(tone("open"), "var(--green-text)");
        assert_eq!(tone("filtered"), "var(--text-2)");
        assert_eq!(state_text("unknown"), NA);
        assert_eq!(state_text("filtered"), "filtered");
    }
}
