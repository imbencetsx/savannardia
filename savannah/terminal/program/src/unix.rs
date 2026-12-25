//! What this program needs of Linux: a pty with an agent in it, waiting for all
//! that can happen at once, and ending an agent with all it started.

use std::ffi::{CStr, OsString, c_int, c_void};
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd, RawFd};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::agents::{Found, home, output};
use crate::terminal::Size;

/// Whether Shift+Enter needs another key's bytes to get to the agent.
pub const LOSES_SHIFT_ENTER: bool = false;
pub const SQLITE: &CStr = c"libsqlite3.so.0";

pub fn prepare() {
    unsafe {
        libc::setsid();
        // Nobody else gets to look into what is typed here.
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        // No file the browser has open comes along.
        libc::syscall(libc::SYS_close_range, 3, u32::MAX, 0);
    }
}

pub fn make_private(folder: &Path) {
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder);
}

/// Two names of one folder.
pub fn same_place(one: &str, other: &str) -> bool {
    one == other
}

/// Whether an address of a file is in this folder.
pub fn leads_to(address: &str, folder: &str) -> bool {
    address.contains(folder)
}

pub fn library(name: &CStr) -> *mut c_void {
    unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) }
}

pub fn symbol(library: *mut c_void, name: &CStr) -> Option<*mut c_void> {
    let found = unsafe { libc::dlsym(library, name.as_ptr()) };
    (!found.is_null()).then_some(found)
}

// MARK: Agents

pub fn home_name() -> &'static str {
    "HOME"
}

pub fn find(name: &str) -> Option<Found> {
    let runs = |file: &PathBuf| {
        file.is_absolute() && file.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
    };
    let program = std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join(name)).find(runs)?;
    Some(Found { program, first: Vec::new() })
}

/// The browser's own command, in the folder beside this program's.
pub fn command(folder: &Path) -> Option<PathBuf> {
    Some(folder.join("savannardia"))
}

/// This process is the agent from here on. Back only when it can't be.
pub fn become_program(mut program: Command) {
    let _ = program.exec();
}

/// Where agents install themselves, for a PATH that is only set for interactive shells.
const FOLDERS: [&str; 6] =
    [".local/bin", ".opencode/bin", ".bun/bin", ".npm-global/bin", ".volta/bin", ".local/share/pnpm"];

/// What the login shell sets up, PATH above all: a program the desktop started
/// has next to none of it. Not an interactive one, whose settings may do anything.
pub fn surroundings() -> Vec<(OsString, OsString)> {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let mark = format!("savannah-{}", std::process::id());
    let ask = format!("printf '%s\\0' {mark}; /usr/bin/env -0; printf '%s' {mark}");
    let mut login = Command::new(shell);
    login.args(["-lc", &ask]);
    let said = output(login, Duration::from_secs(5), Some(mark.as_bytes()));
    let mut read = variables(&said, mark.as_bytes());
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

/// `NAME=VALUE`, each with a zero after it, once the mark was said.
fn variables(said: &[u8], mark: &[u8]) -> Vec<(OsString, OsString)> {
    use std::os::unix::ffi::OsStringExt as _;
    let variable = |part: &[u8]| {
        let equals = part.iter().position(|byte| *byte == b'=')?;
        let name = std::str::from_utf8(&part[..equals]).ok()?;
        let own = ["ARDIA_DATA_DIR", "PWD", "OLDPWD", "SHLVL", "TERM", "_"];
        let taken = name.is_empty() || own.contains(&name) || name.starts_with("LD_") || name.starts_with("SAVANNAH_");
        (!taken).then(|| (name.into(), OsString::from_vec(part[equals + 1..].to_vec())))
    };
    said.split(|byte| *byte == 0).skip_while(|part| !part.ends_with(mark)).skip(1).filter_map(variable).collect()
}

/// Started so that `stop` ends all it started too.
pub fn alone(command: &mut Command) {
    command.process_group(0);
}

pub fn stop(child: &mut Child) {
    unsafe { libc::kill(-(child.id() as i32), libc::SIGTERM) };
}

// MARK: Waiting

/// Ends the wait of `Events` from another thread.
#[derive(Clone)]
pub struct Waker(Arc<OwnedFd>);

impl Waker {
    pub fn wake(&self) {
        unsafe { libc::write(self.0.as_raw_fd(), c"!".as_ptr().cast(), 1) };
    }
}

/// What the browser said since the last time.
pub enum Said {
    Nothing,
    Bytes(Vec<u8>),
    /// The browser is gone.
    Over,
}

pub struct Events {
    woken: OwnedFd,
    waker: Waker,
    browser: bool,
}

impl Events {
    pub fn new() -> Option<Self> {
        let mut ends = [0; 2];
        let made = unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0;
        let (woken, waker) = made.then(|| unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })?;
        Some(Events { woken, waker: Waker(Arc::new(waker)), browser: false })
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Until something happens, or as long as `patience`, which is for good when there is none.
    pub fn wait<'a>(&mut self, programs: impl Iterator<Item = &'a Program>, patience: Option<Duration>) {
        let mut files = vec![wait(0, libc::POLLIN), wait(self.woken.as_raw_fd(), libc::POLLIN)];
        for program in programs {
            let more = if program.blocked { libc::POLLOUT } else { 0 };
            files.push(wait(if program.silent { -1 } else { program.pty.as_raw_fd() }, libc::POLLIN | more));
            files.push(wait(if program.ended { -1 } else { program.watch.as_raw_fd() }, libc::POLLIN));
        }
        let patience = patience.map_or(-1, |patience| patience.as_micros().div_ceil(1000) as c_int);
        let ready = unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, patience) } > 0;
        self.browser = ready && files[0].revents != 0;
        if ready && files[1].revents != 0 {
            let mut rest = [0u8; 64];
            unsafe { libc::read(self.woken.as_raw_fd(), rest.as_mut_ptr().cast(), rest.len()) };
        }
    }

    pub fn said(&mut self) -> Said {
        if !std::mem::take(&mut self.browser) {
            return Said::Nothing;
        }
        let mut part = vec![0u8; 65536];
        match unsafe { libc::read(0, part.as_mut_ptr().cast(), part.len()) } {
            read @ 1.. => {
                part.truncate(read as usize);
                Said::Bytes(part)
            }
            read if read < 0 && io::Error::last_os_error().kind() == ErrorKind::Interrupted => Said::Nothing,
            _ => Said::Over,
        }
    }
}

fn wait(fd: RawFd, events: i16) -> libc::pollfd {
    libc::pollfd { fd, events, revents: 0 }
}

// MARK: A program in a terminal

pub struct Program {
    child: Child,
    /// Readable once the program has ended.
    watch: OwnedFd,
    pty: OwnedFd,
    /// More is waiting to be written than it takes.
    blocked: bool,
    silent: bool,
    ended: bool,
}

impl Program {
    /// This program again, as `arguments` say, in a terminal of its own.
    pub fn start(arguments: &[&str], surroundings: &[(&str, &str)], folder: &Path, size: Size, _: Waker) -> Option<Self> {
        let (pty, inside) = open_pty(size)?;
        let mut command = Command::new(std::env::current_exe().ok()?);
        command
            .args(arguments)
            .envs(surroundings.iter().copied())
            .current_dir(folder)
            .stdin(Stdio::from(inside.try_clone().ok()?))
            .stdout(Stdio::from(inside.try_clone().ok()?))
            .stderr(Stdio::from(inside));
        unsafe {
            command.pre_exec(|| {
                for signal in [libc::SIGPIPE, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGCHLD] {
                    libc::signal(signal, libc::SIG_DFL);
                }
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().ok()?;
        drop(command);
        let watch = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id() as libc::pid_t, 0) } as c_int;
        if watch < 0 {
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            let _ = child.wait();
            return None;
        }
        let watch = unsafe { OwnedFd::from_raw_fd(watch) };
        Some(Program { child, watch, pty, blocked: false, silent: false, ended: false })
    }

    /// How much of it was taken. The rest waits.
    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let wrote = unsafe { libc::write(self.pty.as_raw_fd(), data.as_ptr().cast(), data.len()) };
        let wrote = if wrote < 0 { Err(io::Error::last_os_error()) } else { Ok(wrote as usize) };
        self.blocked = matches!(&wrote, Err(problem) if problem.kind() == ErrorKind::WouldBlock);
        if matches!(wrote, Ok(wrote) if wrote < data.len()) {
            self.blocked = true;
        }
        wrote
    }

    /// What it wrote, a part at a time. None when it has let go of the terminal, though it may still be there.
    pub fn read(&mut self) -> Option<Vec<u8>> {
        if self.silent {
            return None;
        }
        let mut part = vec![0u8; 65536];
        let read = unsafe { libc::read(self.pty.as_raw_fd(), part.as_mut_ptr().cast(), part.len()) };
        if read <= 0 {
            let more = read < 0 && io::Error::last_os_error().kind() == ErrorKind::WouldBlock;
            self.silent = !more;
            return more.then(Vec::new);
        }
        part.truncate(read as usize);
        Some(part)
    }

    /// Whether it has ended, said once.
    pub fn has_ended(&mut self) -> bool {
        !self.ended && {
            self.ended = has_ended(&self.child);
            self.ended
        }
    }

    /// What is still to be read once it has ended.
    pub fn rest(&mut self) -> Vec<Vec<u8>> {
        let mut rest = Vec::new();
        while rest.len() < 256
            && let Some(part) = self.read()
            && !part.is_empty()
        {
            rest.push(part);
        }
        self.silent = true;
        rest
    }

    pub fn fit(&mut self, size: Size) {
        let window = libc::winsize {
            ws_row: size.rows,
            ws_col: size.cols,
            ws_xpixel: (u32::from(size.cols) * size.width).min(65535) as u16,
            ws_ypixel: (u32::from(size.rows) * size.height).min(65535) as u16,
        };
        unsafe { libc::ioctl(self.pty.as_raw_fd(), libc::TIOCSWINSZ, &window) };
    }

    /// Tells it to end.
    pub fn end(self) -> Ending {
        unsafe { libc::kill(-(self.child.id() as i32), libc::SIGHUP) };
        Ending { child: self.child, late: Instant::now() + Duration::from_secs(3) }
    }
}

/// Whether it has. It isn't waited for, so its number, which is its group's, stays its own and `kill` finds no other's.
fn has_ended(child: &Child) -> bool {
    let mut how: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let asked = unsafe { libc::waitid(libc::P_PID, child.id(), &mut how, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) };
    asked != 0 || unsafe { how.si_pid() } != 0
}

/// A program that was told to end, and is made to when it doesn't.
pub struct Ending {
    child: Child,
    late: Instant,
}

impl Ending {
    /// Whether it has. All it started that is still in its group goes with it.
    pub fn over(&mut self, now: bool) -> bool {
        let gone = has_ended(&self.child);
        if gone || now || Instant::now() >= self.late {
            unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        }
        if gone {
            let _ = self.child.wait();
        }
        gone
    }
}

fn open_pty(size: Size) -> Option<(OwnedFd, OwnedFd)> {
    let window = libc::winsize { ws_row: size.rows, ws_col: size.cols, ws_xpixel: 0, ws_ypixel: 0 };
    let (mut outside, mut inside) = (-1, -1);
    let none = std::ptr::null_mut();
    if unsafe { libc::openpty(&mut outside, &mut inside, none, std::ptr::null(), &window) } != 0 {
        return None;
    }
    unsafe {
        for file in [outside, inside] {
            libc::fcntl(file, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        libc::fcntl(outside, libc::F_SETFL, libc::O_NONBLOCK);
        let mut how: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(inside, &mut how) == 0 {
            how.c_iflag |= libc::IUTF8;
            libc::tcsetattr(inside, libc::TCSANOW, &how);
        }
        Some((OwnedFd::from_raw_fd(outside), OwnedFd::from_raw_fd(inside)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_never_stops_talking_has_no_more_time_or_room() {
        let began = Instant::now();
        let said = output(Command::new("yes"), Duration::from_secs(1), None);
        assert!(!said.is_empty() && said.len() < 32 << 20);
        assert!(began.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn a_shell_that_leaves_something_running_isnt_waited_for() {
        let began = Instant::now();
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", "printf mm; sleep 9 & printf mm"]);
        assert_eq!(output(shell, Duration::from_secs(8), Some(b"mm")), b"mmmm");
        assert!(began.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn a_variable_without_a_name_isnt_taken() {
        let said = b"hello\0A=no\0motd mm\0A=1\0=x\0=\0none\0B=a=b\0C=\0TERM=x\0LD_PRELOAD=x\0SAVANNAH_AGENT=x\0\xff=x\0mm";
        let read: Vec<_> = [("A", "1"), ("B", "a=b"), ("C", "")].map(|(name, value)| (name.into(), value.into())).into();
        assert_eq!(variables(said, b"mm"), read);
    }

    #[test]
    fn a_program_that_ended_keeps_its_number_until_its_group_is_gone() {
        let is_ours = |id: u32| {
            let mut how: libc::siginfo_t = unsafe { std::mem::zeroed() };
            unsafe { libc::waitid(libc::P_PID, id, &mut how, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) == 0 }
        };
        let size = Size { cols: 80, rows: 24, width: 8, height: 17 };
        let events = Events::new().unwrap();
        let mut program = Program::start(&["--help"], &[], Path::new("/"), size, events.waker()).unwrap();
        let id = program.child.id();
        while !program.has_ended() {
            let _ = program.read();
            std::thread::sleep(Duration::from_millis(5));
        }
        // Till the user presses a key. Were it anyone's by then, `end` would end theirs.
        assert!(is_ours(id), "another program may have its number");
        assert!(!program.has_ended(), "it is said once");
        let mut ending = program.end();
        while !ending.over(false) {}
        assert!(!is_ours(id), "it stays as a zombie");
    }
}
