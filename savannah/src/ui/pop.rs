//! The new tab bar's way in, as Savannah's has it: from a little large and a
//! little low, on a spring, as it clears. The site panel and the downloads pop
//! out of their buttons too, but those are the Mac's own popovers, so their
//! patch only turns the Mac's animation on. Reduce Motion stills all of it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use ardia_state::tabs::Tab;
use ardia_state::{TabId, WindowId};
use ardia_theme::motion::Spring;
use gpui::{Animation, AnimationExt as _, AnyElement, IntoElement, Styled};

use crate::scale::px;
use crate::sidebar::motion_clock;
use crate::window::chrome::Chrome;

const SPRING: Spring = Spring::new(0.42, 0.96);
const LASTS: Duration = Duration::from_millis(450);
const LARGER: f32 = 0.10;
const LOWER: f32 = 24.0;
/// How long after it was made a tab may first be drawn and still be a new one.
const NEW_FOR_MS: i64 = 1000;

pub trait Bar: Styled + IntoElement + 'static {}
impl<B: Styled + IntoElement + 'static> Bar for B {}

thread_local! {
    /// The new tab page each window opened last, and when it was first drawn.
    static PAGES: RefCell<HashMap<WindowId, (TabId, Instant)>> = RefCell::default();
}

/// The bar floating over a page, each time it opens.
pub fn floating(bar: impl Bar, top: f32) -> AnyElement {
    if !super::on(|savannah| savannah.pop_in) || motion_clock::still() {
        return bar.into_any_element();
    }
    bar.with_animation("savannah-pop", Animation::new(LASTS), move |bar, t| {
        entering(bar, top, t * LASTS.as_secs_f32())
    })
    .into_any_element()
}

/// The new tab page's own bar, once, as a new page opens. Not on the way back
/// to a page already there, by its tab or by a swipe to its profile, nor when
/// the bar is drawn anew because it took or lost the caret.
pub fn on_page(c: &Chrome, bar: impl Bar, top: f32) -> AnyElement {
    let Some(since) = c.active.and_then(|tab| opened(&c.window.id, tab)) else {
        return bar.into_any_element();
    };
    bar.with_animation("savannah-pop", Animation::new(LASTS), move |bar, t| {
        let gone = if t < 1.0 {
            motion_clock::since(since)
        } else {
            LASTS
        };
        entering(bar, top, gone.as_secs_f32())
    })
    .into_any_element()
}

/// When the bar of a page still coming in was first drawn.
fn opened(window: &WindowId, tab: &Tab) -> Option<Instant> {
    if !super::on(|savannah| savannah.pop_in) || motion_clock::still() {
        return None;
    }
    PAGES.with_borrow_mut(|pages| match pages.get(window) {
        Some((last, since)) if *last == tab.id => {
            Some(*since).filter(|since| motion_clock::since(*since) < LASTS)
        }
        _ if motion_clock::now_ms() - tab.created_at > NEW_FOR_MS => None,
        _ => {
            let now = motion_clock::now();
            pages.insert(window.clone(), (tab.id.clone(), now));
            Some(now)
        }
    })
}

fn entering<B: Bar>(bar: B, top: f32, seconds: f32) -> B {
    let left = left_at(seconds);
    if left == 0.0 {
        return bar;
    }
    bar.top(px(top + LOWER * left))
        .scale(1.0 + LARGER * left)
        .opacity(1.0 - left.clamp(0.0, 1.0))
}

/// How much of the way in is left `seconds` after it began.
fn left_at(seconds: f32) -> f32 {
    if seconds >= LASTS.as_secs_f32() {
        return 0.0;
    }
    1.0 - SPRING.value(f64::from(seconds), 0.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_all_the_way_in_and_does_not_jump_at_the_end() {
        assert_eq!(left_at(0.0), 1.0);
        assert!(left_at(0.1) < 0.6);
        assert!(left_at(0.449).abs() * LOWER < 0.5);
        assert_eq!(left_at(0.45), 0.0);
    }
}
