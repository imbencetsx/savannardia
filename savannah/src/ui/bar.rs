//! The new tab bar as Savannah has it: ⌘T opens one empty field over the
//! page, in the middle a little above its centre, and under a hairline the
//! pages last looked at, none of them picked until an arrow key says so. What Return would do stands at its end, where
//! Ardia has a row of buttons below. The rows are Ardia's,
//! a little lower and in smaller type.

use std::collections::HashSet;

use ardia_state::omnibox::suggest::{Suggestion, SuggestionResult};
use ardia_state::{BrowserState, WindowId};
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use crate::omnibox::CommandPanel;
use crate::omnibox::frame::{Frame, Variant};
use crate::omnibox::labels::destination_label;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::type_size;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;

const WIDEST: f32 = 640.0;
const SIDES: f32 = 32.0;
const FIELD: f32 = 55.0;
/// How far over the page's centre the field's own stands, at most.
const LIFT: f32 = 120.0;
const LIFT_SHARE: f32 = 0.16;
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
/// The pages offered before anything is typed, and how far back to look.
const RECENT: usize = 3;
const LOOK_BACK: usize = 40;

pub fn on() -> bool {
    super::on(|savannah| savannah.new_tab_bar)
}

/// Where the bar stands: on the page, not the window with its sidebar.
pub fn centred_frame(card: Rect, window_width: f32) -> Frame {
    if on() {
        centred(card)
    } else {
        crate::omnibox::frame::centred_frame(card, window_width)
    }
}

fn centred(card: Rect) -> Frame {
    let width = (card.w - 2.0 * SIDES).min(WIDEST).max(0.0);
    let over = LIFT.min(card.h * LIFT_SHARE);
    Frame {
        left: card.x + (card.w - width) / 2.0,
        top: (card.y + card.h / 2.0 - over - FIELD / 2.0).max(card.y + SIDES / 2.0),
        width,
    }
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

/// The pages last looked at that aren't open in a tab, before anything is
/// typed. None in a private window.
pub fn recent(state: &BrowserState, window: &WindowId) -> SuggestionResult {
    if super::on(|savannah| savannah.recent_pages) {
        last_pages(state, window)
    } else {
        SuggestionResult::default()
    }
}

fn last_pages(state: &BrowserState, window: &WindowId) -> SuggestionResult {
    let profile = state
        .window(window.as_str())
        .map(|shown| &shown.profile_id)
        .filter(|profile| !profile.is_incognito());
    let Some((profile, history)) =
        profile.and_then(|profile| Some((profile, state.suggestion_history(profile)?)))
    else {
        return SuggestionResult::default();
    };
    let open: HashSet<&str> = ardia_state::tab_share::open_tabs_by_use(state, profile, window)
        .into_iter()
        .map(|(tab, _)| tab.url.as_str())
        .collect();
    let items = history
        .recent(LOOK_BACK)
        .into_iter()
        .filter(|page| !page.title.trim().is_empty() && !open.contains(page.url.as_str()))
        .take(RECENT)
        .map(|page| Suggestion::Page {
            url: page.url.clone(),
            title: page.title.clone(),
            favicon: page.favicon.clone(),
            tab_id: None,
            bookmarked: false,
            visited: true,
        })
        .collect();
    SuggestionResult {
        items,
        ..Default::default()
    }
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
    fn it_stands_in_the_middle_of_the_page_a_little_high() {
        let card = Rect::new(8.0, 8.0, 930.0, 744.0);
        let frame = centred(card);
        assert_eq!(frame.width, WIDEST);
        assert_eq!(frame.left + frame.width / 2.0, card.x + card.w / 2.0);
        let centre = frame.top + FIELD / 2.0;
        assert!(centre < 380.0 && centre > 380.0 - LIFT - 0.1);
    }

    #[test]
    fn a_small_page_keeps_it_inside() {
        let frame = centred(Rect::new(0.0, 0.0, 300.0, 90.0));
        assert_eq!((frame.left, frame.width), (32.0, 236.0));
        assert!(frame.top >= 16.0);
    }

    #[test]
    fn the_last_pages_not_open_in_a_tab_come_first_to_last() {
        use ardia_state::history::HistoryEntry;
        use ardia_state::persistence::session::{LoadOptions, SessionData};
        use ardia_state::windows::WindowKind;
        use ardia_state::{Action, IdGen};
        let ids = IdGen::with_launch("recent");
        let mut state =
            BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 1_000);
        let opened = state
            .apply(
                Action::OpenWindow {
                    kind: WindowKind::Main,
                    profile: None,
                    url: Some("https://4.test/".to_owned()),
                    frame: None,
                },
                2_000,
                &ids,
            )
            .unwrap();
        let window = opened.window.unwrap();
        let profile = state.window(window.as_str()).unwrap().profile_id.clone();
        let entries = (0..6).map(|at| HistoryEntry {
            url: format!("https://{at}.test/"),
            title: if at == 5 { String::new() } else { format!("Page {at}") },
            favicon: None,
            visits: 1,
            last_visit: 100 + at,
            visit_times: vec![],
        });
        let entries = entries.collect();
        state
            .apply(Action::ReplaceHistory { profile, entries }, 3_000, &ids)
            .unwrap();
        let urls: Vec<String> = last_pages(&state, &window)
            .items
            .into_iter()
            .filter_map(|item| match item {
                Suggestion::Page { url, .. } => Some(url),
                _ => None,
            })
            .collect();
        assert_eq!(urls, ["https://3.test/", "https://2.test/", "https://1.test/"]);
    }
}
