use std::cell::Cell;

use gpui::TestAppContext;

use ardia_state::windows::Popover;

use super::draw::{TILE_HEIGHT, WIDTH};
use super::*;
use crate::mock::HostCall;
use crate::site::model::SiteBlocker;
use crate::site::model::SiteSettings;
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
fn the_native_popover_stays_small_when_more_opens(cx: &mut TestAppContext) {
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

    assert!(!ids(&body["rows"]).iter().any(|id| id == "site-engine"));
    browser.host.set_menu_pick(Some(None));
    press(&browser, cx, body["more"].as_str().unwrap());
    assert!(browser.host.calls().iter().any(
        |call| matches!(call,HostCall::ShowMenu(items) if items.iter().any(|i| i.id=="site-copy"))
    ));
    assert_eq!(popover(&browser), Some(Popover::SiteControls));
    assert_eq!(ids(&native(&browser)["body"]["actions"])[0], BOOKMARK);
}

#[gpui::test]
fn opens_in_shows_the_current_choice_and_opens_the_engine_menu(cx: &mut TestAppContext) {
    ON.set(true);
    let browser = Browser::open_with(cx, |host| host.set_webkit(true, false, false));
    browser.new_tab(cx, "https://example.com/");
    browser.host.set_native_popovers(true);
    send_and_park(&browser, cx, Msg::TogglePopover(Popover::SiteControls));
    browser.redraw(cx);
    let body = native(&browser)["body"].clone();
    let row = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "site-engine")
        .unwrap();
    assert_eq!(row["title"], "Opens in");
    assert_eq!(row["value"], "Default (Chromium)");
    browser.host.set_menu_pick(Some(None));
    press(&browser, cx, "site-engine");
    assert!(browser.host.calls().iter().any(|call| matches!(call,HostCall::ShowMenu(items) if items.iter().any(|i| i.id=="site-engine:default" && i.checked))));
}

#[gpui::test]
fn pressing_the_masks_saves_spoof_mode_and_shows_it(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("savannah-panel-{}.json", std::process::id()));
    ardia_theme::savannah::read_from(file.clone());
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

    // The page is on `www.`, so that is the site saved: the plugin covers no other by it.
    let browser = open(cx, "https://www.spoofed.example/", true);
    press(&browser, cx, SPOOF);
    assert_eq!(native(&browser)["body"]["actions"][1]["on"], true);
    let sites = crate::savannah::get().spoof_sites.clone();
    assert_eq!(sites, [("www.spoofed.example".to_owned(), false)]);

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
fn the_drawn_panel_menu_combines_missing_rows_and_more_once(cx: &mut TestAppContext) {
    let browser = open(cx, "https://example.com/", false);
    crate::sidebar::motion_clock::advance(crate::tests::support::CLICK_REACH);
    browser.redraw(cx);
    let bounds = browser.bounds(cx, "site-controls").expect("the panel");
    assert_eq!(f32::from(bounds.size.width), WIDTH);
    let tile = browser.bounds(cx, SPOOF).expect("the spoof tile");
    assert_eq!(f32::from(tile.size.height), TILE_HEIGHT);
    let items = browser.pick_from_menu(cx, ALL, None);
    for id in [
        "site-copy",
        "site-find",
        "site-zoom",
        "site-connection",
        "site-extensions-manage",
        "site-settings",
        "site-clear",
    ] {
        assert_eq!(items.iter().filter(|i| i.id == id).count(), 1, "{id}");
    }
    assert!(!items.iter().any(|i| matches!(
        i.id.as_str(),
        "site-share" | "site-engine" | "site-blocker" | "site-adaptive-dark"
    )));
    assert_eq!(
        f32::from(browser.bounds(cx, "site-controls").unwrap().size.width),
        WIDTH
    );
}

#[gpui::test]
fn featured_permissions_and_video_have_checked_submenus(cx: &mut TestAppContext) {
    ON.set(true);
    let browser = Browser::open(cx);
    let tab = browser.new_tab(cx, "https://example.com/");
    browser.host.set_site_panel(
        tab,
        SitePanel {
            video: true,
            settings: Some(SiteSettings::from_json(&serde_json::json!({
                "camera":{"value":"allow","isDefault":false},
                "autoPictureInPicture":{"value":"block","isDefault":false}
            }))),
            ..SitePanel::default()
        },
    );
    send_and_park(&browser, cx, Msg::TogglePopover(Popover::SiteControls));
    let items = browser.pick_from_menu(cx, ALL, None);
    for id in ["site-permission:camera", "site-auto-pip"] {
        let row = items.iter().find(|i| i.id == id).expect(id);
        assert_eq!(row.children.iter().filter(|i| i.checked).count(), 1);
    }
    assert!(!items.iter().any(|i| i.id == "site-other:camera"));
    assert!(items.iter().any(|i| i.id == "site-other:location"));
    assert!(items.iter().any(|i| i.id == "site-pip"));
}

#[test]
fn a_site_that_is_not_secure_has_its_lock_and_the_panels_button() {
    use crate::sidebar::field_buttons;
    ON.set(true);
    for always in [false, true] {
        let shown = field_buttons(always, true, true);
        assert!(shown.leading && shown.page && shown.site_controls);
    }
    assert!(!field_buttons(false, false, true).site_controls);
    let secure = field_buttons(true, true, false);
    assert!(secure.leading && !secure.site_controls);
}
