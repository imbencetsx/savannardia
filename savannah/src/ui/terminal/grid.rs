//! The terminal as the browser draws it on Linux and Windows. Its program
//! (`savannah/terminal/program`) says which letters are where, this draws them, and hands on what the user does.
//!
//! Only what the user really did is handed on: keys come from the desktop and never
//! from a page, which has its own, or from the browser's command. A browser started
//! to be tested by made-up keys has no terminal (`savannah/src/terminal_drawn.rs`).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::ops::Range;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Once};

use ardia_state::ids::WindowId;
use ardia_state::{Action, NewTab};
use futures::StreamExt as _;
use gpui::{
    App, AppContext as _, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, Font, FontStyle, FontWeight, Hsla, InputPreference, InteractiveElement as _, IntoElement, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point,
    Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString, StrikethroughStyle, Styled as _, TextAlign, TextRun,
    UTF16Selection, UnderlineStyle, WeakEntity, Window, canvas, div, fill, font, outline, point, px, size,
};

use super::boxes;
use crate::host::UiHost;
use crate::primitives::text_input::read_clipboard_text;
use crate::window::chrome::Chrome;

const FAMILY: &str = "JetBrainsMono Nerd Font";
const FONT_SIZE: f32 = 12.5;
const PADDING: (f32, f32) = (10.0, 4.0);
/// The mouse buttons, as the program counts them.
const LEFT: u8 = 1;
const MIDDLE: u8 = 3;
/// What the program is given of the browser's surroundings: who the user is, and what an
/// agent needs to open a page to log in. The rest it asks the login shell for.
#[cfg(not(target_os = "windows"))]
const PASSED: [&str; 21] = [
    "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE", "LC_MESSAGES", "DISPLAY", "WAYLAND_DISPLAY",
    "XAUTHORITY", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP",
    "XDG_DATA_DIRS", "XDG_CONFIG_DIRS", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME",
];
/// The same on Windows, where no program starts without some of these. PATH the program finds out itself.
#[cfg(target_os = "windows")]
const PASSED: [&str; 28] = [
    "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "OS", "TEMP", "TMP", "USERPROFILE", "USERNAME", "USERDOMAIN",
    "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "ALLUSERSPROFILE", "ProgramData", "PUBLIC", "ProgramFiles",
    "ProgramFiles(x86)", "ProgramW6432", "CommonProgramFiles", "CommonProgramFiles(x86)", "CommonProgramW6432",
    "COMPUTERNAME", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "PSModulePath",
];

/// The folders every system has, for `PATH` until the program knows better, and one to start in.
fn system_places() -> (std::ffi::OsString, PathBuf) {
    if cfg!(target_os = "windows") {
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
        (windows.join("System32").into_os_string(), windows)
    } else {
        ("/usr/local/bin:/usr/bin:/bin".into(), "/".into())
    }
}

pub type View = Entity<Grid>;

/// The app's half (`savannah/src/terminal_drawn.rs`): the program, and the browser's data folder.
pub struct Terminal {
    pub program: PathBuf,
    pub data: PathBuf,
}

/// The program, while it runs.
#[derive(Default)]
struct Pipe {
    to: Option<Sender<String>>,
    /// Which start of it this is, as an old one may still have something to say.
    turn: usize,
    said: HashMap<&'static str, String>,
}

thread_local! {
    static PIPE: RefCell<Pipe> = RefCell::default();
    /// The one that shows it, for as long as its card is there, and its window's number.
    static GRID: RefCell<Option<(isize, WeakEntity<Grid>)>> = RefCell::default();
}

fn say(line: String) {
    PIPE.with_borrow(|pipe| {
        if let Some(to) = &pipe.to {
            let _ = to.send(line);
        }
    });
}

/// Something that stays so until it is said again.
fn keep(name: &'static str, value: String) {
    let new = PIPE.with_borrow_mut(|pipe| pipe.said.insert(name, value.clone()).as_ref() != Some(&value));
    if new {
        say(format!("{name} {value}"));
    }
}

impl Terminal {
    /// The key that opens it, wherever the keyboard is, and those pressed in it.
    pub fn listen(&self, cx: &mut App) {
        cx.intercept_keystrokes(|event, window, cx| {
            if opens(&event.keystroke) && super::on() {
                if !event.is_held {
                    super::pressed(number(window));
                }
                cx.stop_propagation();
            } else if let Some(view) = shown(window)
                && view.read(cx).focus.is_focused(window)
                && !is_text(event.input_preference)
                && press(&view, &event.keystroke, event.is_held, cx)
            {
                cx.stop_propagation();
            }
        })
        .detach();
        cx.take_keys_before_native_views(|event, window, _| {
            let ours = opens(&event.keystroke) && super::on();
            if ours && !event.is_held {
                super::pressed(number(window));
            }
            ours
        })
        .detach();
    }

    pub fn number(&self, window: &Window) -> isize {
        number(window)
    }

    pub fn act(&self, what: i32, first: i32, second: i32) {
        match what {
            super::END => stop(),
            super::PICK => say(format!("pick {first}")),
            super::AGAIN => say("again".into()),
            super::LOOK => keep("look", format!("{first} {second}")),
            super::UNLOAD => say(format!("unload {first}")),
            _ => say(format!("quit {first}")),
        }
    }

    pub fn view(&self, window: &mut Window, cx: &mut App) -> Option<View> {
        static FONTS: Once = Once::new();
        FONTS.call_once(|| {
            let folder = self.program.with_file_name("fonts");
            let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
            let fonts = files.filter(|file| file.extension().is_some_and(|kind| kind == "ttf"));
            let fonts: Vec<_> = fonts.filter_map(|file| std::fs::read(file).ok()).map(Cow::Owned).collect();
            if let Err(problem) = cx.text_system().add_fonts(fonts) {
                log::warn!("[savannah] the terminal's font: {problem}");
            }
        });
        self.start(cx);
        self.hide();
        let view = cx.new(Grid::new);
        GRID.set(Some((number(window), view.downgrade())));
        Some(view)
    }

    pub fn dress(&self, view: &View, c: &Chrome, _: &mut Window, cx: &mut App) {
        let (host, own, panel, ink) = (c.host.clone(), c.window.id.clone(), c.p.card, c.p.text);
        view.update(cx, |grid, _| (grid.browser, grid.panel, grid.ink) = (Some((host, own)), panel, ink));
    }

    /// Out of sight, it goes on running and nothing is drawn.
    pub fn hide(&self) {
        keep("focus", "0".into());
        keep("show", "0".into());
    }

    fn start(&self, cx: &mut App) {
        if PIPE.with_borrow(|pipe| pipe.to.is_some()) {
            return;
        }
        let mut command = Command::new(&self.program);
        let (path, folder) = system_places();
        command.env_clear().env("PATH", path).env("ARDIA_DATA_DIR", &self.data);
        command.envs(PASSED.iter().filter_map(|name| Some((name, std::env::var_os(name)?))));
        command.current_dir(folder).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(problem) => return log::warn!("[savannah] the terminal didn't start: {problem}"),
        };
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return };
        let (to, lines) = channel::<String>();
        // Not on the main thread: a terminal that hangs must not hang the browser.
        std::thread::spawn(move || {
            for line in lines {
                if input.write_all(line.as_bytes()).and_then(|()| input.write_all(b"\n")).is_err() {
                    break;
                }
            }
        });
        let (heard, mut news) = futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            const LONGEST: u64 = 4 << 20;
            let mut output = BufReader::new(output);
            let (mut line, mut all) = (Vec::new(), Vec::new());
            while matches!((&mut output).take(LONGEST).read_until(b'\n', &mut line), Ok(1..)) {
                let told = std::str::from_utf8(&line).ok().and_then(|line| hear(line.trim_end_matches('\n')));
                line.clear();
                let whole = !matches!(told, Some(Heard::Grid(..) | Heard::Row(..) | Heard::Cursor(_) | Heard::Pointer(_)));
                all.extend(told);
                if whole && heard.unbounded_send(std::mem::take(&mut all)).is_err() {
                    break;
                }
            }
            drop(heard);
            let _ = child.wait();
        });
        let turn = PIPE.with_borrow_mut(|pipe| {
            *pipe = Pipe { to: Some(to), turn: pipe.turn + 1, said: HashMap::new() };
            pipe.turn
        });
        cx.spawn(async move |cx| {
            let current = || PIPE.with_borrow(|pipe| pipe.turn == turn && pipe.to.is_some());
            while let Some(all) = news.next().await {
                if !current() {
                    return;
                }
                cx.update(|cx| all.into_iter().for_each(|heard| follow(heard, cx)));
            }
            if current() {
                stop();
            }
        })
        .detach();
    }
}

/// It ends by itself when nobody is at the other end.
fn stop() {
    if PIPE.with_borrow_mut(|pipe| pipe.to.take()).is_some() {
        super::changed(-1, 0, 0, -1);
    }
}

fn number(window: &Window) -> isize {
    window.window_handle().window_id().as_u64() as isize
}

/// The terminal in this window.
fn shown(window: &Window) -> Option<View> {
    GRID.with_borrow(|grid| grid.as_ref().filter(|(shown_in, _)| *shown_in == number(window))?.1.upgrade())
}

// MARK: What the program says

#[derive(Debug, PartialEq)]
enum Heard {
    /// All of it is new, in this many columns and rows.
    Grid(u16, u16),
    Row(usize, Vec<Run>),
    Cursor(Cursor),
    Pointer(u8),
    Frame,
    Agents([i32; 4]),
    /// Whether agents have no way to the browser.
    Blind(bool),
    Copied(String),
    Open(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cursor {
    column: u16,
    row: u16,
    /// A bar, a block, a line under the letter, an empty block or none.
    style: u8,
}

/// Letters next to each other that look alike.
#[derive(Debug, Default)]
struct Run {
    column: u16,
    cells: u16,
    color: u32,
    behind: Option<u32>,
    look: u8,
    text: SharedString,
    /// Once it is on the screen. Its size is what it was shaped for.
    shaped: RefCell<Option<(Pixels, ShapedLine)>>,
}

impl PartialEq for Run {
    fn eq(&self, other: &Self) -> bool {
        let of = |run: &Run| (run.column, run.cells, run.color, run.behind, run.look, run.text.clone());
        of(self) == of(other)
    }
}

fn hear(line: &str) -> Option<Heard> {
    let mut words = line.split(' ');
    let name = words.next()?;
    if name == "row" {
        let row = words.next()?.parse().ok()?;
        return Some(Heard::Row(row, words.map(run).collect::<Option<_>>()?));
    }
    let rest: Vec<&str> = words.collect();
    let small = |word: &str| word.parse::<u16>().ok();
    Some(match (name, &rest[..]) {
        ("frame", []) => Heard::Frame,
        ("grid", [columns, rows]) => Heard::Grid(small(columns)?, small(rows)?),
        ("at", [column, row, style]) => {
            Heard::Cursor(Cursor { column: small(column)?, row: small(row)?, style: style.parse().ok()? })
        }
        ("cursor", [kind]) => Heard::Pointer(kind.parse().ok()?),
        ("agents", rest) => {
            let numbers: Option<Vec<i32>> = rest.iter().map(|word| word.parse().ok()).collect();
            Heard::Agents(numbers?.try_into().ok()?)
        }
        ("blind", [blind @ ("0" | "1")]) => Heard::Blind(*blind == "1"),
        ("copied", [text]) => Heard::Copied(unhex(text)?),
        ("open", [page]) => Heard::Open(unhex(page)?),
        _ => return None,
    })
}

fn run(word: &str) -> Option<Run> {
    let [column, cells, color, behind, look, text] = word.split(':').collect::<Vec<_>>().try_into().ok()?;
    let digits = |word: &str| word.bytes().all(|digit| digit.is_ascii_hexdigit());
    let color_of = |word: &str| u32::from_str_radix(word, 16).ok().filter(|color| digits(word) && *color <= 0xFF_FFFF);
    let (column, cells): (u16, u16) = (column.parse().ok()?, cells.parse().ok()?);
    column.checked_add(cells)?;
    Some(Run {
        column,
        cells,
        color: color_of(color)?,
        behind: if behind == "-" { None } else { Some(color_of(behind)?) },
        look: look.parse().ok()?,
        text: unhex(text)?.into(),
        shaped: RefCell::default(),
    })
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(digits: &str) -> Option<String> {
    let value = |digit: u8| (digit as char).to_digit(16).map(|value| value as u8);
    let bytes = digits.as_bytes().chunks(2).map(|pair| Some(value(pair[0])? << 4 | value(*pair.get(1)?)?));
    String::from_utf8(bytes.collect::<Option<_>>()?).ok()
}

fn follow(heard: Heard, cx: &mut App) {
    match heard {
        Heard::Agents([installed, running, kept, picked]) => super::changed(installed, running, kept, picked),
        Heard::Blind(blind) => super::BLIND.store(blind, std::sync::atomic::Ordering::Relaxed),
        Heard::Copied(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
        heard => {
            let view = GRID.with_borrow(|grid| grid.as_ref()?.1.upgrade());
            if let Some(view) = view {
                view.update(cx, |grid, cx| grid.follow(heard, cx));
            }
        }
    }
}

// MARK: Keys

/// Windows keeps its key with Ctrl and T, E, P and V to itself. A is for the agents there.
const LETTER: &str = if cfg!(target_os = "windows") { "a" } else { "t" };

/// Ctrl+Super with that letter (Windows' key is Super), and nothing else, opens it. It isn't one of the browser's
/// commands, which can be run in other ways.
fn opens(key: &Keystroke) -> bool {
    let Modifiers { control, alt, shift, platform, .. } = key.modifiers;
    key.key == LETTER && control && platform && !alt && !shift
}

#[derive(Debug, PartialEq)]
enum Order {
    Copy,
    Paste,
    Tell(&'static str),
    /// By how much the letters grow, or back to their own size.
    Grow(Option<f32>),
    Type,
    /// A key that only starts a letter. Its rest comes later.
    Nothing,
}

/// What a key pressed in the terminal does. None is the browser's: all with Super, those with
/// Ctrl and Shift but the terminal's few, and the ones that change tabs.
fn order(key: &Keystroke) -> Option<Order> {
    let Modifiers { control, alt, shift, platform, .. } = key.modifiers;
    let name = key.key.as_str();
    if platform || matches!(name, "f11" | "back" | "forward" | "new" | "open" | "save") {
        return None;
    }
    if matches!(name, "copy" | "paste") {
        return Some(if name == "copy" { Order::Copy } else { Order::Paste });
    }
    if name == "insert" && (shift != control) && !alt {
        return Some(if control { Order::Copy } else { Order::Paste });
    }
    if control && !alt {
        match (name, shift) {
            ("c", true) => return Some(Order::Copy),
            ("v", true) => return Some(Order::Paste),
            ("a", true) => return Some(Order::Tell("all")),
            ("k", true) => return Some(Order::Tell("clear")),
            ("+" | "=", _) => return Some(Order::Grow(Some(1.0))),
            ("-", false) => return Some(Order::Grow(Some(-1.0))),
            ("0", false) => return Some(Order::Grow(None)),
            ("tab" | "pageup" | "pagedown", _) => return None,
            ("enter" | "backspace" | "delete" | "up" | "down" | "left" | "right" | "home" | "end", true) => {}
            (_, true) => return None,
            (name, false) if name.len() == 1 && name.as_bytes()[0].is_ascii_digit() => return None,
            _ => {}
        }
    }
    let named = matches!(
        name,
        "enter" | "tab" | "escape" | "backspace" | "delete" | "insert" | "home" | "end" | "pageup" | "pagedown" | "up"
            | "down" | "left" | "right" | "space"
    ) || name.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok());
    let letter = key.key_char.is_some() || ((control || alt) && name.chars().count() == 1);
    Some(if named || letter { Order::Type } else { Order::Nothing })
}

/// Whether Windows makes text of a key, by itself or with the next one: AltGr is Ctrl and Alt there, and an
/// accent waits for its letter. What it makes comes as from an input method.
fn is_text(preference: InputPreference) -> bool {
    cfg!(target_os = "windows") && matches!(preference, InputPreference::CharacterInput)
}

fn mods(held: &Modifiers) -> u8 {
    u8::from(held.shift) | u8::from(held.control) << 1 | u8::from(held.alt) << 2 | u8::from(held.platform) << 3
}

/// A key as the program is told of it.
fn typed(action: u8, key: &Keystroke) -> String {
    let text = key.key_char.as_deref().filter(|text| !text.is_empty() && !text.chars().any(char::is_control));
    let word = |text: Option<&str>| text.map_or_else(|| "-".into(), hex);
    format!("key {action} {} {} {}", mods(&key.modifiers), word(Some(&key.key).map(|key| key.as_str())), word(text))
}

/// Whether the key was the terminal's.
fn press(view: &View, key: &Keystroke, held: bool, cx: &mut App) -> bool {
    if super::close_menu() && key.key == "escape" {
        return true;
    }
    match order(key) {
        None => return false,
        Some(Order::Nothing) => return key.key_char.is_none() && key.modifiers.number_of_modifiers() > 0,
        Some(Order::Copy) => say("copy".into()),
        Some(Order::Tell(what)) => say(what.into()),
        Some(Order::Paste) => {
            // Never a part of it, which could be cut anywhere.
            const LONGEST: usize = 1 << 20;
            // As Ardia's own fields do: what a page copied, only the engine can read here.
            read_clipboard_text(cx, |text, _| {
                if let Some(text) = text.filter(|text| text.len() <= LONGEST && !text.contains('\0')) {
                    say(format!("paste {}", hex(&text)));
                }
            });
        }
        Some(Order::Grow(by)) => view.update(cx, |grid, cx| {
            grid.font_size = by.map_or(FONT_SIZE, |by| (grid.font_size + by).clamp(6.0, 40.0));
            cx.notify();
        }),
        Some(Order::Type) => {
            view.update(cx, |grid, _| grid.marked.clear());
            say(typed(if held { 2 } else { 1 }, key));
        }
    }
    true
}

// MARK: The view

pub struct Grid {
    focus: FocusHandle,
    /// Where a link that is clicked with Ctrl opens.
    browser: Option<(Arc<dyn UiHost>, WindowId)>,
    panel: Hsla,
    ink: Hsla,
    font_size: f32,
    rows: Vec<Vec<Run>>,
    cursor: Cursor,
    pointer: u8,
    /// What an input method is still at.
    marked: String,
    /// Where the first cell starts, and how big one is.
    origin: Point<Pixels>,
    cell: gpui::Size<Pixels>,
    /// The cell the pointer was last said to be in.
    over: (i32, i32),
    /// The mouse button that is down in it, as the program counts them.
    pressed: Option<u8>,
}

impl Grid {
    fn new(cx: &mut Context<Self>) -> Self {
        Grid {
            focus: cx.focus_handle(),
            browser: None,
            panel: gpui::black(),
            ink: gpui::white(),
            font_size: FONT_SIZE,
            rows: Vec::new(),
            cursor: Cursor { style: 4, ..Cursor::default() },
            pointer: 1,
            marked: String::new(),
            origin: Point::default(),
            cell: size(px(8.0), px(17.0)),
            over: (-1, -1),
            pressed: None,
        }
    }

    fn follow(&mut self, heard: Heard, cx: &mut Context<Self>) {
        match heard {
            Heard::Grid(_, rows) => {
                self.rows.clear();
                self.rows.resize_with(rows.into(), Vec::new);
            }
            Heard::Row(row, runs) => {
                if let Some(old) = self.rows.get_mut(row) {
                    *old = runs;
                }
            }
            Heard::Cursor(cursor) => self.cursor = cursor,
            Heard::Pointer(pointer) => self.pointer = pointer,
            Heard::Frame => cx.notify(),
            Heard::Open(page) if page.starts_with("https://") || page.starts_with("http://") => {
                if let Some((host, window)) = &self.browser {
                    let tab = NewTab { url: Some(page), ..NewTab::default() };
                    host.dispatch(Action::NewTab { window: window.clone(), tab });
                }
            }
            _ => {}
        }
    }

    fn font(look: u8) -> Font {
        Font {
            weight: if look & 1 != 0 { FontWeight::BOLD } else { FontWeight::NORMAL },
            style: if look & 2 != 0 { FontStyle::Italic } else { FontStyle::Normal },
            ..font(FAMILY)
        }
    }

    /// How many cells there is room for, which the program is told of.
    fn fit(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let scale = window.scale_factor();
        let whole = |at: Pixels| px((f32::from(at) * scale).round() / scale);
        let letters = crate::scale::px(self.font_size);
        let text = cx.text_system();
        let id = text.resolve_font(&Self::font(0));
        let wide = text.advance(id, letters, '0').map_or(letters * 0.6, |advance| advance.width);
        let high = text.ascent(id, letters) + text.descent(id, letters).abs();
        let least = 1.0 / scale;
        self.cell = size(whole(wide).max(px(least)), whole(high).max(px(least)));
        let padding = point(crate::scale::px(PADDING.0), crate::scale::px(PADDING.1));
        self.origin = (bounds.origin + padding).map(whole);
        let count = |room: Pixels, padding: Pixels, cell: Pixels| (((room - padding * 2.0) / cell) as i32).clamp(1, 1000);
        let columns = count(bounds.size.width, padding.x, self.cell.width);
        let rows = count(bounds.size.height, padding.y, self.cell.height);
        let dots = |length: Pixels| (f32::from(length) * scale).round() as i32;
        keep("size", format!("{columns} {rows} {} {}", dots(self.cell.width), dots(self.cell.height)));
        keep("show", "1".into());
        let focused = window.is_window_active() && self.focus.is_focused(window);
        keep("focus", u8::from(focused).to_string());
    }

    fn at(&self, column: u16, row: u16) -> Point<Pixels> {
        self.origin + point(self.cell.width * f32::from(column), self.cell.height * f32::from(row))
    }

    fn paint(&self, window: &mut Window, cx: &mut App) {
        let letters = crate::scale::px(self.font_size);
        for (y, row) in self.rows.iter().enumerate() {
            for run in row {
                if let Some(behind) = run.behind {
                    let room = size(self.cell.width * f32::from(run.cells), self.cell.height);
                    window.paint_quad(fill(Bounds::new(self.at(run.column, y as u16), room), gpui::rgb(behind)));
                }
            }
        }
        let cursor = self.cursor;
        let under = self.rows.get(usize::from(cursor.row)).and_then(|row| {
            row.iter().find(|run| (run.column..run.column + run.cells).contains(&cursor.column))
        });
        let wide = under.is_some_and(|run| run.cells == 2 && run.text.chars().count() == 1);
        let cell = Bounds::new(
            self.at(cursor.column, cursor.row),
            size(self.cell.width * if wide { 2.0 } else { 1.0 }, self.cell.height),
        );
        let line = px((2.0 * window.scale_factor()).round().max(1.0) / window.scale_factor());
        match cursor.style {
            _ if !self.marked.is_empty() => {}
            0 => window.paint_quad(fill(Bounds::new(cell.origin, size(line, cell.size.height)), self.ink)),
            1 => window.paint_quad(fill(cell, self.ink)),
            2 => {
                let low = cell.origin + point(px(0.0), cell.size.height - line);
                window.paint_quad(fill(Bounds::new(low, size(cell.size.width, line)), self.ink));
            }
            3 => window.paint_quad(outline(cell, self.ink, gpui::BorderStyle::Solid)),
            _ => {}
        }
        for (y, row) in self.rows.iter().enumerate() {
            for run in row {
                self.paint_run(run, self.at(run.column, y as u16), letters, window, cx);
            }
        }
        if cursor.style == 1
            && self.marked.is_empty()
            && let Some(run) = under
        {
            let nth = if wide { 0 } else { usize::from(cursor.column - run.column) };
            if let Some(letter) = run.text.chars().nth(nth) {
                let letter = Run { cells: 1, look: run.look & 3, text: letter.to_string().into(), ..Run::default() };
                self.paint_letters(&letter, self.panel, cell.origin, letters, window, cx);
            }
        }
        if !self.marked.is_empty() {
            let marked = Run { cells: 2, look: 1 << 3, text: self.marked.clone().into(), ..Run::default() };
            let line = shape(&marked, self.ink, None, letters, window);
            let room = Bounds::new(cell.origin, size(line.width, cell.size.height));
            window.paint_quad(fill(room, self.panel));
            let _ = line.paint(cell.origin, self.cell.height, TextAlign::Left, None, window, cx);
        }
    }

    fn paint_run(&self, run: &Run, at: Point<Pixels>, letters: Pixels, window: &mut Window, cx: &mut App) {
        self.paint_letters(run, gpui::rgb(run.color).into(), at, letters, window, cx);
    }

    fn paint_letters(&self, run: &Run, color: Hsla, at: Point<Pixels>, letters: Pixels, window: &mut Window, cx: &mut App) {
        for (nth, letter) in run.text.chars().enumerate().filter(|(_, letter)| boxes::is_drawn(*letter)) {
            let cell = Bounds::new(at + point(self.cell.width * nth as f32, px(0.0)), self.cell);
            boxes::paint(letter, cell, color, window);
        }
        let mut shaped = run.shaped.borrow_mut();
        if shaped.as_ref().is_none_or(|(size, _)| *size != letters) {
            // Two cells hold one letter, whose place is its own.
            let alone = run.text.chars().count() != usize::from(run.cells);
            *shaped = Some((letters, shape(run, color, (!alone).then_some(self.cell.width), letters, window)));
        }
        if let Some((_, line)) = &*shaped {
            let _ = line.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
        }
    }

    // MARK: The mouse

    /// In pixels of the screen from the first cell, as the program counts.
    fn place(&self, at: Point<Pixels>, window: &Window) -> (i32, i32) {
        let from = at - self.origin;
        let dots = |length: Pixels| (f32::from(length) * window.scale_factor()) as i32;
        (dots(from.x).clamp(-100_000, 100_000), dots(from.y).clamp(-100_000, 100_000))
    }

    fn moved(&mut self, at: Point<Pixels>, held: &Modifiers, window: &Window) {
        let (x, y) = self.place(at, window);
        say(format!("mouse {x} {y} {}", mods(held)));
    }

    fn dragged(&mut self, event: &MouseMoveEvent, window: &Window) {
        let from = event.position - self.origin;
        let half = self.cell.width / 2.0;
        let over = ((from.x / half).floor() as i32, (from.y / self.cell.height).floor() as i32);
        if self.over != over {
            self.over = over;
            self.moved(event.position, &event.modifiers, window);
        }
    }

    fn button(&mut self, down: bool, button: u8, at: Point<Pixels>, held: &Modifiers, window: &Window) {
        let Some(pressed) = pressed_after(self.pressed, down, button) else { return };
        self.pressed = pressed;
        self.moved(at, held, window);
        say(format!("button {} {button} {}", u8::from(down), mods(held)));
    }

    fn wheel(&mut self, event: &ScrollEvent, window: &Window) {
        let (x, y) = match event.delta {
            ScrollDelta::Lines(lines) => (lines.x, lines.y),
            ScrollDelta::Pixels(far) => (far.x / self.cell.width, far.y / self.cell.height),
        };
        let part = |lines: f32| (lines * 100.0).clamp(-100_000.0, 100_000.0) as i32;
        self.moved(event.position, &event.modifiers, window);
        say(format!("wheel {} {} {}", part(x), part(y), mods(&event.modifiers)));
    }
}

/// What is down after a button goes down or up, or None if the program isn't told of it:
/// it hears of one button at a time, and of that one's end.
fn pressed_after(pressed: Option<u8>, down: bool, button: u8) -> Option<Option<u8>> {
    match pressed {
        None if down => Some(Some(button)),
        Some(held) if !down && held == button => Some(None),
        _ => None,
    }
}

fn shape(run: &Run, color: Hsla, cell: Option<Pixels>, letters: Pixels, window: &Window) -> ShapedLine {
    // The drawn ones leave their place empty.
    let text = if run.text.chars().any(boxes::is_drawn) {
        run.text.chars().map(|letter| if boxes::is_drawn(letter) { ' ' } else { letter }).collect::<String>().into()
    } else {
        run.text.clone()
    };
    let line = px(1.0);
    let look = TextRun {
        len: text.len(),
        font: Grid::font(run.look),
        color,
        background_color: None,
        underline: (run.look >> 3 != 0).then(|| UnderlineStyle { thickness: line, color: Some(color), wavy: run.look >> 3 == 3 }),
        strikethrough: (run.look & 4 != 0).then(|| StrikethroughStyle { thickness: line, color: Some(color) }),
    };
    window.text_system().shape_line(text, letters, &[look], cell)
}

impl Focusable for Grid {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Grid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, painted) = (cx.entity(), cx.entity());
        let down = |button| {
            cx.listener(move |grid: &mut Self, event: &MouseDownEvent, window, cx| {
                window.focus(&grid.focus, cx);
                cx.stop_propagation();
                grid.button(true, button, event.position, &event.modifiers, window);
            })
        };
        div()
            .id("savannah-terminal-grid")
            .size_full()
            .track_focus(&self.focus)
            .cursor(match self.pointer {
                1 => CursorStyle::IBeam,
                2 => CursorStyle::PointingHand,
                _ => CursorStyle::Arrow,
            })
            .on_mouse_down(MouseButton::Left, down(LEFT))
            .on_mouse_down(MouseButton::Middle, down(MIDDLE))
            // The agent's own menu, and not the agent's to have.
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                cx.stop_propagation();
                super::asked();
            })
            .on_scroll(cx.listener(|grid, event, window, cx| {
                cx.stop_propagation();
                grid.wheel(event, window);
            }))
            .on_key_up(cx.listener(|_, event: &KeyUpEvent, _, _| {
                if order(&event.keystroke) == Some(Order::Type) {
                    say(typed(0, &event.keystroke));
                }
            }))
            .child(
                canvas(
                    move |bounds, window, cx| me.update(cx, |grid, cx| grid.fit(bounds, window, cx)),
                    move |bounds, (), window, cx| {
                        painted.update(cx, |grid, cx| grid.paint(window, cx));
                        let focus = painted.read(cx).focus.clone();
                        window.handle_input(&focus, ElementInputHandler::new(bounds, painted.clone()), cx);
                        // Not only over it: what is marked with the button held goes on outside.
                        let moving = painted.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            let inside = bounds.contains(&event.position);
                            if phase.bubble() && (inside || moving.read(cx).pressed.is_some()) {
                                moving.update(cx, |grid, _| grid.dragged(event, window));
                            }
                        });
                        let ending = painted.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            let button = match event.button {
                                MouseButton::Left => LEFT,
                                MouseButton::Middle => MIDDLE,
                                _ => return,
                            };
                            if phase.capture() {
                                ending.update(cx, |grid, _| grid.button(false, button, event.position, &event.modifiers, window));
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}

// MARK: Input methods

impl EntityInputHandler for Grid {
    fn text_for_range(
        &mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.marked.is_empty()).then(|| 0..self.marked.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        cx.notify();
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        cx.notify();
        if !text.is_empty() && !text.chars().any(char::is_control) {
            say(format!("key 1 0 - {}", hex(text)));
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self, _: Option<Range<usize>>, text: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>,
    ) {
        self.marked = text.replace(char::is_control, "");
        cx.notify();
    }

    fn bounds_for_range(
        &mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(Bounds::new(self.at(self.cursor.column, self.cursor.row), self.cell))
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Keystroke {
        let mut parts: Vec<&str> = text.split(' ').collect();
        let name = parts.pop().unwrap();
        let has = |name| parts.contains(&name);
        let modifiers = Modifiers {
            control: has("ctrl"),
            alt: has("alt"),
            shift: has("shift"),
            platform: has("super"),
            function: false,
        };
        let plain = name.chars().count() == 1 && !name.starts_with('´');
        Keystroke { modifiers, key: name.into(), key_char: plain.then(|| name.into()), shift_consumed: false }
    }

    #[test]
    fn only_its_own_key_opens_it() {
        assert!(opens(&key("ctrl super t")));
        for other in ["ctrl t", "super t", "ctrl shift super t", "ctrl alt super t", "ctrl super y", "t"] {
            assert!(!opens(&key(other)), "{other}");
        }
    }

    #[test]
    fn the_browser_keeps_its_keys_and_the_terminal_gets_the_rest() {
        for browsers in ["super l", "ctrl tab", "ctrl shift tab", "ctrl shift t", "ctrl 1", "ctrl pageup", "f11", "ctrl super t"] {
            assert_eq!(order(&key(browsers)), None, "{browsers}");
        }
        for typed in ["a", "ő", "ctrl c", "ctrl w", "ctrl t", "ctrl r", "alt enter", "shift enter", "escape", "f5", "up", "alt left"] {
            assert_eq!(order(&key(typed)), Some(Order::Type), "{typed}");
        }
        assert_eq!(order(&key("ctrl shift c")), Some(Order::Copy));
        assert_eq!(order(&key("ctrl shift v")), Some(Order::Paste));
        assert_eq!(order(&key("shift insert")), Some(Order::Paste));
        assert_eq!(order(&key("ctrl shift a")), Some(Order::Tell("all")));
        assert_eq!(order(&key("ctrl =")), Some(Order::Grow(Some(1.0))));
        assert_eq!(order(&key("dead_acute")), Some(Order::Nothing));
    }

    #[test]
    fn keys_are_told_as_the_program_reads_them() {
        assert_eq!(typed(1, &key("ctrl c")), "key 1 2 63 63");
        assert_eq!(typed(0, &key("shift enter")), "key 0 1 656e746572 -");
        assert_eq!(typed(2, &key("ő")), "key 2 0 c591 c591");
    }

    #[test]
    fn what_the_program_says_is_read_or_left() {
        let text = "at the ő";
        let line = format!("row 3 0:8:ffffff:-:1:{} 9:1:0a0b0c:102030:0:20", hex(text));
        let Some(Heard::Row(3, runs)) = hear(&line) else { panic!("not a row") };
        assert_eq!((runs[0].text.as_ref(), runs[0].behind, runs[0].look), (text, None, 1));
        assert_eq!((runs[1].column, runs[1].color, runs[1].behind), (9, 0x0a0b0c, Some(0x102030)));
        assert_eq!(hear("row 0"), Some(Heard::Row(0, vec![])));
        assert_eq!(hear("agents 15 1 1 -1"), Some(Heard::Agents([15, 1, 1, -1])));
        assert_eq!(hear("blind 1"), Some(Heard::Blind(true)));
        assert_eq!(hear("at 4 5 1"), Some(Heard::Cursor(Cursor { column: 4, row: 5, style: 1 })));
        for line in ["", "row", "row x", "row 1 0:1:ffffff:-:0", "row 1 0:1:zz:-:0:41", "agents 1 2 3", "copied 4", "copied zz", "at 1"] {
            assert_eq!(hear(line), None, "{line}");
        }
        for line in ["row 1 0:1:+fffff:-:0:41", "row 1 65535:1:ffffff:-:0:41", "row 1 0:1:1000000:-:0:41"] {
            assert_eq!(hear(line), None, "{line}");
        }
    }

    /// Every way five presses and releases can go: the program is told of a button's end
    /// after its start, by the same number, and of no other in between.
    #[test]
    fn each_mouse_button_told_down_is_told_up_before_another() {
        let moves = [(true, LEFT), (false, LEFT), (true, MIDDLE), (false, MIDDLE)];
        for way in 0..4_usize.pow(5) {
            let (mut pressed, mut told) = (None, Vec::new());
            for step in 0..5 {
                let (down, button) = moves[way / 4_usize.pow(step) % 4];
                if let Some(next) = pressed_after(pressed, down, button) {
                    pressed = next;
                    told.push((down, button));
                }
                assert!(down || pressed != Some(button), "a button let go isn't held");
            }
            for pair in told.chunks(2) {
                assert!(pair[0].0);
                assert!(pair.get(1).is_none_or(|end| *end == (false, pair[0].1)));
            }
            assert_eq!(told.len() % 2 == 1, pressed.is_some());
        }
    }
}
