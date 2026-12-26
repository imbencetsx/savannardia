//! The sidebar on the right, on Windows: its first row ends in the window's corner, so the window's buttons
//! are in it and always there. Back and forward stand close before them, and what there is no room for is in
//! the menu behind ». `right_width.rs` is how wide it is.

use ardia_state::commands::Command;
use ardia_state::model::EffectiveLayout;
use ardia_theme::layout::lights;
use ardia_theme::tokens::{icon_button::TOOLBAR, radius};
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};

use super::caption::{BUTTON, ON};
use crate::content::toolbar::{IncognitoCuePlacement, incognito_cue_placement};
use crate::keybindings::hint;
use crate::msg::{MenuTarget, Msg};
use crate::popovers::context_menu::{MenuEntry, MenuItem};
use crate::primitives::a11y::Accessible;
use crate::scale::px;
use crate::sidebar::header::{HEADER_RIGHT, HeaderButton, TOOLS_EDGE, TOOLS_PITCH, minimal_parts_hidden};
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::place_at::PlaceAt;

/// The window's three buttons, and from one of ours to the next.
const CAPTIONS: f32 = 3.0 * BUTTON;
const STEP: f32 = 28.0;
const APART: f32 = 1.0;
/// A private window's badge.
const BADGE: f32 = 34.0;
/// Between the profile's name and the window's buttons, where the address is over the page.
const NAME_GAP: f32 = 4.0;

const MORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="#000" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3.5L6.5 7 3 10.5M7.5 3.5L11 7l-3.5 3.5"/></svg>"##;

/// The sidebar when it is on the right and has the window's buttons.
fn sidebar(layout: &ChromeLayout) -> Option<Rect> {
    let ours = ON
        && layout.trailing
        && layout.layout != EffectiveLayout::TopStrip
        && !layout.window_frame.full_screen
        && !layout.page_full_screen;
    layout.sidebar.or(layout.peek).filter(|_| ours)
}

/// Where the window's buttons are in it, how much of them shows while it opens, and how round the last is.
pub fn buttons(layout: &ChromeLayout) -> Option<(Rect, f32, f32)> {
    let panel = sidebar(layout)?;
    let floating = layout.sidebar.is_none();
    let share = match layout.sidebar_clip {
        Some(clip) if panel.w > 0.0 => clip.w / panel.w,
        _ => 1.0,
    };
    let place = Rect::new(panel.right() - CAPTIONS, panel.y, CAPTIONS, 2.0 * lights::ARC_CENTER[1]);
    Some((place, share, if floating { radius::card() } else { 0.0 }))
}

/// What Ardia's own row leaves free for them, with the address over the page: how wide, and the row's middle.
pub fn claim(layout: &ChromeLayout) -> Option<[f32; 2]> {
    sidebar(layout)?;
    let middle = layout.header - (ardia_theme::layout::sidebar::HEADER - lights::CENTER[1]);
    Some([CAPTIONS - HEADER_RIGHT + NAME_GAP, middle])
}

/// The row in the sidebar's own points: the middle of its button, where the badge starts, the middle of the
/// last of `buttons`, and whether » comes after that.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub toggle: bool,
    pub at: f32,
    pub badge: f32,
    pub buttons: Vec<HeaderButton>,
    pub step: f32,
    pub plate: f32,
    last: f32,
    more: bool,
}

/// Whether the sidebar has a button of its own, by Ardia's settings.
fn toggles(c: &Chrome) -> bool {
    c.state.settings.show_sidebar_button
        && !minimal_parts_hidden(c)
        && !ardia_theme::theme_look::hides("sidebarButton")
}

pub fn arranged(c: &Chrome) -> Option<Row> {
    sidebar(c.layout)?;
    let badge = incognito_cue_placement(c) == IncognitoCuePlacement::SidebarHeader;
    let navigates =
        c.active.is_some() && !minimal_parts_hidden(c) && !ardia_theme::theme_look::hides("navButtons");
    Some(arrange(c.layout.sidebar_width, toggles(c), navigates, badge))
}

fn arrange(width: f32, toggle: bool, navigates: bool, badge: bool) -> Row {
    let mut buttons = if navigates {
        vec![HeaderButton::Back, HeaderButton::Forward, HeaderButton::Reload]
    } else {
        Vec::new()
    };
    let menu = lights::ARC_CENTER[0] + TOOLBAR.box_size / 2.0 + APART;
    let at = lights::ARC_CENTER[0] + TOOLS_PITCH;
    let end = width - CAPTIONS - APART;
    let badge_room = if badge { BADGE } else { 0.0 };
    let after = if toggle { at + TOOLBAR.box_size / 2.0 + APART } else { menu };
    let more = navigates && after + badge_room + buttons.len() as f32 * STEP > end;
    if more {
        let fits = ((end - menu - badge_room) / STEP).floor().max(1.0) as usize;
        buttons.truncate(fits - 1);
    }
    Row {
        toggle: toggle && !more,
        at,
        badge: if more { menu } else { after } + 3.0,
        buttons,
        step: STEP,
        plate: STEP,
        last: end - STEP / 2.0 - if more { STEP } else { 0.0 },
        more,
    }
}

/// How much narrower Ardia is to take the sidebar for, so that its last button is where ours is.
pub fn taken(c: &Chrome) -> f32 {
    arranged(c)
        .map_or(0.0, |row| c.layout.sidebar_width - row.last - TOOLS_EDGE - TOOLBAR.box_size / 2.0)
}

/// Whether the row is this one, which `nav.rs` leaves as it is.
pub fn applies(c: &Chrome) -> bool {
    sidebar(c.layout).is_some()
}

/// The » and its menu, which is Ardia's own of the button to reload, with what else is missing from the row.
pub fn more(c: &Chrome) -> Option<AnyElement> {
    let row = arranged(c).filter(|row| row.more)?;
    let tab = c.active?.id.clone();
    let emit = c.emit.clone();
    let left = row.last + STEP / 2.0;
    let (hover, pressed) = (c.p.toolbar_hover, c.p.toolbar_pressed);
    let foot = lights::ARC_CENTER[1] + STEP / 2.0 + 4.0;
    let panel = sidebar(c.layout)?;
    let below = gpui::point(px(panel.x + left), px(panel.y + foot));
    Some(
        div()
            .id("arc-more")
            .debug_selector(|| "arc-more".into())
            .a11y_button("More")
            .place_at(Rect::new(left, lights::ARC_CENTER[1] - STEP / 2.0, STEP, STEP))
            .occlude()
            .rounded(px(radius::toolbar()))
            .flex()
            .items_center()
            .justify_center()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(pressed))
            .on_click(move |_, window, cx| {
                emit.send(Msg::Menu(Some((MenuTarget::Reload(tab.clone()), below))), window, cx)
            })
            .child(
                gpui::svg()
                    .data(MORE.as_bytes())
                    .flex_none()
                    .size(px(super::nav::size(TOOLBAR.glyph)))
                    .text_color(c.p.text_secondary),
            )
            .into_any_element(),
    )
}

/// The menu, while » is what opens it.
pub fn menu(c: &Chrome, reload: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let Some(row) = arranged(c).filter(|row| row.more) else {
        return reload;
    };
    let item = |command: Command, title: &'static str, symbol: &'static str| {
        MenuItem::new(command.id(), title)
            .symbol(symbol)
            .shortcut(hint(c.state, command.id()))
            .msg(Msg::command(command.id()))
            .entry()
    };
    let mut all = Vec::new();
    if !row.buttons.contains(&HeaderButton::Forward) {
        all.push(item(Command::Forward, "Forward", "chevron.right"));
    }
    if toggles(c) {
        all.push(item(Command::ToggleSidebar, "Hide Tabs", "sidebar.right"));
    }
    if !all.is_empty() {
        all.push(MenuEntry::Separator);
    }
    all.extend(reload);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_theme::savannah::right_width::{LEAST, START};

    const ALL: [HeaderButton; 3] = [HeaderButton::Back, HeaderButton::Forward, HeaderButton::Reload];

    #[test]
    fn everything_stands_apart_at_every_width() {
        for width in LEAST as i32..=400 {
            for case in 0..8 {
                let [toggle, navigates, badge] = [case & 1 != 0, case & 2 != 0, case & 4 != 0];
                let width = width as f32;
                let row = arrange(width, toggle, navigates, badge);
                let what = format!("{width} {toggle} {navigates} {badge}: {row:?}");
                let end = row.last + STEP / 2.0 + if row.more { STEP } else { 0.0 };
                assert!(end <= width - CAPTIONS, "{what}");
                let mut from = lights::ARC_CENTER[0] + TOOLBAR.box_size / 2.0;
                if row.toggle {
                    assert!(row.at - TOOLBAR.box_size / 2.0 >= from, "{what}");
                    from = row.at + TOOLBAR.box_size / 2.0;
                }
                if badge {
                    assert!(row.badge >= from, "{what}");
                    from = row.badge + BADGE - 4.0;
                }
                assert!(row.last + STEP / 2.0 - row.buttons.len() as f32 * STEP >= from, "{what}");
                assert_eq!(row.buttons, ALL[..row.buttons.len()], "{what}");
                if navigates {
                    assert!(!row.buttons.is_empty(), "back is always there: {what}");
                    assert_eq!(row.more, row.buttons.len() < 3 || (toggle && !row.toggle), "{what}");
                } else {
                    assert!(!row.more && row.toggle == toggle, "{what}");
                }
            }
        }
    }

    #[test]
    fn it_starts_out_with_back_forward_and_the_rest_in_the_menu() {
        let row = arrange(START, true, true, false);
        assert_eq!((row.buttons.as_slice(), row.more), (&ALL[..2], true));
        let wide = arrange(320.0, true, true, false);
        assert!(wide.toggle && !wide.more && wide.buttons == ALL);
    }
}
