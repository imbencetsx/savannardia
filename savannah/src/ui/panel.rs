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
use gpui::App;

pub use draw::panel;

use crate::msg::{MenuTarget, Msg};
use crate::native_popover::PopoverEvent;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::settings::SettingsDestination;
use crate::settings::rows::Pane;
use crate::site::model::SitePanel;
use crate::site::spec::{ActionSpec, ExtensionSpec, PanelSpec, RowSpec, Run, panel_spec};
use crate::site::{SiteUi, menus};
use crate::window::chrome::Chrome;

/// `panel.swift` knows our panel by this id, and a dimmed tile by its ending.
const BOOKMARK: &str = "savannah-bookmark";
const SPOOF: &str = "savannah-spoof";
const SPOOF_UNAVAILABLE: &str = "savannah-spoof-unavailable";
const SHARE: &str = "site-share";
const COPY: &str = "site-copy";
const SHARE_UNAVAILABLE: &str = "savannah-share-unavailable";
const UNAVAILABLE: &str = "-unavailable";
const ALL: &str = "savannah-all";

thread_local! {
    static HOST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Whether our panel is the one to draw. Ardia's own tests expect Ardia's.
fn ours() -> bool {
    #[cfg(test)]
    if !tests::ON.get() {
        return false;
    }
    super::get().compact_panel
}

/// Whether the panel's button stands in the address beside the lock of a site
/// that isn't secure, which Ardia puts in its place.
pub fn beside_lock() -> bool {
    ours()
}

/// What the native popover shows.
pub fn spec(c: &Chrome, tab: &Tab, data: &SitePanel, full: PanelSpec) -> PanelSpec {
    if ours() {
        cut_down(c, tab, data, full)
    } else {
        full
    }
}

/// Ardia's panel, cut down to ours.
fn cut_down(c: &Chrome, tab: &Tab, data: &SitePanel, full: PanelSpec) -> PanelSpec {
    let host = host_of(&tab.url);
    HOST.replace(Some(host.clone()));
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
    // Linux has no share window of its own to open: the link is copied there.
    let last = if Command::Share.refusal().is_none() { SHARE } else { COPY };
    let share = full.into_iter().find(|action| action.id == last);
    // Picking a part of the page is only on a Mac so far; elsewhere the whole page is saved.
    let capture = if Command::Capture.refusal().is_none() {
        (Command::Capture, "Capture…")
    } else {
        (Command::CaptureFullPage, "Capture Full Page")
    };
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
            title: capture.1,
            on: false,
            msgs: closing(capture.0),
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

fn compact_row(id: &str) -> bool {
    matches!(id, "site-blocker" | "site-adaptive-dark" | "site-engine")
}

fn settings(data: &SitePanel, full: Vec<RowSpec>) -> Vec<RowSpec> {
    let state = |on: bool| if on { "Enabled" } else { "Disabled" }.to_owned();
    full.into_iter()
        .filter(|row| compact_row(&row.id))
        .map(|row| match row.id.as_str() {
            "site-blocker" => RowSpec {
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
            },
            "site-adaptive-dark" => RowSpec {
                symbol: if row.on { "moon.fill" } else { "moon" },
                title: "Darken This Site".to_owned(),
                value: state(row.on),
                ..row
            },
            _ => row,
        })
        .collect()
}

/// The presses that are ours alone, from the native popover.
pub fn pressed(event: &PopoverEvent, cx: &mut App) {
    if matches!(event, PopoverEvent::Press(id) if id == SPOOF) {
        flip_spoof(cx);
    }
}

fn flip_spoof(cx: &mut App) {
    super::keep_live(cx);
    let Some(host) = HOST.with_borrow(Clone::clone) else {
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

fn item(item: MenuItem, msgs: Vec<Msg>) -> MenuEntry {
    msgs.into_iter().fold(item, MenuItem::msg).entry()
}

/// More already includes Zoom, the other permissions and Cast when PiP takes its tile.
pub fn menu(c: &Chrome, tab: &Tab, more: Vec<MenuEntry>) -> Vec<MenuEntry> {
    if !ours() {
        return more;
    }
    // Use live permissions, like More, even if the open panel froze its list.
    let data = c.host.site_panel(&tab.id);
    let full = panel_spec(c, &SiteUi::default(), tab, &data);
    let actions = full
        .actions
        .into_iter()
        .filter(|a| a.id != SHARE)
        .map(|a| {
            item(
                MenuItem::new(a.id, a.title).symbol(a.symbol).checked(a.on),
                a.msgs,
            )
        })
        .collect();
    let mut rows = Vec::new();
    let mut details = Vec::new();
    if let Some(settings) = full.rows {
        for row in settings.into_iter().filter(|r| !compact_row(&r.id)) {
            let button = || {
                MenuItem::new(row.id.clone(), row.title.clone())
                    .symbol(row.symbol)
                    .checked(row.on)
            };
            let entry = match row.run {
                Some(Run::Menu(MenuTarget::Site(menus::SiteMenu::More(_)))) => continue,
                Some(Run::Menu(MenuTarget::Site(target))) => {
                    let choices = menus::site_menu(c, &target).unwrap_or_default();
                    MenuEntry::submenu(row.id, row.title, None, choices).symbol(row.symbol)
                }
                Some(Run::Msgs(msgs)) => item(button(), msgs),
                Some(Run::Menu(target)) => button()
                    .msg(crate::native_popover::menu_msg(target))
                    .entry(),
                None => button().enabled(false).entry(),
            };
            rows.push(entry);
        }
        details.push(
            MenuEntry::submenu(
                "site-connection",
                "Connection Details",
                None,
                menus::connection_menu(c, tab),
            )
            .symbol("lock"),
        );
    }
    details.push(item(
        MenuItem::new("site-extensions-manage", "Manage Extensions…")
            .symbol("puzzlepiece.extension"),
        full.manage,
    ));
    sections(vec![actions, rows, details, more])
}
