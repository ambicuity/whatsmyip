// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whether the browser protects canvas and audio read-back, the two fingerprinting rows of
//! the tracker test and two of the Security page's signals. Both draw a known value and read
//! it back: a browser that perturbs read-back (Brave, Firefox resistFingerprinting) returns
//! something else, whatever its per-session seed.

use super::{invoke, prop};
use shared::privacy::Reading;
use wasm_bindgen::{JsCast, JsValue};

/// The colour drawn and expected back.
const PROBE_RGBA: [u8; 4] = [10, 20, 30, 255];
const PROBE_SIZE: u32 = 8;
/// The constant level rendered and expected back in every sample.
const PROBE_LEVEL: f32 = 0.5;
const AUDIO_FRAMES: u32 = 4410;
const AUDIO_RATE: u32 = 44100;
/// Some browsers suspend offline rendering (e.g. in a hidden tab); give up after this.
const AUDIO_DEADLINE_MS: i32 = 2000;

/// Canvas and audio results with their labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingerprintProbe {
    pub canvas: (Reading, &'static str),
    pub audio: (Reading, &'static str),
}

fn context_2d() -> Option<web_sys::CanvasRenderingContext2d> {
    let doc = web_sys::window()?.document()?;
    let canvas: web_sys::HtmlCanvasElement = doc.create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(PROBE_SIZE);
    canvas.set_height(PROBE_SIZE);
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// `Randomized` or `Blocked` (hidden), `Stable` (exposed), or `not available`.
pub fn canvas() -> (Reading, &'static str) {
    let Some(ctx) = context_2d() else {
        return (Reading::Unmeasured, "not available");
    };
    let size = f64::from(PROBE_SIZE);
    let [r, g, b, _] = PROBE_RGBA;
    ctx.set_fill_style_str(&format!("rgb({r},{g},{b})"));
    ctx.fill_rect(0.0, 0.0, size, size);
    match ctx.get_image_data(0.0, 0.0, size, size) {
        Err(_) => (Reading::Hidden, "Blocked"),
        Ok(img) => {
            let data = img.data().0;
            if !data.is_empty() && data.chunks(4).all(|px| px == PROBE_RGBA) {
                (Reading::Exposed, "Stable")
            } else {
                (Reading::Hidden, "Randomized")
            }
        }
    }
}

/// An offline audio context rendering a constant level, or `None` without Web Audio.
fn render_constant() -> Option<js_sys::Promise> {
    let win: JsValue = web_sys::window()?.into();
    let ctor = prop(&win, "OfflineAudioContext")?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let args = js_sys::Array::of3(&1.into(), &AUDIO_FRAMES.into(), &AUDIO_RATE.into());
    let ctx = js_sys::Reflect::construct(&ctor, &args).ok()?;
    let src = invoke(&ctx, "createConstantSource", &[])?;
    js_sys::Reflect::set(&prop(&src, "offset")?, &"value".into(), &PROBE_LEVEL.into()).ok()?;
    invoke(&src, "connect", &[prop(&ctx, "destination")?])?;
    let _ = invoke(&src, "start", &[]);
    invoke(&ctx, "startRendering", &[])?.dyn_into().ok()
}

/// Resolves with `undefined` after `ms`.
fn deadline(ms: i32) -> Option<js_sys::Promise> {
    let win = web_sys::window()?;
    Some(js_sys::Promise::new(&mut |resolve, _| {
        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    }))
}

async fn rendered() -> Option<Vec<f32>> {
    let (render, timer): (JsValue, JsValue) = (
        render_constant()?.into(),
        deadline(AUDIO_DEADLINE_MS)?.into(),
    );
    let race = js_sys::Array::of2(&render, &timer);
    let buffer = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::race(&race))
        .await
        .ok()?;
    if buffer.is_undefined() {
        return None;
    }
    let data = invoke(&buffer, "getChannelData", &[0.into()])?;
    Some(js_sys::Float32Array::from(data).to_vec())
}

/// `Masked` (hidden), `Stable` (exposed), or `not available`.
pub async fn audio() -> (Reading, &'static str) {
    match rendered().await {
        None => (Reading::Unmeasured, "not available"),
        Some(samples) if samples.is_empty() => (Reading::Unmeasured, "not available"),
        Some(samples) if samples.iter().all(|s| *s == PROBE_LEVEL) => (Reading::Exposed, "Stable"),
        Some(_) => (Reading::Hidden, "Masked"),
    }
}

/// Both probes.
pub async fn run() -> FingerprintProbe {
    FingerprintProbe {
        canvas: canvas(),
        audio: audio().await,
    }
}
