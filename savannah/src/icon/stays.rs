//! Keeps the Space-tinted icon in the Dock after the app has quit. Ardia writes a
//! picked icon onto the app itself, under its id, but draws a tinted one only while
//! it runs. Here a tinted icon gets an id of its own, so it is written the same way.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ardia_state::settled::Settled;
use ardia_theme::winter_icon::WinterIconThemeKey;

/// The longest that quitting waits for the icon. Without it only the colour is old.
const QUIT_WAIT: Duration = Duration::from_secs(1);

/// What `id` is written as in these colours, such as `default-flat@34c759-dark`.
pub(crate) fn written_id(id: &str, tint: Option<WinterIconThemeKey>) -> String {
    match tint.filter(|_| super::icon_tint::follows_space(id)) {
        Some(WinterIconThemeKey { r, g, b, dark }) => {
            let look = if dark { "-dark" } else { "" };
            format!("{id}@{r:02x}{g:02x}{b:02x}{look}")
        }
        None => id.to_owned(),
    }
}

/// The colours in a written id, and whether it is the flat icon.
pub(crate) fn tint_of(written: &str) -> Option<(WinterIconThemeKey, bool)> {
    let (id, colour) = written.split_once('@')?;
    let (colour, dark) = match colour.strip_suffix("-dark") {
        Some(colour) => (colour, true),
        None => (colour, false),
    };
    if colour.len() != 6 || !super::icon_tint::follows_space(id) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(colour, 16).ok()?.to_be_bytes();
    Some((WinterIconThemeKey { r, g, b, dark }, id == "default-flat"))
}

/// Waits for the last write before the app ends. A late icon never holds up or
/// fails the saving of the person's own data, and the next start writes it again.
pub(crate) fn wait(writing: Option<JoinHandle<()>>, deadline: Instant) -> Settled {
    let until = deadline.min(Instant::now() + QUIT_WAIT);
    while writing.as_ref().is_some_and(|writing| !writing.is_finished()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    Settled::DONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tinted_icon_is_written_under_its_colours_and_read_back() {
        for dark in [false, true] {
            let key = WinterIconThemeKey { r: 0x34, g: 0xc7, b: 0x05, dark };
            for (id, flat) in [("default", false), ("default-flat", true)] {
                let written = written_id(id, Some(key));
                assert_ne!(written, id);
                assert_eq!(tint_of(&written), Some((key, flat)));
                assert_eq!(written_id(id, None), id);
            }
            assert_eq!(written_id("plum", Some(key)), "plum");
        }
        for plain in ["default", "plum", "plum@34c705", "default@34", "default@zzzzzz"] {
            assert_eq!(tint_of(plain), None);
        }
    }

    #[test]
    fn quitting_does_not_wait_for_a_stuck_icon() {
        let stuck = std::thread::spawn(|| std::thread::sleep(Duration::from_secs(5)));
        let begun = Instant::now();
        assert_eq!(wait(Some(stuck), begun + Duration::from_millis(50)), Settled::DONE);
        assert!(begun.elapsed() < Duration::from_secs(4));
    }
}
