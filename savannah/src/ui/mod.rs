//! Savannah's native views. Each patch in `savannah/patches` calls into one
//! file here and does as little else as it can.

pub mod address;
pub mod bar;
pub mod glow;
pub mod lights;
pub mod marks;
pub mod nav;
pub mod panel;
pub mod pop;
pub mod popup;
pub mod share;
#[cfg_attr(target_os = "windows", path = "terminal_windows.rs")]
pub mod terminal;
pub mod windows;

use futures::StreamExt as _;
use gpui::{App, Global};

pub use ardia_theme::savannah::{get, on};

/// What Linux groups windows by, and finds their desktop entry with (`savannah/linux`).
pub fn window_name(ardias: &str) -> String {
    ardias.replacen("ardia", "savannardia", 1)
}

struct Live;
impl Global for Live {}

/// Redraws every window when a setting changes. Safe to call on every render.
/// Not in tests: those are many apps in one process, each with its own thread.
pub fn keep_live(cx: &mut App) {
    if cfg!(test) || cx.has_global::<Live>() {
        return;
    }
    cx.set_global(Live);
    windows::load_font(cx);
    let (changed, mut changes) = futures::channel::mpsc::unbounded();
    ardia_theme::savannah::on_change(move || {
        let _ = changed.unbounded_send(());
    });
    cx.spawn(async move |cx| {
        while changes.next().await.is_some() {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}
