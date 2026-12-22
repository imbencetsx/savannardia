use std::cell::Cell;

use gpui::TestAppContext;

use ardia_state::windows::Popover;

use super::draw::{TILE_HEIGHT, WIDTH};
use super::*;
use crate::mock::HostCall;
use crate::site::model::SiteBlocker;
use crate::site::parts::SITE_PANEL_WIDTH;
use crate::tests::support::{Browser, popover, send_and_park};

thread_local! {
    pub(super) static ON: Cell<bool> = const { Cell::new(false) };
}

fn open(cx: &mut TestAppContext, url: &str, native: bool) -> Browser {
    ON.set(true);
    let browser = Browser::open(cx);
    let tab = browser.new_tab(cx, url);
    browser.host.set_site_panel(
        tab,
        SitePanel {
            blocker: Some(SiteBlocker {
                enabled: true,
                allowed: false,
            }),
            ..SitePanel::default()
        },
    );
    browser.host.set_native_popovers(native);
    send_and_park(&browser, cx, Msg::TogglePopover(Popover::SiteControls));
    browser.redraw(cx);
    browser
}

fn native(browser: &Browser) -> serde_json::Value {
    browser
        .host
        .calls()
        .into_iter()
        .rev()
        .find_map(|call| match call {
            HostCall::ShowPopover(json) | HostCall::UpdatePopover(json) => {
                serde_json::from_str(&json).ok()
            }
            _ => None,
        })
        .expect("a native popover")
}

fn ids(list: &serde_json::Value) -> Vec<String> {
    let list = list.as_array().expect("a list");
    let id = |item: &serde_json::Value| item["id"].as_str().expect("an id").to_owned();
    list.iter().map(id).collect()
}

fn press(browser: &Browser, cx: &mut TestAppContext, id: &str) {
    browser
        .host
        .popover_event(PopoverEvent::Press(id.to_owned()));
    cx.run_until_parked();
    browser.redraw(cx);
}

#[gpui::test]
fn the_native_popover_gets_the_small_panel_and_all_of_ardias_on_request(cx: &mut TestAppContext) {
    let browser = open(cx, "https://example.com/", true);
    let body = native(&browser)["body"].clone();
    assert_eq!(
        ids(&body["actions"]),
        [BOOKMARK, SPOOF, "savannah-capture", "site-share"]
    );
    assert_eq!(ids(&body["rows"])[0], "site-blocker");
    assert_eq!(body["rows"][0]["title"], "Tracking Protection");
    assert_eq!(body["rows"][0]["value"], "Enabled");
    assert_eq!(body["extensions"][0]["name"], "Manage Extensions…");

    press(&browser, cx, ALL);
    assert_eq!(popover(&browser), Some(Popover::SiteControls));
    assert!(ids(&native(&browser)["body"]["actions"]).contains(&"site-copy".to_owned()));

    press(&browser, cx, "site-copy");
    assert_eq!(popover(&browser), None);
    crate::sidebar::motion_clock::advance(crate::tests::support::CLICK_REACH);
    send_and_park(&browser, cx, Msg::TogglePopover(Popover::SiteControls));
    browser.redraw(cx);
    assert_eq!(ids(&native(&browser)["body"]["actions"])[0], BOOKMARK);
}

#[gpui::test]
fn pressing_the_masks_saves_spoof_mode_and_shows_it(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("savannah-panel-{}.json", std::process::id()));
    ardia_theme::savannah::open(file.clone());
    let browser = open(cx, "https://spoofed.example/", true);
    assert_eq!(native(&browser)["body"]["actions"][1]["on"], false);
    press(&browser, cx, SPOOF);
    assert!(
        crate::savannah::get()
            .spoof_rule("spoofed.example")
            .is_some()
    );
    let tile = native(&browser)["body"]["actions"][1].clone();
    assert_eq!(tile["on"], true);
    assert_eq!(tile["symbol"], "theatermasks.fill");
    press(&browser, cx, SPOOF);
    assert_eq!(native(&browser)["body"]["actions"][1]["on"], false);
    assert_eq!(popover(&browser), Some(Popover::SiteControls));

    let parent = r#"{"spoof":{"sites":[{"host":"spoofed.example","subdomains":true}]}}"#;
    std::fs::write(&file, parent).expect("the settings file");
    ardia_theme::savannah::reload();
    let browser = open(cx, "https://mail.spoofed.example/", true);
    assert_eq!(native(&browser)["body"]["actions"][1]["on"], true);
    press(&browser, cx, SPOOF);
    assert_eq!(popover(&browser), None);
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), parent);
    let _ = std::fs::remove_file(file);
}

#[gpui::test]
fn a_page_that_is_no_site_has_no_settings_and_no_spoof_mode(cx: &mut TestAppContext) {
    let browser = open(cx, "ardia://history", true);
    let body = native(&browser)["body"].clone();
    let actions = ids(&body["actions"]);
    assert_eq!(actions[1], SPOOF_UNAVAILABLE);
    assert_eq!(actions[3], SHARE_UNAVAILABLE);
    assert!(body["rows"].is_null());
}

#[gpui::test]
fn the_drawn_panel_is_as_small_and_its_dots_open_ardias(cx: &mut TestAppContext) {
    let browser = open(cx, "https://example.com/", false);
    crate::sidebar::motion_clock::advance(crate::tests::support::CLICK_REACH);
    browser.redraw(cx);
    let bounds = browser.bounds(cx, "site-controls").expect("the panel");
    assert_eq!(f32::from(bounds.size.width), WIDTH);
    let tile = browser.bounds(cx, SPOOF).expect("the spoof tile");
    assert_eq!(f32::from(tile.size.height), TILE_HEIGHT);
    browser.click(cx, ALL);
    browser.redraw(cx);
    let bounds = browser.bounds(cx, "site-controls").expect("Ardia's panel");
    assert_eq!(f32::from(bounds.size.width), SITE_PANEL_WIDTH);
}
