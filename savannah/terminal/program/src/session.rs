//! An agent's session, which lasts until it is quit: unloading the agent, or
//! quitting the browser, ends the program, and the next start goes on with it.
//! As savannah/terminal/Session.swift does it on a Mac.
//!
//! All that is kept here is when it began, as the date of an empty file. The
//! agents keep what was said themselves, so the session is the last one that was
//! begun since, in the terminal's folder. Where one keeps it may change with an
//! update: then nothing is found, and it starts anew.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::agents::{Agent, Found, Places, home, output};
use crate::system;

impl Agent {
    fn mark(self, places: &Places) -> PathBuf {
        places.home.join("sessions").join(self.id())
    }

    /// Whether there is one to go back to.
    pub fn has_session(self, places: &Places) -> bool {
        self.mark(places).exists()
    }

    pub fn quit_session(self, places: &Places) {
        let _ = fs::remove_file(self.mark(places));
    }

    /// The session to go on with. None begins one.
    pub fn session(self, places: &Places, found: &Found) -> Option<String> {
        let mark = self.mark(places);
        if let Ok(began) = fs::metadata(&mark).and_then(|mark| mark.modified()) {
            return self.last(places, began, found);
        }
        let _ = fs::create_dir_all(places.home.join("sessions"));
        let _ = fs::write(&mark, "");
        None
    }

    fn last(self, places: &Places, began: SystemTime, found: &Found) -> Option<String> {
        let set = |name: &str, or: &str| std::env::var_os(name).map_or_else(|| home().join(or), PathBuf::from);
        let folder = places.folder.to_str()?;
        match self {
            Agent::Claude => {
                newest(&set("CLAUDE_CONFIG_DIR", ".claude").join("projects").join(project(folder)), "jsonl", began, |_| true)
            }
            Agent::Codex => {
                let ours = format!("\"cwd\":{}", serde_json::json!(folder));
                newest(&set("CODEX_HOME", ".codex").join("sessions"), "jsonl", began, |file| {
                    let mut start = Vec::new();
                    let read = fs::File::open(file).and_then(|file| file.take(4096).read_to_end(&mut start));
                    read.is_ok() && String::from_utf8_lossy(&start).contains(&ours)
                })
            }
            Agent::Opencode => {
                let mut list = found.command();
                list.args(["session", "list", "--standalone", "--format", "json", "-n", "20"]);
                let list = output(list, Duration::from_secs(8), None);
                let began = began.duration_since(UNIX_EPOCH).ok()?.as_millis() as f64;
                opencode(&list, folder, began)
            }
            Agent::Agy => {
                let kept = home().join(".gemini/antigravity-cli");
                let ours = conversations(&kept.join("conversation_summaries.db"), folder);
                newest(&kept.join("conversations"), "db", began, |file| id(file).is_some_and(|id| ours.contains(&id)))
            }
        }
    }
}

/// Claude Code's name for a folder.
fn project(folder: &str) -> String {
    let letter = |unit| u8::try_from(unit).ok().filter(u8::is_ascii_alphanumeric).map_or('-', char::from);
    folder.encode_utf16().map(letter).collect()
}

fn opencode(list: &[u8], folder: &str, began: f64) -> Option<String> {
    let list: serde_json::Value = serde_json::from_slice(list).ok()?;
    list.as_array()?
        .iter()
        .filter(|one| one["directory"].as_str().is_some_and(|directory| system::same_place(directory, folder)))
        .filter(|one| one["created"].as_f64().is_some_and(|created| created >= began))
        .max_by_key(|one| one["updated"].as_f64().unwrap_or(0.0) as u64)
        .and_then(|one| one["id"].as_str().map(str::to_owned))
}

/// The id at the end of a file's name.
fn id(file: &Path) -> Option<String> {
    let name = file.file_stem()?.to_str()?;
    let id = name.get(name.len().checked_sub(36)?..)?;
    let right = id.bytes().enumerate().all(|(at, byte)| match at {
        8 | 13 | 18 | 23 => byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    });
    right.then(|| id.to_owned())
}

/// The file last written to, of those made since and that `ours` takes, by its id.
fn newest(folder: &Path, kind: &str, began: SystemTime, ours: impl Fn(&Path) -> bool) -> Option<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, Ok(about)) = (entry.path(), entry.metadata()) else { continue };
            if about.is_dir() {
                folders.push(path);
                continue;
            }
            let Ok(written) = about.modified() else { continue };
            // Not every disk remembers when a file was made.
            let made = about.created().unwrap_or(written);
            if path.extension().is_some_and(|it| it == kind) && made >= began && id(&path).is_some() {
                found.push((written, path));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.iter().find(|(_, path)| ours(path)).and_then(|(_, path)| id(path))
}

/// Antigravity's conversations in the terminal's folder. They are in an SQLite
/// file, which is read with the system's own library, if there is one.
fn conversations(file: &Path, folder: &str) -> Vec<String> {
    const ASK: &CStr = c"SELECT conversation_id, workspace_uris FROM conversation_summaries WHERE parent_conversation_id = ''";
    type Open = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type Prepare = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
    type Step = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Text = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    const READ_ONLY: c_int = 1;
    const ROW: c_int = 100;

    let mut ids = Vec::new();
    let Some(file) = file.to_str().and_then(|file| CString::new(file).ok()) else { return ids };
    unsafe {
        let library = system::library(system::SQLITE);
        if library.is_null() {
            return ids;
        }
        let find = |name: &CStr| system::symbol(library, name);
        let (Some(open), Some(prepare), Some(step), Some(text), Some(finalize), Some(close)) = (
            find(c"sqlite3_open_v2"),
            find(c"sqlite3_prepare_v2"),
            find(c"sqlite3_step"),
            find(c"sqlite3_column_text"),
            find(c"sqlite3_finalize"),
            find(c"sqlite3_close"),
        ) else {
            return ids;
        };
        let open = std::mem::transmute::<*mut c_void, Open>(open);
        let prepare = std::mem::transmute::<*mut c_void, Prepare>(prepare);
        let step = std::mem::transmute::<*mut c_void, Step>(step);
        let text = std::mem::transmute::<*mut c_void, Text>(text);
        let finalize = std::mem::transmute::<*mut c_void, Step>(finalize);
        let close = std::mem::transmute::<*mut c_void, Step>(close);
        let (mut base, mut rows) = (std::ptr::null_mut(), std::ptr::null_mut());
        if open(file.as_ptr(), &mut base, READ_ONLY, std::ptr::null()) == 0
            && prepare(base, ASK.as_ptr(), -1, &mut rows, std::ptr::null_mut()) == 0
        {
            while step(rows) == ROW {
                let (id, places) = (text(rows, 0), text(rows, 1));
                if !id.is_null() && !places.is_null() {
                    let places = CStr::from_ptr(places).to_string_lossy().replace("\\/", "/");
                    if system::leads_to(&unescaped(&places), folder) {
                        ids.push(CStr::from_ptr(id).to_string_lossy().into_owned());
                    }
                }
            }
        }
        finalize(rows);
        close(base);
    }
    ids
}

/// An address without its %20s.
fn unescaped(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| address.get(at + 1..at + 3)).flatten();
        let code = code.filter(|code| code.bytes().all(|digit| digit.is_ascii_hexdigit()));
        if let Some(byte) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            out.push(byte);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(n: usize) -> String {
        format!("0000000{n}-0000-4000-8000-000000000000")
    }

    fn write(file: &Path, text: &str, written: SystemTime) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
        fs::File::options().write(true).open(file).unwrap().set_modified(written).unwrap();
    }

    #[test]
    fn a_session_goes_on_after_its_agent_was_unloaded_and_only_until_it_is_quit() {
        let root = std::env::temp_dir().join(format!("savannah-session-{}", std::process::id()));
        let places = Places::of(&root.join("My data.x"));
        // Nothing else in this program's tests reads these.
        unsafe {
            std::env::set_var(system::home_name(), &root);
            std::env::set_var("CLAUDE_CONFIG_DIR", root.join("claude"));
            std::env::set_var("CODEX_HOME", root.join("codex"));
        }
        let none = &Found { program: "/nonexistent".into(), first: Vec::new() };
        for agent in Agent::ALL {
            assert!(!agent.has_session(&places));
            assert_eq!(agent.session(&places, none), None);
            assert!(agent.has_session(&places));
            assert_eq!(agent.session(&places, none), None);
        }
        std::thread::sleep(Duration::from_millis(20));

        let later = |seconds| SystemTime::now() + Duration::from_secs(seconds);
        let folder = places.folder.to_str().unwrap().to_owned();
        let project = root.join("claude/projects").join(project(&folder));
        write(&project.join(name(2) + ".jsonl"), "", later(20));
        write(&project.join(name(3) + ".jsonl"), "", later(30));
        write(&project.join("notes.jsonl"), "", later(40));
        assert_eq!(Agent::Claude.session(&places, none), Some(name(3)));

        let day = root.join("codex/sessions/2026/01/02");
        write(&day.join(format!("rollout-{}.jsonl", name(4))), &format!("{{\"cwd\":{}}}", serde_json::json!(folder)), later(20));
        write(&day.join(format!("rollout-{}.jsonl", name(5))), "{\"cwd\":\"/elsewhere\"}", later(30));
        assert_eq!(Agent::Codex.session(&places, none), Some(name(4)));

        for agent in Agent::ALL {
            agent.quit_session(&places);
            assert!(!agent.has_session(&places));
            assert_eq!(agent.session(&places, none), None);
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn opencodes_last_session_here_since_it_began() {
        let list = br#"[{"id":"ses_old","directory":"/f","created":1000,"updated":99},
            {"id":"ses_other","directory":"/elsewhere","created":5000,"updated":98},
            {"id":"ses_first","directory":"/f","created":5000,"updated":10},
            {"id":"ses_ours","directory":"/f","created":5000,"updated":20}]"#;
        assert_eq!(opencode(list, "/f", 4000.0).as_deref(), Some("ses_ours"));
        assert_eq!(opencode(b"nothing", "/f", 0.0), None);
    }

    #[test]
    fn an_address_is_read_as_a_folder() {
        assert_eq!(unescaped("file:///My%20data.x/%zz%"), "file:///My data.x/%zz%");
        assert_eq!(unescaped("100%+1%é"), "100%+1%é");
    }

    #[test]
    fn a_folder_has_the_name_claude_code_gives_it() {
        // It is made in JavaScript, where 🦁 is two letters.
        assert_eq!(project("/home/őr/a.b_c1/🦁"), "-home--r-a-b-c1---");
        assert_eq!(project("e\u{301}"), "e-");
    }
}
