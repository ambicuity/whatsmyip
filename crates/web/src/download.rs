// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Saves text as a file through a temporary object URL. Nothing leaves the browser.

use wasm_bindgen::JsCast;

/// Starts a download of `text` named `name`; `None` when the browser refuses.
pub fn save(name: &str, text: &str, mime: &str) -> Option<()> {
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let parts = js_sys::Array::of1(&text.into());
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let a: web_sys::HtmlAnchorElement = web_sys::window()?
        .document()?
        .create_element("a")
        .ok()?
        .dyn_into()
        .ok()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    web_sys::Url::revoke_object_url(&url).ok()
}

/// A JSON download; a refusal is logged.
pub fn json(name: &str, text: &str) {
    if save(name, text, "application/json").is_none() {
        web_sys::console::warn_1(&format!("whatsmyip: could not save {name}").into());
    }
}
