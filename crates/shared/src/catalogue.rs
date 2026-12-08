// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tool, docs and settings catalogue, copied from the design.

/// A tool, docs page or settings entry: display name and icon id in `icons.svg`
/// (`webrtc` is the design's coloured dot, not an svg symbol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub icon: &'static str,
}

/// A labelled group of items, as shown in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: &'static str,
    pub label: &'static str,
    pub items: &'static [Item],
}

/// A settings section with its one-line description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub id: &'static str,
    pub icon: &'static str,
    pub desc: &'static str,
}

/// Dashboard sidebar (`GROUPS` in `WhatsMyIP.dc.html`). Tool routes use these names.
pub static TOOL_GROUPS: &[Group] = &[
    Group {
        id: "ip",
        label: "IP INFOS & NETWORK",
        items: &[
            Item {
                name: "Your IP Info",
                icon: "i-home",
            },
            Item {
                name: "Connectivity Test",
                icon: "i-radio",
            },
            Item {
                name: "WebRTC Leak Test",
                icon: "webrtc",
            },
            Item {
                name: "DNS Leak Test",
                icon: "icon-globe",
            },
            Item {
                name: "Speed Test",
                icon: "icon-speed",
            },
        ],
    },
    Group {
        id: "adv",
        label: "ADVANCED TOOLS",
        items: &[
            Item {
                name: "Global Latency Test",
                icon: "i-clock",
            },
            Item {
                name: "MTR Test (Traceroute)",
                icon: "icon-mtr",
            },
            Item {
                name: "Rule / Routing Test",
                icon: "i-shuffle",
            },
            Item {
                name: "DNS Resolution",
                icon: "icon-globe",
            },
            Item {
                name: "Censorship Check",
                icon: "i-megaphone",
            },
            Item {
                name: "Service Status",
                icon: "i-activity",
            },
            Item {
                name: "Browser Information",
                icon: "i-window",
            },
            Item {
                name: "Ad & Tracker Blocking",
                icon: "i-ban",
            },
            Item {
                name: "Snapshot History",
                icon: "i-history",
            },
        ],
    },
    Group {
        id: "util",
        label: "UTILITIES & RESEARCH",
        items: &[
            Item {
                name: "Whois Search",
                icon: "i-search",
            },
            Item {
                name: "ASN Profile Lookup",
                icon: "i-user",
            },
            Item {
                name: "MAC Lookup",
                icon: "i-cpu",
            },
            Item {
                name: "IP Calculator",
                icon: "i-calc",
            },
            Item {
                name: "Bulk IP Lookup",
                icon: "i-search",
            },
        ],
    },
    Group {
        id: "sec",
        label: "SECURITY & AUDIT",
        items: &[
            Item {
                name: "Invisibility Test",
                icon: "i-eyeoff",
            },
            Item {
                name: "In-depth DNS Leak Test",
                icon: "icon-globe",
            },
            Item {
                name: "IP Blocklist Check",
                icon: "i-ban",
            },
            Item {
                name: "In-depth Persona Check",
                icon: "i-users",
            },
            Item {
                name: "Security Checklist",
                icon: "icon-shield",
            },
            Item {
                name: "Cyber Archetype Atlas",
                icon: "i-settings",
            },
        ],
    },
];

/// Docs pages (`DOCS` in `Docs.dc.html`).
pub static DOC_GROUPS: &[Group] = &[
    Group {
        id: "docs",
        label: "DOCUMENTATION",
        items: &[
            Item {
                name: "About",
                icon: "i-info",
            },
            Item {
                name: "Acknowledgements",
                icon: "i-star",
            },
            Item {
                name: "Changelog",
                icon: "i-history",
            },
            Item {
                name: "Privacy Policy",
                icon: "icon-shield",
            },
            Item {
                name: "Keyboard Shortcuts",
                icon: "icon-terminal",
            },
        ],
    },
    Group {
        id: "start",
        label: "GETTING STARTED",
        items: &[
            Item {
                name: "Overview",
                icon: "i-grid",
            },
            Item {
                name: "CLI Quickstart",
                icon: "icon-terminal",
            },
            Item {
                name: "API Reference",
                icon: "i-code",
            },
        ],
    },
];

/// Docs tool catalogue (`TOOLS` in `Docs.dc.html`). Names differ from the dashboard only for the first tool.
pub static DOC_TOOL_GROUPS: &[Group] = &[
    Group {
        id: "ip",
        label: "CORE TOOLS",
        items: &[
            Item {
                name: "IP Infos & Network",
                icon: "i-pin",
            },
            Item {
                name: "Connectivity Test",
                icon: "i-radio",
            },
            Item {
                name: "WebRTC Leak Test",
                icon: "i-monitor",
            },
            Item {
                name: "DNS Leak Test",
                icon: "icon-globe",
            },
            Item {
                name: "Speed Test",
                icon: "icon-speed",
            },
        ],
    },
    Group {
        id: "adv",
        label: "ADVANCED TOOLS",
        items: &[
            Item {
                name: "Global Latency Test",
                icon: "i-clock",
            },
            Item {
                name: "MTR Test (Traceroute)",
                icon: "icon-mtr",
            },
            Item {
                name: "Rule / Routing Test",
                icon: "i-shuffle",
            },
            Item {
                name: "DNS Resolution",
                icon: "i-shuffle",
            },
            Item {
                name: "Censorship Check",
                icon: "i-megaphone",
            },
            Item {
                name: "Service Status",
                icon: "i-activity",
            },
            Item {
                name: "Browser Information",
                icon: "i-window",
            },
            Item {
                name: "Ad & Tracker Blocking",
                icon: "i-ban",
            },
            Item {
                name: "Snapshot History",
                icon: "i-history",
            },
        ],
    },
    Group {
        id: "util",
        label: "UTILITIES & RESEARCH",
        items: &[
            Item {
                name: "Whois Search",
                icon: "i-search",
            },
            Item {
                name: "ASN Profile Lookup",
                icon: "i-user",
            },
            Item {
                name: "MAC Lookup",
                icon: "i-cpu",
            },
            Item {
                name: "IP Calculator",
                icon: "i-calc",
            },
            Item {
                name: "Bulk IP Lookup",
                icon: "i-search",
            },
        ],
    },
    Group {
        id: "sec",
        label: "SECURITY & AUDIT",
        items: &[
            Item {
                name: "Invisibility Test",
                icon: "i-eyeoff",
            },
            Item {
                name: "In-depth DNS Leak Test",
                icon: "icon-globe",
            },
            Item {
                name: "IP Blocklist Check",
                icon: "i-ban",
            },
            Item {
                name: "In-depth Persona Check",
                icon: "i-users",
            },
            Item {
                name: "Cyber Archetype Atlas",
                icon: "icon-globe",
            },
            Item {
                name: "Security Checklist",
                icon: "icon-shield",
            },
        ],
    },
];

/// Settings sections (`SET` in `Docs.dc.html`).
pub static SETTING_SECTIONS: &[Section] = &[
    Section {
        id: "General",
        icon: "i-settings",
        desc: "Defaults for how the app opens and refreshes.",
    },
    Section {
        id: "Appearance",
        icon: "i-sun",
        desc: "Theme, density and how addresses are displayed.",
    },
    Section {
        id: "Globe & Visuals",
        icon: "icon-globe",
        desc: "Control the 3D globe renderer and its overlays.",
    },
    Section {
        id: "Privacy",
        icon: "icon-shield",
        desc: "What stays on this device and what is shared.",
    },
    Section {
        id: "Network Tests",
        icon: "i-activity",
        desc: "Servers, durations and protocols used by diagnostic tools.",
    },
    Section {
        id: "Data & Reset",
        icon: "i-layers",
        desc: "Export, import or reset everything stored locally.",
    },
];

/// Docs name → dashboard name, where they differ (`TOOLMAP` in `Docs.dc.html`).
const DOC_TO_TOOL: [(&str, &str); 1] = [("IP Infos & Network", "Your IP Info")];

fn names(groups: &'static [Group]) -> impl Iterator<Item = &'static str> {
    groups.iter().flat_map(|g| g.items).map(|i| i.name)
}

/// True for a dashboard tool name.
pub fn is_tool(name: &str) -> bool {
    names(TOOL_GROUPS).any(|n| n == name)
}

/// True for a docs page: a general page or a tool's docs page.
pub fn is_doc(name: &str) -> bool {
    names(DOC_GROUPS)
        .chain(names(DOC_TOOL_GROUPS))
        .any(|n| n == name)
}

/// True for a settings section id.
pub fn is_setting(name: &str) -> bool {
    SETTING_SECTIONS.iter().any(|s| s.id == name)
}

/// The dashboard tool a docs tool page describes; `None` for general docs pages.
pub fn tool_for_doc(doc: &str) -> Option<&'static str> {
    let tool = DOC_TO_TOOL.iter().find(|(d, _)| *d == doc).map(|(_, t)| *t);
    tool.or_else(|| names(DOC_TOOL_GROUPS).find(|n| *n == doc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_groups_match_the_design() {
        let ids: Vec<_> = TOOL_GROUPS.iter().map(|g| g.id).collect();
        assert_eq!(ids, ["ip", "adv", "util", "sec"]);
        assert_eq!(TOOL_GROUPS[0].label, "IP INFOS & NETWORK");
        assert_eq!(TOOL_GROUPS[0].items[0].name, "Your IP Info");
        assert_eq!(TOOL_GROUPS.iter().map(|g| g.items.len()).sum::<usize>(), 25);
    }

    #[test]
    fn docs_catalogue_uses_docs_names() {
        assert_eq!(DOC_TOOL_GROUPS[0].label, "CORE TOOLS");
        assert_eq!(DOC_TOOL_GROUPS[0].items[0].name, "IP Infos & Network");
        assert_eq!(tool_for_doc("IP Infos & Network"), Some("Your IP Info"));
        assert_eq!(tool_for_doc("Speed Test"), Some("Speed Test"));
        assert_eq!(tool_for_doc("About"), None);
    }

    #[test]
    fn every_docs_tool_maps_to_a_dashboard_tool() {
        for item in DOC_TOOL_GROUPS.iter().flat_map(|g| g.items) {
            assert!(
                tool_for_doc(item.name).is_some_and(is_tool),
                "{}",
                item.name
            );
        }
    }

    #[test]
    fn lookups_recognise_catalogue_names_only() {
        assert!(is_tool("Speed Test"));
        assert!(!is_tool("Nope"));
        assert!(is_doc("Changelog"));
        assert!(is_doc("IP Infos & Network"));
        assert!(!is_doc("Your IP Info"));
        assert!(is_setting("Data & Reset"));
        assert!(!is_setting("API Keys"));
    }

    #[test]
    fn removed_features_are_absent() {
        let all = TOOL_GROUPS
            .iter()
            .chain(DOC_GROUPS)
            .chain(DOC_TOOL_GROUPS)
            .flat_map(|g| g.items);
        assert!(all.clone().all(|i| i.name != "API Keys"));
        assert!(
            SETTING_SECTIONS
                .iter()
                .all(|s| s.id != "API Keys" && s.id != "Notifications")
        );
    }
}
