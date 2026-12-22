//! A profile's accent as Savannah works it out: the middle of the colours
//! picked, as OKLab sees it, made vivid enough to be a colour and neither too
//! dark nor too pale to show. Ardia's is the plain middle of its gradient,
//! which is near grey between a deep colour and a pale one.

use crate::color::{Oklab, RgbaColor};

/// Under this a look has no colour of its own to bring out.
const COLOURED: f32 = 0.015;
const VIVID: f32 = 0.12;
const DARKEST: f32 = 0.56;
const PALEST: f32 = 0.74;

/// The accent of a look with these colours, or `ardias` where they are grey.
pub fn of(colours: &[RgbaColor], ardias: RgbaColor) -> RgbaColor {
    if !super::on(|savannah| savannah.accent_colors) {
        return ardias;
    }
    vivid(colours).unwrap_or(ardias)
}

fn vivid(colours: &[RgbaColor]) -> Option<RgbaColor> {
    let mut lab = middle(colours)?;
    let chroma = lab.a.hypot(lab.b);
    if chroma <= COLOURED {
        return None;
    }
    let more = (VIVID / chroma).max(1.0);
    lab.a *= more;
    lab.b *= more;
    lab.l = lab.l.clamp(DARKEST, PALEST);
    Some(RgbaColor::from_oklab(lab, 1.0).quantized())
}

/// Halfway along the colours, one after the other.
fn middle(colours: &[RgbaColor]) -> Option<Oklab> {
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
    fn of_three_colours_the_middle_one_leads() {
        assert_eq!(lab(&[0xFF0000, 0x3B82F6, 0x00FF00]), lab(&[0x3B82F6]));
    }
}
