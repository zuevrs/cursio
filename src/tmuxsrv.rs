//! The session server's side of tmux control mode. For every attached session the server runs one `tmux -C attach` of its
//! own, on the computer of the tmux, and keeps a pane of its own for each pane of tmux: a screen that is fed by tmux's
//! `%output` where a pane of a shell is fed by a pty. A window, on this computer or on another, sees them as the panes of
//! the server they are, and is told (`told`) how tmux arranged them in windows.
//!
//! The logic is here and nothing of the server is: `Host` is what a `Link` asks of the server, and a test gives it a
//! stand-in. `src/tmuxcc.rs` is the language (parsing, quoting, the model); this file is what listens, remembers what is
//! pending, and decides when a pane may be shown.
//!
//! What a pane of tmux needs before it can be shown is its past: tmux does not repeat what a pane printed before this
//! client came. So a new pane is asked for its state, its screen and its history, in that order, and the three are written
//! to its screen as one piece (`replay`) before anything it prints from then on.

// The window that shows a session is only built with the gui: without it, what only that window calls is not dead code.
#![cfg_attr(not(feature = "gui"), allow(dead_code))]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::tmuxcc::{self, cmd, Attach, Event, Model, Op, Parser, Pending, SessionRow, State};
use crate::wire::Reply;

/// How long an attachment may take to say that it works (the first list of windows) or that it does not.
const READY_WITHIN: Duration = Duration::from_secs(5);

/// How long the panes of an attachment that ended stay in the server: a window that was away comes back to a banner, and
/// one that never does leaves nothing behind.
const KEPT_AFTER_END: Duration = Duration::from_secs(120);

/// The most output that waits for the past of a pane, per pane.
const HELD_MAX: usize = 4 << 20;

/// Seconds of output that tmux may have queued for this client before it pauses a pane (flow control: a flood in one pane
/// does not make the others, nor tmux, wait for us).
const PAUSE_AFTER: u32 = 5;

const NO_TMUX: &str = "tmux is not installed on this computer";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The pane number that marks news of an attached session. The state travels in a `Reply::Text` that is about this "pane":
/// a window of a build before this one ignores a text it did not ask for, where it would stop listening at a word it does
/// not know.
pub const STATE_PANE: u32 = u32::MAX - 1;

/// An attached session, as news.
pub fn told(state: &State) -> Reply {
    Reply::Text { pane: STATE_PANE, text: serde_json::to_string(state).unwrap_or_default() }
}

/// The session that news tells of, if it is such news.
pub fn heard(pane: u32, text: &str) -> Option<State> {
    if pane != STATE_PANE {
        return None;
    }
    serde_json::from_str(text).ok()
}

/// What a link asks of the server it lives in.
pub trait Host: Send + Sync + 'static {
    /// A pane of tmux appears: a screen of this size, with this much history. What is typed on it comes out of the
    /// receiver. None when a pane could not be made.
    fn add_pane(&self, id: u32, cols: u16, rows: u16, scrollback: usize) -> Option<Receiver<Vec<u8>>>;
    /// What a pane printed.
    fn feed(&self, id: u32, bytes: &[u8]);
    /// tmux made a pane another size; the screen follows.
    fn resize_pane(&self, id: u32, cols: u16, rows: u16);
    /// A pane is gone from tmux.
    fn remove_pane(&self, id: u32);
    /// News for every window.
    fn tell(&self, reply: Reply);
}

// ---- the past of a pane -----------------------------------------------------------------------------------------------

/// What a first look at a pane says (`cmd::pane_state`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Modes {
    /// How many lines have scrolled off the top.
    pub history: usize,
    pub x: u16,
    pub y: u16,
    pub cursor_shown: bool,
    pub app_cursor: bool,
    pub mouse_standard: bool,
    pub mouse_button: bool,
    pub mouse_any: bool,
    pub mouse_sgr: bool,
}

/// The line `cmd::pane_state` is answered with.
pub fn read_modes(line: &str) -> Option<Modes> {
    let mut fields = line.split('\t');
    let history = fields.next()?.parse().ok()?;
    let x = fields.next()?.parse().ok()?;
    let y = fields.next()?.parse().ok()?;
    let mut flag = || Some(fields.next()? == "1");
    Some(Modes {
        history,
        x,
        y,
        cursor_shown: flag()?,
        app_cursor: flag()?,
        mouse_standard: flag()?,
        mouse_button: flag()?,
        mouse_any: flag()?,
        mouse_sgr: flag()?,
    })
}

/// The bytes that bring a blank screen of `rows` rows to what a pane in use looks like: the history scrolled off, the
/// screen, the cursor where it was and the modes a program had set. Every line ends with a reset, so that the colour at
/// the end of one is not the colour at the start of the next.
pub fn replay(modes: &Modes, history: &[Vec<u8>], screen: &[Vec<u8>], rows: u16) -> Vec<u8> {
    let mut out = Vec::new();
    for line in history {
        out.extend_from_slice(line);
        out.extend_from_slice(b"\x1b[0m\r\n");
    }
    let shown = &screen[..screen.len().min(usize::from(rows))];
    for (at, line) in shown.iter().enumerate() {
        out.extend_from_slice(line);
        out.extend_from_slice(b"\x1b[0m");
        if at + 1 < shown.len() {
            out.extend_from_slice(b"\r\n");
        }
    }
    out.extend_from_slice(format!("\x1b[{};{}H", modes.y.min(rows.saturating_sub(1)) + 1, modes.x + 1).as_bytes());
    for (on, set) in [
        (!modes.cursor_shown, "\x1b[?25l"),
        (modes.app_cursor, "\x1b[?1h"),
        (modes.mouse_standard, "\x1b[?1000h"),
        (modes.mouse_button, "\x1b[?1002h"),
        (modes.mouse_any, "\x1b[?1003h"),
        (modes.mouse_sgr, "\x1b[?1006h"),
    ] {
        if on {
            out.extend_from_slice(set.as_bytes());
        }
    }
    out
}

/// What is known of a pane's past while it is being asked for.
#[derive(Default)]
struct Past {
    modes: Option<Modes>,
    screen: Option<Vec<Vec<u8>>>,
    history: Option<Vec<Vec<u8>>>,
}

impl Past {
    fn complete(&self) -> bool {
        match (&self.modes, &self.screen) {
            (Some(modes), Some(_)) => modes.history == 0 || self.history.is_some(),
            _ => false,
        }
    }
}

/// A pane the link has made.
struct Known {
    cols: u16,
    rows: u16,
    /// Its past, while that is asked for: what it prints is kept back until then.
    past: Option<Past>,
    held: Vec<u8>,
}

fn keep(into: &mut Vec<u8>, bytes: &[u8]) {
    into.extend_from_slice(bytes);
    if into.len() > HELD_MAX {
        let over = into.len() - HELD_MAX;
        into.drain(..over);
    }
}

// ---- the link ---------------------------------------------------------------------------------------------------------------

/// What a command that was sent is waiting to be answered as.
#[derive(Debug)]
enum Tag {
    Windows,
    Panes,
    State(u32),
    Screen(u32),
    History(u32),
    Done,
}

struct Inner {
    model: Model,
    pending: Pending<Tag>,
    panes: HashMap<u32, Known>,
    /// What panes that are not known yet printed.
    early: HashMap<u32, Vec<u8>>,
    told: Option<State>,
    ended: Option<String>,
    /// What tmux said when the `attach` that began the session failed: the reason there is no session.
    refused: Option<String>,
    ready: Option<SyncSender<Result<(), String>>>,
}

/// One attached session.
pub struct Link {
    pub id: u32,
    host: Arc<dyn Host>,
    all: Weak<Mutex<HashMap<u32, Arc<Link>>>>,
    keep: Duration,
    lines: Sender<String>,
    scrollback: usize,
    pid: u32,
    /// Set when the tmux client has ended and been waited for.
    gone: Arc<AtomicBool>,
    inner: Mutex<Inner>,
    /// What the tmux client said on its error output: why it could not attach.
    errors: Mutex<String>,
}

/// Every link of a server.
#[derive(Default)]
pub struct Links {
    all: Arc<Mutex<HashMap<u32, Arc<Link>>>>,
    next: u32,
}

impl Links {
    /// A number for a new link: 1 up to 1023 (a pane's number has room for that many), counted round, a link that ended
    /// making way. The panes of one that ended are gone from the server before its number comes round again.
    fn free(&mut self) -> Option<u32> {
        let mut all = lock(&self.all);
        all.retain(|_, link| !link.gone.load(Ordering::Relaxed) || lock(&link.inner).ended.is_none());
        for _ in 1..1024 {
            self.next = self.next % 1023 + 1;
            if !all.contains_key(&self.next) {
                return Some(self.next);
            }
        }
        None
    }
}

/// Where tmux is: named by the environment, on the search path, or where the usual installs put it (a server that a
/// window started from the Finder has a search path of the system's alone).
pub fn find_tmux() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("CURSIO_TMUX").filter(|named| !named.is_empty()) {
        return Some(PathBuf::from(named));
    }
    let on_path = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).map(|dir| dir.join("tmux")).find(|file| file.is_file()))
        .unwrap_or_default();
    on_path.or_else(|| {
        ["/opt/homebrew/bin/tmux", "/usr/local/bin/tmux", "/usr/bin/tmux", "/opt/local/bin/tmux"]
            .iter()
            .map(PathBuf::from)
            .find(|file| file.is_file())
    })
}

/// A tmux client's command line up to what it is to do.
fn tmux_command(tmux: &std::path::Path, socket: Option<&str>, env: &[(String, String)]) -> Command {
    let mut command = Command::new(tmux);
    if let Some(socket) = socket.filter(|socket| !socket.is_empty()) {
        command.arg("-L").arg(socket);
    }
    // Run inside tmux, the server would be started by a pane of it, and tmux does not attach to a session from there.
    command.env_remove("TMUX").env_remove("TMUX_PANE");
    for (name, value) in env {
        command.env(name, value);
    }
    command
}

/// Attaches to a session, for the server `host`. It answers when tmux has said what the session is, or why it cannot be
/// had.
pub fn attach(host: Arc<dyn Host>, links: &Mutex<Links>, ask: &Attach) -> Result<u32, String> {
    attach_with(host, links, ask, &[])
}

/// `attach`, with more of the environment for the tmux client (a test points it at a private tmux).
pub fn attach_with(host: Arc<dyn Host>, links: &Mutex<Links>, ask: &Attach, env: &[(String, String)]) -> Result<u32, String> {
    let tmux = find_tmux().ok_or(NO_TMUX)?;
    let id = lock(links).free().ok_or("too many tmux sessions are attached")?;
    let mut command = tmux_command(&tmux, ask.socket.as_deref(), env);
    command.arg("-C").arg("attach");
    if let Some(target) = ask.target.as_deref().filter(|target| !target.is_empty()) {
        command.arg("-t").arg(target);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("tmux did not start: {error}"))?;
    let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        return Err("tmux did not start".into());
    };

    let (lines, written) = mpsc::channel::<String>();
    let (ready, wait) = mpsc::sync_channel(1);
    let all = lock(links).all.clone();
    let link = Arc::new(Link {
        id,
        host,
        all: Arc::downgrade(&all),
        keep: KEPT_AFTER_END,
        lines,
        scrollback: ask.scrollback,
        pid: child.id(),
        gone: Arc::new(AtomicBool::new(false)),
        inner: Mutex::new(Inner {
            model: Model::default(),
            pending: Pending::default(),
            panes: HashMap::new(),
            early: HashMap::new(),
            told: None,
            ended: None,
            refused: None,
            ready: Some(ready),
        }),
        errors: Mutex::new(String::new()),
    });

    // Commands are written by a thread of their own: whoever has a lock and a command never waits for a pipe.
    std::thread::Builder::new()
        .name(format!("tmux {id} writes"))
        .spawn(move || {
            let mut stdin = stdin;
            for line in written {
                if stdin.write_all(line.as_bytes()).and_then(|_| stdin.write_all(b"\n")).and_then(|_| stdin.flush()).is_err() {
                    break;
                }
            }
        })
        .map_err(|error| error.to_string())?;
    let errors = std::thread::Builder::new()
        .name(format!("tmux {id} errors"))
        .spawn({
            let link = Arc::downgrade(&link);
            move || read_errors(stderr, link)
        })
        .map_err(|error| error.to_string())?;
    std::thread::Builder::new()
        .name(format!("tmux {id} reads"))
        .spawn({
            let link = link.clone();
            move || {
                read_events(&link, stdout);
                // The client is over: its status is not told to anyone, what it said on its error output is.
                let _ = child.wait();
                let _ = errors.join();
                link.gone.store(true, Ordering::Relaxed);
                link.closed();
            }
        })
        .map_err(|error| error.to_string())?;

    {
        let mut inner = lock(&link.inner);
        link.queue(&mut inner, Tag::Done, cmd::pause_after(PAUSE_AFTER));
        link.queue(&mut inner, Tag::Done, cmd::client_size(ask.cols, ask.rows));
        link.queue(&mut inner, Tag::Windows, cmd::list_windows());
        link.queue(&mut inner, Tag::Panes, cmd::list_panes());
    }
    lock(&all).insert(id, link);
    match wait.recv_timeout(READY_WITHIN) {
        Ok(Ok(())) => Ok(id),
        Ok(Err(reason)) => {
            lock(&all).remove(&id);
            Err(reason)
        }
        Err(_) => {
            if let Some(link) = lock(&all).remove(&id) {
                link.kill();
            }
            Err("tmux did not answer".into())
        }
    }
}

/// What the link of this number is told to do. A refusal says why.
pub fn act(links: &Mutex<Links>, link: u32, op: &Op) -> Result<(), String> {
    let all = lock(links).all.clone();
    let link = lock(&all).get(&link).cloned().ok_or("that tmux session is not attached")?;
    link.act(op)
}

/// What every attachment looks like now, for a window that has just come.
pub fn states(links: &Mutex<Links>) -> Vec<State> {
    let all = lock(links).all.clone();
    let all: Vec<Arc<Link>> = lock(&all).values().cloned().collect();
    let mut states: Vec<State> = all.iter().filter_map(|link| lock(&link.inner).told.clone()).collect();
    states.sort_by_key(|state| state.link);
    states
}

/// The sessions a tmux server has, for the one that is at `socket` (none: the default one). No server is no sessions.
pub fn sessions(socket: Option<&str>) -> Result<Vec<SessionRow>, String> {
    sessions_with(socket, &[])
}

pub fn sessions_with(socket: Option<&str>, env: &[(String, String)]) -> Result<Vec<SessionRow>, String> {
    let tmux = find_tmux().ok_or(NO_TMUX)?;
    let output = tmux_command(&tmux, socket, env)
        .args(["list-sessions", "-F", tmuxcc::LIST_SESSIONS])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("tmux did not start: {error}"))?;
    if output.status.success() {
        return Ok(tmuxcc::read_sessions(&String::from_utf8_lossy(&output.stdout)));
    }
    let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if said.contains("no server running") || said.contains("error connecting") || said.contains("No such file") {
        return Ok(Vec::new());
    }
    Err(said)
}

fn read_errors(mut from: impl Read, link: Weak<Link>) {
    let mut chunk = [0_u8; 1024];
    while let Ok(n) = from.read(&mut chunk) {
        if n == 0 {
            break;
        }
        let Some(link) = link.upgrade() else { break };
        let mut errors = lock(&link.errors);
        if errors.len() < 4096 {
            errors.push_str(&String::from_utf8_lossy(&chunk[..n]));
        }
    }
}

fn read_events(link: &Arc<Link>, mut from: impl Read) {
    let mut parser = Parser::new();
    let mut chunk = vec![0_u8; 64 * 1024];
    while let Ok(n) = from.read(&mut chunk) {
        if n == 0 {
            break;
        }
        for event in parser.feed(&chunk[..n]) {
            link.hear(event);
        }
    }
}

impl Link {
    /// Writes a command, and notes how its answer is to be taken. Both happen under the same lock, so that the order of the
    /// notes is the order of the lines.
    fn queue(&self, inner: &mut Inner, tag: Tag, line: String) {
        inner.pending.push(tag);
        let _ = self.lines.send(line);
    }

    /// What was typed on a pane, as keys.
    fn typed(&self, pane: u32, bytes: &[u8]) {
        let mut inner = lock(&self.inner);
        if inner.ended.is_some() {
            return;
        }
        for line in cmd::send_keys(pane, bytes) {
            self.queue(&mut inner, Tag::Done, line);
        }
    }

    fn act(&self, op: &Op) -> Result<(), String> {
        let mut inner = lock(&self.inner);
        if inner.ended.is_some() {
            return Err("that tmux session is over".into());
        }
        self.queue(&mut inner, Tag::Done, op.line());
        if matches!(op, Op::Detach) {
            // tmux says `%exit` and goes; one that does not is cut off.
            let (pid, gone) = (self.pid, self.gone.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                if !gone.load(Ordering::Relaxed) {
                    kill(pid);
                }
            });
        }
        Ok(())
    }

    fn kill(&self) {
        kill(self.pid);
    }

    /// One thing tmux said.
    fn hear(self: &Arc<Self>, event: Event) {
        let mut inner = lock(&self.inner);
        match event {
            Event::Output { pane, data } => self.output(&mut inner, pane, data),
            Event::Reply(reply) => self.answered(&mut inner, &reply),
            Event::Pause { pane } => self.queue(&mut inner, Tag::Done, cmd::resume_pane(pane)),
            Event::Exit { reason } => self.end(&mut inner, reason.unwrap_or_default()),
            Event::Unknown { word, first } => {
                if first {
                    eprintln!("tmux: a notification this build does not know is ignored: {word}");
                }
            }
            other => {
                let changed = inner.model.apply(&other);
                // The names and places of windows are tmux's to say.
                if matches!(other, Event::WindowAdd { .. } | Event::WindowClose { .. }) {
                    self.queue(&mut inner, Tag::Windows, cmd::list_windows());
                }
                if changed {
                    self.sync(&mut inner);
                }
            }
        }
    }

    fn output(&self, inner: &mut Inner, pane: u32, data: Vec<u8>) {
        let id = tmuxcc::cursio_pane(self.id, pane);
        match inner.panes.get_mut(&pane) {
            Some(known) => match &known.past {
                // What came before the screen was asked for is in the screen.
                Some(past) if past.screen.is_none() => {}
                Some(_) => keep(&mut known.held, &data),
                None => self.host.feed(id, &data),
            },
            None => {
                if inner.early.len() < 64 {
                    keep(inner.early.entry(pane).or_default(), &data);
                }
            }
        }
    }

    fn answered(self: &Arc<Self>, inner: &mut Inner, reply: &tmuxcc::Reply) {
        // The first reply is to tmux's own command, the `attach`: an error there is why the session cannot be had.
        if reply.flags == 0 && !reply.ok {
            inner.refused = Some(reply.text().join(" "));
        }
        let Some(tag) = inner.pending.answered(reply) else { return };
        match tag {
            Tag::Windows => {
                inner.model.load_windows(&reply.text());
                if let Some(ready) = inner.ready.take() {
                    let _ = ready.send(if reply.ok { Ok(()) } else { Err(reply.text().join(" ")) });
                }
                self.sync(inner);
            }
            Tag::Panes => {
                if inner.model.load_panes(&reply.text()) {
                    self.tell(inner);
                }
            }
            Tag::State(pane) => {
                let modes = reply
                    .text()
                    .first()
                    .and_then(|line| read_modes(line))
                    .unwrap_or(Modes { cursor_shown: true, ..Modes::default() });
                if modes.history > 0 && self.scrollback > 0 {
                    let lines = modes.history.min(self.scrollback);
                    self.queue(inner, Tag::History(pane), cmd::capture_history(pane, lines));
                }
                if let Some(past) = inner.panes.get_mut(&pane).and_then(|known| known.past.as_mut()) {
                    past.modes = Some(Modes { history: if self.scrollback > 0 { modes.history } else { 0 }, ..modes });
                }
            }
            Tag::Screen(pane) => {
                if let Some(past) = inner.panes.get_mut(&pane).and_then(|known| known.past.as_mut()) {
                    past.screen = Some(if reply.ok { reply.lines.clone() } else { Vec::new() });
                }
                self.shown(inner, pane);
            }
            Tag::History(pane) => {
                if let Some(past) = inner.panes.get_mut(&pane).and_then(|known| known.past.as_mut()) {
                    past.history = Some(if reply.ok { reply.lines.clone() } else { Vec::new() });
                }
                self.shown(inner, pane);
            }
            Tag::Done => {
                if !reply.ok {
                    let said = reply.text().join(" ");
                    eprintln!("tmux: {said}");
                    self.host.tell(Reply::Error { pane: None, message: format!("tmux: {said}") });
                }
            }
        }
    }

    /// A pane whose past is all in is let print: the past first, then what was kept back.
    fn shown(&self, inner: &mut Inner, pane: u32) {
        let id = tmuxcc::cursio_pane(self.id, pane);
        let Some(known) = inner.panes.get_mut(&pane) else { return };
        let Some(past) = known.past.as_ref().filter(|past| past.complete()) else { return };
        let modes = past.modes.clone().unwrap_or_default();
        let bytes = replay(
            &modes,
            past.history.as_deref().unwrap_or_default(),
            past.screen.as_deref().unwrap_or_default(),
            known.rows,
        );
        known.past = None;
        let held = std::mem::take(&mut known.held);
        self.host.feed(id, &bytes);
        if !held.is_empty() {
            self.host.feed(id, &held);
        }
    }

    /// The panes there are, made to be the panes tmux has, and the windows told how they are laid out.
    fn sync(self: &Arc<Self>, inner: &mut Inner) {
        let wanted: HashMap<u32, (u16, u16)> =
            inner.model.panes().into_iter().map(|(_, pane, cols, rows)| (pane, (cols, rows))).collect();
        let gone: Vec<u32> = inner.panes.keys().filter(|pane| !wanted.contains_key(pane)).copied().collect();
        for pane in gone {
            inner.panes.remove(&pane);
            self.host.remove_pane(tmuxcc::cursio_pane(self.id, pane));
        }
        let mut wanted: Vec<(u32, (u16, u16))> = wanted.into_iter().collect();
        wanted.sort();
        for (pane, (cols, rows)) in wanted {
            let id = tmuxcc::cursio_pane(self.id, pane);
            if let Some(known) = inner.panes.get_mut(&pane) {
                if (known.cols, known.rows) != (cols, rows) {
                    known.cols = cols;
                    known.rows = rows;
                    self.host.resize_pane(id, cols, rows);
                }
                continue;
            }
            let Some(input) = self.host.add_pane(id, cols, rows, self.scrollback) else { continue };
            self.forward(pane, input);
            // What it printed before the screen is asked for is in the screen.
            inner.early.remove(&pane);
            inner.panes.insert(pane, Known { cols, rows, past: Some(Past::default()), held: Vec::new() });
            self.queue(inner, Tag::State(pane), cmd::pane_state(pane));
            self.queue(inner, Tag::Screen(pane), cmd::capture_screen(pane));
        }
        self.tell(inner);
    }

    /// What is typed on a pane goes to tmux, for as long as the pane and the link are there.
    fn forward(self: &Arc<Self>, pane: u32, input: Receiver<Vec<u8>>) {
        let link = Arc::downgrade(self);
        let _ = std::thread::Builder::new().name(format!("tmux {} types", self.id)).spawn(move || {
            while let Ok(bytes) = input.recv() {
                let Some(link) = link.upgrade() else { break };
                link.typed(pane, &bytes);
            }
        });
    }

    /// The windows are told what the session is, when that is not what they were told.
    fn tell(&self, inner: &mut Inner) {
        let state = inner.model.state(self.id, inner.ended.clone());
        if inner.told.as_ref() != Some(&state) {
            inner.told = Some(state.clone());
            self.host.tell(told(&state));
        }
    }

    /// The attachment is over: `reason` says why when tmux did. The panes stay for a while, read-only, so that what they
    /// showed can be seen with the reason.
    fn end(&self, inner: &mut Inner, reason: String) {
        if inner.ended.is_some() {
            return;
        }
        let reason = if reason.is_empty() { inner.refused.clone().or_else(|| self.said()).unwrap_or_default() } else { reason };
        inner.ended = Some(reason.clone());
        if let Some(ready) = inner.ready.take() {
            let _ = ready.send(Err(if reason.is_empty() { "the session ended".into() } else { reason }));
        }
        self.tell(inner);
        let host = self.host.clone();
        let all = self.all.clone();
        let link_id = self.id;
        let keep = self.keep;
        let ids: Vec<u32> = inner.panes.keys().map(|pane| tmuxcc::cursio_pane(self.id, *pane)).collect();
        std::thread::spawn(move || {
            std::thread::sleep(keep);
            for id in ids {
                host.remove_pane(id);
            }
            if let Some(all) = all.upgrade() {
                lock(&all).remove(&link_id);
            }
        });
    }

    fn said(&self) -> Option<String> {
        let said = lock(&self.errors).trim().to_string();
        (!said.is_empty()).then_some(said)
    }

    /// The tmux client ended (its output is closed).
    fn closed(&self) {
        let mut inner = lock(&self.inner);
        self.end(&mut inner, String::new());
    }
}

/// Ends a tmux client that did not end by itself.
fn kill(pid: u32) {
    // SAFETY: a signal to a process this server started and still holds as its child (it is waited for after its output
    // closes, not before).
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
}

#[cfg(test)]
mod tests;
