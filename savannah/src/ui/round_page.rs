//! Round corners for the page on Windows. There it isn't in Ardia's own picture: it is a window of the
//! engine's over it, which shows Ardia only where Ardia cuts it. So its corners are cut out of it, and the
//! card below shows its own round ones. A cut is whole pixels, so it takes those the curve only crosses too:
//! the card's are smooth.

use gpui::{
    AnyElement, App, Bounds, InteractiveElement as _, IntoElement, Pixels, Styled, Window, canvas, point, size,
};

use super::caption::{ON, dropped};
use crate::content::web_slot::{SlotCorners, record_drawn_hole};
use crate::scale::px;

/// How much of a pixel may be outside the curve and still be the page's.
const LET: f32 = 0.2;

/// Some of a corner's rows, and how far in the page begins there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    row: u32,
    rows: u32,
    inset: u32,
}

/// The corner of a page as round as that, in pixels, from its end in.
fn steps(round: f32) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for row in 0..round.max(0.0).ceil() as u32 {
        let rise = (round - row as f32 - LET).max(0.0);
        let reach = (round * round - rise * rise).max(0.0).sqrt();
        let inset = (round - reach - LET).ceil().max(0.0) as u32;
        match steps.last_mut() {
            _ if inset == 0 => break,
            Some(last) if last.inset == inset => last.rows += 1,
            _ => steps.push(Step { row, rows: 1, inset }),
        }
    }
    steps
}

/// Both corners of an end, the top one or the bottom one, of a page there. All in pixels.
fn end([left, top, right, bottom]: [f32; 4], round: f32, foot: bool) -> Vec<[f32; 4]> {
    let round = round.min((right - left) / 2.0).min((bottom - top) / 2.0);
    let of = |step: Step| {
        let (row, rows, inset) = (step.row as f32, step.rows as f32, step.inset as f32);
        let y = if foot { bottom - row - rows } else { top + row };
        [[left, y, inset, rows], [right - inset, y, inset, rows]]
    };
    steps(round).into_iter().flat_map(of).collect()
}

/// Cuts the corners out of the page it is laid over.
pub fn cut(corners: SlotCorners) -> Option<AnyElement> {
    let pane = crate::window::panes::drawing_pane();
    let parts = crate::window::parts::enclosing_parts();
    let over = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        let scale = window.scale_factor();
        let mut page = bounds;
        if dropped() > 0.0 {
            page = page.intersect(&Bounds::from_corners(
                point(bounds.left(), window.content_mask().bounds.top()),
                bounds.bottom_right(),
            ));
        }
        let pixels = |at: Pixels| (f32::from(at) * scale).round();
        let page = [page.left(), page.top(), page.right(), page.bottom()].map(pixels);
        let round = |corner: f32| f32::from(px(corner)) * scale;
        let tops = end(page, round(corners.top), false);
        for [x, y, w, h] in tops.into_iter().chain(end(page, round(corners.bottom), true)) {
            let at = |value: f32| gpui::px(value / scale);
            let hole = Bounds::new(point(at(x), at(y)), size(at(w), at(h)));
            record_drawn_hole(window, hole, 0.0, pane, &parts);
        }
    };
    ON.then(|| canvas(over, |_, (), _, _| {}).absolute().inset_0().into_any_element())
}

/// Where the page is: also under what `caption::below` covers of it, or its window would be made smaller.
pub fn whole(page: Bounds<Pixels>, seen: Bounds<Pixels>) -> Bounds<Pixels> {
    under(page, seen, px(dropped()))
}

fn under(page: Bounds<Pixels>, seen: Bounds<Pixels>, covered: Pixels) -> Bounds<Pixels> {
    if seen.is_empty() {
        return seen;
    }
    let top = seen.top().min(page.top().max(seen.top() - covered));
    Bounds::from_corners(point(seen.left(), top), seen.bottom_right())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_is_cut_less_with_each_row_and_never_past_its_curve() {
        for round in [1.0, 6.0, 10.0, 12.5, 15.0, 20.0] {
            let steps = steps(round);
            assert!(!steps.is_empty());
            assert!(steps.windows(2).all(|two| two[1].inset < two[0].inset));
            assert!(steps.windows(2).all(|two| two[1].row == two[0].row + two[0].rows));
            assert!(steps.iter().all(|step| step.inset as f32 <= round.ceil()));
            // The pixel the page begins with is inside the curve, by its middle at least.
            for step in &steps {
                for row in step.row..step.row + step.rows {
                    let (x, y) = (round - step.inset as f32 - 0.5, round - row as f32 - 0.5);
                    assert!(x.max(0.0).hypot(y.max(0.0)) <= round, "{round}: row {row}");
                }
            }
        }
        assert!(steps(0.0).is_empty());
    }

    #[test]
    fn both_ends_are_cut_at_the_page_s_edges() {
        let page = [20.0, 10.0, 120.0, 90.0];
        for foot in [false, true] {
            let cuts = end(page, 10.0, foot);
            assert!(cuts.iter().any(|[x, ..]| *x == 20.0));
            assert!(cuts.iter().any(|[x, _, w, _]| x + w == 120.0));
            let edge = if foot { 90.0 } else { 10.0 };
            assert!(cuts.iter().any(|[_, y, _, h]| if foot { y + h == edge } else { *y == edge }));
        }
    }

    #[test]
    fn a_covered_page_keeps_its_window_and_another_part_of_it_cut_off_does_not() {
        let at = |top: f32, bottom: f32| {
            Bounds::from_corners(point(gpui::px(9.0), gpui::px(top)), point(gpui::px(99.0), gpui::px(bottom)))
        };
        assert_eq!(under(at(9.0, 80.0), at(34.0, 80.0), gpui::px(25.0)), at(9.0, 80.0));
        assert_eq!(under(at(9.0, 80.0), at(9.0, 80.0), gpui::px(25.0)), at(9.0, 80.0));
        assert_eq!(under(at(9.0, 80.0), at(34.0, 70.0), gpui::px(0.0)), at(34.0, 70.0));
    }
}
