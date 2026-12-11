// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! How a city is shown. A city from DB-IP (`city_source == "dbip"`) is always marked
//! " (approximate)"; every place that prints a city goes through these functions.

use crate::api::IpInfo;

/// `city_source` for a city from GeoLite2 City.
pub const SOURCE_GEOLITE: &str = "geolite2";
/// `city_source` for a city from DB-IP City Lite, used where GeoLite2 has none.
pub const SOURCE_DBIP: &str = "dbip";
/// Appended to a city that is approximate.
pub const APPROXIMATE: &str = " (approximate)";

/// True when the city came from the fallback database.
pub fn is_approximate(source: Option<&str>) -> bool {
    source == Some(SOURCE_DBIP)
}

/// The city, with " (approximate)" when it came from DB-IP.
pub fn city_label(info: &IpInfo) -> Option<String> {
    let city = info.city.as_deref()?;
    Some(if is_approximate(info.city_source.as_deref()) {
        format!("{city}{APPROXIMATE}")
    } else {
        city.to_string()
    })
}

/// A `City, SUB, CC` location, marked at the end when it came from DB-IP: the city, region
/// and coordinates all come from there, so the mark covers the whole place.
pub fn mark_location(location: &str, source: Option<&str>) -> String {
    if is_approximate(source) {
        format!("{location}{APPROXIMATE}")
    } else {
        location.to_string()
    }
}

/// `text` (a place, region or coordinates of `info`), marked when `info` came from DB-IP.
pub fn mark_if_approximate(text: String, info: &IpInfo) -> String {
    mark_location(&text, info.city_source.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amsterdam(source: Option<&str>) -> IpInfo {
        IpInfo {
            city: Some("Amsterdam".into()),
            city_source: source.map(str::to_string),
            ..IpInfo::new("193.0.6.139".into())
        }
    }

    #[test]
    fn city_label_marks_dbip_as_approximate() {
        assert_eq!(
            city_label(&amsterdam(Some("dbip"))).as_deref(),
            Some("Amsterdam (approximate)")
        );
        assert_eq!(
            city_label(&amsterdam(Some("geolite2"))).as_deref(),
            Some("Amsterdam")
        );
        assert_eq!(city_label(&amsterdam(None)).as_deref(), Some("Amsterdam"));
        assert_eq!(city_label(&IpInfo::new("1.1.1.1".into())), None);
    }

    #[test]
    fn mark_location_marks_the_whole_place() {
        // Region and coordinates came from DB-IP too, so the mark covers the whole line.
        assert_eq!(
            mark_location("Amsterdam, NH, NL", Some("dbip")),
            "Amsterdam, NH, NL (approximate)"
        );
        assert_eq!(
            mark_location("Amsterdam, NL", Some("dbip")),
            "Amsterdam, NL (approximate)"
        );
        assert_eq!(
            mark_location("London, ENG, GB", Some("geolite2")),
            "London, ENG, GB"
        );
        assert_eq!(mark_location("GB", None), "GB");
    }

    #[test]
    fn mark_if_approximate_appends_once_for_dbip_answers() {
        let dbip = amsterdam(Some("dbip"));
        let geolite = amsterdam(Some("geolite2"));
        assert_eq!(
            mark_if_approximate("52.3717° N, 4.8852° E".into(), &dbip),
            "52.3717° N, 4.8852° E (approximate)"
        );
        assert_eq!(
            mark_if_approximate("52.3717° N, 4.8852° E".into(), &geolite),
            "52.3717° N, 4.8852° E"
        );
    }
}
