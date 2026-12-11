// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.5 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The runtime image must carry what the API needs at run time (Docker is not run in tests).

/// The Dockerfile's last stage, the one that ships.
fn runtime_stage() -> String {
    let file = std::fs::read_to_string("../../Dockerfile").unwrap_or_default();
    file.rfind("\nFROM ")
        .map(|start| file[start..].to_string())
        .unwrap_or_default()
}

#[test]
fn runtime_image_has_ca_certificates_for_https_lookups() {
    // reqwest's platform verifier reads the system roots; without them every Whois fails.
    let stage = runtime_stage();
    assert!(stage.contains("ca-certificates"), "{stage}");
}

#[test]
fn runtime_image_installs_mtr_with_raw_socket_capability() {
    let stage = runtime_stage();
    assert!(stage.contains("mtr-tiny"), "{stage}");
    assert!(
        stage.contains("cap_net_raw+ep /usr/bin/mtr-packet"),
        "{stage}"
    );
}

#[test]
fn mtr_packet_keeps_only_its_capability_not_setuid_root() {
    // mtr-tiny's install script may set u+s when setcap is not there yet.
    let stage = runtime_stage();
    let setcap = stage.find("setcap cap_net_raw+ep /usr/bin/mtr-packet");
    let clear = stage.find("chmod u-s /usr/bin/mtr-packet");
    assert!(
        matches!((setcap, clear), (Some(a), Some(b)) if b > a),
        "{stage}"
    );
}

#[test]
fn compose_passes_the_dns_leak_settings_and_publishes_port_53() {
    // Compose reads .env only to fill ${…}; a variable not listed never reaches the API.
    let compose = std::fs::read_to_string("../../compose.yml").unwrap_or_default();
    for key in ["LEAK_ZONE", "LEAK_NS", "LEAK_DNS_ADDR"] {
        assert!(
            compose.contains(&format!("{key}: ${{{key}:-}}")),
            "{key}: {compose}"
        );
    }
    assert!(
        compose.contains(":53:5353/udp\"") && compose.contains(":53:5353/tcp\""),
        "{compose}"
    );
    let stage = runtime_stage();
    assert!(stage.contains("EXPOSE 8090 5353/udp 5353/tcp"), "{stage}");
    assert!(
        !stage.contains("cap_net_bind_service"),
        "no extra capability: {stage}"
    );
}

#[test]
fn image_and_compose_give_the_database_a_writable_volume() {
    // The container is read_only: SQLite (and its WAL files) needs its own volume.
    let stage = runtime_stage();
    assert!(
        stage.contains("mkdir -p /data/db") && stage.contains("chown 65532:65532 /data/db"),
        "{stage}"
    );
    assert!(stage.contains("DATA_DIR=/data/db"), "{stage}");
    let compose = std::fs::read_to_string("../../compose.yml").unwrap_or_default();
    assert!(compose.contains("- db:/data/db"), "{compose}");
    assert!(compose.contains("\n  db:"), "{compose}");
}

#[test]
fn build_and_runtime_stages_use_the_same_debian_release() {
    // A binary linked against a newer glibc than the runtime's fails to start
    // ("GLIBC_2.38 not found"): the unpinned rust:*-slim tag moved to Debian 13.
    let file = std::fs::read_to_string("../../Dockerfile").unwrap_or_default();
    let froms: Vec<&str> = file.lines().filter(|l| l.starts_with("FROM ")).collect();
    assert_eq!(froms.len(), 2, "{froms:?}");
    assert!(froms[0].contains("-slim-bookworm "), "{}", froms[0]);
    assert!(froms[1].contains("debian:12-slim"), "{}", froms[1]);
}

/// One service's block of compose.yml: its name line and the lines indented under it.
fn compose_service(name: &str) -> String {
    let compose = std::fs::read_to_string("../../compose.yml").unwrap_or_default();
    let header = format!("  {name}:");
    let mut lines = compose.lines().skip_while(|l| *l != header);
    let Some(first) = lines.next() else {
        return String::new();
    };
    let body: Vec<&str> = lines
        .take_while(|l| l.is_empty() || l.starts_with("    "))
        .collect();
    format!("{first}\n{}", body.join("\n"))
}

#[test]
fn compose_has_a_dbip_downloader_on_its_own_volume_and_network() {
    let dbip = compose_service("dbip");
    for part in [
        "image: curlimages/curl:8.24.0",
        "- dbip:/data",
        "read_only: true",
        "https://download.db-ip.com/free/dbip-city-lite-$${month}.mmdb.gz",
        "date -u +%Y-%m",
        "--max-filesize 419430400",
        "gunzip -t /data/dbip-city-lite.mmdb.gz",
        "head -c 629145601 > /data/dbip-city-lite.mmdb.tmp",
        "-le 629145600",
        "mv /data/dbip-city-lite.mmdb.tmp /data/dbip-city-lite.mmdb",
        "sleep 604800",
        "- ALL",
        "no-new-privileges:true",
        "networks:\n      - dbip",
    ] {
        assert!(dbip.contains(part), "{part}: {dbip}");
    }
    for never in ["ports:", "geoip:", ":latest", "image: curlimages/curl\n"] {
        assert!(!dbip.contains(never), "{never}: {dbip}");
    }
    // The API reads the file by this name from the dbip volume, read-only, and is not on
    // the downloader's network.
    assert_eq!(api::geo::FALLBACK_FILE, "dbip-city-lite.mmdb");
    let api = compose_service("api");
    for part in [
        "- geoip:/data/geoip:ro",
        "- dbip:/data/dbip:ro",
        "DBIP_DIR: /data/dbip",
    ] {
        assert!(api.contains(part), "{part}: {api}");
    }
    assert!(!api.contains("networks:"), "{api}");
    let geoipupdate = compose_service("geoipupdate");
    assert!(!geoipupdate.contains("dbip"), "{geoipupdate}");
    let compose = std::fs::read_to_string("../../compose.yml").unwrap_or_default();
    assert!(
        compose.contains("\nvolumes:\n  geoip:\n  db:\n  dbip:\n"),
        "{compose}"
    );
    assert!(compose.contains("\nnetworks:\n  dbip:\n"), "{compose}");
}

#[test]
fn tls_checker_trusts_the_bundle_the_runtime_image_installs() {
    // Debian's ca-certificates writes this bundle; the checker reads it first after SSL_CERT_FILE.
    assert_eq!(
        api::tls::CA_BUNDLES[0],
        "/etc/ssl/certs/ca-certificates.crt"
    );
    assert!(runtime_stage().contains("ca-certificates"));
}

#[test]
fn compose_passes_the_optional_spamhaus_dqs_key() {
    let compose = std::fs::read_to_string("../../compose.yml").unwrap_or_default();
    assert!(
        compose.contains("SPAMHAUS_DQS_KEY: ${SPAMHAUS_DQS_KEY:-}"),
        "{compose}"
    );
}

#[test]
fn compose_has_an_ipinfo_downloader_that_needs_a_token() {
    let svc = compose_service("ipinfo");
    for part in [
        "image: curlimages/curl:8.24.0",
        "- dbip:/data",
        "read_only: true",
        "- ALL",
        "no-new-privileges:true",
        "networks:\n      - dbip",
        "IPINFO_TOKEN: ${IPINFO_TOKEN:-}",
        "https://ipinfo.io/data/ipinfo_lite.mmdb?token=$${IPINFO_TOKEN}",
        "--max-filesize 104857600",
        // IPinfo answers with a redirect to a signed download link.
        "-L --proto =https --proto-redir =https --max-redirs 3",
        // A short error page is never installed as the database.
        "-ge 1048576",
        "mv /data/ipinfo_lite.mmdb.tmp /data/ipinfo_lite.mmdb",
        "no IPINFO_TOKEN",
    ] {
        assert!(svc.contains(part), "{part}: {svc}");
    }
    for never in ["ports:", "geoip:", ":latest", "echo \"$${IPINFO_TOKEN}"] {
        assert!(!svc.contains(never), "{never}: {svc}");
    }
    // The API reads it beside the DB-IP file, under this name.
    assert_eq!(api::geo::IPINFO_FILE, "ipinfo_lite.mmdb");
}
