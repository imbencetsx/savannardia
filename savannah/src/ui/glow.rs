//! The loading glow: while a page loads, the address bar's foot lights from
//! the left as far as the page has come, in the profile's colour flowing
//! along it. How far, and when it shows and lets go, is Ardia's `LoadFill`;
//! only the drawing is ours. A port of Savannah's AddressGlow.swift.

use std::sync::OnceLock;
use std::time::Instant;

use ardia_theme::color::{Oklab, RgbaColor};
use gpui::{
    AnyElement, Bounds, Hsla, IntoElement, Pixels, Styled, Window, canvas, fill, linear_color_stop,
    linear_gradient, point, size,
};

use crate::content::load_color::{GLOW_CONTRAST_ON_DARK, glow_contrast};
use crate::content::load_fill::{FieldLoadFill, LoadFrame, rim_radius};
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::sidebar::motion_clock;

/// Seconds for the colours to run once along the bar.
const PERIOD: f32 = 1.4;
const LINE: f32 = 1.5;
const LINE_ALPHA: f32 = 0.9;
/// The light the line throws: a band this high, blurred this far.
const BAND: f32 = LINE * 4.0;
const BLUR: f32 = 6.0;
const BAND_ALPHA: f32 = 0.55;
const SPILL: f32 = 10.0;
const ROW: f32 = 1.0;
/// How soft the leading edge is.
const EDGE: f32 = 36.0;
/// The share of the bar over which each end fades out.
const ENDS: f32 = 0.12;
/// Longest piece drawn as one straight blend, as a share of the bar.
const PIECE: f32 = 0.06;

/// Our glow in place of Ardia's, or nothing where the setting is off.
pub fn draw(field: &FieldLoadFill, frame: LoadFrame, still: bool) -> Option<AnyElement> {
    if !super::get().loading_glow {
        return None;
    }
    let light = Light {
        tones: tones(field.color, on_dark(field.color)),
        phase: if still { 0.0 } else { phase() },
        reach: frame.filled.clamp(0.0, 1.0),
        opacity: frame.opacity.clamp(0.0, 1.0),
    };
    let corner = rim_radius(field.width, field.height, field.radius);
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| light.paint(bounds, px(corner), window),
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

/// The glow's colour: the profile's at full strength, where everything else is
/// as quiet as the sidebar, since it is a thin line that has to be seen.
pub fn colour(theme: &ardia_theme::Theme, accent: RgbaColor) -> RgbaColor {
    if !super::on(|savannah| savannah.accent_colors) {
        return accent;
    }
    ardia_theme::savannah::accent::vivid(&theme.power_up_palette).unwrap_or(accent)
}

fn phase() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    let now = motion_clock::now();
    let since = now.saturating_duration_since(*START.get_or_init(|| now));
    (since.as_secs_f32() / PERIOD).fract()
}

/// Whether the bar is dark. It takes the page's colour, so the window doesn't
/// say; but Ardia has lifted `color` until it reads on a dark bar, and left it
/// as it is on a light one.
fn on_dark(color: Hsla) -> bool {
    let bar = gpui::rgb(0x1E1E1E).into();
    glow_contrast(color, bar) > GLOW_CONTRAST_ON_DARK * 0.8
}

/// What to flow between: the profile's colour made light enough to read on
/// the bar, with a lighter and a deeper turn of itself so it is seen to
/// move. A profile with no colour gets white and greys.
fn tones(color: Hsla, dark: bool) -> [RgbaColor; 4] {
    let rgb = color.to_rgb();
    let lab = RgbaColor::new(rgb.r, rgb.g, rgb.b, 1.0).to_oklab();
    let chroma = lab.a.hypot(lab.b);
    let grey = |level: f32, alpha: f32| RgbaColor::new(level, level, level, alpha);
    if chroma <= 0.02 {
        return if dark {
            [
                grey(1.0, 0.95),
                grey(0.62, 1.0),
                grey(1.0, 0.85),
                grey(0.45, 1.0),
            ]
        } else {
            [
                grey(0.0, 0.25),
                grey(0.0, 0.6),
                grey(0.0, 0.25),
                grey(0.0, 0.6),
            ]
        };
    }
    let own = chroma.clamp(0.06, 0.11);
    let level = if dark {
        lab.l.max(0.84)
    } else {
        lab.l.clamp(0.70, 0.76)
    };
    let turn = |l: f32, c: f32| {
        let (a, b) = (lab.a / chroma * c, lab.b / chroma * c);
        RgbaColor::from_oklab(Oklab { l, a, b }, 1.0)
    };
    let base = turn(level, own);
    [
        base,
        turn((level + 0.08).min(0.96), own * 0.55),
        base,
        turn(level - 0.08, own * 1.15),
    ]
}

struct Light {
    tones: [RgbaColor; 4],
    phase: f32,
    reach: f32,
    opacity: f32,
}

impl Light {
    fn tone(&self, x: f32) -> RgbaColor {
        let count = self.tones.len();
        let at = (x + self.phase).rem_euclid(1.0) * count as f32;
        let from = at as usize % count;
        let (a, b, t) = (self.tones[from], self.tones[(from + 1) % count], at.fract());
        let mix = |a: f32, b: f32| a + (b - a) * t;
        RgbaColor::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
    }

    /// How much of the light shows at `x`: faded at both ends, and past the front.
    fn shows(&self, x: f32, edge: f32) -> f32 {
        let ends = (x.min(1.0 - x) / ENDS).clamp(0.0, 1.0);
        let front = (1.0 + edge) * self.reach;
        ends * ((front - x) / edge).clamp(0.0, 1.0)
    }

    /// Where the blend changes slope, so each piece between two is straight.
    fn pieces(&self, edge: f32) -> Vec<f32> {
        let front = (1.0 + edge) * self.reach;
        let end = front.min(1.0);
        let count = self.tones.len() as f32;
        let turns = (0..=self.tones.len()).map(|i| (i as f32 / count - self.phase).rem_euclid(1.0));
        let steps = (0..=(1.0 / PIECE) as usize).map(|i| i as f32 * PIECE);
        let mut at: Vec<f32> = [0.0, ENDS, 1.0 - ENDS, front - edge, end]
            .into_iter()
            .chain(turns)
            .chain(steps)
            .filter(|x| (0.0..=end).contains(x))
            .collect();
        at.sort_by(f32::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        at
    }

    fn paint(&self, bar: Bounds<Pixels>, corner: Pixels, window: &mut Window) {
        let span = bar.size.width - corner * 2.0;
        if span <= px(0.0) || self.opacity <= 0.0 || self.reach <= 0.0 {
            return;
        }
        let edge = f32::from(px(EDGE)) / f32::from(span);
        let pieces = self.pieces(edge);
        let mut row = |up: f32, height: f32, alpha: f32| {
            for pair in pieces.windows(2) {
                let stop = |x: f32| {
                    let tone = self.tone(x);
                    hsla(tone.with_alpha(tone.a * self.shows(x, edge) * alpha * self.opacity))
                };
                let cell = Bounds::new(
                    point(
                        bar.left() + corner + span * pair[0],
                        bar.bottom() - px(up + height),
                    ),
                    size(span * (pair[1] - pair[0]), px(height)),
                );
                window.paint_quad(fill(
                    cell,
                    linear_gradient(
                        90.0,
                        linear_color_stop(stop(pair[0] + 1e-4), 0.0),
                        linear_color_stop(stop(pair[1] - 1e-4), 1.0),
                    ),
                ));
            }
        };
        let rows = ((BAND + SPILL * 2.0) / ROW) as usize;
        for index in 0..rows {
            let up = index as f32 * ROW - SPILL;
            row(up, ROW, BAND_ALPHA * thrown(up + ROW / 2.0));
        }
        row(0.0, LINE, LINE_ALPHA);
    }
}

/// The blurred band's strength `up` points above the bar's foot.
fn thrown(up: f32) -> f32 {
    let far = |distance: f32| 1.0 / (1.0 + (-1.702 * distance / BLUR).exp());
    far(up) - far(up - BAND)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(reach: f32, phase: f32) -> Light {
        Light {
            tones: tones(gpui::hsla(0.75, 0.6, 0.5, 1.0), true),
            phase,
            reach,
            opacity: 1.0,
        }
    }

    #[test]
    fn the_light_reaches_as_far_as_the_page_has_come_and_no_further() {
        let half = light(0.5, 0.0);
        assert_eq!(half.shows(0.3, 0.1), 1.0);
        assert!(half.shows(0.5, 0.1) > 0.0 && half.shows(0.5, 0.1) < 1.0);
        assert_eq!(half.shows(0.6, 0.1), 0.0);
        assert!(half.pieces(0.1).iter().all(|x| *x <= 0.55 + 1e-6));
        assert_eq!(light(1.0, 0.0).shows(0.5, 0.1), 1.0);
    }

    #[test]
    fn the_colours_flow_without_a_seam() {
        for phase in [0.0, 0.3, 0.99] {
            let light = light(1.0, phase);
            let (left, right) = (light.tone(0.0), light.tone(1.0));
            assert!((left.r - right.r).abs() < 1e-3 && (left.b - right.b).abs() < 1e-3);
        }
    }

    #[test]
    fn the_bar_is_read_off_the_colour_ardia_chose_for_it() {
        use crate::content::load_color::legible_on;
        for color in ardia_theme::ProfileColor::ALL {
            let swatch = hsla(color.spec().swatch);
            for light in [0xFFFFFF, 0xFBFAF7, 0xE8E4DA] {
                assert!(
                    !on_dark(legible_on(swatch, gpui::rgb(light).into())),
                    "{color:?} on {light:06X}"
                );
            }
            for dark in [0x000000, 0x1E1E1E, 0x2B2D31, 0x3A1F4D] {
                assert!(
                    on_dark(legible_on(swatch, gpui::rgb(dark).into())),
                    "{color:?} on {dark:06X}"
                );
            }
        }
    }

    #[test]
    fn a_deep_colour_is_lightened_and_a_grey_one_stays_grey() {
        let deep = tones(gpui::hsla(0.7, 0.9, 0.2, 1.0), true);
        assert!(deep.iter().all(|tone| tone.to_oklab().l > 0.7));
        let grey = tones(gpui::hsla(0.0, 0.0, 0.5, 1.0), true);
        assert!(grey.iter().all(|tone| tone.r == tone.g && tone.g == tone.b));
    }

    #[test]
    fn the_thrown_light_is_brightest_at_the_band_and_gone_at_the_spill() {
        assert!(thrown(BAND / 2.0) > thrown(BAND + 4.0));
        assert!((thrown(-2.0) - thrown(BAND + 2.0)).abs() < 1e-5);
        assert!(thrown(BAND + SPILL) < 0.12);
    }
}
