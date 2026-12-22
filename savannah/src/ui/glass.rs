//! The Liquid Glass sidebar: a profile whose window stands on the Mac's own
//! Liquid Glass where Ardia's is frosted. Its colours, blur amount and grain
//! still lie on top as chosen. The switch is with the profile's other looks.
//! The AppKit half is `mac.rs`, handed over by the app as it starts.

use std::sync::OnceLock;

use gpui::{AnyElement, IntoElement, SharedString, Window};

use crate::look::{Palette, liquid_glass_available};
use crate::primitives::controls::Toggle;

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

/// The switch among a profile's looks, where the Mac has Liquid Glass.
pub fn switch(profile: &SharedString, native: bool, p: &Palette) -> Option<AnyElement> {
    if profile.is_empty() || !liquid_glass_available() || GROUND.get().is_none() {
        return None;
    }
    let edited = profile.clone();
    Some(
        Toggle::new(
            SharedString::from(format!("{profile}-liquid-glass")),
            on(profile),
            p,
        )
        .label("Liquid Glass")
        .native(native)
        .on_toggle(move |liquid, window, _| {
            ardia_theme::savannah::set_liquid_sidebar(&edited, liquid);
            window.refresh();
        })
        .into_any_element(),
    )
}
