//! One terminal: a program in it, and what is on its screen, which Ghostty's
//! library keeps. The browser draws it from the lines `frame` makes.

use std::cell::{Cell, RefCell};
use std::ffi::{c_int, c_void};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use crate::agents::{Agent, Places};
use crate::link::{LONGEST_PASTE, hex};
use crate::system::{Ending, LOSES_SHIFT_ENTER, Program, Waker};
use crate::vt::{self, Handle, OK, Rgb, given, made, pointer};

const SHIFT: u16 = 1;
const CTRL: u16 = 2;
const ALT: u16 = 4;

/// How much of what a program asked of its terminal waits for it to be read. One that never reads gets no more.
const MOST_ANSWERS: usize = 1 << 20;

/// The sixteen colours for a light panel. Ghostty's own are for a dark one.
const LIGHT: [u32; 16] = [
    0x1d1d1f, 0xc4281c, 0x1d7a3c, 0x8a6100, 0x1f5fc4, 0x8b3fb5, 0x0f7480, 0x6b6b70, //
    0x56565b, 0xd93a2b, 0x27924a, 0xa07200, 0x2f74e0, 0xa04fcb, 0x15899a, 0x3a3a3d,
];

#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub panel: Rgb,
}

impl Look {
    pub fn new(dark: bool, panel: u32) -> Self {
        Look { dark, panel: rgb(panel) }
    }

    fn ink(self) -> Rgb {
        rgb(if self.dark { 0xececee } else { 0x1d1d1f })
    }
}

fn rgb(color: u32) -> Rgb {
    Rgb { r: (color >> 16) as u8, g: (color >> 8) as u8, b: color as u8 }
}

fn mix(over: Rgb, under: Rgb, part: f32) -> Rgb {
    let mix = |over: u8, under: u8| (f32::from(over) * part + f32::from(under) * (1.0 - part)).round() as u8;
    Rgb { r: mix(over.r, under.r), g: mix(over.g, under.g), b: mix(over.b, under.b) }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub width: u32,
    pub height: u32,
}

/// What the library calls back about, while it reads what the program wrote.
struct Heard {
    /// Still to be written to the program.
    out: RefCell<Vec<u8>>,
    copied: RefCell<Option<String>>,
    /// Since when the program asks for nothing to be drawn, as it is in the middle of something.
    held: Cell<Option<Instant>>,
    size: Cell<Size>,
    dark: Cell<bool>,
}

pub struct Terminal {
    pub agent: Agent,
    pub program: Program,
    heard: Box<Heard>,
    vt: Handle,
    state: Handle,
    rows: Handle,
    cells: Handle,
    keys: Handle,
    key: Handle,
    mice: Handle,
    mouse: Handle,
    gesture: Handle,
    /// Press, release, drag and tick.
    gestures: [Handle; 4],
    look: Look,
    focused: bool,
    started: Instant,
    at: (i32, i32),
    /// The button that is held, and whether the program was told of it.
    held: Option<(i32, bool)>,
    scrolled: (i32, i32),
    /// All that was said of the cursor and the pointer, to say only what is new.
    said: String,
    all: bool,
    pub dirty: Option<Instant>,
    exited: bool,
}

unsafe extern "C" fn write_pty(_: Handle, heard: *mut c_void, data: *const u8, len: usize) {
    let (heard, data) = unsafe { (&*heard.cast::<Heard>(), std::slice::from_raw_parts(data, len)) };
    let mut out = heard.out.borrow_mut();
    if out.len() + data.len() <= MOST_ANSWERS {
        out.extend_from_slice(data);
    }
}

unsafe extern "C" fn version(_: Handle, _: *mut c_void) -> vt::Str {
    const NAME: &str = "ghostty 1.4.0";
    vt::Str { ptr: NAME.as_ptr(), len: NAME.len() }
}

unsafe extern "C" fn size(_: Handle, heard: *mut c_void, out: *mut vt::ReportSize) -> bool {
    unsafe {
        let size = (*heard.cast::<Heard>()).size.get();
        *out = vt::ReportSize { rows: size.rows, columns: size.cols, cell_width: size.width, cell_height: size.height };
    }
    true
}

unsafe extern "C" fn scheme(_: Handle, heard: *mut c_void, out: *mut c_int) -> bool {
    unsafe { *out = c_int::from((*heard.cast::<Heard>()).dark.get()) };
    true
}

unsafe extern "C" fn hold(_: Handle, heard: *mut c_void, held: bool) {
    unsafe { (*heard.cast::<Heard>()).held.set(held.then(Instant::now)) };
}

/// A program may put text on the clipboard. None may read it: that isn't answered at all.
unsafe extern "C" fn copy(_: Handle, heard: *mut c_void, write: *const vt::Write) {
    unsafe {
        let (heard, write) = (&*heard.cast::<Heard>(), &*write);
        let mut result = 2;
        if write.contents_len > 0 {
            for content in std::slice::from_raw_parts(write.contents, write.contents_len) {
                let mime = std::slice::from_raw_parts(content.mime.ptr, content.mime.len);
                if !mime.starts_with(b"text/plain") || content.data.len == 0 {
                    continue;
                }
                let text = std::slice::from_raw_parts(content.data.ptr, content.data.len);
                *heard.copied.borrow_mut() = Some(String::from_utf8_lossy(text).into_owned());
                result = 0;
            }
        }
        if let Some(reply) = write.reply {
            reply(write, &vt::WriteReply { size: size_of::<vt::WriteReply>(), result, remember: false });
        }
    }
}

impl Terminal {
    pub fn new(agent: Agent, places: &Places, size: Size, look: Look, waker: Waker) -> Option<Self> {
        let surroundings = [
            ("SAVANNAH_AGENT", agent.id()),
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "ghostty"),
            ("TERM_PROGRAM_VERSION", "1.4.0"),
        ];
        let program = Program::start(&["--agent"], &surroundings, &places.folder, size, waker)?;

        let none = std::ptr::null;
        let heard = Box::new(Heard {
            out: RefCell::default(),
            copied: RefCell::default(),
            held: Cell::new(None),
            size: Cell::new(size),
            dark: Cell::new(look.dark),
        });
        let terminal = unsafe {
            let vt = made(|out| vt::ghostty_terminal_new(none(), out, size.cols, size.rows));
            let set = |option, value: *const c_void| vt::ghostty_terminal_set(vt, option, value);
            set(vt::OPT_USERDATA, pointer(&*heard));
            set(vt::OPT_WRITE_PTY, write_pty as *const c_void);
            set(vt::OPT_XTVERSION, version as *const c_void);
            set(vt::OPT_SIZE, self::size as *const c_void);
            set(vt::OPT_SCHEME, scheme as *const c_void);
            set(vt::OPT_CLIPBOARD_WRITE, copy as *const c_void);
            set(vt::OPT_HOLD, hold as *const c_void);
            set(vt::OPT_CLIPBOARD_WRITE_MOST, pointer(&LONGEST_PASTE));
            set(vt::OPT_SCROLLBACK_LINES, pointer(&10_000usize));
            // Pictures aren't drawn, so none are kept.
            set(vt::OPT_IMAGES, pointer(&0u64));
            Terminal {
                agent,
                program,
                heard,
                vt,
                state: made(|out| vt::ghostty_render_state_new(none(), out)),
                rows: made(|out| vt::ghostty_render_state_row_iterator_new(none(), out)),
                cells: made(|out| vt::ghostty_render_state_row_cells_new(none(), out)),
                keys: made(|out| vt::ghostty_key_encoder_new(none(), out)),
                key: made(|out| vt::ghostty_key_event_new(none(), out)),
                mice: made(|out| vt::ghostty_mouse_encoder_new(none(), out)),
                mouse: made(|out| vt::ghostty_mouse_event_new(none(), out)),
                gesture: made(|out| vt::ghostty_selection_gesture_new(none(), out)),
                gestures: [vt::GESTURE_PRESS, vt::GESTURE_RELEASE, vt::GESTURE_DRAG, vt::GESTURE_TICK]
                    .map(|kind| made(|out| vt::ghostty_selection_gesture_event_new(none(), out, kind))),
                look,
                focused: false,
                started: Instant::now(),
                at: (0, 0),
                held: None,
                scrolled: (0, 0),
                said: String::new(),
                all: true,
                dirty: None,
                exited: false,
            }
        };
        let mut terminal = terminal;
        terminal.paint();
        terminal.fit_library(size);
        Some(terminal)
    }

    fn get<T>(&self, data: c_int, start: T) -> Option<T> {
        given(start, |out| unsafe { vt::ghostty_terminal_get(self.vt, data, out) })
    }

    fn mode(&self, mode: u16) -> bool {
        self.get(vt::GET_MODE, vt::Mode { mode, value: false }).is_some_and(|mode| mode.value)
    }

    fn write(&self, data: &[u8]) {
        self.heard.out.borrow_mut().extend_from_slice(data);
    }

    fn touch(&mut self) {
        self.dirty.get_or_insert_with(Instant::now);
    }

    // MARK: The program

    pub fn flush(&mut self) {
        let mut out = self.heard.out.borrow_mut();
        while !out.is_empty() && !self.exited {
            match self.program.write(&out) {
                Ok(wrote @ 1..) => drop(out.drain(..wrote)),
                Err(problem) if problem.kind() == std::io::ErrorKind::WouldBlock => break,
                _ => out.clear(),
            }
        }
    }

    /// What has happened in it: what the program wrote, a part at a time, so what the user
    /// does isn't kept waiting, and whether it has ended.
    pub fn follow(&mut self) {
        self.flush();
        if let Some(part) = self.program.read().filter(|part| !part.is_empty()) {
            self.hear(&part);
        }
        if self.program.has_ended() {
            self.ended();
        }
    }

    fn hear(&mut self, part: &[u8]) {
        unsafe { vt::ghostty_terminal_vt_write(self.vt, part.as_ptr(), part.len()) };
        // A program may ask for 80 or 132 columns, and there are as many as the panel has.
        let size = self.heard.size.get();
        if self.get(vt::GET_COLUMNS, 0) != Some(size.cols) {
            self.fit_library(size);
        }
        self.touch();
    }

    /// What it said last stays until a key is pressed.
    fn ended(&mut self) {
        for part in self.program.rest() {
            self.hear(&part);
        }
        self.exited = true;
        self.hear(b"\x1b[?1049l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[0m\r\nIt has ended. Press any key to close it.");
    }

    /// Takes the program's end into its own hands.
    pub fn end(self) -> Ending {
        let Terminal { program, vt, state, rows, cells, keys, key, mice, mouse, gesture, gestures, heard, .. } = self;
        let ending = program.end();
        unsafe {
            for event in gestures {
                vt::ghostty_selection_gesture_event_free(event);
            }
            vt::ghostty_selection_gesture_free(gesture, vt);
            vt::ghostty_mouse_event_free(mouse);
            vt::ghostty_mouse_encoder_free(mice);
            vt::ghostty_key_event_free(key);
            vt::ghostty_key_encoder_free(keys);
            vt::ghostty_render_state_row_cells_free(cells);
            vt::ghostty_render_state_row_iterator_free(rows);
            vt::ghostty_render_state_free(state);
            vt::ghostty_terminal_free(vt);
        }
        drop(heard);
        ending
    }

    pub fn copied(&self) -> Option<String> {
        self.heard.copied.borrow_mut().take()
    }

    // MARK: Its look

    pub fn dress(&mut self, look: Look) {
        if self.look == look {
            return;
        }
        let turned = self.look.dark != look.dark;
        self.look = look;
        self.heard.dark.set(look.dark);
        self.paint();
        if turned && self.mode(vt::MODE_SCHEME_REPORT) {
            let report = encoded(|buf, cap, len| unsafe {
                vt::ghostty_color_scheme_report_encode(c_int::from(look.dark), buf, cap, len)
            });
            self.write(&report);
        }
    }

    fn paint(&mut self) {
        let mut palette = [Rgb::default(); 256];
        unsafe { vt::ghostty_color_palette_default(palette.as_mut_ptr()) };
        if !self.look.dark {
            for (color, light) in palette.iter_mut().zip(LIGHT) {
                *color = rgb(light);
            }
        }
        let ink = self.look.ink();
        unsafe {
            vt::ghostty_terminal_set(self.vt, vt::OPT_FOREGROUND, pointer(&ink));
            vt::ghostty_terminal_set(self.vt, vt::OPT_CURSOR, pointer(&ink));
            vt::ghostty_terminal_set(self.vt, vt::OPT_BACKGROUND, pointer(&self.look.panel));
            vt::ghostty_terminal_set(self.vt, vt::OPT_PALETTE, palette.as_ptr().cast());
        }
        self.redraw();
    }

    pub fn redraw(&mut self) {
        self.all = true;
        self.said.clear();
        self.touch();
    }

    pub fn fit(&mut self, size: Size) {
        if self.heard.size.get() == size {
            return;
        }
        self.heard.size.set(size);
        self.program.fit(size);
        self.fit_library(size);
        self.redraw();
    }

    fn fit_library(&mut self, size: Size) {
        let mouse = vt::MouseSize {
            size: size_of::<vt::MouseSize>(),
            screen_width: u32::from(size.cols) * size.width,
            screen_height: u32::from(size.rows) * size.height,
            cell_width: size.width,
            cell_height: size.height,
            padding: [0; 4],
        };
        unsafe {
            vt::ghostty_terminal_resize(self.vt, size.cols, size.rows, size.width, size.height);
            vt::ghostty_mouse_encoder_setopt(self.mice, 2, pointer(&mouse));
            vt::ghostty_mouse_encoder_setopt(self.mice, 4, pointer(&true));
        }
    }

    pub fn focus(&mut self, focused: bool) {
        if self.focused == focused {
            return;
        }
        self.focused = focused;
        self.touch();
        if self.mode(vt::MODE_FOCUS) {
            let report = encoded(|buf, cap, len| unsafe { vt::ghostty_focus_encode(c_int::from(!focused), buf, cap, len) });
            self.write(&report);
        }
    }

    // MARK: What the user does

    /// Whether the terminal is done with, as its program has ended.
    pub fn press(&mut self, action: i32, mods: u16, name: Option<&str>, text: Option<&str>) -> bool {
        if self.exited {
            return action == 1;
        }
        let made = text.filter(|text| text.bytes().next().is_some_and(|byte| byte >= 0x20 && byte != 0x7f));
        if action != 0 {
            self.select(None);
            self.scroll(vt::SCROLL_BOTTOM, 0);
            // By a word, as on a Mac.
            match name {
                Some("left") if mods == ALT => return self.typed(b"\x1bb"),
                Some("right") if mods == ALT => return self.typed(b"\x1bf"),
                // As Alt+Enter, which agents take for a new line too.
                Some("enter") if mods == SHIFT && LOSES_SHIFT_ENTER => return self.typed(b"\x1b\r"),
                _ => {}
            }
        }
        let name = name.unwrap_or("");
        let plain = match name {
            "space" => 0x20,
            name => name.chars().next().filter(|first| first.len_utf8() == name.len()).map_or(0, u32::from),
        };
        let text = made.unwrap_or("");
        let used = if made.is_some() { mods & SHIFT } else { 0 };
        let bytes = encoded(|buf, cap, len| unsafe {
            vt::ghostty_key_encoder_setopt_from_terminal(self.keys, self.vt);
            vt::ghostty_key_event_set_action(self.key, action);
            vt::ghostty_key_event_set_key(self.key, vt::key(name));
            vt::ghostty_key_event_set_mods(self.key, mods);
            vt::ghostty_key_event_set_consumed_mods(self.key, used);
            vt::ghostty_key_event_set_utf8(self.key, text.as_ptr(), text.len());
            vt::ghostty_key_event_set_unshifted_codepoint(self.key, plain);
            let result = vt::ghostty_key_encoder_encode(self.keys, self.key, buf, cap, len);
            vt::ghostty_key_event_set_utf8(self.key, std::ptr::null(), 0);
            result
        });
        self.typed(&bytes)
    }

    fn typed(&self, bytes: &[u8]) -> bool {
        self.write(bytes);
        false
    }

    /// What would run by itself as it is pasted isn't pasted.
    pub fn paste(&mut self, text: &str) {
        let bracketed = self.mode(vt::MODE_BRACKETED_PASTE);
        if self.exited || !(bracketed || unsafe { vt::ghostty_paste_is_safe(text.as_ptr(), text.len()) }) {
            return;
        }
        let mut data = text.as_bytes().to_vec();
        let mut out = vec![0; data.len() + 64];
        let mut len = 0;
        let result = unsafe {
            vt::ghostty_paste_encode(data.as_mut_ptr(), data.len(), bracketed, out.as_mut_ptr(), out.len(), &mut len)
        };
        if result == OK {
            self.select(None);
            self.scroll(vt::SCROLL_BOTTOM, 0);
            self.write(&out[..len]);
        }
    }

    pub fn clear(&mut self) {
        // What is above goes, and the program draws the rest again.
        let gone = "\x1b[3J";
        unsafe { vt::ghostty_terminal_vt_write(self.vt, gone.as_ptr(), gone.len()) };
        self.write(b"\x0c");
        self.redraw();
    }

    fn select(&mut self, selection: Option<&vt::Selection>) {
        if selection.is_none() && self.get(vt::GET_SELECTION, vt::Selection::NONE).is_none() {
            return;
        }
        let selection = selection.map_or(std::ptr::null(), pointer);
        unsafe { vt::ghostty_terminal_set(self.vt, vt::OPT_SELECTION, selection) };
        self.touch();
    }

    pub fn select_all(&mut self) {
        let all = given(vt::Selection::NONE, |out| unsafe { vt::ghostty_terminal_select_all(self.vt, out.cast()) });
        self.select(all.as_ref());
    }

    fn words(&self, selection: *const vt::Selection) -> Option<String> {
        let format = vt::Format { size: size_of::<vt::Format>(), emit: 0, unwrap: true, trim: true, selection };
        let (mut text, mut len) = (std::ptr::null_mut(), 0);
        unsafe {
            let got = vt::ghostty_terminal_selection_format_alloc(self.vt, std::ptr::null(), format, &mut text, &mut len);
            if got != OK || text.is_null() {
                return None;
            }
            let words = String::from_utf8_lossy(std::slice::from_raw_parts(text, len)).into_owned();
            vt::ghostty_free(std::ptr::null(), text, len);
            (!words.is_empty()).then_some(words)
        }
    }

    pub fn selected(&self) -> Option<String> {
        self.words(std::ptr::null())
    }

    fn scroll(&mut self, tag: c_int, delta: isize) {
        unsafe { vt::ghostty_terminal_scroll_viewport(self.vt, vt::Scroll { tag, delta, rest: 0 }) };
        self.touch();
    }

    /// The cell under the pointer, or the nearest.
    fn cell(&self) -> vt::Coordinate {
        let size = self.heard.size.get();
        let at = |at: i32, cell: u32, count: u16| (at.max(0) as u32 / cell).min(u32::from(count) - 1);
        vt::Coordinate { x: at(self.at.0, size.width, size.cols) as u16, y: at(self.at.1, size.height, size.rows) }
    }

    fn grid(&self) -> Option<vt::GridRef> {
        let point = vt::Point { tag: vt::VIEWPORT, gap: 0, at: self.cell(), rest: 0 };
        given(vt::GridRef::NONE, |out| unsafe { vt::ghostty_terminal_grid_ref(self.vt, point, out.cast()) })
    }

    /// The web page that the words under the pointer lead to.
    fn page(&self) -> Option<String> {
        const ENDS: [char; 16] = [' ', '\t', '\'', '"', '`', '|', '│', '<', '>', '(', ')', '[', ']', '{', '}', '\0'];
        let at = self.grid()?;
        let mut link = [0u8; 4096];
        let mut len = 0;
        let marked = unsafe { vt::ghostty_grid_ref_hyperlink_uri(&at, link.as_mut_ptr(), link.len(), &mut len) } == OK;
        let words = if marked && len > 0 {
            String::from_utf8_lossy(&link[..len]).into_owned()
        } else {
            let ends = ENDS.map(u32::from);
            let options = vt::WordOptions { size: size_of::<vt::WordOptions>(), at, ends: ends.as_ptr(), ends_len: ends.len() };
            let word =
                given(vt::Selection::NONE, |out| unsafe { vt::ghostty_terminal_select_word(self.vt, &options, out.cast()) })?;
            self.words(&word)?
        };
        web_page(&words)
    }

    fn tracked(&self, mods: u16) -> bool {
        mods & SHIFT == 0 && !self.exited && self.get(vt::GET_MOUSE_TRACKING, false) == Some(true)
    }

    fn tell_mouse(&self, action: c_int, button: Option<c_int>, mods: u16, pressed: bool) {
        // The encoder ends the program at a cell past the 65,535th, as far outside as that is.
        let size = self.heard.size.get();
        let near = |at: i32, cell: u32| i64::from(at).min(i64::from(cell) * 65_535) as f32;
        let at = vt::MousePosition { x: near(self.at.0, size.width), y: near(self.at.1, size.height) };
        let bytes = encoded(|buf, cap, len| unsafe {
            vt::ghostty_mouse_encoder_setopt_from_terminal(self.mice, self.vt);
            vt::ghostty_mouse_encoder_setopt(self.mice, 3, pointer(&pressed));
            vt::ghostty_mouse_event_set_action(self.mouse, action);
            match button {
                Some(button) => vt::ghostty_mouse_event_set_button(self.mouse, button),
                None => vt::ghostty_mouse_event_clear_button(self.mouse),
            }
            vt::ghostty_mouse_event_set_mods(self.mouse, mods);
            vt::ghostty_mouse_event_set_position(self.mouse, at);
            vt::ghostty_mouse_encoder_encode(self.mice, self.mouse, buf, cap, len)
        });
        self.write(&bytes);
    }

    /// Moves the end of what is being marked, and says how far above or below the pointer is.
    fn gesture(&mut self, kind: c_int) -> bool {
        let size = self.heard.size.get();
        let geometry = vt::Geometry {
            columns: u32::from(size.cols),
            cell_width: size.width,
            padding_left: 0,
            screen_height: u32::from(size.rows) * size.height,
        };
        let position = vt::Position { x: f64::from(self.at.0), y: f64::from(self.at.1) };
        let (event, grid, cell) = (self.gestures[kind as usize], self.grid(), self.cell());
        let now = self.started.elapsed().as_nanos() as u64;
        let mut selection = vt::Selection::NONE;
        let got = unsafe {
            let set = |option, value| vt::ghostty_selection_gesture_event_set(event, option, value);
            if kind == vt::GESTURE_TICK {
                set(vt::GESTURE_VIEWPORT, pointer(&cell));
            } else {
                set(vt::GESTURE_REF, grid.as_ref().map_or(std::ptr::null(), pointer));
            }
            if kind != vt::GESTURE_RELEASE {
                set(vt::GESTURE_POSITION, pointer(&position));
            }
            if kind == vt::GESTURE_PRESS {
                set(vt::GESTURE_DISTANCE, pointer(&f64::from(size.width)));
                set(vt::GESTURE_TIME, pointer(&now));
                set(vt::GESTURE_INTERVAL, pointer(&500_000_000u64));
            } else if kind != vt::GESTURE_RELEASE {
                set(vt::GESTURE_GEOMETRY, pointer(&geometry));
            }
            vt::ghostty_selection_gesture_event(self.gesture, self.vt, event, &mut selection) == OK
        };
        if kind != vt::GESTURE_RELEASE {
            self.select(got.then_some(&selection));
        }
        got
    }

    /// Up is 1 and down is 2 while the pointer is dragged past an edge.
    pub fn dragged_past(&self) -> c_int {
        if self.held != Some((1, false)) {
            return 0;
        }
        given(0, |out| unsafe {
            vt::ghostty_selection_gesture_get(self.gesture, self.vt, vt::GESTURE_AUTOSCROLL, out)
        })
        .unwrap_or(0)
    }

    pub fn tick(&mut self) {
        match self.dragged_past() {
            1 => self.scroll(vt::SCROLL_DELTA, -1),
            2 => self.scroll(vt::SCROLL_DELTA, 1),
            _ => return,
        }
        self.gesture(vt::GESTURE_TICK);
    }

    pub fn moved(&mut self, x: i32, y: i32, mods: u16) {
        self.at = (x, y);
        match self.held {
            Some((1, false)) => {
                self.gesture(vt::GESTURE_DRAG);
            }
            Some((button, true)) => self.tell_mouse(2, Some(button), mods, true),
            Some(_) => {}
            None if self.tracked(mods) => self.tell_mouse(2, None, mods, false),
            None => {}
        }
    }

    /// The page to open, for a click on a link with Ctrl held.
    pub fn button(&mut self, down: bool, button: i32, mods: u16) -> Option<String> {
        if !down {
            match self.held.take() {
                Some((held, true)) if held == button => self.tell_mouse(1, Some(button), mods, false),
                Some((1, false)) if button == 1 => {
                    self.gesture(vt::GESTURE_RELEASE);
                }
                other => self.held = other,
            }
            return None;
        }
        if button == 1 && mods & CTRL != 0
            && let Some(page) = self.page()
        {
            return Some(page);
        }
        let tracked = self.tracked(mods);
        self.held = Some((button, tracked));
        if tracked {
            self.select(None);
            self.tell_mouse(0, Some(button), mods, true);
        } else if button == 1 {
            self.gesture(vt::GESTURE_PRESS);
        }
        None
    }

    pub fn wheel(&mut self, x: i32, y: i32, mods: u16) {
        let (x, y) = (lines(&mut self.scrolled.0, x), lines(&mut self.scrolled.1, y));
        if self.tracked(mods) {
            for (count, up, down) in [(y, 4, 5), (x, 6, 7)] {
                for _ in 0..count.abs() {
                    self.tell_mouse(0, Some(if count > 0 { up } else { down }), mods, false);
                }
            }
        } else if self.get(vt::GET_SCREEN, 0) == Some(1) {
            if self.mode(vt::MODE_ALT_SCROLL) {
                for _ in 0..y.abs() {
                    self.press(1, 0, Some(if y > 0 { "up" } else { "down" }), None);
                }
            }
        } else if y != 0 {
            self.scroll(vt::SCROLL_DELTA, -(y as isize));
        }
    }

    // MARK: What the browser draws

    /// Whether it is in the middle of something. Not for long, or it could look as if it hangs.
    pub fn is_held(&self) -> bool {
        self.heard.held.get().is_some_and(|since| since.elapsed() < Duration::from_millis(150))
    }

    /// The lines that are new since the last time, one of `row Y RUN...` each, where a
    /// run is `COLUMN:CELLS:COLOUR:BEHIND:LOOK:TEXT`, and then where the cursor is.
    pub fn frame(&mut self) -> String {
        self.dirty = None;
        let mut out = String::new();
        let size = self.heard.size.get();
        unsafe { vt::ghostty_render_state_update(self.state, self.vt) };
        let dirty = given(0, |to| unsafe { vt::ghostty_render_state_get(self.state, vt::STATE_DIRTY, to) }).unwrap_or(2);
        let all = std::mem::take(&mut self.all) || dirty == 2;
        if all {
            let _ = writeln!(out, "grid {} {}", size.cols, size.rows);
        }
        let mut rows = self.rows;
        let have = unsafe { vt::ghostty_render_state_get(self.state, vt::STATE_ROWS, (&raw mut rows).cast()) } == OK;
        let mut y = 0;
        while have && (all || dirty != 0) && y < size.rows && unsafe { vt::ghostty_render_state_row_iterator_next(rows) } {
            let fresh = given(false, |to| unsafe { vt::ghostty_render_state_row_get(rows, 1, to) }).unwrap_or(true);
            if all || fresh {
                self.row(rows, y, &mut out);
            }
            y += 1;
        }
        let cursor = vt::Cursor {
            size: size_of::<vt::Cursor>(),
            has: false,
            x: 0,
            y: 0,
            wide_tail: false,
            visible: false,
            blinking: false,
            password: false,
            style: 0,
        };
        let cursor = given(cursor, |to| unsafe { vt::ghostty_render_state_get(self.state, vt::STATE_CURSOR, to) });
        let mut said = String::new();
        if let Some(cursor) = cursor.filter(|cursor| cursor.has) {
            let style = match (cursor.visible, self.focused) {
                (false, _) => 4,
                (true, false) => 3,
                (true, true) => cursor.style.clamp(0, 3),
            };
            let x = cursor.x - u16::from(cursor.wide_tail && cursor.x > 0);
            let _ = writeln!(said, "at {x} {} {style}", cursor.y);
        } else {
            // It is below what the user looks back at.
            said.push_str("at 0 0 4\n");
        }
        let shape = match self.get(vt::GET_MOUSE_SHAPE, 0) {
            _ if self.tracked(0) => 0,
            Some(3) => 2,
            Some(8) => 1,
            _ => 0,
        };
        let _ = writeln!(said, "cursor {shape}");
        if said != self.said {
            out.push_str(&said);
            self.said = said;
        }
        unsafe { vt::ghostty_render_state_clean(self.state) };
        if !out.is_empty() {
            out.push_str("frame\n");
        }
        out
    }

    fn row(&self, rows: Handle, y: u16, out: &mut String) {
        let marked = vt::RowSelection { size: size_of::<vt::RowSelection>(), start: 0, end: 0 };
        let marked = given(marked, |to| unsafe { vt::ghostty_render_state_row_get(rows, vt::ROW_SELECTION, to) });
        let mut cells = self.cells;
        if unsafe { vt::ghostty_render_state_row_get(rows, vt::ROW_CELLS, (&raw mut cells).cast()) } != OK {
            return;
        }
        let (ink, panel) = (self.look.ink(), self.look.panel);
        let mut runs: Vec<Run> = Vec::new();
        let mut x = 0u16;
        while unsafe { vt::ghostty_render_state_row_cells_next(cells) } {
            let column = x;
            x += 1;
            let get = |data, to| unsafe { vt::ghostty_render_state_row_cells_get(cells, data, to) };
            let raw = given(0u64, |to| get(vt::CELL_RAW, to)).unwrap_or(0);
            let wide = given(0, |to| unsafe { vt::ghostty_cell_get(raw, vt::RAW_WIDE, to) }).unwrap_or(0);
            if wide == 2 {
                continue;
            }
            let mut letters = [0u8; 128];
            let mut text = vt::Buffer { ptr: letters.as_mut_ptr(), cap: letters.len(), len: 0 };
            let has = get(vt::CELL_TEXT, (&raw mut text).cast()) == OK;
            let mut len = if has { text.len.min(letters.len()) } else { 0 };
            if !has && let Some(letter) = given(0, |to| unsafe { vt::ghostty_cell_get(raw, vt::RAW_LETTER, to) }).and_then(char::from_u32) {
                // Its accents are more than there is room for, so it goes without them.
                len = letter.encode_utf8(&mut letters).len();
            }
            let text = std::str::from_utf8(&letters[..len]).unwrap_or("");

            let style = vt::StyleColor { tag: 0, value: 0 };
            let style = vt::Style {
                size: size_of::<vt::Style>(),
                fg: style,
                bg: style,
                under: style,
                bold: false,
                italic: false,
                faint: false,
                blink: false,
                inverse: false,
                invisible: false,
                strike: false,
                over: false,
                underline: 0,
            };
            let style = given(style, |to| get(vt::CELL_STYLE, to)).unwrap_or(style);
            let mut color = given(Rgb::default(), |to| get(vt::CELL_FG, to)).unwrap_or(ink);
            let mut behind = given(Rgb::default(), |to| get(vt::CELL_BG, to));
            if style.inverse {
                (color, behind) = (behind.unwrap_or(panel), Some(color));
            }
            if style.faint {
                color = mix(color, behind.unwrap_or(panel), 0.55);
            }
            if marked.as_ref().is_some_and(|marked| (marked.start..=marked.end).contains(&column)) {
                behind = Some(mix(rgb(0x3b82f6), behind.unwrap_or(panel), 0.38));
            }
            let look = u8::from(style.bold)
                | u8::from(style.italic) << 1
                | u8::from(style.strike) << 2
                | (style.underline.clamp(0, 5) as u8) << 3;
            let text = if style.invisible || text.is_empty() || text.chars().any(char::is_control) { " " } else { text };
            // A letter of its own shape or width is put in its place by itself.
            let alone = wide == 1 || text.chars().nth(1).is_some();
            let cell = Run { column, cells: 1 + u16::from(wide == 1), color, behind, look, alone, text: text.to_owned() };
            match runs.last_mut() {
                Some(last) if last.takes(&cell) => {
                    last.cells += 1;
                    last.text.push_str(text);
                }
                _ => runs.push(cell),
            }
        }
        let _ = write!(out, "row {y}");
        for run in &runs {
            let (cells, shown) = run.shown();
            if shown.is_empty() {
                continue;
            }
            let Rgb { r, g, b } = run.color;
            let _ = write!(out, " {}:{}:{r:02x}{g:02x}{b:02x}:", run.column, cells);
            match run.behind {
                Some(Rgb { r, g, b }) => drop(write!(out, "{r:02x}{g:02x}{b:02x}")),
                None => out.push('-'),
            }
            let _ = write!(out, ":{}:{}", run.look, hex(shown));
        }
        out.push('\n');
    }
}

/// Whole lines, of the hundredths that were kept and those that came. The rest is kept for the next.
fn lines(kept: &mut i32, more: i32) -> i32 {
    if more != 0 && (*kept < 0) != (more < 0) {
        *kept = 0;
    }
    *kept += more;
    let lines = *kept / 100;
    *kept %= 100;
    lines.clamp(-200, 200)
}

struct Run {
    column: u16,
    cells: u16,
    color: Rgb,
    behind: Option<Rgb>,
    look: u8,
    alone: bool,
    text: String,
}

impl Run {
    /// Without the blanks at its end, which nothing is drawn in. The cells go with
    /// them: the browser sets a letter on every cell only when there is one for each.
    fn shown(&self) -> (u16, &str) {
        if self.behind.is_some() || self.look >> 2 != 0 {
            return (self.cells, &self.text);
        }
        let shown = self.text.trim_end_matches(' ');
        (self.cells - (self.text.len() - shown.len()) as u16, shown)
    }

    fn takes(&self, next: &Run) -> bool {
        let alike = self.behind == next.behind && self.look == next.look;
        // The colour of nothing doesn't matter.
        !self.alone && !next.alone && alike && (self.color == next.color || (next.text == " " && next.look >> 2 == 0))
    }
}

/// An address to open, without what only stands around it. Only a web page's.
fn web_page(words: &str) -> Option<String> {
    let start = ["https://", "http://"].iter().filter_map(|scheme| words.find(scheme)).min()?;
    let page = words.get(start..)?.trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_']);
    let right = page.len() < 4096 && page.split_once("://")?.1.starts_with(|first: char| first.is_alphanumeric());
    (right && !page.chars().any(|c| c.is_control() || c.is_whitespace())).then(|| page.to_owned())
}

/// What an encoder makes, however long that is.
fn encoded(encode: impl Fn(*mut u8, usize, *mut usize) -> vt::Result) -> Vec<u8> {
    let mut out = vec![0; 256];
    let mut len = 0;
    let mut result = encode(out.as_mut_ptr(), out.len(), &mut len);
    if result == -3 && len <= 1 << 20 {
        out.resize(len, 0);
        result = encode(out.as_mut_ptr(), out.len(), &mut len);
    }
    out.truncate(if result == OK { len } else { 0 });
    out
}

#[cfg(test)]
mod laws;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_open() {
        assert_eq!(web_page("see:https://a.example/x?y=1."), Some("https://a.example/x?y=1".into()));
        assert_eq!(web_page("http://127.0.0.1:80/"), Some("http://127.0.0.1:80/".into()));
        for words in ["file:///etc/passwd", "ardia://settings", "javascript:x", "https://", "https:// a", "word"] {
            assert_eq!(web_page(words), None, "{words}");
        }
    }

    #[test]
    fn a_run_loses_its_blank_end_and_the_cells_of_it() {
        let run = |text: &str, cells| Run {
            column: 0,
            cells,
            color: rgb(0),
            behind: None,
            look: 0,
            alone: cells == 2,
            text: text.to_owned(),
        };
        assert_eq!(run("C:\\files>   ", 12).shown(), (9, "C:\\files>"));
        assert_eq!(run("a b", 3).shown(), (3, "a b"));
        assert_eq!(run("   ", 3).shown(), (0, ""));
        assert_eq!(run("界", 2).shown(), (2, "界"));
        let marked = Run { behind: Some(rgb(0)), ..run("a  ", 3) };
        assert_eq!(marked.shown(), (3, "a  "));
    }

    #[test]
    fn a_faint_colour_is_between_the_two() {
        assert_eq!(mix(rgb(0xffffff), rgb(0), 0.5), rgb(0x808080));
    }

    #[test]
    fn an_address_in_an_address_isnt_the_one_that_opens() {
        for page in ["http://web.archive.org/web/2020/https://a.example/x", "https://a.example/?to=http://b.example/x"] {
            assert_eq!(web_page(&format!("see {page}")).as_deref(), Some(page));
        }
    }

    #[test]
    fn a_wheel_turned_sideways_forgets_nothing_of_up_or_down() {
        for way in [1, -1] {
            let mut kept = 0;
            assert_eq!([50, 0, 50].map(|more| lines(&mut kept, way * more)), [0, 0, way]);
            assert_eq!([60, -60, -40].map(|more| lines(&mut kept, way * more)), [0, 0, -way], "it turns at once");
        }
    }
}
