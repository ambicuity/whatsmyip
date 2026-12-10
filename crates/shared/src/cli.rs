// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Command-line clients, by user agent: they get plain text from the API, and on `/` the
//! Worker sends them to the API instead of the website. One list for both.

/// User-agent prefixes of command-line clients, lower case.
pub const CLI_AGENTS: [&str; 3] = ["curl/", "wget/", "httpie/"];

/// Whether `user_agent` is a command-line client (case ignored).
pub fn is_cli(user_agent: Option<&str>) -> bool {
    let ua = user_agent.unwrap_or_default().to_ascii_lowercase();
    CLI_AGENTS.iter().any(|a| ua.starts_with(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_agents_match_at_the_start_in_any_case() {
        for ua in ["curl/8.5.0", "Wget/1.21.4", "HTTPie/3.2.2", "CURL/7"] {
            assert!(is_cli(Some(ua)), "{ua}");
        }
        for ua in ["Mozilla/5.0 (curl/8)", "python-requests/2.31", "", "curl"] {
            assert!(!is_cli(Some(ua)), "{ua}");
        }
        assert!(!is_cli(None));
    }
}
