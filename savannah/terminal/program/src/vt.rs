//! The part of Ghostty's library (include/ghostty/vt in its source) that this uses.
//! It reads what a program writes to its terminal and knows what is on the screen.

use std::ffi::{c_int, c_void};

pub type Result = c_int;
pub const OK: Result = 0;

/// Handles, each to something the library made and only it looks into.
pub type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    pub ptr: *const u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Coordinate {
    pub x: u16,
    pub y: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub tag: c_int,
    pub gap: c_int,
    pub at: Coordinate,
    pub rest: u64,
}
pub const VIEWPORT: c_int = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GridRef {
    pub size: usize,
    pub node: Handle,
    pub x: u16,
    pub y: u16,
}

impl GridRef {
    pub const NONE: Self = GridRef { size: size_of::<Self>(), node: std::ptr::null_mut(), x: 0, y: 0 };
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Selection {
    pub size: usize,
    pub start: GridRef,
    pub end: GridRef,
    pub rectangle: bool,
}

impl Selection {
    pub const NONE: Self =
        Selection { size: size_of::<Self>(), start: GridRef::NONE, end: GridRef::NONE, rectangle: false };
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Geometry {
    pub columns: u32,
    pub cell_width: u32,
    pub padding_left: u32,
    pub screen_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Scroll {
    pub tag: c_int,
    pub delta: isize,
    pub rest: u64,
}
pub const SCROLL_BOTTOM: c_int = 1;
pub const SCROLL_DELTA: c_int = 2;

#[repr(C)]
pub struct Mode {
    pub mode: u16,
    pub value: bool,
}
pub const MODE_ALT_SCROLL: u16 = 1007;
pub const MODE_FOCUS: u16 = 1004;
pub const MODE_BRACKETED_PASTE: u16 = 2004;
pub const MODE_SCHEME_REPORT: u16 = 2031;

#[repr(C)]
pub struct Cursor {
    pub size: usize,
    pub has: bool,
    pub x: u16,
    pub y: u16,
    pub wide_tail: bool,
    pub visible: bool,
    pub blinking: bool,
    pub password: bool,
    pub style: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StyleColor {
    pub tag: c_int,
    pub value: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Style {
    pub size: usize,
    pub fg: StyleColor,
    pub bg: StyleColor,
    pub under: StyleColor,
    pub bold: bool,
    pub italic: bool,
    pub faint: bool,
    pub blink: bool,
    pub inverse: bool,
    pub invisible: bool,
    pub strike: bool,
    pub over: bool,
    pub underline: c_int,
}

#[repr(C)]
pub struct Buffer {
    pub ptr: *mut u8,
    pub cap: usize,
    pub len: usize,
}

#[repr(C)]
pub struct RowSelection {
    pub size: usize,
    pub start: u16,
    pub end: u16,
}

#[repr(C)]
pub struct Format {
    pub size: usize,
    pub emit: c_int,
    pub unwrap: bool,
    pub trim: bool,
    pub selection: *const Selection,
}

#[repr(C)]
pub struct MouseSize {
    pub size: usize,
    pub screen_width: u32,
    pub screen_height: u32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub padding: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MousePosition {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ReportSize {
    pub rows: u16,
    pub columns: u16,
    pub cell_width: u32,
    pub cell_height: u32,
}

#[repr(C)]
pub struct Content {
    pub mime: Str,
    pub data: Str,
}

#[repr(C)]
pub struct WriteReply {
    pub size: usize,
    pub result: c_int,
    pub remember: bool,
}

#[repr(C)]
pub struct Write {
    pub size: usize,
    pub location: c_int,
    pub contents: *const Content,
    pub contents_len: usize,
    pub name: Str,
    pub granted: bool,
    pub can_remember: bool,
    pub ctx: *const c_void,
    pub reply: Option<unsafe extern "C" fn(*const Write, *const WriteReply)>,
}

pub const OPT_USERDATA: c_int = 0;
pub const OPT_WRITE_PTY: c_int = 1;
pub const OPT_XTVERSION: c_int = 4;
pub const OPT_SIZE: c_int = 6;
pub const OPT_SCHEME: c_int = 7;
pub const OPT_FOREGROUND: c_int = 11;
pub const OPT_BACKGROUND: c_int = 12;
pub const OPT_CURSOR: c_int = 13;
pub const OPT_PALETTE: c_int = 14;
pub const OPT_IMAGES: c_int = 15;
pub const OPT_SELECTION: c_int = 21;
pub const OPT_CLIPBOARD_WRITE: c_int = 26;
pub const OPT_SCROLLBACK_LINES: c_int = 28;
pub const OPT_CLIPBOARD_WRITE_MOST: c_int = 39;
pub const OPT_HOLD: c_int = 41;

pub const GET_COLUMNS: c_int = 1;
pub const GET_SCREEN: c_int = 6;
pub const GET_MOUSE_TRACKING: c_int = 11;
#[cfg(test)]
pub const GET_SCROLLBACK: c_int = 15;
pub const GET_SELECTION: c_int = 31;
pub const GET_MODE: c_int = 37;
pub const GET_MOUSE_SHAPE: c_int = 41;

pub const STATE_DIRTY: c_int = 3;
pub const STATE_ROWS: c_int = 4;
pub const STATE_CURSOR: c_int = 18;
pub const ROW_CELLS: c_int = 3;
pub const ROW_SELECTION: c_int = 4;
pub const CELL_RAW: c_int = 1;
pub const CELL_STYLE: c_int = 2;
pub const CELL_BG: c_int = 5;
pub const CELL_FG: c_int = 6;
pub const CELL_TEXT: c_int = 9;
pub const RAW_LETTER: c_int = 1;
pub const RAW_WIDE: c_int = 3;

pub const GESTURE_PRESS: c_int = 0;
pub const GESTURE_RELEASE: c_int = 1;
pub const GESTURE_DRAG: c_int = 2;
pub const GESTURE_TICK: c_int = 3;
pub const GESTURE_REF: c_int = 0;
pub const GESTURE_POSITION: c_int = 1;
pub const GESTURE_DISTANCE: c_int = 2;
pub const GESTURE_TIME: c_int = 3;
pub const GESTURE_INTERVAL: c_int = 4;
pub const GESTURE_GEOMETRY: c_int = 8;
pub const GESTURE_VIEWPORT: c_int = 9;
pub const GESTURE_AUTOSCROLL: c_int = 2;

unsafe extern "C" {
    pub fn ghostty_free(allocator: *const c_void, ptr: *mut u8, len: usize);
    pub fn ghostty_terminal_new(allocator: *const c_void, terminal: *mut Handle, cols: u16, rows: u16) -> Result;
    pub fn ghostty_terminal_free(terminal: Handle);
    pub fn ghostty_terminal_resize(terminal: Handle, cols: u16, rows: u16, width: u32, height: u32) -> Result;
    pub fn ghostty_terminal_set(terminal: Handle, option: c_int, value: *const c_void) -> Result;
    pub fn ghostty_terminal_get(terminal: Handle, data: c_int, out: *mut c_void) -> Result;
    pub fn ghostty_terminal_vt_write(terminal: Handle, data: *const u8, len: usize);
    pub fn ghostty_terminal_scroll_viewport(terminal: Handle, scroll: Scroll);
    pub fn ghostty_terminal_grid_ref(terminal: Handle, point: Point, out: *mut GridRef) -> Result;
    pub fn ghostty_grid_ref_hyperlink_uri(at: *const GridRef, buf: *mut u8, cap: usize, len: *mut usize) -> Result;
    pub fn ghostty_terminal_select_all(terminal: Handle, out: *mut Selection) -> Result;
    pub fn ghostty_terminal_select_word(terminal: Handle, options: *const WordOptions, out: *mut Selection) -> Result;
    pub fn ghostty_terminal_selection_format_alloc(
        terminal: Handle, allocator: *const c_void, options: Format, out: *mut *mut u8, len: *mut usize,
    ) -> Result;

    pub fn ghostty_render_state_new(allocator: *const c_void, state: *mut Handle) -> Result;
    pub fn ghostty_render_state_free(state: Handle);
    pub fn ghostty_render_state_update(state: Handle, terminal: Handle) -> Result;
    pub fn ghostty_render_state_clean(state: Handle) -> Result;
    pub fn ghostty_render_state_get(state: Handle, data: c_int, out: *mut c_void) -> Result;
    pub fn ghostty_render_state_row_iterator_new(allocator: *const c_void, rows: *mut Handle) -> Result;
    pub fn ghostty_render_state_row_iterator_free(rows: Handle);
    pub fn ghostty_render_state_row_iterator_next(rows: Handle) -> bool;
    pub fn ghostty_render_state_row_get(rows: Handle, data: c_int, out: *mut c_void) -> Result;
    pub fn ghostty_render_state_row_cells_new(allocator: *const c_void, cells: *mut Handle) -> Result;
    pub fn ghostty_render_state_row_cells_free(cells: Handle);
    pub fn ghostty_render_state_row_cells_next(cells: Handle) -> bool;
    pub fn ghostty_render_state_row_cells_get(cells: Handle, data: c_int, out: *mut c_void) -> Result;
    pub fn ghostty_cell_get(cell: u64, data: c_int, out: *mut c_void) -> Result;

    pub fn ghostty_selection_gesture_new(allocator: *const c_void, gesture: *mut Handle) -> Result;
    pub fn ghostty_selection_gesture_free(gesture: Handle, terminal: Handle);
    pub fn ghostty_selection_gesture_get(gesture: Handle, terminal: Handle, data: c_int, out: *mut c_void) -> Result;
    pub fn ghostty_selection_gesture_event_new(allocator: *const c_void, event: *mut Handle, kind: c_int) -> Result;
    pub fn ghostty_selection_gesture_event_free(event: Handle);
    pub fn ghostty_selection_gesture_event_set(event: Handle, option: c_int, value: *const c_void) -> Result;
    pub fn ghostty_selection_gesture_event(gesture: Handle, terminal: Handle, event: Handle, out: *mut Selection) -> Result;

    pub fn ghostty_key_encoder_new(allocator: *const c_void, encoder: *mut Handle) -> Result;
    pub fn ghostty_key_encoder_free(encoder: Handle);
    pub fn ghostty_key_encoder_setopt_from_terminal(encoder: Handle, terminal: Handle);
    pub fn ghostty_key_encoder_encode(encoder: Handle, event: Handle, buf: *mut u8, cap: usize, len: *mut usize) -> Result;
    pub fn ghostty_key_event_new(allocator: *const c_void, event: *mut Handle) -> Result;
    pub fn ghostty_key_event_free(event: Handle);
    pub fn ghostty_key_event_set_action(event: Handle, action: c_int);
    pub fn ghostty_key_event_set_key(event: Handle, key: c_int);
    pub fn ghostty_key_event_set_mods(event: Handle, mods: u16);
    pub fn ghostty_key_event_set_consumed_mods(event: Handle, mods: u16);
    pub fn ghostty_key_event_set_utf8(event: Handle, text: *const u8, len: usize);
    pub fn ghostty_key_event_set_unshifted_codepoint(event: Handle, plain: u32);

    pub fn ghostty_mouse_encoder_new(allocator: *const c_void, encoder: *mut Handle) -> Result;
    pub fn ghostty_mouse_encoder_free(encoder: Handle);
    pub fn ghostty_mouse_encoder_setopt(encoder: Handle, option: c_int, value: *const c_void);
    pub fn ghostty_mouse_encoder_setopt_from_terminal(encoder: Handle, terminal: Handle);
    pub fn ghostty_mouse_encoder_encode(encoder: Handle, event: Handle, buf: *mut u8, cap: usize, len: *mut usize) -> Result;
    pub fn ghostty_mouse_event_new(allocator: *const c_void, event: *mut Handle) -> Result;
    pub fn ghostty_mouse_event_free(event: Handle);
    pub fn ghostty_mouse_event_set_action(event: Handle, action: c_int);
    pub fn ghostty_mouse_event_set_button(event: Handle, button: c_int);
    pub fn ghostty_mouse_event_clear_button(event: Handle);
    pub fn ghostty_mouse_event_set_mods(event: Handle, mods: u16);
    pub fn ghostty_mouse_event_set_position(event: Handle, at: MousePosition);

    pub fn ghostty_focus_encode(event: c_int, buf: *mut u8, cap: usize, len: *mut usize) -> Result;
    pub fn ghostty_color_scheme_report_encode(scheme: c_int, buf: *mut u8, cap: usize, len: *mut usize) -> Result;
    pub fn ghostty_color_palette_default(out: *mut Rgb);
    pub fn ghostty_paste_is_safe(data: *const u8, len: usize) -> bool;
    pub fn ghostty_paste_encode(data: *mut u8, len: usize, bracketed: bool, buf: *mut u8, cap: usize, out: *mut usize) -> Result;
}

#[repr(C)]
pub struct WordOptions {
    pub size: usize,
    pub at: GridRef,
    pub ends: *const u32,
    pub ends_len: usize,
}

/// What the library gives through a pointer, none when it has nothing to give.
pub fn given<T>(start: T, ask: impl FnOnce(*mut c_void) -> Result) -> Option<T> {
    let mut value = start;
    (ask((&raw mut value).cast()) == OK).then_some(value)
}

/// Something the library makes, which must be there.
pub fn made(make: impl FnOnce(*mut Handle) -> Result) -> Handle {
    let mut handle = std::ptr::null_mut();
    if make(&mut handle) != OK || handle.is_null() {
        std::process::exit(1);
    }
    handle
}

pub fn pointer<T>(value: &T) -> *const c_void {
    (value as *const T).cast()
}

/// GPUI's name for a key, as Ghostty's number for it. Zero is any other key, known by its text.
pub fn key(name: &str) -> c_int {
    const NAMED: [(&str, c_int); 22] = [
        ("backspace", 53), ("enter", 58), ("space", 63), ("tab", 64), ("delete", 68), ("end", 69), ("home", 71),
        ("insert", 72), ("pagedown", 73), ("pageup", 74), ("down", 75), ("left", 76), ("right", 77), ("up", 78),
        ("escape", 120), ("`", 1), ("\\", 2), ("[", 3), ("]", 4), (",", 5), ("-", 46), (".", 47),
    ];
    if let Some((_, key)) = NAMED.iter().find(|(named, _)| *named == name) {
        return *key;
    }
    match name.as_bytes() {
        [digit @ b'0'..=b'9'] => 6 + c_int::from(digit - b'0'),
        [letter @ b'a'..=b'z'] => 20 + c_int::from(letter - b'a'),
        b"=" => 16,
        b"'" => 48,
        b";" => 49,
        b"/" => 50,
        [b'f', number @ ..] => {
            let number = std::str::from_utf8(number).ok().and_then(|number| number.parse::<c_int>().ok());
            number.filter(|number| (1..=25).contains(number)).map_or(0, |number| 120 + number)
        }
        _ => 0,
    }
}
