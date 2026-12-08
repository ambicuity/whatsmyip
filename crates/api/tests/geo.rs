// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! GeoLite2 City + ASN over MaxMind's public test databases.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::geo::{GeoDb, epoch_date};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const CITY: &str = "tests/data/GeoIP2-City-Test.mmdb";
const ASN: &str = "tests/data/GeoLite2-ASN-Test.mmdb";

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
