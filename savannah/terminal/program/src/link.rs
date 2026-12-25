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
mod tests {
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
}
