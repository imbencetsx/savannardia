//! Where the terminal puts what can be pressed, in a real window in every layout it
//! can be open in: nothing under the window's own buttons, nothing over anything else.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ardia_state::platform::Platform;
use ardia_state::settings::SettingsPatch;
use gpui::accesskit::Role;
use gpui::{Bounds, Pixels, TestAppContext, point, px, size};

use super::*;
use crate::tests::support::{Browser, DrawnPlatform};
use crate::window::caption_buttons::{LIGHT, LIGHT_PITCH};

thread_local! {
    /// Ardia's own tests, on other threads, have no terminal.
    static ON: Cell<bool> = const { Cell::new(false) };
    static LIGHTS: Cell<Option<[f32; 2]>> = const { Cell::new(None) };
}

/// What the terminal is told and what is shown is one for the whole program.
static ALONE: Mutex<()> = Mutex::new(());

pub fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn on() -> bool {
    ON.get()
}

/// The Mac's lights aren't drawn by us: where the window was told to have them.
pub fn lights(at: Option<[f32; 2]>) {
    LIGHTS.set(at);
}

pub struct Open(#[allow(dead_code)] MutexGuard<'static, ()>);

impl Open {
    pub fn with(installed: i32, picked: i32) -> Open {
        let alone = alone();
        #[cfg(target_os = "macos")]
        connect(Terminal { prepare: Box::new(|| {}), window: |_| 7, view: a_view, act: hears });
        ON.set(true);
        OPEN_IN.store(7, Ordering::Relaxed);
        changed(installed, installed, 0, picked);
        Open(alone)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        OPEN_IN.store(0, Ordering::Relaxed);
        changed(-1, 0, 0, -1);
        STARTED.store(false, Ordering::Relaxed);
        SHOWN.take();
        ON.set(false);
    }
}

extern "C" fn a_view() -> *mut c_void {
    std::ptr::NonNull::<usize>::dangling().as_ptr().cast()
}

extern "C" fn hears(_: i32, _: i32, _: i32) {}

type Place = (String, Bounds<Pixels>);

/// The window's own buttons, whoever draws them.
fn window_buttons(browser: &Browser, cx: &mut TestAppContext, platform: Platform) -> Vec<Place> {
    if platform == Platform::Mac {
        let Some([x, y]) = LIGHTS.get() else { return Vec::new() };
        let light = |index: u8| {
            let center = point(px(x + f32::from(index) * LIGHT_PITCH), px(y));
            (format!("light {index}"), Bounds::centered_at(center, size(px(LIGHT), px(LIGHT))))
        };
        return (0..3).map(light).collect();
    }
    const DRAWN: [&str; 8] = [
        "app-menu",
        "caption-minimize",
        "caption-maximize",
        "caption-restore",
        "caption-close",
        "traffic-light-close",
        "traffic-light-minimize",
        "traffic-light-zoom",
    ];
    DRAWN.iter().filter_map(|name| Some(((*name).to_owned(), browser.bounds(cx, name)?))).collect()
}

/// Every button in the window, as a screen reader is told of them.
fn buttons(browser: &Browser, cx: &mut TestAppContext) -> Vec<Place> {
    let (tree, scale) =
        browser.update(cx, |_, window, _| (window.a11y_tree_for_tests(), f64::from(window.scale_factor())));
    let at = |x: f64, y: f64| point(px((x / scale) as f32), px((y / scale) as f32));
    let tree = tree.expect("a tree");
    let buttons = tree.nodes.iter().filter(|(_, node)| node.role() == Role::Button);
    buttons
        .filter_map(|(_, node)| {
            let there = node.bounds()?;
            let there = Bounds::from_corners(at(there.x0, there.y0), at(there.x1, there.y1));
            Some((node.label().unwrap_or_default().to_owned(), there))
        })
        .collect()
}

fn is_agent(name: &str) -> bool {
    AGENTS.iter().any(|(_, agent)| agent.split(' ').next() == Some(name))
}

/// The agents that are all there in the row of them.
fn in_sight(browser: &Browser, cx: &mut TestAppContext) -> Vec<String> {
    let row = browser.drawn(cx, "terminal-agents");
    let mut agents = buttons(browser, cx);
    agents.retain(|(name, at)| is_agent(name) && at.left() >= row.left() && at.right() <= row.right());
    agents.into_iter().map(|(name, _)| name).collect()
}

fn covering<'a>(some: &'a [Place], others: &'a [Place]) -> impl Iterator<Item = (&'a Place, &'a Place)> {
    some.iter().flat_map(move |one| {
        let over = others.iter().filter(move |other| {
            let shared = one.1.intersect(&other.1);
            other.0 != one.0 && shared.size.width > px(0.5) && shared.size.height > px(0.5)
        });
        over.map(move |other| (one, other))
    })
}

/// A window with each layout as it stays, not on its way there.
fn still(cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open(cx);
    browser.update(cx, |_, window, cx| {
        window.activate_a11y_for_tests();
        cx.set_reduce_motion(true);
    });
    browser
}

fn every_way(platform: Platform, styles: &[&str], cx: &mut TestAppContext) {
    let _open = Open::with(0b1111, 0);
    let _drawn = DrawnPlatform::on(cx, platform);
    let browser = still(cx);
    let (mut wrong, mut seen, mut beside_lights) = (Vec::new(), 0, 0);
    for way in 0..1_usize << 7 {
        let is = |bit: usize| way >> bit & 1 == 1;
        let pick = |bit, yes, no| if is(bit) { yes } else { no };
        for style in styles {
            browser.patch(
                cx,
                SettingsPatch::new()
                    .set("sidebarSide", pick(0, "right", "left"))
                    .set("tabLayout", pick(1, "top", "sidebar"))
                    .set("addressBar", pick(2, "sidebar", "toolbar"))
                    .set("autoHideTabs", is(3))
                    .set("minimalismMode", is(4))
                    .set("compactToolbar", is(5))
                    .set("windowButtons", *style),
            );
            changed(0b1111, 0b0001, 0, if is(6) { 1 } else { -1 });
            let mut ardias = Vec::new();
            for (open, width) in [(0, 460.0), (7, 320.0), (7, 460.0)] {
                OPEN_IN.store(open, Ordering::Relaxed);
                SHOWN.with_borrow_mut(|shown| shown.dragged = Some(width));
                LIGHTS.set(None);
                browser.redraw(cx);
                let window = window_buttons(&browser, cx, platform);
                let mut all = buttons(&browser, cx);
                // The window's own are told of as well.
                all.retain(|(_, at)| !window.iter().any(|(_, own)| own.contains(&at.center()) && at.size == own.size));
                let row = browser.bounds(cx, "terminal-agents").unwrap_or_default();
                for (_, at) in all.iter_mut().filter(|(name, _)| is_agent(name)) {
                    *at = at.intersect(&row);
                }
                let card = browser.bounds(cx, "savannah-terminal").unwrap_or_default();
                let terminal: Vec<_> = all.iter().filter(|(_, at)| card.contains(&at.center())).cloned().collect();
                let case = format!(
                    "{platform:?} {style}, sidebar {} {}, address {}, hidden {}, minimal {}, compact {}, agent {}, open {open}, {width}",
                    pick(0, "right", "left"),
                    pick(1, "top", "sidebar"),
                    pick(2, "sidebar", "toolbar"),
                    is(3),
                    is(4),
                    is(5),
                    is(6),
                );
                assert_eq!(terminal.iter().any(|(name, _)| name.starts_with("Hide")), !card.is_empty(), "{case}");
                seen += usize::from(!card.is_empty());
                beside_lights += usize::from(window.iter().any(|(_, at)| card.contains(&at.center())));
                for (one, other) in covering(&window, &all).chain(covering(&terminal, &terminal)) {
                    let names = (one.0.clone(), other.0.clone());
                    // What Ardia has over its own without a terminal isn't ours to move.
                    if open == 0 && platform != Platform::Mac {
                        ardias.push(names);
                    } else if !ardias.contains(&names) {
                        wrong.push(format!("{case}: {one:?} and {other:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {seen}:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));
    assert!(seen >= 128, "it was open in {seen}");
    assert_eq!(beside_lights > 0, platform == Platform::Mac, "{beside_lights} have them over the card");
}

#[gpui::test]
fn nothing_is_under_the_macs_lights_or_over_another(cx: &mut TestAppContext) {
    every_way(Platform::Mac, &["native"], cx);
}

#[gpui::test]
fn nothing_is_under_the_buttons_on_windows(cx: &mut TestAppContext) {
    every_way(Platform::Windows, &["native"], cx);
}

#[gpui::test]
fn nothing_is_under_either_kind_of_button_on_linux(cx: &mut TestAppContext) {
    every_way(Platform::Linux, &["native", "trafficLights"], cx);
}

/// As narrow as it goes, with the lights in it.
fn narrow(browser: &Browser, cx: &mut TestAppContext) {
    let sidebar = SettingsPatch::new().set("tabLayout", "sidebar").set("sidebarSide", "right");
    browser.patch(cx, sidebar.set("addressBar", "toolbar"));
    SHOWN.with_borrow_mut(|shown| shown.dragged = Some(320.0));
    browser.redraw(cx);
    assert!(lights_in_row(browser, cx), "{:?}", LIGHTS.get());
}

fn lights_in_row(browser: &Browser, cx: &mut TestAppContext) -> bool {
    let card = browser.drawn(cx, "savannah-terminal");
    LIGHTS.get().is_some_and(|[x, y]| card.contains(&point(px(x), px(y))))
}

#[gpui::test]
fn the_agent_that_is_open_is_in_sight(cx: &mut TestAppContext) {
    let _open = Open::with(0b1111, 0);
    let _drawn = DrawnPlatform::on(cx, Platform::Mac);
    let browser = still(cx);
    narrow(&browser, cx);
    for (picked, name) in [(0, "Claude"), (3, "Antigravity"), (1, "Codex"), (2, "OpenCode"), (0, "Claude")] {
        changed(0b1111, 0b1111, 0, picked);
        browser.redraw(cx);
        browser.redraw(cx);
        let shown = in_sight(&browser, cx);
        assert!(shown.iter().any(|shown| shown == name), "{name} is open, and there are {shown:?}");
        assert!(shown.len() < AGENTS.len(), "all of them fit: {shown:?}");
    }
}

#[gpui::test]
fn the_agents_that_do_not_fit_are_scrolled_to(cx: &mut TestAppContext) {
    let _open = Open::with(0b1111, 0);
    let _drawn = DrawnPlatform::on(cx, Platform::Mac);
    let browser = still(cx);
    narrow(&browser, cx);
    assert_eq!(in_sight(&browser, cx).first().map(String::as_str), Some("Claude"));
    let row = browser.drawn(cx, "terminal-agents").center();
    browser.visual(cx).simulate_event(gpui::ScrollEvent {
        position: row,
        delta: gpui::ScrollDelta::Pixels(point(px(-1000.0), px(0.0))),
        ..Default::default()
    });
    browser.redraw(cx);
    let shown = in_sight(&browser, cx);
    assert!(!shown.contains(&"Claude".to_owned()), "{shown:?}");
    assert!(shown.contains(&AGENTS[3].1.split(' ').next().unwrap_or_default().to_owned()), "{shown:?}");
}

#[gpui::test]
fn the_open_agent_stays_in_sight_when_the_lights_come_into_the_row(cx: &mut TestAppContext) {
    let _open = Open::with(0b1111, 3);
    let _drawn = DrawnPlatform::on(cx, Platform::Mac);
    let browser = still(cx);
    narrow(&browser, cx);
    for side in ["left", "right", "left", "right"] {
        browser.patch(cx, SettingsPatch::new().set("sidebarSide", side));
        browser.redraw(cx);
        browser.redraw(cx);
        assert_eq!(lights_in_row(&browser, cx), side == "right");
        let shown = in_sight(&browser, cx);
        assert!(shown.iter().any(|shown| shown == "Antigravity"), "sidebar {side}: {shown:?}");
    }
}
