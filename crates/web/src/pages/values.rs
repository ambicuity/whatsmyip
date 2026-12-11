// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! How live values read on Home and Your IP Info: measured values, "Looking up…" while
//! loading, and "not available" for anything not measured in this visit.

use crate::components::search::PendingInput;
use crate::router::navigate;
use crate::storage;
use crate::visitor::Load;
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::results::LeakResult;
use shared::route::Route;
use shared::webrtc::{Exposure, exposure};
use std::time::Duration;

/// Shown for anything this visit could not measure or look up.
pub const NA: &str = "not available";
/// Shown while `/api/ip` is loading.
pub const LOOKING: &str = "Looking up…";
/// The command shown in the CLI cards.
pub const CLI: &str = "curl whatsmyip.riteshrana.engineer";
/// How long a copy button reads COPIED, as in the design.
const COPIED_MS: u64 = 1500;

/// The text for one field of the visitor's data.
pub fn field(info: &Load<IpInfo>, pick: impl Fn(&IpInfo) -> Option<String>) -> String {
    match info {
        Load::Loading => LOOKING.to_string(),
        Load::Ready(i) => pick(i).unwrap_or_else(|| NA.to_string()),
        Load::Failed(_) => NA.to_string(),
    }
}

/// Copies `text` and marks `key` as copied for a moment.
pub fn copy_flash(text: &str, key: &'static str, copied: RwSignal<Option<&'static str>>) {
    if let Some(w) = web_sys::window() {
        // Not awaited: the label changes at once and resets itself.
        let _pending = w.navigator().clipboard().write_text(text);
    }
    copied.set(Some(key));
    set_timeout(
        move || {
            // The page may be gone by now; a disposed signal reads as `None`.
            if copied.try_get_untracked().flatten() == Some(key) {
                copied.set(None);
            }
        },
        Duration::from_millis(COPIED_MS),
    );
}

/// Takes the input the search handed to `tool`, once; other tools' input is left alone.
pub fn pending_for(tool: &str) -> Option<String> {
    let pending = use_context::<PendingInput>()?.0;
    let input = pending
        .get_untracked()
        .filter(|(t, _)| t == tool)
        .map(|(_, i)| i)?;
    pending.set(None);
    Some(input)
}

/// Opens a tool, handing it `input` when given.
pub fn open_tool(name: &str, input: Option<String>) {
    if let Some(pending) = use_context::<PendingInput>() {
        pending.0.set(input.map(|i| (name.to_string(), i)));
    }
    storage::set_last_tool(name);
    navigate(&Route::Tool(name.to_string()));
}

/// Numbers a tool's requests so only the newest answer is shown: an older, slower answer
/// arriving later is dropped.
#[derive(Clone, Copy)]
pub struct Latest(RwSignal<u64>);

impl Latest {
    pub fn new() -> Self {
        Self(RwSignal::new(0))
    }

    /// Starts a new request (or a local result) and returns its number.
    pub fn next(&self) -> u64 {
        let n = self.0.get_untracked() + 1;
        self.0.set(n);
        n
    }

    /// Whether `n` is still the newest; false once the page is gone.
    pub fn is(&self, n: u64) -> bool {
        self.0.try_get_untracked() == Some(n)
    }
}

impl Default for Latest {
    fn default() -> Self {
        Self::new()
    }
}

/// `16777214` → `16,777,214`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Mbps with no decimals from 100 up, one below.
pub fn mbps(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0} Mbps")
    } else {
        format!("{v:.1} Mbps")
    }
}

/// DNS leak result: `Safe`, `Leaking`, or not available before the test ran.
pub fn dns_text(leak: Option<&LeakResult>) -> &'static str {
    match leak.and_then(|l| l.dns_leaks) {
        None => NA,
        Some(0) => "Safe",
        Some(_) => "Leaking",
    }
}

/// WebRTC result: `Secure`, `Local IP exposed`, `Leaking`, or not available before the
/// test ran.
pub fn webrtc_text(leak: Option<&LeakResult>) -> &'static str {
    match leak.and_then(exposure) {
        None => NA,
        Some(Exposure::Hidden) => "Secure",
        Some(Exposure::LocalIp) => "Local IP exposed",
        Some(Exposure::PublicIp) => "Leaking",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thousands_groups_digits() {
        assert_eq!(super::thousands(0), "0");
        assert_eq!(super::thousands(254), "254");
        assert_eq!(super::thousands(16_777_214), "16,777,214");
        assert_eq!(super::thousands(4_294_967_294), "4,294,967,294");
    }

    use super::*;

    fn leak(webrtc: bool, dns: Option<usize>) -> LeakResult {
        LeakResult {
            webrtc_leak: Some(webrtc),
            local_ip: None,
            dns_servers: None,
            dns_leaks: dns,
        }
    }

    #[test]
    fn field_reads_loading_ready_and_failed() {
        let ip = |i: &IpInfo| Some(i.ip.clone());
        assert_eq!(field(&Load::Loading, ip), LOOKING);
        assert_eq!(field(&Load::Failed("x".into()), ip), NA);
        let ready = Load::Ready(IpInfo::new("198.51.100.7".into()));
        assert_eq!(field(&ready, ip), "198.51.100.7");
        assert_eq!(field(&ready, |i| i.city.clone()), NA);
    }

    #[test]
    fn leak_texts_only_from_results() {
        assert_eq!(dns_text(None), NA);
        assert_eq!(webrtc_text(None), NA);
        assert_eq!(dns_text(Some(&leak(false, None))), NA);
        assert_eq!(dns_text(Some(&leak(false, Some(0)))), "Safe");
        assert_eq!(dns_text(Some(&leak(false, Some(2)))), "Leaking");
        assert_eq!(webrtc_text(Some(&leak(false, None))), "Secure");
        assert_eq!(webrtc_text(Some(&leak(true, None))), "Leaking");
        let local = LeakResult {
            local_ip: Some("192.168.254.56".into()),
            ..leak(false, None)
        };
        assert_eq!(webrtc_text(Some(&local)), "Local IP exposed");
    }

    #[test]
    fn mbps_rounds_like_tools() {
        assert_eq!(mbps(942.4), "942 Mbps");
        assert_eq!(mbps(48.26), "48.3 Mbps");
    }
}
