// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Private-path check: these paths must never be tracked by git.

/// Paths (prefixes) that hold private material and must never be committed.
const PRIVATE_PREFIXES: [&str; 3] = ["docs/", "Network toolkit UI design/", ".superpowers/"];
const PRIVATE_FILES: [&str; 2] = ["AGENTS.md", ".env"];
/// Secret files rejected in any folder (MaxMind account ID and licence key).
const SECRET_NAMES: [&str; 1] = ["GeoIP.conf"];

/// Tracked paths that are private, in input order.
pub fn violations(tracked: &[String]) -> Vec<String> {
    tracked
        .iter()
        .filter(|p| {
            let name = p.rsplit('/').next().unwrap_or(p);
            PRIVATE_FILES.contains(&p.as_str())
                || SECRET_NAMES.contains(&name)
                || PRIVATE_PREFIXES.iter().any(|d| p.starts_with(d))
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

    #[test]
    fn maxmind_config_is_reported_in_any_folder() {
        let tracked: Vec<String> = [
            "GeoIP.conf",
            "deploy/GeoIP.conf",
            "deploy/GeoIP.conf.example",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            violations(&tracked),
            vec!["GeoIP.conf", "deploy/GeoIP.conf"]
        );
    }
}
