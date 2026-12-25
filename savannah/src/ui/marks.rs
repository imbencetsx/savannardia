//! The site panel's icons that only macOS has, drawn by us elsewhere. Ardia
//! brings its own drawings for most of them, but not for these.

use std::sync::Arc;

use gpui::{AnyElement, Hsla, Image, ImageFormat, IntoElement, Rgba, Styled, img};

use crate::scale::px;

const MASKS: &str = concat!(
    r##"<path d="M1.9 3.6q4.4 1.8 8.8 0v5.2a4.4 5.3 0 0 1-8.8 0Z"/>"##,
    r##"<g fill="INK" stroke="none"><ellipse cx="4.6" cy="7.1" rx="1.05" ry=".85"/><ellipse cx="8" cy="7.1" rx="1.05" ry=".85"/>"##,
    r##"<path d="M4 9.5h4.6q-.3 2.2-2.3 2.2T4 9.5Z"/></g>"##,
    r##"<path d="M13 7.7q2.5.2 5-.8v5a4.3 5.1 0 0 1-8 2.4M12.9 14.8q1.4-1.3 2.9-.4"/>"##,
    r##"<ellipse cx="15.1" cy="10.8" rx="1.05" ry=".85" fill="INK" stroke="none"/>"##,
);
const MASKS_ON: &str = concat!(
    r##"<defs><mask id="face"><rect width="20" height="20" fill="#fff" stroke="none"/><g fill="#000" stroke="none">"##,
    r##"<ellipse cx="4.6" cy="7.1" rx="1.05" ry=".85"/><ellipse cx="8" cy="7.1" rx="1.05" ry=".85"/>"##,
    r##"<path d="M4 9.5h4.6q-.3 2.2-2.3 2.2T4 9.5Z"/></g></mask></defs>"##,
    r##"<path d="M1.9 3.6q4.4 1.8 8.8 0v5.2a4.4 5.3 0 0 1-8.8 0Z" fill="INK" mask="url(#face)"/>"##,
    r##"<path d="M13 7.7q2.5.2 5-.8v5a4.3 5.1 0 0 1-8 2.4M12.9 14.8q1.4-1.3 2.9-.4"/>"##,
    r##"<ellipse cx="15.1" cy="10.8" rx="1.05" ry=".85" fill="INK" stroke="none"/>"##,
);
const OPEN_LOCK: &str = concat!(
    r##"<rect x="3.25" y="7" width="9.5" height="7" rx="1.75"/>"##,
    r##"<path d="M5.25 7V4.6a2.75 2.75 0 0 1 5.3-1"/>"##,
);
const NO_SHIELD: &str = concat!(
    r##"<path d="M8 1.75 13 3.75v3.9c0 3.15-2.1 5.6-5 6.6-2.9-1-5-3.45-5-6.6v-3.9Z"/>"##,
    r##"<path d="M2 1.75 14 14.25"/>"##,
);

/// How large to draw an icon for it to look as macOS's does at `size`: Ardia's
/// drawings have room round them, which macOS's symbols don't. Always even, so
/// that it stands on whole pixels in the middle of its button.
pub fn drawn(size: f32) -> f32 {
    if cfg!(any(target_os = "macos", test)) {
        return size;
    }
    grown(size)
}

fn grown(size: f32) -> f32 {
    (size * 1.2 / 2.0).round() * 2.0
}

/// The icon in `color`, or None where the system or Ardia draws it.
pub fn mark(name: &str, size: f32, color: Hsla) -> Option<AnyElement> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let (body, room) = drawing(name)?;
    let size = size * room / 16.0;
    let image = Image::from_bytes(ImageFormat::Svg, inked(body, room, size, color).into_bytes());
    Some(img(Arc::new(image)).size(px(size)).into_any_element())
}

/// An icon's shapes and the square they are drawn in.
fn drawing(name: &str) -> Option<(&'static str, f32)> {
    Some(match name {
        "theatermasks" => (MASKS, 20.0),
        "theatermasks.fill" => (MASKS_ON, 20.0),
        "lock.open" => (OPEN_LOCK, 16.0),
        "shield.slash" => (NO_SHIELD, 16.0),
        _ => return None,
    })
}

fn inked(body: &str, room: f32, size: f32, color: Hsla) -> String {
    let Rgba { r, g, b, a } = color.into();
    let part = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    let ink = format!("#{:02x}{:02x}{:02x}", part(r), part(g), part(b));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {room} {room}" fill="none" stroke="{ink}" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" opacity="{a}">{}</svg>"#,
        body.replace("INK", &ink)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_is_a_drawing_with_ink() {
        for name in ["theatermasks", "theatermasks.fill", "lock.open", "shield.slash"] {
            let (body, room) = drawing(name).unwrap();
            let svg = inked(body, room, 20.0, gpui::rgb(0x336699).into());
            assert!(svg.contains("#336699") && !svg.contains("INK"));
            let drawn = crate::winter_icon::rasterize_svg_rgba(&svg, 32).unwrap();
            let inked = drawn.pixels().filter(|pixel| pixel.0[3] > 0).count();
            assert!(inked > 50, "{name} draws {inked} px");
        }
        assert!(drawing("link").is_none());
    }

    #[test]
    fn icons_grow_to_whole_even_sizes() {
        assert_eq!([11.0, 13.0, 13.5, 15.0].map(grown), [14.0, 16.0, 16.0, 18.0]);
    }
}
