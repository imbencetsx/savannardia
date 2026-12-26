//! The window's buttons on Windows: as large as Windows' own, in its own corner, and out of sight until
//! the pointer is at the window's top edge. Then the page's card goes down to make room for them. The page
//! in it is covered from above and not made smaller, so nothing on it moves. With the tabs along the top
//! they are always there, at the end of that row, and so they are in a sidebar on the right (`right.rs`). The
//! menu stays at the head of the sidebar.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use ardia_state::WindowId;
use ardia_state::model::EffectiveLayout;
use ardia_theme::layout::{CARD_INSET, lights};
use ardia_theme::tokens::{icon_button::TOOLBAR, radius};
use gpui::{
    AnyElement, DispatchPhase, InteractiveElement, IntoElement, MouseExitEvent, MouseMoveEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, canvas, div, prelude::*,
};

use crate::content::web_slot::page_hole;
use crate::msg::Msg;
use crate::primitives::a11y::Accessible;
use crate::scale::{logical_point, px};
use crate::sidebar::header::{INDICATOR_X, TOOLS_PITCH};
use crate::sidebar::motion_clock;
use crate::sidebar::tab_strip::PeekState;
use crate::window::caption_buttons::{
    CloseWith, Control, Metrics, Placement, Spot, close_hover_fill, close_pressed_fill, press_caption,
};
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};
use crate::window::place_at::PlaceAt;

/// Ardia's own tests are of its own look.
pub const ON: bool = cfg!(all(target_os = "windows", not(test)));

/// A button of Windows' own, and its mark.
pub const BUTTON: f32 = 46.0;
const HEIGHT: f32 = 34.0;
const MARK: f32 = 10.0;
/// The sidebar's menu, and the buttons of a small window.
const MENU_MARK: f32 = 14.0;
/// How far under the buttons the pointer may go before they leave.
const SLACK: f32 = 6.0;
/// The least of the top edge that brings them, where the page has no frame.
const EDGE: f32 = 4.0;
/// How round the page is, in a frame as wide as it starts out.
const PAGE: f32 = 10.0;

/// On whole points, so that they are sharp on a screen that isn't a dense one.
const MINIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><path d="M0 5.5h10"/></svg>"##;
const MAXIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><rect x=".5" y=".5" width="9" height="9" rx="1.2"/></svg>"##;
const RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000"><rect x=".5" y="2.5" width="7" height="7" rx="1.2"/><path d="M2.5 .5h5a2 2 0 0 1 2 2v5"/></svg>"##;
const CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="#000" stroke-linecap="round"><path d="M.5 .5l9 9M9.5 .5l-9 9"/></svg>"##;

crate::window::forget::window_state! {
    static BARS: HashMap<WindowId, PeekState>;
}

thread_local! {
    /// How far down the card is in the window that is being drawn.
    static DROP: Cell<f32> = const { Cell::new(0.0) };
}

fn with_bar<R>(window: &WindowId, body: impl FnOnce(&mut PeekState) -> R) -> R {
    BARS.with_borrow_mut(|bars| body(bars.entry(window.clone()).or_default()))
}

/// Which buttons Ardia draws, and where: the menu in the sidebar, and `shown` only beside tabs along the top.
pub fn placed(spot: Spot, shown: Vec<Control>) -> Placement {
    Placement {
        spot: if matches!(spot, Spot::Bare | Spot::BareToolbar) { Vec::new() } else { vec![Control::Menu] },
        corner: if spot == Spot::Strip { shown } else { Vec::new() },
        ..Placement::default()
    }
}

/// The menu's, as large as the buttons beside it.
pub fn metrics() -> Metrics {
    Metrics {
        button: TOOLBAR.box_size,
        height: TOOLBAR.box_size,
        pitch: TOOLS_PITCH,
        lead: 0.0,
        glyph: MENU_MARK,
        radius: radius::toolbar(),
    }
}

/// The room the buttons take at the end of the tabs.
pub fn corner_metrics() -> Metrics {
    Metrics { button: BUTTON, height: HEIGHT, pitch: BUTTON, lead: 0.0, glyph: MARK, radius: 0.0 }
}

/// The middle of the sidebar's own button, next to the menu and not to three more buttons.
pub fn toggle_x(ardias: f32) -> f32 {
    if ON { lights::ARC_CENTER[0] + TOOLS_PITCH } else { ardias }
}

/// How much further along than Ardia has it the profile's name starts.
pub fn overhang() -> f32 {
    if ON { lights::X + TOOLBAR.box_size / 2.0 - INDICATOR_X } else { 0.0 }
}

/// Ardia rounds the page by the window's corner less the frame. Windows' corners would leave it square.
pub fn page_corner(windows: f32) -> f32 {
    if ON { windows.max(CARD_INSET + PAGE) } else { windows }
}

/// Whether the buttons are out of sight until they are wanted.
fn hides(layout: &ChromeLayout) -> bool {
    layout.layout != EffectiveLayout::TopStrip
        && layout.strip.is_none()
        && !layout.window_frame.full_screen
        && !layout.page_full_screen
        && !(layout.trailing && layout.sidebar.is_some())
}

/// Before anything is placed on the card: takes it as far down as the buttons are out.
pub fn lower(layout: &mut ChromeLayout, id: &WindowId, window: &Window) {
    let share = if ON && hides(layout) {
        share(id, motion_clock::now(), window)
    } else {
        // Or they would be out again once the pointer has long gone.
        BARS.with_borrow_mut(|bars| bars.remove(id));
        0.0
    };
    let drop = drop_at(layout.card.y, share);
    DROP.set(drop);
    layout.card = moved(layout.card, drop);
}

fn share(id: &WindowId, now: Instant, window: &Window) -> f32 {
    let (share, running) = with_bar(id, |bar| {
        bar.tick(now);
        bar.drawn = if motion_clock::still() { bar.target() } else { bar.value(now) };
        (bar.drawn, bar.running(now))
    });
    if running {
        window.request_animation_frame();
    }
    share
}

fn drop_at(rest: f32, share: f32) -> f32 {
    ((HEIGHT - rest).max(0.0) * share.clamp(0.0, 1.0)).round()
}

/// Its top edge down, or up, and its foot where it was.
fn moved(card: Rect, down: f32) -> Rect {
    Rect { y: card.y + down, h: (card.h - down).max(0.0), ..card }
}

/// The layout with the card up, which is what the page keeps the size of.
pub fn rested(layout: &ChromeLayout) -> ChromeLayout {
    ChromeLayout { card: moved(layout.card, -dropped()), ..*layout }
}

/// How far that is, in the window that is being drawn.
pub fn dropped() -> f32 {
    DROP.get()
}

/// The page, cut off where the card begins, also where it is a window of its own.
pub fn below(page: impl IntoElement, layout: &ChromeLayout) -> AnyElement {
    let drop = dropped();
    if drop <= 0.0 {
        return page.into_any_element();
    }
    let seen = layout.page();
    let round = if layout.toolbar > 0.0 { 0.0 } else { layout.frame.radius };
    let covered = Rect { y: seen.y - drop, h: drop, ..seen };
    div()
        .place_at(Rect::new(0.0, 0.0, layout.width, layout.height))
        .child(div().overflow_hidden().rounded_t(px(round)).window_slice(seen, layout.width, layout.height, page))
        .child(div().place_at(covered).child(page_hole(0.0)))
        .into_any_element()
}

/// The part of the window's top the buttons belong to, which is all of it beside the sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Top {
    left: f32,
    right: f32,
    edge: f32,
}

impl Top {
    fn of(layout: &ChromeLayout) -> Top {
        let card = layout.unreserved_card;
        let (left, right) = (card.x, layout.width);
        let (left, right) = match layout.peek {
            // That one has them.
            Some(_) if layout.trailing => (left, left),
            Some(peek) => (left.max(peek.right()), right),
            None => (left, right),
        };
        Top { left, right: right.max(left), edge: card.y.max(EDGE) }
    }

    fn holds(&self, [x, y]: [f32; 2], height: f32) -> bool {
        (self.left..self.right).contains(&x) && (0.0..height).contains(&y)
    }

    /// Whether the pointer there brings the buttons, and whether it keeps them.
    fn meets(&self, at: [f32; 2]) -> [bool; 2] {
        [self.holds(at, self.edge), self.holds(at, HEIGHT + SLACK)]
    }
}

/// What the pointer does to the buttons. True when something is to be drawn.
fn pointer(bar: &mut PeekState, top: Top, at: [f32; 2], dragging: bool, now: Instant) -> bool {
    let [brings, keeps] = top.meets(at);
    if brings && !dragging && !bar.out {
        bar.show(now);
        return true;
    }
    bar.pointer_moved(keeps, false, now)
}

/// The buttons in the window's corner, and what watches for the pointer.
pub fn bar(c: &Chrome, shown: Vec<Control>) -> Vec<AnyElement> {
    let layout = c.layout;
    if shown.is_empty() {
        return Vec::new();
    }
    let width = BUTTON * shown.len() as f32;
    if layout.strip.is_some() {
        let corner = Rect::new(layout.width - width, 0.0, width, HEIGHT);
        return vec![div().place_at(corner).children(buttons(c, shown, 0.0, HEIGHT, 0.0)).into_any_element()];
    }
    let mut out = Vec::new();
    if let Some((place, share, round)) = super::right::buttons(layout) {
        let row = div().place_at(place).opacity(share).children(buttons(c, shown.clone(), 0.0, place.h, round));
        out.push(row.into_any_element());
    }
    if !hides(layout) {
        return out;
    }
    let top = Top::of(layout);
    let share = with_bar(&c.window.id, |bar| bar.drawn);
    out.push(watch(c.window.id.clone(), top));
    // Or the page would have the pointer there, or a hidden sidebar's edge in the corner.
    out.push(
        div()
            .id("caption-edge")
            .place_at(Rect::new(top.left, 0.0, top.right - top.left, top.edge))
            .occlude()
            .window_control_area(WindowControlArea::Drag)
            .when(top.edge > layout.unreserved_card.y, |edge| edge.child(page_hole(0.0)))
            .into_any_element(),
    );
    if share > 0.0 && top.right > top.left {
        let row = Rect::new(top.left, 0.0, top.right - top.left, layout.unreserved_card.y + dropped());
        out.push(
            div()
                .id("caption-bar")
                .debug_selector(|| "caption-bar".into())
                .place_at(row)
                .overflow_hidden()
                .occlude()
                .window_control_area(WindowControlArea::Drag)
                .opacity(share)
                .children(buttons(c, shown, row.w - width, HEIGHT, 0.0))
                .into_any_element(),
        );
    }
    out
}

fn watch(id: WindowId, top: Top) -> AnyElement {
    let left = id.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let (x, y) = logical_point(event.position);
                let dragging = event.pressed_button.is_some() || cx.has_active_drag();
                if with_bar(&id, |bar| pointer(bar, top, [x, y], dragging, motion_clock::now())) {
                    window.refresh();
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && with_bar(&left, |bar| bar.out) {
                    with_bar(&left, |bar| bar.leave(motion_clock::now()));
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// In a row from `left`, the last one as round in the corner as what it is in.
fn buttons(c: &Chrome, shown: Vec<Control>, left: f32, height: f32, round: f32) -> Vec<AnyElement> {
    let emit = c.emit.clone();
    let close: CloseWith = Rc::new(move |window, cx| {
        emit.send(Msg::command(ardia_state::commands::Command::CloseWindow.id()), window, cx)
    });
    shown
        .into_iter()
        .enumerate()
        .map(|(index, control)| {
            let place = Rect::new(left + index as f32 * BUTTON, 0.0, BUTTON, height);
            button(c, control, place, round, Rc::clone(&close))
        })
        .collect()
}

/// Windows itself presses it, and so shows its layouts to snap to beside the middle one.
fn button(c: &Chrome, control: Control, place: Rect, round: f32, close: CloseWith) -> AnyElement {
    let selector = control.selector();
    let closes = control == Control::Close;
    let (hover, pressed) =
        if closes { (close_hover_fill(), close_pressed_fill()) } else { (c.p.toolbar_hover, c.p.toolbar_pressed) };
    let mark = match control {
        Control::Minimize => MINIMIZE,
        Control::Maximize => MAXIMIZE,
        Control::Restore => RESTORE,
        _ => CLOSE,
    };
    div()
        .id(selector)
        .debug_selector(move || selector.into())
        .group(selector)
        .a11y_button(control.label())
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
            press_caption(control, &close, window, cx)
        })
        .place_at(place)
        .when(closes, |button| button.rounded_tr(px(round)))
        .occlude()
        .when_some(control.area(), |button, area| button.window_control_area(area))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
        .child(
            gpui::svg()
                .data(mark.as_bytes())
                .flex_none()
                .size(px(MARK))
                .text_color(c.p.text)
                .when(closes, |mark| {
                    mark.group_hover(selector, |style| style.text_color(gpui::white()))
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::layout::{LayoutInput, chrome_layout, floating_for_tests};
    use crate::window::motion::PEEK_IN;
    use std::time::Duration;

    fn docked(trailing: bool, inset: f32) -> ChromeLayout {
        chrome_layout(LayoutInput {
            dock: 1.0,
            trailing,
            inset,
            ..LayoutInput::for_tests(EffectiveLayout::ArcSidebar)
        })
    }

    #[test]
    fn the_menu_stays_in_the_sidebar_and_the_buttons_are_only_beside_tabs_along_the_top() {
        let all = || vec![Control::Minimize, Control::Maximize, Control::Close];
        for spot in [Spot::ArcSidebar, Spot::DiaSidebar, Spot::Strip, Spot::Bare, Spot::BareToolbar] {
            let placed = placed(spot, all());
            let bare = matches!(spot, Spot::Bare | Spot::BareToolbar);
            assert_eq!(placed.spot == [Control::Menu], !bare, "{spot:?}");
            assert_eq!(placed.corner == all(), spot == Spot::Strip, "{spot:?}");
            assert!(!placed.caption_row && !placed.header_menu && placed.row_end.is_empty());
        }
    }

    #[test]
    fn the_page_keeps_its_place_and_size_however_far_the_card_is_down() {
        for inset in [0.0, 4.0, 9.0, 12.0] {
            let rest = docked(false, inset);
            for step in 0..=20 {
                let mut layout = rest;
                let drop = drop_at(layout.card.y, step as f32 / 20.0);
                DROP.set(drop);
                layout.card = moved(layout.card, drop);
                assert_eq!(rested(&layout).page(), rest.page());
                assert_eq!(layout.card.bottom(), rest.card.bottom());
                assert!((rest.card.y..=HEIGHT).contains(&layout.card.y));
            }
            assert_eq!(rest.card.y + drop_at(rest.card.y, 1.0), HEIGHT);
        }
        DROP.set(0.0);
    }

    #[test]
    fn the_top_edge_beside_the_sidebar_brings_them_and_the_sidebar_never_does() {
        for (layout, sidebar) in [
            (docked(false, 9.0), docked(false, 9.0).sidebar),
            (docked(false, 0.0), docked(false, 0.0).sidebar),
            (floating_for_tests(false, 1.0), floating_for_tests(false, 1.0).peek),
        ] {
            let (top, sidebar) = (Top::of(&layout), sidebar.expect("a sidebar"));
            for x in 0..layout.width as i32 {
                let x = x as f32;
                let beside = !sidebar.contains(x, sidebar.y + 1.0);
                let [brings, keeps] = top.meets([x, 1.0]);
                assert!(beside || !brings && !keeps, "{x} is on the sidebar");
                assert!(!brings || keeps, "{x} brings them and lets them go");
            }
            assert!(top.meets([(top.left + top.right) / 2.0, 0.0])[0]);
            assert_eq!(top.meets([top.right - 1.0, HEIGHT]), [false, true]);
            assert_eq!(top.meets([top.right - 1.0, HEIGHT + SLACK]), [false, false]);
        }
        assert_eq!(Top::of(&docked(false, 9.0)).right, 1200.0, "as far as the window's own corner");
        assert!(!hides(&docked(true, 9.0)), "a sidebar on the right has them");
        let open = Top::of(&floating_for_tests(true, 1.0));
        assert!((0..1360).all(|x| open.meets([x as f32, 1.0]) == [false; 2]), "one that floats there has them too");
        assert_eq!(Top::of(&floating_for_tests(true, 0.0)).right, 1360.0);
    }

    #[test]
    fn they_stay_while_the_pointer_is_near_and_leave_after_it() {
        let top = Top::of(&docked(false, 9.0));
        let (edge, on_them, page) = ([900.0, 2.0], [1150.0, 20.0], [900.0, 300.0]);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut bar = PeekState::default();
        assert!(!pointer(&mut bar, top, on_them, false, at(0)) && !bar.out, "not from under the edge");
        assert!(!pointer(&mut bar, top, edge, true, at(0)) && !bar.out, "not while something is dragged");
        assert!(pointer(&mut bar, top, edge, false, at(0)) && bar.out);
        assert!(!pointer(&mut bar, top, on_them, false, at(50)), "nothing new to draw");
        assert!(pointer(&mut bar, top, page, false, at(100)));
        assert!(pointer(&mut bar, top, on_them, false, at(150)), "back in time");
        bar.tick(at(5000));
        assert!(bar.out);
        assert!(pointer(&mut bar, top, page, false, at(5000)));
        bar.tick(at(5300));
        assert!(!bar.out && bar.running(at(5300)));
        let gone = at(5300) + PEEK_IN;
        assert!(!bar.running(gone) && bar.value(gone) == 0.0);
    }
}
