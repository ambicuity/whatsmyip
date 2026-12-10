// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Port numbers for the SSL / TLS Checker and Port Check: the TLS ports the checker accepts,
//! the one parser for a visitor's port list (API and site), well-known service names and the
//! Port Check presets.

use crate::validate::InputError;

/// Ports the SSL / TLS Checker connects to: HTTPS, SMTPS, LDAPS, DNS over TLS, IMAPS, POP3S
/// and HTTPS on 8443.
pub const TLS_PORTS: [u16; 7] = [443, 465, 636, 853, 993, 995, 8443];

/// Most ports one Port Check run takes.
pub const MAX_PORTS: usize = 10;

/// Port Check presets: `(chip label, ports)`.
pub const PRESETS: [(&str, &[u16]); 4] = [
    ("Web", &[80, 443, 8080, 8443]),
    ("Remote", &[22, 3389, 5900]),
    ("Mail", &[25, 465, 587, 993]),
    ("Games", &[25565, 27015, 3074]),
];

/// Well-known TCP ports and what usually listens there, sorted by port.
pub const SERVICES: [(u16, &str); 40] = [
    (20, "FTP data"),
    (21, "FTP"),
    (22, "SSH"),
    (23, "Telnet"),
    (25, "SMTP"),
    (53, "DNS"),
    (80, "HTTP"),
    (110, "POP3"),
    (111, "RPC"),
    (123, "NTP"),
    (135, "MS RPC"),
    (139, "NetBIOS"),
    (143, "IMAP"),
    (161, "SNMP"),
    (389, "LDAP"),
    (443, "HTTPS"),
    (445, "SMB"),
    (465, "SMTPS"),
    (514, "Syslog"),
    (587, "Mail submission"),
    (636, "LDAPS"),
    (853, "DNS over TLS"),
    (873, "rsync"),
    (993, "IMAPS"),
    (995, "POP3S"),
    (1194, "OpenVPN"),
    (1433, "MS SQL"),
    (1723, "PPTP"),
    (1883, "MQTT"),
    (3074, "Xbox Live"),
    (3306, "MySQL"),
    (3389, "Remote Desktop"),
    (5060, "SIP"),
    (5432, "PostgreSQL"),
    (5900, "VNC"),
    (6379, "Redis"),
    (8080, "HTTP alternate"),
    (8443, "HTTPS alternate"),
    (25565, "Minecraft"),
    (27015, "Steam / Source games"),
];

/// What usually listens on a port; `None` when it is not in [`SERVICES`].
pub fn service(port: u16) -> Option<&'static str> {
    SERVICES
        .binary_search_by_key(&port, |(p, _)| *p)
        .ok()
        .and_then(|i| SERVICES.get(i))
        .map(|(_, name)| *name)
}

fn one_port(s: &str) -> Result<u16, InputError> {
    s.parse::<u16>()
        .ok()
        .filter(|p| *p != 0)
        .ok_or(InputError::Malformed("port (1 to 65535)"))
}

/// A visitor's port list: numbers separated by commas or spaces, 1 to 10 distinct ports,
/// each 1..=65535. Repeats are dropped and the first-seen order is kept.
pub fn parse_list(s: &str) -> Result<Vec<u16>, InputError> {
    let mut ports = Vec::new();
    for part in s.split(|c: char| c == ',' || c.is_whitespace()) {
        if part.is_empty() {
            continue;
        }
        let port = one_port(part)?;
        if ports.contains(&port) {
            continue;
        }
        if ports.len() == MAX_PORTS {
            return Err(InputError::Malformed("port list: at most 10 ports"));
        }
        ports.push(port);
    }
    if ports.is_empty() {
        return Err(InputError::Empty);
    }
    Ok(ports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_ports_are_the_seven_allowed() {
        assert_eq!(TLS_PORTS, [443, 465, 636, 853, 993, 995, 8443]);
    }

    #[test]
    fn parse_list_keeps_order_and_accepts_spaces() {
        assert_eq!(parse_list("22,80,443"), Ok(vec![22, 80, 443]));
        assert_eq!(
            parse_list(" 443 , 22  80\t8080 "),
            Ok(vec![443, 22, 80, 8080])
        );
        assert_eq!(parse_list("1,65535"), Ok(vec![1, 65535]));
    }

    #[test]
    fn parse_list_drops_repeats_keeping_the_first() {
        assert_eq!(parse_list("80,443,80,22,443"), Ok(vec![80, 443, 22]));
    }

    #[test]
    fn parse_list_refuses_empty_input() {
        for s in ["", "   ", ",", " , ,"] {
            assert_eq!(parse_list(s), Err(InputError::Empty), "{s:?}");
        }
    }

    #[test]
    fn parse_list_refuses_out_of_range_and_non_numbers() {
        for s in [
            "0",
            "65536",
            "80,0",
            "abc",
            "80,abc",
            "-1",
            "22.5",
            "99999999999",
        ] {
            assert!(
                matches!(parse_list(s), Err(InputError::Malformed(_))),
                "{s:?}"
            );
        }
    }

    #[test]
    fn parse_list_refuses_more_than_ten_ports() {
        let ten = (1..=10)
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(parse_list(&ten).map(|v| v.len()), Ok(10));
        let eleven = format!("{ten},11");
        let err = parse_list(&eleven).unwrap_err();
        assert!(err.to_string().contains("10"), "{err}");
        // Repeats do not count towards the limit.
        assert_eq!(parse_list(&format!("{ten},1,2")).map(|v| v.len()), Ok(10));
    }

    #[test]
    fn service_names_well_known_ports_only() {
        assert_eq!(service(22), Some("SSH"));
        assert_eq!(service(443), Some("HTTPS"));
        assert_eq!(service(25565), Some("Minecraft"));
        assert_eq!(service(12345), None);
        assert_eq!(service(0), None);
    }

    #[test]
    fn service_table_has_forty_unique_ports() {
        assert_eq!(SERVICES.len(), 40);
        assert!(
            SERVICES.windows(2).all(|w| w[0].0 < w[1].0),
            "sorted, unique"
        );
    }

    #[test]
    fn presets_match_the_spec_and_every_port_is_named() {
        let names: Vec<_> = PRESETS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ["Web", "Remote", "Mail", "Games"]);
        assert_eq!(PRESETS[0].1, [80, 443, 8080, 8443]);
        assert_eq!(PRESETS[1].1, [22, 3389, 5900]);
        assert_eq!(PRESETS[2].1, [25, 465, 587, 993]);
        assert_eq!(PRESETS[3].1, [25565, 27015, 3074]);
        for (name, ports) in PRESETS {
            let joined = ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            assert_eq!(parse_list(&joined).as_deref(), Ok(ports), "{name}");
            assert!(ports.iter().all(|p| service(*p).is_some()), "{name}");
        }
    }
}
