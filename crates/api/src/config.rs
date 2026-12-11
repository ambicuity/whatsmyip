// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings from the environment: `BIND_ADDR`, `GEOIP_DIR`, `DBIP_DIR` (default: `GEOIP_DIR`),
//! `OUI_PATH`, `ORIGIN_SECRET`, `MTR_BIN`,
//! the DNS leak listener's `LEAK_ZONE`, `LEAK_NS`, `LEAK_DNS_ADDR` (all three or none), and
//! the optional `SPAMHAUS_DQS_KEY`.

use std::net::SocketAddr;
use std::path::PathBuf;

const DEFAULT_BIND: &str = "127.0.0.1:8090";
const DEFAULT_GEOIP_DIR: &str = "./data/geoip";
const DEFAULT_OUI_PATH: &str = "./data/oui.csv";
const DEFAULT_MTR_BIN: &str = "mtr";
/// Shortest accepted Worker secret (`.env.example` asks for 32 random bytes as hex).
const MIN_SECRET_LEN: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("BIND_ADDR must be an address and port such as 127.0.0.1:8090")]
    BindAddr,
    #[error("ORIGIN_SECRET must be at least {MIN_SECRET_LEN} characters (32 random bytes as hex)")]
    ShortSecret,
    #[error("ORIGIN_SECRET must be set when BIND_ADDR is not a loopback address")]
    MissingSecret,
    #[error("LEAK_ZONE, LEAK_NS and LEAK_DNS_ADDR must be set together (missing {0})")]
    LeakPartial(&'static str),
    #[error("{0} must be a domain name such as leak.example.net")]
    LeakName(&'static str),
    #[error("LEAK_DNS_ADDR must be an address and port such as 0.0.0.0:53")]
    LeakAddr,
    #[error(
        "SPAMHAUS_DQS_KEY must be 16 to 64 letters and digits (the key from the Spamhaus DQS account)"
    )]
    DqsKey,
}

/// Where the DNS leak listener answers, and for which zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakConfig {
    pub zone: String,
    pub ns: String,
    pub addr: SocketAddr,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub geoip_dir: PathBuf,
    /// Where `dbip-city-lite.mmdb` is read from; the GeoLite2 directory unless set.
    pub dbip_dir: PathBuf,
    pub oui_path: PathBuf,
    pub origin_secret: Option<String>,
    /// The `mtr` binary; found on `PATH` unless set.
    pub mtr_bin: PathBuf,
    /// `None`: no listener, and the DNS leak tests read "not available".
    pub leak: Option<LeakConfig>,
    /// SQLite's directory; `None`: no status history and no share links.
    pub data_dir: Option<PathBuf>,
    /// Spamhaus DQS; `None`: Spamhaus ZEN is asked through its public zone.
    pub spamhaus_dqs_key: Option<crate::dnsbl::DqsKey>,
}

impl Config {
    pub fn from_env() -> Result<Config, ConfigError> {
        Self::from_vars(|k| std::env::var(k).ok())
    }

    /// Builds the config from a lookup function, so tests never touch the process env.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let get = |k: &str, default: &str| {
            var(k)
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| default.into())
        };
        let bind: SocketAddr = get("BIND_ADDR", DEFAULT_BIND)
            .trim()
            .parse()
            .map_err(|_| ConfigError::BindAddr)?;
        let origin_secret = var("ORIGIN_SECRET")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if origin_secret
            .as_ref()
            .is_some_and(|s| s.len() < MIN_SECRET_LEN)
        {
            return Err(ConfigError::ShortSecret);
        }
        // Without the secret every Worker request would share Cloudflare's addresses:
        // wrong /ip answers and one rate-limit bucket for everyone. Only local runs may skip it.
        if origin_secret.is_none() && !bind.ip().is_loopback() {
            return Err(ConfigError::MissingSecret);
        }
        let geoip_dir = get("GEOIP_DIR", DEFAULT_GEOIP_DIR);
        Ok(Config {
            bind,
            dbip_dir: PathBuf::from(get("DBIP_DIR", &geoip_dir)),
            geoip_dir: PathBuf::from(geoip_dir),
            oui_path: PathBuf::from(get("OUI_PATH", DEFAULT_OUI_PATH)),
            origin_secret,
            mtr_bin: PathBuf::from(get("MTR_BIN", DEFAULT_MTR_BIN)),
            leak: leak(&var)?,
            data_dir: var("DATA_DIR")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            spamhaus_dqs_key: dqs_key(&var)?,
        })
    }
}

/// The optional Spamhaus DQS key; refused (without echoing it) unless letters and digits.
fn dqs_key(
    var: &impl Fn(&str) -> Option<String>,
) -> Result<Option<crate::dnsbl::DqsKey>, ConfigError> {
    let Some(raw) = var("SPAMHAUS_DQS_KEY")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    else {
        return Ok(None);
    };
    crate::dnsbl::DqsKey::parse(&raw)
        .map(Some)
        .ok_or(ConfigError::DqsKey)
}

/// The leak listener's settings: all three, or none.
fn leak(var: &impl Fn(&str) -> Option<String>) -> Result<Option<LeakConfig>, ConfigError> {
    let keys = ["LEAK_ZONE", "LEAK_NS", "LEAK_DNS_ADDR"];
    let values = keys.map(|k| {
        var(k)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    });
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    let [zone, ns, addr] = values;
    let need = |v: Option<String>, k: &'static str| v.ok_or(ConfigError::LeakPartial(k));
    let (zone, ns, addr) = (
        need(zone, keys[0])?,
        need(ns, keys[1])?,
        need(addr, keys[2])?,
    );
    let name = |v: &str, k: &'static str| {
        shared::validate::parse_domain(v).map_err(|_| ConfigError::LeakName(k))
    };
    Ok(Some(LeakConfig {
        zone: name(&zone, keys[0])?,
        ns: name(&ns, keys[1])?,
        addr: addr.parse().map_err(|_| ConfigError::LeakAddr)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn from(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_vars(|k| map.get(k).cloned())
    }

    #[test]
    fn config_defaults() {
        let c = from(&[]).unwrap();
        assert_eq!(c.bind.to_string(), "127.0.0.1:8090");
        assert_eq!(c.geoip_dir, PathBuf::from("./data/geoip"));
        assert_eq!(c.oui_path, PathBuf::from("./data/oui.csv"));
        assert!(c.origin_secret.is_none());
        assert!(
            from(&[("ORIGIN_SECRET", "  ")])
                .unwrap()
                .origin_secret
                .is_none()
        );
    }

    #[test]
    fn config_reads_values() {
        let secret = "a".repeat(64);
        let c = from(&[
            ("BIND_ADDR", "0.0.0.0:9000"),
            ("GEOIP_DIR", "/data/geoip"),
            ("ORIGIN_SECRET", &secret),
        ])
        .unwrap();
        assert_eq!(c.bind.port(), 9000);
        assert_eq!(c.geoip_dir, PathBuf::from("/data/geoip"));
        assert_eq!(c.origin_secret.as_deref(), Some(secret.as_str()));
    }

    #[test]
    fn dbip_dir_defaults_to_the_geoip_dir_and_can_be_set_apart() {
        assert_eq!(from(&[]).unwrap().dbip_dir, PathBuf::from("./data/geoip"));
        let same = from(&[("GEOIP_DIR", "/data/geoip")]).unwrap();
        assert_eq!(same.dbip_dir, PathBuf::from("/data/geoip"));
        let apart = from(&[("GEOIP_DIR", "/data/geoip"), ("DBIP_DIR", "/data/dbip")]).unwrap();
        assert_eq!(apart.geoip_dir, PathBuf::from("/data/geoip"));
        assert_eq!(apart.dbip_dir, PathBuf::from("/data/dbip"));
        let blank = from(&[("GEOIP_DIR", "/g"), ("DBIP_DIR", "  ")]).unwrap();
        assert_eq!(blank.dbip_dir, PathBuf::from("/g"));
    }

    #[test]
    fn mtr_bin_defaults_to_mtr_and_can_be_set() {
        assert_eq!(from(&[]).unwrap().mtr_bin, PathBuf::from("mtr"));
        let c = from(&[("MTR_BIN", "/usr/sbin/mtr")]).unwrap();
        assert_eq!(c.mtr_bin, PathBuf::from("/usr/sbin/mtr"));
    }

    #[test]
    fn config_rejects_bad_bind_addr() {
        let err = from(&[("BIND_ADDR", "localhost")]).unwrap_err();
        assert!(err.to_string().contains("BIND_ADDR"), "{err}");
    }

    #[test]
    fn config_rejects_a_short_secret() {
        let err = from(&[("ORIGIN_SECRET", "short")]).unwrap_err();
        assert!(err.to_string().contains("ORIGIN_SECRET"), "{err}");
        assert!(
            !err.to_string().contains("short"),
            "the value is never echoed"
        );
    }

    #[test]
    fn leak_listener_is_off_unless_all_three_are_set() {
        assert!(from(&[]).unwrap().leak.is_none());
        let c = from(&[
            ("LEAK_ZONE", "Leak.Example.net."),
            ("LEAK_NS", "ns.example.net"),
            ("LEAK_DNS_ADDR", "127.0.0.1:5353"),
        ])
        .unwrap();
        let l = c.leak.unwrap();
        assert_eq!(l.zone, "leak.example.net");
        assert_eq!(l.ns, "ns.example.net");
        assert_eq!(l.addr.port(), 5353);
        let err = from(&[("LEAK_ZONE", "leak.example.net")]).unwrap_err();
        assert!(err.to_string().contains("LEAK_NS"), "{err}");
    }

    #[test]
    fn spamhaus_dqs_key_is_optional_and_checked() {
        assert!(from(&[]).unwrap().spamhaus_dqs_key.is_none());
        assert!(
            from(&[("SPAMHAUS_DQS_KEY", " ")])
                .unwrap()
                .spamhaus_dqs_key
                .is_none()
        );
        let key = "abcdefghij0123456789klmnop";
        let c = from(&[("SPAMHAUS_DQS_KEY", &format!(" {key} "))]).unwrap();
        assert_eq!(c.spamhaus_dqs_key.as_ref().unwrap().as_str(), key);
        assert!(!format!("{c:?}").contains(key), "Debug never shows the key");
        for bad in [
            "abc.def.ghij0123456789",
            "short",
            "key with spaces 0123456789",
            &"a".repeat(65),
        ] {
            let err = from(&[("SPAMHAUS_DQS_KEY", bad)]).unwrap_err();
            assert!(err.to_string().contains("SPAMHAUS_DQS_KEY"), "{err}");
            assert!(!err.to_string().contains(bad), "the value is never echoed");
        }
    }

    #[test]
    fn data_dir_is_optional() {
        assert_eq!(from(&[]).unwrap().data_dir, None);
        let c = from(&[("DATA_DIR", " /data/db ")]).unwrap();
        assert_eq!(c.data_dir, Some(PathBuf::from("/data/db")));
    }

    #[test]
    fn leak_settings_are_checked() {
        let bad_zone = from(&[
            ("LEAK_ZONE", "not a domain"),
            ("LEAK_NS", "ns.example.net"),
            ("LEAK_DNS_ADDR", "127.0.0.1:53"),
        ]);
        assert!(bad_zone.unwrap_err().to_string().contains("LEAK_ZONE"));
        let bad_addr = from(&[
            ("LEAK_ZONE", "leak.example.net"),
            ("LEAK_NS", "ns.example.net"),
            ("LEAK_DNS_ADDR", "port 53"),
        ]);
        assert!(bad_addr.unwrap_err().to_string().contains("LEAK_DNS_ADDR"));
    }

    #[test]
    fn config_requires_secret_off_loopback() {
        let err = from(&[("BIND_ADDR", "0.0.0.0:8090")]).unwrap_err();
        assert!(err.to_string().contains("ORIGIN_SECRET"), "{err}");
        let secret = "b".repeat(32);
        assert!(from(&[("BIND_ADDR", "0.0.0.0:8090"), ("ORIGIN_SECRET", &secret)]).is_ok());
        assert!(from(&[("BIND_ADDR", "[::1]:8090")]).is_ok());
    }
}
