//! The colour wheel: the theme editor as Ardia had it before its colour pad,
//! with every hue and saturation in sight, lightness and hex under them, and
//! the finish beside. Each profile picks between the two at the top of its
//! editor (`wheelProfiles`), and follows `colorWheel` until it has. It sits
//! inside Ardia's `theme_editor` and is built from the pad's own controls, so
//! both edit the same theme and nothing is kept twice.

use super::*;
use crate::primitives::controls::{EmptyDrag, Segmented};
use crate::primitives::tokens::type_size;
use ardia_theme::profile_theme::PAD_LIGHTNESS;
use gpui::{DragMoveEvent, MouseDownEvent, Point};

const WHEEL: f32 = 172.0;
const HANDLE: f32 = 22.0;
/// How far around a handle still counts as on it.
const REACH: f32 = 3.0;
/// The least the finish needs beside the wheel. With less room, as in the
/// setup of a new profile, it goes under it.
const BESIDE: f32 = 196.0;

type Spot = (f64, f64);

/// The handle being dragged, and how far off its middle it was picked up.
type Held = (usize, Spot);

struct WheelDrag;

#[cfg(not(test))]
fn chosen(profile: &str) -> bool {
    crate::savannah::get().wheel_for(profile)
}

#[cfg(not(test))]
fn choose(profile: &str, wheel: bool) {
    ardia_theme::savannah::set_wheel(profile, wheel);
}

/// Ardia's own tests are about its pad, so there it is the default, and a
/// choice is kept by the test's thread.
#[cfg(test)]
use tests::{choose, chosen};

pub(super) fn on(e: &ThemeEditor) -> bool {
    chosen(&e.subject)
}

/// Which editor this profile has: at the top of both, so it stays under the
/// pointer. None where there is no profile to keep the choice for.
pub(super) fn choice(e: &ThemeEditor) -> Option<AnyElement> {
    if e.subject.is_empty() {
        return None;
    }
    let (id, profile) = (format!("{}-editor", e.id), e.subject.clone());
    let picker = Segmented::new(SharedString::from(id), usize::from(on(e)), &e.p)
        .label("Color editor")
        .selector("theme-editor-choice")
        .option("Ardia", None)
        .option("Color wheel", None)
        .on_select(move |index, window, _| {
            choose(&profile, index == 1);
            window.refresh();
        });
    Some(
        div()
            .flex()
            .justify_center()
            .child(picker)
            .into_any_element(),
    )
}

/// The whole wheel at one lightness, twice as fine as it is shown.
fn wheel_pixels(side: usize) -> Vec<u8> {
    let half = side as f64 / 2.0;
    let mut bgra = Vec::with_capacity(side * side * 4);
    for row in 0..side {
        for col in 0..side {
            let (x, y) = (col as f64 + 0.5, row as f64 + 0.5);
            let cover = (half - (x - half).hypot(y - half) + 0.5).clamp(0.0, 1.0);
            let color = pad_color(x / side as f64, y / side as f64, PAD_LIGHTNESS);
            let channel = |v: f64| (v * cover * 255.0).round() as u8;
            bgra.extend([color.b, color.g, color.r, 1.0].map(channel));
        }
    }
    bgra
}

fn wheel_image() -> Arc<Image> {
    static WHEEL_IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    Arc::clone(WHEEL_IMAGE.get_or_init(|| {
        let side = (WHEEL * 2.0) as usize;
        let file = bmp(side, side, &wheel_pixels(side));
        Arc::new(Image::from_bytes(ImageFormat::Bmp, file))
    }))
}

fn spot(at: Point<Pixels>, wheel: Bounds<Pixels>) -> Spot {
    let share = |at: Pixels, size: Pixels| f64::from(f32::from(at) / f32::from(size).max(1.0));
    (
        share(at.x - wheel.left(), wheel.size.width),
        share(at.y - wheel.top(), wheel.size.height),
    )
}

/// The handle under `at`, the nearest where two overlap.
fn handle_at(stops: &[ThemeStop], at: Spot) -> Option<Held> {
    let away = |s: &ThemeStop| (at.0 - s.x).hypot(at.1 - s.y) * f64::from(WHEEL);
    let (index, stop) = stops
        .iter()
        .enumerate()
        .filter(|(_, s)| away(s) <= f64::from(HANDLE / 2.0 + REACH))
        .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))?;
    Some((index, (at.0 - stop.x, at.1 - stop.y)))
}

/// `theme` with the held colour at `at`: kept in the wheel, and exactly back on
/// the preset's when it is put there. The other colours stay where they are.
fn placed(
    theme: &ProfileTheme,
    start: Option<&ProfileTheme>,
    held: Held,
    at: Spot,
) -> ProfileTheme {
    let (index, grab) = held;
    let mut to = inside_circle((at.0 - grab.0, at.1 - grab.1));
    let home = start.filter(|s| s.look.stops.len() == theme.look.stops.len());
    if let Some(home) = home.and_then(|s| s.look.stops.get(index)) {
        to = snap_point_to_start(to, (home.x, home.y), f64::from(WHEEL));
    }
    let mut next = theme.clone();
    next.look = next.look.with_stop_at(index, to.0, to.1);
    next
}

fn wheel(e: &ThemeEditor, gesture: &Gesture, window: &mut Window, cx: &mut App) -> AnyElement {
    let stops = &e.theme.look.stops;
    let selected = e.selected.min(stops.len().saturating_sub(1));
    let id = SharedString::from(format!("{}-wheel", e.id));
    let held = window.use_keyed_state(
        SharedString::from(format!("{id}-held")),
        cx,
        |_, _| -> Option<Held> { None },
    );
    let move_to = {
        let (read, start, change) = (e.read_theme(), e.start.clone(), e.on_change.clone());
        Rc::new(
            move |held: Held, at: Spot, window: &mut Window, cx: &mut App| {
                let theme = read();
                if held.0 < theme.look.stops.len() {
                    let next = placed(&theme, start.as_ref(), held, at);
                    change(next, false, window, cx);
                }
            },
        )
    };
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let handles = stops.iter().enumerate().map(|(index, stop)| {
        let handle = div()
            .id(SharedString::from(format!("{id}-{index}")))
            .a11y(Role::Slider, format!("Color {}", index + 1))
            .absolute()
            .left(px(stop.x as f32 * WHEEL - HANDLE / 2.0))
            .top(px(stop.y as f32 * WHEEL - HANDLE / 2.0))
            .size(px(HANDLE))
            .rounded_full()
            .bg(hex_of(stop.color))
            .border(px(if index == selected { 3.0 } else { 2.0 }))
            .border_color(hsla(system::KNOB_FILL))
            .child(
                div()
                    .absolute()
                    .inset(px(-4.0))
                    .rounded_full()
                    .border(px(1.0))
                    .border_color(hsla(system::KNOB_OUTLINE)),
            );
        adjustable(handle, Part::Color(index), e, gesture)
    });
    div()
        .id(id.clone())
        .debug_selector(|| "theme-wheel".into())
        .a11y(Role::Group, "Color wheel")
        .relative()
        .flex_none()
        .size(px(WHEEL))
        .child(
            canvas(
                {
                    let bounds = Rc::clone(&bounds);
                    move |at, _, _| bounds.set(at)
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(img(wheel_image()).absolute().inset_0().size(px(WHEEL)))
        .children(handles)
        .on_mouse_down(MouseButton::Left, {
            let (held, move_to) = (held.clone(), Rc::clone(&move_to));
            let (read, select) = (e.read_theme(), e.on_select.clone());
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let at = spot(event.position, bounds.get());
                let on_handle = handle_at(&read().look.stops, at);
                let picked = on_handle.unwrap_or((selected, (0.0, 0.0)));
                held.update(cx, |held, _| *held = Some(picked));
                select(picked.0, window, cx);
                if on_handle.is_none() {
                    move_to(picked, at, window, cx);
                }
            }
        })
        .on_drag(WheelDrag, |_, _, _, cx| cx.new(|_| EmptyDrag))
        .on_drag_move(move |event: &DragMoveEvent<WheelDrag>, window, cx| {
            if let Some(held) = *held.read(cx) {
                let at = spot(event.event.position, event.bounds);
                move_to(held, at, window, cx);
            }
        })
        .into_any_element()
}

fn hex_field(e: &ThemeEditor, gesture: &Gesture) -> Option<AnyElement> {
    let index = e.selected.min(e.theme.look.stops.len().checked_sub(1)?);
    let (read, change) = (gesture.edit_base(e), e.on_change.clone());
    let apply: hex::ApplyHex = Rc::new(move |color, settle, window, cx| {
        let mut next = read(window, cx);
        next.look = next
            .look
            .with_stop_color(index, ThemeColor::from_rgba(color));
        change(next, settle, window, cx);
    });
    Some(
        hex::HexEntry {
            id: SharedString::from(format!("{}-hex", e.id)),
            target: SharedString::from(format!("{}:{index}", e.subject)),
            color: e.theme.look.stops[index].color.to_rgba(),
            apply,
            p: e.p,
            width: WHEEL,
        }
        .into_any_element(),
    )
}

/// How many colours there are, the way back to the preset, and one fewer or more.
fn count(e: &ThemeEditor, gesture: &Gesture) -> AnyElement {
    let count = e.theme.look.stops.len();
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .child(
            div()
                .flex_1()
                .text_size(px(type_size::caption()))
                .text_color(e.p.text_secondary)
                .child(SharedString::from(format!(
                    "{count} of {MAX_THEME_STOPS} colors"
                ))),
        )
        .children(e.on_reset.clone().map(|reset| {
            PushButton::caption_link(
                SharedString::from(format!("{}-reset", e.id)),
                "Reset",
                &e.p,
                move |_, window, cx| reset(window, cx),
            )
        }))
        .child(e.stop_row(gesture))
        .into_any_element()
}

/// Texture goes beside Noise where there is room for both, or under it.
fn finish(e: &ThemeEditor, gesture: &Gesture, roomy: bool) -> Vec<AnyElement> {
    let texture = TexturePicker {
        id: format!("{}-texture", e.id).into(),
        host: e.host.clone(),
        texture: e.theme.look.texture,
        pick: e.on_texture.clone(),
        p: e.p,
        native: e.native_form,
    };
    let slide = |part, key, title| {
        let bar = amount_bar(Part::value(part, &e.theme.look) as f32, &e.p);
        e.track(gesture, part, key, title, bar, None)
    };
    let noise = slide(Part::Grain, "noise", "Noise");
    let mut rows = vec![
        e.row(
            "Intensity",
            slide(Part::Intensity, "intensity", "Intensity"),
        ),
        e.row("Blur", slide(Part::Blur, "blur", "Blur")),
    ];
    if roomy {
        let both = div()
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().child(noise))
            .child(texture);
        rows.push(e.row("Noise", both.into_any_element()));
    } else {
        rows.push(e.row("Noise", noise));
        rows.push(e.row("Texture", texture.into_any_element()));
    }
    rows.push(e.dial(gesture));
    rows
}

pub(super) fn editor(
    e: &ThemeEditor,
    gesture: &Gesture,
    modes: Option<AnyElement>,
    details: Option<Details>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let gesture = &{
        let mut each_on_its_own = gesture.clone();
        each_on_its_own.independent = true;
        each_on_its_own
    };
    let full = details.is_some();
    let colors = div()
        .flex_none()
        .w(px(WHEEL))
        .flex()
        .flex_col()
        .gap(px(space::M))
        .child(wheel(e, gesture, window, cx))
        .child(e.lightness(gesture))
        .children(hex_field(e, gesture))
        .child(count(e, gesture));
    let beside = div()
        .map(|this| {
            if full {
                this.flex_1().min_w_0()
            } else {
                this.flex_grow(1.0).flex_basis(px(BESIDE)).min_w_0()
            }
        })
        .flex()
        .flex_col()
        .gap(px(space::S))
        .children(details.map(|details| details(&e.theme)))
        .children(modes)
        .children(finish(e, gesture, full));
    let cancel = gesture.clone();
    div()
        .id(e.id.clone())
        .relative()
        .child(gesture.capture())
        .capture_action(move |_: &crate::keybindings::Dismiss, window, cx| {
            cancel.cancel(window, cx);
        })
        .flex()
        .flex_col()
        .gap(px(space::L))
        .when(full, |this| {
            this.debug_selector(|| "theme-editor".into())
                .p(px(space::ML))
                .rounded(px(radius::card()))
                .bg(e.p.group_fill)
                .border(px(1.0))
                .border_color(e.p.group_border)
        })
        .text_color(e.p.text)
        .font_weight(FontWeight::NORMAL)
        .children(choice(e))
        .child(e.swatches())
        .child(
            div()
                .flex()
                .when(!full, |this| this.flex_wrap().justify_center())
                .gap(px(space::XL))
                .child(colors)
                .child(beside),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::tests::support::{Browser, settings_window};

    thread_local! {
        static CHOICES: RefCell<BTreeMap<String, bool>> = RefCell::default();
    }

    pub(super) fn chosen(profile: &str) -> bool {
        CHOICES.with_borrow(|choices| choices.get(profile).copied().unwrap_or(false))
    }

    pub(super) fn choose(profile: &str, wheel: bool) {
        CHOICES.with_borrow_mut(|choices| choices.insert(profile.to_owned(), wheel));
    }

    #[gpui::test]
    fn the_choice_swaps_the_editor_in_place_and_leaves_the_theme_alone(cx: &mut TestAppContext) {
        CHOICES.take();
        let browser = Browser::open(cx);
        let handle = settings_window(cx, browser.host.clone());
        cx.run_until_parked();
        let mut v = VisualTestContext::from_window(handle.into(), cx);
        v.update(|window, _| window.activate_window());
        let click = |v: &mut VisualTestContext, name| {
            let at = v.debug_bounds(name).expect(name).center();
            v.simulate_click(at, Modifiers::none());
            v.run_until_parked();
        };
        click(&mut v, "settings-pane:Profiles");
        let card = v.debug_bounds("settings-card").unwrap();
        v.simulate_event(ScrollEvent {
            position: card.center(),
            delta: ScrollDelta::Pixels(point(gpui::px(0.), gpui::px(-300.))),
            ..ScrollEvent::default()
        });
        v.run_until_parked();
        let id = browser.state().profile_order[0].clone();
        let theme = || browser.state().profile(id.as_str()).unwrap().theme.clone();
        let before = theme();

        let place = v.debug_bounds("theme-editor-choice:1").unwrap();
        assert!(card.contains(&place.center()), "in sight");
        assert!(v.debug_bounds("theme-wheel").is_none());
        click(&mut v, "theme-editor-choice:1");
        assert!(v.debug_bounds("theme-wheel").is_some());
        assert_eq!(v.debug_bounds("theme-editor-choice:1"), Some(place));
        assert!(chosen(id.as_str()) && !chosen("another"));
        click(&mut v, "theme-editor-choice:0");
        assert!(v.debug_bounds("theme-wheel").is_none());
        assert!(!chosen(id.as_str()));
        assert_eq!(theme(), before);
    }

    #[gpui::test]
    fn the_finish_goes_under_the_wheel_in_the_setup_of_a_profile(cx: &mut TestAppContext) {
        use crate::onboarding::flow::SetupMode;
        use crate::onboarding::{OnboardingWindowView, Step, parts};
        use crate::sidebar::motion_clock;
        use crate::tests::support::OpenWindow;

        CHOICES.take();
        motion_clock::step_by_hand();
        cx.update(crate::bind_global_keybindings);
        let host: Arc<dyn crate::UiHost> = crate::mock::MockUiHost::fresh();
        let handle = cx
            .update(|cx| crate::open_onboarding_window(host, cx))
            .unwrap()
            .downcast::<OnboardingWindowView>()
            .unwrap();
        cx.run_until_parked();
        handle.with_view(cx, |view, _, _| {
            choose(view.profile().as_str(), true);
            view.flow.mode = SetupMode::Custom;
            view.flow.go_to(Step::Layout, 1);
        });
        let mut v = VisualTestContext::from_window(handle.into(), cx);
        for _ in 0..4 {
            motion_clock::advance(std::time::Duration::from_secs(1));
            v.update(|window, _| window.refresh());
            v.run_until_parked();
        }
        motion_clock::run_freely();
        let mut at = |name| v.debug_bounds(name).expect(name);
        let column = at("onboarding-actions");
        let inset = gpui::px(parts::COLUMN_PAD + space::XL);
        let (left, right) = (column.left() + inset, column.right() - inset);
        let wheel = at("theme-wheel");
        for name in [
            "theme-wheel",
            "onboarding-theme-intensity",
            "onboarding-theme-blur",
            "onboarding-theme-noise",
            "onboarding-theme-texture",
            "onboarding-theme-dial",
        ] {
            let control = at(name);
            assert!(
                control.left() >= left && control.right() <= right,
                "{name} is cut off: {control:?} in {left:?} to {right:?}"
            );
            assert!(name == "theme-wheel" || control.top() > wheel.bottom());
        }
    }

    fn theme(colors: [u32; 2]) -> ProfileTheme {
        let mut theme = preset_starting_theme(RgbaColor::hex(colors[0]));
        theme.look = theme
            .look
            .with_added_stop()
            .with_stop_color(1, ThemeColor::from_rgba(RgbaColor::hex(colors[1])));
        theme
    }

    #[test]
    fn the_wheel_shows_every_hue_out_to_its_edge_and_nothing_past_it() {
        let side = 40;
        let pixels = wheel_pixels(side);
        let at = |x: usize, y: usize| *pixels[(y * side + x) * 4..].first_chunk().unwrap();
        assert_eq!(at(0, 0), [0; 4]);
        let [b, g, r, a]: [u8; 4] = at(38, 20);
        assert!(
            a == 255 && r > 240 && g < 100 && b < 100,
            "red to the right"
        );
        let [b, g, r, _] = at(20, 20);
        assert!(
            r.abs_diff(g) < 12 && g.abs_diff(b) < 12,
            "grey in the middle"
        );
    }

    #[test]
    fn a_handle_is_picked_up_where_it_is_touched_and_moves_alone() {
        let theme = theme([0x3355FF, 0xB25B6B]);
        let stop = theme.look.stops[1];
        let touch = (stop.x + 0.03, stop.y);
        let held = handle_at(&theme.look.stops, touch).unwrap();
        assert_eq!(held.0, 1);
        let same = placed(&theme, None, held, touch).look.stops[1];
        assert!((same.x - stop.x).hypot(same.y - stop.y) < 1e-9);
        let moved = placed(&theme, None, held, (5.0, 0.5));
        assert_eq!(moved.look.stops[0], theme.look.stops[0]);
        let edge = moved.look.stops[1];
        assert!(((edge.x - 0.5).hypot(edge.y - 0.5) - 0.5).abs() < 1e-9);
        assert!((stop_lightness(&edge) - stop_lightness(&stop)).abs() < 1e-9);
        assert_eq!(handle_at(&theme.look.stops, (0.0, 0.0)), None);
    }

    #[test]
    fn no_colour_is_pulled_to_a_preset_but_the_profiles_own() {
        let start = preset_starting_theme(RgbaColor::hex(0x3355FF));
        for (_, x, y) in gesture::magnets() {
            let near = (x + 0.02, y);
            let next = placed(&start, Some(&start), (0, (0.0, 0.0)), near);
            let to = inside_circle(near);
            let got = (next.look.stops[0].x, next.look.stops[0].y);
            assert!((got.0 - to.0).hypot(got.1 - to.1) < 1e-9);
        }
        let home = &start.look.stops[0];
        let back = placed(
            &start,
            Some(&start),
            (0, (0.0, 0.0)),
            (home.x + 0.001, home.y),
        );
        assert_eq!(
            (back.look.stops[0].x, back.look.stops[0].y),
            (home.x, home.y)
        );
    }
}
