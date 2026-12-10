// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where a request on the main host goes. Pure functions, so the whole table is tested
//! natively; `lib.rs` only carries out the decision.

/// What the Worker does with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Forward to the API origin with the visitor's address.
    Api,
    /// Pass through to the site (the zone's origin, GitHub Pages).
    Pages,
    /// 301 to the same URL on `https`.
    RedirectHttps,
}

/// Exact paths the API answers on the main host, besides `/api/*` and `/r/*`.
const API_EXACT: [&str; 3] = ["/api", "/ip", "/json"];
const API_PREFIXES: [&str; 2] = ["/api/", "/r/"];
/// Headers a client may not set itself: the Worker alone vouches for these.
const OURS: [&str; 2] = ["x-client-ip", "x-origin-secret"];
/// Headers the API origin's own URL decides.
const DROPPED: [&str; 1] = ["host"];

fn is_api_path(path: &str) -> bool {
    API_EXACT.contains(&path) || API_PREFIXES.iter().any(|p| path.starts_with(p))
}

/// The table: API paths → API; `/` for curl/wget/HTTPie → API; a browser GET/HEAD over
/// plain http → https; anything else → the site.
pub fn route(method: &str, scheme: &str, path: &str, user_agent: Option<&str>) -> Decision {
    if is_api_path(path) || (path == "/" && shared::cli::is_cli(user_agent)) {
        return Decision::Api;
    }
    let readable = method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD");
    if scheme.eq_ignore_ascii_case("http") && readable {
        return Decision::RedirectHttps;
    }
    Decision::Pages
}

/// The request's headers for the API: the client's own `X-Client-IP` / `X-Origin-Secret`
/// and `Host` removed, ours added.
pub fn forward_headers(
    incoming: &[(&str, &str)],
    client_ip: Option<&str>,
    secret: &str,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = incoming
        .iter()
        .filter(|(name, _)| {
            let n = name.to_ascii_lowercase();
            !OURS.contains(&n.as_str()) && !DROPPED.contains(&n.as_str())
        })
        .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
        .collect();
    out.extend(client_ip.map(|ip| ("x-client-ip".to_string(), ip.to_string())));
    out.push(("x-origin-secret".to_string(), secret.to_string()));
    out
}

/// `origin` + `path` + `query` (the query with its `?`, or empty).
pub fn api_url(origin: &str, path: &str, query: &str) -> String {
    format!("{}{path}{query}", origin.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;

    const BROWSER: Option<&str> = Some("Mozilla/5.0 (Macintosh) Safari/605.1.15");
    const CURL: Option<&str> = Some("curl/8.5.0");

    #[test]
    fn api_paths_always_go_to_the_api() {
        for path in [
            "/api/ip",
            "/api/leak/abc",
            "/r/aZ09bY18cX",
            "/ip",
            "/json",
            "/api",
        ] {
            for (scheme, ua) in [("https", BROWSER), ("http", BROWSER), ("http", CURL)] {
                assert_eq!(
                    route("GET", scheme, path, ua),
                    Api,
                    "{scheme} {path} {ua:?}"
                );
            }
        }
        assert_eq!(route("POST", "http", "/api/report", BROWSER), Api);
    }

    #[test]
    fn the_root_is_text_for_cli_clients_and_the_site_for_browsers() {
        assert_eq!(route("GET", "http", "/", CURL), Api);
        assert_eq!(route("GET", "https", "/", Some("Wget/1.21")), Api);
        assert_eq!(route("GET", "https", "/", Some("HTTPie/3.2")), Api);
        assert_eq!(route("GET", "https", "/", BROWSER), Pages);
        assert_eq!(route("GET", "https", "/", None), Pages);
        assert_eq!(route("GET", "http", "/", BROWSER), RedirectHttps);
        assert_eq!(route("HEAD", "http", "/", None), RedirectHttps);
        assert_eq!(
            route("POST", "http", "/", BROWSER),
            Pages,
            "only GET/HEAD are redirected"
        );
    }

    #[test]
    fn near_misses_are_not_api_paths() {
        for path in ["/apix", "/ipx", "/json/x", "/rx", "/index.html", "/docs"] {
            assert_eq!(route("GET", "https", path, CURL), Pages, "{path}");
        }
    }

    #[test]
    fn forwarded_headers_carry_only_our_client_ip_and_secret() {
        let incoming = [
            ("Host", "whatsmyip.riteshrana.engineer"),
            ("X-Client-IP", "6.6.6.6"),
            ("x-origin-secret", "guess"),
            ("Accept", "application/json"),
            ("User-Agent", "curl/8.5.0"),
        ];
        let out = forward_headers(&incoming, Some("203.0.113.9"), "s3cret");
        let get = |k: &str| {
            out.iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case(k))
                .map(|(_, v)| v.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(get("x-client-ip"), ["203.0.113.9"]);
        assert_eq!(get("x-origin-secret"), ["s3cret"]);
        assert_eq!(get("accept"), ["application/json"]);
        assert_eq!(get("user-agent"), ["curl/8.5.0"]);
        assert!(get("host").is_empty(), "the API origin sets its own Host");
        let none = forward_headers(&incoming, None, "s3cret");
        assert!(
            none.iter()
                .all(|(n, _)| !n.eq_ignore_ascii_case("x-client-ip"))
        );
    }

    #[test]
    fn api_urls_keep_path_and_query() {
        assert_eq!(
            api_url(
                "https://ipv4.whatsmyip.riteshrana.engineer/",
                "/api/ip/1.1.1.1",
                "?format=yaml"
            ),
            "https://ipv4.whatsmyip.riteshrana.engineer/api/ip/1.1.1.1?format=yaml"
        );
        assert_eq!(
            api_url("https://ipv4.whatsmyip.riteshrana.engineer", "/", ""),
            "https://ipv4.whatsmyip.riteshrana.engineer/"
        );
    }
}
