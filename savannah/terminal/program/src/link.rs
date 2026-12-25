//! All that is said between the browser and the terminal, over two pipes only the
//! two of them hold. The browser says how big and what colour the panel is, which
//! agent was picked, and what the user pressed there. There is no message that
//! names a command, a file or an address to open or run. As this program has no
//! window, and so no clipboard, what the user pastes comes with the key they pasted it by.

/// More than a key ever makes. An input method can make a sentence.
pub const LONGEST: usize = 4096;
pub const LONGEST_PASTE: usize = 1 << 20;
pub const AGENTS: usize = 4;

#[derive(Debug, PartialEq)]
pub enum Told {
    /// In cells, and how many pixels a cell has.
    Size { cols: u16, rows: u16, width: u32, height: u32 },
    Look { dark: bool, color: u32 },
    Show(bool),
    Focus(bool),
    Pick(usize),
    Again,
    /// Ends an agent, for its session to go on later, or for good.
    Unload(usize),
    Quit(usize),
    /// `name` is GPUI's for the key, none for what an input method made.
    Key { action: i32, mods: u16, name: Option<String>, text: Option<String> },
    Paste(String),
    Copy,
    All,
    Clear,
    /// In pixels from the top left.
    Mouse { x: i32, y: i32, mods: u16 },
    Button { down: bool, button: i32, mods: u16 },
    /// In hundredths of a line.
    Wheel { x: i32, y: i32, mods: u16 },
}

/// Puts lines together again, which come in parts of any size.
#[derive(Default)]
pub struct Lines {
    line: Vec<u8>,
    /// It is longer than any that means something, and so means nothing.
    long: bool,
}

impl Lines {
    /// What the lines that end in this part mean.
    pub fn take(&mut self, part: &[u8]) -> Vec<Told> {
        let mut told = Vec::new();
        for &byte in part {
            if byte != b'\n' {
                self.long |= self.line.len() > 2 * LONGEST_PASTE + 100;
                if !self.long {
                    self.line.push(byte);
                }
                continue;
            }
            told.extend(std::str::from_utf8(&self.line).ok().filter(|_| !self.long).and_then(read));
            self.line.clear();
            self.long = false;
        }
        told
    }
}

/// What a line means. One that isn't exactly right means nothing.
pub fn read(line: &str) -> Option<Told> {
    let words: Vec<&str> = line.split(' ').collect();
    let (name, rest) = words.split_first()?;
    match (*name, rest) {
        ("key", [action, mods, key, made]) => {
            let [action, mods] = numbers(&[action, mods], [(0, 2), (0, 63)])?;
            let (name, text) = (text(key, 32)?, text(made, LONGEST)?);
            return Some(Told::Key { action, mods: mods as u16, name, text });
        }
        ("paste", [pasted]) => return Some(Told::Paste(text(pasted, LONGEST_PASTE)??)),
        _ => {}
    }
    const FAR: (i32, i32) = (-1_000_000, 1_000_000);
    const FLAG: (i32, i32) = (0, 1);
    const MODS: (i32, i32) = (0, 63);
    const AGENT: (i32, i32) = (0, AGENTS as i32 - 1);
    Some(match *name {
        "size" => {
            let [cols, rows, width, height] = numbers(rest, [(1, 1000), (1, 1000), (1, 400), (1, 400)])?;
            Told::Size { cols: cols as u16, rows: rows as u16, width: width as u32, height: height as u32 }
        }
        "look" => {
            let [dark, color] = numbers(rest, [FLAG, (0, 0xFF_FFFF)])?;
            Told::Look { dark: dark == 1, color: color as u32 }
        }
        "show" => Told::Show(numbers(rest, [FLAG])? == [1]),
        "focus" => Told::Focus(numbers(rest, [FLAG])? == [1]),
        "pick" => Told::Pick(numbers(rest, [AGENT])?[0] as usize),
        "unload" => Told::Unload(numbers(rest, [AGENT])?[0] as usize),
        "quit" => Told::Quit(numbers(rest, [AGENT])?[0] as usize),
        "again" => numbers(rest, []).map(|[]| Told::Again)?,
        "copy" => numbers(rest, []).map(|[]| Told::Copy)?,
        "all" => numbers(rest, []).map(|[]| Told::All)?,
        "clear" => numbers(rest, []).map(|[]| Told::Clear)?,
        "mouse" => {
            let [x, y, mods] = numbers(rest, [FAR, FAR, MODS])?;
            Told::Mouse { x, y, mods: mods as u16 }
        }
        "button" => {
            let [down, button, mods] = numbers(rest, [FLAG, (1, 3), MODS])?;
            Told::Button { down: down == 1, button, mods: mods as u16 }
        }
        "wheel" => {
            let [x, y, mods] = numbers(rest, [FAR, FAR, MODS])?;
            Told::Wheel { x, y, mods: mods as u16 }
        }
        _ => return None,
    })
}

fn numbers<const N: usize>(words: &[&str], ranges: [(i32, i32); N]) -> Option<[i32; N]> {
    let words: &[&str; N] = words.try_into().ok()?;
    let mut numbers = [0; N];
    for (at, (word, (least, most))) in words.iter().zip(ranges).enumerate() {
        let plain = word.len() <= 9 && word.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-');
        let number = plain.then(|| word.parse().ok()).flatten()?;
        numbers[at] = (least..=most).contains(&number).then_some(number)?;
    }
    Some(numbers)
}

/// Text comes as the numbers of its bytes, so it can't be read as anything else. "-" is none.
fn text(word: &str, longest: usize) -> Option<Option<String>> {
    if word == "-" {
        return Some(None);
    }
    let digits = word.as_bytes();
    if digits.is_empty() || !digits.len().is_multiple_of(2) || digits.len() > 2 * longest {
        return None;
    }
    let value = |digit: u8| match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.chunks_exact(2) {
        bytes.push(value(pair[0])? << 4 | value(pair[1])?);
    }
    (!bytes.contains(&0)).then(|| String::from_utf8(bytes).ok()).flatten().map(Some)
}

pub fn hex(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn takes_exactly_what_it_should_from_the_browser() {
        let key = |action, mods, name: Option<&str>, text: Option<&str>| {
            Some(Told::Key { action, mods, name: name.map(str::to_owned), text: text.map(str::to_owned) })
        };
        for (line, told) in [
            ("size 92 40 10 21", Some(Told::Size { cols: 92, rows: 40, width: 10, height: 21 })),
            ("look 1 2763832", Some(Told::Look { dark: true, color: 0x2A_2C38 })),
            ("pick 3", Some(Told::Pick(3))),
            ("again", Some(Told::Again)),
            ("unload 0", Some(Told::Unload(0))),
            ("quit 3", Some(Told::Quit(3))),
            ("key 1 1 61 41", key(1, 1, Some("a"), Some("A"))),
            ("key 0 0 656e746572 -", key(0, 0, Some("enter"), None)),
            ("key 1 0 - c591", key(1, 0, None, Some("ő"))),
            ("paste 6c730a", Some(Told::Paste("ls\n".into()))),
            ("mouse -100 2550 0", Some(Told::Mouse { x: -100, y: 2550, mods: 0 })),
        ] {
            assert_eq!(read(line), told, "{line}");
        }
    }

    #[test]
    fn anything_else_means_nothing() {
        for line in [
            "", " ", "pick", "pick 4", "pick -1", "pick 1 1", "pick 1; ls", "again 1", "unload", "unload 4", "quit",
            "quit -1", "quit 1 1", "size 0 0 2 2", "size 1 1 1e3 1", "size 99999999999999999999 1 1 1", "run ls",
            "claude", "open https://example.com", "look 2 0", "key 1 0 -", "key 3 0 - 41", "key 1 0 - ls", "key 1 0 - 4",
            "key 1 0 - 4G", "key 1 0 - 6c7300", "key 1 0 - ff", "key 1 0 - 41 41", "key 1 9999 - 41", "paste", "paste -",
            "paste ls", "paste 4", "button 1 4 0", "wheel 0 0 99", "PICK 1", "pick\t1", "pick 1 ", "copy 1", "mark 41",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
        assert_eq!(read(&format!("key 1 0 - {}", "41".repeat(LONGEST + 1))), None);
        assert_eq!(read(&format!("paste {}", "41".repeat(LONGEST_PASTE + 1))), None);
    }

    #[test]
    fn hex_and_back() {
        assert_eq!(text(&hex("őrült ⏺"), 100), Some(Some("őrült ⏺".into())));
    }

    /// The line that says this.
    fn line(told: &Told) -> String {
        let word = |text: &Option<String>| text.as_deref().map_or("-".into(), hex);
        match told {
            Told::Size { cols, rows, width, height } => format!("size {cols} {rows} {width} {height}"),
            Told::Look { dark, color } => format!("look {} {color}", u8::from(*dark)),
            Told::Show(shown) => format!("show {}", u8::from(*shown)),
            Told::Focus(focused) => format!("focus {}", u8::from(*focused)),
            Told::Pick(agent) => format!("pick {agent}"),
            Told::Again => "again".into(),
            Told::Unload(agent) => format!("unload {agent}"),
            Told::Quit(agent) => format!("quit {agent}"),
            Told::Key { action, mods, name, text } => format!("key {action} {mods} {} {}", word(name), word(text)),
            Told::Paste(text) => format!("paste {}", hex(text)),
            Told::Copy => "copy".into(),
            Told::All => "all".into(),
            Told::Clear => "clear".into(),
            Told::Mouse { x, y, mods } => format!("mouse {x} {y} {mods}"),
            Told::Button { down, button, mods } => format!("button {} {button} {mods}", u8::from(*down)),
            Told::Wheel { x, y, mods } => format!("wheel {x} {y} {mods}"),
        }
    }

    /// Numbers that look like chance and are the same every time (splitmix64).
    #[derive(Debug)]
    pub struct Chance(pub u64);

    impl Chance {
        pub fn below(&mut self, most: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut mixed = self.0;
            mixed = (mixed ^ mixed >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((mixed ^ mixed >> 31) % most as u64) as usize
        }

        fn text(&mut self, most: usize) -> String {
            const LETTERS: [char; 8] = ['a', ' ', '\n', '\x1b', 'ő', '界', '🦁', '\u{10ffff}'];
            (0..=self.below(most)).map(|_| LETTERS[self.below(LETTERS.len())]).collect()
        }

        fn told(&mut self) -> Told {
            let far = |chance: &mut Self| chance.below(2_000_001) as i32 - 1_000_000;
            let (x, y, mods, yes, agent) = (far(self), far(self), self.below(64) as u16, self.below(2) == 1, self.below(AGENTS));
            match self.below(16) {
                0 => Told::Size {
                    cols: 1 + self.below(1000) as u16,
                    rows: 1 + self.below(1000) as u16,
                    width: 1 + self.below(400) as u32,
                    height: 1 + self.below(400) as u32,
                },
                1 => Told::Look { dark: yes, color: self.below(1 << 24) as u32 },
                2 => Told::Show(yes),
                3 => Told::Focus(yes),
                4 => Told::Pick(agent),
                5 => Told::Again,
                6 => Told::Unload(agent),
                7 => Told::Quit(agent),
                8 => {
                    let (name, text) = (self.text(7), self.text(20));
                    Told::Key { action: self.below(3) as i32, mods, name: yes.then_some(name), text: (x > 0).then_some(text) }
                }
                9 => Told::Paste(self.text(200)),
                10 => Told::Copy,
                11 => Told::All,
                12 => Told::Clear,
                13 => Told::Mouse { x, y, mods },
                14 => Told::Button { down: yes, button: 1 + self.below(3) as i32, mods },
                _ => Told::Wheel { x, y, mods },
            }
        }
    }

    #[test]
    fn what_is_said_is_what_is_read() {
        let mut chance = Chance(1);
        for turn in 0..20_000 {
            let told = chance.told();
            assert_eq!(read(&line(&told)).as_ref(), Some(&told), "turn {turn}");
        }
    }

    #[test]
    fn a_broken_line_means_nothing_or_exactly_what_it_says() {
        let mut chance = Chance(2);
        for turn in 0..20_000 {
            let mut broken = line(&chance.told()).into_bytes();
            for _ in 0..=chance.below(3) {
                let at = chance.below(broken.len());
                match chance.below(3) {
                    0 => broken[at] = b" -0a9\xff"[chance.below(6)],
                    1 => broken.insert(at, b" -0a9\xff"[chance.below(6)]),
                    _ if broken.len() > 1 => drop(broken.remove(at)),
                    _ => {}
                }
            }
            if let Some(told) = std::str::from_utf8(&broken).ok().and_then(read) {
                assert_eq!(read(&line(&told)), Some(told), "turn {turn}: {broken:?}");
            }
        }
    }

    #[test]
    fn lines_mean_the_same_in_whatever_parts_they_come() {
        let mut chance = Chance(3);
        for turn in 0..500 {
            let told: Vec<Told> = (0..10).map(|_| chance.told()).collect();
            let mut said = Vec::new();
            for told in &told {
                // One that isn't even text, and an empty one, are between them.
                said.extend([line(told).as_bytes(), b"\n\xff pick 1\n\n"].concat());
            }
            let (mut lines, mut heard, mut rest) = (Lines::default(), Vec::new(), &said[..]);
            while !rest.is_empty() {
                let (part, after) = rest.split_at(1 + chance.below(rest.len().min(40)));
                heard.extend(lines.take(part));
                rest = after;
            }
            assert_eq!(heard, told, "turn {turn}");
        }
    }

    #[test]
    fn a_line_without_an_end_is_forgotten_and_the_next_is_read() {
        let mut lines = Lines::default();
        for _ in 0..80 {
            assert_eq!(lines.take(&[b'4'; 1 << 16]), []);
            assert!(lines.line.capacity() <= 4 * LONGEST_PASTE + 400, "it keeps what means nothing");
        }
        assert_eq!(lines.take(b"\npick 1\n"), [Told::Pick(1)]);
        let longest = Told::Paste("a".repeat(LONGEST_PASTE));
        assert_eq!(lines.take(format!("{}\n", line(&longest)).as_bytes()), [longest]);
    }
}
