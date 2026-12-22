//! The address opened from the sidebar: longer than the sidebar is wide, so a
//! URL fits, and without the "i", as the site panel has its own button.

use ardia_state::windows::WindowKind;

use crate::omnibox::frame::{Frame, WINDOW_MARGIN};
use crate::window::chrome::Chrome;

/// How wide it opens, whatever the text.
const WIDTH: f32 = 500.0;

fn on() -> bool {
    super::on(|savannah| savannah.long_address)
}

/// Whether the opened address has the "i" for the site panel.
pub fn info_button() -> bool {
    !on()
}

/// The opened address's place, from Ardia's own. A Little Ardia keeps Ardia's:
/// its field is already most of its window.
pub fn longer(c: &Chrome, frame: Frame) -> Frame {
    if !on() || c.window.kind == WindowKind::LittleArdia {
        return frame;
    }
    widened(frame, c.layout.trailing, c.layout.width)
}

/// Grows towards the page, stays inside the window, and is never narrower than
/// it was. The edge at the sidebar's outer side does not move.
fn widened(frame: Frame, sidebar_right: bool, window_width: f32) -> Frame {
    if window_width <= 0.0 {
        return frame;
    }
    let end = frame.left + frame.width;
    let room = if sidebar_right {
        end - WINDOW_MARGIN
    } else {
        window_width - WINDOW_MARGIN - frame.left
    };
    let width = WIDTH.min(room).max(frame.width);
    let left = if sidebar_right {
        end - width
    } else {
        frame.left
    };
    Frame {
        left,
        width,
        ..frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omnibox::frame::{UrlAnchor, dropdown_frame};

    /// A 262 wide sidebar's field, 8 in from the window's edge.
    fn opened(sidebar_right: bool, window: f32) -> Frame {
        let anchor = UrlAnchor {
            left: if sidebar_right { window - 254.0 } else { 8.0 },
            top: 40.0,
            width: 246.0,
        };
        let frame = dropdown_frame(anchor, sidebar_right, window);
        widened(frame, sidebar_right, window)
    }

    #[test]
    fn beside_a_sidebar_on_the_right_it_grows_to_the_left() {
        let frame = opened(true, 1400.0);
        assert_eq!((frame.left, frame.top, frame.width), (892.0, 40.0, 500.0));
    }

    #[test]
    fn beside_a_sidebar_on_the_left_it_grows_to_the_right() {
        let frame = opened(false, 1400.0);
        assert_eq!((frame.left, frame.top, frame.width), (8.0, 40.0, 500.0));
    }

    #[test]
    fn a_narrow_window_keeps_it_inside() {
        let right = opened(true, 450.0);
        assert_eq!((right.left, right.width), (WINDOW_MARGIN, 430.0));
        let left = opened(false, 450.0);
        assert_eq!((left.left, left.width), (8.0, 430.0));
    }

    #[test]
    fn one_already_wide_stays_as_it_was() {
        for sidebar_right in [false, true] {
            let frame = Frame {
                left: 300.0,
                top: 6.0,
                width: 800.0,
            };
            assert_eq!(widened(frame, sidebar_right, 1400.0), frame);
        }
    }
}
