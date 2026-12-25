//! Savannah's terminal: a card beside the page, like a tab in a split, on the side
//! the sidebar isn't on. ⌃⌘T opens and closes it, and what runs in it goes on
//! while it is closed.
//!
//! What it shows is drawn by a program of its own (`savannah/terminal`), started
//! the first time it is opened. This draws the card and the buttons over it.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

use ardia_theme::tokens::icon_button;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    AnyElement, App, Div, DragMoveEvent, Focusable as _, InteractiveElement, IntoElement, MouseButton, NativeView,
    ParentElement, Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::*,
};

use super::bar::glass_button;
use crate::host::{NativeMenuItem, UiHost};
use crate::look::Palette;
use crate::popovers::side_panel::body_corners;
use crate::primitives::controls::{CloseButton, EmptyDrag, IconButton};
use crate::primitives::icons::Icon;
use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};

/// As in `savannah/terminal/Agents.swift`, in its order, and by its names, which
/// `terminalAgents` in the settings has too.
const AGENTS: [(&str, &str); 4] = [
    ("claude", "Claude Code"),
    ("codex", "Codex"),
    ("opencode", "OpenCode"),
    ("agy", "Antigravity"),
];
const HEADER: f32 = 44.0;
const BUTTON: f32 = 28.0;
const START_WIDTH: f32 = 190.0;
/// The least of the page that is left beside it.
const PAGE: f32 = 360.0;
/// How much of its card its edge can be grabbed by.
const INSIDE: f32 = 4.0;

pub type View = unsafe extern "C" fn() -> *mut c_void;
pub type Act = unsafe extern "C" fn(i32, i32, i32);
const END: i32 = 0;
const PICK: i32 = 1;
const AGAIN: i32 = 2;
const LOOK: i32 = 3;
const UNLOAD: i32 = 4;
const QUIT: i32 = 5;

/// The app's half (`savannah/src/terminal.rs`).
pub struct Terminal {
    pub prepare: Box<dyn Fn() + Send + Sync>,
    /// The number macOS has for a window.
    pub window: fn(&Window) -> isize,
    pub view: View,
    pub act: Act,
}

static TERMINAL: OnceLock<Terminal> = OnceLock::new();
static WAKE: OnceLock<UnboundedSender<()>> = OnceLock::new();
/// The number of the window it is open in, or 0.
static OPEN_IN: AtomicIsize = AtomicIsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
/// A bit for each agent that is there (-1 until it has looked), for each that runs,
/// and for each with a session to go back to. Then the one shown.
static INSTALLED: AtomicI32 = AtomicI32::new(-1);
static RUNNING: AtomicI32 = AtomicI32::new(0);
static KEPT: AtomicI32 = AtomicI32::new(0);
static PICKED: AtomicI32 = AtomicI32::new(-1);
/// Whether the terminal was right-clicked, for the next frame to open the menu.
static ASKED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Shown {
    view: Option<(isize, NativeView)>,
    /// Whether it still has to be given the keyboard.
    opening: bool,
    /// The profile whose agent it was last opened with, none when it has just been opened.
    profile: String,
    /// The width while its edge is dragged, and how far off the edge it was grabbed.
    dragged: Option<f32>,
    grabbed: f32,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::default();
}

#[derive(Clone)]
struct Dragged;

pub fn connect(terminal: Terminal) {
    let _ = TERMINAL.set(terminal);
}

fn on() -> bool {
    super::on(|savannah| savannah.terminal)
}

/// ⌃⌘T, in the window with this number.
pub extern "C" fn pressed(window: isize) {
    if on() {
        toggle(window);
    }
}

fn toggle(window: isize) {
    let open = window != 0 && OPEN_IN.load(Ordering::Relaxed) != window;
    OPEN_IN.store(if open { window } else { 0 }, Ordering::Relaxed);
    SHOWN.with_borrow_mut(|shown| {
        shown.opening = open;
        shown.profile.clear();
    });
    wake();
}

/// The terminal's own news: which agents are there, which run, and which is shown.
/// None known is that it has ended, and its card goes with it. ⌃⌘T starts it again.
pub extern "C" fn changed(installed: i32, running: i32, kept: i32, picked: i32) {
    if installed < 0 {
        OPEN_IN.store(0, Ordering::Relaxed);
    }
    INSTALLED.store(installed, Ordering::Relaxed);
    RUNNING.store(running, Ordering::Relaxed);
    KEPT.store(kept, Ordering::Relaxed);
    PICKED.store(picked, Ordering::Relaxed);
    wake();
}

pub extern "C" fn asked() {
    ASKED.store(true, Ordering::Relaxed);
    wake();
}

fn wake() {
    if let Some(wake) = WAKE.get() {
        let _ = wake.unbounded_send(());
    }
}

fn act(what: i32, first: i32, second: i32) {
    if let Some(terminal) = TERMINAL.get() {
        unsafe { (terminal.act)(what, first, second) };
    }
}

/// Once, when the first window draws: the key, and drawing again when something changed.
fn listen(terminal: &Terminal, cx: &mut App) {
    if WAKE.get().is_some() {
        return;
    }
    let (wake, mut woken) = unbounded();
    let _ = WAKE.set(wake);
    (terminal.prepare)();
    cx.spawn(async move |cx| {
        while woken.next().await.is_some() {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
}

/// Takes the terminal's room off the page's in the window it is open in, and
/// gives that room. The page's own layout is told of it as of any dock.
pub fn reserve(layout: &mut ChromeLayout, page_full: bool, window: &Window, cx: &mut App) -> Option<Rect> {
    let terminal = TERMINAL.get()?;
    listen(terminal, cx);
    if !on() {
        if STARTED.swap(false, Ordering::Relaxed) {
            OPEN_IN.store(0, Ordering::Relaxed);
            act(END, 0, 0);
        }
        SHOWN.with_borrow_mut(|shown| shown.view = None);
        return None;
    }
    if page_full || !here(terminal, window) {
        return None;
    }
    room(layout, width())
}

fn here(terminal: &Terminal, window: &Window) -> bool {
    match OPEN_IN.load(Ordering::Relaxed) {
        0 => false,
        open => (terminal.window)(window) == open,
    }
}

fn width() -> f32 {
    SHOWN
        .with_borrow(|shown| shown.dragged)
        .unwrap_or(super::get().terminal_width)
}

fn room(layout: &mut ChromeLayout, width: f32) -> Option<Rect> {
    let width = width.min(layout.card.w - PAGE);
    if width <= 0.0 {
        return None;
    }
    let right = !layout.trailing;
    let sizes = if right { [0.0, width, 0.0, 0.0] } else { [width, 0.0, 0.0, 0.0] };
    let ([on_left, on_right, ..], _) = layout.reserve_docks_and_side_panels(sizes, 0.0);
    if right { on_right } else { on_left }
}

/// Whether the terminal has just gone from this window with the keyboard, which the page then gets back.
pub fn left(room: Option<Rect>, window: &Window, cx: &App) -> bool {
    let Some(terminal) = TERMINAL.get().filter(|_| room.is_none()) else {
        return false;
    };
    SHOWN.with_borrow(|shown| shown.view.is_some()) && {
        let number = (terminal.window)(window);
        SHOWN.with_borrow_mut(|shown| {
            let gone = shown.view.take_if(|(shown_in, _)| *shown_in == number);
            gone.is_some_and(|(_, view)| view.focus_handle(cx).contains_focused(window, cx))
        })
    }
}

/// The view with the terminal in it, in this window from now on.
fn view(terminal: &Terminal, window: &mut Window, cx: &mut App) -> Option<NativeView> {
    let number = (terminal.window)(window);
    let kept = SHOWN.with_borrow(|shown| shown.view.clone());
    let view = match kept {
        Some((shown_in, view)) if shown_in == number => view,
        old => {
            SHOWN.with_borrow_mut(|shown| shown.view = None);
            drop(old);
            let raw = NonNull::new(unsafe { (terminal.view)() })?;
            STARTED.store(true, Ordering::Relaxed);
            let view = unsafe { NativeView::new(raw, window, cx) }.ok()?;
            SHOWN.with_borrow_mut(|shown| shown.view = Some((number, view.clone())));
            view
        }
    };
    Some(view)
}

/// The agents a profile has: those it was given in Settings, or by starting
/// them here, that are installed. The one it used last is the first in the settings.
struct Mine {
    profile: String,
    /// In the order of `AGENTS`, as are all of these.
    agents: Vec<usize>,
    first: Option<usize>,
}

impl Mine {
    fn of(profile: &str, chosen: &[String], installed: i32) -> Self {
        let there = |index: &usize| installed > 0 && installed & 1 << index != 0;
        let mut agents: Vec<usize> = chosen
            .iter()
            .filter_map(|name| AGENTS.iter().position(|(agent, _)| agent == name))
            .filter(there)
            .collect();
        let first = agents.first().copied();
        agents.sort_unstable();
        agents.dedup();
        Mine { profile: profile.to_owned(), agents, first }
    }

    /// The one to show without being asked: its last on opening and on coming from
    /// another profile, and that too for one it was just denied in Settings. One
    /// that has ended isn't started again under the user's eyes.
    fn wanted(&self, picked: i32, served: &str) -> Option<usize> {
        let shown = usize::try_from(picked).ok();
        let denied = shown.is_some_and(|shown| !self.agents.contains(&shown));
        self.first.filter(|first| (denied || served != self.profile) && shown != Some(*first))
    }
}

fn mine(c: &Chrome) -> Mine {
    let profile = c.window.profile_id.suggestion_source();
    let settings = super::get();
    let chosen = settings.terminal_agents.get(profile.as_str());
    Mine::of(profile.as_str(), chosen.map_or(&[], Vec::as_slice), INSTALLED.load(Ordering::Relaxed))
}

/// The card, in the room `reserve` gave.
pub fn card(c: &Chrome, room: Rect, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let view = view(TERMINAL.get()?, window, cx)?;
    let p = c.p;
    act(LOOK, i32::from(c.look.dark), rgb(p.card));
    view.set_background(p.card, cx);
    view.set_round_visible_clip(true);
    let radius = c.layout.frame.radius;
    window.set_native_view_corner_radius(&view, body_corners(radius));
    let mine = mine(c);
    let picked = PICKED.load(Ordering::Relaxed);
    if INSTALLED.load(Ordering::Relaxed) >= 0 {
        let served = SHOWN.with_borrow_mut(|shown| std::mem::replace(&mut shown.profile, mine.profile.clone()));
        if let Some(agent) = mine.wanted(picked, &served) {
            act(PICK, agent as i32, 0);
        }
    }
    // Another profile's agent isn't this one's to see.
    let picked = usize::try_from(picked).ok().filter(|picked| mine.agents.contains(picked));
    if picked.is_some() && SHOWN.with_borrow_mut(|shown| std::mem::take(&mut shown.opening)) {
        window.focus(&view.focus_handle(cx), cx);
    }
    if ASKED.swap(false, Ordering::Relaxed)
        && let Some(agent) = picked
    {
        let host = c.host.clone();
        window.defer(cx, move |_, cx| menu(&*host, agent, cx));
    }
    let body = div().flex_1().min_h_0().relative();
    let body = if picked.is_some() { body.child(view) } else { body.child(start(c, &mine)) };
    Some(
        div()
            .id("savannah-terminal")
            // Ardia drags the window by what is beside the page, which this is over.
            .occlude()
            .absolute()
            .left(px(room.x))
            .top(px(room.y))
            .w(px(room.w))
            .h(px(room.h))
            .rounded(px(radius))
            // Share the window backdrop with the terminal while an agent is open.
            .when(picked.is_none(), |card| card.bg(p.card))
            .flex()
            .flex_col()
            .child(header(c, &mine, picked))
            .child(body)
            .child(edge(c, room))
            .into_any_element(),
    )
}

fn rgb(colour: gpui::Hsla) -> i32 {
    let colour = gpui::Rgba::from(colour);
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as i32;
    part(colour.r) << 16 | part(colour.g) << 8 | part(colour.b)
}

fn header(c: &Chrome, mine: &Mine, picked: Option<usize>) -> AnyElement {
    let p = c.p;
    let running = RUNNING.load(Ordering::Relaxed);
    div()
        .h(px(HEADER))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(mine.agents.iter().filter(|_| picked.is_some()).map(|&index| {
                    let (id, name) = AGENTS[index];
                    let profile = mine.profile.clone();
                    let quiet = running & 1 << index == 0;
                    let name = name.split(' ').next().unwrap_or(name);
                    let label = button(name, p, None).when(quiet, |label| label.text_color(p.text_secondary));
                    let label = label.id(name).on_click(move |_, _, _| pick(&profile, index));
                    glass_button(id, with_menu(c, label, index), c.look, Some(index) == picked)
                })),
        )
        .when(picked.is_some(), |row| {
            row.child(
                IconButton::new("terminal-again", Icon::Reload, p)
                    .size(icon_button::S)
                    .tooltip("New Session", p)
                    .on_click(|_, _, _| act(AGAIN, 0, 0)),
            )
        })
        .child(
            CloseButton::new("terminal-close", p)
                .tooltip("Hide (⌃⌘T)")
                .on_click(|_, _, _| toggle(0)),
        )
        .into_any_element()
}

/// What a right click offers: to end the agent and keep its session, or both.
fn menu(host: &dyn UiHost, agent: usize, cx: &mut App) {
    let has = |of: &AtomicI32| of.load(Ordering::Relaxed) & 1 << agent != 0;
    let mut items = Vec::new();
    if has(&RUNNING) {
        items.push(NativeMenuItem::new("unload", "Unload", "moon.zzz"));
    }
    if has(&RUNNING) || has(&KEPT) {
        items.push(NativeMenuItem::new("quit", "Quit Session", "xmark"));
    }
    if items.is_empty() {
        return;
    }
    let Some(chosen) = host.show_menu(items) else {
        return;
    };
    cx.spawn(async move |_| match chosen.await {
        Ok(Some(id)) => act(if id == "unload" { UNLOAD } else { QUIT }, agent as i32, 0),
        _ => {}
    })
    .detach();
}

fn with_menu(c: &Chrome, button: Stateful<Div>, agent: usize) -> Stateful<Div> {
    let host = c.host.clone();
    button.on_mouse_down(MouseButton::Right, move |_, _, cx| {
        cx.stop_propagation();
        menu(&*host, agent, cx);
    })
}

/// Starts or shows an agent, which its profile has from then on.
fn pick(profile: &str, agent: usize) {
    ardia_theme::savannah::use_agent(profile, AGENTS[agent].0);
    act(PICK, agent as i32, 0);
    SHOWN.with_borrow_mut(|shown| shown.opening = true);
    wake();
}

fn button(name: &'static str, p: &Palette, width: Option<f32>) -> gpui::Div {
    TextRole::SupportingEmphasis
        .apply(div())
        .h(px(BUTTON))
        .px(px(11.0))
        .when_some(width, |button, width| button.w(px(width)).h(px(BUTTON + 6.0)))
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .text_color(p.text)
        .child(name)
}

/// Where no agent runs: which to start. A profile with none yet is offered all
/// that are installed.
fn start(c: &Chrome, mine: &Mine) -> AnyElement {
    let installed = INSTALLED.load(Ordering::Relaxed);
    let new = mine.agents.is_empty();
    let offered = if new {
        let all: Vec<_> = AGENTS.iter().map(|(name, _)| (*name).to_owned()).collect();
        Mine::of("", &all, installed).agents
    } else {
        mine.agents.clone()
    };
    let note = if installed < 0 {
        Some("Looking for your agents…")
    } else if offered.is_empty() {
        Some("No agent is installed yet")
    } else if offered.iter().any(|agent| KEPT.load(Ordering::Relaxed) & 1 << agent != 0) {
        Some("Unloaded agents go on where you left them")
    } else {
        new.then_some("Choose more in Settings, Automations")
    };
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .children(offered.into_iter().map(|index| {
            let (id, name) = AGENTS[index];
            let profile = mine.profile.clone();
            let label = button(name, c.p, Some(START_WIDTH)).id(name).on_click(move |_, _, _| pick(&profile, index));
            glass_button(id, with_menu(c, label, index), c.look, false)
        }))
        .children(note.map(|note| TextRole::Supporting.apply(div()).text_color(c.p.text_secondary).child(note)))
        .into_any_element()
}

/// The side towards the page, to drag its width by: the whole gap between the two
/// and a little of the card.
fn edge(c: &Chrome, room: Rect) -> AnyElement {
    let gap = c.layout.frame.split_gap.max(INSIDE);
    let right = !c.layout.trailing;
    // How far into this the card's own edge is, and the side of the card that stays.
    let (at, outer) = if right { (gap, room.right()) } else { (INSIDE, room.x) };
    div()
        .id("savannah-terminal-edge")
        .occlude()
        .absolute()
        .top_0()
        .bottom_0()
        .when(right, |edge| edge.left(px(-gap)))
        .when(!right, |edge| edge.right(px(-gap)))
        .w(px(gap + INSIDE))
        .cursor(gpui::CursorStyle::ResizeLeftRight)
        .on_drag(Dragged, move |_, from, _, cx| {
            let from = crate::scale::points(from.x) - at;
            SHOWN.with_borrow_mut(|shown| shown.grabbed = from);
            cx.new(|_| EmptyDrag)
        })
        .on_drag_move(move |event: &DragMoveEvent<Dragged>, window, _| {
            let x = crate::scale::points(event.event.position.x);
            SHOWN.with_borrow_mut(|shown| {
                let edge = x - shown.grabbed;
                let width = if right { outer - edge } else { edge - outer };
                shown.dragged = Some(ardia_theme::savannah::terminal_width(width));
            });
            window.refresh();
        })
        .on_drop(|_: &Dragged, _, _| keep_width())
        .on_mouse_up_out(MouseButton::Left, |_, _, _| keep_width())
        .into_any_element()
}

fn keep_width() {
    if let Some(width) = SHOWN.with_borrow(|shown| shown.dragged) {
        ardia_theme::savannah::set_terminal_width(width);
        SHOWN.with_borrow_mut(|shown| shown.dragged = None);
    }
}

#[cfg(test)]
mod tests {
    use super::Mine;

    fn mine(chosen: &[&str], installed: i32) -> Mine {
        let chosen: Vec<_> = chosen.iter().map(|name| (*name).to_owned()).collect();
        Mine::of("work", &chosen, installed)
    }

    #[test]
    fn a_profile_has_only_what_it_chose_and_is_installed() {
        let some = mine(&["opencode", "codex", "codex", "vi"], 0b0111);
        assert_eq!((some.agents, some.first), (vec![1, 2], Some(2)));
        assert!(mine(&["agy"], 0b0111).agents.is_empty());
        assert!(mine(&[], 0b1111).agents.is_empty());
        assert!(mine(&["claude"], -1).agents.is_empty());
    }

    #[test]
    fn its_last_agent_starts_on_opening_and_for_another_profile_but_not_after_it_ended() {
        let mine = mine(&["codex", "claude"], 0b1111);
        assert_eq!(mine.wanted(-1, ""), Some(1));
        assert_eq!(mine.wanted(2, "home"), Some(1));
        assert_eq!(mine.wanted(0, "home"), Some(1));
        assert_eq!(mine.wanted(1, "home"), None);
        assert_eq!(mine.wanted(0, "work"), None);
        assert_eq!(mine.wanted(-1, "work"), None);
        assert_eq!(mine.wanted(2, "work"), Some(1));
    }
}
