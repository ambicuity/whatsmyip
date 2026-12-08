// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests: run with `cargo test -p web --target wasm32-unknown-unknown`.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::route::Route;
use shared::settings::ThemePref;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::{router, storage, theme};

wasm_bindgen_test_configure!(run_in_browser);

/// Waits for queued browser events and Leptos effects to run.
async fn tick() {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 20)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

/// Starts Leptos's task executor (done by `mount_to_body` in the real app) and a fresh owner.
fn setup() -> Owner {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let owner = Owner::new();
    owner.set();
    owner
}

fn local() -> web_sys::Storage {
    web_sys::window().unwrap().local_storage().unwrap().unwrap()
}

fn html_theme() -> Option<String> {
    web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .document_element()
        .unwrap()
        .get_attribute("data-theme")
}

#[wasm_bindgen_test]
async fn hash_change_updates_the_route() {
    let _owner = setup();
    router::provide_router();
    let route = router::use_route();
    web_sys::window()
        .unwrap()
        .location()
        .set_hash("#/docs/Changelog")
        .unwrap();
    tick().await;
    assert_eq!(route.get_untracked(), Route::Docs("Changelog".into()));
    router::navigate(&Route::Dashboard);
    tick().await;
    assert_eq!(route.get_untracked(), Route::Dashboard);
}

#[wasm_bindgen_test]
fn corrupt_settings_load_as_defaults() {
    local().set_item(storage::SETTINGS_KEY, "{bad").unwrap();
    assert_eq!(
        storage::load_settings(),
        shared::settings::Settings::default()
    );
}

#[wasm_bindgen_test]
async fn picking_light_sets_the_attribute_and_saves_it() {
    local().clear().unwrap();
    let _owner = setup();
    let ctx = theme::provide_theme();
    ctx.set_pref(ThemePref::Light);
    tick().await;
    assert_eq!(html_theme().as_deref(), Some("light"));
    assert_eq!(storage::load_settings().theme, ThemePref::Light);
    ctx.set_pref(ThemePref::Dark);
    tick().await;
    assert_eq!(html_theme().as_deref(), Some("dark"));
}

#[wasm_bindgen_test]
fn last_tool_round_trips() {
    storage::set_last_tool("Speed Test");
    assert_eq!(storage::last_tool().as_deref(), Some("Speed Test"));
}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Mounts the whole app into a fresh container and returns it.
fn mount_app(hash: &str) -> web_sys::HtmlElement {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    web_sys::window()
        .unwrap()
        .location()
        .set_hash(hash)
        .unwrap();
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    doc().body().unwrap().append_child(&el).unwrap();
    leptos::mount::mount_to(el.clone(), web::app::App).forget();
    el
}

fn click(root: &web_sys::HtmlElement, selector: &str) {
    let el: web_sys::HtmlElement = root
        .query_selector(selector)
        .unwrap()
        .expect(selector)
        .unchecked_into();
    el.click();
}

#[wasm_bindgen_test]
async fn sidebar_click_opens_the_tool_and_remembers_it() {
    local().clear().unwrap();
    let root = mount_app("#/dashboard");
    tick().await;
    click(&root, "[data-tool='Speed Test']");
    tick().await;
    assert_eq!(
        web_sys::window().unwrap().location().hash().unwrap(),
        "#/tool/Speed%20Test"
    );
    assert_eq!(storage::last_tool().as_deref(), Some("Speed Test"));
    let main = root.query_selector("main h1").unwrap().unwrap();
    assert_eq!(main.text_content().unwrap(), "Speed Test");
    root.remove();
}

#[wasm_bindgen_test]
async fn group_header_collapses_its_tools() {
    let root = mount_app("#/dashboard");
    tick().await;
    assert!(
        root.query_selector("[data-tool='Speed Test']")
            .unwrap()
            .is_some()
    );
    click(&root, "[data-group='ip']");
    tick().await;
    assert!(
        root.query_selector("[data-tool='Speed Test']")
            .unwrap()
            .is_none()
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn menu_button_opens_and_scrim_closes_the_drawer() {
    let root = mount_app("#/dashboard");
    tick().await;
    click(&root, "button[aria-label='Open menu']");
    tick().await;
    assert!(root.query_selector(".dash-aside.open").unwrap().is_some());
    click(&root, ".dash-scrim");
    tick().await;
    assert!(root.query_selector(".dash-aside.open").unwrap().is_none());
    root.remove();
}

#[wasm_bindgen_test]
async fn header_nav_marks_the_active_section() {
    let root = mount_app("#/dashboard");
    tick().await;
    let active = root
        .query_selector("header nav a[aria-current='page']")
        .unwrap()
        .unwrap();
    assert_eq!(active.get_attribute("title").as_deref(), Some("ALL TOOLS"));
    click(&root, "header nav a[title='DOCS']");
    tick().await;
    assert_eq!(
        web_sys::window().unwrap().location().hash().unwrap(),
        "#/docs/About"
    );
    root.remove();
}
