//! A profile's accent: the middle of the colours picked, as OKLab sees it, no
//! more colourful than the sidebar shows them through its transparency, and
//! neither too dark nor too pale to show. Only the loading glow gets the
//! colour made vivid, as it has to be seen. Ardia's is the plain middle of its
//! gradient at full strength.

use crate::color::{Oklab, RgbaColor};

/// Under this a look has no colour of its own to bring out.
const COLOURED: f32 = 0.015;
const VIVID: f32 = 0.12;
/// The least and most colour an accent has, and how much more than the
/// sidebar: a button is small, and the same colour looks weaker on it.
const FAINTEST: f32 = 0.04;
const FULLEST: f32 = 0.11;
const SMALL: f32 = 1.5;
const DARKEST: f32 = 0.56;
const PALEST: f32 = 0.74;

/// The accent of a look with these colours, of which `shows` gets through the
/// sidebar's transparency; or `ardias` where they are grey.
pub fn of(colours: &[RgbaColor], shows: f64, ardias: RgbaColor) -> RgbaColor {
    if !super::on(|savannah| savannah.accent_colors) {
        return ardias;
    }
    with_chroma(colours, |own| as_shown(own * shows as f32)).unwrap_or(ardias)
}

/// The same colour at full strength, for the glow.
pub fn vivid(colours: &[RgbaColor]) -> Option<RgbaColor> {
    with_chroma(colours, |own| own.max(VIVID))
}

/// How colourful something small is beside a sidebar with this much colour.
pub fn as_shown(sidebar: f32) -> f32 {
    (sidebar * SMALL).clamp(FAINTEST, FULLEST)
}

fn with_chroma(colours: &[RgbaColor], chroma: impl FnOnce(f32) -> f32) -> Option<RgbaColor> {
    let lab = middle(colours)?;
    let own = lab.a.hypot(lab.b);
    if own <= COLOURED {
        return None;
    }
    Some(toned(lab, chroma(own), lab.l.clamp(DARKEST, PALEST)))
}

/// `colour`'s hue, this colourful and this light.
pub fn toned(colour: Oklab, chroma: f32, l: f32) -> RgbaColor {
    let own = colour.a.hypot(colour.b);
    let share = if own > 0.0001 { chroma / own } else { 0.0 };
    let lab = Oklab {
        l,
        a: colour.a * share,
        b: colour.b * share,
    };
    RgbaColor::from_oklab(lab, 1.0).quantized()
}

/// Halfway along the colours, one after the other.
pub fn middle(colours: &[RgbaColor]) -> Option<Oklab> {
    let last = colours.len().checked_sub(1)?;
    let (a, b) = (colours[last / 2], colours[last.div_ceil(2)]);
    let (a, b) = (a.to_oklab(), b.to_oklab());
    Some(Oklab {
        l: (a.l + b.l) / 2.0,
        a: (a.a + b.a) / 2.0,
        b: (a.b + b.b) / 2.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(colours: &[u32]) -> Option<Oklab> {
        let colours: Vec<_> = colours.iter().map(|c| RgbaColor::hex(*c)).collect();
        vivid(&colours).map(RgbaColor::to_oklab)
    }

    #[test]
    fn deep_blue_to_pale_grey_is_a_blue_not_a_grey() {
        for pair in [[0x0B2948, 0xA1A7AD], [0x00204F, 0xC8E0FF]] {
            let blue = lab(&pair).expect("a colour");
            assert!(blue.a.hypot(blue.b) > 0.1, "{blue:?}");
            assert!(blue.b < -0.1 && blue.a.abs() < 0.05, "{blue:?}");
            assert!(
                (DARKEST - 0.01..=PALEST + 0.01).contains(&blue.l),
                "{blue:?}"
            );
        }
    }

    #[test]
    fn greys_have_none_and_vivid_colours_keep_theirs() {
        assert!(lab(&[]).is_none());
        assert!(lab(&[0x202020, 0xE0E0E0]).is_none());
        let red = RgbaColor::hex(0xE5484D);
        assert!(vivid(&[red]).expect("a colour").distance(red) < 0.02);
    }

    #[test]
    fn an_accent_is_as_colourful_as_the_sidebar_shows_it() {
        let blue = [RgbaColor::hex(0x0066FF)];
        let chroma = |shows: f32| {
            let lab = with_chroma(&blue, |own| as_shown(own * shows))
                .expect("a colour")
                .to_oklab();
            lab.a.hypot(lab.b)
        };
        assert!(chroma(0.2) < chroma(0.4), "a clearer sidebar, a greyer accent");
        assert!(chroma(0.01) > 0.03 && chroma(1.0) < 0.115);
    }

    #[test]
    fn of_three_colours_the_middle_one_leads() {
        assert_eq!(lab(&[0xFF0000, 0x3B82F6, 0x00FF00]), lab(&[0x3B82F6]));
    }
}
