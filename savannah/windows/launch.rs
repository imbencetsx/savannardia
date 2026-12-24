#![windows_subsystem = "windows"]

use std::env;
use std::path::PathBuf;
use std::process::{Command, exit};

const FOLDER: &str = "savannardia";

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

fn main() {
    let Ok(exe) = env::current_exe() else {
        exit(1);
    };
    let target = exe.with_file_name("Ardia.exe");
    let mut command = Command::new(&target);
    command.args(env::args_os().skip(1));
    let has_data_dir = env::var_os("ARDIA_DATA_DIR").is_some_and(|dir| !dir.is_empty());
    if !has_data_dir && let Some(data_dir) = default_data_dir() {
        command.env("ARDIA_DATA_DIR", data_dir);
    }
    if command.spawn().is_err() {
        exit(1);
    }
}
