// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Visitor settings stored in the browser under `wmi-settings-v1`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Theme the visitor picked. `System` follows the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    Light,
    Dark,
    #[default]
    System,
}

/// Allowed values for each choice setting, keyed by its JSON name. Options come from
/// `settingsRows` in `Docs.dc.html`, minus choices with no backing feature.
pub const CHOICES: [(&str, &[&str]); 14] = [
    ("theme", &["light", "dark", "system"]),
    ("start", &["Home", "Dashboard", "Last used tool"]),
    ("units", &["Metric", "Imperial"]),
    ("clock", &["12h", "24h"]),
    (
        "interval",
        &["30 seconds", "1 minute", "5 minutes", "15 minutes"],
    ),
    ("density", &["Comfortable", "Compact"]),
    ("layer", &["Dot Matrix", "Satellite"]),
    ("speed", &["Slow", "Normal", "Fast"]),
    ("quality", &["Low", "Balanced", "High"]),
    ("expire", &["24 hours", "7 days", "30 days"]),
    ("proto", &["IPv4", "IPv6", "Dual-stack"]),
    ("duration", &["10 seconds", "15 seconds", "30 seconds"]),
    // MTR rounds: one per second, so 50 is the most that fits the 60 s trace limit.
    ("packets", &["10", "50"]),
    (
        "resolver",
        &[
            "Cloudflare 1.1.1.1",
            "Google 8.8.8.8",
            "Quad9 9.9.9.9",
            "System default",
        ],
    ),
];

/// Every setting the site keeps. JSON keys use the design's names (`blurIp`, `maskV6`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: ThemePref,
    pub start: String,
    pub units: String,
    pub clock: String,
    pub auto_refresh: bool,
    pub interval: String,
    pub density: String,
    pub mono: bool,
    pub blur_ip: bool,
    pub motion: bool,
    pub rotate: bool,
    pub layer: String,
    pub arcs: bool,
    pub ping: bool,
    pub speed: String,
    pub quality: String,
    pub history: bool,
    pub expire: String,
    pub mask_v6: bool,
    pub clear_exit: bool,
    pub proto: String,
    pub duration: String,
    pub packets: String,
    pub resolver: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemePref::System,
            start: "Home".into(),
            units: "Metric".into(),
            clock: "24h".into(),
            auto_refresh: true,
            interval: "1 minute".into(),
            density: "Comfortable".into(),
            mono: true,
            blur_ip: false,
            motion: false,
            rotate: true,
            layer: "Dot Matrix".into(),
            arcs: true,
            ping: true,
            speed: "Normal".into(),
            quality: "Balanced".into(),
            history: true,
            expire: "30 days".into(),
            mask_v6: false,
            clear_exit: false,
            proto: "Dual-stack".into(),
            duration: "15 seconds".into(),
            packets: "10".into(),
            resolver: "Cloudflare 1.1.1.1".into(),
        }
    }
}

/// True when `value` may be stored under `key`: right JSON type and, for choices, a listed option.
fn is_valid(key: &str, value: &Value, default: &Value) -> bool {
    match (value, default) {
        (Value::Bool(_), Value::Bool(_)) => true,
        (Value::String(s), Value::String(_)) => CHOICES
            .iter()
            .find(|(k, _)| *k == key)
            .is_none_or(|(_, opts)| opts.contains(&s.as_str())),
        _ => false,
    }
}

/// Applies every valid field of the JSON object `text` on top of `base`; other fields keep
/// their `base` value. `None` when `text` is not a JSON object.
pub fn merge_json(base: &Settings, text: &str) -> Option<Settings> {
    let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(text) else {
        return None;
    };
    let Ok(Value::Object(current)) = serde_json::to_value(base) else {
        return None;
    };
    let merged: Map<String, Value> = current
        .into_iter()
        .map(|(key, old)| {
            let value = stored
                .get(&key)
                .filter(|v| is_valid(&key, v, &old))
                .cloned();
            (key, value.unwrap_or(old))
        })
        .collect();
    serde_json::from_value(Value::Object(merged)).ok()
}

/// One setting's value, addressed by its stored (camelCase) key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Bool(bool),
    Text(String),
}

/// The value stored under `key`, or `None` for an unknown key.
pub fn field(settings: &Settings, key: &str) -> Option<Field> {
    match serde_json::to_value(settings).ok()?.get(key)? {
        Value::Bool(b) => Some(Field::Bool(*b)),
        Value::String(t) => Some(Field::Text(t.clone())),
        _ => None,
    }
}

/// `settings` with `key` set to `value`; an unknown key or invalid value changes nothing.
pub fn with_field(settings: &Settings, key: &str, value: Field) -> Settings {
    let value = match value {
        Field::Bool(b) => Value::Bool(b),
        Field::Text(t) => Value::String(t),
    };
    let patch = Value::Object(Map::from_iter([(key.to_string(), value)])).to_string();
    merge_json(settings, &patch).unwrap_or_else(|| settings.clone())
}

/// Reads stored settings. Never fails: a missing or invalid field takes its default,
/// unknown keys are dropped, and anything that is not a JSON object gives all defaults.
pub fn from_json(text: &str) -> Settings {
    let defaults = Settings::default();
    merge_json(&defaults, text).unwrap_or(defaults)
}

/// Settings as the JSON stored under `wmi-settings-v1`.
pub fn to_json(settings: &Settings) -> String {
    serde_json::to_string(settings).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_invalid_json_gives_defaults() {
        assert_eq!(from_json(""), Settings::default());
        assert_eq!(from_json("not json"), Settings::default());
        assert_eq!(from_json("[1,2]"), Settings::default());
    }

    #[test]
    fn defaults_match_the_design() {
        let s = Settings::default();
        assert_eq!(s.theme, ThemePref::System);
        assert_eq!(s.start, "Home");
        assert!(s.auto_refresh && s.mono && s.rotate && s.arcs && s.ping && s.history);
        assert!(!s.blur_ip && !s.motion && !s.mask_v6 && !s.clear_exit);
        assert_eq!(s.packets, "10");
        assert_eq!(s.expire, "30 days");
        assert_eq!(s.resolver, "Cloudflare 1.1.1.1");
    }

    #[test]
    fn bad_field_falls_back_and_good_fields_are_kept() {
        let s = from_json(r#"{"mono":false,"blurIp":"yes","density":"Compact"}"#);
        assert!(!s.mono);
        assert!(!s.blur_ip);
        assert_eq!(s.density, "Compact");
    }

    #[test]
    fn value_outside_the_options_falls_back() {
        assert_eq!(from_json(r#"{"expire":"Never"}"#).expire, "30 days");
        assert_eq!(from_json(r#"{"packets":"500"}"#).packets, "10");
        // 100 rounds cannot finish within the server's 60 s trace limit.
        assert_eq!(from_json(r#"{"packets":"100"}"#).packets, "10");
        assert_eq!(from_json(r#"{"packets":"50"}"#).packets, "50");
        assert_eq!(from_json(r#"{"theme":"purple"}"#).theme, ThemePref::System);
    }

    #[test]
    fn removed_keys_are_ignored_and_not_written() {
        let s = from_json(
            r#"{"webhook":"https://x.test","telemetry":true,"lang":"Deutsch","theme":"light"}"#,
        );
        assert_eq!(s.theme, ThemePref::Light);
        let out = to_json(&s);
        for key in ["webhook", "telemetry", "lang", "email", "server", "format"] {
            assert!(!out.contains(&format!("\"{key}\"")), "{key}");
        }
    }

    #[test]
    fn json_uses_the_design_key_names() {
        let out = to_json(&Settings::default());
        for key in ["autoRefresh", "blurIp", "maskV6", "clearExit"] {
            assert!(out.contains(&format!("\"{key}\"")), "{key}");
        }
    }

    #[test]
    fn round_trip_keeps_every_value() {
        let s = Settings {
            theme: ThemePref::Dark,
            units: "Imperial".into(),
            motion: true,
            packets: "50".into(),
            ..Settings::default()
        };
        assert_eq!(from_json(&to_json(&s)), s);
    }

    #[test]
    fn every_default_is_one_of_its_options() {
        let v = serde_json::to_value(Settings::default()).unwrap();
        for (key, opts) in CHOICES {
            let val = v[key].as_str().unwrap();
            assert!(opts.contains(&val), "{key}={val}");
        }
    }

    #[test]
    fn import_applies_valid_fields_over_current_settings() {
        let current = Settings {
            units: "Imperial".into(),
            motion: true,
            ..Settings::default()
        };
        let merged = merge_json(&current, r#"{"mono":false,"density":"Nope"}"#).unwrap();
        assert!(!merged.mono);
        assert_eq!(merged.units, "Imperial");
        assert!(merged.motion);
        assert_eq!(merged.density, current.density);
    }

    #[test]
    fn import_rejects_text_that_is_not_a_json_object() {
        let current = Settings::default();
        assert!(merge_json(&current, "not json").is_none());
        assert!(merge_json(&current, "[1]").is_none());
    }

    #[test]
    fn field_reads_toggles_and_choices_by_stored_key() {
        let s = Settings::default();
        assert_eq!(field(&s, "rotate"), Some(Field::Bool(true)));
        assert_eq!(field(&s, "packets"), Some(Field::Text("10".into())));
        assert_eq!(field(&s, "theme"), Some(Field::Text("system".into())));
        assert_eq!(field(&s, "nope"), None);
    }

    #[test]
    fn with_field_changes_one_value_and_ignores_invalid_ones() {
        let s = Settings::default();
        assert!(with_field(&s, "motion", Field::Bool(true)).motion);
        assert_eq!(
            with_field(&s, "density", Field::Text("Compact".into())).density,
            "Compact"
        );
        assert_eq!(
            with_field(&s, "theme", Field::Text("dark".into())).theme,
            ThemePref::Dark
        );
        assert_eq!(with_field(&s, "density", Field::Text("Huge".into())), s);
        assert_eq!(with_field(&s, "motion", Field::Text("yes".into())), s);
    }
}
