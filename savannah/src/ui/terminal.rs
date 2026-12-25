//! Savannah's terminal: a card beside the page, like a tab in a split, on the side
//! the sidebar isn't on. ⌃⌘T opens and closes it, and what runs in it goes on
//! while it is closed.
//!
//! What runs in it runs in a program of its own (`savannah/terminal`), started the
//! first time it is opened. On a Mac that draws it too (`native.rs`), elsewhere
//! the browser does (`grid.rs`). This draws the card and the buttons over it.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

use ardia_theme::tokens::icon_button;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    AnyElement, App, Div, DragMoveEvent, Focusable as _, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, ScrollHandle, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::*,
};

use super::bar::{glass_button, glassy};
use crate::host::{NativeMenuItem, UiHost};
use crate::look::Palette;
use crate::primitives::a11y::Accessible;
use crate::primitives::controls::{CloseButton, EmptyDrag, IconButton};
use crate::primitives::icons::Icon;
use crate::primitives::theme_bridge::mac_traffic_lights_end;
use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::{ChromeLayout, Rect};

#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod boxes;
#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod grid;
#[cfg(all(test, target_os = "macos"))]
mod laws;
#[cfg(target_os = "macos")]
mod native;

#[cfg(not(target_os = "macos"))]
use grid as place;
#[cfg(target_os = "macos")]
use native as place;
pub use place::{Terminal, View};
#[cfg(target_os = "macos")]
pub use native::{Act, Make};

/// The key that opens it.
const KEY: &str = if cfg!(target_os = "macos") {
    "⌃⌘T"
} else if cfg!(target_os = "windows") {
    "Ctrl+Win+A"
} else {
    "Ctrl+Super+T"
};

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
const EDGE: f32 = 10.0;
const START_WIDTH: f32 = 190.0;
const MENU_WIDTH: f32 = 150.0;
const MENU_ROW: f32 = 30.0;
const MENU_PAD: f32 = 5.0;
/// The least of the page that is left beside it.
const PAGE: f32 = 360.0;
/// How much of its card its edge can be grabbed by.
const INSIDE: f32 = 4.0;

const END: i32 = 0;
const PICK: i32 = 1;
const AGAIN: i32 = 2;
const LOOK: i32 = 3;
const UNLOAD: i32 = 4;
const QUIT: i32 = 5;

static TERMINAL: OnceLock<Terminal> = OnceLock::new();
static WAKE: OnceLock<UnboundedSender<()>> = OnceLock::new();
/// The number of the window it is open in, or 0. A Mac's are its own, elsewhere they are GPUI's.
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

/// Whether agents have no way to the browser, as on Windows until Ardia's command is there.
static BLIND: AtomicBool = AtomicBool::new(false);
const BLIND_NOTE: &str = "Agents can’t see or use the browser on Windows yet";

#[derive(Default)]
struct Shown {
    view: Option<(isize, View)>,
    /// Whether it still has to be given the keyboard.
    opening: bool,
    /// The profile whose agent it was last opened with, none when it has just been opened.
    profile: String,
    /// The width while its edge is dragged, and how far off the edge it was grabbed.
    dragged: Option<f32>,
    grabbed: f32,
    /// The agent whose menu is open, and where, if the system has no menus to show it in.
    menu: Option<(usize, Point<Pixels>)>,
    /// How far the row of agents is scrolled, and for which of them in how much room it was.
    agents: ScrollHandle,
    in_sight: Option<(usize, f32)>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::default();
}

#[derive(Clone)]
struct Dragged;

pub fn connect(terminal: Terminal) {
    let _ = TERMINAL.set(terminal);
}

/// Ardia's own tests share the program with ours, and have none.
fn terminal() -> Option<&'static Terminal> {
    TERMINAL.get().filter(|_| !cfg!(test) || on())
}

fn on() -> bool {
    #[cfg(all(test, target_os = "macos"))]
    if laws::on() {
        return true;
    }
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
        shown.menu = None;
        shown.profile.clear();
        // Its edge goes with the card, and nothing hears of the drag's end.
        shown.dragged = None;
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
        terminal.act(what, first, second);
    }
}

/// Once, when the first window draws: the key, and drawing again when something changed.
fn listen(terminal: &Terminal, cx: &mut App) {
    if WAKE.get().is_some() {
        return;
    }
    let (wake, mut woken) = unbounded();
    let _ = WAKE.set(wake);
    terminal.listen(cx);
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
    let terminal = terminal()?;
    // It is one for the program, and each test has its own main thread.
    if !cfg!(test) {
        listen(terminal, cx);
    }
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
        0 => {
            SHOWN.with_borrow_mut(|shown| shown.dragged = None);
            false
        }
        open => terminal.number(window) == open,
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
    let room = if right { on_right } else { on_left }?;
    // The Mac's lights are in our row then, not in Ardia's toolbar.
    if let Some(lights) = layout.lights.as_mut().filter(|lights| holds(room, **lights)) {
        lights[1] = room.y + HEADER / 2.0;
    }
    Some(room)
}

fn holds(room: Rect, [x, y]: [f32; 2]) -> bool {
    (room.x..room.right()).contains(&x) && (room.y..room.bottom()).contains(&y)
}

/// Where the row of agents starts: after the Mac's lights when they are in it.
fn row_start(lights: Option<[f32; 2]>, room: Rect) -> f32 {
    let lights = lights.filter(|lights| holds(room, *lights));
    lights.map_or(EDGE, |[x, _]| (mac_traffic_lights_end(x, EDGE) - room.x).max(EDGE))
}

/// Whether the terminal has just gone from this window with the keyboard, which the page then gets back.
pub fn left(room: Option<Rect>, window: &Window, cx: &App) -> bool {
    let Some(terminal) = terminal().filter(|_| room.is_none()) else {
        return false;
    };
    SHOWN.with_borrow(|shown| shown.view.is_some()) && {
        let number = terminal.number(window);
        SHOWN.with_borrow_mut(|shown| {
            let gone = shown.view.take_if(|(shown_in, _)| *shown_in == number);
            gone.is_some_and(|(_, view)| {
                terminal.hide();
                view.focus_handle(cx).contains_focused(window, cx)
            })
        })
    }
}

/// The view with the terminal in it, in this window from now on.
fn view(terminal: &Terminal, window: &mut Window, cx: &mut App) -> Option<View> {
    let number = terminal.number(window);
    let kept = SHOWN.with_borrow(|shown| shown.view.clone());
    let view = match kept {
        Some((shown_in, view)) if shown_in == number => view,
        old => {
            SHOWN.with_borrow_mut(|shown| shown.view = None);
            drop(old);
            STARTED.store(true, Ordering::Relaxed);
            let view = terminal.view(window, cx)?;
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
    #[cfg(all(test, target_os = "macos"))]
    if laws::on() {
        let all = AGENTS.map(|(name, _)| name.to_owned());
        return Mine::of(profile.as_str(), &all, INSTALLED.load(Ordering::Relaxed));
    }
    let chosen = settings.terminal_agents.get(profile.as_str());
    Mine::of(profile.as_str(), chosen.map_or(&[], Vec::as_slice), INSTALLED.load(Ordering::Relaxed))
}

/// The card, in the room `reserve` gave.
pub fn card(c: &Chrome, room: Rect, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let terminal = terminal()?;
    let view = view(terminal, window, cx)?;
    let p = c.p;
    #[cfg(all(test, target_os = "macos"))]
    laws::lights(c.layout.lights);
    act(LOOK, i32::from(c.look.dark), rgb(p.card));
    terminal.dress(&view, c, window, cx);
    let radius = c.layout.frame.radius;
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
        window.defer(cx, move |window, cx| menu(&*host, agent, window.mouse_position(), cx));
    }
    let body = div().flex_1().min_h_0().relative();
    let (body, surface) = match picked {
        Some(_) if cfg!(target_os = "macos") => {
            // Both the toolbar and the terminal body reveal the same native backdrop.
            (body, Some(div().absolute().top_0().left_0().size_full().child(view)))
        }
        Some(_) => (body.child(view), None),
        None => (body.child(start(c, &mine)), None),
    };
    Some(
        div()
            .id("savannah-terminal")
            .debug_selector(|| "savannah-terminal".into())
            // Ardia drags the window by what is beside the page, which this is over.
            .occlude()
            .absolute()
            .left(px(room.x))
            .top(px(room.y))
            .w(px(room.w))
            .h(px(room.h))
            .rounded(px(radius))
            // On a Mac an agent's own view is behind all of it. Elsewhere it is as solid as the words are drawn on.
            .when(!cfg!(target_os = "macos") || picked.is_none(), |card| card.bg(p.card.alpha(1.0)))
            .flex()
            .flex_col()
            .children(surface)
            .child(header(c, &mine, picked, room))
            .children(BLIND.load(Ordering::Relaxed).then(|| {
                let note = TextRole::Supporting.apply(div()).flex_none().px(px(14.0)).pb(px(6.0));
                note.text_color(p.text_secondary).child(BLIND_NOTE)
            }))
            .child(body)
            .child(edge(c, room))
            .children(drawn_menu(c, room))
            .into_any_element(),
    )
}

fn rgb(colour: gpui::Hsla) -> i32 {
    let colour = gpui::Rgba::from(colour);
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as i32;
    part(colour.r) << 16 | part(colour.g) << 8 | part(colour.b)
}

fn header(c: &Chrome, mine: &Mine, picked: Option<usize>, room: Rect) -> AnyElement {
    let p = c.p;
    let running = RUNNING.load(Ordering::Relaxed);
    let start = row_start(c.layout.lights, room);
    let agents = SHOWN.with_borrow_mut(|shown| {
        let in_sight = picked.map(|picked| (picked, room.w - start));
        if std::mem::replace(&mut shown.in_sight, in_sight) != in_sight
            && let Some(at) = mine.agents.iter().position(|agent| Some(*agent) == picked)
        {
            shown.agents.scroll_to_item(at);
        }
        shown.agents.clone()
    });
    div()
        .when(cfg!(target_os = "macos"), |header| header.occlude())
        .h(px(HEADER))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pl(px(start))
        .pr(px(EDGE))
        .child(
            div()
                .id("terminal-agents")
                .debug_selector(|| "terminal-agents".into())
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(&agents)
                .flex()
                .items_center()
                .gap(px(6.0))
                .children(mine.agents.iter().filter(|_| picked.is_some()).map(|&index| {
                    let (id, name) = AGENTS[index];
                    let profile = mine.profile.clone();
                    let quiet = running & 1 << index == 0;
                    let name = name.split(' ').next().unwrap_or(name);
                    let label = button(name, p, None).when(quiet, |label| label.text_color(p.text_secondary));
                    let label = label.id(name).a11y_button(name).on_click(move |_, _, _| pick(&profile, index));
                    agent_button(c, id, with_menu(c, label, index), Some(index) == picked)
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
                .tooltip(format!("Hide ({KEY})"))
                .on_click(|_, _, _| toggle(0)),
        )
        .into_any_element()
}

/// What a right click offers: to end the agent and keep its session, or both.
fn offers(agent: usize) -> Vec<(&'static str, &'static str, i32, &'static str)> {
    let has = |of: &AtomicI32| of.load(Ordering::Relaxed) & 1 << agent != 0;
    let mut offers = Vec::new();
    if has(&RUNNING) {
        offers.push(("unload", "Unload", UNLOAD, "moon.zzz"));
    }
    if has(&RUNNING) || has(&KEPT) {
        offers.push(("quit", "Quit Session", QUIT, "xmark"));
    }
    offers
}

fn menu(host: &dyn UiHost, agent: usize, at: Point<Pixels>, cx: &mut App) {
    let offers = offers(agent);
    if offers.is_empty() {
        return;
    }
    let items = offers.iter().map(|(id, name, _, mark)| NativeMenuItem::new(*id, *name, *mark)).collect();
    let Some(chosen) = host.show_menu(items) else {
        SHOWN.with_borrow_mut(|shown| shown.menu = Some((agent, at)));
        return wake();
    };
    cx.spawn(async move |_| {
        if let Ok(Some(chosen)) = chosen.await
            && let Some((_, _, what, _)) = offers.iter().find(|(id, ..)| *id == chosen)
        {
            act(*what, agent as i32, 0);
        }
    })
    .detach();
}

/// The same menu where the system has none.
fn drawn_menu(c: &Chrome, room: Rect) -> Option<AnyElement> {
    let (agent, at) = SHOWN.with_borrow(|shown| shown.menu)?;
    let p = c.p;
    let left = (crate::scale::points(at.x) - room.x).min(room.w - MENU_WIDTH - MENU_PAD).max(MENU_PAD);
    let rows = offers(agent).into_iter().map(|(id, name, what, _)| {
        TextRole::Body
            .apply(div())
            .id(id)
            .h(px(MENU_ROW))
            .px(px(10.0))
            .flex()
            .items_center()
            .rounded(px(7.0))
            .text_color(p.text)
            .hover(|row| row.bg(p.menu_hover))
            .child(name)
            .on_click(move |_, _, _| {
                close_menu();
                act(what, agent as i32, 0);
            })
    });
    let panel = p
        .popover_panel("savannah-terminal-menu", 12.0)
        .absolute()
        .left(px(left))
        .top(px((crate::scale::points(at.y) - room.y).max(MENU_PAD)))
        .w(px(MENU_WIDTH))
        .p(px(MENU_PAD))
        .flex()
        .flex_col()
        .children(rows);
    let away = div().id("savannah-terminal-menu-away").absolute().inset_0().occlude();
    let close = |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
        cx.stop_propagation();
        close_menu();
    };
    let away = away.on_mouse_down(MouseButton::Left, close).on_mouse_down(MouseButton::Right, close);
    Some(away.child(panel).into_any_element())
}

/// Whether it was open.
fn close_menu() -> bool {
    let open = SHOWN.with_borrow_mut(|shown| shown.menu.take()).is_some();
    if open {
        wake();
    }
    open
}

fn with_menu(c: &Chrome, button: Stateful<Div>, agent: usize) -> Stateful<Div> {
    let host = c.host.clone();
    button.on_mouse_down(MouseButton::Right, move |event, _, cx| {
        cx.stop_propagation();
        menu(&*host, agent, event.position, cx);
    })
}

/// On Liquid Glass, or on a plain fill where there is none.
fn agent_button(c: &Chrome, id: &'static str, label: Stateful<Div>, main: bool) -> AnyElement {
    if glassy(c.look) {
        return glass_button(id, label, c.look, main);
    }
    let ink = c.p.text;
    let (fill, hover) = if main { (0.12, 0.16) } else { (0.05, 0.1) };
    let label = label.flex_none().rounded_full().bg(ink.opacity(fill));
    label.hover(move |label| label.bg(ink.opacity(hover))).into_any_element()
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
            agent_button(c, id, with_menu(c, label, index), false)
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
    use super::{Mine, SHOWN, toggle, width};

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
    fn closed_while_its_edge_is_dragged_it_has_the_width_in_the_settings_again() {
        #[cfg(target_os = "macos")]
        let _alone = super::laws::alone();
        SHOWN.with_borrow_mut(|shown| shown.dragged = Some(1.0));
        assert_eq!(width(), 1.0);
        toggle(0);
        assert_eq!(width(), crate::savannah::get().terminal_width);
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
