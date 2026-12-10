// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hash routes used by the site: `#/dashboard`, `#/tool/<name>`, `#/docs/<page>`, `#/settings/<section>`.

use crate::catalogue::{is_doc, is_setting, is_tool};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

/// Characters `encodeURIComponent` leaves alone, so hashes match the design's links.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

const DEFAULT_DOC: &str = "About";
const DEFAULT_SETTING: &str = "General";

/// A page of the site, read from or written to `location.hash`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Dashboard,
    Tool(String),
    Docs(String),
    Settings(String),
    /// A shared report, by its share-link id (`/r/{id}` redirects here).
    Report(String),
    /// Unknown path, kept (with a leading `/`) so the Not Found page can show it.
    NotFound(String),
}

/// Reads a `location.hash` value. Never fails: anything unknown is `NotFound`.
pub fn parse(hash: &str) -> Route {
    let path = hash.trim_start_matches('#').trim_start_matches('/');
    let not_found = || Route::NotFound(format!("/{path}"));
    let (head, rest) = path.split_once('/').unwrap_or((path, ""));
    let Ok(name) = percent_decode_str(rest).decode_utf8() else {
        return not_found();
    };
    let name = name.into_owned();
    match (head, name.as_str()) {
        ("" | "home", "") => Route::Home,
        ("dashboard", "") => Route::Dashboard,
        ("docs", "") => Route::Docs(DEFAULT_DOC.into()),
        ("settings", "") => Route::Settings(DEFAULT_SETTING.into()),
        ("tool", n) if is_tool(n) => Route::Tool(name),
        ("docs", n) if is_doc(n) => Route::Docs(name),
        ("settings", n) if is_setting(n) => Route::Settings(name),
        ("r", n) => crate::report::parse_id(n).map_or_else(not_found, Route::Report),
        _ => not_found(),
    }
}

/// Paths that serve the app itself; anything else came through `404.html`.
pub const APP_PATHS: [&str; 4] = ["", "/", "/index.html", "/404.html"];

/// Route for a full location: an unknown path (served by `404.html`) is `NotFound`,
/// otherwise the hash decides.
pub fn from_location(pathname: &str, hash: &str) -> Route {
    if APP_PATHS.contains(&pathname) {
        parse(hash)
    } else {
        Route::NotFound(pathname.to_string())
    }
}

/// The `location.hash` value for a route.
pub fn to_hash(route: &Route) -> String {
    let enc = |s: &str| utf8_percent_encode(s, COMPONENT).to_string();
    match route {
        Route::Home => "#/".into(),
        Route::Dashboard => "#/dashboard".into(),
        Route::Tool(n) => format!("#/tool/{}", enc(n)),
        Route::Docs(n) => format!("#/docs/{}", enc(n)),
        Route::Settings(n) => format!("#/settings/{}", enc(n)),
        Route::Report(id) => format!("#/r/{}", enc(id)),
        Route::NotFound(p) => format!("#{p}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{DOC_GROUPS, DOC_TOOL_GROUPS, SETTING_SECTIONS, TOOL_GROUPS};

    #[test]
    fn empty_and_home_hashes_are_home() {
        for h in ["", "#", "#/", "#/home", "#home"] {
            assert_eq!(parse(h), Route::Home, "{h}");
        }
    }

    #[test]
    fn dashboard_and_defaults() {
        assert_eq!(parse("#/dashboard"), Route::Dashboard);
        assert_eq!(parse("#/docs"), Route::Docs("About".into()));
        assert_eq!(parse("#/settings"), Route::Settings("General".into()));
    }

    #[test]
    fn encoded_tool_name_is_decoded() {
        assert_eq!(
            parse("#/tool/Speed%20Test"),
            Route::Tool("Speed Test".into())
        );
        assert_eq!(
            parse("#/tool/Rule%20%2F%20Routing%20Test"),
            Route::Tool("Rule / Routing Test".into())
        );
    }

    #[test]
    fn unknown_names_and_paths_are_not_found() {
        assert_eq!(parse("#/tool/Nope"), Route::NotFound("/tool/Nope".into()));
        assert_eq!(parse("#/docs/nope"), Route::NotFound("/docs/nope".into()));
        assert_eq!(parse("#/xyz"), Route::NotFound("/xyz".into()));
        assert_eq!(parse("#/tool"), Route::NotFound("/tool".into()));
    }

    #[test]
    fn share_links_route_to_the_viewer() {
        assert_eq!(parse("#/r/aZ09bY18cX"), Route::Report("aZ09bY18cX".into()));
        assert_eq!(
            to_hash(&Route::Report("aZ09bY18cX".into())),
            "#/r/aZ09bY18cX"
        );
        for bad in ["#/r/short", "#/r/aZ09bY18c%3C", "#/r/", "#/r"] {
            assert!(matches!(parse(bad), Route::NotFound(_)), "{bad}");
        }
    }

    #[test]
    fn invalid_utf8_is_not_found() {
        assert!(matches!(parse("#/tool/%E0%A4"), Route::NotFound(_)));
    }

    #[test]
    fn to_hash_encodes_like_encode_uri_component() {
        assert_eq!(
            to_hash(&Route::Tool("Speed Test".into())),
            "#/tool/Speed%20Test"
        );
        assert_eq!(
            to_hash(&Route::Tool("MTR Test (Traceroute)".into())),
            "#/tool/MTR%20Test%20(Traceroute)"
        );
        assert_eq!(to_hash(&Route::Home), "#/");
    }

    #[test]
    fn every_catalogue_route_round_trips() {
        let tools = TOOL_GROUPS
            .iter()
            .flat_map(|g| g.items)
            .map(|i| Route::Tool(i.name.into()));
        let docs = DOC_GROUPS
            .iter()
            .chain(DOC_TOOL_GROUPS)
            .flat_map(|g| g.items)
            .map(|i| Route::Docs(i.name.into()));
        let sets = SETTING_SECTIONS
            .iter()
            .map(|s| Route::Settings(s.id.into()));
        for r in tools
            .chain(docs)
            .chain(sets)
            .chain([Route::Home, Route::Dashboard])
        {
            assert_eq!(parse(&to_hash(&r)), r);
        }
    }

    #[test]
    fn unknown_paths_from_the_404_page_are_not_found() {
        assert_eq!(from_location("/nope", ""), Route::NotFound("/nope".into()));
        assert_eq!(
            from_location("/a/b", "#/docs"),
            Route::NotFound("/a/b".into())
        );
    }

    #[test]
    fn root_paths_use_the_hash() {
        assert_eq!(from_location("/", "#/docs"), Route::Docs("About".into()));
        assert_eq!(from_location("/index.html", ""), Route::Home);
        assert_eq!(from_location("/404.html", "#/dashboard"), Route::Dashboard);
        assert_eq!(from_location("", ""), Route::Home);
    }
}
