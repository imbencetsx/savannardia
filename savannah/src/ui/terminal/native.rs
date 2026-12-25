//! The terminal as macOS draws it: a view of its own (`ui/terminal.swift`), which
//! shows what the terminal program draws and hands it what the user does there.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;

use gpui::{App, NativeView, Window};

use crate::scale::px;
use crate::window::chrome::Chrome;

use super::HEADER;

pub type View = NativeView;
pub type Make = unsafe extern "C" fn() -> *mut c_void;
pub type Act = unsafe extern "C" fn(i32, i32, i32);

/// The app's half (`savannah/src/terminal.rs`).
pub struct Terminal {
    pub prepare: Box<dyn Fn() + Send + Sync>,
    /// The number macOS has for a window.
    pub window: fn(&Window) -> isize,
    pub view: Make,
    pub act: Act,
}

impl Terminal {
    pub fn listen(&self, _: &mut App) {
        (self.prepare)();
    }

    pub fn number(&self, window: &Window) -> isize {
        (self.window)(window)
    }

    pub fn act(&self, what: i32, first: i32, second: i32) {
        unsafe { (self.act)(what, first, second) };
    }

    pub fn view(&self, window: &mut Window, cx: &mut App) -> Option<View> {
        let raw = NonNull::new(unsafe { (self.view)() })?;
        unsafe { NativeView::new(raw, window, cx) }.ok()
    }

    /// Makes it look like the card it is in.
    pub fn dress(&self, view: &View, c: &Chrome, window: &mut Window, cx: &mut App) {
        view.set_background(c.p.card, cx);
        view.set_round_visible_clip(true);
        let radius = px(c.layout.frame.radius);
        window.set_native_view_corner_radius(view, radius);
        window.set_native_view_hole_radius(view, radius);
        self.act(6, (f32::from(px(HEADER)) * 100.0).round() as i32, 0);
    }

    /// macOS tells it that it is out of sight.
    pub fn hide(&self) {}
}
