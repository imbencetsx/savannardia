//! What opens Savannardia on Windows: Ardia's own program, told our data folder. Both the engine
//! and `FOLDER` in savannah/src/app.rs need the same one. A test names one of its own.
#![windows_subsystem = "windows"]

use std::env;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, exit};

const FOLDER: &str = "savannardia";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineW() -> *const u16;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process: u32) -> i32;
}

fn default_data_dir() -> Option<PathBuf> {
    let local = env::var_os("LOCALAPPDATA")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .filter(|dir| !dir.is_empty())
                .map(|home| PathBuf::from(home).join("AppData").join("Local"))
        })?;
    Some(local.join(FOLDER))
}

/// What was passed after this program's own name, letter by letter: Windows hands a link or a file
/// over unquoted, after `--single-argument`.
fn passed() -> OsString {
    let line = unsafe {
        let line = GetCommandLineW();
        let length = (0..).take_while(|&at| *line.add(at) != 0).count();
        std::slice::from_raw_parts(line, length)
    };
    let mut quoted = false;
    let name = line.iter().position(|&unit| {
        quoted ^= unit == u16::from(b'"');
        !quoted && (unit == u16::from(b' ') || unit == u16::from(b'\t'))
    });
    OsString::from_wide(name.map_or(&[], |end| &line[end + 1..]))
}

fn main() {
    let Ok(exe) = env::current_exe() else {
        exit(1);
    };
    let mut command = Command::new(exe.with_file_name("Ardia.exe"));
    command.raw_arg(passed());
    let has_data_dir = env::var_os("ARDIA_DATA_DIR").is_some_and(|dir| !dir.is_empty());
    if !has_data_dir && let Some(data_dir) = default_data_dir() {
        command.env("ARDIA_DATA_DIR", data_dir);
    }
    let Ok(browser) = command.spawn() else {
        exit(1);
    };
    // Windows lets this program come to the front, as it was the one pressed. The browser is to.
    unsafe { AllowSetForegroundWindow(browser.id()) };
}
