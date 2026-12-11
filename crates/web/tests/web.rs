// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.16 · Updated: 2026-12-11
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
    assert_eq!(main.text_content().unwrap(), "SPEED TEST & GLOBAL LATENCY");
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

fn key(target: &web_sys::EventTarget, k: &str) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(k);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    target.dispatch_event(&ev).unwrap();
}

fn body() -> web_sys::EventTarget {
    doc().body().unwrap().into()
}

fn hash() -> String {
    web_sys::window().unwrap().location().hash().unwrap()
}

fn search_input(root: &web_sys::HtmlElement) -> web_sys::HtmlInputElement {
    root.query_selector("header input[type='search']")
        .unwrap()
        .unwrap()
        .unchecked_into()
}

fn type_into(input: &web_sys::HtmlInputElement, text: &str) {
    input.set_value(text);
    let ev = web_sys::Event::new_with_event_init_dict("input", &{
        let i = web_sys::EventInit::new();
        i.set_bubbles(true);
        i
    })
    .unwrap();
    input.dispatch_event(&ev).unwrap();
}

#[wasm_bindgen_test]
async fn g_then_d_opens_all_tools() {
    let root = mount_app("#/docs/About");
    tick().await;
    key(&body(), "g");
    key(&body(), "d");
    tick().await;
    assert_eq!(hash(), "#/dashboard");
    root.remove();
}

#[wasm_bindgen_test]
async fn shortcuts_are_ignored_while_typing() {
    let root = mount_app("#/docs/About");
    tick().await;
    let input = search_input(&root);
    input.focus().unwrap();
    key(&input.clone().into(), "g");
    key(&input.clone().into(), "d");
    tick().await;
    assert_eq!(hash(), "#/docs/About");
    input.blur().unwrap();
    root.remove();
}

#[wasm_bindgen_test]
async fn question_mark_opens_the_shortcuts_page() {
    let root = mount_app("#/dashboard");
    tick().await;
    key(&body(), "?");
    tick().await;
    assert_eq!(hash(), "#/docs/Keyboard%20Shortcuts");
    root.remove();
}

#[wasm_bindgen_test]
async fn t_cycles_the_theme_and_returns_after_three_presses() {
    local().clear().unwrap();
    let root = mount_app("#/dashboard");
    tick().await;
    let start = storage::load_settings().theme;
    key(&body(), "t");
    tick().await;
    assert_ne!(storage::load_settings().theme, start);
    key(&body(), "t");
    key(&body(), "t");
    tick().await;
    assert_eq!(storage::load_settings().theme, start);
    root.remove();
}

#[wasm_bindgen_test]
async fn b_toggles_streamer_mode() {
    local().clear().unwrap();
    let root = mount_app("#/dashboard");
    tick().await;
    key(&body(), "b");
    tick().await;
    assert!(storage::load_settings().blur_ip);
    root.remove();
}

#[wasm_bindgen_test]
async fn slash_focuses_the_search_box() {
    let root = mount_app("#/dashboard");
    tick().await;
    key(&body(), "/");
    tick().await;
    let active = doc().active_element().unwrap();
    assert_eq!(active.get_attribute("type").as_deref(), Some("search"));
    search_input(&root).blur().unwrap();
    root.remove();
}

#[wasm_bindgen_test]
async fn enter_opens_the_first_result_and_clears_the_box() {
    let root = mount_app("#/dashboard");
    tick().await;
    let input = search_input(&root);
    type_into(&input, "speed");
    tick().await;
    let first = root
        .query_selector("[role='listbox'] [role='option']")
        .unwrap()
        .unwrap();
    assert!(first.text_content().unwrap().contains("Speed Test"));
    key(&input.clone().into(), "Enter");
    tick().await;
    assert_eq!(hash(), "#/tool/Speed%20Test");
    assert_eq!(input.value(), "");
    root.remove();
}

#[wasm_bindgen_test]
async fn ip_result_carries_the_address_to_the_tool() {
    let root = mount_app("#/dashboard");
    tick().await;
    let input = search_input(&root);
    type_into(&input, "8.8.8.8");
    tick().await;
    click(&root, "[role='listbox'] [role='option']");
    tick().await;
    assert_eq!(hash(), "#/tool/Bulk%20IP%20Lookup");
    // The tool takes the address into its own field (and runs it).
    let batch: web_sys::HtmlTextAreaElement = root
        .query_selector(".cb-batch")
        .unwrap()
        .expect("Bulk IP Lookup page")
        .unchecked_into();
    assert_eq!(batch.value(), "8.8.8.8");
    root.remove();
}

#[wasm_bindgen_test]
async fn escape_clears_the_search() {
    let root = mount_app("#/dashboard");
    tick().await;
    let input = search_input(&root);
    type_into(&input, "speed");
    tick().await;
    key(&input.clone().into(), "Escape");
    tick().await;
    assert_eq!(input.value(), "");
    assert!(root.query_selector("[role='listbox']").unwrap().is_none());
    root.remove();
}

fn html_attr(name: &str) -> Option<String> {
    doc().document_element().unwrap().get_attribute(name)
}

fn text_of(root: &web_sys::HtmlElement, selector: &str) -> String {
    root.query_selector(selector)
        .unwrap()
        .expect(selector)
        .text_content()
        .unwrap()
}

#[wasm_bindgen_test]
async fn settings_sidebar_lists_the_six_sections() {
    let root = mount_app("#/settings/General");
    tick().await;
    let items = root.query_selector_all(".doc-aside [data-page]").unwrap();
    assert_eq!(items.length(), 6);
    assert_eq!(text_of(&root, "main h1"), "General");
    click(&root, ".doc-aside [data-page='Privacy']");
    tick().await;
    assert_eq!(hash(), "#/settings/Privacy");
    root.remove();
}

#[wasm_bindgen_test]
async fn reduce_motion_toggle_applies_and_saves() {
    local().clear().unwrap();
    let root = mount_app("#/settings/Appearance");
    tick().await;
    assert_eq!(text_of(&root, ".saved-label"), "Changes save automatically");
    click(&root, "[data-key='motion'] [role='switch']");
    tick().await;
    assert!(html_attr("data-reduce-motion").is_some());
    assert!(storage::load_settings().motion);
    assert_eq!(text_of(&root, ".saved-label"), "Saved");
    root.remove();
}

#[wasm_bindgen_test]
async fn segmented_choice_sets_density() {
    local().clear().unwrap();
    let root = mount_app("#/settings/Appearance");
    tick().await;
    click(&root, "[data-key='density'] button[data-option='Compact']");
    tick().await;
    assert_eq!(storage::load_settings().density, "Compact");
    assert_eq!(html_attr("data-density").as_deref(), Some("Compact"));
    root.remove();
}

#[wasm_bindgen_test]
async fn theme_row_uses_the_design_labels() {
    local().clear().unwrap();
    let root = mount_app("#/settings/Appearance");
    tick().await;
    click(&root, "[data-key='theme'] button[data-option='Night']");
    tick().await;
    assert_eq!(storage::load_settings().theme, ThemePref::Dark);
    root.remove();
}

#[wasm_bindgen_test]
async fn select_row_saves_the_choice() {
    local().clear().unwrap();
    let root = mount_app("#/settings/General");
    tick().await;
    let select: web_sys::HtmlSelectElement = root
        .query_selector("[data-key='interval'] select")
        .unwrap()
        .unwrap()
        .unchecked_into();
    select.set_value("5 minutes");
    select
        .dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
    tick().await;
    assert_eq!(storage::load_settings().interval, "5 minutes");
    root.remove();
}

#[wasm_bindgen_test]
async fn removed_settings_are_not_shown() {
    let root = mount_app("#/settings/General");
    tick().await;
    assert!(root.query_selector("[data-key='lang']").unwrap().is_none());
    root.remove();
    let root = mount_app("#/settings/Privacy");
    tick().await;
    assert!(
        root.query_selector("[data-key='telemetry']")
            .unwrap()
            .is_none()
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn reset_needs_a_second_click_to_confirm() {
    local().clear().unwrap();
    let root = mount_app("#/settings/Appearance");
    tick().await;
    click(&root, "[data-key='motion'] [role='switch']");
    tick().await;
    web::router::navigate(&Route::Settings("Data & Reset".into()));
    tick().await;
    click(&root, "[data-action='reset']");
    tick().await;
    assert!(storage::load_settings().motion);
    assert_eq!(text_of(&root, "[data-action='reset']"), "Confirm reset");
    click(&root, "[data-action='reset']");
    tick().await;
    assert_eq!(
        storage::load_settings(),
        shared::settings::Settings::default()
    );
    root.remove();
}

/// Puts a file with `text` into the settings import field and fires `change`.
fn choose_file(root: &web_sys::HtmlElement, text: &str) {
    let input: web_sys::HtmlInputElement = root
        .query_selector("input[type='file']")
        .unwrap()
        .unwrap()
        .unchecked_into();
    let parts = js_sys::Array::of1(&text.into());
    let file = web_sys::File::new_with_str_sequence(&parts, "settings.json").unwrap();
    let dt = web_sys::DataTransfer::new().unwrap();
    dt.items().add_with_file(&file).unwrap();
    input.set_files(dt.files().as_ref());
    input
        .dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
}

#[wasm_bindgen_test]
async fn import_keeps_other_values_and_reports_bad_files() {
    local().clear().unwrap();
    let root = mount_app("#/settings/Data%20%26%20Reset");
    tick().await;
    choose_file(&root, r#"{"mono":false}"#);
    tick().await;
    tick().await;
    let s = storage::load_settings();
    assert!(!s.mono);
    assert!(s.rotate);
    assert!(root.query_selector(".import-error").unwrap().is_none());
    choose_file(&root, "nope");
    tick().await;
    tick().await;
    assert!(text_of(&root, ".import-error").contains("not a whatsmyip settings file"));
    root.remove();
}

#[wasm_bindgen_test]
async fn settings_footer_links_previous_and_next() {
    let root = mount_app("#/settings/Appearance");
    tick().await;
    assert!(text_of(&root, "[data-nav='prev']").contains("General"));
    assert!(text_of(&root, "[data-nav='next']").contains("Globe & Visuals"));
    root.remove();
}

fn docs_order() -> Vec<&'static str> {
    web::components::doc_layout::page_order(web::components::doc_layout::DocMode::Docs)
}

fn docs_hash(page: &str) -> String {
    shared::route::to_hash(&Route::Docs(page.to_string()))
}

#[wasm_bindgen_test]
async fn every_docs_page_has_a_heading() {
    let order = docs_order();
    assert!(order.len() > 30, "docs + tool pages, got {}", order.len());
    let root = mount_app(&docs_hash(order[0]));
    for page in &order {
        web::router::navigate(&Route::Docs(page.to_string()));
        tick().await;
        let h1 = text_of(&root, "main h1");
        assert!(!h1.trim().is_empty(), "{page} has an empty h1");
        assert!(
            !text_of(&root, "main").contains("being built"),
            "{page} is a placeholder"
        );
    }
    root.remove();
}

#[wasm_bindgen_test]
async fn next_walks_every_docs_page_in_order() {
    let order = docs_order();
    let root = mount_app(&docs_hash(order[0]));
    tick().await;
    for expected in order.iter().skip(1) {
        click(&root, "[data-nav='next']");
        tick().await;
        assert_eq!(hash(), docs_hash(expected));
    }
    assert!(root.query_selector("[data-nav='next']").unwrap().is_none());
    root.remove();
}

async fn docs_text(page: &str) -> String {
    let root = mount_app(&docs_hash(page));
    tick().await;
    let text = text_of(&root, "main");
    root.remove();
    text
}

#[wasm_bindgen_test]
async fn changelog_marks_1_1_2_as_the_latest_release() {
    let text = docs_text("Changelog").await;
    assert!(text.contains("1.1.2Dec 11, 2026"), "{text}");
    assert!(text.contains("1.1.1Dec 11, 2026"), "{text}");
    assert!(text.contains("1.1.0Dec 10, 2026"), "{text}");
    assert!(text.contains("1.0.0Dec 10, 2026"), "{text}");
    assert!(
        text.contains("RIPEstat") && text.contains("IPinfo"),
        "{text}"
    );
    assert!(!text.contains("Unreleased"), "it is deployed: {text}");
    for tool in [
        "Ping Test",
        "SSL / TLS Checker",
        "Port Check",
        "Email Header Analyzer",
    ] {
        assert!(text.contains(tool), "{tool}: {text}");
    }
    assert!(text.contains("Not a known hosting network"), "{text}");
    assert!(!text.contains("ordinary ISP"), "{text}");
    assert_eq!(text.matches("LATEST").count(), 1, "{text}");
    let latest = text.find("LATEST").unwrap();
    assert!(
        latest > text.find("1.1.2").unwrap() && latest < text.find("1.1.1").unwrap(),
        "LATEST is on the newest release: {text}"
    );
}

#[wasm_bindgen_test]
async fn docs_content_follows_the_product_rules() {
    let about = docs_text("About").await;
    for claim in ["6MB", "0.15ms", "Three.js", "HTTP/3"] {
        assert!(!about.contains(claim), "About still claims {claim}");
    }
    assert!(about.contains("Leptos"));
    assert!(
        about.contains("29Network & privacy tools"),
        "the tool count comes from the catalogue: {about}"
    );
    assert!(docs_text("Changelog").await.contains("1.0.0"));
    let privacy = docs_text("Privacy Policy").await;
    assert!(privacy.contains("2026"));
    assert!(privacy.contains("STUN"));
    let api = docs_text("API Reference").await;
    assert!(api.contains("v0.1"));
    assert!(!api.contains("API key"));
    assert!(!api.contains("Requests this month"));
    let ack = docs_text("Acknowledgements").await;
    assert!(ack.contains("MaxMind") && ack.contains("Leptos"));
    assert!(
        ack.contains("reqwest") && ack.contains("IEEE"),
        "credits what the API ships"
    );
    assert!(!ack.contains("country databases") && !ack.contains("DNSSEC validation"));
    assert!(
        ack.contains("DB-IP City Lite") && ack.contains("CC BY 4.0"),
        "{ack}"
    );
    // Sponsor strip restored with real partners (Ritesh, 2026-12-10): never the design's
    // made-up sponsors.
    let about = docs_text("About").await;
    assert!(
        about.contains("SPONSORED BY") && about.contains("Tailr"),
        "{about}"
    );
    for fake in ["EdgeWorks", "PacketLane", "Northwind", "Orbit Hosting"] {
        assert!(!about.contains(fake), "{fake}");
    }
}

#[wasm_bindgen_test]
async fn unknown_route_shows_not_found_with_its_path() {
    let root = mount_app("#/nope");
    tick().await;
    let page = text_of(&root, "[data-status='notfound']");
    assert!(page.contains("/nope"), "{page}");
    assert!(page.contains("ROUTE NOT FOUND"));
    root.remove();
}

fn fire(name: &str) {
    web_sys::window()
        .unwrap()
        .dispatch_event(&web_sys::Event::new(name).unwrap())
        .unwrap();
}

#[wasm_bindgen_test]
async fn going_offline_shows_the_offline_page_and_header_pill() {
    let root = mount_app("#/dashboard");
    tick().await;
    assert!(
        root.query_selector("[data-status='offline']")
            .unwrap()
            .is_none()
    );
    fire("offline");
    tick().await;
    assert!(text_of(&root, "[data-status='offline']").contains("CONNECTION LOST"));
    assert!(text_of(&root, "header").contains("OFFLINE // DISCONNECTED"));
    fire("online");
    tick().await;
    assert!(
        root.query_selector("[data-status='offline']")
            .unwrap()
            .is_none()
    );
    assert!(!text_of(&root, "header").contains("OFFLINE"));
    root.remove();
}

#[wasm_bindgen_test]
async fn changing_docs_page_scrolls_to_top_and_keeps_the_sidebar() {
    let w = web_sys::window().unwrap();
    let spacer: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    spacer.style().set_property("height", "5000px").unwrap();
    doc().body().unwrap().append_child(&spacer).unwrap();
    let root = mount_app("#/docs/About");
    tick().await;
    let aside = root.query_selector(".doc-aside").unwrap().expect("aside");
    w.scroll_to_with_x_and_y(0.0, 600.0);
    tick().await;
    assert!(w.scroll_y().unwrap() > 0.0);
    w.location().set_hash("#/docs/Changelog").unwrap();
    tick().await;
    assert_eq!(w.scroll_y().unwrap(), 0.0, "new page starts at the top");
    assert!(aside.is_connected(), "sidebar kept, not rebuilt");
    assert!(text_of(&root, "main").contains("Changelog"));
    root.remove();
    spacer.remove();
}

#[wasm_bindgen_test]
async fn settings_switches_and_groups_are_named_by_their_row() {
    let root = mount_app("#/settings/Appearance");
    tick().await;
    let named = |sel: &str| {
        let list = root.query_selector_all(sel).unwrap();
        assert!(list.length() > 0, "{sel}");
        (0..list.length()).all(|i| {
            let el: web_sys::Element = list.item(i).unwrap().unchecked_into();
            el.get_attribute("aria-label")
                .is_some_and(|l| !l.is_empty())
        })
    };
    assert!(named("[role='switch']"), "every switch has a name");
    assert!(
        named(".set-seg[role='group']"),
        "every choice group has a name"
    );
    let motion = root
        .query_selector("[data-key='motion'] [role='switch']")
        .unwrap()
        .unwrap();
    let label = text_of(&root, "[data-key='motion'] .set-label");
    assert_eq!(motion.get_attribute("aria-label").unwrap(), label);
    root.remove();
}

#[wasm_bindgen_test]
async fn status_pages_show_no_made_up_output() {
    let root = mount_app("#/nope");
    tick().await;
    let page = text_of(&root, "[data-status='notfound']");
    let href = web_sys::window().unwrap().location().href().unwrap();
    assert!(page.contains(&href), "shows the real address: {page}");
    assert!(!page.contains("HTTP/2 404"), "no invented status line");
    root.remove();
    let root = mount_app("#/dashboard");
    tick().await;
    fire("offline");
    tick().await;
    let page = text_of(&root, "[data-status='offline']");
    assert!(!page.contains("ping"), "no invented ping output: {page}");
    assert!(!page.contains("curl"), "no invented curl output");
    fire("online");
    tick().await;
    root.remove();
}

#[wasm_bindgen_test]
async fn acknowledgements_link_the_db_ip_credit() {
    let root = mount_app(&docs_hash("Acknowledgements"));
    tick().await;
    let link = root
        .query_selector("main a[href='https://db-ip.com']")
        .unwrap()
        .expect("a link to db-ip.com");
    assert_eq!(
        link.text_content().unwrap_or_default(),
        "IP Geolocation by DB-IP"
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn the_four_added_tools_are_in_the_sidebar_and_all_four_are_built() {
    let root = mount_app("#/dashboard");
    tick().await;
    for tool in [
        "Ping Test",
        "Email Header Analyzer",
        "SSL / TLS Checker",
        "Port Check",
    ] {
        let sel = format!("[data-tool='{tool}']");
        assert!(root.query_selector(&sel).unwrap().is_some(), "{tool}");
        web::router::navigate(&Route::Tool(tool.to_string()));
        tick().await;
        let main = text_of(&root, "main");
        assert!(
            !main.contains("This tool is being built."),
            "{tool}: {main}"
        );
    }
    web::router::navigate(&Route::Tool("Email Header Analyzer".into()));
    tick().await;
    assert!(text_of(&root, "main h1").contains("EMAIL HEADER ANALYZER"));
    web::router::navigate(&Route::Tool("Ping Test".into()));
    tick().await;
    assert!(text_of(&root, "main h1").contains("PING TEST"));
    web::router::navigate(&Route::Tool("SSL / TLS Checker".into()));
    tick().await;
    assert!(text_of(&root, "main h1").contains("SSL / TLS CHECKER"));
    web::router::navigate(&Route::Tool("Port Check".into()));
    tick().await;
    assert!(text_of(&root, "main h1").contains("PORT CHECK"));
    root.remove();
}

#[wasm_bindgen_test]
async fn acknowledgements_link_the_ipinfo_credit() {
    let root = mount_app(&docs_hash("Acknowledgements"));
    tick().await;
    let link = root
        .query_selector("a[href='https://ipinfo.io']")
        .unwrap()
        .expect("IPinfo credit link");
    assert_eq!(
        link.text_content().as_deref(),
        Some("IP address data powered by IPinfo")
    );
    root.remove();
}
