// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Global Latency Test: the AWS regions the visitor's browser times, and the numbers
//! drawn from those timings.

/// One AWS region the browser times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// Airport-style code shown on the tile.
    pub code: &'static str,
    /// AWS region name.
    pub region: &'static str,
    pub city: &'static str,
    /// Country as the matrix writes it after the city.
    pub country: &'static str,
    pub lat: f64,
    pub lng: f64,
}

pub const REGIONS: [Region; 5] = [
    Region {
        code: "IAD",
        region: "us-east-1",
        city: "N. Virginia",
        country: "USA",
        lat: 38.95,
        lng: -77.45,
    },
    Region {
        code: "SFO",
        region: "us-west-1",
        city: "N. California",
        country: "USA",
        lat: 37.62,
        lng: -122.38,
    },
    Region {
        code: "LHR",
        region: "eu-west-2",
        city: "London",
        country: "UK",
        lat: 51.47,
        lng: -0.45,
    },
    Region {
        code: "FRA",
        region: "eu-central-1",
        city: "Frankfurt",
        country: "DE",
        lat: 50.03,
        lng: 8.57,
    },
    Region {
        code: "NRT",
        region: "ap-northeast-1",
        city: "Tokyo",
        country: "JP",
        lat: 35.77,
        lng: 140.39,
    },
];

/// The region's DynamoDB health endpoint: tiny, uncached, answers from inside the region.
pub fn url(r: &Region) -> String {
    format!("https://dynamodb.{}.amazonaws.com/ping", r.region)
}

/// What a region's timings come to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeStats {
    /// Median of the requests that answered.
    pub ms: f64,
    /// Mean change between consecutive answered requests.
    pub jitter_ms: f64,
    /// Requests that failed or timed out, in percent.
    pub loss_pct: f64,
}

/// `None` when no request answered.
pub fn stats(samples: &[Option<f64>]) -> Option<EdgeStats> {
    let ok: Vec<f64> = samples.iter().flatten().copied().collect();
    if ok.is_empty() {
        return None;
    }
    let mut sorted = ok.clone();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    let ms = if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    };
    let steps: Vec<f64> = ok.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let jitter_ms = if steps.is_empty() {
        0.0
    } else {
        steps.iter().sum::<f64>() / steps.len() as f64
    };
    let failed = samples.len() - ok.len();
    let loss_pct = failed as f64 * 100.0 / samples.len() as f64;
    Some(EdgeStats {
        ms,
        jitter_ms,
        loss_pct,
    })
}

/// Tile badge for a median latency.
pub fn badge(ms: f64) -> &'static str {
    if ms < 50.0 {
        "Excellent"
    } else if ms < 120.0 {
        "Good"
    } else {
        "Fair"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_regions_with_ping_urls() {
        assert_eq!(REGIONS.len(), 5);
        let codes: Vec<&str> = REGIONS.iter().map(|r| r.code).collect();
        assert_eq!(codes, ["IAD", "SFO", "LHR", "FRA", "NRT"]);
        assert_eq!(
            url(&REGIONS[2]),
            "https://dynamodb.eu-west-2.amazonaws.com/ping"
        );
    }

    #[test]
    fn stats_use_successes_and_count_failures_as_loss() {
        assert_eq!(stats(&[]), None);
        assert_eq!(stats(&[None, None]), None);
        let s = stats(&[Some(30.0), Some(34.0), Some(32.0)]).unwrap();
        assert_eq!(s.ms, 32.0);
        assert_eq!(s.jitter_ms, 3.0);
        assert_eq!(s.loss_pct, 0.0);
        let s = stats(&[Some(40.0), None, Some(40.0), Some(44.0)]).unwrap();
        assert_eq!(s.loss_pct, 25.0);
        assert_eq!(s.ms, 40.0);
        assert_eq!(s.jitter_ms, 2.0);
        assert_eq!(stats(&[Some(12.0)]).unwrap().jitter_ms, 0.0);
    }

    #[test]
    fn badges_by_latency() {
        assert_eq!(badge(49.9), "Excellent");
        assert_eq!(badge(50.0), "Good");
        assert_eq!(badge(119.0), "Good");
        assert_eq!(badge(120.0), "Fair");
    }
}
