//! What starts us on Windows, for everything that starts us again: a pinned taskbar button, the
//! jump list, open at login. `savannah/windows/launch.rs` is that program. It names our data
//! folder, without which the engine would open a stock Ardia's.

use std::path::PathBuf;

pub fn program() -> std::io::Result<PathBuf> {
    let own = std::env::current_exe()?;
    let ours = own.with_file_name("Savannardia.exe");
    Ok(if ours.is_file() { ours } else { own })
}
