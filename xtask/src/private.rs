// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Private-path check: these paths must never be tracked by git.

/// Paths (prefixes) that hold private material and must never be committed.
const PRIVATE_PREFIXES: [&str; 3] = ["docs/", "Network toolkit UI design/", ".superpowers/"];
const PRIVATE_FILES: [&str; 2] = ["AGENTS.md", ".env"];

/// Tracked paths that are private, in input order.
pub fn violations(tracked: &[String]) -> Vec<String> {
    tracked
        .iter()
        .filter(|p| {
            PRIVATE_FILES.contains(&p.as_str()) || PRIVATE_PREFIXES.iter().any(|d| p.starts_with(d))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_paths_are_reported() {
        let tracked: Vec<String> = [
            "docs/ROADMAP.md",
            "AGENTS.md",
            "Network toolkit UI design/x.html",
            ".env",
            "src/a.rs",
            ".env.example",
            "crates/web/docs.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            violations(&tracked),
            vec![
                "docs/ROADMAP.md",
                "AGENTS.md",
                "Network toolkit UI design/x.html",
                ".env"
            ]
        );
    }
}
