//! The back, forward, reload and stop marks at a size of their own. Only the
//! marks change: the buttons and where they take a press stay Ardia's.

use ardia_theme::layout::toolbar;

/// The chosen size, or `side`, which is what Ardia would draw.
pub fn size(side: f32) -> f32 {
    super::get().nav_icon.unwrap_or(side)
}

/// Stop takes reload's place while a page loads, so it scales with it.
pub fn stop() -> f32 {
    stop_beside(size(toolbar::GLYPH))
}

fn stop_beside(reload: f32) -> f32 {
    toolbar::STOP_GLYPH * reload / toolbar::GLYPH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_keeps_its_proportion_to_reload() {
        assert_eq!(stop_beside(toolbar::GLYPH), toolbar::STOP_GLYPH);
        assert_eq!(stop_beside(toolbar::GLYPH / 2.0), toolbar::STOP_GLYPH / 2.0);
    }
}
