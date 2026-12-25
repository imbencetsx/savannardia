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
    let sun = image::load_from_memory_with_format(
        include_bytes!("../../icons/sun-mask.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_luma8();
    if sun.dimensions() != image.dimensions() {
        return None;
    }
    let accent = key.accent().to_hsl();
    // Shift the warm palette around the Space hue. Keep each pixel's lightness
    // and alpha so the glass highlights, painted bands and shadow survive.
    let warm_hue = 0.10;
    for (pixel, sun) in image.pixels_mut().zip(sun.pixels()) {
        let [r, g, b, alpha] = pixel.0;
        if alpha == 0 || r == g && g == b && (r == 0 || r == 255) {
            continue;
        }
        let Hsl { h, s, l } = RgbaColor::rgb8(r, g, b).to_hsl();
        let hue_offset = ((h - warm_hue + 0.5).rem_euclid(1.0) - 0.5).clamp(-0.10, 0.10);
        let space_hue = accent.h + hue_offset * s;
        let space_saturation = s.max(0.35 * (1.0 - l)) * (accent.s * 1.5).min(1.0);
        // Keep the sun independent of the Space. The dark source grades from
        // yellow into green, so rotate that lower end back toward orange.
        let sun_hue = if key.dark {
            (0.15 - (h - 0.14) * 0.6).clamp(0.05, 0.15)
        } else {
            (0.06 + (h - 0.05) * 1.5).clamp(0.05, 0.15)
        };
        let coverage = f32::from(sun[0]) / 255.0;
        let hue_delta = (sun_hue - space_hue + 0.5).rem_euclid(1.0) - 0.5;
        let tint = Hsl {
            h: if sun[0] == 255 {
                sun_hue
            } else {
                (space_hue + hue_delta * coverage).rem_euclid(1.0)
            },
            s: space_saturation + (s - space_saturation) * coverage,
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
                assert_ne!(blue_art.get_pixel(256, 120), green_art.get_pixel(256, 120));
                let sun_hue = |y| {
                    let [r, g, b, _] = blue_art.get_pixel(256, y).0;
                    assert_eq!(blue_art.get_pixel(256, y), green_art.get_pixel(256, y));
                    RgbaColor::rgb8(r, g, b).to_hsl().h
                };
                assert!((0.12..0.17).contains(&sun_hue(160)), "yellow upper sun");
                assert!((0.04..0.12).contains(&sun_hue(280)), "orange lower sun");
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
