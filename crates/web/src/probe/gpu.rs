// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! WebGL renderer facts (the design's `readGL`) and a frame-rate counter.

use super::invoke;
use leptos::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

const VENDOR: u32 = 0x1F00;
const RENDERER: u32 = 0x1F01;
const MAX_TEXTURE_SIZE: u32 = 0x0D33;
const UNMASKED_VENDOR: u32 = 0x9245;
const UNMASKED_RENDERER: u32 = 0x9246;

#[derive(Debug, Clone, PartialEq)]
pub struct Gl {
    /// `WebGL 2.0` or `WebGL 1.0`.
    pub version: &'static str,
    pub vendor: String,
    pub renderer: String,
    pub max_texture: u32,
    pub extensions: u32,
}

fn param(gl: &JsValue, id: u32) -> Option<JsValue> {
    invoke(gl, "getParameter", &[JsValue::from(id)])
}

fn text(v: Option<JsValue>) -> String {
    v.and_then(|v| v.as_string()).unwrap_or_default()
}

/// The first WebGL context the browser gives a fresh canvas.
fn context() -> Option<(&'static str, JsValue)> {
    let canvas = web_sys::window()?
        .document()?
        .create_element("canvas")
        .ok()?;
    let js: &JsValue = canvas.as_ref();
    [("webgl2", "WebGL 2.0"), ("webgl", "WebGL 1.0")]
        .into_iter()
        .find_map(|(kind, label)| Some((label, invoke(js, "getContext", &[kind.into()])?)))
}

/// Renderer facts; `None` without WebGL.
pub fn webgl() -> Option<Gl> {
    let (version, gl) = context()?;
    let debug = invoke(&gl, "getExtension", &["WEBGL_debug_renderer_info".into()]);
    let (v_id, r_id) = match debug {
        Some(_) => (UNMASKED_VENDOR, UNMASKED_RENDERER),
        None => (VENDOR, RENDERER),
    };
    let extensions = invoke(&gl, "getSupportedExtensions", &[])
        .map_or(0, |list| js_sys::Array::from(&list).length());
    Some(Gl {
        version,
        vendor: text(param(&gl, v_id)),
        renderer: text(param(&gl, r_id)),
        max_texture: param(&gl, MAX_TEXTURE_SIZE)
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as u32,
        extensions,
    })
}

thread_local! {
    static LOOPS: Cell<usize> = const { Cell::new(0) };
}

/// Frame-rate loops still running (for tests: each must end after unmount).
pub fn active_fps_loops() -> usize {
    LOOPS.with(Cell::get)
}

type Frame = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

fn request(cell: &Frame) {
    if let (Some(win), Some(cb)) = (web_sys::window(), cell.borrow().as_ref()) {
        let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
    }
}

/// Frames counted over each second, as the design's loop does; `None` until the first second.
pub fn use_fps() -> Signal<Option<u32>> {
    let fps = RwSignal::new(None);
    let alive = Arc::new(AtomicBool::new(true));
    let stop = alive.clone();
    on_cleanup(move || stop.store(false, Ordering::Relaxed));
    LOOPS.with(|n| n.set(n.get() + 1));
    let (count, start) = (Cell::new(0u32), Cell::new(None::<f64>));
    let cell: Frame = Rc::new(RefCell::new(None));
    let next = cell.clone();
    *cell.borrow_mut() = Some(Closure::new(move |t: f64| {
        if !alive.load(Ordering::Relaxed) {
            LOOPS.with(|n| n.set(n.get().saturating_sub(1)));
            let _ = next.borrow_mut().take();
            return;
        }
        count.set(count.get() + 1);
        let t0 = start.get().unwrap_or(t);
        start.set(Some(t0));
        if t - t0 >= 1000.0 {
            let rate = (f64::from(count.get()) * 1000.0 / (t - t0)).round() as u32;
            fps.try_set(Some(rate));
            count.set(0);
            start.set(Some(t));
        }
        request(&next);
    }));
    request(&cell);
    fps.into()
}
