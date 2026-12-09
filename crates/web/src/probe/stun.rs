// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! ICE candidate gathering against Cloudflare's STUN server. Opening the Connectivity or
//! WebRTC Leak Test page runs it; nothing else does. The connection is always closed.

use super::{invoke, now_ms, prop, sleep};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// The only STUN server the site uses (PRODUCT.md).
const STUN_URL: &str = "stun:stun.cloudflare.com:3478";
/// How often the wait loop checks for the end of gathering or the page going away.
const POLL_MS: i32 = 50;

thread_local! {
    static SERVERS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Tests only: use these ICE servers (empty = host candidates only, no network).
pub fn set_servers_for_tests(servers: Option<Vec<String>>) {
    SERVERS.with(|s| *s.borrow_mut() = servers);
}

/// The ICE servers a gather uses.
pub fn servers() -> Vec<String> {
    SERVERS
        .with(|s| s.borrow().clone())
        .unwrap_or_else(|| vec![STUN_URL.to_string()])
}

/// What one gather found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gathered {
    /// `RTCPeerConnection` exists and could be created.
    pub supported: bool,
    /// Candidate lines as the browser gave them, in arrival order.
    pub candidates: Vec<String>,
    /// From starting ICE to the first server-reflexive candidate: one STUN round trip.
    pub stun_rtt_ms: Option<f64>,
}

fn open(servers: &[String]) -> Option<JsValue> {
    let ctor = prop(web_sys::window()?.as_ref(), "RTCPeerConnection")?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let ice = js_sys::Array::new();
    if !servers.is_empty() {
        let entry = js_sys::Object::new();
        let urls: js_sys::Array = servers.iter().map(|s| JsValue::from_str(s)).collect();
        js_sys::Reflect::set(&entry, &"urls".into(), &urls).ok()?;
        ice.push(&entry);
    }
    let config = js_sys::Object::new();
    js_sys::Reflect::set(&config, &"iceServers".into(), &ice).ok()?;
    js_sys::Reflect::construct(&ctor, &js_sys::Array::of1(&config)).ok()
}

async fn settle(value: Option<JsValue>) -> Option<JsValue> {
    let promise = value?.dyn_into::<js_sys::Promise>().ok()?;
    JsFuture::from(promise).await.ok()
}

#[derive(Default)]
struct Found {
    lines: RefCell<Vec<String>>,
    done: Cell<bool>,
    first_srflx: Cell<Option<f64>>,
    /// When `setLocalDescription` was called: STUN requests start there, not at the offer.
    sent_at: Cell<Option<f64>>,
}

fn listener(found: Rc<Found>) -> Closure<dyn FnMut(JsValue)> {
    Closure::new(move |event: JsValue| match prop(&event, "candidate") {
        None => found.done.set(true),
        Some(c) => {
            let line = prop(&c, "candidate")
                .and_then(|l| l.as_string())
                .unwrap_or_default();
            if line.is_empty() {
                return;
            }
            if line.contains(" typ srflx") && found.first_srflx.get().is_none() {
                let sent = found.sent_at.get();
                found
                    .first_srflx
                    .set(now_ms().zip(sent).map(|(t, s)| t - s));
            }
            found.lines.borrow_mut().push(line);
        }
    })
}

/// Gathers candidates until gathering ends, `deadline_ms` passes or `alive` turns false.
pub async fn gather(deadline_ms: f64, alive: &AtomicBool) -> Gathered {
    let Some(pc) = open(&servers()) else {
        return Gathered::default();
    };
    let found = Rc::new(Found::default());
    let start = now_ms().unwrap_or(0.0);
    let on_candidate = listener(found.clone());
    let _ = js_sys::Reflect::set(&pc, &"onicecandidate".into(), on_candidate.as_ref());
    let _ = invoke(&pc, "createDataChannel", &["probe".into()]);
    if let Some(offer) = settle(invoke(&pc, "createOffer", &[])).await {
        found.sent_at.set(now_ms());
        let _ = settle(invoke(&pc, "setLocalDescription", &[offer])).await;
    }
    while !found.done.get() && alive.load(Ordering::Relaxed) {
        if now_ms().is_none_or(|t| t - start > deadline_ms) {
            break;
        }
        sleep(POLL_MS).await;
    }
    let _ = js_sys::Reflect::set(&pc, &"onicecandidate".into(), &JsValue::NULL);
    let _ = invoke(&pc, "close", &[]);
    drop(on_candidate);
    let candidates = found.lines.borrow().clone();
    Gathered {
        supported: true,
        candidates,
        stun_rtt_ms: found.first_srflx.get(),
    }
}
