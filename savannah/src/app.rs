//! What Savannah does as the app starts: opens its settings, watches them for
//! changes, and puts its own plugin where Ardia looks for plugins.

#![deny(unsafe_code, unused_must_use, unreachable_patterns)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ardia_engine::{BrowserEngine, EngineTabId};
use ardia_state::TabId;
use ardia_theme::savannah as settings;
use ardia_ui::media::share::TabShare;

use crate::folder_watch::FolderWatcher;
use crate::plugins::v3::{discovery, grants::GrantBook};
use crate::screen_share::Pending;

#[path = "desktop_icon.rs"]
pub(crate) mod desktop_icon;
#[path = "icon/tint.rs"]
pub(crate) mod icon_tint;
#[cfg(target_os = "macos")]
#[path = "icon/stays.rs"]
pub(crate) mod icon_stays;
#[cfg(target_os = "macos")]
#[path = "terminal.rs"]
mod terminal;
#[cfg(not(target_os = "macos"))]
#[path = "terminal_drawn.rs"]
mod terminal;

/// Beside an Ardia on Linux, where nothing else tells the two apart: its data, and its entry
/// among what opens at login. `savannah/linux/launch` names the same folder to the engine.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const FOLDER: &str = "savannardia";
pub(crate) const AUTOSTART: &str = "savannardia.desktop";

/// Who we are to Windows, beside a stock Ardia there. `savannah/release/setup.iss` registers the same names.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) mod windows {
    pub(crate) const NAME: &str = "Savannardia";
    pub(crate) const ID: &str = "imbencetsx.Savannardia";
    pub(crate) const PROG_ID: &str = "SavannardiaHTM";
    pub(crate) const DEFAULT_APPS: &str = "ms-settings:defaultapps?registeredAppUser=Savannardia";
    /// Answers for a pressed notification.
    pub(crate) const ACTIVATOR: u128 = 0x7c1f0d52_96be_4c0a_8d3b_5e2a91c47f36;
}
#[cfg(target_os = "windows")]
#[path = "launcher.rs"]
pub(crate) mod launcher;

const PLUGIN: &str = "savannah";
const STAMP: &str = ".savannah-build";
const PATIENCE: Duration = Duration::from_secs(5);

pub fn prepare(data_dir: &Path) {
    let file = data_dir.join(settings::FILE);
    settings::open(file.clone());
    let watcher = FolderWatcher::new(Box::new(|_| settings::reload()));
    watcher.watch(vec![file.to_string_lossy().into_owned()]);
    std::mem::forget(watcher);
    terminal::prepare(data_dir);
    if let Some(bundled) = bundled_plugin()
        && let Err(problem) = install(&bundled, data_dir)
    {
        log::warn!("[savannah] the plugin couldn't be installed: {problem}");
    }
}

/// Tells the page that asked for a share what to say it is (`ui/share.rs`).
/// The stream takes the engine a while to start, so this is there first.
pub(crate) fn share_starts(
    engine: &dyn BrowserEngine,
    page: EngineTabId,
    tab: &TabId,
    request: &Pending,
    share: Option<&TabShare>,
) {
    let itself = request.popup.is_none() && share.is_some_and(|share| share.captured == *tab);
    if let Some(expression) = ardia_ui::savannah::share::told(&request.view.origin, itself) {
        let params = serde_json::json!({ "expression": expression });
        drop(engine.devtools_call(page, "Runtime.evaluate", Some(params), PATIENCE));
    }
}

/// Where `savannah.sh build` puts it: in `Contents/Resources` on a Mac, in
/// `Resources` beside the program on Linux and Windows.
fn bundled_plugin() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .skip(1)
        .take(2)
        .map(|dir| dir.join("Resources/Savannah/plugin"))
        .find(|dir| dir.join("plugin.json").is_file())
}

fn install(bundled: &Path, data_dir: &Path) -> Result<(), String> {
    let plugins = data_dir.join(discovery::DATA_FOLDER);
    let installed = plugins.join(PLUGIN);
    let stamp = |dir: &Path| std::fs::read_to_string(dir.join(STAMP)).ok();
    if stamp(bundled).is_none() || stamp(bundled) != stamp(&installed) {
        let staged = plugins.join(".savannah-staged");
        let _ = std::fs::remove_dir_all(&staged);
        copy(bundled, &staged).map_err(|error| error.to_string())?;
        let _ = std::fs::remove_dir_all(&installed);
        std::fs::rename(&staged, &installed).map_err(|error| error.to_string())?;
    }
    let manifest = discovery::load(&installed, PLUGIN)
        .ok_or("no plugin.json")?
        .map_err(|problems| problems.join("; "))?;
    let mut book = GrantBook::load(data_dir);
    if book.get(PLUGIN).is_none() {
        book.turn_on_with_access(&manifest)?;
    } else {
        book.refresh_official_approved(&manifest)?;
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
