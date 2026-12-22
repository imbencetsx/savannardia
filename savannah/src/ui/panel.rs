//! The address bar's small site panel, in place of Ardia's Site Controls.
//!
//! `spec` turns what Ardia would show into the little ours does, keeping the
//! messages each press sends. macOS draws that in Ardia's native popover
//! (`panel.swift`); where there is none, `panel` draws it here.

mod draw;
#[cfg(test)]
mod tests;

use std::cell::RefCell;

use ardia_state::commands::Command;
use ardia_state::omnibox::url::host_of;
use ardia_state::tabs::Tab;
use ardia_state::{TabId, WindowId};
use gpui::App;

pub use draw::panel;

use crate::msg::Msg;
use crate::native_popover::PopoverEvent;
use crate::settings::SettingsDestination;
use crate::settings::rows::Pane;
use crate::site::model::SitePanel;
use crate::site::spec::{ActionSpec, ExtensionSpec, PanelSpec, RowSpec};
use crate::window::chrome::Chrome;

/// `panel.swift` knows our panel by this id, and a dimmed tile by its ending.
const BOOKMARK: &str = "savannah-bookmark";
const SPOOF: &str = "savannah-spoof";
const SPOOF_UNAVAILABLE: &str = "savannah-spoof-unavailable";
const SHARE_UNAVAILABLE: &str = "savannah-share-unavailable";
const UNAVAILABLE: &str = "-unavailable";
const ALL: &str = "savannah-all";
const TINT: &str = "savannah-tint";

/// One opening of the panel: a window counts them up.
type Opening = (WindowId, u64);

#[derive(Default)]
struct Shown {
    /// The panel on screen, and the page it is about.
    now: Option<(Opening, TabId, String)>,
    /// The opening ⋯ was pressed in, which shows all of Ardia's until it closes.
    all: Option<Opening>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::default();
}

fn opening(c: &Chrome) -> Opening {
    (c.window.id.clone(), c.window.chrome.popover_generation)
}

/// Whether our panel is the one to draw. Ardia's own tests expect Ardia's.
fn ours(c: &Chrome) -> bool {
    #[cfg(test)]
    if !tests::ON.get() {
        return false;
    }
    super::get().compact_panel && SHOWN.with_borrow(|shown| shown.all.as_ref() != Some(&opening(c)))
}

/// What the native popover shows. An entry that is no extension tells
/// `panel.swift` the profile's colour, for its glass.
pub fn spec(c: &Chrome, tab: &Tab, data: &SitePanel, full: PanelSpec) -> PanelSpec {
    if !ours(c) {
        return full;
    }
    let mut spec = cut_down(c, tab, data, full);
    let hue = c.look.theme.hue();
    let part = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u8;
    spec.extensions.push(ExtensionSpec {
        id: TINT.to_owned(),
        name: format!("{:02X}{:02X}{:02X}", part(hue.r), part(hue.g), part(hue.b)),
        icon: None,
        symbol: "",
        msgs: Vec::new(),
        menu: None,
    });
    spec
}

/// Ardia's panel, cut down to ours.
fn cut_down(c: &Chrome, tab: &Tab, data: &SitePanel, full: PanelSpec) -> PanelSpec {
    let host = host_of(&tab.url);
    let now = (opening(c), tab.id.clone(), host.clone());
    SHOWN.with_borrow_mut(|shown| shown.now = Some(now));
    let web = full.rows.is_some();
    PanelSpec {
        actions: actions(c, tab, web.then_some(host), full.actions),
        extensions: extensions(full.extensions, &full.manage),
        rows: full.rows.map(|rows| settings(data, rows)),
        ..PanelSpec {
            actions: Vec::new(),
            extensions: Vec::new(),
            rows: None,
            ..full
        }
    }
}

fn actions(c: &Chrome, tab: &Tab, host: Option<String>, full: Vec<ActionSpec>) -> Vec<ActionSpec> {
    let bookmarked = crate::bookmarks_bar::tab_is_bookmarked(c.state, tab);
    let rule = host
        .as_ref()
        .and_then(|host| super::get().spoof_rule(host).cloned());
    let share = full.into_iter().find(|action| action.id == "site-share");
    vec![
        ActionSpec {
            id: BOOKMARK,
            symbol: if bookmarked {
                "bookmark.fill"
            } else {
                "bookmark"
            },
            title: if bookmarked {
                "Edit Bookmark"
            } else {
                "Bookmark This Page"
            },
            on: bookmarked,
            msgs: closing(Command::BookmarkPage),
        },
        ActionSpec {
            id: if host.is_some() {
                SPOOF
            } else {
                SPOOF_UNAVAILABLE
            },
            symbol: if rule.is_some() {
                "theatermasks.fill"
            } else {
                "theatermasks"
            },
            title: "Spoof Mode for This Site",
            on: rule.is_some(),
            // On by a parent site's rule: that rule is changed in Settings.
            msgs: match (rule, host) {
                (Some((site, _)), Some(host)) if site != host => {
                    let spoof = SettingsDestination::pane(Pane::Advanced);
                    vec![Msg::CloseOverlays, Msg::SettingsTo(spoof)]
                }
                _ => Vec::new(),
            },
        },
        ActionSpec {
            id: "savannah-capture",
            symbol: "camera",
            title: "Capture…",
            on: false,
            msgs: closing(Command::Capture),
        },
        share.unwrap_or(ActionSpec {
            id: SHARE_UNAVAILABLE,
            symbol: "square.and.arrow.up",
            title: "Share…",
            on: false,
            msgs: Vec::new(),
        }),
    ]
}

fn closing(command: Command) -> Vec<Msg> {
    vec![Msg::CloseOverlays, Msg::command(command.id())]
}

/// Ardia's own, but + opens the extensions page, as its Manage link does.
fn extensions(mut full: Vec<ExtensionSpec>, manage: &[Msg]) -> Vec<ExtensionSpec> {
    for add in full
        .iter_mut()
        .filter(|item| item.id == "site-extension-add")
    {
        add.name = "Manage Extensions…".to_owned();
        add.msgs = manage.to_vec();
    }
    full
}

fn settings(data: &SitePanel, full: Vec<RowSpec>) -> Vec<RowSpec> {
    let state = |on: bool| if on { "Enabled" } else { "Disabled" }.to_owned();
    full.into_iter()
        .filter_map(|row| match row.id.as_str() {
            "site-blocker" => Some(RowSpec {
                symbol: if row.on {
                    "shield.lefthalf.filled"
                } else {
                    "shield.slash"
                },
                title: "Tracking Protection".to_owned(),
                // Still being asked, or off for every site: Ardia says which.
                value: match data.blocker {
                    Some(blocker) if blocker.enabled => state(row.on),
                    _ => row.value,
                },
                ..row
            }),
            "site-adaptive-dark" => Some(RowSpec {
                symbol: if row.on { "moon.fill" } else { "moon" },
                title: "Darken This Site".to_owned(),
                value: state(row.on),
                ..row
            }),
            _ => None,
        })
        .collect()
}

/// The presses that are ours alone, from the native popover.
pub fn pressed(event: &PopoverEvent, cx: &mut App) {
    match event {
        PopoverEvent::Press(id) if id == SPOOF => flip_spoof(cx),
        PopoverEvent::Press(id) if id == ALL => show_all(cx),
        _ => {}
    }
}

fn flip_spoof(cx: &mut App) {
    super::keep_live(cx);
    let Some(host) = SHOWN.with_borrow(|shown| shown.now.as_ref().map(|now| now.2.clone())) else {
        return;
    };
    let on = match super::get().spoof_rule(&host) {
        Some((site, _)) if *site != host => return,
        rule => rule.is_none(),
    };
    if !ardia_theme::savannah::set_spoof(&host, on) {
        log::warn!("[savannah] Spoof Mode couldn't be saved");
    }
}

fn show_all(cx: &mut App) {
    SHOWN.with_borrow_mut(|shown| shown.all = shown.now.as_ref().map(|now| now.0.clone()));
    cx.refresh_windows();
}
