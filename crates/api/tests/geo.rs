// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! GeoLite2 City + ASN, and the DB-IP city fallback, over MaxMind's public test databases.
//! `GeoIP2-Country-Test.mmdb` (a country, never a city) stands in for a GeoLite2 City file
//! without a city, and `GeoIP2-City-Test.mmdb` for DB-IP City Lite (same GeoIP2 City layout).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::geo::{FALLBACK_FILE, FallbackCity, GeoDb, epoch_date};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const CITY: &str = "tests/data/GeoIP2-City-Test.mmdb";
const ASN: &str = "tests/data/GeoLite2-ASN-Test.mmdb";
const COUNTRY_ONLY: &str = "tests/data/GeoIP2-Country-Test.mmdb";
const LONDON: &str = "81.2.69.142";

fn fixtures() -> GeoDb {
    GeoDb::open_files(PathBuf::from(CITY), PathBuf::from(ASN))
}

/// A fresh empty folder under the system temp dir.
fn temp_dir() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "wmi-geo-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_into(dir: &Path) {
    std::fs::copy(CITY, dir.join("GeoLite2-City.mmdb")).unwrap();
    std::fs::copy(ASN, dir.join("GeoLite2-ASN.mmdb")).unwrap();
}

#[test]
fn city_lookup_fills_location() {
    let info = fixtures().lookup("81.2.69.142".parse().unwrap());
    assert_eq!(info.ip, "81.2.69.142");
    assert_eq!(info.city.as_deref(), Some("London"));
    assert_eq!(info.country_code.as_deref(), Some("GB"));
    assert_eq!(info.country.as_deref(), Some("United Kingdom"));
    assert_eq!(info.region.as_deref(), Some("England"));
    assert_eq!(info.location.as_deref(), Some("London, ENG, GB"));
    assert_eq!(info.timezone.as_deref(), Some("Europe/London"));
    assert!(info.lat.is_some() && info.lng.is_some());
}

#[test]
fn asn_lookup_names_the_network() {
    let info = fixtures().lookup("1.128.0.0".parse().unwrap());
    assert_eq!(info.asn_number, Some(1221));
    assert_eq!(info.org.as_deref(), Some("Telstra Pty Ltd"));
    assert_eq!(info.asn.as_deref(), Some("AS1221 (Telstra Pty Ltd)"));
}

#[test]
fn unknown_ip_gives_nulls_not_errors() {
    let info = fixtures().lookup("8.8.4.4".parse().unwrap());
    assert_eq!(info.ip, "8.8.4.4");
    assert!(info.asn.is_none() && info.city.is_none() && info.location.is_none());
}

#[test]
fn asn_index_counts_prefixes() {
    let db = fixtures();
    let att = db.asn_profile(7018).unwrap();
    assert_eq!(att.asn, "AS7018");
    assert_eq!(att.name, "AT&T Services");
    assert!(att.prefixes_v4 >= 8, "{att:?}");
    assert!(db.asn_profile(4_000_000).is_none());
}

#[test]
fn builds_are_dates() {
    let (city, asn) = fixtures().builds();
    for d in [city.unwrap(), asn.unwrap()] {
        assert_eq!(d.len(), 10, "{d}");
        assert_eq!(&d[4..5], "-");
    }
    assert_eq!(epoch_date(0), "1970-01-01");
    assert_eq!(epoch_date(951_782_400), "2000-02-29");
    assert_eq!(epoch_date(1_796_688_000), "2026-12-08");
}

#[test]
fn missing_files_start_empty() {
    let db = GeoDb::open(&temp_dir());
    assert!(db.lookup("81.2.69.142".parse().unwrap()).city.is_none());
    assert_eq!(db.builds(), (None, None));
    assert!(db.asn_profile(1221).is_none());
}

#[test]
fn changed_file_is_reloaded() {
    let dir = temp_dir();
    let db = GeoDb::open(&dir);
    assert!(!db.reload_if_changed(), "nothing there yet");
    copy_into(&dir);
    assert!(db.reload_if_changed());
    assert_eq!(
        db.lookup("81.2.69.142".parse().unwrap()).city.as_deref(),
        Some("London")
    );
    assert!(!db.reload_if_changed(), "unchanged files are not reopened");
}

#[test]
fn bad_file_keeps_old_data() {
    let dir = temp_dir();
    copy_into(&dir);
    let db = GeoDb::open(&dir);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(dir.join("GeoLite2-City.mmdb"), b"not a database").unwrap();
    assert!(!db.reload_if_changed());
    assert_eq!(
        db.lookup("81.2.69.142".parse().unwrap()).city.as_deref(),
        Some("London")
    );
}

/// A City file with countries only, and the City test file as the fallback.
fn country_only_with_fallback() -> GeoDb {
    GeoDb::open_paths(COUNTRY_ONLY.into(), ASN.into(), CITY.into())
}

#[test]
fn fallback_fills_city_only_when_countries_agree() {
    let primary =
        GeoDb::open_files(COUNTRY_ONLY.into(), ASN.into()).lookup(LONDON.parse().unwrap());
    assert_eq!(primary.country_code.as_deref(), Some("GB"));
    assert!(primary.city.is_none() && primary.city_source.is_none());
    let info = country_only_with_fallback().lookup(LONDON.parse().unwrap());
    assert_eq!(info.city.as_deref(), Some("London"));
    assert_eq!(info.city_source.as_deref(), Some("dbip"));
    assert_eq!(info.region.as_deref(), Some("England"));
    assert_eq!(info.location.as_deref(), Some("London, ENG, GB"));
    assert_eq!(
        info.country_code.as_deref(),
        Some("GB"),
        "country stays GeoLite2's"
    );
    let fb = fixtures().lookup(LONDON.parse().unwrap());
    assert_eq!(
        (info.lat, info.lng),
        (fb.lat, fb.lng),
        "coordinates from the fallback"
    );
    assert_eq!(
        info.timezone, primary.timezone,
        "time zone stays GeoLite2's"
    );
}

#[test]
fn address_unknown_to_geolite_gets_no_fallback_city() {
    // 8.8.4.4 is in neither test file; 2.125.160.216 has a city in the fallback but no
    // record in the country file, so there is no country to agree with.
    let db = country_only_with_fallback();
    for ip in ["8.8.4.4", "1.1.1.1"] {
        let info = db.lookup(ip.parse().unwrap());
        assert!(
            info.city.is_none() && info.city_source.is_none(),
            "{ip}: {info:?}"
        );
    }
}

#[test]
fn geolite_city_is_never_replaced() {
    let db = GeoDb::open_paths(CITY.into(), ASN.into(), CITY.into());
    let info = db.lookup(LONDON.parse().unwrap());
    assert_eq!(info.city.as_deref(), Some("London"));
    assert_eq!(info.city_source.as_deref(), Some("geolite2"));
}

#[test]
fn missing_fallback_database_changes_nothing() {
    let dir = temp_dir();
    copy_into(&dir);
    let db = GeoDb::open(&dir);
    for ip in [
        LONDON,
        "1.128.0.1",
        "2.125.160.216",
        "8.8.4.4",
        "2001:218::1",
    ] {
        let ip = ip.parse().unwrap();
        assert_eq!(db.lookup(ip), fixtures().lookup(ip));
    }
    assert_eq!(db.fallback_build(), None);
    assert_eq!(
        db.lookup(LONDON.parse().unwrap()).city_source.as_deref(),
        Some("geolite2")
    );
}

#[test]
fn fallback_file_is_picked_up_when_it_appears() {
    let dir = temp_dir();
    std::fs::copy(COUNTRY_ONLY, dir.join("GeoLite2-City.mmdb")).unwrap();
    let db = GeoDb::open(&dir);
    assert!(db.lookup(LONDON.parse().unwrap()).city.is_none());
    std::fs::copy(CITY, dir.join(FALLBACK_FILE)).unwrap();
    assert!(db.reload_if_changed());
    let info = db.lookup(LONDON.parse().unwrap());
    assert_eq!(info.city_source.as_deref(), Some("dbip"));
    assert!(db.fallback_build().is_some());
}

#[test]
fn bad_fallback_file_keeps_the_old_one() {
    let dir = temp_dir();
    std::fs::copy(COUNTRY_ONLY, dir.join("GeoLite2-City.mmdb")).unwrap();
    std::fs::copy(CITY, dir.join(FALLBACK_FILE)).unwrap();
    let db = GeoDb::open(&dir);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(dir.join(FALLBACK_FILE), b"half a download").unwrap();
    assert!(!db.reload_if_changed());
    let info = db.lookup(LONDON.parse().unwrap());
    assert_eq!(info.city.as_deref(), Some("London"));
}

#[test]
fn trace_and_leak_lookups_never_use_the_fallback() {
    // Their answers have no city_source, so a DB-IP city could not be marked approximate.
    let info = country_only_with_fallback().lookup_geolite(LONDON.parse().unwrap());
    assert_eq!(info.country_code.as_deref(), Some("GB"));
    assert!(
        info.city.is_none() && info.city_source.is_none(),
        "{info:?}"
    );
}

/// Real data: `GEOIP_DIR` holds the downloaded `dbip-city-lite.mmdb` (and, when present,
/// the real `GeoLite2-City.mmdb`). Run with `cargo test -p api real_dbip -- --ignored`.
#[test]
#[ignore = "needs the downloaded DB-IP City Lite file in GEOIP_DIR"]
fn real_dbip_city_lite() {
    let dir = PathBuf::from(std::env::var("GEOIP_DIR").expect("GEOIP_DIR"));
    // The file has the GeoIP2 City layout: city.names.en, subdivisions, country.iso_code,
    // location.latitude / longitude.
    let reader = maxminddb::Reader::open_readfile(dir.join(FALLBACK_FILE)).unwrap();
    let ip: std::net::IpAddr = "193.0.6.139".parse().unwrap();
    let rec: maxminddb::geoip2::City = reader.lookup(ip).unwrap().decode().unwrap().unwrap();
    let ripe = FallbackCity::from_record(&rec).expect("a city for RIPE NCC");
    assert_eq!(
        (ripe.city, ripe.country_code),
        ("Amsterdam", "NL"),
        "{ripe:?}"
    );
    assert!(
        ripe.region.is_some() && ripe.lat.is_some() && ripe.lng.is_some(),
        "{ripe:?}"
    );
    // As the fallback behind MaxMind's country-only file: London agrees on GB.
    let db = GeoDb::open_paths(COUNTRY_ONLY.into(), ASN.into(), dir.join(FALLBACK_FILE));
    let london = db.lookup(LONDON.parse().unwrap());
    assert_eq!(london.city_source.as_deref(), Some("dbip"), "{london:?}");
    assert!(london.city.is_some());
    let anycast = db.lookup("1.1.1.1".parse().unwrap());
    assert!(
        anycast.city.is_none(),
        "no country to agree with: {anycast:?}"
    );
    if dir.join("GeoLite2-City.mmdb").exists() {
        let db = GeoDb::open(&dir);
        let ripe = db.lookup("193.0.6.139".parse().unwrap());
        assert_eq!(ripe.city.as_deref(), Some("Amsterdam"), "{ripe:?}");
        assert_eq!(ripe.city_source.as_deref(), Some("dbip"));
        let anycast = db.lookup("1.1.1.1".parse().unwrap());
        assert!(anycast.city.is_none(), "{anycast:?}");
    }
}
