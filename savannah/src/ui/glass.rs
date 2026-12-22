//! The Liquid Glass sidebar, as Savannah has it: in a profile it is on for,
//! the tab you're on is a pane of the Mac's own Liquid Glass that glides from
//! tab to tab, the one under the pointer is a clearer pane in the profile's
//! colour, the address field and pinned tiles (glass in Ardia already) show
//! theirs in full, and the window stands on Liquid Glass where Ardia's is
//! frosted. The switch is with the profile's other looks. The window's half
//! is `mac.rs`, handed over by the app as it starts.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

use gpui::{
    AnyElement, Hsla, IntoElement, LiquidGlassStyle, PaintLiquidGlass, ParentElement, SharedString,
    Styled, Window, WindowId, canvas, div, hsla,
};

use crate::look::{Palette, liquid_glass_available};
use crate::primitives::controls::Toggle;
use crate::primitives::tokens::{space, type_size};
use crate::scale::px;
use crate::sidebar::row_look::{self, Hairline, RowFill};
use crate::window::chrome::Chrome;

const TITLE: &str = "Liquid Glass sidebar";

/// Widths no hairline has, to tell a pane's mark from Ardia's own edges.
const LIVE: f32 = -1.0;
const RESTING: f32 = -2.0;
const HOVERED: f32 = -3.0;

/// White on the tab you're on, so it stands out at a glance; a breath of the
/// profile's colour under the pointer. Every pane shows in full.
const WHITE_DARK: f32 = 0.18;
const WHITE_LIGHT: f32 = 0.35;
const HOVER_TINT: f32 = 0.10;
const PANE: f32 = 1.0;

thread_local! {
    static LIQUID: RefCell<HashSet<WindowId>> = RefCell::default();
}

/// Lays Liquid Glass under a window, or takes it away.
pub type Ground = fn(&Window, bool);
static GROUND: OnceLock<Ground> = OnceLock::new();

pub fn drawn_by(ground: Ground) {
    let _ = GROUND.set(ground);
}

pub fn on(profile: &str) -> bool {
    liquid_glass_available() && super::get().liquid_sidebar.contains(profile)
}

/// Called whenever a window draws its ground, so it is right after a profile
/// switch, a full screen or a new setting without anyone telling it.
pub fn ground(profile: &str, window: &Window) {
    let on = on(profile);
    LIQUID.with_borrow_mut(|windows| {
        let window = window.window_handle().window_id();
        if on {
            windows.insert(window);
        } else {
            windows.remove(&window);
        }
    });
    if let Some(ground) = GROUND.get() {
        ground(window, on);
    }
}

/// How strongly the address field and the pinned tiles show their glass.
pub fn strength(window: &Window, ardias: f32) -> f32 {
    let window = window.window_handle().window_id();
    if LIQUID.with_borrow(|windows| windows.contains(&window)) {
        PANE
    } else {
        ardias
    }
}

/// What a tab's row is painted with: nothing but the mark of its pane, which
/// goes where Ardia's hairline would. `None` leaves the row as Ardia has it.
pub fn fill(c: &Chrome, active: bool, selected: bool) -> Option<RowFill> {
    let profile = c.sections.profile.as_ref().unwrap_or(&c.window.profile_id);
    let picked = selected && !active;
    if picked || row_look::quiet(c) || !on(profile.as_str()) {
        return None;
    }
    let (pane, tint) = if active {
        let white = if c.look.dark { WHITE_DARK } else { WHITE_LIGHT };
        (LIVE, hsla(0., 0., 1., white))
    } else {
        let hue = crate::primitives::theme_bridge::hsla(c.look.theme.hue());
        (RESTING, hue.opacity(HOVER_TINT))
    };
    Some(RowFill {
        rest: None,
        hover: (!active).then_some(c.p.tab_hover),
        pressed: (!active).then_some(c.p.tab_pressed),
        border: Some(mark(pane, tint, profile.as_str())),
        glow: active,
    })
}

/// A row as it is painted: under the pointer its pane takes the wash's place.
pub fn under(pointer: bool, mut fill: RowFill) -> RowFill {
    if let Some(edge) = fill.border.as_mut().filter(|edge| edge.width == RESTING) {
        if pointer {
            edge.width = HOVERED;
            fill.hover = None;
        } else {
            fill.border = None;
        }
    }
    fill
}

/// The pane a mark stands for. An edge of Ardia's own is none of ours.
pub fn pane(edge: &Hairline) -> Option<AnyElement> {
    let (style, name) = match edge.width {
        LIVE => (LiquidGlassStyle::Regular, "live"),
        HOVERED => (LiquidGlassStyle::Clear, "hovered"),
        RESTING => return Some(div().into_any_element()),
        _ => return None,
    };
    let mut id = DefaultHasher::new();
    ("savannah", name, edge.bottom.h.to_bits()).hash(&mut id);
    let (id, tint) = (id.finish(), edge.top);
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.paint_liquid_glass(PaintLiquidGlass {
                    id: Some(id),
                    bounds,
                    corner_radius: px(row_look::chrome_radius()),
                    tint: Some(tint.into()),
                    style,
                    group_id: None,
                    alpha: PANE,
                    triangle: None,
                });
            },
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

/// One pane to a page of tabs, whichever row it is on: the Mac then moves it
/// from tab to tab rather than making another.
fn mark(pane: f32, tint: Hsla, profile: &str) -> Hairline {
    let mut page = DefaultHasher::new();
    profile.hash(&mut page);
    Hairline {
        top: tint,
        bottom: Hsla {
            h: (page.finish() % 1_000_000) as f32,
            ..Hsla::default()
        },
        width: pane,
    }
}

/// The switch, among a profile's looks, where the Mac has Liquid Glass.
pub fn row(profile: &SharedString, native: bool, p: &Palette) -> Option<AnyElement> {
    if profile.is_empty() || !liquid_glass_available() || GROUND.get().is_none() {
        return None;
    }
    let id = SharedString::from(format!("{profile}-liquid-glass"));
    let edited = profile.clone();
    let switch = Toggle::new(id, on(profile), p)
        .label(TITLE)
        .native(native)
        .on_toggle(move |liquid, window, _| {
            ardia_theme::savannah::set_liquid_sidebar(&edited, liquid);
            window.refresh();
        });
    Some(
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(space::M))
            .text_size(px(type_size::small()))
            .text_color(p.text)
            .child(TITLE)
            .child(switch)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(border: Option<Hairline>) -> RowFill {
        RowFill {
            rest: None,
            hover: Some(hsla(0., 0., 1., 0.1)),
            pressed: None,
            border,
            glow: false,
        }
    }

    #[test]
    fn ardias_own_rows_and_edges_are_left_alone() {
        let edge = Hairline::even(hsla(0., 0., 1., 1.), 1.);
        for fill in [row(None), row(Some(edge))] {
            assert_eq!(under(true, fill), fill);
            assert_eq!(under(false, fill), fill);
        }
        assert!(pane(&edge).is_none());
    }

    #[test]
    fn a_row_has_a_pane_only_under_the_pointer_or_when_it_is_the_tab_you_are_on() {
        let marked = |width| row(Some(mark(width, Hsla::default(), "work")));
        assert_eq!(under(false, marked(RESTING)).border, None);
        let hovered = under(true, marked(RESTING));
        assert_eq!(hovered.border.map(|edge| edge.width), Some(HOVERED));
        assert_eq!(hovered.hover, None);
        assert_eq!(under(false, marked(LIVE)), marked(LIVE));
    }

    #[test]
    fn each_profile_has_a_pane_of_its_own() {
        let page = |profile| mark(LIVE, Hsla::default(), profile).bottom.h;
        assert_eq!(page("work"), page("work"));
        assert_ne!(page("work"), page("home"));
    }
}
