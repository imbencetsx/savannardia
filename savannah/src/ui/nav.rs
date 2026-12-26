//! The marks at the top of the sidebar, its own button and back, forward,
//! reload and stop, as Savannah draws them: smaller, in a lighter stroke, with
//! more room round them. The size is `navIconSize`; `null` leaves size, stroke
//! and spacing Ardia's. Where Ardia leaves out forward, in a narrow sidebar, the
//! sidebar's button goes instead, and the others are there at their full size.

use ardia_theme::layout::toolbar;
use ardia_theme::tokens::IconButtonSize;
use ardia_theme::tokens::icon_button::TOOLBAR;

use crate::icon_picker::symbols::SymbolWeight;
use crate::sidebar::header::{HeaderButton, TOOLS_PITCH};
use crate::window::chrome::Chrome;

/// Points from Ardia's places to Savannah's: the sidebar's button away from the
/// lights, reload in from the edge, and each of the three from the next.
const TOGGLE: f32 = 4.0;
const EDGE: f32 = 3.25;
const APART: f32 = 2.0;

/// Without the sidebar's button: the room Ardia leaves before it that the lights
/// don't need, and the least from one button to the next. Below that reload goes.
const SPARE: f32 = 5.0;
const LEAST: f32 = 30.0;

/// The chosen size, or `side`, which is what Ardia would draw.
pub fn size(side: f32) -> f32 {
    if cfg!(test) {
        return side;
    }
    super::get().nav_icon.map_or(side, super::marks::drawn)
}

pub fn weight() -> SymbolWeight {
    match super::get().nav_icon {
        Some(_) => SymbolWeight::Regular,
        None => SymbolWeight::Semibold,
    }
}

/// The sidebar's own button, its mark at the same size as the others.
pub fn button(ardias: IconButtonSize) -> IconButtonSize {
    IconButtonSize {
        glyph: size(ardias.glyph),
        ..ardias
    }
}

/// Stop takes reload's place while a page loads, so it scales with it.
pub fn stop() -> f32 {
    stop_beside(size(toolbar::GLYPH))
}

fn stop_beside(reload: f32) -> f32 {
    toolbar::STOP_GLYPH * reload / toolbar::GLYPH
}

/// Where the row stands: the middle of the sidebar's button, the middle of the
/// last of `buttons`, and from one to the next. `plate` is the side of each, and
/// `shown` whether the sidebar's button is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub shown: bool,
    pub toggle: f32,
    pub last: f32,
    pub step: f32,
    pub plate: f32,
    pub buttons: Vec<HeaderButton>,
}

/// Ardia's row with Savannah's spacing, or its own in a private window, whose
/// badge stands in that room.
pub fn row(c: &Chrome, ardias: Row) -> Row {
    if cfg!(test) || c.window.profile_id.is_incognito() || super::right::applies(c) {
        return ardias;
    }
    if ardias.shown && ardias.buttons.len() < 3 {
        return without_toggle(ardias);
    }
    if super::get().nav_icon.is_none() {
        return ardias;
    }
    whole(spaced(ardias))
}

/// Back, forward and, where it fits, reload, in the sidebar's button's room too.
fn without_toggle(row: Row) -> Row {
    let full = TOOLBAR.box_size;
    let left = row.toggle - full / 2.0 - SPARE;
    let right = row.last + full / 2.0;
    let mut buttons = vec![HeaderButton::Back, HeaderButton::Forward];
    if (right - left) / 3.0 >= LEAST {
        buttons.push(HeaderButton::Reload);
    }
    let step = ((right - left) / buttons.len() as f32).min(TOOLS_PITCH);
    whole(Row {
        shown: false,
        step,
        plate: full,
        buttons,
        ..row
    })
}

/// On whole points and with even buttons, or the icons blur on a screen that isn't a dense one.
fn whole(row: Row) -> Row {
    Row {
        toggle: row.toggle.round(),
        last: row.last.floor(),
        step: row.step.floor(),
        plate: (row.plate / 2.0).floor() * 2.0,
        ..row
    }
}

/// As much of the spacing as there is room for between the two groups.
fn spaced(row: Row) -> Row {
    let gaps = row.buttons.len().saturating_sub(1) as f32;
    let room = row.last - gaps * row.step - row.toggle - row.plate;
    let share = (room / (TOGGLE + EDGE + gaps * APART)).clamp(0.0, 1.0);
    Row {
        toggle: row.toggle + TOGGLE * share,
        last: row.last - EDGE * share,
        step: row.step + APART * share,
        ..row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_keeps_its_proportion_to_reload() {
        assert_eq!(stop_beside(toolbar::GLYPH), toolbar::STOP_GLYPH);
        assert_eq!(stop_beside(toolbar::GLYPH / 2.0), toolbar::STOP_GLYPH / 2.0);
    }

    fn row(last: f32, step: f32, buttons: &[HeaderButton]) -> Row {
        Row {
            shown: true,
            toggle: 102.75,
            last,
            step,
            plate: 30.0,
            buttons: buttons.to_vec(),
        }
    }

    const ALL: [HeaderButton; 3] = [HeaderButton::Back, HeaderButton::Forward, HeaderButton::Reload];

    #[test]
    fn the_row_spreads_only_into_room_it_has() {
        let wide = spaced(row(224.0, 36.0, &ALL));
        assert_eq!((wide.toggle, wide.last, wide.step), (106.75, 220.75, 38.0));
        for last in [190.0, 206.0, 208.0, 212.0, 224.0] {
            let tight = spaced(row(last, 36.0, &ALL));
            let before = last - 2.0 * 36.0 - 102.75 - 30.0;
            let after = tight.last - 2.0 * tight.step - tight.toggle - 30.0;
            assert!(after >= before.min(0.0) - 0.001, "{last}: {after}");
        }
        assert_eq!(spaced(row(200.0, 36.0, &ALL)), row(200.0, 36.0, &ALL));
    }

    #[test]
    fn back_and_forward_are_there_at_full_size_at_every_width() {
        for width in 160..=214 {
            let ardias = row(width as f32 - 25.0, 33.0, &ALL[..1]);
            let ours = without_toggle(ardias.clone());
            assert!(!ours.shown);
            assert_eq!(ours.buttons[..2], ALL[..2], "{width}");
            assert_eq!(ours.buttons.len(), if width >= 183 { 3 } else { 2 }, "{width}");
            assert_eq!(ours.plate, TOOLBAR.box_size, "{width}");
            assert!(ours.step >= ours.plate, "{width}: {}", ours.step);
            let back = ours.last - (ours.buttons.len() - 1) as f32 * ours.step;
            assert!(back - ours.plate / 2.0 >= 102.75 - 15.0 - SPARE - 1.0, "{width}: {back}");
        }
    }
}
