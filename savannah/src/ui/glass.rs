//! The Liquid Glass sidebar, as Savannah has it: in a profile it is on for,
//! the tab you're on is a pane of the Mac's own Liquid Glass, and the one
//! under the pointer a clearer pane in the profile's accent. The address field
//! and pinned tiles are glass in Ardia already, and the window's colours stay
//! as picked. The switch is with the profile's other looks.
//!
//! Only the tab you're on is a view of the Mac's: moving one makes it lay the
//! whole window out again, which a pane that follows the pointer can't afford.
//! That one is drawn, with Ardia's own drawn glass.

use std::hash::{DefaultHasher, Hash, Hasher};

use gpui::{
    AnyElement, Hsla, IntoElement, LiquidGlassStyle, PaintLiquidGlass, ParentElement, SharedString,
    Styled, canvas, div, hsla,
};

use crate::look::{Palette, liquid_glass_available};
use crate::primitives::controls::Toggle;
use crate::primitives::glass_states::paint_surface_glass;
use crate::primitives::tokens::{space, type_size};
use crate::scale::px;
use crate::sidebar::row_look::{self, Hairline, RowFill};
use crate::window::chrome::Chrome;

const TITLE: &str = "Liquid Glass sidebar";

/// Widths no hairline has, to tell a pane's mark from Ardia's own edges.
const LIVE: f32 = -1.0;
const RESTING: f32 = -2.0;
const HOVERED: f32 = -3.0;

/// White on the tab you're on, so it stands out at a glance, and Savannah's
/// share of the accent under the pointer.
const WHITE_DARK: f32 = 0.18;
const WHITE_LIGHT: f32 = 0.35;
const HOVER_TINT: f32 = 0.24;

pub fn on(profile: &str) -> bool {
    liquid_glass_available() && super::get().liquid_sidebar.contains(profile)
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
        border: Some(mark(pane, tint, c.look.dark, profile.as_str())),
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
    let live = match edge.width {
        LIVE => true,
        HOVERED => false,
        RESTING => return Some(div().into_any_element()),
        _ => return None,
    };
    let (tint, page, dark) = (edge.top.into(), edge.bottom.h, edge.bottom.l == 0.0);
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let corner_radius = px(row_look::chrome_radius());
                if !live {
                    paint_surface_glass(bounds, corner_radius, tint, dark, window);
                    return;
                }
                let mut id = DefaultHasher::new();
                ("savannah", page.to_bits()).hash(&mut id);
                window.paint_liquid_glass(PaintLiquidGlass {
                    id: Some(id.finish()),
                    bounds,
                    corner_radius,
                    tint: Some(tint),
                    style: LiquidGlassStyle::Regular,
                    group_id: None,
                    alpha: 1.0,
                    triangle: None,
                });
            },
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

/// A row's hairline carries its pane: the width says which, the top its tint,
/// the bottom its page and whether that is dark. One live pane to a page of
/// tabs, whichever row it is on, so the Mac keeps it rather than make another.
fn mark(pane: f32, tint: Hsla, dark: bool, profile: &str) -> Hairline {
    let mut page = DefaultHasher::new();
    profile.hash(&mut page);
    Hairline {
        top: tint,
        bottom: Hsla {
            h: (page.finish() % 1_000_000) as f32,
            l: if dark { 0.0 } else { 1.0 },
            ..Hsla::default()
        },
        width: pane,
    }
}

/// The switch, among a profile's looks, where the Mac has Liquid Glass.
pub fn row(profile: &SharedString, native: bool, p: &Palette) -> Option<AnyElement> {
    if profile.is_empty() || !liquid_glass_available() {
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
        let marked = |width| row(Some(mark(width, Hsla::default(), true, "work")));
        assert_eq!(under(false, marked(RESTING)).border, None);
        let hovered = under(true, marked(RESTING));
        assert_eq!(hovered.border.map(|edge| edge.width), Some(HOVERED));
        assert_eq!(hovered.hover, None);
        assert_eq!(under(false, marked(LIVE)), marked(LIVE));
    }

    #[test]
    fn each_profile_has_a_pane_of_its_own() {
        let page = |profile| mark(LIVE, Hsla::default(), true, profile).bottom.h;
        assert_eq!(page("work"), page("work"));
        assert_ne!(page("work"), page("home"));
    }
}
