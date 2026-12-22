//! The Liquid Glass sidebar: a profile whose window stands on the Mac's own
//! Liquid Glass where Ardia's is frosted. Its colours, blur amount and grain
//! still lie on top as chosen. The switch is with the profile's other looks.
//! The AppKit half is `mac.rs`, handed over by the app as it starts.

use std::sync::OnceLock;

use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, Window, div};

use crate::look::{Palette, liquid_glass_available};
use crate::primitives::controls::Toggle;
use crate::primitives::tokens::{space, type_size};
use crate::scale::px;

const TITLE: &str = "Liquid Glass sidebar";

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
    if let Some(ground) = GROUND.get() {
        ground(window, on(profile));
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
