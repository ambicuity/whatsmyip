// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! File-header check.

use std::path::Path;

/// Text every header must contain, checked in the first lines of a file.
const MARKERS: [&str; 6] = [
    "Made by: Ritesh Rana",
    "Email: contact@riteshrana.engineer",
    "Version:",
    "Updated:",
    "Copyright © 2026 Ritesh Rana. All rights reserved.",
    "AGPL-3.0-or-later",
];

/// How many leading lines may hold the header.
const HEADER_LINES: usize = 10;

const EXEMPT_NAMES: [&str; 3] = ["LICENSE", "Cargo.lock", "CNAME"];
const EXEMPT_EXTENSIONS: [&str; 13] = [
    "json", "png", "jpg", "jpeg", "gif", "ico", "woff", "woff2", "ttf", "otf", "wasm", "mmdb",
    "mask",
];
/// Third-party files that keep their own licence text: vendored JS, fonts, API test fixtures.
const EXEMPT_DIRS: [&str; 3] = [
    "crates/web/public/vendor/",
    "crates/web/public/fonts/",
    "crates/api/tests/data/",
];

/// True when a file needs no header: licences, lock files, JSON, binaries, vendored code.
pub fn is_exempt(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let as_str = path.to_string_lossy();
    EXEMPT_NAMES.contains(&name)
        || EXEMPT_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
        || EXEMPT_DIRS.iter().any(|d| as_str.starts_with(d))
}

/// Header markers absent from the first lines of `text`. Empty when the header is complete
/// or the file is exempt. Markdown bold (`**`) and line-break backslashes are ignored.
pub fn missing(path: &Path, text: &str) -> Vec<&'static str> {
    if is_exempt(path) {
        return Vec::new();
    }
    let head: String = text
        .lines()
        .take(HEADER_LINES)
        .collect::<Vec<_>>()
        .join("\n")
        .replace(['*', '\\'], "");
    MARKERS
        .iter()
        .copied()
        .filter(|m| !head.contains(m))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RS_OK: &str = "// Made by: Ritesh Rana · Email: contact@riteshrana.engineer\n// Version: 0.1.0 · Updated: 2026-12-08\n// Copyright © 2026 Ritesh Rana. All rights reserved.\n// SPDX-License-Identifier: AGPL-3.0-or-later\n\nfn main() {}\n";
    const MD_OK: &str = "**Made by:** Ritesh Rana · **Email:** contact@riteshrana.engineer\\\n**Version:** 0.1.0 · **Updated:** 2026-12-08\\\n**Copyright © 2026 Ritesh Rana. All rights reserved.** Open-source project, licensed AGPL-3.0-or-later.\n\n# Title\n";

    #[test]
    fn rust_file_with_full_header_passes() {
        assert!(missing(Path::new("src/a.rs"), RS_OK).is_empty());
    }

    #[test]
    fn markdown_bold_header_passes() {
        assert!(missing(Path::new("README.md"), MD_OK).is_empty());
    }

    #[test]
    fn missing_updated_is_reported() {
        let text = RS_OK.replace(" · Updated: 2026-12-08", "");
        assert_eq!(missing(Path::new("src/a.rs"), &text), vec!["Updated:"]);
    }

    #[test]
    fn header_after_line_ten_does_not_count() {
        let text = format!("{}{}", "\n".repeat(11), RS_OK);
        assert_eq!(missing(Path::new("src/a.rs"), &text).len(), 6);
    }

    #[test]
    fn vendored_font_licences_are_exempt() {
        assert!(
            missing(
                Path::new("crates/web/public/fonts/LICENSE-Inter.txt"),
                "Copyright 2016"
            )
            .is_empty()
        );
    }

    #[test]
    fn third_party_api_fixtures_are_exempt() {
        let licence = Path::new("crates/api/tests/data/MAXMIND-TEST-DATA-LICENSE");
        assert!(missing(licence, "MIT License").is_empty());
        assert!(!missing(Path::new("crates/api/tests/geo.rs"), "fn x() {}").is_empty());
    }

    #[test]
    fn github_pages_cname_is_exempt() {
        assert!(
            missing(
                Path::new("crates/web/public/CNAME"),
                "whatsmyip.riteshrana.engineer\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn exempt_paths_are_skipped() {
        for p in [
            "LICENSE",
            "Cargo.lock",
            "a.json",
            "x.png",
            "x.woff2",
            "crates/web/assets/land-110m.mask",
            "crates/web/public/vendor/d3.js",
        ] {
            assert!(missing(Path::new(p), "").is_empty(), "{p}");
        }
    }
}
