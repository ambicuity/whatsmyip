// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Small canvas charts ported from `globe.js` (`ip-spark`, `ip-flatmap`, `ip-arcviz`).
//! They draw only the data they are given; with none they show their empty frame.

mod arcviz;
mod flatmap;
mod spark;

pub use arcviz::ArcViz;
pub use flatmap::FlatMap;
pub use spark::{Spark, SparkVariant};

fn is_dark() -> bool {
    let theme = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.get_attribute("data-theme"));
    theme.as_deref() != Some("light")
}

fn cyan(dark: bool) -> &'static str {
    if dark { "0,210,255" } else { "0,180,216" }
}
