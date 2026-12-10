// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "INVISIBILITY TEST": the score, its badge, and the six signals it counts. Under them, not
//! scored, the network type the API reports: Tor exit, hosting or VPN network, or an
//! ordinary ISP. We never claim to detect a VPN.

use super::signals::Audit;
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;
use shared::privacy::{self, Reading, SIGNALS, Signal as Sig, Tone, network_type};

const FORMULA: &str = "Score = signals hidden ÷ signals measured (needs 3 or more)";

fn row_label(s: Sig) -> &'static str {
    match s {
        Sig::Webrtc => "WebRTC Address Exposure:",
        Sig::Timezone => "Time Zone vs IP Location:",
        Sig::DntGpc => "Do Not Track / GPC:",
        Sig::Canvas => "Canvas Readback:",
        Sig::Audio => "Audio Output:",
        Sig::Trackers => "Tracker Requests:",
    }
}

fn reading_text(r: Reading) -> &'static str {
    match r {
        Reading::Hidden => "Hidden",
        Reading::Exposed => "Exposed",
        Reading::Unmeasured => "not tested",
    }
}

fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Blue => "sc-badge blue",
        Tone::Amber => "sc-badge amber",
        Tone::Red => "sc-badge red",
        Tone::Neutral => "sc-badge",
    }
}

/// "Network type:" from the visitor's `privacy`; not available until the API answered.
fn network_row() -> impl IntoView {
    let ctx = use_context::<VisitorCtx>();
    let value = move || {
        ctx.and_then(|c| {
            c.info.with(|l| match l {
                Load::Ready(i) => network_type(i.privacy.as_ref()),
                _ => None,
            })
        })
    };
    view! {
        <div class="sc-irow" data-part="network-type">
            <span class="sc-label">"Network type:"</span>
            <span class="sc-text" class:na=move || value().is_none()>{move || value().unwrap_or(NA)}</span>
        </div>
    }
}

pub fn invisibility_card(audit: Audit, active: Signal<bool>) -> impl IntoView {
    let badge = move || privacy::stealth_badge(audit.score.get());
    let score = move || {
        audit
            .score
            .get()
            .map_or_else(|| NA.to_string(), |s| format!("{s}%"))
    };
    let width = move || format!("{}%", audit.score.get().unwrap_or(0));
    let rows = SIGNALS
        .iter()
        .map(|&s| {
            let r = move || audit.signals.get().get(s);
            view! {
                <div class="sc-irow">
                    <span class="sc-label">{row_label(s)}</span>
                    <span class="sc-text" class:na=move || r() == Reading::Unmeasured>{move || reading_text(r())}</span>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="sc-card sc-pad g6" class:active=move || active.get() data-part="invisibility">
            <span class="sc-title"><Icon id="i-eye" size=17 style="color:var(--text-2);" />"INVISIBILITY TEST"</span>
            <span class=move || tone_class(badge().1)><Icon id="icon-shield" size=13 />{move || badge().0}</span>
            <div class="sc-score">"Invisibility Score:"<span class="sc-score-v">{score}</span></div>
            <div class="sc-track"><div class="sc-fill" style:width=width></div></div>
            <div class="sc-irows">{rows}{network_row()}</div>
            <span class="sc-note">{FORMULA}</span>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn text_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                text_files(&path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// We report a hosting network or a Tor exit; we never claim to detect a VPN.
    #[test]
    fn no_vpn_detection_claim_anywhere_in_the_web_crate() {
        let forbidden = ["vpn", "detected"].join(" ");
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for dir in ["src", "tests", "style", "public", "assets"] {
            text_files(&root.join(dir), &mut files);
        }
        files.push(root.join("index.html"));
        assert!(files.len() > 50, "{}", files.len());
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else {
                continue;
            };
            assert!(
                !text.to_lowercase().contains(&forbidden),
                "{} says it",
                f.display()
            );
        }
    }
}
