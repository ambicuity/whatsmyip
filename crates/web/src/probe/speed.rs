// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Speed Test: idle round trips, then download, then upload, each time-boxed. Requests
//! grow from 1 MB while they finish within a second, up to 25 MB, with several in flight.
//! Each direction may use half of the 200 MB the server allows a client per minute, and the
//! test stops early when that is spent. Latency is sampled during the download for the
//! bufferbloat grade. Each direction's speed leaves out the first quarter of its time box,
//! while requests are still small and the connection is speeding up. Everything stops when
//! the page goes away.

use super::rtt::{abort_after, init, series};
use super::{now_ms, sleep};
use crate::net::NetError;
use shared::netstats::{LatencyStats, steady_mbps, summary, throughput_mbps};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortController, Response};

/// Smallest request; the server charges at least this much for any request.
const MIN_CHUNK: u64 = 64 * 1024;
/// A request faster than this doubles the next one.
const GROW_BELOW_MS: f64 = 1000.0;
/// How often the runner reports progress and checks for the end.
const TICK_MS: i32 = 100;
/// After the time box, in-flight requests get this long to wind down.
const WIND_DOWN_MS: f64 = 2000.0;
/// Share of each direction's time box treated as warm-up and left out of its speed.
const WARMUP_SHARE: f64 = 0.25;
/// A single transfer may take this long before it is given up.
const REQUEST_DEADLINE_MS: i32 = 30_000;

/// Size and time limits; `Default` is what production uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub direction_ms: f64,
    pub max_request: u64,
    /// Bytes for the whole test, both directions.
    pub budget: u64,
    pub start_chunk: u64,
    /// Requests in flight at once.
    pub streams: usize,
    pub idle_pings: usize,
    /// Gap between latency samples during the download.
    pub loaded_ping_ms: i32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            direction_ms: 8000.0,
            max_request: 25_000_000,
            budget: 200_000_000,
            // Small enough that four streams finish a first request inside the 8 s box
            // on a ~1 Mbps link; doubling while requests take < 1 s ramps fast links up.
            start_chunk: 131_072,
            streams: 4,
            idle_pings: 10,
            loaded_ping_ms: 250,
        }
    }
}

thread_local! {
    static LIMITS: Cell<Option<Limits>> = const { Cell::new(None) };
}

/// Tests only: run with these limits instead of the production ones.
pub fn set_limits_for_tests(limits: Option<Limits>) {
    LIMITS.with(|l| l.set(limits));
}

fn limits() -> Limits {
    LIMITS.with(Cell::get).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Ping,
    Download,
    Upload,
    Done,
}

/// What the page shows while the test runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub phase: Phase,
    /// 0–100 over the whole test.
    pub pct: u8,
    /// Throughput so far in the current direction.
    pub mbps: Option<f64>,
}

/// Everything one run measured.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpeedRun {
    pub down_mbps: Option<f64>,
    pub up_mbps: Option<f64>,
    pub idle: LatencyStats,
    /// Round trips while the download ran.
    pub loaded: LatencyStats,
    /// Per-request throughput, Mbps, in completion order.
    pub down_samples: Vec<f64>,
    pub up_samples: Vec<f64>,
    /// `nextHopProtocol` of the speed requests.
    pub protocol: Option<String>,
    /// Bytes requested from the server (what its budget was charged).
    pub bytes: u64,
    /// Why the test ended early, for the page.
    pub error: Option<String>,
    /// Seconds the server asked us to wait (`Retry-After` on a 429).
    pub retry_after_s: Option<u32>,
}

/// One direction's shared state, read by the runner and written by its streams.
struct Dir {
    upload: bool,
    start: f64,
    end: f64,
    ctl: AbortController,
    /// Bytes this direction may still request.
    left: Cell<u64>,
    asked: Cell<u64>,
    /// Finished requests: (completion time in ms, bytes).
    done: RefCell<Vec<(f64, u64)>>,
    samples: RefCell<Vec<f64>>,
    error: RefCell<Option<NetError>>,
    retry_after_s: Cell<Option<u32>>,
    live: Cell<usize>,
    alive: Arc<AtomicBool>,
}

impl Dir {
    fn open(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
            && !self.ctl.signal().aborted()
            && self.error.borrow().is_none()
            && now_ms().is_some_and(|t| t < self.end)
    }

    /// Reserves up to `size` bytes of this direction's share.
    fn take(&self, size: u64) -> Option<u64> {
        let n = size.min(self.left.get());
        (n >= MIN_CHUNK).then(|| {
            self.left.set(self.left.get() - n);
            self.asked.set(self.asked.get() + n);
            n
        })
    }

    fn mbps(&self) -> Option<f64> {
        let warmup = (self.end - self.start) * WARMUP_SHARE;
        steady_mbps(self.start, warmup, &self.done.borrow())
    }
}

/// The server's budget window; how long to wait when a 429 names no time.
const RATE_WINDOW_S: u32 = 60;

/// Whole seconds from a `Retry-After` header; the date form is not used by our API.
fn retry_after(response: &Response) -> Option<u32> {
    response
        .headers()
        .get("Retry-After")
        .ok()
        .flatten()?
        .trim()
        .parse()
        .ok()
}

async fn error_of(response: &Response) -> NetError {
    let text = match response.text() {
        Ok(p) => JsFuture::from(p).await.ok().and_then(|t| t.as_string()),
        Err(_) => None,
    };
    let message = text
        .as_deref()
        .and_then(shared::api::parse_error)
        .map(|(_, m)| m)
        .unwrap_or_default();
    NetError::Http {
        status: response.status(),
        message,
    }
}

/// One request of `n` bytes in `dir`'s direction; the bytes moved.
async fn transfer(
    base: &str,
    dir: &Dir,
    n: u64,
    body: &js_sys::Uint8Array,
) -> Result<u64, NetError> {
    let win = web_sys::window().ok_or(NetError::Offline)?;
    let (url, req) = if dir.upload {
        let req = init("POST", &dir.ctl.signal());
        req.set_body(&body.subarray(0, u32::try_from(n).unwrap_or(u32::MAX)));
        (format!("{base}/api/speed/up"), req)
    } else {
        (
            format!("{base}/api/speed/down?bytes={n}"),
            init("GET", &dir.ctl.signal()),
        )
    };
    let answer = JsFuture::from(win.fetch_with_str_and_init(&url, &req))
        .await
        .map_err(|_| NetError::Offline)?;
    let response: Response = answer.dyn_into().map_err(|_| NetError::Decode)?;
    if !response.ok() {
        if response.status() == 429 {
            dir.retry_after_s
                .set(Some(retry_after(&response).unwrap_or(RATE_WINDOW_S)));
        }
        return Err(error_of(&response).await);
    }
    let buffer = response.array_buffer().map_err(|_| NetError::Decode)?;
    let got = JsFuture::from(buffer)
        .await
        .map_err(|_| NetError::Offline)?;
    let got = js_sys::ArrayBuffer::from(got).byte_length();
    Ok(if dir.upload { n } else { u64::from(got) })
}

/// One stream: requests back to back, growing while they are quick.
async fn stream(base: Rc<str>, dir: Rc<Dir>, max: u64, first: u64, body: js_sys::Uint8Array) {
    let mut size = first;
    while dir.open() {
        let Some(n) = dir.take(size) else { break };
        let start = now_ms().unwrap_or(0.0);
        let result = transfer(&base, &dir, n, &body).await;
        let end = now_ms().unwrap_or(start);
        match result {
            Ok(got) if end <= dir.end => {
                dir.done.borrow_mut().push((end, got));
                if let Some(m) = throughput_mbps(got, (end - start) / 1000.0) {
                    dir.samples.borrow_mut().push(m);
                }
                if end - start < GROW_BELOW_MS {
                    size = (size * 2).min(max);
                }
            }
            Ok(_) => break,
            Err(e) => {
                if !dir.ctl.signal().aborted() {
                    *dir.error.borrow_mut() = Some(e);
                }
                break;
            }
        }
    }
    dir.live.set(dir.live.get() - 1);
}

/// Latency samples while `dir` runs.
fn sample_latency(url: String, dir: Rc<Dir>, gap_ms: i32) -> Rc<RefCell<Vec<Option<f64>>>> {
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    spawn_local(async move {
        while dir.live.get() > 0 && dir.alive.load(Ordering::Relaxed) {
            let rtt = super::rtt::ping(&url).await;
            if dir.live.get() > 0 {
                sink.borrow_mut().push(rtt);
            }
            sleep(gap_ms).await;
        }
    });
    out
}

fn new_dir(upload: bool, share: u64, l: &Limits, alive: &Arc<AtomicBool>) -> Option<Rc<Dir>> {
    let start = now_ms()?;
    Some(Rc::new(Dir {
        upload,
        start,
        end: start + l.direction_ms,
        ctl: AbortController::new().ok()?,
        left: Cell::new(share),
        asked: Cell::new(0),
        done: RefCell::new(Vec::new()),
        samples: RefCell::new(Vec::new()),
        error: RefCell::new(None),
        retry_after_s: Cell::new(None),
        live: Cell::new(0),
        alive: alive.clone(),
    }))
}

/// Runs one direction to its end; `base_pct` is where its progress starts (0 or 50).
async fn direction(
    base: &Rc<str>,
    dir: &Rc<Dir>,
    l: &Limits,
    base_pct: f64,
    on: &dyn Fn(Progress),
) {
    let body = if dir.upload {
        js_sys::Uint8Array::new_with_length(u32::try_from(l.max_request).unwrap_or(u32::MAX))
    } else {
        js_sys::Uint8Array::new_with_length(0)
    };
    let timer = abort_after(
        &dir.ctl,
        REQUEST_DEADLINE_MS.max(l.direction_ms as i32 + 1000),
    );
    for _ in 0..l.streams {
        dir.live.set(dir.live.get() + 1);
        spawn_local(stream(
            base.clone(),
            dir.clone(),
            l.max_request,
            l.start_chunk,
            body.clone(),
        ));
    }
    let phase = if dir.upload {
        Phase::Upload
    } else {
        Phase::Download
    };
    while dir.live.get() > 0 {
        let now = now_ms().unwrap_or(f64::MAX);
        if !dir.alive.load(Ordering::Relaxed) || now >= dir.end {
            dir.ctl.abort();
        }
        if now > dir.end + WIND_DOWN_MS {
            break;
        }
        let pct = base_pct + 50.0 * ((now - dir.start) / l.direction_ms).clamp(0.0, 1.0);
        on(Progress {
            phase,
            pct: pct.min(99.0) as u8,
            mbps: dir.mbps(),
        });
        sleep(TICK_MS).await;
    }
    if let (Some(w), Some(t)) = (web_sys::window(), timer) {
        w.clear_timeout_with_handle(t);
    }
}

fn finish(run: &mut SpeedRun, dir: &Dir) {
    run.bytes += dir.asked.get();
    let samples = dir.samples.borrow().clone();
    let mbps = dir.mbps();
    if dir.upload {
        (run.up_mbps, run.up_samples) = (mbps, samples);
    } else {
        (run.down_mbps, run.down_samples) = (mbps, samples);
    }
    if let Some(e) = dir.error.borrow().as_ref() {
        run.error = Some(e.user_text());
    }
    if let Some(s) = dir.retry_after_s.get() {
        run.retry_after_s = Some(s);
    }
}

/// The whole test against `base` ("" = this site's origin); `on` sees progress.
pub async fn run(base: &str, alive: &Arc<AtomicBool>, on: impl Fn(Progress) + 'static) -> SpeedRun {
    let l = limits();
    let base: Rc<str> = Rc::from(base);
    let health = format!("{base}/api/health");
    let mut out = SpeedRun::default();
    on(Progress {
        phase: Phase::Ping,
        pct: 0,
        mbps: None,
    });
    out.idle = summary(&series(&health, l.idle_pings, 0).await);
    for upload in [false, true] {
        if !alive.load(Ordering::Relaxed) || out.error.is_some() {
            break;
        }
        let Some(dir) = new_dir(upload, l.budget / 2, &l, alive) else {
            break;
        };
        let loaded =
            (!upload).then(|| sample_latency(health.clone(), dir.clone(), l.loaded_ping_ms));
        direction(&base, &dir, &l, if upload { 50.0 } else { 0.0 }, &on).await;
        finish(&mut out, &dir);
        if let Some(samples) = loaded {
            out.loaded = summary(&samples.borrow());
        }
    }
    out.protocol = super::timing::protocol_of("/api/speed/");
    on(Progress {
        phase: Phase::Done,
        pct: 100,
        mbps: out.up_mbps,
    });
    out
}
