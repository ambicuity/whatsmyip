// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Offline check: the built site must not load anything from another origin.

/// Text just before a URL that means the URL is loaded, not merely linked.
const LOADERS: [&str; 7] = [
    "src=",
    "url(",
    "fetch(",
    "loadScript(",
    "import(",
    "@import",
    "from",
];

/// Characters that end a URL in HTML, CSS or JS source.
fn is_url_end(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ')' | '>' | '<')
}

/// True when the tag enclosing `before` is a `<link>`, whose `href` loads a resource.
fn in_link_tag(before: &str) -> bool {
    before
        .rfind('<')
        .is_some_and(|i| before[i..].starts_with("<link") && !before[i..].contains('>'))
}

fn is_loaded(before: &str) -> bool {
    let trimmed = before.trim_end_matches(['"', '\'', '`', ' ']);
    LOADERS.iter().any(|l| trimmed.ends_with(l)) || in_link_tag(before)
}

/// External URLs that `text` loads (scripts, stylesheets, fonts, fetches). Plain links are allowed.
/// `_file` names the source for future per-type rules; all text files share these rules today.
pub fn external_refs(_file: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("http") {
        let start = from + rel;
        let rest = &text[start..];
        from = start + 4;
        if !(rest.starts_with("https://") || rest.starts_with("http://")) {
            continue;
        }
        let end = rest.find(is_url_end).unwrap_or(rest.len());
        if is_loaded(&text[..start]) {
            found.push(rest[..end].to_string());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_external_resource_is_reported_but_plain_link_is_not() {
        let html = r#"<script src="https://unpkg.com/x"></script><a href="https://github.com/ambicuity/whatsmyip">repo</a>"#;
        assert_eq!(
            external_refs("index.html", html),
            vec!["https://unpkg.com/x"]
        );
    }

    #[test]
    fn stylesheet_link_fetch_and_css_url_are_reported() {
        let text = r#"<link rel="stylesheet" href="https://fonts.googleapis.com/css2"> fetch('https://cdn.jsdelivr.net/a.json') url(https://x.test/f.woff2) loadScript('https://cdn.jsdelivr.net/npm/d3@7')"#;
        assert_eq!(external_refs("a", text).len(), 4);
    }

    #[test]
    fn relative_resources_pass() {
        assert!(
            external_refs(
                "index.html",
                r#"<script src="./vendor/d3.js"></script><link href="/style.css" rel="stylesheet">"#
            )
            .is_empty()
        );
    }
}
