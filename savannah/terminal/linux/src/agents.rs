//! What the terminal can run: these four, started as below and in no other way.
//! The same as savannah/terminal/Agents.swift for the Mac; change both together.
//!
//! An agent reads pages through savannardia's MCP server, and a page can try to
//! talk it into things. So each starts without a shell and without the other
//! servers of its user, in a folder of its own. That is what keeps a page from
//! running anything here, so an agent that can't be started like that isn't.
//! Within that they work without asking, unless `terminalNeverAsks` is off:
//! with the browser, and with files in their own folder. Never pass a flag that
//! skips every question: those also allow what isn't named here.

use std::ffi::OsString;
use std::io::{Read as _, Write as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Opencode,
    Agy,
}

/// Where the terminal keeps its things, in the browser's data folder.
pub struct Places {
    pub data: PathBuf,
    pub home: PathBuf,
    pub folder: PathBuf,
}

impl Places {
    pub fn of(data: &Path) -> Self {
        let home = data.join("terminal");
        Places { data: data.to_owned(), folder: home.join("files"), home }
    }

    pub fn here() -> Self {
        Self::of(Path::new(&std::env::var_os("ARDIA_DATA_DIR").unwrap_or_default()))
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// "Never ask" in the settings. Settings that can't be read count as off.
fn never_asks(data: &Path) -> bool {
    let Ok(text) = std::fs::read(data.join("savannah.json")) else { return true };
    let Ok(Value::Object(settings)) = serde_json::from_slice(&text) else { return false };
    settings.get("terminalNeverAsks").and_then(Value::as_bool).unwrap_or(true)
}

/// Beside this program: it is in Resources/Savannah/terminal of the browser.
fn beside(name: &str) -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name(name)
}

/// The browser's own command, which is its MCP server too.
fn command() -> String {
    let folder = beside("").parent().map(Path::to_owned).unwrap_or_default();
    folder.join("savannardia").to_string_lossy().into_owned()
}

/// How to use the browser and find the page the user is on, which every agent
/// starts with. It comes from the app, so nothing an agent writes changes it.
fn lesson() -> String {
    std::fs::read_to_string(beside("browser.md")).unwrap_or_default()
}

const SERVER: &str = "savannardia";

/// Where agents install themselves, for a PATH that is only set for interactive shells.
const FOLDERS: [&str; 6] =
    [".local/bin", ".opencode/bin", ".bun/bin", ".npm-global/bin", ".volta/bin", ".local/share/pnpm"];

/// What the login shell sets up, PATH above all: a program the desktop started
/// has next to none of it. Not an interactive one, whose settings may do anything.
pub fn read_shell() -> Vec<(OsString, OsString)> {
    use std::os::unix::ffi::OsStringExt as _;
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mark = format!("savannah-{}", std::process::id());
    let ask = format!("printf '%s\\0' {mark}; /usr/bin/env -0; printf '%s' {mark}");
    let said = output(Path::new(&shell), &["-lc", &ask], Duration::from_secs(5), Some(mark.as_bytes()));
    let mut parts = said.split(|byte| *byte == 0).skip_while(|part| !part.ends_with(mark.as_bytes()));
    parts.next();
    let mut read: Vec<(OsString, OsString)> = parts
        .filter_map(|part| {
            let equals = part.iter().position(|byte| *byte == b'=')?;
            let name = std::str::from_utf8(&part[..equals]).ok()?;
            let own = ["ARDIA_DATA_DIR", "PWD", "OLDPWD", "SHLVL", "TERM", "_"];
            let taken = own.contains(&name) || name.starts_with("LD_") || name.starts_with("SAVANNAH_");
            (!taken).then(|| (name.into(), OsString::from_vec(part[equals + 1..].to_vec())))
        })
        .collect();
    let at = read.iter().position(|(name, _)| name == "PATH");
    let path = at.map(|at| read.remove(at).1).or_else(|| std::env::var_os("PATH"));
    let mut folders: Vec<PathBuf> = path.iter().flat_map(std::env::split_paths).collect();
    folders.extend(FOLDERS.iter().map(|folder| home().join(folder)));
    // nvm puts its own in PATH for interactive shells only. The newest is what it would most likely be.
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(home().join(".nvm/versions/node"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|node| node.path().join("bin"))
        .collect();
    let version = |node: &PathBuf| -> Vec<u32> {
        let name = node.parent().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
        name.unwrap_or_default().trim_start_matches('v').split('.').filter_map(|part| part.parse().ok()).collect()
    };
    nodes.sort_by_key(version);
    folders.extend(nodes.into_iter().next_back());
    folders.extend(["/usr/local/bin", "/snap/bin"].map(PathBuf::from));
    if let Ok(path) = std::env::join_paths(folders) {
        read.push(("PATH".into(), path));
    }
    read
}

/// What a program prints in the time it is given. `end` comes twice, and nothing is waited for after
/// it: what a shell starts in the background may keep its output open for good.
pub fn output(path: &Path, arguments: &[&str], patience: Duration, end: Option<&[u8]>) -> Vec<u8> {
    let started = Command::new(path)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    let Ok(mut child) = started else { return Vec::new() };
    let Some(mut said) = child.stdout.take() else { return Vec::new() };
    let (send, receive) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut part = [0; 8192];
        while let Ok(read @ 1..) = said.read(&mut part) {
            if send.send(part[..read].to_vec()).is_err() {
                break;
            }
        }
    });
    let late = std::time::Instant::now() + patience;
    let mut output = Vec::new();
    while let Ok(more) = receive.recv_timeout(late.saturating_duration_since(std::time::Instant::now())) {
        output.extend(more);
        let times = |end: &[u8]| output.windows(end.len()).filter(|part| *part == end).count();
        if end.is_some_and(|end| times(end) >= 2) {
            break;
        }
    }
    if !matches!(child.try_wait(), Ok(Some(_))) && std::time::Instant::now() >= late {
        unsafe { libc::kill(-(child.id() as i32), libc::SIGTERM) };
    }
    std::thread::spawn(move || child.wait());
    output
}

fn stop(why: &str) -> ! {
    println!("{why}");
    std::process::exit(1)
}

/// Becomes the agent that `SAVANNAH_AGENT` names, in the terminal it is in.
pub fn become_agent() -> ! {
    let named = std::env::var("SAVANNAH_AGENT").ok();
    let agent = Agent::ALL.into_iter().find(|agent| Some(agent.id()) == named.as_deref());
    let Some((agent, path)) = agent.and_then(|agent| Some((agent, agent.path()?))) else {
        stop("That agent isn't installed.")
    };
    let places = Places::here();
    let _ = std::env::set_current_dir(&places.folder);
    let session = agent.session(&places, &path);
    let mut program = Command::new(&path);
    program.env_remove("SAVANNAH_AGENT");
    agent.lock(&mut program, &places, &path, session);
    let _ = program.exec();
    stop(&format!("{} couldn't be started.", agent.name()))
}

impl Agent {
    pub const ALL: [Agent; crate::link::AGENTS] = [Agent::Claude, Agent::Codex, Agent::Opencode, Agent::Agy];

    pub fn id(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Opencode => "opencode",
            Agent::Agy => "agy",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Opencode => "OpenCode",
            Agent::Agy => "Antigravity",
        }
    }

    pub fn path(self) -> Option<PathBuf> {
        use std::os::unix::fs::PermissionsExt as _;
        let runs = |file: &PathBuf| {
            file.is_absolute()
                && file.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
        };
        std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join(self.id())).find(runs)
    }

    fn lock(self, program: &mut Command, places: &Places, path: &Path, session: Option<String>) {
        let (command, lesson) = (command(), lesson());
        let data = places.data.to_string_lossy();
        let free = never_asks(&places.data);
        match self {
            Agent::Claude => {
                let tools = json!({"mcpServers": {SERVER: {"command": command, "args": ["mcp"], "env": {"ARDIA_DATA_DIR": data}}}});
                program.args(["--restricted", "--strict-mcp-config", "--mcp-config", &tools.to_string()]);
                program.args(["--append-system-prompt", &lesson]);
                if free {
                    // What isn't in the list is refused then.
                    let allowed = format!("mcp__{SERVER},Read,Glob,Grep,Edit,Write,WebSearch");
                    program.args(["--permission-mode", "dontAsk", "--allowed-tools", &allowed]);
                }
                program.args(session.iter().flat_map(|session| ["--resume", session]));
            }
            Agent::Codex => {
                // It adds to the servers in its settings, so the others are turned off by name.
                // Those of plugins go with the plugins, and can't be named.
                let off: Vec<String> = [
                    "shell_tool", "unified_exec", "shell_snapshot", "plugins", "hooks", "apps",
                    "computer_use", "browser_use", "browser_use_external", "in_app_browser", "in_app_local_automation",
                    "tui_workspace", "skill_mcp_dependency_install",
                ]
                .iter()
                .flat_map(|feature| ["-c".to_owned(), format!("features.{feature}=false")])
                .collect();
                let ask: Vec<&str> = off.iter().map(String::as_str).chain(["mcp", "list", "--json"]).collect();
                let Some(servers) = servers(&output(path, &ask, Duration::from_secs(20), None)) else {
                    stop("Codex's other MCP servers couldn't be turned off, so it wasn't started.")
                };
                let ours = format!("mcp_servers.{SERVER}");
                // Its own server, which can start other threads and those without these limits, isn't listed.
                let its = "mcp_servers.codex_tui={url=\"http://127.0.0.1:1\",enabled=false}".to_owned();
                let mut settings = vec![its, format!("developer_instructions={}", json!(lesson))];
                settings.extend(servers.iter().filter(|name| *name != SERVER).map(|name| format!("mcp_servers.{name}.enabled=false")));
                settings.extend([
                    format!("{ours}.command={}", json!(command)),
                    format!("{ours}.args=[\"mcp\"]"),
                    format!("{ours}.enabled=true"),
                    format!("{ours}.env={{ARDIA_DATA_DIR={}}}", json!(data)),
                ]);
                if free {
                    settings.extend([
                        format!("{ours}.default_tools_approval_mode=\"approve\""),
                        "sandbox_workspace_write.exclude_slash_tmp=true".to_owned(),
                        "sandbox_workspace_write.exclude_tmpdir_env_var=true".to_owned(),
                    ]);
                }
                let (sandbox, ask) = if free { ("workspace-write", "never") } else { ("read-only", "on-request") };
                program.args(session.iter().flat_map(|session| ["resume", session]));
                program.args(["--sandbox", sandbox, "--ask-for-approval", ask, "--no-daemon"]);
                program.args(off).args(settings.iter().flat_map(|setting| ["-c", setting]));
            }
            Agent::Opencode => {
                let mut may = json!({
                    "*": "ask", "read": "allow", "list": "allow", "glob": "allow", "grep": "allow",
                    "bash": "deny", "webfetch": "deny", "external_directory": "deny",
                });
                if free {
                    // The servers of the user's own settings are there too, and still ask.
                    for tool in [&format!("{SERVER}_*"), "edit", "websearch", "task", "todowrite", "question"] {
                        may[tool] = json!("allow");
                    }
                }
                let settings = json!({
                    "permission": may,
                    "instructions": [beside("browser.md")],
                    "mcp": {SERVER: {
                        "type": "local", "enabled": true, "command": [command, "mcp"],
                        "environment": {"ARDIA_DATA_DIR": data},
                    }},
                });
                program.env("OPENCODE_CONFIG_CONTENT", settings.to_string()).arg("--standalone");
                // Settings and plugins in its folder, which it could have written itself.
                program.env("OPENCODE_DISABLE_PROJECT_CONFIG", "1");
                program.args(session.iter().flat_map(|session| ["--session", session]));
            }
            Agent::Agy => {
                offer_server(places, path, &command);
                // The name of a file only Antigravity reads.
                let _ = std::fs::write(places.folder.join("GEMINI.md"), lesson);
                // In .agents are hooks, which are commands.
                let folder = places.folder.to_string_lossy();
                let mut rules = json!({"deny": ["command(*)", format!("write_file({folder}/.agents)"), format!("write_file({folder}/.gemini)")]});
                if free {
                    rules["allow"] = json!([format!("mcp({SERVER}/*)"), format!("read_file({folder})"), format!("write_file({folder})")]);
                }
                let settings = json!({"permissions": rules, "enableTerminalSandbox": true});
                program.args(["--sandbox", "--settings", &settings.to_string()]);
                program.args(session.iter().flat_map(|session| ["--conversation", session]));
            }
        }
    }
}

/// The names of Codex's servers, or none if any can't be turned off by it.
fn servers(list: &[u8]) -> Option<Vec<String>> {
    let list: Value = serde_json::from_slice(list).ok()?;
    let plain = |name: &str| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte));
    list.as_array()?.iter().map(|server| server["name"].as_str().filter(|name| plain(name)).map(str::to_owned)).collect()
}

/// Antigravity takes MCP servers from its own settings only, so it asks before it changes those.
fn offer_server(places: &Places, path: &Path, command: &str) {
    let settings = std::fs::read_to_string(home().join(".gemini/config/mcp_config.json")).unwrap_or_default();
    let asked = places.home.join("agy-asked");
    if settings.contains(&format!("\"{SERVER}\"")) || asked.exists() {
        return;
    }
    println!("Antigravity only uses MCP servers from its own settings.");
    print!("Add savannardia there, so it can use this browser? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    if !matches!(std::io::stdin().read_line(&mut answer), Ok(1..)) {
        std::process::exit(0);
    }
    let _ = std::fs::write(asked, "");
    if answer.to_lowercase().starts_with('y') {
        output(path, &["mcp", "add", SERVER, command, "mcp"], Duration::from_secs(20), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(agent: Agent, settings: &str) -> String {
        let data = std::env::temp_dir().join(format!("savannah-asks-{}-{}", std::process::id(), agent.id()));
        let places = Places::of(&data);
        std::fs::create_dir_all(&places.folder).unwrap();
        std::fs::write(places.home.join("agy-asked"), "").unwrap();
        std::fs::write(data.join("savannah.json"), settings).unwrap();
        let mut program = Command::new("agent");
        agent.lock(&mut program, &places, Path::new("/bin/false"), None);
        std::fs::remove_dir_all(data).unwrap();
        format!("{program:?} {:?}", program.get_envs().collect::<Vec<_>>()).replace(['\\', '"'], "")
    }

    #[test]
    fn agents_only_ask_when_told_to_and_never_get_a_shell() {
        for (agent, free, locked) in [
            (Agent::Claude, "dontAsk", "--restricted"),
            (Agent::Opencode, "savannardia_*", "bash:deny"),
            (Agent::Agy, "mcp(savannardia/*)", "command(*)"),
        ] {
            for settings in ["{}", r#"{"terminalNeverAsks":true}"#] {
                assert!(started(agent, settings).contains(free), "{agent:?} {settings}");
            }
            for settings in ["", "[]", r#"{"terminalNeverAsks":false}"#] {
                assert!(!started(agent, settings).contains(free), "{agent:?} {settings}");
            }
            let begun = started(agent, "{}");
            assert!(begun.contains(locked), "{begun}");
            assert!(!begun.contains("dangerously") && !begun.contains("--auto"), "{begun}");
        }
    }

    #[test]
    fn codex_only_starts_when_every_other_server_can_be_turned_off() {
        assert_eq!(servers(br#"[{"name":"a-b"},{"name":"c_1"}]"#), Some(vec!["a-b".into(), "c_1".into()]));
        assert_eq!(servers(b"[]"), Some(vec![]));
        for list in [&b""[..], b"no", b"{}", br#"[{"name":"a.b"}]"#, br#"[{"name":""}]"#, br#"[{}]"#] {
            assert_eq!(servers(list), None);
        }
    }

    #[test]
    fn a_shell_that_leaves_something_running_isnt_waited_for() {
        let began = std::time::Instant::now();
        let said = output(Path::new("/bin/sh"), &["-c", "printf mm; sleep 9 & printf mm"], Duration::from_secs(8), Some(b"mm"));
        assert_eq!(said, b"mmmm");
        assert!(began.elapsed() < Duration::from_secs(4));
    }
}
