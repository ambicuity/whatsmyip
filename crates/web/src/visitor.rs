// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The visitor's own address data (loaded once per visit) and the results of tools run
//! in this visit, shared by the home page and Your IP Info.

use crate::net::{get_json, timed_get};
use crate::probe::fingerprint::FingerprintProbe;
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::IpInfo;
use shared::results::{EdgeLatency, LeakResult, SecuritySummary, SpeedResult};
use shared::trackers::Outcome;
use wasm_bindgen::JsCast;

const IP_PATH: &str = "/api/ip";
const HEALTH_PATH: &str = "/api/health";

#[derive(Debug, Clone, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    /// A message for the page.
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct VisitorCtx {
    pub info: RwSignal<Load<IpInfo>>,
    /// Round trip to the API, measured by the browser.
    pub latency_ms: RwSignal<Option<f64>>,
}

/// Creates the visitor context, provides it and starts loading.
pub fn provide_visitor() -> VisitorCtx {
    let ctx = VisitorCtx {
        info: RwSignal::new(Load::Loading),
        latency_ms: RwSignal::new(None),
    };
    provide_context(ctx);
    refresh(ctx);
    ctx
}

pub fn use_visitor() -> VisitorCtx {
    expect_context::<VisitorCtx>()
}

/// Loads `/api/ip` again, then times `/api/health` when the API answered.
pub fn refresh(ctx: VisitorCtx) {
    ctx.info.set(Load::Loading);
    spawn_local(async move {
        match get_json::<IpInfo>(IP_PATH).await {
            Ok(info) => {
                ctx.info.set(Load::Ready(info));
                ctx.latency_ms.set(timed_get(HEALTH_PATH).await.ok());
            }
            Err(e) => {
                ctx.info.set(Load::Failed(e.user_text()));
                ctx.latency_ms.set(None);
            }
        }
    });
}

/// What the WebRTC Leak Test gathered, for snapshots and the report (kept in memory only).
#[derive(Debug, Clone, PartialEq)]
pub struct WebrtcRun {
    pub candidates: Vec<shared::webrtc::Candidate>,
    pub stun_rtt_ms: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct ResultsCtx {
    pub speed: RwSignal<Option<SpeedResult>>,
    pub leak: RwSignal<Option<LeakResult>>,
    pub latency: RwSignal<Option<Vec<EdgeLatency>>>,
    pub security: RwSignal<Option<SecuritySummary>>,
    /// Ad & Tracker Blocking outcomes, in catalogue order.
    pub trackers: RwSignal<Option<Vec<Outcome>>>,
    pub fingerprint: RwSignal<Option<FingerprintProbe>>,
    /// The Connectivity Test's latest run.
    pub connectivity: RwSignal<Option<shared::results::ConnResult>>,
    /// The WebRTC Leak Test's latest finished gathering.
    pub webrtc: RwSignal<Option<WebrtcRun>>,
    /// The IP Blocklist Check's latest answer.
    pub blocklist: RwSignal<Option<shared::api::BlocklistReport>>,
}

pub fn provide_results() -> ResultsCtx {
    let ctx = ResultsCtx {
        speed: RwSignal::new(None),
        leak: RwSignal::new(None),
        latency: RwSignal::new(None),
        security: RwSignal::new(None),
        trackers: RwSignal::new(None),
        fingerprint: RwSignal::new(None),
        connectivity: RwSignal::new(None),
        webrtc: RwSignal::new(None),
        blocklist: RwSignal::new(None),
    };
    provide_context(ctx);
    ctx
}

pub fn use_results() -> ResultsCtx {
    expect_context::<ResultsCtx>()
}

/// The zone's name in `style` ("shortOffset" → `GMT-8`, "short" → `PST`); `None` when the
/// browser rejects the zone. Called through `Reflect` so a bad zone cannot throw.
fn zone_name(zone: &str, style: &str) -> Option<String> {
    use js_sys::Reflect;
    let opts = js_sys::Object::new();
    Reflect::set(&opts, &"timeZone".into(), &zone.into()).ok()?;
    Reflect::set(&opts, &"timeZoneName".into(), &style.into()).ok()?;
    let date = js_sys::Date::new_0();
    let method = Reflect::get(&date, &"toLocaleString".into()).ok()?;
    let method = method.dyn_into::<js_sys::Function>().ok()?;
    let args = js_sys::Array::of2(&"en-US".into(), &opts);
    let text = Reflect::apply(&method, &date, &args).ok()?.as_string()?;
    text.rsplit(' ').next().map(str::to_string)
}

/// `UTC-8 (PST)`; the abbreviation is left out when the browser only knows an offset.
pub fn timezone_label(zone: &str) -> Option<String> {
    if zone.trim().is_empty() {
        return None;
    }
    let offset = zone_name(zone, "shortOffset")?;
    let offset = offset.strip_prefix("GMT")?;
    let utc = if offset.is_empty() {
        "UTC+0".to_string()
    } else {
        format!("UTC{offset}")
    };
    match zone_name(zone, "short") {
        Some(abbr) if !abbr.starts_with("GMT") => Some(format!("{utc} ({abbr})")),
        _ => Some(utc),
    }
}
