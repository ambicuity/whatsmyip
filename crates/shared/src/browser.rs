// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the browser says about itself, as the Browser Information page shows it.
//! Ports the design's `browser()` and its labels.

/// OS, architecture and browser read from the User-Agent and platform strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserFacts {
    pub os: String,
    pub arch: String,
    /// `Chrome or Chromium-based v131.0.0.0`.
    pub browser: String,
    /// `Chrome`, for the "Verified … Client" pill.
    pub short: String,
}

/// The version after `marker` (digits and dots), as the design's `([\d.]+)` captures it.
fn version_after(ua: &str, marker: &str) -> Option<String> {
    let at = ua.find(marker)? + marker.len();
    let v: String = ua[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    (!v.is_empty()).then_some(v)
}

/// Chromium-based browsers that name themselves in the User-Agent: (marker, name, short).
/// Others (Brave, Arc, …) send Chrome's exact string and cannot be told apart from it.
const CHROMIUM_NAMED: [(&str, &str, &str); 4] = [
    ("Edg/", "Microsoft Edge", "Edge"),
    ("OPR/", "Opera", "Opera"),
    ("Vivaldi/", "Vivaldi", "Vivaldi"),
    ("SamsungBrowser/", "Samsung Internet", "Samsung"),
];

fn browser_of(ua: &str) -> (String, &'static str) {
    let named = CHROMIUM_NAMED
        .iter()
        .find_map(|(marker, name, short)| Some((version_after(ua, marker)?, *name, *short)));
    if let Some((v, name, short)) = named {
        return (format!("{name} v{v}"), short);
    }
    if let Some(v) = version_after(ua, "Chrome/") {
        return (format!("Chrome or Chromium-based v{v}"), "Chrome");
    }
    if let Some(v) = version_after(ua, "Firefox/") {
        return (format!("Firefox v{v}"), "Firefox");
    }
    match version_after(ua, "Version/") {
        Some(v) if ua[ua.find("Version/").unwrap_or(0)..].contains("Safari") => {
            (format!("Safari v{v}"), "Safari")
        }
        _ => ("Unknown".to_string(), "Browser"),
    }
}

/// OS from the User-Agent. iPhone/iPad are tested before "Mac OS X", which their UA also
/// contains ("like Mac OS X"); the design tests Mac first and calls iPhones macOS.
fn os_of(ua: &str) -> &'static str {
    let tests: [(&[&str], &str); 5] = [
        (&["iPhone", "iPad"], "iOS"),
        (&["Mac OS X"], "macOS"),
        (&["Windows NT"], "Windows"),
        (&["Android"], "Android"),
        (&["Linux"], "Linux"),
    ];
    tests
        .iter()
        .find(|(needles, _)| needles.iter().any(|n| ua.contains(n)))
        .map_or("Unknown", |(_, os)| os)
}

fn arch_of(ua: &str, platform: &str) -> String {
    let both = format!("{ua}{platform}").to_ascii_lowercase();
    let lower = ua.to_ascii_lowercase();
    if both.contains("arm") || both.contains("aarch") {
        "ARM64".to_string()
    } else if platform.contains("Mac") || ua.contains("Mac OS X") {
        // Apple Silicon Macs report `MacIntel` and "Intel Mac OS X" too.
        "not available".to_string()
    } else if ["win64", "x86_64", "x64", "amd64"]
        .iter()
        .any(|k| lower.contains(k))
    {
        "x86-64".to_string()
    } else if platform.is_empty() {
        "Unknown".to_string()
    } else {
        platform.to_string()
    }
}

pub fn facts(ua: &str, platform: &str) -> BrowserFacts {
    let (browser, short) = browser_of(ua);
    BrowserFacts {
        os: os_of(ua).to_string(),
        arch: arch_of(ua, platform),
        browser,
        short: short.to_string(),
    }
}

/// Whether the User-Agent string agrees with the browser's client hints: same platform, and
/// a brand that names the same browser (Chromium-based browsers may list only "Chromium").
pub fn ua_match(ua: &str, ch_platform: &str, brands: &[String]) -> bool {
    let f = facts(ua, "");
    let platform_ok = f.os == ch_platform
        || (ch_platform.ends_with("OS") && ch_platform.contains("Chrom") && ua.contains("CrOS"));
    let brand_ok = brands
        .iter()
        .any(|b| b.contains(&f.short) || (ua.contains("Chrome/") && b == "Chromium"));
    platform_ok && brand_ok
}

/// `2x (Retina)`, `1x`, `1.5x`.
pub fn dpr_label(dpr: f64) -> String {
    let retina = if dpr >= 2.0 { " (Retina)" } else { "" };
    format!("{dpr}x{retina}")
}

pub fn touch_label(points: u32) -> String {
    if points > 0 {
        format!("Yes ({points} points)")
    } else {
        "No (Mouse/Trackpad)".to_string()
    }
}

pub fn orientation(w: u32, h: u32) -> &'static str {
    if w >= h { "Landscape" } else { "Portrait" }
}

/// `Enabled / Available`: cookies, then localStorage.
pub fn storage_label(cookies: bool, storage: bool) -> String {
    let c = if cookies { "Enabled" } else { "Disabled" };
    let s = if storage { "Available" } else { "Blocked" };
    format!("{c} / {s}")
}

/// The Accept-Language a browser would send for `langs`, with the design's q-values.
pub fn accept_language(langs: &[String]) -> String {
    langs
        .iter()
        .enumerate()
        .map(|(i, l)| match i {
            0 => l.clone(),
            _ => format!("{l};q={:.1}", (1.0 - i as f64 * 0.1).max(0.1)),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Protocol label and ALPN id from `nextHopProtocol`; `None` when the browser gives none.
pub fn protocol_label(next_hop: &str) -> Option<(&'static str, String)> {
    let label = match next_hop {
        "" => return None,
        "h3" => "HTTP/3 (QUIC)",
        "h2" => "HTTP/2",
        "http/1.1" => "HTTP/1.1",
        _ => "Other",
    };
    Some((label, next_hop.to_string()))
}

/// `sec-ch-ua` → `Sec-Ch-Ua`.
pub fn title_case_header(name: &str) -> String {
    name.split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or(String::new(), |c| {
                c.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase()
            })
        })
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.2903.70";
    const CHROME_MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15";
    const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";
    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
    const ANDROID: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

    fn brands(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ua_match_agrees_with_client_hints() {
        assert!(ua_match(
            CHROME_MAC,
            "macOS",
            &brands(&["Google Chrome", "Chromium"])
        ));
        assert!(ua_match(
            EDGE,
            "Windows",
            &brands(&["Microsoft Edge", "Chromium"])
        ));
        assert!(ua_match(
            CHROME_MAC,
            "macOS",
            &brands(&["Brave", "Chromium"])
        ));
        assert!(ua_match(ANDROID, "Android", &brands(&["Google Chrome"])));
    }

    #[test]
    fn ua_match_flags_spoofed_strings() {
        assert!(!ua_match(
            CHROME_MAC,
            "Windows",
            &brands(&["Google Chrome"])
        ));
        assert!(!ua_match(FIREFOX, "Linux", &brands(&["Google Chrome"])));
        assert!(!ua_match(EDGE, "Windows", &brands(&[])));
        assert!(ua_match(
            "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) Chrome/131.0.0.0 Safari/537.36",
            "Chrome OS",
            &brands(&["Google Chrome"])
        ));
    }

    #[test]
    fn ua_matches_design_order() {
        let e = facts(EDGE, "Win32");
        assert_eq!(e.browser, "Microsoft Edge v131.0.2903.70");
        assert_eq!((e.short.as_str(), e.os.as_str()), ("Edge", "Windows"));
        assert_eq!(e.arch, "x86-64");
        let c = facts(CHROME_MAC, "MacIntel");
        // Brave, Arc and others send Chrome's exact User-Agent.
        assert_eq!(c.browser, "Chrome or Chromium-based v131.0.0.0");
        // Apple Silicon Macs also report MacIntel and "Intel Mac OS X".
        assert_eq!((c.os.as_str(), c.arch.as_str()), ("macOS", "not available"));
        assert_eq!(facts(SAFARI, "MacIntel").arch, "not available");
        let s = facts(SAFARI, "MacIntel");
        assert_eq!(
            (s.browser.as_str(), s.short.as_str()),
            ("Safari v18.1", "Safari")
        );
        let f = facts(FIREFOX, "Linux x86_64");
        assert_eq!(f.browser, "Firefox v133.0");
        assert_eq!((f.os.as_str(), f.arch.as_str()), ("Linux", "x86-64"));
        let u = facts("curl/8.0", "");
        assert_eq!(
            (
                u.browser.as_str(),
                u.short.as_str(),
                u.os.as_str(),
                u.arch.as_str()
            ),
            ("Unknown", "Browser", "Unknown", "Unknown")
        );
    }

    #[test]
    fn chromium_browsers_named_only_when_the_ua_says_so() {
        let ua = |tail: &str| format!("{CHROME_MAC} {tail}");
        assert_eq!(
            facts(&ua("OPR/115.0.0.0"), "MacIntel").browser,
            "Opera v115.0.0.0"
        );
        assert_eq!(
            facts(&ua("Vivaldi/7.0.3495.18"), "MacIntel").browser,
            "Vivaldi v7.0.3495.18"
        );
        let samsung = ANDROID.replace("Chrome/", "SamsungBrowser/27.0 Chrome/");
        assert_eq!(
            facts(&samsung, "Linux armv81").browser,
            "Samsung Internet v27.0"
        );
        assert_eq!(
            facts(ANDROID, "").browser,
            "Chrome or Chromium-based v131.0.0.0"
        );
    }

    #[test]
    fn mobile_os_is_not_desktop() {
        assert_eq!(facts(IPHONE, "iPhone").os, "iOS");
        let a = facts(ANDROID, "Linux armv81");
        assert_eq!((a.os.as_str(), a.arch.as_str()), ("Android", "ARM64"));
    }

    #[test]
    fn labels_format() {
        assert_eq!(dpr_label(2.0), "2x (Retina)");
        assert_eq!(dpr_label(1.0), "1x");
        assert_eq!(dpr_label(1.5), "1.5x");
        assert_eq!(touch_label(5), "Yes (5 points)");
        assert_eq!(touch_label(0), "No (Mouse/Trackpad)");
        assert_eq!(orientation(1440, 900), "Landscape");
        assert_eq!(orientation(390, 844), "Portrait");
        assert_eq!(storage_label(true, false), "Enabled / Blocked");
        assert_eq!(storage_label(false, true), "Disabled / Available");
        let langs = ["en-GB".to_string(), "en".to_string(), "fr".to_string()];
        assert_eq!(accept_language(&langs), "en-GB,en;q=0.9,fr;q=0.8");
        assert_eq!(accept_language(&[]), "");
        assert_eq!(
            title_case_header("sec-ch-ua-platform"),
            "Sec-Ch-Ua-Platform"
        );
        assert_eq!(title_case_header("host"), "Host");
    }

    #[test]
    fn protocol_labels() {
        assert_eq!(
            protocol_label("h3"),
            Some(("HTTP/3 (QUIC)", "h3".to_string()))
        );
        assert_eq!(protocol_label("h2"), Some(("HTTP/2", "h2".to_string())));
        assert_eq!(
            protocol_label("http/1.1"),
            Some(("HTTP/1.1", "http/1.1".to_string()))
        );
        assert_eq!(protocol_label(""), None);
        assert_eq!(
            protocol_label("spdy/3"),
            Some(("Other", "spdy/3".to_string()))
        );
    }
}
