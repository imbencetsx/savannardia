//! The whole program, as the browser has it: an agent that only starts the system's
//! shell runs in it, what is typed there comes back, and nothing of it stays.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Once;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(40);

struct Terminal {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<String>,
    seen: String,
    root: PathBuf,
    data: PathBuf,
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

/// The words of a line that says what is on the screen.
fn words(line: &str) -> String {
    let runs = line.strip_prefix("row ").unwrap_or("").split(' ').skip(1);
    let text = runs.filter_map(|run| run.rsplit(':').next()).flat_map(|digits| {
        digits.as_bytes().chunks(2).filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
    });
    String::from_utf8_lossy(&text.collect::<Vec<_>>()).into_owned()
}

fn write(file: PathBuf, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// An agent as npm installs one on Windows. It leaves something running beside its shell.
#[cfg(windows)]
fn install(home: &Path) {
    let folder = home.join(r"AppData\Roaming\npm");
    let shim = "@ECHO off\r\n\"node\"  \"%dp0%\\node_modules\\fake\\cli.js\" %*\r\n";
    write(folder.join("claude.cmd"), shim);
    write(
        folder.join(r"node_modules\fake\cli.js"),
        r#"const { spawn } = require("node:child_process");
        const left = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
        const shell = spawn("cmd.exe", ["/d", "/q"], { stdio: "inherit" });
        require("node:fs").writeFileSync(process.env.TEST_PIDS + "-args", process.argv.slice(2).join("\0"));
        require("node:fs").writeFileSync(process.env.TEST_PIDS, [process.pid, left.pid, shell.pid].join(" "));
        shell.on("exit", () => process.exit(0));"#,
    );
}

#[cfg(unix)]
fn install(home: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    let agent = home.join(".local/bin/claude");
    write(agent.clone(), "#!/bin/sh\nprintf '%s\\0' \"$@\" >\"$TEST_PIDS-args\"\nsleep 600 &\necho $$ $! >\"$TEST_PIDS\"\nexec /bin/sh\n");
    std::fs::set_permissions(agent, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(windows)]
fn running(ids: &str) -> String {
    // Windows gives a number out again, so an older program can name one of these as what started it.
    let ask = format!(
        "$since = (Get-Process -Id {1}).StartTime; Get-CimInstance Win32_Process | Where-Object {{ $_.CreationDate -ge $since -and ($_.ProcessId -in {0} -or $_.ParentProcessId -in {0}) }} | ForEach-Object {{ $_.Name }}",
        ids.split_whitespace().collect::<Vec<_>>().join(","),
        std::process::id()
    );
    let said = Command::new("powershell.exe").args(["-NoProfile", "-Command", &ask]).output().unwrap();
    assert!(said.status.success());
    String::from_utf8_lossy(&said.stdout).trim().to_owned()
}

#[cfg(unix)]
fn running(ids: &str) -> String {
    let alive = |id: &&str| {
        let state = std::fs::read_to_string(format!("/proc/{id}/stat")).unwrap_or_default();
        !state.is_empty() && !state.contains(") Z")
    };
    ids.split_whitespace().filter(alive).collect::<Vec<_>>().join(" ")
}

fn is_gone(ids: &str) {
    let late = Instant::now() + Duration::from_secs(10);
    loop {
        let left = running(ids);
        if left.is_empty() {
            return;
        }
        assert!(Instant::now() < late, "still there: {left}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

impl Terminal {
    fn start(name: &str, sees: bool) -> Self {
        let root = std::env::temp_dir().join(format!("savannah-program-{name}-{}", std::process::id()));
        let (home, data) = (root.join("home"), root.join("da ta & echo %OS% ^ !x!"));
        std::fs::create_dir_all(&data).unwrap();
        install(&home);
        // The tests run side by side, and Windows lets only one of them write a file.
        static LESSONS: Once = Once::new();
        LESSONS.call_once(|| {
            for lesson in ["browser.md", "blind.md"] {
                let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(lesson);
                std::fs::copy(from, Path::new(env!("CARGO_BIN_EXE_terminal")).with_file_name(lesson)).unwrap();
            }
        });
        if sees {
            write(data.join("ProgramsV3/cli/current/bin/ardia.exe"), "");
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_terminal"));
        command
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("APPDATA", home.join(r"AppData\Roaming"))
            .env("LOCALAPPDATA", home.join(r"AppData\Local"))
            .env("ARDIA_DATA_DIR", &data)
            .env("TEST_PIDS", root.join("pids"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let (send, from) = channel();
        let said = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || said.lines().map_while(Result::ok).all(|line| send.send(line).is_ok()));
        let to = child.stdin.take();
        let mut terminal = Terminal { child, to, from, seen: String::new(), root, data };
        for line in ["size 100 30 8 17", "look 1 1973792", "show 1", "focus 1"] {
            terminal.say(line);
        }
        terminal
    }

    fn say(&mut self, line: &str) {
        self.to.as_mut().unwrap().write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    fn type_in(&mut self, text: &str) {
        self.say(&format!("key 1 0 - {}", hex(text)));
        self.say(&format!("key 1 0 {} -", hex("enter")));
    }

    fn hears(&mut self, what: &str, is: impl Fn(&str) -> bool) -> String {
        let late = Instant::now() + PATIENCE;
        loop {
            match self.from.recv_timeout(late.saturating_duration_since(Instant::now())) {
                Ok(line) => {
                    let words = words(&line);
                    self.seen.push_str(&format!("{line}\n  {words}\n"));
                    if is(&line) || is(&words) {
                        return line;
                    }
                }
                Err(_) => panic!("never came: {what}\n{}", self.seen),
            }
        }
    }

    /// Whether an agent is there, runs and has a session, and which is shown.
    fn tells(&mut self, state: &str) {
        self.hears(state, |line| line == state);
    }

    fn starts(&mut self) -> String {
        let pids = self.root.join("pids");
        let _ = std::fs::remove_file(&pids);
        self.say("pick 0");
        // Its session begins a moment after it does.
        self.hears("that it runs", |line| matches!(line, "agents 1 1 0 0" | "agents 1 1 1 0"));
        let late = Instant::now() + PATIENCE;
        loop {
            match std::fs::read_to_string(&pids) {
                Ok(ids) if !ids.is_empty() => return ids,
                _ => assert!(Instant::now() < late, "the agent didn't start\n{}", self.seen),
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn echoes(&mut self) {
        let (typed, back) = if cfg!(windows) { ("echo ő-%OS%", "ő-Windows_NT") } else { ("echo ő-$((40+2))", "ő-42") };
        self.type_in(typed);
        // After the prompt, if the shell was slower to show it than this was to type.
        self.hears(back, |words| words.trim_end().ends_with(back));
    }
}

/// What the agent was started with is what this program gave it, whatever a shell would make of it.
#[test]
fn an_agent_gets_its_lock_word_for_word() {
    let mut terminal = Terminal::start("lock", true);
    terminal.tells("agents 1 0 0 -1");
    terminal.starts();
    let given = std::fs::read_to_string(terminal.root.join("pids-args")).unwrap();
    let given: Vec<&str> = given.trim_end_matches('\0').split('\0').collect();
    assert_eq!(given[..3], ["--restricted", "--strict-mcp-config", "--mcp-config"]);
    let servers: serde_json::Value = serde_json::from_str(given[3]).unwrap();
    let ours = &servers["mcpServers"]["savannardia"];
    assert_eq!(ours["env"]["ARDIA_DATA_DIR"].as_str(), terminal.data.to_str());
    assert_eq!(ours["args"], serde_json::json!(["mcp"]));
    let lesson = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../browser.md")).unwrap();
    assert_eq!(given[4..6], ["--append-system-prompt", &lesson]);
    let allowed = "mcp__savannardia,Read,Glob,Grep,Edit,Write,WebSearch";
    assert_eq!(given[6..], ["--permission-mode", "dontAsk", "--allowed-tools", allowed]);
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn what_is_typed_comes_back_and_nothing_stays_when_the_browser_goes() {
    let mut terminal = Terminal::start("whole", false);
    terminal.hears("whether agents see the browser", |line| line == if cfg!(windows) { "blind 1" } else { "blind 0" });
    terminal.tells("agents 1 0 0 -1");

    let ids = terminal.starts();
    terminal.echoes();
    terminal.say("size 70 20 8 17");
    terminal.type_in(if cfg!(windows) { "mode con" } else { "stty size" });
    terminal.hears("its new size", |words| {
        let words: Vec<&str> = words.split_whitespace().collect();
        words == if cfg!(windows) { ["Columns:", "70"] } else { ["20", "70"] }
    });
    assert_ne!(running(&ids), "", "the check for what runs finds nothing at all");
    terminal.say("unload 0");
    terminal.tells("agents 1 0 1 -1");
    is_gone(&ids);

    let ids = terminal.starts();
    terminal.echoes();
    terminal.type_in("exit");
    terminal.hears("its end", |words| words.contains("It has ended."));
    terminal.say(&format!("key 1 0 {} -", hex("enter")));
    terminal.tells("agents 1 0 0 -1");
    is_gone(&ids);

    let ids = terminal.starts();
    terminal.echoes();
    let all = format!("{ids} {}", terminal.child.id());
    terminal.to = None;
    let late = Instant::now() + Duration::from_secs(10);
    while terminal.child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < late, "it stays without the browser");
        std::thread::sleep(Duration::from_millis(50));
    }
    is_gone(&all);
}

#[cfg(windows)]
#[test]
fn nothing_stays_when_the_program_itself_is_killed() {
    let mut terminal = Terminal::start("killed", false);
    terminal.tells("agents 1 0 0 -1");
    let ids = terminal.starts();
    terminal.echoes();
    let all = format!("{ids} {}", terminal.child.id());
    terminal.child.kill().unwrap();
    terminal.child.wait().unwrap();
    is_gone(&all);
}
