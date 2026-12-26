//! What is true of a terminal whatever a program writes and whatever the user does.
//! Nothing here goes by the clock, and what looks like chance is the same every time:
//! a failure says which turn it was.

use super::*;
use crate::link::tests::Chance;

/// The screen as the browser has it, from nothing but what it was told.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    size: (u16, u16),
    rows: Vec<Option<String>>,
    cursor: String,
    pointer: String,
}

fn unhex(digits: &str) -> String {
    let bytes = digits.as_bytes().chunks(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap());
    String::from_utf8(bytes.collect()).expect("the letters are UTF-8")
}

impl Shown {
    /// Follows a frame, and holds each line of it to the laws.
    fn follow(&mut self, frame: &str) {
        assert!(frame.is_empty() || frame.ends_with("frame\n"), "it has no end");
        for line in frame.lines() {
            // The browser reads no longer ones.
            assert!(line.len() < 4 << 20, "a line of {}", line.len());
            let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
            let numbers = || rest.split(' ').map(|word| word.parse::<u16>().unwrap()).collect::<Vec<_>>();
            match name {
                "grid" => {
                    self.size = (numbers()[0], numbers()[1]);
                    self.rows = vec![None; self.size.1.into()];
                }
                "row" => {
                    let (y, runs) = rest.split_once(' ').unwrap_or((rest, ""));
                    let row = self.rows.get_mut(y.parse::<usize>().unwrap()).expect("the row is in the grid");
                    runs.split(' ').filter(|run| !run.is_empty()).fold(0, |end, run| self.size.0.min(is_run(run, end, self.size.0)));
                    *row = Some(runs.to_owned());
                }
                "at" => {
                    let at = numbers();
                    assert!(at[0] < self.size.0 && at[1] < self.size.1 && at[2] <= 4, "the cursor is in the grid: {line}, {:?}", self.size);
                    self.cursor = line.to_owned();
                }
                "cursor" => self.pointer = line.to_owned(),
                "frame" => {}
                _ => panic!("the browser doesn't know {line}"),
            }
        }
        assert!(self.rows.iter().all(Option::is_some), "a row was never said");
    }
}

/// Where the run ends. It begins no sooner than the one before ends.
fn is_run(run: &str, from: u16, cols: u16) -> u16 {
    let parts: Vec<&str> = run.split(':').collect();
    let (column, cells, text) = (parts[0].parse::<u16>().unwrap(), parts[1].parse::<u16>().unwrap(), unhex(parts[5]));
    assert!(column >= from && cells >= 1 && column + cells <= cols, "a run is out of its place: {run} from {from} of {cols}");
    assert!(!text.is_empty() && !text.chars().any(char::is_control), "{text:?}");
    // A letter stands on every cell, or a single one of its own shape on one or two.
    assert!(cells <= 2 || text.chars().count() == usize::from(cells), "{cells} cells for {text:?}");
    column + cells
}

fn sized(cols: u16, rows: u16) -> Size {
    Size { cols, rows, width: 8, height: 17 }
}

fn data(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("savannah-laws-{name}-{}", std::process::id()))
}

/// A terminal whose program is never listened to: only what a test writes is in it.
fn terminal(name: &str, size: Size) -> Terminal {
    let places = Places::of(&data(name));
    std::fs::create_dir_all(&places.folder).unwrap();
    let events = crate::system::Events::new().unwrap();
    Terminal::new(Agent::Claude, &places, size, Look::new(true, 0x1e1e20), events.waker()).unwrap()
}

/// Its folder goes last: the program runs in it, and Windows keeps a folder that something runs in.
fn close(name: &str, terminal: Terminal) {
    let mut ending = terminal.end();
    while !ending.over(true) {
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(ending);
    let mut turns = 0;
    while let Err(error) = std::fs::remove_dir_all(data(name)) {
        turns += 1;
        assert!(turns < 2000, "the folder of {name} is still in use: {error}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// All that is on the screen, said anew.
fn whole(terminal: &mut Terminal) -> Shown {
    let mut shown = Shown::default();
    terminal.redraw();
    shown.follow(&terminal.frame());
    shown
}

/// What holds after anything at all. What was said a little at a time is what is there.
fn hold(terminal: &mut Terminal, shown: &mut Shown) {
    shown.follow(&terminal.frame());
    assert_eq!(*shown, whole(terminal), "what was said bit by bit isn't what is there");
    let size = terminal.heard.size.get();
    assert_eq!(shown.size, (size.cols, size.rows));
}

const WRITTEN: [&str; 98] = [
    "a", "word ", "ő", "e\u{301}", "界", "界界界", "🦁", "👩‍👩‍👧‍👦", "🇭🇺", "\u{200b}", "\u{fe0f}", "\u{301}", "│─┼", "\u{e0b0}", "\u{10ffff}",
    "\r", "\n", "\r\n", "\t", "\x08", "\x0b", "\x0e", "\x0f", "\x7f", "\x18", "\x1b", "\x1bc", "\x1bD", "\x1bE", "\x1bH", "\x1bM", "\x1b7", "\x1b8", "\x1b(0", "\x1b(B", "\x1b#8",
    "\x1b[H", "\x1b[999;999H", "\x1b[0;0H", "\x1b[99999999999999999999A", "\x1b[65535B", "\x1b[4294967295C", "\x1b[2D", "\x1b[J", "\x1b[1J", "\x1b[2J", "\x1b[3J", "\x1b[K",
    "\x1b[1K", "\x1b[65535@", "\x1b[2P", "\x1b[65535L", "\x1b[2M", "\x1b[65535S", "\x1b[3T", "\x1b[2X", "\x1b[65535b", "\x1b[2r", "\x1b[2;3r", "\x1b[r", "\x1b[2;3s", "\x1b[4h", "\x1b[4l",
    "\x1b[?6h", "\x1b[?6l", "\x1b[?7l", "\x1b[?7h", "\x1b[?25l", "\x1b[?25h", "\x1b[?40h\x1b[?3h", "\x1b[?3l", "\x1b[?69h", "\x1b[?69l", "\x1b[?1049h", "\x1b[?1049l", "\x1b[?47h", "\x1b[?2027h", "\x1b[?2026h", "\x1b[?2026l",
    "\x1b[?1000h", "\x1b[?1003h\x1b[?1006h", "\x1b[?1003l", "\x1b[?1004h", "\x1b[?2004h", "\x1b[?2031h", "\x1b[>31u",
    "\x1b[m", "\x1b[1;3;4:3;9m", "\x1b[7;2;8m", "\x1b[38;5;300;48;2;999;1;2m", "\x1b[4 q", "\x1b[6n\x1b[c\x1b[>q\x1b[14t", "\x1b[8;500;500t",
    "\x1b]8;;http://a.example/x\x1b\\l\x1b]8;;\x07", "\x1b]52;c;xZE=\x07", "\x1b]4;1;?\x07\x1b]11;?\x07", "\x1b]22;pointer\x07", "\x1bP+q544e\x1b\\\x1b_Ga=T,f=24,s=1,v=1;AAAA\x1b\\",
];

/// What a program may write: words of its trade, parts of them, and any bytes.
fn written(chance: &mut Chance) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..=chance.below(12) {
        let word = WRITTEN[chance.below(WRITTEN.len())].as_bytes();
        match chance.below(12) {
            0 => out.extend(&word[..chance.below(word.len() + 1)]),
            1 => out.extend((0..chance.below(8)).map(|_| chance.below(256) as u8)),
            _ => out.extend(word),
        }
    }
    out
}

fn any_size(chance: &mut Chance) -> Size {
    let most = [2, 6, 30, 300][chance.below(4)];
    let (width, height) = (1 + chance.below(30) as u32, 1 + chance.below(60) as u32);
    Size { cols: 1 + chance.below(most) as u16, rows: 1 + chance.below(most.min(80)) as u16, width, height }
}

/// Anything the browser may tell of the user.
fn used(terminal: &mut Terminal, chance: &mut Chance) {
    let mods = [0, SHIFT, CTRL, ALT][chance.below(4)];
    let mut far = || [0, 5, 40, 400, 100_000, -100_000, chance.below(2000) as i32][chance.below(7)];
    let (x, y) = (far(), far());
    let button = 1 + chance.below(3) as i32;
    match chance.below(14) {
        0 | 1 => terminal.fit(any_size(chance)),
        2 | 3 => terminal.moved(x, y, mods),
        4 | 5 => drop(terminal.button(true, button, mods)),
        6 => drop(terminal.button(false, button, mods)),
        7 => terminal.wheel(x, y, mods),
        8 => {
            let name = ["a", "enter", "up", "f5", "space", "nothing", "é"][chance.below(7)];
            terminal.press(chance.below(3) as i32, mods, (mods != ALT).then_some(name), (y > 0).then_some("é"));
        }
        9 => terminal.paste("a\u{1b}[201~b"),
        10 => terminal.select_all(),
        11 => terminal.clear(),
        12 => terminal.tick(),
        _ => {
            terminal.focus(x > 0);
            terminal.dress(Look::new(y > 0, chance.below(1 << 24) as u32));
        }
    }
    terminal.selected();
    terminal.copied();
}

fn walk(seed: u64, turns: usize) {
    let mut chance = Chance(seed);
    let (mut terminal, mut shown) = (terminal(&format!("walk-{seed}"), sized(80, 24)), Shown::default());
    for turn in 0..turns {
        let before = format!("{chance:?}");
        let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match chance.below(3) {
                0 => used(&mut terminal, &mut chance),
                _ => terminal.hear(&written(&mut chance)),
            }
            if chance.below(2) == 0 {
                hold(&mut terminal, &mut shown);
            }
        }));
        assert!(went.is_ok(), "seed {seed}, turn {turn}, from {before}");
    }
    close(&format!("walk-{seed}"), terminal);
}

#[test]
fn whatever_is_written_and_done_the_screen_keeps_its_laws() {
    walk(1, 4_000);
}

#[test]
fn and_does_so_for_another_beginning() {
    walk(2, 4_000);
}

/// Every three of the words that move things, on the smallest screens there are.
#[test]
fn the_smallest_screens_keep_the_laws() {
    const MOVES: [&str; 13] = [
        "a", "界", "e\u{301}", "\r\n", "\t", "\x1b[999;999H", "\x1b[65535@", "\x1b[65535S", "\x1bM", "\x1b[?7l", "\x1b[?1049h", "\x1b[?69h\x1b[1;2s", "\x1b[2J",
    ];
    let (mut terminal, mut shown) = (terminal("small", sized(1, 1)), Shown::default());
    for (cols, rows) in [(1, 1), (2, 1), (1, 2), (3, 2)] {
        for n in 0..MOVES.len().pow(3) {
            let words = [n / 169, n / 13 % 13, n % 13].map(|word| MOVES[word]).concat();
            terminal.fit(sized(cols, rows));
            terminal.hear(b"\x1bc");
            terminal.hear(words.as_bytes());
            shown.follow(&terminal.frame());
            // And after it got smaller or bigger.
            terminal.fit(sized(rows, cols));
            shown.follow(&terminal.frame());
        }
        hold(&mut terminal, &mut shown);
    }
    close("small", terminal);
}

#[test]
fn what_is_written_means_the_same_in_whatever_parts_it_comes() {
    let mut chance = Chance(3);
    let (mut one, mut other) = (terminal("one", sized(40, 12)), terminal("other", sized(40, 12)));
    for turn in 0..1_500 {
        let data = written(&mut chance);
        // How wide the screen is is only looked at after each part.
        if String::from_utf8_lossy(&data).contains("[?40h") {
            continue;
        }
        one.hear(&data);
        let mut rest = &data[..];
        while !rest.is_empty() {
            let (part, after) = rest.split_at(1 + chance.below(rest.len().min(5)));
            other.hear(part);
            rest = after;
        }
        assert_eq!(whole(&mut one), whole(&mut other), "turn {turn}: {:?}", String::from_utf8_lossy(&data));
        assert_eq!(one.heard.out.take(), other.heard.out.take(), "turn {turn}: {:?}", String::from_utf8_lossy(&data));
        assert_eq!(one.copied(), other.copied(), "turn {turn}");
    }
    close("one", one);
    close("other", other);
}

#[test]
fn what_is_above_the_screen_has_an_end() {
    let mut terminal = terminal("above", sized(80, 24));
    let lines = "some words of a line\r\n".repeat(5_000);
    for _ in 0..12 {
        terminal.hear(lines.as_bytes());
        // A page of it more, as Ghostty lets go of whole pages.
        let above = terminal.get(vt::GET_SCROLLBACK, 0usize).unwrap();
        assert!(above <= 11_000, "{above} lines are kept");
    }
    close("above", terminal);
}

#[test]
fn a_program_doesnt_choose_how_wide_the_screen_is() {
    let (mut terminal, mut shown) = (terminal("wide", sized(40, 3)), Shown::default());
    for wide in ["\x1b[?40h\x1b[?3h", "\x1b[?3l", "\x1b[8;50;200t"] {
        terminal.hear(format!("{wide}{}", "a".repeat(100)).as_bytes());
        hold(&mut terminal, &mut shown);
    }
    close("wide", terminal);
}

#[test]
fn the_cursor_isnt_drawn_over_what_is_above() {
    let (mut terminal, mut shown) = (terminal("cursor", sized(20, 3)), Shown::default());
    terminal.focus(true);
    terminal.hear(b"1\r\n2\r\n3\r\n4\r\n5");
    shown.follow(&terminal.frame());
    assert_eq!(shown.cursor, "at 1 2 1");
    terminal.wheel(0, 200, 0);
    shown.follow(&terminal.frame());
    assert_eq!(shown.cursor, "at 0 0 4", "it is out of sight");
    terminal.wheel(0, -200, 0);
    shown.follow(&terminal.frame());
    assert_eq!(shown.cursor, "at 1 2 1");
    close("cursor", terminal);
}

/// As far away as link.rs lets it be, where the smallest cells number more than Ghostty counts to.
#[test]
fn a_button_let_go_far_away_is_told_at_the_edge() {
    let mut terminal = terminal("far", Size { cols: 20, rows: 5, width: 1, height: 1 });
    terminal.hear(b"\x1b[?1003h\x1b[?1006h");
    terminal.moved(3, 3, 0);
    terminal.button(true, 1, 0);
    terminal.moved(1_000_000, 1_000_000, 0);
    terminal.moved(-1_000_000, -1_000_000, 0);
    terminal.button(false, 1, 0);
    let told = String::from_utf8(terminal.heard.out.take()).unwrap();
    assert_eq!(told, "\x1b[<35;4;4M\x1b[<0;4;4M\x1b[<32;20;5M\x1b[<32;1;1M\x1b[<0;1;1m");
    close("far", terminal);
}

#[test]
fn what_a_program_asks_and_never_reads_doesnt_pile_up() {
    let mut terminal = terminal("asks", sized(80, 24));
    let asks = "\x1b[>q".repeat(16_384);
    for _ in 0..40 {
        terminal.hear(asks.as_bytes());
        assert!(terminal.heard.out.borrow().len() <= MOST_ANSWERS, "{} bytes wait", terminal.heard.out.borrow().len());
    }
    // What the user types is never left out.
    terminal.press(1, 0, Some("a"), Some("a"));
    assert_eq!(terminal.heard.out.borrow().last(), Some(&b'a'));
    close("asks", terminal);
}

#[test]
fn a_letter_stays_however_many_accents_it_has() {
    let (mut terminal, mut shown) = (terminal("accents", sized(20, 2)), Shown::default());
    for accents in [1, 62, 64, 200] {
        terminal.hear(format!("\x1bc\x1b[?2027he{}", "\u{301}".repeat(accents)).as_bytes());
        shown.follow(&terminal.frame());
        let row = shown.rows[0].clone().unwrap();
        assert!(unhex(row.rsplit(':').next().unwrap()).starts_with('e'), "{accents}: {row}");
    }
    close("accents", terminal);
}
