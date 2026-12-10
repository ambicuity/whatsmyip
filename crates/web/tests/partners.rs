// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sponsor strip and the site footer: real partner links, nothing pointing at `#`,
//! and every internal link opening a real page.
//! Run with `cargo test -p web --target wasm32-unknown-unknown --test partners`.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::route::Route;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::components::footer::SiteFooter;
use web::components::sponsors::SponsorStrip;
use web::content::footer::{PARTNERS, REPO_URL};
use web::router;

wasm_bindgen_test_configure!(run_in_browser);

const SITES: [&str; 4] = [
    "https://jobs.riteshrana.engineer/",
    "https://utilio.riteshrana.engineer/",
    "https://www.expertedge.org/roles/devops-engineer?utm_source=riteshrana&utm_medium=newsletter&utm_campaign=team-partner",
    "https://tailr.uk/",
];

async fn tick() {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 20)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

fn host() -> web_sys::HtmlElement {
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    el
}

fn all(el: &web_sys::HtmlElement, sel: &str) -> Vec<web_sys::Element> {
    let list = el.query_selector_all(sel).unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i))
        .map(|n| n.unchecked_into())
        .collect()
}

fn hrefs(links: &[web_sys::Element]) -> Vec<String> {
    links
        .iter()
        .map(|a| a.get_attribute("href").unwrap_or_default())
        .collect()
}

fn mount_strip(full: bool) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host();
    let handle = leptos::mount::mount_to(el.clone(), move || view! { <SponsorStrip full=full /> });
    (el, handle)
}

fn mount_footer() -> (web_sys::HtmlElement, impl Drop, ReadSignal<Route>) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        router::provide_router();
        tx.send(router::use_route()).unwrap();
        view! { <SiteFooter /> }
    });
    (el, handle, rx.recv().unwrap())
}

#[wasm_bindgen_test]
fn partner_data_is_the_four_sites_in_order() {
    let urls: Vec<&str> = PARTNERS.iter().map(|p| p.url).collect();
    assert_eq!(urls, SITES);
    assert!(
        PARTNERS
            .iter()
            .all(|p| !p.name.is_empty() && !p.tagline.is_empty())
    );
}

#[wasm_bindgen_test]
async fn strip_lists_each_partner_once_for_readers_and_opens_it_safely() {
    let (el, _h) = mount_strip(false);
    tick().await;
    let shown = all(
        &el,
        "[data-sponsors] .spons-copy:not([aria-hidden]) a.spons-card",
    );
    assert_eq!(hrefs(&shown), SITES);
    for a in &shown {
        assert_eq!(a.get_attribute("target").as_deref(), Some("_blank"));
        let rel = a.get_attribute("rel").unwrap_or_default();
        assert!(
            rel.contains("noopener") && rel.contains("noreferrer"),
            "{rel}"
        );
    }
    // The second copy only makes the loop seamless: hidden from readers and from Tab.
    let copies = all(
        &el,
        "[data-sponsors] .spons-copy[aria-hidden='true'] a.spons-card",
    );
    assert_eq!(hrefs(&copies), SITES);
    assert!(
        copies
            .iter()
            .all(|a| a.get_attribute("tabindex").as_deref() == Some("-1"))
    );
    let text = el.text_content().unwrap_or_default();
    assert!(text.contains("SPONSORED BY"), "{text}");
    for p in PARTNERS {
        assert!(text.contains(p.name) && text.contains(p.tagline), "{text}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn strip_shows_each_partners_own_logo_served_by_this_site() {
    let (el, _h) = mount_strip(false);
    tick().await;
    let cards = all(&el, ".spons-copy:not([aria-hidden]) a.spons-card");
    assert_eq!(cards.len(), PARTNERS.len());
    assert!(
        PARTNERS.iter().all(|p| p.logo.is_some()),
        "every partner has its mark"
    );
    for (a, p) in cards.iter().zip(PARTNERS) {
        let img = a.query_selector("img.spons-logo").unwrap();
        match p.logo {
            Some(path) => {
                let img = img.unwrap_or_else(|| panic!("{} has no logo", p.name));
                // Same-origin file: no request to the partner's site when the page opens.
                assert_eq!(img.get_attribute("src").as_deref(), Some(path));
                assert!(!path.contains("://"), "{path}");
                // The name is printed next to it, so the image is decorative.
                assert_eq!(img.get_attribute("alt").as_deref(), Some(""));
                assert_eq!(img.get_attribute("width").as_deref(), Some("32"));
                assert_eq!(img.get_attribute("height").as_deref(), Some("32"));
                assert!(a.query_selector(".spons-tile").unwrap().is_none());
            }
            None => {
                assert!(img.is_none(), "{}", p.name);
                let tile = a.query_selector(".spons-tile").unwrap().unwrap();
                assert_eq!(tile.text_content().as_deref(), Some(p.letter));
            }
        }
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn strip_offers_a_way_to_become_a_sponsor() {
    let (el, _h) = mount_strip(false);
    tick().await;
    let cta = el
        .query_selector("[data-sponsors] a.spons-cta")
        .unwrap()
        .unwrap();
    assert_eq!(
        cta.get_attribute("href").as_deref(),
        Some("mailto:contact@riteshrana.engineer")
    );
    assert!(
        cta.text_content()
            .unwrap_or_default()
            .contains("Become a sponsor")
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn full_strip_is_its_own_section() {
    let (el, _h) = mount_strip(true);
    tick().await;
    assert!(
        el.query_selector("section.spons-full[data-sponsors]")
            .unwrap()
            .is_some()
    );
    let (inline, _h2) = mount_strip(false);
    tick().await;
    assert!(
        inline
            .query_selector("section.spons-full")
            .unwrap()
            .is_none()
    );
    el.remove();
    inline.remove();
}

#[wasm_bindgen_test]
async fn footer_links_the_partners_and_the_repo_and_nothing_points_nowhere() {
    let (el, _h, _route) = mount_footer();
    tick().await;
    let links = hrefs(&all(&el, "footer a"));
    for site in SITES {
        assert!(links.iter().any(|h| h == site), "{site} missing: {links:?}");
    }
    assert!(links.iter().any(|h| h == REPO_URL), "{links:?}");
    assert!(
        links
            .iter()
            .any(|h| h == "mailto:contact@riteshrana.engineer")
    );
    assert!(links.iter().all(|h| !h.is_empty() && h != "#"), "{links:?}");
    let text = el.text_content().unwrap_or_default();
    assert!(
        text.contains("PARTNERS") && text.contains("Created by"),
        "{text}"
    );
    // Clients that do not exist are not offered.
    assert!(
        !text.contains("Raycast") && !text.contains("Lite Edition"),
        "{text}"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn footer_doc_links_open_real_documentation_pages() {
    let (el, _h, route) = mount_footer();
    tick().await;
    let cases = [
        ("About", "About"),
        ("Acknowledgement", "Acknowledgements"),
        ("Changelog", "Changelog"),
        ("Privacy", "Privacy Policy"),
        ("Keyboard Shortcuts", "Keyboard Shortcuts"),
        ("Help Center", "Overview"),
        ("Developer Docs", "API Reference"),
    ];
    for (label, page) in cases {
        let link = all(&el, "footer a")
            .into_iter()
            .find(|a| a.text_content().unwrap_or_default().trim() == label)
            .unwrap_or_else(|| panic!("no footer link {label}"));
        link.unchecked_ref::<web_sys::HtmlElement>().click();
        tick().await;
        assert_eq!(route.get_untracked(), Route::Docs(page.into()), "{label}");
    }
    el.remove();
}
