// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Latency and throughput statistics for the connectivity and speed tests.

use serde::{Deserialize, Serialize};

/// Summary of a series of round trips, in ms. Every field is `None` when it cannot be
/// computed from what was measured.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LatencyStats {
    pub median: Option<f64>,
    pub min: Option<f64>,
    /// Mean absolute difference between consecutive successful round trips.
    pub jitter: Option<f64>,
    /// Share of attempts that got no answer, 0–100.
    pub loss_pct: Option<f64>,
}

fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// Stats over attempts in order; `None`, negative or non-finite entries count as lost.
pub fn summary(rtts: &[Option<f64>]) -> LatencyStats {
    if rtts.is_empty() {
        return LatencyStats::default();
    }
    let ok: Vec<f64> = rtts
        .iter()
        .flatten()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect();
    let mut sorted = ok.clone();
    sorted.sort_by(f64::total_cmp);
    let jitter = (ok.len() >= 2)
        .then(|| ok.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (ok.len() - 1) as f64);
    LatencyStats {
        median: median(&sorted),
        min: sorted.first().copied(),
        jitter,
        loss_pct: Some(100.0 * (rtts.len() - ok.len()) as f64 / rtts.len() as f64),
    }
}

/// Megabits per second for `bytes` moved in `secs`; `None` when nothing was measured.
pub fn throughput_mbps(bytes: u64, secs: f64) -> Option<f64> {
    (bytes > 0 && secs.is_finite() && secs > 0.0).then(|| bytes as f64 * 8.0 / secs / 1_000_000.0)
}

/// Throughput once the transfer has warmed up. `done` holds each finished request as
/// (completion time in ms, bytes), in completion order; `start_ms` is when the direction
/// began. The average runs from the first completion at or after `start_ms + warmup_ms` to
/// the last one, counting the bytes completed after the first: requests still small and a
/// connection still speeding up are left out, as other speed tests do. When that window is
/// shorter than the warm-up itself (too few requests finished, or they finished together),
/// it measures nothing, and the whole run is averaged instead.
pub fn steady_mbps(start_ms: f64, warmup_ms: f64, done: &[(f64, u64)]) -> Option<f64> {
    let (last_t, _) = *done.last()?;
    let first = done.iter().position(|&(t, _)| t >= start_ms + warmup_ms);
    if let Some(k) = first.filter(|&k| k + 1 < done.len() && last_t - done[k].0 >= warmup_ms) {
        let bytes = done[k + 1..].iter().map(|&(_, b)| b).sum();
        if let Some(m) = throughput_mbps(bytes, (last_t - done[k].0) / 1000.0) {
            return Some(m);
        }
    }
    throughput_mbps(
        done.iter().map(|&(_, b)| b).sum(),
        (last_t - start_ms) / 1000.0,
    )
}

/// Bufferbloat grade from the latency added under load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    APlus,
    A,
    B,
    C,
    D,
    F,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Grade::APlus => "A+",
            Grade::A => "A",
            Grade::B => "B",
            Grade::C => "C",
            Grade::D => "D",
            Grade::F => "F",
        }
    }
}

/// Added-latency limits (ms) for A+, A, B, C and D; anything above is F.
const GRADE_LIMITS: [(f64, Grade); 5] = [
    (5.0, Grade::APlus),
    (30.0, Grade::A),
    (60.0, Grade::B),
    (200.0, Grade::C),
    (400.0, Grade::D),
];

/// Grade for idle vs loaded median latency; `None` unless both were measured.
pub fn bufferbloat(idle_ms: Option<f64>, loaded_ms: Option<f64>) -> Option<Grade> {
    let added = (loaded_ms? - idle_ms?).max(0.0);
    if !added.is_finite() {
        return None;
    }
    Some(
        GRADE_LIMITS
            .iter()
            .find(|(limit, _)| added < *limit)
            .map_or(Grade::F, |(_, g)| *g),
    )
}

/// Grade for an idle and a loaded series. Every loaded ping lost while idle answered is
/// the worst bloat there is, so it grades F rather than "not measured".
pub fn bufferbloat_of(idle: &LatencyStats, loaded: &LatencyStats) -> Option<Grade> {
    if idle.median.is_some() && loaded.loss_pct == Some(100.0) {
        return Some(Grade::F);
    }
    bufferbloat(idle.median, loaded.median)
}

/// Signal bars (1–4) for a round trip.
pub fn bars(ms: f64) -> u8 {
    match ms {
        m if m < 50.0 => 4,
        m if m < 100.0 => 3,
        m if m < 200.0 => 2,
        _ => 1,
    }
}

/// Values scaled to 0..1 by their maximum, for sparklines.
pub fn scaled(values: &[f64]) -> Vec<f64> {
    let max = values.iter().copied().fold(0.0_f64, f64::max);
    values
        .iter()
        .map(|v| if max > 0.0 { v / max } else { 0.0 })
        .collect()
}

#[cfg(test)]
mod tests {

    // 6_250_000 bytes a second is 50 Mbps.
    const STEADY: [(f64, u64); 9] = [
        (500.0, 100_000),
        (1500.0, 200_000),
        (2000.0, 6_250_000),
        (3000.0, 6_250_000),
        (4000.0, 6_250_000),
        (5000.0, 6_250_000),
        (6000.0, 6_250_000),
        (7000.0, 6_250_000),
        (8000.0, 6_250_000),
    ];

    #[test]
    fn steady_mbps_leaves_the_warm_up_out() {
        let mbps = steady_mbps(0.0, 2000.0, &STEADY).unwrap();
        assert!((mbps - 50.0).abs() < 1e-9, "{mbps}");
        let whole = throughput_mbps(STEADY.iter().map(|c| c.1).sum(), 8.0).unwrap();
        assert!(
            whole < 45.0,
            "the whole-run average includes the slow start: {whole}"
        );
    }

    #[test]
    fn steady_mbps_falls_back_to_the_whole_run_with_too_few_transfers() {
        let mbps = steady_mbps(0.0, 2000.0, &[(7000.0, 1_000_000)]).unwrap();
        assert!((mbps - 8.0 / 7.0).abs() < 1e-9, "{mbps}");
        let early = steady_mbps(0.0, 2000.0, &[(500.0, 125_000), (1000.0, 125_000)]).unwrap();
        assert!((early - 2.0).abs() < 1e-9, "{early}");
    }

    #[test]
    fn steady_mbps_ignores_a_window_shorter_than_the_warm_up() {
        // Four streams on a slow link finish together: a few ms apart is no measurement.
        let together = [
            (2621.0, 131_072),
            (2622.0, 131_072),
            (2623.0, 131_072),
            (2624.0, 131_072),
        ];
        let mbps = steady_mbps(0.0, 1000.0, &together).unwrap();
        let whole = 4.0 * 131_072.0 * 8.0 / 2.624 / 1e6;
        assert!((mbps - whole).abs() < 1e-9, "{mbps} vs {whole}");
    }

    #[test]
    fn steady_mbps_is_none_without_transfers() {
        assert_eq!(steady_mbps(0.0, 2000.0, &[]), None);
        assert_eq!(steady_mbps(100.0, 2000.0, &[(100.0, 0)]), None);
    }
    use super::*;

    #[test]
    fn stats_median_min_jitter_and_loss() {
        let s = summary(&[Some(10.0), Some(14.0), None, Some(12.0)]);
        assert_eq!(s.median, Some(12.0));
        assert_eq!(s.min, Some(10.0));
        // |14-10| + |12-14| over 2 gaps
        assert_eq!(s.jitter, Some(3.0));
        assert_eq!(s.loss_pct, Some(25.0));
    }

    #[test]
    fn stats_even_count_median_and_bad_values_are_losses() {
        let s = summary(&[Some(10.0), Some(20.0), Some(f64::NAN), Some(-1.0)]);
        assert_eq!(s.median, Some(15.0));
        assert_eq!(s.loss_pct, Some(50.0));
    }

    #[test]
    fn stats_empty_and_single() {
        assert_eq!(summary(&[]), LatencyStats::default());
        let none = summary(&[None, None]);
        assert_eq!(
            (none.median, none.jitter, none.loss_pct),
            (None, None, Some(100.0))
        );
        let one = summary(&[Some(5.0)]);
        assert_eq!((one.median, one.jitter), (Some(5.0), None));
    }

    #[test]
    fn throughput_none_for_zero_or_bad_time() {
        assert_eq!(throughput_mbps(1_000_000, 1.0), Some(8.0));
        assert_eq!(throughput_mbps(0, 1.0), None);
        assert_eq!(throughput_mbps(10, 0.0), None);
        assert_eq!(throughput_mbps(10, f64::INFINITY), None);
        assert_eq!(throughput_mbps(10, -1.0), None);
    }

    #[test]
    fn bufferbloat_grades() {
        let g = |idle, loaded| bufferbloat(Some(idle), Some(loaded)).map(Grade::label);
        assert_eq!(g(10.0, 12.0), Some("A+"));
        assert_eq!(g(10.0, 39.0), Some("A"));
        assert_eq!(g(10.0, 69.0), Some("B"));
        assert_eq!(g(10.0, 209.0), Some("C"));
        assert_eq!(g(10.0, 409.0), Some("D"));
        assert_eq!(g(10.0, 410.0), Some("F"));
        assert_eq!(
            g(20.0, 5.0),
            Some("A+"),
            "faster under load counts as no bloat"
        );
        assert_eq!(bufferbloat(None, Some(5.0)), None);
        assert_eq!(bufferbloat(Some(5.0), None), None);
    }

    #[test]
    fn every_loaded_ping_lost_grades_f() {
        let idle = summary(&[Some(10.0), Some(12.0)]);
        let lost = summary(&[None, None, None]);
        assert_eq!(bufferbloat_of(&idle, &lost), Some(Grade::F));
        let some = summary(&[Some(15.0), None]);
        assert_eq!(bufferbloat_of(&idle, &some), Some(Grade::APlus));
        assert_eq!(
            bufferbloat_of(&idle, &LatencyStats::default()),
            None,
            "no loaded pings sent, nothing to grade"
        );
        assert_eq!(
            bufferbloat_of(&summary(&[None]), &lost),
            None,
            "idle never answered, nothing to compare"
        );
    }

    #[test]
    fn bars_thresholds() {
        assert_eq!(
            [bars(10.0), bars(50.0), bars(99.0), bars(150.0), bars(500.0)],
            [4, 3, 3, 2, 1]
        );
    }

    #[test]
    fn scaled_samples_fit_zero_to_one() {
        assert_eq!(scaled(&[2.0, 4.0, 1.0]), vec![0.5, 1.0, 0.25]);
        assert_eq!(scaled(&[0.0, 0.0]), vec![0.0, 0.0]);
        assert!(scaled(&[]).is_empty());
    }
}
