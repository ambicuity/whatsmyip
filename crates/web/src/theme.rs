// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings and theme context. The effective theme is written to `<html data-theme>`.

use crate::storage;
use leptos::prelude::*;
use shared::settings::{Settings, ThemePref};
use wasm_bindgen::{JsCast, closure::Closure};

const DARK_QUERY: &str = "(prefers-color-scheme: dark)";

/// The theme actually shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn attr(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

/// Settings (saved on every change) and the resulting theme.
#[derive(Clone, Copy)]
pub struct ThemeCtx {
    pub settings: RwSignal<Settings>,
    pub effective: Memo<Theme>,
}

impl ThemeCtx {
    pub fn pref(&self) -> ThemePref {
        self.settings.with(|s| s.theme)
    }

    pub fn set_pref(&self, theme: ThemePref) {
        let next = Settings {
            theme,
            ..self.settings.get_untracked()
        };
        self.settings.set(next);
    }
}

/// Follows the operating system's dark-mode preference.
fn system_dark() -> RwSignal<bool> {
    let query = web_sys::window().and_then(|w| w.match_media(DARK_QUERY).ok().flatten());
    let dark = RwSignal::new(query.as_ref().is_some_and(|q| q.matches()));
    if let Some(q) = query {
        let on_change = Closure::<dyn Fn(web_sys::MediaQueryListEvent)>::new(
            move |e: web_sys::MediaQueryListEvent| dark.set(e.matches()),
        );
        if q.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref())
            .is_err()
        {
            web_sys::console::warn_1(&"whatsmyip: cannot follow system theme changes".into());
        }
        on_change.forget();
    }
    dark
}

fn set_html_attr(name: &str, value: Option<&str>) {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    let result = match value {
        Some(v) => root.set_attribute(name, v),
        None => root.remove_attribute(name),
    };
    if result.is_err() {
        web_sys::console::warn_1(&format!("whatsmyip: cannot set {name}").into());
    }
}

fn set_html_style(name: &str, value: &str) {
    let root = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(r) = root
        && r.style().set_property(name, value).is_err()
    {
        web_sys::console::warn_1(&format!("whatsmyip: cannot set {name}").into());
    }
}

/// The design's blur for addresses in streamer mode.
const IP_BLUR: &str = "blur(7px)";

/// Mirrors appearance settings onto \`<html>\` as the design does (reduce motion, globe speed,
/// address font), plus density and streamer mode for the tool pages.
fn apply_appearance(s: &Settings) {
    set_html_attr("data-reduce-motion", s.motion.then_some(""));
    set_html_attr("data-globe-speed", Some(&s.speed));
    set_html_attr("data-density", Some(&s.density));
    set_html_attr("data-blur-ip", s.blur_ip.then_some(""));
    // Every IP element's CSS reads `filter: var(--ip-filter, none)`, as in the design.
    set_html_style("--ip-filter", if s.blur_ip { IP_BLUR } else { "none" });
    set_html_style(
        "--ip-font",
        if s.mono {
            "'JetBrains Mono',monospace"
        } else {
            "inherit"
        },
    );
}

/// "Clear data on exit": wipes everything this site stored when the tab is closed.
fn install_clear_on_exit(settings: RwSignal<Settings>) {
    let handle = window_event_listener(leptos::ev::pagehide, move |_| {
        if settings.with_untracked(|s| s.clear_exit) {
            storage::clear_all();
        }
    });
    on_cleanup(move || handle.remove());
}

/// Loads settings, saves them on change, and keeps `data-theme` up to date.
pub fn provide_theme() -> ThemeCtx {
    let settings = RwSignal::new(storage::load_settings());
    let dark = system_dark();
    let effective = Memo::new(move |_| match settings.with(|s| s.theme) {
        ThemePref::Light => Theme::Light,
        ThemePref::Dark => Theme::Dark,
        ThemePref::System if dark.get() => Theme::Dark,
        ThemePref::System => Theme::Light,
    });
    Effect::new(move |_| settings.with(storage::save_settings));
    Effect::new(move |_| set_html_attr("data-theme", Some(effective.get().attr())));
    Effect::new(move |_| settings.with(apply_appearance));
    install_clear_on_exit(settings);
    let ctx = ThemeCtx {
        settings,
        effective,
    };
    provide_context(ctx);
    ctx
}

/// The theme context. Must be called under `provide_theme`.
pub fn use_theme() -> ThemeCtx {
    expect_context::<ThemeCtx>()
}
