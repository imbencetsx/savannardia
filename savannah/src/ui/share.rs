//! What a Spoof Mode site is told it is being shown when you share with it:
//! a full screen or a tab, whichever of the two it really is. Ardia's own
//! share window asks, with a row of ours, and the answer goes to the page's
//! script (`ext/page/sharing.js`) just ahead of the stream.

use ardia_theme::savannah::set_share_as_tab;
use ardia_theme::tokens::{TypeSize, space};
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use crate::look::Palette;
use crate::media::share::DisplayRequest;
use crate::primitives::controls::Segmented;
use crate::scale::px;

const FULL_SCREEN: usize = 0;
const TAB: usize = 1;
const WIDTH: f32 = 200.0;

fn spoofed(origin: &str) -> bool {
    let settings = super::get();
    settings.spoof_shares
        && settings
            .spoof_rule(&ardia_state::omnibox::url::host_of(origin))
            .is_some()
}

/// The row in the share window, for a site Spoof Mode is on for.
pub fn row(request: &DisplayRequest, p: &Palette) -> Option<AnyElement> {
    if !spoofed(&request.origin) {
        return None;
    }
    let now = if super::get().share_as_tab {
        TAB
    } else {
        FULL_SCREEN
    };
    let choice = Segmented::new("savannah-share-as", now, p)
        .label("Report to website as")
        .option("Full Screen", None)
        .option("Tab", None)
        .fill(true)
        .on_select(|index, window, _| {
            set_share_as_tab(index == TAB);
            window.refresh();
        });
    let row = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(ardia_theme::layout::panel::INSET))
        .mt(px(space::L))
        .child(
            div()
                .text_size(px(TypeSize::Small.points()))
                .text_color(p.text)
                .child("Report to website as"),
        )
        .child(div().w(px(WIDTH)).child(choice));
    Some(row.into_any_element())
}

/// What to run in the page that asked, before it gets the stream. `itself` is
/// whether the tab picked is the one asking.
pub fn told(origin: &str, itself: bool) -> Option<String> {
    let surface = if super::get().share_as_tab {
        "browser"
    } else {
        "monitor"
    };
    spoofed(origin).then(|| {
        format!(
            "Object.assign(window.__savannahSpoof?.capture ?? {{}}, {{ report: '{surface}', itself: {itself} }})"
        )
    })
}
