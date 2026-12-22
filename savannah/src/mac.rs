//! Liquid Glass under a window. Ardia keeps, at the bottom of each window, a
//! frosted view and over it a view with the profile's tint, colours and
//! grain. Ours goes between the two, and the frosted one is seen through.
//! They are found by class name: were Ardia to rename them, the window
//! simply stays frosted.

use std::cell::RefCell;
use std::collections::HashSet;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSRect, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const FROSTED: &str = "GPUIBackdropBlurView";
const LOOK: &str = "GPUIBackdropHostView";
const LIQUID: &std::ffi::CStr = c"NSGlassEffectView";
const FULL_SCREEN: usize = 1 << 14;
const SIZED_WITH_WINDOW: usize = (1 << 1) | (1 << 4);
const ABOVE: isize = 1;
const NEVER_ADAPTS: isize = 1;
/// How much of the black or white Ardia lays over frosted glass is left over
/// Liquid Glass, which brings a body of its own. White takes little to read
/// on; black needs most of it, or a bright wallpaper washes the sidebar out.
const WHITE_LEFT: f32 = 0.5;
const BLACK_LEFT: f32 = 0.9;

thread_local! {
    static STANDING: RefCell<HashSet<usize>> = RefCell::default();
}

pub fn ground(window: &gpui::Window, on: bool) {
    let Some(host) = host(window) else {
        return;
    };
    let key = Retained::as_ptr(&host) as usize;
    let standing = STANDING.with(|windows| windows.borrow().contains(&key));
    if !on && !standing {
        return;
    }
    let on = on && !unsafe { full_screen(&host) };
    let stands = unsafe { lay(&host, on) };
    STANDING.with(|windows| {
        if stands {
            windows.borrow_mut().insert(key);
        } else {
            windows.borrow_mut().remove(&key);
        }
    });
}

fn host(window: &gpui::Window) -> Option<Retained<AnyObject>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    let view = appkit.ns_view.as_ptr().cast::<AnyObject>();
    unsafe { msg_send![view, superview] }
}

unsafe fn full_screen(view: &AnyObject) -> bool {
    let window: Option<Retained<AnyObject>> = unsafe { msg_send![view, window] };
    window.is_some_and(|window| {
        let style: usize = unsafe { msg_send![&*window, styleMask] };
        style & FULL_SCREEN != 0
    })
}

/// Puts the glass in place or removes it. Says whether it stands.
unsafe fn lay(host: &AnyObject, on: bool) -> bool {
    unsafe {
        let Some(class) = AnyClass::get(LIQUID) else {
            return false;
        };
        let views: Retained<NSArray<AnyObject>> = msg_send![host, subviews];
        let named = |name: &str| {
            views
                .iter()
                .filter(|view| view.class().name().to_str() == Ok(name))
                .collect::<Vec<_>>()
        };
        let (frosted, look) = (named(FROSTED), named(LOOK));
        let standing = views.iter().find(|view| std::ptr::eq(view.class(), class));
        let on = on && !frosted.is_empty();

        for view in &frosted {
            let _: () = msg_send![&**view, setAlphaValue: if on { 0.0f64 } else { 1.0 }];
        }
        if let Some(look) = look.first() {
            let layer: Option<Retained<AnyObject>> = msg_send![&**look, layer];
            // An inactive window's opaque backing, and the content's base tint.
            let backing = layer.as_deref().and_then(|layer| sublayer(layer, 0));
            let content = layer.as_deref().and_then(|layer| sublayer(layer, 1));
            let base = content.as_deref().and_then(|content| sublayer(content, 0));
            let dark = frosted.first().is_some_and(|view| dark(view));
            for (layer, left) in [
                (backing, 0.0),
                (base, if dark { BLACK_LEFT } else { WHITE_LEFT }),
            ] {
                if let Some(layer) = layer {
                    let _: () = msg_send![&*layer, setOpacity: if on { left } else { 1.0f32 }];
                }
            }
        }

        match (standing, frosted.last()) {
            (Some(glass), Some(under)) if on => wear(&glass, under),
            (None, Some(under)) if on => {
                let bounds: NSRect = msg_send![host, bounds];
                let glass: Retained<AnyObject> =
                    msg_send![msg_send![class, alloc], initWithFrame: bounds];
                let _: () = msg_send![&*glass, setAutoresizingMask: SIZED_WITH_WINDOW];
                let steady: Bool =
                    msg_send![&*glass, respondsToSelector: sel!(set_adaptiveAppearance:)];
                if steady.as_bool() {
                    let _: () = msg_send![&*glass, set_adaptiveAppearance: NEVER_ADAPTS];
                }
                wear(&glass, under);
                let _: () =
                    msg_send![host, addSubview: &*glass, positioned: ABOVE, relativeTo: &**under];
            }
            (Some(glass), _) => {
                let _: () = msg_send![&*glass, removeFromSuperview];
            }
            _ => {}
        }
        on
    }
}

unsafe fn sublayer(layer: &AnyObject, index: usize) -> Option<Retained<AnyObject>> {
    unsafe {
        let layers: Option<Retained<NSArray<AnyObject>>> = msg_send![layer, sublayers];
        layers
            .filter(|layers| index < layers.len())
            .map(|layers| layers.objectAtIndex(index))
    }
}

unsafe fn dark(view: &AnyObject) -> bool {
    unsafe {
        let appearance: Option<Retained<AnyObject>> = msg_send![view, appearance];
        appearance.is_some_and(|appearance| {
            let name: Retained<NSString> = msg_send![&*appearance, name];
            name.to_string().contains("Dark")
        })
    }
}

/// Dark or light as the profile is shown, which the frosted view knows.
unsafe fn wear(glass: &AnyObject, frosted: &AnyObject) {
    unsafe {
        let wanted: Option<Retained<AnyObject>> = msg_send![frosted, appearance];
        let worn: Option<Retained<AnyObject>> = msg_send![glass, appearance];
        if wanted.as_deref().map(std::ptr::from_ref) != worn.as_deref().map(std::ptr::from_ref) {
            let _: () = msg_send![glass, setAppearance: wanted.as_deref()];
        }
    }
}
