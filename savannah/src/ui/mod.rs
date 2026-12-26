//! Savannah's native views. Each patch in `savannah/patches` calls into one
//! file here and does as little else as it can.

#![deny(unsafe_code, unused_must_use, unreachable_patterns)]

pub mod address;
pub mod bar;
pub mod caption;
pub mod glow;
pub mod lights;
pub mod marks;
pub mod nav;
pub mod panel;
pub mod pop;
pub mod popup;
pub mod right;
pub mod round_page;
pub mod share;
pub mod tab_shadow;
pub mod terminal;

use ardia_state::extension_rules::ExtensionInstallSource;
use futures::StreamExt as _;
use gpui::{App, Global};

pub use ardia_theme::savannah::{get, on};

/// What Linux groups windows by, and finds their desktop entry with (`savannah/linux`).
pub fn window_name(ardias: &str) -> String {
    ardias.replacen("ardia", "savannardia", 1)
}

/// The extension in the plugin that puts Spoof Mode into pages, by its manifest's name.
const HELPER: &str = "Savannah Spoof Mode";

/// Whether an extension the engine lists is that one. One from the store can have
/// the same name, and isn't hidden by it.
pub fn is_helper(row: &serde_json::Value) -> bool {
    row["name"] == HELPER && ExtensionInstallSource::from_engine_row(row) != ExtensionInstallSource::WebStore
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::is_helper;

    #[test]
    fn only_the_helper_itself_is_hidden() {
        let hidden = |name: &str, location: &str| is_helper(&json!({ "name": name, "location": location }));
        assert!(hidden("Savannah Spoof Mode", "UNPACKED"));
        assert!(!hidden("Savannah Spoof Mode", "FROM_STORE"));
        assert!(!hidden("Another", "UNPACKED"));
        assert!(!is_helper(&json!({})));
    }
}
