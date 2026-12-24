//! No terminal host on Windows yet. Leave the whole page available to the browser.
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};
use gpui::{AnyElement, App, Window};

pub fn reserve(_: &mut ChromeLayout, _: bool, _: &Window, _: &mut App) -> Option<Rect> {
    None
}

pub fn left(_: Option<Rect>, _: &Window, _: &App) -> bool {
    false
}

pub fn card(_: &Chrome, _: Rect, _: &mut Window, _: &mut App) -> Option<AnyElement> {
    None
}
