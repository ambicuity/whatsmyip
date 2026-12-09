// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings pages (the `isSettings` view of `Docs.dc.html`). Rows without a backing feature
//! (language, telemetry, API keys, notifications, speed-test server) are left out.

use crate::components::doc_layout::{DocMode, DocShell};
use crate::storage;
use crate::theme::{ThemeCtx, use_theme};
use leptos::prelude::*;
use shared::catalogue::SETTING_SECTIONS;
use shared::settings::{CHOICES, Field, Settings, field, merge_json, to_json, with_field};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};

/// How long "Saved" stays visible, in milliseconds (design value).
const SAVED_MS: u64 = 1800;
/// How long the reset button waits for its confirming click, in milliseconds.
const CONFIRM_MS: u64 = 4000;
/// Snapshot list written by Snapshot History (design key).
const SNAPSHOTS_KEY: &str = "wmi-snapshots-v1";
const IMPORT_ERROR: &str = "That file is not a whatsmyip settings file. Nothing was changed.";

#[derive(Clone, Copy)]
enum Kind {
    Toggle,
    Select,
    Seg,
    Action(Action),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Export,
    Import,
    ClearHistory,
    Reset,
}

#[derive(Clone, Copy)]
struct Row {
    key: &'static str,
    label: &'static str,
    desc: &'static str,
    kind: Kind,
}

const fn row(key: &'static str, label: &'static str, desc: &'static str, kind: Kind) -> Row {
    Row {
        key,
        label,
        desc,
        kind,
    }
}

fn rows(section: &str) -> Vec<Row> {
    use Kind::{Action as A, Seg, Select, Toggle};
    match section {
        "General" => vec![
            row(
                "start",
                "Start page",
                "What opens when you visit the site.",
                Select,
            ),
            row("units", "Units", "Distances and speeds.", Seg),
            row("clock", "Time format", "Used in snapshots and logs.", Seg),
            row(
                "autoRefresh",
                "Auto-refresh IP",
                "Re-check your address in the background.",
                Toggle,
            ),
            row(
                "interval",
                "Refresh interval",
                "How often auto-refresh runs.",
                Select,
            ),
        ],
        "Appearance" => vec![
            row(
                "theme",
                "Theme",
                "Dark is optimised for the globe; light for reading docs.",
                Seg,
            ),
            row("density", "Density", "Spacing in tables and cards.", Seg),
            row(
                "mono",
                "Monospace addresses",
                "Show IPs and hashes in JetBrains Mono.",
                Toggle,
            ),
            row(
                "blurIp",
                "Streamer mode",
                "Blur IP addresses until hovered. Handy when screen sharing.",
                Toggle,
            ),
            row(
                "motion",
                "Reduce motion",
                "Pause marquees and slow globe animation.",
                Toggle,
            ),
        ],
        "Globe & Visuals" => vec![
            row("rotate", "Auto-rotate", "Spin the globe when idle.", Toggle),
            row("layer", "Default layer", "Surface style on load.", Seg),
            row(
                "arcs",
                "Route arcs",
                "Draw latency arcs to edge locations.",
                Toggle,
            ),
            row(
                "ping",
                "Ping beacons",
                "Pulse rings from your location.",
                Toggle,
            ),
            row("speed", "Rotation speed", "", Seg),
            row(
                "quality",
                "Render quality",
                "Lower quality saves battery on laptops.",
                Seg,
            ),
        ],
        "Privacy" => vec![
            row(
                "history",
                "Keep snapshot history",
                "Store past IP snapshots in this browser only.",
                Toggle,
            ),
            row(
                "expire",
                "Shared report links expire",
                "Links created with Share Report.",
                Select,
            ),
            row(
                "maskV6",
                "Mask IPv6 suffix",
                "Hide the interface identifier in shared screenshots.",
                Toggle,
            ),
            row(
                "clearExit",
                "Clear data on exit",
                "Wipe snapshots and settings when the tab closes.",
                Toggle,
            ),
        ],
        "Network Tests" => vec![
            row(
                "proto",
                "Preferred protocol",
                "Used by speed, latency and MTR tests.",
                Seg,
            ),
            row(
                "duration",
                "Test duration",
                "Longer tests are more accurate on fast links.",
                Select,
            ),
            row("packets", "MTR packets per hop", "", Select),
            row("resolver", "Resolver for DNS tools", "", Select),
        ],
        "Data & Reset" => vec![
            row(
                "export",
                "Export settings",
                "Download all preferences as JSON.",
                A(Action::Export),
            ),
            row(
                "import",
                "Import settings",
                "Load preferences from an exported JSON file.",
                A(Action::Import),
            ),
            row(
                "clearHist",
                "Clear snapshot history",
                "Remove every stored snapshot from this browser.",
                A(Action::ClearHistory),
            ),
            row(
                "reset",
                "Reset all settings",
                "Restore defaults. This cannot be undone.",
                A(Action::Reset),
            ),
        ],
        _ => Vec::new(),
    }
}

/// Display labels for the theme choice (design: Light / Night / System).
const THEME_LABELS: [(&str, &str); 3] =
    [("light", "Light"), ("dark", "Night"), ("system", "System")];

fn options(key: &str) -> Vec<(&'static str, &'static str)> {
    if key == "theme" {
        return THEME_LABELS.to_vec();
    }
    CHOICES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, opts)| opts.iter().map(|o| (*o, *o)).collect())
        .unwrap_or_default()
}

fn is_on(settings: &Settings, key: &str) -> bool {
    field(settings, key) == Some(Field::Bool(true))
}

fn text_of(settings: &Settings, key: &str) -> String {
    match field(settings, key) {
        Some(Field::Text(t)) => t,
        _ => String::new(),
    }
}

/// Applies an exported settings file on top of the current settings.
pub fn import_text(ctx: ThemeCtx, text: &str) -> Result<(), &'static str> {
    let merged = merge_json(&ctx.settings.get_untracked(), text).ok_or(IMPORT_ERROR)?;
    ctx.settings.set(merged);
    Ok(())
}

fn download(name: &str, text: &str) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&text.into());
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let doc = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("no document")?;
    let a: web_sys::HtmlAnchorElement = doc.create_element("a")?.unchecked_into();
    a.set_href(&url);
    a.set_download(name);
    a.click();
    web_sys::Url::revoke_object_url(&url)
}

/// Remembers a change for the "Saved" label.
#[derive(Clone, Copy)]
struct Saved(RwSignal<bool>);

impl Saved {
    fn mark(self) {
        self.0.set(true);
        set_timeout(
            move || self.0.set(false),
            std::time::Duration::from_millis(SAVED_MS),
        );
    }
}

fn save(ctx: ThemeCtx, saved: Saved, next: Settings) {
    ctx.settings.set(next);
    saved.mark();
}

#[component]
fn Toggle(key: &'static str, label: &'static str) -> impl IntoView {
    let ctx = use_theme();
    let saved = expect_context::<Saved>();
    let on = move || ctx.settings.with(|s| is_on(s, key));
    view! {
        <button
            role="switch"
            class="set-switch"
            aria-label=label
            aria-checked=move || on().to_string()
            style:background=move || if on() { "var(--blue)" } else { "var(--track)" }
            on:click=move |_| {
                let s = ctx.settings.get_untracked();
                save(ctx, saved, with_field(&s, key, Field::Bool(!on())));
            }
        >
            <span class="set-knob" style:left=move || if on() { "21px" } else { "3px" }></span>
        </button>
    }
}

#[component]
fn Seg(key: &'static str, label: &'static str) -> impl IntoView {
    let ctx = use_theme();
    let saved = expect_context::<Saved>();
    let current = move || ctx.settings.with(|s| text_of(s, key));
    let buttons = options(key)
        .into_iter()
        .map(|(value, text)| {
            let on = move || current() == value;
            view! {
                <button
                    class="set-seg-btn"
                    data-option=text
                    aria-pressed=move || on().to_string()
                    style:background=move || if on() { "var(--card)" } else { "transparent" }
                    style:box-shadow=move || if on() { "0 1px 3px rgba(15,23,42,.12)" } else { "none" }
                    style:color=move || if on() { "var(--text)" } else { "var(--text-2)" }
                    on:click=move |_| {
                        let s = ctx.settings.get_untracked();
                        save(ctx, saved, with_field(&s, key, Field::Text(value.into())));
                    }
                >
                    {text}
                </button>
            }
        })
        .collect_view();
    view! { <div class="set-seg" role="group" aria-label=label>{buttons}</div> }
}

#[component]
fn Select(key: &'static str, label: &'static str) -> impl IntoView {
    let ctx = use_theme();
    let saved = expect_context::<Saved>();
    let current = move || ctx.settings.with(|s| text_of(s, key));
    view! {
        <div class="set-select">
            <select
                aria-label=label
                prop:value=current
                on:change=move |e| {
                    let s = ctx.settings.get_untracked();
                    save(ctx, saved, with_field(&s, key, Field::Text(event_target_value(&e))));
                }
            >
                {options(key)
                    .into_iter()
                    .map(|(v, l)| view! { <option value=v selected=move || current() == v>{l}</option> })
                    .collect_view()}
            </select>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="m6 9 6 6 6-6"></path>
            </svg>
        </div>
    }
}

fn read_chosen_file(
    input: &web_sys::HtmlInputElement,
    ctx: ThemeCtx,
    saved: Saved,
    error: RwSignal<Option<&'static str>>,
) {
    let Some(file) = input.files().and_then(|f| f.get(0)) else {
        return;
    };
    input.set_value("");
    let Ok(reader) = web_sys::FileReader::new() else {
        error.set(Some(IMPORT_ERROR));
        return;
    };
    let done = reader.clone();
    // Frees itself after its one call.
    let on_load = Closure::once_into_js(move || {
        let text = done.result().ok().and_then(|r| r.as_string());
        match text.ok_or(IMPORT_ERROR).and_then(|t| import_text(ctx, &t)) {
            Ok(()) => {
                error.set(None);
                saved.mark();
            }
            Err(msg) => error.set(Some(msg)),
        }
    });
    reader.set_onload(Some(on_load.unchecked_ref()));
    if reader.read_as_text(&file).is_err() {
        error.set(Some(IMPORT_ERROR));
    }
}

#[component]
fn ActionButton(action: Action) -> impl IntoView {
    let ctx = use_theme();
    let saved = expect_context::<Saved>();
    let confirming = RwSignal::new(false);
    let error = RwSignal::new(None::<&'static str>);
    let file_input = NodeRef::<leptos::html::Input>::new();
    let danger = action == Action::Reset;
    let label = move || match action {
        Action::Export => "Export JSON",
        Action::Import => "Import JSON",
        Action::ClearHistory => "Clear history",
        Action::Reset if confirming.get() => "Confirm reset",
        Action::Reset => "Reset to defaults",
    };
    let run = move |_| match action {
        Action::Export => {
            if download(
                "whatsmyip-settings.json",
                &to_json(&ctx.settings.get_untracked()),
            )
            .is_err()
            {
                web_sys::console::warn_1(&"whatsmyip: export failed".into());
            }
        }
        Action::Import => {
            if let Some(i) = file_input.get() {
                i.click();
            }
        }
        Action::ClearHistory => {
            match crate::snapshots::use_snapshots() {
                Some(snaps) => snaps.clear(),
                None => storage::remove(SNAPSHOTS_KEY),
            }
            saved.mark();
        }
        Action::Reset if confirming.get_untracked() => {
            confirming.set(false);
            save(ctx, saved, Settings::default());
        }
        Action::Reset => {
            confirming.set(true);
            set_timeout(
                move || confirming.set(false),
                std::time::Duration::from_millis(CONFIRM_MS),
            );
        }
    };
    let action_name = match action {
        Action::Export => "export",
        Action::Import => "import",
        Action::ClearHistory => "clear-history",
        Action::Reset => "reset",
    };
    view! {
        <div class="set-action">
            <button class="set-btn" class:danger=danger data-action=action_name on:click=run>{label}</button>
            {(action == Action::Import).then(|| view! {
                <input
                    type="file"
                    accept="application/json,.json"
                    hidden
                    node_ref=file_input
                    on:change=move |e| read_chosen_file(&event_target(&e), ctx, saved, error)
                />
            })}
            {move || error.get().map(|m| view! { <p class="import-error" role="alert">{m}</p> })}
        </div>
    }
}

#[component]
fn SettingRow(row: Row) -> impl IntoView {
    let control = match row.kind {
        Kind::Toggle => view! { <Toggle key=row.key label=row.label /> }.into_any(),
        Kind::Seg => view! { <Seg key=row.key label=row.label /> }.into_any(),
        Kind::Select => view! { <Select key=row.key label=row.label /> }.into_any(),
        Kind::Action(a) => view! { <ActionButton action=a /> }.into_any(),
    };
    let danger = matches!(row.kind, Kind::Action(Action::Reset));
    view! {
        <div class="set-row" data-key=row.key>
            <div class="set-text">
                <span class="set-label" style:color=if danger { "var(--red)" } else { "var(--text)" }>{row.label}</span>
                <span class="set-desc">{row.desc}</span>
            </div>
            {control}
        </div>
    }
}

/// One settings section, inside the docs layout.
#[component]
pub fn SettingsPage(#[prop(into)] section: Signal<String>) -> impl IntoView {
    let saved = Saved(RwSignal::new(false));
    provide_context(saved);
    let desc = move || {
        SETTING_SECTIONS
            .iter()
            .find(|s| s.id == section.get())
            .map(|s| s.desc)
            .unwrap_or_default()
    };
    view! {
        <DocShell mode=DocMode::Settings page=section>
            <div class="set-head">
                <div style="display:flex;flex-direction:column;gap:8px;">
                    <h1 class="doc-h1">{move || section.get()}</h1>
                    <p class="set-sub">{desc}</p>
                </div>
                <span class="saved-label" style:color=move || if saved.0.get() { "var(--green-text)" } else { "var(--text-2)" }>
                    <crate::components::icon::Icon id="i-check" size=14 />
                    {move || if saved.0.get() { "Saved" } else { "Changes save automatically" }}
                </span>
            </div>
            <div class="set-card">
                {move || rows(&section.get()).into_iter().map(|r| view! { <SettingRow row=r /> }).collect_view()}
            </div>
        </DocShell>
    }
}
