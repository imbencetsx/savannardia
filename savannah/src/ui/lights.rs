//! The window's buttons on Linux and Windows as a Mac has them: at the head of the sidebar's
//! own row, not in one above it. The marks show on all three as the pointer comes
//! near one, and they go grey in a window that isn't the active one. The menu a Mac
//! has at the top of the screen, and Ardia beside them, is at the sidebar's foot.

use std::cell::Cell;

use ardia_state::model::EffectiveLayout;
use ardia_state::settings::WindowButtons;
use ardia_state::shortcuts::Platform;
use ardia_theme::tokens::{icon_button, radius};
use gpui::{
    AnyElement, App, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, WindowId, div, linear_color_stop, linear_gradient, point,
    prelude::*, rgb,
};

use crate::primitives::a11y::Accessible;
use crate::primitives::icons::Icon;
use crate::scale::px;
use crate::sidebar::{app_menu, header};
use crate::window::caption_buttons::{
    CloseWith, Control, LIGHT, LIGHT_PITCH, Spot, captions, platform, style,
};
use crate::window::chrome::Chrome;

/// In a square as large as the light, so that they stand on its whole points.
const CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"><path d="M4.6 4.6l4.8 4.8M9.4 4.6l-4.8 4.8"/></svg>"##;
const MINIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="#000"><rect x="3" y="6" width="8" height="2" rx="1"/></svg>"##;
const ZOOM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="#000"><path d="M4 4.6v3.9L8.5 4H4.6a.6.6 0 0 0-.6.6ZM10 9.4V5.5L5.5 10h3.9a.6.6 0 0 0 .6-.6Z"/></svg>"##;
const UNZOOM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="#000"><path d="M6.5 6.5V2.8L2.8 6.5zM7.5 7.5v3.7l3.7-3.7z"/></svg>"##;

thread_local! {
    static NEAR: Cell<Option<(WindowId, Control)>> = const { Cell::new(None) };
}

/// Whether the lights stand in the sidebar's own row.
pub fn one_row(spot: Spot) -> bool {
    on() && spot == Spot::ArcSidebar
}

/// Whether that row leaves the room beside them that it does on a Mac.
pub fn like_mac() -> bool {
    platform() == Platform::Mac || on() && platform() == Platform::Linux
}

/// Whose rules Ardia lays the buttons out by: Windows' own put them in another place than Linux's do.
pub fn laid_out_as(system: Platform) -> Platform {
    if super::windows::ON && system == Platform::Windows && style() != WindowButtons::Native {
        return Platform::Linux;
    }
    system
}

/// Ardia's own tests are of its own look.
pub fn on() -> bool {
    !cfg!(test)
}

/// Whether the menu is at the sidebar's foot.
pub fn menu_below(c: &Chrome) -> bool {
    on()
        && platform() == Platform::Linux
        && c.layout.layout == EffectiveLayout::ArcSidebar
        && captions(Platform::Linux, false, c.layout.window_frame)
            .first()
            .is_some_and(|control| control.is_light())
}

pub fn menu(c: &Chrome) -> Option<AnyElement> {
    let inset = header::footer_downloads_inset();
    let size = icon_button::TOOLBAR.box_size;
    let edge = c.layout.sidebar.map_or(c.layout.sidebar_width, |sidebar| sidebar.right());
    let corner = point(px(edge - inset - size), px(c.layout.height - inset - size));
    menu_below(c).then(|| {
        div()
            .absolute()
            .right(px(inset))
            .bottom(px(inset))
            .child(app_menu::button(
                c.emit,
                c.p,
                Icon::LineThree,
                size,
                radius::toolbar(),
                crate::savannah::nav::size(header::TOOLS_GLYPH),
                move || corner,
            ))
            .into_any_element()
    })
}

pub fn light(control: Control, center: [f32; 2], dark: bool, close: CloseWith) -> AnyElement {
    Light { control, center, dark, close }.into_any_element()
}

#[derive(IntoElement)]
struct Light {
    control: Control,
    center: [f32; 2],
    dark: bool,
    close: CloseWith,
}

fn press(control: Control, close: &CloseWith, window: &mut Window, cx: &mut App) {
    match control {
        Control::CloseLight => close(window, cx),
        Control::MinimizeLight => window.minimize_window(),
        _ => window.zoom_window(),
    }
}

/// Its colour at the top and at the foot, and its rim's.
fn colors(control: Control, dark: bool, lit: bool) -> [Hsla; 3] {
    match (control, lit) {
        (_, false) if dark => [0x5b5c60, 0x525357, 0x66676c],
        (_, false) => [0xd6d6d8, 0xcdcdcf, 0xbebec1],
        (Control::CloseLight, _) => [0xff6a61, 0xff5a50, 0xe0443d],
        (Control::MinimizeLight, _) => [0xffc63d, 0xfdb825, 0xdea021],
        _ => [0x34cf4c, 0x22c038, 0x1ca52e],
    }
    .map(|color| rgb(color).into())
}

impl RenderOnce for Light {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Light { control, center, dark, close } = self;
        let id = window.window_handle().window_id();
        let near = NEAR.get().is_some_and(|(window, _)| window == id);
        // On Windows a page with the keyboard counts as another window.
        let lit = near || super::windows::ON || window.is_window_active();
        let [top, foot, rim] = colors(control, dark, lit);
        let mark = match control {
            Control::CloseLight => CLOSE,
            Control::MinimizeLight => MINIMIZE,
            _ if window.is_maximized() => UNZOOM,
            _ => ZOOM,
        };
        let selector = control.selector();
        let pressed = close.clone();
        // Each takes the pointer as far as halfway to the next, so that the marks don't blink between them.
        div()
            .absolute()
            .left(px(center[0] - LIGHT_PITCH / 2.0))
            .top(px(center[1] - LIGHT_PITCH / 2.0))
            .size(px(LIGHT_PITCH))
            .id(selector)
            .group(selector)
            .a11y_button(control.label())
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, cx| {
                press(control, &pressed, window, cx)
            })
            .occlude()
            // Windows 11 shows its layouts to snap to beside the button it knows as this one.
            .when(super::windows::ON && control == Control::ZoomLight, |light| {
                light.window_control_area(WindowControlArea::Max)
            })
            .flex()
            .items_center()
            .justify_center()
            .on_hover(move |hovered, window, _| {
                if *hovered {
                    NEAR.set(Some((id, control)));
                } else if NEAR.get() == Some((id, control)) {
                    NEAR.set(None);
                }
                window.refresh();
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                NEAR.set(None);
                press(control, &close, window, cx)
            })
            .child(
                div()
                    .id("light")
                    .size(px(LIGHT))
                    .rounded(px(LIGHT / 2.0))
                    .border(px(0.5))
                    .border_color(rim)
                    .bg(linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(foot, 1.0)))
                    .group_active(selector, |light| light.opacity(0.75))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(near, |light| {
                        light.child(
                            gpui::svg()
                                .data(mark.as_bytes())
                                .flex_none()
                                .size(px(LIGHT))
                                .text_color(gpui::black().opacity(0.6)),
                        )
                    }),
            )
    }
}
