//! The app's icon as the app itself draws it: the dunes and the sun of
//! `savannah/icons/savannah.icon`, in the colours of a profile. Pictures of the
//! choices in Settings are made beforehand, by `savannah/icons/make.py`.

use crate::color::{Hsl, RgbaColor};
use crate::winter_icon::{SQUIRCLE_PATH, WinterMarkLayer};

mod shape;

/// What a choice is called. The ids are Ardia's, so one made before still counts.
pub fn name(id: &str) -> &'static str {
    match id.strip_suffix("-flat").unwrap_or(id) {
        "midnight" => "Night",
        "daylight" => "Noon",
        "plum" => "Dusk",
        "ocean" => "Dawn",
        "mono" => "Mono",
        "noir" => "Ember",
        _ => "Default",
    }
}

/// Only a Mac's Dock takes the profile's colour. Elsewhere there is no switch for
/// it, so the picture in Settings doesn't show it either.
pub fn tinted(chosen: bool) -> bool {
    chosen && cfg!(target_os = "macos")
}

/// Two ends of a gradient, from top to bottom, and how solid it is at the top.
struct Ramp(String, String, f32);

struct Colours {
    plate: Ramp,
    dunes: Ramp,
    sun: Ramp,
    edge: f32,
    shade: f32,
}

fn hsl(h: f32, s: f32, l: f32) -> String {
    RgbaColor::from_hsl(Hsl { h: h.rem_euclid(1.0), s, l }, 1.0).to_hex_rgb()
}

/// The icon's own colours, turned round to the profile's: the plate goes from a
/// little yellower to a little redder, the dunes redder still. The sun stays a sun.
fn colours(accent: RgbaColor, dark: bool) -> Colours {
    let Hsl { h, s, .. } = accent.to_hsl();
    let grey = s < 0.06;
    let s = if grey { 0.0 } else { s.clamp(0.35, 0.9) };
    let sun = |top: &str, foot: &str| match grey {
        true if dark => Ramp("#e4e4e4".into(), "#7c7c7c".into(), 1.0),
        true => Ramp("#a2a2a2".into(), "#6a6a6a".into(), 1.0),
        false => Ramp(top.into(), foot.into(), 1.0),
    };
    if dark {
        Colours {
            plate: Ramp(hsl(h, s * 0.35, 0.13), hsl(h, s * 0.40, 0.055), 1.0),
            dunes: Ramp(hsl(h, s * 0.55, 0.24), hsl(h - 0.02, s * 0.65, 0.46), 0.85),
            sun: sun("#ffd75a", "#f0703a"),
            edge: 0.30,
            shade: 0.45,
        }
    } else {
        Colours {
            plate: Ramp(hsl(h + 0.02, s * 0.95, 0.80), hsl(h - 0.01, s * 0.85, 0.62), 1.0),
            dunes: Ramp(hsl(h - 0.01, s * 0.70, 0.22), hsl(h - 0.03, s * 0.80, 0.50), 0.62),
            sun: sun("#ffd24a", "#fb5c43"),
            edge: 0.55,
            shade: 0.28,
        }
    }
}

fn gradient(id: &str, Ramp(top, foot, solid): &Ramp, from: i32, to: i32) -> String {
    format!(
        r##"<linearGradient id="{id}" x1="0" y1="{from}" x2="0" y2="{to}" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="{top}" stop-opacity="{solid}"/><stop offset="1" stop-color="{foot}"/></linearGradient>"##
    )
}

impl Colours {
    /// What the layers are filled with. The dunes' gradient ends at `foot`.
    fn fills(&self, foot: i32) -> String {
        [
            gradient("sun", &self.sun, 254, 711),
            gradient("dunes", &self.dunes, 574, foot),
            format!(
                r##"<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1024" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#fff" stop-opacity="{}"/><stop offset="1" stop-color="#fff" stop-opacity="{}"/></linearGradient>"##,
                self.edge,
                self.edge * 0.6
            ),
            format!(
                r##"<filter id="shade" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="10" stdDeviation="16" flood-color="#000" flood-opacity="{}"/></filter>"##,
                self.shade
            ),
        ]
        .concat()
    }
}

fn layer(layer: WinterMarkLayer) -> String {
    let (path, fill) = match layer {
        WinterMarkLayer::Sun => (shape::SUN, "sun"),
        WinterMarkLayer::Back => (shape::BACK, "dunes"),
        WinterMarkLayer::Front => (shape::FRONT, "dunes"),
    };
    format!(
        r##"<path d="{path}" fill="url(#{fill})" filter="url(#shade)"/><path d="{path}" stroke="url(#edge)" stroke-width="4"/>"##
    )
}

const LAYERS: [WinterMarkLayer; 3] =
    [WinterMarkLayer::Sun, WinterMarkLayer::Back, WinterMarkLayer::Front];

/// The whole icon, to the edge of its plate.
pub fn tile(accent: RgbaColor, dark: bool, size: u32) -> String {
    let colours = colours(accent, dark);
    let plate = gradient("plate", &colours.plate, 0, 1024);
    let fills = colours.fills(1024);
    let layers = LAYERS.map(layer).concat();
    let edge = colours.edge;
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="{size}" height="{size}" fill="none">"##,
            r##"<defs><clipPath id="tile"><path d="{squircle}"/></clipPath>{plate}{fills}</defs>"##,
            r##"<g clip-path="url(#tile)"><path d="{squircle}" fill="url(#plate)"/>{layers}"##,
            r##"<path d="{squircle}" stroke="#fff" stroke-opacity="{edge}" stroke-width="12"/></g></svg>"##,
        ),
        size = size,
        squircle = SQUIRCLE_PATH,
        plate = plate,
        fills = fills,
        layers = layers,
        edge = edge,
    )
}

/// One layer of the mark on a new tab, which moves them apart. There is no plate, so the dunes are whole.
pub fn mark(accent: RgbaColor, dark: bool, which: WinterMarkLayer) -> String {
    let [x, y, side] = shape::MARK;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {side} {side}" width="256" height="256" fill="none"><defs>{}</defs>{}</svg>"##,
        colours(accent, dark).fills(1136),
        layer(which)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_its_own_name_in_both_styles() {
        let ids = ["default", "midnight", "daylight", "plum", "ocean", "mono", "noir"];
        let names: std::collections::BTreeSet<_> = ids.iter().map(|id| name(id)).collect();
        assert_eq!(names.len(), ids.len());
        for id in ids {
            assert_eq!(name(&format!("{id}-flat")), name(id));
        }
    }

    #[test]
    fn the_icon_follows_the_profile_and_the_look() {
        let green = RgbaColor::hex(0x34c759);
        let blue = RgbaColor::hex(0x007aff);
        assert_ne!(tile(green, false, 64), tile(blue, false, 64));
        assert_ne!(tile(green, false, 64), tile(green, true, 64));
        assert!(tile(green, false, 64).contains(shape::SUN));
    }
}
