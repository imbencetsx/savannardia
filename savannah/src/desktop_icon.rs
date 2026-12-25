//! The icon a Linux desktop shows for the app comes from its desktop entry, not
//! from the window: always on Wayland, and in GNOME's dock on X11 too. So a picked
//! icon goes into the person's own copies of our entries, which stand before the
//! installed ones. Picking Default takes the copies away.

/// `taken` is whether the windows took the icon themselves. On Linux a desktop
/// entry that shows it does as well.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[cfg(not(target_os = "linux"))]
pub(crate) fn follow(_id: &'static str, taken: Option<bool>) -> Option<bool> {
    taken
}

#[cfg(target_os = "linux")]
pub(crate) fn follow(id: &'static str, taken: Option<bool>) -> Option<bool> {
    if !crate::app_icon_choice::changes_the_bundle() {
        return taken;
    }
    let shown = entries::Places::of_this_person().is_some_and(|places| {
        entries::show(&places, id, artwork(id)).unwrap_or_else(|problem| {
            log::warn!("[savannah] the desktop entries couldn't take the icon: {problem}");
            false
        })
    });
    if shown { taken.map(|_| true) } else { taken }
}

#[cfg(target_os = "linux")]
fn artwork(id: &str) -> Option<&'static [u8]> {
    crate::app_icon_choice::VARIANTS.iter().find(|variant| variant.id == id)?.artwork
}

#[cfg(any(target_os = "linux", all(test, unix)))]
mod entries {
    use std::io::Result;
    use std::path::{Path, PathBuf};

    use super::super::FOLDER;

    /// In a copy of ours, so that one the person made is never touched.
    const OURS: &str = "X-Savannardia-Icon=";

    pub struct Places {
        /// `~/.local/share`
        pub own: PathBuf,
        /// Where programs are installed, the first of them first.
        pub installed: Vec<PathBuf>,
    }

    impl Places {
        #[cfg(target_os = "linux")]
        pub fn of_this_person() -> Option<Self> {
            let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
            let own = set("XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
                Some(PathBuf::from(set("HOME")?).join(".local/share"))
            })?;
            let installed = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
            Some(Places { own, installed: std::env::split_paths(&installed).collect() })
        }
    }

    fn ours(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension().is_some_and(|end| end == "desktop")
                    && path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| {
                        stem.strip_prefix(FOLDER).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
                    })
            })
            .collect()
    }

    fn put(to: &Path, bytes: &[u8]) -> Result<()> {
        let staged = to.with_extension("new");
        std::fs::write(&staged, bytes)?;
        std::fs::rename(staged, to)
    }

    /// Whether the desktop shows `id` now. `None` for its artwork is the installed icon.
    pub fn show(places: &Places, id: &str, artwork: Option<&[u8]>) -> Result<bool> {
        let own = places.own.join("applications");
        let marked = |path: &Path| {
            std::fs::read_to_string(path).is_ok_and(|text| text.lines().any(|line| line.starts_with(OURS)))
        };
        let Some(artwork) = artwork else {
            for copy in ours(&own).into_iter().filter(|copy| marked(copy)) {
                std::fs::remove_file(copy)?;
            }
            return Ok(true);
        };
        let Some(from) = places.installed.iter().map(|dir| ours(&dir.join("applications"))).find(|found| !found.is_empty())
        else {
            return Ok(false);
        };
        // A name of its own for each, as desktops keep a picture they have read.
        let picture = places.own.join(FOLDER).join(format!("app-icon-{id}.png"));
        std::fs::create_dir_all(places.own.join(FOLDER))?;
        std::fs::create_dir_all(&own)?;
        put(&picture, artwork)?;
        let mut shown = false;
        for entry in from {
            let Some(copy) = entry.file_name().map(|name| own.join(name)) else { continue };
            if copy.exists() && !marked(&copy) {
                continue;
            }
            let text = std::fs::read_to_string(&entry)?;
            put(&copy, with_icon(&text, id, &picture).as_bytes())?;
            shown |= entry.file_stem().is_some_and(|stem| stem == FOLDER);
        }
        Ok(shown)
    }

    /// `TryExec` hides a copy left behind when the app is taken out.
    fn with_icon(entry: &str, id: &str, picture: &Path) -> String {
        let mut out = String::new();
        for line in entry.lines() {
            if line.starts_with("Icon=") {
                out += &format!("Icon={}", picture.display());
            } else {
                out += line;
            }
            out.push('\n');
            if line == "[Desktop Entry]" {
                out += &format!("{OURS}{id}\n");
                if !entry.contains("\nTryExec=")
                    && let Some(program) = entry.lines().find_map(|line| line.strip_prefix("Exec="))
                    && let Some(program) = program.split(' ').next()
                    // A quoted one is a part of its path, which would hide the copy for good.
                    && !program.contains(['"', '\\', '%'])
                {
                    out += &format!("TryExec={program}\n");
                }
            }
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_program_with_a_space_in_its_path_doesnt_hide_the_copy() {
            let copy = |exec: &str| with_icon(&format!("[Desktop Entry]\nExec={exec}\n"), "plum", Path::new("/p.png"));
            assert!(copy("/opt/x %U").contains("\nTryExec=/opt/x\n"));
            assert!(!copy("\"/opt/my x/x\" %U").contains("TryExec"));
        }

        #[test]
        fn a_pick_goes_into_the_persons_own_entries_and_default_takes_it_out() {
            let dir = tempfile::tempdir().unwrap();
            let places = Places { own: dir.path().join("own"), installed: vec![dir.path().join("none"), dir.path().join("usr")] };
            let (usr, own) = (dir.path().join("usr/applications"), dir.path().join("own/applications"));
            std::fs::create_dir_all(&usr).unwrap();
            std::fs::create_dir_all(&own).unwrap();
            assert!(!show(&places, "plum", Some(b"png")).unwrap(), "nothing is installed");
            for name in ["savannardia", "savannardia-little", "savannardiaish", "ardia"] {
                let text = format!("[Desktop Entry]\nName={name}\nExec=/opt/x %U\nIcon=savannardia\n[Desktop Action new]\nExec=/opt/x --new\n");
                std::fs::write(usr.join(format!("{name}.desktop")), text).unwrap();
            }
            std::fs::write(own.join("savannardia-little.desktop"), "[Desktop Entry]\nName=mine\n").unwrap();

            assert!(show(&places, "plum", Some(b"png")).unwrap());
            let copy = std::fs::read_to_string(own.join("savannardia.desktop")).unwrap();
            let picture = dir.path().join("own/savannardia/app-icon-plum.png");
            assert_eq!(std::fs::read(&picture).unwrap(), b"png");
            assert_eq!(
                copy,
                format!("[Desktop Entry]\nX-Savannardia-Icon=plum\nTryExec=/opt/x\nName=savannardia\nExec=/opt/x %U\nIcon={}\n[Desktop Action new]\nExec=/opt/x --new\n", picture.display())
            );
            assert_eq!(std::fs::read_dir(&own).unwrap().count(), 2, "only our own entries");

            assert!(show(&places, "mono", Some(b"png")).unwrap());
            assert!(std::fs::read_to_string(own.join("savannardia.desktop")).unwrap().contains("app-icon-mono.png"));
            assert!(show(&places, "default", None).unwrap());
            assert!(!own.join("savannardia.desktop").exists());
            assert!(own.join("savannardia-little.desktop").exists(), "the person's own stays");
        }
    }
}
