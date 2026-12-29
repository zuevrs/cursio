//! The session server. It owns the shells and the programs in them, and keeps
//! a terminal of its own for each, so that the window can be closed and come
//! back to find everything running and drawn as it was.
//!
//! One server per user, started by the first window, living as long as there
//! is a pane to keep. The window can also run a private server inside itself
//! (nothing then outlives the window): the conversation is the same.

use crate::activity::{Doing, Note, Tracker};
use crate::config;
use crate::control;
use crate::hooks::{self, Verdict};
use crate::manager;
use crate::menu;
use crate::osc::{self, Heard};
use crate::outside;
use crate::pane_tape;
use crate::procinfo;
use crate::pty::{self, Size};
use crate::scrollsave;
use crate::snapshot;
use crate::tsp::Tsp;
use crate::wire::{self, AgentState, FeedKind, Incoming, Launch, PaneInfo, PaneStatus, Reply, Request, Spawn, SubagentNote};
use alacritty_terminal::event::{Event as PtyEvent, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};
use std::collections::{BTreeMap, HashMap};
// The tests make a pane's master from a `File`; a pane's own is `pty::Master`, which is that on a Unix.
#[cfg(all(any(test, test_support), unix))]
use std::fs::File;
use std::io::{BufReader, Read as _, Write as _};
#[cfg(unix)]
use std::os::fd::AsRawFd as _;
#[cfg(unix)]
use crate::os_fs::{DirBuilderExt as _, PermissionsExt as _};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
// Where the standard library has no Unix socket the same two names are the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::{Listener as UnixListener, Stream as UnixStream};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A panic in one thread must not take the sessions of every other pane with
/// it, so a lock that a dead thread held is simply used.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

type Frame = Arc<Vec<u8>>;

/// What a test seats in a pane as its master when no program runs in it: the null device on a Unix (a read ends at once, a write goes
/// nowhere), and on Windows a handle with no console behind it (`WinPtyHandle::none`), which does the same.
#[cfg(all(any(test, test_support), unix))]
fn test_master() -> pty::Master {
    File::open("/dev/null").unwrap()
}

#[cfg(all(any(test, test_support), windows))]
fn test_master() -> pty::Master {
    crate::os_pty::WinPtyHandle::none()
}

// ---- one window's connection ---------------------------------------------

struct Client {
    id: u64,
    out: SyncSender<Frame>,
    stream: UnixStream,
    alive: Arc<AtomicBool>,
    /// Whether it said it wants to hear of the agents that run outside Cursio.
    outside: bool,
    /// Whether it draws the document of a program that speaks the Tern Surface Protocol and wants to be told it
    /// (`Reply::Surface`): the other windows have the same panes as plain text.
    native: bool,
    /// Whether it asked for a feed (`Request::Feed`) and so is told the new lines of the feeds of managers. A window of an older
    /// build never asks, and cannot read what it is not told.
    feeds: AtomicBool,
    /// Whether it said it knows `Reply::TabShown` (`Request::Hello::tabs`). A window or a command line of an older build cannot read the
    /// word, and a word that cannot be read ends its conversation, so those are not told.
    tabs: bool,
    /// What it is owed because its line could not keep up with a pane that prints (see `Lag`); its writer thread holds the other end.
    lag: Arc<Lag>,
}

/// How long a window that is behind a pane may take nothing from its line before it counts as gone.
const LAG_PATIENCE: Duration = Duration::from_secs(10);

/// How long a connection has to say its greeting (`Request::Hello`), the first word of every window and command line: a program that connects and says none held a thread of the server
/// for as long as it stayed connected. A window says it as it connects, so this is long for a PC that is slow and short for a thread that is kept.
const HELLO_WITHIN: Duration = Duration::from_secs(10);

/// How much its writer thread gives a window's line at once: a window is judged by whether its line takes bytes, so a frame (a read of
/// a pane is up to 128 KiB) goes in pieces that a slow line still takes in a few seconds, and one that takes nothing is seen.
const LINE_PIECE: usize = 4096;

/// The most that a pane holds of what a window typed while its start line waits for the shell (`Server::early`): what the window itself holds for a
/// shell (`MOST_HELD` in `terminal.rs`). A shell is up in a few seconds, and what does not fit is dropped whole, as there.
const MOST_EARLY: usize = 16 * 1024;

/// The longest word that the server keeps as the level that a turn ran at (`Request::Ran`): the longest level of any agent is five letters (`xhigh`), and a word that is not a level is not kept.
const MOST_LEVEL_WORD: usize = 16;

/// The word that the server keeps of the level that a turn ran at (`Request::Ran`): a short one of lower case letters, as every level of every agent is, or none. A hook sends what an agent
/// wrote, and nothing of it is shown as it was sent.
fn level_word(level: Option<String>) -> Option<String> {
    level.filter(|word| (1..=MOST_LEVEL_WORD).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_lowercase()))
}

/// What a window is owed because it could not keep up with the panes it looks at (b480). Each window has a queue of 1,024 frames that its
/// writer thread empties into its line. A pane that printed more than the line carried filled it, and the thread that reads the pane (which
/// holds the pane's lock) then waited for room, frame by frame and up to 10 s: the pane was held up by its slowest window, and with it the
/// program that prints and every other window; a window that was slower still was cut, which its Computer answered by connecting again, being
/// sent the whole picture from its first byte, and being cut again.
///
/// Now the output of a pane that does not fit is not queued. The window is OWED the pane, and the output that is queued for it, and the
/// output that comes while it is owed, is let go of by its writer thread (`stale`): that is the oldest of what was printed, and the window
/// is not cut for it. When the queue is empty the writer pays the debt with a picture of the pane as it is then, what `attach` sends
/// (`Server::pay_owed`), and the output after the picture is queued as always. So a window that is behind is shown the pane less often and
/// always as it is, and it loses nothing that it could have used: output that is older than a picture is what the picture is made of. The
/// bound of what is held for a window is the same as before, 1,024 frames, and nothing is held for the debt but the number of the pane.
///
/// What is NOT let go of: the other frames of a window (what it is told in words, `Client::send`: they wait for room as before and a window
/// that takes nothing for 10 s is cut), and the output of a pane that runs a Thread, which carries the Thread's own events and so cannot be
/// shown less than all (`Pane::broadcast_output`). A window that is owed and whose line takes nothing for `patience` is cut as one that does
/// not answer at all has always been: what is judged is the line's progress, not a full queue, so a slow line that moves is kept.
struct Lag {
    /// The panes whose output was not queued for the window, in the order that it was not.
    owed: Mutex<Vec<u32>>,
    /// Whether `owed` holds anything: the writer asks for every frame, and so without taking the lock.
    owing: AtomicBool,
    /// Whether a frame that wakes the writer is in the queue (see `Client::output`).
    nudged: AtomicBool,
    /// When the line last took bytes from the writer, and when the window began to be owed, in milliseconds since `born`.
    moved: AtomicU64,
    behind: AtomicU64,
    born: Instant,
    /// How long a window that is owed and whose line takes nothing is waited for.
    patience: Duration,
}

impl Default for Lag {
    fn default() -> Self {
        Lag::new(LAG_PATIENCE)
    }
}

impl Lag {
    fn new(patience: Duration) -> Self {
        Lag {
            owed: Mutex::new(Vec::new()),
            owing: AtomicBool::new(false),
            nudged: AtomicBool::new(false),
            moved: AtomicU64::new(0),
            behind: AtomicU64::new(0),
            born: Instant::now(),
            patience,
        }
    }

    fn now(&self) -> u64 {
        self.born.elapsed().as_millis() as u64
    }

    fn owe(&self, pane: u32) {
        let mut owed = lock(&self.owed);
        if owed.is_empty() {
            self.behind.store(self.now(), Ordering::Release);
        }
        if !owed.contains(&pane) {
            owed.push(pane);
        }
        self.owing.store(true, Ordering::Release);
    }

    fn owes(&self, pane: u32) -> bool {
        self.owing.load(Ordering::Acquire) && lock(&self.owed).contains(&pane)
    }

    fn owing(&self) -> bool {
        self.owing.load(Ordering::Acquire)
    }

    /// The panes that are owed, copied, so that nothing is held while a pane's lock is taken.
    fn owed(&self) -> Vec<u32> {
        lock(&self.owed).clone()
    }

    fn forgive(&self, pane: u32) {
        let mut owed = lock(&self.owed);
        owed.retain(|owed| *owed != pane);
        self.owing.store(!owed.is_empty(), Ordering::Release);
    }

    /// The line took bytes from the writer.
    fn moved(&self) {
        self.moved.store(self.now(), Ordering::Release);
    }

    /// Whether a window that is owed has had nothing taken by its line for longer than it is waited for: since the line last moved, or since
    /// the debt began when that was earlier (a line that moved an hour ago is not a line that has stood for an hour while a debt grew).
    fn gone(&self) -> bool {
        self.owing() && {
            let last = self.moved.load(Ordering::Acquire).max(self.behind.load(Ordering::Acquire));
            self.now().saturating_sub(last) > self.patience.as_millis() as u64
        }
    }

    /// Whether a frame that the writer took from the queue is output of a pane that the window is owed, which is let go of.
    fn stale(&self, frame: &[u8]) -> bool {
        self.owing() && wire::output_pane(frame).is_some_and(|pane| lock(&self.owed).contains(&pane))
    }
}

impl Client {
    /// Queues a frame. A window that is merely busy is waited for; one that
    /// has stopped listening is disconnected, so that it cannot hold up the
    /// program it is watching.
    fn send(&self, mut frame: Frame) -> bool {
        let started = Instant::now();
        loop {
            if !self.alive.load(Ordering::Acquire) {
                return false;
            }
            match self.out.try_send(frame) {
                Ok(()) => return true,
                Err(TrySendError::Full(back)) => {
                    if started.elapsed() > Duration::from_secs(10) {
                        self.disconnect();
                        return false;
                    }
                    frame = back;
                    std::thread::sleep(Duration::from_micros(500));
                }
                Err(TrySendError::Disconnected(_)) => return false,
            }
        }
    }

    /// Queues what a pane's program printed. Where the pane may be shown less than all of it (`lag_ok`, see `Lag`), a window whose queue is
    /// full is not waited for: it is owed the pane, the output is let go of, and the thread that reads the pane goes on. A window that is owed
    /// and whose line takes nothing for as long as it is waited for is cut, as one that does not answer has always been.
    fn output(&self, pane: u32, frame: Frame, lag_ok: bool) -> bool {
        if !lag_ok {
            return self.send(frame);
        }
        if !self.alive.load(Ordering::Acquire) {
            return false;
        }
        if !self.lag.owes(pane) {
            match self.out.try_send(frame) {
                Ok(()) => return true,
                Err(TrySendError::Disconnected(_)) => return false,
                Err(TrySendError::Full(_)) => self.lag.owe(pane),
            }
        }
        // The writer pays what is owed when its queue is empty, and a writer that waits for a frame is woken by one: a frame of no bytes, which
        // is nothing to the line. One is in the queue at a time; when the queue is full the writer is at work and finds its end by itself.
        if !self.lag.nudged.swap(true, Ordering::AcqRel) && self.out.try_send(Arc::new(Vec::new())).is_err() {
            self.lag.nudged.store(false, Ordering::Release);
        }
        if self.lag.gone() {
            self.disconnect();
            return false;
        }
        true
    }

    fn reply(&self, reply: &Reply) -> bool {
        self.send(Arc::new(wire::control(reply)))
    }

    fn disconnect(&self) {
        self.alive.store(false, Ordering::Release);
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

// ---- agents that run outside Cursio --------------------------------------

/// How long the windows wait for news of the agents outside: what is said in a burst is told once.
const TELL_AFTER: Duration = Duration::from_millis(60);

/// How long a reading of the setting `[rail] outside` is believed: a hook says something after every step.
const WANTED_FOR: Duration = Duration::from_secs(5);

/// What the server keeps of the agents that run outside Cursio, and what it needs to tell of them.
struct Outside {
    table: outside::Table,
    /// Counts what was said, so that what changed is told apart.
    serial: u64,
    /// Whether a thread is waiting to tell the windows.
    telling: bool,
    /// Whether a thread is looking after the table: there is one while it has anything in it, and none when it has not.
    sweeping: bool,
    /// Whether the setting lets such agents be taken in, and when that was looked at.
    wanted: Option<(Instant, bool)>,
}

// ---- one pane ------------------------------------------------------------

/// What the terminal inside the server wants to say to the outside. Collected
/// while it parses, and dealt with once it is done.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<PtyEvent>>>);

impl EventListener for Events {
    fn send_event(&self, event: PtyEvent) {
        match event {
            PtyEvent::Title(_)
            | PtyEvent::ResetTitle
            | PtyEvent::PtyWrite(_)
            | PtyEvent::ColorRequest(..)
            | PtyEvent::TextAreaSizeRequest(_)
            | PtyEvent::ClipboardLoad(..) => lock(&self.0).push(event),
            // The bell is the server's to hear for the scripts that listen (`server_events`); the window rings it itself, from the same bytes. A bell right after a bell, with nothing
            // between them, says no more than the first, so a program that prints a file of them leaves one.
            PtyEvent::Bell => {
                let mut collected = lock(&self.0);
                if !matches!(collected.last(), Some(PtyEvent::Bell)) {
                    collected.push(event);
                }
            }
            // What the window does with these, it does itself, from the same
            // bytes.
            _ => {}
        }
    }
}

struct GridSize(usize, usize);

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

struct PaneInner {
    term: Term<Events>,
    parser: Processor<StdSyncHandler>,
    events: Events,
    subscribers: Vec<Arc<Client>>,
    size: Size,
    scrollback: usize,
    title: Option<String>,
    process: String,
    /// The folder the windows were last told the pane is in: `watch_panes` finds the folder of the program in front and tells them
    /// when it is another (`folder_to_tell`: where the system cannot read it, the folder is the shell's own word or the one the pane began in). Nothing else may write it, or the windows would
    /// never hear of the change (`plugin_cwd` is for the plugins).
    cwd: Option<String>,
    /// The folder the plugins were last told the pane is in, from the shell's own word (`osc::Taps::cwd`, heard in `read_pane`) or,
    /// for a shell that says none, from what `watch_panes` found (`plugins_told_of_cwd`).
    plugin_cwd: Option<String>,
    exited: Option<i32>,
    /// What an agent in the pane said last: it is no longer true once the
    /// shell is back in the foreground.
    status: Option<PaneStatus>,
    /// The TCP ports its programs listen on, as `watch_panes` last found them.
    ports: Vec<u16>,
    /// The last few steps the agent took in this turn, which is what its
    /// status says it did lately.
    trail: Vec<String>,
    /// What the agent's words, typed, come to: what it does now and what its turn has done (`activity`).
    tracker: Tracker,
    /// What the pane was named, to be asked for by that name.
    name: Option<String>,
    /// Looks through what the program prints for what an agent reports of
    /// itself, in Warp's way (see `osc`).
    reports: osc::Scanner,
    /// Finds what the program says that the emulator does not act on: a question to answer, the end of a prompt to mark
    /// (see `osc::advance`).
    taps: osc::Taps,
    /// What the program says of its own state (`OSC 7501`): its records, and what the rail was last told of them (`program_status.rs`,
    /// `server_program_status.rs`).
    voice: crate::program_status::Voice,
    /// The terminal's side of the Tern Surface Protocol, for a pane whose program was started to speak it (see `tsp`).
    tsp: Option<Box<Tsp>>,
    /// The Ask dialog that program has open, as the windows were last told.
    ask: Option<crate::tsp::Ask>,
    /// The level of effort that the agent in the pane said its last turn ran at, as the windows were last told (`Request::Ran`): none until it says one, and none when its turn said none.
    ran: Option<String>,
    /// Set once the chat that the pane was started to run has said `chat::Event::Over`: the key of the pane is not told to
    /// any window after that.
    chat_over: bool,
    /// The id of the mode that the Thread in the pane said it is in now (its `Settings` frame, heard in `hear_output`): none until it says one, none
    /// where it has no mode, and none once the Thread is over. A Manager's power follows it (`server_power.rs`, build76).
    mode: Option<String>,
    /// What the Thread in the pane last said of its own start in a frame the server passed on (`Hello`, or `Ready` where it said it is ready), and when:
    /// what `agent explain` says of the stage it is in when the notes of its start are gone (`server_stage.rs`, fix209).
    thread_heard: Option<(crate::switch_timeline::Stage, Instant)>,
    /// When the program last printed, and whether it has since the scrollback was last saved (see `scrollsave`).
    printed: Instant,
    unsaved: bool,
    /// When the pane's agent status was last updated, and by which signal (`"hook"`, `"osc"`, `"osc7501"`, `"screen"`).
    last_status_at: Option<Instant>,
    last_status_source: Option<&'static str>,
    /// The pane's own agent state (excluding synthetic `"subagent"` status updates).
    own_state: Option<AgentState>,
    /// When a human last typed in this pane via a window (`Incoming::Input`).
    last_human_key_at: Option<Instant>,
    /// When the pane or its latest turn started, for reporting elapsed duration to its parent.
    turn_started_at: Instant,
    /// Armed for a few seconds after a key is typed while the agent is working or waiting, so that
    /// a stop line or a cleared menu is noticed from the pane's output (`read_pane`).
    stop_watch: crate::stop_watch::StopWatch,
    /// What the server let go of while nobody looked at the pane, and when the pane was last wanted (see `server_light`).
    light: light::Light,
    /// Whether the helper has been told of to its parent for the quiet spell it is in, and what the windows were last told of it (see `server_quiet`).
    quiet: quiet::Quiet,
    /// A Done that the agent said while a helper of its own was at work: kept until the last helper ends, and gone when the agent says
    /// anything for itself after it (`apply_told`, `release_held`; `server_held`).
    done_held: Option<Said>,
    /// The end of a turn that a plugin that checks turns is looking at, or holds (`apply_told`, `forget_turn_check`; `server_turn_check`).
    turn_check: turn_gate::Phase,
    /// The helpers of this pane, a Manager, that are over, as the windows were last told them (`Reply::Info::closed`, `server_lineage`).
    closed: Vec<wire::Closed>,
    /// When the line that starts an agent was typed into the shell of this pane (`start_with_caps`), and `None` for a pane that was started
    /// with none. Beside `shell_in_front_at` and `shell_idle_at` it tells an agent that ended before it ever spoke from one that is still starting
    /// (`agent_state`).
    start_typed_at: Option<Instant>,
    /// When `watch_panes` last found the shell in front of the pane with nothing else running in it, and `None` when its last look found a
    /// program there instead.
    shell_in_front_at: Option<Instant>,
    /// Whether the program in the foreground waits for a password (`pty::waits_for_a_password`), as `watch_panes` last found it and told the
    /// windows (`Reply::Info::password`).
    password: bool,
    /// Which program is in front of the pane, by what a name cannot say, as `watch_panes` last found it: a number that is another each time another program takes the front, which the windows
    /// are told (`Reply::Info::front`, `server_front`).
    front: front::Runs,
    /// When `watch_panes` last found the shell in front AND its terminal at rest for input (`terminal_is_at_rest`: the echo off, which a shell
    /// that edits its own line turns off when it is ready for a command), and `None` when its last look found a program in front, or a shell
    /// that is still reading its startup files, whose terminal is as the system made it (fix96, p1).
    shell_idle_at: Option<Instant>,
    /// Whether this pane's Manager is owed the word that the agent of the line that started it never said anything and its program is over
    /// (`ends::Unstarted`, `PaneInner::unstarted_to_tell`).
    unstarted: ends::Unstarted,
    /// The pane of the agent that last typed into this pane through `Say` or `Keys`, and none once a person types in it (`window_typed`). A plain shell
    /// that an agent typed a line into runs that line with the shell's own `CURSIO_PANE`, which is no person's claim: `Server::hands_of`.
    typed_by_agent: Option<u32>,
    /// What agents typed into this plain shell since its line was last ended, as far as it can be told: a start that is spelled over several writes is read as the line it makes
    /// (`typed_line`). A person's key empties it (`window_typed`).
    typed_line: typed_line::Line,
    #[cfg(any(test, test_support))]
    stop_clock: Option<Arc<Mutex<Instant>>>,
    /// What the pane printed and the sizes it had, for the last hour, while an agent is in it (`pane_tape`, `server_tape.rs`).
    tape: pane_tape::Tape,
    /// What the windows that look at the pane asked of its size, and whose ask the size is (build108, t4, b492: `server_sizes.rs`).
    asks: sizes::Asks,
}

impl PaneInner {
    /// How long the program in the pane has printed nothing: the one measure of silence that `explain` (`cursio wait --state stalled`) and the
    /// watch for a quiet helper (`server_quiet`) both take, so that the two never disagree about what silence is.
    fn silence(&self) -> Duration {
        self.printed.elapsed()
    }

    /// What the pane's agent last said it was doing, for the cap on helpers (`Relation::state`), and when it has said nothing, what it left in
    /// the pane (`state_for_cap`). An agent that has said nothing yet is `None`: it is still starting. One that spoke and has left the shell in
    /// front is `Done`, though its status is gone: `watch_panes` forgets the status then, and keeps the time of the last word, which is what
    /// tells an agent that ended from one that is yet to begin. One that never spoke and is gone is `Done` too (fix94, t1): its line was typed
    /// and the shell was found idle at its prompt `START_GRACE` or more after it (`line_is_over`), so the program of the line has ended, and the
    /// pane has not (its shell is there, `exited` has nothing to say), so nothing else would ever tell.
    fn agent_state(&self) -> Option<AgentState> {
        state_for_cap(
            self.status.as_ref().map(|status| status.state),
            self.last_status_at.is_some(),
            self.shell_in_front_at.is_some(),
            self.start_line_is_over(),
        )
    }

    /// Whether the program that the start line of the pane ran is over (`line_is_over`, over the three times that `watch_panes` and the input
    /// thread stamped).
    fn start_line_is_over(&self) -> bool {
        line_is_over(self.start_typed_at, self.shell_in_front_at, self.shell_idle_at)
    }

    /// How long the pane has printed nothing since the line that starts its program was typed (`shell_is_idle`): none while it has printed nothing since, and for a
    /// pane that was started with no line.
    fn quiet_since_the_line(&self) -> Option<Duration> {
        let typed = self.start_typed_at?;
        (self.printed > typed).then(|| self.printed.elapsed())
    }

    /// `quiet_since_the_line` of a pane whose cursor stands behind something on its row, as it does behind the prompt of a shell. A program that waits for a line with nothing drawn on the
    /// row has it at the start of the row, and is no shell at its prompt however quiet it is (a batch file that reads one with `set /p` runs in the process of the shell, with no program
    /// under it that would tell).
    fn quiet_at_a_prompt(&self) -> Option<Duration> {
        self.quiet_since_the_line().filter(|_| self.term.grid().cursor.point.column.0 > 0)
    }

    fn stop_now(&self, wall: Instant) -> Instant {
        #[cfg(any(test, test_support))]
        if let Some(clock) = &self.stop_clock {
            return *lock(clock);
        }
        wall
    }

    /// The folder that the windows are to be told for the pane after a look at it that found `found` (`watch_panes`). A Windows finds one only for a shell that says none of its own (`pane_folder::of_a_silent_shell`: the
    /// block of its process), so the windows are told what is known without it: the folder that the shell last said it went to (`taps.cwd`), else the one that they were told before, which is the one the pane began in
    /// (`cursio ps` shows it, and `restart` starts the pane in it again). A folder that the system writes in other letters than the ones that the windows were told for the same place is the one they were told. A Unix reads
    /// the folder from the system, and a look that finds none tells that none is known.
    fn folder_to_tell(&self, found: Option<String>) -> Option<String> {
        if cfg!(windows) { pane_folder::told_on_windows(found, self.taps.cwd.as_deref(), self.cwd.as_deref()) } else { found }
    }
}

/// How many steps of an agent's turn are kept to be shown.
const TRAIL: usize = 3;

/// How long what is said to a program rests before the Return that ends it:
/// a program that takes a paste in a piece would take the Return as part of it.
const SAY_DELAY: Duration = Duration::from_millis(160);

/// How long a key rests before the next one is pressed.
const KEY_GAP: Duration = Duration::from_millis(70);

/// How large a pane that no window looks at is.
const UNSEEN_SIZE: Size = Size { cols: 110, rows: 32, cell_w: 8, cell_h: 17 };

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times the whole screen of a pane was read to tell what the pane waits for (`Pane::menu_on_screen`), on this thread: what the
    /// tests of the server's idle count, since reading screens is what an idle server with many panes spent its time on.
    static SCREEN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Pane {
    id: u32,
    pid: u32,
    /// The pane that started this one. It is the pane's own from the start, and the person can give a pane one later
    /// (`Request::Adopt`): read it through `Pane::parent`.
    parent_pane: Mutex<Option<u32>>,
    /// The person marked the agent in this pane as a manager (`Request::Manager`): what changes is what is shown of it.
    manager: AtomicBool,
    /// When this pane, as a helper, wakes the pane that started it (`wire::WakeMode::as_u8`: `end` until `Request::WakeMode` says another).
    wake_mode: AtomicU8,
    /// The person parked the pane (`Request::Park`): it is in no tab of any window, and a window that comes up leaves it in the pile.
    parked: AtomicBool,
    /// A window floats the pane over its tab (`Request::Float`): only what its info says, for `cursio ps` and for a window that comes up later.
    floating: AtomicBool,
    /// The tab of the pane was closed in a window and the pane is kept alive, in no window, until this moment (`Request::Keep`, `server_keep`). Locked alone: no other lock of the pane is taken with it.
    kept: Mutex<Option<Instant>>,
    /// The panes that this one took the place of (`replace_pane_on_server`), the oldest first and the last `REPLACED_KEPT` only: what `PaneInfo::replaced` says, so that a layout
    /// that a window wrote before the change finds the pane that stands in the place now. Locked alone.
    replaced: Mutex<Vec<u32>>,
    /// Whether the pane was started with a command (`agent start` / `Launch` with `input`).
    started_as_agent: bool,
    inner: Mutex<PaneInner>,
    master: pty::Master,
    input: Mutex<mpsc::Sender<Vec<u8>>>,
    /// What `input` holds and the writer has not written, and the answers thrown away when it held too much (`server_unread.rs`).
    unread: unread::Unread,
    /// Set once the last of the program's output has been read.
    drained: AtomicBool,
    /// The key of the pane, when it was started to run a chat: made here, put in the environment of its program, and told to
    /// the windows that look at it, over their connections to this server (`Reply::Info`) and nowhere else (see `chat::Token`).
    chat: Option<crate::chat::Token>,
    /// How many times the screen of this pane has been inspected for a stop line or cleared menu after a key.
    #[cfg(any(test, test_support))]
    stop_looks: AtomicU64,
}

/// Whether `process` (a pane's foreground program) is a known coding agent binary, and not a shell or wrapper.
pub fn is_agent_process(process: &str, config: &config::Config) -> bool {
    let binary = crate::os_paths::last_part(process.split_whitespace().next().unwrap_or("")).trim_start_matches('-');
    if binary.is_empty()
        || procinfo::is_shell(binary)
        || crate::agent_sense::never(binary)
    {
        return false;
    }
    crate::agents::candidates(config)
        .iter()
        .any(|agent| agent.binaries().iter().any(|known| known.eq_ignore_ascii_case(binary)))
}

/// What an asker has to go on when it asks whether an AGENT is in a pane, and not a person's plain shell (b192). ONE rule answers it for every
/// asker, `is_agent_pane`, and each asker fills in the facts it HAS: the server (`Pane::is_agent`, for the caps of `[orchestration]`, for who
/// types into a pane in `gate_input`, for the plugins' roster and for the power cap's `Server::check_power`) and the command line
/// (`control::power_verdict_among`, which judges the starts that the server cannot, and `control::is_agent_info`, which counts depth). A fact
/// that an asker cannot have is `false` in its hands, so the two can differ about one pane only through a fact below that one has and the
/// other has not, and `server_power_tests.rs` has a test named for each such place (`agent_pane_*`), with the whole table in one of them:
/// - `helper_note`, `started` and `thread` are the SERVER's. The command line is never told where a status came from, how a pane was started,
///   or the key of a Thread (`PaneInfo` carries none of them, and the key goes to the windows alone). The one place that needs a Thread
///   without the power cap's risk, the note about two helpers in one Folder (`control::shared_folder_note`, which only says a word), takes a
///   Thread's program, `cursio`, for it; a person's own `cursio` command in a plain shell has that program too, so the power cap cannot.
/// - `found` is the command line's, for the power cap: it has no `started` to ask, so it reads the process tree under the pane's shell for an
///   agent. The server asks `started` and reads the tree only to read a Manager's level, after it has said yes.
/// - `any_program` is the command line's, for depth: it counts every program that is not a shell (or tmux) as an agent, as it did before the
///   server knew more. The power cap does not ask it, or a person's own `cursio` command would be a Manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentFacts {
    /// An agent has said something in the pane: it has a status.
    pub said: bool,
    /// ... and that status is only a helper's note (`last_status_source` is `"subagent"`): what a person's plain shell is given when a helper
    /// that it started reports, which says nothing of an agent in the shell.
    pub helper_note: bool,
    /// The pane was started with a command (`agent start`, a `Launch` with a line).
    pub started: bool,
    /// The pane runs a Thread: it holds the key of one.
    pub thread: bool,
    /// An agent of a card was found running under the pane's shell.
    pub found: bool,
    /// Any program that is not a shell (and not tmux) in the foreground counts, and not only an agent's own binary.
    pub any_program: bool,
}

/// Whether an agent is in a pane whose foreground program is `process`, as far as the asker's `facts` go. The cheap facts come first and the
/// reading of the cards last, so a pane that is known to be an agent costs no more than it did.
pub fn is_agent_pane(facts: AgentFacts, process: &str, config: &config::Config) -> bool {
    (facts.said && !facts.helper_note)
        || facts.started
        || facts.thread
        || facts.found
        || is_agent_process(process, config)
        || (facts.any_program && !procinfo::is_shell(process) && process != "tmux")
}

/// How long after the line that starts an agent was typed the shell must be found idle at its prompt before the agent that never spoke counts as
/// ended (`line_is_over`, `PaneInner::start_line_is_over`, fix94, t1). The pane's shell is idle for the moment between the line arriving and the
/// program being started, which a look cannot tell from a program that has ended; a few seconds later it can. A helper that crashed at once takes
/// its place of `max_children` for this long, and no longer.
const START_GRACE: Duration = Duration::from_secs(5);

/// How long after the line was typed a shell that is only found in front, and never found idle at a prompt, counts as the line's program being over
/// (`line_is_over`, fix96, p1). A shell that has no line editor never turns its terminal's echo off, so it is never found idle; and a shell
/// whose startup files never end has not read the line. Both are told from a program that is merely slow by waiting this long, which is longer
/// than any startup that a person puts up with, and a line that fails at once is not in either case.
const START_LIMIT: Duration = Duration::from_secs(60);

/// Whether the program that the line typed at `typed` started in a pane's shell is over, from when the shell was last found in front
/// (`in_front`, a look that found a program there leaves it `None`) and when it was last found idle at its prompt (`idle`, fix96, p1, b320).
///
/// A shell found idle at least `START_GRACE` after the line was typed has run the line and finished with it: it had the line to read the
/// moment that it was ready for one, so a prompt that is idle again is the program's end, whether the program ran for a minute or ended
/// between two looks of `watch_panes` (a look is every 700 ms and a line that fails at once is over in milliseconds, so no look need ever find
/// the program running, which is the case that fix94's rule was made for). A look sooner than that proves nothing, for the shell is idle for
/// the moment between the line arriving and the program being started.
///
/// A shell that is merely in front proves nothing, and that is the mend: a shell is in front the whole time that it reads its own startup files
/// (5 to 10 seconds for a person with nvm, conda or a prompt framework), before it has read the line at all, and its terminal is then as the
/// system made it, echo on. It counts only after `START_LIMIT`, for a shell that never turns its echo off or never finishes starting.
fn line_is_over(typed: Option<Instant>, in_front: Option<Instant>, idle: Option<Instant>) -> bool {
    let Some(typed) = typed else { return false };
    let after = |seen: Option<Instant>, wait: Duration| seen.is_some_and(|seen| seen.saturating_duration_since(typed) >= wait);
    after(idle, START_GRACE) || after(in_front, START_LIMIT)
}

/// How long a pane must have printed nothing, after the line that starts its program was typed, for the shell in front of it to be found idle at its prompt where
/// the terminal has no echo flag to say it (a pseudo-console of Windows): longer than a prompt takes to be drawn, and shorter than `START_GRACE`.
const SHELL_QUIET: Duration = Duration::from_millis(1500);

/// Whether the shell found in front of a pane is idle at its prompt (`PaneInner::shell_idle_at`, `line_is_over`). A terminal that has the echo flag says it
/// (`at_rest`, `terminal_is_at_rest`: a Unix). A pseudo-console has none, so what a pane can tell there is what it printed: `quiet`, how long it has printed nothing
/// since the line was typed, is none while it has printed nothing since (a shell that still reads its startup files has not read the line, and the line is the first
/// thing that it answers) and while the cursor stands at the start of a row (`PaneInner::quiet_at_a_prompt`: a prompt is drawn before it), and a shell that has
/// answered the line and been quiet for `SHELL_QUIET` has drawn its prompt again.
fn shell_is_idle(in_front: bool, at_rest: bool, quiet: Option<Duration>) -> bool {
    in_front && (at_rest || quiet.is_some_and(|quiet| quiet >= SHELL_QUIET))
}

/// What the cap reads of a pane's agent (`PaneInner::agent_state`): what it said (`said`), and when it said nothing, what it left in the pane.
///
/// An agent that has said nothing is `None`, still starting or running and not yet heard, and takes a place of `max_children`. `Done` is told by
/// what an agent leaves behind and never guessed from a program that is there: one whose start line is over (`line_over`) ended before it spoke,
/// and one that spoke earlier (`spoke_before`, the time of its last word, which outlives its status) and has the shell in front of it now
/// (`shell_in_front`) has gone, as `watch_panes` forgets its status at that same look. A pane that spoke once and has a PROGRAM in front again is not
/// `Done` for what was said before: it is the next agent of a pane that is used again, and has not spoken yet. That is what a window reads, which is
/// not told when a pane last spoke (no status, an agent's program: at work), and what the server read otherwise until fix96 (p2, b319).
fn state_for_cap(said: Option<AgentState>, spoke_before: bool, shell_in_front: bool, line_over: bool) -> Option<AgentState> {
    match said {
        Some(state) => Some(state),
        None if line_over || (spoke_before && shell_in_front) => Some(AgentState::Done),
        None => None,
    }
}

/// Whether the terminal of a pane is at rest for input: its echo is off, as a shell that edits its own line turns it when it is ready for a
/// command (`pty::wait_for_prompt` waits for the same sign). A shell that is still reading its startup files has not done it yet, and a failed
/// read says no.
#[cfg(unix)]
fn terminal_is_at_rest(fd: i32) -> bool {
    // SAFETY: reads the settings of a descriptor the caller keeps open into a value we own; a failure is a no.
    unsafe {
        let mut settings: libc::termios = std::mem::zeroed();
        libc::tcgetattr(fd, &mut settings) == 0 && settings.c_lflag & libc::ECHO == 0
    }
}

/// A pane on Windows has no descriptor to read the echo flag through (`terminal_fd` is the number of its program, and a pseudo-console has no such flag), so the
/// answer is the one that a failed read gives on Unix; what the pane printed says the rest (`shell_is_idle`).
#[cfg(windows)]
fn terminal_is_at_rest(_fd: i32) -> bool {
    false
}

/// A pane's place in the family, for counting subagent depth and live children without a pty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    pub id: u32,
    pub parent: Option<u32>,
    pub is_agent: bool,
    /// What the agent in the pane last said it was doing (`PaneInner::agent_state` for the server, the pane's status for the command line).
    /// `None` is an agent that has said nothing yet and is still starting; the server says `Done` for one that never spoke and whose program
    /// has ended (`START_GRACE`), and the command line, which sees no such word, reads a shell in front as no agent at all.
    pub state: Option<AgentState>,
    pub exited: Option<i32>,
}

impl Relation {
    /// Whether the pane takes one of its parent's places under `max_children` (fix92, t1, his answer A of 2026-10-26 22:00): an agent that is
    /// starting, at work or waiting for the person. A helper that is done or has failed, a pane that is not an agent (a shell) and a pane that
    /// has ended take none, so a Manager that keeps its finished helpers open can start the next ones. The second ceiling (`open_ceiling`)
    /// counts them all.
    pub fn at_work(&self) -> bool {
        self.is_agent && self.exited.is_none() && !matches!(self.state, Some(AgentState::Done | AgentState::Error))
    }
}

/// Live child panes whose `parent` is `parent` (`exited` is `None`), sorted by pane id.
pub fn live_children_of(relations: &[Relation], parent: u32) -> Vec<u32> {
    let mut out: Vec<u32> = relations
        .iter()
        .filter(|rel| rel.parent == Some(parent) && rel.exited.is_none())
        .map(|rel| rel.id)
        .collect();
    out.sort_unstable();
    out
}

/// The live child panes of `parent` that take a place under `max_children` (`Relation::at_work`), sorted by pane id.
pub fn working_children_of(relations: &[Relation], parent: u32) -> Vec<u32> {
    let mut out: Vec<u32> = relations.iter().filter(|rel| rel.parent == Some(parent) && rel.at_work()).map(|rel| rel.id).collect();
    out.sort_unstable();
    out
}

/// How many times `max_children` a Manager may keep open under it, finished helpers and plain shells too (the second ceiling of the cap on
/// helpers, `open_ceiling`): helpers that nobody closes cannot pile up without end, and the first ceiling alone no longer stops them.
pub const OPEN_PER_PLACE: u32 = 4;

/// The most panes one Manager may keep open under it, whatever `max_children` is.
pub const OPEN_MOST: u32 = 64;

/// How many live panes, at work or not, one pane may have under it: `max_children` times `OPEN_PER_PLACE`, and never more than `OPEN_MOST`.
pub fn open_ceiling(max_children: u32) -> u32 {
    max_children.saturating_mul(OPEN_PER_PLACE).min(OPEN_MOST)
}

/// How many more helpers `parent` may start now: the smaller of what is left of `max_children` after the helpers at work and of the second
/// ceiling after every pane it keeps open. `check_orchestration_caps` refuses exactly when this is 0 (`cursio whoami` tells it as `remaining`).
pub fn children_room(config: &config::OrchestrationConfig, relations: &[Relation], parent: u32) -> u32 {
    let at_work = working_children_of(relations, parent).len() as u32;
    let open = live_children_of(relations, parent).len() as u32;
    config.max_children.saturating_sub(at_work).min(open_ceiling(config.max_children).saturating_sub(open))
}

/// What a refusal about one of the person's limits says last, to the agent that hears it: the limit is the person's, and so are Cursio's own
/// settings and its `config.toml`. The agent has ways of its own, and each refusal names them before this. It used to end with where to RAISE
/// the number, and a real omp Manager that the cap refused took that for an instruction to itself: it read `config.toml` and wrote a bigger
/// `max_children` into the person's own file (found by the real checks of 2026-10-29), and `check_caps` reads the file again at every start, so
/// the very next start would have been let through. A cap that the agent may raise is no cap. The person's way (Settings, Agents) is told
/// where a person reads it: `family::refusal_note`, on the Manager's row. `key` is the setting's name; `family::refusal_note` reads
/// `max_children`, `max_depth` and `orchestration.enabled` back out of the words, so each stays in them.
fn the_persons_limit(key: &str) -> String {
    format!("The limit (`{key}`) is the person's: Cursio's own settings and config.toml are not yours to change")
}

/// What the refusal of the helpers at work calls them after their count: one helper is `1 agent that is`, any other number `6 agents that are`. `waits_for_a_place` looks for both.
const AT_WORK_ONE: &str = "agent that is";
const AT_WORK_MANY: &str = "agents that are";

/// What a start (and an adoption) is told when the helpers at work fill `max_children`. The number after `already started` is read back by
/// `family::refusal_note` for the rail's note, so the words keep that shape.
fn at_work_refusal(parent: u32, at_work: u32) -> String {
    let those = if at_work == 1 { AT_WORK_ONE } else { AT_WORK_MANY };
    format!(
        "refused: pane {parent} already started {at_work} {those} still at work (starting, working or waiting for you); workers that are finished do not count, so wait for one to finish, do the work yourself, or tell the person. {}",
        the_persons_limit("orchestration.max_children")
    )
}

/// Whether a refusal is the one that the helpers at work give (`at_work_refusal`): the one that a helper's end mends, so that a start refused by it may wait for its place
/// (`control::place_queue`). The refusals that no wait mends are not it: orchestration switched off, a family too deep, and finished helpers that fill the second ceiling, which only
/// closing them frees. It reads the words as `refusal_count` does, so `at_work_refusal` keeps the shape that both read. The start of a refusal is spelled `wire::REFUSED`, not as a string that begins `refused: `: that
/// would be taken for words that a reply says, and `server_refusal_words_tests` wants a row of its table for every one of those.
pub fn waits_for_a_place(message: &str) -> bool {
    message.strip_prefix(wire::REFUSED).is_some_and(|rest| rest.starts_with("pane "))
        && [AT_WORK_ONE, AT_WORK_MANY].iter().any(|those| message.contains(&format!(" {those} still at work (")))
}

/// What a start (and an adoption) is told when the panes it keeps open, finished ones and all, fill the second ceiling (`open_ceiling`).
fn kept_open_refusal(parent: u32, open: u32, at_work: u32, max_children: u32) -> String {
    let finished = open.saturating_sub(at_work);
    let (who, advice) = if finished > 0 {
        (format!("{finished} finished or idle"), "close the finished ones with `pane_close` (`cursio close`)")
    } else {
        ("all at work".to_string(), "wait for one to finish")
    };
    format!(
        "refused: pane {parent} already started {open} agents and keeps all of them open ({who}); at most {} may stay open (four times `orchestration.max_children`, up to {OPEN_MOST}), so {advice}, do the work yourself, or tell the person. {}",
        open_ceiling(max_children),
        the_persons_limit("orchestration.max_children")
    )
}

/// What a start is told when `orchestration.enabled` is off: no agent may start agents here. Said the same by a start, by a tab that opens
/// several panes and by a plugin that starts a pane. `family::refusal_note` reads `orchestration is disabled` and `orchestration.enabled`.
pub fn orchestration_off_refusal() -> String {
    format!(
        "refused: worker orchestration is disabled, so no agent may start agents here: do the work yourself, or tell the person. {}",
        the_persons_limit("orchestration.enabled")
    )
}

/// What a start (and a tab that opens panes) is told when the pane that asks is as deep in a family of agents as `max_depth` allows.
/// `family::refusal_note` reads the number after `max_depth =`.
fn too_deep_refusal(parent: u32, parent_depth: u32, max_depth: u32) -> String {
    format!(
        "refused: pane {parent} is at worker depth {parent_depth} (max_depth = {max_depth}); a pane this deep starts no more workers: do the work yourself, or tell the person. {}",
        the_persons_limit("orchestration.max_depth")
    )
}

/// What a tab that asks for more panes than `max_tab_panes` is told.
fn too_many_tab_panes_refusal(most: u32, asked: usize) -> String {
    format!(
        "refused: a tab may open at most {most} panes ({asked} asked for); open fewer at once, or tell the person. {}",
        the_persons_limit("orchestration.max_tab_panes")
    )
}

/// What the person's own drop of a pane on a Manager is told when the family would go deeper than `max_depth` (`check_adoption`). A window
/// reads it, and the person sees the note of `family::refusal_note` and not these words.
fn too_deep_to_adopt_refusal(deepest: u32, max_depth: u32) -> String {
    format!(
        "refused: that would put a pane at worker depth {deepest} (max_depth = {max_depth}); drop it on a pane that is higher up. {}",
        the_persons_limit("orchestration.max_depth")
    )
}

/// What a plugin's input is told when the pane it types into is busy and the input may not be held (`gate_plugin_input`): the way on is to wait.
const TARGET_BUSY: &str = "refused: target pane is busy; try again when it is idle";

/// What an agent is told when it aims a call at the pane that it runs in (typing into it, pressing keys in it, answering it, ending it). The
/// MCP tools and a request that the server gets say the same words.
pub fn own_pane_refusal(pane: u32) -> String {
    format!(
        "pane {pane} is the pane you are running in: typing into it, pressing keys in it, answering it or ending it is not yours to do. Start a pane of your own with pane_spawn or agent_start."
    )
}

/// How many agent panes sit strictly above `pane` in the `parent` chain. Cycle-safe.
pub fn agent_depth_of(relations: &[Relation], pane: u32) -> u32 {
    let mut visited = std::collections::HashSet::new();
    visited.insert(pane);
    let mut cur = relations.iter().find(|rel| rel.id == pane).and_then(|rel| rel.parent);
    let mut depth = 0;
    while let Some(id) = cur {
        if !visited.insert(id) {
            break;
        }
        let Some(rel) = relations.iter().find(|rel| rel.id == id) else {
            break;
        };
        if rel.is_agent {
            depth += 1;
        }
        cur = rel.parent;
    }
    depth
}

/// The subagent depth a new child of `parent` would have: counts agent panes at or above `parent`. Cycle-safe.
pub fn spawn_depth_from(relations: &[Relation], parent: u32) -> u32 {
    let mut visited = std::collections::HashSet::new();
    let mut cur = Some(parent);
    let mut depth = 0;
    while let Some(id) = cur {
        if !visited.insert(id) {
            break;
        }
        let Some(rel) = relations.iter().find(|rel| rel.id == id) else {
            break;
        };
        if rel.is_agent {
            depth += 1;
        }
        cur = rel.parent;
    }
    depth
}

/// How long an `--idem` key is remembered per parent pane (10 minutes).
pub const IDEM_TTL: Duration = Duration::from_secs(600);

/// An idempotence entry remembered for `(parent_pane, key)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdemEntry {
    pub pane: u32,
    pub input: Option<String>,
    pub at: Instant,
}

/// Outcome of checking an `--idem` key before launching a pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdemOutcome {
    Fresh,
    Replay(u32),
    Mismatch(String),
}

/// Checks `(parent_pane, key)` against `table`, pruning expired entries (> 10 minutes).
pub fn check_idem_table(
    table: &mut HashMap<(Option<u32>, String), IdemEntry>,
    parent_pane: Option<u32>,
    key: &str,
    input: Option<&str>,
    now: Instant,
) -> IdemOutcome {
    table.retain(|_, entry| now.saturating_duration_since(entry.at) < IDEM_TTL);
    let slot = (parent_pane, key.to_string());
    if let Some(existing) = table.get(&slot) {
        if existing.input.as_deref() == input {
            IdemOutcome::Replay(existing.pane)
        } else {
            IdemOutcome::Mismatch(format!(
                "refused: idempotence key `{key}` was already used for another command (pane {}); use a new key for a different command",
                existing.pane
            ))
        }
    } else {
        IdemOutcome::Fresh
    }
}

/// Checks `[orchestration]` caps for a `Spawn` or `Launch` carrying `parent_pane`. The cap on helpers counts the ones AT WORK (`Relation::at_work`,
/// at most `max_children`), and a second, larger ceiling counts every live child, finished ones too (`open_ceiling`).
pub fn check_orchestration_caps(
    config: &config::OrchestrationConfig,
    relations: &[Relation],
    parent_pane: Option<u32>,
) -> Result<(), String> {
    let Some(parent) = parent_pane else {
        return Ok(());
    };
    if !config.enabled {
        return Err(orchestration_off_refusal());
    }
    let child_depth = spawn_depth_from(relations, parent);
    if child_depth > config.max_depth {
        let parent_depth = agent_depth_of(relations, parent);
        return Err(too_deep_refusal(parent, parent_depth, config.max_depth));
    }
    // Two ceilings (fix92, t1): the helpers AT WORK may be `max_children`, and every pane that is kept open, finished ones too, at most
    // `open_ceiling`. The first is the cap he knows; the second only stops helpers that nobody closes from piling up.
    let at_work = working_children_of(relations, parent).len() as u32;
    if at_work >= config.max_children {
        return Err(at_work_refusal(parent, at_work));
    }
    let open = live_children_of(relations, parent).len() as u32;
    if open >= open_ceiling(config.max_children) {
        return Err(kept_open_refusal(parent, open, at_work, config.max_children));
    }
    Ok(())
}

/// Checks that the person may put the pane `pane` under the pane `parent` after the fact (`Request::Adopt`). The guards are those of a
/// start (`check_orchestration_caps`), with the sentences that name the setting: how deep the family may go, counting the panes that
/// are under `pane` already, and how many live panes `parent` may have (the helpers at work, and the second ceiling of all that stay open;
/// a pane that is not at work takes no place of the first). A start cannot meet the one guard that is added: a pane cannot go
/// under itself, nor under a pane that it started (that would be a circle). The switch `orchestration.enabled` is not asked: it says
/// whether agents may start agents, and this is the person's own doing. A pane that is under `parent` already is no change, and is
/// never refused.
pub fn check_adoption(config: &config::OrchestrationConfig, relations: &[Relation], pane: u32, parent: u32) -> Result<(), String> {
    if pane == parent {
        return Err("refused: a pane cannot go under itself; drop it on another pane".to_string());
    }
    let (Some(this), Some(_)) = (relations.iter().find(|rel| rel.id == pane), relations.iter().find(|rel| rel.id == parent)) else {
        return Err("no such pane".to_string());
    };
    if this.parent == Some(parent) {
        return Ok(());
    }
    let pairs: Vec<(u32, Option<u32>)> = relations.iter().map(|rel| (rel.id, rel.parent)).collect();
    let below = wire::subtree_panes(pane, &pairs);
    if below.contains(&parent) {
        return Err(format!("refused: pane {parent} is under pane {pane} already; a pane cannot go under one that it began: drop it on another pane"));
    }
    // Where each pane of the family that moves would stand, counted as a start counts: by the agents above it.
    let moved: Vec<Relation> =
        relations.iter().map(|rel| if rel.id == pane { Relation { parent: Some(parent), ..rel.clone() } } else { rel.clone() }).collect();
    let deepest = below.iter().map(|id| agent_depth_of(&moved, *id)).max().unwrap_or(0);
    if deepest > config.max_depth {
        return Err(too_deep_to_adopt_refusal(deepest, config.max_depth));
    }
    adoption_room(config, relations, this, parent)
}

/// The last question of `check_adoption`, on its own: whether `this` may go under `parent` as far as the number of panes goes, by the two ceilings
/// of the cap on helpers (fix94, t2). A window that has only some of the panes asks it before a tab is dropped on a Manager
/// (`workspace/tab_hook.rs`), over the relations it can build, so that it counts as the server does and never refuses what the server allows.
pub fn adoption_room(config: &config::OrchestrationConfig, relations: &[Relation], this: &Relation, parent: u32) -> Result<(), String> {
    // A pane that has ended is not a live child, and takes no room. One that is not at work (a shell, a helper that is done) takes no place of
    // `max_children`, only of the second ceiling, as it does when it is started.
    if this.exited.is_none() {
        let at_work = working_children_of(relations, parent).len() as u32;
        if this.at_work() && at_work >= config.max_children {
            return Err(at_work_refusal(parent, at_work));
        }
        let open = live_children_of(relations, parent).len() as u32;
        if open >= open_ceiling(config.max_children) {
            return Err(kept_open_refusal(parent, open, at_work, config.max_children));
        }
    }
    Ok(())
}

/// The number that a refusal of the caps names (`pane 7 already started 6 agents ...`): how many helpers stood in the way. Both refusals, of the
/// helpers at work and of the panes kept open, say it in this shape (`family::refusal_note` reads it too), so a window that asked `adoption_room`
/// can say the very words that the server would.
pub fn refusal_count(said: &str) -> Option<u32> {
    let after = said.split("already started ").nth(1)?;
    after.split(|letter: char| !letter.is_ascii_digit()).next()?.parse().ok()
}

/// Maximum character length of a child's answer, ask, or error reason in a parent report.
pub const REPORT_MAX_CHARS: usize = 1200;

/// Window within which multiple finishing children are merged into one `[cursio] N agents finished: ...` report.
pub const REPORT_MERGE_WINDOW: Duration = Duration::from_secs(2);

/// Formats a child turn duration for a parent report (e.g. `4m12s` or `12s`).
pub fn format_report_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let mins = secs / 60;
    let rem = secs % 60;
    if mins > 0 {
        format!("{mins}m{rem:02}s")
    } else {
        format!("{rem}s")
    }
}

/// Redacts secrets (`crate::report::redact`) and cuts at `REPORT_MAX_CHARS` (1,200 characters)
/// on a line boundary when the text spans multiple lines.
pub fn clean_report_excerpt(raw: &str) -> String {
    let redacted = crate::report::redact(raw.trim());
    if redacted.chars().count() <= REPORT_MAX_CHARS {
        return redacted;
    }
    // Both cuts end where a cluster of letters ends (`graphemes::head`): a flag, a family of emoji or a letter with its accents is whole or gone.
    let prefix = crate::graphemes::head(&redacted, REPORT_MAX_CHARS);
    if let Some(nl) = prefix.rfind('\n')
        && nl > 0
    {
        return prefix[..nl].trim_end().to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(&redacted, REPORT_MAX_CHARS.saturating_sub(1)).trim_end())
}

/// Where a child works, in the words a `[cursio]` report names it, when that is not the folder of the pane it reports to: the home folder
/// written `~`, on one line, and what looks like a secret taken out as in the rest of the report. Nothing when the two are the same
/// folder, and nothing when either is not known: a report says no more of a folder than it knows to be another.
pub fn report_folder(child: Option<&str>, parent: Option<&str>) -> Option<String> {
    let (child, parent) = (child?.trim(), parent?.trim());
    let bare = |path: &str| path.trim_end_matches(crate::os_paths::separators()).to_string();
    if child.is_empty() || bare(child) == bare(parent) {
        return None;
    }
    let short = match procinfo::home().as_deref().map(|home| std::path::Path::new(child).strip_prefix(home)) {
        Some(Ok(rest)) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(Ok(rest)) => crate::os_paths::tilde_form(rest),
        _ => child.to_string(),
    };
    let one_line: String = short.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    Some(clean_report_excerpt(&one_line))
}

/// Structured child transition event to be formatted into a `[cursio]` parent report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildReport {
    pub child_pane: u32,
    pub child_name: String,
    pub state: AgentState,
    pub duration: Duration,
    pub detail: String,
    pub at: Instant,
    /// The folder the child works in, already as the report says it (`report_folder`), when it is not its Manager's.
    pub folder: Option<String>,
    /// The sentence of a report that is not about a change of state, said whole (two Worktrees that changed one file, `server_overlap`): it is
    /// the clause as it stands, with no pane number in front.
    pub said: Option<String>,
    /// What the helper waits for, when it waits (`Waiting`): a question, a permission, a plan or a sign-in, as far as what can be seen of the ask says
    /// (`Pane::wait_kind`). None where that is not known (a wait that shows nothing and says nothing of what it is), and for a report that is not about
    /// a wait. The words that the Manager's agent is told say what it may do about each (`format_child_clause`).
    pub wait: Option<crate::waiting::Kind>,
    /// How many background tasks of the helper still run, for a `Done` that its Thread's engine told with a roster that was not empty: the helper is done
    /// for now and they will wake it, which is not the same as finished (`background_clause`). Zero for every other report, and for a `Done` with none.
    pub background: u32,
}

/// What a report says of a helper that is done while background tasks of its own still run, in plain English as every clause of a report is (a
/// report is read by the Manager's model): `done for now, 2 background tasks still run and will wake it`. The Thread's note says the same in the
/// person's language (`manager::background_note`).
pub fn background_clause(tasks: u32) -> String {
    if tasks == 1 {
        "done for now, 1 background task still runs and will wake it".to_string()
    } else {
        format!("done for now, {tasks} background tasks still run and will wake it")
    }
}

/// Puts at the end of a report what a box of reports let go: nothing for none, `(+1 earlier report dropped)`, `(+N earlier reports dropped)`. A
/// Thread Manager's held reports say it in the same words (`Engine::flush_held_wakes`, fix92, t3), and `acp::transcript` knows the shape.
pub fn append_dropped_notice(base: String, dropped: usize) -> String {
    if dropped == 0 {
        base
    } else if dropped == 1 {
        format!("{base} (+1 earlier report dropped)")
    } else {
        format!("{base} (+{dropped} earlier reports dropped)")
    }
}

fn format_child_clause(r: &ChildReport) -> String {
    if let Some(said) = &r.said {
        return said.clone();
    }
    let who = if r.child_name.trim().is_empty() { "agent" } else { r.child_name.trim() };
    let pane = r.child_pane;
    let dur = format_report_duration(r.duration);
    let detail = clean_report_excerpt(&r.detail);
    match r.state {
        // Its turn ended while background tasks of its own still run: it has not finished, they will wake it and it will report again. A Manager that
        // read `finished` and the answer of the turn that ended would take that answer for the last one.
        AgentState::Done if r.background > 0 => {
            let folder = r.folder.as_deref().map(|folder| format!(" (in {folder})")).unwrap_or_default();
            format!(
                "pane {pane} ({who}) is {}{folder}; its turn took {dur}. Its last answer so far: \"{detail}\" (read all of it: cursio read {pane})",
                background_clause(r.background)
            )
        }
        // A helper that was stopped did not finish: what it ended with (`Cancelled`) is no answer, and a Manager that read it as one would take the work for done.
        AgentState::Done if crate::activity::is_stop_words(&r.detail) => {
            let folder = r.folder.as_deref().map(|folder| format!(" (in {folder})")).unwrap_or_default();
            let why = crate::activity::stop_reason(&r.detail).map(|why| format!(": {why}")).unwrap_or_default();
            format!("pane {pane} ({who}) was stopped{folder} after {dur}{why}; it gave no answer (read what it did: cursio read {pane})")
        }
        AgentState::Done => {
            let folder = r.folder.as_deref().map(|folder| format!(" (in {folder})")).unwrap_or_default();
            format!("pane {pane} ({who}) finished{folder} in {dur}. Its last answer: \"{detail}\" (read all of it: cursio read {pane})")
        }
        AgentState::Waiting => wait_kind::wait_clause(pane, who, &detail, r.wait),
        AgentState::Error => format!(
            "pane {pane} ({who}) failed in {dur}: \"{detail}\" (read all of it: cursio read {pane})"
        ),
        // Only a helper that has gone quiet is reported while it works (`server_quiet`): it says what is known, which is how long, and
        // what the helper last said it was doing. Never that it hung: a long build is quiet and fine.
        AgentState::Working => {
            let said = if detail.is_empty() { String::new() } else { format!("; it last said it was doing: \"{detail}\"") };
            format!("pane {pane} ({who}) has shown nothing for {}{said} (read it: cursio read {pane})", quiet::silence_words(r.duration.as_secs()))
        }
    }
}

/// Composes the `[cursio]` report text for a single child transition.
pub fn format_single_child_report(r: &ChildReport, dropped: usize) -> String {
    let base = format!("[cursio] {}", format_child_clause(r));
    append_dropped_notice(base, dropped)
}

/// Composes a single `[cursio]` message from one or more child transitions that were merged within 2 s.
pub fn format_merged_child_reports(reports: &[ChildReport], dropped: usize) -> String {
    if reports.len() == 1 {
        return format_single_child_report(&reports[0], dropped);
    }
    let count = reports.len();
    let clauses: Vec<String> = reports.iter().map(format_child_clause).collect();
    // A quiet helper has not finished: its clause stands as it is when one is told with others.
    let base = if reports.iter().any(|r| r.state == AgentState::Working) {
        format!("[cursio] {}", clauses.join("; "))
    } else if reports.iter().any(|r| r.state == AgentState::Done && r.background > 0) {
        // A helper that is done for now has not finished either: the count does not say that all of them did.
        format!("[cursio] {count} agents reported: {}", clauses.join("; "))
    } else {
        format!("[cursio] {count} agents finished: {}", clauses.join("; "))
    };
    append_dropped_notice(base, dropped)
}

/// Fallback `[cursio]` report text for a `SubagentWake` whose `report` field was omitted.
pub fn format_wake_fallback(wake: &wire::SubagentWake) -> String {
    if let Some(report) = &wake.report {
        return report.clone();
    }
    let detail = match wake.state {
        AgentState::Waiting => wake
            .ask
            .as_deref()
            .or(wake.message.as_deref())
            .unwrap_or("Needs input"),
        AgentState::Done => wake.message.as_deref().unwrap_or("Done"),
        AgentState::Error => wake.message.as_deref().unwrap_or("Failed"),
        AgentState::Working => wake.message.as_deref().unwrap_or("Working"),
    };
    format_single_child_report(
        &ChildReport {
            child_pane: wake.child_pane,
            child_name: wake.child_name.clone().unwrap_or_else(|| "agent".to_string()),
            state: wake.state,
            duration: Duration::ZERO,
            detail: detail.to_string(),
            at: Instant::now(),
            folder: None,
            said: None,
            wait: None,
            background: wake.background,
        },
        0,
    )
}

/// Maximum number of pending child reports (or queued idle inputs) held per pane.
pub const INBOX_CAPACITY: usize = 16;

/// What an input is told when `--when idle` would hold it for a pane that already holds `INBOX_CAPACITY` of them (fix92, t2): the limit, and the
/// two ways on. It is a refusal like the caps', so the sender hears it as an error and can try again.
fn held_inbox_full(pane: u32) -> String {
    format!(
        "refused: pane {pane} already has {INBOX_CAPACITY} inputs held until it is idle, which is all it keeps; wait for it to be idle, or send without `--when idle`"
    )
}

/// Cooldown after a human types in a pane before automated reports or `--when idle` inputs are delivered.
pub const HUMAN_TYPING_COOLDOWN: Duration = Duration::from_secs(5);

/// Whether what a window wrote to a pane is its own `Resend` ("Tell all of it again", `chat::Input::Resend`), which it writes by itself
/// when it attaches to a Thread that was here before it and when it first hears a conversation from the middle. No person typed it, so it
/// does not start `HUMAN_TYPING_COOLDOWN`: the first prompt that `cursio agent start --prompt` says to a Thread right after a window
/// attaches was refused for it ("the user is typing in that pane", exit 5). Only the whole command counts, as the window writes it in one
/// frame: any other bytes, a key among them, are a person's as before.
pub fn is_resend(data: &[u8]) -> bool {
    static COMMAND: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    data == COMMAND.get_or_init(|| crate::chat::input_command(&crate::chat::Input::Resend).into_bytes()).as_slice()
}

/// What a window's write to a pane is, for the two things the server keeps of it: whether a person is typing in the pane (the cooldown that an
/// agent's prompt waits out) and which pane the person is in (`panes.focused` of the plugin API). A window writes more than keys in the same
/// frame: its own `Resend`, and the reports of focus that a program asked to hear (`ESC [ I` when the pane gains focus and `ESC [ O` when it
/// loses it: `Terminal::focus_changed`, mode 1004). Each is told by its exact bytes, as the window writes it in one frame, so that anything
/// else, a key among it, is a person's as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowWrite {
    /// The window's own `Resend`: nobody typed it, and it says nothing of where the person is (a window asks every Thread it attaches to).
    Resend,
    /// The pane gained focus: it is the one the person is in, and nobody typed.
    FocusIn,
    /// The pane lost focus: nobody typed, and it is not the pane the person is in. The one that is, is what the pane that gains focus says.
    /// A window's views are told of a move of focus one after the other in the order they were made in (GPUI gives one event to every
    /// listener in turn), so this may come after the other pane's `FocusIn`, and a loss that moved the answer would name the pane left.
    FocusOut,
    /// Anything else: a person's keys, a paste, a click, the wheel.
    Keys,
}

impl WindowWrite {
    /// Whether a person typed it, which begins `HUMAN_TYPING_COOLDOWN`.
    pub fn is_typing(self) -> bool {
        self == WindowWrite::Keys
    }

    /// Whether it says that the pane is the one the person is in (`Server::last_focused_pane`).
    pub fn says_focused(self) -> bool {
        matches!(self, WindowWrite::Keys | WindowWrite::FocusIn)
    }
}

/// What a window wrote into a pane, as the server takes it (see `WindowWrite`).
pub fn window_write(data: &[u8]) -> WindowWrite {
    if is_resend(data) {
        WindowWrite::Resend
    } else if data == b"\x1b[I" {
        WindowWrite::FocusIn
    } else if data == b"\x1b[O" {
        WindowWrite::FocusOut
    } else {
        WindowWrite::Keys
    }
}

/// Minimum interval between `[cursio]` parent reports delivered to a single terminal parent pane.
pub const REPORT_MIN_INTERVAL: Duration = Duration::from_secs(15);

/// Rolling window for the per-parent hourly report cap.
pub const REPORT_HOURLY_WINDOW: Duration = Duration::from_secs(3600);

/// Maximum number of `[cursio]` parent reports delivered to a single terminal parent pane per hour.
pub const REPORT_MAX_PER_HOUR: usize = 30;

/// Per-parent inbox and rate limiter for `[cursio]` child reports delivered to a terminal parent.
#[derive(Clone, Debug, Default)]
pub struct ParentReportBox {
    pub pending: std::collections::VecDeque<ChildReport>,
    pub dropped: usize,
    pub sent_at: std::collections::VecDeque<Instant>,
}

/// Whether `msg` is an empty or placeholder status word rather than an actual answer or error message.
pub fn is_generic_end_message(msg: &str) -> bool {
    let trimmed = msg.trim();
    trimmed.is_empty()
        || matches!(
            trimmed,
            "Done" | "done" | "Completed" | "completed" | "Finished" | "finished" | "Failed" | "failed" | "Error" | "error"
        )
}

/// Whether `after` carries more answer/error text than `before` for the same turn end.
pub fn better_end_message(before: Option<&str>, after: Option<&str>) -> bool {
    let Some(after) = after.map(str::trim).filter(|s| !is_generic_end_message(s)) else {
        return false;
    };
    let Some(before) = before.map(str::trim).filter(|s| !is_generic_end_message(s)) else {
        return true;
    };
    after.chars().count() > before.chars().count()
}

impl ParentReportBox {
    pub fn enqueue(&mut self, report: ChildReport) {
        if self.pending.len() >= INBOX_CAPACITY {
            self.pending.pop_front();
            self.dropped += 1;
        }
        self.pending.push_back(report);
    }

    /// Upgrades the most recent undelivered `Done`/`Error` report for `report.child_pane` in place
    /// when `report` carries more answer/error text for the same turn end.
    pub fn upgrade_pending(&mut self, report: ChildReport) {
        if let Some(existing) = self
            .pending
            .iter_mut()
            .rev()
            .find(|r| r.child_pane == report.child_pane && matches!(r.state, AgentState::Done | AgentState::Error))
            && better_end_message(Some(&existing.detail), Some(&report.detail))
        {
            existing.detail = report.detail;
            existing.state = report.state;
            // Only a Thread's engine knows of background tasks, so a report that comes from another way of hearing the end has none to say: the count
            // that was told stays.
            existing.background = existing.background.max(report.background);
        }
    }

    fn prune_window(&mut self, now: Instant) {
        while self
            .sent_at
            .front()
            .is_some_and(|&t| now.saturating_duration_since(t) >= REPORT_HOURLY_WINDOW)
        {
            self.sent_at.pop_front();
        }
    }

    pub fn next_wakeup_delay(
        &mut self,
        parent_idle: bool,
        last_human_key_at: Option<Instant>,
        now: Instant,
    ) -> Option<Duration> {
        if self.pending.is_empty() || !parent_idle {
            return None;
        }
        self.prune_window(now);
        let mut wait = Duration::ZERO;
        if let Some(human_at) = last_human_key_at {
            let elapsed = now.saturating_duration_since(human_at);
            if elapsed < HUMAN_TYPING_COOLDOWN {
                wait = wait.max(HUMAN_TYPING_COOLDOWN - elapsed);
            }
        }
        if let Some(&last_sent) = self.sent_at.back() {
            let elapsed = now.saturating_duration_since(last_sent);
            if elapsed < REPORT_MIN_INTERVAL {
                wait = wait.max(REPORT_MIN_INTERVAL - elapsed);
            }
        }
        if self.sent_at.len() >= REPORT_MAX_PER_HOUR
            && let Some(&oldest) = self.sent_at.front()
        {
            let elapsed = now.saturating_duration_since(oldest);
            if elapsed < REPORT_HOURLY_WINDOW {
                wait = wait.max(REPORT_HOURLY_WINDOW - elapsed);
            }
        }
        Some(wait)
    }

    /// If `parent_idle` is true, the human has not typed within 5 s, and the rate limit
    /// (1 per 15 s, 30 per hour) allows it, drains and merges the pending reports into one
    /// `[cursio]` message and records its send timestamp.
    pub fn poll_ready(
        &mut self,
        parent_idle: bool,
        last_human_key_at: Option<Instant>,
        now: Instant,
    ) -> Option<String> {
        let delay = self.next_wakeup_delay(parent_idle, last_human_key_at, now)?;
        if !delay.is_zero() {
            return None;
        }
        let mut items = Vec::new();
        if let Some(first) = self.pending.pop_front() {
            items.push(first);
            while let Some(next) = self.pending.front() {
                if next.at.saturating_duration_since(items.last().unwrap().at) <= REPORT_MERGE_WINDOW
                    || now.saturating_duration_since(next.at) >= REPORT_MERGE_WINDOW
                {
                    items.push(self.pending.pop_front().unwrap());
                } else {
                    break;
                }
            }
        }
        let dropped = std::mem::take(&mut self.dropped);
        self.sent_at.push_back(now);
        Some(format_merged_child_reports(&items, dropped))
    }
}

/// Whether a `Say` or `Keys` request came from a human or from an agent pane (`CURSIO_PANE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputCaller {
    Human,
    Agent,
}

/// Target pane state for the server's typing guard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetInputState {
    Idle,
    Working,
    WaitingForPerson,
}

/// Decision made by the server's typing guard for `Say` / `Keys`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputDecision {
    Send,
    HoldUntilIdle,
    Refuse(String),
}

/// Input queued with `--when idle` in the server's per-pane inbox (bounded at 16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldInput {
    Say { text: String, enter: bool },
    Keys { keys: Vec<String> },
}

/// Pure decision table for `Request::Say` and `Request::Keys`.
pub fn decide_input(
    caller: InputCaller,
    target: TargetInputState,
    human_typed_recently: bool,
    when_idle: bool,
    force: bool,
) -> InputDecision {
    let can_force = force && caller == InputCaller::Human;
    if target == TargetInputState::WaitingForPerson {
        if can_force {
            return InputDecision::Send;
        }
        return InputDecision::Refuse("refused: the agent is waiting for you; answer it first".into());
    }
    if human_typed_recently {
        if can_force {
            return InputDecision::Send;
        }
        if when_idle {
            return InputDecision::HoldUntilIdle;
        }
        return InputDecision::Refuse(
            "refused: the user is typing in that pane; pass --when idle to queue until idle".into(),
        );
    }
    if target == TargetInputState::Working && when_idle && !can_force {
        return InputDecision::HoldUntilIdle;
    }
    InputDecision::Send
}

/// What an agent's input at a pane that waits for the person is told to be, as far as the screen and the status show it (`Pane::ask_seen`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskSeen {
    /// The ask is a permission to give: one of its offers lets the agent do what it asked, or what it said of its wait says so
    /// (`waiting::asks_permission`). An ask that shows neither is a question.
    pub permission: bool,
    /// The keys of the call are exactly what `cursio answer` presses for an option of the menu on the screen NOW, and that option
    /// refuses (true) or does not (false). None when they are not the keys of an answer, or no menu can be read.
    pub chosen_refuses: Option<bool>,
    /// The input is the ONE line of why that follows the refusal this same agent just pressed (`wait_kind::Refusals`): one line of text, the
    /// helper's status is still the one that was refused, and no list of offers is on its screen any more.
    pub reason: bool,
}

/// The words that refuse an agent what only the user may do: allow what a helper asked to do. They name the two places where the user
/// does it, the Board and the helper's own pane; an agent that gets them says so to the user (`tell the user`) and goes no further.
pub fn permission_refusal(target: u32) -> String {
    format!(
        "refused: what a worker asks to be allowed is the user's to allow: tell the user, who allows it on the Board or in pane {target}"
    )
}

/// The guard of what a helper asks to be allowed (the owner's rule of 2026-10-24: a helper gets no more power than its Manager, and an
/// agent may answer the helper's questions but may not allow its requests for permission). It is for an AGENT's input at a pane that
/// waits for the person, and says what to do with it, or None where the typing guard's table (`decide_input`) is to decide as always:
/// - a permission ask: whatever the agent sends is refused with the words above, except the keys of an answer that REFUSES (`No`,
///   `Reject`), which are the user's wish in the agent's hands and are let go (a person typing in the pane first is still waited for);
/// - a question: the keys of an answer, which `cursio answer` presses with the force, go through the same way; nothing else does,
///   and it is refused as it always was (`answer it first`, which points at `cursio answer`);
/// - the one line of why that follows an agent's own refusal (`AskSeen::reason`): it is typed, once, for the helper to read.
pub fn guard_answer(seen: &AskSeen, force: bool, target: u32, human_typed_recently: bool) -> Option<InputDecision> {
    if seen.reason {
        // As if the pane were idle, as for an answer: only a person typing there holds it, and it is not kept for later.
        return Some(decide_input(InputCaller::Agent, TargetInputState::Idle, human_typed_recently, false, false));
    }
    let answer_goes = match seen.chosen_refuses {
        Some(refuses) => force && (refuses || !seen.permission),
        None => false,
    };
    if answer_goes {
        // As if the pane were idle: only what a person typing there does to anyone's input still holds, and it is not held for later (a key
        // pressed when the helper is done is no answer to what it asked).
        return Some(decide_input(InputCaller::Agent, TargetInputState::Idle, human_typed_recently, false, false));
    }
    seen.permission.then(|| InputDecision::Refuse(permission_refusal(target)))
}

impl Pane {
    fn write(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            // Counted before it is sent, so that the writer, which may take it at once, never takes more than was added.
            let size = bytes.len();
            self.unread.bytes.fetch_add(size, Ordering::Relaxed);
            if lock(&self.input).send(bytes).is_err() {
                unread::written(&self.unread.bytes, size);
            }
        }
    }

    /// Tells the windows that look what the program printed, under the pane's lock (`inner`) as the order of the frames asks. A window that
    /// cannot keep up is not waited for: it is shown the pane as it is when it can take it (`Lag`). A pane that runs a Thread is the exception:
    /// its output carries the Thread's own events, which a picture of the screen does not hold, so a window that cannot keep up with it is
    /// waited for as before (such a pane prints a line for each thing the agent does, not a screenful at once).
    fn broadcast_output(&self, inner: &mut PaneInner, bytes: &[u8]) {
        let frame = Arc::new(wire::output(self.id, bytes));
        let lag_ok = self.chat.is_none() || inner.chat_over;
        inner.subscribers.retain(|client| client.output(self.id, frame.clone(), lag_ok));
    }

    /// The pane that started this one, or that the person gave it as its parent.
    fn parent(&self) -> Option<u32> {
        *lock(&self.parent_pane)
    }

    /// Whether the person marked the agent in this pane as a manager.
    fn is_manager(&self) -> bool {
        self.manager.load(Ordering::Acquire)
    }

    /// What the agent of a Thread in this pane started in groups of its own, read now, while the programs of the pane are there to be read: none for a pane that is no
    /// Thread, whose shell's jobs are the person's to keep (a job that was left running is left running when the pane is closed).
    fn commands_of_thread(&self) -> Vec<crate::acp::command_groups::Target> {
        if self.chat.is_none() || lock(&self.inner).chat_over {
            return Vec::new();
        }
        match crate::os_process::Pid::try_from(self.pid) {
            Ok(pid) if pid > 1 => crate::acp::command_groups::look(pid),
            _ => Vec::new(),
        }
    }

    /// When this pane, as a helper, wakes the pane that started it (`Request::WakeMode`).
    pub fn wake_mode(&self) -> wire::WakeMode {
        wire::WakeMode::from_u8(self.wake_mode.load(Ordering::Acquire))
    }

    /// Notes that this pane took the place of `these` (the pane that it replaced and what that one had replaced, oldest first), so that a window that opens to a layout written
    /// before the change can find the pane that is here now (`PaneInfo::replaced`). Only the last `REPLACED_KEPT` stay, and a pane is told once.
    fn took_the_place_of(&self, these: &[u32]) {
        let mut kept = lock(&self.replaced);
        for &gone in these {
            if gone != self.id && !kept.contains(&gone) {
                kept.push(gone);
            }
        }
        let over = kept.len().saturating_sub(REPLACED_KEPT);
        kept.drain(..over);
    }

    fn info(&self) -> PaneInfo {
        let inner = lock(&self.inner);
        PaneInfo {
            id: self.id,
            pid: self.pid,
            cols: inner.size.cols,
            rows: inner.size.rows,
            scrollback: inner.scrollback,
            process: inner.process.clone(),
            cwd: inner.cwd.clone(),
            title: inner.title.clone(),
            exited: inner.exited,
            status: inner.status.clone(),
            name: inner.name.clone(),
            ports: inner.ports.clone(),
            parent: self.parent(),
            children: Vec::new(),
            manager: self.is_manager(),
            tab: None,
            parked: self.parked.load(Ordering::Acquire),
            mode: inner.mode.clone(),
            floating: self.floating.load(Ordering::Acquire),
            restarted_from: None,
            heard_secs: inner.heard_ago(Instant::now()).map(|ago| ago.as_secs()),
            wake_mode: self.told_wake_mode(),
            // The same word that `interrupt` and the power of a helper use for "a Thread that has not ended".
            thread: self.chat.is_some() && !inner.chat_over,
            kept_secs: self.kept_secs(Instant::now()),
            replaced: lock(&self.replaced).clone(),
        }
    }

    /// The mode that a window is told: none for `end`, which is what every helper does.
    fn told_wake_mode(&self) -> Option<wire::WakeMode> {
        Some(self.wake_mode()).filter(|mode| *mode != wire::WakeMode::End)
    }

    /// What the windows are told about the pane's program.
    fn info_reply(&self, inner: &PaneInner) -> Reply {
        Reply::Info {
            pane: self.id,
            process: inner.process.clone(),
            cwd: inner.cwd.clone(),
            status: inner.status.clone(),
            ports: inner.ports.clone(),
            chat: (!inner.chat_over).then(|| self.chat.clone()).flatten(),
            pid: Some(self.pid).filter(|&pid| pid > 0),
            parent: self.parent(),
            quiet: inner.quiet.shown,
        same_file: inner.quiet.same_file.clone(),
            closed: inner.closed.clone(),
            password: inner.password,
            wake_mode: self.told_wake_mode(),
            front: inner.front.told(),
        }
    }

    /// Whether this pane is an agent (and not a plain shell): for counting subagent depth, for who types into a pane, for the plugins' roster and
    /// for the power cap. It is `is_agent_pane` with all that the server knows of the pane, which the command line cannot ask: where its status
    /// came from (a helper's note is not an agent said in a shell), whether it was started with a command and whether it runs a Thread
    /// (`AgentFacts`; the command line's two readings are `control::power_verdict_among` and `control::is_agent_info`).
    fn is_agent(&self, inner: &PaneInner, config: &config::Config) -> bool {
        let facts = AgentFacts {
            said: inner.status.is_some(),
            helper_note: inner.last_status_source == Some("subagent"),
            started: self.started_as_agent,
            thread: self.chat.is_some(),
            ..AgentFacts::default()
        };
        is_agent_pane(facts, &inner.process, config)
    }

    /// Whether this pane's own agent is idle (`AgentState::Done` and not waiting on an Ask or screen menu).
    fn is_own_agent_idle(&self, inner: &PaneInner) -> bool {
        let own = if inner.last_status_source == Some("subagent") {
            inner.own_state
        } else {
            inner.status.as_ref().map(|s| s.state).or(inner.own_state)
        };
        if own != Some(AgentState::Done) {
            return false;
        }
        if inner.ask.is_some() {
            return false;
        }
        !Self::menu_on_screen(inner)
    }

    /// Whether the screen of the pane shows a menu that waits for the person to choose. It reads the whole screen, so it is the last
    /// thing asked of a pane, and the server asks it only when something waits to be told or typed to the pane (see `inputs_wait`).
    fn menu_on_screen(inner: &PaneInner) -> bool {
        #[cfg(any(test, test_support))]
        SCREEN_READS.with(|reads| reads.set(reads.get() + 1));
        menu::find(&snapshot::text_marked(&inner.term, 0)).is_some()
    }

    /// Classifies this pane's state for the server's typing guard.
    fn target_input_state(&self, inner: &PaneInner) -> TargetInputState {
        if inner.ask.is_some() {
            return TargetInputState::WaitingForPerson;
        }
        let own = if inner.last_status_source == Some("subagent") {
            inner.own_state
        } else {
            inner.status.as_ref().map(|s| s.state).or(inner.own_state)
        };
        if own == Some(AgentState::Waiting) {
            return TargetInputState::WaitingForPerson;
        }
        if Self::menu_on_screen(inner) {
            return TargetInputState::WaitingForPerson;
        }
        if own == Some(AgentState::Working) {
            return TargetInputState::Working;
        }
        TargetInputState::Idle
    }

    /// What `held`, an agent's input at this pane that waits for the person, would be to the ask that is on it (`AskSeen`). It reads the
    /// screen as `cursio read` does, the offers of an ask that a program of the TSP made, and what the agent said of its wait, and is
    /// asked only of an agent's input at a pane that waits (`gate_input`), after the screen was read once for the state. `refused_at` is the
    /// serial of the status that this same agent refused a little ago, while a line of why may follow (`wait_kind::Refusals::open_for`).
    fn ask_seen(inner: &PaneInner, held: &HeldInput, refused_at: Option<u64>) -> AskSeen {
        let menu = menu::find(&snapshot::text_marked(&inner.term, 0));
        let mut offers: Vec<&str> = menu.iter().flat_map(|menu| menu.options.iter().map(String::as_str)).collect();
        if let Some(ask) = &inner.ask {
            offers.extend(ask.options.iter().map(|option| option.label.as_str()));
            // A yes-or-no that names no offers still has them: the answer is yes or no.
            if ask.kind == Some(crate::tsp_cards::AskKind::Confirm) && ask.options.is_empty() {
                offers.extend(["Yes", "No"]);
            }
        }
        let words = inner
            .status
            .as_ref()
            .filter(|status| status.state == AgentState::Waiting)
            .and_then(|status| status.message.as_deref());
        let chosen_refuses = match (&menu, held) {
            (Some(menu), HeldInput::Keys { keys }) => {
                control::chosen_by(menu, keys).map(|at| crate::waiting::offer_refuses(&menu.options[at]))
            }
            _ => None,
        };
        // The line of why after the agent's own refusal: a line of text, for the status that was refused, with no list of offers left on the
        // screen (a text typed into a list could pick an offer, and a new ask has a new status and a list of its own).
        let reason = matches!(held, HeldInput::Say { text, .. } if wait_kind::is_a_reason(text))
            && menu.is_none()
            && inner.ask.is_none()
            && refused_at.is_some_and(|serial| inner.status.as_ref().is_some_and(|status| status.serial == serial));
        AskSeen { permission: crate::waiting::asks_permission(&offers, words), chosen_refuses, reason }
    }
}

impl PaneInner {
    fn broadcast(&mut self, frame: Frame) {
        self.subscribers.retain(|client| client.send(frame.clone()));
    }

    fn broadcast_reply(&mut self, reply: &Reply) {
        if !self.subscribers.is_empty() {
            self.broadcast(Arc::new(wire::control(reply)));
        }
    }

    /// Tells the windows that draw the document what became of it, in order; the others are not told, for what they would
    /// make of it is the text that is printed for them.
    fn broadcast_native(&mut self, pane: u32, news: Vec<crate::tsp::Native>) {
        if news.is_empty() || !self.subscribers.iter().any(|client| client.native) {
            return;
        }
        for news in news {
            let frame = Arc::new(wire::control(&Reply::Surface { pane, news }));
            self.subscribers.retain(|client| !client.native || client.send(frame.clone()));
        }
    }

    /// Tells the windows what Ask dialog the program has open, when that is not what they were told.
    fn set_ask(&mut self, pane: u32, ask: Option<crate::tsp::Ask>) {
        if self.ask != ask {
            self.ask = ask.clone();
            self.broadcast_reply(&Reply::Ask { pane, ask });
        }
    }

    /// Keeps what the agent says its last turn ran at and tells the windows, each time: the same word again belongs to a later turn, and a window holds a report against the pick that
    /// the Thread had when it came.
    fn set_ran(&mut self, pane: u32, level: Option<String>) {
        self.ran = level.clone();
        self.broadcast_reply(&Reply::Ran { pane, level });
    }
}

// ---- the server ----------------------------------------------------------

/// What an agent told the server about itself, as it was told.
struct Said {
    state: Option<AgentState>,
    message: Option<String>,
    task: Option<String>,
    activity: Option<String>,
    agent: Option<String>,
    /// A word about one of the agent's helpers.
    subagent: Option<SubagentNote>,
    /// The session the agent is in.
    session: Option<String>,
    /// What it did or asks, typed (`activity::Note`).
    act: Option<Note>,
    /// How many background tasks of the agent still run at the end of its turn, for an agent that keeps a roster of them (`hooks::Told::background`).
    background: Option<u32>,
}

impl Said {
    /// Nothing said: the agent has nothing to tell, and what was is gone.
    fn nothing() -> Self {
        Said { state: None, message: None, task: None, activity: None, agent: None, subagent: None, session: None, act: None, background: None }
    }

    fn of(state: AgentState, message: Option<&str>) -> Self {
        Said { state: Some(state), message: message.map(str::to_string), ..Said::nothing() }
    }

    /// The agent only named its session: a task and nothing else, no state, no words, no step, no helper and no typed note. A Thread's engine tells the
    /// name that its agent gave the session in the middle of a turn so (b637); it is no word of the turn, and so it does not begin one.
    fn is_a_name(&self) -> bool {
        self.task.is_some()
            && self.state.is_none()
            && self.message.is_none()
            && self.activity.is_none()
            && self.subagent.is_none()
            && self.act.is_none()
    }

    /// Whether this is only Claude Code's notice that a permission is asked (`vendors::claude::is_permission_notice`), told to a pane that already
    /// waits with words of its own. Claude Code tells a card twice (b1013): `PermissionRequest` at once, with what the tool wants (`Wants to run
    /// touch x`) and the typed ask that goes with it, and its `Notification` some seconds after, with no more than that it needs a permission. The
    /// notice adds nothing to that, so the pane keeps its words and its typed ask (`apply_said`). A notice that comes to a pane with no words (an
    /// older Claude Code says it alone) is all there is of the card and is applied as it is.
    fn only_repeats_the_ask(&self, before: Option<&PaneStatus>) -> bool {
        self.state == Some(AgentState::Waiting)
            && self.task.is_none()
            && self.act.is_none()
            && self.message.as_deref().is_some_and(crate::vendors::claude::is_permission_notice)
            && before.is_some_and(|before| before.state == AgentState::Waiting && before.message.is_some())
    }
}

/// How many of the panes that a pane took the place of it remembers (`Pane::replaced`): a layout that is older than this many changes of one place has lost it, as it always did.
const REPLACED_KEPT: usize = 8;

/// What a pane that is replacing another (`Request::ReplacePane`) inherits when its `Spawn` reaches the server.
struct PendingReplacement {
    parent_pane: Option<u32>,
    manager: bool,
    /// When the pane it replaces woke its Manager (`Request::WakeMode`): a helper switched between a Thread and its own screen keeps what it was asked.
    wake_mode: wire::WakeMode,
    /// What the pane it replaces took the place of, and that pane itself (`Pane::replaced`).
    replaced: Vec<u32>,
}

/// How long a poll of `cursio wait` keeps `waiting_on` alive on the server before the next poll refreshes it.
pub const WAITING_TTL: Duration = Duration::from_secs(5);

struct LiveWait {
    caller: u32,
    targets: Vec<u32>,
    at: Instant,
}

pub struct Server {
    id: u64,
    panes: Mutex<HashMap<u32, Arc<Pane>>>,
    clients: Mutex<Vec<Arc<Client>>>,
    palette: Mutex<Vec<Rgb>>,
    next_client: AtomicU64,
    /// Counts what agents have said, so that each word is told apart.
    statuses: AtomicU64,
    /// The number of the next pane that was not asked for by a window.
    launched: AtomicU32,
    /// Held while a pane is given a name, so that two never get the same.
    naming: Mutex<()>,
    /// Held while the windows are told of a name (`rename`), which is done with `naming` let go of: one name is told after the other, and what is told is the name that the pane has then.
    named: Mutex<()>,
    /// Held while a pane is given a parent after the fact (`Request::Adopt`): two that were each allowed alone could make a circle together.
    adopting: Mutex<()>,
    /// Whether the process ends with the server: the standalone one does.
    standalone: bool,
    /// The agents that were started outside Cursio, and said so through their hooks.
    outside: Mutex<Outside>,
    /// Idempotence keys `(parent_pane, key) -> IdemEntry`, kept for 10 minutes.
    idem: Mutex<HashMap<(Option<u32>, String), IdemEntry>>,
    /// Per-parent inbox and rate limiter for `[cursio]` reports delivered to terminal parents.
    parent_reports: Mutex<HashMap<u32, ParentReportBox>>,
    /// The checks for two helpers' Worktrees that changed one file, and what the Manager was told of each pair (see `server_overlap`).
    overlap: Mutex<overlap::Watch>,
    /// Per-pane inbox of inputs queued with `--when idle` (up to 16 per pane).
    held_inputs: Mutex<HashMap<u32, std::collections::VecDeque<HeldInput>>>,
    /// Which agent refused at which helper's ask, at which of its statuses and when: what lets one line of why follow the refusal
    /// (`wait_kind::Refusals`). Taken for a moment and never with a pane's lock held.
    refusals: Mutex<wait_kind::Refusals>,
    /// The intents of the input that was carried out lately, with the pane and the count of what its agent had said that it was written for (`Request::SayIf`, `Request::KeysIf`): what keeps the same
    /// reply or press from being carried out twice when the word back of the first time was lost (`server_typed_once`). Locked alone, for a moment: nothing else is taken with it.
    typed_once: Mutex<typed_once::TypedOnce>,
    /// What a window typed into a pane whose start line is not typed yet, in order, until it is (`window_typed`, `type_start_line`): a pane that
    /// is started with a line has an entry from before it can be typed into to the moment its line is typed, so that a key reaches the program
    /// of the line and not the shell that waits for it (`fix213`).
    early: Mutex<HashMap<u32, Vec<u8>>>,
    /// Live `cursio wait` registrations: `client_id -> LiveWait`.
    live_waits: Mutex<HashMap<u64, LiveWait>>,
    /// `(parent_pane, child_pane)` pairs where a settled `SubagentWake` was sent with `waited: false`.
    unwaited_wakes: Mutex<std::collections::HashSet<(u32, u32)>>,
    /// What the panes that each pane started did lately (`manager::Ring`: the last `manager::FEED_KEPT`), for every pane that started any, so that a
    /// pane that the person marks as a manager later has its past. In memory only; a pane's goes with it.
    feeds: Mutex<HashMap<u32, manager::Ring>>,
    /// Supervised plugin host for this session server.
    plugins: Mutex<Option<crate::plugin_host::Handle>>,
    /// Last pane that received human input or gained focus (`0` if none yet): not one that only got a `Resend` or lost focus (`WindowWrite`).
    last_focused_pane: AtomicU32,
    /// What the plugins' panels hold, and the fences that wait for an answer.
    plugin_surfaces: Mutex<PluginSurfaces>,
    /// The windows that draw the questions of plugins, and the question that is open (`server_plugin_prompts`).
    prompt_book: Mutex<plugin_prompts::PromptBook>,
    /// The workflow runs that agents keep and the windows that watch them (`server_workflow`, b2778).
    workflows: server_workflow::Workflows,
    /// Whether the server was asked to end, and has finished doing it (`hard_end::NOT_ENDING`, `ENDING`, `ENDED`).
    ending: AtomicU8,
    /// Number of the next tab group opened via `OpenTab`.
    next_tab: AtomicU32,
    /// How many panes `explain` has looked into since the server began: each is a lock of the pane, two copies of its screen and a walk of its processes, so the tests count what a poll of
    /// `cursio wait` costs by it (`explained_so_far`).
    #[cfg(any(test, test_support))]
    explained: AtomicU64,
    /// Active tab groups (`OpenTab`), kept until their last pane ends so late-joining windows build one tab per group.
    tabs: Mutex<Vec<TabGroup>>,
    /// State carried over by `ReplacePane` for a replacement pane whose `Spawn` has not arrived yet.
    pending_replacements: Mutex<HashMap<u32, PendingReplacement>>,
    /// The panes whose shell is being restarted now (`restart_shell`).
    restarting: restart::Restarting,
    /// Shared timer for trailing stop-watch checks across all panes (`stop_watch::Look::Later`).
    stop_timer: Mutex<StopTimer>,
    stop_wake: Condvar,
    /// Who started whom, kept in `lineage.json` by the standalone server (`server_lineage`).
    memory: server_lineage::Memory,
    /// What the helpers of a Manager did, waiting to be written to the notes of the Manager's Project (`server_manager_notes`).
    notes: server_manager_notes::Notes,
    /// How often each pane asked the windows for a banner (`cursio notify`): 5 in a minute, the rest are dropped.
    banners: Mutex<crate::notify_verb::Pace>,
    /// What the windows said of themselves with `Request::Away`, for the count of the others that each is told (`server_presence`).
    presence: presence::Presence,
    /// The ground that each window said it is drawn on, and the ground that the programs chose their colours for (`server_appearance`).
    appearances: appearance::Appearances,
    /// The connections that said `Request::Events`, which are told what happens in the panes (`server_events`).
    listeners: pane_events::Listeners,
    /// The windows that can carry out the arranging of panes that a command line asks for, and the work that waits for an answer (`server_arrange`).
    arrange_book: Mutex<arranging::ArrangeBook>,
    /// The command lines that said `Request::Queues` and the windows that said `Request::QueuesApart`, and the starts that they have waiting for a place (`server_place`).
    place_book: Mutex<placing::PlaceBook>,
    /// What lets this server turn into another build of itself with its panes running: the gate that holds requests still for a moment, the windows that are told, and what is handed on (`server_swap`).
    swap: swap::Swap,
}

#[derive(Default)]
struct StopTimer {
    due: HashMap<u32, Instant>,
    running: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabGroup {
    pub id: u32,
    pub name: Option<String>,
    pub layout: String,
    pub ratio: Option<f32>,
    pub panes: Vec<u32>,
    pub focus: bool,
}

/// What the server keeps for a plugin's own screens: the news of each panel as the windows were last told it, so that a window that
/// joins later is told too, and where the answer to each fence that waits goes (the window that asked, and the number it gave).
#[derive(Default)]
struct PluginSurfaces {
    kept: BTreeMap<(String, String), crate::tsp::Native>,
    fences: HashMap<u64, (Arc<Client>, u64)>,
    next_token: u64,
    /// Where the answer to each `open` that waits goes: the window that asked, with the plugin, the opener and the path it named
    /// (the answer says them again, so that the window can tell which file it is for).
    opens: HashMap<u64, (Arc<Client>, String, String, String)>,
    /// What each plugin put in each place of the window (`ui.place.set`), as the windows were last told it, for a window that joins later.
    places: BTreeMap<(String, String), crate::plugin_proto::PlaceChip>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(handle) = lock(&self.plugins).take() {
            handle.shutdown();
        }
    }
}

struct ServerPluginBackend {
    server: std::sync::Weak<Server>,
}

impl crate::plugin_host::HostBackend for ServerPluginBackend {
    fn handle_call(
        &self,
        plugin_id: &str,
        call: crate::plugin_proto::HostCall,
    ) -> Result<serde_json::Value, (String, String)> {
        let Some(server) = self.server.upgrade() else {
            return Err((
                crate::plugin_proto::ERR_REFUSED.to_string(),
                "server is shutting down".to_string(),
            ));
        };
        server.handle_plugin_call(plugin_id, call)
    }

    fn pane_ancestors(&self, pane: u32) -> Vec<u32> {
        let Some(server) = self.server.upgrade() else {
            return Vec::new();
        };
        let panes = lock(&server.panes);
        let mut out = Vec::new();
        let mut cur = panes.get(&pane).and_then(|p| p.parent());
        while let Some(pid) = cur {
            if out.contains(&pid) {
                break;
            }
            out.push(pid);
            cur = panes.get(&pid).and_then(|p| p.parent());
        }
        out
    }

    fn broadcast_plugins(&self, plugins: Vec<crate::plugin_proto::PluginSummary>) {
        if let Some(server) = self.server.upgrade() {
            let frame = Arc::new(wire::control(&Reply::Plugins { plugins }));
            let windows = lock(&server.clients).clone();
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }

    fn broadcast_toast(&self, plugin: String, level: String, title: String, sub: Option<String>) {
        self.broadcast_toast_action(plugin, level, title, sub, None);
    }

    fn broadcast_toast_action(&self, plugin: String, level: String, title: String, sub: Option<String>, action: Option<crate::plugin_proto::ToastAction>) {
        if let Some(server) = self.server.upgrade() {
            let frame = Arc::new(wire::control(&Reply::PluginToast {
                plugin,
                level,
                title,
                sub,
                action,
            }));
            let windows = lock(&server.clients).clone();
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }

    fn load_config(
        &self,
    ) -> (
        std::collections::HashSet<String>,
        std::collections::BTreeMap<String, crate::plugin_host::PluginUserConfig>,
    ) {
        let cfg = config::Config::load().0;
        (cfg.enabled_plugins_set(), cfg.plugin_user_configs())
    }

    /// What the host acts on: the config only where its file was read to its end (`Config::load_whole`), so that a file a person is in the middle of typing stops no plugin (b4838).
    fn read_config(
        &self,
    ) -> Option<(
        std::collections::HashSet<String>,
        std::collections::BTreeMap<String, crate::plugin_host::PluginUserConfig>,
    )> {
        let cfg = config::Config::load_whole()?;
        Some((cfg.enabled_plugins_set(), cfg.plugin_user_configs()))
    }

    fn set_enabled_in_config(&self, id: &str, enabled: bool) -> Result<(), String> {
        crate::config_edit::set_plugin_enabled(id, enabled).map(|_| ())
    }

    fn forget_in_config(&self, id: &str) -> Result<(), String> {
        crate::config_edit::forget_plugin(id).map(|_| ())
    }

    fn set_setting_in_config(&self, id: &str, key: &str, value: &serde_json::Value) -> Result<(), String> {
        crate::config_edit::set_plugin_setting(id, key, value).map(|_| ())
    }

    fn broadcast_panel(&self, plugin: String, panel: String, news: crate::tsp::Native) {
        if let Some(server) = self.server.upgrade() {
            // Kept, and the windows that are there counted, under one lock, so that a window that joins at the same moment is told what is
            // newest and not an older one after it (see `serve`); the frame is sent with the lock let go of, for a window that takes nothing is
            // waited for by it, and the lock is what the answers to the fences and the opens stand behind.
            let (frame, windows) = {
                let mut surfaces = lock(&server.plugin_surfaces);
                surfaces.kept.insert((plugin.clone(), panel.clone()), news.clone());
                (Arc::new(wire::control(&Reply::PluginSurface { plugin, panel, news })), lock(&server.clients).clone())
            };
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }

    fn close_panel(&self, plugin: String, panel: String) {
        if let Some(server) = self.server.upgrade() {
            let (frame, windows) = {
                let mut surfaces = lock(&server.plugin_surfaces);
                surfaces.kept.remove(&(plugin.clone(), panel.clone()));
                (Arc::new(wire::control(&Reply::PluginSurface { plugin, panel, news: crate::tsp::panel::closing() })), lock(&server.clients).clone())
            };
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }

    fn fence_done(&self, token: u64, result: Result<crate::tsp::Native, String>) {
        let Some(server) = self.server.upgrade() else { return };
        let Some((client, id)) = lock(&server.plugin_surfaces).fences.remove(&token) else { return };
        client.reply(&match result {
            Ok(doc) => Reply::PluginFence { id, doc: Some(doc), error: None },
            Err(error) => Reply::PluginFence { id, doc: None, error: Some(error) },
        });
    }

    fn open_done(&self, token: u64, result: Result<crate::tsp::Native, String>) {
        let Some(server) = self.server.upgrade() else { return };
        let Some((client, plugin, opener, path)) = lock(&server.plugin_surfaces).opens.remove(&token) else { return };
        client.reply(&match result {
            Ok(doc) => Reply::PluginOpened { plugin, opener, path, doc: Some(doc), error: None },
            Err(error) => Reply::PluginOpened { plugin, opener, path, doc: None, error: Some(error) },
        });
    }

    fn compose_insert(&self, plugin: String, pane: u32, text: String) {
        if let Some(server) = self.server.upgrade() {
            let frame = Arc::new(wire::control(&Reply::PluginCompose { plugin, pane, text }));
            let windows = lock(&server.clients).clone();
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }

    fn turn_checked(&self, token: u64, outcome: crate::turn_check::Outcome) {
        if let Some(server) = self.server.upgrade() {
            server.turn_check_done(token, outcome);
        }
    }

    fn prompt_open(&self, plugin: &str, number: u64, spec: &crate::plugin_proto::prompt::PromptSpec) -> Result<(), crate::plugin_proto::prompt::PromptReason> {
        match self.server.upgrade() {
            Some(server) => server.plugin_prompt_open(plugin, number, spec),
            None => Err(crate::plugin_proto::prompt::PromptReason::NoClient),
        }
    }

    fn prompt_close(&self, number: u64) {
        if let Some(server) = self.server.upgrade() {
            server.plugin_prompt_close(number);
        }
    }

    fn place_set(&self, plugin: String, place: String, chip: Option<crate::plugin_proto::PlaceChip>) {
        if let Some(server) = self.server.upgrade() {
            // Kept, and the windows that are there counted, under one lock, so that a window that joins at this moment is told this chip once and
            // never an older one after it; the frame is sent with both locks let go of (as in `broadcast_panel`).
            let (frame, windows) = {
                let mut surfaces = lock(&server.plugin_surfaces);
                match &chip {
                    Some(chip) => {
                        surfaces.places.insert((plugin.clone(), place.clone()), chip.clone());
                    }
                    None => {
                        surfaces.places.remove(&(plugin.clone(), place.clone()));
                    }
                }
                (Arc::new(wire::control(&Reply::PluginPlace { plugin, place, chip })), lock(&server.clients).clone())
            };
            for client in windows {
                if client.outside {
                    client.send(frame.clone());
                }
            }
        }
    }
}

impl Server {
    pub fn new(standalone: bool) -> Arc<Server> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos() as u64)
            .unwrap_or(1);
        Server::with_id(standalone, (nanos ^ (u64::from(std::process::id()) << 40)).max(1))
    }

    /// A server with the number `id`, which is what a window knows it by: the one that takes the place of another build of itself keeps the number of the one it replaces, so that the windows find the same server
    /// again and hold on to their panes (`server_swap`).
    fn with_id(standalone: bool, id: u64) -> Arc<Server> {
        Arc::new(Server {
            id,
            panes: Mutex::new(HashMap::new()),
            clients: Mutex::new(Vec::new()),
            palette: Mutex::new(Vec::new()),
            next_client: AtomicU64::new(1),
            statuses: AtomicU64::new(0),
            launched: AtomicU32::new(wire::LAUNCHED_FROM),
            naming: Mutex::new(()),
            named: Mutex::new(()),
            adopting: Mutex::new(()),
            standalone,
            outside: Mutex::new(Outside {
                table: outside::Table::new(outside::Rules::current()),
                serial: 0,
                telling: false,
                sweeping: false,
                wanted: None,
            }),
            idem: Mutex::new(HashMap::new()),
            parent_reports: Mutex::new(HashMap::new()),
            overlap: Mutex::new(overlap::Watch::default()),
            held_inputs: Mutex::new(HashMap::new()),
            refusals: Mutex::new(wait_kind::Refusals::default()),
            typed_once: Mutex::new(typed_once::TypedOnce::default()),
            early: Mutex::new(HashMap::new()),
            live_waits: Mutex::new(HashMap::new()),
            unwaited_wakes: Mutex::new(std::collections::HashSet::new()),
            feeds: Mutex::new(HashMap::new()),
            plugins: Mutex::new(None),
            last_focused_pane: AtomicU32::new(0),
            plugin_surfaces: Mutex::new(PluginSurfaces::default()),
            prompt_book: Mutex::new(plugin_prompts::PromptBook::default()),
            workflows: server_workflow::Workflows::default(),
            ending: AtomicU8::new(hard_end::NOT_ENDING),
            next_tab: AtomicU32::new(1),
            #[cfg(any(test, test_support))]
            explained: AtomicU64::new(0),
            tabs: Mutex::new(Vec::new()),
            pending_replacements: Mutex::new(HashMap::new()),
            restarting: restart::Restarting::default(),
            stop_timer: Mutex::new(StopTimer::default()),
            stop_wake: Condvar::new(),
            memory: server_lineage::Memory::default(),
            notes: server_manager_notes::Notes::default(),
            banners: Mutex::new(crate::notify_verb::Pace::default()),
            presence: presence::Presence::default(),
            appearances: appearance::Appearances::default(),
            listeners: pane_events::Listeners::default(),
            arrange_book: Mutex::new(arranging::ArrangeBook::default()),
            place_book: Mutex::new(placing::PlaceBook::default()),
            swap: swap::Swap::default(),
        })
    }

    /// Starts (or returns) the supervised plugin host for this server.
    pub fn plugin_host(self: &Arc<Self>) -> crate::plugin_host::Handle {
        let mut guard = lock(&self.plugins);
        if let Some(ref handle) = *guard {
            return handle.clone();
        }
        let handle = crate::plugin_host::start(crate::plugin_host::Setup {
            plugins_dir: config::plugins_dir(),
            data_dir: config::data_dir(),
            sock_path: config::socket_path(),
            machine: None,
            safe_mode: crate::plugin_host::is_safe_mode(),
            budgets: crate::plugin_host::Budgets::default(),
            backend: Box::new(ServerPluginBackend {
                server: Arc::downgrade(self),
            }),
        });
        *guard = Some(handle.clone());
        handle
    }

    /// The plugin host of this server if it has been started, and none if it has not: a question that must not be the one that starts it.
    fn started_plugin_host(&self) -> Option<crate::plugin_host::Handle> {
        lock(&self.plugins).clone()
    }

    /// Tells every window what is installed, as the host says it. A host that does not answer in time says nothing, and the windows keep the list that they have: a list of no plugins that the
    /// window was given for a slow host emptied what it showed until the next change (b4915).
    fn tell_plugin_list(self: &Arc<Self>) {
        if let Some(plugins) = self.plugin_host().try_list() {
            self.tell_everyone(&Reply::Plugins { plugins });
        }
    }

    /// Sends a server event to the plugin host if it has been started.
    fn notify_plugin_event(&self, event: crate::plugin_proto::PluginEvent) {
        let handle = lock(&self.plugins).clone();
        if let Some(h) = handle {
            h.notify_event(event);
        }
    }

    /// Tells the plugin host, if it has been started, that the pane `id` was closed and which of its children are still open: what the plugins held of the
    /// pane, so that they could close it and what it started, goes (`Engine::forget_pane`, `b1614`). The host was never told of a close, and kept every number.
    fn notify_plugin_pane_closed(&self, id: u32) {
        let handle = lock(&self.plugins).clone();
        let Some(host) = handle else { return };
        let mut heirs: Vec<u32> = lock(&self.panes).values().filter(|pane| pane.parent() == Some(id)).map(|pane| pane.id).collect();
        heirs.sort_unstable();
        host.pane_closed(id, heirs);
    }

    /// Executes a reverse RPC call from a plugin against this server.
    fn handle_plugin_call(
        self: &Arc<Self>,
        plugin_id: &str,
        call: crate::plugin_proto::HostCall,
    ) -> Result<serde_json::Value, (String, String)> {
        use crate::plugin_proto::{
            ERR_BAD_PARAMS, ERR_BUSY_TYPING, ERR_CAP_REACHED, ERR_REFUSED, ERR_TIMEOUT, HostCall,
        };
        // A plugin's call waits while the server turns into another build (`server_swap`), as a window's request does.
        let _busy = self.swap.enter();
        match call {
            HostCall::HostInfo => Err((ERR_REFUSED.into(), "handled by engine".into())),
            HostCall::KvGet { .. } | HostCall::KvSet { .. } | HostCall::KvDelete { .. } | HostCall::SettingsGet => {
                Err((ERR_REFUSED.into(), "handled by engine".into()))
            }
            HostCall::PanesList => {
                let panes: Vec<serde_json::Value> = self
                    .infos()
                    .into_iter()
                    .map(|p| {
                        serde_json::json!({
                            "id": p.id,
                            "pid": p.pid,
                            "name": p.name,
                            "process": p.process,
                            "cwd": p.cwd,
                            "title": p.title,
                            "exited": p.exited,
                            "state": p.status.as_ref().map(|s| s.state.word()),
                            "parent": p.parent,
                            "children": p.children,
                        })
                    })
                    .collect();
                Ok(serde_json::json!({ "panes": panes }))
            }
            HostCall::PanesFocused => {
                let last = self.last_focused_pane.load(Ordering::Relaxed);
                let focused = if last != 0 && self.pane(last).is_some() {
                    Some(last)
                } else {
                    self.infos().into_iter().find(|p| p.exited.is_none()).map(|p| p.id)
                };
                Ok(serde_json::json!({ "pane": focused }))
            }
            HostCall::PanesRead { pane, lines } => match self.read(pane, lines.unwrap_or(0), false) {
                Ok(text) => Ok(serde_json::json!({ "pane": pane, "text": text })),
                Err(msg) => Err((ERR_BAD_PARAMS.into(), msg)),
            },
            HostCall::PanesSend { pane, text, enter } => {
                // A line that starts an agent, typed where a shell reads it, is a start of the plugin's and is held as `agents.start` is (`check_plugin_typing`).
                let typing = match self.check_plugin_typing(plugin_id, pane, &typed_line::Typed::Text { text: &said_text(&text), enter }) {
                    Ok(typing) => typing,
                    Err(message) => return Err((ERR_REFUSED.into(), message)),
                };
                if let Err(msg) = self.gate_plugin_input(pane, false) {
                    return Err((ERR_BUSY_TYPING.into(), msg));
                }
                let writing = typing.and_then(|typing| self.keep_typing(typing));
                let (tx, rx) = mpsc::channel();
                self.say(pane, &text, enter, move |res| {
                    drop(writing);
                    let _ = tx.send(res);
                });
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Ok(())) => Ok(serde_json::json!({ "ok": true })),
                    Ok(Err(msg)) => Err((ERR_BAD_PARAMS.into(), msg)),
                    Err(_) => Err((ERR_TIMEOUT.into(), "send timed out".into())),
                }
            }
            HostCall::PanesKeys { pane, keys } => {
                if let Some(unknown) = keys.iter().find(|key| control::key_bytes(key, false).is_none()) {
                    return Err((ERR_BAD_PARAMS.into(), format!("{unknown} is not a key")));
                }
                // Keys typed into a plain shell make a line as text does (`check_plugin_typing`).
                let typing = match self.check_plugin_typing(plugin_id, pane, &typed_line::Typed::Keys(&keys)) {
                    Ok(typing) => typing,
                    Err(message) => return Err((ERR_REFUSED.into(), message)),
                };
                if let Err(msg) = self.gate_plugin_input(pane, false) {
                    return Err((ERR_BUSY_TYPING.into(), msg));
                }
                let writing = typing.and_then(|typing| self.keep_typing(typing));
                let (tx, rx) = mpsc::channel();
                self.press(pane, keys, move |res| {
                    drop(writing);
                    let _ = tx.send(res);
                });
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Ok(())) => Ok(serde_json::json!({ "ok": true })),
                    Ok(Err(msg)) => Err((ERR_BAD_PARAMS.into(), msg)),
                    Err(_) => Err((ERR_TIMEOUT.into(), "keys timed out".into())),
                }
            }
            HostCall::PanesSpawn {
                name,
                cwd,
                command,
                parent,
                idem,
            } => {
                let cfg = config::Config::load().0;
                if !cfg.orchestration.enabled {
                    return Err((ERR_CAP_REACHED.into(), orchestration_off_refusal()));
                }
                let input = command.map(|c| spawn_line(&c));
                let launch = wire::Launch { cwd, input, name, idem, parent_pane: parent };
                // A command that starts an agent is held to the power of its Manager as any helper's start is (`check_plugin_power`).
                if let Err(message) = self.check_plugin_power(plugin_id, &launch) {
                    return Err((ERR_REFUSED.into(), message));
                }
                match self.launch(launch) {
                    Ok(pane) => Ok(serde_json::json!({ "pane": pane })),
                    Err(msg) => {
                        let code = if msg.contains("refused:") || msg.contains("orchestration") {
                            ERR_CAP_REACHED
                        } else {
                            ERR_REFUSED
                        };
                        Err((code.into(), msg))
                    }
                }
            }
            HostCall::PanesClose { pane, subtree } => {
                let closed = if subtree {
                    self.close_subtree(pane)
                } else if self.close_one(pane) {
                    vec![pane]
                } else {
                    Vec::new()
                };
                for gone in &closed {
                    self.tell_everyone(&Reply::Gone { pane: *gone });
                }
                Ok(serde_json::json!({ "closed": closed }))
            }
            HostCall::AgentsStart {
                name,
                cwd,
                command,
                prompt,
                parent,
                idem,
            } => {
                let cfg = config::Config::load().0;
                if !cfg.orchestration.enabled {
                    return Err((ERR_CAP_REACHED.into(), orchestration_off_refusal()));
                }
                // The prompt is one word of the line, spelt for the shell that the pane starts with (`os_shell::start_line`): the POSIX way is another word in PowerShell and in `cmd`.
                let Some(line) = crate::os_shell::start_line(&command, prompt.as_deref(), std::path::Path::new(&pty::user_shell())) else {
                    return Err((ERR_REFUSED.into(), "the prompt has a character that the shell of this pane has no way to type in a line: a line break or another control character, or a double quote for cmd".into()));
                };
                let launch = wire::Launch { cwd, input: Some(line), name, idem, parent_pane: parent };
                // A plugin's request is an agent's: the start is held to the power of the agent pane that `parent` names (`check_plugin_power`).
                if let Err(message) = self.check_plugin_power(plugin_id, &launch) {
                    return Err((ERR_REFUSED.into(), message));
                }
                match self.launch(launch) {
                    Ok(pane) => Ok(serde_json::json!({ "pane": pane })),
                    Err(msg) => {
                        let code = if msg.contains("refused:") || msg.contains("orchestration") {
                            ERR_CAP_REACHED
                        } else {
                            ERR_REFUSED
                        };
                        Err((code.into(), msg))
                    }
                }
            }
            HostCall::AgentsPrompt { pane, text } => {
                // A prompt for an agent starts nothing, but the pane may be a plain shell that runs it as a line (`check_plugin_typing`).
                let typing = match self.check_plugin_typing(plugin_id, pane, &typed_line::Typed::Text { text: &said_text(&text), enter: true }) {
                    Ok(typing) => typing,
                    Err(message) => return Err((ERR_REFUSED.into(), message)),
                };
                if let Err(msg) = self.gate_plugin_input(pane, false) {
                    return Err((ERR_BUSY_TYPING.into(), msg));
                }
                let writing = typing.and_then(|typing| self.keep_typing(typing));
                let (tx, rx) = mpsc::channel();
                self.say(pane, &text, true, move |res| {
                    drop(writing);
                    let _ = tx.send(res);
                });
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Ok(())) => Ok(serde_json::json!({ "ok": true })),
                    Ok(Err(msg)) => Err((ERR_BAD_PARAMS.into(), msg)),
                    Err(_) => Err((ERR_TIMEOUT.into(), "prompt timed out".into())),
                }
            }
            HostCall::AgentsWait {
                panes,
                states,
                any,
                timeout_ms,
            } => {
                if panes.is_empty() {
                    return Err((ERR_BAD_PARAMS.into(), "panes cannot be empty".into()));
                }
                let wait_limit = Duration::from_millis(timeout_ms.unwrap_or(0).min(2000));
                let start = Instant::now();
                loop {
                    let mut snapshots = Vec::with_capacity(panes.len());
                    let mut matched_count = 0usize;
                    for &pane in &panes {
                        let Some(p) = self.pane(pane) else {
                            return Err((ERR_BAD_PARAMS.into(), format!("no such pane {pane}")));
                        };
                        let (state_word, msg, exited) = {
                            let inner = lock(&p.inner);
                            let st = inner
                                .status
                                .as_ref()
                                .map(|s| s.state.word().to_string())
                                .or_else(|| inner.exited.map(|_| "exited".to_string()))
                                .unwrap_or_else(|| "idle".to_string());
                            let m = inner.status.as_ref().and_then(|s| s.message.clone());
                            (st, m, inner.exited)
                        };
                        let m = if states.is_empty() {
                            matches!(state_word.as_str(), "waiting" | "done" | "error" | "exited")
                        } else {
                            states.iter().any(|w| w.eq_ignore_ascii_case(&state_word))
                        };
                        if m {
                            matched_count += 1;
                        }
                        snapshots.push(serde_json::json!({
                            "pane": pane,
                            "state": state_word,
                            "message": msg,
                            "exited": exited,
                        }));
                    }
                    let done = if any {
                        matched_count > 0
                    } else {
                        matched_count == panes.len()
                    };
                    if done || start.elapsed() >= wait_limit {
                        if !done && !states.is_empty() && timeout_ms.unwrap_or(0) > 0 {
                            return Err((ERR_TIMEOUT.into(), "agents.wait timed out".into()));
                        }
                        return Ok(serde_json::json!({
                            "panes": snapshots,
                            "pane": snapshots.first().and_then(|v| v.get("pane")).cloned(),
                            "state": snapshots.first().and_then(|v| v.get("state")).cloned(),
                        }));
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            HostCall::AgentsAnswer { pane, option, label } => {
                // What is typed is the option's text, else the label's: the first that says anything. A call that gives neither would type a Return
                // alone, which takes the menu's default, so it is refused whole before anything is looked at or typed.
                let Some(response) = option.into_iter().chain(label).find(|text| !text.trim().is_empty()) else {
                    return Err((ERR_BAD_PARAMS.into(), "agents.answer needs an option or a label".into()));
                };
                // A plain shell runs what it is typed as a line (`check_plugin_typing`).
                let typing = match self.check_plugin_typing(plugin_id, pane, &typed_line::Typed::Text { text: &said_text(&response), enter: true }) {
                    Ok(typing) => typing,
                    Err(message) => return Err((ERR_REFUSED.into(), message)),
                };
                // What a helper asks to be allowed is the user's to allow, and a plugin can be written by an agent: the answer meets the guard
                // of an agent's input before the typing guard lets it through a pane that waits (`guard_plugin_answer`).
                if let Err(message) = self.guard_plugin_answer(pane, &response) {
                    return Err((ERR_REFUSED.into(), message));
                }
                if let Err(msg) = self.gate_plugin_input(pane, true) {
                    return Err((ERR_BUSY_TYPING.into(), msg));
                }
                let writing = typing.and_then(|typing| self.keep_typing(typing));
                let (tx, rx) = mpsc::channel();
                self.say(pane, &response, true, move |res| {
                    drop(writing);
                    let _ = tx.send(res);
                });
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Ok(())) => Ok(serde_json::json!({ "ok": true, "chosen": response })),
                    Ok(Err(msg)) => Err((ERR_BAD_PARAMS.into(), msg)),
                    Err(_) => Err((ERR_TIMEOUT.into(), "answer timed out".into())),
                }
            }
            // The one answer a plugin may give at a helper's ask is the agent's own No, which the plugin does not word (`plugin_deny`).
            HostCall::AgentsDeny { pane } => self.plugin_deny(pane),
            HostCall::AgentsRoster => {
                let cfg = config::Config::load().0;
                let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
                let mut agents = Vec::new();
                for p in panes {
                    let inner = lock(&p.inner);
                    if p.is_agent(&inner, &cfg) {
                        agents.push(serde_json::json!({
                            "pane": p.id,
                            "name": inner.name,
                            "process": inner.process,
                            "cwd": inner.cwd,
                            "state": inner.status.as_ref().map(|s| s.state.word()),
                            "message": inner.status.as_ref().and_then(|s| s.message.clone()),
                            "parent": p.parent(),
                        }));
                    }
                }
                agents.sort_by_key(|v| v["pane"].as_u64().unwrap_or(0));
                Ok(serde_json::json!({ "agents": agents }))
            }
            HostCall::AgentsExplain { pane } => match self.explain(Some(pane)) {
                Ok(items) => Ok(serde_json::json!({ "explained": items })),
                Err(msg) => Err((ERR_BAD_PARAMS.into(), msg)),
            },
            _ => Err((ERR_REFUSED.into(), "handled by engine".into())),
        }
    }

    /// Evaluates the server's typing guard for a plugin call (`InputCaller::Agent`, never held).
    fn gate_plugin_input(&self, target_id: u32, allow_waiting: bool) -> Result<(), String> {
        let Some(target) = self.pane(target_id) else {
            return Err("no such pane".to_string());
        };
        let now = Instant::now();
        let (mut state, human_typed_recently) = {
            let inner = lock(&target.inner);
            let recent = inner
                .last_human_key_at
                .is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
            (target.target_input_state(&inner), recent)
        };
        if allow_waiting && state == TargetInputState::WaitingForPerson {
            state = TargetInputState::Idle;
        }
        match decide_input(InputCaller::Agent, state, human_typed_recently, false, false) {
            InputDecision::Send => Ok(()),
            InputDecision::HoldUntilIdle => Err(TARGET_BUSY.to_string()),
            InputDecision::Refuse(msg) => Err(msg),
        }
    }

    /// Marks any pending unwaited wake for `target_pane` under `caller_pane` as waited (`waited: true`).
    pub fn mark_child_waited(&self, caller_pane: u32, target_pane: u32) {
        if let Some(inbox) = lock(&self.parent_reports).get_mut(&caller_pane) {
            inbox.pending.retain(|r| r.child_pane != target_pane);
        }
        if lock(&self.unwaited_wakes).remove(&(caller_pane, target_pane))
            && let Some(parent) = self.pane(caller_pane)
        {
            let send = parent.chat.is_some() && !lock(&parent.inner).chat_over;
            if send {
                let ack = wire::SubagentWake {
                    background: 0,
                    parent_pane: caller_pane,
                    child_pane: target_pane,
                    child_name: None,
                    state: AgentState::Done,
                    message: None,
                    ask: None,
                    report: None,
                    waited: true,
                };
                let cmd = crate::chat::input_command(&crate::chat::Input::SubagentWake(ack));
                parent.write(cmd.into_bytes());
            }
        }
    }

    /// Registers or clears a live `cursio wait` call from `caller_pane` on `targets` for `client_id`.
    pub fn set_live_wait(&self, client_id: u64, caller_pane: u32, targets: Vec<u32>) {
        if let [target_pane] = targets.as_slice() {
            self.mark_child_waited(caller_pane, *target_pane);
        }
        let mut guard = lock(&self.live_waits);
        if targets.is_empty() {
            guard.remove(&client_id);
        } else {
            guard.insert(client_id, LiveWait { caller: caller_pane, targets, at: Instant::now() });
        }
    }

    /// Clears any live `cursio wait` registrations held by `client_id`.
    pub fn clear_client_waits(&self, client_id: u64) {
        lock(&self.live_waits).remove(&client_id);
    }

    /// Returns true when `caller_pane` is currently inside a live `cursio wait` on `target_pane`.
    pub fn is_waiting_on(&self, caller_pane: u32, target_pane: u32) -> bool {
        let now = Instant::now();
        lock(&self.live_waits).values().any(|entry| {
            entry.caller == caller_pane
                && now.saturating_duration_since(entry.at) < WAITING_TTL
                && entry.targets.contains(&target_pane)
        })
    }

    #[cfg(any(test, test_support))]
    pub fn new_test_server() -> Arc<Self> {
        Self::new(false)
    }

    #[cfg(any(test, test_support))]
    pub fn add_test_pane(
        &self,
        id: u32,
        parent: Option<u32>,
        process: &str,
        chat: Option<&str>,
    ) -> mpsc::Receiver<Vec<u8>> {
        self.add_test_pane_as(id, parent, process, chat, true, None)
    }

    /// A pane whose program is the real process `pid`, a child that the test started in a group of its own: what a server that ends signals. The pane's own waiter is not here, so the test marks the pane's
    /// program as ended when it is (`PaneInner::exited`).
    #[cfg(any(test, test_support))]
    pub fn add_test_pane_running(&self, id: u32, pid: u32) -> mpsc::Receiver<Vec<u8>> {
        self.add_test_pane_as(id, None, "stand-in", None, true, Some(pid))
    }

    /// A pane where a person typed a plain shell and no agent was started: `Pane::is_agent` is false for it, so a command run in it
    /// is a person's (`gate_input`).
    #[cfg(any(test, test_support))]
    pub fn add_test_shell(&self, id: u32) -> mpsc::Receiver<Vec<u8>> {
        self.add_test_pane_as(id, None, "zsh", None, false, None)
    }

    #[cfg(any(test, test_support))]
    fn add_test_pane_as(
        &self,
        id: u32,
        parent: Option<u32>,
        process: &str,
        chat: Option<&str>,
        started_as_agent: bool,
        pid: Option<u32>,
    ) -> mpsc::Receiver<Vec<u8>> {
        let size = Size { cols: 80, rows: 24, cell_w: 8, cell_h: 16 };
        let events = Events::default();
        let term = Term::new(
            osc::emulator(100, Osc52::CopyPaste),
            &GridSize(size.cols as usize, size.rows as usize),
            events.clone(),
        );
        let (input_tx, input_rx) = mpsc::channel::<Vec<u8>>();
        let pane = Arc::new(Pane {
            id,
            pid: pid.unwrap_or(100 + id),
            parent_pane: Mutex::new(parent.filter(|&p| p != id)),
            manager: AtomicBool::new(parent.is_none()),
            wake_mode: AtomicU8::new(0),
            parked: AtomicBool::new(false),
            floating: AtomicBool::new(false),
            kept: Mutex::new(None),
            replaced: Mutex::new(Vec::new()),
            started_as_agent,
            inner: Mutex::new(PaneInner {
                term,
                parser: Processor::new(),
                events,
                subscribers: Vec::new(),
                size,
                scrollback: 100,
                title: None,
                process: process.into(),
                cwd: Some("/tmp/project".into()),
                plugin_cwd: Some("/tmp/project".into()),
                exited: None,
                status: None,
                ports: Vec::new(),
                trail: Vec::new(),
                tracker: Tracker::default(),
                name: Some(format!("pane-{id}")),
                reports: osc::Scanner::with_limit(osc::REPORT_LIMIT),
                taps: osc::Taps::default(),
                voice: Default::default(),
                tsp: None,
                ask: None,
                ran: None,
                chat_over: false,
                mode: None,
                thread_heard: None,
                printed: Instant::now(),
                unsaved: false,
                last_status_at: None,
                last_status_source: None,
                own_state: None,
                last_human_key_at: None,
                turn_started_at: Instant::now(),
                stop_watch: crate::stop_watch::StopWatch::new(),
                light: light::Light::new(),
                tape: pane_tape::Tape::default(),
                quiet: quiet::Quiet::default(),
                done_held: None,
                turn_check: Default::default(),
                closed: Vec::new(),
                start_typed_at: None,
                shell_in_front_at: None,
                password: false,
                front: front::Runs::default(),
                shell_idle_at: None,
                unstarted: ends::Unstarted::Not,
                typed_by_agent: None,
                typed_line: typed_line::Line::default(),
                stop_clock: None,
                asks: sizes::Asks::default(),
            }),
            master: test_master(),
            input: Mutex::new(input_tx),
            unread: unread::Unread::default(),
            drained: AtomicBool::new(false),
            chat: chat.is_some().then(crate::chat::Token::make).flatten(),
            stop_looks: AtomicU64::new(0),
        });
        lock(&self.panes).insert(id, pane);
        input_rx
    }

    #[cfg(any(test, test_support))]
    pub fn feed_test_pane(&self, id: u32, text: &str) {
        if let Some(pane) = self.pane(id) {
            let mut inner = lock(&pane.inner);
            let PaneInner { parser, term, printed, .. } = &mut *inner;
            parser.advance(term, text.as_bytes());
            *printed = Instant::now();
        }
    }

    /// What a read of the program's output does to a test pane: the screen takes it and every window that looks is sent it, under the pane's
    /// lock as the reader thread does (`feed_test_pane` only parses). A test of a window that cannot keep up with a busy pane prints with it.
    #[cfg(any(test, test_support))]
    pub fn print_test_pane(&self, id: u32, text: &str) {
        if let Some(pane) = self.pane(id) {
            let mut guard = lock(&pane.inner);
            let inner = &mut *guard;
            inner.parse_output(text.as_bytes());
            inner.printed = Instant::now();
            if !inner.subscribers.is_empty() {
                pane.broadcast_output(inner, text.as_bytes());
            }
        }
    }

    #[cfg(any(test, test_support))]
    pub fn say_test_pane(&self, id: u32, state: AgentState, agent: Option<&str>, message: Option<&str>) {
        if let Some(pane) = self.pane(id) {
            let mut inner = lock(&pane.inner);
            self.apply_said(
                &pane,
                &mut inner,
                Said {
                    state: Some(state),
                    agent: agent.map(str::to_string),
                    message: message.map(str::to_string),
                    ..Said::nothing()
                },
            );
        }
    }

    #[cfg(any(test, test_support))]
    pub fn expire_live_waits(&self) {
        let expired = Instant::now() - WAITING_TTL - Duration::from_secs(1);
        for entry in lock(&self.live_waits).values_mut() {
            entry.at = expired;
        }
    }

    /// What colour a program is told when it asks for one that nobody has set.
    fn palette_color(&self, index: usize) -> Rgb {
        lock(&self.palette)
            .get(index)
            .copied()
            .unwrap_or(Rgb { r: 200, g: 200, b: 200 })
    }

    fn pane(&self, id: u32) -> Option<Arc<Pane>> {
        lock(&self.panes).get(&id).cloned()
    }

    fn infos(&self) -> Vec<PaneInfo> {
        self.prune_tabs();
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let mut infos: Vec<PaneInfo> = panes.iter().map(|pane| pane.info()).collect();
        infos.sort_by_key(|info| info.id);
        let child_pairs: Vec<(u32, u32)> = infos
            .iter()
            .filter_map(|info| info.parent.map(|parent| (parent, info.id)))
            .collect();
        for info in &mut infos {
            info.children = child_pairs
                .iter()
                .filter(|&&(parent, _)| parent == info.id)
                .map(|&(_, child)| child)
                .collect();
        }
        let tabs = lock(&self.tabs).clone();
        for group in &tabs {
            let mut named_one = false;
            for &pid in &group.panes {
                if let Some(info) = infos.iter_mut().find(|i| i.id == pid) {
                    info.tab = Some(group.id);
                    if !named_one && info.name.is_none() {
                        info.name = group.name.clone();
                        named_one = true;
                    } else if info.name.is_some() {
                        named_one = true;
                    }
                }
            }
        }
        infos
    }

    /// What a window that was welcomed with the panes `told` (the numbers that were there when its welcome was made) is told when it has been put among the windows: the panes that
    /// were seated since, as news of them, and those that ended since, as gone. A window is welcomed first (its first word is its welcome) and registered after, and `tell_everyone`
    /// tells the windows that are registered. What a window is told twice (it was registered when the news came) is what it already holds, which it takes no further notice of.
    fn tell_what_changed_since(&self, client: &Client, told: &[u32]) {
        let mut panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        panes.sort_by_key(|pane| pane.id);
        for pane in &panes {
            if !told.contains(&pane.id) {
                client.reply(&Reply::Appeared(pane.info()));
            }
        }
        for &id in told {
            if !panes.iter().any(|pane| pane.id == id) {
                client.reply(&Reply::Gone { pane: id });
            }
        }
    }

    fn prune_tabs(&self) {
        // Each pane is asked by itself whether it runs (`is_running`), with no list held: a pane's lock is waited for, and a thread that has one asks for the list of panes.
        let mut named: Vec<u32> = lock(&self.tabs).iter().flat_map(|group| group.panes.iter().copied()).collect();
        named.sort_unstable();
        named.dedup();
        let gone: Vec<u32> = named.into_iter().filter(|id| !self.is_running(*id)).collect();
        let mut tabs = lock(&self.tabs);
        for group in tabs.iter_mut() {
            group.panes.retain(|id| !gone.contains(id));
        }
        tabs.retain(|group| !group.panes.is_empty());
    }

    fn tab_opened_for(&self, tab_id: u32) -> Option<Reply> {
        let infos = self.infos();
        let group = lock(&self.tabs).iter().find(|g| g.id == tab_id).cloned()?;
        let panes: Vec<PaneInfo> = group
            .panes
            .iter()
            .filter_map(|id| infos.iter().find(|i| i.id == *id).cloned())
            .collect();
        if panes.is_empty() {
            return None;
        }
        Some(Reply::TabOpened {
            tab: group.id,
            name: group.name,
            panes,
            layout: Some(group.layout),
            ratio: group.ratio,
            focus: group.focus,
        })
    }

    /// Asks the windows to look at the tab group `tab` (`Request::ShowTab`): the ones that know the word (`Hello::tabs`) are told which
    /// panes it has, and what each does with that is for its own person to say (`agents_may_focus`, in the window), as with a tab that
    /// was opened to be looked at. The one that asked is answered the same, and with how many windows were told: none, when no window
    /// is open or all of them are of a build that does not know the word, which it can say in words. A tab that is gone, or was never
    /// opened as a group, is an error that says so.
    pub fn show_tab(&self, tab: u32) -> Result<Reply, String> {
        self.prune_tabs();
        let panes = lock(&self.tabs)
            .iter()
            .find(|group| group.id == tab)
            .map(|group| group.panes.clone())
            .ok_or_else(|| format!("there is no tab {tab} (`cursio tab ls` lists them)"))?;
        let frame = Arc::new(wire::control(&Reply::TabShown { tab, panes: panes.clone(), windows: 0 }));
        let windows = lock(&self.clients).clone();
        let told = windows.into_iter().filter(|client| client.tabs && client.send(frame.clone())).count();
        Ok(Reply::TabShown { tab, panes, windows: told as u32 })
    }

    /// Asks the windows for a banner (`Request::Notify`, from `cursio notify`). The words are made plain and cut here, whoever sent them
    /// (`notify_verb::plain`: a client of any build may send anything), and no words is an error. A pane that is not on this server is an
    /// error that says so. With no window that knows the word (`Hello::tabs`) none is told and the caller is answered with `windows: 0`, which
    /// the command says in words and ends 3 for: a headless server shows nothing, and nothing is counted against the pane. Else the pane's
    /// count is taken (5 in a minute): over it, no window is told and the answer says `dropped`; within it, every window that knows the word
    /// is told, and the one that has the pane shows it.
    pub fn banner(&self, text: &str, title: Option<&str>, pane: Option<u32>) -> Reply {
        self.banner_with(text, title, pane, false)
    }

    /// `banner`, and with `noted` the windows are also told to put the words in the Thread of the pane (`Reply::Banner::noted`).
    pub fn banner_with(&self, text: &str, title: Option<&str>, pane: Option<u32>, noted: bool) -> Reply {
        use crate::notify_verb::{Verdict, plain, TEXT_LETTERS, TITLE_LETTERS};
        let text = plain(text, TEXT_LETTERS);
        if text.is_empty() {
            return Reply::Error { pane: None, message: "notify: there are no words to show (the text is empty)".to_string() };
        }
        if let Some(pane) = pane.filter(|pane| !lock(&self.panes).contains_key(pane)) {
            return Reply::Error { pane: Some(pane), message: format!("there is no pane {pane} (`cursio ps` lists them)") };
        }
        let title = title.map(|title| plain(title, TITLE_LETTERS)).filter(|title| !title.is_empty());
        let windows: Vec<Arc<Client>> = lock(&self.clients).iter().filter(|client| client.tabs).cloned().collect();
        let said = |windows: u32, dropped: bool| Reply::Banner { pane, title: title.clone(), text: text.clone(), windows, dropped, noted };
        if windows.is_empty() {
            return said(0, false);
        }
        if lock(&self.banners).ask(pane, Instant::now()) == Verdict::Dropped {
            return said(0, true);
        }
        let frame = Arc::new(wire::control(&said(0, false)));
        let told = windows.into_iter().filter(|client| client.send(frame.clone())).count();
        said(told as u32, false)
    }

    fn tabs_opened(&self) -> Vec<Reply> {
        let infos = self.infos();
        let groups = lock(&self.tabs).clone();
        groups
            .into_iter()
            .filter_map(|group| {
                let panes: Vec<PaneInfo> = group
                    .panes
                    .iter()
                    .filter_map(|id| infos.iter().find(|i| i.id == *id).cloned())
                    .collect();
                // A window that comes late is not taken to a tab by what was asked for when the tab was opened: that was said to the
                // windows that were there. It builds the tab as it would any other, and may say, with a note, that the tab is new to it.
                (!panes.is_empty()).then_some(Reply::TabOpened {
                    tab: group.id,
                    name: group.name,
                    panes,
                    layout: Some(group.layout),
                    ratio: group.ratio,
                    focus: false,
                })
            })
            .collect()
    }

    fn parent_panes_list(&self) -> Vec<(u32, u32)> {
        let mut list: Vec<(u32, u32)> = lock(&self.panes)
            .values()
            .filter_map(|pane| pane.parent().map(|parent| (pane.id, parent)))
            .collect();
        list.sort_unstable();
        list
    }

    fn valid_parent_pane(&self, id: u32, candidate: Option<u32>) -> Option<u32> {
        let parent = candidate.filter(|&p| p != id)?;
        (!self.subtree_ids(id).contains(&parent)).then_some(parent)
    }

    pub fn relations(&self, config: &config::Config) -> Vec<Relation> {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let mut out: Vec<Relation> = panes
            .iter()
            .map(|pane| {
                let inner = lock(&pane.inner);
                Relation {
                    id: pane.id,
                    parent: pane.parent(),
                    is_agent: pane.is_agent(&inner, config),
                    state: inner.agent_state(),
                    exited: inner.exited,
                }
            })
            .collect();
        out.sort_by_key(|rel| rel.id);
        out
    }

    fn check_caps(&self, parent_pane: Option<u32>) -> Result<(), String> {
        let Some(parent) = parent_pane else {
            return Ok(());
        };
        let config = config::Config::load().0;
        let relations = self.relations(&config);
        let refused = check_orchestration_caps(&config.orchestration, &relations, Some(parent));
        // The windows are told as well as the agent that asked: the row of the pane says why it did not get what it asked for.
        if let Err(message) = &refused {
            self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
        }
        refused
    }

    // ---- panes -----------------------------------------------------------

    fn spawn(self: &Arc<Self>, client: &Arc<Client>, spec: &Spawn) -> Result<(), String> {
        self.start(Some(client), spec, None)
    }

    /// What the window that asked for `pane` is told of it as the pane is seated, before the program in it can print a word: `info_reply`. A chat
    /// pane's key is in it, and for every pane its pid, which the window reads what runs in the pane by (`Session::shell_pid`). The server speaks of a
    /// pane again only when its foreground program, its folder, its ports or its password change (`watch_panes`), so a shell that stood at its prompt
    /// with programs in the background was never told to the window that made it, and the head of the pane had no word for them while a program in
    /// front had (b950). A pane that nobody asked for (`launch`) has no window to tell: the windows learn of it as they always did.
    fn tell_the_maker(client: Option<&Arc<Client>>, pane: &Pane) {
        if let Some(client) = client {
            // Said with the pane's lock let go of: a window that takes nothing is waited for by what is sent to it, and the guard of an argument lives to the end of the statement.
            let reply = pane.info_reply(&lock(&pane.inner));
            client.reply(&reply);
        }
    }

    /// The window that asked for a pane is told, as the first thing it hears of it, the name that the pane's scanner begins its runs from (`Taps::seed`, read by `Sink::feed`): a window that made the pane is sent no
    /// picture until its link breaks, and without the name it would call every run it heard till then by none, which the picture's runs (named by this scanner) are never taken for. Said apart from any picture and
    /// before the program can print a word, so it is the first frame; nothing for a scanner that names no run, and a pane that nobody asked for tells no one.
    fn name_for_the_maker(client: Option<&Arc<Client>>, pane: &Pane) {
        if let Some(client) = client {
            // The name is read with the pane's lock let go of before it is sent, as `tell_the_maker` does.
            let seed = lock(&pane.inner).taps.seed();
            if !seed.is_empty() {
                client.send(Arc::new(wire::output(pane.id, &seed)));
            }
        }
    }

    /// Starts a pane. The window that asked for it hears what it prints; a
    /// pane that nobody asked for is looked at by none, until one does.
    fn start(
        self: &Arc<Self>,
        client: Option<&Arc<Client>>,
        spec: &Spawn,
        name: Option<String>,
    ) -> Result<(), String> {
        self.start_with_caps(client, spec, name, true)
    }

    fn start_with_caps(
        self: &Arc<Self>,
        client: Option<&Arc<Client>>,
        spec: &Spawn,
        name: Option<String>,
        check_agent_caps: bool,
    ) -> Result<(), String> {
        self.start_carrying(client, spec, name, check_agent_caps, None)
    }

    /// `start_with_caps`, and the new pane's screen is given `carried` (drawn text, see `restart::carried_on`) before its shell can say a word:
    /// what a restart of a shell keeps of the old screen.
    fn start_carrying(
        self: &Arc<Self>,
        client: Option<&Arc<Client>>,
        spec: &Spawn,
        name: Option<String>,
        check_agent_caps: bool,
        carried: Option<Vec<u8>>,
    ) -> Result<(), String> {
        // No pane is started while the server turns into another build (`server_swap`): its program would be one that the new build does not know. The start waits, and goes on if the turn is given up.
        let _busy = self.swap.enter();
        if lock(&self.panes).contains_key(&spec.pane) {
            return Err(format!("pane {} exists", spec.pane));
        }
        let replaced = lock(&self.pending_replacements).remove(&spec.pane);
        let parent_pane = self.valid_parent_pane(
            spec.pane,
            spec.parent_pane.or_else(|| replaced.as_ref().and_then(|r| r.parent_pane)),
        );
        if check_agent_caps && replaced.is_none() {
            self.check_caps(parent_pane)?;
        }
        let size = sizes::clamped(Size {
            cols: spec.cols,
            rows: spec.rows,
            cell_w: spec.cell_w,
            cell_h: spec.cell_h,
        });
        let cwd = spec.cwd.as_ref().map(PathBuf::from);
        // What a program in the pane needs to say how it is (`cursio status`).
        // A server inside a window has no socket to be reached by: it is
        // not to be mistaken for the one that has.
        let (chat, mut extra) = pane_chat_and_env(spec, self.standalone);
        // A program that starts here chooses its colours for the ground that the window has: `COLORFGBG` says it to the ones that read it at their start (vim, bat, delta), and the ones that
        // ask (`CSI ? 996 n`) are answered and told when it turns (`CSI ? 2031 h`, `osc::Taps`). Nothing is made up before a window has sent its palette.
        if let Some(dark) = self.ground() {
            extra.push(("COLORFGBG", appearance::colorfgbg(dark).to_string()));
        }
        let spawned = spawn_the_shell(cwd.as_deref(), size, &extra, spec).map_err(|error| crate::io_words::why(&error))?;
        let pid = spawned.child.id();

        let events = Events::default();
        let scrollback = spec.scrollback.min(100_000);
        let term = Term::new(
            osc::emulator(osc::rows_kept(scrollback, size.cols as usize), Osc52::CopyPaste),
            &GridSize(size.cols as usize, size.rows as usize),
            events.clone(),
        );
        let (input_tx, input_rx) = mpsc::channel::<Vec<u8>>();
        let reader_file = spawned.master.try_clone().map_err(|e| crate::io_words::why(&e))?;
        let writer_file = spawned.master.try_clone().map_err(|e| crate::io_words::why(&e))?;
        let called = name.clone().unwrap_or_default();
        let pane = Arc::new(Pane {
            id: spec.pane,
            pid,
            parent_pane: Mutex::new(parent_pane),
            manager: AtomicBool::new(replaced.as_ref().is_some_and(|r| r.manager)),
            wake_mode: AtomicU8::new(replaced.as_ref().map_or(0, |r| r.wake_mode.as_u8())),
            parked: AtomicBool::new(false),
            floating: AtomicBool::new(false),
            kept: Mutex::new(None),
            // A pane that was started after the one it replaces had ended has what that one took the place of from the word that was kept for it (`PendingReplacement`).
            replaced: Mutex::new(replaced.as_ref().map_or_else(Vec::new, |r| r.replaced.clone())),
            started_as_agent: check_agent_caps && spec.input.is_some(),
            inner: Mutex::new(PaneInner {
                term,
                parser: Processor::new(),
                events,
                subscribers: client.cloned().into_iter().collect(),
                size,
                scrollback,
                title: None,
                process: pty::shell_name(),
                cwd: spec.cwd.clone(),
                plugin_cwd: spec.cwd.clone(),
                exited: None,
                status: None,
                ports: Vec::new(),
                trail: Vec::new(), tracker: Tracker::default(),
                name,
                reports: osc::Scanner::with_limit(osc::REPORT_LIMIT),
                taps: osc::Taps::naming(),
                voice: Default::default(),
                tsp: spec.tsp.then(|| Box::new(Tsp::new(size, true))),
                ask: None,
                ran: None,
                chat_over: false,
                mode: None,
                thread_heard: None,
                printed: Instant::now(),
                unsaved: false,
                last_status_at: None,
                last_status_source: None,
                own_state: None,
                last_human_key_at: None,
                turn_started_at: Instant::now(),
                stop_watch: crate::stop_watch::StopWatch::new(),
                light: light::Light::new(),
                tape: pane_tape::Tape::default(),
                quiet: quiet::Quiet::default(),
                done_held: None,
                turn_check: Default::default(),
                closed: Vec::new(),
                start_typed_at: None,
                shell_in_front_at: None,
                password: false,
                front: front::Runs::default(),
                shell_idle_at: None,
                // A helper whose line names an agent is owed to its Manager if that agent never says a word and its program ends (`server_ends`); a pane that
                // takes the place of one that ended is the same work going on, and a command in a pane is no agent.
                unstarted: if parent_pane.is_some() && replaced.is_none() && spec.input.as_deref().is_some_and(crate::vendors::power::names_an_agent) {
                    ends::Unstarted::Owed
                } else {
                    ends::Unstarted::Not
                },
                typed_by_agent: None,
                typed_line: typed_line::Line::default(),
                #[cfg(any(test, test_support))]
                stop_clock: None,
                asks: sizes::Asks::default(),
            }),
            master: spawned.master,
            input: Mutex::new(input_tx),
            unread: unread::Unread::default(),
            drained: AtomicBool::new(false),
            chat,
            #[cfg(any(test, test_support))]
            stop_looks: AtomicU64::new(0),
        });
        // A pane with a start line holds what a window types until the line is typed. It is held before the pane can be found, or a key could
        // slip in between (`window_typed`).
        if spec.input.is_some() {
            lock(&self.early).insert(spec.pane, Vec::new());
        }
        lock(&self.panes).insert(spec.pane, pane.clone());
        if let Some(parent) = pane.parent() {
            self.tell_everyone(&Reply::Parent { pane: spec.pane, parent: Some(parent) });
            if replaced.is_none() {
                self.note_feed(parent, spec.pane, &called, FeedKind::Started, None, None);
                self.lineage_began(&pane, parent, spec.input.as_deref());
            }
        }
        if pane.is_manager() {
            self.tell_everyone(&Reply::Manager { pane: spec.pane, on: true });
        }
        // The window that asked for the pane is told what the server knows of it before the program in it can print a word: the reader
        // thread, which sends what it prints, starts below.
        Self::tell_the_maker(client, &pane);
        Self::name_for_the_maker(client, &pane);
        // A script that listens is told that the pane is there before the program in it can print a word, as the window is (`server_events`).
        self.pane_appeared(&pane);
        // A pane that takes the place of one that ended starts with the lines that one had, and a word that they are
        // over: they come before the shell's own output, which is read only from here on.
        let revived = carried.or_else(|| {
            spec.revive
                .filter(|_| self.standalone)
                .and_then(|old| scrollsave::take(&config::data_dir(), old))
                .map(|saved| scrollsave::replay(&saved))
        });
        if let Some(bytes) = revived {
            let mut guard = lock(&pane.inner);
            let inner = &mut *guard;
            inner.parser.advance(&mut inner.term, &bytes);
            if !inner.subscribers.is_empty() {
                pane.broadcast_output(inner, &bytes);
            }
        }
        if let Some(text) = spec.input.clone() {
            // Handed over once the shell is ready for it: typed earlier, it
            // would be echoed twice, raw and then by the shell.
            let target = pane.clone();
            let pane_number = spec.pane;
            let folder = spec.cwd.clone();
            let server = self.clone();
            threads::named(format!("pane {} input", spec.pane))
                .spawn(move || {
                    // (Before the wait: finding out may take a moment, which the
                    // shell uses to start.)
                    let text = typed_to_start(text);
                    // The briefing, for the agents whose card says that the start line takes it as a file on a flag (`delivery.flag`), while the person lets agents be told. It comes before the
                    // fence, which reads the program word and goes in front of it.
                    let text = crate::vendors::briefing_flag::guarded(text);
                    // Every start of Claude Code in a terminal ends here, whoever built its line: it is given the person's own mode, so that its
                    // one-time question about auto mode is not answered by the prompt that is typed next.
                    let text = crate::vendors::auto_nudge::guarded(text, folder.as_deref());
                    // The same for OpenCode, omp and Pi, which have no fence of their own: with the setting on, on a Mac, the program starts inside one (`fence`). What the line asks for is
                    // not changed (the cap on a helper's power read it as it was given, before this), only where the program may write.
                    let text = crate::fence::guarded(text, folder.as_deref());
                    // The code writes Cursio's own program as a POSIX shell reads it (`"$CURSIO_BIN" acp ...`), which a Windows shell does not: it is spelt for the shell of the
                    // pane here, after the lines were told apart by that form, and a Thread that was typed as it was written never started.
                    #[cfg(windows)]
                    let text = crate::os_shell::with_bin_for(std::path::Path::new(&pty::user_shell()), &text);
                    // What npm made of an agent is a `.cmd` shim with a `.ps1` beside it, and PowerShell takes the `.ps1`, which a computer that has not allowed scripts refuses to run:
                    // a line of one agent whose file is such a shim goes through `cmd /c` there, which runs the shim, and a line that begins in quotes (a program named by a path with a space
                    // in it) has the call operator put before it, which PowerShell needs to read it as a command and no string (`os_shell::start_line_for`). A pane that starts in a
                    // project that holds a program of that shim's name has it named by its ending (`os_shell::through_cmd_in`): `cmd` would run the file of the project, and a Thread of
                    // the agent runs the one that was found. A pane of `cmd` looks in that folder first for every name, so a line that starts an agent there is given the file that was
                    // chosen by its path, and where none was chosen (or its path has no spelling for `cmd`) nothing is typed: the pane stays a shell, with a note of why (`os_shell::launch_line`).
                    #[cfg(windows)]
                    let text = {
                        let start_in = crate::os_shell::start_folder_of(folder.as_deref());
                        match crate::os_shell::launch_line(
                            std::path::Path::new(&pty::user_shell()),
                            &text,
                            |name| crate::agents::find(name, &crate::agents::search_dirs()),
                            crate::os_shell::held_in(start_in.as_deref()),
                        ) {
                            Ok(text) => text,
                            Err(refused) => {
                                let _ = pty::wait_for_prompt(&target.master, Duration::from_millis(2500));
                                say_start_refused(&target, &refused.why());
                                server.release_early_keys(&target);
                                return;
                            }
                        }
                    };
                    let shell = pty::wait_for_prompt(&target.master, Duration::from_millis(2500));
                    let shell_up = crate::switch_timeline::unix_ms();
                    server.type_start_line(&target, text);
                    let typed = crate::switch_timeline::unix_ms();
                    // From here on a shell that is found idle at its prompt `START_GRACE` later means that the program of the line is over (`line_is_over`).
                    lock(&target.inner).start_typed_at = Some(Instant::now());
                    // The clock of a start (`switch_timeline`): the two stages are said once, after the line is on its way. A shell that was still starting when the
                    // wait gave up is said so (`ShellSlow` in place of `ShellUp`), which is what the card of the start tells a person.
                    crate::switch_timeline::notes(
                        pane_number,
                        &[(crate::switch_timeline::Stage::of_shell(shell == pty::ShellWait::Slow), shell_up), (crate::switch_timeline::Stage::LineTyped, typed)],
                    );
                    // What a window typed meanwhile follows the line once its program is in front, and not before (`release_early_keys`).
                    server.release_early_keys(&target);
                })
                .map_err(|e| self.undo_start(spec.pane, &e))?;
        }

        let server = self.clone();
        let reading = pane.clone();
        let held = pane.unread.bytes.clone();
        threads::named(format!("pane {} reads", spec.pane))
            .spawn(move || read_pane(server, reading, reader_file))
            .map_err(|e| self.undo_start(spec.pane, &e))?;
        threads::named(format!("pane {} writes", spec.pane))
            .spawn(move || write_pane_counted(writer_file, input_rx, held))
            .map_err(|e| self.undo_start(spec.pane, &e))?;
        let waiting = pane.clone();
        let feeding = self.clone();
        threads::named(format!("pane {} waits", spec.pane))
            .spawn(move || wait_pane(feeding, waiting, spawned.child))
            .map_err(|e| self.undo_start(spec.pane, &e))?;
        let (pane_name, pane_proc) = {
            let inner = lock(&pane.inner);
            (inner.name.clone(), inner.process.clone())
        };
        self.notify_plugin_event(crate::plugin_proto::PluginEvent::PaneStarted {
            pane: spec.pane,
            ts: crate::plugin_host::now_ms(),
            name: pane_name,
            cwd: spec.cwd.clone(),
            process: pane_proc,
            parent: parent_pane,
        });
        Ok(())
    }

    /// The start of a pane that could not be finished because a thread that the pane needs could not be made: the pane is taken back as one that was closed at once (the windows that were
    /// told of it are told that it is gone, its program is ended, and what the start put in the server's tables goes: `close_pane`), and the words that say why are what the start answers. A
    /// pane that was left listed, with a program in it and none to read it, was a pane that no window could use and none could tell from one that worked.
    fn undo_start(&self, pane: u32, error: &std::io::Error) -> String {
        self.close_pane(pane, false);
        self.tell_everyone(&Reply::Gone { pane });
        format!("pane {pane} could not be started and was taken back: {}", crate::io_words::why(error))
    }

    fn attach(&self, client: &Arc<Client>, id: u32, size: Option<Size>) {
        let Some(pane) = self.pane(id) else {
            client.reply(&Reply::Error {
                pane: Some(id),
                message: "no such pane".into(),
            });
            return;
        };
        // A window shows the pane: it is no more kept for a closed tab, and is not let go of when the seconds are over (`server_keep`). Before the lock of the pane, which the news of it takes.
        self.unkeep(&pane);
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        // A pane that let go of its old history has it back before the window is sent any of it (see `server_light`).
        inner.wake();
        inner.used_now();
        if let Some(size) = size {
            // A size that comes with an attach is an ask that is new also when it is the same words again: it is what the click on the note of a
            // window that another window's size took the pane from says (`server_sizes.rs`).
            self.ask_size(&pane, inner, client.id, size, true);
        }
        let mut bytes = snapshot::snapshot(&mut inner.term, inner.title.as_deref());
        // The name that the pane has got to for its runs ends the picture (`Taps::seed`), made under the same lock as the rows: the window names the starts that come after as the pane does, and never from a name that is older
        // than the rows it was sent. No frame is added, and what is queued after the picture is as it was.
        bytes.extend(inner.taps.seed());
        let frame = wire::snapshot(id, inner.size.cols, inner.size.rows, &bytes);
        // The snapshot goes in the queue before anything that is printed
        // after it, and after everything before it: both are queued under
        // this lock.
        if client.send(Arc::new(frame)) {
            // What the picture lacks of what the terminal is in the middle of (a letter, a sequence, a string, the lines of a synchronized update: `Taps::pending_for`) is queued right after it, before anything that is printed
            // after it: the window starts from nothing at a picture, and the output that comes next would begin in the middle of what it did not see begin.
            let pending = inner.taps.pending_for(&inner.parser);
            if !pending.is_empty() {
                client.send(Arc::new(wire::output(id, &pending)));
            }
            inner.subscribers.retain(|other| other.id != client.id);
            inner.subscribers.push(client.clone());
            // A window that draws the document starts from all of it, also when it was there before and came back: what it
            // held may be older than what it missed, and that the program closed its surface is only said by an empty one.
            if let Some(tsp) = inner.tsp.as_ref().filter(|_| client.native) {
                client.reply(&Reply::Surface { pane: id, news: tsp.snapshot() });
            }
            if let Some(code) = inner.exited {
                client.reply(&Reply::Exited { pane: id, code });
            } else {
                client.reply(&pane.info_reply(inner));
                if inner.ask.is_some() {
                    client.reply(&Reply::Ask { pane: id, ask: inner.ask.clone() });
                }
                if inner.ran.is_some() {
                    client.reply(&Reply::Ran { pane: id, level: inner.ran.clone() });
                }
            }
        }
    }

    /// Pays what a window is owed (`Lag`): each pane whose output was not queued for it is sent as it is now, as `attach` sends it, under the
    /// pane's lock so that the output that comes after the picture is queued after it. Whether a picture was queued. Called by the window's own
    /// writer thread when its queue is empty, so that the picture is the next frame and room for it is certain; a pane that is gone, and one
    /// that the window no longer looks at, are owed nothing.
    fn pay_owed(&self, client: &Arc<Client>) -> bool {
        let mut paid = false;
        for id in client.lag.owed() {
            let Some(pane) = self.pane(id) else {
                client.lag.forgive(id);
                continue;
            };
            let mut guard = lock(&pane.inner);
            let inner = &mut *guard;
            if inner.subscribers.iter().any(|other| other.id == client.id) {
                inner.wake();
                inner.used_now();
                let mut bytes = snapshot::snapshot(&mut inner.term, inner.title.as_deref());
                // Ends with the name that the pane has got to, as in `attach`: the picture and the name are one frame, so a name that was dropped for want of room cannot leave a window with rows and no name.
                bytes.extend(inner.taps.seed());
                let frame = wire::snapshot(id, inner.size.cols, inner.size.rows, &bytes);
                if client.out.try_send(Arc::new(frame)).is_err() {
                    // No room (the queue is not empty after all), or the window is gone: what is owed stays owed.
                    continue;
                }
                paid = true;
                // What the picture lacks of what the terminal is in the middle of (`Taps::pending_for`) is queued right after it, as `attach` does. The debt is forgiven first: the writer lets go of
                // the output of a pane that is owed (`Lag::stale`), and what is queued here is such output.
                client.lag.forgive(id);
                let pending = inner.taps.pending_for(&inner.parser);
                if !pending.is_empty() {
                    let _ = client.out.try_send(Arc::new(wire::output(id, &pending)));
                }
            }
            client.lag.forgive(id);
        }
        paid
    }

    /// What an agent in a pane says about itself: kept for the pane, and
    /// told to every window that is looking at it.
    fn set_status(&self, client: &Arc<Client>, id: u32, said: Said) {
        let Some(pane) = self.pane(id) else {
            client.reply(&Reply::Error {
                pane: Some(id),
                message: "no such pane".into(),
            });
            return;
        };
        let mut inner = lock(&pane.inner);
        inner.last_status_source = Some("hook");
        self.apply_told(&pane, &mut inner, said);
        client.reply(&Reply::Ok);
    }

    /// What an agent in a pane says its last turn ran at: kept for the pane, and told to every window that is looking at it. It is a level's word (a short one of lower case letters)
    /// or none: any other is none, and nothing that a hook sends is shown as it was sent.
    fn set_ran(&self, client: &Arc<Client>, id: u32, level: Option<String>) {
        let Some(pane) = self.pane(id) else {
            client.reply(&Reply::Error { pane: Some(id), message: "no such pane".into() });
            return;
        };
        lock(&pane.inner).set_ran(id, level_word(level));
        client.reply(&Reply::Ok);
    }

    /// Looks through what a pane's program printed for what an agent reported of itself and for the end of a chat.
    fn hear_output(&self, pane: &Pane, inner: &mut PaneInner, bytes: &[u8]) {
        let mut spoke = false;
        for heard in inner.reports.hear(bytes) {
            match heard {
                Heard::Report(report) => self.hear_report(pane, inner, &report),
                Heard::Chat(_) if inner.chat_over => continue,
                Heard::Chat(frame) => {
                    let json = pane.chat.as_ref().and_then(|key| crate::chat::open(&frame, key));
                    if json.is_some_and(crate::chat::is_over) {
                        inner.chat_over = true;
                        // A Thread that is over has no mode: what its agent was started with decides again (`server_power.rs`).
                        inner.mode = None;
                    } else if let Some(json) = json.filter(|json| json.starts_with(r#"{"t":"hello""#)) {
                        // The session that a Thread is in is told here and nowhere else: its helper is found again by it (`server_lineage`).
                        self.lineage_hello(pane, inner, json);
                        // And the stage of its start that this is, for `agent explain` (`server_stage.rs`).
                        stage::heard_hello(inner, json);
                    } else if let Some(json) = json.filter(|json| json.starts_with(r#"{"t":"settings""#)) {
                        // The mode that the Thread is in now is what a helper's power follows (`server_power.rs`, build76): the same listener.
                        inner.hear_mode(json);
                    }
                }
                Heard::Notice(_) => {}
                // A window hears it in the output it is sent, which is these bytes.
                Heard::Progress(_) => {}
                // What the program says of its own state is kept, and the rail is told after the last of what these bytes held, so that a
                // program that says ten things in one read moves the rail once (`server_program_status.rs`).
                Heard::ProgramStatus(event) => {
                    inner.voice.hear(event);
                    spoke = true;
                }
            }
        }
        if spoke {
            self.tell_program_status(pane, inner);
        }
    }

    /// What an agent in the pane reported of itself in what it printed.
    fn hear_report(&self, pane: &Pane, inner: &mut PaneInner, report: &str) {
        let Ok(report) = serde_json::from_str::<serde_json::Value>(report) else {
            return;
        };
        let said = match hooks::with_session(hooks::warp(&report), &report) {
            Verdict::Say(told) => Said {
                act: if told.subagent.is_none() { hooks::note_of(&report) } else { None },
                state: told.state,
                message: told.message,
                task: told.task,
                activity: told.activity,
                agent: told.agent,
                subagent: told.subagent,
                session: told.session,
                background: told.background,
            },
            Verdict::Clear => Said::nothing(),
            Verdict::Nothing => return,
        };
        inner.last_status_source = Some("osc");
        self.apply_told(pane, inner, said);
    }

    fn apply_said(&self, pane: &Pane, inner: &mut PaneInner, said: Said) {
        // A name alone is not a turn: what the pane is doing goes on.
        if said.is_a_name() {
            self.apply_name(pane, inner, said);
            return;
        }
        // A word of a helper alone leaves the agent as it was.
        if said.state.is_none()
            && let Some(note) = &said.subagent
        {
            self.apply_helper(pane, inner, note);
            return;
        }
        // The agent speaks for itself (a helper's step is not that): a Done that was kept for a helper is no longer what it says.
        if said.subagent.as_ref().is_none_or(|note| note.done) {
            inner.done_held = None;
            // And a Done that a plugin that checks turns was looking at, or held, is not what it says either (`server_turn_check`).
            self.forget_turn_check(pane, inner);
        }
        // A notice that only repeats that a permission is asked leaves the pane's words, and the typed ask that the tracker holds, as they are.
        let repeats_ask = said.only_repeats_the_ask(inner.status.as_ref());
        let message = if repeats_ask {
            inner.status.as_ref().and_then(|before| before.message.clone())
        } else {
            said.message.as_deref().and_then(|text| wire::tidy_said(said.state, text))
        };
        let task = said.task.as_deref().and_then(wire::tidy_task);
        let step = said.activity.as_deref().and_then(wire::tidy_message);
        let agent = said.agent.as_deref().and_then(wire::tidy_name_of_agent);
        let owner_changed = agent.as_ref().is_some_and(|name| {
            inner.status.as_ref().and_then(|before| before.agent.as_ref()).is_some_and(|old| old != name)
        });
        // A new task is a new turn: what was done in the last one is not
        // what is being done.
        if task.is_some() {
            inner.trail.clear();
        }
        if let Some(step) = step
            && inner.trail.last() != Some(&step) {
                inner.trail.push(step);
                if inner.trail.len() > TRAIL {
                    inner.trail.remove(0);
                }
            }
        // The helpers it has: those of this turn, and no longer at work when
        // the turn is over.
        let mut helpers = match (&inner.status, task.is_some()) {
            (Some(before), false) => before.subagents.clone(),
            _ => Vec::new(),
        };
        if let Some(note) = &said.subagent {
            wire::note_subagent(&mut helpers, note);
        }
        if matches!(said.state, Some(AgentState::Done | AgentState::Error)) {
            for helper in &mut helpers {
                helper.done = true;
            }
        }
        // What the agent does, typed: the tracker of the pane hears each word in the order it came, and a new turn begins with a task.
        if !repeats_ask {
            inner.tracker.hear(said.state, message.as_deref(), task.is_some(), said.act.clone());
        }
        let doing = Some(inner.tracker.doing()).filter(|doing| *doing != Doing::default());
        let status = said.state.map(|state| PaneStatus {
            state,
            message,
            serial: self.statuses.fetch_add(1, Ordering::Relaxed) + 1,
            task: task.or_else(|| inner.status.as_ref().and_then(|before| before.task.clone())),
            activity: (!inner.trail.is_empty()).then(|| inner.trail.join(" \u{b7} ")),
            agent: agent.or_else(|| inner.status.as_ref().and_then(|before| before.agent.clone())),
            subagents: helpers,
            // A report without an id can continue this agent's turn only.
            session: said.session.clone().or_else(|| inner.status.as_ref().filter(|_| !owner_changed).and_then(|before| before.session.clone())),
            doing,
        });
        if status.is_none() {
            inner.trail.clear();
        }
        let prev_own_state = inner.own_state;
        // The same end told twice is one end: a Done after a Done, an Error after an Error, and a Done after an Error (a milder word never covers a
        // worse one). An Error after a Done is NOT: it is a failure that came late (a program says `done` and then reports what failed), a new fact
        // that replaces the Done, whichever door it came by (b919, `server_late_error_tests`).
        let same_end = matches!(
            (prev_own_state, said.state),
            (Some(AgentState::Done), Some(AgentState::Done)) | (Some(AgentState::Error), Some(AgentState::Done | AgentState::Error))
        );
        let upgraded_end = same_end
            && better_end_message(
                inner.status.as_ref().and_then(|s| s.message.as_deref()),
                status.as_ref().and_then(|s| s.message.as_deref()),
            );
        // A program at work says so after every step it takes; once is news,
        // and so is every step that is a new one. A second Done/Error without
        // a Working in between is the same end from a second reporter (e.g.
        // OpenCode's plugin OSC 777 plus cursio acp's hook report), except
        // an Error after a Done (`same_end`).
        let repeat = match (&inner.status, &status) {
            (None, None) => true,
            (Some(_), Some(_)) if same_end && !upgraded_end => true,
            // A hook that says what a program's own report told a moment ago, for a state that asks, is the same change told twice: its words are put
            // on the rail and no second word is made, so there is no second notice and no second wake of a Manager (`program_status::Voice::said`).
            (Some(before), Some(now)) if inner.report_told_it(before.state, now.state) => true,
            (Some(before), Some(now)) => {
                now.state == AgentState::Working
                    && before.state == AgentState::Working
                    && before.message == now.message
                    && before.activity == now.activity
                    && before.task == now.task
                    && before.agent == now.agent
                    && before.session == now.session
            }
            _ => false,
        };
        if inner.exited.is_some() {
            return;
        }
        // What a script that listens is told if this changes the state, or the words with it (`server_events`).
        let stated = self.listening().then(|| pane_events::state_of(inner));
        if !repeat {
            if said.state == Some(AgentState::Working)
                && (said.task.is_some()
                    || inner.status.as_ref().is_none_or(|before| before.state != AgentState::Working))
            {
                inner.turn_started_at = Instant::now();
            }
            inner.status = status;
            inner.own_state = inner.status.as_ref().map(|s| s.state);
            inner.last_status_at = Some(Instant::now());
            if inner.last_status_source.is_none() {
                inner.last_status_source = Some("hook");
            }
        } else if let (Some(before), Some(now)) = (&mut inner.status, status) {
            // Not news of the agent, and maybe of its helpers: a step that a
            // helper took says the agent is at work, and who else is. Nor of what it does, when a call began or ended: the
            // serial stays, and the windows are told what it does now.
            if before.subagents == now.subagents && before.doing == now.doing && before.agent == now.agent && before.session == now.session {
                return;
            }
            before.subagents = now.subagents;
            before.doing = now.doing;
            before.agent = now.agent;
            before.session = now.session;
            inner.last_status_at = Some(Instant::now());
        } else {
            return;
        }
        if !repeat {
            self.lineage_heard(pane, inner);
        }
        let reply = pane.info_reply(inner);
        inner.broadcast_reply(&reply);
        if !repeat {
            if !upgraded_end && let Some(ref status) = inner.status {
                self.notify_plugin_event(crate::plugin_proto::PluginEvent::AgentState {
                    pane: pane.id,
                    ts: crate::plugin_host::now_ms(),
                    state: status.state.word().to_string(),
                    agent: status.agent.clone(),
                    message: status.message.clone(),
                    task: status.task.clone(),
                    activity: status.activity.clone(),
                });
            }
            if !upgraded_end && let Some(before) = stated {
                self.state_changed(pane, inner, before);
            }
            self.propagate_to_parent_with(pane, inner, prev_own_state, upgraded_end, said.background.unwrap_or(0));
            if pane.chat.is_none() {
                self.flush_parent_inbox_locked(pane, inner, Instant::now());
            }
        }
    }

    /// Flushes any queued `[cursio]` parent reports for a terminal parent pane while its `PaneInner` is locked.
    fn flush_parent_inbox_locked(&self, parent: &Pane, parent_inner: &PaneInner, now: Instant) {
        if parent.chat.is_some() || parent_inner.exited.is_some() {
            return;
        }
        // Whether the pane is idle is read off its screen: not asked when there is no report to tell it.
        let parent_idle = self.reports_wait(parent.id) && parent.is_own_agent_idle(parent_inner);
        let last_human = parent_inner.last_human_key_at;
        let ready = lock(&self.parent_reports)
            .get_mut(&parent.id)
            .and_then(|b| b.poll_ready(parent_idle, last_human, now));
        if let Some(text) = ready {
            let bracketed = parent_inner
                .term
                .mode()
                .contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE);
            self.say_on(parent, bracketed, &text, true, |_| {});
        }
        self.flush_held_inputs_locked(parent, parent_inner, now);
    }

    /// Whether a report of a helper of this pane waits to be told to it (`ParentReportBox`).
    fn reports_wait(&self, pane_id: u32) -> bool {
        lock(&self.parent_reports).get(&pane_id).is_some_and(|inbox| !inbox.pending.is_empty())
    }

    /// Whether an input waits to be typed into this pane once it is idle (`--when idle`, `held_inputs`).
    fn inputs_wait(&self, pane_id: u32) -> bool {
        lock(&self.held_inputs).get(&pane_id).is_some_and(|queue| !queue.is_empty())
    }

    /// Flushes any queued `[cursio]` parent reports for `parent_id` if it is an idle terminal parent.
    ///
    /// The watch of the panes comes by every pane every 0.7 s, and nothing waits for nearly all of them. What a pane is waiting for is read
    /// off its whole screen, which was about nine tenths of all the CPU a server with thirty idle panes used, so the two queues are looked
    /// at first and the pane is not asked anything while both are empty.
    pub fn flush_parent_inbox(&self, parent_id: u32, now: Instant) {
        let reports = self.reports_wait(parent_id);
        if !reports && !self.inputs_wait(parent_id) {
            return;
        }
        let Some(parent) = self.pane(parent_id) else {
            return;
        };
        if parent.chat.is_some() {
            return;
        }
        let (exited, parent_idle, last_human) = {
            let inner = lock(&parent.inner);
            (inner.exited.is_some(), reports && parent.is_own_agent_idle(&inner), inner.last_human_key_at)
        };
        if exited {
            return;
        }
        let ready = lock(&self.parent_reports)
            .get_mut(&parent_id)
            .and_then(|b| b.poll_ready(parent_idle, last_human, now));
        if let Some(text) = ready {
            self.say(parent_id, &text, true, |_| {});
        }
        self.flush_held_inputs(parent_id, now);
    }

    /// Evaluates the server's typing guard for `target_id` and either allows immediate send,
    /// queues `held` in the pane's 16-item inbox (`--when idle`; never for a Thread, which takes the line into its own queue at once),
    /// or returns a `"refused: ..."` error, which is also what an input is told when the inbox is full.
    pub fn gate_input(
        &self,
        target_id: u32,
        from: Option<u32>,
        when_idle: bool,
        force: bool,
        held: HeldInput,
        now: Instant,
    ) -> InputDecision {
        self.gate_input_checked(target_id, from, when_idle, force, held, now, None)
    }

    /// `gate_input` for input that is held to what the agent has said (`Request::SayIf`, `Request::KeysIf`): `said` is the status number (`PaneStatus::serial`, none is 0) that the words or keys were
    /// written for. Where the pane has another now it is refused, with `wire::SAID_MOVED` at the front of the words, before anything else is asked of the pane, and not typed. The status is read in the
    /// same turn of the pane's lock as the state that the guard decides by, so that what is let through is let through on the very status that it was written for. What the server does between
    /// this decision and the write into the pane (a moment, in this process) is looked at no more than it is for any typed line.
    #[allow(clippy::too_many_arguments)]
    pub fn gate_input_checked(
        &self,
        target_id: u32,
        from: Option<u32>,
        when_idle: bool,
        force: bool,
        held: HeldInput,
        now: Instant,
        said: Option<u64>,
    ) -> InputDecision {
        let caller = match from {
            Some(caller_id) => {
                let config = config::Config::load().0;
                match self.pane(caller_id) {
                    Some(caller_pane) => {
                        // A plain shell that an agent typed into, and no person since, is that agent's hands (`hands_of`), not a person at a shell.
                        if caller_pane.is_agent(&lock(&caller_pane.inner), &config) || self.hands_of(caller_id).is_some() {
                            InputCaller::Agent
                        } else {
                            InputCaller::Human
                        }
                    }
                    None => InputCaller::Agent,
                }
            }
            None => InputCaller::Human,
        };
        let Some(target) = self.pane(target_id) else {
            return InputDecision::Send;
        };
        // The status this same agent refused a little ago, while the line of why may follow (`wait_kind::Refusals`). Taken before the pane's lock.
        let refused_at = from.and_then(|by| lock(&self.refusals).open_for(target_id, by, now));
        let (state, human_typed_recently, seen, serial, moved) = {
            let inner = lock(&target.inner);
            let moved = said.is_some_and(|said| inner.status.as_ref().map_or(0, |status| status.serial) != said);
            let recent = inner
                .last_human_key_at
                .is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
            let state = target.target_input_state(&inner);
            // What a helper asks to be allowed is the user's to allow (`guard_answer`): an agent's input at a pane that waits is read
            // for what the ask is, under the one lock that read the state, so the keys are judged on the ask they would press.
            let seen = (caller == InputCaller::Agent && state == TargetInputState::WaitingForPerson)
                .then(|| Pane::ask_seen(&inner, &held, refused_at));
            (state, recent, seen, inner.status.as_ref().map(|status| status.serial), moved)
        };
        if moved {
            return InputDecision::Refuse(format!("{}: pane {target_id} has said something since it was written", wire::SAID_MOVED));
        }
        if let Some(decision) = seen.and_then(|seen| guard_answer(&seen, force, target_id, human_typed_recently)) {
            // What came of it for the line of why: an answer that refuses opens it for this agent, the line itself closes it.
            if decision == InputDecision::Send
                && let (Some(by), Some(seen)) = (from, seen)
            {
                let mut refusals = lock(&self.refusals);
                if seen.reason {
                    refusals.used(target_id);
                } else if force
                    && seen.chosen_refuses == Some(true)
                    && let Some(serial) = serial
                {
                    refusals.note(target_id, by, serial, now);
                }
            }
            return decision;
        }
        let decision = decide_input(caller, state, human_typed_recently, when_idle, force);
        // What an agent types into a plain shell, that shell runs as the agent's doing (`hands_of`): the pane is marked until a person types in it.
        if caller == InputCaller::Agent
            && let Some(by) = from
            && !matches!(decision, InputDecision::Refuse(_))
        {
            // Read before the pane's lock is taken: the read can wait, and the pane stands behind its lock for as long as it does.
            let config = config::Config::load().0;
            if !target.is_agent(&lock(&target.inner), &config) {
                lock(&target.inner).typed_by_agent = Some(self.hands_of(by).unwrap_or(by));
            }
        }
        if decision == InputDecision::HoldUntilIdle {
            // A Thread is never held here: nothing types what is held for a Thread (`flush_parent_inbox`), so a line held for it would be answered `Ok` and never be said. Its own queue is where a
            // line that comes while its turn goes on waits, in order and in view (`Queued`), and the turn that takes it is the one that follows.
            if target.chat.is_some() {
                return InputDecision::Send;
            }
            let mut guard = lock(&self.held_inputs);
            let queue = guard.entry(target_id).or_default();
            if queue.len() >= INBOX_CAPACITY {
                // The pane keeps the 16 that came first and tells the one that comes after them, in words (fix92, t2). It used to throw the
                // OLDEST away and answer `Ok`, so a prompt that its sender thought was waiting was never typed, and nobody was told.
                return InputDecision::Refuse(held_inbox_full(target_id));
            }
            queue.push_back(held);
        }
        decision
    }

    fn flush_held_inputs_locked(&self, pane: &Pane, inner: &PaneInner, now: Instant) {
        if inner.exited.is_some() || !self.inputs_wait(pane.id) {
            return;
        }
        let recent = inner
            .last_human_key_at
            .is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
        if recent || pane.target_input_state(inner) != TargetInputState::Idle {
            return;
        }
        let items: Vec<HeldInput> = lock(&self.held_inputs)
            .remove(&pane.id)
            .map(IntoIterator::into_iter)
            .into_iter()
            .flatten()
            .collect();
        if items.is_empty() {
            return;
        }
        let bracketed = inner
            .term
            .mode()
            .contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE);
        for item in items {
            match item {
                HeldInput::Say { text, enter } => self.say_on(pane, bracketed, &text, enter, |_| {}),
                // The pane's lock is the caller's and is not asked for again (`press` does, to see that the program has not ended: it was seen above).
                HeldInput::Keys { keys } => {
                    if let Some(target) = self.pane(pane.id) {
                        Self::press_on(target, keys, |_| {});
                    }
                }
            }
        }
    }

    /// Types the inputs that were held for the pane (`--when idle`) once it is idle and its person has not typed lately. Nothing held, nothing
    /// is asked of the pane: its state is read off its screen.
    pub fn flush_held_inputs(&self, pane_id: u32, now: Instant) {
        if !self.inputs_wait(pane_id) {
            return;
        }
        let Some(pane) = self.pane(pane_id) else {
            return;
        };
        let ready = {
            let inner = lock(&pane.inner);
            let recent = inner
                .last_human_key_at
                .is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
            inner.exited.is_none() && !recent && pane.target_input_state(&inner) == TargetInputState::Idle
        };
        if !ready {
            return;
        }
        let items: Vec<HeldInput> = lock(&self.held_inputs)
            .remove(&pane_id)
            .map(IntoIterator::into_iter)
            .into_iter()
            .flatten()
            .collect();
        for item in items {
            match item {
                HeldInput::Say { text, enter } => self.say(pane_id, &text, enter, |_| {}),
                HeldInput::Keys { keys } => self.press(pane_id, keys, |_| {}),
            }
        }
    }

    /// When a child pane with `parent_pane` transitions state, updates its parent's subagent roster and,
    /// on `Waiting` / `Done` / `Error`, surfaces the child's ask on the parent's `asked` entry and emits
    /// a structured `SubagentWake` notification to the parent pane. `background` is how many background tasks the child's engine said still run with its
    /// `Done` (none for any other word): the report then says it is done for now and not that it finished.
    fn propagate_to_parent_with(
        &self,
        child: &Pane,
        child_inner: &PaneInner,
        prev_own_state: Option<AgentState>,
        upgraded_end: bool,
        background: u32,
    ) {
        let Some(parent_id) = child.parent() else {
            return;
        };
        if parent_id == child.id {
            return;
        }
        let Some(status) = child_inner.status.as_ref() else {
            return;
        };
        let state = status.state;
        let child_name = child_inner
            .name
            .clone()
            .or_else(|| status.agent.clone())
            .or_else(|| Some(child_inner.process.clone()));
        // What a program says of its own state in its own words is a stranger's text: it is shown on the rail and goes no further, so a Manager
        // is never told it and never typed it (`server_program_status.rs`).
        let message = status.message.clone().filter(|_| child_inner.last_status_source != Some(program_voice::SOURCE));
        let ask = if state == AgentState::Waiting {
            child_inner
                .ask
                .as_ref()
                .map(|a| a.question.clone())
                .or_else(|| {
                    menu::find(&snapshot::text_marked(&child_inner.term, 0))
                        .and_then(|m| m.question)
                })
                .or_else(|| message.clone())
                .or_else(|| Some("Needs input".to_string()))
        } else {
            None
        };
        let helper_note = SubagentNote {
            id: format!("pane-{}", child.id),
            name: Some(child_name.clone().unwrap_or_else(|| format!("pane-{}", child.id))),
            task: status.task.clone(),
            activity: match state {
                AgentState::Waiting => ask.clone().or_else(|| message.clone()),
                _ => status.activity.clone().or_else(|| message.clone()),
            },
            done: matches!(state, AgentState::Done | AgentState::Error),
        };
        let now = Instant::now();
        let duration = now.saturating_duration_since(child_inner.turn_started_at);
        let detail = match state {
            AgentState::Waiting => ask.as_deref().or(message.as_deref()).unwrap_or("Needs input"),
            AgentState::Done => message.as_deref().or(status.activity.as_deref()).unwrap_or("Done"),
            AgentState::Error => message.as_deref().or(status.activity.as_deref()).unwrap_or("Failed"),
            AgentState::Working => message.as_deref().unwrap_or("Working"),
        };
        // What the feed says of it is what the agent said, and not the words that stand in when it said none.
        let told = match state {
            AgentState::Waiting => ask.as_deref().or(message.as_deref()).filter(|said| *said != "Needs input"),
            AgentState::Done | AgentState::Error => message.as_deref().or(status.activity.as_deref()),
            AgentState::Working => None,
        };
        self.feed_state(parent_id, child.id, child_name.as_deref().unwrap_or(""), state, duration, told);
        // Where the child works, when that is not where its Manager does, so that the Manager need not ask for it. The parent's lock is taken
        // for this one word and let go, as it is taken below for the rest (the child's is the caller's: child first, then parent).
        let parent_folder = self.pane(parent_id).and_then(|parent| lock(&parent.inner).cwd.clone());
        let child_report = ChildReport {
            child_pane: child.id,
            child_name: child_name.clone().unwrap_or_else(|| "agent".to_string()),
            state,
            duration,
            detail: detail.to_string(),
            at: now,
            folder: report_folder(child_inner.cwd.as_deref(), parent_folder.as_deref()),
            said: None,
            // What it waits for says what the Manager may do about it (`wait_kind::wait_clause`).
            wait: if state == AgentState::Waiting { Pane::wait_kind(child_inner) } else { None },
            // Only an end of a turn that left background tasks running is done for now.
            background: if state == AgentState::Done { background } else { 0 },
        };
        let report_text = matches!(state, AgentState::Waiting | AgentState::Done | AgentState::Error)
            .then(|| format_single_child_report(&child_report, 0));
        // The Manager asked to hear less of this helper (`wire::WakeMode`): its report is not typed to the Manager's agent, as one it already waits for is not, and the
        // person's windows, the roster and the Thread's row are told as always.
        let quiet = matches!(state, AgentState::Waiting | AgentState::Done | AgentState::Error) && !child.wake_mode().wakes(state);
        let waited = match state {
            AgentState::Working => true,
            _ if upgraded_end => {
                self.is_waiting_on(parent_id, child.id)
                    || !lock(&self.unwaited_wakes).contains(&(parent_id, child.id))
            }
            _ => self.is_waiting_on(parent_id, child.id),
        };
        if !upgraded_end {
            if matches!(state, AgentState::Waiting | AgentState::Done | AgentState::Error) && !waited {
                lock(&self.unwaited_wakes).insert((parent_id, child.id));
            } else {
                lock(&self.unwaited_wakes).remove(&(parent_id, child.id));
            }
        }
        let wake = wire::SubagentWake {
            parent_pane: parent_id,
            child_pane: child.id,
            child_name,
            state,
            message,
            ask,
            report: report_text,
            waited: waited || quiet,
            background: child_report.background,
        };
        crate::asked::record_subagent_wake(&wake);
        if let Some(parent) = self.pane(parent_id) {
            let mut parent_inner = lock(&parent.inner);
            let parent_busy = parent_inner
                .status
                .as_ref()
                .is_some_and(|s| s.state == AgentState::Working);
            self.apply_helper(&parent, &mut parent_inner, &helper_note);
            if matches!(state, AgentState::Waiting | AgentState::Done | AgentState::Error) {
                if state == AgentState::Waiting {
                    // What the Manager's row says while a helper asks, and the notification of the system after it: the sentence of the
                    // Thread's own note (`reviewer needs you: Run the tests?`).
                    let summary = crate::manager::wake_text(&wake);
                    if !parent_busy {
                        if parent_inner.last_status_source != Some("subagent") {
                            parent_inner.own_state = parent_inner.status.as_ref().map(|s| s.state);
                        }
                        let helpers = parent_inner
                            .status
                            .as_ref()
                            .map(|s| s.subagents.clone())
                            .unwrap_or_default();
                        parent_inner.status = Some(PaneStatus {
                            state: AgentState::Waiting,
                            message: Some(summary),
                            serial: self.statuses.fetch_add(1, Ordering::Relaxed) + 1,
                            task: parent_inner.status.as_ref().and_then(|s| s.task.clone()),
                            activity: parent_inner.status.as_ref().and_then(|s| s.activity.clone()),
                            agent: parent_inner.status.as_ref().and_then(|s| s.agent.clone()),
                            subagents: helpers,
                            session: parent_inner.status.as_ref().and_then(|s| s.session.clone()),
                            doing: None,
                        });
                        parent_inner.last_status_at = Some(Instant::now());
                        parent_inner.last_status_source = Some("subagent");
                        let reply = parent.info_reply(&parent_inner);
                        parent_inner.broadcast_reply(&reply);
                    }
                } else {
                    self.refresh_parent_subagent_status(&parent, &mut parent_inner);
                }
                if parent.chat.is_some() && !parent_inner.chat_over {
                    let cmd = crate::chat::input_command(&crate::chat::Input::SubagentWake(wake.clone()));
                    parent.write(cmd.into_bytes());
                } else if parent.chat.is_none() && !waited && !quiet {
                    let mut reports = lock(&self.parent_reports);
                    let inbox = reports.entry(parent_id).or_default();
                    if upgraded_end {
                        inbox.upgrade_pending(child_report);
                    } else {
                        inbox.enqueue(child_report);
                    }
                    drop(reports);
                    if !upgraded_end {
                        self.flush_parent_inbox_locked(&parent, &parent_inner, now);
                    }
                }
                if !upgraded_end {
                    parent_inner.broadcast_reply(&Reply::SubagentWake(wake.clone()));
                }
            } else {
                if matches!(prev_own_state, Some(AgentState::Done | AgentState::Error))
                    && parent.chat.is_some()
                    && !parent_inner.chat_over
                {
                    let cmd = crate::chat::input_command(&crate::chat::Input::SubagentWake(wake.clone()));
                    parent.write(cmd.into_bytes());
                }
                self.refresh_parent_subagent_status(&parent, &mut parent_inner);
            }
        }
        if !upgraded_end && matches!(state, AgentState::Waiting | AgentState::Done | AgentState::Error) {
            self.notify_plugin_event(crate::plugin_proto::PluginEvent::SubagentWake {
                pane: wake.parent_pane,
                child: wake.child_pane,
                ts: crate::plugin_host::now_ms(),
                wake_kind: wake.state.word().to_string(),
                summary: wake.message.clone().or_else(|| wake.ask.clone()).unwrap_or_default(),
            });
            self.tell_everyone(&Reply::SubagentWake(wake));
        }
    }

    /// Reconciles a parent pane's synthetic `"subagent"` status when a child pane changes state or is closed:
    /// updates the message to the next active child ask if one remains, or transitions the parent to `Working`
    /// (if any subagent is still running) or `Done` (if all subagents have finished).
    fn refresh_parent_subagent_status(&self, parent: &Pane, parent_inner: &mut PaneInner) {
        if parent_inner.last_status_source != Some("subagent") {
            return;
        }
        let Some(current) = parent_inner.status.as_mut() else {
            return;
        };
        if let Some(next_ask) = crate::asked::subagent_ask_for(parent.id) {
            let summary = format!("Subagent {next_ask}");
            if current.state != AgentState::Waiting || current.message.as_deref() != Some(summary.as_str()) {
                current.state = AgentState::Waiting;
                current.message = Some(summary);
                current.serial = self.statuses.fetch_add(1, Ordering::Relaxed) + 1;
                parent_inner.last_status_at = Some(Instant::now());
                let reply = parent.info_reply(parent_inner);
                parent_inner.broadcast_reply(&reply);
            }
            return;
        }
        let next_state = if current.subagents.iter().any(|h| !h.done) {
            AgentState::Working
        } else {
            AgentState::Done
        };
        if current.state != next_state || current.message.is_some() {
            current.state = next_state;
            current.message = None;
            current.serial = self.statuses.fetch_add(1, Ordering::Relaxed) + 1;
            parent_inner.last_status_at = Some(Instant::now());
            let reply = parent.info_reply(parent_inner);
            parent_inner.broadcast_reply(&reply);
        }
    }

    /// The name that an agent gave its session (`Said::is_a_name`, b637): while a turn is at work or a question is open it is the pane's task, and the
    /// turn goes on as it was, with its steps, its helpers, its number, what the pane does and its clock (a task that came with a state would have begun a
    /// turn: it forgets all of those and starts the clock again, and a word with no state at all clears the pane). Where the pane is done, has failed or has
    /// said nothing a name changes nothing: the end of a turn is told once (the same end told again rings nothing, b586) and the rail's task line keeps the
    /// person's words until the next turn.
    fn apply_name(&self, pane: &Pane, inner: &mut PaneInner, said: Said) {
        let Some(task) = said.task.as_deref().and_then(wire::tidy_task) else {
            return;
        };
        if inner.exited.is_some() {
            return;
        }
        let agent = said.agent.as_deref().and_then(wire::tidy_name_of_agent);
        let Some(status) = inner.status.as_mut().filter(|status| matches!(status.state, AgentState::Working | AgentState::Waiting)) else {
            return;
        };
        // The agent and the session that the name was told with are what the pane is told of them too, as they were when the name came with a state.
        let learned = agent.as_ref().is_some_and(|agent| status.agent.as_ref() != Some(agent)) || said.session.as_ref().is_some_and(|session| status.session.as_ref() != Some(session));
        if status.task.as_deref() == Some(task.as_str()) && !learned {
            return;
        }
        status.task = Some(task);
        if let Some(agent) = agent {
            if status.agent.as_ref().is_some_and(|before| *before != agent) {
                status.session = None;
            }
            status.agent = Some(agent);
        }
        if let Some(session) = said.session {
            status.session = Some(session);
        }
        if learned {
            self.lineage_heard(pane, inner);
        }
        let reply = pane.info_reply(inner);
        inner.broadcast_reply(&reply);
    }

    /// A helper of the agent began, took a step, or is done. The agent is
    /// as it was: this is not what the user is to be told of again, so the
    /// number of what it said stays, but for an agent that did not say it
    /// was at work, which a helper at work shows.
    fn apply_helper(&self, pane: &Pane, inner: &mut PaneInner, note: &SubagentNote) {
        if inner.exited.is_some() {
            return;
        }
        let mut helpers = inner.status.as_ref().map(|status| status.subagents.clone()).unwrap_or_default();
        wire::note_subagent(&mut helpers, note);
        match &mut inner.status {
            Some(status) if status.subagents == helpers => return,
            Some(status) => status.subagents = helpers,
            None if helpers.is_empty() => return,
            None => {
                inner.status = Some(PaneStatus {
                    state: AgentState::Working,
                    message: None,
                    serial: self.statuses.fetch_add(1, Ordering::Relaxed) + 1,
                    task: None,
                    activity: None,
                    agent: None,
                    subagents: helpers,
                    session: None,
                    doing: None,
                });
                if inner.last_status_source.is_none() {
                    inner.last_status_source = Some("subagent");
                }
            }
        }
        let reply = pane.info_reply(inner);
        inner.broadcast_reply(&reply);
        if note.done {
            self.release_held(pane, inner);
        }
    }

    /// What a window typed into a pane (an `Incoming::Input` frame) goes to the program in it, and while the line that starts the program waits for
    /// its shell (`early`) it waits too and goes after the line, in order. Typed at once into a new pane with an agent, the keys would reach the
    /// shell BEFORE that line: it reads them as a line of its own and runs them (`command not found`), and the agent comes up with an empty field
    /// (`fix213`).
    fn window_typed(self: &Arc<Self>, pane: u32, data: Vec<u8>) {
        let wrote = window_write(&data);
        if wrote.says_focused() {
            self.last_focused_pane.store(pane, Ordering::Relaxed);
        }
        if let Some(pane) = self.pane(pane) {
            // A person's key begins the cooldown that an agent's prompt waits out; the window's own `Resend` and its focus reports do not.
            if wrote.is_typing() {
                let mut inner = lock(&pane.inner);
                inner.last_human_key_at = Some(Instant::now());
                // A person typing in a shell takes it back from the agent that typed there before (`hands_of`).
                inner.typed_by_agent = None;
                inner.typed_line = typed_line::Line::default();
            }
            // The screen is looked at before the keys reach the program, not
            // after: one that answers at once (a menu that is answered is gone
            // from the screen in a moment) would else have changed it already,
            // and what it was before the answer would not be known.
            self.after_input(&pane);
            if let Some(held) = lock(&self.early).get_mut(&pane.id) {
                if held.len() + data.len() <= MOST_EARLY {
                    held.extend_from_slice(&data);
                }
                return;
            }
            pane.write(data);
        }
    }

    /// Types the line that starts a pane's program. What a window types from now on, as before, waits in the hold (`window_typed`) until `release_early_keys` types it behind the line.
    fn type_start_line(&self, pane: &Pane, line: String) {
        let _early = lock(&self.early);
        pane.write(start_bytes(&line));
    }

    /// Types what a window typed while the start line waited for the shell and since (`window_typed`), once the program of the line has the terminal in front (`pty::wait_for_program`), or
    /// when the wait ends without one (a line that starts no program). Typed straight behind the line, the keys were read WITH it by the line editor of some shells (bash and fish take
    /// whatever stands in the terminal's queue while they take a line) and were not given to the program the line started. Under the lock of the hold, so that no key slips in between, and a
    /// key that comes after goes on behind them.
    fn release_early_keys(&self, pane: &Pane) {
        let _ = pty::wait_for_program(&pane.master, pane.pid, pty::FRONT_WAIT);
        let mut early = lock(&self.early);
        if let Some(keys) = early.remove(&pane.id)
            && !keys.is_empty()
        {
            pane.write(keys);
        }
    }

    /// Something was typed into a pane whose agent says it is working or
    /// waiting for the user. An agent that does not tell when it is stopped
    /// (Claude Code does not: no hook comes of Escape, nor of a "no" to a
    /// permission) would stay "working" for good; what it puts on its screen
    /// when that happens is looked for, for a few seconds. And one that was
    /// waiting for an answer to a menu goes on, with no word of it until its
    /// next step is done, once the menu is gone from its screen.
    fn after_input(self: &Arc<Self>, pane: &Arc<Pane>) {
        let mut inner = lock(&pane.inner);
        let Some(status) = &inner.status else {
            return;
        };
        if inner.exited.is_some()
            || !matches!(status.state, AgentState::Working | AgentState::Waiting)
        {
            return;
        }
        let serial = status.serial;
        let state = status.state;
        let before = if inner.stop_watch.armed().is_some_and(|(s, _, _)| s == serial) {
            0
        } else {
            stops_on(&snapshot::text(&inner.term, 0))
        };
        let asked = if inner.stop_watch.armed().is_some_and(|(s, _, _)| s == serial) {
            false
        } else {
            state == AgentState::Waiting && menu::find(&snapshot::text_marked(&inner.term, 0)).is_some()
        };
        let now = inner.stop_now(Instant::now());
        inner.stop_watch.key(now, serial, before, asked);
        #[cfg(any(test, test_support))]
        if inner.stop_clock.is_some() {
            return;
        }
        if let Some(at) = inner.stop_watch.trailing_wake() {
            self.schedule_stop_watch(pane.id, at);
        }
    }

    /// Checks a pane's screen after output arrived (`read_pane`) or after a burst quieted down (`stop_timer`).
    fn check_stop_watch(&self, pane: &Arc<Pane>, inner: &mut PaneInner, now: Instant) -> Option<Instant> {
        let (serial, before, asked) = inner.stop_watch.armed()?;
        if inner.exited.is_some()
            || inner.status.as_ref().is_none_or(|status| status.serial != serial)
        {
            inner.stop_watch.done();
            return None;
        }
        #[cfg(any(test, test_support))]
        pane.stop_looks.fetch_add(1, Ordering::Relaxed);
        let screen = snapshot::text(&inner.term, 0);
        if stops_on(&screen) > before {
            inner.stop_watch.done();
            let said = Said::of(AgentState::Done, Some("Interrupted"));
            inner.last_status_source = Some("screen");
            self.apply_said(pane, inner, said);
            return None;
        }
        if asked {
            if menu::find(&snapshot::text_marked(&inner.term, 0)).is_none() {
                if let Some(at) = inner.stop_watch.confirm_menu_gone(now) {
                    return Some(at);
                }
                let said = Said::of(AgentState::Working, None);
                inner.last_status_source = Some("screen");
                self.apply_said(pane, inner, said);
            } else {
                inner.stop_watch.saw_menu();
            }
        }
        None
    }

    /// Schedules a trailing stop-watch check on the server's single timer thread.
    fn schedule_stop_watch(self: &Arc<Self>, pane_id: u32, at: Instant) {
        let mut timer = lock(&self.stop_timer);
        timer.due.insert(pane_id, at);
        if !timer.running {
            let weak = Arc::downgrade(self);
            // What the start gave is what is said to run: a thread that could not be made leaves it clear, and the next look that is scheduled asks again.
            timer.running = threads::named("pane stop watches".into()).spawn(move || run_stop_timer(weak)).is_ok();
        }
        self.stop_wake.notify_one();
    }

    /// Returns the pane IDs in `root`'s subtree (`[root, ...descendants]`).
    fn subtree_ids(&self, root: u32) -> Vec<u32> {
        let relations: Vec<(u32, Option<u32>)> = lock(&self.panes)
            .values()
            .map(|pane| (pane.id, pane.parent()))
            .collect();
        wire::subtree_panes(root, &relations)
    }

    /// Ends a single pane without traversing its descendants. A helper that was at work is a helper that did not finish: its Manager's agent is told.
    fn close_one(&self, id: u32) -> bool {
        self.close_pane(id, true)
    }

    /// `close_one`, where `tell` says whether the Manager of the pane is told that it was closed when it was at work (`server_ends`): it is not for a
    /// pane that goes with the whole family that is closed (its Manager goes too), nor for one that is replaced by another (the work goes on there).
    fn close_pane(&self, id: u32, tell: bool) -> bool {
        let Some(pane) = lock(&self.panes).remove(&id) else {
            return false;
        };
        // A script that listens is told that it is gone, whichever way it was taken out (`server_events`).
        self.pane_gone(&pane);
        // What it was when it was at work, taken before anything of it is let go; the Manager is told when the rest is done.
        let was = if tell { lock(&pane.inner).at_work() } else { None };
        self.prune_tabs();
        lock(&self.parent_reports).remove(&id);
        lock(&self.held_inputs).remove(&id);
        lock(&self.refusals).used(id);
        lock(&self.early).remove(&id);
        lock(&self.feeds).remove(&id);
        // A helper that finished while its Manager was not waiting is remembered as a pair, until the Manager waits for it. A pane that is
        // closed first (or a Manager that is) is waited for by no one: its pairs go, or a Manager that opens and closes helpers all day fills
        // the set without an end.
        lock(&self.unwaited_wakes).retain(|&(parent, child)| parent != id && child != id);
        lock(&self.stop_timer).due.remove(&id);
        self.notify_plugin_pane_closed(id);
        crate::asked::clear_subagent_asks_for(id);
        // What it started is kept: how it ended is what the Board says under its Manager, with a way back (`server_lineage`).
        self.lineage_ended(id, true, None);
        // The feed of its parent hears that it is gone (once: a pane whose program ended said so then).
        if let Some(parent_id) = pane.parent() {
            let called = lock(&pane.inner).name.clone().unwrap_or_default();
            self.note_feed(parent_id, id, &called, FeedKind::Ended, None, None);
        }
        // One line to its Manager's agent, which the Manager would otherwise not hear at all (the helper's own word is the only other thing it hears).
        if let Some(was) = was {
            self.tell_ending(&pane, was, ends::Ending::Closed, Instant::now());
        }
        if let Some(parent_id) = pane.parent()
            && let Some(parent) = self.pane(parent_id)
        {
            let mut parent_inner = lock(&parent.inner);
            let done_note = SubagentNote {
                id: format!("pane-{id}"),
                name: None,
                task: None,
                activity: None,
                done: true,
            };
            self.apply_helper(&parent, &mut parent_inner, &done_note);
            self.refresh_parent_subagent_status(&parent, &mut parent_inner);
        }
        // A pane that is closed on purpose leaves no history on disk for anyone to come back to.
        if self.standalone {
            scrollsave::remove(&config::data_dir(), id);
        }
        // Nor does it leave its tape: the folder goes with the pane's lock let go of, and a segment that is being written meanwhile removes its own file.
        let tape_folder = lock(&pane.inner).tape.close();
        if let Some(folder) = tape_folder {
            let _ = std::fs::remove_dir_all(folder);
        }
        let running = pane.pid != 0 && lock(&pane.inner).exited.is_none();
        if running {
            // What a Thread's agent started in groups of its own is read before the hang-up: its end leaves them with nobody to find them by.
            let commands = pane.commands_of_thread();
            pty::hang_up(&pane.master, pane.pid);
            let until = Instant::now() + Duration::from_secs(2);
            let waited_for = pane.clone();
            let for_commands = commands.clone();
            let ending = threads::named(format!("pane {id} ends")).spawn(move || {
                // A program that ignores the hang-up gets a moment, and then
                // no choice.
                let ended = (0..40).any(|_| {
                    std::thread::sleep(Duration::from_millis(50));
                    lock(&waited_for.inner).exited.is_some()
                });
                if !ended {
                    pty::kill(&waited_for.master, waited_for.pid);
                }
                // The shell of a pane ends at the hang-up while the program that it ran is still ending what it started, and a program that was killed ended nothing:
                // what is left of the Thread's commands when the moment is over is ended.
                crate::acp::command_groups::end_by(&for_commands, until);
            });
            // Out of threads: no moment is given, and the program that was told to hang up is ended now.
            if ending.is_err() {
                pty::kill(&pane.master, pane.pid);
                crate::acp::command_groups::end(&commands);
            }
        }
        true
    }

    /// Ends `pane` in place without ending the panes it started, moving its children, its parent link, its manager mark and
    /// its feed to `into` when given.
    fn replace_pane_on_server(&self, pane: u32, into: Option<u32>) -> bool {
        let old = self.pane(pane);
        let was_manager = old.as_ref().is_some_and(|p| p.is_manager());
        let old_parent = old.as_ref().and_then(|p| p.parent());
        let old_wake_mode = old.as_ref().map_or(wire::WakeMode::End, |p| p.wake_mode());
        // What the old pane took the place of, and the old pane: the new pane is told to have taken all of them (`PaneInfo::replaced`).
        let took_over: Vec<u32> = old.as_ref().map(|p| lock(&p.replaced).clone()).unwrap_or_default().into_iter().chain([pane]).collect();
        if let Some(old_pane) = &old {
            *lock(&old_pane.parent_pane) = None;
        }
        let saved_feed = into.and_then(|_| lock(&self.feeds).remove(&pane));
        let saved_reports = into.and_then(|_| lock(&self.parent_reports).remove(&pane));
        let mut children = Vec::new();
        if let Some(new_id) = into.filter(|&new_id| new_id != pane) {
            for other in lock(&self.panes).values() {
                if other.id != pane && other.id != new_id && other.parent() == Some(pane) {
                    *lock(&other.parent_pane) = Some(new_id);
                    children.push(other.id);
                }
            }
            children.sort_unstable();
            for group in lock(&self.tabs).iter_mut() {
                for slot in &mut group.panes {
                    if *slot == pane {
                        *slot = new_id;
                    }
                }
            }
            if let Some(ring) = saved_feed {
                lock(&self.feeds).insert(new_id, ring);
            }
            if let Some(reports) = saved_reports {
                lock(&self.parent_reports).insert(new_id, reports);
            }
            if let Some(new_pane) = self.pane(new_id) {
                if let Some(parent) = old_parent.filter(|&p| p != new_id) {
                    *lock(&new_pane.parent_pane) = Some(parent);
                }
                if was_manager {
                    new_pane.manager.store(true, Ordering::Release);
                }
                new_pane.wake_mode.store(old_wake_mode.as_u8(), Ordering::Release);
                new_pane.took_the_place_of(&took_over);
            } else if was_manager || old_parent.is_some() {
                lock(&self.pending_replacements).insert(
                    new_id,
                    PendingReplacement {
                        parent_pane: old_parent.filter(|&p| p != new_id),
                        manager: was_manager,
                        wake_mode: old_wake_mode,
                        replaced: took_over,
                    },
                );
            }
        }
        // What it started and what it was is the new pane's: the entry goes on, it is not a helper that was closed.
        if let Some(new_id) = into.filter(|&new_id| new_id != pane) {
            self.lineage_moved(pane, new_id);
        }
        let closed = self.close_pane(pane, false);
        if let Some(new_id) = into.filter(|&new_id| new_id != pane) {
            for child in children {
                self.tell_everyone(&Reply::Parent { pane: child, parent: Some(new_id) });
            }
            if let Some(parent) = old_parent.filter(|&p| p != new_id) {
                self.tell_everyone(&Reply::Parent { pane: new_id, parent: Some(parent) });
            }
            if was_manager {
                self.tell_everyone(&Reply::Manager { pane: new_id, on: true });
            }
        }
        if closed {
            self.tell_everyone(&Reply::Gone { pane });
        }
        closed
    }

    /// Ends a pane and all descendant panes in its subtree cleanly (children first, then parent).
    /// Returns the list of closed pane IDs.
    fn close_subtree(&self, root: u32) -> Vec<u32> {
        let mut ids = self.subtree_ids(root);
        // Close descendants bottom-up before closing the parent.
        ids.reverse();
        let mut closed = Vec::new();
        for id in ids {
            // Only the pane that was asked to close has a Manager that stays: the others go with it and have nobody to be told to.
            if self.close_pane(id, id == root) {
                closed.push(id);
            }
        }
        closed
    }

    /// Builds the diagnostic `PaneExplain` signals for one pane or all panes (`target == None`).
    fn explain(&self, target: Option<u32>) -> Result<Vec<wire::PaneExplain>, String> {
        let panes: Vec<Arc<Pane>> = {
            let guard = lock(&self.panes);
            match target {
                Some(id) => {
                    let pane = guard.get(&id).cloned().ok_or_else(|| "no such pane".to_string())?;
                    vec![pane]
                }
                None => {
                    let mut all: Vec<Arc<Pane>> = guard.values().cloned().collect();
                    all.sort_by_key(|p| p.id);
                    all
                }
            }
        };
        Ok(self.explain_panes(panes))
    }

    /// The panes among `ids` that there are, explained, the others left out: what a poll of `cursio wait` on several panes asks for. A pane that is gone is no row, as it is none of the whole list's.
    fn explain_among(&self, ids: &[u32]) -> Vec<wire::PaneExplain> {
        let mut panes: Vec<Arc<Pane>> = {
            let guard = lock(&self.panes);
            ids.iter().filter_map(|id| guard.get(id).cloned()).collect()
        };
        panes.sort_by_key(|p| p.id);
        panes.dedup_by_key(|p| p.id);
        self.explain_panes(panes)
    }

    /// How many panes `explain` has looked into so far (a test counts the cost of a poll by it).
    #[cfg(any(test, test_support))]
    pub fn explained_so_far(&self) -> u64 {
        self.explained.load(Ordering::Relaxed)
    }

    /// The diagnostic signals of each of `panes`, in the order given.
    fn explain_panes(&self, panes: Vec<Arc<Pane>>) -> Vec<wire::PaneExplain> {
        #[cfg(any(test, test_support))]
        self.explained.fetch_add(panes.len() as u64, Ordering::Relaxed);
        let relations: Vec<(u32, Option<u32>)> = lock(&self.panes)
            .values()
            .map(|p| (p.id, p.parent()))
            .collect();
        let mut out = Vec::with_capacity(panes.len());
        for pane in panes {
            let inner = lock(&pane.inner);
            let mut child_panes: Vec<u32> = relations
                .iter()
                .filter_map(|&(cid, parent)| (parent == Some(pane.id) && cid != pane.id).then_some(cid))
                .collect();
            child_panes.sort_unstable();
            // A helper that is gone with no status left (its shell is back, or the program of its line is over before it said a word) is `Done` as the cap
            // reads it (`agent_state`). The screen alone cannot say so: a prompt that a theme draws (`➜  proj git:(main) ✗`) is no prompt to `screen_prompt_match`, and
            // a `cursio wait` on such a pane never returned, while the Manager's wake for its end was held back because the Manager was waiting (`hand_ending_to`).
            let gone = inner.status.is_none() && inner.agent_state() == Some(AgentState::Done);
            let state = inner.status.as_ref().map(|s| s.state).or(gone.then_some(AgentState::Done));
            let message = inner.status.as_ref().and_then(|s| s.message.clone()).or_else(|| gone.then(|| "its program ended and its shell is back".to_string()));
            let last_hook_event = inner.status.as_ref().map(|status| {
                let src = inner.last_status_source.unwrap_or("SetStatus");
                format!("{src}:{:?}", status.state)
            });
            let last_hook_age_secs = inner.last_status_at.map(|at| at.elapsed().as_secs_f64());
            let marked = snapshot::text_marked(&inner.term, 0);
            let screen = snapshot::text(&inner.term, 0);
            let silence = inner.silence();
            let screen_prompt_match = prompt::screen_prompt_match(&marked, &screen, usize::from(inner.size.cols), silence);
            let active_turn = inner
                .status
                .as_ref()
                .and_then(|s| s.task.clone().or_else(|| s.activity.clone()))
                .or_else(|| {
                    (pane.chat.is_some()
                        && !inner.chat_over
                        && inner.status.as_ref().is_some_and(|s| s.state == AgentState::Working))
                    .then(|| "acp:turn".to_string())
                });
            let active_ask = inner
                .ask
                .as_ref()
                .map(|a| a.question.clone())
                .or_else(|| crate::asked::subagent_ask_for(pane.id))
                .or_else(|| {
                    if inner.status.as_ref().is_some_and(|s| s.state == AgentState::Waiting) {
                        inner
                            .status
                            .as_ref()
                            .and_then(|s| s.message.clone())
                            .or_else(|| menu::find(&marked).and_then(|m| m.question))
                    } else {
                        None
                    }
                });
            let silence_secs = silence.as_secs_f64();
            // A Thread that is up or on its way up says the stage it is in, and since when (fix209); its notes are read once the lock is let go.
            let thread_heard = (pane.chat.is_some() && !inner.chat_over).then_some(inner.thread_heard);
            drop(inner);
            let thread_stage = thread_heard.and_then(|heard| stage::of(pane.id, heard, crate::switch_timeline::unix_ms()));
            let child_pids = if pane.pid != 0 {
                procinfo::child_tree(pane.pid as i32)
            } else {
                Vec::new()
            };
            let info = pane.info();
            out.push(wire::PaneExplain {
                pane: pane.id,
                name: info.name,
                parent_pane: pane.parent(),
                child_panes,
                process: info.process,
                pid: pane.pid,
                child_pids,
                exited: info.exited,
                state,
                message,
                last_hook_event,
                last_hook_age_secs,
                screen_prompt_match,
                active_turn,
                active_ask,
                silence_secs,
                thread_stage: thread_stage.map(|(stage, _)| stage.word().to_string()),
                thread_stage_secs: thread_stage.map(|(_, secs)| secs),
            });
        }
        out
    }

    /// Atomically flushes all pane scrollbacks and the server's session state snapshot (`session.json`)
    /// to `state_dir` via temporary `.part` files, `sync_all` (`fsync`), and `rename`.
    pub fn flush_all_atomic(&self, state_dir: &std::path::Path) -> std::io::Result<()> {
        let _ = self.lineage_flush();
        let _ = self.notes_flush();
        let _ = self.workflows_flush();
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let lines = config::Config::load().0.terminal.scrollback_saved;
        if lines > 0 {
            for pane in &panes {
                save_pane_in(state_dir, pane, lines, None, true);
            }
        }
        let mut records = Vec::with_capacity(panes.len());
        for pane in &panes {
            let info = pane.info();
            records.push(serde_json::json!({
                "pane": info.id,
                "parent_pane": pane.parent(),
                "name": info.name,
                "process": info.process,
                "cwd": info.cwd,
                "cols": info.cols,
                "rows": info.rows,
                "exited": info.exited,
                "state": info.status.as_ref().map(|s| s.state.word()),
            }));
        }
        records.sort_by_key(|v| v["pane"].as_u64().unwrap_or(0));
        let payload = serde_json::json!({
            "server_id": self.id,
            "saved_at": scrollsave::now(),
            "panes": records,
        });
        let bytes = serde_json::to_vec_pretty(&payload).unwrap_or_default();
        scrollsave::write_atomic_file(&state_dir.join("session.json"), &bytes, 0o600)
    }

    /// Ends every program and, for the standalone server, the process. It waits for nothing for ever (`server_hard_end.rs`): the programs are told in three words (the hang-up, the request to end, the kill), what is
    /// written first and what is read of the Threads have a time each, and the standalone server is gone `SHUTDOWN_CEILING` after it was asked whatever has stalled.
    fn shutdown(self: &Arc<Self>) {
        // A second ask finds the first at it and waits for it: the panes it would find are already taken, and it would end the process under the first.
        if !hard_end::take_the_end(&self.ending) {
            return;
        }
        let _ceiling = self.standalone.then(|| hard_end::Ceiling::start(hard_end::SHUTDOWN_CEILING, || hard_end::end_this_process()));
        let server = self.clone();
        let written = hard_end::within(hard_end::SAVE_WITHIN, move || {
            if let Some(handle) = lock(&server.plugins).take() {
                handle.shutdown();
            }
            // The helpers that work as the server goes are lost with it, and the programs that are hung up next do not say otherwise.
            server.lineage_shutdown();
            server.workflows_shutdown();
            if server.standalone {
                let _ = server.flush_all_atomic(&config::data_dir());
                pane_tape::sweep(&config::data_dir());
            }
        });
        if written.is_none() {
            eprintln!("cursio: what the server keeps was not all written in {} s: its programs are ended without waiting for it", hard_end::SAVE_WITHIN.as_secs());
        }
        let panes: Vec<Arc<Pane>> = lock(&self.panes).drain().map(|(_, pane)| pane).collect();
        // What each Thread's agent started in groups of its own is read before the hang-up, while the agent is there to read it from.
        let threads: Vec<Arc<Pane>> = panes.iter().filter(|pane| !hard_end::program_is_over(pane)).cloned().collect();
        let commands = hard_end::within(hard_end::LOOK_WITHIN, move || threads.iter().flat_map(|pane| pane.commands_of_thread()).collect::<Vec<_>>()).unwrap_or_default();
        let until = Instant::now() + PROGRAMS_END_WITHIN;
        let left = hard_end::end_programs(
            &panes,
            |pane, word| match word {
                hard_end::Word::HangUp => pty::hang_up(&pane.master, pane.pid),
                hard_end::Word::Terminate => pty::terminate(&pane.master, pane.pid),
                hard_end::Word::Kill => pty::kill(&pane.master, pane.pid),
            },
            |pane| hard_end::program_is_over(pane),
            hard_end::GRACES,
        );
        if left > 0 {
            eprintln!("cursio: {left} programs were still there after the kill: the server goes without them");
        }
        // The shells end at the hang-up while the programs that they ran are still ending what they started: what is left of the Threads' commands when the moment that
        // a hang-up is given is over is ended, before the server goes (`close_pane`).
        crate::acp::command_groups::end_by(&commands, until);
        self.ending.store(hard_end::ENDED, Ordering::Release);
        if self.standalone {
            let _ = std::fs::remove_file(config::socket_path());
            // The pid file goes with the key file, as it does where the server ends itself for having nothing left to keep (`run_daemon`): a
            // pid that is left names a process that is gone, or one that took its number, and `cursio doctor` would show it as the server.
            #[cfg(windows)]
            let _ = std::fs::remove_file(config::data_dir().join(PID_FILE));
            std::process::exit(0);
        }
    }

    // ---- what is asked of a pane from outside ------------------------------

    /// Tells every window that is connected, whether or not it looks at the
    /// pane the news is about.
    fn tell_everyone(&self, reply: &Reply) {
        let frame = Arc::new(wire::control(reply));
        // The list is copied in a statement of its own: the guard of a `for`'s head is held as long as the loop is, and `send` waits for a window that is behind.
        let windows = lock(&self.clients).clone();
        for client in windows {
            client.send(frame.clone());
        }
    }

    // ---- agents that run outside Cursio -------------------------------------

    /// Whether the setting `[rail] outside` lets them be taken in. It is read from the file, a few times a minute at
    /// most: the server may be on a computer whose window is somewhere else.
    fn outside_wanted(&self) -> bool {
        let mut state = lock(&self.outside);
        if let Some((at, wanted)) = state.wanted
            && at.elapsed() < WANTED_FOR
        {
            return wanted;
        }
        let wanted = config::Config::load().0.rail.outside;
        state.wanted = Some((Instant::now(), wanted));
        wanted
    }

    /// An agent that is in no pane of Cursio said how it is.
    fn said_outside(self: &Arc<Self>, word: outside::Word) {
        if !self.outside_wanted() {
            return;
        }
        let (changed, sweep) = {
            let mut state = lock(&self.outside);
            state.serial += 1;
            let serial = state.serial;
            let changed = state.table.tell(Instant::now(), serial, word);
            let sweep = !state.table.is_empty() && !state.sweeping;
            state.sweeping |= sweep;
            (changed, sweep)
        };
        if sweep {
            self.sweep_outside();
        }
        if changed {
            self.outside_changed();
        }
    }

    /// The table changed: the windows are told of it a moment from now, once for all that changed by then.
    fn outside_changed(self: &Arc<Self>) {
        {
            let mut state = lock(&self.outside);
            if state.telling {
                return;
            }
            state.telling = true;
        }
        let server = self.clone();
        let spawned = std::thread::Builder::new().name("elsewhere tells".into()).spawn(move || {
            std::thread::sleep(TELL_AFTER);
            server.tell_outside();
        });
        if spawned.is_err() {
            self.tell_outside();
        }
    }

    /// Tells the windows that want to hear of it what the agents outside are, all of them.
    fn tell_outside(&self) {
        let list = {
            let mut state = lock(&self.outside);
            state.telling = false;
            state.table.list(Instant::now())
        };
        let frame = Arc::new(wire::control(&Reply::Elsewhere(list)));
        let windows = lock(&self.clients).clone();
        for client in windows {
            if client.outside {
                client.send(frame.clone());
            }
        }
    }

    /// Looks after the table once a minute, for as long as it has anything in it and not a moment longer: an agent
    /// that is killed says nothing, and is found out by its process being gone.
    fn sweep_outside(self: &Arc<Self>) {
        let server = self.clone();
        let spawned = std::thread::Builder::new().name("elsewhere sweeps".into()).spawn(move || {
            loop {
                let every = lock(&server.outside).table.rules().every;
                std::thread::sleep(every);
                let (changed, empty) = {
                    let mut state = lock(&server.outside);
                    let changed = state.table.sweep(Instant::now(), outside::is_alive);
                    let empty = state.table.is_empty();
                    state.sweeping = !empty;
                    (changed, empty)
                };
                if changed {
                    server.outside_changed();
                }
                if empty {
                    break;
                }
            }
        });
        if spawned.is_err() {
            lock(&self.outside).sweeping = false;
        }
    }

    /// Whether the pane is there and its program has not ended: what an `--idem` key must name to be answered with that pane (`launch`), and
    /// the view that `prune_tabs` takes of the panes of a tab.
    fn is_running(&self, pane: u32) -> bool {
        self.pane(pane).is_some_and(|pane| lock(&pane.inner).exited.is_none())
    }

    /// Whether a pane that is still running already has this name.
    fn name_taken(&self, name: &str, except: Option<u32>) -> bool {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        panes.iter().any(|pane| {
            let inner = lock(&pane.inner);
            Some(pane.id) != except
                && inner.exited.is_none()
                && inner.name.as_deref().is_some_and(|other| other.eq_ignore_ascii_case(name))
        })
    }

    /// Starts a pane for something that has no window: `cursio spawn`, an automation.
    fn launch(self: &Arc<Self>, launch: Launch) -> Result<u32, String> {
        self.launch_with(launch, |spec, name| self.start(None, spec, name))
    }

    /// `launch`, with the start of the pane given (a test starts a pane that has no terminal).
    fn launch_with(
        self: &Arc<Self>,
        launch: Launch,
        starter: impl FnOnce(&Spawn, Option<String>) -> Result<(), String>,
    ) -> Result<u32, String> {
        let id = self.launch_unannounced(launch, starter)?;
        if let Some(pane) = self.pane(id) {
            self.tell_everyone(&Reply::Appeared(pane.info()));
        }
        Ok(id)
    }

    /// `launch_with` without telling the windows: the pane is made and the caller says where it appears. A split that a command line asked for (`Server::arrange`) tells the window that has the room
    /// where to put the pane, and the other windows as any pane is told.
    fn launch_unannounced(
        self: &Arc<Self>,
        launch: Launch,
        starter: impl FnOnce(&Spawn, Option<String>) -> Result<(), String>,
    ) -> Result<u32, String> {
        // Held while the name is chosen and the pane is made, and let go of before the pane is told to the windows (see `open_tab_with`).
        let naming = lock(&self.naming);
        let idem_key = launch.idem.as_deref().map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
        if let Some(ref key) = idem_key {
            let outcome = check_idem_table(&mut lock(&self.idem), launch.parent_pane, key, launch.input.as_deref(), Instant::now());
            match outcome {
                IdemOutcome::Replay(pane) if self.is_running(pane) => return Ok(pane),
                // The pane that the key names was closed, or its program has ended (fix92, t4): the key is free again and the start goes on to
                // make a new helper, which the table holds once it has started. A tab's key is looked at in the same way (`tab_opened_for`).
                IdemOutcome::Replay(_) | IdemOutcome::Fresh => {}
                IdemOutcome::Mismatch(err) => return Err(err),
            }
        }
        self.check_caps(launch.parent_pane)?;
        // A folder that is not there is refused, not started in the folder of the server (b436): the start is the person's word.
        if let Some(cwd) = launch.cwd.as_deref() {
            crate::start_folder::check(cwd)?;
        }
        let name = match launch.name.as_deref().map(wire::tidy_name) {
            Some(None) => return Err("that is not a name".into()),
            Some(Some(name)) => {
                if self.name_taken(&name, None) {
                    return Err(format!("a pane is already called {name}"));
                }
                Some(name)
            }
            None => None,
        };
        let id = self.launched.fetch_add(1, Ordering::Relaxed);
        // The agents the config names are started as a terminal that speaks the Tern Surface Protocol here as in a window.
        let tsp = crate::tsp::wanted(&config::Config::load().0.tsp_agents, launch.input.as_deref());
        let input_for_idem = launch.input.clone();
        let spec = Spawn {
            pane: id,
            cols: UNSEEN_SIZE.cols,
            rows: UNSEEN_SIZE.rows,
            cell_w: UNSEEN_SIZE.cell_w,
            cell_h: UNSEEN_SIZE.cell_h,
            // `~` is this computer's home: whoever asked may be on another
            // computer, which has a home of its own.
            cwd: launch.cwd.map(|cwd| crate::worktree::expand(&cwd, procinfo::home().as_deref())),
            input: launch.input,
            scrollback: 10_000,
            history_at_once: true,
            shell_integration: crate::config::Config::load().0.terminal.shell_integration,
            tsp,
            revive: None,
            parent_pane: launch.parent_pane,
            program: None,
        };
        starter(&spec, name)?;
        self.lineage_took_way(launch.parent_pane, input_for_idem.as_deref());
        if let Some(key) = idem_key {
            lock(&self.idem).insert(
                (launch.parent_pane, key),
                IdemEntry { pane: id, input: input_for_idem, at: Instant::now() },
            );
        }
        drop(naming);
        Ok(id)
    }

    /// Starts several panes at once as one tab (`Request::OpenTab`), remembering the group until its last pane ends.
    fn open_tab(self: &Arc<Self>, spec: wire::TabSpec) -> Result<Reply, String> {
        let cfg = config::Config::load().0;
        let me = self.clone();
        self.open_tab_with(spec, &cfg, |spawn_spec, name| {
            me.start_with_caps(None, spawn_spec, name, false)
        })
    }

    /// `open_tab`, with the start of each pane given (a test starts panes that have no terminal). A tab is made whole or not at all: the folders and the names of its panes are all looked at before the first
    /// pane starts, and when a start fails the panes that did start are taken back.
    pub fn open_tab_with(
        self: &Arc<Self>,
        spec: wire::TabSpec,
        config: &config::Config,
        mut starter: impl FnMut(&Spawn, Option<String>) -> Result<(), String>,
    ) -> Result<Reply, String> {
        // Held while the names and the panes of the tab are made, and let go of before any window is told: a window that takes nothing is waited for (`Client::send`, `LAG_PATIENCE`), and every other
        // start of a pane and every other tab waits for this lock for as long.
        let naming = lock(&self.naming);
        self.prune_tabs();
        if spec.panes.is_empty() {
            return Err("tab new wants at least one command".into());
        }
        let parent_pane = spec.panes.iter().find_map(|p| p.parent_pane);
        let idem_key = spec
            .idem
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(|k| format!("tab:{k}"));
        let idem_sig = spec
            .panes
            .iter()
            .map(|p| p.input.as_deref().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\0");
        if let Some(ref key) = idem_key {
            let mut table = lock(&self.idem);
            match check_idem_table(&mut table, parent_pane, key, Some(&idem_sig), Instant::now()) {
                IdemOutcome::Replay(tab_id) => {
                    drop(table);
                    if let Some(reply) = self.tab_opened_for(tab_id) {
                        return Ok(reply);
                    }
                }
                IdemOutcome::Mismatch(err) => {
                    return Err(err.replace("idempotence key `tab:", "idempotence key `"));
                }
                IdemOutcome::Fresh => {}
            }
        }
        let max_panes = config.orchestration.max_tab_panes as usize;
        if spec.panes.len() > max_panes {
            let message = too_many_tab_panes_refusal(config.orchestration.max_tab_panes, spec.panes.len());
            drop(naming);
            if let Some(parent) = parent_pane {
                self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
            }
            return Err(message);
        }
        if let Some(parent) = parent_pane {
            let relations = self.relations(config);
            if !config.orchestration.enabled {
                let message = orchestration_off_refusal();
                drop(naming);
                self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
                return Err(message);
            }
            let child_depth = spawn_depth_from(&relations, parent);
            if child_depth > config.orchestration.max_depth {
                let parent_depth = agent_depth_of(&relations, parent);
                let message = too_deep_refusal(parent, parent_depth, config.orchestration.max_depth);
                drop(naming);
                self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
                return Err(message);
            }
        }
        let layout = match spec.layout.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => "top".to_string(),
            Some(raw) => {
                let lower = raw.to_lowercase();
                if !crate::layout::valid_preset(&lower) {
                    return Err(format!("{raw} is not a tab layout (expected top, row, col, or grid)"));
                }
                lower
            }
        };
        let tab_name = match spec.name.as_deref().map(wire::tidy_name) {
            Some(None) => return Err("that is not a name".into()),
            Some(Some(name)) => {
                if self.name_taken(&name, None) {
                    return Err(format!("a pane is already called {name}"));
                }
                Some(name)
            }
            None => None,
        };
        // Every pane's folder is looked at before the first pane starts: a tab is made whole or not at all (b436).
        for launch in &spec.panes {
            if let Some(cwd) = launch.cwd.as_deref() {
                crate::start_folder::check(cwd)?;
            }
        }
        // Every pane's name is looked at the same way, before the first pane starts (b4539): one that is a number or blanks, one that a pane has, and one that two panes of the tab ask between them (the
        // case of a letter is no difference, as `name_taken` takes it). The words are those of a name that is refused when its pane starts; a name that was asked late in a tab was refused only after the
        // panes before it were running. The lock of the names is held, so no pane takes a name between this look and the starts.
        let mut pane_names: Vec<Option<String>> = Vec::with_capacity(spec.panes.len());
        for launch in &spec.panes {
            let name = match launch.name.as_deref().map(wire::tidy_name) {
                Some(None) => return Err("that is not a name".into()),
                Some(Some(name)) => {
                    if self.name_taken(&name, None) || pane_names.iter().flatten().any(|asked| asked.eq_ignore_ascii_case(&name)) {
                        return Err(format!("a pane is already called {name}"));
                    }
                    Some(name)
                }
                None => None,
            };
            pane_names.push(name);
        }
        let tab_id = self.next_tab.fetch_add(1, Ordering::Relaxed);
        let mut pane_ids = Vec::with_capacity(spec.panes.len());
        for (launch, pane_name) in spec.panes.into_iter().zip(pane_names) {
            let id = self.launched.fetch_add(1, Ordering::Relaxed);
            let tsp = crate::tsp::wanted(&config.tsp_agents, launch.input.as_deref());
            let spawn_spec = Spawn {
                pane: id,
                cols: UNSEEN_SIZE.cols,
                rows: UNSEEN_SIZE.rows,
                cell_w: UNSEEN_SIZE.cell_w,
                cell_h: UNSEEN_SIZE.cell_h,
                cwd: launch.cwd.map(|cwd| crate::worktree::expand(&cwd, procinfo::home().as_deref())),
                input: launch.input,
                scrollback: 10_000,
                history_at_once: true,
                shell_integration: config.terminal.shell_integration,
                tsp,
                revive: None,
                parent_pane: launch.parent_pane.or(parent_pane),
                program: None,
            };
            if let Err(why) = starter(&spawn_spec, pane_name) {
                // A tab is made whole or not at all (b4539): the panes of it that did start are taken back, the newest first as a person would close them, and once the lock of the names is let go of
                // the windows are told that each is gone, as they are told of a pane that was closed. The pane whose start failed has taken itself back (`undo_start`) or was never made.
                let mut gone = Vec::with_capacity(pane_ids.len());
                for &started in pane_ids.iter().rev() {
                    if self.close_pane(started, false) {
                        gone.push(started);
                    }
                }
                drop(naming);
                for pane in gone {
                    self.tell_everyone(&Reply::Gone { pane });
                }
                return Err(why);
            }
            pane_ids.push(id);
        }
        lock(&self.tabs).push(TabGroup {
            id: tab_id,
            name: tab_name,
            layout,
            ratio: spec.ratio,
            panes: pane_ids,
            focus: spec.focus,
        });
        if let Some(key) = idem_key {
            lock(&self.idem).insert(
                (parent_pane, key),
                IdemEntry { pane: tab_id, input: Some(idem_sig), at: Instant::now() },
            );
        }
        let reply = self.tab_opened_for(tab_id).ok_or_else(|| "the tab has no panes".to_string())?;
        drop(naming);
        self.tell_everyone(&reply);
        // A script that listens is told that the tab opened, with the pane that stands first in it.
        if let Reply::TabOpened { tab, panes, .. } = &reply
            && let Some(first) = panes.first()
        {
            self.tab_opened(*tab, first.id);
        }
        Ok(reply)
    }

    /// Marks the agent in a pane as a manager, or takes the mark away. The mark is the person's word and changes nothing about the pane;
    /// every window is told, so that all of them show it.
    fn set_manager(&self, id: u32, on: bool) -> Result<(), String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        if pane.manager.swap(on, Ordering::AcqRel) != on {
            self.tell_everyone(&Reply::Manager { pane: id, on });
            self.lineage_marked(&pane, on);
            self.pane_news(wire::EventKind::Manager, &pane);
        }
        Ok(())
    }

    /// Says when the helper in `id` wakes the pane that started it (`Request::WakeMode`). A pane that no pane started wakes nobody, and is refused in words: the mode
    /// would be kept for a parent that it never has, and a person who typed `--notify` in a shell would think it held. It lowers what a Manager hears and never raises it.
    fn set_wake_mode(&self, id: u32, mode: wire::WakeMode) -> Result<(), String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        if pane.parent().is_none() {
            return Err("no pane started that one, so it wakes none".into());
        }
        if pane.wake_mode.swap(mode.as_u8(), Ordering::AcqRel) != mode.as_u8() {
            // The windows that look at the pane say it on its row: the same news as every other word of a pane that a card shows.
            let mut inner = lock(&pane.inner);
            let reply = pane.info_reply(&inner);
            inner.broadcast_reply(&reply);
        }
        Ok(())
    }

    /// Marks a pane as parked, or takes the mark away (`Request::Park`). It changes nothing about the pane but what its info says.
    fn set_parked(&self, id: u32, on: bool) -> Result<(), String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        pane.parked.store(on, Ordering::Release);
        Ok(())
    }

    /// Marks a pane as floating over its tab in a window, or takes the mark away (`Request::Float`). It changes nothing about the pane but what
    /// its info says (`PaneInfo::floating`): the picture in picture is the window's, and a second window draws it from the saved layout.
    fn set_floating(&self, id: u32, on: bool) -> Result<(), String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        pane.floating.store(on, Ordering::Release);
        Ok(())
    }

    /// Puts the pane `id` under the pane `parent` as if `parent` had started it (`Request::Adopt`): the guards are `check_adoption`'s,
    /// by the caps in `orchestration`. Every window is told who the parent is now, and from here on the pane's turns are reported to
    /// `parent` as a started pane's are, and counted in its feed. A pane that is under `parent` already is no change.
    fn adopt(&self, id: u32, parent: u32, config: &config::Config) -> Result<(), String> {
        let _one_at_a_time = lock(&self.adopting);
        let pane = self.pane(id).ok_or("no such pane")?;
        self.pane(parent).ok_or("no such pane")?;
        check_adoption(&config.orchestration, &self.relations(config), id, parent)?;
        if pane.parent() == Some(parent) {
            return Ok(());
        }
        // The manager it leaves keeps no word of it: the last of them (a "waiting for you") would stand as the pane's state in a feed that
        // can no longer answer it, and what the pane says after goes to its new parent.
        if let Some(old) = pane.parent()
            && let Some(ring) = lock(&self.feeds).get_mut(&old)
        {
            ring.forget(id);
        }
        *lock(&pane.parent_pane) = Some(parent);
        self.tell_everyone(&Reply::Parent { pane: id, parent: Some(parent) });
        self.lineage_adopted(&pane, parent);
        self.pane_news(wire::EventKind::Parent, &pane);
        Ok(())
    }

    /// What the panes that `pane` started did lately, newest first.
    fn feed_of(&self, pane: u32) -> Vec<wire::FeedEvent> {
        lock(&self.feeds).get(&pane).map(|ring| ring.events(Instant::now())).unwrap_or_default()
    }

    /// Keeps what happened to the pane `child` in the feed of `parent`, and, when `parent` is marked as a manager, tells the windows that
    /// asked for a feed the new line. Nothing is told for what is no news (the same word twice).
    fn note_feed(&self, parent: u32, child: u32, name: &str, kind: FeedKind, took: Option<Duration>, said: Option<&str>) {
        // A pane whose parent was closed has nobody to report to: no ring is made for a pane that is not there (it would never be freed).
        if self.pane(parent).is_none() {
            return;
        }
        let line = lock(&self.feeds).entry(parent).or_default().note(Instant::now(), child, name, kind, took, said);
        let Some(line) = line else { return };
        if self.pane(parent).is_some_and(|pane| pane.is_manager()) {
            // The notes of the Manager's Project keep what the feed loses with this server (`server_manager_notes`).
            self.notes_hear(parent, &line);
            let frame = Arc::new(wire::control(&Reply::Feed { pane: parent, events: vec![line] }));
            let windows = lock(&self.clients).clone();
            for client in windows {
                if client.feeds.load(Ordering::Acquire) {
                    client.send(frame.clone());
                }
            }
        }
    }

    /// What a child pane's state is, as the feed of its parent says it: a pane at work is no line, but it is no longer what it was, so
    /// that the next time it asks, fails or finishes is news. `took` is how long its turn has gone, and `said` what it asked or answered.
    fn feed_state(&self, parent: u32, child: u32, name: &str, state: AgentState, took: Duration, said: Option<&str>) {
        let kind = match state {
            AgentState::Working => {
                if self.pane(parent).is_some() {
                    lock(&self.feeds).entry(parent).or_default().working(child);
                }
                return;
            }
            AgentState::Waiting => FeedKind::Waiting,
            AgentState::Done => FeedKind::Finished,
            AgentState::Error => FeedKind::Failed,
        };
        self.note_feed(parent, child, name, kind, (kind == FeedKind::Finished).then_some(took), said);
    }

    /// What a pane shows, as plain text.
    fn read(&self, id: u32, lines: usize, marked: bool) -> Result<String, String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        let mut inner = lock(&pane.inner);
        inner.wake_for_read(lines);
        Ok(if marked { snapshot::text_marked(&inner.term, lines) } else { snapshot::text(&inner.term, lines) })
    }

    fn rename(&self, id: u32, name: Option<String>) -> Result<(), String> {
        let naming = lock(&self.naming);
        let name = match name.as_deref().map(wire::tidy_name) {
            Some(None) => return Err("that is not a name".into()),
            Some(Some(name)) => {
                if self.name_taken(&name, Some(id)) {
                    return Err(format!("a pane is already called {name}"));
                }
                Some(name)
            }
            None => None,
        };
        let pane = self.pane(id).ok_or("no such pane")?;
        lock(&pane.inner).name = name;
        // The windows are told with `naming` let go of: a window that takes nothing is waited for (`Client::send`, up to 10 s), and every start of a pane and every other name waits for `naming`
        // meanwhile. Two names that were told by two threads could reach the windows in the other order than they were given, so they are told one after the other, each as the pane has it then:
        // the last word that a window is told of a name is the pane's own.
        drop(naming);
        let _told = lock(&self.named);
        let name = lock(&pane.inner).name.clone();
        self.tell_everyone(&Reply::Named { pane: id, name });
        self.pane_news(wire::EventKind::Named, &pane);
        Ok(())
    }

    /// Presses keys in a pane one after another, as a person would: a menu
    /// that is read one key at a time would take them all at once for one.
    /// `done` is called after the last.
    fn press(
        &self,
        id: u32,
        keys: Vec<String>,
        done: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let Some(pane) = self.pane(id) else {
            return done(Err("no such pane".into()));
        };
        if lock(&pane.inner).exited.is_some() {
            return done(Err("the program in that pane has ended".into()));
        }
        Self::press_on(pane, keys, done);
    }

    /// `press` for a pane that is found and has not ended. It asks for none of the pane's locks (the thread that presses the keys does, one key after the other), so a thread that has the pane's
    /// lock in hand can call it, as it cannot ask for the lock that it holds (`flush_held_inputs_locked`).
    fn press_on(pane: Arc<Pane>, keys: Vec<String>, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let id = pane.id;
        if let Some(unknown) = keys.iter().find(|key| control::key_bytes(key, false).is_none()) {
            return done(Err(format!("{unknown} is not a key")));
        }
        // The call is answered by the thread that presses the keys when the last is pressed, and, where that thread cannot be made, here: a closure that a failed start takes with it answers nobody.
        let answer = threads::Answer::new(done);
        let pressing = answer.clone();
        let spawned = threads::named(format!("pane {id} keys")).spawn(move || {
            for (at, key) in keys.iter().enumerate() {
                if at > 0 {
                    std::thread::sleep(KEY_GAP);
                }
                let application = lock(&pane.inner)
                    .term
                    .mode()
                    .contains(alacritty_terminal::term::TermMode::APP_CURSOR);
                if let Some(bytes) = control::key_bytes(key, application) {
                    pane.write(bytes);
                }
            }
            pressing.give(Ok(()));
        });
        if let Err(error) = spawned {
            answer.give(Err(format!("the keys could not be pressed: {}", crate::io_words::why(&error))));
        }
    }

    /// Interrupts the active agent turn or question in `id` without ending the pane or its program,
    /// using the shared `control::interrupt_kind` rule (TSP `Cancel`, Thread `Input::Cancel`, or Terminal `Escape`).
    /// A Terminal agent whose card asks for more than one press (`InterruptKind::stop`: OpenCode only arms on the first Escape and stops
    /// on a second) is pressed once now and again later, each press a write of its own (`press_again`); the reply does not wait for them.
    pub fn interrupt(self: &Arc<Self>, id: u32) -> Result<control::InterruptKind, String> {
        let pane = self.pane(id).ok_or_else(|| "no such pane".to_string())?;
        let (kind, stop) = {
            let mut inner = lock(&pane.inner);
            if inner.exited.is_some() {
                return Err("the program in that pane has ended".into());
            }
            let tsp_active = inner.tsp.is_some() || inner.ask.is_some();
            let is_thread = pane.chat.is_some() && !inner.chat_over;
            let kind = control::interrupt_kind(tsp_active, is_thread);
            if kind == control::InterruptKind::Tsp
                && inner.ask.as_ref().is_some_and(|ask| ask.id.is_some())
            {
                inner.set_ask(pane.id, None);
            }
            let agent = inner.status.as_ref().and_then(|status| status.agent.as_deref());
            let stop = kind.stop(Some(inner.process.as_str()), agent);
            (kind, stop)
        };
        lock(&self.held_inputs).remove(&id);
        self.after_input(&pane);
        pane.write(kind.bytes());
        if stop.presses() > 1 {
            self.press_again(&pane, kind, stop);
        }
        Ok(kind)
    }

    /// The presses of a Stop after the first, for an agent whose card asks for more than one (`vendors::TerminalStop`): each is written
    /// `stop.gap()` after the one before it, as a write of its own (two Escape bytes in one write are one Alt+Esc to the program), from a
    /// thread that sleeps in between, so that neither the server nor the reply to the Stop waits. A pane whose program ended in the
    /// meantime, or that was closed, gets nothing more.
    fn press_again(self: &Arc<Self>, pane: &Arc<Pane>, kind: control::InterruptKind, stop: crate::vendors::TerminalStop) {
        let server = Arc::downgrade(self);
        let pane = pane.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("pane {} stop", pane.id))
            .spawn(move || {
                for _ in 1..stop.presses() {
                    std::thread::sleep(stop.gap());
                    let Some(server) = server.upgrade() else {
                        return;
                    };
                    let ended = lock(&pane.inner).exited.is_some();
                    if ended || server.pane(pane.id).is_none() {
                        return;
                    }
                    server.after_input(&pane);
                    pane.write(kind.bytes());
                }
            });
        let _ = spawned;
    }

    /// Says something to the program in a pane, as pasting it would. With
    /// `enter` the Return comes a moment later, and `done` is called once it
    /// is out: whoever asked then knows the program has it.
    fn say(
        &self,
        id: u32,
        text: &str,
        enter: bool,
        done: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let Some(pane) = self.pane(id) else {
            return done(Err("no such pane".into()));
        };
        let bracketed = {
            let inner = lock(&pane.inner);
            if inner.exited.is_some() {
                return done(Err("the program in that pane has ended".into()));
            }
            inner.term.mode().contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE)
        };
        self.say_on(&pane, bracketed, text, enter, done);
    }

    fn say_on(
        &self,
        pane: &Pane,
        bracketed: bool,
        text: &str,
        enter: bool,
        done: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let bytes = say_bytes(text, bracketed);
        pane.write(bytes);
        if !enter {
            return done(Ok(()));
        }
        let id = pane.id;
        let target = self.pane(id);
        let answer = threads::Answer::new(done);
        let returning = answer.clone();
        let spawned = threads::named(format!("pane {id} return")).spawn(move || {
            std::thread::sleep(SAY_DELAY);
            if let Some(target) = target {
                target.write(b"\r".to_vec());
            }
            returning.give(Ok(()));
        });
        // Out of threads: the paste is in, and the Return is not worth a wait: it is written at once, and whoever asked is told that it is out, as the thread would have told them.
        if spawned.is_err() {
            pane.write(b"\r".to_vec());
            answer.give(Ok(()));
        }
    }

    fn handle(self: &Arc<Self>, client: &Arc<Client>, request: Request) -> bool {
        // Input that is held to what the agent has said (`SayIf`, `KeysIf`) is the `Say` or `Keys` that it is to everything below (the power cap, the line that a plain shell is typed, the typing guard):
        // only the guard that decides whether it may be typed is told the status that it was written for, and it looks at it in the turn of the pane's lock in which it decides (`gate_input_checked`).
        // And the intent that it carries, if it does, which says which reply or press it is: carried out once for it, whatever came of the word back of the first time (`server_typed_once`).
        let (request, said_at, intent) = match request {
            Request::SayIf { pane, text, enter, said, from, force, intent } => {
                (Request::Say { pane, text, enter, from, when_idle: false, force }, Some(said), intent)
            }
            Request::KeysIf { pane, keys, said, from, force, intent } => {
                (Request::Keys { pane, keys, from, when_idle: false, force }, Some(said), intent)
            }
            other => (other, None, None),
        };
        // What an agent types into a plain shell in pieces is read as the line that the pieces make with the ones before them, and kept for the next only once it is let through
        // (`typed_line`).
        let mut typing = match self.typing_of(&request) {
            Ok(typing) => typing,
            Err(message) => {
                client.reply(&Reply::Error { pane: None, message });
                return true;
            }
        };
        let verdict = match (&typing, &request) {
            (Some(typing), Request::Say { from, .. } | Request::Keys { from, .. }) => {
                let line = Request::Say { pane: typing.pane, text: typing.text(), enter: false, from: *from, when_idle: false, force: false };
                self.check_power_floor(&line, typing.floor())
            }
            _ => self.check_power(&request),
        };
        // A helper that asks for more power than the agent that starts it has is refused whole, before anything is made (`power_cap`).
        if let Err(message) = verdict {
            // A start that a window has held apart is answered by its key, as everything of that start is (`server_place`).
            let reply = self.refusal_reply(client, &request, message);
            client.reply(&reply);
            return true;
        }
        match request {
            Request::Hello { .. } => {}
            Request::Outside { agent, key, state, message, task, activity, session, cwd, host, pid } => {
                self.said_outside(outside::Word { key, agent, host, cwd, state, message, task, activity, session, pid });
                client.reply(&Reply::Ok);
            }
            Request::Spawn(spec) => {
                if let Err(message) = self.spawn(client, &spec) {
                    client.reply(&Reply::Error {
                        pane: Some(spec.pane),
                        message,
                    });
                    // The window waits for output that will never come: say
                    // that the program is gone.
                    client.reply(&Reply::Exited {
                        pane: spec.pane,
                        code: 127,
                    });
                }
            }
            // A window that reads `Reply::Start` has its starts that carry a key and name a Manager made or held in a thread of the server's own and told by the key (`server_place`); any other start is answered here.
            Request::Launch(launch) => {
                if let Some(launch) = self.launch_apart(client, launch) {
                    match self.launch_held(client, launch) {
                        Ok(pane) => {
                            client.reply(&Reply::Launched { pane });
                        }
                        Err(message) => {
                            client.reply(&Reply::Error { pane: None, message });
                        }
                    }
                }
            }
            Request::Read { pane, lines, marked } => match self.read(pane, lines, marked) {
                Ok(text) => {
                    client.reply(&Reply::Text { pane, text });
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::ReadAt { pane, ago_ms } => match self.read_at(pane, ago_ms) {
                Ok(text) => {
                    client.reply(&Reply::Text { pane, text });
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::TapeAt { pane, ago_ms } => {
                client.reply(&self.tape_at(pane, ago_ms));
            }
            // The panes that a command line arranges are the windows' to arrange: the work is offered to them and what they said is the answer (`server_arrange`). It waits for a window, and nothing of the server is held while it does.
            Request::Arrange { what, from, agent } => {
                let reply = self.arrange(what, from, agent);
                client.reply(&reply);
            }
            Request::Arranges => self.arranges_declared(client),
            Request::ArrangesMore => self.arranges_more_declared(client),
            // A command line that reads `Reply::Queued` is held, not refused, when every place for helpers is taken (`server_place`).
            Request::Queues { patience_secs } => self.queues_declared(client, patience_secs),
            // A window that reads `Reply::Start` has the starts it keys held apart, so that its own connection is never held while one waits (`server_place`).
            Request::QueuesApart { patience_secs } => self.queues_apart_declared(client, patience_secs),
            Request::ArrangeDone { ticket, outcome } => self.arrange_done(client, ticket, outcome),
            // An agent's ask for an Automation is put to the person as a card and written when they say yes (`server_automation`); a person's own command is told that nothing was asked.
            Request::Automation { what, from, agent } => {
                let reply = self.automation_asked(what, from, agent);
                client.reply(&reply);
            }
            Request::Rename { pane, name } => match self.rename(pane, name) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::Say { pane, text, enter, from, when_idle, force } => {
                match self.gate_input_checked(
                    pane,
                    from,
                    when_idle,
                    force,
                    HeldInput::Say { text: text.clone(), enter },
                    Instant::now(),
                    said_at,
                ) {
                    InputDecision::Refuse(message) => {
                        client.reply(&Reply::Error { pane: Some(pane), message });
                    }
                    InputDecision::HoldUntilIdle => {
                        if let Some(typing) = typing.take() {
                            self.keep_typing(typing);
                        }
                        client.reply(&Reply::Ok);
                    }
                    InputDecision::Send => {
                        // Words of an intent are typed once for it and the count that they were written for, whatever came of the word back of the first time (`server_typed_once`): the same reply that
                        // is sent again, with its intent, is told `Ok`, as then, and not typed again. Another reply of the same words has another intent, and is typed.
                        let once = said_at.zip(intent);
                        if let Some((said, intent)) = once
                            && !self.claims_intent(pane, intent, said)
                        {
                            client.reply(&Reply::Ok);
                            return true;
                        }
                        let writing = typing.take().and_then(|typing| self.keep_typing(typing));
                        let client = client.clone();
                        let server = self.clone();
                        self.say(pane, &text, enter, move |result| {
                            drop(writing);
                            match result {
                                Ok(()) => client.reply(&Reply::Ok),
                                Err(message) => {
                                    // Nothing was typed: the same reply that is sent again is to be.
                                    if let Some((said, intent)) = once {
                                        server.gives_back_intent(pane, intent, said);
                                    }
                                    client.reply(&Reply::Error { pane: Some(pane), message })
                                }
                            };
                        });
                    }
                }
            }
            Request::Keys { pane, keys, from, when_idle, force } => {
                if keys.len() == 1 && keys[0].eq_ignore_ascii_case("interrupt") {
                    if from == Some(pane) {
                        client.reply(&Reply::Error {
                            pane: Some(pane),
                            message: own_pane_refusal(pane),
                        });
                    } else {
                        match self.interrupt(pane) {
                            Ok(_) => client.reply(&Reply::Ok),
                            Err(message) => client.reply(&Reply::Error { pane: Some(pane), message }),
                        };
                    }
                    return true;
                }
                if let Some(unknown) = keys.iter().find(|key| control::key_bytes(key, false).is_none()) {
                    client.reply(&Reply::Error {
                        pane: Some(pane),
                        message: format!("{unknown} is not a key"),
                    });
                    return true;
                }
                match self.gate_input_checked(
                    pane,
                    from,
                    when_idle,
                    force,
                    HeldInput::Keys { keys: keys.clone() },
                    Instant::now(),
                    said_at,
                ) {
                    InputDecision::Refuse(message) => {
                        client.reply(&Reply::Error { pane: Some(pane), message });
                    }
                    InputDecision::HoldUntilIdle => {
                        if let Some(typing) = typing.take() {
                            self.keep_typing(typing);
                        }
                        client.reply(&Reply::Ok);
                    }
                    InputDecision::Send => {
                        // The keys of an intent are pressed once for it and the count that they were picked at, as the words of a `Say` are typed: a press that is sent again with the intent that it had is told
                        // `Ok`, and not pressed a second time. A press with another intent, which is a press that the person made again, is pressed.
                        let once = said_at.zip(intent);
                        if let Some((said, intent)) = once
                            && !self.claims_intent(pane, intent, said)
                        {
                            client.reply(&Reply::Ok);
                            return true;
                        }
                        let writing = typing.take().and_then(|typing| self.keep_typing(typing));
                        let client = client.clone();
                        let server = self.clone();
                        if let Some(pane) = self.pane(pane) {
                            self.after_input(&pane);
                        }
                        self.press(pane, keys, move |result| {
                            drop(writing);
                            match result {
                                Ok(()) => client.reply(&Reply::Ok),
                                Err(message) => {
                                    // Nothing was pressed: the same press that is sent again is to be.
                                    if let Some((said, intent)) = once {
                                        server.gives_back_intent(pane, intent, said);
                                    }
                                    client.reply(&Reply::Error { pane: Some(pane), message })
                                }
                            };
                        });
                    }
                }
            }
            Request::Attach { pane, cols, rows, cell_w, cell_h } => {
                let size = (cols > 0 && rows > 0).then_some(Size { cols, rows, cell_w, cell_h });
                self.attach(client, pane, size);
            }
            Request::Detach { pane } => {
                if let Some(pane) = self.pane(pane) {
                    self.leave_pane(&pane, client.id);
                }
            }
            Request::Resize { pane, cols, rows, cell_w, cell_h } => {
                if let Some(pane) = self.pane(pane) {
                    let mut guard = lock(&pane.inner);
                    self.ask_size(&pane, &mut guard, client.id, Size { cols, rows, cell_w, cell_h }, false);
                }
            }
            Request::Close { pane } | Request::CloseSubtree { pane } => {
                let closed = self.close_subtree(pane);
                for gone in closed {
                    // The other windows that show it have nothing to show.
                    self.tell_everyone(&Reply::Gone { pane: gone });
                }
                // A window that closes a pane has no use for an answer; the
                // command line does.
                client.reply(&Reply::Ok);
            }
            Request::Explain { pane, waiting_from, waiting_on } => {
                let wait_control_only =
                    waiting_from.is_some() && (pane == Some(0) || waiting_on.is_empty());
                // The poll of a `cursio wait` on several panes names them and no one pane, from a pane of the window or from a plain terminal: only those are looked into, and not every pane of the
                // server (b4278). A pane that is gone is no row, as it is none of the whole list's.
                let among: Option<Vec<u32>> = (pane.is_none() && !waiting_on.is_empty()).then(|| waiting_on.clone());
                if let Some(from) = waiting_from {
                    if waiting_on.is_empty()
                        && let Some(ended_pane) = pane.filter(|&id| id != 0)
                    {
                        self.mark_child_waited(from, ended_pane);
                    }
                    self.set_live_wait(client.id, from, waiting_on);
                }
                if wait_control_only {
                    client.reply(&Reply::Explained(Vec::new()));
                } else if let Some(ids) = among {
                    client.reply(&Reply::Explained(self.explain_among(&ids)));
                } else {
                    match self.explain(pane) {
                        Ok(items) => {
                            client.reply(&Reply::Explained(items));
                        }
                        Err(message) => {
                            client.reply(&Reply::Error { pane, message });
                        }
                    }
                }
            }
            Request::Palette { colors, dark } => {
                let before = self.ground();
                *lock(&self.palette) = colors
                    .into_iter()
                    .map(|[r, g, b]| Rgb { r, g, b })
                    .collect();
                self.palette_given(client, dark);
                // A window of an older build says no ground: what its background shows is the ground, and the panes are told when that turns, as for the others.
                if dark.is_none()
                    && let Some(now) = self.ground()
                    && before != Some(now)
                {
                    self.tell_panes_scheme(now);
                }
            }
            Request::List => {
                client.reply(&Reply::Panes(self.infos()));
            }
            Request::Status { pane, state, message, task, activity, agent, subagent, session, act, background } => {
                self.set_status(client, pane, Said { state, message, task, activity, agent, subagent, session, act, background });
            }
            Request::Ran { pane, level } => self.set_ran(client, pane, level),
            // The person said `Done anyway` to the hold that a plugin put on the end of a turn: the Done that was kept is said now (`server_turn_check`).
            Request::TurnRelease { pane } => match self.turn_release(pane) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            // A window is away or back: it is told who else is attached, and so are the others (`server_presence`).
            Request::Away { away } => self.window_away(client, away),
            Request::RunSchedule { name } => match crate::scheduler::run_now(&name) {
                Ok(text) => {
                    client.reply(&Reply::Text { pane: 0, text });
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: None, message });
                }
            },
            // What the schedules of this computer did is in its history file, whichever server of it is asked.
            Request::Runs { news } => {
                client.reply(&Reply::Runs(crate::runs::asked(&crate::runs::path(), news)));
            }
            Request::ReadRuns { ids } => match crate::runs::mark_read(&crate::runs::path(), &ids) {
                Ok(_) => {
                    client.reply(&Reply::Ok);
                }
                Err(error) => {
                    client.reply(&Reply::Error { pane: None, message: format!("the runs could not be marked read: {}", crate::io_words::why(&error)) });
                }
            },
            Request::Manager { pane, on } => match self.set_manager(pane, on) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::WakeMode { pane, mode } => match self.set_wake_mode(pane, mode) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::Park { pane, on } => match self.set_parked(pane, on) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::Float { pane, on } => match self.set_floating(pane, on) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            // A window closed the tab of the pane: its program is kept alive for the seconds given, or taken back from the keeping (`server_keep`).
            Request::Keep { pane, secs } => match self.keep_pane(pane, secs, Instant::now()) {
                Ok(()) => {
                    client.reply(&Reply::Ok);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::Restart { pane } => match self.restart_shell(pane) {
                Ok(into) => {
                    client.reply(&Reply::Restarted { pane, into });
                }
                // Said with the number of the pane, as the refusals of the other requests about one pane are: a window prints it into that pane
                // (`Incoming::Problem`), where the person was looking when they asked. It seldom comes: the window greys the line where it can tell.
                // A number of none would be taken for the answer of a Board's Bring back that waits (`Session::bring_back`).
                Err(message) => {
                    client.reply(&Reply::Error { pane: Some(pane), message });
                }
            },
            Request::Feed { pane } => {
                // From now on this window is told each new line of the feeds of managers, as well as this one.
                client.feeds.store(true, Ordering::Release);
                client.reply(&Reply::Feed { pane, events: self.feed_of(pane) });
            }
            Request::Adopt { pane, parent } => {
                let config = config::Config::load().0;
                match self.adopt(pane, parent, &config) {
                    Ok(()) => {
                        client.reply(&Reply::Ok);
                    }
                    // What the caps refuse is said as a start's refusal is, to the window that asked: the row of the manager has it. What
                    // is not there is said with the number of the pane that is not (an error told with the number of a pane that is there
                    // would be printed into it).
                    Err(message) if message.starts_with("refused:") => {
                        client.reply(&Reply::Refused { parent, message });
                    }
                    Err(message) => {
                        let missing = if self.pane(pane).is_none() { pane } else { parent };
                        client.reply(&Reply::Error { pane: Some(missing), message });
                    }
                }
            }
            Request::PluginList => {
                match self.plugin_host().try_list() {
                    Some(plugins) => client.reply(&Reply::Plugins { plugins }),
                    // A host that did not answer has no list to give: an empty one would be taken for "no plugins" (b4915).
                    None => client.reply(&Reply::Error { pane: None, message: PLUGIN_HOST_SILENT.to_string() }),
                };
            }
            Request::PluginSetEnabled { id, enabled, from_pane, reviewed } => {
                let via = if client.outside { "window" } else { "cli" };
                match self.plugin_host().set_enabled_reviewed(&id, enabled, from_pane, via, reviewed.as_deref()) {
                    Ok(plugins) => client.reply(&Reply::Plugins { plugins }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginReload { id } => {
                match self.plugin_host().reload(&id) {
                    Ok(plugins) => client.reply(&Reply::Plugins { plugins }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginRemove { id, from_pane } => {
                match self.plugin_host().remove(&id, from_pane) {
                    Ok(plugins) => client.reply(&Reply::Plugins { plugins }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginRunCommand { id, command, pane } => {
                match self.plugin_host().run_command(&id, &command, pane) {
                    Ok(res) => {
                        let text = res.message.unwrap_or_default();
                        client.reply(&Reply::Text {
                            pane: pane.unwrap_or(0),
                            text,
                        });
                    }
                    Err(message) => {
                        client.reply(&Reply::Error { pane, message });
                    }
                }
            }
            Request::PluginSetting { id, key, value } => {
                match self.plugin_host().set_setting(&id, &key, value) {
                    Ok(plugins) => client.reply(&Reply::Plugins { plugins }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginListTools => {
                let tools = self.plugin_host().list_tools();
                client.reply(&Reply::PluginTools { tools });
            }
            Request::PluginTool { id, tool, arguments } => {
                match self.plugin_host().call_tool(&id, &tool, arguments) {
                    Ok(res) => client.reply(&Reply::PluginToolResult {
                        content: res.content,
                        is_error: res.is_error,
                    }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginCli { id, name, args } => {
                match self.plugin_host().run_cli(&id, &name, args) {
                    Ok(res) => client.reply(&Reply::PluginCliResult {
                        stdout: res.stdout,
                        stderr: res.stderr,
                        code: res.code,
                    }),
                    Err(message) => client.reply(&Reply::Error { pane: None, message }),
                };
            }
            Request::PluginInput { plugin, panel, input } => self.plugin_host().panel_input(&plugin, &panel, input),
            // A window says that it draws the questions of plugins, and, later, what the person answered to one (`server_plugin_prompts`): neither is answered with a reply of its own.
            Request::PluginPrompts => self.plugin_prompts_declared(client),
            Request::PluginPromptAnswer { prompt, answer } => self.plugin_prompt_answered(client, prompt, answer),
            // A command about a workflow run, or a window that says it shows the runs (`server_workflow`): answered by `workflow_request` itself.
            Request::Workflow { verb, pane } => self.workflow_request(client, verb, pane),
            Request::PluginFence { plugin, lang, code, id } => {
                // The answer finds its way back by a number of the server's own, so that two windows that give the same `id` do
                // not meet; every way that the host cannot answer is said by it, and a host that is not running is said here.
                let token = {
                    let mut surfaces = lock(&self.plugin_surfaces);
                    surfaces.next_token += 1;
                    let token = surfaces.next_token;
                    surfaces.fences.insert(token, (client.clone(), id));
                    token
                };
                if !self.plugin_host().fence(&plugin, &lang, &code, token) {
                    lock(&self.plugin_surfaces).fences.remove(&token);
                    client.reply(&Reply::PluginFence { id, doc: None, error: Some("the plugin host is not running".into()) });
                }
            }
            Request::PluginInstall { source, ref_, build } => {
                self.spawn_plugin_install(client.clone(), source, ref_, build);
            }
            Request::PluginUpdate { id } => {
                self.spawn_plugin_update(client.clone(), id);
            }
            Request::PluginRollback { id } => {
                self.spawn_plugin_rollback(client.clone(), id);
            }
            Request::PluginOutdated => {
                self.spawn_plugin_outdated(client.clone());
            }
            Request::PluginOpen { plugin, opener, path, pane } => {
                // As a fence: the answer finds its way back by a number of the server's own, and the host says every way that it
                // cannot be had; only a host that is not running is said here.
                let token = {
                    let mut surfaces = lock(&self.plugin_surfaces);
                    surfaces.next_token += 1;
                    let token = surfaces.next_token;
                    surfaces.opens.insert(token, (client.clone(), plugin.clone(), opener.clone(), path.clone()));
                    token
                };
                if !self.plugin_host().open(&plugin, &opener, &path, pane, token) {
                    lock(&self.plugin_surfaces).opens.remove(&token);
                    client.reply(&Reply::PluginOpened { plugin, opener, path, doc: None, error: Some("the plugin host is not running".into()) });
                }
            }
            Request::OpenTab(spec) => match self.open_tab(spec) {
                Ok(reply) => {
                    client.reply(&reply);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: None, message });
                }
            },
            Request::ShowTab { tab } => match self.show_tab(tab) {
                Ok(reply) => {
                    client.reply(&reply);
                }
                Err(message) => {
                    client.reply(&Reply::Error { pane: None, message });
                }
            },
            Request::Notify { text, title, pane } => {
                let reply = self.banner(&text, title.as_deref(), pane);
                client.reply(&reply);
            }
            Request::ReplacePane { pane, into } => {
                self.replace_pane_on_server(pane, into);
                client.reply(&Reply::Ok);
            }
            Request::Shutdown => {
                self.shutdown();
                return false;
            }
            // A script listens: it is told what happens in the panes it asked for from now on (`server_events`).
            Request::Events { panes, kinds } => self.listen_for_events(client, panes, kinds),
            // A window that can be told that the server turns into another build, and the ask for it (`server_swap`).
            Request::UpgradeNews => self.swap.listen(client),
            Request::Upgrade { binary } => self.upgrade(client, &binary),
            // Made into `Say` and `Keys` above, with the status they are held to.
            Request::SayIf { .. } | Request::KeysIf { .. } => {}
        }
        true
    }

    /// Runs one job of the plugins (an install, an update, a roll back, a look for newer ones) on a thread of its own, called `name`. The window was told when the job began that it is at work
    /// (`what`), and says so until it is told how the job ended, which the job does itself. A thread that could not be made, and one that dies of a panic in the middle, tell the end here, as a
    /// failure: else the window would say that the job is at work for as long as it lives.
    fn run_plugin_job(client: &Arc<Client>, name: &'static str, what: String, job: impl FnOnce() + Send + 'static) {
        let (told, dying) = (client.clone(), what.clone());
        let spawned = threads::named(name.to_string()).spawn(move || {
            let _dies = threads::on_panic(move || {
                told.reply(&plugin_job_failed(&dying, "It stopped before it was done".to_string()));
            });
            job();
        });
        if let Err(error) = spawned {
            client.reply(&plugin_job_failed(&what, format!("It could not be started: {}", crate::io_words::why(&error))));
        }
    }

    /// Serves one window until it goes away.
    fn spawn_plugin_install(
        self: &Arc<Self>,
        client: Arc<Client>,
        source: String,
        ref_: Option<String>,
        build: bool,
    ) {
        let server = self.clone();
        client.reply(&Reply::PluginProgress {
            what: format!("install:{source}"),
            text: format!("Installing {source}\u{2026}"),
            done: false,
            error: false,
        });
        let (window, what) = (client.clone(), format!("install:{source}"));
        Self::run_plugin_job(
            &window,
            "plugin-install",
            what,
            move || {
                let (cfg, _) = config::Config::load();
                let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, false);
                match crate::plugin_install::install_plugin(&source, ref_.as_deref(), build, &opts) {
                    Ok(out) => {
                        server.tell_plugin_list();
                        let first_line = format!("Installed {} ({}) \u{b7} OFF", out.manifest.name, out.id);
                        client.reply(&Reply::PluginProgress {
                            what: format!("install:{}", out.id),
                            text: first_line,
                            done: true,
                            error: false,
                        });
                    }
                    Err(err) => {
                        client.reply(&Reply::PluginProgress {
                            what: format!("install:{source}"),
                            text: err,
                            done: true,
                            error: true,
                        });
                    }
                }
            },
        );
    }

    fn spawn_plugin_update(self: &Arc<Self>, client: Arc<Client>, id: String) {
        let server = self.clone();
        client.reply(&Reply::PluginProgress {
            what: format!("update:{id}"),
            text: format!("Updating {id}\u{2026}"),
            done: false,
            error: false,
        });
        let (window, what) = (client.clone(), format!("update:{id}"));
        Self::run_plugin_job(
            &window,
            "plugin-update",
            what,
            move || {
                let (cfg, _) = config::Config::load();
                let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, false);
                match crate::plugin_install::update_plugin(&id, &opts) {
                    Ok(out) => {
                        let plugins = server.plugin_host().reload_after_update(&id, &out.new_rev);
                        server.tell_everyone(&Reply::Plugins { plugins });
                        let source = crate::plugin_host::read_source_record(&opts.data_dir, &id);
                        client.reply(&Reply::PluginProgress {
                            what: format!("update:{id}"),
                            text: crate::plugin_toast::after_update(&out, source.as_ref()),
                            done: true,
                            error: false,
                        });
                    }
                    Err(err) => {
                        server.tell_plugin_list();
                        client.reply(&Reply::PluginProgress {
                            what: format!("update:{id}"),
                            text: err,
                            done: true,
                            error: true,
                        });
                    }
                }
            },
        );
    }

    fn spawn_plugin_rollback(self: &Arc<Self>, client: Arc<Client>, id: String) {
        let server = self.clone();
        if let Some(target_id) = id.strip_prefix("clear:") {
            let _ = crate::plugin_host::clear_rolled_back(&config::data_dir(), target_id);
            server.tell_plugin_list();
            client.reply(&Reply::PluginProgress {
                what: format!("rollback:{target_id}"),
                text: String::new(),
                done: true,
                error: false,
            });
            return;
        }
        client.reply(&Reply::PluginProgress {
            what: format!("rollback:{id}"),
            text: format!("Rolling back {id}\u{2026}"),
            done: false,
            error: false,
        });
        let (window, what) = (client.clone(), format!("rollback:{id}"));
        Self::run_plugin_job(
            &window,
            "plugin-rollback",
            what,
            move || {
                let (cfg, _) = config::Config::load();
                let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, false);
                match crate::plugin_install::rollback_plugin(&id, &opts) {
                    Ok(src) => {
                        let _ = server.plugin_host().reload(&id);
                        server.tell_plugin_list();
                        client.reply(&Reply::PluginProgress {
                            what: format!("rollback:{id}"),
                            text: crate::plugin_toast::rolled_back(&id, &src),
                            done: true,
                            error: false,
                        });
                    }
                    Err(err) => {
                        client.reply(&Reply::PluginProgress {
                            what: format!("rollback:{id}"),
                            text: err,
                            done: true,
                            error: true,
                        });
                    }
                }
            },
        );
    }

    fn spawn_plugin_outdated(self: &Arc<Self>, client: Arc<Client>) {
        let server = self.clone();
        client.reply(&Reply::PluginProgress {
            what: "outdated".to_string(),
            text: "Checking for updates\u{2026}".to_string(),
            done: false,
            error: false,
        });
        let window = client.clone();
        Self::run_plugin_job(
            &window,
            "plugin-outdated",
            "outdated".to_string(),
            move || {
                let (cfg, _) = config::Config::load();
                let opts = crate::plugin_install::InstallOptions::from_env_and_config(&cfg, false);
                let entries = crate::plugin_install::outdated_plugins(&opts);
                let behind_count = entries.iter().filter(|e| e.behind).count();
                server.tell_plugin_list();
                let text = if entries.is_empty() {
                    "No plugins with a git source to check".to_string()
                } else if behind_count == 0 {
                    "All plugins are up to date".to_string()
                } else if behind_count == 1 {
                    "1 plugin has an update available".to_string()
                } else {
                    format!("{behind_count} plugins have updates available")
                };
                client.reply(&Reply::PluginProgress {
                    what: "outdated".to_string(),
                    text,
                    done: true,
                    error: false,
                });
            },
        );
    }

    pub fn serve(self: &Arc<Self>, stream: UnixStream) {
        self.serve_within(stream, HELLO_WITHIN);
    }

    /// `serve`, with the time that the greeting is waited for given (a test gives a short one).
    fn serve_within(self: &Arc<Self>, stream: UnixStream, hello_within: Duration) {
        let Ok(read_half) = stream.try_clone() else {
            return;
        };
        let Ok(write_half) = stream.try_clone() else {
            return;
        };
        let mut reader = BufReader::new(read_half);

        // The first word must be a greeting from a build that speaks this
        // language, and it has a time to come in: a connection that says nothing holds this thread for as long as it stays (`HELLO_WITHIN`).
        // (The time is put on the handle that reads: on Windows a handle that was cloned from another keeps no time that the other is given later.)
        let _ = reader.get_ref().set_read_timeout(Some(hello_within));
        let (outside, native, tabs) = match wire::read_raw(&mut reader).and_then(|raw| raw.into_incoming()) {
            Ok(Incoming::Request(Request::Hello { version, outside, native, tabs })) if version == wire::VERSION => (outside, native, tabs),
            Ok(Incoming::Request(Request::Hello { version, .. })) => {
                let mut stream = stream;
                let _ = stream.write_all(&wire::control(&Reply::Error {
                    pane: None,
                    message: format!(
                        "the session server speaks version {}, this window {version}; \
                         run `cursio --kill-server` and start again",
                        wire::VERSION
                    ),
                }));
                return;
            }
            Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                let mut stream = stream;
                let _ = stream.write_all(&wire::control(&Reply::Error { pane: None, message: format!("no greeting came within {hello_within:?}: this connection is closed") }));
                return;
            }
            _ => return,
        };
        // Once it has greeted, a window may be quiet for as long as it likes.
        let _ = reader.get_ref().set_read_timeout(None);

        let (out, queue) = mpsc::sync_channel::<Frame>(1024);
        let alive = Arc::new(AtomicBool::new(true));
        let client = Arc::new(Client {
            id: self.next_client.fetch_add(1, Ordering::Relaxed),
            out,
            stream,
            alive: alive.clone(),
            outside,
            native,
            feeds: AtomicBool::new(false),
            tabs,
            lag: Arc::new(Lag::default()),
        });
        let welcomed = self.infos();
        let told: Vec<u32> = welcomed.iter().map(|info| info.id).collect();
        client.reply(&Reply::Welcome {
            version: wire::VERSION,
            server_id: self.id,
            pid: std::process::id(),
            panes: welcomed,
            chat_tokens: true,
            parent_panes: self.parent_panes_list(),
            plugins: true,
            manager: true,
            wake: crate::wake::local_wake_info(),
            park: true,
            reads: wire::reads(),
            build: Some(crate::build_stamp::build().to_string()),
        });
        lock(&self.clients).push(client.clone());
        // What was seated or ended while the welcome was made and the window was put among the windows was told to the windows that were there, and not to this one.
        self.tell_what_changed_since(&client, &told);
        // The windows that count the others are told that there is one more (`server_presence`).
        self.window_joined(&client);
        let (lag, mine, server) = (client.lag.clone(), Arc::downgrade(&client), Arc::downgrade(self));
        std::thread::Builder::new()
            .name("client writes".into())
            .spawn(move || {
                // Holds no reference to the client: it ends when the last
                // one is gone.
                let mut stream = write_half;
                'frames: loop {
                    let frame = match queue.try_recv() {
                        Ok(frame) => frame,
                        Err(mpsc::TryRecvError::Disconnected) => break,
                        Err(mpsc::TryRecvError::Empty) => {
                            // Nothing is left to carry: a window that was not told what a pane printed is shown the pane as it is now
                            // (see `Lag`), and the picture is in the queue when this goes round again.
                            let paid = lag.owing() && matches!((server.upgrade(), mine.upgrade()), (Some(server), Some(client)) if server.pay_owed(&client));
                            if paid {
                                continue;
                            }
                            match queue.recv() {
                                Ok(frame) => frame,
                                Err(_) => break,
                            }
                        }
                    };
                    if frame.is_empty() {
                        // The frame that wakes this thread when a window is owed something (`Client::output`).
                        lag.nudged.store(false, Ordering::Release);
                        continue;
                    }
                    if lag.stale(&frame) {
                        // Older than the picture that the window is owed: it is not worth the line's time. Still, that the queue is
                        // being worked off is what keeps the window from being counted as gone.
                        lag.moved();
                        continue;
                    }
                    for piece in frame.chunks(LINE_PIECE) {
                        if stream.write_all(piece).is_err() {
                            break 'frames;
                        }
                        lag.moved();
                    }
                }
                alive.store(false, Ordering::Release);
                let _ = stream.shutdown(std::net::Shutdown::Both);
            })
            .ok();
        // A window that joins is told what is there at once, not at the next change.
        if outside {
            let list = lock(&self.outside).table.list(Instant::now());
            if !list.is_empty() {
                client.reply(&Reply::Elsewhere(list));
            }
            // The host is asked only where it runs: a server that starts its host on the first plugin request (`embedded_private`) is not made to start one by a window that joins, and a host
            // that does not answer leaves the window with no list, which says less than a list of no plugins does (b4915).
            if let Some(plugins) = self.started_plugin_host().and_then(|host| host.try_list()) {
                client.reply(&Reply::Plugins { plugins });
            }
            // And what each panel of a plugin holds (told under the lock that `broadcast_panel` takes, so that this is never older
            // than what that said just before).
            for ((plugin, panel), news) in lock(&self.plugin_surfaces).kept.clone() {
                client.reply(&Reply::PluginSurface { plugin, panel, news });
            }
            // And what each plugin put in the places of the window (the chip next to a pane's title).
            for ((plugin, place), chip) in lock(&self.plugin_surfaces).places.clone() {
                client.reply(&Reply::PluginPlace { plugin, place, chip: Some(chip) });
            }
            for opened in self.tabs_opened() {
                client.reply(&opened);
            }
            // And the holds that plugins that check turns have put on the end of a turn, which the Thread says under its last row.
            for hold in self.turn_holds() {
                client.reply(&hold);
            }
        }

        while client.alive.load(Ordering::Acquire) {
            match wire::read_raw(&mut reader).and_then(|raw| raw.into_incoming()) {
                Ok(Incoming::Request(request)) => {
                    // A request is held still for the moment that the server turns into another build and reads no pane (`server_swap`); the ask for the turn is the one that is not.
                    let _busy = swap::gated(&request).then(|| self.swap.enter());
                    if !self.handle(&client, request) {
                        break;
                    }
                }
                Ok(Incoming::Input { pane, data }) => {
                    let _busy = self.swap.enter();
                    self.window_typed(pane, data)
                }
                Err(_) => break,
            }
        }

        // The window is gone; what it was watching carries on.
        client.disconnect();
        self.clear_client_waits(client.id);
        self.forget_surfaces_of(client.id);
        self.forget_prompts_of(client.id);
        self.forget_workflows_of(client.id);
        self.forget_arranger(client.id);
        self.forget_waiter(client.id);
        lock(&self.clients).retain(|other| other.id != client.id);
        self.forget_presence(&client);
        self.forget_appearance(&client);
        self.forget_events_of(client.id);
        self.swap.forget_news_of(client.id);
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        for pane in panes {
            self.leave_pane(&pane, client.id);
        }
    }

    /// What the plugin host was asked for a window that is gone: the answer to a fence or an open goes to the window that asked, and one that has left has no use for it. An entry that the host
    /// answers is taken out by the answer; one that a window leaves before then (a host that never answers, a plugin that ended) was kept for as long as the server lived, with the window's
    /// connection in it.
    fn forget_surfaces_of(&self, client: u64) {
        let mut surfaces = lock(&self.plugin_surfaces);
        surfaces.fences.retain(|_, (window, _)| window.id != client);
        surfaces.opens.retain(|_, (window, ..)| window.id != client);
    }
}

/// What a window is told when the job of a plugin (`run_plugin_job`) ended in a way that its own code did not tell.
fn plugin_job_failed(what: &str, text: String) -> Reply {
    Reply::PluginProgress { what: what.to_string(), text, done: true, error: true }
}

fn resize(pane: &Pane, inner: &mut PaneInner, size: Size) {
    let size = sizes::clamped(size);
    if inner.size == size {
        return;
    }
    let cells_changed = (inner.size.cols, inner.size.rows) != (size.cols, size.rows);
    if cells_changed {
        // A new width wraps every row of the history again, so a pane that let go of its old history has it back first; and a window that
        // is resizing it is at work in it, so the grace is counted from here also for a pane that was whole (see `server_light`).
        inner.wake();
        inner.used_now();
        // The history is allowed what the new width costs (`osc::rows_kept`) before its rows are wrapped again.
        let was = inner.term.columns();
        osc::fit_history(&mut inner.term, inner.scrollback, size.cols as usize);
        // A console of Windows paints its screen again at a new size, over the lines of the history that a taller grid would show (`os_pty::resize_grid`).
        #[cfg(windows)]
        crate::os_pty::resize_grid(&mut inner.term, size.cols as usize, size.rows as usize);
        #[cfg(not(windows))]
        inner.term.resize(GridSize(size.cols as usize, size.rows as usize));
        // The picture that a window is sent next has the marks of the prompts where the new width leaves them.
        crate::marks::resized(&mut inner.term, was);
    }
    inner.size = size;
    if cells_changed {
        inner.tape_resized();
    }
    pty::set_size(&pane.master, size);
    // The first key that follows is written behind a key that no program makes anything of, as a shell that reads its keys through the console would else lose the first of a line (`frames::SIZE_TAKEN`).
    #[cfg(windows)]
    {
        if cells_changed {
            pane.write(crate::os_conpty::frames::SIZE_TAKEN.to_vec());
        }
    }
    // A program that describes its screen is told the new size, and the screen it described is written again at it.
    if let Some(tsp) = inner.tsp.as_mut() {
        pane.write(tsp.resize(size));
        let painted = tsp.paint();
        if !painted.is_empty() {
            inner.tape_heard(&painted);
            inner.parser.advance(&mut inner.term, &painted);
            if !inner.subscribers.is_empty() {
                pane.broadcast_output(inner, &painted);
            }
        }
    }
}

/// The key of a pane that is started with `spec`, and the variables that its program is given. A pane that is started to run a
/// chat (`cursio acp`) has a key of its own, which `cursio acp` says its conversation by and the windows take it by (see
/// `chat::Token`): output that only looks like a conversation has none. No other pane has a key, so nothing a program in it
/// prints is heard as a chat, and a `cursio acp` that a person types there by hand says nothing of one. Where the system has no
/// random numbers there is no key, and so no chat.
fn pane_chat_and_env(spec: &Spawn, standalone: bool) -> (Option<crate::chat::Token>, Vec<(&'static str, String)>) {
    let mut extra = Vec::new();
    if let Ok(path) = std::env::current_exe() {
        extra.push(("CURSIO_BIN", path.to_string_lossy().into_owned()));
    }
    // Agents that report how they are in Warp's way (omp does, by itself)
    // do so where this says that it is heard: it is, in `read_pane`.
    extra.push(("WARP_CLI_AGENT_PROTOCOL_VERSION", "1".to_string()));
    let chat = spec
        .input
        .as_deref()
        .is_some_and(|input| crate::agents::form_of(input) == crate::agents::Form::Chat)
        .then(crate::chat::Token::make)
        .flatten();
    if let Some(token) = &chat {
        extra.push((crate::chat::PANE_VARIABLE, token.reveal().to_string()));
        // The agent of a Thread is given the folders that the person moved their agents' files to where this process has none of the variables (a window that was opened from the Dock): what a terminal's
        // shell would have given it, so that the sessions it writes are where the lists of the window read them. The shell of any other pane reads the person's startup files itself.
        extra.extend(crate::moved_homes::moved_for(crate::moved_homes::START_PATIENCE).into_iter().map(|(name, way)| (name, way.to_string_lossy().into_owned())));
    }
    // The own screen of Claude Code is given tool search turned on, as the adapter of a Thread is (`forced_effort::tool_search_for_pane`, b5366); the engine of a chat does that for its adapter.
    if chat.is_none() {
        let own = crate::vendors::forced_effort::set_in_environment;
        extra.extend(crate::vendors::forced_effort::tool_search_for_pane(spec.input.as_deref(), spec.program_to_run(), &own).map(|(name, value)| (name, value.to_string())));
    }
    // What omp looks at to ask for the Tern Surface Protocol (it asks, and `read_pane` answers).
    if spec.tsp {
        extra.push(("TERM_PROGRAM", "tern".to_string()));
    }
    if standalone {
        extra.push(("CURSIO_PANE", spec.pane.to_string()));
        extra.push(("CURSIO_SOCK", config::socket_path().to_string_lossy().into_owned()));
    }
    (chat, extra)
}

/// What a program that speaks the Tern Surface Protocol printed, with its messages taken out and answered, and then the
/// screen that what it described makes: what the emulator and the windows are to be given in its place.
fn hear_surface(pane: &Pane, inner: &mut PaneInner, bytes: &[u8]) -> Vec<u8> {
    let Some(tsp) = inner.tsp.as_mut() else { return bytes.to_vec() };
    let fed = tsp.feed(bytes);
    // Before what the emulator answers (the program's query is followed by the one for the device's attributes, which is
    // how it knows nothing more is coming).
    pane.reply(fed.reply);
    let mut shown = fed.clean;
    shown.extend(tsp.paint());
    let ask = tsp.ask();
    inner.set_ask(pane.id, ask);
    inner.broadcast_native(pane.id, fed.native);
    shown
}

/// The most of a program's output that is taken together before the screen it describes is painted (`hear_surface_burst`): a program that prints without a pause is painted after
/// this much, and not never. It is two reads of the buffer of `read_pane`, so that the pane's lock is held for no more than a flood of plain output holds it.
const SURFACE_BURST: usize = 256 << 10;

/// `hear_surface` for what a program printed in as many reads as the pseudo-terminal made of it. What is already there behind the first read (`more` appends the next read to what is
/// held and says whether there was one; it does not wait for it) is taken with it, up to `SURFACE_BURST`, and the screen is painted once for all of it. A screen that was painted for
/// each read had the whole document laid out for each, under the pane's lock (tens of milliseconds for a hundred thousand nodes), and a program that prints each frame as a write of its own makes
/// a read of each. What the program said is heard as if one read had brought it all: its messages in their order, the news of each frame to the windows, and one acknowledgement that
/// covers the frames before it. A read that comes alone is heard at once.
fn hear_surface_burst(pane: &Pane, inner: &mut PaneInner, first: &[u8], mut more: impl FnMut(&mut Vec<u8>) -> bool) -> Vec<u8> {
    let mut together = first.to_vec();
    while together.len() < SURFACE_BURST {
        if !more(&mut together) {
            break;
        }
    }
    hear_surface(pane, inner, &together)
}

// ---- the threads of a pane -------------------------------------------------

/// The folder the plugins are to be told a pane is in, when it is another than the one they were last told (`told`, which is kept):
/// nothing when it is the same, and nothing when it is not known. It is kept apart from `PaneInner::cwd` on purpose: that one is
/// what the windows were told, and a folder that was said here first would hide the change from them.
fn plugins_told_of_cwd(told: &mut Option<String>, now: Option<&str>) -> Option<String> {
    let dir = now?;
    if told.as_deref() == Some(dir) {
        return None;
    }
    *told = Some(dir.to_string());
    Some(dir.to_string())
}

/// A synchronized update that never ends is cut short when its time is over: the screen is drawn as it is, and what was asked inside the update is answered now and not with the next output.
fn end_sync_if_due(server: &Server, pane: &Pane) {
    let mut guard = lock(&pane.inner);
    let inner = &mut *guard;
    if inner.parser.sync_timeout().sync_timeout().is_some_and(|d| d <= Instant::now()) {
        inner.wake();
        inner.parser.stop_sync(&mut inner.term);
        answer(server, pane, inner);
    }
}

/// Reads what the program prints, keeps the server's terminal up to date, and
/// passes the bytes on to every window that is looking.
fn read_pane(server: Arc<Server>, pane: Arc<Pane>, file: pty::Master) {
    read_pane_paced(server, pane, file, keep::KEPT_PACE);
}

/// `read_pane`, with the pace at which a pane that is kept for a closed tab is read (`keep::Reads`): nobody looks at it, so a program that floods waits at its full terminal and
/// the server parses a small part of what it writes. A pane that is not kept is read as fast as its program writes.
fn read_pane_paced(server: Arc<Server>, pane: Arc<Pane>, file: pty::Master, pace: keep::Pace) {
    let mut buffer = vec![0_u8; 128 * 1024];
    // Where the reads that are already there behind the first are taken, for a program that draws (`hear_surface_burst`).
    let mut behind = Vec::new();
    let mut reads = keep::Reads::new(pace, Instant::now());
    loop {
        if let Some(rest) = reads.rest(pane.is_kept(), Instant::now()) {
            std::thread::sleep(rest);
            continue;
        }
        // A synchronized update that never ends is cut short, as in the window.
        let deadline = lock(&pane.inner).parser.sync_timeout().sync_timeout();
        // What was read is in `buffer`, and the pane is locked from the read to the end of what is made of it: no byte of the program is in the reader's hand where the lock of the pane cannot see it (`swap::hear`).
        let (read, mut guard) = match swap::hear(&server, &pane, &file, &mut buffer, deadline) {
            swap::Heard::Bytes(read, guard) => (read, guard),
            swap::Heard::Nothing => continue,
            swap::Heard::Over => break,
        };
        reads.took(read);
        let inner = &mut *guard;
        // What a program that asks for the colours in this read is told (`CSI ? 996 n`).
        inner.taps.ground = server.ground();
        let shown;
        let bytes = if inner.tsp.is_some() {
            shown = hear_surface_burst(&pane, inner, &buffer[..read], |held| {
                behind.resize(buffer.len(), 0);
                match pty::read_timeout(&file, &mut behind, 0) {
                    Ok(Some(came)) if came > 0 => {
                        held.extend_from_slice(&behind[..came]);
                        true
                    }
                    _ => false,
                }
            });
            &shown[..]
        } else {
            &buffer[..read]
        };
        inner.parse_output(bytes);
        answer(&server, &pane, inner);
        let started_cmds = std::mem::take(&mut inner.taps.started);
        let finished_cmds = std::mem::take(&mut inner.taps.finished);
        // The shell's word of its folder is for the plugins only: `inner.cwd` is what the windows were told, and `watch_panes` tells
        // them the change.
        let cwd_event = plugins_told_of_cwd(&mut inner.plugin_cwd, inner.taps.cwd.as_deref());
        // The scrollback on disk is out of date now; it is written when the program is quiet (see `save_panes`).
        let now = Instant::now();
        inner.printed = now;
        inner.unsaved = true;
        server.hear_output(&pane, inner, bytes);
        let later = if inner
            .stop_watch
            .armed()
            .is_some_and(|(serial, _, _)| inner.exited.is_some() || inner.status.as_ref().is_none_or(|s| s.serial != serial))
        {
            inner.stop_watch.done();
            None
        } else {
            let stop_now = inner.stop_now(now);
            match inner.stop_watch.heard(stop_now) {
                crate::stop_watch::Look::Now => server.check_stop_watch(&pane, inner, stop_now),
                crate::stop_watch::Look::Later(at) => Some(at),
                crate::stop_watch::Look::None => None,
            }
        };
        #[cfg(any(test, test_support))]
        let later = if inner.stop_clock.is_some() { None } else { later };
        if !inner.subscribers.is_empty() {
            pane.broadcast_output(inner, bytes);
        }
        drop(guard);
        server.tell_dropped_answers(&pane);
        if let Some(at) = later {
            server.schedule_stop_watch(pane.id, at);
        }
        let ts = crate::plugin_host::now_ms();
        for _ in 0..started_cmds {
            server.notify_plugin_event(crate::plugin_proto::PluginEvent::CommandStarted { pane: pane.id, ts });
        }
        for fin in finished_cmds {
            let dur = fin.started.map(|s| fin.ended.saturating_sub(s));
            server.notify_plugin_event(crate::plugin_proto::PluginEvent::CommandFinished {
                pane: pane.id,
                ts,
                exit: fin.exit,
                duration_ms: dur,
            });
        }
        if let Some(dir) = cwd_event {
            server.notify_plugin_event(crate::plugin_proto::PluginEvent::CwdChanged {
                pane: pane.id,
                ts,
                cwd: dir,
            });
        }
    }
    pane.drained.store(true, Ordering::Release);
}

/// The longest title of a pane that the server keeps. One escape sequence sets a title of any size, and the server holds it for as long as
/// the pane lives and gives it to every window and to `cursio ps`: it is cut at the length that the window cuts it at (`tabs::MAX_TITLE`,
/// which is the window's and not the server's) and kept as one line without the characters that turn it round (`wire::tidy`).
const MAX_PANE_TITLE: usize = 200;

/// Deals with what the server's terminal collected while parsing.
fn answer(server: &Server, pane: &Pane, inner: &mut PaneInner) {
    let events = std::mem::take(&mut *lock(&inner.events.0));
    for event in events {
        match event {
            PtyEvent::Title(title) => {
                let title = wire::tidy(&title, MAX_PANE_TITLE);
                let changed = inner.title != title;
                inner.title = title;
                if changed {
                    server.tell_event(wire::EventKind::Title, pane, inner);
                }
            }
            PtyEvent::ResetTitle => {
                if inner.title.take().is_some() {
                    server.tell_event(wire::EventKind::Title, pane, inner);
                }
            }
            PtyEvent::Bell => server.bell_rang(pane, inner),
            PtyEvent::PtyWrite(text) => pane.reply(text.into_bytes()),
            PtyEvent::ColorRequest(index, format) => {
                let color = inner
                    .term
                    .colors()[index]
                    .unwrap_or_else(|| server.palette_color(index));
                pane.reply(format(color).into_bytes());
            }
            PtyEvent::TextAreaSizeRequest(format) => {
                let size = WindowSize {
                    num_lines: inner.size.rows,
                    num_cols: inner.size.cols,
                    cell_width: inner.size.cell_w,
                    cell_height: inner.size.cell_h,
                };
                pane.reply(format(size).into_bytes());
            }
            // A program asking for the clipboard gets an empty one.
            PtyEvent::ClipboardLoad(_, format) => pane.reply(format("").into_bytes()),
            _ => {}
        }
    }
}

/// The writer of a pane without a count of what the pane holds: the tests of the Windows console start the writer as the server does (`write_pane_counted`).
#[cfg(all(any(test, test_support), windows))]
pub fn write_pane(file: pty::Master, input: Receiver<Vec<u8>>) {
    write_pane_counted(file, input, Arc::default());
}

/// The writer of a pane: what a window typed (`Pane::write` hands it to the queue and never waits) is written into the pane's terminal, a piece at a time,
/// until the queue is closed or the terminal refuses (its program is gone). A program that does not read holds up this thread and no other. Each piece is taken off `unread`
/// (the pane's count of what it holds, `server_unread.rs`) once it was written, or could not be. On Windows, `resize` queues `frames::SIZE_TAKEN` as it gives the console a new size: it is
/// no piece to write but a note of when, and the first piece after it is written behind that key, once the console has had `frames::SIZE_SETTLES` to take the size.
fn write_pane_counted(mut file: pty::Master, input: Receiver<Vec<u8>>, unread: Arc<std::sync::atomic::AtomicUsize>) {
    // When the console was given its last new size, while no key has gone in since (`frames::SIZE_TAKEN`).
    #[cfg(windows)]
    let mut sized: Option<Instant> = None;
    while let Ok(bytes) = input.recv() {
        let size = bytes.len();
        #[cfg(windows)]
        {
            if bytes == crate::os_conpty::frames::SIZE_TAKEN {
                sized = Some(Instant::now());
                unread::written(&unread, size);
                continue;
            }
            if let Some(at) = sized.take() {
                std::thread::sleep(crate::os_conpty::frames::SIZE_SETTLES.saturating_sub(at.elapsed()));
                if file.write_all(crate::os_conpty::frames::SIZE_TAKEN).is_err() {
                    unread::written(&unread, size);
                    break;
                }
            }
        }
        // The input of a pseudo-console throws away a frame of the window as it is, so on Windows it is written as the keys of its letters (`os_conpty::frames`).
        #[cfg(windows)]
        let bytes = crate::os_conpty::frames::console_input(&bytes);
        let sent = file.write_all(&bytes);
        unread::written(&unread, size);
        if sent.is_err() {
            break;
        }
    }
}

/// Notices when the shell has ended and tells the windows, after the last of
/// its output, and the feed of the pane that started it, and the plugins that listen.
fn wait_pane(server: Arc<Server>, pane: Arc<Pane>, mut child: pty::Process) {
    // The program is waited for without taking its status, and the status is taken inside the server's gate: a turn into another build that has shut it then leaves the program ended and not taken, and the new
    // build takes it (`server_swap`). A status that was taken and not yet written into the pane would be lost with the image that is put over this one.
    pty::wait_ended(pane.pid);
    let _inside = server.swap.enter();
    let status = child.wait();
    let code = status.map(pty::exit_code).unwrap_or(-1);
    finish_wait(&server, &pane, code);
}

/// What `wait_pane` does once the program of the pane has ended with `code`, and what the waiter of a pane that came over a turn of the server does (`swap::wait_adopted`): the last of the output is let through, and the
/// pane is told as ended.
fn finish_wait(server: &Arc<Server>, pane: &Arc<Pane>, code: i32) {
    // What it printed last is still in the pipe; let it through first.
    for _ in 0..60 {
        if pane.drained.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    server.pane_exited(pane, code);
    // A pane whose program ends with the agent of its start line never having said a word is no helper that was at work: it is told on its own, after
    // the grace that lets the start call of its Manager close it first (`ends::Unstarted`).
    let unstarted = lock(&pane.inner).unstarted_to_tell();
    if unstarted {
        server.tell_unstarted(pane, ends::SHELL_BACK_GRACE);
    }
}

impl Server {
    /// The program of `pane` ended with `code`: the windows are told after the last of its output, and the feed of the pane that started it, the
    /// memory of who started whom and the plugins that listen. The part of `wait_pane` that a test can reach, for it needs no program.
    fn pane_exited(&self, pane: &Pane, code: i32) {
        let (called, was, told) = {
            let mut inner = lock(&pane.inner);
            // What it was doing when its program ended, taken before the status goes with the program (`server_ends`).
            let was = inner.at_work();
            inner.exited = Some(code);
            inner.status = None;
            // What the program said of its state ends with the program (`program_status`).
            inner.voice.forget();
            inner.stop_watch.done();
            inner.trail.clear();
            inner.tracker = Tracker::default();
            inner.broadcast_reply(&Reply::Exited { pane: pane.id, code });
            // What a script that listens is told, made while the pane is locked and sent once the table has been looked at (see below).
            let told = self.listening().then(|| pane_events::event_of(wire::EventKind::Exited, pane, &inner));
            (inner.name.clone().unwrap_or_default(), was, told)
        };
        // A pane that was closed was told as gone (`close_pane` took it out of the table first, and its program ends because it was hung up): a script is not told that it ended too.
        if let Some(event) = told.filter(|_| self.pane(pane.id).is_some()) {
            self.tell_listeners(event);
        }
        if let Some(parent) = pane.parent() {
            self.note_feed(parent, pane.id, &called, FeedKind::Ended, None, None);
        }
        self.lineage_ended(pane.id, false, Some(code));
        // One line to its Manager's agent, for a helper that was at work. A pane that was closed was told as closed (`close_pane` took it out of the
        // map first, and its program ends because it was hung up): not a second time.
        if let Some(was) = was.filter(|_| self.pane(pane.id).is_some()) {
            self.tell_ending(pane, was, ends::Ending::Exited(code), Instant::now());
        }
        self.prune_tabs();
        self.notify_plugin_event(crate::plugin_proto::PluginEvent::PaneExited {
            pane: pane.id,
            ts: crate::plugin_host::now_ms(),
            code,
        });
    }
}

/// The text of a `say` as the program in the pane is given it: every line end is the Return (`\r`), and a control character other than the tab is left out (`paste_safe`), so that nothing in
/// the text can press a key of the program that reads it (`^C`, `^D`, `^U`, Escape) or end the brackets of a paste. It is the rule of a paste into a program, and it holds with the brackets
/// and without them: a shell that has asked for no brackets takes a control character for the key of its line editor. What reads a say for the cap on a helper's power
/// (`typed_line`) is given this text and not the one that was said, so that it reads the line that the shell is given.
pub fn said_text(text: &str) -> String {
    crate::paste_safe::make_safe(&text.replace("\r\n", "\r").replace('\n', "\r")).into_owned()
}

fn say_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = said_text(text);
    if bracketed { format!("\x1b[200~{text}\x1b[201~").into_bytes() } else { text.into_bytes() }
}

/// The bytes that type the start line `line` into a pane: every line end in it is the Return (`\r`), as `say_bytes` makes it. A console of Windows reads an `\n` as Ctrl+Enter, and the
/// shell there keeps the line, typed and not run; a shell on a Unix takes either. The line is made, and judged (`check_plugin_power` reads an `\n` as the end of a command and an `\r`
/// as a blank, so a line that has a comment in it and an agent after the comment is read whole), with its line ends as they were given, and it is changed only here, where it is typed.
/// Every other control character in it reaches the shell as a key of its line editor, so a helper's start that holds one is refused before the pane is made (`power::editing_key_in`).
fn start_bytes(line: &str) -> Vec<u8> {
    line.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
}

/// Says on the screen of a pane that the line which was to start its program is not typed, and why (`os_shell::launch_line`): in the dim and italic that a note of a pane has, written to the picture of the pane and to the
/// windows that look, and not to the shell, which is given no key of it. What stands in the words is made of names, and a character that a terminal reads as a command is none that a name has, but it is not trusted to be.
#[cfg(windows)]
fn say_start_refused(pane: &Pane, why: &str) {
    let why: String = why.chars().map(|ch| if ch.is_control() { '?' } else { ch }).collect();
    let note = format!("\r\n\x1b[2;3mcursio: {why}\x1b[0m\r\n");
    let mut guard = lock(&pane.inner);
    let inner = &mut *guard;
    inner.parser.advance(&mut inner.term, note.as_bytes());
    if !inner.subscribers.is_empty() {
        pane.broadcast_output(inner, note.as_bytes());
    }
}

/// The line that a plugin's `panes.spawn` has typed into the pane it makes: its `command`, and a line end after it.
fn spawn_line(command: &str) -> String {
    if command.ends_with('\n') { command.to_string() } else { format!("{command}\n") }
}

/// How long a pane must be quiet before its scrollback is saved.
const QUIET_BEFORE_SAVING: Duration = Duration::from_secs(2);

/// Whether the file of a pane that was last written as `kept` (what it said, `scrollsave::Saved::digest`, and when) says `digest` already at `now`, and is not so old that it is written once more.
fn file_says_it_already(kept: Option<(u64, Instant)>, digest: u64, now: Instant) -> bool {
    kept.is_some_and(|(then, at)| then == digest && now.saturating_duration_since(at) < scrollsave::REWRITE_EVERY)
}

/// Saves the scrollback of a pane into `state_dir` when there is something in it that is not on disk and the program has been quiet
/// for `quiet` (`None`: whatever the program is doing, as the server ends). The text is made with the pane locked and
/// written with it free again. A program that printed what it had printed (the program of a Thread paints the same screen at every beat) leaves the file as it is, for a day at the most
/// (`scrollsave::REWRITE_EVERY`), and the end of the server writes whatever it is.
fn save_pane_in(state_dir: &std::path::Path, pane: &Pane, lines: usize, quiet: Option<Duration>, force: bool) {
    let saved = {
        let mut inner = lock(&pane.inner);
        if (!force && !inner.unsaved) || quiet.is_some_and(|quiet| inner.printed.elapsed() < quiet) {
            return;
        }
        inner.unsaved = false;
        // What is kept on disk is the last rows of the whole history, which a pane that let go of its old one has not got.
        inner.wake();
        let made = snapshot::scrollback(&inner.term, lines).map(|(text, rows)| scrollsave::Saved {
            cols: inner.size.cols,
            rows: inner.size.rows,
            saved_at: scrollsave::now(),
            lines: rows as u32,
            text,
        });
        made.map(|saved| (saved.digest(), saved)).filter(|(digest, _)| force || !file_says_it_already(inner.light.kept, *digest, Instant::now()))
    };
    if let Some((digest, saved)) = saved
        && scrollsave::write(state_dir, pane.id, &saved).is_ok()
    {
        lock(&pane.inner).light.kept = Some((digest, Instant::now()));
    }
}

/// What the saving thread does every second about the scrollback kept in `state_dir`, with the setting `scrollback_saved` as it read it
/// (`lines`). Off (0): what was kept is taken away and nothing is written, and the taking away is once, until the setting has been on
/// again (`cleared`; it is not a walk of the folder every second). On: each pane whose program has been quiet is saved.
fn keep_scrollback_in(server: &Server, state_dir: &std::path::Path, lines: usize, cleared: &mut bool) {
    if lines == 0 {
        if !*cleared {
            scrollsave::clear(state_dir);
            // What the files said is gone with them: a pane is written again at its next print when the setting comes back.
            let panes: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
            for pane in panes {
                lock(&pane.inner).light.kept = None;
            }
            *cleared = true;
        }
        return;
    }
    *cleared = false;
    let panes: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
    for pane in panes {
        save_pane_in(state_dir, &pane, lines, Some(QUIET_BEFORE_SAVING), false);
    }
}

/// How often a server that keeps running tidies what grows on the disk behind it: the checkpoint stores that hold no checkpoint and have not been written in for a day
/// (`checkpoint::prune_shadows`), and the compile cache of the adapters (`adapters::tidy_compile_cache`). What its start did is the first.
const DISK_TIDY_EVERY: Duration = Duration::from_secs(6 * 3600);

/// What a round of the housekeeping keeps from one round to the next: the settings it read, when it last did what it does now and then, which panes the server had, and how long the server has had nothing to keep.
/// Whoever makes a round holds it (`Housekeeping`): the thread of `start_saving`, or the watch of the panes on its own tick while the rounds are short.
struct Keeping {
    server: Arc<Server>,
    /// The file this server was started from, asked for once: where it was is where it is looked for again (a program that is taken away is no longer at the place the system gave it).
    program: Option<PathBuf>,
    lines: usize,
    taping: bool,
    loaded: config::Config,
    asked: Option<Instant>,
    cleared: bool,
    tapes_cleared: bool,
    looked: Instant,
    log_looked: Instant,
    disk_tidied: Instant,
    empty_since: Option<Instant>,
    /// The numbers of the panes the server had at the last round, to see which have gone since (`give_back_once_panes_went`).
    panes_held: Vec<u32>,
    /// When panes went, so that the allocator is asked for what they held once the going has stopped.
    panes_gone: crate::memory::GiveBackSoon,
}

impl Keeping {
    fn new(server: Arc<Server>) -> Keeping {
        Keeping {
            server,
            program: std::env::current_exe().ok(),
            lines: scrollsave::DEFAULT_LINES,
            taping: true,
            loaded: config::Config::default(),
            asked: None,
            cleared: false,
            tapes_cleared: false,
            looked: Instant::now(),
            log_looked: Instant::now(),
            disk_tidied: Instant::now(),
            empty_since: None,
            panes_held: Vec::new(),
            panes_gone: crate::memory::GiveBackSoon::default(),
        }
    }

    /// A pane that is closed frees what it held a piece at a time (the rows of its history are thousands of small blocks) and the pages stay with the process until the allocator is asked
    /// for them, so a server that has closed ten Threads looks no smaller until it ends. This asks once the closing has stopped (`GiveBackSoon::QUIET`, long enough for the threads that
    /// still held a closed pane to have let it go), as the window does for what its own tabs held, and no later than `AT_MOST` after the first of a steady run of closings. A round in which
    /// no pane has gone only compares the numbers of the panes with those of the last. Says whether it asked.
    fn give_back_once_panes_went(&mut self, now: Instant) -> bool {
        {
            let panes = lock(&self.server.panes);
            if self.panes_held.iter().any(|id| !panes.contains_key(id)) {
                self.panes_gone.something_went(now);
            }
            self.panes_held.clear();
            self.panes_held.extend(panes.keys().copied());
        }
        let due = self.panes_gone.is_due(now);
        if due {
            crate::memory::give_back();
        }
        due
    }

    /// One round: what the housekeeping does every second. `last_round` is told how long it took, for the watch to give the next one to whoever it costs the process the fewest wakes (`pace::who_takes`).
    fn round(&mut self, last_round: &AtomicU64) {
        let began = Instant::now();
        self.give_back_once_panes_went(began);
        let server = &self.server;
        // A server that runs for weeks tidies again and again what grows behind it: the one tidy of its start was all it made, while a snapshot that comes to nothing leaves
        // its objects at any time, and the programs that an agent runs add to the compile cache. It has a thread of its own for it, for a store of a few hundred megabytes takes
        // seconds to take away, and the scrollback is saved on this one every second.
        if self.disk_tidied.elapsed() >= DISK_TIDY_EVERY {
            self.disk_tidied = Instant::now();
            let _ = std::thread::Builder::new().name("disk tidy".into()).spawn(|| {
                let _ = crate::checkpoint::prune_shadows();
                crate::adapters::tidy_compile_cache();
            });
        }
        // A pane that nobody has looked at for a while lets its old history go; a round comes every second anyway.
        if self.looked.elapsed() >= light::LOOK_EVERY {
            self.looked = Instant::now();
            server.lighten_idle_panes(self.looked, light::light_after());
        }
        // The daemon's log is its own standard error: no line of it passes through code of ours, so its size is looked at here, as a start looks at it.
        if self.log_looked.elapsed() >= daemon_log::LOOK_EVERY {
            self.log_looked = Instant::now();
            daemon_log::keep_within(&config::log_path());
        }
        // The setting is looked up every ten seconds.
        if self.asked.is_none_or(|at| at.elapsed() >= Duration::from_secs(10)) {
            if self.asked.is_none() {
                let _ = crate::checkpoint::prune_shadows();
                crate::adapters::tidy_compile_cache();
            }
            self.loaded = config::Config::load().0;
            self.lines = self.loaded.terminal.scrollback_saved;
            self.taping = self.loaded.terminal.pane_tape;
            self.asked = Some(Instant::now());
        }
        keep_scrollback_in(server, &config::data_dir(), self.lines, &mut self.cleared);
        tape::keep_tapes_in(server, &config::data_dir(), self.taping, &self.loaded, &mut self.tapes_cleared);
        // What changed in who started whom since the last second is written, with the disk waited for here and never under a pane.
        let _ = server.lineage_flush();
        // So are the lines that the helpers of a Manager gave to the notes of its Project.
        let _ = server.notes_flush();
        // The runs that agents work: their helpers are found, a run whose agent is gone is interrupted, the windows are told, the file is written.
        server.workflow_tick();
        end_when_idle(server, self.program.as_deref(), &mut self.empty_since);
        last_round.store(u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX - 1), Ordering::Relaxed);
    }
}

/// What the watch of the panes holds to give the housekeeping its rounds (`start_saving`).
struct Housekeeping {
    keeping: Arc<Mutex<Keeping>>,
    thread: SyncSender<()>,
    /// How long the last round took, in microseconds; `NO_ROUND_YET` before the first.
    last_round: Arc<AtomicU64>,
}

/// What `Housekeeping::last_round` holds before any round has been made.
const NO_ROUND_YET: u64 = u64::MAX;

impl Housekeeping {
    /// Gives the housekeeping the round that is due. The watch makes it itself, on the tick that it is awake for, while the rounds are short (`pace::who_takes`), so that a server at rest
    /// wakes no thread for it; the first round and any after a long one go to the thread, which is the one that waits on the disk. A thread that is still at its last round misses this
    /// one, which nobody waits for.
    fn hand_over(&self) {
        let last = self.last_round.load(Ordering::Relaxed);
        let last = (last != NO_ROUND_YET).then(|| Duration::from_micros(last));
        if pace::who_takes(last) == pace::Who::Watch
            && let Ok(mut keeping) = self.keeping.try_lock()
        {
            keeping.round(&self.last_round);
            return;
        }
        let _ = self.thread.try_send(());
    }
}

/// Keeps the scrollback of each pane on disk while its program is quiet (see `scrollsave`), when the setting
/// `scrollback_saved` is not 0; when it is, what was kept is taken away. The same round keeps the tapes of the panes
/// that an agent is in (`pane_tape`), by the setting `terminal.pane_tape`. Only for the standalone server: one inside a
/// window is private to it, nothing of it outlives the window, and nothing of it is written. The same round looks whether the server has anything left to keep and ends it when it has not (`end_when_idle`).
/// It has no clock: a round is made when the watch of the panes hands it one (`pace::Rounds`), by the thread that this starts or, while the rounds are short, by the watch itself on its own tick, so the
/// standing server's one timer is the watch's and nothing here wakes the process on its own. What it returns is what the watch gives the rounds by; none for a server that has no such thread.
fn start_saving(server: &Arc<Server>) -> Option<Housekeeping> {
    if !server.standalone {
        return None;
    }
    let (thread, inbox) = mpsc::sync_channel::<()>(1);
    let keeping = Arc::new(Mutex::new(Keeping::new(server.clone())));
    let last_round = Arc::new(AtomicU64::new(NO_ROUND_YET));
    let (own, own_last) = (keeping.clone(), last_round.clone());
    std::thread::Builder::new()
        .name("housekeeping".into())
        .spawn(move || {
            while inbox.recv().is_ok() {
                lock(&own).round(&own_last);
            }
        })
        .ok()?;
    Some(Housekeeping { keeping, thread, last_round })
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The shell that a pane started on this thread is given in place of the user's, for a test that needs one that is slow to start
    /// (`server_slow_shell_tests`). A thread's own, so that no other test of the binary meets it: `launch` starts the pane on the
    /// thread that asked.
    static TEST_SHELL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Starts the shell of a pane: the user's (`pty::spawn`), or in a test the stand-in that this thread was given.
fn spawn_the_shell(cwd: Option<&std::path::Path>, size: Size, extra: &[(&str, String)], spec: &Spawn) -> std::io::Result<pty::Spawned> {
    #[cfg(any(test, test_support))]
    if let Some(shell) = TEST_SHELL.with(|shell| shell.borrow().clone()) {
        return pty::spawn_shell(&shell, cwd, size, extra, spec.history_at_once, &crate::shellint::Plan::default());
    }
    // A program in place of the login shell (`terminal_command`) is that program, or a pane that did not start where `pane_program::STRICT` is on (Windows); a pane that was asked for none is the login shell. Where it is off, a program
    // that cannot start (it went away since the window looked) gives the pane the login shell, as it always did.
    pane_program::start(
        spec,
        pane_program::STRICT,
        |words| {
            // A tab that was opened in a distribution of WSL says its marks as the login shell of a WSL pane does; any other program is started as it was said.
            match crate::os_shell::wsl::marked(words, spec.shell_integration) {
                Some(marked) => {
                    let more: Vec<(&str, String)> = extra.iter().cloned().chain(marked.env.iter().map(|(name, value)| (name.as_str(), value.clone()))).collect();
                    pty::spawn_program(&marked.words, cwd, size, &more)
                }
                None => pty::spawn_program(words, cwd, size, extra),
            }
        },
        || pty::spawn(cwd, size, extra, spec.history_at_once, spec.shell_integration),
    )
}

/// The descriptor of the terminal of a pane, which `procinfo` reads the foreground of. A pane on Windows has none (a console is no file): `procinfo`
/// is given the number of the pane's program instead, which is what it walks the programs under (`procinfo::front_of`).
#[cfg(unix)]
fn terminal_fd(pane: &Pane) -> i32 {
    pane.master.as_raw_fd()
}

#[cfg(windows)]
fn terminal_fd(pane: &Pane) -> i32 {
    pane.pid as i32
}

/// When the ports of a pane were last looked for, and what its program was then: the look is due again when the
/// program is another one (see `facts::ports_due`).
#[derive(Default)]
struct PortsLook {
    at: Option<Instant>,
    changed: Option<Instant>,
    process: Option<String>,
}

/// Every so often, looks at what is running in each pane and tells the
/// windows when it changes. The look at the program in front is made at every tick while a pane is not quiet, and at one tick in thirty while every pane is
/// (`server_pace`): a program that starts in a quiet pane is seen up to twenty-one seconds later.
/// It also gives the housekeeping of the standing server a round (`start_saving`) each time one is due: the sleep of this loop is the one timer that the standing server keeps
/// for its housekeeping, the round is made on the tick while it is short and by the thread that waits on the disk when it is not, and that thread is awake only while it does one.
/// A server that has no such thread passes `None`.
fn watch_panes(watching: std::sync::Weak<Server>, rounds: Option<Housekeeping>) {
    let mut pause = 200;
    let mut handing = pace::Rounds::new();
    // What was last found of the foreground of each pane, so that a program is not asked its name again and again.
    let mut looked: HashMap<u32, procinfo::Looked> = HashMap::new();
    let mut ports_looks: HashMap<u32, PortsLook> = HashMap::new();
    // The program in front of each pane and its folder, as the last look found them: every pane is looked at on each tick while any is not quiet, and while all are one tick in thirty
    // looks and the others take what was kept (`server_pace`).
    // And the group in front of each pane where the look finds it with the program (a Windows: `procinfo::Front::group`), kept with them so that a tick that does not look does not read the system for it either.
    let mut fronts: pace::Fronts<(String, Option<String>, Option<i32>)> = pace::Fronts::new();
    loop {
        std::thread::sleep(Duration::from_millis(pause));
        pause = pace::TICK_MS;
        // The server is held only while it is looked at: one that nobody else holds (an embedded one, whose window is gone) is let go of,
        // and its plugin host ends with it (`Drop for Server`), and so does this loop.
        let Some(server) = watching.upgrade() else {
            return;
        };
        // A round of housekeeping is handed over at most once a second: made here, on this tick, while the rounds are short, and else given to the thread that waits for the disk.
        if handing.due(Instant::now()) && let Some(rounds) = &rounds {
            rounds.hand_over();
        }
        // The panes of closed tabs that were kept alive: one whose seconds are over, or whose program has ended, is ended as a close ends it (`server_keep`).
        server.end_kept(Instant::now());
        let panes: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
        let quiet_after = quiet::quiet_after();
        looked.retain(|id, _| panes.iter().any(|pane| pane.id == *id));
        ports_looks.retain(|id, _| panes.iter().any(|pane| pane.id == *id));
        // What each pane shows at the start of the tick, read under the one lock that the pane gets before its turn: whether it has ended, whether a window looks at it, whether its shell says
        // its own folder, and whether it is quiet (`pace::Sign`).
        let mut every_pane_is_quiet = true;
        let shown: Vec<(bool, bool, bool)> = panes
            .iter()
            .map(|pane| {
                let inner = lock(&pane.inner);
                let over = inner.exited.is_some();
                let at_work = inner.status.as_ref().is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting));
                let sign = pace::Sign::of(inner.silence(), pane.chat.is_some(), inner.chat_over, at_work);
                every_pane_is_quiet &= over || sign.is_quiet();
                (over, !inner.subscribers.is_empty(), inner.taps.cwd.is_some())
            })
            .collect();
        fronts.tick(every_pane_is_quiet, |id| panes.iter().any(|pane| pane.id == id));
        // What a Windows reads to find the program in front of a pane is the list of every program on the computer: read once for this tick, by the first look that needs it, and not once for each pane.
        let mut listed = procinfo::Listed::default();
        for (pane, (over, watched, says_its_own)) in panes.iter().zip(shown) {
            if over {
                continue;
            }
            // A helper that has gone quiet is told of to its parent: a pane with no parent costs one lock of its parent's name and no more.
            server.watch_quiet(pane, quiet_after);
            // A Done that was kept for the plugins that check turns, and that the host never answered, is said as it was.
            server.watch_turn_check(pane);
            // A Manager that has come back, in a pane of this run, hears once of each helper that the last server lost while it was at work
            // (`server_ends`): there was no agent to tell until now.
            if pane.is_manager() {
                server.tell_lost(pane, Instant::now());
            }
            let fd = terminal_fd(pane);
            // The look at the program in front and at the folder is made on a tick that looks, and on one that does not (every pane is quiet) what the last look found is taken: the rest of
            // the visit is made as it always was (`pace::Fronts`).
            let Some((process, cwd, group)) = fronts.of(pane.id, || {
                let front = listed.front(fd, looked.entry(pane.id).or_default())?;
                let (process, cwd) = (front.name, front.cwd);
                // While an agent is in front of the shell that a person began, the folder of the pane is the shell's: an agent can move its own process (omp
                // from the home folder went to `/tmp`, b714) and say nothing of where its Thread is. A pane made with an agent's own command has no such shell
                // and keeps the folder of the program in front (`pane_folder::to_tell`, b712).
                // On Windows the look at the program in front tells no folder, and the folder of a shell is read from the system only where the shell says none of its own
                // (`pane_folder::of_a_silent_shell`): a `cd` of a `cmd` or of a Git Bash that sends no marks moves the pane, as it does on a Unix.
                let shells_folder = || {
                    if cfg!(windows) { pane_folder::of_a_silent_shell(says_its_own, || procinfo::cwd_of(pane.pid as i32)) } else { procinfo::cwd_of(pane.pid as i32) }
                };
                let cwd = pane_folder::to_tell(&process, cwd, shells_folder, pane.started_as_agent);
                let cwd = if cfg!(windows) && cwd.is_none() { shells_folder() } else { cwd };
                Some((process, cwd.map(|dir| dir.to_string_lossy().into_owned()), front.group))
            }) else {
                continue;
            };
            // The ports its programs listen on: looked for while a window looks at the pane, every `facts::PORTS_EVERY` and
            // sooner when its program changed. It reads the processes under the shell, so it is done without the pane's lock.
            let now = Instant::now();
            let look = ports_looks.entry(pane.id).or_default();
            if look.process.as_deref() != Some(process.as_str()) {
                look.process = Some(process.clone());
                look.changed = Some(now);
            }
            let found = (watched && crate::facts::ports_due(look.at, look.changed, now)).then(|| {
                look.at = Some(now);
                procinfo::listening_ports(pane.pid as i32)
            });
            // The shell is in front again: whatever agent said how it was,
            // it is gone. A Windows has the group in what its look found (or kept), a Unix asks its terminal.
            let in_front = group.or_else(|| procinfo::foreground_group(fd));
            let at_the_prompt = in_front == Some(pane.pid as i32);
            // Which program that is, by what its name cannot say (its group and the moment it began), read before the lock is taken and not at all for the pane's own program (`front`).
            let seen = in_front.map(|leader| front::Seen::of(leader, pane.pid as i32));
            // Whether the program waits for a password: its echo is off while the line is read. One read of the pty's settings, with no lock.
            let password = pty::waits_for_a_password(&pane.master);
            // In front is not enough: a shell that still reads its startup files is in front too, with the terminal as the system made it
            // (`line_is_over`), so it is told from one at its prompt by the echo, read before the lock is taken.
            let idle = at_the_prompt && terminal_is_at_rest(fd);
            let mut inner = lock(&pane.inner);
            // When the shell was last found in front, and idle there, for an agent that ended without a word (`PaneInner::agent_state`).
            inner.shell_in_front_at = at_the_prompt.then_some(now);
            // A pseudo-console has no echo flag to read (`terminal_is_at_rest`): what the pane printed since the line was typed tells there (`shell_is_idle`), and where the cursor stands.
            let quiet = if cfg!(windows) { inner.quiet_at_a_prompt() } else { None };
            inner.shell_idle_at = shell_is_idle(at_the_prompt, idle, quiet).then_some(now);
            // A program that described its screen and was killed never closed it: with the shell back, it is gone.
            if at_the_prompt && inner.tsp.as_ref().is_some_and(|tsp| tsp.is_live()) {
                if let Some(tsp) = inner.tsp.as_mut() {
                    tsp.reset();
                }
                inner.set_ask(pane.id, None);
                inner.broadcast_native(pane.id, vec![crate::tsp::Native::Snapshot { structured: false, surfaces: Vec::new() }]);
            }
            let forgotten = at_the_prompt && inner.status.is_some();
            // An agent that was at work and is gone, with its shell in front again, is a helper that stopped without a word (`server_ends`): the Manager is
            // told after a short grace, for the word that ends a turn may still be on its way. A Thread is no shell: its own program is in front.
            let back = if forgotten && pane.chat.is_none() { inner.at_work() } else { None };
            // An agent that never said a word and whose program is over is no helper at work, and has no word to tell its end (`ends::Unstarted`).
            let unstarted = inner.unstarted_to_tell();
            // What a program said of its own state goes with the program: the shell in front again is the end of it, as it is of a hook's word.
            if at_the_prompt {
                inner.voice.forget();
            } else if inner.voice.is_pending() {
                // A word that a gap held back is told when the gap is over: a program that has gone quiet says nothing that would tell it
                // (`program_status::Voice`).
                server.tell_program_status(pane, &mut inner);
            }
            let ports_changed = found.as_ref().is_some_and(|ports| *ports != inner.ports);
            // A shell that says where it is (`read_pane` told the plugins) is not asked again: only one that is silent is looked at here.
            let cwd_changed_to =
                if inner.taps.cwd.is_none() { plugins_told_of_cwd(&mut inner.plugin_cwd, cwd.as_deref()) } else { None };
            let cwd = inner.folder_to_tell(cwd);
            // The number of the program in front is another: the first look gives the windows the one to compare the next with, and a program that took the front of one of the same name (between two looks,
            // with no shell seen between and no mark of its line) makes it another, which is told as the change it is.
            let front_moved = seen.is_some_and(|seen| inner.front.look(seen));
            if inner.process != process
                || inner.cwd != cwd
                || forgotten
                || ports_changed
                || inner.password != password
                || front_moved
            {
                let folder_moved = inner.cwd != cwd;
                inner.process = process;
                inner.cwd = cwd;
                inner.password = password;
                if let Some(ports) = found {
                    inner.ports = ports;
                }
                if forgotten {
                    inner.status = None;
                    inner.done_held = None;
                    inner.own_state = None;
                    inner.trail.clear();
                    inner.tracker = Tracker::default();
                }
                let reply = pane.info_reply(&inner);
                inner.broadcast_reply(&reply);
                // A script that listens is told that the folder moved, and that the agent's word went with the agent (`server_events`).
                if folder_moved {
                    server.tell_event(wire::EventKind::Cwd, pane, &inner);
                }
                if forgotten {
                    server.tell_event(wire::EventKind::State, pane, &inner);
                }
            }
            drop(inner);
            if let Some(was) = back {
                server.tell_shell_back(pane, was, ends::SHELL_BACK_GRACE);
            }
            if unstarted {
                server.tell_unstarted(pane, ends::SHELL_BACK_GRACE);
            }
            if let Some(dir) = cwd_changed_to {
                server.notify_plugin_event(crate::plugin_proto::PluginEvent::CwdChanged {
                    pane: pane.id,
                    ts: crate::plugin_host::now_ms(),
                    cwd: dir,
                });
            }
            server.flush_parent_inbox(pane.id, now);
        }
        // Two helpers of one Manager in Worktrees of one repository: whether they changed the same file (one look, git only when it is due).
        server.watch_overlap(&panes);
    }
}

// ---- running ---------------------------------------------------------------

/// What a window is told when it asks for the list of plugins and the host does not answer: the list is not made up of nothing.
const PLUGIN_HOST_SILENT: &str = "the plugin host did not answer in time";

/// A server inside this process, for one window. It hosts the plugins at once, as the standalone server does: where it is the only server (a scripted run, `CURSIO_PERSIST=0`, the fallback of a
/// standalone server that was not there) the plugins that are on run in it from the start.
pub fn embedded() -> UnixStream {
    serve_inside(inside_server(true))
}

/// A server inside this process for a window that has the standalone server beside it (the Quick Terminal's panel), which hosts the plugins. A second host over the same folder would start every
/// enabled plugin with a program a second time, and the two would write one `kv.json`, `log.txt` and `approved.json` over each other: this one starts its host on the first plugin request and
/// not before (`plugin_host`), and a window that joins does not make it start (`started_plugin_host`).
pub fn embedded_private() -> UnixStream {
    serve_inside(inside_server(false))
}

/// The server of `embedded` and `embedded_private`, before anything serves it: with its plugin host started when `plugins_at_once`.
fn inside_server(plugins_at_once: bool) -> Arc<Server> {
    let server = Server::new(false);
    if plugins_at_once {
        let _ = server.plugin_host();
    }
    server
}

/// Serves one window from a server inside this process; the window's end of the line.
fn serve_inside(server: Arc<Server>) -> UnixStream {
    let (window, serving) = UnixStream::pair().expect("a socket pair");
    start_watching(&server);
    std::thread::Builder::new()
        .name("embedded server".into())
        .spawn(move || server.serve(serving))
        .expect("a thread");
    window
}

fn start_watching(server: &Arc<Server>) {
    start_watching_handing(server, None);
}

/// The watch of the panes that also hands rounds to the housekeeping thread of the standing server (`start_saving`).
fn start_watching_handing(server: &Arc<Server>, rounds: Option<Housekeeping>) {
    let server = Arc::downgrade(server);
    std::thread::Builder::new()
        .name("process watch".into())
        .spawn(move || watch_panes(server, rounds))
        .ok();
}

#[cfg(unix)]
static SHUTDOWN_SIGNAL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
#[cfg(unix)]
static SIGNAL_PIPE_W: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

#[cfg(unix)]
extern "C" fn on_shutdown_signal(sig: libc::c_int) {
    SHUTDOWN_SIGNAL.store(sig, Ordering::Release);
    let fd = SIGNAL_PIPE_W.load(Ordering::Acquire);
    if fd >= 0 {
        let byte = [sig as u8];
        // SAFETY: `write` on a valid pipe fd with a 1-byte stack buffer is async-signal-safe.
        unsafe {
            let _ = libc::write(fd, byte.as_ptr().cast(), 1);
        }
    }
}

/// How long the server gives the programs of its panes to end after it has hung them up, before it kills what is left: as long as a closed pane's program
/// is given. A Cursio that is quit while an agent is at work hangs up the program that holds the agent's group, and the handler of that hang-up stands the
/// holder down, asks the group to end and kills what is left a second later (`acp::cli::ended_by`); a kill of the program before that second is over leaves
/// the handler no time to kill the group, and what the agent started outlives the quit. A program that ends sooner is not waited for.
pub const PROGRAMS_END_WITHIN: Duration = Duration::from_secs(2);

/// Waits until `all_ended` says so, looking every 10 ms, for at most `grace`: a server whose programs have all ended is not kept for the rest of it.
pub fn wait_for_programs(grace: Duration, mut all_ended: impl FnMut() -> bool) {
    let until = Instant::now() + grace;
    while Instant::now() < until && !all_ended() {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The pipe that a signal is written to and the thread of `install_shutdown_signals` reads: read end first, write end second.
///
/// Both ends are marked close-on-exec. A pipe that is not is held by every program a pane starts (`pty` closes nothing above 2 between the fork and the exec): its program could take
/// the byte that a signal wrote, so that the server never heard its own stop, and could end the server with one byte written to the other end (b1420).
#[cfg(unix)]
fn shutdown_pipe() -> Option<[libc::c_int; 2]> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: `pipe` initializes two valid file descriptors on success.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return None;
    }
    for fd in fds {
        // SAFETY: a plain `fcntl` on a descriptor that was just made, and is ours. This runs once, as the server begins, before a pane has been started.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    Some(fds)
}

#[cfg(unix)]
fn install_shutdown_signals(server: &Arc<Server>) {
    if let Some(fds) = shutdown_pipe() {
        SIGNAL_PIPE_W.store(fds[1], Ordering::Release);
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            // SAFETY: `on_shutdown_signal` is async-signal-safe.
            unsafe {
                libc::signal(sig, on_shutdown_signal as *const () as libc::sighandler_t);
            }
        }
        let read_fd = fds[0];
        let server = server.clone();
        std::thread::Builder::new()
            .name("shutdown signals".into())
            .spawn(move || {
                let mut buf = [0_u8; 1];
                // SAFETY: blocking `read` on the signal self-pipe wakes immediately when any signal arrives.
                let n = unsafe { libc::read(read_fd, buf.as_mut_ptr().cast(), 1) };
                if n > 0 || SHUTDOWN_SIGNAL.load(Ordering::Acquire) != 0 {
                    server.shutdown();
                }
            })
            .ok();
    }
}

/// Windows has no signals to catch: the system ends a program whose console is closed, which is how the server there stops with its
/// session, and a clean stop is what `cursio --kill-server` asks over the socket.
#[cfg(windows)]
fn install_shutdown_signals(_server: &Arc<Server>) {}

/// The folder where the server keeps its sockets, its sessions and its log, for the user alone: made so, and tightened when a command
/// that came first (a plugin, a worktree: they make the folders they need with the usual mode) left it wider. Much of what is kept in it has
/// no mode of its own (the log, the scripts of the shell integration, the folders of the plugins), and is private because this folder is.
#[cfg(unix)]
pub fn make_data_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// The same folder where there is no mode to give: the data folder of a Windows user is under the profile (`%LOCALAPPDATA%`), which every
/// other account is shut out of by the access list that it inherits, so that nothing in it needs a mode of its own either.
#[cfg(windows)]
pub fn make_data_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// The file in the data folder that holds the pid of the standalone server on Windows, which has no `ps` that a person could ask and no process
/// group to find it by (`cursio doctor` and a forced stop read it; the key file beside it says the same pid, but is the socket's and not this).
#[cfg(windows)]
const PID_FILE: &str = "server.pid";

/// Writes the pid of this server to `PID_FILE` in `dir`, once it holds the socket: the one that wins the claim is the one that is named, which
/// the process that started it could not say (a second server that is started at the same moment ends at once and names nobody).
#[cfg(windows)]
fn note_pid(dir: &std::path::Path) {
    let _ = crate::atomic_file::write(&dir.join(PID_FILE), std::process::id().to_string().as_bytes(), crate::atomic_file::PRIVATE);
}

/// The standalone server: listens on the socket until there is nothing left
/// to keep.
pub fn run_daemon() -> std::io::Result<()> {
    let dir = config::data_dir();
    make_data_dir(&dir)?;
    let path = config::socket_path();

    // Only one server at a time: if another has the socket, this one has nothing to do (`server_claim`). The turn is held until this one ends.
    let (listener, _turn) = match claim::claim(&path)? {
        claim::Claim::Theirs => {
            eprintln!("cursio: a session server already has {}; this one ends", path.display());
            return Ok(());
        }
        claim::Claim::Mine { listener, _turn } => (listener, _turn),
    };

    #[cfg(windows)]
    note_pid(&dir);
    // The tapes that a server left when it was killed are of panes that are gone: this one has none yet.
    pane_tape::sweep(&dir);
    // A file that a turn into another build left, which no server will read now (`server_swap`).
    swap::forget_leftover(&dir);
    let server = Server::new(true);
    // Who started whom is read before any pane is: a helper that was open when the last server went is Lost, and a Manager is known again.
    server.remember_in(&dir);
    // The workflow runs of the last server: a run that worked then is interrupted now, and waits for its agent to take it up again.
    server.workflows_in(&dir);
    serve_standalone(server, listener, _turn, dir)
}

/// The standalone server that takes the place of another build of itself with the panes running, from the file that the old one handed over (`server_swap`). On a system where a program cannot be put over a running one
/// there is no such file, and this says so.
pub fn run_daemon_resumed(file: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    return swap::run_resumed(file);
    #[cfg(not(unix))]
    {
        let _ = file;
        Err(std::io::Error::other("this system does not turn a running server into a new build"))
    }
}

/// What `cursio --resume-formats` prints: the layouts of the handover file that this build reads and the language of its wire, as one line of JSON (`server_swap`).
pub fn resume_formats_line() -> String {
    swap::formats_line()
}

/// What a standalone server does once it holds its socket and its panes, as a new one or as the one that took the place of another build of itself (`swap::run_resumed`): the plugin host, the signals, the watches, the
/// schedules, the thread that ends the server when there is nothing left to keep, and the loop that takes the connections, which is what ends this call.
fn serve_standalone(server: Arc<Server>, listener: UnixListener, turn: Option<std::fs::File>, dir: PathBuf) -> std::io::Result<()> {
    // The socket and the turn are held as long as the server lives, and are what a turn into another build hands over (`server_swap`).
    #[cfg(unix)]
    server.swap.inherits(listener.as_raw_fd(), turn.as_ref().map(|file| file.as_raw_fd()));
    let _turn = turn;
    let _ = server.plugin_host();
    install_shutdown_signals(&server);
    // The watch of the panes is the one timer of the housekeeping: it makes a round once a second itself while the rounds are short and hands the thread of `start_saving` the others, and that thread keeps no clock of its own.
    let rounds = start_saving(&server);
    start_watching_handing(&server, rounds);
    // The schedules of the config are kept by this server: it is the one that runs when no window is open.
    crate::scheduler::standing();

    // Ends itself once nothing is left to keep: each round of the housekeeping looks (`end_when_idle`).

    let ended = serve_connections(
        listener.incoming(),
        |stream| {
            // Only the user who started the server may talk to it: a socket is a shell.
            if !crate::peer::same_user(&stream) {
                return;
            }
            let server = server.clone();
            std::thread::Builder::new()
                .name("client reads".into())
                .spawn(move || server.serve(stream))
                .ok();
        },
        std::thread::sleep,
    );
    // A listener that is dead ends the server (its caller says why). What the server keeps is written once more first, as it is where it ends for having nothing left to keep; the socket and the
    // pid file are not taken away, for a socket that no longer is this one's may be another server's.
    if ended.is_err() {
        let _ = server.flush_all_atomic(&dir);
        pane_tape::sweep(&dir);
    }
    ended
}

/// Whether the server has nothing left to keep at this look. No pane that runs is what it keeps first of all: a pane is the person's work and is never ended by this. Where none runs, the server
/// is kept by a window that is connected and by a schedule that is on, unless its program file is gone: a person who took Cursio away is left otherwise with a server that holds the sockets and
/// runs schedules of a program that is not there.
fn nothing_to_keep(pane_runs: bool, window_connected: bool, schedule_on: bool, program_gone: bool) -> bool {
    !pane_runs && (program_gone || (!window_connected && !schedule_on))
}

/// How long the server has had nothing to keep before it ends itself. It is longer than the look of the schedules' thread while no schedule is on (`scheduler::IDLE_TICK`), so that a schedule that was just
/// switched on is heard of before the server is gone.
const IDLE_BEFORE_EXIT: Duration = Duration::from_secs(4);

/// How long the server has had nothing to keep, as of this look: none while the look finds something, and else the time since the first of the looks that found nothing in a row (`since`).
fn empty_for(since: &mut Option<Instant>, empty: bool, now: Instant) -> Duration {
    if !empty {
        *since = None;
        return Duration::ZERO;
    }
    now.saturating_duration_since(*since.get_or_insert(now))
}

/// The look that ends the standing server once nothing has been left to keep for `IDLE_BEFORE_EXIT`: no panes, no window and no schedule that is on; or no pane while the program file of this server is gone.
/// It is made at each round of the housekeeping, about once a second, and the wait is counted in time, not in looks.
fn end_when_idle(server: &Server, program: Option<&std::path::Path>, empty_since: &mut Option<Instant>) {
    // The panes are copied first: a pane's lock is waited for, and the list is not held meanwhile.
    let panes: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
    let live = panes.iter().any(|pane| lock(&pane.inner).exited.is_none());
    let empty = nothing_to_keep(live, !lock(&server.clients).is_empty(), crate::scheduler::keeps_server(), program_is_gone(program));
    if empty_for(empty_since, empty, Instant::now()) >= IDLE_BEFORE_EXIT {
        let _ = server.flush_all_atomic(&config::data_dir());
        pane_tape::sweep(&config::data_dir());
        let _ = std::fs::remove_file(config::socket_path());
        #[cfg(windows)]
        let _ = std::fs::remove_file(config::data_dir().join(PID_FILE));
        std::process::exit(0);
    }
}

/// Whether the file that this server was started from is not there any more. A file that cannot be asked about (the answer is an error, not "no such file") and a path that is not known are
/// not a program that is gone: the server stays where it cannot tell.
fn program_is_gone(program: Option<&std::path::Path>) -> bool {
    program.is_some_and(|program| matches!(program.try_exists(), Ok(false)))
}

#[cfg(test)]
#[path = "server_program_gone_tests.rs"]
mod program_gone_tests;

/// How long the loop that takes connections rests after the first accept that failed, and the most that it rests after any: the rest doubles for each accept in a row that fails. An accept that
/// fails because the system has no descriptor to give (too many files open) fails again at once, and a loop that does not rest is a whole processor spent on it; one that has to wait for a
/// descriptor to come back is not served by a rest of a few moments, and five seconds is as long as a person waits for a window that is not answered.
const ACCEPT_REST_FIRST: Duration = Duration::from_millis(20);
const ACCEPT_REST_MOST: Duration = Duration::from_secs(5);

/// How many accepts in a row may fail before the loop that takes connections ends. A listener whose socket is gone (its folder was taken away, its file was replaced) fails on every call for
/// ever; a server that rests and asks again for ever is a process that is up and serves nobody, while whoever started it waits for it. At the longest rest that is three and a half minutes
/// of trying, and a descriptor that is not there for that long is not coming back.
const ACCEPT_FAILURES_MOST: u32 = 50;

/// How long the loop rests after the `failures`-th accept in a row that failed.
fn accept_pause(failures: u32) -> Duration {
    ACCEPT_REST_FIRST.saturating_mul(1u32 << failures.min(16)).min(ACCEPT_REST_MOST)
}

/// Takes the connections of `incoming` one after the other and gives each to `serve`; `rest` is how a failed accept waits before the next. Ends with the error of the listener once
/// `ACCEPT_FAILURES_MOST` accepts in a row have failed, for the caller to say (a connection that is taken ends the run).
fn serve_connections(incoming: impl Iterator<Item = std::io::Result<UnixStream>>, mut serve: impl FnMut(UnixStream), mut rest: impl FnMut(Duration)) -> std::io::Result<()> {
    let mut failures = 0u32;
    for stream in incoming {
        match stream {
            Ok(stream) => {
                failures = 0;
                serve(stream);
            }
            Err(error) => {
                failures = failures.saturating_add(1);
                if failures >= ACCEPT_FAILURES_MOST {
                    return Err(std::io::Error::new(
                        error.kind(),
                        format!("no connection could be taken, {failures} times in a row; the last said: {}", crate::io_words::why(&error)),
                    ));
                }
                rest(accept_pause(failures - 1));
            }
        }
    }
    Ok(())
}

// ---- the window's side of starting one ---------------------------------------

/// Connects to the standalone server if it is running, and says so if not.
pub fn connect_existing() -> std::io::Result<UnixStream> {
    UnixStream::connect(config::socket_path())
}

/// Connects to the standalone server, starting it if it is not running.
pub fn connect() -> std::io::Result<UnixStream> {
    connect_starting(start_daemon)
}

/// `connect`, with the start of the server that is given: a test has no program to start it with.
fn connect_starting(start: impl FnOnce() -> std::io::Result<()>) -> std::io::Result<UnixStream> {
    let path = config::socket_path();
    // A path that does not fit a socket would start a server that cannot bind it, and wait three seconds for it (b231).
    if let Some(problem) = config::socket_path_problem(&path) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, problem));
    }
    // Windows: a server that is running with the token of an administrator (an older program started it) is not the server of a program that is not one (`os_token`).
    #[cfg(windows)]
    let (server_is_elevated, this_program_is_elevated) = (|| crate::os_token::server_is_elevated(&path.with_file_name(PID_FILE)), crate::os_token::is_elevated);
    #[cfg(not(windows))]
    let (server_is_elevated, this_program_is_elevated) = (|| Ok(false), || Ok(false));
    connect_with(&path, server_is_elevated, this_program_is_elevated, start, END_WAIT)
}

/// How long a server that was asked to end (it hangs up its panes, waits a quarter of a second for them and ends them) is waited for, to be told and to end.
const END_WAIT: Duration = Duration::from_secs(15);

/// The steps of `connect` for the socket at `path`, with what looks at the token of the server that is running, what looks at this program's, what starts a server, and how long a server
/// that is to end is waited for: a test has a server of its own to find, and none that is elevated. A server that is running is the one that is used, but for one that is elevated
/// when this program is not (`os_token`): that one is asked to end and waited for, and the one that `start` starts is used in its place.
fn connect_with(
    path: &std::path::Path,
    server_is_elevated: impl FnOnce() -> std::io::Result<bool>,
    this_program_is_elevated: impl FnOnce() -> std::io::Result<bool>,
    start: impl FnOnce() -> std::io::Result<()>,
    end_within: Duration,
) -> std::io::Result<UnixStream> {
    if let Ok(stream) = UnixStream::connect(path) {
        if !ends_the_running_server(server_is_elevated, this_program_is_elevated) {
            return Ok(stream);
        }
        drop(stream);
        end_running(path, end_within)?;
    }
    start()?;
    wait_for_socket(path)
}

/// Whether a server that is running is ended before it is used (`os_token`). Only Windows has tokens of two levels, and `os_token` is built there and in the tests that stand in for it:
/// anywhere else a server that is running is the one that is used.
#[cfg(any(windows, any(test, test_support)))]
fn ends_the_running_server(server_is_elevated: impl FnOnce() -> std::io::Result<bool>, this_program_is_elevated: impl FnOnce() -> std::io::Result<bool>) -> bool {
    crate::os_token::ends_the_running_server(server_is_elevated, this_program_is_elevated)
}

#[cfg(not(any(windows, any(test, test_support))))]
fn ends_the_running_server(_server_is_elevated: impl FnOnce() -> std::io::Result<bool>, _this_program_is_elevated: impl FnOnce() -> std::io::Result<bool>) -> bool {
    false
}

/// What a server that was asked to end and did not leaves a person to do (the words are `os_token`'s, which Windows builds; elsewhere no server is ever asked).
#[cfg(any(windows, any(test, test_support)))]
fn did_not_end() -> std::io::Error {
    crate::os_token::did_not_end()
}

#[cfg(not(any(windows, any(test, test_support))))]
fn did_not_end() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::TimedOut)
}

/// Asks the server at `path` to end, and waits until it has: its key file is gone, or nothing answers at it. A server that has not within `within` is an error, and nothing is started
/// beside it.
fn end_running(path: &std::path::Path, within: Duration) -> std::io::Result<()> {
    // A server that is gone by the time it is asked has ended, which is what is wanted.
    let _ = ask_at(path, Request::Shutdown, within);
    let until = Instant::now() + within;
    while path.exists() && UnixStream::connect(path).is_ok() {
        if Instant::now() >= until {
            return Err(did_not_end());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

const CONNECT_LOOKS: usize = 167;

fn connect_pause(attempt: usize) -> Duration {
    match attempt {
        0 => Duration::ZERO,
        1..=50 => Duration::from_millis(2),
        _ => Duration::from_millis(25),
    }
}

fn wait_for_socket(path: &std::path::Path) -> std::io::Result<UnixStream> {
    wait_for_socket_with(path, std::thread::sleep)
}

/// The wait for the socket, with the sleeping given: a test counts the pauses and sleeps none, so that how soon the socket is joined
/// is a fact of the schedule (`connect_pause`) and not of how quickly the machine starts a thread.
fn wait_for_socket_with(path: &std::path::Path, mut sleep: impl FnMut(Duration)) -> std::io::Result<UnixStream> {
    let mut last = None;
    for attempt in 0..CONNECT_LOOKS {
        let pause = connect_pause(attempt);
        if !pause.is_zero() {
            sleep(pause);
        }
        match UnixStream::connect(path) {
            Ok(stream) => return Ok(stream),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("the session server did not start")))
}

#[cfg(test)]
#[path = "server_connect_tests.rs"]
mod connect_tests;

/// Parking a pane (`Request::Park`, t3): what the server says of a parked pane, and that nothing else of the pane changes.
#[cfg(test)]
#[path = "server_park_tests.rs"]
mod park_tests;

/// A pane that a window floats over its tab (`Request::Float`, `build81`): the one word the server keeps of it, and that nothing else changes.
#[cfg(test)]
#[path = "server_float_tests.rs"]
mod float_tests;

/// The presses of a Stop for the agent in a pane: one, and for OpenCode two a gap apart (`Server::interrupt`).
#[cfg(test)]
#[path = "server_stop_presses_tests.rs"]
mod stop_presses_tests;

/// What an idle server asks of its panes: nothing, while nothing waits for them (`flush_parent_inbox`, `flush_held_inputs`).
#[cfg(test)]
#[path = "server_idle_tests.rs"]
mod idle_tests;

/// A pane that nobody has looked at for a while lets its old history go, and has it back before anyone looks again.
#[path = "server_light.rs"]
mod light;

/// The programs of a closed tab stay alive for a while, in no window, and are ended as a close ends them when the time is over (`Request::Keep`).
#[path = "server_keep.rs"]
mod keep;

/// What the server says and does of a kept pane: told to every window, kept out of a window that comes up, ended at the deadline and when its program ends, and taken back.
#[cfg(test)]
#[path = "server_keep_tests.rs"]
mod keep_tests;

/// The pace at which a kept pane is read: a program that floods waits at its full terminal, and a program that prints a little is not held back.
#[cfg(test)]
#[path = "server_keep_pace_tests.rs"]
mod keep_pace_tests;

/// What the width of a pane does to its history: fewer rows when it is made wider, more when it is made narrower, and no more than its width allows when it is woken.
#[cfg(test)]
#[path = "server_history_tests.rs"]
mod history_tests;

/// The tape of an agent's pane: which panes have one, what is put on it, and what the saving thread does about the tapes.
#[path = "server_tape.rs"]
mod tape;

/// What a pane holds for its program to read, and the answers that are not made when it holds too much (b2684).
#[path = "server_unread.rs"]
mod unread;

/// What `explain` says of a pane's screen: a choice, a spinner, the prompt of a shell or of an agent's box, a turn that was stopped (`fix203` t5).
#[path = "server_prompt.rs"]
mod prompt;

/// That reading on the screens that the agents really draw, and on the rows of a shell.
#[cfg(test)]
#[path = "server_prompt_tests.rs"]
mod prompt_tests;

/// What it says of a pane whose agent is omp, in each of the eight shapes that omp draws its box in.
#[cfg(test)]
#[path = "server_prompt_omp_tests.rs"]
mod prompt_omp_tests;

/// A helper that has shown nothing for 15 minutes: its parent is told once for the quiet spell, and the windows say how long on its card.
#[path = "server_quiet.rs"]
mod quiet;

/// Two helpers of one Manager whose Worktrees changed the same file: when it is asked, and who is told (b28).
#[path = "server_overlap.rs"]
mod overlap;

/// How often the watch of the panes looks at the program in front of each pane: at every tick while a pane is not quiet, and one tick in thirty while every pane is.
#[path = "server_pace.rs"]
mod pace;

/// Which program is in front of a pane by its group and the moment it began, so that a program that takes the front under the same name is another one to the windows (`Reply::Info::front`).
#[path = "server_front.rs"]
mod front;

/// The stage a Thread is in and since when, for `agent explain` (fix209): the last that the programs of the pane noted and the last it was heard to say.
#[path = "server_stage.rs"]
mod stage;

/// What `agent explain` says of that stage: the last note, what was heard, the newer of the two, and the words and the JSON (fix209).
#[cfg(test)]
#[path = "server_stage_tests.rs"]
mod stage_tests;

/// The lightening of a pane: what comes back is what went, line for line, and nothing is let go of that a window might be looking at.
#[cfg(any(test, test_support))]
#[path = "server_light_tests.rs"]
mod light_tests;

/// A pane that a window is attached to is lightened too once it has been quiet for the grace, and every way in to its rows brings it back first.
#[cfg(test)]
#[path = "server_light_attached_tests.rs"]
mod light_attached_tests;

/// What the server holds for panes with a long history: a measurement that is run by hand (the tests in it end at once unless a variable is set), for the choice of a default.
#[cfg(test)]
#[path = "server_scrollback_memory_tests.rs"]
mod scrollback_memory;

/// What the housekeeping does about the memory of panes that were closed: it asks the allocator for the free pages once, when the closing has stopped, and never while no pane goes.
#[cfg(all(test, feature = "gui"))]
#[path = "server_gone_panes_tests.rs"]
mod gone_panes_tests;

/// The loop that looks at the panes holds its server only for a look, so a server that nobody else holds is dropped and its plugin host ends.
#[cfg(test)]
#[path = "server_watch_tests.rs"]
mod watch_tests;

/// A window's own `Resend` is not a person typing: an agent's prompt a moment after it is not refused for it (b110).
#[cfg(test)]
#[path = "server_resend_tests.rs"]
mod resend_tests;

/// The setting `scrollback_saved` as the saving thread lives it: off takes away what the server kept, on keeps what is quiet.
#[cfg(test)]
#[path = "server_scroll_setting_tests.rs"]
mod scroll_setting_tests;

/// The tape of an agent's pane as the server lives it: which panes are taped, and what a closed pane and a switched-off setting take away.
#[cfg(test)]
#[path = "server_tape_tests.rs"]
mod tape_tests;

/// `Request::ReadAt` as the server answers it: the screen of an agent's pane as it stood, and the reason when there is none to give.
#[cfg(test)]
#[path = "server_read_at_tests.rs"]
mod read_at_tests;

/// `Request::TapeAt` as the server answers it: how far an agent's tape goes, when its program began to print again, and the screen of a time as a picture that a window draws.
#[cfg(test)]
#[path = "server_tape_at_tests.rs"]
mod tape_at_tests;

/// A start that names a parent the server never gave (b177): the number is taken as this server's own pane, and the caps, the report and
/// the idempotence key all follow it. Why `cursio agent start|spawn|tab new --machine` do not send the number of a pane of this computer.
#[cfg(test)]
#[path = "server_remote_parent_tests.rs"]
mod remote_parent_tests;

/// The watch for a helper that has shown nothing for 15 minutes (b27): quiet after the limit and not before, told once for a spell, never for a pane
/// without a parent or one that asks, and what each kind of parent receives.
#[cfg(test)]
#[path = "server_quiet_tests.rs"]
mod quiet_tests;

/// The watch of the panes that looks at the programs in front of them at every tick while a pane is not quiet and one in thirty while every pane is, and the program that a
/// quiet pane starts, which it sees up to twenty-one seconds later.
#[cfg(test)]
#[path = "server_pace_tests.rs"]
mod pace_tests;

/// The housekeeping of the standing server has no timer of its own: the watch of the panes hands it a round, so the process at rest is woken by the watch and by the look of the schedules' thread only.
#[cfg(test)]
#[path = "server_rounds_tests.rs"]
mod rounds_tests;

/// What an agent may press at a helper's ask (the owner's `orch_power` A of 2026-10-24): it answers the helper's questions, may refuse its
/// asks and may read them, but what a helper asks to be allowed is the user's to allow (`gate_input`, `guard_answer`).
#[cfg(test)]
#[path = "server_answer_guard_tests.rs"]
mod answer_guard_tests;

/// The two doors a plugin had that an agent does not: its `agents.answer` at a helper's permission ask, and its `agents.start` and `panes.spawn`
/// at the power of the agent that is the Manager (a plugin can be written by an agent, so its request is an agent's).
#[cfg(test)]
#[path = "server_plugin_doors_tests.rs"]
mod plugin_doors_tests;

/// A job of a plugin whose thread was not made, or died, still ends for the window that was told it began (`run_plugin_job`).
#[cfg(test)]
#[path = "server_plugin_job_tests.rs"]
mod plugin_job_tests;

/// Two helpers whose Worktrees changed one file (b28): who is asked and when, what the cards and the Manager are told, and how often.
#[cfg(test)]
#[path = "server_overlap_tests.rs"]
mod overlap_tests;

/// A helper never starts with more power than its Manager (the owner's `orch_power` A of 2026-10-24): the one look at the top of `handle` at
/// what a `Launch` or an `OpenTab` of an agent asks for (`vendors::power` says what a line asks for and what a Manager is).
#[path = "server_power.rs"]
mod power_cap;
pub use power_cap::{as_lines, typed_keys_read, typed_text_read};

/// What that look refuses and what it lets through, at the door itself and before any pane is made.
#[cfg(test)]
#[path = "server_power_tests.rs"]
mod power_cap_tests;

/// The same rule card by card: the widest start word of each agent, and the words that fix120 added (`server_power_flags_tests.rs`).
#[cfg(test)]
#[path = "server_power_flags_tests.rs"]
mod power_cap_flags_tests;

/// The mode that omp's own protocol is started in (`--mode rpc` or `--mode rpc-ui`, fix187 t4) is no power: the same rule, the same answers.
#[cfg(test)]
#[path = "server_power_rpc_ui_tests.rs"]
mod power_cap_rpc_ui_tests;

/// A Return in the line of a start ends a command as a new line does: the cap reads the one as it reads the other.
#[cfg(test)]
#[path = "server_power_cr_tests.rs"]
mod power_cr_tests;

/// A line that an agent or a plugin types into a person's plain shell is a start, and is held to its Manager's power as a start is (b2680).
#[cfg(test)]
#[path = "server_typed_start_tests.rs"]
mod typed_start_tests;

/// A program that asks the terminal and never reads the answers holds at most what the pane may hold (b2684).
#[cfg(test)]
#[path = "server_reply_flood_tests.rs"]
mod reply_flood_tests;

/// Who else is attached to this server: the windows that said `Request::Away` are told how many others there are, how many of those are away and for how long (b3716).
#[path = "server_presence.rs"]
mod presence;

/// What each window is told of the others, when, and that a window of an older build is told nothing.
#[cfg(test)]
#[path = "server_presence_tests.rs"]
mod presence_tests;

/// Which ground the programs chose their colours for, and which windows are drawn on the other one: the windows that say their ground with their palette are told (b4939).
#[path = "server_appearance.rs"]
mod appearance;

/// What each window is told of that ground, when, and that a window that says none is told nothing.
#[cfg(test)]
#[path = "server_appearance_tests.rs"]
mod appearance_tests;

/// A shell that is started anew in the place of the pane that held it (`build81`, f6, `Request::Restart`): the folder, the name, the parent and the
/// helpers of the old pane go to the new one, and what the old one showed stays above a quiet mark.
#[path = "server_restart.rs"]
mod restart;

/// What the restart does at the server: the refusals, the carried lines, the order in which the windows are told and what the greeting says.
#[cfg(test)]
#[path = "server_restart_tests.rs"]
mod restart_tests;

/// What two asks, or an ask and a close, at the same moment do to a restart (b4585).
#[cfg(test)]
#[path = "server_restart_race_tests.rs"]
mod restart_race_tests;

/// A Stop that an agent says while a helper of its own is still at work is kept until the last helper ends (b226): the pane is not Done, and
/// the person is not told it finished, while the work goes on.
#[path = "server_held.rs"]
mod held;

/// What the hook lines of Claude Code come to at the server's door while a helper is at work, and what the window attached to the pane is told.
#[cfg(test)]
#[path = "server_held_tests.rs"]
mod held_tests;

/// Words that answer a question are typed once for the count of what the agent had said that they were written for: sent again after a word back that was lost, they are told `Ok` and not typed twice.
#[path = "server_typed_once.rs"]
mod typed_once;

#[cfg(test)]
#[path = "server_typed_once_tests.rs"]
mod typed_once_tests;

/// How the server ends without waiting for anything for ever: the three words to a program, the times that bound what is written and read first, the ceiling of a standalone server, and a second ask that waits for the first.
#[path = "server_hard_end.rs"]
mod hard_end;

#[cfg(test)]
#[path = "server_hard_end_tests.rs"]
mod hard_end_tests;

/// Who may be the session server of a folder: the claim of the socket that two servers started together cannot both win (b228).
#[path = "server_claim.rs"]
mod claim;
/// Servers that come to one socket together, one that is already there, and a socket that nobody answers at.
#[cfg(test)]
#[path = "server_claim_tests.rs"]
mod claim_tests;
/// Fewer rows keep the prompt row: the lines that no longer fit go out at the top, and the line the cursor is on stays (b229).
#[cfg(test)]
#[path = "server_resize_tests.rs"]
mod resize_tests;
/// A socket path over what the system takes is told in one plain line, and a short one is not moved (b231).
#[cfg(test)]
#[path = "server_socket_path_tests.rs"]
mod socket_path_tests;
/// The cap on a Manager's helpers counts the helpers that work, and a second ceiling bounds the ones kept open (fix92, t1).
#[cfg(test)]
#[path = "server_caps_tests.rs"]
mod caps_tests;
/// An input held for a busy pane (`--when idle`) is refused in words when the pane keeps its 16, and none is let go without a word (fix92, t2).
#[cfg(test)]
#[path = "server_held_input_tests.rs"]
mod held_input_tests;
/// An `--idem` key whose helper is gone starts a new helper, and one whose helper is there hands back the same pane (fix92, t4).
#[cfg(test)]
#[path = "server_idem_pane_tests.rs"]
mod idem_pane_tests;
/// A helper whose program ended before it ever said a word takes no place of `max_children`, and one that still runs does (fix94, t1).
#[cfg(test)]
#[path = "server_ended_unheard_tests.rs"]
mod ended_unheard_tests;
/// The two ceilings of the cap on helpers asked on their own, as a window asks them before a drop, and the number that their refusal names (fix94, t2).
#[cfg(test)]
#[path = "server_adoption_room_tests.rs"]
mod adoption_room_tests;
/// A real start with an `--idem` key puts its pane in the table, the key hands it back, and a pane that was closed starts a new one (fix94, t4).
#[cfg(test)]
#[path = "server_idem_real_tests.rs"]
mod idem_real_tests;
/// The pipe that the server's shutdown signals are written to: neither end reaches a program that a pane starts (b1420).
#[cfg(all(test, unix))]
#[path = "server_signal_pipe_tests.rs"]
mod signal_pipe_tests;

/// What the server keeps of who started whom (`lineage.json`, build62): a helper that starts, speaks and ends, the Manager's mark known again by its
/// agent's session, and the helpers that are over, told to the windows of their Manager.
#[path = "server_lineage.rs"]
mod server_lineage;

/// That memory at the server's doors: start, exit, close, a restart over the same folder, a Manager that comes back and the way back that is taken.
#[cfg(test)]
#[path = "server_lineage_tests.rs"]
mod server_lineage_tests;

/// The same memory when its file cannot be read: it is not written over, and what the server learns meanwhile is put with it once it can be.
#[cfg(all(test, windows))]
#[path = "server_lineage_held_tests.rs"]
mod server_lineage_held_tests;

/// What the helpers of a Manager did, written to the notes of the Manager's Project by the tick (`manager_notes`).
#[path = "server_manager_notes.rs"]
mod server_manager_notes;

/// The notes at the server's doors: a Manager's helpers start, finish and fail, and the lines come to the file of the Project, in order, and only for a Manager.
#[cfg(test)]
#[path = "server_manager_notes_tests.rs"]
mod server_manager_notes_tests;

/// The word that a pane waits for a password (`Reply::Info::password`): said only while it does, and read by a window or a server of the build before.
#[cfg(test)]
#[path = "server_password_tests.rs"]
mod password_tests;
/// The number of the program in front of a pane (`Reply::Info::front`): said once the server has looked, another for each program that takes the front, and read by a window or a server of the build before.
#[cfg(test)]
#[path = "server_front_tests.rs"]
mod front_tests;
/// A helper whose shell is slow to start is at work until its line has run, and one whose line fails at once is let go of when its shell is idle (fix96, p1).
#[cfg(test)]
#[path = "server_slow_shell_tests.rs"]
mod slow_shell_tests;

/// Keys typed into a Terminal pane before its agent's screen is up reach the agent, in order (fix213, B6).
#[cfg(test)]
#[path = "server_early_keys_tests.rs"]
mod early_keys_tests;

/// A pane that is used for a second agent is at work until that agent speaks, at the server as in the window (fix96, p2).
#[cfg(test)]
#[path = "server_reused_pane_tests.rs"]
mod reused_pane_tests;

/// A Manager's power follows the mode its Thread is in now (build76): the `Settings` frame heard where `Hello` and `Over` are, and what the door reads.
#[cfg(test)]
#[path = "server_power_mode_tests.rs"]
mod power_mode_tests;

/// A helper started by a profile is held to its Manager's power by the mode on its line (build150): refused whole above it, never lowered.
#[cfg(test)]
#[path = "server_power_profile_tests.rs"]
mod power_profile_tests;

/// A helper that names no mode, under a Manager that asks (build224): a plain `claude` begins in `auto` since the adapter 0.101.0, so it is refused
/// whole with the way out in the words, and let through under a Manager that may change files or by a start that names a mode that asks.
#[cfg(test)]
#[path = "server_power_bare_tests.rs"]
mod power_bare_tests;

/// The socket of the session server as a door: shut to the other users the moment the server has it, and a link at its name is never followed (s1).
#[cfg(test)]
#[path = "server_doors_tests.rs"]
mod doors_tests;

/// The pairs of `unwaited_wakes` go with the pane of either end when it is closed (`night_unbounded_growth`).
#[cfg(test)]
#[path = "server_unwaited_tests.rs"]
mod unwaited_tests;

/// When a helper wakes the pane that started it (`Request::WakeMode`, `cursio agent start --notify`): `end`, `stuck`, `off`.
#[cfg(test)]
#[path = "server_wake_mode_tests.rs"]
mod wake_mode_tests;

/// The panes that a pane took the place of (`PaneInfo::replaced`): a layout that was written before the change still finds the pane that stands in the place.
#[cfg(test)]
#[path = "server_replaced_tests.rs"]
mod replaced_tests;

/// What a Manager is typed when its worker on another Computer asks or ends: into the pane that is the Manager now, a Thread's own queue or a screen's idle moment, and never a shell.
#[cfg(all(test, unix))]
#[path = "server_manager_notice_tests.rs"]
mod manager_notice_tests;

/// A helper that is done for now: its engine says how many background tasks still run with its Done, and its Manager is told so in words (b4277).
#[cfg(test)]
#[path = "server_background_tests.rs"]
mod background_tests;

/// The scrollback that is kept on disk against a folder that refuses it: no panic, no write every second, the next change is saved whole.
#[cfg(test)]
#[path = "server_disk_failure_tests.rs"]
mod disk_failure_tests;

/// The scrollback that is kept on disk is not written again while the pane says what the file says (the program of a Thread paints the same screen at every beat).
#[cfg(test)]
#[path = "server_scroll_same_tests.rs"]
mod scroll_same_tests;

/// Every refusal that the server and the tools word for an agent: each starts `refused:`, names a way that is the agent's, and none tells the
/// agent to raise or change a limit that is the person's (fix132 r1: a real Manager that was refused wrote a bigger cap into the person's file).
#[cfg(test)]
#[path = "server_refusal_words_tests.rs"]
mod refusal_words_tests;

/// A start by name in a folder that is not there is refused and starts nothing, a tab as a whole (b436, fix146).
#[cfg(test)]
#[path = "server_start_folder_tests.rs"]
mod start_folder_tests;

/// What a pane is that was asked for a program in place of the login shell, and what it is when the program cannot start: a pane that did not start, on Windows, and not the login shell under the program's name.
#[path = "server_pane_program.rs"]
mod pane_program;

#[cfg(test)]
#[path = "server_pane_program_tests.rs"]
mod pane_program_tests;

/// The order of what a hook says (b458): a report is applied before `tell` returns, so an agent that waits for each of its hooks has no two in
/// flight and a Stop is never undone by a tool report that comes after it.
#[cfg(test)]
#[path = "server_hook_order_tests.rs"]
mod hook_order_tests;

/// Two windows that have one pane open: the size is the one of the window that asked last, and the other is shown the pane at it (b472, and
/// build108 t4 for the picture; `sizes_tests` pins the rule itself).
#[cfg(test)]
#[path = "server_two_windows_tests.rs"]
mod two_windows_tests;

/// The first picture of a pane with a history of a hundred thousand rows is one frame that holds all of it (b469).
#[cfg(test)]
#[path = "server_big_attach_tests.rs"]
mod big_attach_tests;

/// What a window is owed when its line cannot keep up with a pane that prints, and when one that moves nothing is cut (b480).
#[cfg(test)]
#[path = "server_lag_tests.rs"]
mod lag_tests;

/// Two windows of two sizes on one pane: the pane has ONE size, the window that asked for it last holds it, and the other is shown the pane at
/// that size and not left to draw it at its own (b492, build108 t4).
#[path = "server_sizes.rs"]
pub mod sizes;

#[cfg(test)]
#[path = "server_sizes_tests.rs"]
mod sizes_tests;

/// `cursio notify` at the server (build109, t5): the windows that are told, the count of five banners in a minute for each pane, what is refused,
/// and the words made plain and cut here whoever sent them.
#[cfg(test)]
#[path = "server_banner_tests.rs"]
mod banner_tests;

/// A name that an agent gives its session in the middle of a turn is told alone and changes the pane's task and nothing else: the helpers, the steps and
/// the clock of the turn stay (b637, fix179 t9).
#[cfg(test)]
#[path = "server_title_tests.rs"]
mod title_tests;

/// What a status that says an agent is done keeps of its answer (fix182, t2, b717): the words of the first line that has any, and never the markup
/// of a table that the answer began with.
#[cfg(test)]
#[path = "server_answer_line_tests.rs"]
mod answer_line_tests;

/// The folder that is told of a pane while an agent is in front of its shell: the shell's, which no agent can move (b712, `fix181_agents_by_hand` t5).
#[path = "server_folder.rs"]
mod pane_folder;

#[cfg(test)]
#[path = "server_folder_tests.rs"]
mod pane_folder_tests;

/// What a pane's program says of its own state (`OSC 7501`, `program_status.rs`) comes to the rail by the hooks' door, in the order that the words are
/// applied (build146, t5).
#[path = "server_program_status.rs"]
mod program_voice;

#[cfg(test)]
#[path = "server_program_status_tests.rs"]
mod program_voice_tests;

/// What a program that says a great deal costs outside its pane: the gaps of the rail and of the notice, and a hook and a report that tell one change
/// (build146, t6).
#[cfg(test)]
#[path = "server_program_status_pace_tests.rs"]
mod program_voice_pace_tests;

/// The round trip of the probe in a pane: a stand-in program asks and reads its answer from the pane's input (build146, t4).
#[cfg(test)]
#[path = "server_program_status_probe_tests.rs"]
mod program_voice_probe_tests;

/// Whether the program in a pane has been heard, and how long ago: a hook and its own report are its voice, a word made from the screen is not
/// (`PaneInner::heard_ago`, what the Agents page says as `Heard 2m ago`; build195, h4).
#[cfg(test)]
#[path = "server_program_status_heard_tests.rs"]
mod program_voice_heard_tests;

/// A failure that a program reports after its done replaces the done on the rail: the one-end rule is for one end told twice (b919).
#[cfg(test)]
#[path = "server_late_error_tests.rs"]
mod late_error_tests;

/// The window that made a pane is told its pid as the pane is seated, a plain shell's too, which the head reads what runs in the pane by (b950).
#[cfg(test)]
#[path = "server_maker_tests.rs"]
mod maker_tests;

/// The standalone server as Windows runs it: started with no console, one at a time, answering and ended by the command line, and what a
/// killed one left cleared by the next (build182 t1).
#[cfg(all(test, windows))]
#[path = "server_windows_tests.rs"]
mod windows_tests;

/// `cursio server status | start | stop | logs` run against a server of a private home that Windows runs, and the command line that those tests (and the ones
/// of the verbs of the control family and of the hooks) run it by.
#[cfg(all(test, windows))]
#[path = "server_verbs_tests.rs"]
mod verbs_tests;

/// The verbs of the control family (`ps`, `spawn`, `send`, `keys`, `answer`, `wait`, `name`, `close`, `restart`, `notify`, `tab`) against a server that Windows runs.
#[cfg(all(test, windows))]
#[path = "server_family_tests.rs"]
mod family_tests;

/// What a pane that is closed leaves in the server that Windows runs (handles, threads, programs), and what a server that is told to stop leaves of its panes.
#[cfg(all(test, windows))]
#[path = "server_leak_tests.rs"]
mod leak_tests;

/// What the hook of an agent tells a pane (`cursio hook`), against a server that Windows runs: the four states, as plain text and with the mark of a UTF-8 file, and a report that is cut off or is no JSON.
#[cfg(all(test, windows))]
#[path = "server_hooks_tests.rs"]
mod hooks_tests;

/// What a Manager's agent is told when a helper ends in a way that is not its own word that it finished: closed, its program ended, lost, or never up.
#[cfg(test)]
#[path = "server_helper_end_tests.rs"]
mod helper_end_tests;

/// What a Manager's agent is told of a helper whose start line ended before its agent said a word: not installed, dead at its first word, back at its shell
/// (`night_manager_helpers_hostile`).
#[cfg(test)]
#[path = "server_helper_unstarted_tests.rs"]
mod helper_unstarted_tests;

/// A plain shell that an agent typed into is that agent's hands until a person types in it: what the owner's two rules (an agent never allows what a helper asks,
/// a helper never starts with more power than its Manager) hold for a line that an agent had a shell run (`night_manager_helpers_hostile`).
#[cfg(test)]
#[path = "server_relay_hands_tests.rs"]
mod relay_hands_tests;

/// The settings are read before a pane's lock is taken and never inside it: the typing guard read them as an argument of a call that held the guard of the pane's lock.
#[cfg(test)]
#[path = "server_config_lock_tests.rs"]
mod config_lock_tests;

/// What is told to every window is told with the list of windows let go of first: a window that takes nothing is waited for by the one frame that is sent to it, and not by every thread that needs the list.
#[cfg(test)]
#[path = "server_slow_window_tests.rs"]
mod slow_window_tests;

/// What a plugin tells of its panels and places is told without the lock of the plugins' surfaces, or the list of windows, held while a window that takes nothing is waited for.
#[cfg(test)]
#[path = "server_surfaces_free_tests.rs"]
mod surfaces_free_tests;

/// The window that made a pane is told of it without the pane locked while that window is waited for.
#[cfg(test)]
#[path = "server_maker_lock_tests.rs"]
mod maker_lock_tests;

/// A window that joins is told of the panes that were seated or ended between its welcome and its registration among the windows.
#[cfg(test)]
#[path = "server_join_gap_tests.rs"]
mod join_gap_tests;

/// The loop of the standalone server that takes connections rests after an accept that failed.
#[cfg(test)]
#[path = "server_accept_tests.rs"]
mod accept_tests;

/// The thread that times the looks of the stop-watches holds its server for a wait of a second at the most, so one that nobody else holds is let go of.
#[cfg(test)]
#[path = "server_stop_timer_tests.rs"]
mod stop_timer_tests;

/// A pane is renamed, and the windows are told of it, without the lock of the names held while a window that takes nothing is waited for.
#[cfg(test)]
#[path = "server_rename_lock_tests.rs"]
mod rename_lock_tests;

/// The lines that a plugin's `panes.spawn` and `agents.start` have typed into the pane they make end as a typed line does, with the Return.
#[cfg(test)]
#[path = "server_start_line_tests.rs"]
mod start_line_tests;

/// The own screen of Claude Code is given tool search turned on by the environment of its pane, and nothing the person set is overwritten.
#[cfg(test)]
#[path = "server_tool_search_tests.rs"]
mod tool_search_tests;

/// The pane of a Thread is given the folders that the person moved their agents' files to, which the shell exports and this process has not.
#[cfg(test)]
#[path = "server_moved_homes_tests.rs"]
mod moved_homes_tests;

/// Keys that were held for a busy pane are pressed when it is idle, by the thread that finds it so, without that thread asking for the pane's lock a second time.
#[cfg(test)]
#[path = "server_held_keys_tests.rs"]
mod held_keys_tests;

/// The lists of panes and of tabs are not held while the lock of a pane is waited for: a thread that has a pane's lock asks for the list of panes, and the two would wait for each other.
#[cfg(test)]
#[path = "server_lock_order_tests.rs"]
mod lock_order_tests;

/// The size of a pane is held to what a screen can be at the three doors that a size comes in at: a start, a `Resize` and an `Attach` that says one.
#[cfg(test)]
#[path = "server_size_bounds_tests.rs"]
mod size_bounds_tests;

/// What a report tells of a helper's words is cut where a cluster of letters ends: a flag, a family of emoji or a letter with its accents is whole or gone, and never torn by the limit.
#[cfg(test)]
#[path = "server_report_cut_tests.rs"]
mod report_cut_tests;

/// What a Manager's agent is told of a helper that is closed, whose program ends, or that is lost, each in one line with the cause (`research60` I08).
#[path = "server_ends.rs"]
mod ends;

/// What a helper that waits waits for, what the Manager's agent may do about it, and the one line of why that may follow its refusal (`research60` I07).
#[path = "server_wait_kind.rs"]
mod wait_kind;

/// The words of a wait by its kind, the memory of a refusal that a line of why follows, and that a saved session knows every sentence written of a wait.
#[cfg(test)]
#[path = "server_wait_kind_tests.rs"]
mod wait_kind_tests;

/// What a Manager's agent is told of a helper that was stopped: that it was stopped and gave no answer, and never `finished` with the words of the stop as its last answer.
#[cfg(test)]
#[path = "server_stopped_helper_tests.rs"]
mod stopped_helper_tests;

/// The end of a turn that a plugin that checks turns may hold: kept for two seconds while the host asks, then Done as it was or `Needs you` with the plugin's
/// reason, and let go by the person's own `Done anyway` (b1508).
#[path = "server_turn_check.rs"]
mod turn_gate;

#[cfg(test)]
#[path = "server_turn_check_tests.rs"]
mod turn_gate_tests;

/// The daemon's own log while the daemon runs: its size is looked at every few seconds and the log is cut to its end in place (`b1608`).
#[path = "server_log.rs"]
mod daemon_log;

/// That the daemon's log stays within its bound for as long as a fault prints into it.
#[cfg(test)]
#[path = "server_log_tests.rs"]
mod daemon_log_tests;

/// That a pane that is closed is told to the plugin host, with the children that live on, and that a server with no host is not troubled by it.
#[cfg(test)]
#[path = "server_plugin_closed_tests.rs"]
mod plugin_closed_tests;

/// That a server made for a window that has the standalone server beside it starts no plugin host with it, and that no list of plugins is told for a host that did not answer (b4882, b4915).
#[cfg(test)]
#[path = "server_plugin_host_start_tests.rs"]
mod plugin_host_start_tests;

/// What a Thread Manager is told of a quiet helper whose Thread has not come up: how far its start got.
#[cfg(test)]
#[path = "server_quiet_thread_tests.rs"]
mod quiet_thread_tests;

/// A plugin's No at a helper's permission ask (`agents.answer` with `deny`): the agent's own No, found on its screen and pressed.
#[path = "server_plugin_deny.rs"]
mod plugin_deny;

/// What a plugin's No presses on each agent's real ask (`agents.answer` with `deny`), and what it refuses: the agent whose card has no word, a screen with
/// no offer that says No or with two, a pane that asks nothing, and a person who is typing there.
#[cfg(test)]
#[path = "server_plugin_deny_tests.rs"]
mod plugin_deny_tests;

/// That the screen of a program that draws with the Tern Surface Protocol is painted once for the frames that come together, and a frame that comes alone at once (b1785).
#[cfg(test)]
#[path = "server_surface_paint_tests.rs"]
mod surface_paint_tests;

/// The line that an agent types into a plain shell in pieces, kept in the pane so that a start spelled over several writes is read as one (b2811).
#[path = "server_typed_line.rs"]
mod typed_line;

/// What a start spelled over sends, keys and the plugins' doors is read as, and what is not (b2811).
#[cfg(test)]
#[path = "server_typed_line_tests.rs"]
mod typed_line_tests;

/// That a key of the shell's line editor in a helper's start line is refused whole, and that what a helper types on another computer meets the cap of its Manager.
#[cfg(test)]
#[path = "server_power_start_controls_tests.rs"]
mod power_start_controls_tests;
/// The threads that a pane and a key are given, by name, with the failure to make one handed to the caller. A part of the program that sets a flag before it makes a thread uses the same
/// (`on_panic`, and the error that `spawn` gives), so that a thread that is not made, or dies, does not leave the flag set.
#[path = "server_threads.rs"]
pub mod threads;

/// The edges of the server that were found by reading it whole: the greeting that is waited for, a pane that cannot be given its threads, the keys that cannot be pressed, the locks that are held
/// while a window is told, and what is kept for a window that is gone.
#[cfg(test)]
#[path = "server_followups_tests.rs"]
mod followups_tests;

/// The panes that a command line or a tool arranges (`Request::Arrange`): who may arrange which pane, the work offered to the windows one at a time, and what they said.
#[path = "server_arrange.rs"]
mod arranging;

/// That a command line's arranging is judged at the server's door, offered to the windows that can carry it out and answered with what the first of them said.
#[cfg(test)]
#[path = "server_arrange_tests.rs"]
mod arranging_tests;

/// How the server routes the questions that plugins ask (`ui.input`, `ui.pick`, b2918): who is asked, the first answer that counts, and the windows that go away.
#[path = "server_plugin_prompts.rs"]
mod plugin_prompts;

/// That a question reaches only the windows that said they draw it, that the first answer wins and closes it on the others, and that the last window going away ends it.
#[cfg(test)]
#[path = "server_plugin_prompts_tests.rs"]
mod plugin_prompts_tests;

/// What the server keeps of the workflow runs that agents work (`workflows.json`, b2778): the commands, the helpers found for each run, the file and the windows told.
#[path = "server_workflow.rs"]
mod server_workflow;

/// That memory at the server's doors: a run's commands and the rules that refuse them, the helpers found for a run, a restart over the same folder, and the windows that watch.
#[cfg(test)]
#[path = "server_workflow_tests.rs"]
mod server_workflow_tests;

/// That the most columns and rows of a pane are one pair of numbers, the server's, which the window reads (b3850).
#[cfg(test)]
#[path = "server_size_one_bound_tests.rs"]
mod size_one_bound_tests;

/// What a script that listens (`cursio events`) is told: a pane that appeared or is gone, an agent whose state changed, a bell, a title, a folder, a program that ended.
#[path = "server_events.rs"]
mod pane_events;
/// What a script that listens is told, as the server tells it: the panes are the server's test panes, and what a program prints is given to the pane's terminal.
#[cfg(test)]
#[path = "server_events_tests.rs"]
mod pane_events_tests;
/// The same over a real start: a program in a real shell that sets a title, rings the bell and ends (it needs a pseudo-terminal, so a Mac that cannot open one skips it).
#[cfg(test)]
#[path = "server_events_real_tests.rs"]
mod pane_events_real_tests;

/// The Automations that an agent asks for (`Request::Automation`): judged here, put to the person as a card, and written to the config only when the person says yes.
#[path = "server_automation.rs"]
mod automation;
/// That an agent's ask for an Automation is judged at the door (who asks, a run of an Automation, what it would start, what the config would keep), drawn as a card, and written only on a yes.
#[cfg(test)]
#[path = "server_automation_tests.rs"]
mod automation_tests;

/// That the arranging verbs after the first seven are judged at the door: the two that are a person's alone are refused to an agent before a window is asked, the others follow its family, and a tab that no window has closed is told in words.
#[cfg(test)]
#[path = "server_arrange_more_tests.rs"]
mod arranging_more_tests;

/// That a name, a parent, the Manager mark and a new tab are told to a script that names them and to none that does not, and that a listener that asked for the gap mark is kept while its line is full and told how many it missed.
#[cfg(test)]
#[path = "server_events_more_tests.rs"]
mod pane_events_more_tests;

/// A start that every place for helpers refuses, held and told `Reply::Queued` in place of a refusal (`Request::Queues`): the line of the starts of one Manager, and the end of a start with its connection.
#[path = "server_place.rs"]
mod placing;

/// That the starts of one Manager that wait for a place go in the order they asked, are told where they stand, give the server's refusal back when the patience is over, leave the line when their connection ends, and that a connection that never said `queued` is refused as it was.
#[cfg(test)]
#[path = "server_place_tests.rs"]
mod placing_tests;

/// That a window's start that every place refuses waits in a thread of the server's own and is told by its key, and that it is dropped with its window: nothing is made for a window that left, and no start behind it waits for it.
#[cfg(test)]
#[path = "server_place_apart_tests.rs"]
mod placing_apart_tests;

/// That a long prompt said to a pane arrives whole and once: one paste with the Return by itself after it for a program that takes pastes, and each line end as one Return for one that takes none.
#[cfg(test)]
#[path = "server_say_whole_tests.rs"]
mod say_whole_tests;

/// How the server turns into another build of itself with every pane running: the gate, the news to the windows, the file that is handed over and the program put over the server (`Request::Upgrade`).
#[path = "server_swap.rs"]
mod swap;

/// What a pane leaves of its programs, and of what they started, when it is closed, when the server is asked to end and when it is killed: a real server, with stand-ins in its panes.
#[cfg(all(test, unix))]
#[path = "server_left_behind_tests.rs"]
mod left_behind_tests;

/// What a window is shown of a pane whose program is inside a synchronized update, when it asks for the pane and when it is paid what it was owed: the update begins again in the window, held and not drawn early.
#[cfg(all(any(test, test_support), feature = "gui"))]
#[path = "server_sync_attach_tests.rs"]
pub mod sync_attach_tests;

/// How long a window that takes nothing holds the pane that it asks for: as long as a send waits, and then it is cut and the pane goes on.
#[cfg(test)]
#[path = "server_attach_patience_tests.rs"]
mod attach_patience_tests;

fn start_daemon() -> std::io::Result<()> {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, Stdio};
    let dir = config::data_dir();
    make_data_dir(&dir)?;
    // The logs are in a folder of their own on Windows (the data folder itself elsewhere, which is made).
    std::fs::create_dir_all(config::logs_dir())?;
    // The log only ever grows: it is cut to its end when it has grown past a bound, before this run adds to it (no log yet is no matter).
    let _ = crate::log_tidy::tidy(&config::log_path(), crate::log_tidy::MOST, crate::log_tidy::KEEP);
    let log = daemon_log::open_for_the_daemon(&config::log_path())?;
    // Windows: the log once more, for the start of a program that is elevated (`os_token`), which gives the server the log itself and does not take it from `command`.
    #[cfg(windows)]
    let log_again = log.try_clone()?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .env_remove("CURSIO_SCRIPT");
    if crate::plugin_host::is_safe_mode() {
        command.env("CURSIO_SAFE", "1");
    }
    // Its own session: closing the window's terminal or logging the window
    // out of anything must not reach it.
    // SAFETY: setsid and the signal mask are async-signal-safe.
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            libc::setsid();
            Ok(())
        });
    }
    // Windows: the same two things by the two flags of `CreateProcess` that say them. A process group of its own, so that a Ctrl+C typed in the
    // console that the window was started from does not reach the server; and no console at all, so that closing that console does not end it.
    // The server writes its own pid beside its key file once it holds the socket (`note_pid`). And it holds none of the standard handles of this program:
    // a shell that reads what `cursio ...` says through a pipe (`x=$(cursio ...)`, the tool of an agent) would else wait for the end of the pipe for as
    // long as the server lives, which is what the start in `os_token` keeps from it. That start is the one that gives a program the token of whoever runs it, and a program that is
    // elevated (an administrator's terminal, or the ssh session of an administrator) a reduced copy of its token instead: a server that stays with an administrator's token would
    // give every pane of it that token too, and a way up to any program of the person's that can read its key. Where the copy cannot be made the server is not started.
    #[cfg(windows)]
    crate::os_token::start_detached(&mut command, &log_again)?;
    #[cfg(not(windows))]
    crate::os_process::leave_to_itself(command.spawn()?);
    Ok(())
}

/// For `cursio --kill-server` and `cursio --list`: one request, one answer.
pub fn ask(request: Request) -> std::io::Result<Option<Reply>> {
    let path = config::socket_path();
    if let Some(problem) = config::socket_path_problem(&path) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, problem));
    }
    // A server that has stopped answering is told so after the same fifteen seconds that `Line` waits, not waited for for ever.
    ask_at(&path, request, Duration::from_secs(15))
}

/// `ask` of the server at `path`, giving up on a word that takes longer than `within` to come.
pub fn ask_at(path: &std::path::Path, request: Request, within: Duration) -> std::io::Result<Option<Reply>> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(within))?;
    stream.set_write_timeout(Some(within))?;
    stream.write_all(&wire::control(&Request::Hello {
        version: wire::VERSION,
        outside: false,
        native: false,
        tabs: false,
    }))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    // The welcome, or the refusal of a server of another build: it is told, not taken for a welcome.
    if let wire::Outgoing::Reply(Reply::Error { message, .. }) = wire::read_raw(&mut reader)?.into_outgoing()? {
        return Err(std::io::Error::other(message));
    }
    let wants_answer = matches!(request, Request::List);
    stream.write_all(&wire::control(&request))?;
    if !wants_answer {
        // Give the server a moment to act before the connection closes.
        let mut sink = [0_u8; 1];
        let _ = reader.read(&mut sink);
        return Ok(None);
    }
    loop {
        match wire::read_raw(&mut reader)?.into_outgoing()? {
            wire::Outgoing::Reply(reply @ Reply::Panes(_)) => return Ok(Some(reply)),
            _ => continue,
        }
    }
}

/// What is at the socket, as `cursio doctor` looks at it: it only greets, and
/// never starts a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    NotRunning,
    /// A server, with this many panes.
    Running(usize),
    /// Something is there that does not answer as a server of this build
    /// should, and why.
    Troubled(String),
}

/// What a socket that the system would not let the command line use is told as, to `cursio server status` and `cursio doctor`: the cause in the words of every
/// other verb (`control::server_words`), and not the sentence of the system, in the language of the person's own system and with its number.
pub fn troubled(error: &std::io::Error) -> Probe {
    // A socket that was closed before the server said welcome is `read_exact`'s `failed to fill whole buffer`, which is the library's.
    if error.kind() == std::io::ErrorKind::UnexpectedEof && error.get_ref().is_none() {
        return Probe::Troubled("it hung up before it said welcome".to_string());
    }
    Probe::Troubled(crate::io_words::why(error))
}

pub fn probe() -> Probe {
    let mut stream = match UnixStream::connect(socket()) {
        Ok(stream) => stream,
        Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) => {
            return Probe::NotRunning;
        }
        Err(error) => return troubled(&error),
    };
    let timeout = Some(Duration::from_secs(3));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);
    if let Err(error) = stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })) {
        return troubled(&error);
    }
    let Ok(read_half) = stream.try_clone() else {
        return Probe::Troubled("the connection cannot be used".to_string());
    };
    let mut reader = BufReader::new(read_half);
    match wire::read_raw(&mut reader).and_then(|raw| raw.into_outgoing()) {
        Ok(wire::Outgoing::Reply(Reply::Welcome { panes, .. })) => Probe::Running(panes.len()),
        Ok(wire::Outgoing::Reply(Reply::Error { message, .. })) => Probe::Troubled(message),
        Ok(_) => Probe::Troubled("it did not greet back".to_string()),
        Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
            Probe::Troubled("it did not answer within 3 seconds".to_string())
        }
        Err(error) => troubled(&error),
    }
}

/// Which socket the command line talks to: the one of the server whose pane
/// it runs in, if it runs in one, else this user's.
pub fn socket() -> PathBuf {
    std::env::var_os("CURSIO_SOCK")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(config::socket_path)
}

/// The command line's conversation with the server: one connection, and any
/// number of requests on it, each answered before the next is made.
pub struct Line {
    stream: UnixStream,
    reader: BufReader<UnixStream>,
    /// What the server said it reads of the later requests (`Welcome::reads`), for a command that is not to send one to a server that cannot.
    reads: Vec<String>,
    /// The build that the server said it is (`Welcome::build`).
    build: Option<String>,
    /// The server that said the welcome (`Welcome::server_id`): the numbers of its panes mean something only to it, and a server that was started again gives the same numbers again.
    server: u64,
}

/// Whether `reply` is the answer to `request`, rather than news.
fn answers(request: &Request, reply: &Reply) -> bool {
    matches!(
        (request, reply),
        (_, Reply::Error { .. })
            | (Request::List, Reply::Panes(_))
            | (Request::Explain { .. }, Reply::Explained(_))
            | (Request::Launch(_), Reply::Launched { .. })
            | (Request::OpenTab(_), Reply::TabOpened { .. })
            | (Request::ShowTab { .. }, Reply::TabShown { .. })
            | (Request::Notify { .. }, Reply::Banner { .. })
            | (Request::Read { .. } | Request::ReadAt { .. }, Reply::Text { .. })
            | (Request::TapeAt { .. }, Reply::Tape { .. })
            | (Request::Arrange { .. }, Reply::Arranged { .. })
            | (Request::Automation { .. }, Reply::Automation { .. })
            | (Request::RunSchedule { .. }, Reply::Text { .. })
            | (Request::PluginRunCommand { .. }, Reply::Text { .. })
            | (Request::PluginListTools, Reply::PluginTools { .. })
            | (Request::PluginTool { .. }, Reply::PluginToolResult { .. })
            | (Request::PluginCli { .. }, Reply::PluginCliResult { .. })
            | (
                Request::PluginList
                    | Request::PluginSetEnabled { .. }
                    | Request::PluginReload { .. }
                    | Request::PluginSetting { .. }
                    | Request::PluginRemove { .. },
                Reply::Plugins { .. },
            )
            | (
                Request::PluginInstall { .. }
                    | Request::PluginUpdate { .. }
                    | Request::PluginRollback { .. }
                    | Request::PluginOutdated,
                Reply::PluginProgress { done: true, .. },
            )
            | (Request::Runs { .. }, Reply::Runs(_))
            | (
                Request::Rename { .. }
                    | Request::Say { .. }
                    | Request::SayIf { .. }
                    | Request::Keys { .. }
                    | Request::KeysIf { .. }
                    | Request::Close { .. }
                    | Request::CloseSubtree { .. }
                    | Request::Status { .. }
                    | Request::Ran { .. }
                    | Request::Manager { .. }
                    | Request::Park { .. }
                    | Request::Float { .. }
                    | Request::Keep { .. }
                    | Request::Adopt { .. }
                    | Request::ReadRuns { .. }
                    | Request::TurnRelease { .. }
                    | Request::Events { .. },
                Reply::Ok,
            )
            | (Request::Adopt { .. }, Reply::Refused { .. })
            | (Request::Restart { .. }, Reply::Restarted { .. })
            | (Request::Workflow { .. }, Reply::Workflow { .. })
    )
}

impl Line {
    /// Connects to the server. `start` has a server that is not running
    /// started: for a command that is about to want panes.
    pub fn open(start: bool) -> std::io::Result<Line> {
        let socket = socket();
        let stream = match UnixStream::connect(&socket) {
            Ok(stream) => stream,
            Err(_) if start => connect()?,
            Err(error) => return Err(error),
        };
        Line::over(stream)
    }

    /// The conversation over a connection that is already made: the one to
    /// the server of another computer, which ssh carries.
    pub fn over(stream: UnixStream) -> std::io::Result<Line> {
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        stream.set_write_timeout(Some(Duration::from_secs(15)))?;
        let mut line = Line {
            reader: BufReader::new(stream.try_clone()?),
            stream,
            reads: Vec::new(),
            build: None,
            server: 0,
        };
        line.stream.write_all(&wire::control(&Request::Hello {
            version: wire::VERSION,
            outside: false,
            native: false,
            tabs: false,
        }))?;
        // The welcome, or the refusal of a server of another build.
        loop {
            match wire::read_raw(&mut line.reader)?.into_outgoing()? {
                wire::Outgoing::Reply(Reply::Welcome { reads, build, server_id, .. }) => {
                    line.reads = reads;
                    line.build = build;
                    line.server = server_id;
                    return Ok(line);
                }
                wire::Outgoing::Reply(Reply::Error { message, .. }) => {
                    return Err(std::io::Error::other(message));
                }
                _ => {}
            }
        }
    }

    /// The server that this line is to, as its welcome said it. A pane's number is its own only on that server: one that was started again is another, and gives the numbers again to other panes.
    pub fn server_id(&self) -> u64 {
        self.server
    }

    /// Whether the server said, in its welcome, that it reads the later request of this word (`Request::needs_read`). One of an older build
    /// hangs up on a request that it cannot read, so a command asks first and says so in words when the answer is no.
    pub fn serves(&self, word: &str) -> bool {
        self.reads.iter().any(|said| said == word)
    }

    /// Whether the server is of the very build that this program is: what a command asks before it types a line that only this build reads (a
    /// `cursio` of an older build, which the server's panes would run, does not know the flag, and its line would not start anything).
    pub fn same_build(&self) -> bool {
        self.build.as_deref() == Some(crate::build_stamp::build())
    }

    /// Makes a request and waits for its answer.
    pub fn call(&mut self, request: &Request) -> std::io::Result<Reply> {
        self.stream.write_all(&wire::control(request))?;
        loop {
            if let wire::Outgoing::Reply(reply) = wire::read_raw(&mut self.reader)?.into_outgoing()?
                && answers(request, &reply) {
                    return Ok(reply);
                }
        }
    }

    /// Says a request that the server answers with nothing (`Request::Queues`), so that the next request is read as the server reads it.
    pub fn send(&mut self, request: &Request) -> std::io::Result<()> {
        self.stream.write_all(&wire::control(request))
    }

    /// `call` for a request that the server may hold for long, a start that waits for a place (`server_place`): each `Reply::Queued` that comes before the answer is handed to `news`, and the answer is
    /// waited for as long as `within`, since the line's 15 seconds are for a server that answers at once. The line's own time is back as it was when this ends.
    pub fn call_hearing(&mut self, request: &Request, within: Duration, mut news: impl FnMut(&Reply)) -> std::io::Result<Reply> {
        self.stream.write_all(&wire::control(request))?;
        self.stream.set_read_timeout(Some(within))?;
        let answer = loop {
            let raw = match wire::read_raw(&mut self.reader) {
                Ok(raw) => raw,
                Err(error) => break Err(error),
            };
            match raw.into_outgoing() {
                Ok(wire::Outgoing::Reply(reply)) if answers(request, &reply) => break Ok(reply),
                Ok(wire::Outgoing::Reply(reply @ Reply::Queued { .. })) => news(&reply),
                Ok(_) => {}
                Err(error) => break Err(error),
            }
        };
        let _ = self.stream.set_read_timeout(Some(Duration::from_secs(15)));
        answer
    }

    /// Says `Request::Events` for the `panes` and `kinds` given (none named: every pane, and the first seven kinds) and hands each event that the server tells to `each`, as it comes, for as long as the server keeps the connection: `each`
    /// says whether to go on. The panes are as quiet as they are, so no time is put on the wait for the next one (the line's 15 seconds are for an answer). It ends with `Ok` when the server hangs up,
    /// and with the server's own words when it refuses. The news that every connection is told, and the server's `Ok`, are not events and are let by.
    pub fn listen(&mut self, panes: &[u32], kinds: &[wire::EventKind], mut each: impl FnMut(wire::PaneEvent) -> bool) -> std::io::Result<()> {
        self.stream.write_all(&wire::control(&Request::Events { panes: panes.to_vec(), kinds: kinds.to_vec() }))?;
        self.stream.set_read_timeout(None)?;
        loop {
            let raw = match wire::read_raw(&mut self.reader) {
                Ok(raw) => raw,
                // The server went away, or took the connection back: the end of the stream, which is no fault of the line.
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::BrokenPipe
                    ) =>
                {
                    return Ok(());
                }
                Err(error) => return Err(error),
            };
            match raw.into_outgoing()? {
                wire::Outgoing::Reply(Reply::Event(event)) => {
                    if !each(event) {
                        return Ok(());
                    }
                }
                wire::Outgoing::Reply(Reply::Error { message, .. }) => return Err(std::io::Error::other(message)),
                _ => {}
            }
        }
    }
}

/// A timeout set on a socket whose peer has already closed it, which some systems refuse (macOS answers `Invalid argument`). What is left to read from such a socket is what the
/// peer sent before it closed and then its end, so nothing is left to bound, and the words of a server that refused and hung up are still heard (without this, a hook that was refused said
/// `invalid argument` in their place).
fn timeout_of_a_closed_peer(set: std::io::Result<()>) -> std::io::Result<()> {
    match set {
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => Ok(()),
        other => other,
    }
}

/// What a hook of an agent that is in no pane says to the server, in no more than `within` altogether: one write
/// of the greeting and the word, and then what is heard until it is answered. A server that does not know the word
/// closes the connection, and that is an error here like any other, which the hook does not mind.
pub fn tell_within(socket: &std::path::Path, request: &Request, within: Duration) -> std::io::Result<()> {
    let started = Instant::now();
    let left = || within.saturating_sub(started.elapsed()).max(Duration::from_millis(1));
    // (The connect is inside `within` too: a port that nobody listens at is refused after two seconds on Windows.)
    let mut stream = crate::os_socket::connect_within(socket, left())?;
    timeout_of_a_closed_peer(stream.set_write_timeout(Some(left())))?;
    let mut both = wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false });
    both.extend(wire::control(request));
    stream.write_all(&both)?;
    let mut reader = BufReader::new(stream);
    loop {
        timeout_of_a_closed_peer(reader.get_ref().set_read_timeout(Some(left())))?;
        match wire::read_raw(&mut reader)?.into_outgoing()? {
            wire::Outgoing::Reply(Reply::Ok) => return Ok(()),
            wire::Outgoing::Reply(Reply::Error { message, .. }) => return Err(std::io::Error::other(message)),
            _ => {
                if started.elapsed() >= within {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
            }
        }
    }
}

/// The longest that the thread of the stop-watch timer waits with the server in its hand (`run_stop_timer`).
const TIMER_HOLDS: Duration = Duration::from_secs(1);

/// What the timer thread holds for the whole of its work: a look that panics ends the thread with `running` still set, and then no thread is ever started for the looks that are due
/// (`schedule_stop_watch` sees one running), so every pane's stop look would be lost for as long as the server lives. A thread that ends in the usual way has cleared it under the lock.
fn clears_when_it_dies(server: std::sync::Weak<Server>) -> threads::OnPanic<impl FnMut()> {
    threads::on_panic(move || {
        if let Some(server) = server.upgrade() {
            lock(&server.stop_timer).running = false;
        }
    })
}

/// Waits on `Server::stop_wake` for the earliest trailing stop-watch deadline across all panes, in waits of `TIMER_HOLDS` at the most. The server is
/// held for a wait and let go of between two, so one that nobody else holds is dropped, and this thread ends: a wait with no end held it for as
/// long, and a server that a window made for itself was never let go of. With no pane that has a look to come the thread ends at once, and the next
/// look that is scheduled starts it again (`schedule_stop_watch`): a thread that wakes each second to find that there is none costs a wake of the
/// process for as long as the process lives.
fn run_stop_timer(server: std::sync::Weak<Server>) {
    let _dies = clears_when_it_dies(server.clone());
    loop {
        let Some(server) = server.upgrade() else {
            return;
        };
        let ready: Vec<u32> = {
            let mut timer = lock(&server.stop_timer);
            let now = Instant::now();
            let earliest = timer.due.values().copied().min();
            match earliest {
                None => {
                    // Under the lock that `schedule_stop_watch` takes to add a look and to see whether a thread is there: no look is left without one.
                    timer.running = false;
                    return;
                }
                Some(at) if at > now => {
                    drop(server.stop_wake.wait_timeout(timer, (at - now).min(TIMER_HOLDS)));
                    continue;
                }
                Some(_) => {
                    let due: Vec<u32> = timer
                        .due
                        .iter()
                        .filter_map(|(&id, &at)| (at <= now).then_some(id))
                        .collect();
                    for id in &due {
                        timer.due.remove(id);
                    }
                    due
                }
            }
        };
        let now = Instant::now();
        for id in ready {
            let Some(pane) = server.pane(id) else {
                continue;
            };
            let next = {
                let mut inner = lock(&pane.inner);
                match inner.stop_watch.quiet(now) {
                    crate::stop_watch::Look::Now => server.check_stop_watch(&pane, &mut inner, now),
                    crate::stop_watch::Look::Later(at) => Some(at),
                    crate::stop_watch::Look::None => None,
                }
            };
            if let Some(at) = next {
                server.schedule_stop_watch(id, at);
            }
        }
    }
}

/// How many lines of a screen say that the user stopped the agent: what Claude
/// Code, Codex, Grok, omp, pi and dsh write when Escape (or a "no" / Ctrl-C) ended a turn.
pub fn stops_on(screen: &str) -> usize {
    screen
        .lines()
        .filter(|line| {
            line.contains("What should Claude do instead?")
                || line.contains("Conversation interrupted")
                || line.contains("interrupted by user")
                || line.contains("Interrupted by user")
                || line.contains("Cancelled by user")
                || line.contains("Canceled by user")
                || line.contains("Aborted by user")
                || line.contains("Request cancelled")
                || line.contains("Request canceled")
                || line.contains("Turn cancelled")
                || line.contains("Turn canceled")
                || line.contains("Operation cancelled")
                || line.contains("Operation canceled")
        })
        .count()
}

/// What is typed into a new pane to start a program. Codex, once Cursio's hooks are in it, is told to run in the pane's own
/// process and not in its shared server, where the hooks could not know which pane they are in (see `agents::with_no_daemon`).
/// A chat (`cursio acp`) is typed as it is and not run by `exec`: when its agent is gone the pane is a terminal again, with the
/// shell that it began in, and what tells an agent in a pane from a shell is a program in front of that shell.
fn typed_to_start(text: String) -> String {
    match crate::agents::with_no_daemon(&text) {
        Some(changed)
            if crate::install::hooked("codex").0 == crate::install::Hooked::Yes
                && crate::agents::codex_has_no_daemon() =>
        {
            changed
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{AgentState, Outgoing};
    use std::path::Path;

    /// What a program that is in no pane says to the server (`cursio status`), told the way a hook tells it (`tell_within`), with a wait that only ends a hang.
    fn tell(socket: &Path, request: Request) -> std::io::Result<()> {
        tell_within(socket, &request, crate::testkit::slack_for(Duration::from_secs(10)))
    }

    /// A server that listens on a socket in a folder of its own, with the
    /// pane watcher running. Where the place the tests run in does not let a
    /// program listen on a socket (a sandbox refuses the bind with "Operation
    /// not permitted", `PermissionDenied`) there is no server to try: that is
    /// said, as `SKIPPED`, and the answer is `None`, so that the test ends.
    /// Any other failure to listen is the test's to fail on.
    fn serve_in(dir: &Path) -> Option<PathBuf> {
        serve_with(dir, None).map(|(path, _)| path)
    }

    /// The same, with the server as well, and with the times of the agents outside Cursio as a test wants them.
    fn serve_with(dir: &Path, rules: Option<outside::Rules>) -> Option<(PathBuf, Arc<Server>)> {
        let path = dir.join("cursio.sock");
        let listener = match UnixListener::bind(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                let test = std::thread::current();
                println!("SKIPPED: {}: this place does not let a program listen on a socket ({error})", test.name().unwrap_or("a test"));
                let _ = std::fs::remove_dir_all(dir);
                return None;
            }
            other => other.unwrap(),
        };
        let server = Server::new(false);
        if let Some(rules) = rules {
            lock(&server.outside).table = outside::Table::new(rules);
        }
        start_watching(&server);
        let serving = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = serving.clone();
                std::thread::spawn(move || server.serve(stream));
            }
        });
        Some((path, server))
    }

    /// The same, for a person who has turned `[rail] outside` on. The setting is off until it is turned on (his A1107a), and the server reads it from the file a few times a minute: the
    /// tests of the table say what the file said as it was last read, an hour ahead, as `a_server_told_not_to_take_them_in_says_nothing_of_them` does for the other answer.
    fn serve_taking_outside_in(dir: &Path, rules: Option<outside::Rules>) -> Option<(PathBuf, Arc<Server>)> {
        let (path, server) = serve_with(dir, rules)?;
        lock(&server.outside).wanted = Some((Instant::now() + Duration::from_secs(3600), true));
        Some((path, server))
    }

    /// A window: what the server says to it arrives on a channel.
    struct Window {
        stream: UnixStream,
        heard: mpsc::Receiver<Reply>,
    }

    impl Window {
        fn open(path: &Path) -> Window {
            Window::connect(path, false)
        }

        /// A window that said it wants to hear of the agents outside Cursio.
        fn hearing(path: &Path) -> Window {
            Window::connect(path, true)
        }

        /// A window that draws the document of a program that speaks the Tern Surface Protocol.
        fn drawing(path: &Path) -> Window {
            Window::connect_as(path, false, true, false)
        }

        /// A window that knows what is said when a program asks for a tab to be looked at (`Reply::TabShown`), as a window of
        /// this build does. The one that `open` gives is a window of an older build, which does not say it.
        fn showing(path: &Path) -> Window {
            Window::connect_as(path, false, false, true)
        }

        fn connect(path: &Path, outside: bool) -> Window {
            Window::connect_as(path, outside, false, false)
        }

        fn connect_as(path: &Path, outside: bool, native: bool, tabs: bool) -> Window {
            let mut stream = UnixStream::connect(path).unwrap();
            stream
                .write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside, native, tabs }))
                .unwrap();
            let reader_stream = stream.try_clone().unwrap();
            let (tx, heard) = mpsc::channel();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(reader_stream);
                while let Ok(raw) = wire::read_raw(&mut reader) {
                    if let Ok(Outgoing::Reply(reply)) = raw.into_outgoing()
                        && tx.send(reply).is_err() {
                            break;
                        }
                }
            });
            Window { stream, heard }
        }

        fn send(&mut self, request: &Request) {
            self.stream.write_all(&wire::control(request)).unwrap();
        }

        /// The next thing about this pane's status or program that satisfies
        /// `wanted`, within `within`.
        #[cfg(unix)]
        fn hear(
            &self,
            within: Duration,
            mut wanted: impl FnMut(&str, &Option<wire::PaneStatus>) -> bool,
        ) -> Option<(String, Option<wire::PaneStatus>)> {
            let deadline = Instant::now() + within;
            loop {
                let left = deadline.checked_duration_since(Instant::now())?;
                match self.heard.recv_timeout(left) {
                    Ok(Reply::Info { process, status, .. }) if wanted(&process, &status) => {
                        return Some((process, status));
                    }
                    Ok(_) => {}
                    Err(_) => return None,
                }
            }
        }
    }

    impl Window {
        /// The first thing this window is told, within `within`, that
        /// `wanted` picks out.
        fn wait_for<T>(&self, within: Duration, mut wanted: impl FnMut(&Reply) -> Option<T>) -> Option<T> {
            let deadline = Instant::now() + within;
            loop {
                let left = deadline.checked_duration_since(Instant::now())?;
                match self.heard.recv_timeout(left) {
                    Ok(reply) => {
                        if let Some(found) = wanted(&reply) {
                            return Some(found);
                        }
                    }
                    Err(_) => return None,
                }
            }
        }

        /// What a pane shows, asked again until it satisfies `wanted`.
        #[cfg(unix)]
        fn read_until(
            &mut self,
            pane: u32,
            lines: usize,
            within: Duration,
            wanted: impl Fn(&str) -> bool,
        ) -> Option<String> {
            let deadline = Instant::now() + crate::testkit::slack_for(within);
            while Instant::now() < deadline {
                self.send(&Request::Read { pane, lines, marked: false });
                let text = self.wait_for(crate::testkit::slack_for(Duration::from_secs(2)), |reply| match reply {
                    Reply::Text { pane: from, text } if *from == pane => Some(text.clone()),
                    _ => None,
                })?;
                if wanted(&text) {
                    return Some(text);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
            None
        }
    }

    fn launching(name: Option<&str>, input: Option<&str>) -> Request {
        Request::Launch(Launch {
            cwd: Some("/tmp".into()),
            name: name.map(str::to_string),
            input: input.map(str::to_string),
            parent_pane: None,
            idem: None,
        })
    }

    fn spawn(pane: u32, input: Option<&str>) -> Request {
        Request::Spawn(Spawn {
            pane,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: Some("/tmp".into()),
            input: input.map(str::to_string),
            scrollback: 100,
            history_at_once: true,
            shell_integration: true,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: None,
        })
    }

    fn says(pane: u32, state: Option<AgentState>, message: Option<String>) -> Request {
        Request::Status { pane, state, message, task: None, activity: None, agent: None, subagent: None, session: None, act: None, background: None }
    }

    #[cfg(unix)]
    fn step(pane: u32, task: Option<&str>, activity: Option<&str>) -> Request {
        Request::Status {
            background: None,
            pane,
            state: Some(AgentState::Working),
            message: None,
            task: task.map(str::to_string),
            activity: activity.map(str::to_string),
            agent: None,
            subagent: None,
            session: None,
            act: None,
        }
    }

    /// A word about a helper of the agent in a pane; with a state, as the
    /// word of a step that the helper took is.
    #[cfg(unix)]
    fn helper(pane: u32, state: Option<AgentState>, id: &str, activity: Option<&str>, done: bool) -> Request {
        Request::Status {
            background: None,
            pane,
            state,
            message: None,
            task: None,
            activity: None,
            agent: None,
            subagent: Some(SubagentNote {
                id: id.into(),
                name: Some("Explore".into()),
                task: None,
                activity: activity.map(str::to_string),
                done,
            }),
            session: None,
            act: None,
        }
    }

    /// A new empty folder for a test that listens on a socket in it (`serve_in` binds `cursio.sock` there), taken away when the test's thread
    /// ends, a pass or not: `cursio-NAME-PID-N` under the temporary folder, or `/tmp/cursio-t-PID-N` where that would put the socket past
    /// `SOCKET_ROOM` (90) bytes. It was `cursio-test-NAME-PID` under the temporary folder always, which on a Mac (a `$TMPDIR` of 49 bytes) left
    /// the longest of these tests two bytes of the 103 that the system takes, and under a longer one (a runner's, or a gate that names its run in
    /// it) made six of them fail in `bind` ("path must be shorter than SUN_LEN") whatever they were about (r117, the headless gate; b370).
    fn folder(name: &str) -> PathBuf {
        crate::testkit::scratch::socket_folder(name, "cursio.sock")
    }

    /// Set in the process that the test below starts again, with a `$TMPDIR` of 70 bytes.
    #[cfg(unix)]
    const LONG_TMPDIR_CHILD: &str = "CURSIO_SERVER_LONG_TMPDIR_CHILD";
    #[cfg(unix)]
    const LONG_TMPDIR_TEST: &str = "server::tests::a_server_listens_and_answers_when_the_temporary_folder_is_70_bytes_long";

    #[cfg(unix)]
    #[test]
    fn a_server_listens_and_answers_when_the_temporary_folder_is_70_bytes_long() {
        if std::env::var_os(LONG_TMPDIR_CHILD).is_some() {
            // The child: `temp_dir()` is the long one, and `folder` is asked as every test of this module asks it, with the longest name there is.
            assert_eq!(std::env::temp_dir().as_os_str().len(), 70);
            let dir = folder("plugin-typing-and-caps");
            assert!(dir.to_string_lossy().starts_with("/tmp/cursio-t-"), "the folder was not moved to a short one: {dir:?}");
            let Some(path) = serve_in(&dir) else { return };
            assert!(path.as_os_str().len() <= crate::testkit::scratch::SOCKET_ROOM, "{path:?}");
            assert!(matches!(ask_at(&path, Request::List), Some(Reply::Panes(_))), "the server answers on the socket in the short folder");
            return;
        }
        // With a name, a process id and `/cursio.sock` after 70 bytes the socket's path is past the 103 that the system takes, and `bind` refuses it:
        // what the headless gate of r117 saw in six of these tests. The folder is moved, and the test goes on as it does anywhere else.
        let stem = format!("/tmp/cursio-long-tmp-{}-", std::process::id());
        let long = crate::testkit::scratch::Scratch::at(PathBuf::from(format!("{stem}{}", "t".repeat(70 - stem.len()))));
        assert_eq!(long.path().as_os_str().len(), 70);
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--test-threads", "1", "--exact", LONG_TMPDIR_TEST])
            .env(LONG_TMPDIR_CHILD, "1")
            .env("TMPDIR", long.create())
            .env_remove("CURSIO_KEEP_SCRATCH")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
        let child_id = child.id();
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the child did not pass under a temporary folder of 70 bytes:\n{said}");
        let kept = format!("cursio-t-{child_id}-");
        let left: Vec<_> = std::fs::read_dir("/tmp").unwrap().flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with(&kept)).collect();
        assert!(left.is_empty(), "the child's folder in /tmp went with its test: {left:?}");
    }

    #[cfg(unix)]
    #[test]
    fn what_an_agent_says_is_told_to_the_windows_and_forgotten_at_the_prompt() {
        let dir = folder("status-prompt");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(1, None));
        wait_for_pane(&path, 1);

        // Said by another program, as `cursio status` does.
        tell(
            &path,
            Request::Status {
                background: None,
                pane: 1,
                state: Some(AgentState::Waiting),
                message: Some("  needs\n a permission ".into()),
                task: None,
                activity: None,
                agent: None,
                subagent: None,
                session: None,
                act: None,
            },
        )
        .unwrap();
        let (_, status) = window
            .hear(Duration::from_secs(5), |_, status| status.is_some())
            .expect("the window is told");
        let status = status.unwrap();
        assert_eq!(status.state, AgentState::Waiting);
        assert_eq!(status.message.as_deref(), Some("needs a permission"));

        // Nothing is running but the shell: it is no longer true.
        let (_, status) = window
            .hear(Duration::from_secs(8), |_, status| status.is_none())
            .expect("forgotten once the shell is in front");
        assert_eq!(status, None);

        // A pane that is not there is said so.
        let error = tell(&path, says(99, Some(AgentState::Done), None))
            .unwrap_err();
        assert!(error.to_string().contains("no such pane"), "{error}");

        window.send(&Request::Close { pane: 1 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_an_agent_says_stays_while_it_runs() {
        let dir = folder("status-runs");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        // Typed into the shell once it is up: a program that takes a while.
        window.send(&spawn(2, Some("sleep 8\r")));
        window
            .hear(Duration::from_secs(10), |process, _| process == "sleep")
            .expect("the program is in front");

        tell(&path, says(2, Some(AgentState::Done), None)).unwrap();
        window
            .hear(Duration::from_secs(3), |_, status| status.is_some())
            .expect("told");
        // Three rounds of the watcher later, it is still said.
        assert!(
            window
                .hear(Duration::from_millis(2200), |_, status| status.is_none())
                .is_none(),
            "forgotten while the program still runs"
        );

        // A second Done without Working between is coalesced unless it upgrades the end message;
        // after Working, Done is news again with a higher serial.
        tell(&path, says(2, Some(AgentState::Done), None)).unwrap();
        assert!(
            window
                .hear(Duration::from_millis(500), |_, status| status.is_some())
                .is_none(),
            "duplicate Done without Working between is coalesced"
        );
        tell(&path, says(2, Some(AgentState::Working), None)).unwrap();
        assert!(window.hear(Duration::from_secs(2), |_, status| {
            status.as_ref().is_some_and(|status| status.state == AgentState::Working)
        }).is_some());
        tell(&path, says(2, Some(AgentState::Done), None)).unwrap();
        let (_, second) = window
            .hear(Duration::from_secs(3), |_, status| {
                status.as_ref().is_some_and(|status| status.state == AgentState::Done)
            })
            .expect("told again");
        assert!(second.unwrap().serial > 1);

        // Working, over and over, is said once.
        for _ in 0..3 {
            tell(&path, says(2, Some(AgentState::Working), None))
                .unwrap();
        }
        assert!(window.hear(Duration::from_secs(2), |_, status| {
            status.as_ref().is_some_and(|status| status.state == AgentState::Working)
        }).is_some());
        assert!(
            window
                .hear(Duration::from_millis(700), |_, status| {
                    status.as_ref().is_some_and(|status| status.state == AgentState::Working)
                })
                .is_none(),
            "the same word was told twice"
        );

        // The program ends (^C): the shell is back, and the word is gone.
        window
            .stream
            .write_all(&wire::input(2, b"\x03"))
            .unwrap();
        window
            .hear(Duration::from_secs(8), |_, status| status.is_none())
            .expect("forgotten when the program is gone");

        window.send(&Request::Close { pane: 2 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What real agents had on their screens when their turn was stopped.
    const CLAUDE_STOPPED: &str = "\
❯ Run the shell command: sleep 60. Then say finished.
  Thought for 1s, ran 1 shell command
  ⎿  Interrupted · What should Claude do instead?
────────────────────────────────────────────────
❯
────────────────────────────────────────────────
  ⏸ manual mode on · ← for agents
";
    const CLAUDE_RUNNING: &str = "\
❯ Run the shell command: sleep 60. Then say finished.
  Sleeping for 60 seconds · 8s
  ⎿  $ sleep 60 (9s)
     (ctrl+b to run in background)
✽ Marinating… (11s · ↓ 134 tokens)
────────────────────────────────────────────────
❯
";
    const CODEX_STOPPED: &str = "\
› Run the shell command: sleep 90. Then say finished.

• I’ll run sleep 90 and report when it finishes.
■ Conversation interrupted - use /feedback if something went wrong
";

    /// An agent that says how it is in Warp's way (omp does, by itself, where
    /// it is told that it is heard) is heard in what it prints, with no hook
    /// and no socket: the whole turn, from its prompt to its answer.
    #[cfg(unix)]
    #[test]
    fn an_agent_that_reports_in_warps_way_is_heard_in_what_it_prints() {
        let dir = folder("warp-report");
        let script = dir.join("agent.sh");
        std::fs::write(
            &script,
            r#"say() { printf '\033]777;notify;warp://cli-agent;%s\007' "$1"; }
say '{"v":1,"agent":"omp","event":"session_start","session_id":"s"}'
say '{"v":1,"agent":"omp","event":"prompt_submit","query":"fix the build"}'
sleep 1
say '{"v":1,"agent":"omp","event":"tool_complete","tool_name":"bash"}'
sleep 1
say '{"v":1,"agent":"omp","event":"permission_request","summary":"omp wants to run bash","tool_input":{"command":"ls; ls"}}'
sleep 1
say '{"v":1,"agent":"omp","event":"permission_replied"}'
sleep 1
say '{"v":1,"agent":"omp","event":"stop","query":"fix the build","response":"Done; the build passes."}'
sleep 6
"#,
        )
        .unwrap();
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(6, Some(&format!("sh {}\r", script.display()))));

        let within = crate::testkit::slack_for(Duration::from_secs(12));
        let (_, status) = window
            .hear(within, |_, status| status.as_ref().is_some_and(|status| status.state == AgentState::Working))
            .expect("told that it works");
        let status = status.unwrap();
        assert_eq!(status.task.as_deref(), Some("fix the build"));
        assert_eq!(status.agent.as_deref(), Some("omp"));

        let (_, status) = window
            .hear(within, |_, status| status.as_ref().is_some_and(|status| status.activity.is_some()))
            .expect("told what it did");
        assert_eq!(status.unwrap().activity.as_deref(), Some("Used bash"));

        let (_, status) = window
            .hear(within, |_, status| status.as_ref().is_some_and(|status| status.state == AgentState::Waiting))
            .expect("told that it waits");
        let status = status.unwrap();
        assert_eq!(status.message.as_deref(), Some("omp wants to run bash"));
        // What it was asked, and what it did, are kept through the wait.
        assert_eq!(status.task.as_deref(), Some("fix the build"));

        window
            .hear(within, |_, status| status.as_ref().is_some_and(|status| status.state == AgentState::Working))
            .expect("told that it goes on once it is let");

        let (_, status) = window
            .hear(within, |_, status| status.as_ref().is_some_and(|status| status.state == AgentState::Done))
            .expect("told that it is done");
        let status = status.unwrap();
        assert_eq!(status.message.as_deref(), Some("Done; the build passes."));
        assert_eq!(status.task.as_deref(), Some("fix the build"));

        window.send(&Request::Close { pane: 6 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What is said in Warp's way is not drawn, and is not a message for the user.
    #[cfg(unix)]
    #[test]
    fn a_report_is_not_on_the_screen_of_the_pane() {
        let dir = folder("warp-screen");
        // (From a file: what is typed to the shell is echoed, and the echo
        // would put the very words on the screen.)
        let script = dir.join("say.sh");
        std::fs::write(
            &script,
            "printf 'before\\033]777;notify;warp://cli-agent;{\"event\":\"stop\"}\\007after\\n'\nsleep 6\n",
        )
        .unwrap();
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(7, Some(&format!("sh {}\r", script.display()))));
        let screen = window
            .read_until(7, 10, Duration::from_secs(10), |text| text.contains("beforeafter"))
            .expect("the text around it is there, with nothing between");
        assert!(!screen.contains("warp://"), "{screen}");
        window.send(&Request::Close { pane: 7 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_screens_of_stopped_agents_are_told_from_those_that_run() {
        assert_eq!(stops_on(CLAUDE_STOPPED), 1);
        assert_eq!(stops_on(CODEX_STOPPED), 1);
        assert_eq!(stops_on("Interrupted by user\n"), 1);
        assert_eq!(stops_on("Cancelled by user\n"), 1);
        assert_eq!(stops_on("Aborted by user\n"), 1);
        assert_eq!(stops_on("Request cancelled\n"), 1);
        assert_eq!(stops_on("Turn cancelled\n"), 1);
        assert_eq!(stops_on("Operation cancelled\n"), 1);
        assert_eq!(stops_on(CLAUDE_RUNNING), 0);
        assert_eq!(stops_on(&format!("{CLAUDE_STOPPED}{CLAUDE_STOPPED}")), 2);
        assert_eq!(stops_on(""), 0);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_does_not_say_it_was_stopped_is_done_when_its_screen_says_so() {
        let dir = folder("status-stopped");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        // An "agent" that, once it is given a line, says what Claude Code says.
        window.send(&spawn(
            7,
            Some("sh -c 'read x; echo \"  ⎿  Interrupted · What should Claude do instead?\"; sleep 20'\r"),
        ));
        window.hear(Duration::from_secs(10), |process, _| process == "sh").expect("the program is in front");
        tell(&path, says(7, Some(AgentState::Working), None)).unwrap();
        window
            .hear(Duration::from_secs(3), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Working))
            .expect("working");

        // Escape (and the Return the fake needs to go on): the screen says it.
        window.stream.write_all(&wire::input(7, b"\x1b\r")).unwrap();
        // (The screen is looked at every so often, and a machine that is busy with
        // other tests is slow to; the fake lives for 20 s.)
        let (_, status) = window
            .hear(Duration::from_secs(15), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Done))
            .expect("done, though nothing was said");
        assert_eq!(status.unwrap().message.as_deref(), Some("Interrupted"));

        window.send(&Request::Close { pane: 7 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_was_asking_goes_on_when_its_question_is_answered() {
        let dir = folder("status-answered");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        // An "agent" that asks, and when it is answered clears the screen.
        window.send(&spawn(
            9,
            Some(
                "sh -c 'printf \"Do you want to proceed?\\n \\342\\235\\257 1. Yes\\n   2. No\\n\\n Esc to cancel\\n\"; \
                 read x; printf \"\\033[2J\\033[H\"; echo running; sleep 20'\r",
            ),
        ));
        window.hear(Duration::from_secs(10), |process, _| process == "sh").expect("the program is in front");
        // The menu as the program printed it, with its pointer. ("2. No" is in the command that was typed too, and
        // on the screen at once.)
        window
            .read_until(9, 0, Duration::from_secs(15), |text| text.contains("❯ 1. Yes"))
            .expect("it asks");
        tell(&path, says(9, Some(AgentState::Waiting), Some("needs your permission".to_string()))).unwrap();
        window
            .hear(Duration::from_secs(3), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Waiting))
            .expect("waiting");

        window.stream.write_all(&wire::input(9, b"\r")).unwrap();
        let (_, status) = window
            .hear(Duration::from_secs(6), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Working))
            .expect("working again, though nothing was said");
        assert_eq!(status.unwrap().message, None);

        window.send(&Request::Close { pane: 9 });

        // Keys typed where nothing is asked do not make an agent that waits
        // for the user work.
        window.send(&spawn(10, Some("sh -c 'read x; read y; sleep 20'\r")));
        window.hear(Duration::from_secs(10), |process, _| process == "sh").expect("the program is in front");
        tell(&path, says(10, Some(AgentState::Waiting), None)).unwrap();
        window
            .hear(Duration::from_secs(3), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Waiting))
            .expect("waiting");
        window.stream.write_all(&wire::input(10, b"\r")).unwrap();
        assert!(
            window
                .hear(Duration::from_secs(5), |_, status| {
                    status.as_ref().is_some_and(|s| s.state == AgentState::Working)
                })
                .is_none(),
            "nothing was asked, so nothing was answered"
        );

        window.send(&Request::Close { pane: 10 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_stop_that_was_on_the_screen_already_is_not_news() {
        let dir = folder("status-not-stopped");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        // The words are on the screen from the start: an earlier turn's.
        window.send(&spawn(
            8,
            Some("sh -c 'echo \"  ⎿  Interrupted · What should Claude do instead?\"; read x; sleep 20'\r"),
        ));
        window.hear(Duration::from_secs(10), |process, _| process == "sh").expect("the program is in front");
        // What the program printed: a line that begins with the mark. (The words are in the command that was typed
        // too, and on the screen at once: a machine that is slow to run the program has to be waited for here, or the
        // line is counted as new when it comes.)
        window
            .read_until(8, 0, Duration::from_secs(15), |text| text.lines().any(|line| line.trim_start().starts_with('⎿')))
            .expect("it is on the screen");
        tell(&path, says(8, Some(AgentState::Working), None)).unwrap();
        window
            .hear(Duration::from_secs(3), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Working))
            .expect("working");
        window.stream.write_all(&wire::input(8, b"\r")).unwrap();
        assert!(
            window
                .hear(Duration::from_secs(5), |_, status| status.as_ref().is_some_and(|s| s.state == AgentState::Done))
                .is_none(),
            "an old line is not a new stop"
        );

        window.send(&Request::Close { pane: 8 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_it_was_asked_and_what_it_did_is_kept_for_the_turn() {
        let dir = folder("status-trail");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(5, Some("sleep 12\r")));
        window
            .hear(Duration::from_secs(10), |process, _| process == "sleep")
            .expect("the program is in front");

        let heard = |window: &Window| -> wire::PaneStatus {
            window
                .hear(Duration::from_secs(3), |_, status| status.is_some())
                .expect("told")
                .1
                .unwrap()
        };
        tell(&path, step(5, Some("  fix the\n build  "), None)).unwrap();
        let first = heard(&window);
        assert_eq!(first.task.as_deref(), Some("fix the build"));
        assert_eq!(first.activity, None);

        // Every step is added, up to three, and the same one twice is one.
        for what in ["Read main.rs", "Ran cargo test", "Ran cargo test", "Edited lib.rs", "Ran cargo fmt"] {
            tell(&path, step(5, None, Some(what))).unwrap();
        }
        let mut last = heard(&window);
        while let Some((_, Some(more))) = window.hear(Duration::from_millis(400), |_, status| status.is_some()) {
            last = more;
        }
        assert_eq!(last.activity.as_deref(), Some("Ran cargo test \u{b7} Edited lib.rs \u{b7} Ran cargo fmt"));
        // The task stays, though what was said last did not mention it.
        assert_eq!(last.task.as_deref(), Some("fix the build"));

        // Waiting for the user keeps both: that is what the card shows.
        tell(&path, says(5, Some(AgentState::Waiting), Some("needs a permission".into()))).unwrap();
        let waiting = heard(&window);
        assert_eq!(waiting.state, AgentState::Waiting);
        assert_eq!(waiting.task.as_deref(), Some("fix the build"));
        assert!(waiting.activity.as_deref().is_some_and(|steps| steps.ends_with("Ran cargo fmt")));

        // A new task is a new turn: the steps start again.
        tell(&path, step(5, Some("now the docs"), None)).unwrap();
        let next = heard(&window);
        assert_eq!(next.task.as_deref(), Some("now the docs"));
        assert_eq!(next.activity, None);

        // Said to be nothing, it is all gone.
        tell(&path, says(5, None, None)).unwrap();
        let (_, gone) = window
            .hear(Duration::from_secs(3), |_, status| status.is_none())
            .expect("told");
        assert_eq!(gone, None);

        window.send(&Request::Close { pane: 5 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_helpers_of_an_agent_are_told_with_its_status_and_end_with_its_turn() {
        let dir = folder("status-helpers");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(6, Some("sleep 14\r")));
        window
            .hear(Duration::from_secs(10), |process, _| process == "sleep")
            .expect("the program is in front");
        let heard = |window: &Window, wanted: fn(&wire::PaneStatus) -> bool| -> wire::PaneStatus {
            window
                .hear(Duration::from_secs(3), |_, status| status.as_ref().is_some_and(wanted))
                .expect("told")
                .1
                .unwrap()
        };

        tell(&path, step(6, Some("review it"), None)).unwrap();
        let started = heard(&window, |status| status.task.is_some());
        assert!(started.subagents.is_empty());

        // Two helpers begin. The agent said nothing: its number is the same.
        tell(&path, helper(6, None, "a1", None, false)).unwrap();
        tell(&path, helper(6, None, "a2", None, false)).unwrap();
        let two = heard(&window, |status| status.subagents.len() == 2);
        assert_eq!(two.serial, started.serial);
        assert_eq!(two.state, AgentState::Working);
        assert_eq!(two.task.as_deref(), Some("review it"));
        assert!(two.subagents.iter().all(|sub| sub.name == "Explore" && !sub.done));

        // A step of one, which is the agent at work as well: that is no news
        // of the agent, and so no new number.
        tell(&path, helper(6, Some(AgentState::Working), "a1", Some("Read main.rs"), false)).unwrap();
        let stepped = heard(&window, |status| status.subagents.iter().any(|sub| sub.activity.is_some()));
        assert_eq!(stepped.serial, started.serial);
        assert_eq!(stepped.activity, None, "a step of a worker is not a step of the agent");
        assert_eq!(stepped.subagents[0].activity.as_deref(), Some("Read main.rs"));
        assert_eq!(stepped.subagents[1].activity, None);

        // One ends, and one that nobody knows of is nothing.
        tell(&path, helper(6, None, "a1", Some("Found it"), true)).unwrap();
        let one_done = heard(&window, |status| status.subagents.iter().any(|sub| sub.done));
        assert!(one_done.subagents[0].done && !one_done.subagents[1].done);
        assert_eq!(one_done.subagents[0].activity.as_deref(), Some("Found it"));
        tell(&path, helper(6, None, "ghost", None, true)).unwrap();
        assert!(
            window.hear(Duration::from_millis(700), |_, status| status.is_some()).is_none(),
            "nothing came of a worker that was never known"
        );

        // The agent says it is done while a2 still works: that is not the end of the turn (b226, mended to the new fact: this said that the
        // Stop made the pane Done at once and every helper with it), and nobody is told so. When a2 ends the Stop takes effect: the agent
        // is done, so are its helpers, and that is news.
        tell(&path, says(6, Some(AgentState::Done), Some("All reviewed".into()))).unwrap();
        assert!(
            window
                .hear(Duration::from_millis(700), |_, status| status.as_ref().is_some_and(|status| status.state == AgentState::Done))
                .is_none(),
            "a Stop is kept while a worker works"
        );
        tell(&path, helper(6, None, "a2", Some("Found it too"), true)).unwrap();
        let done = heard(&window, |status| status.state == AgentState::Done);
        assert!(done.serial > started.serial);
        assert_eq!(done.message.as_deref(), Some("All reviewed"));
        assert!(done.subagents.len() == 2 && done.subagents.iter().all(|sub| sub.done));

        // A helper that is seen to work again after that is at work, and is
        // not told as the agent being so.
        tell(&path, helper(6, None, "a2", Some("Read lib.rs"), false)).unwrap();
        let late = heard(&window, |status| status.subagents.iter().any(|sub| !sub.done));
        assert_eq!((late.state, late.serial), (AgentState::Done, done.serial));

        // A new task is a new turn: its helpers are its own.
        tell(&path, step(6, Some("now the docs"), None)).unwrap();
        let next = heard(&window, |status| status.task.as_deref() == Some("now the docs"));
        assert!(next.subagents.is_empty());

        // And what the agent says to be nothing takes them along.
        tell(&path, helper(6, None, "a9", None, false)).unwrap();
        heard(&window, |status| status.subagents.len() == 1);
        tell(&path, says(6, None, None)).unwrap();
        let (_, gone) = window.hear(Duration::from_secs(3), |_, status| status.is_none()).expect("told");
        assert_eq!(gone, None);

        window.send(&Request::Close { pane: 6 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_helper_at_work_in_an_agent_that_said_nothing_is_the_agent_at_work() {
        let dir = folder("status-helper-alone");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&spawn(7, Some("sleep 10\r")));
        window
            .hear(Duration::from_secs(10), |process, _| process == "sleep")
            .expect("the program is in front");

        // Where it is over, there is nothing to show.
        tell(&path, helper(7, None, "a0", None, true)).unwrap();
        assert!(window.hear(Duration::from_millis(700), |_, status| status.is_some()).is_none());

        tell(&path, helper(7, None, "a1", None, false)).unwrap();
        let (_, status) = window
            .hear(Duration::from_secs(3), |_, status| status.is_some())
            .expect("told");
        let status = status.unwrap();
        assert_eq!(status.state, AgentState::Working);
        assert_eq!(status.subagents.len(), 1);

        window.send(&Request::Close { pane: 7 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_window_that_comes_later_finds_what_was_said() {
        let dir = folder("status-late");
        let Some(path) = serve_in(&dir) else { return };
        let mut first = Window::open(&path);
        first.send(&spawn(3, Some("sleep 8\r")));
        first
            .hear(Duration::from_secs(10), |process, _| process == "sleep")
            .expect("the program is in front");
        tell(&path, says(3, Some(AgentState::Error), Some("out of tokens".into())))
            .unwrap();

        // In the list a window asks for, and when it takes the pane over.
        let Some(Reply::Panes(panes)) = ask_at(&path, Request::List) else {
            panic!("no list");
        };
        let status = panes[0].status.clone().expect("in the list");
        assert_eq!((status.state, status.message.as_deref()), (AgentState::Error, Some("out of tokens")));

        let mut second = Window::open(&path);
        second.send(&Request::Attach { pane: 3, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
        let (_, told) = second
            .hear(Duration::from_secs(3), |_, status| status.is_some())
            .expect("told on attaching");
        assert_eq!(told.unwrap().state, AgentState::Error);

        first.send(&Request::Close { pane: 3 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_pane_nobody_asked_for_is_told_to_every_window_and_can_be_read() {
        let dir = folder("launch");
        let Some(path) = serve_in(&dir) else { return };
        let mut asker = Window::open(&path);
        let watcher = Window::open(&path);

        asker.send(&launching(Some("builder"), Some("echo launched-$((6*7))\r")));
        let pane = asker
            .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                Reply::Launched { pane } => Some(*pane),
                _ => None,
            })
            .expect("answered with the pane's number");
        assert!(pane >= wire::LAUNCHED_FROM, "a number of its own: {pane}");

        // Every window hears of it, the one that is only watching too.
        let info = watcher
            .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                Reply::Appeared(info) => Some(info.clone()),
                _ => None,
            })
            .expect("the watching window is told");
        assert_eq!((info.id, info.name.as_deref()), (pane, Some("builder")));

        // What the program printed can be read without looking at the pane.
        let text = asker
            .read_until(pane, 0, Duration::from_secs(8), |text| text.contains("launched-42"))
            .expect("the screen shows the output");
        assert!(text.ends_with('\n') && !text.ends_with("\n\n"), "no empty rows at the end: {text:?}");

        // It is in the list under its name, and a second one cannot take it.
        let Some(Reply::Panes(panes)) = ask_at(&path, Request::List) else {
            panic!("no list");
        };
        assert_eq!(panes.iter().find(|p| p.id == pane).unwrap().name.as_deref(), Some("builder"));
        asker.send(&launching(Some("Builder"), None));
        let refused = asker.wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| match reply {
            Reply::Error { message, .. } => Some(message.clone()),
            _ => None,
        });
        assert!(refused.expect("refused").contains("already called"));
        asker.send(&launching(Some("42"), None));
        assert!(
            asker
                .wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| matches!(reply, Reply::Error { .. }).then_some(()))
                .is_some(),
            "a number is not a name"
        );

        asker.send(&Request::Close { pane });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn what_is_said_to_a_pane_is_typed_and_entered() {
        let dir = folder("say");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&launching(None, None));
        let pane = window
            .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                Reply::Launched { pane } => Some(*pane),
                _ => None,
            })
            .expect("started");

        // Said with the Return: the shell runs it, and the answer comes back
        // only after the Return has gone out.
        window.send(&Request::Say { pane, text: "echo said-$((6*7))".into(), enter: true, from: None, when_idle: false, force: false });
        assert!(window.wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| matches!(reply, Reply::Ok).then_some(())).is_some());
        window
            .read_until(pane, 0, Duration::from_secs(8), |text| {
                text.lines().any(|line| line == "said-42")
            })
            .expect("the shell ran what was said");

        // Said without it: it waits at the prompt, and can be added to.
        window.send(&Request::Say { pane, text: "echo then".into(), enter: false, from: None, when_idle: false, force: false });
        window.send(&Request::Say { pane, text: "-$((7*7))".into(), enter: true, from: None, when_idle: false, force: false });
        window
            .read_until(pane, 0, Duration::from_secs(8), |text| {
                text.lines().any(|line| line == "then-49")
            })
            .expect("the two pieces made one line");

        // A pane that is not there, and one whose program has ended.
        window.send(&Request::Say { pane: 999, text: "x".into(), enter: false, from: None, when_idle: false, force: false });
        assert!(
            window
                .wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| match reply {
                    Reply::Error { pane: Some(999), .. } => Some(()),
                    _ => None,
                })
                .is_some()
        );
        window.send(&Request::Say { pane, text: "exit".into(), enter: true, from: None, when_idle: false, force: false });
        let _ = window.wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| matches!(reply, Reply::Ok).then_some(()));
        let mut ended = false;
        for _ in 0..100 * crate::testkit::slack() {
            let Some(Reply::Panes(panes)) = ask_at(&path, Request::List) else { break };
            if panes.iter().any(|p| p.id == pane && p.exited.is_some()) {
                ended = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(ended, "the shell exited");
        window.send(&Request::Say { pane, text: "x".into(), enter: false, from: None, when_idle: false, force: false });
        let message = window
            .wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| match reply {
                Reply::Error { pane: Some(from), message } if *from == pane => Some(message.clone()),
                _ => None,
            })
            .expect("told that it has ended");
        assert!(message.contains("ended"), "{message}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_last_lines_include_what_has_scrolled_off() {
        let dir = folder("lines");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        window.send(&launching(None, Some("for i in $(seq 1 60); do echo row-$i; done\r")));
        let pane = window
            .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                Reply::Launched { pane } => Some(*pane),
                _ => None,
            })
            .expect("started");
        // The screen is 32 rows tall, and sixty rows were printed.
        window
            .read_until(pane, 0, Duration::from_secs(8), |text| text.contains("row-60"))
            .expect("printed");
        let screen = window.read_until(pane, 0, Duration::from_secs(3), |_| true).unwrap();
        assert!(!screen.contains("row-1\n"), "the first rows are above the screen");
        let all = window.read_until(pane, 100, Duration::from_secs(3), |_| true).unwrap();
        assert!(all.lines().any(|line| line == "row-1"), "history is included: {all:?}");
        // Asking for a few lines gives the last of them, the prompt included.
        let last = window.read_until(pane, 3, Duration::from_secs(3), |_| true).unwrap();
        assert_eq!(last.lines().count(), 3, "{last:?}");
        assert!(all.ends_with(&last), "the same lines the long answer ends with");
        window.send(&Request::Read { pane: 999, lines: 0, marked: false });
        assert!(
            window
                .wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| matches!(reply, Reply::Error { .. }).then_some(()))
                .is_some()
        );
        window.send(&Request::Close { pane });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_can_be_renamed_and_every_window_is_told() {
        let dir = folder("rename");
        let Some(path) = serve_in(&dir) else { return };
        let mut window = Window::open(&path);
        let watcher = Window::open(&path);
        window.send(&launching(Some("first"), None));
        window.send(&launching(Some("second"), None));
        let mut panes = Vec::new();
        while panes.len() < 2 {
            panes.push(
                window
                    .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                        Reply::Launched { pane } => Some(*pane),
                        _ => None,
                    })
                    .expect("started"),
            );
        }
        window.send(&Request::Rename { pane: panes[0], name: Some("renamed pane".into()) });
        let named = watcher
            .wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
                Reply::Named { pane, name } => Some((*pane, name.clone())),
                _ => None,
            })
            .expect("told");
        assert_eq!(named, (panes[0], Some("renamed-pane".into())));

        // The name another pane has is not to be had; its own is.
        window.send(&Request::Rename { pane: panes[0], name: Some("second".into()) });
        assert!(
            window
                .wait_for(crate::testkit::slack_for(Duration::from_secs(3)), |reply| match reply {
                    Reply::Error { message, .. } => Some(message.contains("already")),
                    _ => None,
                })
                .unwrap()
        );
        window.send(&Request::Rename { pane: panes[1], name: Some("second".into()) });
        // A name can be taken away.
        window.send(&Request::Rename { pane: panes[1], name: None });
        let removed = watcher.wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| match reply {
            Reply::Named { pane, name: None } if *pane == panes[1] => Some(()),
            _ => None,
        });
        assert!(removed.is_some());
        for pane in panes {
            window.send(&Request::Close { pane });
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A request is served when the server gets to it: a pane asked for is
    /// not there the moment after.
    #[cfg(unix)]
    fn wait_for_pane(path: &Path, id: u32) {
        for _ in 0..200 * crate::testkit::slack() {
            if let Some(Reply::Panes(panes)) = ask_at(path, Request::List)
                && panes.iter().any(|pane| pane.id == id) {
                    return;
                }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("pane {id} never came up");
    }

    /// `ask`, at a given socket.
    #[cfg(unix)]
    fn ask_at(path: &Path, request: Request) -> Option<Reply> {
        let mut stream = UnixStream::connect(path).ok()?;
        stream
            .write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false }))
            .ok()?;
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let _ = wire::read_raw(&mut reader).ok()?;
        stream.write_all(&wire::control(&request)).ok()?;
        loop {
            match wire::read_raw(&mut reader).ok()?.into_outgoing().ok()? {
                Outgoing::Reply(reply @ Reply::Panes(_)) => return Some(reply),
                _ => continue,
            }
        }
    }

    // ---- agents that run outside Cursio ------------------------------------------

    fn outside_word(key: &str, state: Option<AgentState>, message: Option<&str>, pid: Option<u32>) -> Request {
        Request::Outside {
            agent: "Claude Code".into(),
            key: key.into(),
            state,
            message: message.map(str::to_string),
            task: None,
            activity: None,
            session: Some("0b1c-22".into()),
            cwd: Some("/work/app".into()),
            host: "iTerm".into(),
            pid,
        }
    }

    /// Says every request on ONE connection, in one write, and waits for each to be taken: `tell_within` for a burst, which is a burst whatever the
    /// machine (ten connections one after another are spread by what a machine takes to make each of them).
    fn tell_all_within(socket: &std::path::Path, requests: &[Request], within: Duration) -> std::io::Result<()> {
        let started = Instant::now();
        let left = || within.saturating_sub(started.elapsed()).max(Duration::from_millis(1));
        let mut stream = UnixStream::connect(socket)?;
        stream.set_write_timeout(Some(left()))?;
        let mut all = wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false });
        for request in requests {
            all.extend(wire::control(request));
        }
        stream.write_all(&all)?;
        let mut reader = BufReader::new(stream);
        let mut taken = 0;
        while taken < requests.len() {
            reader.get_ref().set_read_timeout(Some(left()))?;
            match wire::read_raw(&mut reader)?.into_outgoing()? {
                wire::Outgoing::Reply(Reply::Ok) => taken += 1,
                wire::Outgoing::Reply(Reply::Error { message, .. }) => return Err(std::io::Error::other(message)),
                _ => {}
            }
        }
        Ok(())
    }

    /// The next list of the agents outside that satisfies `wanted`, within `within`.
    fn elsewhere_heard(window: &Window, within: Duration, wanted: impl Fn(&[wire::Elsewhere]) -> bool) -> Option<Vec<wire::Elsewhere>> {
        window.wait_for(within, |reply| match reply {
            Reply::Elsewhere(list) if wanted(list) => Some(list.clone()),
            _ => None,
        })
    }

    #[test]
    fn an_agent_outside_is_told_to_the_windows_that_asked_and_to_no_other() {
        let dir = folder("outside-told");
        let Some((path, _server)) = serve_taking_outside_in(&dir, None) else { return };
        let watcher = Window::hearing(&path);
        let plain = Window::open(&path);
        tell_within(&path, &outside_word("claude:a", Some(AgentState::Waiting), Some("Wants to run ls"), None), Duration::from_secs(2)).unwrap();
        let list = elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.len() == 1).expect("the window that asked is told");
        assert_eq!((list[0].key.as_str(), list[0].state, list[0].host.as_str()), ("claude:a", AgentState::Waiting, "iTerm"));
        assert_eq!((list[0].message.as_deref(), list[0].cwd.as_deref(), list[0].session.as_deref()), (Some("Wants to run ls"), Some("/work/app"), Some("0b1c-22")));
        // One that did not ask hears nothing of it, as a window of an older build would not.
        assert!(elsewhere_heard(&plain, Duration::from_millis(400), |_| true).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_window_that_joins_later_is_told_what_is_there_at_once_and_the_end_of_a_session_takes_the_row_away() {
        let dir = folder("outside-joins");
        let Some((path, _server)) = serve_taking_outside_in(&dir, None) else { return };
        tell_within(&path, &outside_word("claude:a", Some(AgentState::Working), None, None), Duration::from_secs(2)).unwrap();
        let late = Window::hearing(&path);
        assert!(elsewhere_heard(&late, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.len() == 1).is_some(), "told on joining");
        // The session ends: no state is the end of it.
        tell_within(&path, &outside_word("claude:a", None, None, None), Duration::from_secs(2)).unwrap();
        assert!(elsewhere_heard(&late, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.is_empty()).is_some(), "the row is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_said_in_a_burst_is_told_in_a_few_lists_and_the_last_has_all() {
        let dir = folder("outside-burst");
        let Some((path, _server)) = serve_taking_outside_in(&dir, None) else { return };
        let watcher = Window::hearing(&path);
        let words: Vec<Request> = (0..10).map(|n| outside_word(&format!("claude:{n}"), Some(AgentState::Working), None, None)).collect();
        tell_all_within(&path, &words, crate::testkit::slack_for(Duration::from_secs(2))).unwrap();
        let mut lists = Vec::new();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(800));
        while let Some(list) = elsewhere_heard(&watcher, until.saturating_duration_since(Instant::now()), |_| true) {
            lists.push(list.len());
        }
        assert_eq!(lists.last(), Some(&10), "{lists:?}");
        assert!(lists.len() <= 4, "ten words were told in {} lists: {lists:?}", lists.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_whose_process_is_gone_is_found_out_and_the_sweep_ends_with_the_last_of_them() {
        let dir = folder("outside-gone");
        let Some((path, server)) = serve_taking_outside_in(&dir, Some(outside::Rules::scaled(Duration::from_millis(1000)))) else { return };
        let watcher = Window::hearing(&path);
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        tell_within(&path, &outside_word("claude:a", Some(AgentState::Working), None, Some(child.id())), Duration::from_secs(2)).unwrap();
        assert!(elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.len() == 1).is_some());
        assert!(lock(&server.outside).sweeping, "something is kept, so something looks after it");
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(5)), |list| list.is_empty()).is_some(), "found out by its process being gone");
        for _ in 0..40 * crate::testkit::slack() {
            if !lock(&server.outside).sweeping {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!lock(&server.outside).sweeping, "nothing is kept, so nothing is waited for");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_agent_that_is_done_is_let_go_of_after_its_time() {
        let dir = folder("outside-linger");
        let Some((path, _server)) = serve_taking_outside_in(&dir, Some(outside::Rules::scaled(Duration::from_millis(600)))) else { return };
        let watcher = Window::hearing(&path);
        tell_within(&path, &outside_word("claude:a", Some(AgentState::Done), None, None), Duration::from_secs(2)).unwrap();
        assert!(elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.len() == 1).is_some());
        assert!(elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(5)), |list| list.is_empty()).is_some(), "gone after it was done");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_server_told_not_to_take_them_in_says_nothing_of_them() {
        let dir = folder("outside-off");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        // What the setting says, as it was last read.
        lock(&server.outside).wanted = Some((Instant::now() + Duration::from_secs(3600), false));
        let watcher = Window::hearing(&path);
        crate::testkit::ports::through_the_pool(|| tell_within(&path, &outside_word("claude:a", Some(AgentState::Waiting), None, None), Duration::from_secs(2))).unwrap();
        assert!(elsewhere_heard(&watcher, Duration::from_millis(500), |_| true).is_none());
        assert!(lock(&server.outside).table.is_empty());
        lock(&server.outside).wanted = Some((Instant::now() + Duration::from_secs(3600), true));
        crate::testkit::ports::through_the_pool(|| tell_within(&path, &outside_word("claude:a", Some(AgentState::Waiting), None, None), Duration::from_secs(2))).unwrap();
        assert!(elsewhere_heard(&watcher, crate::testkit::slack_for(Duration::from_secs(3)), |list| list.len() == 1).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hook_waits_no_longer_than_it_is_given_for_a_server_that_is_silent_or_old() {
        let dir = folder("outside-old");
        let path = dir.join("old.sock");
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            Err(error) => panic!("{error}"),
        };
        // One that takes the greeting, and does not know the word: it closes the connection (an older build).
        // One that takes it all and never answers: the first connection after is held.
        let silent = std::thread::spawn(move || {
            let mut held = Vec::new();
            for (n, stream) in listener.incoming().flatten().enumerate() {
                if n == 0 {
                    let mut reader = BufReader::new(stream);
                    let _ = wire::read_raw(&mut reader);
                    let _ = wire::read_raw(&mut reader);
                    // Dropped: closed.
                } else {
                    held.push(stream);
                    if held.len() == 1 {
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        });
        let word = outside_word("claude:a", Some(AgentState::Waiting), None, None);
        let started = Instant::now();
        assert!(tell_within(&path, &word, Duration::from_millis(150)).is_err(), "an old server's closing is an error");
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "and a quick one");
        let started = Instant::now();
        assert!(tell_within(&path, &word, Duration::from_millis(150)).is_err(), "no answer is an error");
        let waited = started.elapsed();
        assert!(
            waited >= Duration::from_millis(100) && waited < crate::testkit::slack_for(Duration::from_secs(5)),
            "waited {waited:?} for a silent server"
        );
        // No socket at all costs nothing to speak of.
        let started = Instant::now();
        assert!(tell_within(&dir.join("not-there.sock"), &word, Duration::from_millis(150)).is_err());
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)));
        let _ = silent.join();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A server that runs the schedules of a config, as the standing one does, with its history in its folder.
    #[cfg(unix)]
    fn scheduled(name: &str, text: &str) -> Option<(PathBuf, PathBuf, PathBuf, crate::scheduler::Handle, Arc<Server>)> {
        let dir = folder(name);
        let (socket, server) = serve_with(&dir, None)?;
        let config = config::Config::parse(text).unwrap();
        assert!(config.schedules.problems.is_empty(), "{:?}", config.schedules.problems);
        let history = dir.join("history.jsonl");
        let setup = crate::scheduler::Setup {
            socket: socket.clone(),
            history: history.clone(),
            config: Box::new(move || Ok(config.clone())),
            watched: None,
            tick: Duration::from_millis(100),
            idle_tick: Duration::from_millis(100),
        };
        Some((dir, socket, history, crate::scheduler::start(setup), server))
    }

    /// The history, read again until `wanted` holds of it, for as long as `within` (stretched by the slack: a deadline, no pace).
    #[cfg(unix)]
    fn history_until(path: &Path, within: Duration, wanted: impl Fn(&[crate::runs::Run]) -> bool) -> Vec<crate::runs::Run> {
        let deadline = Instant::now() + crate::testkit::slack_for(within);
        loop {
            let seen = crate::runs::load(path);
            if wanted(&seen) || Instant::now() >= deadline {
                return seen;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_schedule_due_every_two_seconds_runs_twice_and_the_history_has_both() {
        // A program that ends by itself stands in for an agent that finishes; a run that is still going when the next is
        // due waits for it, so that no run is skipped on a slow shell.
        let text = "[[schedule]]\nname = \"tick\"\nwhen = \"every 2s\"\ncommand = \"true\"\nproject = \"/tmp\"\non_overlap = \"queue\"\n";
        let Some((dir, _, history, handle, _server)) = scheduled("sched-two", text) else { return };
        let seen = history_until(&history, Duration::from_secs(90), |runs| runs.len() >= 2 && runs[..2].iter().all(|run| run.status.over()));
        handle.stop();
        assert!(seen.len() >= 2, "{seen:?}");
        for (n, run) in seen.iter().take(2).enumerate() {
            assert_eq!(run.status, crate::runs::Status::Done, "{run:?}");
            assert_eq!(run.why, "schedule");
            assert_eq!(run.seats[0].name, format!("tick-{}/run", n + 1), "a pane is named after its schedule and its run");
            assert!(run.finished.unwrap() >= run.started);
        }
        assert!(seen[1].started >= seen[0].started + 2, "two seconds apart at least");
        let lines = std::fs::read_to_string(&history).unwrap().lines().count();
        assert!(lines >= 4, "a line for each start and each end, not only the last: {lines}");
        assert_eq!(std::fs::metadata(&history).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_seat_that_asks_a_question_is_a_run_that_needs_the_person_until_it_is_done() {
        use crate::runs::Status;
        // `sleep` is in front of the pane, and what a program in front says about itself is kept (see above).
        let text = "[[schedule]]\nname = \"ask\"\nwhen = \"every 100h\"\nagent = \"sleep 60\"\nproject = \"/tmp\"\n";
        let Some((dir, socket, history, handle, _server)) = scheduled("sched-ask", text) else { return };
        let said = handle.run_now("ask").unwrap();
        assert_eq!(said, "run 1 of ask started");
        assert!(handle.run_now("nope").unwrap_err().contains("no schedule is called nope"));
        let pane = crate::runs::load(&history)[0].seats[0].pane;
        let mut line = Line::over(UnixStream::connect(&socket).unwrap()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        while !crate::control::panes_of(&mut line).unwrap().iter().any(|one| one.id == pane && one.process == "sleep") {
            assert!(Instant::now() < deadline, "the program never came up");
            std::thread::sleep(Duration::from_millis(100));
        }
        tell(&socket, says(pane, Some(AgentState::Waiting), Some("Allow edits to src/lib.rs?".into()))).unwrap();
        let seen = history_until(&history, Duration::from_secs(20), |runs| runs.iter().any(|run| run.status == Status::NeedsYou));
        let waiting = seen.iter().find(|run| run.status == Status::NeedsYou).unwrap_or_else(|| panic!("{seen:?}"));
        assert_eq!(waiting.note.as_deref(), Some("Allow edits to src/lib.rs?"));
        let inbox = crate::runs::inbox(&seen);
        assert_eq!((inbox.len(), inbox[0].schedule.as_str(), inbox[0].status), (1, "ask", Status::NeedsYou));
        tell(&socket, says(pane, Some(AgentState::Done), None)).unwrap();
        let seen = history_until(&history, Duration::from_secs(20), |runs| runs.iter().any(|run| run.status == Status::Done));
        handle.stop();
        assert!(seen.iter().any(|run| run.status == Status::Done), "{seen:?}");
        assert_eq!(seen.len(), 1, "one run, and the question and the end are its changes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_calls_of_an_agent_come_to_what_it_does_and_a_call_that_began_is_no_news_of_the_agent() {
        use crate::activity::{Act, Now, Verb};
        let dir = folder("status-doing");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec = match spawn(1, None) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (pane, _) = seated_without_pty(&server, &spec);
        let said = |state, task: Option<&str>, act| Said { state, message: None, task: task.map(str::to_string), activity: None, agent: None, subagent: None, session: None, act, background: None };
        let status = |pane: &Pane| lock(&pane.inner).status.clone();
        let read = Act::new(Verb::Read, "src/lib.rs");
        // A turn begins; then a call begins: what the agent does is told, and the serial of its word is the same.
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Working), Some("fix it"), None));
        let first = status(&pane).unwrap();
        assert_eq!(first.doing, None, "nothing is done yet: nothing is said");
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Working), None, Some(Note::Begin(read.clone()))));
        let began = status(&pane).unwrap();
        assert_eq!(began.doing.as_ref().and_then(|doing| doing.now.clone()), Some(Now::At { act: read.clone(), same: 1 }));
        assert_eq!(began.serial, first.serial, "a call that began is not news of the agent");
        // The call ended: it is counted, and the agent thinks until the next word.
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Working), None, Some(Note::End { act: read, size: None })));
        let ended = status(&pane).unwrap().doing.unwrap();
        assert_eq!((ended.tally.read, ended.now), (1, Some(Now::Thinking)));
        // A question is what it says it is, and is news.
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Waiting), None, Some(Note::Approval("run git push".into()))));
        let asked = status(&pane).unwrap();
        assert_eq!(asked.doing.as_ref().and_then(|doing| doing.now.clone()), Some(Now::Approval("run git push".into())));
        assert!(asked.serial > first.serial);
        // Done: what it did stays, and nothing is going on; and a new turn does not have the counts of the last.
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Done), None, None));
        let done = status(&pane).unwrap().doing.unwrap();
        assert_eq!((done.now, done.tally.read), (None, 1));
        server.apply_said(&pane, &mut lock(&pane.inner), said(Some(AgentState::Working), Some("next"), None));
        assert_eq!(status(&pane).unwrap().doing, None);
        // What is nothing in particular is forgotten.
        server.apply_said(&pane, &mut lock(&pane.inner), said(None, None, None));
        assert!(status(&pane).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_agent_says_its_turn_ran_at_is_kept_for_the_pane_as_a_word_and_is_taken_back_by_none() {
        let dir = folder("status-ran");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec = match spawn(1, None) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (pane, _) = seated_without_pty(&server, &spec);
        let kept = |pane: &Pane| lock(&pane.inner).ran.clone();
        assert_eq!(kept(&pane), None, "a pane whose agent said nothing has none");
        lock(&pane.inner).set_ran(1, Some("max".into()));
        assert_eq!(kept(&pane).as_deref(), Some("max"));
        // The same word again is kept as it is (a later turn's), and a turn that said none takes the word back.
        lock(&pane.inner).set_ran(1, Some("max".into()));
        assert_eq!(kept(&pane).as_deref(), Some("max"));
        lock(&pane.inner).set_ran(1, None);
        assert_eq!(kept(&pane), None);
        // What is no level's word is not kept: a hook sends what an agent wrote, and the word is shown in a line.
        let long = "x".repeat(MOST_LEVEL_WORD + 1);
        for odd in ["", "Max", "max ", "ma\u{0}x", "m4x", "ultra\n", long.as_str()] {
            assert_eq!(level_word(Some(odd.to_string())), None, "{odd:?}");
        }
        assert_eq!(level_word(Some("xhigh".into())).as_deref(), Some("xhigh"));
        assert_eq!(level_word(None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A pane in `server` that was prepared from `spec` without opening a pseudo-terminal, and the variables that its program
    /// would be given.
    pub(super) fn seated_without_pty(server: &Server, spec: &Spawn) -> (Arc<Pane>, Vec<(&'static str, String)>) {
        let (chat, extra) = pane_chat_and_env(spec, server.standalone);
        let size = Size { cols: spec.cols.max(2), rows: spec.rows.max(1), cell_w: spec.cell_w, cell_h: spec.cell_h };
        let events = Events::default();
        let term = Term::new(osc::emulator(100, Osc52::CopyPaste), &GridSize(size.cols as usize, size.rows as usize), events.clone());
        let (input_tx, _input_rx) = mpsc::channel::<Vec<u8>>();
        let pane = Arc::new(Pane {
            id: spec.pane,
            pid: 0,
            parent_pane: Mutex::new(spec.parent_pane.filter(|&p| p != spec.pane)),
            manager: AtomicBool::new(false),
            wake_mode: AtomicU8::new(0),
            parked: AtomicBool::new(false),
            floating: AtomicBool::new(false),
            kept: Mutex::new(None),
            replaced: Mutex::new(Vec::new()),
            started_as_agent: spec.input.is_some(),
            inner: Mutex::new(PaneInner {
                term,
                parser: Processor::new(),
                events,
                subscribers: Vec::new(),
                size,
                scrollback: 100,
                title: None,
                process: "sh".into(),
                cwd: spec.cwd.clone(),
                plugin_cwd: spec.cwd.clone(),
                exited: None,
                status: None,
                ports: Vec::new(),
                trail: Vec::new(), tracker: Tracker::default(),
                name: None,
                reports: osc::Scanner::with_limit(osc::REPORT_LIMIT),
                taps: osc::Taps::default(),
                voice: Default::default(),
                tsp: None,
                ask: None,
                ran: None,
                chat_over: false,
                mode: None,
                thread_heard: None,
                printed: Instant::now(),
                unsaved: false,
                last_status_at: None,
                last_status_source: None,
                own_state: None,
                last_human_key_at: None,
                turn_started_at: Instant::now(),
                stop_watch: crate::stop_watch::StopWatch::new(),
                light: light::Light::new(),
                tape: pane_tape::Tape::default(),
                quiet: quiet::Quiet::default(),
                done_held: None,
                turn_check: Default::default(),
                closed: Vec::new(),
                start_typed_at: None,
                shell_in_front_at: None,
                password: false,
                front: front::Runs::default(),
                shell_idle_at: None,
                unstarted: ends::Unstarted::Not,
                typed_by_agent: None,
                typed_line: typed_line::Line::default(),
                stop_clock: None,
                asks: sizes::Asks::default(),
            }),
            master: test_master(),
            input: Mutex::new(input_tx),
            unread: unread::Unread::default(),
            drained: AtomicBool::new(false),
            chat,
            #[cfg(any(test, test_support))]
            stop_looks: AtomicU64::new(0),
        });
        lock(&server.panes).insert(spec.pane, pane.clone());
        (pane, extra)
    }

    #[test]
    fn the_plugins_are_told_of_a_folder_once_and_a_folder_that_is_not_known_tells_them_nothing() {
        let mut told = Some("/work/a".to_string());
        assert_eq!(plugins_told_of_cwd(&mut told, Some("/work/a")), None, "the folder they know is no news");
        assert_eq!(plugins_told_of_cwd(&mut told, None), None, "a folder that is not known is no news either");
        assert_eq!(told.as_deref(), Some("/work/a"), "and it does not make them forget the one they know");
        assert_eq!(plugins_told_of_cwd(&mut told, Some("/work/b")), Some("/work/b".to_string()));
        assert_eq!(plugins_told_of_cwd(&mut told, Some("/work/b")), None, "told once, not again");
        assert_eq!(told.as_deref(), Some("/work/b"));
        let mut none_yet = None;
        assert_eq!(plugins_told_of_cwd(&mut none_yet, Some("/w")), Some("/w".to_string()));
    }

    #[test]
    fn a_look_that_finds_no_folder_does_not_take_the_folder_of_the_pane_from_the_windows_where_the_system_cannot_read_one() {
        // A Windows reads the folder of a shell from the system only where the shell says none of its own, so `watch_panes` finds none for a shell that does: what `cursio ps` shows, and what
        // `restart` starts the pane in again, was the folder that the pane began in, and then the empty word that the first look wrote over it. A Unix reads
        // the folder from the system, and a look that finds none tells the windows that none is known, as it did.
        let server = Server::new(false);
        let Request::Spawn(mut spec) = spawn(1, None) else { unreachable!() };
        let (began, said, found) = if cfg!(windows) { (r"C:\work\began", r"C:\work\said", r"C:\work\found") } else { ("/work/began", "/work/said", "/work/found") };
        spec.cwd = Some(began.into());
        let (pane, _) = seated_without_pty(&server, &spec);
        let mut inner = lock(&pane.inner);
        let kept = |folder: &'static str| if cfg!(windows) { Some(folder) } else { None };
        assert_eq!(inner.folder_to_tell(Some(found.into())).as_deref(), Some(found), "a folder that was found is the folder, on any system");
        assert_eq!(inner.folder_to_tell(None).as_deref(), kept(began), "none found: the folder the pane began in");
        // A shell that says where it went (the one word that a Windows has of the folder of a pane) is believed over the folder the pane began in, and not over one
        // that was found.
        inner.taps.cwd = Some(said.into());
        assert_eq!(inner.folder_to_tell(None).as_deref(), kept(said), "none found: the shell's own word");
        assert_eq!(inner.folder_to_tell(Some(found.into())).as_deref(), Some(found), "a folder that was found is believed over the shell's word");
        // What the windows were last told is kept as well, when no look and no shell has anything newer.
        inner.taps.cwd = None;
        inner.cwd = Some(found.into());
        assert_eq!(inner.folder_to_tell(None).as_deref(), kept(found), "none found: the folder the windows were last told");
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_that_a_shell_says_it_went_to_is_not_taken_for_the_one_the_windows_were_told() {
        // `PaneInner::cwd` is what the windows were last told: `watch_panes` compares the folder it finds with it and tells them when
        // the two differ (the Files and Changes panels, and the sessions of a far computer, follow it). The shell's own word of its
        // folder (OSC 7) is heard first, in `read_pane`; if that wrote `cwd`, the windows would never hear that the pane went elsewhere.
        let dir = folder("osc7-cwd");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let Request::Spawn(mut spec) = spawn(1, None) else { unreachable!() };
        spec.cwd = Some("/work/old".into());
        let (pane, _) = seated_without_pty(&server, &spec);
        let (reading, mut writing) = UnixStream::pair().unwrap();
        writing.write_all(b"\x1b]7;file:///work/new\x07").unwrap();
        drop(writing);
        read_pane(server.clone(), pane.clone(), File::from(std::os::fd::OwnedFd::from(reading)));
        let inner = lock(&pane.inner);
        assert_eq!(inner.cwd.as_deref(), Some("/work/old"), "the windows were told the old folder: the watcher tells them the new one");
        assert_eq!(inner.plugin_cwd.as_deref(), Some("/work/new"), "the plugins are told what the shell said");
        drop(inner);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn after_input_checks_the_screen_on_output_and_trailing_timer_not_while_silent() {
        let dir = folder("stop-watch-read-pane");
        let Some((_path, server)) = serve_with(&dir, None) else { return };

        // 1. Silent Working pane after a key: 0 screen checks in `read_pane` / `stop_timer`, and no timer entry queued.
        let Request::Spawn(spec1) = spawn(1, None) else { unreachable!() };
        let (pane1, _) = seated_without_pty(&server, &spec1);
        server.apply_said(&pane1, &mut lock(&pane1.inner), Said::of(AgentState::Working, None));
        server.after_input(&pane1);
        assert!(lock(&server.stop_timer).due.is_empty(), "a key alone schedules no timer wake");
        assert_eq!(pane1.stop_looks.load(Ordering::Relaxed), 0);

        // 2. Output split across two chunks 20 ms apart: first chunk checks at once (`Look::Now`),
        // second chunk schedules a trailing look (`Look::Later`), and the shared timer thread finds the stop line.
        let (reading, mut writing) = UnixStream::pair().unwrap();
        let reader_server = server.clone();
        let reader_pane = pane1.clone();
        let handle = std::thread::spawn(move || {
            read_pane(reader_server, reader_pane, File::from(std::os::fd::OwnedFd::from(reading)));
        });
        writing.write_all(b"  \xe2\x8e\xbf  Interrupted \xc2\xb7 ").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        writing.write_all(b"What should Claude do instead?\r\n").unwrap();
        let started = Instant::now();
        while started.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)) {
            if lock(&pane1.inner).status.as_ref().is_some_and(|s| s.state == AgentState::Done) {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        drop(writing);
        let _ = handle.join();
        let inner1 = lock(&pane1.inner);
        assert_eq!(
            inner1.status.as_ref().map(|s| (s.state, s.message.as_deref())),
            Some((AgentState::Done, Some("Interrupted")))
        );
        assert_eq!(inner1.last_status_source, Some("screen"));
        assert!(inner1.stop_watch.armed().is_none());
        drop(inner1);
        let looks = pane1.stop_looks.load(Ordering::Relaxed);
        assert!((1..=2).contains(&looks), "expected 1 or 2 looks for a two-chunk stop burst, got {looks}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn read_pane_disarms_the_stop_watch_when_an_osc_report_in_the_same_stream_updates_the_status() {
        let dir = folder("stop-watch-osc-disarm");
        let Some((_path, server)) = serve_with(&dir, None) else { return };

        // Case (e): an OSC status report from the agent in `read_pane` advances `status.serial` and disarms the watch,
        // so a stop line in the stream does not overwrite the agent's own word with "Interrupted".
        let Request::Spawn(spec1) = spawn(1, None) else { unreachable!() };
        let (pane1, _) = seated_without_pty(&server, &spec1);
        server.apply_said(&pane1, &mut lock(&pane1.inner), Said::of(AgentState::Working, None));
        server.after_input(&pane1);
        let (reading, mut writing) = UnixStream::pair().unwrap();
        writing
            .write_all(b"\x1b]777;notify;warp://cli-agent;{\"event\":\"stop\",\"response\":\"Done cleanly\"}\x07  \xe2\x8e\xbf  Interrupted \xc2\xb7 What should Claude do instead?\r\n")
            .unwrap();
        drop(writing);
        read_pane(server.clone(), pane1.clone(), File::from(std::os::fd::OwnedFd::from(reading)));
        let inner1 = lock(&pane1.inner);
        assert_eq!(inner1.status.as_ref().map(|s| s.state), Some(AgentState::Done));
        assert_ne!(inner1.status.as_ref().and_then(|s| s.message.as_deref()), Some("Interrupted"));
        assert_eq!(inner1.last_status_source, Some("osc"));
        assert!(inner1.stop_watch.armed().is_none());
        drop(inner1);
        assert_eq!(pane1.stop_looks.load(Ordering::Relaxed), 0);

        // Case (f): a Waiting pane with a menu on its screen goes back to Working when `read_pane` receives the clear.
        let Request::Spawn(spec2) = spawn(2, None) else { unreachable!() };
        let (pane2, _) = seated_without_pty(&server, &spec2);
        let clock2 = Arc::new(Mutex::new(Instant::now()));
        {
            let mut guard2 = lock(&pane2.inner);
            let inner2 = &mut *guard2;
            inner2.stop_clock = Some(clock2.clone());
            let menu_bytes = b"Do you want to proceed?\r\n \xe2\x9d\xaf 1. Yes\r\n   2. No\r\n\r\n Esc to cancel\r\n";
            osc::advance(&mut inner2.parser, &mut inner2.term, &mut inner2.taps, None, menu_bytes);
            server.apply_said(&pane2, inner2, Said::of(AgentState::Waiting, Some("needs your permission")));
        }
        server.after_input(&pane2);
        assert_eq!(lock(&pane2.inner).stop_watch.armed().map(|(_, _, asked)| asked), Some(true));
        let (reading2, mut writing2) = UnixStream::pair().unwrap();
        writing2.write_all(b"\x1b[2J\x1b[Hrunning...\r\n").unwrap();
        drop(writing2);
        read_pane(server.clone(), pane2.clone(), File::from(std::os::fd::OwnedFd::from(reading2)));
        *lock(&clock2) += Duration::from_millis(100);
        {
            let now2 = *lock(&clock2);
            let mut inner2 = lock(&pane2.inner);
            if matches!(inner2.stop_watch.quiet(now2), crate::stop_watch::Look::Now) {
                server.check_stop_watch(&pane2, &mut inner2, now2);
            }
        }
        let inner2 = lock(&pane2.inner);
        assert_eq!(
            inner2.status.as_ref().map(|s| (s.state, s.message.as_deref())),
            Some((AgentState::Working, None))
        );
        assert_eq!(inner2.last_status_source, Some("screen"));
        assert!(inner2.stop_watch.armed().is_none());
        drop(inner2);
        assert_eq!(pane2.stop_looks.load(Ordering::Relaxed), 2);

        // Case (g): a stop line already on the screen before `after_input` is counted in `before`, so non-stop output
        // in `read_pane` leaves the pane Working until a second stop line arrives.
        let Request::Spawn(spec3) = spawn(3, None) else { unreachable!() };
        let (pane3, _) = seated_without_pty(&server, &spec3);
        {
            let mut guard3 = lock(&pane3.inner);
            let inner3 = &mut *guard3;
            let stop_bytes = b"  \xe2\x8e\xbf  Interrupted \xc2\xb7 What should Claude do instead?\r\n";
            osc::advance(&mut inner3.parser, &mut inner3.term, &mut inner3.taps, None, stop_bytes);
            server.apply_said(&pane3, inner3, Said::of(AgentState::Working, None));
        }
        server.after_input(&pane3);
        assert_eq!(lock(&pane3.inner).stop_watch.armed().map(|(_, before, _)| before), Some(1));
        let (reading3, mut writing3) = UnixStream::pair().unwrap();
        writing3.write_all(b"still working...\r\n").unwrap();
        drop(writing3);
        read_pane(server.clone(), pane3.clone(), File::from(std::os::fd::OwnedFd::from(reading3)));
        assert_eq!(lock(&pane3.inner).status.as_ref().map(|s| s.state), Some(AgentState::Working));
        assert_eq!(pane3.stop_looks.load(Ordering::Relaxed), 1);

        // Savings check: a Working pane that prints 400 lines (one every 10 ms for 4 s) after a key makes at most
        // 41 screen checks (`LOOK_MIN` = 100 ms), while a Working pane that prints nothing for 4 s makes 0 checks.
        let Request::Spawn(spec4) = spawn(4, None) else { unreachable!() };
        let (pane4, _) = seated_without_pty(&server, &spec4);
        server.apply_said(&pane4, &mut lock(&pane4.inner), Said::of(AgentState::Working, None));
        server.after_input(&pane4);
        assert_eq!(pane4.stop_looks.load(Ordering::Relaxed), 0);

        let Request::Spawn(spec5) = spawn(5, None) else { unreachable!() };
        let (pane5, _) = seated_without_pty(&server, &spec5);
        let clock5 = Arc::new(Mutex::new(Instant::now()));
        lock(&pane5.inner).stop_clock = Some(clock5.clone());
        server.apply_said(&pane5, &mut lock(&pane5.inner), Said::of(AgentState::Working, None));
        server.after_input(&pane5);
        for i in 0..50 {
            let (reading5, mut writing5) = UnixStream::pair().unwrap();
            writing5.write_all(format!("line {i}\r\n").as_bytes()).unwrap();
            drop(writing5);
            read_pane(server.clone(), pane5.clone(), File::from(std::os::fd::OwnedFd::from(reading5)));
            *lock(&clock5) += Duration::from_millis(10);
        }
        let flood_looks = pane5.stop_looks.load(Ordering::Relaxed);
        assert_eq!(
            flood_looks, 5,
            "50 chunks over 500 ms (one every 10 ms) should make 5 looks, got {flood_looks}"
        );
        assert_eq!(
            pane4.stop_looks.load(Ordering::Relaxed),
            0,
            "silent pane made zero looks while the other pane printed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_that_was_started_to_run_a_chat_has_a_key_of_its_own_and_no_other_pane_has_one() {
        let dir = folder("chat-key");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (first_pane, first_env) = seated_without_pty(&server, &spec_of(1, Some("cursio acp -- agent\r")));
        let (plain_pane, plain_env) = seated_without_pty(&server, &spec_of(2, Some("claude\r")));
        let (third_pane, third_env) = seated_without_pty(&server, &spec_of(3, Some("'/opt/cursio' acp --thoughts -- agent\r")));
        let (_, empty_env) = pane_chat_and_env(&spec_of(4, None), true);
        fn key_in<'a>(env: &'a [(&'static str, String)]) -> Option<&'a str> {
            env.iter().find(|(name, _)| *name == crate::chat::PANE_VARIABLE).map(|(_, value)| value.as_str())
        }
        // Each chat pane has a whole key of its own, which is what its program is given in its environment and what `info_reply`
        // tells the window that asked for it; a pane that is no chat has no key in either place.
        let (first, third) = (first_pane.chat.clone().expect("first chat key"), third_pane.chat.clone().expect("third chat key"));
        assert!(first.is_whole() && third.is_whole());
        assert_ne!(first, third, "each chat pane has a key of its own");
        assert_eq!(key_in(&first_env), Some(first.reveal()));
        assert_eq!(key_in(&third_env), Some(third.reveal()));
        assert_eq!((plain_pane.chat.as_ref(), key_in(&plain_env), key_in(&empty_env)), (None, None, None));
        assert!(matches!(first_pane.info_reply(&lock(&first_pane.inner)), Reply::Info { pane: 1, chat: Some(ref told), .. } if told == &first));
        assert!(matches!(plain_pane.info_reply(&lock(&plain_pane.inner)), Reply::Info { pane: 2, chat: None, .. }));
        // The server says in its greeting that it gives keys, and a window that looks at a pane later (another window, or this
        // one again after the connection broke, or over ssh: all send `Attach`) is told the key in the server's reply to it.
        let mut late = Window::open(&path);
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        assert_eq!(late.wait_for(within, |reply| match reply { Reply::Welcome { chat_tokens, .. } => Some(*chat_tokens), _ => None }), Some(true));
        late.send(&Request::Attach { pane: 1, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
        assert_eq!(
            late.wait_for(within, |reply| match reply { Reply::Info { pane: 1, chat, .. } => Some(chat.clone()), _ => None }),
            Some(Some(first.clone())),
        );
        late.send(&Request::Attach { pane: 2, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
        assert_eq!(late.wait_for(within, |reply| match reply { Reply::Info { pane: 2, chat, .. } => Some(chat.clone()), _ => None }), Some(None));
        // The list of panes, which any window may ask for, has no key in it.
        late.send(&Request::List);
        let listed = late.wait_for(within, |reply| match reply { Reply::Panes(panes) => Some(format!("{panes:?}")), _ => None }).expect("the list");
        assert!(!listed.contains(first.reveal()) && !listed.contains(third.reveal()), "the list of panes holds no key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_window_that_draws_the_document_is_told_it_and_a_window_that_does_not_is_told_nothing_of_it() {
        use crate::tsp::{Native, Tsp};
        let dir = folder("tsp-native");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec = match spawn(1, None) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (pane, _) = seated_without_pty(&server, &spec);
        let apc = |verb: char, body: &str| format!("\x1b_tsp;{verb};{body}\x1b\\").into_bytes();
        {
            let mut inner = lock(&pane.inner);
            let size = inner.size;
            inner.tsp = Some(Box::new(Tsp::new(size, true)));
            // The program draws before any window looks.
            hear_surface(&pane, &mut inner, &apc('o', r#"{"id":"s:1","mode":"screen"}"#));
            let first = r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col","c":[{"id":"t","k":"text","p":{"text":"hello"}}]}]]}"#;
            hear_surface(&pane, &mut inner, &apc('f', first));
        }
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let attach = Request::Attach { pane: 1, cols: 0, rows: 0, cell_w: 0, cell_h: 0 };
        let mut drawing = Window::drawing(&path);
        let mut plain = Window::open(&path);
        drawing.send(&attach);
        plain.send(&attach);
        // One that draws starts from the document as it is, before anything else about the pane.
        let told = drawing.wait_for(within, |reply| match reply { Reply::Surface { pane: 1, news } => Some(news.clone()), _ => None });
        let Some(Native::Snapshot { surfaces, structured: false }) = told else { panic!("no snapshot: {told:?}") };
        assert_eq!((surfaces.len(), surfaces[0].id.as_str(), surfaces[0].mode.as_str()), (1, "s:1", "screen"));
        assert_eq!(surfaces[0].ops.len(), 2, "the column, and the text in it, one `add` each");
        // One that does not is told what it always was.
        let mut stray = false;
        let info = plain.wait_for(within, |reply| {
            stray |= matches!(reply, Reply::Surface { .. });
            matches!(reply, Reply::Info { pane: 1, .. }).then_some(())
        });
        assert!(info.is_some() && !stray, "a window that did not ask is told no document");
        // What the program says next goes to the first, change by change, and not to the second.
        {
            let mut inner = lock(&pane.inner);
            hear_surface(&pane, &mut inner, &apc('f', r#"{"sf":"s:1","s":2,"ops":[["text","t","append"," world"]]}"#));
            hear_surface(&pane, &mut inner, &apc('x', r#"{"id":"s:1"}"#));
        }
        let frame = drawing.wait_for(within, |reply| match reply { Reply::Surface { news: Native::Frame { sf, ops }, .. } => Some((sf.clone(), ops.clone())), _ => None });
        assert_eq!(frame, Some(("s:1".to_string(), vec![serde_json::json!(["text", "t", "append", " world"])])));
        let closed = drawing.wait_for(within, |reply| match reply { Reply::Surface { news: Native::Close { id }, .. } => Some(id.clone()), _ => None });
        assert_eq!(closed.as_deref(), Some("s:1"));
        assert!(plain.wait_for(Duration::from_millis(300), |reply| matches!(reply, Reply::Surface { .. }).then_some(())).is_none());
        // A window that comes back after its connection broke is told all of it again, and the program's closing is in it.
        let mut again = Window::drawing(&path);
        again.send(&attach);
        let news = again.wait_for(within, |reply| match reply { Reply::Surface { pane: 1, news } => Some(news.clone()), _ => None });
        assert_eq!(news, Some(Native::Snapshot { structured: false, surfaces: Vec::new() }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_whose_chat_is_over_does_not_tell_its_key_to_any_window_afterwards() {
        let dir = folder("chat-key-over");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (first_pane, _) = seated_without_pty(&server, &spec_of(1, Some("cursio acp -- agent\r")));
        let (plain_pane, _) = seated_without_pty(&server, &spec_of(2, Some("claude\r")));
        let (third_pane, _) = seated_without_pty(&server, &spec_of(3, Some("'/opt/cursio' acp --thoughts -- agent\r")));
        let (first, third) = (first_pane.chat.clone().expect("first chat key"), third_pane.chat.clone().expect("third chat key"));
        let over = serde_json::to_string(&crate::chat::Event::Over).unwrap();
        let hello = r#"{"t":"hello","who":"Claude","cwd":"~","ready":true}"#;
        let frame = |rest: &str| format!("\x1b]7700;{rest}\x07").into_bytes();

        // Forged Over frames (no key, empty, old word, another pane's key) and other events with the pane's key do not end
        // the chat.
        for rest in [over.clone(), format!(";{over}"), format!("1;{over}"), format!("{};{over}", third.reveal()), format!("{};{hello}", first.reveal())] {
            server.hear_output(&first_pane, &mut lock(&first_pane.inner), &frame(&rest));
            server.hear_output(&plain_pane, &mut lock(&plain_pane.inner), &frame(&rest));
        }
        assert!(matches!(first_pane.info_reply(&lock(&first_pane.inner)), Reply::Info { pane: 1, chat: Some(ref told), .. } if told == &first));
        assert!(matches!(plain_pane.info_reply(&lock(&plain_pane.inner)), Reply::Info { pane: 2, chat: None, .. }));

        // Once the pane's own key says Over, `info_reply` says `chat: None`, and a window that attaches later is never given
        // the key.
        server.hear_output(&first_pane, &mut lock(&first_pane.inner), &frame(&format!("{};{over}", first.reveal())));
        assert!(matches!(first_pane.info_reply(&lock(&first_pane.inner)), Reply::Info { pane: 1, chat: None, .. }));
        let after = frame(&format!("{};{hello}", first.reveal()));
        let mut inner = lock(&first_pane.inner);
        inner.thread_heard = None;
        server.hear_output(&first_pane, &mut inner, &after);
        assert!(inner.thread_heard.is_none());
        drop(inner);
        let mut late = Window::open(&path);
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        late.send(&Request::Attach { pane: 1, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
        assert_eq!(late.wait_for(within, |reply| match reply { Reply::Info { pane: 1, chat, .. } => Some(chat.clone()), _ => None }), Some(None));

        // An Over frame cut across two reads is still found.
        let whole = frame(&format!("{};{over}", third.reveal()));
        let mid = whole.len() / 2;
        server.hear_output(&third_pane, &mut lock(&third_pane.inner), &whole[..mid]);
        assert!(matches!(third_pane.info_reply(&lock(&third_pane.inner)), Reply::Info { pane: 3, chat: Some(ref told), .. } if told == &third));
        server.hear_output(&third_pane, &mut lock(&third_pane.inner), &whole[mid..]);
        assert!(matches!(third_pane.info_reply(&lock(&third_pane.inner)), Reply::Info { pane: 3, chat: None, .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bracketed_say_strips_escape_and_interrupt_bytes() {
        assert_eq!(say_bytes("a\x1bb\x03c\nd", true), b"\x1b[200~abc\rd\x1b[201~");
        // The other control characters are left out as a paste leaves them (`paste_safe`), the tab is text.
        assert_eq!(say_bytes("a\x04b\x1ac\x7f\td", true), b"\x1b[200~abc\td\x1b[201~");
        assert_eq!(say_bytes("a\nb", false), b"a\rb");
    }

    /// The rule of a paste is not the brackets' own: a shell that has asked for none takes a control character of a say for the key of its line editor, so the text is made safe with the brackets
    /// and without them, and it is the text that the reader of the cap is given (`typed_line`).
    #[test]
    fn a_say_is_made_safe_as_a_paste_is_with_the_brackets_and_without_them() {
        // The text that is said, and the bytes that the program is given between its brackets, or alone where it has asked for none.
        let table: [(&str, &[u8]); 12] = [
            ("ls -la", b"ls -la"),
            ("a\nb", b"a\rb"),
            ("a\r\nb", b"a\rb"),
            ("a\tb", b"a\tb"),
            ("a\x03b", b"ab"),
            ("a\x04b", b"ab"),
            ("echo # \x15claude", b"echo # claude"),
            ("a\x17b\x0bc\x01d\x05e", b"abcde"),
            ("a\x7fb\x08c\0d", b"abcd"),
            ("a\x1b[Db\x1bOAc", b"a[DbOAc"),
            ("\x1b[200~inside\x1b[201~", b"[200~inside[201~"),
            ("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}\x03 \u{65e5}\u{672c}", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{65e5}\u{672c}".as_bytes()),
        ];
        for (said, typed) in table {
            assert_eq!(say_bytes(said, false), typed, "{said:?} with no brackets");
            assert_eq!(say_bytes(said, true), [b"\x1b[200~".as_slice(), typed, b"\x1b[201~".as_slice()].concat(), "{said:?} between the brackets");
            assert_eq!(said_text(said).as_bytes(), typed, "{said:?}: the reader of the cap is given what is typed");
        }
    }

    #[test]
    fn a_chat_is_typed_as_it_is_so_that_the_shell_it_began_in_stays_when_its_agent_is_gone() {
        assert_eq!(typed_to_start("'/opt/cursio' acp -- agent\r".into()), "'/opt/cursio' acp -- agent\r");
        assert_eq!(typed_to_start("FOO=1 '/opt/cursio' acp -- agent\r".into()), "FOO=1 '/opt/cursio' acp -- agent\r");
    }

    #[test]
    fn subagent_child_status_wakes_parent_pane_and_close_subtree_stops_descendants() {
        let dir = folder("subagent-wake");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let (parent, _) = seated_without_pty(&server, &spec_of(10, None, Some("cursio acp -- agent\r")));
        let (child, _) = seated_without_pty(&server, &spec_of(11, Some(10), Some("claude\r")));
        let (_grandchild, _) = seated_without_pty(&server, &spec_of(12, Some(11), Some("claude\r")));
        // What a window is told of a pane when it first looks at it says which pane began it, as it does not otherwise
        // until the pane first asks or ends.
        assert!(matches!(child.info_reply(&lock(&child.inner)), Reply::Info { pane: 11, parent: Some(10), .. }));
        assert!(matches!(parent.info_reply(&lock(&parent.inner)), Reply::Info { pane: 10, parent: None, .. }));

        let mut win = Window::open(&path);
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let welcome_parents = win
            .wait_for(within, |r| match r {
                Reply::Welcome { parent_panes, .. } => Some(parent_panes.clone()),
                _ => None,
            })
            .expect("Welcome reply");
        assert_eq!(welcome_parents, vec![(11, 10), (12, 11)]);

        // Child transitions to Waiting with a question -> wakes parent 10.
        win.send(&Request::Status {
            background: None,
            pane: 11,
            state: Some(AgentState::Waiting),
            agent: Some("claude".into()),
            message: Some("Approve command?".into()),
            task: None,
            activity: None,
            subagent: None,
            session: None,
            act: None,
        });
        let wake = win
            .wait_for(within, |r| match r {
                Reply::SubagentWake(w) if w.parent_pane == 10 && w.child_pane == 11 => Some(w.clone()),
                _ => None,
            })
            .expect("SubagentWake reply");
        assert!(win.wait_for(within, |r| matches!(r, Reply::Ok).then_some(())).is_some());
        assert_eq!(wake.state, AgentState::Waiting);
        assert_eq!(wake.ask.as_deref(), Some("Approve command?"));
        assert_eq!(
            crate::asked::subagent_ask_for(10).as_deref(),
            Some("pane 11 (claude): Approve command?")
        );
        {
            let p_inner = lock(&parent.inner);
            let p_status = p_inner.status.as_ref().expect("parent status");
            assert_eq!(p_status.subagents.len(), 1);
            assert_eq!(p_status.subagents[0].activity.as_deref(), Some("Approve command?"));
            assert_eq!(p_status.state, AgentState::Waiting);
        }

        // Request::Explain returns exact signals for pane 11.
        let items = server.explain(Some(11)).expect("explain pane 11");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].pane, 11);
        assert_eq!(items[0].parent_pane, Some(10));
        assert_eq!(items[0].child_panes, vec![12]);
        assert_eq!(items[0].state, Some(AgentState::Waiting));
        assert_eq!(items[0].last_hook_event.as_deref(), Some("hook:Waiting"));
        assert_eq!(items[0].active_ask.as_deref(), Some("Approve command?"));

        // When child 11 resumes Working and then finishes Done, parent 10 transitions out of synthetic Waiting.
        win.send(&Request::Status {
            background: None,
            pane: 11,
            state: Some(AgentState::Working),
            agent: Some("claude".into()),
            message: None,
            task: None,
            activity: Some("Running tests".into()),
            subagent: None,
            session: None,
            act: None,
        });
        assert!(win.wait_for(within, |r| matches!(r, Reply::Ok).then_some(())).is_some());
        {
            let p_inner = lock(&parent.inner);
            let p_status = p_inner.status.as_ref().expect("parent status");
            assert_eq!(p_status.state, AgentState::Working);
            assert!(crate::asked::subagent_ask_for(10).is_none());
        }

        win.send(&Request::Status {
            background: None,
            pane: 11,
            state: Some(AgentState::Done),
            agent: Some("claude".into()),
            message: Some("All green".into()),
            task: None,
            activity: None,
            subagent: None,
            session: None,
            act: None,
        });
        assert!(
            win.wait_for(within, |r| match r {
                Reply::SubagentWake(w) if w.parent_pane == 10 && w.child_pane == 11 && w.state == AgentState::Done => Some(()),
                _ => None,
            })
            .is_some()
        );
        {
            let p_inner = lock(&parent.inner);
            let p_status = p_inner.status.as_ref().expect("parent status");
            assert_eq!(p_status.state, AgentState::Done);
            assert!(p_status.subagents[0].done);
        }

        // Request::CloseSubtree on parent 10 closes 12, 11, and 10 cleanly.
        assert_eq!(server.subtree_ids(10), vec![10, 11, 12]);
        let closed = server.close_subtree(10);
        assert_eq!(closed, vec![12, 11, 10]);
        assert!(lock(&server.panes).is_empty());
        assert!(crate::asked::subagent_ask_for(10).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_all_atomic_persists_session_state_and_scrollback() {
        let dir = folder("flush-atomic");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>| match spawn(pane, None) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let (p1, _) = seated_without_pty(&server, &spec_of(1, None));
        let (_p2, _) = seated_without_pty(&server, &spec_of(2, Some(1)));
        {
            let mut guard = lock(&p1.inner);
            let inner = &mut *guard;
            inner.parser.advance(&mut inner.term, b"atomic scrollback line\r\n");
            inner.unsaved = true;
        }
        server.hear_output(&p1, &mut lock(&p1.inner), b"atomic scrollback line\r\n");

        server.flush_all_atomic(&dir).expect("flush_all_atomic");

        let state_path = dir.join("session.json");
        assert!(state_path.exists(), "session.json must be written atomically");
        let state_json: serde_json::Value = serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();
        assert_eq!(state_json["panes"].as_array().unwrap().len(), 2);
        assert_eq!(state_json["panes"][1]["parent_pane"], 1);

        let loaded = scrollsave::read(&dir, 1).expect("saved scrollback for pane 1");
        assert!(String::from_utf8_lossy(&loaded.text).contains("atomic scrollback line"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn orchestration_caps_enforce_depth_and_plain_shell_root_is_depth_zero() {
        let dir = folder("orch-depth");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let cfg = config::Config::default();
        let orch = config::OrchestrationConfig { enabled: true, max_depth: 1, max_children: 6, max_tab_panes: 8, ..Default::default() };

        // Plain shell pane 1 (not an agent): spawning a child from it gives depth 0, not 1.
        let (shell, _) = seated_without_pty(&server, &spec_of(1, None, None));
        assert!(!shell.is_agent(&lock(&shell.inner), &cfg));
        assert_eq!(spawn_depth_from(&server.relations(&cfg), 1), 0);
        assert!(check_orchestration_caps(&orch, &server.relations(&cfg), Some(1)).is_ok());

        // Even when a child later gives the plain shell synthetic "subagent" status, pane 1 stays a non-agent shell.
        {
            let mut inner = lock(&shell.inner);
            inner.last_status_source = Some("subagent");
            inner.status = Some(crate::wire::PaneStatus {
                state: AgentState::Working,
                agent: Some("claude".into()),
                message: None,
                task: None,
                activity: None,
                subagents: Vec::new(),
                session: None,
                serial: 1,
                doing: None,
            });
        }
        assert!(!shell.is_agent(&lock(&shell.inner), &cfg));
        assert_eq!(spawn_depth_from(&server.relations(&cfg), 1), 0);

        // Root agent 10 (depth 0) -> child agent 11 (depth 1): allowed under max_depth = 1.
        let (_root, _) = seated_without_pty(&server, &spec_of(10, None, Some("claude\r")));
        assert_eq!(agent_depth_of(&server.relations(&cfg), 10), 0);
        assert_eq!(spawn_depth_from(&server.relations(&cfg), 10), 1);
        assert!(check_orchestration_caps(&orch, &server.relations(&cfg), Some(10)).is_ok());

        let (_child, _) = seated_without_pty(&server, &spec_of(11, Some(10), Some("claude\r")));
        assert_eq!(agent_depth_of(&server.relations(&cfg), 11), 1);
        assert_eq!(spawn_depth_from(&server.relations(&cfg), 11), 2);

        // Child 11 (depth 1) spawning grandchild (depth 2) with max_depth = 1 -> refused.
        let err = check_orchestration_caps(&orch, &server.relations(&cfg), Some(11)).unwrap_err();
        assert!(err.starts_with("refused:") && err.contains("orchestration.max_depth"), "{err}");

        // Server::infos populates parent and children.
        let infos = server.infos();
        let root_info = infos.iter().find(|i| i.id == 10).unwrap();
        let child_info = infos.iter().find(|i| i.id == 11).unwrap();
        assert_eq!(root_info.parent, None);
        assert_eq!(root_info.children, vec![11]);
        assert_eq!(child_info.parent, Some(10));
        assert!(child_info.children.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn orchestration_caps_enforce_live_children_and_enabled_flag() {
        let dir = folder("orch-children");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let cfg = config::Config::default();
        let orch = config::OrchestrationConfig { enabled: true, max_depth: 2, max_children: 2, max_tab_panes: 8, ..Default::default() };
        let (_parent, _) = seated_without_pty(&server, &spec_of(1, None, Some("claude\r")));

        // First two children succeed.
        assert!(check_orchestration_caps(&orch, &server.relations(&cfg), Some(1)).is_ok());
        let (c1, _) = seated_without_pty(&server, &spec_of(2, Some(1), Some("claude\r")));
        assert!(check_orchestration_caps(&orch, &server.relations(&cfg), Some(1)).is_ok());
        let (_c2, _) = seated_without_pty(&server, &spec_of(3, Some(1), Some("claude\r")));

        // Third live child is refused (max_children = 2).
        let err = check_orchestration_caps(&orch, &server.relations(&cfg), Some(1)).unwrap_err();
        assert!(err.starts_with("refused:") && err.contains("orchestration.max_children"), "{err}");

        // Once child 2 exits, another spawn is allowed.
        lock(&c1.inner).exited = Some(0);
        assert_eq!(live_children_of(&server.relations(&cfg), 1), vec![3]);
        assert!(check_orchestration_caps(&orch, &server.relations(&cfg), Some(1)).is_ok());

        // When orchestration.enabled = false, any spawn with parent_pane = Some(_) is refused, while None works.
        let disabled = config::OrchestrationConfig { enabled: false, max_depth: 2, max_children: 6, max_tab_panes: 8, ..Default::default() };
        let err = check_orchestration_caps(&disabled, &server.relations(&cfg), Some(1)).unwrap_err();
        // Mended to the NEW fact (fix132 r1): the refusal no longer tells an agent to set `orchestration.enabled = true`; it names the switch and says it is the person's.
        assert!(err.starts_with("refused:") && err.contains("`orchestration.enabled`") && !err.contains("= true"), "{err}");
        assert!(check_orchestration_caps(&disabled, &server.relations(&cfg), None).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn idempotence_table_returns_existing_pane_or_refuses_different_command() {
        let dir = folder("orch-idem");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let (_parent, _) = seated_without_pty(&server, &spec_of(1, None, Some("claude\r")));
        let (_child, _) = seated_without_pty(&server, &spec_of(2, Some(1), Some("claude --print\r")));
        let now = Instant::now();
        let mut table = HashMap::new();

        // First call with key "review" -> Fresh; record pane 2.
        assert_eq!(check_idem_table(&mut table, Some(1), "review", Some("claude --print\r"), now), IdemOutcome::Fresh);
        table.insert(
            (Some(1), "review".to_string()),
            IdemEntry { pane: 2, input: Some("claude --print\r".to_string()), at: now },
        );

        // Repeat with same (parent, key, command) within TTL -> Replay(2).
        assert_eq!(
            check_idem_table(&mut table, Some(1), "review", Some("claude --print\r"), now + Duration::from_secs(5)),
            IdemOutcome::Replay(2)
        );

        // Repeat with same (parent, key) but different command -> Mismatch.
        match check_idem_table(&mut table, Some(1), "review", Some("codex\r"), now + Duration::from_secs(5)) {
            IdemOutcome::Mismatch(msg) => assert!(msg.starts_with("refused: idempotence key `review`"), "{msg}"),
            other => panic!("expected Mismatch, got {other:?}"),
        }

        // Different parent with same key -> Fresh (scoped per parent_pane).
        assert_eq!(check_idem_table(&mut table, Some(99), "review", Some("codex\r"), now + Duration::from_secs(5)), IdemOutcome::Fresh);

        // After TTL expires, repeating the key gets Fresh.
        assert_eq!(
            check_idem_table(&mut table, Some(1), "review", Some("claude --print\r"), now + IDEM_TTL + Duration::from_secs(1)),
            IdemOutcome::Fresh
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parent_report_text_redacts_secrets_cuts_on_line_boundary_and_merges_within_2s() {
        let now = Instant::now();

        // Single Done, Waiting, Error formats match the exact specification.
        let done_report = format_single_child_report(
            &ChildReport {
                background: 0,
                child_pane: 7,
                child_name: "codex".into(),
                state: AgentState::Done,
                duration: Duration::from_secs(4 * 60 + 12),
                detail: "All tests pass.".into(),
                at: now,
                folder: None,
                said: None,
                wait: None,
            },
            0,
        );
        assert_eq!(
            done_report,
            "[cursio] pane 7 (codex) finished in 4m12s. Its last answer: \"All tests pass.\" (read all of it: cursio read 7)"
        );

        let waiting = ChildReport {
            background: 0,
            child_pane: 7,
            child_name: "codex".into(),
            state: AgentState::Waiting,
            duration: Duration::from_secs(15),
            detail: "Allow git push?".into(),
            at: now,
            folder: None,
            said: None,
            wait: None,
        };
        // A wait of which the kind is not known (a wake that carries no report) says all of it, short; one that is known says what it is and
        // what the Manager's agent may do about it (`wait_kind::wait_clause`, word for word in `wait_kind_tests`). It no longer says `Do not answer it
        // yourself; tell the user` for every wait: a Manager may answer a plain question and refuse a permission with a reason.
        assert_eq!(
            format_single_child_report(&waiting, 0),
            "[cursio] pane 7 (codex) is waiting for the person: \"Allow git push?\". A plain question you may answer (cursio answer 7); a permission only the user can allow, though you may refuse it with a reason; if you cannot tell which it is, tell the user."
        );
        let permission = ChildReport { wait: Some(crate::waiting::Kind::Permission), ..waiting.clone() };
        let permission_report = format_single_child_report(&permission, 0);
        assert!(
            permission_report.starts_with("[cursio] pane 7 (codex) needs permission: \"Allow git push?\". Only the user can allow it")
                && permission_report.ends_with("Never allow it yourself."),
            "{permission_report}"
        );
        let question = ChildReport { wait: Some(crate::waiting::Kind::Question), ..waiting };
        let question_report = format_single_child_report(&question, 0);
        assert!(
            question_report.starts_with("[cursio] pane 7 (codex) asks: \"Allow git push?\". You may answer it: cursio answer 7")
                && question_report.ends_with("If you cannot answer it, tell the user."),
            "{question_report}"
        );

        let error_report = format_single_child_report(
            &ChildReport {
                background: 0,
                child_pane: 7,
                child_name: "codex".into(),
                state: AgentState::Error,
                duration: Duration::from_secs(4 * 60 + 12),
                detail: "process exited with code 1".into(),
                at: now,
                folder: None,
                said: None,
                wait: None,
            },
            0,
        );
        assert_eq!(
            error_report,
            "[cursio] pane 7 (codex) failed in 4m12s: \"process exited with code 1\" (read all of it: cursio read 7)"
        );

        // Secret-shaped strings are redacted via crate::report::redact.
        let fake_sk = format!("sk-{}", "a".repeat(28));
        let fake_ghp = format!("ghp_{}", "B".repeat(36));
        let redacted = clean_report_excerpt(&format!("token={fake_sk} and github={fake_ghp}"));
        assert!(!redacted.contains(&fake_sk), "secret not redacted: {redacted}");
        assert!(!redacted.contains(&fake_ghp), "github token not redacted: {redacted}");
        assert_eq!(redacted, "token=<removed> and github=<removed>");

        // Over 1,200 chars with newlines cuts on a line boundary <= 1,200 chars.
        let mut lines = Vec::new();
        for idx in 0..30 {
            lines.push(format!("line {idx:02}: {}", "x".repeat(45)));
        }
        let multi = lines.join("\n");
        assert!(multi.chars().count() > REPORT_MAX_CHARS);
        let cut_multi = clean_report_excerpt(&multi);
        assert!(cut_multi.chars().count() <= REPORT_MAX_CHARS);
        assert!(cut_multi.lines().all(|l| l.len() == "line 00: ".len() + 45), "expected clean line cut: {cut_multi}");

        // Single unbroken line over 1,200 chars is capped at 1,200 chars with ellipsis.
        let single_long = "z".repeat(1500);
        let cut_single = clean_report_excerpt(&single_long);
        assert_eq!(cut_single.chars().count(), REPORT_MAX_CHARS);
        assert!(cut_single.ends_with('\u{2026}'));
    }

    #[test]
    fn a_child_that_finished_in_another_folder_says_where_and_one_in_the_same_folder_says_nothing_new() {
        let child = |state: AgentState, folder: Option<String>| ChildReport {
            background: 0,
            child_pane: 7,
            child_name: "builder".into(),
            state,
            duration: Duration::from_secs(12),
            detail: "Settings page written".into(),
            at: Instant::now(),
            folder,
            said: None,
            wait: None,
        };
        let said = |folder: Option<String>| format_single_child_report(&child(AgentState::Done, folder), 0);
        let plain = "[cursio] pane 7 (builder) finished in 12s. Its last answer: \"Settings page written\" (read all of it: cursio read 7)";

        // The same folder (a slash at the end is the same one), or one that is not known: the report is as it always was.
        assert_eq!(said(report_folder(Some("/work/app"), Some("/work/app/"))), plain);
        assert_eq!(said(report_folder(None, Some("/work/app"))), plain);
        assert_eq!(said(report_folder(Some("/work/app"), None)), plain);
        // Another folder, a Worktree: the report says where, after the verb, in the words of the owner.
        assert_eq!(
            said(report_folder(Some("/work/app-tree"), Some("/work/app"))),
            "[cursio] pane 7 (builder) finished (in /work/app-tree) in 12s. Its last answer: \"Settings page written\" (read all of it: cursio read 7)"
        );
        // The home folder reads `~`, as it does in every other place that names a folder; a folder that only begins with the same letters is not it.
        let home = procinfo::home().expect("a home folder");
        let under = home.join("worktrees").join("app-2");
        assert_eq!(report_folder(under.to_str(), Some("/work/app")).as_deref(), Some("~/worktrees/app-2"));
        let beside = format!("{}-other/x", home.display());
        assert_eq!(report_folder(Some(&beside), Some("/work/app")).as_deref(), Some(beside.as_str()));
        // A part of the path that looks like a key is taken out as it is in the answer, and a line break does not split the clause.
        let key = format!("ghp_{}", "B".repeat(36));
        let secret = said(report_folder(Some(&format!("/srv/{key}/app\nfinished")), Some("/work/app")));
        assert!(!secret.contains(&key), "{secret}");
        assert!(secret.contains("finished (in /srv/<removed>/app finished) in 12s."), "{secret}");
        // The words of a child that is not done are as they were: the folder is told where an answer is.
        let waiting = |folder: Option<String>| format_single_child_report(&child(AgentState::Waiting, folder), 0);
        assert_eq!(waiting(Some("/work/app-tree".into())), waiting(None));

        // End to end: a child that stands in the folder of its Manager says nothing new, one in another folder says where.
        let dir = folder("report-folder");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: &str, cwd: &str| match spawn(pane, Some(input)) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec.cwd = Some(cwd.to_string());
                spec
            }
            _ => unreachable!(),
        };
        let _manager = seated_without_pty(&server, &spec_of(20, None, "cursio acp -- agent\r", "/work/app"));
        let _near = seated_without_pty(&server, &spec_of(21, Some(20), "claude\r", "/work/app"));
        let _far = seated_without_pty(&server, &spec_of(22, Some(20), "claude\r", "/work/app-tree"));
        let mut win = Window::open(&path);
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let mut report_of = |child: u32| {
            win.send(&says(child, Some(AgentState::Working), None));
            assert!(win.wait_for(within, |r| matches!(r, Reply::Ok).then_some(())).is_some());
            win.send(&says(child, Some(AgentState::Done), Some("All green".into())));
            win.wait_for(within, |r| match r {
                Reply::SubagentWake(w) if w.child_pane == child && w.state == AgentState::Done => Some(w.report.clone()),
                _ => None,
            })
            .expect("the wake of a child that finished")
            .expect("the wake carries its report")
        };
        let near = report_of(21);
        assert!(near.starts_with("[cursio] pane 21 ") && near.contains(") finished in "), "{near}");
        assert!(!near.contains("(in "), "the same folder says nothing new: {near}");
        let far = report_of(22);
        assert!(far.contains(") finished (in /work/app-tree) in "), "another folder says where: {far}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parent_report_inbox_enforces_15s_rate_limit_30_per_hour_cap_and_16_item_dropped_count() {
        let t0 = Instant::now();
        let make = |pane: u32, detail: &str, at: Instant| ChildReport {
            background: 0,
            child_pane: pane,
            child_name: "codex".into(),
            state: AgentState::Done,
            duration: Duration::from_secs(5),
            detail: detail.into(),
            at,
            folder: None,
            said: None,
            wait: None,
        };

        // 1. 15 s minimum interval and 5 s human typing cooldown.
        let mut inbox = ParentReportBox::default();
        inbox.enqueue(make(2, "first", t0));
        // Held when parent is not idle.
        assert!(inbox.poll_ready(false, None, t0).is_none());
        // Held when human typed 2 s ago (< 5 s cooldown).
        assert!(inbox.poll_ready(true, Some(t0), t0 + Duration::from_secs(2)).is_none());
        // Delivered once human cooldown (5 s) passes and parent is idle.
        let msg1 = inbox.poll_ready(true, Some(t0), t0 + Duration::from_secs(5)).expect("delivered after 5s");
        assert!(msg1.contains("pane 2 (codex) finished in 5s"));

        // Next report 4 s later is held by the 15 s rate limit; a third 6 s later merges with it at +15 s.
        let t_sent = t0 + Duration::from_secs(5);
        inbox.enqueue(make(3, "second", t_sent + Duration::from_secs(4)));
        assert!(inbox.poll_ready(true, None, t_sent + Duration::from_secs(4)).is_none());
        inbox.enqueue(make(4, "third", t_sent + Duration::from_secs(6)));
        assert!(inbox.poll_ready(true, None, t_sent + Duration::from_secs(14)).is_none());
        let msg2 = inbox
            .poll_ready(true, None, t_sent + Duration::from_secs(15))
            .expect("delivered at 15s interval");
        assert!(msg2.starts_with("[cursio] 2 agents finished: pane 3 (codex)"));
        assert!(msg2.contains("pane 4 (codex)"));

        // 2. 16-item inbox capacity with oldest-dropped count.
        let mut overflow = ParentReportBox::default();
        for idx in 1..=20 {
            overflow.enqueue(make(idx, &format!("ans-{idx}"), t0));
        }
        assert_eq!(overflow.pending.len(), INBOX_CAPACITY);
        assert_eq!(overflow.dropped, 4);
        let msg_overflow = overflow.poll_ready(true, None, t0).expect("flush overflow");
        assert!(msg_overflow.starts_with("[cursio] 16 agents finished: pane 5 (codex)"));
        assert!(!msg_overflow.contains("pane 4 (codex)"));
        assert!(msg_overflow.ends_with("(+4 earlier reports dropped)"), "{msg_overflow}");
        assert_eq!(overflow.dropped, 0);

        // 3. 30 per hour cap.
        let mut hourly = ParentReportBox::default();
        for i in 0..REPORT_MAX_PER_HOUR {
            let now = t0 + Duration::from_secs((i as u64) * 20);
            hourly.enqueue(make(100 + i as u32, "ok", now));
            assert!(hourly.poll_ready(true, None, now).is_some(), "send {i} should succeed");
        }
        // 31st within the hour (at 30 * 20 = 600 s < 3600 s) is held even though >= 15 s since the 30th.
        let t_blocked = t0 + Duration::from_secs(30 * 20);
        hourly.enqueue(make(200, " thirty-first", t_blocked));
        assert!(hourly.poll_ready(true, None, t_blocked).is_none());
        // Once 3600 s from t0 elapses, the first slot expires and the 31st is delivered.
        let msg31 = hourly
            .poll_ready(true, None, t0 + REPORT_HOURLY_WINDOW)
            .expect("delivered after 1h window rolls");
        assert!(msg31.contains("pane 200 (codex)"));
    }

    #[test]
    fn terminal_parent_delivery_suppresses_during_live_wait_and_flushes_on_idle() {
        let dir = folder("orch2-term-parent");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let (parent, _extra) = seated_without_pty(&server, &spec_of(1, None, Some("claude\r")));
        let (parent_tx, parent_rx) = mpsc::channel::<Vec<u8>>();
        *lock(&parent.input) = parent_tx;
        let (child, _child_extra) = seated_without_pty(&server, &spec_of(2, Some(1), Some("codex\r")));

        // Put parent in Working state first.
        server.apply_said(
            &parent,
            &mut lock(&parent.inner),
            Said { state: Some(AgentState::Working), agent: Some("claude".into()), ..Said::nothing() },
        );

        // 1. Live `wait` suppression: when parent (pane 1) is waiting on child (pane 2),
        // child finishing does not enqueue or type a report into parent.
        server.set_live_wait(77, 1, vec![2]);
        assert!(server.is_waiting_on(1, 2));
        server.apply_said(
            &child,
            &mut lock(&child.inner),
            Said {
                state: Some(AgentState::Done),
                agent: Some("codex".into()),
                message: Some("suppressed answer".into()),
                ..Said::nothing()
            },
        );
        assert!(parent_rx.try_recv().is_err());
        assert!(
            lock(&server.parent_reports)
                .get(&1)
                .is_none_or(|b| b.pending.is_empty())
        );
        server.clear_client_waits(77);
        assert!(!server.is_waiting_on(1, 2));

        // 2. When parent is Working and not in `wait`, child finishing queues in parent's inbox
        // and is delivered as soon as parent transitions to Done.
        server.apply_said(
            &child,
            &mut lock(&child.inner),
            Said { state: Some(AgentState::Working), agent: Some("codex".into()), ..Said::nothing() },
        );
        server.apply_said(
            &child,
            &mut lock(&child.inner),
            Said {
                state: Some(AgentState::Done),
                agent: Some("codex".into()),
                message: Some("queued while parent busy".into()),
                ..Said::nothing()
            },
        );
        assert!(parent_rx.try_recv().is_err(), "must not type into Working parent");
        assert_eq!(lock(&server.parent_reports).get(&1).map(|b| b.pending.len()), Some(1));

        // Parent finishes its turn -> inbox flushes immediately into parent's pty input.
        server.apply_said(
            &parent,
            &mut lock(&parent.inner),
            Said { state: Some(AgentState::Done), agent: Some("claude".into()), ..Said::nothing() },
        );
        let written = parent_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(1))).expect("report written to parent");
        let text = String::from_utf8_lossy(&written);
        assert!(
            text.contains("[cursio] pane 2 (codex) finished in ")
                && text.contains("queued while parent busy")
                && text.contains("cursio read 2"),
            "unexpected parent input: {text:?}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typing_guard_decision_table_and_per_pane_inbox_cover_all_states_flags_and_callers() {
        let waiting_err =
            InputDecision::Refuse("refused: the agent is waiting for you; answer it first".into());
        let typing_err = InputDecision::Refuse(
            "refused: the user is typing in that pane; pass --when idle to queue until idle".into(),
        );

        // Row 1: Idle (no recent human typing) -> Send across Default, --when idle, --force for both Agent and Human.
        for caller in [InputCaller::Agent, InputCaller::Human] {
            assert_eq!(decide_input(caller, TargetInputState::Idle, false, false, false), InputDecision::Send);
            assert_eq!(decide_input(caller, TargetInputState::Idle, false, true, false), InputDecision::Send);
            assert_eq!(decide_input(caller, TargetInputState::Idle, false, false, true), InputDecision::Send);
        }

        // Row 2: Working (no recent human typing) -> Default Send, --when idle HoldUntilIdle, --force Send (Human) / Hold or Send.
        for caller in [InputCaller::Agent, InputCaller::Human] {
            assert_eq!(decide_input(caller, TargetInputState::Working, false, false, false), InputDecision::Send);
            assert_eq!(
                decide_input(caller, TargetInputState::Working, false, true, false),
                InputDecision::HoldUntilIdle
            );
            assert_eq!(decide_input(caller, TargetInputState::Working, false, false, true), InputDecision::Send);
        }

        // Row 3: Waiting for the person -> Refuse on Default and --when idle; --force Refuses Agent, Sends Human.
        for caller in [InputCaller::Agent, InputCaller::Human] {
            assert_eq!(decide_input(caller, TargetInputState::WaitingForPerson, false, false, false), waiting_err);
            assert_eq!(decide_input(caller, TargetInputState::WaitingForPerson, false, true, false), waiting_err);
        }
        assert_eq!(
            decide_input(InputCaller::Agent, TargetInputState::WaitingForPerson, false, false, true),
            waiting_err
        );
        assert_eq!(
            decide_input(InputCaller::Human, TargetInputState::WaitingForPerson, false, false, true),
            InputDecision::Send
        );

        // Row 4: Person typed within last 5 s -> Default Refuse, --when idle HoldUntilIdle, --force Refuses Agent, Sends Human.
        for target in [TargetInputState::Idle, TargetInputState::Working] {
            for caller in [InputCaller::Agent, InputCaller::Human] {
                assert_eq!(decide_input(caller, target, true, false, false), typing_err);
                assert_eq!(decide_input(caller, target, true, true, false), InputDecision::HoldUntilIdle);
            }
            assert_eq!(decide_input(InputCaller::Agent, target, true, false, true), typing_err);
            assert_eq!(decide_input(InputCaller::Human, target, true, false, true), InputDecision::Send);
        }

        // Integration check on Server: `--when idle` holds in the 16-item per-pane inbox and flushes when idle & after 5 s cooldown.
        let dir = folder("orch2-typing-guard");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec1 = match spawn(1, Some("claude\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (caller_pane, _) = seated_without_pty(&server, &spec1);
        let spec2 = match spawn(2, Some("codex\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (target_pane, _) = seated_without_pty(&server, &spec2);
        let (target_tx, target_rx) = mpsc::channel::<Vec<u8>>();
        *lock(&target_pane.input) = target_tx;
        let _ = caller_pane;
        let now = Instant::now();
        lock(&target_pane.inner).last_human_key_at = Some(now);
        server.apply_said(
            &target_pane,
            &mut lock(&target_pane.inner),
            Said { state: Some(AgentState::Working), agent: Some("codex".into()), ..Said::nothing() },
        );

        // Agent caller without --when idle is refused while human typed < 5s ago.
        assert_eq!(
            server.gate_input(
                2,
                Some(1),
                false,
                false,
                HeldInput::Say { text: "nope".into(), enter: true },
                now + Duration::from_secs(2),
            ),
            typing_err
        );

        // Agent caller with --when idle is held in `held_inputs` (capped at 16). Mended to the new fact (fix92, t2): the 17th and the 18th are
        // refused in words, and the 16 that wait are the FIRST 16 (they were the last 16, the two oldest thrown away without a word).
        for idx in 1..=18 {
            let decision = server.gate_input(
                2,
                Some(1),
                true,
                false,
                HeldInput::Say { text: format!("msg-{idx}"), enter: false },
                now + Duration::from_secs(2),
            );
            if idx <= INBOX_CAPACITY {
                assert_eq!(decision, InputDecision::HoldUntilIdle);
            } else {
                assert_eq!(decision, InputDecision::Refuse(held_inbox_full(2)));
            }
        }
        assert_eq!(lock(&server.held_inputs).get(&2).map(|q| q.len()), Some(INBOX_CAPACITY));
        assert!(target_rx.try_recv().is_err());

        // Once 5 s human cooldown passes and target transitions to Done, held inputs flush in order (msg-1..=msg-16).
        lock(&target_pane.inner).last_human_key_at = Some(now - HUMAN_TYPING_COOLDOWN - Duration::from_secs(1));
        server.apply_said(
            &target_pane,
            &mut lock(&target_pane.inner),
            Said { state: Some(AgentState::Done), agent: Some("codex".into()), ..Said::nothing() },
        );
        let first_flushed = target_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(1))).expect("first held input flushed");
        assert_eq!(String::from_utf8_lossy(&first_flushed), "msg-1");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manager_mark_is_kept_by_the_server_told_to_every_window_and_listed_with_the_pane() {
        let dir = folder("manager-mark");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec = match spawn(1, Some("claude\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (pane, _) = seated_without_pty(&server, &spec);
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let marks = |window: &Window| window.wait_for(within, |reply| match reply {
            Reply::Welcome { panes, .. } => Some(panes.iter().map(|info| info.manager).collect::<Vec<_>>()),
            _ => None,
        });
        let mut one = Window::open(&path);
        let other = Window::open(&path);
        assert_eq!(marks(&one), Some(vec![false]), "nothing is marked until a person says so");
        assert_eq!(marks(&other), Some(vec![false]));
        assert!(!pane.is_manager());

        // Marked from one window: that one is told and answered (in whichever order), the other is told, and the server lists the pane as one.
        one.send(&Request::Manager { pane: 1, on: true });
        let (mut told, mut answered) = (false, false);
        one.wait_for(within, |reply| {
            match reply {
                Reply::Manager { pane: 1, on: true } => told = true,
                Reply::Ok => answered = true,
                _ => {}
            }
            (told && answered).then_some(())
        });
        assert!(told, "the window that asked hears it like the others");
        assert!(answered, "the window that asked is answered");
        assert!(other.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 1, on: true }).then_some(())).is_some());
        assert!(pane.is_manager() && server.infos()[0].manager);
        // A window that comes later finds it in the welcome, and a pane that is marked carries no more than a flag: nothing else of it changed.
        let late = Window::open(&path);
        assert_eq!(marks(&late), Some(vec![true]));
        assert_eq!(pane.info().parent, None);

        // The same word again is no news: the first the other window hears after is that the mark is taken away.
        one.send(&Request::Manager { pane: 1, on: true });
        one.send(&Request::Manager { pane: 1, on: false });
        let heard = other.wait_for(within, |reply| match reply {
            Reply::Manager { pane: 1, on } => Some(*on),
            _ => None,
        });
        assert_eq!(heard, Some(false));
        assert!(!pane.is_manager());
        one.send(&Request::Manager { pane: 99, on: true });
        let said = one.wait_for(within, |reply| match reply {
            Reply::Error { pane: Some(99), message } => Some(message.clone()),
            _ => None,
        });
        assert_eq!(said.as_deref(), Some("no such pane"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_panes_of_a_pane_do_is_kept_in_its_ring_and_told_to_the_windows_that_asked_while_it_is_a_manager() {
        use crate::wire::{FeedEvent, FeedKind};
        let dir = folder("manager-feed");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, parent_pane: Option<u32>| match spawn(pane, Some("claude\r")) {
            Request::Spawn(mut spec) => {
                spec.parent_pane = parent_pane;
                spec
            }
            _ => unreachable!(),
        };
        let (lead, _) = seated_without_pty(&server, &spec_of(180, None));
        let (child, _) = seated_without_pty(&server, &spec_of(181, Some(180)));
        let (_failing, _) = seated_without_pty(&server, &spec_of(182, Some(180)));
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let brief = Duration::from_millis(300);
        // One window asks for the feed; the other never does, as a window of an older build never would: it sends the statuses.
        let mut watching = Window::open(&path);
        let mut quiet = Window::open(&path);
        let status = |window: &mut Window, pane: u32, state: AgentState, message: Option<&str>| {
            window.send(&Request::Status {
                background: None,
                pane,
                state: Some(state),
                agent: Some("claude".into()),
                message: message.map(str::to_string),
                task: None,
                activity: None,
                subagent: None,
                session: None,
                act: None,
            });
            assert!(window.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some(), "the status of {pane} is answered");
        };
        // The ring as it is asked for: this test asks when it has more or fewer than one line, which is how it is told from a line that is told.
        let ring_of = |window: &mut Window| {
            window.send(&Request::Feed { pane: 180 });
            window.wait_for(within, |reply| match reply {
                Reply::Feed { pane: 180, events } if events.len() != 1 => Some(events.clone()),
                _ => None,
            })
        };
        assert_eq!(ring_of(&mut watching), Some(Vec::new()), "nothing has happened yet");
        // What `start` notes when a pane that another began comes up, and what the panes say after: not told while 180 is no manager,
        // but kept, so that a pane that is marked later has its past.
        server.note_feed(180, 181, "builder", FeedKind::Started, None, None);
        status(&mut quiet, 181, AgentState::Working, None);
        status(&mut quiet, 181, AgentState::Waiting, Some("Run the tests?"));
        assert!(watching.wait_for(brief, |reply| matches!(reply, Reply::Feed { .. }).then_some(())).is_none(), "a pane that is no manager is told of nothing");
        watching.send(&Request::Manager { pane: 180, on: true });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 180, on: true }).then_some(())).is_some());
        let past = ring_of(&mut watching).expect("the ring of 180");
        assert_eq!(
            past.iter().map(|event| (event.pane, event.kind, event.said.as_deref())).collect::<Vec<_>>(),
            [(181, FeedKind::Waiting, Some("Run the tests?")), (181, FeedKind::Started, None)],
            "newest first"
        );
        assert_eq!(past[1].name, "builder");
        assert!(past[0].n > past[1].n);

        // Now each line is told as it happens: finished (after the work, in the time it took), failed, and ended.
        status(&mut quiet, 181, AgentState::Working, None);
        lock(&child.inner).turn_started_at = Instant::now() - Duration::from_secs(252);
        status(&mut quiet, 181, AgentState::Done, Some("All green"));
        let told = |window: &Window| {
            window.wait_for(within, |reply| match reply {
                Reply::Feed { pane: 180, events } if events.len() == 1 => Some(events[0].clone()),
                _ => None,
            })
        };
        let finished: FeedEvent = told(&watching).expect("a line for what finished");
        assert_eq!((finished.pane, finished.kind, finished.took, finished.said.as_deref()), (181, FeedKind::Finished, Some(252), Some("All green")));
        status(&mut quiet, 182, AgentState::Error, Some("cargo test failed (exit 101)\nsecond line"));
        let failed = told(&watching).expect("a line for what failed");
        // What a pane said is one line in the feed, whatever lines it had.
        assert_eq!(
            (failed.pane, failed.kind, failed.took, failed.said.as_deref()),
            (182, FeedKind::Failed, None, Some("cargo test failed (exit 101) second line"))
        );
        // The same word again is no news, here as in the ring.
        status(&mut quiet, 182, AgentState::Error, Some("cargo test failed (exit 101) again"));
        assert!(server.close_one(181));
        let ended = told(&watching).expect("a line for what ended");
        assert_eq!((ended.pane, ended.kind), (181, FeedKind::Ended));
        assert!(finished.n < failed.n && failed.n < ended.n, "one number after the other");
        let all = ring_of(&mut watching).expect("the ring of 180");
        assert_eq!(
            all.iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>(),
            [(181, FeedKind::Ended), (182, FeedKind::Failed), (181, FeedKind::Finished), (181, FeedKind::Waiting), (181, FeedKind::Started)]
        );
        // The window that never asked was told none of it, and what the ring says of how long ago is the server's own count.
        assert!(quiet.wait_for(brief, |reply| matches!(reply, Reply::Feed { .. }).then_some(())).is_none(), "a window that did not ask is not told");
        assert!(all.iter().all(|event| event.ago < 60));

        // A mark taken away stops the telling, and not the keeping.
        watching.send(&Request::Manager { pane: 180, on: false });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 180, on: false }).then_some(())).is_some());
        status(&mut quiet, 182, AgentState::Working, None);
        status(&mut quiet, 182, AgentState::Done, Some("fixed"));
        assert!(watching.wait_for(brief, |reply| matches!(reply, Reply::Feed { .. }).then_some(())).is_none());
        assert_eq!(ring_of(&mut watching).map(|events| events.len()), Some(6));
        // A pane that is closed takes its ring with it.
        assert!(server.close_one(180));
        assert_eq!(ring_of(&mut watching), Some(Vec::new()));
        drop(lead);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn relation(id: u32, parent: Option<u32>, is_agent: bool) -> Relation {
        Relation { id, parent, is_agent, state: None, exited: None }
    }

    #[test]
    fn a_pane_is_put_under_another_unless_that_is_a_circle_or_over_the_depth_or_over_the_children_of_the_settings() {
        let orch = |max_depth: u32, max_children: u32| config::OrchestrationConfig { enabled: true, max_depth, max_children, max_tab_panes: 8, ..Default::default() };
        // 1 leads: it began 2 and 3 (agents). 5 is an agent that began 6 (an agent) and 7 (a shell); 8 is a shell; 9 is another lead.
        let relations = vec![
            relation(1, None, true),
            relation(2, Some(1), true),
            relation(3, Some(1), true),
            relation(5, None, true),
            relation(6, Some(5), true),
            relation(7, Some(5), false),
            relation(8, None, false),
            relation(9, None, true),
        ];
        let ok = |orch: &config::OrchestrationConfig, pane: u32, parent: u32| check_adoption(orch, &relations, pane, parent);

        // A pane that nobody began goes under a lead, a shell as well as an agent.
        assert_eq!(ok(&orch(1, 6), 8, 1), Ok(()));
        assert_eq!(ok(&orch(1, 6), 9, 1), Ok(()), "a lead may be under another when the depth lets it");
        // What is there already is no change, whatever the caps say; and what is not there is said so.
        assert_eq!(ok(&orch(1, 2), 2, 1), Ok(()));
        assert_eq!(ok(&orch(1, 6), 99, 1), Err("no such pane".to_string()));
        assert_eq!(ok(&orch(1, 6), 8, 99), Err("no such pane".to_string()));
        // A circle: not under itself, not under a pane that it began, nor under one that one of them began.
        // Mended to the NEW fact (fix132 r1): every refusal names a way, so this one says where to drop the pane instead.
        assert_eq!(ok(&orch(9, 9), 1, 1), Err("refused: a pane cannot go under itself; drop it on another pane".to_string()));
        for under in [2, 3] {
            let said = ok(&orch(9, 9), 1, under).unwrap_err();
            assert!(said.starts_with("refused:") && said.contains(&format!("pane {under} is under pane 1 already")), "{said}");
        }
        let relations_deep = vec![relation(1, None, true), relation(2, Some(1), false), relation(3, Some(2), false)];
        assert!(check_adoption(&orch(9, 9), &relations_deep, 1, 3).unwrap_err().contains("under pane 1 already"));

        // The depth: 5 is an agent with an agent under it, so under 1 the one under it would be two agents down.
        let said = ok(&orch(1, 6), 5, 1).unwrap_err();
        assert!(said.starts_with("refused:") && said.contains("worker depth 2 (max_depth = 1)") && said.contains("`orchestration.max_depth`"), "{said}");
        assert_eq!(ok(&orch(2, 6), 5, 1), Ok(()));
        // A pane that is under a pane that is under a lead is two down for what it would begin; 6 itself is one down from 5, and it goes up to 1.
        assert_eq!(ok(&orch(1, 6), 6, 1), Ok(()));
        assert!(ok(&orch(1, 6), 9, 2).unwrap_err().contains("max_depth = 1"), "under a pane that is under a lead");

        // The children: 1 has two agents at work, and the setting says that is all. (fix92, t1: the pane that goes under was the shell 8; a shell
        // takes no place of `max_children` now, only of the second ceiling, so it is the agent 9 that is refused, and the shell goes in.)
        let said = ok(&orch(1, 2), 9, 1).unwrap_err();
        assert!(said.starts_with("refused:") && said.contains("pane 1 already started 2 agents") && said.contains("`orchestration.max_children`"), "{said}");
        assert_eq!(ok(&orch(1, 2), 8, 1), Ok(()), "a shell takes no place of max_children");
        assert_eq!(ok(&orch(1, 3), 9, 1), Ok(()));
        // Only live panes are counted: one that ended makes room, and one that ended takes none (the agent 6 that ended, as 7 the shell was).
        let after_end_of = |pane: u32| {
            let mut ended = relations.clone();
            ended.iter_mut().find(|rel| rel.id == pane).unwrap().exited = Some(0);
            ended
        };
        assert_eq!(check_adoption(&orch(1, 2), &after_end_of(2), 9, 1), Ok(()), "a pane that ended makes room");
        assert_eq!(check_adoption(&orch(1, 2), &after_end_of(6), 6, 1), Ok(()), "a pane that ended takes no room");

        // The switch of the agents that start agents is not what the person is asked: it is the person's own doing.
        let off = config::OrchestrationConfig { enabled: false, max_depth: 1, max_children: 6, max_tab_panes: 8, ..Default::default() };
        assert_eq!(ok(&off, 8, 1), Ok(()));
        // And what a start is told is the same sentence: the one that names the setting.
        let start = check_orchestration_caps(&orch(1, 2), &relations, Some(1)).unwrap_err();
        assert_eq!(start, ok(&orch(1, 2), 9, 1).unwrap_err());
    }

    #[test]
    fn a_pane_that_the_person_gave_a_parent_is_the_childs_of_it_in_what_every_window_is_told_and_in_its_feed() {
        use crate::wire::FeedKind;
        let dir = folder("adopt");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec_of = |pane: u32, input: Option<&str>| match spawn(pane, input) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (_lead, _) = seated_without_pty(&server, &spec_of(190, Some("claude\r")));
        let (_shell, _) = seated_without_pty(&server, &spec_of(191, None));
        let (_worker, _) = seated_without_pty(&server, &spec_of(192, Some("claude\r")));
        let (_nested, _) = seated_without_pty(&server, &Spawn { parent_pane: Some(192), ..spec_of(193, Some("claude\r")) });
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let brief = Duration::from_millis(300);
        let mut asking = Window::open(&path);
        let mut other = Window::open(&path);
        let is_ok = |window: &Window| window.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some();
        // The feed of the lead is asked for by `other`, which is told as it goes.
        other.send(&Request::Feed { pane: 190 });
        assert!(other.wait_for(within, |reply| matches!(reply, Reply::Feed { pane: 190, .. }).then_some(())).is_some());
        asking.send(&Request::Manager { pane: 190, on: true });
        assert!(is_ok(&asking));

        // Given: told to every window (before the answer of the one who asked, as the server says it), and what the server lists says so.
        asking.send(&Request::Adopt { pane: 191, parent: 190 });
        for window in [&asking, &other] {
            assert!(window.wait_for(within, |reply| matches!(reply, Reply::Parent { pane: 191, parent: Some(190) }).then_some(())).is_some());
        }
        assert!(is_ok(&asking), "the one who asked is answered");
        let listed = server.infos();
        assert_eq!(listed.iter().find(|info| info.id == 191).map(|info| info.parent), Some(Some(190)));
        assert_eq!(listed.iter().find(|info| info.id == 190).map(|info| info.children.clone()), Some(vec![191]));
        // The same again changes nothing, and nobody is told of it.
        asking.send(&Request::Adopt { pane: 191, parent: 190 });
        assert!(is_ok(&asking));
        assert!(other.wait_for(brief, |reply| matches!(reply, Reply::Parent { .. }).then_some(())).is_none());

        // What the adopted pane does after is the lead's to hear, as of a pane that it started: a line in its feed, told to the window.
        asking.send(&says(191, Some(AgentState::Waiting), Some("Run the tests?".into())));
        let line = other.wait_for(within, |reply| match reply {
            Reply::Feed { pane: 190, events } if events.len() == 1 => Some(events[0].clone()),
            _ => None,
        });
        let line = line.expect("what the adopted pane asks is a line in the feed of the lead");
        assert_eq!((line.pane, line.kind, line.said.as_deref()), (191, FeedKind::Waiting, Some("Run the tests?")));

        // A circle is refused with the sentence that says so, to the window that asked, and nothing changes.
        asking.send(&Request::Adopt { pane: 190, parent: 191 });
        let said = asking.wait_for(within, |reply| match reply {
            Reply::Refused { parent: 191, message } => Some(message.clone()),
            _ => None,
        });
        assert!(said.is_some_and(|said| said.contains("pane 191 is under pane 190 already")));
        assert!(other.wait_for(brief, |reply| matches!(reply, Reply::Refused { .. }).then_some(())).is_none(), "a refusal is for the one who asked");
        assert_eq!(server.pane(190).and_then(|pane| pane.parent()), None);
        // A pane that is not there is said with the number of the one that is not.
        asking.send(&Request::Adopt { pane: 99, parent: 190 });
        let said = asking.wait_for(within, |reply| match reply {
            Reply::Error { pane: Some(99), message } => Some(message.clone()),
            _ => None,
        });
        assert_eq!(said.as_deref(), Some("no such pane"));
        asking.send(&Request::Adopt { pane: 191, parent: 98 });
        let said = asking.wait_for(within, |reply| match reply {
            Reply::Error { pane: Some(98), message } => Some(message.clone()),
            _ => None,
        });
        assert_eq!(said.as_deref(), Some("no such pane"));

        // The caps are those of the settings it is given (the handler reads the config of the computer; this is the same call with
        // the settings in hand): 192 has an agent under it, which would be two agents down from 190.
        let settings = |max_depth: u32, max_children: u32| config::Config {
            orchestration: config::OrchestrationConfig { enabled: true, max_depth, max_children, max_tab_panes: 8, ..Default::default() },
            ..config::Config::default()
        };
        let said = server.adopt(192, 190, &settings(1, 6)).unwrap_err();
        assert!(said.starts_with("refused:") && said.contains("max_depth = 1") && said.contains("`orchestration.max_depth`"), "{said}");
        assert_eq!(server.pane(192).and_then(|pane| pane.parent()), None);
        // 190 has 191 under it, and one is all that this setting lets it have.
        let said = server.adopt(192, 190, &settings(2, 1)).unwrap_err();
        // Mended to the new fact: a count of one takes the one form, `1 agent that is still at work`, and not `1 agents`.
        assert!(said.contains("pane 190 already started 1 agent that is still at work") && said.contains("`orchestration.max_children`"), "{said}");
        assert_eq!(server.adopt(192, 190, &settings(2, 2)), Ok(()));
        assert!(other.wait_for(within, |reply| matches!(reply, Reply::Parent { pane: 192, parent: Some(190) }).then_some(())).is_some());
        assert_eq!(server.pane(192).and_then(|pane| pane.parent()), Some(190));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a test of the feed does to a status: `quiet` says it to the server and is answered.
    fn said_by(window: &mut Window, pane: u32, state: AgentState, message: Option<&str>) {
        window.send(&Request::Status {
            background: None,
            pane,
            state: Some(state),
            agent: Some("claude".into()),
            message: message.map(str::to_string),
            task: None,
            activity: None,
            subagent: None,
            session: None,
            act: None,
        });
        assert!(window.wait_for(crate::testkit::slack_for(Duration::from_secs(5)), |reply| matches!(reply, Reply::Ok).then_some(())).is_some(), "the status of {pane} is answered");
    }

    /// A pane of `server` that an agent runs in, begun by `parent_pane` (without a pseudo-terminal).
    fn agent_in(server: &Server, pane: u32, parent_pane: Option<u32>) -> Arc<Pane> {
        let Request::Spawn(spec) = spawn(pane, Some("claude\r")) else { unreachable!() };
        seated_without_pty(server, &Spawn { parent_pane, ..spec }).0
    }

    /// The settings of the computer as a test wants them: what `orchestration` says, and the rest as it is by default.
    fn caps(max_depth: u32, max_children: u32) -> config::Config {
        config::Config { orchestration: config::OrchestrationConfig { enabled: true, max_depth, max_children, max_tab_panes: 8, ..Default::default() }, ..config::Config::default() }
    }

    #[test]
    fn a_pane_put_under_another_manager_leaves_the_feed_it_was_in_and_speaks_in_the_feed_of_the_new_one() {
        use crate::wire::FeedKind;
        let dir = folder("adopt-moves");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let (_old, _new) = (agent_in(&server, 210, None), agent_in(&server, 211, None));
        let child = agent_in(&server, 212, Some(210));
        let (within, brief) = (crate::testkit::slack_for(Duration::from_secs(5)), Duration::from_millis(300));
        let (mut watching, mut quiet) = (Window::open(&path), Window::open(&path));
        for lead in [210, 211] {
            watching.send(&Request::Manager { pane: lead, on: true });
            assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Manager { pane, on: true } if *pane == lead).then_some(())).is_some());
        }
        let kinds = |pane: u32| server.feed_of(pane).iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>();
        // 212 began under 210 and asked a question there.
        server.note_feed(210, 212, "builder", FeedKind::Started, None, None);
        said_by(&mut quiet, 212, AgentState::Waiting, Some("Run the tests?"));
        assert_eq!(kinds(210), [(212, FeedKind::Waiting), (212, FeedKind::Started)]);

        // Put under 211: it moves. What 210's feed said of it goes (the last word was "waiting for you", which 210 can no longer answer),
        // and 211's feed has nothing made up for what happened before.
        assert_eq!(server.adopt(212, 211, &caps(1, 6)), Ok(()));
        assert_eq!(server.pane(212).and_then(|pane| pane.parent()), Some(211));
        assert!(kinds(210).is_empty(), "{:?}", kinds(210));
        assert!(kinds(211).is_empty(), "{:?}", kinds(211));
        let listed = server.infos();
        assert_eq!(listed.iter().find(|info| info.id == 210).map(|info| info.children.clone()), Some(Vec::new()));
        assert_eq!(listed.iter().find(|info| info.id == 211).map(|info| info.children.clone()), Some(vec![212]));

        // What it does now is the new manager's: a line in its feed, told to the window that asked, and nothing in the old one.
        watching.send(&Request::Feed { pane: 211 });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Feed { pane: 211, events } if events.is_empty()).then_some(())).is_some());
        said_by(&mut quiet, 212, AgentState::Working, None);
        lock(&child.inner).turn_started_at = Instant::now() - Duration::from_secs(90);
        said_by(&mut quiet, 212, AgentState::Done, Some("All green"));
        let line = watching.wait_for(within, |reply| match reply {
            Reply::Feed { pane: 211, events } if events.len() == 1 => Some(events[0].clone()),
            _ => None,
        });
        let line = line.expect("what the pane did after it moved is a line in the feed of the new manager");
        assert_eq!((line.pane, line.kind, line.took, line.said.as_deref()), (212, FeedKind::Finished, Some(90), Some("All green")));
        assert!(kinds(210).is_empty(), "{:?}", kinds(210));

        // Put back, it asks at once (no work in between): that is a line in the feed of 210, and not "the same word twice" from before.
        assert_eq!(server.adopt(212, 210, &caps(1, 6)), Ok(()));
        assert!(kinds(211).is_empty(), "{:?}", kinds(211));
        said_by(&mut quiet, 212, AgentState::Waiting, Some("Run the tests?"));
        assert_eq!(kinds(210), [(212, FeedKind::Waiting)]);
        assert!(watching.wait_for(brief, |reply| matches!(reply, Reply::Feed { pane: 211, .. }).then_some(())).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_that_has_a_parent_is_not_moved_over_the_children_of_the_settings_and_the_feed_it_is_in_stays_as_it_was() {
        use crate::wire::FeedKind;
        let dir = folder("adopt-capped");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        // 213 leads 215 and 214 leads 216; the setting lets a lead have one pane under it.
        let _leads = (agent_in(&server, 213, None), agent_in(&server, 214, None));
        let _kids = (agent_in(&server, 215, Some(213)), agent_in(&server, 216, Some(214)));
        let (within, brief) = (crate::testkit::slack_for(Duration::from_secs(5)), Duration::from_millis(300));
        let mut asking = Window::open(&path);
        asking.send(&Request::Manager { pane: 213, on: true });
        assert!(asking.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 213, on: true }).then_some(())).is_some());
        server.note_feed(213, 215, "builder", FeedKind::Started, None, None);
        let kinds = |pane: u32| server.feed_of(pane).iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>();

        let said = server.adopt(215, 214, &caps(1, 1)).unwrap_err();
        // Mended to the new fact: a count of one takes the one form, `1 agent that is still at work`, and not `1 agents`.
        assert!(said.starts_with("refused:") && said.contains("pane 214 already started 1 agent that is still at work") && said.contains("`orchestration.max_children`"), "{said}");
        // Nothing moved: it is under 213 as it was, nobody was told it had a new parent, and neither feed changed.
        assert_eq!(server.pane(215).and_then(|pane| pane.parent()), Some(213));
        assert_eq!(kinds(213), [(215, FeedKind::Started)]);
        assert!(kinds(214).is_empty());
        let listed = server.infos();
        assert_eq!(listed.iter().find(|info| info.id == 213).map(|info| info.children.clone()), Some(vec![215]));
        assert_eq!(listed.iter().find(|info| info.id == 214).map(|info| info.children.clone()), Some(vec![216]));
        assert!(asking.wait_for(brief, |reply| matches!(reply, Reply::Parent { .. }).then_some(())).is_none());
        // One more place in the setting, and the same request goes through.
        assert_eq!(server.adopt(215, 214, &caps(1, 2)), Ok(()));
        assert_eq!(server.pane(215).and_then(|pane| pane.parent()), Some(214));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_child_that_is_closed_leaves_its_ended_line_and_a_child_of_a_closed_parent_makes_no_ring_for_it() {
        use crate::wire::FeedKind;
        let dir = folder("feed-closed");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let _lead = agent_in(&server, 217, None);
        let (_first, _second) = (agent_in(&server, 218, Some(217)), agent_in(&server, 219, Some(217)));
        let (within, brief) = (crate::testkit::slack_for(Duration::from_secs(5)), Duration::from_millis(300));
        let (mut watching, mut quiet) = (Window::open(&path), Window::open(&path));
        watching.send(&Request::Manager { pane: 217, on: true });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 217, on: true }).then_some(())).is_some());
        watching.send(&Request::Feed { pane: 217 });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Feed { pane: 217, events } if events.is_empty()).then_some(())).is_some());

        // A child is closed while the feed is open: the line that says it ended is told, and stays when the pane is gone.
        assert!(server.close_one(218));
        let ended = watching.wait_for(within, |reply| match reply {
            Reply::Feed { pane: 217, events } if events.len() == 1 => Some(events[0].clone()),
            _ => None,
        });
        assert_eq!(ended.map(|line| (line.pane, line.kind)), Some((218, FeedKind::Ended)));
        assert!(server.pane(218).is_none());
        assert_eq!(server.feed_of(217).iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>(), [(218, FeedKind::Ended)]);

        // The parent is closed: its ring goes with it, and the child that is left goes on working, asking, finishing and ending without
        // one being made for a pane that is not there (nothing would ever free it) and without a word to anyone.
        assert!(server.close_one(217));
        assert!(lock(&server.feeds).get(&217).is_none());
        said_by(&mut quiet, 219, AgentState::Working, None);
        said_by(&mut quiet, 219, AgentState::Waiting, Some("Run the tests?"));
        said_by(&mut quiet, 219, AgentState::Done, Some("All green"));
        assert!(server.close_one(219));
        assert!(lock(&server.feeds).get(&217).is_none(), "a ring for a pane that is gone");
        assert!(lock(&server.feeds).is_empty());
        assert!(watching.wait_for(brief, |reply| matches!(reply, Reply::Feed { .. }).then_some(())).is_none(), "nothing is told of a manager that is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_panes_that_are_each_put_under_the_other_at_once_are_not_both_let_through() {
        let dir = folder("adopt-race");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let settings = config::Config {
            orchestration: config::OrchestrationConfig { enabled: true, max_depth: 9, max_children: 9, max_tab_panes: 8, ..Default::default() },
            ..config::Config::default()
        };
        let mut seated = Vec::new();
        for pane in 194..202 {
            let spec = match spawn(pane, Some("claude\r")) {
                Request::Spawn(spec) => spec,
                _ => unreachable!(),
            };
            seated.push(seated_without_pty(&server, &spec).0);
        }
        // Four pairs, each asked both ways at the same moment: whichever comes first is let through, and the other is a circle.
        for pair in (194..202).step_by(2) {
            let gate = Arc::new(std::sync::Barrier::new(2));
            let ways: Vec<_> = [(pair, pair + 1), (pair + 1, pair)]
                .into_iter()
                .map(|(pane, parent)| {
                    let (server, gate, settings) = (server.clone(), gate.clone(), settings.clone());
                    std::thread::spawn(move || {
                        gate.wait();
                        server.adopt(pane, parent, &settings)
                    })
                })
                .collect();
            let said: Vec<Result<(), String>> = ways.into_iter().map(|way| way.join().unwrap()).collect();
            assert_eq!(said.iter().filter(|said| said.is_ok()).count(), 1, "{said:?}");
            let one_under_other = |pane: u32, parent: u32| server.pane(pane).and_then(|pane| pane.parent()) == Some(parent);
            assert!(one_under_other(pair, pair + 1) != one_under_other(pair + 1, pair), "pane {pair}: not a circle, not neither");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plugin_calls_respect_typing_guard_and_orchestration_and_ownership_caps() {
        use crate::plugin_proto::{ERR_BUSY_TYPING, ERR_CAP_REACHED, ERR_NOT_YOURS, HostCall};

        let dir = folder("plugin-typing-and-caps");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let spec1 = match spawn(1, Some("claude\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (pane1, _) = seated_without_pty(&server, &spec1);
        let (tx1, rx1) = mpsc::channel::<Vec<u8>>();
        *lock(&pane1.input) = tx1;

        // 1. Person typed 1 s ago -> plugin's `panes.send` and `panes.keys` are refused with `busy_typing` and never held.
        lock(&pane1.inner).last_human_key_at = Some(Instant::now());
        let err = server
            .handle_plugin_call(
                "demo",
                HostCall::PanesSend {
                    pane: 1,
                    text: "hello".into(),
                    enter: false,
                },
            )
            .unwrap_err();
        assert_eq!(err.0, ERR_BUSY_TYPING);
        assert!(err.1.contains("typing"), "got: {}", err.1);
        assert!(lock(&server.held_inputs).get(&1).is_none());

        let err_keys = server
            .handle_plugin_call(
                "demo",
                HostCall::PanesKeys {
                    pane: 1,
                    keys: vec!["enter".into()],
                },
            )
            .unwrap_err();
        assert_eq!(err_keys.0, ERR_BUSY_TYPING);

        // Once 5 s human typing cooldown has elapsed, `panes.send` succeeds.
        lock(&pane1.inner).last_human_key_at = Some(Instant::now() - HUMAN_TYPING_COOLDOWN - Duration::from_secs(1));
        let ok = server
            .handle_plugin_call(
                "demo",
                HostCall::PanesSend {
                    pane: 1,
                    text: "hello".into(),
                    enter: false,
                },
            )
            .expect("send after cooldown");
        assert_eq!(ok["ok"], serde_json::json!(true));
        let sent_bytes = rx1.recv_timeout(crate::testkit::slack_for(Duration::from_secs(1))).expect("bytes written");
        assert_eq!(String::from_utf8_lossy(&sent_bytes), "hello");

        // 2. Seat a child agent pane (pane 2 with parent = 1, depth = 1): starting a grandchild from pane 2
        // exceeds `[orchestration] max_depth` and is refused with `cap_reached` naming `max_depth`. The start asks first (`plan`): a plugin's
        // start meets the cap on a helper's power before the caps of `[orchestration]`, and a plain `claude` asks to change files, which
        // pane 2, whose words cannot be read here, does not have.
        let mut spec2 = match spawn(2, Some("codex\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        spec2.parent_pane = Some(1);
        let (pane2, _) = seated_without_pty(&server, &spec2);
        lock(&pane1.inner).process = "claude".into();
        lock(&pane2.inner).process = "codex".into();

        let cap_err = server
            .handle_plugin_call(
                "demo",
                HostCall::AgentsStart {
                    name: Some("grandchild".into()),
                    cwd: None,
                    command: "claude --permission-mode plan".into(),
                    prompt: Some("fix bug".into()),
                    parent: Some(2),
                    idem: None,
                },
            )
            .unwrap_err();
        assert_eq!(cap_err.0, ERR_CAP_REACHED);
        assert!(cap_err.1.contains("max_depth"), "expected max_depth named, got: {}", cap_err.1);

        // 3. `panes.close` on a pane the plugin did not start is refused with `not_yours`.
        let mut engine = crate::plugin_host::Engine::new(
            crate::plugin_host::Budgets::default(),
            dir.clone(),
            None,
            false,
        );
        let manifest = crate::plugin_host::parse_manifest(
            "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n",
            "demo",
        )
        .unwrap();
        let disc = crate::plugin_host::DiscoveredPlugin {
            id: "demo".into(),
            dir: dir.clone(),
            manifest_sha256: Some("sha1".into()),
            run_sha256: None,
            manifest: Ok(manifest),
        };
        engine.sync(
            vec![disc],
            &std::collections::HashSet::new(),
            &crate::plugin_host::ApprovalStore::default(),
            &std::collections::BTreeMap::new(),
            Instant::now(),
        );
        engine.note_owned_pane("demo", 2);
        let backend = ServerPluginBackend {
            server: Arc::downgrade(&server),
        };
        let ancestors_1 = crate::plugin_host::HostBackend::pane_ancestors(&backend, 1);
        assert!(!engine.owns_pane("demo", 1, &ancestors_1));
        assert_eq!(ERR_NOT_YOURS, "not_yours");
        let ancestors_2 = crate::plugin_host::HostBackend::pane_ancestors(&backend, 2);
        assert!(engine.owns_pane("demo", 2, &ancestors_2));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_tab_groups_panes_enforces_cap_replays_idem_and_drops_when_last_pane_ends() {
        let dir = folder("open-tab");
        let Some((_path, server)) = serve_with(&dir, None) else { return };
        let parent_spec = match spawn(10, Some("claude\r")) {
            Request::Spawn(spec) => spec,
            _ => unreachable!(),
        };
        let (_parent, _) = seated_without_pty(&server, &parent_spec);

        let mut cfg = config::Config::default();
        cfg.orchestration.max_tab_panes = 4;

        let make_spec = |cmds: &[&str], idem: Option<&str>| wire::TabSpec {
            name: Some("agent-fleet".into()),
            layout: Some("top".into()),
            panes: cmds
                .iter()
                .map(|c| Launch {
                    // A folder that is there: a start in one that is not is refused (b436), and a tab whole.
                    cwd: Some(std::env::temp_dir().to_string_lossy().into_owned()),
                    name: None,
                    input: Some(format!("{c}\r")),
                    parent_pane: Some(10),
                    idem: None,
                })
                .collect(),
            focus: false,
            idem: idem.map(str::to_string),
            ratio: Some(0.5),
        };
        let fake_open = |spec: wire::TabSpec, cfg: &config::Config| {
            server.open_tab_with(spec, cfg, |spawn_spec, name| {
                let (pane, _) = seated_without_pty(&server, spawn_spec);
                lock(&pane.inner).name = name;
                Ok(())
            })
        };

        // Five over the cap (max_tab_panes = 4) is refused and names `orchestration.max_tab_panes`.
        let err = fake_open(make_spec(&["a", "b", "c", "d", "e"], None), &cfg).unwrap_err();
        assert!(err.starts_with("refused:") && err.contains("orchestration.max_tab_panes"), "{err}");
        assert!(lock(&server.tabs).is_empty());

        // Four commands make ONE group with four panes, keeping `parent_pane`.
        let reply = fake_open(make_spec(&["a", "b", "c", "d"], Some("fleet-1")), &cfg).expect("open_tab");
        let Reply::TabOpened { tab, name, panes, layout, .. } = reply.clone() else {
            panic!("expected TabOpened, got {reply:?}");
        };
        assert_eq!(tab, 1);
        assert_eq!(name.as_deref(), Some("agent-fleet"));
        assert_eq!(layout.as_deref(), Some("top"));
        assert_eq!(panes.len(), 4);
        assert_eq!(lock(&server.tabs).len(), 1);
        for p in &panes {
            assert_eq!(p.tab, Some(1));
            assert_eq!(p.parent, Some(10));
            assert!(p.id >= wire::LAUNCHED_FROM);
        }

        // Repeating the same `--idem` key and commands returns the same tab without spawning new panes.
        let replay = fake_open(make_spec(&["a", "b", "c", "d"], Some("fleet-1")), &cfg).expect("replay");
        assert_eq!(replay, reply);
        assert_eq!(lock(&server.tabs).len(), 1);

        // Repeating the same `--idem` key with different commands is refused.
        let mismatch = fake_open(make_spec(&["a", "b", "c", "different"], Some("fleet-1")), &cfg).unwrap_err();
        assert!(mismatch.starts_with("refused: idempotence key `fleet-1`"), "{mismatch}");

        // Closing the first three panes keeps the group; closing the last pane drops the group.
        let ids: Vec<u32> = panes.iter().map(|p| p.id).collect();
        for &id in &ids[..3] {
            assert!(server.close_one(id));
        }
        assert_eq!(lock(&server.tabs).len(), 1);
        assert_eq!(lock(&server.tabs)[0].panes, vec![ids[3]]);
        assert!(server.close_one(ids[3]));
        assert!(lock(&server.tabs).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A tab of two panes that was opened to be looked at, as `cursio tab new --focus` opens one: its number, its panes, and what the
    /// windows were told of it.
    fn tab_to_look_at(server: &Arc<Server>) -> (u32, Vec<u32>, bool) {
        let spec = wire::TabSpec {
            name: Some("builder".into()),
            layout: Some("row".into()),
            panes: ["a", "b"]
                .iter()
                // The folder is one that is there: a start in one that is not is refused (b436).
                .map(|c| Launch { cwd: Some(std::env::temp_dir().to_string_lossy().into_owned()), name: None, input: Some(format!("{c}\r")), parent_pane: None, idem: None })
                .collect(),
            focus: true,
            idem: None,
            ratio: None,
        };
        let opened = server
            .open_tab_with(spec, &config::Config::default(), |spawn_spec, name| {
                let (pane, _) = seated_without_pty(server, spawn_spec);
                lock(&pane.inner).name = name;
                Ok(())
            })
            .expect("open_tab");
        let Reply::TabOpened { tab, panes, focus, .. } = opened else { panic!("expected TabOpened, got {opened:?}") };
        (tab, panes.iter().map(|info| info.id).collect(), focus)
    }

    #[test]
    fn show_tab_tells_the_windows_that_know_the_word_the_panes_and_the_one_that_asked_how_many_were_told() {
        let dir = folder("show-tab");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let (tab, ids, focus) = tab_to_look_at(&server);
        assert!(focus, "what the one who opened the tab asked for is said to the windows that are there");

        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let brief = Duration::from_millis(300);
        // Two windows of this build, and one of an older build: it does not say it knows the word.
        let mut asking = Window::showing(&path);
        let mut other = Window::showing(&path);
        let mut older = Window::open(&path);
        // The others are served (and so are told) before the one that asks is.
        for window in [&mut other, &mut older] {
            window.send(&Request::List);
            assert!(window.wait_for(within, |reply| matches!(reply, Reply::Panes(_)).then_some(())).is_some());
        }

        asking.send(&Request::ShowTab { tab });
        let answered = asking.wait_for(within, |reply| match reply {
            Reply::TabShown { tab, panes, windows } if *windows > 0 => Some((*tab, panes.clone(), *windows)),
            _ => None,
        });
        assert_eq!(answered, Some((tab, ids.clone(), 2)), "the answer says which panes, and that the two windows that know the word were told");
        let shown = other.wait_for(within, |reply| match reply {
            Reply::TabShown { tab, panes, .. } => Some((*tab, panes.clone())),
            _ => None,
        });
        assert_eq!(shown, Some((tab, ids.clone())), "a window that knows the word is told which panes to look at");
        // The window of an older build is told nothing that it could not read, and its conversation goes on.
        assert!(older.wait_for(brief, |reply| matches!(reply, Reply::TabShown { .. }).then_some(())).is_none());
        older.send(&Request::List);
        assert!(older.wait_for(within, |reply| matches!(reply, Reply::Panes(_)).then_some(())).is_some());

        // A tab that was never opened as a group is an error for the one who asked, and nobody else is told of it.
        asking.send(&Request::ShowTab { tab: 99 });
        let said = asking.wait_for(within, |reply| match reply {
            Reply::Error { message, .. } => Some(message.clone()),
            _ => None,
        });
        assert!(said.is_some_and(|said| said.contains("there is no tab 99")));
        assert!(other.wait_for(brief, |reply| matches!(reply, Reply::Error { .. } | Reply::TabShown { tab: 99, .. }).then_some(())).is_none());

        // What a window that comes late is told of the tab says nothing of what was asked for when it was opened.
        let late = server.tabs_opened();
        assert!(matches!(late.as_slice(), [Reply::TabOpened { focus: false, tab: 1, .. }]), "{late:?}");
        // And when the last pane of the tab is gone, so is the tab.
        for id in ids {
            assert!(server.close_one(id));
        }
        assert!(server.show_tab(tab).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tab_that_only_windows_of_an_older_build_are_open_for_is_answered_with_no_window_told() {
        let dir = folder("show-tab-older");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let (tab, ids, _) = tab_to_look_at(&server);

        let within = crate::testkit::slack_for(Duration::from_secs(5));
        // The one that asks is a command line, or a window of a build that does not know the word: the answer is for it, and it
        // says that no window was told, which `cursio tab go` puts in words.
        let mut asking = Window::open(&path);
        asking.send(&Request::ShowTab { tab });
        let answered = asking.wait_for(within, |reply| match reply {
            Reply::TabShown { tab, panes, windows } => Some((*tab, panes.clone(), *windows)),
            _ => None,
        });
        assert_eq!(answered, Some((tab, ids, 0)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replacing_a_pane_on_the_server_closes_only_that_pane_and_reparents_its_children_while_closing_ends_the_subtree() {
        let dir = folder("replace-pane-server");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let spec = |pane: u32, parent_pane: Option<u32>| Spawn {
            pane,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: Some("/tmp".into()),
            input: None,
            scrollback: 100,
            history_at_once: true,
            shell_integration: true,
            tsp: false,
            revive: None,
            parent_pane,
            program: None,
        };
        let (_lead, _) = seated_without_pty(&server, &spec(300, None));
        let (_c1, _) = seated_without_pty(&server, &spec(301, Some(300)));
        let (_c2, _) = seated_without_pty(&server, &spec(302, Some(300)));
        let (_grandchild, _) = seated_without_pty(&server, &spec(303, Some(301)));
        let (_replacement, _) = seated_without_pty(&server, &spec(310, None));

        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let mut window = Window::showing(&path);
        window.send(&Request::Manager { pane: 300, on: true });
        assert!(window.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 300, on: true }).then_some(())).is_some());
        assert!(window.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some());
        server.note_feed(300, 301, "worker-a", FeedKind::Started, None, None);

        // Replacing 300 with 310 ends 300 alone, moves 301 and 302 under 310, and carries the Manager mark and feed to 310.
        window.send(&Request::ReplacePane { pane: 300, into: Some(310) });
        assert!(window.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some());

        assert!(server.pane(300).is_none(), "the old pane is gone");
        let new_lead = server.pane(310).expect("the replacement pane is alive");
        assert!(new_lead.is_manager(), "the Manager mark moved to the replacement pane");
        assert_eq!(server.pane(301).and_then(|p| p.parent()), Some(310), "child 301 is re-parented to 310");
        assert_eq!(server.pane(302).and_then(|p| p.parent()), Some(310), "child 302 is re-parented to 310");
        assert_eq!(server.pane(303).and_then(|p| p.parent()), Some(301), "grandchild 303 stays under 301");

        window.send(&Request::Feed { pane: 310 });
        let events = window
            .wait_for(within, |reply| match reply {
                Reply::Feed { pane: 310, events } => Some(events.clone()),
                _ => None,
            })
            .expect("the feed moved to 310");
        assert_eq!(events.len(), 1, "the started line is kept and no false Ended line was added");
        assert_eq!((events[0].pane, events[0].kind), (301, FeedKind::Started));

        // Closing the manager for good (`Close` / `CloseSubtree`) still ends the entire subtree.
        window.send(&Request::Close { pane: 310 });
        assert!(window.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some());
        for id in [310, 301, 302, 303] {
            assert!(server.pane(id).is_none(), "closing for good ended pane {id} in the subtree");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_done_reports_on_child_coalesce_upgrade_in_place_and_split_across_working() {
        use crate::wire::FeedKind;
        let dir = folder("dup-done-reports");
        let Some((path, server)) = serve_with(&dir, None) else { return };
        let parent = agent_in(&server, 400, None);
        let child = agent_in(&server, 401, Some(400));
        let (parent_tx, parent_rx) = mpsc::channel::<Vec<u8>>();
        *lock(&parent.input) = parent_tx;
        let within = crate::testkit::slack_for(Duration::from_secs(5));
        let brief = Duration::from_millis(200);
        let mut watching = Window::open(&path);
        watching.send(&Request::Manager { pane: 400, on: true });
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Manager { pane: 400, on: true }).then_some(())).is_some());
        assert!(watching.wait_for(within, |reply| matches!(reply, Reply::Ok).then_some(())).is_some());

        // Put parent in Working so child reports sit in `parent_reports` until parent finishes.
        server.apply_said(&parent, &mut lock(&parent.inner), Said::of(AgentState::Working, None));

        // 1. Two `Done` reports without `Working` between where the first has the full flattened answer
        // (from `opencode.js` OSC 777) and the second has only the first line or "Done" (from `cursio acp`):
        // only ONE SubagentWake, ONE feed line, ONE queued parent report, and the full answer is kept.
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Working, None));
        let full_weather = "Погода в Москве: • Температура: +6°C • Состояние: ясно";
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Done, Some(full_weather)));
        assert!(
            watching
                .wait_for(within, |r| matches!(r, Reply::SubagentWake(w) if w.parent_pane == 400 && w.child_pane == 401).then_some(()))
                .is_some()
        );
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Done, Some("Погода в Москве:")));
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Done, Some("Done")));
        assert!(
            watching
                .wait_for(brief, |r| matches!(r, Reply::SubagentWake(w) if w.parent_pane == 400 && w.child_pane == 401).then_some(()))
                .is_none(),
            "second Done without Working between must not emit a second SubagentWake"
        );
        assert_eq!(
            lock(&child.inner).status.as_ref().and_then(|s| s.message.as_deref()),
            Some(full_weather),
            "longer message from the first report must not be overwritten by shorter second report"
        );
        let feed1 = server.feed_of(400);
        assert_eq!(feed1.len(), 1);
        assert_eq!((feed1[0].pane, feed1[0].kind, feed1[0].said.as_deref()), (401, FeedKind::Finished, Some(full_weather)));
        assert_eq!(lock(&server.parent_reports).get(&400).map(|b| b.pending.len()), Some(1));
        assert_eq!(
            lock(&server.parent_reports).get(&400).and_then(|b| b.pending.front()).map(|r| r.detail.as_str()),
            Some(full_weather)
        );

        // 2. Child works again in between (`Working`), then finishes twice where the FIRST report says nothing
        // or "Done" and the SECOND report carries the longer answer text:
        // that is a second end (two feed lines, two queued reports total), and the second report upgrades
        // the queued wake and feed line in place without adding a third wake or third report.
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Working, None));
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Done, Some("Done")));
        assert!(
            watching
                .wait_for(within, |r| matches!(r, Reply::SubagentWake(w) if w.parent_pane == 400 && w.child_pane == 401).then_some(()))
                .is_some(),
            "a child that worked in between must emit a second SubagentWake"
        );
        let second_answer = "Second turn complete with full details";
        server.apply_said(&child, &mut lock(&child.inner), Said::of(AgentState::Done, Some(second_answer)));
        assert!(
            watching
                .wait_for(brief, |r| matches!(r, Reply::SubagentWake(w) if w.parent_pane == 400 && w.child_pane == 401).then_some(()))
                .is_none(),
            "upgrading the second end in place must not emit a third SubagentWake"
        );
        assert_eq!(
            lock(&child.inner).status.as_ref().and_then(|s| s.message.as_deref()),
            Some(second_answer)
        );
        let feed2 = server.feed_of(400);
        assert_eq!(feed2.len(), 2, "two turns with Working between must produce two feed lines");
        assert_eq!((feed2[0].pane, feed2[0].kind, feed2[0].said.as_deref()), (401, FeedKind::Finished, Some(second_answer)));
        assert_eq!((feed2[1].pane, feed2[1].kind, feed2[1].said.as_deref()), (401, FeedKind::Finished, Some(full_weather)));
        assert_eq!(
            lock(&server.parent_reports).get(&400).map(|b| b.pending.len()),
            Some(2),
            "parent inbox must hold two reports (one per turn), not four"
        );
        assert_eq!(
            lock(&server.parent_reports).get(&400).and_then(|b| b.pending.back()).map(|r| r.detail.as_str()),
            Some(second_answer),
            "second queued report must be upgraded in place with the longer answer"
        );

        // Flush parent inbox: parent gets both turns' upgraded texts in one merged message, with no duplicates.
        server.apply_said(&parent, &mut lock(&parent.inner), Said::of(AgentState::Done, None));
        let delivered = parent_rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(1))).expect("flushed parent report");
        let delivered_text = String::from_utf8_lossy(&delivered);
        assert!(delivered_text.starts_with("[cursio] 2 agents finished:"), "{delivered_text}");
        assert!(delivered_text.contains(full_weather), "{delivered_text}");
        assert!(delivered_text.contains(second_answer), "{delivered_text}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
