//! The new tab bar as Savannah has it: ⌘T opens one empty field in the middle
//! of the window, and under a hairline the pinned tabs
//! or the last pages, none picked until an arrow key says so. What Return would
//! do stands at its end, where Ardia has a row of buttons below. The rows are
//! Ardia's, a little lower and in smaller type. Ardia's own two bars stand in
//! the same place, by the same sliders, with their buttons on Liquid Glass.

use std::cell::Cell;
use std::collections::HashSet;

use ardia_state::omnibox::suggest::{Suggestion, SuggestionResult};
use ardia_state::{BrowserState, WindowId};
use ardia_state::model::TabPin;
use ardia_state::settings::{NewTabCommandBar, SettingsPatch};
use ardia_theme::savannah::StartPages;
use ardia_theme::tokens::{capsule, pill_height};
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, Styled, div, relative};

use crate::look::{Look, Palette};
use crate::omnibox::CommandPanel;
use crate::omnibox::frame::{Frame, Variant};
use crate::omnibox::labels::destination_label;
use crate::omnibox::view;
use crate::primitives::glass::control_glass_of;
use crate::primitives::glass_states::{
    GLASS_CONTROL_GROUP, GlassBacking, GlassStates, stateful_glass,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::suggestion;
use crate::primitives::tokens::type_size;
use crate::scale::px;
use crate::settings::rows::Cards;
use crate::window::chrome::Chrome;

const SIDES: f32 = 32.0;
const FIELD: f32 = 55.0;
const FONT: f32 = 18.0;
const GLASS: f32 = 16.0;
const CORNER: f32 = 16.0;
const BELOW: f32 = 6.0;
/// How much lower a row is than Ardia's.
const TIGHTER: f32 = 4.0;
const LINE_INK: f32 = 0.09;
const LINE_SIDES: f32 = 12.0;
/// How far the line stands over the first row.
const LINE_LIFT: f32 = 4.0;
/// How many pages of a kind are offered before anything is typed, and how far
/// back to look for them.
const PAGES: usize = 3;
const LOOK_BACK: usize = 40;

pub fn on() -> bool {
    super::on(|savannah| savannah.new_tab_bar)
}

thread_local! {
    /// How many rows the bar that was opened last began with.
    static BEGAN_WITH: Cell<usize> = const { Cell::new(0) };
}

/// Notes how many rows a bar opens with, so that it can stand in the middle.
pub fn begins(rows: SuggestionResult) -> SuggestionResult {
    BEGAN_WITH.set(rows.items.len());
    rows
}

/// Where a bar stands, whichever style it has: in the middle of the window. It
/// keeps its place as the list grows.
pub fn frame(c: &Chrome, ardias: Frame) -> Frame {
    if !super::on(|_| true) {
        return ardias;
    }
    let set = super::get();
    let rows = BEGAN_WITH.get();
    let height = if set.new_tab_bar {
        resting(rows)
    } else if c.state.settings.new_tab_command_bar == NewTabCommandBar::Compact {
        FIELD
    } else {
        let list = view::list_height(c, Variant::Floating, rows);
        view::panel_height(c, Variant::Floating, list)
    };
    let window = (c.layout.width, c.layout.height);
    centred(window, height, set.bar_width, set.bar_lift / 100.0)
}

/// How tall ours is as it opens.
fn resting(rows: usize) -> f32 {
    if rows == 0 {
        return FIELD;
    }
    FIELD + rows as f32 * (suggestion::ROW_PITCH - TIGHTER) + BELOW
}

/// `lift` is how far over the window's middle its own stands, as a share of the
/// window.
fn centred(window: (f32, f32), height: f32, widest: f32, lift: f32) -> Frame {
    let width = (window.0 - 2.0 * SIDES).min(widest).max(0.0);
    let top = (window.1 - height) / 2.0 - window.1 * lift;
    Frame {
        left: (window.0 - width) / 2.0,
        top: top.max(SIDES / 2.0),
        width,
    }
}

pub(super) fn glassy(look: &Look) -> bool {
    look.p.glass && super::popup::on()
}

/// The row of buttons under Ardia's own bars, without the fills and lines that
/// Liquid Glass takes the place of.
pub fn button_look(look: &Look) -> Look {
    let mut look = look.clone();
    if glassy(&look) {
        let ink = look.p.text;
        look.p.chip_border = gpui::transparent_black();
        look.p.go = gpui::transparent_black();
        look.p.go_hover = ink.opacity(0.08);
        look.p.go_pressed = ink.opacity(0.16);
        look.p.on_go = ink;
    }
    look
}

/// One of them on Liquid Glass of its own, and the main one in the sidebar's
/// colour.
pub fn glass_button(
    name: &'static str,
    button: impl IntoElement,
    look: &Look,
    main: bool,
) -> AnyElement {
    if !glassy(look) {
        return button.into_any_element();
    }
    let corner = capsule(pill_height::BAR);
    let glass = if main {
        control_glass_of(super::popup::main(&look.theme), look.dark, corner, None)
    } else {
        stateful_glass(look, corner, GlassStates::TILE, GlassBacking::Native)
    };
    div()
        .id(name)
        .group(GLASS_CONTROL_GROUP)
        .relative()
        .flex_none()
        .child(glass)
        .child(button)
        .into_any_element()
}

const STYLE: &str = "newTabCommandBar";

/// The choices under Ardia's "Command bar style", with ours among them.
pub fn styles(key: &str, ardias: Cards) -> Cards {
    if key != STYLE || cfg!(test) {
        return ardias;
    }
    &[
        ("savannah", "Savannah", ""),
        ("expanded", "Expanded", ""),
        ("compact", "Compact", ""),
    ]
}

/// The one chosen.
pub fn style(key: &str, ardias: String) -> String {
    if key == STYLE && on() { "savannah".to_owned() } else { ardias }
}

/// What a press on one changes. `ardia_theme::savannah::follow` reads ours from
/// it as it is applied, since Ardia has no such style.
pub fn picked(key: &str, style: &str) -> Option<SettingsPatch> {
    (key == STYLE && !cfg!(test)).then(|| picked_as(style))
}

fn picked_as(style: &str) -> SettingsPatch {
    let patch = SettingsPatch::new()
        .set(STYLE, style)
        .set("newTabOpens", "commandBar");
    if style == "expanded" {
        patch.set("commandBarShowPinned", serde_json::Value::Null)
    } else {
        patch
    }
}

/// The picture of ours: the glass with a hairline and three pages, none picked.
pub fn picture(p: &Palette, style: &str) -> Option<AnyElement> {
    if style != "savannah" {
        return None;
    }
    let stroke = |share: f32, ink: f32| {
        div()
            .h(px(3.0))
            .w(relative(share))
            .rounded(px(1.5))
            .bg(p.text.opacity(ink))
    };
    let page = |share: f32| {
        let icon = div()
            .flex_none()
            .size(px(5.0))
            .rounded(px(1.5))
            .bg(p.text.opacity(0.4));
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .h(px(11.0))
            .child(icon)
            .child(stroke(share, 0.6))
            .child(stroke(0.2, 0.25))
    };
    let bar = div()
        .w(relative(0.7))
        .mb(px(6.0))
        .flex()
        .flex_col()
        .px(px(8.0))
        .pb(px(3.0))
        .rounded(px(7.0))
        .border(px(1.0))
        .border_color(p.text.opacity(0.12))
        .bg(super::popup::field(p))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .h(px(20.0))
                .child(icon(Icon::Search, 8.0, p.text_secondary))
                .child(stroke(0.36, 0.3)),
        )
        .child(div().h(px(1.0)).mb(px(2.0)).bg(p.text.opacity(LINE_INK)))
        .children([0.42, 0.3, 0.36].map(page));
    let page = div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(bar);
    Some(page.into_any_element())
}

/// The size of what is typed.
pub fn font(ardia: f32) -> f32 {
    if on() { FONT } else { ardia }
}

pub fn corner(ardia: f32) -> f32 {
    if on() { CORNER } else { ardia }
}

/// The room under the last row, which Ardia leaves to its row of buttons.
pub fn below(ardia: f32) -> f32 {
    if on() { BELOW } else { ardia }
}

/// The search icon's size.
pub fn glass(ardia: f32) -> f32 {
    if on() { GLASS } else { ardia }
}

/// How tall a row is, or how far apart two are.
pub fn row(ardia: f32) -> f32 {
    if on() { ardia - TIGHTER } else { ardia }
}

/// The size of a row's type.
pub fn words(ardia: f32, savannah: f32) -> f32 {
    if on() { savannah } else { ardia }
}

/// A page's address after its title.
pub fn detail(address: &str) -> String {
    if on() {
        format!("\u{2002}{address}")
    } else {
        format!(" — {address}")
    }
}

/// The hairline between the field and its list, in no room of its own.
pub fn line(c: &Chrome, panel: Option<&CommandPanel>) -> Option<AnyElement> {
    panel.filter(|panel| on() && panel.list_shown())?;
    let line = div()
        .absolute()
        .top(px(-LINE_LIFT))
        .left(px(LINE_SIDES))
        .right(px(LINE_SIDES))
        .h(px(1.0))
        .bg(c.p.text.opacity(LINE_INK));
    Some(div().relative().h(px(0.0)).child(line).into_any_element())
}

/// What stands under the field before anything is typed.
pub fn start(state: &BrowserState, window: &WindowId) -> SuggestionResult {
    SuggestionResult {
        items: pages(state, window, super::get().start_pages),
        ..Default::default()
    }
}

fn pages(state: &BrowserState, window: &WindowId, start: StartPages) -> Vec<Suggestion> {
    let mut items = match start {
        StartPages::Pinned | StartPages::Both => pinned(state, window),
        StartPages::Recent | StartPages::None => Vec::new(),
    };
    let recents = match start {
        StartPages::Pinned => PAGES - items.len(),
        StartPages::Recent | StartPages::Both => PAGES,
        StartPages::None => 0,
    };
    items.extend(recent(state, window, recents));
    items
}

/// The first pinned tabs as the sidebar has them, tiles before rows, without
/// the one in front.
fn pinned(state: &BrowserState, window: &WindowId) -> Vec<Suggestion> {
    let front = state.active_tab(window.as_str()).map(|tab| &tab.id);
    let mut tabs: Vec<_> = state
        .view_tabs(window.as_str(), None)
        .into_iter()
        .filter(|tab| tab.pin.is_some() && !tab.url.is_empty() && Some(&tab.id) != front)
        .collect();
    tabs.sort_by_key(|tab| !tab.pin.as_ref().is_some_and(TabPin::is_tile));
    tabs.into_iter()
        .take(PAGES)
        .map(|tab| Suggestion::Page {
            url: tab.url.clone(),
            title: tab
                .custom_title
                .clone()
                .filter(|own| !own.is_empty())
                .unwrap_or_else(|| tab.title.clone()),
            favicon: tab.favicon.clone(),
            tab_id: Some(tab.id.clone()),
            bookmarked: false,
            visited: false,
        })
        .collect()
}

/// The pages last looked at that aren't open in a tab. None in a private window.
fn recent(state: &BrowserState, window: &WindowId, most: usize) -> Vec<Suggestion> {
    let profile = state
        .window(window.as_str())
        .map(|shown| &shown.profile_id)
        .filter(|profile| !profile.is_incognito());
    let Some((profile, history)) =
        profile.and_then(|profile| Some((profile, state.suggestion_history(profile)?)))
    else {
        return Vec::new();
    };
    let open: HashSet<&str> = ardia_state::tab_share::open_tabs_by_use(state, profile, window)
        .into_iter()
        .map(|(tab, _)| tab.url.as_str())
        .collect();
    history
        .recent(LOOK_BACK)
        .into_iter()
        .filter(|page| !page.title.trim().is_empty() && !open.contains(page.url.as_str()))
        .take(most)
        .map(|page| Suggestion::Page {
            url: page.url.clone(),
            title: page.title.clone(),
            favicon: page.favicon.clone(),
            tab_id: None,
            bookmarked: false,
            visited: true,
        })
        .collect()
}

/// Whether the bar keeps Ardia's row of buttons at its foot.
pub fn footer(variant: Variant) -> bool {
    !(on() && matches!(variant, Variant::Floating | Variant::Hero))
}

/// What Return will do, at the end of the field, once there is something typed.
pub fn answer(c: &Chrome, variant: Variant, panel: Option<&CommandPanel>) -> Option<AnyElement> {
    let panel = panel.filter(|panel| !footer(variant) && !panel.typed().trim().is_empty())?;
    let p = c.p;
    let words = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_size(px(type_size::small()))
        .text_color(p.text_secondary)
        .child(destination_label(panel.chosen()))
        .child(icon(Icon::Return, 11.0, p.text_secondary));
    Some(words.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_in_the_middle_of_the_window_or_as_much_higher_as_asked() {
        for rows in [0, 1, 3, 6] {
            let height = resting(rows);
            let frame = centred((1200.0, 760.0), height, 640.0, 0.0);
            assert_eq!((frame.left, frame.width), (280.0, 640.0));
            assert_eq!(frame.top + height / 2.0, 380.0);
            let higher = centred((1200.0, 760.0), height, 640.0, 0.1);
            assert!((frame.top - higher.top - 76.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_small_window_keeps_it_inside() {
        let frame = centred((300.0, 90.0), 169.0, 640.0, 0.35);
        assert_eq!((frame.left, frame.width), (32.0, 236.0));
        assert!(frame.top >= 16.0);
    }

    #[test]
    fn a_style_is_one_press_whatever_a_new_tab_opened_before() {
        for style in ["savannah", "expanded", "compact"] {
            let patch = picked_as(style);
            assert_eq!(patch.get(STYLE), Some(&style.into()));
            assert_eq!(patch.get("newTabOpens"), Some(&"commandBar".into()));
        }
    }

    fn world() -> (BrowserState, WindowId) {
        use ardia_state::actions::NewTab;
        use ardia_state::history::HistoryEntry;
        use ardia_state::persistence::session::{LoadOptions, SessionData};
        use ardia_state::windows::WindowKind;
        use ardia_state::{Action, IdGen};
        let ids = IdGen::with_launch("start");
        let mut state =
            BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 1_000);
        let mut now = 1_000;
        let mut act = |action: Action| {
            now += 1_000;
            state.apply(action, now, &ids).unwrap()
        };
        let window = act(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: None,
            frame: None,
        })
        .window
        .unwrap();
        for (url, pin) in [
            ("https://row.test/", Some(TabPin::Row)),
            ("https://tile.test/", Some(TabPin::TILE)),
            ("https://4.test/", None),
        ] {
            let tab = act(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: Some(url.to_owned()),
                    ..NewTab::default()
                },
            })
            .tab
            .unwrap();
            if pin.is_some() {
                act(Action::SetPin { tab, pin });
            }
        }
        let entries = (0..6)
            .map(|at| HistoryEntry {
                url: format!("https://{at}.test/"),
                title: if at == 5 { String::new() } else { format!("Page {at}") },
                favicon: None,
                visits: 1,
                last_visit: 100 + at,
                visit_times: vec![],
            })
            .collect();
        let profile = state.window(window.as_str()).unwrap().profile_id.clone();
        state
            .apply(Action::ReplaceHistory { profile, entries }, 90_000, &ids)
            .unwrap();
        (state, window)
    }

    #[test]
    fn it_opens_with_the_pinned_tabs_the_last_pages_or_both() {
        let (state, window) = world();
        let sites = |start| -> Vec<String> {
            pages(&state, &window, start)
                .into_iter()
                .filter_map(|item| match item {
                    Suggestion::Page { url, .. } => Some(url),
                    _ => None,
                })
                .map(|url| url.replace("https://", "").replace(".test/", ""))
                .collect()
        };
        assert_eq!(sites(StartPages::Pinned), ["tile", "row", "3"]);
        assert_eq!(sites(StartPages::Recent), ["3", "2", "1"]);
        assert_eq!(sites(StartPages::Both), ["tile", "row", "3", "2", "1"]);
        assert!(sites(StartPages::None).is_empty());
    }
}
