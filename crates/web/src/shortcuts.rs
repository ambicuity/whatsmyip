// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Keyboard shortcuts from the design's Keyboard Shortcuts page. Ignored while typing.

use crate::components::report::{ReportCtx, use_report};
use crate::pages::dashboard::DrawerCtx;
use crate::router::navigate;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use shared::route::Route;
use shared::settings::{Settings, ThemePref};
use wasm_bindgen::JsCast;

/// How long the `g` prefix waits for its second key, in milliseconds (design value).
const CHORD_MS: f64 = 1200.0;

fn is_typing() -> bool {
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    active.is_some_and(|el| {
        matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
            || el
                .dyn_ref::<web_sys::HtmlElement>()
                .is_some_and(|h| h.is_content_editable())
    })
}

/// Focuses the header's tool search.
pub fn focus_search() {
    let input = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector("header input[type='search']")
                .ok()
                .flatten()
        })
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(i) = input
        && i.focus().is_err()
    {
        web_sys::console::warn_1(&"whatsmyip: cannot focus search".into());
    }
}

fn chord_target(key: &str) -> Option<Route> {
    match key {
        "h" => Some(Route::Home),
        "d" => Some(Route::Dashboard),
        "o" => Some(Route::Docs("About".into())),
        "s" => Some(Route::Settings("General".into())),
        "n" => Some(Route::Tool("Snapshot History".into())),
        _ => None,
    }
}

fn next_theme(current: ThemePref) -> ThemePref {
    match current {
        ThemePref::Light => ThemePref::Dark,
        ThemePref::Dark => ThemePref::System,
        ThemePref::System => ThemePref::Light,
    }
}

/// Runs one non-chord shortcut; returns true when the key was handled.
fn single_key(
    key: &str,
    theme: ThemeCtx,
    drawer: RwSignal<bool>,
    report: Option<ReportCtx>,
) -> bool {
    match key {
        "r" => match report {
            Some(r) => r.open(),
            None => return false,
        },
        "?" => navigate(&Route::Docs("Keyboard Shortcuts".into())),
        "/" => focus_search(),
        "t" => theme.set_pref(next_theme(theme.pref())),
        "b" => {
            let s = theme.settings.get_untracked();
            theme.settings.set(Settings {
                blur_ip: !s.blur_ip,
                ..s
            });
        }
        "Escape" => drawer.set(false),
        _ => return false,
    }
    true
}

/// Listens for shortcuts on the window for the life of the current owner.
pub fn install(theme: ThemeCtx) {
    let drawer = expect_context::<DrawerCtx>().0;
    let report = use_report();
    let g_pressed_at = StoredValue::new(None::<f64>);
    let handle = window_event_listener(leptos::ev::keydown, move |e| {
        if is_typing() || e.meta_key() || e.ctrl_key() || e.alt_key() {
            return;
        }
        let key = e.key();
        let now = js_sys::Date::now();
        let in_chord = g_pressed_at
            .get_value()
            .is_some_and(|at| now - at < CHORD_MS);
        if in_chord {
            g_pressed_at.set_value(None);
            if let Some(route) = chord_target(&key) {
                e.prevent_default();
                navigate(&route);
            }
            return;
        }
        if key == "g" {
            g_pressed_at.set_value(Some(now));
        } else if single_key(&key, theme, drawer, report) && key != "Escape" {
            e.prevent_default();
        }
    });
    on_cleanup(move || handle.remove());
}
