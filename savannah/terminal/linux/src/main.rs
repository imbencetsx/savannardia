//! Savannah's terminal for Linux: a program of its own that has no window. The
//! browser draws what it says is on the screen (savannah/src/ui/terminal/grid.rs)
//! and tells it what the user presses there (link.rs). It runs one of a few fixed
//! commands (agents.rs). On a Mac, savannah/terminal/*.swift is all this.

mod agents;
mod link;
mod session;
mod terminal;
mod vt;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::os::fd::{AsRawFd as _, OwnedFd, RawFd};
use std::os::unix::fs::DirBuilderExt as _;
use std::time::{Duration, Instant};

use agents::{Agent, Places};
use link::Told;
use terminal::{Ending, Look, Size, Terminal};

/// Not more pictures a second than a screen shows.
const FRAME: Duration = Duration::from_millis(12);
const DRAG: Duration = Duration::from_millis(40);

struct Screen {
    places: Places,
    size: Option<Size>,
    look: Look,
    shown: bool,
    focused: bool,
    installed: Option<Vec<Agent>>,
    picked: Option<Agent>,
    /// By the agent's number.
    terminals: BTreeMap<usize, Terminal>,
    ending: Vec<Ending>,
    ticked: Instant,
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--agent") {
        agents::become_agent();
    }
    unsafe {
        libc::setsid();
        // Nobody else gets to look into what is typed here.
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        // No file the browser has open comes along.
        libc::syscall(libc::SYS_close_range, 3, u32::MAX, 0);
    }
    let places = Places::here();
    if !places.data.is_absolute() {
        std::process::exit(1);
    }
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&places.folder);
    let mut screen = Screen {
        places,
        size: None,
        look: Look::new(true, 0x1e1e20),
        shown: false,
        focused: false,
        installed: None,
        picked: None,
        terminals: BTreeMap::new(),
        ending: Vec::new(),
        ticked: Instant::now(),
    };
    screen.run();
    screen.close();
}

fn say(words: &str) {
    let mut out = std::io::stdout().lock();
    if out.write_all(words.as_bytes()).and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

fn pipe() -> Option<(OwnedFd, OwnedFd)> {
    use std::os::fd::FromRawFd as _;
    let mut ends = [0; 2];
    let made = unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) } == 0;
    made.then(|| unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

impl Screen {
    /// Follows the browser until it is gone.
    fn run(&mut self) {
        let Some((found, finding)) = pipe() else { return };
        let mut shell = Some(std::thread::spawn(move || {
            let read = agents::read_shell();
            drop(finding);
            read
        }));
        let mut line = Vec::new();
        let mut long = false;
        loop {
            let mut files = vec![wait(0, libc::POLLIN)];
            files.push(wait(if shell.is_some() { found.as_raw_fd() } else { -1 }, libc::POLLIN));
            for terminal in self.terminals.values() {
                let gone = |file: RawFd| if terminal.exited { -1 } else { file };
                let more = if terminal.waiting() { libc::POLLOUT } else { 0 };
                let pty = if terminal.silent { -1 } else { gone(terminal.pty.as_raw_fd()) };
                files.push(wait(pty, libc::POLLIN | more));
                files.push(wait(gone(terminal.watch.as_raw_fd()), libc::POLLIN));
            }
            if unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, self.patience()) } < 0 {
                continue;
            }
            let numbers: Vec<usize> = self.terminals.keys().copied().collect();
            for (number, ready) in numbers.iter().zip(files[2..].chunks(2)) {
                let Some(terminal) = self.terminals.get_mut(number) else { continue };
                if ready[0].revents & libc::POLLOUT != 0 {
                    terminal.flush();
                }
                if ready[0].revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                    terminal.silent = !terminal.read();
                }
                if ready[1].revents != 0 {
                    terminal.ended();
                }
                if let Some(text) = terminal.copied() {
                    copy(&text);
                }
            }
            if files[1].revents != 0
                && let Some(read) = shell.take().and_then(|shell| shell.join().ok())
            {
                self.found(read);
            }
            if files[0].revents != 0 && !self.hear(&mut line, &mut long) {
                return;
            }
            self.ending.retain_mut(|ending| !ending.over(false));
            self.tick();
        }
    }

    /// How long there is nothing to do by itself, in milliseconds.
    fn patience(&self) -> i32 {
        let mut least: Option<Duration> = (!self.ending.is_empty()).then_some(Duration::from_millis(50));
        let mut sooner = |wait: Duration| least = Some(least.map_or(wait, |least| least.min(wait)));
        if let Some(terminal) = self.current() {
            if self.shown && let Some(since) = terminal.dirty {
                sooner(if terminal.is_held() { FRAME } else { FRAME.saturating_sub(since.elapsed()) });
            }
            if terminal.dragged_past() != 0 {
                sooner(DRAG.saturating_sub(self.ticked.elapsed()));
            }
        }
        least.map_or(-1, |least| least.as_micros().div_ceil(1000) as i32)
    }

    fn tick(&mut self) {
        let (shown, drag) = (self.shown, self.ticked.elapsed() >= DRAG);
        let Some(terminal) = self.current_mut() else { return };
        if drag && terminal.dragged_past() != 0 {
            terminal.tick();
            self.ticked = Instant::now();
        }
        let Some(terminal) = self.current_mut() else { return };
        terminal.flush();
        if shown && !terminal.is_held() && terminal.dirty.is_some_and(|since| since.elapsed() >= FRAME) {
            say(&terminal.frame());
        }
    }

    /// Whether the browser is still there.
    fn hear(&mut self, line: &mut Vec<u8>, long: &mut bool) -> bool {
        let mut part = [0u8; 65536];
        let read = unsafe { libc::read(0, part.as_mut_ptr().cast(), part.len()) };
        if read <= 0 {
            return read < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted;
        }
        for &byte in &part[..read as usize] {
            if byte != b'\n' {
                *long |= line.len() > 2 * link::LONGEST_PASTE + 100;
                if !*long {
                    line.push(byte);
                }
                continue;
            }
            let told = std::str::from_utf8(line).ok().filter(|_| !*long).and_then(link::read);
            line.clear();
            *long = false;
            if let Some(told) = told {
                self.follow(told);
            }
        }
        true
    }

    fn current(&self) -> Option<&Terminal> {
        self.terminals.get(&(self.picked? as usize))
    }

    fn current_mut(&mut self) -> Option<&mut Terminal> {
        self.terminals.get_mut(&(self.picked? as usize))
    }

    fn follow(&mut self, told: Told) {
        match told {
            Told::Size { cols, rows, width, height } => {
                let size = Size { cols, rows, width, height };
                let first = self.size.replace(size).is_none();
                self.terminals.values_mut().for_each(|terminal| terminal.fit(size));
                // One that was picked before there was room for it.
                if first && let Some(picked) = self.picked {
                    self.pick(picked);
                }
            }
            Told::Look { dark, color } => {
                self.look = Look::new(dark, color);
                let look = self.look;
                self.terminals.values_mut().for_each(|terminal| terminal.dress(look));
            }
            Told::Show(shown) => {
                self.shown = shown;
                if shown && let Some(terminal) = self.current_mut() {
                    terminal.redraw();
                }
            }
            Told::Focus(focused) => {
                self.focused = focused;
                if let Some(terminal) = self.current_mut() {
                    terminal.focus(focused);
                }
            }
            Told::Pick(agent) => self.pick(Agent::ALL[agent]),
            Told::Again => {
                if let Some(picked) = self.picked {
                    self.end(picked, true);
                    self.pick(picked);
                }
            }
            Told::Unload(agent) => self.end(Agent::ALL[agent], false),
            Told::Quit(agent) => self.end(Agent::ALL[agent], true),
            told => {
                let Some(terminal) = self.current_mut() else { return };
                match told {
                    Told::Key { action, mods, name, text } => {
                        if terminal.press(action, mods, name.as_deref(), text.as_deref()) {
                            let agent = terminal.agent;
                            self.end(agent, true);
                        }
                    }
                    Told::Paste(text) => terminal.paste(&text),
                    Told::Copy => {
                        if let Some(text) = terminal.selected() {
                            copy(&text);
                        }
                    }
                    Told::All => terminal.select_all(),
                    Told::Clear => terminal.clear(),
                    Told::Mouse { x, y, mods } => terminal.moved(x, y, mods),
                    Told::Button { down, button, mods } => {
                        if let Some(page) = terminal.button(down, button, mods) {
                            say(&format!("open {}\n", link::hex(&page)));
                        }
                    }
                    Told::Wheel { x, y, mods } => terminal.wheel(x, y, mods),
                    _ => {}
                }
            }
        }
    }

    // MARK: The agents

    fn found(&mut self, shell: Vec<(std::ffi::OsString, std::ffi::OsString)>) {
        // The thread that read them has ended, and there is no other.
        shell.iter().for_each(|(name, value)| unsafe { std::env::set_var(name, value) });
        let installed: Vec<Agent> = Agent::ALL.into_iter().filter(|agent| agent.path().is_some()).collect();
        // Settings only offer these.
        let names: Vec<&str> = installed.iter().map(|agent| agent.id()).collect();
        let _ = std::fs::write(self.places.home.join("installed"), names.join(" "));
        self.installed = Some(installed);
        self.tell();
    }

    fn pick(&mut self, agent: Agent) {
        if !self.installed.as_ref().is_some_and(|installed| installed.contains(&agent)) {
            return;
        }
        if self.picked != Some(agent)
            && let Some(old) = self.current_mut()
        {
            old.focus(false);
        }
        self.picked = Some(agent);
        if let Some(size) = self.size
            && !self.terminals.contains_key(&(agent as usize))
            && let Some(terminal) = Terminal::new(agent, &self.places, size, self.look)
        {
            self.terminals.insert(agent as usize, terminal);
        }
        let focused = self.focused;
        if let Some(terminal) = self.current_mut() {
            terminal.focus(focused);
            terminal.redraw();
        }
        self.tell();
    }

    /// Ends an agent, for good or for its session to go on later.
    fn end(&mut self, agent: Agent, for_good: bool) {
        if for_good {
            agent.quit_session(&self.places);
        }
        self.ending.extend(self.terminals.remove(&(agent as usize)).map(Terminal::end));
        if self.picked == Some(agent) {
            self.picked = None;
        }
        self.tell();
    }

    /// Which agents are there, which run and which have a session to go back to,
    /// a bit for each, and the one that is picked, or -1.
    fn tell(&self) {
        let bits = |has: &dyn Fn(&Agent) -> bool| {
            Agent::ALL.iter().filter(|agent| has(agent)).fold(0, |bits, agent| bits | 1 << *agent as usize)
        };
        let installed = bits(&|agent| self.installed.as_ref().is_some_and(|installed| installed.contains(agent)));
        let running = bits(&|agent| self.terminals.contains_key(&(*agent as usize)));
        let kept = bits(&|agent| agent.has_session(&self.places));
        let picked = self.picked.map_or(-1, |picked| picked as i32);
        say(&format!("agents {installed} {running} {kept} {picked}\n"));
    }

    /// The browser is gone, and all in here goes with it.
    fn close(mut self) {
        self.ending.extend(std::mem::take(&mut self.terminals).into_values().map(Terminal::end));
        for _ in 0..20 {
            self.ending.retain_mut(|ending| !ending.over(false));
            if self.ending.is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        for ending in &mut self.ending {
            let _ = ending.over(true);
        }
    }
}

fn wait(fd: RawFd, events: i16) -> libc::pollfd {
    libc::pollfd { fd, events, revents: 0 }
}

fn copy(text: &str) {
    if text.len() <= link::LONGEST_PASTE {
        say(&format!("copied {}\n", link::hex(text)));
    }
}
