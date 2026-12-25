//! Windows as the Mac looks: the desktop shows through the window's colours, blurred,
//! and what Ardia keeps for a Mac's glass is drawn frosted. The buttons are in `lights.rs`.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{App, Div, IntoElement, ParentElement, SharedString, Styled, Window, WindowBackgroundAppearance, div};

use crate::host::WindowCorner;
use crate::window::backdrop_fallback::{FallbackBackdrop, gradient_color};

/// Ardia's own tests are of its own look.
pub const ON: bool = cfg!(all(target_os = "windows", not(test)));

/// How round Windows 11 cuts a window, and what the page in it is rounded by: by the window's own
/// corner, as Ardia works it out, the page would be next to square.
const WINDOW: f32 = 8.0;
const PAGE: f32 = 20.0;
/// How many times what a Mac shows of the desktop is shown here, where the blur is a paler one, and
/// the least of the colours that stays.
const CLEARER: f32 = 2.6;
const LEAST: f32 = 0.5;

const FONT: &str = "Inter";
const FONTS: &str = "Resources/Savannah/fonts";
static HAS_FONT: AtomicBool = AtomicBool::new(false);

pub const fn background(ardias: WindowBackgroundAppearance) -> WindowBackgroundAppearance {
    if ON { WindowBackgroundAppearance::Blurred } else { ardias }
}

pub fn corner(corner: WindowCorner) -> WindowCorner {
    if !ON {
        return corner;
    }
    WindowCorner { current: corner.current.min(WINDOW), windowed: corner.windowed.max(PAGE) }
}

/// The window's colours over the desktop. The profile's transparency says how much of it shows.
pub fn over_desktop(
    colours: impl IntoElement,
    backdrop: &FallbackBackdrop,
    size: [f32; 2],
    window: &Window,
) -> Div {
    let through = ON && window.liquid_glass_available() && crate::look::glass_permitted();
    let cover = if through { cover(backdrop, size) } else { 1.0 };
    div().absolute().top_0().left_0().size_full().opacity(cover).child(colours)
}

fn cover(backdrop: &FallbackBackdrop, size: [f32; 2]) -> f32 {
    let middle = size.map(|side| side / 2.0);
    let over = |top: f32, under: f32| top + under * (1.0 - top);
    let base = gradient_color(&backdrop.base_gradient(size), middle, size).a;
    let top = backdrop.gradients.overlay.map_or(0.0, |overlay| gradient_color(&overlay, middle, size).a);
    let colour = over(over(top, base) * backdrop.gradients.opacity, backdrop.spec.base_tint.a);
    let clear = 1.0 - colour * backdrop.overlay_opacity();
    (1.0 - clear * CLEARER).clamp(LEAST, 1.0)
}

/// The words in the font nearest to the Mac's.
pub fn font(ardias: &str) -> SharedString {
    let ours = ON && HAS_FONT.load(Ordering::Relaxed);
    if ours { FONT.into() } else { ardias.to_owned().into() }
}

pub fn load_font(cx: &mut App) {
    if !ON {
        return;
    }
    let Some(folder) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(FONTS))) else { return };
    let fonts: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|file| file.path().extension().is_some_and(|kind| kind == "ttf"))
        .filter_map(|file| std::fs::read(file.path()).ok().map(Cow::Owned))
        .collect();
    if fonts.is_empty() {
        return log::warn!("[savannah] this build has no fonts of its own");
    }
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => {
            HAS_FONT.store(true, Ordering::Relaxed);
            cx.defer(|cx| cx.refresh_windows());
        }
        Err(problem) => log::warn!("[savannah] the fonts couldn't be read: {problem:#}"),
    }
}
