//! What this program needs of Windows: a pseudoconsole with an agent in it, waiting
//! for all that can happen at once, and ending an agent with all it started.

use std::ffi::{CStr, OsStr, OsString, c_void};
use std::fs::File;
use std::io::{self, ErrorKind, Write as _};
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel, sync_channel};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    CTRL_CLOSE_EVENT, ClosePseudoConsole, COORD, CreatePseudoConsole, HPCON, ResizePseudoConsole, SetConsoleCP, SetConsoleCtrlHandler,
    SetConsoleOutputCP,
};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExA};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateEventW, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, INFINITE, InitializeProcThreadAttributeList, OpenProcessToken,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, SetEvent, UpdateProcThreadAttribute, WaitForMultipleObjects, WaitForSingleObject,
};

use crate::agents::Found;
use crate::terminal::Size;

/// Windows gives an agent the keys of a console, which this doesn't reach as itself.
pub const LOSES_SHIFT_ENTER: bool = true;
pub const SQLITE: &CStr = c"winsqlite3.dll";

/// Nothing: this has no window, and what the browser has open isn't handed on by `Program::start`.
pub fn prepare() {}

/// The browser's data is in the user's own folder, which others can't read.
pub fn make_private(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
}

fn plain(place: &str) -> String {
    place.trim_start_matches(r"\\?\").replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Two names of one folder: Windows doesn't tell `C:\A` from `c:/a`.
pub fn same_place(one: &str, other: &str) -> bool {
    plain(one) == plain(other)
}

/// Whether an address of a file is in this folder.
pub fn leads_to(address: &str, folder: &str) -> bool {
    plain(address).contains(&plain(folder))
}

pub fn library(name: &CStr) -> *mut c_void {
    unsafe { LoadLibraryExA(name.as_ptr().cast(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) }
}

pub fn symbol(library: *mut c_void, name: &CStr) -> Option<*mut c_void> {
    unsafe { GetProcAddress(library, name.as_ptr().cast()) }.map(|found| found as *mut c_void)
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn owned(handle: HANDLE) -> Option<OwnedHandle> {
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

// MARK: Agents

pub fn home_name() -> &'static str {
    "USERPROFILE"
}

/// npm and its like put a script where a program would be. It is read here for what
/// it starts: Windows would run it in a shell, which an agent never gets.
pub fn find(name: &str) -> Option<Found> {
    let folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?).filter(|folder| folder.is_absolute()).collect();
    let node = folders.iter().map(|folder| folder.join("node.exe")).find(|node| node.is_file());
    folders.iter().find_map(|folder| {
        let program = folder.join(format!("{name}.exe"));
        // Not `is_file`: winget's are links.
        if program.metadata().is_ok_and(|program| program.is_file()) {
            return Some(Found { program, first: Vec::new() });
        }
        ["cmd", "ps1"].iter().find_map(|kind| {
            let script = std::fs::read(folder.join(format!("{name}.{kind}"))).ok()?;
            let target = target(&String::from_utf8_lossy(&script), folder)?;
            if target.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("exe")) {
                return Some(Found { program: target, first: Vec::new() });
            }
            let beside = folder.join("node.exe");
            let program = if beside.is_file() { beside } else { node.clone()? };
            Some(Found { program, first: vec![target.into()] })
        })
    })
}

/// The file that npm's, pnpm's or yarn's script starts, which stands in it by its place beside the script.
fn target(script: &str, folder: &Path) -> Option<PathBuf> {
    const HERE: [&str; 3] = ["%dp0%", "%~dp0", "$basedir"];
    let files = script.split('"').filter_map(|word| HERE.iter().find_map(|here| word.strip_prefix(here)));
    let files = files.map(|file| folder.join(file.trim_start_matches(['\\', '/']).replace('/', "\\")));
    files
        .filter(|file| {
            let is = |kinds: &[&str]| file.extension().is_some_and(|kind| kinds.iter().any(|is| kind.eq_ignore_ascii_case(is)));
            let node = file.file_stem().is_some_and(|name| name.eq_ignore_ascii_case("node"));
            !node && is(&["exe", "js", "cjs", "mjs"]) && file.is_file()
        })
        .last()
}

/// The browser's own command, once there is one for Windows: ours, or the one Ardia installs as a plugin.
pub fn command(folder: &Path) -> Option<PathBuf> {
    let data = std::env::var_os("ARDIA_DATA_DIR").map(PathBuf::from)?;
    [folder.join("savannardia.exe"), folder.join(r"command\bin\ardia.exe"), data.join(r"ProgramsV3\cli\current\bin\ardia.exe")]
        .into_iter()
        .find(|command| command.is_file())
}

unsafe extern "system" fn outlive(what: u32) -> i32 {
    // The agent hears of it as well, and may have something to save. This process's end would be the end of both.
    if what == CTRL_CLOSE_EVENT {
        std::thread::sleep(Duration::from_secs(10));
    }
    1
}

/// Windows has no way to become another program, so this one waits for it, and ends as it does.
pub fn become_program(mut program: Command) {
    unsafe {
        // Ctrl+C is the agent's to hear. Whether it is heard at all is handed down, so that comes first.
        SetConsoleCtrlHandler(None, 0);
        SetConsoleCtrlHandler(Some(outlive), 1);
        // What an agent writes as bytes is UTF-8.
        const UTF8: u32 = 65001;
        SetConsoleCP(UTF8);
        SetConsoleOutputCP(UTF8);
    }
    if let Ok(mut child) = program.spawn() {
        std::process::exit(child.wait().ok().and_then(|how| how.code()).unwrap_or(1));
    }
}

/// Where agents install themselves, for a PATH that was changed since the browser started, or never was.
const FOLDERS: [(&str, &str); 9] = [
    ("USERPROFILE", r".local\bin"),
    ("APPDATA", "npm"),
    ("LOCALAPPDATA", r"Microsoft\WinGet\Links"),
    ("LOCALAPPDATA", "pnpm"),
    ("LOCALAPPDATA", r"Volta\bin"),
    ("USERPROFILE", r".opencode\bin"),
    ("USERPROFILE", r".bun\bin"),
    ("USERPROFILE", r"scoop\shims"),
    ("ProgramFiles", "nodejs"),
];

/// What Windows gives a program that is started now: the browser may be older than what was installed since.
pub fn surroundings() -> Vec<(OsString, OsString)> {
    let mut read = Vec::new();
    unsafe {
        let mut token = null_mut();
        const TOKEN_QUERY_AND_DUPLICATE: u32 = 0x0008 | 0x0002;
        let got = OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY_AND_DUPLICATE, &mut token) != 0;
        let token = if got { owned(token) } else { None };
        let mut block: *mut c_void = null_mut();
        if let Some(token) = &token
            && CreateEnvironmentBlock(&mut block, token.as_raw_handle(), 0) != 0
        {
            read = variables(block.cast());
            DestroyEnvironmentBlock(block);
        }
    }
    let of = |name: &OsStr, is: &str| name.eq_ignore_ascii_case(is);
    read.retain(|(name, _)| {
        let text = name.to_string_lossy().to_uppercase();
        // The user's own folders are where the browser has them.
        let known = ["USERPROFILE", "APPDATA", "LOCALAPPDATA"].contains(&&*text) && std::env::var_os(name).is_some();
        !(known || text == "ARDIA_DATA_DIR" || text == "TERM" || text.starts_with("SAVANNAH_"))
    });
    let at = read.iter().position(|(name, _)| of(name, "PATH"));
    let path = at.map(|at| read.remove(at).1).or_else(|| std::env::var_os("PATH"));
    let mut folders: Vec<PathBuf> = path.iter().flat_map(std::env::split_paths).collect();
    let value = |name: &str| {
        let read = read.iter().find(|(read, _)| of(read, name)).map(|(_, value)| value.clone());
        read.or_else(|| std::env::var_os(name))
    };
    folders.extend(FOLDERS.iter().filter_map(|(root, folder)| Some(PathBuf::from(value(root)?).join(folder))));
    if let Ok(path) = std::env::join_paths(folders) {
        read.push(("PATH".into(), path));
    }
    read
}

/// `NAME=VALUE`, each with a zero after it, and one more after the last.
unsafe fn variables(mut at: *const u16) -> Vec<(OsString, OsString)> {
    let mut read = Vec::new();
    loop {
        let len = (0..).take_while(|&letter| unsafe { *at.add(letter) } != 0).count();
        if len == 0 {
            return read;
        }
        let words = unsafe { std::slice::from_raw_parts(at, len) };
        // The hidden ones, as `=C:`, start with it.
        if let Some(equals) = words.iter().skip(1).position(|letter| *letter == u16::from(b'=')).map(|at| at + 1)
            && words[0] != u16::from(b'=')
        {
            read.push((OsString::from_wide(&words[..equals]), OsString::from_wide(&words[equals + 1..])));
        }
        at = unsafe { at.add(len + 1) };
    }
}

/// Without a window, or the console of the agent that is about to start.
pub fn alone(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// What it started itself ends with the job it is in.
pub fn stop(child: &mut Child) {
    let _ = child.kill();
}

// MARK: Waiting

/// Ends the wait of `Events` from another thread.
#[derive(Clone)]
pub struct Waker(Arc<OwnedHandle>);

impl Waker {
    pub fn wake(&self) {
        unsafe { SetEvent(self.0.as_raw_handle()) };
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
    waker: Waker,
    browser: Receiver<Vec<u8>>,
}

impl Events {
    pub fn new() -> Option<Self> {
        let waker = Waker(Arc::new(owned(unsafe { CreateEventW(null(), 0, 0, null()) })?));
        let (send, browser) = sync_channel(16);
        read_all(io::stdin(), send, waker.clone());
        Some(Events { waker, browser })
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Until something happens, or as long as `patience`, which is for good when there is none.
    pub fn wait<'a>(&mut self, programs: impl Iterator<Item = &'a Program>, patience: Option<Duration>) {
        let mut handles = vec![self.waker.0.as_raw_handle()];
        handles.extend(programs.filter(|program| !program.ended).map(|program| program.process.as_raw_handle()));
        let patience = patience.map_or(INFINITE, |patience| patience.as_micros().div_ceil(1000) as u32);
        unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, patience) };
    }

    pub fn said(&mut self) -> Said {
        match self.browser.try_recv() {
            Ok(part) => {
                // There may be more, which has woken this already.
                self.waker.wake();
                Said::Bytes(part)
            }
            Err(TryRecvError::Empty) => Said::Nothing,
            Err(TryRecvError::Disconnected) => Said::Over,
        }
    }
}

/// Reads until the end on a thread of its own, no faster than what is read gets used.
fn read_all(mut from: impl io::Read + Send + 'static, to: std::sync::mpsc::SyncSender<Vec<u8>>, waker: Waker) {
    std::thread::spawn(move || {
        let mut part = vec![0u8; 65536];
        loop {
            match from.read(&mut part) {
                Ok(read @ 1..) if to.send(part[..read].to_vec()).is_ok() => waker.wake(),
                Err(problem) if problem.kind() == ErrorKind::Interrupted => {}
                _ => break,
            }
        }
        drop(to);
        waker.wake();
    });
}

// MARK: A program in a terminal

/// Its pseudoconsole. Closing it tells all in it to end, and waits for what they wrote to be read.
struct Console(HPCON);

impl Console {
    /// Hands it to a thread that gives it each new size, and closes it once no more can come. Windows takes a size
    /// only when it has room for one, which it may not have before what the console drew is read. Whoever reads that
    /// would wait for itself. Only the last size counts, so those before it are left out.
    fn sizes(self) -> Sender<COORD> {
        let (to, sizes) = channel::<COORD>();
        std::thread::spawn(move || {
            // All of it: with only its number in here, it would be closed at once.
            let console = self;
            while let Ok(size) = sizes.recv() {
                let size = sizes.try_iter().last().unwrap_or(size);
                unsafe { ResizePseudoConsole(console.0, size) };
            }
        });
        to
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let console = self.0;
        std::thread::spawn(move || unsafe { ClosePseudoConsole(console) });
    }
}

pub struct Program {
    process: OwnedHandle,
    /// All it starts is in it, and goes when it does. Windows closes it with this program, however that ends.
    job: OwnedHandle,
    /// Where its console hears how big it is. The console is closed when this is let go.
    sizes: Option<Sender<COORD>>,
    to: Sender<Vec<u8>>,
    /// How many bytes of that aren't taken yet.
    waiting: Arc<AtomicUsize>,
    from: Receiver<Vec<u8>>,
    waker: Waker,
    silent: bool,
    ended: bool,
}

/// This process's own surroundings with some more, as Windows takes them.
fn block(more: &[(&str, &str)]) -> Vec<u16> {
    let mut all: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| !more.iter().any(|(new, _)| name.eq_ignore_ascii_case(new)))
        .chain(more.iter().map(|(name, value)| (name.into(), value.into())))
        .collect();
    all.sort_by_key(|(name, _)| name.to_string_lossy().to_uppercase());
    let mut block = Vec::new();
    for (mut line, value) in all {
        line.push("=");
        line.push(value);
        block.extend(wide(line));
    }
    block.push(0);
    block
}

fn pipe() -> Option<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    let made = unsafe { CreatePipe(&mut read, &mut write, null(), 0) } != 0;
    made.then(|| Some((owned(read)?, owned(write)?))).flatten()
}

fn job() -> Option<OwnedHandle> {
    let job = owned(unsafe { CreateJobObjectW(null(), null()) })?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = size_of_val(&limits) as u32;
    let set = unsafe {
        SetInformationJobObject(job.as_raw_handle(), JobObjectExtendedLimitInformation, (&raw const limits).cast(), size)
    };
    (set != 0).then_some(job)
}

fn coordinates(size: Size) -> COORD {
    COORD { X: size.cols as i16, Y: size.rows as i16 }
}

impl Program {
    /// This program again, as `arguments` say, in a terminal of its own. The arguments are plain words.
    pub fn start(arguments: &[&str], surroundings: &[(&str, &str)], folder: &Path, size: Size, waker: Waker) -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        let mut line = OsString::from("\"");
        line.push(&program);
        line.push("\"");
        for argument in arguments {
            line.push(" ");
            line.push(argument);
        }
        let (inside_in, input) = pipe()?;
        let (output, inside_out) = pipe()?;
        let mut console: HPCON = 0;
        let made = unsafe {
            CreatePseudoConsole(coordinates(size), inside_in.as_raw_handle(), inside_out.as_raw_handle(), 0, &mut console)
        };
        if made != 0 {
            return None;
        }
        // From here on it is read, or closing it would wait for good.
        let console = Console(console);
        drop((inside_in, inside_out));
        let (send, from) = sync_channel(16);
        read_all(File::from(output), send, waker.clone());
        let (to, written) = channel::<Vec<u8>>();
        let waiting = Arc::new(AtomicUsize::new(0));
        let (left, room) = (waiting.clone(), waker.clone());
        std::thread::spawn(move || {
            let mut input = File::from(input);
            for part in written {
                if input.write_all(&part).is_err() {
                    break;
                }
                left.fetch_sub(part.len(), Ordering::Relaxed);
                room.wake();
            }
        });
        let job = job()?;
        let process = spawn(&program, line, &block(surroundings), folder, &console, &job)?;
        Some(Program { process, job, sizes: Some(console.sizes()), to, waiting, from, waker, silent: false, ended: false })
    }

    /// How much of it was taken: all, by the thread that writes it. While that has enough to do, none, and the rest waits.
    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        const ENOUGH: usize = 1 << 16;
        if self.waiting.load(Ordering::Relaxed) >= ENOUGH {
            return Err(ErrorKind::WouldBlock.into());
        }
        self.waiting.fetch_add(data.len(), Ordering::Relaxed);
        self.to.send(data.to_vec()).map_err(|_| io::Error::from(ErrorKind::BrokenPipe))?;
        Ok(data.len())
    }

    /// What it wrote, a part at a time. None when nothing more can come.
    pub fn read(&mut self) -> Option<Vec<u8>> {
        if self.silent {
            return None;
        }
        match self.from.try_recv() {
            Ok(part) => {
                self.waker.wake();
                Some(part)
            }
            Err(TryRecvError::Empty) => Some(Vec::new()),
            Err(TryRecvError::Disconnected) => {
                self.silent = true;
                None
            }
        }
    }

    /// Whether it has ended, said once.
    pub fn has_ended(&mut self) -> bool {
        !self.ended && {
            self.ended = has_ended(&self.process);
            self.ended
        }
    }

    /// What is still to be read once it has ended. The console draws a little later than
    /// it is written to, and gives the rest as it is closed.
    pub fn rest(&mut self) -> Vec<Vec<u8>> {
        self.sizes = None;
        let late = Instant::now() + Duration::from_secs(1);
        let mut rest = Vec::new();
        while !self.silent {
            match self.from.recv_timeout(late.saturating_duration_since(Instant::now())) {
                Ok(part) => rest.push(part),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => self.silent = true,
            }
        }
        rest
    }

    pub fn fit(&mut self, size: Size) {
        if let Some(sizes) = &self.sizes {
            let _ = sizes.send(coordinates(size));
        }
    }

    /// Tells it to end, as closing a console's window does.
    pub fn end(self) -> Ending {
        let Program { process, job, sizes, from, .. } = self;
        drop(sizes);
        // Closing waits for what is written last to be read.
        std::thread::spawn(move || while from.recv().is_ok() {});
        Ending { process, job, late: Instant::now() + Duration::from_secs(3) }
    }
}

fn has_ended(process: &OwnedHandle) -> bool {
    unsafe { WaitForSingleObject(process.as_raw_handle(), 0) == WAIT_OBJECT_0 }
}

fn spawn(program: &Path, line: OsString, block: &[u16], folder: &Path, console: &Console, job: &OwnedHandle) -> Option<OwnedHandle> {
    unsafe {
        let mut room = 0;
        InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut room);
        let mut list = vec![0usize; room.div_ceil(size_of::<usize>())];
        let list = list.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(list, 2, 0, &mut room) == 0 {
            return None;
        }
        let job = job.as_raw_handle();
        let (size, with_job) = (size_of::<HANDLE>(), PROC_THREAD_ATTRIBUTE_JOB_LIST as usize);
        // The console is handed over by its value, the job by where it is.
        let set = UpdateProcThreadAttribute(
            list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, console.0 as *const c_void, size_of::<HPCON>(), null_mut(), null(),
        ) != 0
            && UpdateProcThreadAttribute(list, 0, with_job, (&raw const job).cast(), size, null_mut(), null()) != 0;
        let mut start: STARTUPINFOEXW = std::mem::zeroed();
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // With none of its own here, or it would get this program's, which lead to the browser.
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        start.lpAttributeList = list;
        let mut made: PROCESS_INFORMATION = std::mem::zeroed();
        let (program, mut line, folder) = (wide(program), wide(line), wide(folder));
        let started = set
            && CreateProcessW(
                program.as_ptr(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                block.as_ptr().cast(),
                folder.as_ptr(),
                &start.StartupInfo,
                &mut made,
            ) != 0;
        DeleteProcThreadAttributeList(list);
        if !started {
            return None;
        }
        drop(owned(made.hThread));
        owned(made.hProcess)
    }
}

/// A program that was told to end, and is made to when it doesn't.
pub struct Ending {
    process: OwnedHandle,
    job: OwnedHandle,
    late: Instant,
}

impl Ending {
    /// Whether it has. All it started goes with it.
    pub fn over(&mut self, now: bool) -> bool {
        let gone = has_ended(&self.process);
        if gone || now || Instant::now() >= self.late {
            unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_of_npm_is_read_for_what_it_starts() {
        let folder = std::env::temp_dir().join(format!("savannah-shims-{}", std::process::id()));
        let make = |file: &str| {
            let file = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "").unwrap();
            file
        };
        let codex = make(r"node_modules\@openai\codex\bin\codex.js");
        let claude = make(r"node_modules\@anthropic-ai\claude-code\bin\claude.exe");
        make("node.exe");
        let npm = "@ECHO off\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n)\r\n\
            endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n";
        assert_eq!(target(npm, &folder), Some(codex.clone()));
        let pnpm = "@IF EXIST \"%~dp0\\node.exe\" (\r\n  \"%~dp0\\node.exe\"  \"%~dp0\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n)";
        assert_eq!(target(pnpm, &folder), Some(codex.clone()));
        let own = "\"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe\"   %*\r\n";
        assert_eq!(target(own, &folder), Some(claude));
        let powershell = "& \"$basedir/node$exe\"  \"$basedir/node_modules/@openai/codex/bin/codex.js\" $args";
        assert_eq!(target(powershell, &folder), Some(codex));
        assert_eq!(target("@volta run codex %*", &folder), None);
        assert_eq!(target("\"%dp0%\\gone.js\"", &folder), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_is_the_same_however_it_is_written() {
        assert!(same_place(r"C:\Users\Me\files", "c:/users/me/files/"));
        assert!(!same_place(r"C:\Users\Me\files", r"C:\Users\Me"));
        assert!(leads_to("file:///c:/Users/Me/files", r"C:\Users\Me\files"));
    }

    #[test]
    fn windows_says_what_a_new_program_would_get() {
        let read = surroundings();
        let has = |name: &str| read.iter().any(|(read, _)| read.eq_ignore_ascii_case(name));
        assert!(has("PATH") && has("SystemRoot"), "{read:?}");
        assert!(!has("ARDIA_DATA_DIR"));
    }
}
