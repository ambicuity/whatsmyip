// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings from the environment: `BIND_ADDR`, `GEOIP_DIR`, `OUI_PATH`, `ORIGIN_SECRET`, `MTR_BIN`.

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
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub geoip_dir: PathBuf,
    pub oui_path: PathBuf,
    pub origin_secret: Option<String>,
    /// The `mtr` binary; found on `PATH` unless set.
    pub mtr_bin: PathBuf,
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
        Ok(Config {
            bind,
            geoip_dir: PathBuf::from(get("GEOIP_DIR", DEFAULT_GEOIP_DIR)),
            oui_path: PathBuf::from(get("OUI_PATH", DEFAULT_OUI_PATH)),
            origin_secret,
            mtr_bin: PathBuf::from(get("MTR_BIN", DEFAULT_MTR_BIN)),
        })
    }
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
    fn config_requires_secret_off_loopback() {
        let err = from(&[("BIND_ADDR", "0.0.0.0:8090")]).unwrap_err();
        assert!(err.to_string().contains("ORIGIN_SECRET"), "{err}");
        let secret = "b".repeat(32);
        assert!(from(&[("BIND_ADDR", "0.0.0.0:8090"), ("ORIGIN_SECRET", &secret)]).is_ok());
        assert!(from(&[("BIND_ADDR", "[::1]:8090")]).is_ok());
    }
}
