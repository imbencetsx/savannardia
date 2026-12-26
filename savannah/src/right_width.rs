//! How wide the sidebar is on the right, on Windows: the window's buttons are in its first row there, so it
//! starts out wider and doesn't go as narrow as on the left. The one width that is saved is for both.

use crate::layout::{DEFAULT_SIDEBAR_WIDTH, SIDEBAR_MIN_WIDTH, shown_sidebar_width};

const ON: bool = cfg!(all(target_os = "windows", not(test)));

/// Where it starts out, and the least at which back, forward and the rest fit beside the buttons.
pub const START: f32 = 280.0;
pub const LEAST: f32 = 272.0;

/// The width to show for the one that is saved.
pub fn shown(saved: f32, right: bool, window: Option<f32>) -> f32 {
    let ardias = shown_sidebar_width(saved, window);
    if ON && right { beside_buttons(saved, window) } else { ardias }
}

fn beside_buttons(saved: f32, window: Option<f32>) -> f32 {
    let wanted = if saved == DEFAULT_SIDEBAR_WIDTH { START } else { saved };
    shown_sidebar_width(wanted, window).max(LEAST)
}

/// How far it can be dragged in a window that has room for `most`.
pub fn limits(right: bool, most: f32) -> (f32, f32) {
    let least = if ON && right { LEAST } else { SIDEBAR_MIN_WIDTH };
    (least, most.max(least))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_out_wide_on_the_right_and_never_gets_too_narrow_for_the_buttons() {
        assert_eq!(beside_buttons(DEFAULT_SIDEBAR_WIDTH, Some(1440.0)), START);
        for saved in [160.0, 200.0, 300.0, 400.0] {
            for window in [None, Some(500.0), Some(620.0), Some(1440.0)] {
                let width = beside_buttons(saved, window);
                assert!((LEAST..=400.0).contains(&width), "{saved} in {window:?}: {width}");
            }
        }
        assert_eq!(beside_buttons(300.0, Some(1440.0)), 300.0);
        assert_eq!(shown(200.0, true, None), 200.0, "elsewhere it is Ardia's");
        assert_eq!(limits(true, 100.0), (SIDEBAR_MIN_WIDTH, SIDEBAR_MIN_WIDTH));
    }
}
