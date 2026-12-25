//! The app's half of Savannah's terminal on Linux and Windows: finds its program for the
//! panel in `ui/terminal.rs`.

use std::path::Path;

use ardia_ui::savannah::terminal as panel;

const PROGRAM: &str = if cfg!(target_os = "windows") {
    "Resources/Savannah/terminal/terminal.exe"
} else {
    "Resources/Savannah/terminal/terminal"
};

pub fn prepare(data_dir: &Path) {
    // With this, others than the user can press keys here (`synthetic_input.rs`).
    if std::env::var_os("ARDIA_TEST_INPUT").is_some() {
        return log::info!("[savannah] no terminal while keys can be made up");
    }
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(PROGRAM)));
    match program.filter(|program| program.is_file()) {
        Some(program) => panel::connect(panel::Terminal { program, data: data_dir.to_owned() }),
        None => log::info!("[savannah] this build has no terminal"),
    }
}
