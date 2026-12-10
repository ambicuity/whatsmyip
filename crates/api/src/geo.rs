// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! GeoLite2 City and ASN. Files are read from disk, re-read when their mtime changes
//! (geoipupdate replaces them), and a file that fails to open never replaces good data.

use maxminddb::{Reader, geoip2};
use shared::api::{AsnProfile, IpInfo};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

pub const CITY_FILE: &str = "GeoLite2-City.mmdb";
pub const ASN_FILE: &str = "GeoLite2-ASN.mmdb";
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
    index: AsnIndex,
}

type Db = Reader<Vec<u8>>;

pub struct GeoDb {
    city: RwLock<Source>,
    asn: RwLock<Source>,
    data: RwLock<Arc<Loaded>>,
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
    /// `GeoLite2-City.mmdb` and `GeoLite2-ASN.mmdb` from `dir`; missing files start empty.
    pub fn open(dir: &Path) -> GeoDb {
        Self::open_files(dir.join(CITY_FILE), dir.join(ASN_FILE))
    }

    pub fn open_files(city: PathBuf, asn: PathBuf) -> GeoDb {
        let loaded = Loaded {
            city: mtime(&city).and_then(|_| open(&city)).map(Arc::new),
            asn: mtime(&asn).and_then(|_| open(&asn)).map(Arc::new),
            index: AsnIndex::new(),
        };
        let index = loaded.asn.as_deref().map(build_index).unwrap_or_default();
        GeoDb {
            city: RwLock::new(Source {
                mtime: mtime(&city),
                path: city,
            }),
            asn: RwLock::new(Source {
                mtime: mtime(&asn),
                path: asn,
            }),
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

    /// Everything known about `ip`; unknown parts stay `None`.
    pub fn lookup(&self, ip: IpAddr) -> IpInfo {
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
        })
    }

    /// Build dates of the City and ASN files, when loaded.
    pub fn builds(&self) -> (Option<String>, Option<String>) {
        let data = self.current();
        let date = |r: &Option<Arc<Db>>| r.as_ref().map(|r| epoch_date(r.metadata().build_epoch));
        (date(&data.city), date(&data.asn))
    }

    /// Re-opens files whose mtime changed. True when new data was swapped in.
    pub fn reload_if_changed(&self) -> bool {
        let city = changed(&self.city);
        let asn = changed(&self.asn);
        if city.is_none() && asn.is_none() {
            return false;
        }
        let old = self.current();
        let new_city = city.as_ref().map(|(p, _)| open(p));
        let new_asn = asn.as_ref().map(|(p, _)| open(p));
        if matches!(new_city, Some(None)) || matches!(new_asn, Some(None)) {
            return false; // keep the old data; try again when the file changes next
        }
        self.swap(old, new_city.flatten(), new_asn.flatten());
        mark(&self.city, city);
        mark(&self.asn, asn);
        true
    }

    fn swap(&self, old: Arc<Loaded>, city: Option<Db>, asn: Option<Db>) {
        let index = asn.as_ref().map(build_index);
        let next = Loaded {
            city: city.map(Arc::new).or_else(|| old.city.clone()),
            asn: asn.map(Arc::new).or_else(|| old.asn.clone()),
            index: index.unwrap_or_else(|| old.index.clone()),
        };
        if let Ok(mut d) = self.data.write() {
            *d = Arc::new(next);
        }
    }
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
    let parts = [rec.city.names.english, sub.and_then(|s| s.iso_code), code];
    let known: Vec<&str> = parts.into_iter().flatten().collect();
    info.location = (!known.is_empty()).then(|| known.join(", "));
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
