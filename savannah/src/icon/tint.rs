use ardia_theme::winter_icon::WinterIconThemeKey;
use ardia_theme::{Hsl, RgbaColor};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, ImageEncoder};

pub(crate) fn follows_space(id: &str) -> bool {
    matches!(id, "default" | "default-flat")
}

fn artwork(flat: bool, dark: bool) -> &'static [u8] {
    match (flat, dark) {
        (false, false) => include_bytes!("../../icons/default.png"),
        (false, true) => include_bytes!("../../icons/choices/midnight.png"),
        (true, false) => include_bytes!("../../icons/choices/default-flat.png"),
        (true, true) => include_bytes!("../../icons/choices/midnight-flat.png"),
    }
}

pub(crate) fn png(key: WinterIconThemeKey, flat: bool, size: u32) -> Option<Vec<u8>> {
    if size == 0 {
        return None;
    }
    let mut image =
        image::load_from_memory_with_format(artwork(flat, key.dark), image::ImageFormat::Png)
            .ok()?
            .into_rgba8();
    let accent = key.accent().to_hsl();
    // Shift the warm palette around the Space hue. Keep each pixel's lightness
    // and alpha so the glass highlights, painted bands and shadow survive.
    let warm_hue = 0.10;
    for pixel in image.pixels_mut() {
        let [r, g, b, alpha] = pixel.0;
        if alpha == 0 || r == g && g == b && (r == 0 || r == 255) {
            continue;
        }
        let Hsl { h, s, l } = RgbaColor::rgb8(r, g, b).to_hsl();
        let hue_offset = ((h - warm_hue + 0.5).rem_euclid(1.0) - 0.5).clamp(-0.10, 0.10);
        let tint = Hsl {
            h: (accent.h + hue_offset * s).rem_euclid(1.0),
            s: s.max(0.35 * (1.0 - l)) * (accent.s * 1.5).min(1.0),
            l,
        };
        pixel.0[..3].copy_from_slice(&RgbaColor::from_hsl(tint, 1.0).to_u8()[..3]);
    }
    let resized = crate::app_icon_theme::shrink_premultiplied(&image, size);
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
        .write_image(resized.as_raw(), size, size, ColorType::Rgba8.into())
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_styles_follow_the_space_without_losing_their_artwork() {
        for dark in [false, true] {
            let blue = WinterIconThemeKey::from_rgba(RgbaColor::hex(0x007aff), dark);
            let green = WinterIconThemeKey::from_rgba(RgbaColor::hex(0x34c759), dark);
            let decode = |bytes: &[u8]| image::load_from_memory(bytes).unwrap().into_rgba8();
            let tinted = |key, flat| decode(&png(key, flat, 512).unwrap());
            assert_ne!(tinted(blue, false), tinted(blue, true));
            for flat in [false, true] {
                let original = decode(artwork(flat, dark));
                let blue_art = tinted(blue, flat);
                let green_art = tinted(green, flat);
                assert_ne!(blue_art, green_art);
                let lightness =
                    |[r, g, b, _]: [u8; 4]| u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b));
                for (before, after) in original.pixels().zip(blue_art.pixels()) {
                    assert_eq!(before[3], after[3]);
                    assert!(lightness(before.0).abs_diff(lightness(after.0)) <= 2);
                }
            }
        }
    }
}
