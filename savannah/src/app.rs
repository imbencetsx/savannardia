//! What Savannah does as the app starts: opens its settings, watches them for
//! changes, and puts its own plugin where Ardia looks for plugins.

use std::path::{Path, PathBuf};

use ardia_theme::savannah as settings;

use crate::folder_watch::FolderWatcher;
use crate::plugins::v3::{discovery, grants::GrantBook};

const PLUGIN: &str = "savannah";
const STAMP: &str = ".savannah-build";

pub fn prepare(data_dir: &Path) {
    settings::open(data_dir.join(settings::FILE));
    let Some(bundled) = bundled_plugin() else {
        return;
    };
    if let Err(problem) = install(&bundled, data_dir) {
        log::warn!("[savannah] the plugin couldn't be installed: {problem}");
    }
    let watcher = FolderWatcher::new(Box::new(|_| settings::reload()));
    watcher.watch(vec![data_dir.join(settings::FILE).to_string_lossy().into_owned()]);
    std::mem::forget(watcher);
}

/// `Contents/Resources/Savannah/plugin`, which `savannah.sh build` puts there.
fn bundled_plugin() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?.join("Resources/Savannah/plugin");
    dir.join("plugin.json").is_file().then_some(dir)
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
