//! Pages with round corners on Windows, where Ardia leaves them square: the page's window is cut
//! to the shape, and so is the hole for it in what lies under it. Drawn into with gpui_windows.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{Corners, NativeViewId, Pixels};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateEllipticRgn, CreateRectRgn, DeleteObject, HRGN, RGN_AND, RGN_DIFF, RGN_OR, SetWindowRgn,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

/// From the top left on, clockwise, and how many pixels a point has.
type Round = ([f32; 4], f32);

thread_local! {
    static ROUND: RefCell<HashMap<NativeViewId, Round>> = RefCell::default();
}

pub(crate) fn set(id: NativeViewId, corners: Corners<Pixels>, window: HWND) {
    let Corners { top_left, top_right, bottom_right, bottom_left } = corners;
    let points = [top_left, top_right, bottom_right, bottom_left].map(f32::from);
    ROUND.with_borrow_mut(|round| round.insert(id, (points, scale(window))));
}

pub(crate) fn forget(id: NativeViewId) {
    ROUND.with_borrow_mut(|round| round.remove(&id));
}

/// In pixels, from the top left on, clockwise.
pub(crate) fn radii(id: NativeViewId) -> [f32; 4] {
    let (points, scale) = ROUND.with_borrow(|round| round.get(&id).copied()).unwrap_or_default();
    points.map(|radius| (radius * scale).round())
}

/// Cuts the window a page is in, once it has its size.
pub(crate) fn cut(id: NativeViewId, container: HWND, [width, height]: [i32; 2]) {
    let now = scale(container);
    ROUND.with_borrow_mut(|round| {
        if let Some((_, scale)) = round.get_mut(&id) {
            *scale = now;
        }
    });
    let most = width.min(height) / 2;
    let radii = radii(id).map(|radius| (radius as i32).clamp(0, most.max(0)));
    unsafe {
        if radii == [0; 4] {
            SetWindowRgn(container, None, true);
            return;
        }
        let shape = shape(width, height, radii);
        // It is the window's from then on, unless it wasn't taken.
        if SetWindowRgn(container, Some(shape), true) == 0 {
            let _ = DeleteObject(shape.into());
        }
    }
}

fn scale(window: HWND) -> f32 {
    match unsafe { GetDpiForWindow(window) } {
        0 => 1.0,
        dpi => dpi as f32 / 96.0,
    }
}

unsafe fn shape(width: i32, height: i32, radii: [i32; 4]) -> HRGN {
    unsafe {
        let shape = CreateRectRgn(0, 0, width, height);
        for (corner, radius) in radii.into_iter().enumerate().filter(|(_, radius)| *radius > 0) {
            let (right, bottom) = (corner == 1 || corner == 2, corner >= 2);
            let x = if right { width - radius } else { 0 };
            let y = if bottom { height - radius } else { 0 };
            let (left, top) = (if right { x - radius } else { x }, if bottom { y - radius } else { y });
            let square = CreateRectRgn(x, y, x + radius, y + radius);
            // Windows leaves the last row and column of an ellipse out.
            let circle = CreateEllipticRgn(left, top, left + 2 * radius + 1, top + 2 * radius + 1);
            CombineRgn(Some(shape), Some(shape), Some(square), RGN_DIFF);
            CombineRgn(Some(circle), Some(circle), Some(square), RGN_AND);
            CombineRgn(Some(shape), Some(shape), Some(circle), RGN_OR);
            let _ = DeleteObject(square.into());
            let _ = DeleteObject(circle.into());
        }
        shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::PtInRegion;

    #[test]
    fn each_corner_is_cut_by_its_own_radius() {
        let inside = |shape, x, y| unsafe { PtInRegion(shape, x, y) }.as_bool();
        let shape = unsafe { shape(200, 100, [0, 12, 20, 0]) };
        assert!(inside(shape, 0, 0) && inside(shape, 0, 99) && inside(shape, 100, 50));
        assert!(!inside(shape, 199, 0) && !inside(shape, 199, 99));
        assert!(inside(shape, 199, 14) && inside(shape, 190, 92));
        let _ = unsafe { DeleteObject(shape.into()) };
    }
}
