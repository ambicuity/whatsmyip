// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Footer columns and the partners shown in the sponsor strip (approved by Ritesh,
//! 2026-12-10). Partner links leave the site only when clicked; no partner asset is
//! fetched (each card draws its own letter tile).

/// The public repository.
pub const REPO_URL: &str = "https://github.com/ambicuity/whatsmyip";

/// The contact address: "Become a sponsor", "Sponsor Us" and the footer credit.
pub const CONTACT_MAIL: &str = "mailto:contact@riteshrana.engineer";

/// Outside links open in a new tab and send no referrer.
pub const EXTERNAL_REL: &str = "noopener noreferrer";

/// Partner links are paid or promotional placements.
pub const PARTNER_REL: &str = "sponsored noopener noreferrer";

/// One card in the sponsor strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partner {
    pub name: &'static str,
    pub tagline: &'static str,
    pub url: &'static str,
    /// The partner's own mark, shipped with this site (never fetched from theirs); `None`
    /// draws the letter tile instead.
    pub logo: Option<&'static str>,
    pub letter: &'static str,
    /// Tile colour, from the design's sponsor palette.
    pub tile: &'static str,
}

pub const PARTNERS: [Partner; 4] = [
    Partner {
        name: "New Grad Jobs",
        tagline: "New grad and entry-level jobs, updated every 30 minutes.",
        url: "https://jobs.riteshrana.engineer/",
        logo: Some("partners/new-grad-jobs.png"),
        letter: "N",
        tile: "#2563EB",
    },
    Partner {
        name: "Utilio",
        tagline: "546 free online tools that run in your browser.",
        url: "https://utilio.riteshrana.engineer/",
        logo: Some("partners/utilio.png"),
        letter: "U",
        tile: "#14B8A6",
    },
    Partner {
        name: "ExpertEdge",
        tagline: "DevOps courses: Kubernetes, Terraform, Argo CD and OpenTelemetry.",
        url: "https://www.expertedge.org/roles/devops-engineer?utm_source=riteshrana&utm_medium=newsletter&utm_campaign=team-partner",
        logo: Some("partners/expertedge.png"),
        letter: "E",
        tile: "#4F39F6",
    },
    Partner {
        name: "Tailr",
        tagline: "Truthful, ATS-ready resumes tailored to every job.",
        url: "https://tailr.uk/",
        logo: Some("partners/tailr.png"),
        letter: "T",
        tile: "#0F172A",
    },
];

/// Where a footer link goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A documentation page, by name.
    Doc(&'static str),
    /// An outside address.
    Out(&'static str),
}

/// `(heading, [(label, target)])`.
pub type Column = (&'static str, &'static [(&'static str, Target)]);

pub const PROJECT: Column = (
    "PROJECT",
    &[
        ("About", Target::Doc("About")),
        ("Acknowledgement", Target::Doc("Acknowledgements")),
        ("Changelog", Target::Doc("Changelog")),
        ("Privacy", Target::Doc("Privacy Policy")),
        (
            "AGPL-3.0 License",
            Target::Out("https://github.com/ambicuity/whatsmyip/blob/main/LICENSE"),
        ),
        ("Contribute", Target::Out(REPO_URL)),
    ],
);

pub const SUPPORT: Column = (
    "DOCS & SUPPORT",
    &[
        ("Keyboard Shortcuts", Target::Doc("Keyboard Shortcuts")),
        ("Help Center", Target::Doc("Overview")),
        ("Developer Docs", Target::Doc("API Reference")),
        (
            "Self-hosting Guide",
            Target::Out("https://github.com/ambicuity/whatsmyip#build-from-source"),
        ),
        (
            "Report an Issue",
            Target::Out("https://github.com/ambicuity/whatsmyip/issues/new"),
        ),
        (
            "Request a Feature",
            Target::Out("https://github.com/ambicuity/whatsmyip/issues/new"),
        ),
    ],
);

/// Heading of the partner column (the design's CLIENTS column: its Raycast Extension and
/// Lite Edition do not exist, so the partners take its place).
pub const PARTNERS_HEADING: &str = "PARTNERS";

pub const TAGLINE: &str =
    "Your public IP, network and privacy diagnostics, in the browser or from the command line.";

#[cfg(test)]
mod tests {
    use super::*;

    /// The public README lists every partner the site shows, and a sponsor email.
    #[test]
    fn readme_lists_every_partner_and_a_sponsor_email() {
        let readme = include_str!("../../../../README.md");
        for p in PARTNERS {
            assert!(
                readme.contains(p.url),
                "README lacks the link for {}",
                p.name
            );
            assert!(readme.contains(p.name), "README lacks {}", p.name);
            let logo = p.logo.map(|l| format!("crates/web/public/{l}"));
            assert!(
                logo.is_none_or(|l| readme.contains(&l)),
                "README lacks the logo of {}",
                p.name
            );
        }
        let mail = "mailto:contact@riteshrana.engineer?subject=Sponsoring%20whatsmyip";
        assert!(readme.contains(mail), "README lacks the sponsor email link");
    }

    fn outside() -> impl Iterator<Item = &'static str> {
        [PROJECT, SUPPORT]
            .into_iter()
            .flat_map(|(_, links)| links.iter())
            .filter_map(|(_, t)| match t {
                Target::Out(url) => Some(*url),
                Target::Doc(_) => None,
            })
            .chain(PARTNERS.iter().map(|p| p.url))
    }

    #[test]
    fn every_outside_link_is_https() {
        for url in outside() {
            assert!(url.starts_with("https://"), "{url}");
        }
    }

    #[test]
    fn repo_links_point_at_the_public_repo() {
        let repo: Vec<&str> = outside().filter(|u| u.contains("github.com")).collect();
        assert!(!repo.is_empty());
        assert!(repo.iter().all(|u| u.starts_with(REPO_URL)), "{repo:?}");
    }

    #[test]
    fn partner_logos_ship_with_the_site_as_small_pngs() {
        let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("public");
        let logos: Vec<&str> = PARTNERS.iter().filter_map(|p| p.logo).collect();
        assert_eq!(
            logos.len(),
            PARTNERS.len(),
            "every partner shows its own mark"
        );
        for path in logos {
            assert!(
                path.starts_with("partners/") && path.ends_with(".png"),
                "{path}"
            );
            let bytes = std::fs::read(public.join(path)).unwrap_or_default();
            assert!(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "{path} is not a PNG"
            );
            assert!(bytes.len() < 16 * 1024, "{path} is {} bytes", bytes.len());
        }
    }

    #[test]
    fn partner_tiles_are_single_letters_with_hex_colours() {
        for p in PARTNERS {
            assert_eq!(p.letter.chars().count(), 1, "{p:?}");
            assert!(p.tile.starts_with('#') && p.tile.len() == 7, "{p:?}");
            assert!(p.name.starts_with(p.letter), "{p:?}");
        }
    }
}
