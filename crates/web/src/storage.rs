// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser storage. Every failure (storage disabled, quota) is logged and falls back to defaults.

use shared::settings::{Settings, from_json, to_json};

/// Settings JSON, as in the design.
pub const SETTINGS_KEY: &str = "wmi-settings-v1";
/// Name of the last tool opened, as in the design.
pub const LAST_TOOL_KEY: &str = "wmi-last-tool";

fn warn(msg: &str) {
    web_sys::console::warn_1(&msg.into());
}

fn local() -> Option<web_sys::Storage> {
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    if storage.is_none() {
        warn("whatsmyip: localStorage is unavailable; settings will not persist");
    }
    storage
}

/// Reads a stored string; `None` when absent or storage is unavailable.
pub fn get(key: &str) -> Option<String> {
    local()?.get_item(key).ok().flatten()
}

/// Stores a string; logs a warning when storage refuses it.
pub fn set(key: &str, value: &str) {
    if let Some(s) = local()
        && s.set_item(key, value).is_err()
    {
        warn(&format!("whatsmyip: could not save {key}"));
    }
}

/// Stored settings, or defaults for anything missing or invalid.
pub fn load_settings() -> Settings {
    from_json(&get(SETTINGS_KEY).unwrap_or_default())
}

pub fn save_settings(settings: &Settings) {
    set(SETTINGS_KEY, &to_json(settings));
}

pub fn last_tool() -> Option<String> {
    get(LAST_TOOL_KEY)
}

pub fn set_last_tool(name: &str) {
    set(LAST_TOOL_KEY, name);
}
