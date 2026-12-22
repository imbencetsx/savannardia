//! The marks at the top of the sidebar, its own button and back, forward,
//! reload and stop, as Savannah draws them: smaller, in a lighter stroke, with
//! more room round them. The size is `navIconSize`; `null` leaves size, stroke
//! and spacing Ardia's. The buttons and where they take a press stay Ardia's.

use ardia_theme::layout::toolbar;
use ardia_theme::tokens::IconButtonSize;

use crate::icon_picker::symbols::SymbolWeight;
use crate::window::chrome::Chrome;

/// Points from Ardia's places to Savannah's: the sidebar's button away from the
/// lights, reload in from the edge, and each of the three from the next.
const TOGGLE: f32 = 4.0;
const EDGE: f32 = 3.25;
const APART: f32 = 2.0;

/// The chosen size, or `side`, which is what Ardia would draw.
pub fn size(side: f32) -> f32 {
    if cfg!(test) {
        return side;
    }
    super::get().nav_icon.unwrap_or(side)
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
/// last of `count` buttons, and from one to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub toggle: f32,
    pub last: f32,
    pub step: f32,
}

/// Ardia's row with Savannah's spacing, or its own in a private window, whose
/// badge stands in that room.
pub fn row(c: &Chrome, ardias: Row, count: usize, plate: f32) -> Row {
    let private = c.window.profile_id.is_incognito();
    if cfg!(test) || private || super::get().nav_icon.is_none() {
        return ardias;
    }
    spaced(ardias, count, plate)
}

/// As much of the spacing as there is room for between the two groups.
fn spaced(row: Row, count: usize, plate: f32) -> Row {
    let gaps = count.saturating_sub(1) as f32;
    let room = row.last - gaps * row.step - row.toggle - plate;
    let share = (room / (TOGGLE + EDGE + gaps * APART)).clamp(0.0, 1.0);
    Row {
        toggle: row.toggle + TOGGLE * share,
        last: row.last - EDGE * share,
        step: row.step + APART * share,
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

    #[test]
    fn the_row_spreads_only_into_room_it_has() {
        let row = |last| Row {
            toggle: 104.0,
            last,
            step: 36.0,
        };
        let wide = spaced(row(224.0), 3, 30.0);
        assert_eq!((wide.toggle, wide.last, wide.step), (108.0, 220.75, 38.0));
        for last in [190.0, 206.0, 208.0, 212.0, 224.0] {
            let tight = spaced(row(last), 3, 30.0);
            let before = last - 2.0 * 36.0 - 104.0 - 30.0;
            let after = tight.last - 2.0 * tight.step - tight.toggle - 30.0;
            assert!(after >= before.min(0.0) - 0.001, "{last}: {after}");
        }
        assert_eq!(spaced(row(200.0), 3, 30.0), row(200.0));
    }
}
