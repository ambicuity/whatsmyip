// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Snapshot history kept in this browser only. Each page load records the visitor's results
//! once (when history is on); later results on the same visit update that snapshot.

use crate::storage;
use crate::theme::ThemeCtx;
use crate::visitor::{Load, ResultsCtx, VisitorCtx};
use leptos::prelude::*;
use shared::connectivity::{conn_rows, webrtc_rows};
use shared::results::SpeedResult;
use shared::snapshot::{self, KEY, SnapData, Snapshot};

#[derive(Clone, Copy)]
pub struct SnapshotCtx {
    /// Newest first.
    pub list: RwSignal<Vec<Snapshot>>,
    /// The snapshot recorded for this page load.
    pub visit: RwSignal<Option<String>>,
    /// When this page load first recorded; older snapshots are never rewritten.
    since: RwSignal<f64>,
}

fn speed_rows(s: &SpeedResult) -> Vec<(String, String)> {
    vec![
        ("Download".into(), format!("{:.1} Mbps", s.down_mbps)),
        ("Upload".into(), format!("{:.1} Mbps", s.up_mbps)),
        ("Ping".into(), format!("{:.1} ms", s.ping_ms)),
    ]
}

/// What this visit has measured so far; `None` until the IP is known.
pub fn current_data() -> Option<SnapData> {
    let visitor = use_context::<VisitorCtx>()?;
    let results = use_context::<ResultsCtx>();
    current_from(visitor, results)
}

fn current_from(visitor: VisitorCtx, results: Option<ResultsCtx>) -> Option<SnapData> {
    let ip = visitor.info.with(|l| match l {
        Load::Ready(i) => Some(snapshot::ip_group(i)),
        _ => None,
    })?;
    let Some(r) = results else {
        return Some(SnapData {
            ip,
            ..SnapData::default()
        });
    };
    Some(SnapData {
        ip,
        conn: r
            .connectivity
            .with(|c| c.as_ref().map(conn_rows))
            .unwrap_or_default(),
        webrtc: r
            .webrtc
            .with(|w| {
                w.as_ref()
                    .map(|w| webrtc_rows(&w.candidates, w.stun_rtt_ms))
            })
            .unwrap_or_default(),
        speed: r.speed.with(|s| s.as_ref().map(speed_rows)),
        ..SnapData::default()
    })
}

fn now() -> f64 {
    js_sys::Date::now()
}

impl SnapshotCtx {
    /// Stores and shows `list`; a storage failure is logged and the list stays in memory.
    pub fn save(self, list: Vec<Snapshot>) {
        storage::set(KEY, &snapshot::to_json(&list));
        self.list.set(list);
    }

    /// Records the current results as a new snapshot; returns its id.
    pub fn save_now(self) -> Option<String> {
        let data = current_data()?;
        let (list, id) = snapshot::record(&self.list.get_untracked(), data, now(), true);
        self.save(list);
        Some(id)
    }

    /// Forgets every snapshot (Settings → Clear snapshot history).
    pub fn clear(self) {
        storage::remove(KEY);
        self.list.set(Vec::new());
    }

    /// First call on a visit records; later calls update that snapshot's data and range.
    fn sync(self, data: SnapData) {
        let list = self.list.get_untracked();
        let t = now();
        match self.visit.get_untracked() {
            None => {
                let (list, id) = snapshot::record(&list, data, t, false);
                self.since.set(t);
                self.visit.set(Some(id));
                self.save(list);
            }
            Some(id) if list.iter().any(|s| s.id == id) => {
                let since = self.since.get_untracked();
                let (list, id) = snapshot::update_visit(&list, &id, data, t, since);
                self.visit.set(Some(id));
                self.save(list);
            }
            Some(_) => {}
        }
    }
}

fn auto_record(ctx: SnapshotCtx) {
    let (theme, visitor) = (use_context::<ThemeCtx>(), use_context::<VisitorCtx>());
    let results = use_context::<ResultsCtx>();
    let Some(visitor) = visitor else { return };
    Effect::new(move |_| {
        let on = theme.is_none_or(|t| t.settings.with(|s| s.history));
        if let (true, Some(data)) = (on, current_from(visitor, results)) {
            ctx.sync(data);
        }
    });
}

/// Loads stored snapshots (anything unreadable is dropped), provides the context and starts
/// auto-recording. Call after the theme, visitor and results contexts exist.
pub fn provide_snapshots() -> SnapshotCtx {
    let list = snapshot::from_json(&storage::get(KEY).unwrap_or_default());
    let ctx = SnapshotCtx {
        list: RwSignal::new(list),
        visit: RwSignal::new(None),
        since: RwSignal::new(0.0),
    };
    provide_context(ctx);
    auto_record(ctx);
    ctx
}

pub fn use_snapshots() -> Option<SnapshotCtx> {
    use_context::<SnapshotCtx>()
}
