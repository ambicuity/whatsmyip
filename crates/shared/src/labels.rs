// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Display text for the visitor's address, network and place, in the design's formats.
//! `None` means the value is unknown and the page shows "not available".

use crate::api::IpInfo;
use crate::format::mark_location;

/// `37.7749° N, 122.4194° W` (four decimals, hemisphere letters).
pub fn coords(lat: f64, lng: f64) -> String {
    let ns = if lat < 0.0 { 'S' } else { 'N' };
    let ew = if lng < 0.0 { 'W' } else { 'E' };
    format!("{:.4}° {ns}, {:.4}° {ew}", lat.abs(), lng.abs())
}

/// `52.3717° N, 4.8852° E`, marked " (approximate)" when they came from DB-IP.
pub fn coords_of(info: &IpInfo) -> Option<String> {
    Some(crate::format::mark_if_approximate(
        coords(info.lat?, info.lng?),
        info,
    ))
}

/// `City, SUB, Country Name`: the API's location with the trailing ISO code spelled out,
/// marked " (approximate)" at the end when it came from DB-IP.
pub fn place(info: &IpInfo) -> Option<String> {
    let location = info.location.as_deref()?;
    let source = info.city_source.as_deref();
    let Some(country) = info.country.as_deref() else {
        return Some(mark_location(location, source));
    };
    let mut parts: Vec<&str> = location.split(", ").collect();
    if let Some(last) = parts.last_mut() {
        *last = country;
    }
    Some(mark_location(&parts.join(", "), source))
}

/// `Org / AS13335`, when both are known.
pub fn isp(info: &IpInfo) -> Option<String> {
    Some(format!("{} / AS{}", info.org.as_deref()?, info.asn_number?))
}

/// `AS13335 (Org)`, as the API sends it.
pub fn asn_short(info: &IpInfo) -> Option<String> {
    info.asn.clone()
}

/// `IPv4` or `IPv6`.
pub fn family(ip: &str) -> &'static str {
    if ip.contains(':') { "IPv6" } else { "IPv4" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn london() -> IpInfo {
        IpInfo {
            location: Some("London, ENG, GB".into()),
            country: Some("United Kingdom".into()),
            asn: Some("AS1221 (Telstra Pty Ltd)".into()),
            asn_number: Some(1221),
            org: Some("Telstra Pty Ltd".into()),
            ..IpInfo::new("81.2.69.142".into())
        }
    }

    #[test]
    fn coords_signs_and_rounding() {
        assert_eq!(coords(37.7749, -122.4194), "37.7749° N, 122.4194° W");
        assert_eq!(coords(0.0, 0.0), "0.0000° N, 0.0000° E");
        assert_eq!(coords(-33.9, 151.2), "33.9000° S, 151.2000° E");
    }

    #[test]
    fn place_replaces_country_code() {
        assert_eq!(
            place(&london()).as_deref(),
            Some("London, ENG, United Kingdom")
        );
        let only_country = IpInfo {
            location: Some("GB".into()),
            ..london()
        };
        assert_eq!(place(&only_country).as_deref(), Some("United Kingdom"));
        let no_name = IpInfo {
            country: None,
            ..london()
        };
        assert_eq!(place(&no_name).as_deref(), Some("London, ENG, GB"));
    }

    #[test]
    fn place_marks_a_dbip_city_as_approximate() {
        let dbip = IpInfo {
            location: Some("Amsterdam, NL".into()),
            country: Some("The Netherlands".into()),
            city: Some("Amsterdam".into()),
            city_source: Some("dbip".into()),
            ..IpInfo::new("193.0.6.139".into())
        };
        assert_eq!(
            place(&dbip).as_deref(),
            Some("Amsterdam, The Netherlands (approximate)")
        );
        let no_name = IpInfo {
            country: None,
            ..dbip
        };
        assert_eq!(
            place(&no_name).as_deref(),
            Some("Amsterdam, NL (approximate)")
        );
    }

    #[test]
    fn place_none_without_location() {
        assert_eq!(place(&IpInfo::new("1.1.1.1".into())), None);
    }

    #[test]
    fn isp_and_asn_short_need_both_parts() {
        assert_eq!(isp(&london()).as_deref(), Some("Telstra Pty Ltd / AS1221"));
        assert_eq!(
            asn_short(&london()).as_deref(),
            Some("AS1221 (Telstra Pty Ltd)")
        );
        let no_org = IpInfo {
            org: None,
            ..london()
        };
        assert_eq!(isp(&no_org), None);
        assert_eq!(asn_short(&IpInfo::new("1.1.1.1".into())), None);
    }

    #[test]
    fn family_by_address() {
        assert_eq!(family("81.2.69.142"), "IPv4");
        assert_eq!(family("2606:4700::1111"), "IPv6");
    }

    #[test]
    fn coordinates_from_dbip_are_marked() {
        let at = |source: &str| IpInfo {
            lat: Some(52.3717),
            lng: Some(4.8852),
            city_source: Some(source.into()),
            ..IpInfo::new("193.0.6.139".into())
        };
        assert_eq!(
            coords_of(&at("dbip")).as_deref(),
            Some("52.3717° N, 4.8852° E (approximate)")
        );
        assert_eq!(
            coords_of(&at("geolite2")).as_deref(),
            Some("52.3717° N, 4.8852° E")
        );
        assert_eq!(coords_of(&IpInfo::new("1.1.1.1".into())), None);
    }
}
