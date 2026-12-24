//! The small site panel drawn by the window itself, where macOS has no native
//! popover to put it in.

use std::sync::Arc;

use ardia_state::tabs::Tab;
use ardia_state::windows::Popover;
use gpui::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, img, prelude::FluentBuilder,
};

use super::{ALL, SPOOF, UNAVAILABLE, cut_down, flip_spoof, ours};
use crate::icon_picker::symbols::{SymbolWeight, symbol};
use crate::msg::{MenuTarget, Msg};
use crate::primitives::controls::{
    ActionTile, ActionTileSize, IconButton, POPOVER_BORDER, tooltip,
};
use crate::primitives::icons::Icon;
use crate::primitives::list::ListRow;
use crate::savannah::marks::drawn;
use crate::scale::px;
use crate::site::model::{SecurityLevel, SitePanel};
use crate::site::parts::{Click, SITE_PANEL_WIDTH, emit_click};
use crate::site::spec::{ActionSpec, ExtensionSpec, PanelSpec, RowSpec, Run, panel_spec};
use crate::site::{SiteUi, fit_left};
use crate::window::chrome::Chrome;

pub(super) const WIDTH: f32 = 214.0;
const PADDING: f32 = 9.0;
const SECTION_GAP: f32 = 10.0;
const HEADING_GAP: f32 = 4.0;
const TILE_GAP: f32 = 6.0;
pub(super) const TILE_HEIGHT: f32 = 30.0;
const PANEL_CORNER: f32 = 16.0;
const COLUMNS: usize = 4;
const LINE_HEIGHT: f32 = 34.0;
const DISC: f32 = 23.0;
const FOOT: f32 = 24.0;

/// The panel where there is no native popover, or `None` for Ardia's own.
pub fn panel(
    c: &Chrome,
    ui: &SiteUi,
    tab: &Tab,
    data: &SitePanel,
    max_height: f32,
) -> Option<AnyElement> {
    if !ours() {
        return None;
    }
    let p = c.p;
    let spec = cut_down(c, tab, data, panel_spec(c, ui, tab, data));
    let web = spec.rows.is_some();
    let actions = spec.actions.iter().map(|action| action_tile(c, action));
    let extensions = spec.extensions.iter().map(|item| extension_tile(c, item));
    let rows = spec.rows.as_ref().filter(|rows| !rows.is_empty());
    let content = div()
        .flex()
        .flex_col()
        .gap(px(SECTION_GAP))
        .p(px(if c.look.glass {
            PADDING
        } else {
            PADDING - POPOVER_BORDER
        }))
        .child(grid(actions.collect()))
        .child(section(c, "Extensions", grid(extensions.collect())))
        .when_some(rows, |this, rows| {
            let lines = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(rows.iter().map(|row| line(c, row)));
            this.child(section(c, "Settings", lines.into_any_element()))
        })
        .child(foot(c, &spec, web));
    let panel = p
        .popover_panel("site-controls", PANEL_CORNER)
        .debug_selector(|| "site-controls".into())
        .w(px(WIDTH))
        .max_h(px(max_height))
        .flex()
        .flex_col()
        .text_color(p.text)
        .child(
            div()
                .id("savannah-panel-scroll")
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(content),
        );
    // Ardia places a panel of its own width; ours moves over within it.
    Some(div().pl(px(inset(c))).child(panel).into_any_element())
}

/// How far into Ardia's wider place our panel stands, so that it hangs from
/// the button as Ardia's does.
fn inset(c: &Chrome) -> f32 {
    if c.layout.sidebar_shows_address() && !c.layout.trailing {
        return 0.0;
    }
    match crate::site::render::toolbar_button_anchor(c, &Popover::SiteControls) {
        Some(button) => {
            let left = |width: f32| {
                fit_left(
                    button.x + button.w / 2.0 - width + 14.0,
                    c.layout.width,
                    width,
                )
            };
            left(WIDTH) - left(SITE_PANEL_WIDTH)
        }
        None => SITE_PANEL_WIDTH - WIDTH,
    }
}

fn text(size: f32, color: Hsla) -> gpui::Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.25).ceil()))
        .text_color(color)
        .truncate()
}

fn section(c: &Chrome, title: &'static str, body: AnyElement) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(HEADING_GAP))
        .child(
            text(11.5, c.p.text)
                .pl(px(2.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(crate::i18n::t(title)),
        )
        .child(body)
}

fn grid(tiles: Vec<AnyElement>) -> AnyElement {
    let mut tiles = tiles.into_iter().peekable();
    let mut rows = Vec::new();
    while tiles.peek().is_some() {
        let row: Vec<AnyElement> = tiles.by_ref().take(COLUMNS).collect();
        let empty = COLUMNS - row.len();
        rows.push(
            div()
                .flex()
                .gap(px(TILE_GAP))
                .children(row)
                .children((0..empty).map(|_| div().flex_1())),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(TILE_GAP))
        .children(rows)
        .into_any_element()
}

fn mark(c: &Chrome, name: &str, size: f32, frame: f32, color: Hsla) -> AnyElement {
    let size = drawn(size);
    let frame = frame.max(size);
    if let Some(ours) = crate::savannah::marks::mark(name, size, color) {
        return div()
            .flex_none()
            .size(px(frame))
            .flex()
            .items_center()
            .justify_center()
            .child(ours)
            .into_any_element();
    }
    symbol(
        c.host.as_ref(),
        name,
        size,
        frame,
        SymbolWeight::Medium,
        color,
    )
}

/// Ardia's tile, a little lower than its own sizes go.
fn tile(tile: ActionTile, id: &str, height: f32) -> gpui::Div {
    let id = id.to_owned();
    div()
        .debug_selector(move || id)
        .relative()
        .flex()
        .flex_col()
        .h(px(height))
        .child(tile.size(ActionTileSize::Compact))
}

fn action_tile(c: &Chrome, action: &ActionSpec) -> AnyElement {
    let p = c.p;
    let press: Option<Click> = match action.id {
        SPOOF if action.msgs.is_empty() => {
            Some(crate::site::parts::click(|_, _, cx| flip_spoof(cx)))
        }
        id if id.ends_with(UNAVAILABLE) => None,
        _ => Some(emit_click(c, action.msgs.clone())),
    };
    let dimmed = press.is_none();
    let face = ActionTile::new(action.id, action.title, p)
        .content(mark(c, action.symbol, 13., 20., p.text))
        .when_some(press, |face, press| {
            face.on_click(move |event, window, cx| press(event, window, cx))
        });
    tile(face, action.id, TILE_HEIGHT)
        .flex_1()
        .min_w_0()
        .when(dimmed, |this| this.opacity(0.4))
        .into_any_element()
}

fn extension_tile(c: &Chrome, item: &ExtensionSpec) -> AnyElement {
    let icon = match &item.icon {
        Some(icon) => img(Arc::clone(icon)).size(px(drawn(15.))).into_any_element(),
        None => mark(c, item.symbol, 13., 20., c.p.text),
    };
    let emit = c.emit.clone();
    let msgs = item.msgs.clone();
    let face = ActionTile::new(SharedString::from(item.id.clone()), item.name.clone(), c.p)
        .content(icon)
        .on_click(move |event, window, cx| {
            let anchor = crate::popovers::extensions::point_anchor(event.position());
            for msg in msgs.iter().cloned() {
                emit.send(msg.at_extension_anchor(anchor), window, cx);
            }
        })
        .when_some(item.menu.clone(), |face, target| {
            let open = menu(c, target);
            face.on_context_menu(move |event, window, cx| open(event, window, cx))
        });
    tile(face, &item.id, TILE_HEIGHT)
        .flex_1()
        .min_w_0()
        .into_any_element()
}

fn menu(c: &Chrome, target: MenuTarget) -> Click {
    let emit = c.emit.clone();
    crate::site::parts::click(move |event, window, cx| {
        emit.send(
            Msg::Menu(Some((target.clone(), event.position()))),
            window,
            cx,
        );
    })
}

fn line(c: &Chrome, row: &RowSpec) -> AnyElement {
    let p = c.p;
    let press = row.run.as_ref().map(|run| match run {
        Run::Msgs(msgs) => emit_click(c, msgs.clone()),
        Run::Menu(target) => menu(c, target.clone()),
    });
    let ground = if p.dark { gpui::black() } else { gpui::white() };
    let id = row.id.clone();
    ListRow::new(SharedString::from(row.id.clone()), p)
        .interactive(press.is_some())
        .when_some(press, |this, press| {
            this.label(format!("{}: {}", row.title, row.value))
                .expanded(false)
                .cursor_pointer()
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    press(event, window, cx);
                })
        })
        .debug_selector(move || id)
        .height(LINE_HEIGHT)
        .padding(4., 3.)
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .size(px(DISC))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(p.text.opacity(if row.on { 0.85 } else { 0.1 }))
                .child(mark(
                    c,
                    row.symbol,
                    11.,
                    15.,
                    if row.on { ground } else { p.text },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    text(11.5, p.text)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(row.title.clone()),
                )
                .child(text(10.5, p.text_secondary).child(row.value.clone())),
        )
        .into_any_element()
}

fn foot(c: &Chrome, spec: &PanelSpec, web: bool) -> gpui::Div {
    let p = c.p;
    let (glyph, title, color) = match spec.level {
        SecurityLevel::Secure => ("lock.fill", "Secure", p.text),
        SecurityLevel::Local | SecurityLevel::None => ("lock", "Connection", p.text_secondary),
        _ => ("lock.open", "Not Secure", p.destructive),
    };
    let more = menu(c, spec.more.clone());
    let connection = menu(c, spec.connection.clone());
    let fills = (p.prompt_fill_hover, p.prompt_fill_pressed);
    let pill = IconButton::toolbar_surface_on(
        div(),
        "site-connection",
        format!("{title}: Connection Details"),
        FOOT,
        FOOT / 2.,
        false,
        fills,
    )
    .debug_selector(|| "site-connection".into())
    .w_auto()
    .px(px(8.))
    .gap(px(6.))
    .bg(p.prompt_fill)
    .cursor_pointer()
    .tooltip(tooltip("Connection Details".into(), p))
    .on_click(move |event, window, cx| connection(event, window, cx))
    .child(mark(c, glyph, 11., 13., color))
    .child(
        text(11., color)
            .font_weight(gpui::FontWeight::MEDIUM)
            .child(crate::i18n::t(title)),
    );
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().when(web, |this| this.child(pill)))
        .child(
            div().debug_selector(|| ALL.into()).child(
                IconButton::new(ALL, Icon::Ellipsis, p)
                    .symbol(Arc::clone(c.host), "ellipsis")
                    .square(FOOT, FOOT / 2.)
                    .glyph(11.)
                    .weight(SymbolWeight::Semibold)
                    .washed(p)
                    .tooltip("All Site Controls", p)
                    .on_click(move |event, window, cx| more(event, window, cx)),
            ),
        )
}
