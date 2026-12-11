// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! GeoLite2 City and ASN, plus DB-IP City Lite as a city fallback. Files are read from
//! disk, re-read when their mtime changes (geoipupdate and the `dbip` service replace
//! them), and a file that fails to open never replaces good data.

use maxminddb::{Reader, geoip2};
use shared::api::{AsnProfile, IpInfo};
use shared::format::{SOURCE_DBIP, SOURCE_GEOLITE};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

pub const CITY_FILE: &str = "GeoLite2-City.mmdb";
pub const ASN_FILE: &str = "GeoLite2-ASN.mmdb";
/// DB-IP City Lite (CC BY 4.0), same GeoIP2 City layout; used only for a missing city.
pub const FALLBACK_FILE: &str = "dbip-city-lite.mmdb";
/// IPinfo Lite (country and ASN, CC BY-SA 4.0), read from the DB-IP directory. It only votes
/// on the country; no visitor data is sent anywhere.
pub const IPINFO_FILE: &str = "ipinfo_lite.mmdb";
const SECS_PER_DAY: u64 = 86_400;

/// ASN → (name, IPv4 prefixes, IPv6 prefixes, IPv4 addresses), built once per ASN file.
type AsnIndex = HashMap<u32, (Option<String>, u32, u32, u64)>;

struct Source {
    path: PathBuf,
    mtime: Option<SystemTime>,
}

#[derive(Default)]
struct Loaded {
    city: Option<Arc<Db>>,
    asn: Option<Arc<Db>>,
    fallback: Option<Arc<Db>>,
    ipinfo: Option<Arc<Db>>,
    index: AsnIndex,
}

type Db = Reader<Vec<u8>>;

pub struct GeoDb {
    city: RwLock<Source>,
    asn: RwLock<Source>,
    fallback: RwLock<Source>,
    ipinfo: RwLock<Source>,
    data: RwLock<Arc<Loaded>>,
}

/// What the fallback database says about an address that has a city there.
#[derive(Debug, Clone, PartialEq)]
pub struct FallbackCity<'a> {
    pub country_code: &'a str,
    pub city: &'a str,
    pub region: Option<&'a str>,
    pub region_code: Option<&'a str>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

impl<'a> FallbackCity<'a> {
    /// `None` unless the record names both a city and the country it is used in.
    pub fn from_record(rec: &geoip2::City<'a>) -> Option<Self> {
        let sub = rec.subdivisions.first();
        Some(FallbackCity {
            country_code: rec.country.iso_code?,
            city: city_name(rec.city.names.english?)?,
            region: sub.and_then(|s| s.names.english),
            region_code: sub.and_then(|s| s.iso_code),
            lat: rec.location.latitude,
            lng: rec.location.longitude,
        })
    }
}

/// DB-IP names some cities with a district, `Amsterdam (Amsterdam-Centrum)`; an
/// approximate place keeps only the city.
fn city_name(raw: &str) -> Option<&str> {
    let name = match raw.split_once(" (") {
        Some((city, _)) if raw.ends_with(')') => city,
        _ => raw,
    }
    .trim();
    (!name.is_empty()).then_some(name)
}

/// The fallback city to show, if any: only when GeoLite2 has no city, GeoLite2 knows the
/// country the address is used in (anycast addresses have none), and both name the same
/// country. Two sources agreeing on the country is what lets the city be shown at all.
pub fn fallback_city<'a, 'f>(
    primary_cc: Option<&str>,
    has_city: bool,
    fb: Option<&'f FallbackCity<'a>>,
) -> Option<&'f FallbackCity<'a>> {
    let fb = fb?;
    (!has_city && primary_cc? == fb.country_code).then_some(fb)
}

/// The country that outvotes GeoLite2's: DB-IP and IPinfo both name it and GeoLite2 names
/// another. `None` when GeoLite2 agrees with either, all three differ, a source is missing,
/// or GeoLite2 has no country of use (anycast stays unplaced).
pub fn majority_country<'a>(
    geolite: Option<&str>,
    dbip: Option<&'a str>,
    ipinfo: Option<&'a str>,
) -> Option<&'a str> {
    let (g, d, i) = (geolite?, dbip?, ipinfo?);
    (d == i && d != g).then_some(d)
}

/// Moves `info` to the country `code`: GeoLite2's city, region, coordinates and time zone
/// belonged to the outvoted country, so they go; DB-IP may give a city afterwards.
pub fn move_country(info: &mut IpInfo, code: &str, name: Option<&str>) {
    info.country_code = Some(code.to_string());
    info.country = Some(name.unwrap_or(code).to_string());
    info.city = None;
    info.city_source = None;
    info.region = None;
    info.lat = None;
    info.lng = None;
    info.timezone = None;
    info.location = Some(code.to_string());
}

/// The fields of an IPinfo Lite record this module reads.
#[derive(serde::Deserialize)]
struct Lite<'a> {
    country_code: Option<&'a str>,
    country: Option<&'a str>,
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn open(path: &Path) -> Option<Db> {
    match Reader::open_readfile(path) {
        Ok(r) => Some(r),
        Err(e) => {
            eprintln!("geoip: cannot open {}: {e}", path.display());
            None
        }
    }
}

fn build_index(reader: &Db) -> AsnIndex {
    let mut index = AsnIndex::new();
    let Ok(networks) = reader.networks(Default::default()) else {
        return index;
    };
    for item in networks.flatten() {
        let (Ok(net), Ok(Some(rec))) = (item.network(), item.decode::<geoip2::Asn>()) else {
            continue;
        };
        let Some(n) = rec.autonomous_system_number else {
            continue;
        };
        let e = index.entry(n).or_insert((None, 0, 0, 0));
        if e.0.is_none() {
            e.0 = rec.autonomous_system_organization.map(str::to_string);
        }
        if net.ip().is_ipv4() {
            e.1 += 1;
            e.3 += 1u64 << (32 - u32::from(net.prefix().min(32)));
        } else {
            e.2 += 1
        }
    }
    index
}

/// Days since 1970-01-01 → `YYYY-MM-DD` (proleptic Gregorian, H. Hinnant's algorithm).
pub fn epoch_date(secs: u64) -> String {
    let z = (secs / SECS_PER_DAY) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

impl GeoDb {
    /// `GeoLite2-City.mmdb`, `GeoLite2-ASN.mmdb` and `dbip-city-lite.mmdb` from `dir`;
    /// missing files start empty.
    pub fn open(dir: &Path) -> GeoDb {
        Self::open_dirs(dir, dir)
    }

    /// GeoLite2 files from `geoip`, the DB-IP fallback from `dbip` (its own volume).
    pub fn open_dirs(geoip: &Path, dbip: &Path) -> GeoDb {
        Self::open_all(
            geoip.join(CITY_FILE),
            geoip.join(ASN_FILE),
            dbip.join(FALLBACK_FILE),
            dbip.join(IPINFO_FILE),
        )
    }

    /// City and ASN files only, no fallback.
    pub fn open_files(city: PathBuf, asn: PathBuf) -> GeoDb {
        Self::open_paths(city, asn, PathBuf::new())
    }

    pub fn open_paths(city: PathBuf, asn: PathBuf, fallback: PathBuf) -> GeoDb {
        Self::open_all(city, asn, fallback, PathBuf::new())
    }

    pub fn open_all(city: PathBuf, asn: PathBuf, fallback: PathBuf, ipinfo: PathBuf) -> GeoDb {
        let first = |p: &Path| mtime(p).and_then(|_| open(p)).map(Arc::new);
        let loaded = Loaded {
            city: first(&city),
            asn: first(&asn),
            fallback: first(&fallback),
            ipinfo: first(&ipinfo),
            index: AsnIndex::new(),
        };
        let index = loaded.asn.as_deref().map(build_index).unwrap_or_default();
        GeoDb {
            city: source(city),
            asn: source(asn),
            fallback: source(fallback),
            ipinfo: source(ipinfo),
            data: RwLock::new(Arc::new(Loaded { index, ..loaded })),
        }
    }

    /// No data at all: every lookup answers with nulls.
    pub fn empty() -> GeoDb {
        Self::open_files(PathBuf::new(), PathBuf::new())
    }

    fn current(&self) -> Arc<Loaded> {
        self.data.read().map(|d| Arc::clone(&d)).unwrap_or_default()
    }

    /// Everything known about `ip`; unknown parts stay `None`. A missing city may come
    /// from DB-IP ([`fallback_city`]), marked by `city_source`.
    pub fn lookup(&self, ip: IpAddr) -> IpInfo {
        self.lookup_with(ip, true)
    }

    /// GeoLite2 only, for answers that cannot say where a city came from (trace hops,
    /// DNS leak resolvers): there a DB-IP city could not be marked approximate.
    pub fn lookup_geolite(&self, ip: IpAddr) -> IpInfo {
        self.lookup_with(ip, false)
    }

    fn lookup_with(&self, ip: IpAddr, use_fallback: bool) -> IpInfo {
        let data = self.current();
        let mut info = IpInfo::new(ip.to_string());
        if let Some(r) = &data.asn
            && let Ok(Some(rec)) = r.lookup(ip).and_then(|l| l.decode::<geoip2::Asn>())
        {
            fill_asn(&mut info, &rec);
        }
        if let Some(r) = &data.city
            && let Ok(Some(rec)) = r.lookup(ip).and_then(|l| l.decode::<geoip2::City>())
        {
            fill_city(&mut info, &rec);
            if use_fallback {
                fill_fallbacks(&mut info, &data, ip, rec.country.iso_code);
            }
        }
        info
    }

    /// The CIDR of the GeoLite2 record holding `ip` (City, else ASN).
    pub fn network(&self, ip: IpAddr) -> Option<String> {
        let data = self.current();
        [&data.city, &data.asn].into_iter().flatten().find_map(|r| {
            let found = r.lookup(ip).ok()?;
            found.has_data().then_some(())?;
            found.network().ok().map(|n| n.to_string())
        })
    }

    pub fn asn_profile(&self, asn: u32) -> Option<AsnProfile> {
        let data = self.current();
        let (name, v4, v6, addresses) = data.index.get(&asn)?;
        Some(AsnProfile {
            asn: format!("AS{asn}"),
            name: name.clone().unwrap_or_default(),
            prefixes_v4: *v4,
            prefixes_v6: *v6,
            ipv4_addresses: *addresses,
            announced_v4: None,
            announced_v6: None,
        })
    }

    /// Build dates of the City and ASN files, when loaded.
    pub fn builds(&self) -> (Option<String>, Option<String>) {
        let data = self.current();
        let date = |r: &Option<Arc<Db>>| r.as_ref().map(|r| epoch_date(r.metadata().build_epoch));
        (date(&data.city), date(&data.asn))
    }

    /// Build date of the DB-IP fallback file, when loaded.
    pub fn fallback_build(&self) -> Option<String> {
        let data = self.current();
        data.fallback
            .as_ref()
            .map(|r| epoch_date(r.metadata().build_epoch))
    }

    /// Build date of the IPinfo Lite file, when loaded.
    pub fn ipinfo_build(&self) -> Option<String> {
        let data = self.current();
        data.ipinfo
            .as_ref()
            .map(|r| epoch_date(r.metadata().build_epoch))
    }

    /// Re-opens files whose mtime changed. True when new data was swapped in.
    pub fn reload_if_changed(&self) -> bool {
        let city = changed(&self.city);
        let asn = changed(&self.asn);
        let fallback = changed(&self.fallback);
        let ipinfo = changed(&self.ipinfo);
        if city.is_none() && asn.is_none() && fallback.is_none() && ipinfo.is_none() {
            return false;
        }
        let old = self.current();
        let reopen = |c: &Option<(PathBuf, Option<SystemTime>)>| c.as_ref().map(|(p, _)| open(p));
        let fresh = [
            reopen(&city),
            reopen(&asn),
            reopen(&fallback),
            reopen(&ipinfo),
        ];
        if fresh.iter().any(|f| matches!(f, Some(None))) {
            return false; // keep the old data; try again when the file changes next
        }
        let [new_city, new_asn, new_fallback, new_ipinfo] = fresh.map(Option::flatten);
        self.swap(old, [new_city, new_asn, new_fallback, new_ipinfo]);
        mark(&self.city, city);
        mark(&self.asn, asn);
        mark(&self.fallback, fallback);
        mark(&self.ipinfo, ipinfo);
        true
    }

    /// `fresh` is `[city, asn, fallback, ipinfo]`; a `None` keeps the old file.
    fn swap(&self, old: Arc<Loaded>, fresh: [Option<Db>; 4]) {
        let [city, asn, fallback, ipinfo] = fresh;
        let index = asn.as_ref().map(build_index);
        let next = Loaded {
            city: city.map(Arc::new).or_else(|| old.city.clone()),
            asn: asn.map(Arc::new).or_else(|| old.asn.clone()),
            fallback: fallback.map(Arc::new).or_else(|| old.fallback.clone()),
            ipinfo: ipinfo.map(Arc::new).or_else(|| old.ipinfo.clone()),
            index: index.unwrap_or_else(|| old.index.clone()),
        };
        if let Ok(mut d) = self.data.write() {
            *d = Arc::new(next);
        }
    }
}

fn source(path: PathBuf) -> RwLock<Source> {
    RwLock::new(Source {
        mtime: mtime(&path),
        path,
    })
}

/// `Some((path, new mtime))` when the file exists and its mtime differs from the last load.
fn changed(src: &RwLock<Source>) -> Option<(PathBuf, Option<SystemTime>)> {
    let s = src.read().ok()?;
    let now = mtime(&s.path);
    (now.is_some() && now != s.mtime).then(|| (s.path.clone(), now))
}

fn mark(src: &RwLock<Source>, update: Option<(PathBuf, Option<SystemTime>)>) {
    if let (Some((_, m)), Ok(mut s)) = (update, src.write()) {
        s.mtime = m;
    }
}

fn fill_asn(info: &mut IpInfo, rec: &geoip2::Asn) {
    let Some(n) = rec.autonomous_system_number else {
        return;
    };
    let org = rec.autonomous_system_organization.map(str::to_string);
    info.asn = Some(match &org {
        Some(o) => format!("AS{n} ({o})"),
        None => format!("AS{n}"),
    });
    info.asn_number = Some(n);
    info.org = org;
}

type Country<'a> = (Option<&'a str>, Option<&'a str>);

/// The country (name, ISO code) an address is used in; for anycast addresses, which have
/// none (1.1.1.1, 9.9.9.9), the country the block is registered in.
fn country_or_registered<'a>(used: Country<'a>, registered: Country<'a>) -> Country<'a> {
    if used.1.is_some() { used } else { registered }
}

fn fill_city(info: &mut IpInfo, rec: &geoip2::City) {
    let sub = rec.subdivisions.first();
    info.city = rec.city.names.english.map(str::to_string);
    info.city_source = info.city.as_ref().map(|_| SOURCE_GEOLITE.to_string());
    info.region = sub.and_then(|s| s.names.english).map(str::to_string);
    let (country, code) = country_or_registered(
        (rec.country.names.english, rec.country.iso_code),
        (
            rec.registered_country.names.english,
            rec.registered_country.iso_code,
        ),
    );
    info.country = country.map(str::to_string);
    info.country_code = code.map(str::to_string);
    info.lat = rec.location.latitude;
    info.lng = rec.location.longitude;
    info.timezone = rec.location.time_zone.map(str::to_string);
    info.location = location([rec.city.names.english, sub.and_then(|s| s.iso_code), code]);
}

/// `City, SUB, CC` from whichever parts are known.
fn location(parts: [Option<&str>; 3]) -> Option<String> {
    let known: Vec<&str> = parts.into_iter().flatten().collect();
    (!known.is_empty()).then(|| known.join(", "))
}

/// City, region and coordinates from DB-IP when [`fallback_city`] allows it; the country
/// and time zone stay GeoLite2's.
fn fill_fallback(info: &mut IpInfo, fb: &Db, ip: IpAddr, used_cc: Option<&str>) {
    let Ok(Some(rec)) = fb.lookup(ip).and_then(|l| l.decode::<geoip2::City>()) else {
        return;
    };
    let found = FallbackCity::from_record(&rec);
    let Some(f) = fallback_city(used_cc, info.city.is_some(), found.as_ref()) else {
        return;
    };
    info.city = Some(f.city.to_string());
    info.city_source = Some(SOURCE_DBIP.to_string());
    info.region = f.region.map(str::to_string);
    info.lat = f.lat;
    info.lng = f.lng;
    info.location = location([Some(f.city), f.region_code, Some(f.country_code)]);
}

/// IPinfo's country for `ip`, with its name.
fn ipinfo_country(db: &Db, ip: IpAddr) -> Option<(&str, Option<&str>)> {
    let rec = db.lookup(ip).ok()?.decode::<Lite>().ok()??;
    Some((rec.country_code?, rec.country))
}

/// DB-IP's country of use for `ip`.
fn dbip_country(db: &Db, ip: IpAddr) -> Option<&str> {
    let rec = db.lookup(ip).ok()?.decode::<geoip2::City>().ok()??;
    rec.country.iso_code
}

/// The country vote (when IPinfo is there), then DB-IP's city where GeoLite2 has none.
fn fill_fallbacks(info: &mut IpInfo, data: &Loaded, ip: IpAddr, geolite_cc: Option<&str>) {
    let Some(fb) = &data.fallback else {
        return;
    };
    let ipinfo = data.ipinfo.as_deref().and_then(|db| ipinfo_country(db, ip));
    let winner = majority_country(geolite_cc, dbip_country(fb, ip), ipinfo.map(|i| i.0));
    let used_cc = match winner {
        Some(code) => {
            move_country(info, code, ipinfo.and_then(|i| i.1));
            Some(code)
        }
        None => geolite_cc,
    };
    if info.city.is_none() {
        fill_fallback(info, fb, ip, used_cc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amsterdam() -> FallbackCity<'static> {
        FallbackCity {
            country_code: "NL",
            city: "Amsterdam",
            region: Some("North Holland"),
            region_code: None,
            lat: Some(52.37),
            lng: Some(4.89),
        }
    }

    #[test]
    fn fallback_fills_city_only_when_countries_agree() {
        let fb = amsterdam();
        assert_eq!(fallback_city(Some("NL"), false, Some(&fb)), Some(&fb));
        assert_eq!(fallback_city(Some("DE"), false, Some(&fb)), None);
        assert_eq!(fallback_city(Some("NL"), false, None), None);
    }

    #[test]
    fn anycast_without_country_keeps_no_city() {
        // GeoLite2 has no country of use for 1.1.1.1 and 9.9.9.9; DB-IP names one anyway.
        assert_eq!(fallback_city(None, false, Some(&amsterdam())), None);
    }

    #[test]
    fn geolite_city_is_never_replaced() {
        assert_eq!(fallback_city(Some("NL"), true, Some(&amsterdam())), None);
    }

    #[test]
    fn district_is_dropped_from_a_fallback_city_name() {
        assert_eq!(
            city_name("Amsterdam (Amsterdam-Centrum)"),
            Some("Amsterdam")
        );
        assert_eq!(city_name("Frankfurt am Main"), Some("Frankfurt am Main"));
        assert_eq!(city_name("Odd (name"), Some("Odd (name"));
        assert_eq!(city_name("  "), None);
    }

    #[test]
    fn location_joins_known_parts() {
        assert_eq!(
            location([Some("Amsterdam"), None, Some("NL")]).as_deref(),
            Some("Amsterdam, NL")
        );
        assert_eq!(location([None, None, None]), None);
    }

    #[test]
    fn anycast_addresses_fall_back_to_the_registered_country() {
        let au = (Some("Australia"), Some("AU"));
        let us = (Some("United States"), Some("US"));
        assert_eq!(country_or_registered((None, None), au), au);
        assert_eq!(country_or_registered(us, au), us, "where it is used wins");
        assert_eq!(
            country_or_registered((None, None), (None, None)),
            (None, None)
        );
    }

    #[test]
    fn two_sources_agreeing_outvote_geolite_on_the_country() {
        // Seen on production: Wikimedia's 91.198.174.192, MaxMind US, DB-IP and IPinfo NL.
        assert_eq!(
            majority_country(Some("US"), Some("NL"), Some("NL")),
            Some("NL")
        );
        assert_eq!(
            majority_country(Some("FR"), Some("SE"), Some("SE")),
            Some("SE")
        );
        // GeoLite2 agrees with one of them: it stands.
        assert_eq!(majority_country(Some("US"), Some("CA"), Some("US")), None);
        assert_eq!(majority_country(Some("US"), Some("US"), Some("NL")), None);
        // All three differ, or a source is missing: no majority, nothing changes.
        assert_eq!(majority_country(Some("NL"), Some("GB"), Some("CZ")), None);
        assert_eq!(majority_country(Some("US"), Some("NL"), None), None);
        assert_eq!(majority_country(Some("US"), None, Some("NL")), None);
        // Anycast (no country of use in GeoLite2) is never moved to one place.
        assert_eq!(majority_country(None, Some("AU"), Some("AU")), None);
    }

    #[test]
    fn an_outvoted_country_drops_what_belonged_to_it() {
        let mut info = IpInfo {
            country: Some("United States".into()),
            country_code: Some("US".into()),
            city: Some("Ashburn".into()),
            city_source: Some(SOURCE_GEOLITE.into()),
            region: Some("Virginia".into()),
            lat: Some(39.0),
            lng: Some(-77.5),
            timezone: Some("America/New_York".into()),
            location: Some("Ashburn, VA, US".into()),
            ..IpInfo::new("91.198.174.192".into())
        };
        move_country(&mut info, "NL", Some("Netherlands"));
        assert_eq!(info.country_code.as_deref(), Some("NL"));
        assert_eq!(info.country.as_deref(), Some("Netherlands"));
        assert_eq!(
            (info.city.as_deref(), info.city_source.as_deref()),
            (None, None)
        );
        assert_eq!(
            (info.region.as_deref(), info.lat, info.lng),
            (None, None, None)
        );
        assert_eq!(
            info.timezone, None,
            "a time zone for the wrong country is not shown"
        );
        assert_eq!(info.location.as_deref(), Some("NL"));
        // Without a country name, the code stands in for it.
        let mut bare = IpInfo::new("1.2.3.4".into());
        move_country(&mut bare, "SE", None);
        assert_eq!(bare.country.as_deref(), Some("SE"));
    }

    /// Real file: `IPINFO_LITE=<path to ipinfo_lite.mmdb> cargo test -p api real_ipinfo
    /// -- --ignored --nocapture` (IPinfo's public sample works).
    #[test]
    #[ignore = "needs an IPinfo Lite file"]
    fn real_ipinfo() {
        let path = std::env::var("IPINFO_LITE").expect("IPINFO_LITE");
        let db = open(Path::new(&path)).expect("opens");
        let mut seen = 0;
        for item in db.networks(Default::default()).unwrap().flatten().take(5) {
            let net = item.network().unwrap();
            let (code, name) = ipinfo_country(&db, net.ip()).expect("country_code decodes");
            println!("{net} -> {code} {name:?}");
            assert_eq!(code.len(), 2);
            seen += 1;
        }
        assert!(seen > 0);
    }
}
