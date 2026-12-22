//! Every pop-up in one style, Savannah's: what it says beside an icon in a
//! small tile, on Liquid Glass with a hint of the profile's accent in it.
//! The find bar, the toasts, the share window, the prompts, dialogs and
//! hover cards all take their glass from `tint`; the rest here is their shape.
//! The site panel is the one left clear (`panel.rs`).

use ardia_state::commands::Command;
use ardia_state::windows::Toast;
use ardia_theme::{RgbaColor, Theme};
use gpui::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, div, prelude::FluentBuilder,
};

use crate::content::web_slot::PageHoleShell;
use crate::look::Palette;
use crate::msg::Msg;
use crate::popovers::toast::COPIED_ICON;
use crate::popovers::toast::placement::Placement;
use crate::primitives::controls::IconButton;
use crate::primitives::glass::GlassRole;
use crate::primitives::icons::Icon;
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{line_height, radius, type_size};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::overlay_stage::{STACK_GAP, StageKey, measured_height};

/// The smoke under the colour, in dark, and the frost, in light.
const SMOKE: RgbaColor = RgbaColor::new(0.08, 0.08, 0.08, 1.0);
const FROST: RgbaColor = RgbaColor::WHITE;
/// How much of the accent is mixed into it.
const ACCENT_IN_SMOKE: f32 = 0.28;
const ACCENT_IN_FROST: f32 = 0.2;
/// How thick the whole lies on the glass.
const THICKNESS: f32 = 0.74;

const TILE: f32 = 26.0;
const TILE_CORNER: f32 = 7.0;
const TILE_INK: f32 = 0.10;
const TOAST_PAD: f32 = 6.0;
const TOAST_END: f32 = 14.0;
const TOAST_EDGE: f32 = 12.0;
const GAP: f32 = 9.0;

pub fn on() -> bool {
    super::on(|savannah| savannah.pop_ups)
}

fn tinted() -> bool {
    super::on(|savannah| savannah.tinted_glass)
}

fn mixed(accent: RgbaColor, dark: bool) -> RgbaColor {
    let (base, share) = if dark {
        (SMOKE, ACCENT_IN_SMOKE)
    } else {
        (FROST, ACCENT_IN_FROST)
    };
    let mix = |from: f32, to: f32| from + (to - from) * share;
    RgbaColor::new(
        mix(base.r, accent.r),
        mix(base.g, accent.g),
        mix(base.b, accent.b),
        THICKNESS,
    )
}

/// The tint of every pop-up's glass, in place of Ardia's grey one.
pub fn tint(theme: &Theme, ardia: Hsla) -> Hsla {
    if !tinted() {
        return ardia;
    }
    hsla(mixed(theme.roles.accent, theme.dark()))
}

/// The picked row on that glass: a light veil with a breath of the accent.
pub fn pick(theme: &Theme, ardia: Hsla) -> Hsla {
    if !tinted() {
        return ardia;
    }
    hsla(veil(theme.roles.accent, theme.dark()))
}

fn veil(accent: RgbaColor, dark: bool) -> RgbaColor {
    let (share, alpha) = if dark { (0.3, 0.17) } else { (1.0, 0.16) };
    let mix = |to: f32| 1.0 + (to - 1.0) * share;
    RgbaColor::new(mix(accent.r), mix(accent.g), mix(accent.b), alpha)
}

/// How thick the tint of a kind of glass is: the same on all pop-ups, dialogs
/// too, which Ardia leaves without any.
pub fn thickness(role: GlassRole) -> f32 {
    if tinted() && role != GlassRole::Sidebar {
        THICKNESS
    } else {
        role.opacity()
    }
}

/// The colour laid on the Mac's own popover: the downloads, not the site panel.
pub fn wash(p: &Palette, kind: &str) -> Option<Hsla> {
    (tinted() && p.glass && kind != "site").then_some(p.glass_panel_tint)
}

/// The ground of a pop-up that is a window of its own, with no glass.
pub fn solid(p: &Palette) -> Hsla {
    if !tinted() {
        return p.panel;
    }
    p.glass_panel_tint.alpha(1.0)
}

/// The bar on the new tab page, which lies on the page's own colour and so has
/// no glass either.
pub fn field(p: &Palette) -> Hsla {
    if !tinted() {
        return p.ntp_bar;
    }
    p.glass_panel_tint.alpha(if p.glass { 0.8 } else { 1.0 })
}

/// A small plate that comes and goes with the pointer (a link's address): the
/// colour without the glass, which would be too dear for it.
pub fn plate(plate: Div, p: &Palette) -> Div {
    if !tinted() {
        return plate;
    }
    plate
        .rounded(px(radius::control()))
        .bg(p.glass_panel_tint.alpha(0.94))
}

/// The profile's accent for what is picked in a pop-up, not the Mac's.
pub fn palette(p: &Palette) -> Palette {
    let mut p = *p;
    if tinted() {
        p.form_accent = p.accent;
    }
    p
}

fn tile(p: &Palette) -> Div {
    div()
        .flex_none()
        .size(px(TILE))
        .rounded(px(TILE_CORNER))
        .bg(p.text.opacity(TILE_INK))
        .flex()
        .items_center()
        .justify_center()
}

/// The icon at the side of a pop-up's title: its tile is larger than the slot
/// Ardia keeps for it by as much on every side.
pub fn icon(glyph: AnyElement, p: &Palette) -> AnyElement {
    if !on() {
        return glyph;
    }
    tile(p).m(px(-over())).child(glyph).into_any_element()
}

/// How far that tile reaches out of its slot, for what stands below it.
pub fn over() -> f32 {
    if on() {
        (TILE - ardia_theme::layout::panel::ICON_SLOT) / 2.0
    } else {
        0.0
    }
}

/// What stands between the find bar's two numbers: "1 of 3".
pub fn of(p: &Palette, ardia: impl IntoElement) -> AnyElement {
    if !on() {
        return ardia.into_any_element();
    }
    let word = div().text_color(p.text_secondary);
    word.child(crate::i18n::t("of")).into_any_element()
}

/// The search icon at the head of the find bar, as far from its side as from
/// its top.
pub fn find_icon(slot: Div, p: &Palette) -> Div {
    if !on() {
        return slot;
    }
    tile(p).ml(px(-5.0)).mr(px(5.0)).child(slot.mr(px(0.0)))
}

/// Whether the find bar keeps Ardia's line before its close button.
pub fn lines() -> bool {
    !on()
}

/// A button in a toast: a tile as wide as its words.
pub fn chip<E: Styled>(chip: E, p: &Palette) -> E {
    if !on() {
        return chip;
    }
    chip.h(px(TILE))
        .rounded(px(TILE_CORNER))
        .bg(p.text.opacity(TILE_INK))
}

/// A toast: its icon, its words with maybe a quieter line below, its buttons.
/// `hover` is the veil under the pointer on one that is itself a button.
#[allow(clippy::too_many_arguments)]
pub fn toast(
    p: &Palette,
    title: impl IntoElement,
    detail: Option<SharedString>,
    glyph: Option<AnyElement>,
    room: Option<f32>,
    actions: Vec<AnyElement>,
    lines: Option<usize>,
    hover: Option<Hsla>,
) -> PageHoleShell<Div> {
    let widest = crate::primitives::toasts::toast_width(room, actions.len() > 1);
    let tall = detail.is_some() || lines.is_some();
    let words = div()
        .min_w_0()
        .flex_shrink(1.)
        .flex()
        .flex_col()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(line_height::body()))
                .overflow_hidden()
                .text_ellipsis()
                .map(|this| match lines {
                    Some(lines) => this.line_clamp(lines),
                    None if tall => this,
                    None => this.whitespace_nowrap(),
                })
                .child(title),
        )
        .children(detail.map(|detail| {
            div()
                .text_size(px(type_size::small()))
                .line_height(px(line_height::small()))
                .text_color(p.text_secondary)
                .child(detail)
        }));
    let end = if actions.is_empty() { TOAST_END } else { TOAST_PAD };
    p.toast_panel(radius::card())
        .when_some(hover, |this, fill| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius::card()))
                    .group_hover(crate::primitives::toasts::TOAST_PRESS_GROUP, move |style| {
                        style.bg(fill)
                    }),
            )
        })
        .max_w(px(widest))
        .p(px(TOAST_PAD))
        .pl(px(if glyph.is_some() { TOAST_PAD } else { TOAST_END }))
        .pr(px(end))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(GAP))
        .text_size(px(type_size::body()))
        .text_color(p.text)
        .children(glyph.map(|glyph| tile(p).child(glyph)))
        .child(words)
        .children((!actions.is_empty()).then(|| {
            div()
                .flex()
                .flex_row()
                .flex_none()
                .gap(px(TOAST_PAD))
                .children(actions)
        }))
}

/// The button to share the address just copied, as on Savannah's own toast.
pub fn share(c: &Chrome, toast: &Toast) -> Option<AnyElement> {
    let tab = c.active.filter(|tab| {
        toast.action.is_none()
            && toast.icon.as_deref() == Some(COPIED_ICON)
            && toast.message == crate::popovers::menu_items::copied_link_message(&tab.url)
    })?;
    if !on() || Command::Share.refusal().is_some() {
        return None;
    }
    let button = IconButton::new("savannah-share-copied", Icon::Share, c.p)
        .square(TILE, TILE_CORNER)
        .glyph(13.0)
        .tooltip("Share…", c.p)
        .on_click(c.emit.click(Msg::Share(tab.id.clone())));
    let tile = tile(c.p).mr(px(TOAST_PAD - TOAST_END)).child(button);
    Some(tile.into_any_element())
}

/// Toasts stand at the page's top right corner, under whatever else is there.
pub(crate) fn place(c: &Chrome, page: Rect, ardia: Placement) -> Placement {
    if !on() {
        return ardia;
    }
    let window = c.window.id.as_str();
    let tab = c.active.map(|tab| tab.id.clone());
    let under: f32 = [
        tab.clone().map(StageKey::Find),
        Some(StageKey::Zoom),
        tab.map(StageKey::Handoff),
        Some(StageKey::MeetingAlert),
    ]
    .into_iter()
    .flatten()
    .filter_map(|key| measured_height(window, &key))
    .map(|height| height + STACK_GAP)
    .sum();
    Placement {
        top: ardia.top.max(page.y + TOAST_EDGE) + under,
        lean_left: 0.0,
        lean_right: TOAST_EDGE,
    }
}

/// Puts a column of toasts against its right side.
pub fn aside(column: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
    if on() { column.items_end() } else { column }
}

/// The same for one on its way out, which stands in a row of its own.
pub fn aside_row(row: Div) -> Div {
    if on() { row.justify_end() } else { row }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: RgbaColor = RgbaColor::new(0.27, 0.45, 0.85, 1.0);

    #[test]
    fn the_glass_takes_the_accent_and_stays_readable() {
        let dark = mixed(BLUE, true);
        assert!(dark.b > dark.r + 0.1, "clearly blue: {dark:?}");
        let white = RgbaColor::WHITE;
        assert!(white.contrast_ratio(dark.with_alpha(1.0)) >= 4.5);
        let light = mixed(BLUE, false);
        assert!(light.b > light.r + 0.08, "clearly blue: {light:?}");
        let black = RgbaColor::new(0.0, 0.0, 0.0, 1.0);
        assert!(black.contrast_ratio(light.with_alpha(1.0)) >= 4.5);
    }

    #[test]
    fn dialogs_have_the_same_glass_and_the_sidebar_keeps_its_own() {
        assert_eq!(THICKNESS, 0.74);
        assert_eq!(thickness(GlassRole::Sidebar), GlassRole::Sidebar.opacity());
    }
}
