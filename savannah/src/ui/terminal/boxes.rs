//! The characters that are lines and blocks, drawn by hand: a font's own don't
//! meet at the edges of a cell.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, fill, point, px, size};

/// How strong the line to the left, up, right and down is in each from U+2500 on:
/// 1 is light and 2 heavy. The font has the doubled ones, which have a 3, and the slanted.
const ARMS: &str = "\
    1010 2020 0101 0202 1010 2020 0101 0202 1010 2020 0101 0202 0011 0021 0012 0022 \
    1001 2001 1002 2002 0110 0120 0210 0220 1100 2100 1200 2200 0111 0121 0211 0112 \
    0212 0221 0122 0222 1101 2101 1201 1102 1202 2201 2102 2202 1011 2011 1021 2021 \
    1012 2012 1022 2022 1110 2110 1120 2120 1210 2210 1220 2220 1111 2111 1121 2121 \
    1211 1112 1212 2211 1221 2112 1122 2221 2122 2212 1222 2222 1010 2020 0101 0202 \
    3030 0303 0031 0013 0033 3001 1003 3003 0130 0310 0330 3100 1300 3300 0131 0313 \
    0333 3101 1303 3303 3031 1013 3033 3130 1310 3330 3131 1313 3333 0011 1001 1100 \
    0110 0000 0000 0000 1000 0100 0010 0001 2000 0200 0020 0002 1020 0102 2010 0201 ";

fn arms(letter: char) -> Option<[u8; 4]> {
    let at = (letter as usize).checked_sub(0x2500).filter(|at| *at < 0x80)? * 5;
    let arms: [u8; 4] = ARMS.as_bytes().get(at..at + 4)?.try_into().ok()?;
    let arms = arms.map(|arm| arm - b'0');
    (arms != [0; 4] && !arms.contains(&3)).then_some(arms)
}

/// The part of a cell a block fills, as its left, top, right and bottom, and how densely.
fn blocks(letter: char) -> Option<Vec<([f32; 4], f32)>> {
    let one = |left, top, right, bottom| Some(vec![([left, top, right, bottom], 1.0)]);
    let at = (letter as u32).checked_sub(0x2580)?;
    let part = |part: u32| part as f32 / 8.0;
    match at {
        0 => one(0.0, 0.0, 1.0, 0.5),
        1..=8 => one(0.0, 1.0 - part(at), 1.0, 1.0),
        9..=15 => one(0.0, 0.0, part(16 - at), 1.0),
        16 => one(0.5, 0.0, 1.0, 1.0),
        17..=19 => Some(vec![([0.0, 0.0, 1.0, 1.0], (at - 16) as f32 * 0.25)]),
        20 => one(0.0, 0.0, 1.0, part(1)),
        21 => one(part(7), 0.0, 1.0, 1.0),
        22..=31 => {
            // Top left, top right, bottom left and bottom right, a bit for each.
            const QUARTERS: [u8; 10] = [0b0100, 0b1000, 0b0001, 0b1101, 0b1001, 0b0111, 0b1011, 0b0010, 0b0110, 0b1110];
            let quarters = QUARTERS[at as usize - 22];
            let all = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [0.5, 0.5]];
            let filled = all.iter().enumerate().filter(|(bit, _)| quarters & 1 << bit != 0);
            Some(filled.map(|(_, [left, top])| ([*left, *top, left + 0.5, top + 0.5], 1.0)).collect())
        }
        _ => None,
    }
}

pub fn is_drawn(letter: char) -> bool {
    arms(letter).is_some() || blocks(letter).is_some()
}

/// Draws one in its cell, whose edges are on whole pixels of the screen.
pub fn paint(letter: char, cell: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let scale = window.scale_factor();
    let whole = |at: f32| (at * scale).round() / scale;
    let (left, top) = (f32::from(cell.origin.x), f32::from(cell.origin.y));
    let (width, height) = (f32::from(cell.size.width), f32::from(cell.size.height));
    let mut rect = |x0: f32, y0: f32, x1: f32, y1: f32, density: f32| {
        let bounds = Bounds::new(point(px(left + x0), px(top + y0)), size(px(x1 - x0), px(y1 - y0)));
        window.paint_quad(fill(bounds, color.opacity(density)));
    };
    if let Some(blocks) = blocks(letter) {
        for ([x0, y0, x1, y1], density) in blocks {
            rect(whole(x0 * width), whole(y0 * height), whole(x1 * width), whole(y1 * height), density);
        }
        return;
    }
    let Some(arms) = arms(letter) else { return };
    let light = whole((width / 8.0).max(1.0 / scale));
    let thick = |arm: u8| light * f32::from(arm);
    let (x, y) = (whole((width - light) / 2.0), whole((height - light) / 2.0));
    if ('╭'..='╰').contains(&letter) {
        let middle = point(px(left + x + light / 2.0), px(top + y + light / 2.0));
        let side = px(if arms[0] > 0 { left } else { left + width });
        let end = px(if arms[1] > 0 { top } else { top + height });
        let round = px(width / 2.0) * if arms[1] > 0 { -1.0 } else { 1.0 };
        let mut path = PathBuilder::stroke(px(light));
        path.move_to(point(side, middle.y));
        path.curve_to(point(middle.x, middle.y + round), middle);
        path.line_to(point(middle.x, end));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
        return;
    }
    // Each reaches over the middle, as far as the others are wide.
    let [left_arm, up, right, down] = arms.map(thick);
    let (wide, high) = (up.max(down).max(light), left_arm.max(right).max(light));
    let from = |middle: f32, thick: f32| whole(middle + light / 2.0 - thick / 2.0);
    if left_arm > 0.0 {
        rect(0.0, from(y, left_arm), from(x, wide) + wide, from(y, left_arm) + left_arm, 1.0);
    }
    if right > 0.0 {
        rect(from(x, wide), from(y, right), width, from(y, right) + right, 1.0);
    }
    if up > 0.0 {
        rect(from(x, up), 0.0, from(x, up) + up, from(y, high) + high, 1.0);
    }
    if down > 0.0 {
        rect(from(x, down), from(y, high), from(x, down) + down, height, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::{arms, blocks, is_drawn};

    #[test]
    fn lines_go_where_their_character_says() {
        assert_eq!(arms('─'), Some([1, 0, 1, 0]));
        assert_eq!(arms('┃'), Some([0, 2, 0, 2]));
        assert_eq!(arms('╭'), Some([0, 0, 1, 1]));
        assert_eq!(arms('╰'), Some([0, 1, 1, 0]));
        assert_eq!(arms('┡'), Some([0, 2, 2, 1]));
        for letter in ['═', '╱', 'a', '▀', '⏺'] {
            assert_eq!(arms(letter), None, "{letter}");
        }
    }

    #[test]
    fn blocks_fill_their_part() {
        let part = |letter| blocks(letter).unwrap()[0];
        assert_eq!(part('█'), ([0.0, 0.0, 1.0, 1.0], 1.0));
        assert_eq!(part('▄'), ([0.0, 0.5, 1.0, 1.0], 1.0));
        assert_eq!(part('▌'), ([0.0, 0.0, 0.5, 1.0], 1.0));
        assert_eq!(part('▏'), ([0.0, 0.0, 0.125, 1.0], 1.0));
        assert_eq!(part('▒').1, 0.5);
        assert_eq!(part('▖').0, [0.0, 0.5, 0.5, 1.0]);
        assert_eq!(part('▝').0, [0.5, 0.0, 1.0, 0.5]);
        assert_eq!(blocks('▟').unwrap().len(), 3);
        assert!(is_drawn('░') && !is_drawn('■'));
    }
}
