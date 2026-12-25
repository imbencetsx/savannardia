//! The app's half of Savannah's terminal: finds its program and the view that
//! shows it (`ui/terminal.swift`) for the panel in `ui/terminal.rs`.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;

use ardia_ui::savannah::terminal as panel;
use objc2::msg_send;

const PROGRAM: &str = "Helpers/Terminal.app/Contents/MacOS/Terminal";
const LIBRARY: &CStr = c"@executable_path/../Frameworks/libardia_popovers.dylib";

type Prepare = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    extern "C" fn(isize),
    extern "C" fn(i32, i32, i32, i32),
    extern "C" fn(),
);

pub fn prepare(data_dir: &Path) {
    if connect(data_dir).is_none() {
        log::info!("[savannah] this build has no terminal");
    }
}

fn connect(data_dir: &Path) -> Option<()> {
    let exe = std::env::current_exe().ok()?;
    let program = exe.parent()?.parent()?.join(PROGRAM);
    if !program.is_file() {
        return None;
    }
    let library = unsafe { libc::dlopen(LIBRARY.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL | libc::RTLD_FIRST) };
    let find = |name: &CStr| {
        let found = unsafe { libc::dlsym(library, name.as_ptr()) };
        (!library.is_null() && !found.is_null()).then_some(found)
    };
    let (prepare, view, act) = unsafe {
        (
            std::mem::transmute::<*mut c_void, Prepare>(find(c"savannah_terminal_prepare")?),
            std::mem::transmute::<*mut c_void, panel::Make>(find(c"savannah_terminal_view")?),
            std::mem::transmute::<*mut c_void, panel::Act>(find(c"savannah_terminal_do")?),
        )
    };
    let program = CString::new(program.to_str()?).ok()?;
    let data = CString::new(data_dir.to_str()?).ok()?;
    panel::connect(panel::Terminal {
        prepare: Box::new(move || unsafe {
            prepare(program.as_ptr(), data.as_ptr(), panel::pressed, panel::changed, panel::asked)
        }),
        window: |window| {
            crate::host_window::backend::ns_window_of(window)
                .map_or(0, |window| unsafe { msg_send![&window, windowNumber] })
        },
        view,
        act,
    });
    Some(())
}
