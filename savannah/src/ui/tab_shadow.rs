//! The shadow under the tab you are on, on Windows: black, close to it, and hardly there. Ardia has a wide
//! glow instead, a white one in the dark. Its setting for the glow still makes this one fainter, or none.

use ardia_theme::color::RgbaColor;
use ardia_theme::profile_theme::Glow;

const LIGHT: f32 = 0.10;
const DARK: f32 = 0.22;
const REACH: f32 = 5.0;

pub fn of(ardias: Glow, dark: bool) -> Glow {
    if cfg!(all(target_os = "windows", not(test))) { black(ardias, dark) } else { ardias }
}

fn black(ardias: Glow, dark: bool) -> Glow {
    Glow {
        color: RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: if dark { DARK } else { LIGHT } },
        radius: ardias.radius.min(REACH),
        ..ardias
    }
}

#[cfg(test)]
mod tests {
    use ardia_theme::profile_theme::ThemeFamily;
    use ardia_theme::{SelectedTabGlow, Theme};

    use super::black;

    #[test]
    fn it_is_black_and_faint_and_off_when_the_glow_is() {
        for dark in [false, true] {
            let theme = Theme::preset(ThemeFamily::Preset(ardia_theme::tokens::ProfileColor::Plum), dark);
            let shadow = |level| black(theme.selected_tab_glow(level), dark);
            let full = shadow(SelectedTabGlow::Full);
            assert_eq!([full.color.r, full.color.g, full.color.b], [0.0; 3]);
            assert!(full.color.a * full.opacity < 0.25);
            assert!(shadow(SelectedTabGlow::Soft).opacity < full.opacity);
            assert_eq!(shadow(SelectedTabGlow::Off).opacity, 0.0);
        }
    }
}
