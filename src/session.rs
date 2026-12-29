//! The window's side of the conversation with the session server: one socket,
//! a thread that reads it and feeds what arrives into the terminals, and a
//! thread that writes to it.
//!
//! The conversation can break while the server carries on: a window that
//! stopped listening for too long is hung up on, and a socket is only a
//! socket. The window then goes looking for the server again, and when it
//! finds the one it knew, asks for every screen anew and goes on as if
//! nothing had happened.
//!
//! A server across the network is looked for for as long as the window shows
//! it, with longer and longer pauses, and is asked now and then whether it is
//! still there (a connection can be dead without anyone having said so).
//! What no waiting mends is said once (see `Condition::Stuck`).

use crate::chat;
use crate::osc::{self, Heard, Notice, Scanner};
use crate::server::sizes::{MOST_COLS, MOST_ROWS};
use crate::theme::TermPalette;
use crate::wire::{self, Elsewhere, Outgoing, PaneInfo, PaneStatus, Reply, Request, Spawn};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Write as _};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant, SystemTime};
use sends::{Out, Wire, Writer, write_frames};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

/// What reaches a terminal from outside the UI thread.
pub enum Incoming {
    /// Something the terminal's own parser noticed: a title, a bell.
    Pty(PtyEvent),
    /// A program asked for a notification of its own.
    Notice(Notice),
    /// What `cursio acp` says of its conversation, for a window that shows it
    /// in its own way: JSON (see `chat`).
    Chat(String),
    /// What is in the foreground of the pane now, and what an agent there
    /// last said about itself.
    Info {
        process: String,
        cwd: Option<String>,
        status: Option<PaneStatus>,
        /// The ports its programs listen on.
        ports: Vec<u16>,
        /// Whether the program waits for a password: its echo is off while the line is read (`Reply::Info::password`).
        password: bool,
    },
    /// The Ask dialog the program has open over the Tern Surface Protocol, or that it has none now.
    Ask(Option<crate::tsp::Ask>),
    Exited(i32),
    /// The server said something went wrong.
    Problem(String),
    /// The conversation with the server broke; the window is trying to pick
    /// it up again.
    Reconnecting,
    /// It was picked up, and the pane's screen has been asked for anew.
    Reconnected,
    /// The conversation with the server is over.
    Lost,
    /// A synchronized update is holding output back until this time.
    SyncUntil(Instant),
    /// The shell said a command is over (see `osc::Finished`).
    CommandDone(osc::Finished),
    /// An `OSC 7770` Tern Surface Protocol event arrived at grid row `line`.
    TspEvent { line: i32, event: crate::tsp::Event },
    /// What became of the document the program describes (`tsp::Native`), for a window that draws it.
    Surface(crate::tsp::Native),
    /// How far the program says it has got (`OSC 9;4`, `progress.rs`). The window hears it in the output it reads, as it hears a
    /// notification, so no message of the server carries it.
    Progress(crate::progress::Progress),
    /// The level of effort that the agent in the pane says its last turn ran at, or none where it says none (`Reply::Ran`).
    Ran(Option<String>),
    /// What became of a message that the window gave to the line for this pane and asked to follow (`Session::input_marked`): said once for each try.
    Attempt(Attempt, Outcome),
    /// The number of the program in front of the pane, that the server tells one program from another by (`Reply::Info::front`): another each time another program takes the front, though it has the same name
    /// and no shell was seen between. Sent only when the server says one.
    Front(u32),
}

/// What the window is told that is about no pane it shows.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// A pane that no window asked for is running: the command line started
    /// it, or it was started while the window could not hear.
    Appeared(Box<PaneInfo>),
    /// A pane was given a name, or lost it.
    Named { pane: u32, name: Option<String> },
    /// A pane was closed from somewhere else.
    Gone(u32),
    /// The agents that run outside Cursio, all of them as they are now.
    Elsewhere(Vec<Elsewhere>),
    /// How the conversation with a computer across the network stands, whenever that changes.
    Link(Condition),
    /// The runs of this computer's schedules that were asked for (`Request::Runs`).
    Runs(Vec<crate::runs::Run>),
    /// A start that this pane asked for was refused by the caps (`asked::refusal_of` has the words): its row says so.
    Refused(u32),
    /// The agent in a pane was marked as a manager, or the mark was taken away (from this window or another): what shows it is drawn again.
    Manager { pane: u32, on: bool },
    /// The feed of a manager has a new line, or was told whole: what shows it is drawn again.
    Feed(u32),
    /// The server said who started a pane, or that nobody did (`Reply::Parent`: a start, or a pane that was put under another by
    /// hand): the family drawn from it is drawn again.
    Parent(u32),
    /// The plugins of the server, all of them as they are now (`Reply::Plugins`): none when the server is one that hosts none.
    Plugins(Vec<crate::plugin_proto::PluginSummary>),
    /// A message from a plugin, to be shown by the window (`Reply::PluginToast`).
    PluginToast { plugin: String, level: String, title: String, sub: Option<String>, action: Option<crate::plugin_proto::ToastAction> },
    /// What went wrong with a request about a plugin, as the server worded it (`Reply::Error`): the window says it in plain words.
    PluginProblem(String),
    /// What one of a plugin's panels now holds (`Reply::PluginSurface`), as news of its document: a snapshot with no surface is a
    /// panel that is closed.
    PluginSurface { plugin: String, panel: String, news: crate::tsp::Native },
    /// The answer to a block of the chat that a plugin was asked to draw (`Reply::PluginFence`): the document, or why none.
    PluginFence { id: u64, doc: Option<crate::tsp::Native>, error: Option<String> },
    /// Non-blocking progress or completion of `PluginInstall`, `PluginUpdate`, `PluginRollback`, or `PluginOutdated`.
    PluginProgress {
        what: String,
        text: String,
        done: bool,
        error: bool,
    },
    /// The answer to a file that a plugin was asked to open (`Reply::PluginOpened`): the document, or why none.
    PluginOpened { plugin: String, opener: String, path: String, doc: Option<crate::tsp::Native>, error: Option<String> },
    /// Words that a plugin put on the composer line of the chat in a pane (`Reply::PluginCompose`): they are never sent.
    PluginCompose { plugin: String, pane: u32, text: String },
    /// A tab of one or more panes was started from outside (`Reply::TabOpened`).
    TabOpened {
        tab: u32,
        name: Option<String>,
        panes: Vec<PaneInfo>,
        layout: Option<String>,
        ratio: Option<f32>,
        focus: bool,
    },
    /// A program asked every window to look at a tab (`Reply::TabShown`, from `cursio tab go`): the window goes to the tab that has
    /// these panes when its person allowed that, and otherwise says that the tab is there. Not kept for a window that is not listening.
    TabShown { tab: u32, panes: Vec<u32> },
    /// The helpers that the Manager in a pane began and that are over changed (`Reply::Info::closed`): the block under its card on the Board is
    /// drawn again.
    Closed(u32),
    /// The server did not bring a helper back (`Session::bring_back`): its words, for the row of the Board that asked. `id` is the helper's
    /// entry in the Manager's memory (`wire::Closed::id`).
    BackFailed { manager: u32, id: u64, message: String },
    /// A computer across the network has not answered a question for a few seconds (`true`), or answered again (`false`): the head of its
    /// panes says so quietly. It is no state of the link: nothing is cut or looked for because of it (`Session::is_quiet`).
    Quiet(bool),
    /// A program asked the windows for a banner (`Reply::Banner`, from `cursio notify`): the window that has `pane` says it with that tab's name
    /// and a click on it goes there; a banner of no pane is said as a plugin's message is. The words are the server's (plain, cut). Not kept
    /// for a window that is not listening.
    Banner { pane: Option<u32>, title: Option<String>, text: String, noted: bool },
    /// A helper's way of waking its Manager changed, from this window or another (`Reply::Info::wake_mode`): what shows it is drawn again.
    WakeMode(u32),
    /// A plugin that checks turns holds the end of the turn in a pane, or lets go of it (`Reply::TurnHold`): the Thread says it under its last row. The
    /// server tells a window that joins what stands, so it is not kept for a window that is not listening.
    TurnHold { pane: u32, hold: Option<crate::wire::TurnHold> },
    /// A plugin filled a place of the window, or took what it put there away (`Reply::PluginPlace`): the window shows it, and ignores it when it shows another Computer.
    /// Kept for a window that is not listening yet, as the panels are, for the server tells a window that joins what each place holds at once.
    PluginPlace { plugin: String, place: String, chip: Option<crate::plugin_proto::PlaceChip> },
    /// Who else is attached to the server (`Reply::Attached`): how many other windows, how many of those are away, and for how long the one that went away first has been, as of the
    /// moment the server told it (the window adds the time since from its own clock). Told after this window said that it is away or here (`Session::tell_away`) and whenever that changes.
    Attached { others: u32, away: u32, away_for: Option<Duration> },
    /// The ground that the programs of the server chose their colours for (`Reply::ProgramsFor`; `dark`), and whether that is not the ground that this window sent with its palette (`other_ground`): a window of the
    /// other mode holds the text of its terminals to a higher floor of contrast until the person uses one (b4939). Told after the window sent its palette, and whenever the ground that the programs chose for changes.
    ProgramsFor { dark: bool, other_ground: bool },
    /// A plugin asks the person a question (`Reply::PluginPrompt`, `ui.input` and `ui.pick`): the window draws it in the one search and answers with `Session::answer_plugin_prompt`. The server
    /// tells a window that joins the question that is open, so it is not kept for a window that is not listening.
    PluginPrompt { prompt: u64, plugin: String, spec: crate::plugin_proto::prompt::PromptSpec },
    /// Question `prompt` is over for this window: another window answered it, it timed out or its plugin ended (`Reply::PluginPromptClosed`).
    PluginPromptClosed(u64),
    /// The workflow runs changed (`Reply::Workflow` with no `id`, told to a window that said `Watch`): what the card of the agents shows of the run of its agent is drawn again
    /// (`Session::workflow_runs_of` has what the server said).
    Workflow,
    /// The answer to a question about the tape of a pane (`Reply::Tape`, of `Request::TapeAt`): how far it reaches, when its program began to print again, and the screen of the time that was asked for as a picture, or why there is none.
    /// The bar under a pane that goes back is drawn from it. Not kept for a window that is not listening: the bar asks again when it is.
    Tape { pane: u32, reach_ms: Option<u64>, bursts: Vec<u64>, moment: Option<crate::wire::Moment>, said: Option<String> },
    /// A command line asked this window to arrange panes (`Reply::Arrange`, after `Request::Arranges`): `ticket` is what its answer (`Request::ArrangeDone`) is for, and `new` is the pane that a split started, which the window puts
    /// where the split says and is not asked about (the first word of a split, the question whether there is room, has none). Not kept for a window that is not listening: the server asks only the windows that said they can.
    Arrange { ticket: u64, what: crate::wire::Arrange, new: Option<Box<PaneInfo>> },
}

/// Whether an error from the server is about a plugin: the host starts its errors with a small word that says why, and the rest
/// begin as the host's own sentences do. Such an error is for the window to word, and is not put in a pane.
pub fn is_plugin_error(message: &str) -> bool {
    const CODES: [&str; 7] = ["refused", "busy_typing", "cap_reached", "unknown_method", "bad_params", "timeout", "not_yours"];
    message.split_once(':').is_some_and(|(code, _)| CODES.contains(&code.trim()))
        || message.starts_with("no plugin is called")
        || (message.starts_with("plugin `") && message.contains("is not running"))
        || message.starts_with("plugin host ")
        // What a command is answered with when the plugin's process ended while it ran.
        || message == "plugin stopped"
        // A turn-on that the host held back because the plugin was written again since the list that the card was read from: the window puts the card up again.
        || crate::plugin_host::refused_for(message).is_some()
}

/// How the conversation with the server stands, for what shows it: the chip of the computer, and a banner over its panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// Talking.
    Up,
    /// Broken, and being picked up again. `tries` is the number of the try that is being made, or waited for.
    Mending { tries: u32 },
    /// Broken, and only a person can mend it. The window does not try again until it is told to.
    Stuck { short: &'static str, said: String },
}

/// What holds a window's panes, for the `Server` row of Settings, About (`Session::holder`).
#[cfg(any(feature = "gui", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// The window runs its panes itself, in a server of its own that goes with it: there is no other server to compare.
    ThisWindow,
    /// A session server that outlives the window, and what its welcome said of its build against the window's (`Session::server_build_against`).
    Server(crate::remote::Build),
}

/// What a window knows of its server turning into this build in place, with the panes running (`Request::Upgrade`, `server_swap`), for the `Server` row of About (`Session::turn`).
#[cfg(any(feature = "gui", test))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Turn {
    /// Nothing was asked and nothing happened: the server is of this build, or it is one that cannot turn.
    #[default]
    Rest,
    /// The server was asked to turn into this build, or said that it begins, and `TURN_LASTS` has not passed: the panes keep running.
    Turning,
    /// The server turned into this build, and every pane runs on.
    Done,
    /// The server said why it will not turn, in one line; or it said nothing for `TURN_LASTS` and the window says that it did not answer.
    Refused(String),
}

/// Hands the terminal's events over to the UI thread. Redraw requests are
/// collapsed: a program that prints a lot produces thousands of them a
/// second, and one pending is enough.
#[derive(Clone)]
pub struct Proxy {
    tx: UnboundedSender<Incoming>,
    inbox: Option<Arc<Mutex<Vec<Incoming>>>>,
    wake_pending: Arc<AtomicBool>,
    /// The bytes of chat text that the pane has heard and the window has not taken up yet, in the inbox or taken from it and waiting for their turn (`took`): the reader looks at it before it
    /// feeds the pane more (`wait_for_room`).
    unapplied: Arc<AtomicUsize>,
}

/// How much chat text a pane may have heard and not applied before the reader holds back for the window (`Proxy::wait_for_room`): a Thread told again from its first row comes faster than the
/// window applies it, and all of it stood in the inbox, a second copy of the Thread's words, for as long as the window took.
pub(crate) const INBOX_MOST: usize = 16 * 1024 * 1024;

/// The longest that the reader holds back for the window before it takes the next frame. It never stands still: the server cuts a window whose line takes nothing for ten seconds, and keeps one
/// that is slow and moves (`Lag`).
pub(crate) const INBOX_PATIENCE: Duration = Duration::from_millis(20);

impl Proxy {
    #[cfg(test)]
    pub fn new(tx: UnboundedSender<Incoming>, wake_pending: Arc<AtomicBool>) -> Proxy {
        Proxy { tx, inbox: None, wake_pending, unapplied: Arc::default() }
    }

    pub fn buffered(
        tx: UnboundedSender<Incoming>,
        inbox: Arc<Mutex<Vec<Incoming>>>,
        wake_pending: Arc<AtomicBool>,
    ) -> Proxy {
        Proxy { tx, inbox: Some(inbox), wake_pending, unapplied: Arc::default() }
    }

    pub fn send(&self, incoming: Incoming) {
        if let Some(inbox) = &self.inbox {
            if let Incoming::Chat(json) = &incoming {
                self.unapplied.fetch_add(json.len(), Ordering::Relaxed);
            }
            lock(inbox).push(incoming);
            let _ = self.tx.unbounded_send(Incoming::Pty(PtyEvent::Wakeup));
        } else {
            let _ = self.tx.unbounded_send(incoming);
        }
    }

    /// The window took up `bytes` of chat text: they are applied, or on their way to be, and no longer hold the reader back. What was never counted (a test puts events into the inbox by hand)
    /// does not take the count below nothing.
    pub fn took(&self, bytes: usize) {
        let _ = self.unapplied.try_update(Ordering::Relaxed, Ordering::Relaxed, |held| Some(held.saturating_sub(bytes)));
    }

    /// How many bytes of chat text the pane has heard and the window has not taken up yet.
    pub fn unapplied(&self) -> usize {
        self.unapplied.load(Ordering::Relaxed)
    }

    /// Holds the reader back while the pane has heard more than `most` bytes of chat text that the window has not taken up, for `patience` at most, and says whether there is room when it
    /// goes on. The window applies what it heard in slices between its frames and keys, and a reader that does not wait fills the inbox with the whole of a long Thread; one that waits
    /// without end stops the line, and every pane and every answer with it. So the wait is for room and ends when there is some, or when `patience` is over, and then one frame goes in.
    pub fn wait_for_room(&self, most: usize, patience: Duration) -> bool {
        if self.unapplied() <= most {
            return true;
        }
        let until = Instant::now() + patience;
        while self.unapplied() > most && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.unapplied() <= most
    }

    fn wake(&self) {
        if !self.wake_pending.swap(true, Ordering::AcqRel) {
            self.send(Incoming::Pty(PtyEvent::Wakeup));
        }
    }

    /// Tells the window of a bell, unless the last thing it has yet to hear is a bell too: a stretch of output that rings many times (a binary
    /// file printed to the screen has one in every 256 bytes) is one piece of news, where each ring was a message, a wake and a pass through the
    /// window's attention that the window could not keep up with while the reader went on. The wake of the first ring is still on its way, and
    /// whoever takes what has waited takes it under the same lock, so a ring is never left unheard.
    fn ring(&self) {
        let Some(inbox) = &self.inbox else {
            self.send(Incoming::Pty(PtyEvent::Bell));
            return;
        };
        {
            let mut waiting = lock(inbox);
            // A wake of the pane (at most one waits) says only that there is something to look at, so a ring behind it still follows the ring before it.
            let last = waiting.iter().rev().find(|each| !matches!(each, Incoming::Pty(PtyEvent::Wakeup)));
            if matches!(last, Some(Incoming::Pty(PtyEvent::Bell))) {
                return;
            }
            waiting.push(Incoming::Pty(PtyEvent::Bell));
        }
        let _ = self.tx.unbounded_send(Incoming::Pty(PtyEvent::Wakeup));
    }
}

impl EventListener for Proxy {
    fn send_event(&self, event: PtyEvent) {
        match event {
            PtyEvent::Wakeup => self.wake(),
            PtyEvent::Bell => self.ring(),
            // What a program asks of its terminal (its size, its colours, the clipboard) is answered by the server, which is always there, and the
            // window's own copy of the emulator hears the same questions and does nothing with them (`Terminal::handle_events`): a program that
            // asks a thousand times a second made a message, an allocation and a wake of the window for each, to be let go of there.
            PtyEvent::PtyWrite(_) | PtyEvent::ColorRequest(..) | PtyEvent::TextAreaSizeRequest(_) | PtyEvent::ClipboardLoad(..) => {}
            event => self.send(Incoming::Pty(event)),
        }
    }
}

/// Where a pane's output goes: the terminal that shows it.
pub struct Sink {
    pub term: Arc<FairMutex<Term<Proxy>>>,
    /// The blocks of `term`, kept for the state its rows are in: whoever writes into the rows says so (`Found::changed`).
    pub found: crate::cmdblocks::Found,
    proxy: Proxy,
    parser: Mutex<Processor<StdSyncHandler>>,
    /// Picks the requests for notifications out of the output.
    scanner: Mutex<Scanner>,
    /// Finds where the prompts end, to mark them (see `osc::advance`).
    taps: Mutex<osc::Taps>,
    /// Accumulates APC (`ESC _ ... ST`) and iTerm2 (`OSC 1337`) inline image payloads.
    apc: Mutex<crate::term_images::ApcParser>,
    /// The size of a cell in points as the window draws it, the width in the upper half and the height in the lower half of the number
    /// (`set_cell`; none until the window has said), so that the window's thread need not wait for the lock of a feed to say it.
    cell: AtomicU64,
    /// Bounded per-terminal inline image store.
    pub images: Arc<Mutex<crate::term_images::ImageStore>>,
    /// What decides whether a conversation that the pane's output says is one (see `chat::Token`).
    chatter: Mutex<Chatter>,
    /// Whether the server's picture of the pane has come (`restore`): a pane that a window attached to is empty until it does, and a pane of a far
    /// computer says that it is loading while it has not (`Terminal::loading_from`, `t5` of `build97_p3_threads_browser_computers`).
    first_screen: AtomicBool,
    /// Whether the pane has been told anything yet, a word of its program or a picture of it (`feed`, `restore`): the name that a server begins the runs of a pane from is said first, before the
    /// program can print a word, and is read as nothing that comes after (`osc::seed_alone`).
    begun: AtomicBool,
    /// How many of the server's pictures of the pane were put in (`restore`): a window that said its size again counts them to know whether
    /// the answer came (`cede`).
    restores: AtomicU64,
    /// When the last of them was put in, in milliseconds since the epoch by the clock of the marks (`marks::now`); none, as zero, before the first (`restored_at`).
    restored_at: AtomicU64,
    /// How many rows of history the pane's terminal is meant to keep before the width cuts them (`keeps`; none until the window has said, and then the
    /// terminal is left as it is): what a picture of another width is given room for.
    history: AtomicUsize,
}

/// What a sink knows of the conversation that its pane may hold.
#[derive(Default)]
struct Chatter {
    /// The pane's number, for the one line that is said of what was dropped.
    pane: u32,
    /// The key of the pane, once the server has said it. A pane that was not started to run a chat has none, and says
    /// no conversation that is heard.
    key: Option<chat::Token>,
    /// A delayed Info from before Over must not reopen this sink.
    ended: bool,
    /// What the pane is told, once, when it says a conversation that cannot be heard: its server is from before the
    /// keys, and so is no server of chats.
    unheard: Option<String>,
    /// How many frames were dropped: never shown, and never kept.
    dropped: u64,
}

impl Sink {
    pub fn new(term: Arc<FairMutex<Term<Proxy>>>, proxy: Proxy) -> Arc<Sink> {
        Arc::new(Sink {
            term,
            found: crate::cmdblocks::Found::default(),
            proxy,
            parser: Mutex::new(Processor::new()),
            scanner: Mutex::new(Scanner::with_limit(osc::REPORT_LIMIT)),
            taps: Mutex::new(osc::Taps::default()),
            apc: Mutex::new(crate::term_images::ApcParser::default()),
            cell: AtomicU64::new(0),
            images: Arc::new(Mutex::new(crate::term_images::ImageStore::new())),
            chatter: Mutex::new(Chatter::default()),
            first_screen: AtomicBool::new(false),
            begun: AtomicBool::new(false),
            restores: AtomicU64::new(0),
            restored_at: AtomicU64::new(0),
            history: AtomicUsize::new(0),
        })
    }

    /// Says how many rows of history the pane's terminal is meant to keep, before the width of the pane cuts them (`osc::rows_kept`): the person's rows, or the few that
    /// a terminal holds while it is out of sight. A picture of the pane that is another width than the terminal is put in at the width that it has, and with the room for
    /// that many rows.
    pub fn keeps(&self, rows: usize) {
        self.history.store(rows, Ordering::Relaxed);
    }

    /// The window took up `bytes` of the chat text that this pane heard (`Proxy::took`).
    pub fn took(&self, bytes: usize) {
        self.proxy.took(bytes);
    }

    /// What the reader is given for the pane, for a test that plays a sender that is faster than the window: the same inbox and the same count of what waits in it, and a wake that goes
    /// nowhere, because the test's own scheduler allows no other thread to wake a task and the test takes up the inbox by hand.
    #[cfg(test)]
    pub(crate) fn proxy_for_test(&self) -> Proxy {
        let (tx, _unheard) = unbounded();
        Proxy { tx, ..self.proxy.clone() }
    }

    /// Says how big a cell of the pane is in points, as the window draws it: a picture that a program puts on the screen covers as many rows and
    /// columns as the window shows, and the cursor goes past them (`ApcParser::past_the_picture`, b569).
    pub fn set_cell(&self, width: f32, height: f32) {
        self.cell.store((u64::from(width.to_bits()) << 32) | u64::from(height.to_bits()), Ordering::Relaxed);
    }

    /// Whether the server's picture of the pane has come: from then on the pane has its screen, and no line says that it is loading.
    pub fn has_first_screen(&self) -> bool {
        self.first_screen.load(Ordering::Acquire)
    }

    /// What a window that is driven by a test is given when the server's picture of the pane comes (`Reply::Screen`).
    #[cfg(test)]
    pub fn restore_for_test(&self, cols: u16, rows: u16, bytes: &[u8]) {
        self.restore(cols, rows, bytes);
    }

    /// What time the marks of the commands that this pane hears say it is, for a test (`Taps::now`): the clock of a window, set apart from the server's.
    #[cfg(test)]
    pub fn hear_clock_for_test(&self, now: Option<u64>) {
        lock(&self.taps).now = now;
    }

    /// How many pictures of the pane have been put in so far.
    pub fn restores(&self) -> u64 {
        self.restores.load(Ordering::Acquire)
    }

    /// When the last picture of the pane was put in, in milliseconds since the epoch by the clock of the marks: a mark in a picture carries the moments by the clock of the server that made it, and the ones
    /// before it by this pane's own. None where no picture has come.
    pub fn restored_at(&self) -> Option<u64> {
        Some(self.restored_at.load(Ordering::Acquire)).filter(|&at| at > 0)
    }

    /// A picture of the pane as the server sends one, put in by hand: the tests of a window that is shown another window's size play it.
    #[cfg(test)]
    pub(crate) fn put_in_picture(&self, cols: u16, rows: u16, bytes: &[u8]) {
        self.restore(cols, rows, bytes);
    }

    /// Says which pane this is, and what its server does about chats: `unheard` is what the pane is told, once, when it
    /// says a conversation and its server gives no keys, which is a server of an older Cursio.
    fn belongs_to(&self, pane: u32, unheard: Option<String>) {
        let mut chatter = lock(&self.chatter);
        chatter.pane = pane;
        chatter.unheard = unheard;
    }

    /// The server told the key of the pane: from now on a conversation that carries it is heard.
    pub(crate) fn hold_key(&self, key: chat::Token) {
        if key.is_whole() {
            let mut chatter = lock(&self.chatter);
            if !chatter.ended {
                chatter.key = Some(key);
            }
        }
    }

    /// The server retires a pane's key at Over. A link can lose that
    /// last frame, in which case the next attach reports the end. Only a
    /// sink that previously held the server's key can make this transition.
    fn key_withdrawn(&self) {
        let mut chatter = lock(&self.chatter);
        if chatter.key.take().is_some() {
            chatter.ended = true;
            self.proxy.send(Incoming::Chat(serde_json::to_string(&chat::Event::Over).expect(chat::OVER_IS_JSON)));
        }
    }

    /// Whether the server has told the key of this pane and the conversation is not over: the pane runs a Thread, whose program is there to be asked.
    pub(crate) fn knows_chat_key(&self) -> bool {
        lock(&self.chatter).key.is_some()
    }

    /// What `cursio acp` said of its conversation, when it comes with the key of this pane. What else says one (a file that
    /// holds it and was printed, a page, a banner, another pane's key, or none) is dropped: not shown, not kept, and not
    /// repeated in any line. The pane is never turned into a chat by what it says of itself. Whether what was said is the pane's own heartbeat.
    fn hear_chat(&self, frame: &str) -> bool {
        let mut chatter = lock(&self.chatter);
        if let Some(json) = chatter.key.as_ref().and_then(|key| chat::open(frame, key)) {
            if chat::is_over(json) {
                chatter.key = None;
                chatter.ended = true;
            }
            self.proxy.send(Incoming::Chat(json.to_string()));
            return chat::is_beat(json);
        }
        chatter.dropped += 1;
        // Once for a pane, and only for whoever asks for the debugging lines: how many, and nothing of what they said.
        if chatter.dropped == 1 && std::env::var_os("CURSIO_DEBUG").is_some() {
            eprintln!("cursio: pane {}: a chat frame without the key of the pane was dropped (more of them are only counted)", chatter.pane);
        }
        if let Some(words) = chatter.unheard.take() {
            self.proxy.send(Incoming::Problem(words));
        }
        false
    }

    /// Parses what a program printed into the terminal, a piece at a time (`FEED_PIECE`): the screen is let go of between the pieces, so that
    /// the window's own thread, which takes it to draw, waits for a piece and not for a frame of megabytes.
    pub fn feed(&self, bytes: &[u8]) {
        // A server says the name that the runs of a pane that this window asked for begin from as the first thing that the pane is told, before its program can print a word (`Server::name_for_the_maker`): the
        // scanner then names each start as the server does, from the first, and a run that was heard before the window was ever sent a picture has the name that the picture will give it. Only the first frame is read
        // so, and only if it is that name and nothing else: what a program prints, and a picture (`restore`), name nothing here.
        if !self.begun.swap(true, Ordering::AcqRel)
            && let Some(seed) = osc::seed_alone(bytes)
        {
            *lock(&self.taps) = osc::Taps::named_from(seed);
            return;
        }
        let mut parser = lock(&self.parser);
        let mut rest = bytes;
        // Whether any piece is more than the heartbeat of the pane's Thread, which a Thread at rest says once a second and which puts nothing on the screen: the window is woken for
        // the rest, and a pane that says nothing else is not drawn again for each beat of it (`Terminal::handle_events`).
        let mut woken = false;
        let held = loop {
            let (piece, after) = rest.split_at(rest.len().min(FEED_PIECE));
            let held = {
                let mut term = self.term.lock();
                // What a program asks is answered by the server, which is always there.
                let mut apc = lock(&self.apc);
                let cell = self.cell.load(Ordering::Relaxed);
                apc.set_cell(f32::from_bits((cell >> 32) as u32), f32::from_bits(cell as u32));
                apc.advance(
                    &mut parser,
                    &mut term,
                    &mut lock(&self.taps),
                    &mut lock(&self.images),
                    piece,
                );
                drop(apc);
                self.found.changed();
                // A picture that a program named by a file and the window did not take is said once in the pane, in red as a problem of
                // the server is: without it the picture is not there and nothing says why.
                if let Some(words) = lock(&self.images).untold_refusal() {
                    self.proxy.send(Incoming::Problem(tr_f!("a picture was not shown: {words}", words = words)));
                }
                for done in std::mem::take(&mut lock(&self.taps).finished) {
                    self.proxy.send(Incoming::CommandDone(done));
                }
                for (line, event) in std::mem::take(&mut lock(&self.taps).tsp_events) {
                    self.proxy.send(Incoming::TspEvent { line, event });
                }
                let held = parser.sync_bytes_count();
                if let Some(until) = parser.sync_timeout().sync_timeout() { self.proxy.send(Incoming::SyncUntil(until)) }
                let (heard, between) = {
                    let mut scanner = lock(&self.scanner);
                    let between = scanner.is_between_commands();
                    (scanner.hear(piece), between)
                };
                // A piece is the heartbeat and nothing else when it began between two commands, every command in it is a heartbeat of this pane, and they fill it to the last byte
                // (`ESC ] code ; frame BEL`): there is no text, no other command and no half of one in it, so the screen is what it was.
                let mut beats = between && !heard.is_empty();
                let mut framed = 0;
                for heard in heard {
                    match heard {
                        Heard::Notice(notice) => {
                            beats = false;
                            self.proxy.send(Incoming::Notice(notice));
                        }
                        Heard::Progress(progress) => {
                            beats = false;
                            self.proxy.send(Incoming::Progress(progress));
                        }
                        Heard::Chat(frame) => {
                            framed += chat::EVENT_CODE.len() + 4 + frame.len();
                            beats &= self.hear_chat(&frame);
                        }
                        // What an agent reports is the server's to hear, and so are the words a program says of its state: the server keeps
                        // them and answers the program, and a window's own copy says nothing of them.
                        Heard::Report(_) | Heard::ProgramStatus(_) => beats = false,
                    }
                }
                woken |= !(beats && framed == piece.len());
                held
            };
            rest = after;
            if rest.is_empty() {
                break held;
            }
        };
        // Output held back by a synchronized update is not worth a redraw yet.
        if held < bytes.len() && woken {
            self.proxy.wake();
        }
    }

    /// Replaces what the terminal shows with the server's picture of it. The size that comes with it is what a pane can have: a screen is held
    /// whole, and a size of 65,535 by 65,535 would ask a hundred gigabytes of the machine, or a size of none would end the window. Never fewer
    /// than two columns, as the server keeps a pane (`sizes::clamped`): a wide letter in a pane of one is a panic of the library.
    fn restore(&self, cols: u16, rows: u16, bytes: &[u8]) {
        let mut parser = lock(&self.parser);
        *parser = Processor::new();
        // The name that the server had got to for its runs ends the picture, so that this scanner names the starts after the picture as the server does and never from a name of an earlier picture (`osc::seed_of`).
        *lock(&self.taps) = osc::Taps::after_picture_seeded(osc::seed_of(bytes));
        // What the readers of the pane's words and pictures held of a sequence is as old as what the picture replaces, and the output after the picture begins with what the terminal was in the middle
        // of (`Taps::pending_for`): a notice or a picture that was half heard before it is not finished by what follows it.
        *lock(&self.scanner) = Scanner::with_limit(osc::REPORT_LIMIT);
        *lock(&self.apc) = crate::term_images::ApcParser::default();
        // The screen is let go of between the pieces, as `feed` does (`FEED_PIECE`). The first goes in under the lock that sets the size, so a
        // picture of the usual size is put in whole, as it was.
        let mut pieces = pieces_of(bytes);
        {
            let mut term = self.term.lock();
            let (cols, rows) = (cols.clamp(2, MOST_COLS) as usize, rows.clamp(1, MOST_ROWS) as usize);
            if term.columns() != cols || term.screen_lines() != rows {
                let kept = self.history.load(Ordering::Relaxed);
                if kept > 0 {
                    osc::fit_history(&mut term, kept, cols);
                }
                term.resize(GridSize { cols, rows });
            }
            parser.advance(&mut *term, pieces.next().unwrap_or_default());
            crate::scrollback_kept::keep(&mut term);
        }
        for piece in pieces {
            let mut term = self.term.lock();
            parser.advance(&mut *term, piece);
            crate::scrollback_kept::keep(&mut term);
        }
        // A server of an earlier build sends its rows as a change of width left them, and the marks of prompts that were joined or cut by it are not on the first cell of their rows.
        crate::marks::settle(&mut self.term.lock());
        self.found.changed();
        // Said before the wake, so that the frame that the wake asks for finds the pane loaded.
        self.first_screen.store(true, Ordering::Release);
        self.begun.store(true, Ordering::Release);
        self.restored_at.store(crate::marks::now(), Ordering::Release);
        self.restores.fetch_add(1, Ordering::AcqRel);
        self.proxy.wake();
    }

    /// Ends a synchronized update whose end never came.
    pub fn expire_sync(&self) {
        let mut parser = lock(&self.parser);
        let due = parser
            .sync_timeout()
            .sync_timeout()
            .is_some_and(|until| until <= Instant::now());
        if due {
            let mut term = self.term.lock();
            parser.stop_sync(&mut *term);
            crate::scrollback_kept::keep(&mut term);
            self.found.changed();
            drop(term);
            self.proxy.wake();
        }
    }
}

/// The most of a frame that is parsed with the screen held at once (`Sink::feed`). What a program prints comes in pieces of about this size or
/// smaller, so it is parsed as it was; a frame of megabytes (a snapshot of a very long history, a far end that means harm) is not one stop
/// of the window for as long as its parse.
const FEED_PIECE: usize = 64 << 10;

/// The pieces that a picture is put in by (`Sink::restore`): `FEED_PIECE` at most, each ending where a letter does. The parser of the emulator (`vte` 0.15.0) drops the character that follows a letter that two of
/// its calls share, when one whole character and the beginning of another letter come after it (the blank between two Russian letters), so a cut that falls in the middle of a letter goes back to where the letter
/// begins (`osc::unfinished_letter`), as `osc::advance` holds the first part of a letter back for what a program prints. The last piece ends where the picture does.
fn pieces_of(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut end = rest.len().min(FEED_PIECE);
        if end < rest.len() {
            end -= osc::unfinished_letter(&rest[..end]);
        }
        let (piece, after) = rest.split_at(end);
        rest = after;
        Some(piece)
    })
}

pub use crate::remote::Connector;

/// How long a window keeps looking for its server before it concludes that
/// the server is gone. A server that is up answers at once; this is for one
/// that is busy.
const GIVE_UP: Duration = Duration::from_secs(4);
/// The same for a computer across the network, which may be asleep, or
/// moving from one network to another.
const GIVE_UP_REMOTE: Duration = Duration::from_secs(60);

/// How long a server that was told to end over this window's conversation is waited for before it is asked again over a connection of its own (`Session::shutdown_and_wait`).
/// One that ends does so well inside it (it hangs its programs up for two seconds at the most before it goes), so a second ask is made only of one that did not hear the first.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(1500);
/// How long the ask over a connection of its own waits for a word of the server before it gives up (the same as the one `cursio server stop` makes).
const ASK_AGAIN_LISTENS: Duration = Duration::from_secs(5);

/// How long a window keeps what is typed while the server turns into another build: the turn takes a moment, and a key that is said after this long would be said to a screen that has moved on.
/// It is also how long the row of About waits for a server that was asked to turn, or said that it begins, and has said nothing since (`turn_unanswered`): a server answers an ask within the 5 seconds
/// that it gives the new program to say what it reads, and a turn that begins takes under 4 seconds more with its own waits (`server_swap.rs`), so this is more than twice what a turn takes.
pub(crate) const TURN_LASTS: Duration = Duration::from_secs(20);
/// How many words a window keeps for a turn of the server (what is typed is a word for each piece, and the rest that waits as it does for a link that is mended).
const TURN_KEEPS: usize = 1024;
/// How long the window waits before it asks the server again, after the first refusal, the second and the third: what a server refuses for (a program that is being started, a pane that is being replaced) ends in seconds.
#[cfg(not(test))]
const TURN_AGAIN: [Duration; 3] = [Duration::from_secs(3), Duration::from_secs(10), Duration::from_secs(30)];
/// A test does not wait seconds for what it is about: the same count of asks, a hundred times as quick.
#[cfg(test)]
const TURN_AGAIN: [Duration; 3] = [Duration::from_millis(30), Duration::from_millis(100), Duration::from_millis(300)];

/// What is left of the wait for a server of another build that was asked to turn, or said that it begins, at `since`: `TURN_LASTS` from then, and a moment more, so that `turn_unanswered` says it is over at the
/// moment that this runs out. None where nothing is waited for: a server of this build, and a wait that never began.
#[cfg(any(feature = "gui", test))]
pub(crate) fn wait_left(since: Option<Instant>, now: Instant, build: &crate::remote::Build) -> Option<Duration> {
    if *build == crate::remote::Build::Same {
        return None;
    }
    Some((since? + TURN_LASTS).saturating_duration_since(now) + Duration::from_millis(1))
}

/// What the row of About says, after `The server could not update itself:`, of a server that was asked to turn and said nothing (`turn_unanswered`): the panes were never touched, and nothing was told.
#[cfg(any(feature = "gui", test))]
const NO_ANSWER: &str = tr_const!("it did not answer, and goes on as it was");

/// Whether a server of another build than this window's, asked to turn into it or having said that it begins at `since`, has said nothing for `TURN_LASTS` by `now`, and is no more waited for: the row of
/// About said that it turned for as long as the window lived. A server of this build is never waited for, and a wait that was never begun is none.
#[cfg(any(feature = "gui", test))]
fn turn_unanswered(since: Option<Instant>, now: Instant, build: &crate::remote::Build) -> bool {
    *build != crate::remote::Build::Same && since.is_some_and(|at| now.saturating_duration_since(at) > TURN_LASTS)
}

/// What `cursio server stop` does, with the server that has this key file: a connection of its own says hello and then `Shutdown`. It is made on a thread of its own so that the wait goes on, and it
/// asks nothing of any session's conversation. It is only ever given a path that the window was given for its own server (`Workspace::end_panes` gives `config::socket_path()`; a test gives its own).
fn ask_to_end_over_a_new_connection(key_file: &std::path::Path) {
    let key_file = key_file.to_path_buf();
    let _ = std::thread::Builder::new().name("session-asks-again".into()).spawn(move || {
        let _ = crate::server::ask_at(&key_file, Request::Shutdown, ASK_AGAIN_LISTENS);
    });
}

/// How long a server has to answer a greeting: the standalone server on this Mac, which is a process of its own.
const GREETING: Duration = Duration::from_secs(3);
/// The same for a computer across the network.
const GREETING_REMOTE: Duration = Duration::from_secs(20);
/// The same for the window's own server, a thread of this process (`Session::connect(false)`: every scripted start, `CURSIO_PERSIST=0`,
/// and the fallback of a standalone server that was not there). Nothing outside the process is waited for, so a greeting that is late
/// means that this process was not run for that long (a loaded machine, a stopped one), and not that the server is stuck: after 3 s
/// that was `Err WouldBlock`, a false "not available" line and a second server. One that is stuck is still given up on, a little later.
const GREETING_INSIDE: Duration = Duration::from_secs(20);

/// How long the greeting of a stream is waited for: what its `Reach` says, and for a stream with none, which is the window's own
/// server, `GREETING_INSIDE`.
fn greeting_wait(reach: Option<&Reach>) -> Duration {
    reach.map_or(GREETING_INSIDE, |reach| reach.greeting)
}

/// How a window finds its server again after the conversation broke.
#[derive(Clone)]
pub struct Reach {
    /// The server that is running, if there is one.
    pub existing: Connector,
    /// That one, or a new one when there is none: for when a pane is wanted.
    pub start: Connector,
    /// How long to look before concluding that the server is gone.
    pub give_up: Duration,
    /// How long a server found has to answer the greeting.
    pub greeting: Duration,
    /// How hard to look.
    pub pace: Pace,
    /// What the computer is called to ssh, for what is said of it; empty for a server on this Mac.
    pub host: String,
}

/// How a window looks for a server that went quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// A server on this Mac answers at once, or it is gone: a few seconds of looking (`Reach::give_up`).
    Near,
    /// A computer across the network may be asleep, or on its way from one network to another. It is looked for with
    /// longer and longer pauses, for as long as the window shows it, and it is asked after when it has been quiet for
    /// `quiet`: two unanswered probes, `answer` apart, end the connection. Only what no waiting
    /// mends (`remote::needs_of`) stops the looking.
    Far { quiet: Duration, answer: Duration },
}

impl Pace {
    /// ssh's own keep-alive (every 15 s, three times) ends a dead connection too, but only after 45 s, and it ends a
    /// connection that the network broke silently, not one that a sleeping laptop left behind.
    pub const FAR: Pace = Pace::Far { quiet: Duration::from_secs(15), answer: Duration::from_secs(10) };
}

/// The longest pause between two tries at a far server.
const PAUSE_LONGEST: Duration = Duration::from_secs(30);

/// A stretch of time that passed on the wall clock and not on the one that stops while the computer sleeps, longer than
/// this, means that the computer slept (or was held still by something else: either way the connection is in doubt).
const SLEPT: Duration = Duration::from_secs(5);

/// How long to wait before try number `tries` at a far server (the first is 1): no time before the first, then 1 s, 2 s,
/// 4 s and on up to 30 s. `jitter`, from 0 up to 1, takes up to a quarter off, so that windows that lost the same network
/// do not all call back at the same moment.
fn pause_before(tries: u32, jitter: f64) -> Duration {
    if tries <= 1 {
        return Duration::ZERO;
    }
    let seconds = (1u64 << (tries - 2).min(5)).min(PAUSE_LONGEST.as_secs()) as f64;
    Duration::from_secs_f64(seconds * (1.0 - 0.25 * jitter.clamp(0.0, 1.0)))
}

/// A number from 0 up to (not including) 1 that is not the same from one call to the next. It only keeps windows from
/// calling back in step; it is for nothing else.
fn jitter() -> f64 {
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.subsec_nanos());
    f64::from(nanos % 1000) / 1000.0
}

/// Whether the computer slept, from how long a stretch was on the wall clock and how long on the clock that stops then.
fn slept(wall: Duration, steady: Duration) -> bool {
    wall.saturating_sub(steady) > SLEPT
}

/// What wakes the thread that waits to try again: a person pressing "Reconnect now", the computer waking up, or the
/// window letting go of the server.
#[derive(Default)]
struct Nudge {
    rung: Mutex<bool>,
    bell: Condvar,
}

impl Nudge {
    fn ring(&self) {
        *lock(&self.rung) = true;
        self.bell.notify_all();
    }

    /// Forgets a ring that nobody was waiting for.
    fn clear(&self) {
        *lock(&self.rung) = false;
    }

    /// Waits for as long as `pause`, or until rung. Says whether it was rung.
    fn wait(&self, pause: Duration) -> bool {
        let rung = lock(&self.rung);
        let (mut rung, _) = self
            .bell
            .wait_timeout_while(rung, pause, |rung| !*rung)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *rung)
    }
}

/// When something last came from the server, and whether it has been asked after since.
struct Pulse {
    heard: Instant,
    asked: Option<Instant>,
    /// The first deadline passed. Keep the original question's time for the quiet chip.
    missed: bool,
    /// When a typed key asked the server something (`ask_after_key`) that has had no word back since. It is only for the quiet chip:
    /// the cut of a connection that is dead (`asked`, `Pace::Far`) does not look at it, so that a key never moves the deadline.
    probe: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
enum Beat {
    Wait,
    Ask,
    Confirm,
    Cut,
}

impl Pulse {
    fn now() -> Pulse {
        Pulse { heard: Instant::now(), asked: None, missed: false, probe: None }
    }

    fn beat(&mut self, now: Instant, quiet: Duration, answer: Duration) -> Beat {
        match self.asked {
            None if now.saturating_duration_since(self.heard) >= quiet => {
                self.asked = Some(now);
                Beat::Ask
            }
            Some(at) if !self.missed && now.saturating_duration_since(at) >= answer => {
                self.missed = true;
                Beat::Confirm
            }
            Some(at) if self.missed && now.saturating_duration_since(at) >= answer.saturating_mul(2) => Beat::Cut,
            _ => Beat::Wait,
        }
    }
}

/// How long a question put to a computer may have no answer before its panes say so (`Session::is_quiet`). Three seconds is as long as
/// a person waits for an echo before they look at the screen to see what is wrong; a pace that waits less for the heartbeat's answer
/// (a test) waits less for this too.
const QUIET_AFTER: Duration = Duration::from_secs(3);

/// How long a computer may have said nothing before a key that is typed asks it something: a computer that echoes is heard from at once
/// and is not asked, one that has been silent for this long and is then typed to has to prove that it is there.
const KEY_ASKS_AFTER: Duration = Duration::from_millis(800);

/// How often a typed key takes a new measure of the round trip, and for how long one is believed (`Session::round_trip`).
const ROUND_TRIP_EVERY: Duration = Duration::from_secs(10);
const ROUND_TRIP_GOOD_FOR: Duration = Duration::from_secs(60);

/// How long an answer to the question that measures the link takes, as it was seen last.
#[derive(Default)]
struct Trip {
    /// When the question was put, while it has no answer: one question measures at a time.
    asked: Option<Instant>,
    /// The time an answer took, with each new measure counting for a third of it.
    smooth: Option<Duration>,
    /// When it was last measured.
    at: Option<Instant>,
}

impl Trip {
    /// Whether a typed key should take a new measure: none is out, and the last is old (or there is none).
    fn due(&self, now: Instant) -> bool {
        self.asked.is_none() && self.at.is_none_or(|at| now.saturating_duration_since(at) >= ROUND_TRIP_EVERY)
    }

    /// The server answered the question that was put: what it took is a new measure.
    fn answered(&mut self, now: Instant) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        let took = now.saturating_duration_since(asked);
        self.smooth = Some(self.smooth.map_or(took, |old| (old * 2 + took) / 3));
        self.at = Some(now);
    }

    /// The measure, while it is fresh.
    fn fresh(&self, now: Instant) -> Option<Duration> {
        self.smooth.filter(|_| self.at.is_some_and(|at| now.saturating_duration_since(at) < ROUND_TRIP_GOOD_FOR))
    }
}

/// What the window has seen of how a link behaves besides whether it is up: whether the computer answers (`Session::is_quiet`, the chip in
/// the head of its panes) and how long an answer takes (`Session::round_trip`, which the echo that is shown at once asks).
struct Feel {
    /// Whether the window was told that the computer does not answer (`News::Quiet`).
    quiet: AtomicBool,
    /// How long a question may have no answer before that is said, and how long the computer may have said nothing before a typed key asks
    /// it one: from the pace of the link (`Session::over`).
    waits: Mutex<(Duration, Duration)>,
    trip: Mutex<Trip>,
    /// For the tests of what a window does on a slow link: the round trip that a test says the link has, on a session that is not a far one.
    #[cfg(test)]
    pretend: Mutex<Option<Duration>>,
}

impl Default for Feel {
    fn default() -> Feel {
        Feel {
            quiet: AtomicBool::new(false),
            waits: Mutex::new((QUIET_AFTER, KEY_ASKS_AFTER)),
            trip: Mutex::new(Trip::default()),
            #[cfg(test)]
            pretend: Mutex::new(None),
        }
    }
}

impl Feel {
    /// What a link of this pace waits for: the answer to a question is waited for as long as the heartbeat waits for its own (when that is
    /// shorter than three seconds), and a silence is tested by a key after a fourth of the time that the heartbeat lets a link be quiet.
    fn pace(&self, quiet: Duration, answer: Duration) {
        *lock(&self.waits) = (QUIET_AFTER.min(answer), KEY_ASKS_AFTER.min(quiet / 4));
    }
}

/// What is to happen to a message that is sent while the conversation is down.
enum Fate {
    /// Nobody would want it any more by the time it could be said: typing,
    /// a size, a request for a screen (those are all asked for again).
    Drop,
    /// Said as soon as the conversation is back.
    Keep,
    /// Said as soon as the conversation is back, when it is to the server that has this pane: a server that came in the place of it numbers
    /// its own panes, and the number is another pane's there.
    KeepFor(u32),
    /// Said as soon as the conversation is back: it starts this pane.
    Start(u32),
}

/// A message that waited for the conversation to come back.
struct Waiting {
    frame: Vec<u8>,
    starts: Option<u32>,
    /// The pane that it is about, when it is said only to the server that has it (`Fate::KeepFor`).
    of: Option<u32>,
}

/// The most that is kept for a conversation that is down.
const WAITING: usize = 64;

/// What a window keeps of the server turning into another build in place (`Request::Upgrade`, `server_swap`). The server says that it begins (`SwapNews::Begins`), and its connections end a moment later: what is typed and what else
/// is said meanwhile is kept here, in the order it was said, and said again to the same server when the window has found it (`resume`), or at once when the server says that it does not turn after all.
#[derive(Default)]
struct Turning {
    /// Whether the server said that it begins and has not said how it ended: the window keeps what it says.
    on: AtomicBool,
    /// What was said meanwhile, as a link that is mended keeps it.
    held: Mutex<Vec<Waiting>>,
    /// When the server said that it began: a turn that is not over after `TURN_LASTS` is not waited for.
    since: Mutex<Option<Instant>>,
    /// How many times this window asked the server to turn: it asks again after a refusal a few times (`TURN_AGAIN`) and no more.
    asked: AtomicU32,
    /// When the last of those asks was made: a server that has said nothing `TURN_LASTS` after it is not one that is turning (`turn_unanswered`).
    asked_at: Mutex<Option<Instant>>,
    /// The reason that the server gave when it did not turn, or that this window gave for not asking it (`ask_to_turn`), as the row `Server` of About says it. Taken away when a turn begins.
    refused: Mutex<Option<String>>,
    /// Whether this window saw the server turn into its own build.
    done: AtomicBool,
}

impl Turning {
    /// The server says that it begins: what is said from now on is kept.
    fn begin(&self) {
        let mut held = lock(&self.held);
        held.clear();
        *lock(&self.since) = Some(Instant::now());
        *lock(&self.refused) = None;
        self.done.store(false, Ordering::Release);
        self.on.store(true, Ordering::Release);
    }

    /// Keeps `frame` for the server that is back, when the server is turning and the word is one that a mended link keeps (`fate`), or is typing into `pane`. Says whether it kept it.
    fn keeps(&self, frame: &[u8], fate: &Fate, typing: Option<u32>) -> bool {
        if !self.on.load(Ordering::Acquire) {
            return false;
        }
        let (starts, of) = match (fate, typing) {
            (Fate::Drop, None) => return false,
            (Fate::Drop, Some(pane)) => (None, Some(pane)),
            (Fate::Keep, _) => (None, None),
            (Fate::KeepFor(pane), _) => (None, Some(*pane)),
            (Fate::Start(pane), _) => (Some(*pane), None),
        };
        let mut held = lock(&self.held);
        if !self.on.load(Ordering::Acquire) {
            return false;
        }
        // A server that has not come back by now is not one that is coming: what was kept would be said minutes late.
        if lock(&self.since).is_some_and(|since| since.elapsed() > TURN_LASTS) {
            self.on.store(false, Ordering::Release);
            held.clear();
            return false;
        }
        if held.len() >= TURN_KEEPS {
            return false;
        }
        held.push(Waiting { frame: frame.to_vec(), starts, of });
        true
    }

    /// Ends the keeping and gives what was kept, with whether the server had said that it began. The caller says it under the lock of the link, so that nothing slips in between.
    fn take(&self) -> (bool, Vec<Waiting>) {
        let mut held = lock(&self.held);
        let was = self.on.swap(false, Ordering::AcqRel);
        (was, std::mem::take(&mut *held))
    }
}

/// How a word that was kept is said again: as it was kept.
fn fate_of(waiting: &Waiting) -> Fate {
    match (waiting.starts, waiting.of) {
        (Some(pane), _) => Fate::Start(pane),
        (None, Some(pane)) => Fate::KeepFor(pane),
        (None, None) => Fate::Keep,
    }
}

enum Link {
    /// Talking: what is sent goes to the thread that writes.
    Up(Writer),
    /// Broken, and being picked up again.
    Mending(Vec<Waiting>),
    /// The server is gone.
    Down,
}

struct Shared {
    link: Mutex<Link>,
    sinks: Mutex<HashMap<u32, Arc<Sink>>>,
    server_id: AtomicU64,
    panes: Vec<PaneInfo>,
    next_pane: AtomicU32,
    persistent: bool,
    /// How to find the server again; a window with a server of its own has
    /// nothing to look for.
    reach: Option<Reach>,
    /// The window's colours, to say again to a server that was found again.
    palette: Mutex<Option<Vec<[u8; 3]>>>,
    /// The socket in use, to be cut by a test.
    stream: Mutex<Option<UnixStream>>,
    /// The window let go of this server: it is not to be looked for.
    closed: AtomicBool,
    /// The panes that went with a server that is gone (`resume`): the window may still show one, and what it says by its number (what is
    /// typed, its size, that it is ended or started anew, and the rest that `about_pane` lists) is not for whatever pane has that number at the server that came in the place of the old one.
    /// A pane that registers under the number is a pane of this server, and takes it out.
    gone: Mutex<HashSet<u32>>,
    /// Where the news that is about no pane in particular is sent, once
    /// something listens.
    news: Mutex<Option<UnboundedSender<News>>>,
    /// The agents outside Cursio, as the server last said they are: said again to what starts listening late.
    elsewhere: Mutex<Vec<Elsewhere>>,
    /// How the conversation stands, as last published (see `News::Link`).
    condition: Mutex<Condition>,
    /// Wakes the thread that waits to try again.
    nudge: Nudge,
    /// When the server was last heard, for the one that asks after it.
    pulse: Mutex<Pulse>,
    /// Whether the computer answers, and how long an answer takes (see `Feel`).
    feel: Feel,
    /// How many answers to `Request::List` are the ones that were asked for when the conversation was picked up again
    /// (the others are only to see that the server is there).
    lists_wanted: AtomicU32,
    /// Whether the server gives the panes that run a chat a key of their own (see `chat::Token`): not one from an older Cursio.
    chat_tokens: AtomicBool,
    /// Whether the server reads the requests of managers (`Reply::Welcome::manager`): not one from an older Cursio, which hangs up on a
    /// connection that sends one it cannot read. None of them is sent to a server that did not say it does.
    manager: AtomicBool,
    /// Whether the server reads `Request::Park` (`Reply::Welcome::park`): not one from an older Cursio, which hangs up on a connection that
    /// sends one it cannot read. It is sent to no server that did not say it does.
    park: AtomicBool,
    /// The words of the later requests that the server reads (`Reply::Welcome::reads`): `float`. A request that came after the first release is
    /// sent to no server that did not say its word.
    reads: Mutex<Vec<String>>,
    /// The build that the server said it is (`Reply::Welcome::build`): none from a server of a build before the word. The ids have no order, so it can only be told
    /// from the build of this window (`Session::server_build_against`).
    build: Mutex<Option<String>>,
    /// Maps a child pane to its `parent_pane` when spawned as a subagent.
    parent_panes: Mutex<HashMap<u32, u32>>,
    /// The whole minutes that a helper at work has shown nothing, from the limit of 15, as the server says (`Reply::Info::quiet`): the cards
    /// of the Board say it in place of the state's word. A pane that is not quiet is not in it.
    quiet_panes: Mutex<HashMap<u32, u64>>,
    /// When a helper wakes the pane that started it, where that is not every end, as the server says (`PaneInfo::wake_mode`, `Reply::Info::wake_mode`): the rows
    /// of the Sessions panel say it, and their menu changes it (`Session::set_wake_mode`). A pane that wakes at every end is not in it.
    wake_panes: Mutex<HashMap<u32, crate::wire::WakeMode>>,
    /// The helpers whose Worktree changed a file that another helper's did too, with who and which (`Reply::Info::same_file`): the cards say
    /// `Same file as NAME` for them. A pane that clashes with none is not in it.
    same_file_panes: Mutex<HashMap<u32, crate::wire::SameFile>>,
    /// The helpers of each Manager that are over, as the server told this window (`Reply::Info::closed`, newest end first, at most 50), and when it
    /// was told: the Board shows them under the Manager's card with a way back, and says how long ago each ended by that moment and the clock here.
    /// A pane with none is not in it.
    closed_panes: Mutex<HashMap<u32, (Vec<crate::wire::Closed>, Instant)>>,
    /// The panes whose agent a person marked as a manager, as the server says (`PaneInfo::manager`, `Reply::Manager`): the mark is the
    /// person's word and the server keeps it, so that every window shows it.
    managers: Mutex<HashSet<u32>>,
    /// What the panes that each manager started did lately, as the server told this window (`Reply::Feed`): newest first, at most 50.
    feeds: Mutex<HashMap<u32, Vec<crate::manager::Told>>>,
    /// The pid of each pane's own program, as the server said it when this window first looked at the pane (`Reply::Info`):
    /// `panes` has it only for the panes that were there when the window connected.
    shell_pids: Mutex<HashMap<u32, u32>>,
    /// Subagent wake notifications received from the server.
    subagent_wakes: Mutex<Vec<crate::wire::SubagentWake>>,
    /// Whether the server said in its welcome that it hosts plugins (`Reply::Welcome::plugins`): a plugin request goes only to one
    /// that did, for an older server hangs up on a request that it cannot read.
    plugins: AtomicBool,
    /// The plugins as the server last said they are: said again to what starts listening late.
    plugin_list: Mutex<Vec<crate::plugin_proto::PluginSummary>>,
    /// The remote machine's config name, when this session talks to another computer.
    machine: Mutex<Option<String>>,
    /// The server's main network interface MAC and broadcast address from `Reply::Welcome`.
    wake: Mutex<Option<crate::wake::WakeInfo>>,
    /// Tab groups told before anything listened (`Reply::TabOpened`).
    tabs_opened: Mutex<Vec<News>>,
    /// What each panel of a plugin held when the server last said it, while nothing listened (`Reply::PluginSurface`; the newest of a panel, and none for
    /// one that was closed). A server tells a window that joins what every panel holds at once, before the window has made the place where news is
    /// heard (`news`), and what was said to nobody was lost: the panel then showed `Waiting for ...` until its plugin drew it again (b709).
    plugin_surfaces: Mutex<std::collections::BTreeMap<(String, String), crate::tsp::Native>>,
    /// What each plugin put in each place of the window when the server last said it, while nothing listened (`Reply::PluginPlace`; the newest of a place, and none for a chip
    /// that was taken away), for the reason that `plugin_surfaces` is kept.
    plugin_places: Mutex<std::collections::BTreeMap<(String, String), crate::plugin_proto::PlaceChip>>,
    /// What this window last said of itself to the server (`Request::Away`: away or here), none until it has said: said again to a server that a mended link brings, which has forgotten it.
    away: Mutex<Option<bool>>,
    /// Whether the programs of the server chose their colours for the other ground than this window's, as the server last told it (`Reply::ProgramsFor`): the next key typed here gives the palette again (`Session::input`), and
    /// a terminal that is opened here starts with its text held to the raised floor (`Session::programs_on_other_ground`).
    other_ground: AtomicBool,
    /// Whether this window said that it draws the questions of plugins (`Request::PluginPrompts`): a new connection to the server says it again, for the server forgets a window with its connection.
    prompts: AtomicBool,
    /// The workflow runs that the server last told this window (`Reply::Workflow` with no `id`), newest first: what the card of the agents of each chat shows of the run of its agent.
    workflows: Mutex<Vec<crate::wire::WorkflowRun>>,
    /// Whether this window said that it shows the workflow runs (`Request::Workflow` with `Watch`): said again on every connection (`resume`), for the server forgets a window with its connection.
    watching: AtomicBool,
    /// Whether this window said that it can carry out the arranging of panes that a command line asks for (`Request::Arranges`): said again on every connection (`resume`), for the server forgets a window with its connection.
    arranges: AtomicBool,
    /// Whether this window also said that it carries out the arranging verbs that came after the first seven (`Request::ArrangesMore`): said again on every connection, as `arranges` is.
    arranges_more: AtomicBool,
    /// The presses of Bring back that the server has not answered, oldest first, each with the Manager, the helper's entry and when it was
    /// sent: the server answers a start in the order of the starts, and a window starts nothing else with `Launch`.
    backs: Mutex<std::collections::VecDeque<(u32, u64, Instant)>>,
    /// The presses of Bring back that the server holds for a place in a thread of its own (`Request::QueuesApart`), as it last told where each stands: a press waits in one list or in the other, by what the server reads.
    held_backs: Mutex<Vec<HeldBack>>,
    /// How many bytes the server has said to this window, counted as they come in and not when a frame is whole, and kept across the mends.
    /// A pane with a long history is sent as ONE frame, and a line that is slow is a long while in bringing it: the heartbeat reads this to tell
    /// a line that is slow from one that is silent (`watch`).
    received: AtomicU64,
    /// The process number of the server, as its welcome said it (the last connection's): what the end of a server that did not end when it was asked is made by (`Session::shutdown_and_wait`).
    server_pid: AtomicU32,
    /// What the window keeps while the server turns into another build in place (`Turning`).
    turning: Turning,
}

/// A connection that has been greeted.
struct Open {
    reader: BufReader<UnixStream>,
    writer: Writer,
    stream: UnixStream,
    server_id: u64,
    panes: Vec<PaneInfo>,
    /// What the server said of keys for chats (`Reply::Welcome::chat_tokens`).
    chat_tokens: bool,
    /// Active `(child_pane, parent_pane)` relationships reported at greeting time.
    parent_panes: Vec<(u32, u32)>,
    /// What the server said of plugins (`Reply::Welcome::plugins`).
    plugins: bool,
    /// What the server said of reading the requests of managers (`Reply::Welcome::manager`).
    manager: bool,
    /// What the server said of reading `Request::Park` (`Reply::Welcome::park`).
    park: bool,
    /// What the server said of the later requests that it reads (`Reply::Welcome::reads`).
    reads: Vec<String>,
    /// What the server said of its own build (`Reply::Welcome::build`).
    build: Option<String>,
    /// The server's main network interface MAC and broadcast address (`Reply::Welcome::wake`).
    wake: Option<crate::wake::WakeInfo>,
    /// The process number of the server (`Reply::Welcome::pid`).
    pid: u32,
}

/// The far end was ready, and is gone before it said welcome.
fn hung_up() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, tr!("the session server hung up before it said welcome"))
}

/// What a greeting that did not come says, in a person's words: the far end was ready, and it did not say welcome. The kind of the failure
/// is kept for whoever looks at it.
fn no_welcome(error: std::io::Error, wait: Duration, late: &AtomicBool) -> std::io::Error {
    use std::io::ErrorKind;
    let words = if late.load(Ordering::Acquire) || matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
        tr_f!("the session server did not say welcome within {time}", time = crate::elapsed::took(wait.max(Duration::from_secs(1))))
    } else if matches!(error.kind(), ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted) {
        return hung_up();
    } else {
        tr_f!("the session server said something that is not a welcome: {why}", why = crate::io_words::why(&error))
    };
    std::io::Error::new(error.kind(), words)
}

/// Says hello and waits for the welcome, and starts the thread that writes. The whole of the welcome is waited for `wait` and no longer: a far
/// end that says it a byte at a time, each within the time that one read is given, is cut when the time is up.
fn greet(stream: UnixStream, wait: Duration) -> std::io::Result<Open> {
    // A server that does not answer is not one to wait for. (One that is gone already refuses the setting: macOS says `Invalid argument`.)
    stream.set_read_timeout(Some(wait)).map_err(|_| hung_up())?;
    let mut write_half = stream.try_clone()?;
    let kept = stream.try_clone()?;
    // The end of the time is a thread that cuts the line when the welcome has not come by then. It is told that it has by its sender going.
    let late = Arc::new(AtomicBool::new(false));
    let (welcomed, until) = mpsc::channel::<()>();
    {
        let (cut, late) = (stream.try_clone()?, late.clone());
        std::thread::Builder::new().name("greeting ends".into()).spawn(move || {
            if until.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
                late.store(true, Ordering::Release);
                let _ = cut.shutdown(std::net::Shutdown::Both);
            }
        })?;
    }
    let mut reader = BufReader::new(stream);
    // A window wants to hear of the agents outside Cursio, whatever its setting says of showing them: it hides them
    // when it is turned off, and shows them at once when it is turned on.
    // And a window that draws the document of a program that speaks the Tern Surface Protocol wants it as a document, and not
    // only as the text that is written for it (`tsp_native`).
    // And it knows what is said when a program asks for a tab to be looked at, which a server does not say to a window that does not.
    write_half.write_all(&wire::control(&Request::Hello {
        version: wire::VERSION,
        outside: true,
        native: cfg!(feature = "gui") && crate::config::Config::load().0.tsp_native,
        tabs: true,
    }))
    .map_err(|error| no_welcome(error, wait, &late))?;
    let said = wire::read_raw(&mut reader).and_then(|raw| raw.into_outgoing());
    drop(welcomed);
    let (server_id, panes, chat_tokens, parent_panes, plugins, manager, park, reads, build, wake, pid) = match said.map_err(|error| no_welcome(error, wait, &late))? {
        Outgoing::Reply(Reply::Welcome {
            server_id, panes, chat_tokens, parent_panes, plugins, manager, park, reads, build, wake, pid, ..
        }) => (server_id, panes, chat_tokens, parent_panes, plugins, manager, park, reads, build, wake, pid),
        Outgoing::Reply(Reply::Error { message, .. }) => {
            return Err(std::io::Error::other(message));
        }
        _ => return Err(std::io::Error::other(tr!("the session server said something that is not a welcome"))),
    };
    // A far end that hung up right after its welcome refuses this too (macOS says `Invalid argument`): the welcome is whole, and the next
    // read says that the line is gone.
    let _ = reader.get_ref().set_read_timeout(None);

    // A write that fails cuts the line, so that the reader finds out at once, and a reader that is done with it cuts it for a writer that waits on it: the messages that are
    // followed are told what became of them either way (`sends`).
    let (queue, frames) = mpsc::channel::<Out>();
    let wire = Arc::new(Wire::new());
    let cutter = Arc::new(kept.try_clone()?);
    let (follows, cuts) = (wire.clone(), cutter.clone());
    wire.on_cut(move || {
        let _ = cutter.shutdown(std::net::Shutdown::Both);
    });
    std::thread::Builder::new().name("session writes".into()).spawn(move || {
        write_frames(frames, write_half, &follows, || {
            let _ = cuts.shutdown(std::net::Shutdown::Both);
        })
    })?;
    let writer = Writer::new(queue, wire, list_frame());
    Ok(Open {
        reader,
        writer,
        stream: kept,
        server_id,
        panes,
        chat_tokens,
        parent_panes,
        plugins,
        manager,
        park,
        reads,
        build,
        wake,
        pid,
    })
}

#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

impl Session {
    /// Connects to the standalone server (starting it if need be), or to a
    /// private one inside this process.
    pub fn connect(persistent: bool) -> std::io::Result<Session> {
        if persistent {
            let stream = crate::server::connect()?;
            Session::over(
                stream,
                true,
                Some(Reach {
                    existing: Arc::new(crate::server::connect_existing),
                    start: Arc::new(crate::server::connect),
                    give_up: GIVE_UP,
                    greeting: GREETING,
                    pace: Pace::Near,
                    host: String::new(),
                }),
            )
        } else {
            let session = Session::over(crate::server::embedded(), false, None)?;
            #[cfg(test)]
            ends_with_the_test(&session);
            Ok(session)
        }
    }

    /// A private server inside this process for a window that has the standalone server beside it (the Quick Terminal's panel): its plugin host starts on the first plugin request and not with the
    /// server, so that the plugins of the standalone server are not started a second time over the same folders (`server::embedded_private`).
    pub fn connect_private() -> std::io::Result<Session> {
        let session = Session::over(crate::server::embedded_private(), false, None)?;
        #[cfg(test)]
        ends_with_the_test(&session);
        Ok(session)
    }

    /// A session on another machine, over ssh. Blocks until the machine has
    /// answered, or has been given up on. With `asks`, what ssh asks while it
    /// is reached (a passphrase, a password, a host's key) is put to the window
    /// that the hub belongs to, for the first connection and for every one that
    /// is made again after it was lost.
    pub fn remote(machine: &crate::config::MachineConfig, asks: Option<&crate::ssh_ask::Hub>) -> std::io::Result<Session> {
        let connector = match asks {
            Some(hub) => crate::remote::connector_asking(machine, hub),
            None => crate::remote::connector(machine),
        };
        let stream = match connector() {
            Ok(stream) => stream,
            Err(error) => {
                crate::tailscale::ask_once(&machine.name, &machine.host, |_| {});
                return Err(error);
            }
        };
        let reach = Reach {
            existing: connector.clone(),
            start: connector,
            give_up: GIVE_UP_REMOTE,
            greeting: GREETING_REMOTE,
            pace: Pace::FAR,
            host: machine.host.clone(),
        };
        // What goes wrong from here on is the server's own word (a version it does not speak, for one), and is put
        // as the rest of what goes wrong with a computer is. The connecting above has done so already.
        match Session::over(stream, true, Some(reach)) {
            Ok(session) => {
                let name = machine.name.trim().to_string();
                *lock(&session.shared.machine) = Some(name.clone());
                crate::wake::clear_sent(&name);
                crate::tailscale::clear_episode(&name);
                if let Some(wake) = lock(&session.shared.wake).clone() {
                    crate::config::State::remember_wake(&name, wake);
                }
                Ok(session)
            }
            Err(error) => {
                crate::tailscale::ask_once(&machine.name, &machine.host, |_| {});
                Err(std::io::Error::other(crate::remote::explain(&error.to_string(), &machine.host)))
            }
        }
    }

    fn over(stream: UnixStream, persistent: bool, reach: Option<Reach>) -> std::io::Result<Session> {
        let open = greet(stream, greeting_wait(reach.as_ref()))?;
        // Panes that nobody here asked for have numbers of their own.
        let first_free = open
            .panes
            .iter()
            .map(|pane| pane.id)
            .filter(|id| *id < wire::LAUNCHED_FROM)
            .max()
            .unwrap_or(0)
            + 1;
        let managers: HashSet<u32> = open.panes.iter().filter(|pane| pane.manager).map(|pane| pane.id).collect();
        let wake_panes: HashMap<u32, crate::wire::WakeMode> = open.panes.iter().filter_map(|pane| pane.wake_mode.map(|mode| (pane.id, mode))).collect();
        let parent_panes: HashMap<u32, u32> = open
            .parent_panes
            .into_iter()
            .chain(open.panes.iter().filter_map(|p| p.parent.map(|parent| (p.id, parent))))
            .filter(|&(c, p)| c != p)
            .collect();
        let shared = Arc::new(Shared {
            link: Mutex::new(Link::Up(open.writer.clone())),
            sinks: Mutex::new(HashMap::new()),
            server_id: AtomicU64::new(open.server_id),
            panes: open.panes,
            next_pane: AtomicU32::new(first_free),
            persistent,
            reach,
            palette: Mutex::new(None),
            stream: Mutex::new(Some(open.stream)),
            closed: AtomicBool::new(false),
            gone: Mutex::new(HashSet::new()),
            news: Mutex::new(None),
            elsewhere: Mutex::new(Vec::new()),
            condition: Mutex::new(Condition::Up),
            nudge: Nudge::default(),
            pulse: Mutex::new(Pulse::now()),
            feel: Feel::default(),
            lists_wanted: AtomicU32::new(0),
            chat_tokens: AtomicBool::new(open.chat_tokens),
            manager: AtomicBool::new(open.manager),
            park: AtomicBool::new(open.park),
            reads: Mutex::new(open.reads.clone()),
            build: Mutex::new(open.build.clone()),
            parent_panes: Mutex::new(parent_panes),
            quiet_panes: Mutex::new(HashMap::new()),
            wake_panes: Mutex::new(wake_panes),
            same_file_panes: Mutex::new(HashMap::new()),
            closed_panes: Mutex::new(HashMap::new()),
            managers: Mutex::new(managers),
            feeds: Mutex::new(HashMap::new()),
            shell_pids: Mutex::new(HashMap::new()),
            subagent_wakes: Mutex::new(Vec::new()),
            plugins: AtomicBool::new(open.plugins),
            plugin_list: Mutex::new(Vec::new()),
            machine: Mutex::new(None),
            wake: Mutex::new(open.wake),
            tabs_opened: Mutex::new(Vec::new()),
            plugin_surfaces: Mutex::new(std::collections::BTreeMap::new()),
            plugin_places: Mutex::new(std::collections::BTreeMap::new()),
            away: Mutex::new(None),
            other_ground: AtomicBool::new(false),
            prompts: AtomicBool::new(false),
            workflows: Mutex::new(Vec::new()),
            watching: AtomicBool::new(false),
            arranges: AtomicBool::new(false),
            arranges_more: AtomicBool::new(false),
            backs: Mutex::new(std::collections::VecDeque::new()),
            held_backs: Mutex::new(Vec::new()),
            received: AtomicU64::new(0),
            server_pid: AtomicU32::new(open.pid),
            turning: Turning::default(),
        });
        standing::enter(&shared);
        let wire = open.writer.wire().clone();
        bind_wire(&shared, &wire);
        Session::listen(&shared, open.reader, wire)?;
        // A server of this Mac that can turn into another build in place is told that this window wants to hear of it, and asked to turn when it is of another build than this window.
        hear_of_turns(&shared);
        // The managers and any parent with children that were there already: what their panes did is asked for, and told as it goes on.
        let mut feed_heads: Vec<u32> = lock(&shared.managers)
            .iter()
            .copied()
            .chain(lock(&shared.parent_panes).values().copied())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        feed_heads.sort_unstable();
        for pane in feed_heads {
            ask_feed(&shared, pane);
        }
        if let Some(Reach { pace: Pace::Far { quiet, answer }, .. }) = &shared.reach {
            shared.feel.pace(*quiet, *answer);
            watch(&shared, *quiet, *answer)?;
        }
        Ok(Session { shared })
    }

    /// Starts the thread that reads from the server, and looks for it again
    /// when the conversation breaks.
    fn listen(shared: &Arc<Shared>, reader: BufReader<UnixStream>, wire: Arc<Wire>) -> std::io::Result<()> {
        let shared = shared.clone();
        std::thread::Builder::new()
            .name("session reads".into())
            .spawn(move || run(shared, reader, wire))?;
        Ok(())
    }

    pub fn server_id(&self) -> u64 {
        self.shared.server_id.load(Ordering::Acquire)
    }

    /// Whether panes outlive the window.
    pub fn persistent(&self) -> bool {
        self.shared.persistent
    }

    /// The name of the Computer that this session talks to, when it is not this Mac (`Session::remote` knows it; a session of this Mac has none).
    pub fn machine_name(&self) -> Option<String> {
        lock(&self.shared.machine).clone()
    }

    #[cfg(test)]
    pub fn set_machine_for_test(&self, name: &str) {
        *lock(&self.shared.machine) = Some(name.to_string());
    }

    /// A server of another build that this window asked to turn into its own at `at` and that has said nothing since: what a test of the page gives the wait of a turn to run out (`turn_at`).
    #[cfg(test)]
    pub fn asked_to_turn_for_test(&self, at: Instant) {
        *lock(&self.shared.build) = Some("a build before this one".to_string());
        self.shared.turning.asked.store(1, Ordering::Release);
        *lock(&self.shared.turning.asked_at) = Some(at);
    }

    /// The panes the server was already running when we connected.
    pub fn panes(&self) -> &[PaneInfo] {
        &self.shared.panes
    }

    /// Where the news arrives: panes that appeared, were named, were closed.
    pub fn news(&self) -> UnboundedReceiver<News> {
        let (tx, rx) = unbounded();
        // What the server said of the agents outside before anything listened is not lost.
        let elsewhere = lock(&self.shared.elsewhere).clone();
        if !elsewhere.is_empty() {
            let _ = tx.unbounded_send(News::Elsewhere(elsewhere));
        }
        // And how the conversation stands, when it is not as it should be.
        let condition = lock(&self.shared.condition).clone();
        if condition != Condition::Up {
            let _ = tx.unbounded_send(News::Link(condition));
        }
        // And the plugins, which a server that hosts them says right after its welcome.
        let plugins = lock(&self.shared.plugin_list).clone();
        if !plugins.is_empty() {
            let _ = tx.unbounded_send(News::Plugins(plugins));
        }
        {
            let mut news_guard = lock(&self.shared.news);
            for opened in std::mem::take(&mut *lock(&self.shared.tabs_opened)) {
                let _ = tx.unbounded_send(opened);
            }
            // And what each panel of a plugin held, after the list above (the window takes a panel away when its plugin does not run, so the list comes first).
            for ((plugin, panel), news) in std::mem::take(&mut *lock(&self.shared.plugin_surfaces)) {
                let _ = tx.unbounded_send(News::PluginSurface { plugin, panel, news });
            }
            for ((plugin, place), chip) in std::mem::take(&mut *lock(&self.shared.plugin_places)) {
                let _ = tx.unbounded_send(News::PluginPlace { plugin, place, chip: Some(chip) });
            }
            *news_guard = Some(tx);
        }
        rx
    }

    /// Whether the server said that it hosts plugins. This is the one question that every plugin feature of the window asks before
    /// it sends or shows anything: an older server (one that was left running by an older app) hangs up on a request that it cannot
    /// read, and a window that then asked again on its reconnect would loop.
    pub fn speaks_plugins(&self) -> bool {
        self.shared.plugins.load(Ordering::Acquire)
    }

    /// The plugins as the server last said they are (none from a server that hosts none): what a test looks at; the window is told
    /// them as news.
    #[cfg(test)]
    pub fn plugins(&self) -> Vec<crate::plugin_proto::PluginSummary> {
        lock(&self.shared.plugin_list).clone()
    }

    /// The panels of plugins whose documents the session holds for a window that has not listened yet, as (plugin, panel): what a test looks at.
    #[cfg(test)]
    pub fn plugin_surfaces_kept(&self) -> Vec<(String, String)> {
        lock(&self.shared.plugin_surfaces).keys().cloned().collect()
    }

    /// The places of the window whose chips the session holds for a window that has not listened yet, as (plugin, place): what a test looks at.
    #[cfg(test)]
    pub fn plugin_places_kept(&self) -> Vec<(String, String)> {
        lock(&self.shared.plugin_places).keys().cloned().collect()
    }

    /// How the conversation stands now.
    pub fn condition(&self) -> Condition {
        lock(&self.shared.condition).clone()
    }

    /// Tries to reach the server again at once, whatever the pause: for a person who knows that the network is back, or
    /// that what was wrong is mended. A link that is up and does not answer (`is_quiet`) is cut first, so that the try is a new
    /// conversation and not a wait for the old one: it is what the line `Retry now` of that computer's chip asks for.
    pub fn reconnect_now(&self) {
        if self.is_quiet() {
            cut(&self.shared);
        }
        self.shared.nudge.ring();
    }

    /// The window came to the front: what was lost while it was away is picked up at once, and not after the rest of the pause (it grows to 30 s, `pause_before`). A link that is
    /// being mended, or that is up and does not answer (`is_quiet`), is tried now, as `reconnect_now` does it. A link that is up is not touched, and one that no waiting mends
    /// (`Condition::Stuck`: a login, a key that changed) is left to be asked for by the person, so that coming back to the window does not make ssh ask again for what only the person
    /// can give. Says whether the link was lost.
    pub fn pick_up_if_lost(&self) -> bool {
        let lost = matches!(self.condition(), Condition::Mending { .. }) || self.is_quiet();
        if lost {
            self.reconnect_now();
        }
        lost
    }

    /// Whether the computer has not answered a question for a few seconds while the link is still up: a key that was typed asked it
    /// something and nothing has come back, or the heartbeat's question is late. It ends with the first word from the computer, and is
    /// never true of a server on this Mac. The heartbeat allows one late answer before cutting the link.
    pub fn is_quiet(&self) -> bool {
        self.shared.feel.quiet.load(Ordering::Acquire)
    }

    /// Says that the link takes this long to answer (or, with none, that it is not known), as the measure would: for the tests of what a
    /// window does on a slow link, on a session of this process.
    #[cfg(test)]
    pub fn set_round_trip_for_test(&self, trip: Option<Duration>) {
        *lock(&self.shared.feel.pretend) = trip;
    }

    /// Says that the computer does not answer, or that it does again, as the watch would: for the tests of what shows it.
    #[cfg(test)]
    pub fn set_no_answer_for_test(&self, quiet: bool) {
        say_quiet(&self.shared, quiet);
    }

    /// How long the computer takes to answer, as the window last measured it (a question put when a key was typed, at most every ten
    /// seconds, and the heartbeat's own). None for a server on this Mac, and for a measure that is more than a minute old.
    pub fn round_trip(&self) -> Option<Duration> {
        #[cfg(test)]
        if let Some(trip) = *lock(&self.shared.feel.pretend) {
            return Some(trip);
        }
        if !matches!(self.shared.reach, Some(Reach { pace: Pace::Far { .. }, .. })) {
            return None;
        }
        lock(&self.shared.feel.trip).fresh(Instant::now())
    }

    pub fn new_pane_id(&self) -> u32 {
        self.shared.next_pane.fetch_add(1, Ordering::Relaxed)
    }

    pub fn register(&self, pane: u32, sink: Arc<Sink>) {
        // A server that gives no keys to chats is one that no chat can be heard from: its panes say so, once, if one tries.
        let unheard = (!self.shared.chat_tokens.load(Ordering::Acquire)).then(|| keys_missing(self.shared.reach.as_ref().map_or("", |reach| &reach.host)));
        sink.belongs_to(pane, unheard);
        // The window reads the file that a program names for a picture, so only a program of this computer may name one.
        lock(&sink.images).set_files_elsewhere(lock(&self.shared.machine).is_some());
        if self.shared.closed.load(Ordering::Acquire) {
            return;
        }
        lock(&self.shared.gone).remove(&pane);
        lock(&self.shared.sinks).insert(pane, sink);
    }

    pub fn unregister(&self, pane: u32) {
        lock(&self.shared.sinks).remove(&pane);
    }

    /// Lets go of `sink` for pane `pane` and of nothing else: after a server came up in the place of the old one, a pane of the new server may have the number of a pane that went with the old
    /// one, and closing that one is no word about the pane that has the number now.
    pub fn unregister_sink(&self, pane: u32, sink: &Arc<Sink>) {
        let mut sinks = lock(&self.shared.sinks);
        if sinks.get(&pane).is_some_and(|heard| Arc::ptr_eq(heard, sink)) {
            sinks.remove(&pane);
        }
    }

    fn send(&self, frame: Vec<u8>, fate: Fate) -> bool {
        send_on(&self.shared, frame, fate)
    }

    pub fn request(&self, request: &Request) {
        #[cfg(all(test, feature = "offscreen"))]
        SAID.with(|said| said.borrow_mut().push(request.clone()));
        // A window that said it draws the questions of plugins says it again on every connection (`resume`), also when the server it met first could not be told.
        if matches!(request, Request::PluginPrompts) {
            self.shared.prompts.store(true, Ordering::Release);
        }
        // So does a window that shows the workflow runs (`Watch`).
        if matches!(request, Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, .. }) {
            self.shared.watching.store(true, Ordering::Release);
        }
        // And one that can carry out the arranging of panes that a command line asks for (`Arranges`).
        if matches!(request, Request::Arranges) {
            self.shared.arranges.store(true, Ordering::Release);
        }
        // And one that carries out the verbs that came after the first seven too (`ArrangesMore`).
        if matches!(request, Request::ArrangesMore) {
            self.shared.arranges_more.store(true, Ordering::Release);
        }
        // A plugin request is for a server that said it hosts plugins; an older one would hang up on it (see `speaks_plugins`).
        if request.is_plugin() && !self.speaks_plugins() {
            return;
        }
        // A server from before the managers hangs up on what it cannot read, and the window would send it again once it had mended the link.
        if request.needs_manager() && !self.serves_managers() {
            return;
        }
        // Nor does one from before parking read `Park`: it would hang up in the same way.
        if request.needs_park() && !self.serves_park() {
            return;
        }
        // Nor does one read what came after the first release and that it did not say (`Welcome::reads`).
        if request.needs_read().is_some_and(|word| !self.serves(word)) {
            return;
        }
        let fate = match request {
            Request::Spawn(spawn) => Fate::Start(spawn.pane),
            // The keeping of a closed tab's pane is said as a close is, to the server that has the pane, as soon as the link is back: a pane that was let go of
            // by the window and never kept would run on in no window for good.
            Request::Close { pane } | Request::CloseSubtree { pane } | Request::ReplacePane { pane, .. } | Request::Keep { pane, .. } => Fate::KeepFor(*pane),
            Request::ReadRuns { .. } => Fate::Keep,
            _ => Fate::Drop,
        };
        match about_pane(request) {
            Some(pane) => send_about(&self.shared, pane, wire::control(request), fate),
            None => self.send(wire::control(request), fate),
        };
    }

    /// Asks for a new pane. When the server has ended, this is the moment
    /// to start a new one: nobody wants a window that cannot make a shell.
    pub fn spawn(&self, spawn: Spawn) {
        if let Some(parent) = spawn.parent_pane.filter(|&p| p != spawn.pane) {
            lock(&self.shared.parent_panes).insert(spawn.pane, parent);
        }
        if matches!(*lock(&self.shared.link), Link::Down) && !self.shared.closed.load(Ordering::Acquire) {
            self.revive();
        }
        self.request(&Request::Spawn(spawn));
    }

    /// Records `parent` as the parent pane of `child`.
    pub fn note_parent_pane(&self, child: u32, parent: u32) {
        if child != parent {
            lock(&self.shared.parent_panes).insert(child, parent);
        }
    }

    /// Records `parent` as the parent pane of `child`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_parent_pane(&self, child: u32, parent: u32) {
        self.note_parent_pane(child, parent);
    }

    /// What the windows of this thread's test asked of their sessions since the last call, oldest first, and the record cleared: the requests are recorded where they are made
    /// (`request`), whether or not a server is there to hear them.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn take_said_for_test() -> Vec<Request> {
        SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
    }

    /// Makes this session's server say that it reads only the later requests of `words`, as a server from an older build says none: for a test
    /// that looks at what a window does about a request that its server cannot read.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_reads_for_test(&self, words: &[&str]) {
        *lock(&self.shared.reads) = words.iter().map(|word| word.to_string()).collect();
    }

    /// A closed stand-in session with `server_id` and `panes` already running on it, for testing `Workspace::restore`. Being closed it keeps no pane that is registered with it (`register`) and
    /// tells none of them anything, so a test that needs a pane to hear what the session says opens it first (`session_sends_wire_tests::open_stand_in`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn from_panes_for_test(server_id: u64, panes: Vec<PaneInfo>) -> Session {
        let first_free = panes
            .iter()
            .map(|pane| pane.id)
            .filter(|id| *id < wire::LAUNCHED_FROM)
            .max()
            .unwrap_or(0)
            + 1;
        let managers: HashSet<u32> = panes.iter().filter(|pane| pane.manager).map(|pane| pane.id).collect();
        let parent_panes: HashMap<u32, u32> = panes
            .iter()
            .filter_map(|p| p.parent.map(|parent| (p.id, parent)))
            .filter(|&(c, p)| c != p)
            .collect();
        Session {
            shared: Arc::new(Shared {
                link: Mutex::new(Link::Down),
                sinks: Mutex::new(HashMap::new()),
                server_id: AtomicU64::new(server_id),
                panes,
                next_pane: AtomicU32::new(first_free),
                persistent: false,
                reach: None,
                palette: Mutex::new(None),
                stream: Mutex::new(None),
                closed: AtomicBool::new(true),
                gone: Mutex::new(HashSet::new()),
                news: Mutex::new(None),
                elsewhere: Mutex::new(Vec::new()),
                condition: Mutex::new(Condition::Up),
                nudge: Nudge::default(),
                pulse: Mutex::new(Pulse::now()),
                feel: Feel::default(),
                lists_wanted: AtomicU32::new(0),
                chat_tokens: AtomicBool::new(true),
                manager: AtomicBool::new(true),
                park: AtomicBool::new(true),
                reads: Mutex::new(wire::reads()),
                build: Mutex::new(Some(crate::BUILD.to_string())),
                parent_panes: Mutex::new(parent_panes),
                quiet_panes: Mutex::new(HashMap::new()),
                wake_panes: Mutex::new(HashMap::new()),
                same_file_panes: Mutex::new(HashMap::new()),
                closed_panes: Mutex::new(HashMap::new()),
                managers: Mutex::new(managers),
                feeds: Mutex::new(HashMap::new()),
                shell_pids: Mutex::new(HashMap::new()),
                subagent_wakes: Mutex::new(Vec::new()),
                plugins: AtomicBool::new(false),
                plugin_list: Mutex::new(Vec::new()),
                machine: Mutex::new(None),
                wake: Mutex::new(None),
                tabs_opened: Mutex::new(Vec::new()),
                plugin_surfaces: Mutex::new(std::collections::BTreeMap::new()),
                plugin_places: Mutex::new(std::collections::BTreeMap::new()),
                away: Mutex::new(None),
                other_ground: AtomicBool::new(false),
                prompts: AtomicBool::new(false),
                workflows: Mutex::new(Vec::new()),
                watching: AtomicBool::new(false),
                arranges: AtomicBool::new(false),
                arranges_more: AtomicBool::new(false),
                backs: Mutex::new(std::collections::VecDeque::new()),
                held_backs: Mutex::new(Vec::new()),
                received: AtomicU64::new(0),
                server_pid: AtomicU32::new(0),
                turning: Turning::default(),
            }),
        }
    }

    /// Returns the `parent_pane` of `child`, if any.
    pub fn parent_pane(&self, child: u32) -> Option<u32> {
        lock(&self.shared.parent_panes).get(&child).copied()
    }

    /// The whole minutes that the helper in `pane` has shown nothing while it works, when the server says it has shown none for 15 or more.
    pub fn quiet_minutes(&self, pane: u32) -> Option<u64> {
        lock(&self.shared.quiet_panes).get(&pane).copied()
    }

    /// When the helper in `pane` wakes the pane that started it: every end, unless the server says another word of it.
    pub fn wake_mode_of(&self, pane: u32) -> crate::wire::WakeMode {
        lock(&self.shared.wake_panes).get(&pane).copied().unwrap_or_default()
    }

    /// Asks the server that the helper in `pane` wake the pane that started it as `mode` says: known here at once, as a manager's mark is, and told to the
    /// server, which tells the other windows. Refused for a server that does not read it (it would hang up) and while the link is down (never sent late).
    /// Whether it was asked.
    pub fn set_wake_mode(&self, pane: u32, mode: crate::wire::WakeMode) -> bool {
        if !self.serves(wire::READS_WAKE_MODE) || self.link_down() {
            return false;
        }
        match mode {
            crate::wire::WakeMode::End => lock(&self.shared.wake_panes).remove(&pane),
            other => lock(&self.shared.wake_panes).insert(pane, other),
        };
        self.request(&Request::WakeMode { pane, mode });
        true
    }

    /// Who the helper in `pane` shares a file with and the first path, when the server says its Worktree and another's changed one file.
    pub fn same_file(&self, pane: u32) -> Option<crate::wire::SameFile> {
        lock(&self.shared.same_file_panes).get(&pane).cloned()
    }

    /// The helpers of the Manager in `pane` that are over, as the server last told them, newest end first. Each says how long ago it ended as
    /// of now: the server's own reading of its clock when it told, and the time that has passed here since (`Closed::ago`).
    pub fn closed_helpers(&self, pane: u32) -> Vec<crate::wire::Closed> {
        let guard = lock(&self.shared.closed_panes);
        let Some((rows, told)) = guard.get(&pane) else { return Vec::new() };
        let passed = told.elapsed().as_secs();
        rows.iter().map(|row| crate::wire::Closed { told_at: row.told_at.saturating_add(passed), ..row.clone() }).collect()
    }

    /// Starts the helper that `closed` says is over again under the Manager in `manager`, in the session it was in: ONE launch, with the line
    /// that the server gave for it (`Closed::way`), from the folder it worked in and under the name it had. Whether it was sent; a helper with
    /// no way back sends nothing. What comes of it is the helper appearing (`News::Appeared`, and then the server tells the row away) or the
    /// server's words for a refusal (`News::BackFailed`: the caps, the power rule, a name that is taken, a folder that is gone). Where every place for
    /// helpers is taken, a server that reads `Request::QueuesApart` holds the start for a place in a thread of its own and tells where it stands
    /// (`back_waits`), and a server that does not refuses it at once.
    pub fn bring_back(&self, manager: u32, closed: &crate::wire::Closed) -> bool {
        let Some(line) = closed.way.clone() else { return false };
        let name = closed.name.trim();
        let request = Request::Launch(wire::Launch {
            cwd: closed.folder.clone(),
            name: (!name.is_empty()).then(|| name.to_string()),
            input: Some(line),
            parent_pane: Some(manager),
            // The same entry asked for twice is one helper: the server answers the second with the pane of the first.
            idem: Some(back_key(closed.id)),
        });
        // The server is told that this window reads what it says of a held start, and how long it will wait, before the start itself: it holds only the starts of a connection that said so. It is said with each press, as the
        // server forgets it with the connection, and what it already holds for this window stays.
        let apart = self.serves(wire::READS_QUEUED_APART);
        if apart {
            self.request(&Request::QueuesApart { patience_secs: BACK_PATIENCE_SECS });
        } else {
            // A server that answers in the order of the starts: the press is waiting before it is sent, so that an answer that comes at once finds it.
            lock(&self.shared.backs).push_back((manager, closed.id, Instant::now()));
        }
        if self.send(wire::control(&request), Fate::Drop) {
            return true;
        }
        if !apart {
            lock(&self.shared.backs).retain(|&(held, id, _)| (held, id) != (manager, closed.id));
        }
        false
    }

    /// Where the press of Bring back for the helper `id` of the Manager in `manager` stands while the server holds it for a place: how many starts of that Manager asked before it, and how many helpers are at work, as the server
    /// last said (`Reply::Start`). None for a press that waits for no place: the row says nothing of it.
    pub fn back_waits(&self, manager: u32, id: u64) -> Option<(u32, u32)> {
        let held = lock(&self.shared.held_backs);
        held.iter().find(|back| (back.manager, back.id) == (manager, id) && back.at.elapsed() < HELD_BACK_FRESH).map(|back| (back.ahead, back.working))
    }

    /// Says what the server holds of the press of Bring back for the helper `id` of the Manager in `manager`, as its `Reply::Start` does: where it stands while it waits for a place, or that it was made.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_back_news_for_test(&self, manager: u32, id: u64, what: wire::StartNews) {
        held_back_news(&self.shared, &back_key(id), manager, what);
    }

    /// Says what the server told of the helpers of `pane` that are over, as its `Info` does.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_closed_for_test(&self, pane: u32, rows: Vec<crate::wire::Closed>) {
        if rows.is_empty() {
            lock(&self.shared.closed_panes).remove(&pane);
        } else {
            lock(&self.shared.closed_panes).insert(pane, (rows, Instant::now()));
        }
    }

    /// Says that `pane` shares a file, as the server's `Info` does.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_same_file_for_test(&self, pane: u32, same: Option<crate::wire::SameFile>) {
        match same {
            Some(same) => lock(&self.shared.same_file_panes).insert(pane, same),
            None => lock(&self.shared.same_file_panes).remove(&pane),
        };
    }

    /// Says that `pane` has shown nothing for `minutes`, as the server's `Info` does.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_quiet_for_test(&self, pane: u32, minutes: Option<u64>) {
        match minutes {
            Some(minutes) => lock(&self.shared.quiet_panes).insert(pane, minutes),
            None => lock(&self.shared.quiet_panes).remove(&pane),
        };
    }

    /// Direct children of `parent` (`parent_pane(child) == Some(parent)`), in pane-id order.
    pub fn children_of(&self, parent: u32) -> Vec<u32> {
        let mut out: Vec<u32> = lock(&self.shared.parent_panes)
            .iter()
            .filter_map(|(&child, &p)| (p == parent && child != parent).then_some(child))
            .collect();
        out.sort_unstable();
        out
    }

    /// Whether the agent in `pane` was marked as a manager, by this window or another.
    pub fn is_manager(&self, pane: u32) -> bool {
        lock(&self.shared.managers).contains(&pane)
    }

    /// Whether the server reads the requests of managers (marks, feeds, adopting), as it said when this window met it: not one that an
    /// older Cursio started, which is still there after the app was updated. The controls for managers are shown as not to be used
    /// while it is not so, and `request` sends none of them.
    pub fn serves_managers(&self) -> bool {
        self.shared.manager.load(Ordering::Acquire)
    }

    /// Whether the server reads `Request::Park`, as it said when this window met it (not one that an older Cursio started).
    pub fn serves_park(&self) -> bool {
        self.shared.park.load(Ordering::Acquire)
    }

    /// Tells the server that the pane is parked, or no more: the word it keeps for a window that comes up later. Not sent to a server that
    /// cannot read it, and not kept for a link that is being mended (the window's own layout holds what the server did not hear).
    pub fn set_parked(&self, pane: u32, on: bool) {
        if self.serves_park() && !self.link_down() {
            self.request(&Request::Park { pane, on });
        }
    }

    /// Whether the server says that it reads the later request of this word (`Reply::Welcome::reads`), as it said when this window met it.
    pub fn serves(&self, word: &str) -> bool {
        lock(&self.shared.reads).iter().any(|said| said == word)
    }

    /// Whether this window said that it draws the questions of plugins (`Request::PluginPrompts`), whatever the server it met could be told: what a test reads.
    #[cfg(test)]
    pub fn draws_prompts(&self) -> bool {
        self.shared.prompts.load(Ordering::Acquire)
    }

    /// The workflow runs whose agent is in `pane` now, newest first, as the server last told them to this window (`Request::Workflow` with `Watch`): what the card of the agents of
    /// that pane's Thread shows. None for a pane whose agent keeps no run, and for a server that does not tell them.
    pub fn workflow_runs_of(&self, pane: u32) -> Vec<crate::wire::WorkflowRun> {
        lock(&self.shared.workflows).iter().filter(|run| run.pane == Some(pane)).cloned().collect()
    }

    /// The build of the server this window met, as its welcome said (`Reply::Welcome::build`; `crate::BUILD` is the one of this window). An update leaves the server and its panes
    /// running, so a new window meets the server of the build before it, and this is how it can tell; a server that reads `upgrade` is then asked to turn into the window's build in
    /// place (`ask_to_turn`), and the build here is the new one once it has. None where the server is of a build from before the word, which says nothing of it.
    /// Built for the window and for tests only: the `Server` row of Settings, About, tells it (`holder`), and a build with no window has no page to tell it on (`dead_rules.rs`: an item
    /// that only one shape of the build calls is not built into the other).
    #[cfg(any(feature = "gui", test))]
    pub fn server_build(&self) -> Option<String> {
        lock(&self.shared.build).clone()
    }

    /// The server's build against `ours`, in the words that a Computer's is told in (`remote::Build`): the same, another (the id it says), or older where it says none. The ids have no
    /// order, so `Other` says only that it is not this build, never which of the two is newer. Built for the same shapes as `server_build`.
    #[cfg(any(feature = "gui", test))]
    pub fn server_build_against(&self, ours: &str) -> crate::remote::Build {
        match self.server_build() {
            Some(id) if id == ours => crate::remote::Build::Same,
            Some(id) => crate::remote::Build::Other(crate::graphemes::head(&id, 40).to_string()),
            None => crate::remote::Build::Older,
        }
    }

    /// What holds this window's panes, as the row `Session server` of Settings, Updates tells it: a window that runs its panes itself (a server of its own that goes with it) has no other
    /// server to be older than it, and a session server that outlives the window is told by the build it named against this window's.
    #[cfg(any(feature = "gui", test))]
    pub fn holder(&self) -> Holder {
        if self.persistent() { Holder::Server(self.server_build_against(crate::BUILD)) } else { Holder::ThisWindow }
    }

    /// Whether the server says that it can turn into another build in place, with its panes running (`upgrade` among what it reads): one that does not (a build from before it) needs a person to end it and start it anew, once.
    #[cfg(any(feature = "gui", test))]
    pub fn server_turns(&self) -> bool {
        self.serves(wire::READS_UPGRADE)
    }

    /// How the server stands with turning into this window's build, for the `Server` row of About: the panes keep running through all of it. A server that was asked, or said that it begins, and has
    /// said nothing for `TURN_LASTS` is not turning, and the row says so (`turn_unanswered`); a word of it that comes later is the one that is told. The turn alone, for a test.
    #[cfg(test)]
    pub fn turn(&self) -> Turn {
        self.turn_at(Instant::now())
    }

    /// `turn` as it stands at the moment `now`, which a test gives.
    #[cfg(test)]
    pub(crate) fn turn_at(&self, now: Instant) -> Turn {
        self.turn_waiting_at(now).0
    }

    /// What the window reads of the turn as it is drawn: `turn_waiting_at` now.
    #[cfg(any(feature = "gui", test))]
    pub fn turn_waiting(&self) -> (Turn, Option<Duration>) {
        self.turn_waiting_at(Instant::now())
    }

    /// `turn_at`, and with it what is left of the wait when `Turning` is only what a server that has said nothing is waited for (`wait_left`): nothing else says that the wait is over, so the page that shows
    /// it is drawn again at that moment. None where nothing is waited for.
    #[cfg(any(feature = "gui", test))]
    pub(crate) fn turn_waiting_at(&self, now: Instant) -> (Turn, Option<Duration>) {
        let turning = &self.shared.turning;
        let build = self.server_build_against(crate::BUILD);
        let waited_for = |since: Option<Instant>| {
            if turn_unanswered(since, now, &build) { (Turn::Refused(tr!(NO_ANSWER).to_string()), None) } else { (Turn::Turning, wait_left(since, now, &build)) }
        };
        if turning.on.load(Ordering::Acquire) {
            return waited_for(*lock(&turning.since));
        }
        if let Some(why) = lock(&turning.refused).clone() {
            return (Turn::Refused(why), None);
        }
        if turning.done.load(Ordering::Acquire) {
            return (Turn::Done, None);
        }
        // Asked, and not answered yet: a server that is of another build and was asked is about to begin, for as long as a turn takes.
        if turning.asked.load(Ordering::Acquire) > 0 && build != crate::remote::Build::Same {
            return waited_for(*lock(&turning.asked_at));
        }
        (Turn::Rest, None)
    }

    /// Tells the server that the pane floats over its tab, or no more: the word it keeps for `cursio ps` and for a window that comes up later.
    /// Not sent to a server that cannot read it, and not kept for a link that is being mended (the window tells it again when it comes back).
    pub fn set_floating(&self, pane: u32, on: bool) -> bool {
        if self.serves(wire::READS_FLOAT) && !self.link_down() {
            self.request(&Request::Float { pane, on });
            return true;
        }
        false
    }

    /// Whether the server says that it reads `Request::Keep`, as it said when this window met it: the programs of a tab that is closed can stay alive there for a while. A server of
    /// a build before it, or the server of a Computer that runs one, says no, and a tab that is closed ends its programs as it always did.
    pub fn can_keep(&self) -> bool {
        self.serves(wire::READS_KEEP)
    }

    /// Asks the server to keep the pane `pane` alive for `secs` seconds in no window (`Request::Keep`: a closed tab's program), or, with 0, to take it back from the keeping. It is said
    /// to the server that has the pane as soon as the link is back, as a close is. False, and nothing is sent, for a server that cannot read it: the pane is to be closed then.
    pub fn keep(&self, pane: u32, secs: u32) -> bool {
        if !self.can_keep() {
            return false;
        }
        self.request(&Request::Keep { pane, secs });
        true
    }

    /// Whether `restart_shell` can be sent now: the server says it reads `Request::Restart` and the link is up. A window greys the line, and says why,
    /// when it is not so.
    pub fn can_restart(&self) -> bool {
        self.serves(wire::READS_RESTART) && !self.link_down()
    }

    /// Asks the server to end the shell of `pane` and start a fresh one in its place (`Request::Restart`). The new pane comes as news (`Appeared`
    /// with `restarted_from`), so there is nothing to wait for here. Not sent to a server that cannot read it, and never to a link that is being mended
    /// (typing is refused then, and so is this). True when it was sent.
    pub fn restart_shell(&self, pane: u32) -> bool {
        if self.can_restart() {
            self.request(&Request::Restart { pane });
            return true;
        }
        false
    }

    /// What the panes that the manager in `pane` started did lately, newest first, as the server told it (the last `manager::FEED_KEPT`, from
    /// the moment the pane began to start others, not from the moment it was marked). Nothing for a pane that is no manager.
    pub fn feed_of(&self, pane: u32) -> Vec<crate::manager::Told> {
        lock(&self.shared.feeds).get(&pane).cloned().unwrap_or_default()
    }

    /// Whether a dropped connection is being mended or stuck (as opposed to talking, or closed in a stand-in test).
    fn link_down(&self) -> bool {
        *lock(&self.shared.condition) != Condition::Up
            || matches!(*lock(&self.shared.link), Link::Mending(_))
            || (matches!(*lock(&self.shared.link), Link::Down) && !self.shared.closed.load(Ordering::Acquire))
    }

    /// Marks the agent in `pane` as a manager, or takes the mark away: known here at once, and told to the server, which tells the
    /// other windows. Refused while the conversation is down (like typing: never sent late when the computer comes back).
    pub fn set_manager(&self, pane: u32, on: bool) {
        // A mark that the server cannot keep would be known here only, and no other window would see it; while the connection
        // is down, it is refused rather than kept to be sent late.
        if !self.serves_managers() || self.link_down() {
            return;
        }
        {
            let mut managers = lock(&self.shared.managers);
            if on { managers.insert(pane) } else { managers.remove(&pane) };
        }
        // The feed of a pane that is a manager is asked for when the server confirms the mark (it tells every window, this one too).
        if !on {
            lock(&self.shared.feeds).remove(&pane);
        }
        self.request(&Request::Manager { pane, on });
    }

    /// Asks the server to put `pane` under `parent` as if `parent` had started it. Nothing is changed here until the server says it did
    /// (`News::Parent`: it tells every window): it may refuse (`News::Refused`, a circle, the depth or the children of the settings).
    /// Not kept for a link that is being mended: the person did it a moment ago, and a late adoption would be a surprise.
    pub fn adopt(&self, pane: u32, parent: u32) {
        if !self.serves_managers() || self.link_down() {
            return;
        }
        self.request(&Request::Adopt { pane, parent });
    }

    /// Rebuilds the link of `pane` under `parent` when `Workspace::restore` brings a saved family back on a new server:
    /// records the parent here for the window and asks the server to adopt the child.
    pub fn restore_parent(&self, pane: u32, parent: u32) {
        if !self.serves_managers() || pane == parent {
            return;
        }
        {
            let mut map = lock(&self.shared.parent_panes);
            if !crate::family::is_under(parent, pane, |id| map.get(&id).copied()) {
                map.insert(pane, parent);
            } else {
                return;
            }
        }
        self.adopt(pane, parent);
    }

    /// A pane that is a Manager here, as the server's welcome would say it: a stand-in session never gets one.
    #[cfg(test)]
    pub fn set_manager_for_test(&self, pane: u32, on: bool) {
        let mut managers = lock(&self.shared.managers);
        if on { managers.insert(pane) } else { managers.remove(&pane) };
    }

    #[cfg(test)]
    pub fn set_parent_for_test(&self, pane: u32, parent: Option<u32>) {
        let mut map = lock(&self.shared.parent_panes);
        match parent.filter(|&p| p != pane) {
            Some(p) => {
                map.insert(pane, p);
            }
            None => {
                map.remove(&pane);
            }
        }
    }

    /// The pid of the pane's own program on the computer of the server, once the server has said it (when this window
    /// first looked at the pane): the way to it for a pane that this window made, which `panes` does not list.
    pub fn shell_pid(&self, pane: u32) -> Option<u32> {
        lock(&self.shared.shell_pids).get(&pane).copied()
    }

    /// Returns all pane IDs in `root`'s subtree (`[root, ...descendants]`).
    pub fn subtree_panes(&self, root: u32) -> Vec<u32> {
        let map = lock(&self.shared.parent_panes);
        let mut relations: Vec<(u32, Option<u32>)> = map.iter().map(|(&c, &p)| (c, Some(p))).collect();
        if !relations.iter().any(|&(id, _)| id == root) {
            relations.push((root, None));
        }
        wire::subtree_panes(root, &relations)
    }

    /// Replaces `old` with `new` in place, keeping its children running under `new` and carrying over its parent link,
    /// its manager mark, its feed and its subagent wakes.
    pub fn replace_pane(&self, old: u32, new: u32) {
        if old == new {
            return;
        }
        let was_manager = {
            let mut managers = lock(&self.shared.managers);
            let was = managers.remove(&old);
            if was {
                managers.insert(new);
            }
            was
        };
        {
            let mut feeds = lock(&self.shared.feeds);
            if let Some(ring) = feeds.remove(&old) {
                feeds.insert(new, ring);
            }
        }
        {
            let mut map = lock(&self.shared.parent_panes);
            if let Some(parent) = map.remove(&old).filter(|&p| p != new) {
                map.insert(new, parent);
            }
            for parent in map.values_mut() {
                if *parent == old {
                    *parent = new;
                }
            }
        }
        {
            let mut wakes = lock(&self.shared.subagent_wakes);
            for wake in wakes.iter_mut() {
                if wake.parent_pane == old {
                    wake.parent_pane = new;
                }
            }
        }
        lock(&self.shared.shell_pids).remove(&old);
        crate::asked::clear_subagent_asks_for(old);
        crate::asked::clear_refusal(old);
        self.request(&Request::ReplacePane { pane: old, into: Some(new) });
        if was_manager {
            self.request(&Request::Manager { pane: new, on: true });
        }
    }

    /// Terminates `root` and all descendant panes in its subtree cleanly (children first, then parent).
    pub fn close_subtree(&self, root: u32) -> Vec<u32> {
        let mut ids = self.subtree_panes(root);
        ids.reverse();
        {
            let mut map = lock(&self.shared.parent_panes);
            let mut wakes = lock(&self.shared.subagent_wakes);
            for &id in &ids {
                map.retain(|&c, &mut p| c != id && p != id);
                wakes.retain(|w| w.child_pane != id && w.parent_pane != id);
                crate::asked::clear_subagent_asks_for(id);
            }
        }
        self.request(&Request::CloseSubtree { pane: root });
        ids
    }

    /// Returns all `SubagentWake` notifications received for `parent_pane`.
    #[cfg(test)]
    pub fn subagent_wakes_for(&self, parent_pane: u32) -> Vec<crate::wire::SubagentWake> {
        lock(&self.shared.subagent_wakes)
            .iter()
            .filter(|w| w.parent_pane == parent_pane)
            .cloned()
            .collect()
    }

    /// Starts talking to a server that was started now. What the old one ran
    /// went with it, and the panes that showed it stay as they are.
    fn revive(&self) {
        let Some(reach) = &self.shared.reach else {
            return;
        };
        let Ok(open) = (reach.start)().and_then(|stream| greet(stream, reach.greeting)) else {
            return;
        };
        self.shared.server_id.store(open.server_id, Ordering::Release);
        self.shared.chat_tokens.store(open.chat_tokens, Ordering::Release);
        self.shared.plugins.store(open.plugins, Ordering::Release);
        self.shared.manager.store(open.manager, Ordering::Release);
        self.shared.park.store(open.park, Ordering::Release);
        *lock(&self.shared.reads) = open.reads.clone();
        *lock(&self.shared.build) = open.build.clone();
        *lock(&self.shared.stream) = Some(open.stream);
        if let Some(colors) = lock(&self.shared.palette).clone() {
            let _ = open.writer.send(wire::control(&Request::Palette { dark: wire::ground_is_dark(&colors), colors }));
        }
        // And whether this window is away, where the new server reads it: it knows nothing of what the old one was told.
        let away = *lock(&self.shared.away);
        if let Some(away) = away
            && open.reads.iter().any(|word| word == wire::READS_AWAY)
        {
            let _ = open.writer.send(wire::control(&Request::Away { away }));
        }
        let wire = open.writer.wire().clone();
        bind_wire(&self.shared, &wire);
        *lock(&self.shared.link) = Link::Up(open.writer);
        let _ = Session::listen(&self.shared, open.reader, wire);
    }

    /// Types into a pane. Says whether it was sent: while the conversation is down it is not, and not kept either
    /// (a key that is said minutes late, to a screen that has moved on, does harm), so what shows the pane has to say so.
    pub fn input(&self, pane: u32, bytes: &[u8]) -> bool {
        self.type_in(pane, bytes, None)
    }

    /// `input` for a message that the window follows: when it answers true the message is queued for the line, and the pane is told once what became of it (`Incoming::Attempt`:
    /// it did not leave, the server read it, or the line ended before that was known). Nothing is said again, here or later. A message that is typed while the server turns into
    /// another build is kept and said to it as ordinary typing is, and is not followed.
    pub fn input_marked(&self, pane: u32, bytes: &[u8], attempt: Attempt) -> bool {
        self.type_in(pane, bytes, Some(attempt))
    }

    fn type_in(&self, pane: u32, bytes: &[u8], mark: Option<Attempt>) -> bool {
        // While the server turns into another build what is typed is kept, and said to it as soon as it is back: nothing typed in that moment is lost, and the person is not told that anything was not sent.
        if self.shared.turning.on.load(Ordering::Acquire) {
            let link = lock(&self.shared.link);
            if !lock(&self.shared.gone).contains(&pane) && self.shared.turning.keeps(&wire::input(pane, bytes), &Fate::Drop, Some(pane)) {
                drop(link);
                return true;
            }
        }
        let sent = match mark {
            None => send_about(&self.shared, pane, wire::input(pane, bytes), Fate::Drop),
            Some(attempt) => send_about_marked(&self.shared, pane, wire::input(pane, bytes), attempt),
        };
        if sent && matches!(self.shared.reach, Some(Reach { pace: Pace::Far { .. }, .. })) {
            ask_after_key(&self.shared);
        }
        // The person uses a terminal here while the programs chose their colours for the other ground: they are given this window's palette, which the server answers with the ground that they now chose for
        // (`Reply::ProgramsFor`), and the raised contrast of this window ends with that answer (b4939).
        if sent && self.shared.other_ground.swap(false, Ordering::AcqRel) {
            let colors = lock(&self.shared.palette).clone();
            if let Some(colors) = colors {
                self.request(&Request::Palette { dark: wire::ground_is_dark(&colors), colors });
            }
        }
        sent
    }

    /// Whether the programs of the server chose their colours for the other ground than this window's, as the server last said it (`Reply::ProgramsFor`): a terminal that is opened here starts with its text held to the
    /// raised floor of contrast.
    pub fn programs_on_other_ground(&self) -> bool {
        self.shared.other_ground.load(Ordering::Acquire)
    }

    /// Says that this window is away (another program has the keyboard, or it is hidden) or back, to a server that reads it (`Request::Away`): by it the server knows that this window
    /// reads `Reply::Attached`, and tells it how many other windows are attached (`News::Attached`). What was said is kept and said again to the server that a mended link brings; the
    /// same word again is not sent.
    pub fn tell_away(&self, away: bool) {
        {
            let mut said = lock(&self.shared.away);
            if *said == Some(away) {
                return;
            }
            *said = Some(away);
        }
        self.request(&Request::Away { away });
    }

    pub fn set_palette(&self, palette: &TermPalette) {
        let colors: Vec<[u8; 3]> = (0..269)
            .map(|index| {
                let color = palette.indexed(index);
                [color.r, color.g, color.b]
            })
            .collect();
        *lock(&self.shared.palette) = Some(colors.clone());
        self.request(&Request::Palette { dark: wire::ground_is_dark(&colors), colors });
    }

    /// Ends the server and everything it runs. When the conversation is down
    /// at the moment, a second connection does the asking.
    pub fn shutdown(&self) {
        let up = matches!(*lock(&self.shared.link), Link::Up(_));
        if up {
            self.request(&Request::Shutdown);
        } else if self.shared.persistent {
            let _ = crate::server::ask(Request::Shutdown);
        }
    }

    /// `shutdown`, and then the wait until the standalone server of this Mac is gone. Its key file says it: the server takes it away as the last thing it does before it
    /// exits (`Server::shutdown`), after it has saved every pane and given the programs their quarter of a second. A pause of a fixed time (350 ms) did not wait for that, and
    /// a server with much to save outlasted it: the new build was started while the old server was still there, and joined it. A server that is not a file of this Mac (a
    /// Computer, or the window's own, which is a thread of this process) has none to wait for and is given the short pause. A server that has not let go within `within` is not
    /// waited for any longer: the words say so, and the caller says what it did not do. A server that has not let go `ASK_AGAIN_AFTER` after the word went over this window's own
    /// conversation is asked again over a connection of its own, which is what `cursio server stop` does: a server that does not read this window's conversation (it is stuck, or
    /// the word is waiting in a queue that is not being emptied) is ended by the second ask, and not waited for until the words of giving up.
    pub fn shutdown_and_wait(&self, key_file: &std::path::Path, within: Duration) -> Result<(), String> {
        self.shutdown();
        if !self.shared.persistent || self.machine_name().is_some() {
            // The server needs a moment to hang everything up before the connection closes.
            std::thread::sleep(Duration::from_millis(350));
            return Ok(());
        }
        let began = Instant::now();
        let mut asked_again = false;
        let mut ending = end_server::Ending::default();
        while key_file.exists() {
            let waited = began.elapsed();
            if waited >= within {
                return Err(ending.words().unwrap_or_else(|| tr!("the server that holds your panes did not end in time").to_string()));
            }
            if !asked_again && waited >= ASK_AGAIN_AFTER {
                asked_again = true;
                ask_to_end_over_a_new_connection(key_file);
            }
            // A server of a build from before the turn in place may not hear the word at all: a person who pressed `End all panes` is not left with it, and it is ended by the system's own signals.
            ending.step(key_file, waited);
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// Lets go of the server: the conversation ends, and is not looked for
    /// again. What the server runs carries on.
    pub fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
        self.shared.nudge.ring();
        *lock(&self.shared.link) = Link::Down;
        if let Some(stream) = lock(&self.shared.stream).take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Cuts the connection, the way a network or a window too busy to listen
    /// would have it cut. For tests.
    pub fn sever(&self) {
        cut(&self.shared);
    }
}

/// A session that is closed when it is dropped, unless whoever was waiting for it took it first (`take`). A session has no end
/// of its own: its threads, its socket and the ssh behind it go on until `close` is called, and a far one that loses the link
/// goes on looking for the computer for ever. A window that is made a session in the background and lets go of the computer
/// before it is made drops the task that waited, and with it what the task was to be given: that session must not be left running.
pub struct Held(Option<Session>);

/// What is said if a held session is gone when it is taken: nothing but `take` empties it, and `take` has the `Held` whole.
pub(crate) const HELD_IS_THERE: &str = "a held session is there until it is taken (milzefe)";

impl Held {
    pub fn new(session: Session) -> Held {
        Held(Some(session))
    }

    /// The session, now the taker's to close.
    pub fn take(mut self) -> Session {
        self.0.take().expect(HELD_IS_THERE)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            session.close();
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What the windows of this thread's test asked of their sessions, in the order it was asked (`Session::take_said_for_test`): a window test reads what a press asked of the server,
    /// on a session that has no server of its own to answer.
    static SAID: std::cell::RefCell<Vec<Request>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A session that a test makes of its own (`connect(false)`) is closed when the thread of the test ends, which is libtest's one thread for
/// each test: a session has no end of its own, so each one left the threads of its reading, its writing and its server in the process for
/// good (the 548 tests of the chat's window left 3,654 threads in one process, where a process may have 4,096, and a run of many tests in one
/// process died of `spawn` saying "Resource temporarily unavailable"). The server's own loop of looking at its panes (`watch_panes`) holds the
/// server only for a look, so once the session's threads have ended and no pane's program is left, the server is dropped and its plugin host
/// and that loop end with it (`server::watch_tests`).
#[cfg(test)]
fn ends_with_the_test(session: &Session) {
    thread_local! {
        static MADE_BY_THIS_TEST: std::cell::RefCell<Vec<Held>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    MADE_BY_THIS_TEST.with(|made| made.borrow_mut().push(Held::new(session.clone())));
}

/// Cuts the socket in use. The thread that reads from it finds out, and goes looking for the server again.
fn cut(shared: &Shared) {
    if let Some(stream) = lock(&shared.stream).as_ref() {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
}

/// Publishes how the conversation stands, when that is not what was published last.
fn tell(shared: &Shared, condition: Condition) {
    {
        let mut now = lock(&shared.condition);
        if *now == condition {
            return;
        }
        *now = condition.clone();
    }
    // A link that is being mended is told by its own banner: the quiet chip is for one that is up and does not answer.
    if condition != Condition::Up {
        say_quiet(shared, false);
    }
    count_link(shared, condition == Condition::Up);
    bring_news(shared, News::Link(condition.clone()));
    standing::changed(shared, &condition);
}

/// Says that the computer does not answer, or that it does again, when that is not what was said last (`News::Quiet`).
fn say_quiet(shared: &Shared, quiet: bool) {
    if shared.feel.quiet.swap(quiet, Ordering::AcqRel) != quiet {
        count_answer(shared, !quiet);
        bring_news(shared, News::Quiet(quiet));
        standing::quiet(shared, quiet);
    }
}

/// Counts what the link of this Computer does for the Threads that are at work on it (`returns`), at the moment that the session says it, and not from the news: the window gets to the news
/// later, and a turn that began in between would be told that it was at work when the link came back. A session that is of no Computer (this Mac's own server) has no link to lose.
fn count_link(shared: &Shared, up: bool) {
    let computer = lock(&shared.machine).clone();
    if let Some(computer) = computer {
        crate::returns::link(&computer, up);
    }
}

/// The same for a Computer that stops answering or answers again (`answers`): one that answers again is the network coming back only where its link is up.
fn count_answer(shared: &Shared, answers: bool) {
    let link_up = *lock(&shared.condition) == Condition::Up;
    let computer = lock(&shared.machine).clone();
    if let Some(computer) = computer {
        crate::returns::answering(&computer, answers, link_up);
    }
}

/// Something came from the server: it is there, and nothing that was asked of it is still waiting on it.
fn heard(shared: &Shared) {
    *lock(&shared.pulse) = Pulse::now();
    if shared.feel.quiet.load(Ordering::Acquire) {
        say_quiet(shared, false);
    }
}

/// Asks the server the one question that every server has understood since the first (the list of its panes, which is no news when it
/// is not asked for: `lists_wanted`). Keys share one outstanding measurement. An earlier unanswered List must not
/// suppress either heartbeat probe, even if other traffic has arrived since.
fn ask_alive(shared: &Shared, heartbeat: bool) {
    {
        let mut trip = lock(&shared.feel.trip);
        if !heartbeat && trip.asked.is_some() {
            return;
        }
        trip.asked.get_or_insert_with(Instant::now);
    }
    send_on(shared, wire::control(&Request::List), Fate::Drop);
}

/// A key was sent to a computer across the network. If the computer has been silent for a while, or the last measure of how long it
/// takes to answer is old, it is asked something now: its answer is the proof that it hears, and what the quiet chip waits for (`watch`).
/// A computer that is heard from all the time is not asked: it has shown that it is there.
fn ask_after_key(shared: &Shared) {
    let now = Instant::now();
    let waits_for_key = lock(&shared.feel.waits).1;
    let measure_due = lock(&shared.feel.trip).due(now);
    {
        let mut pulse = lock(&shared.pulse);
        let silent = now.saturating_duration_since(pulse.heard) >= waits_for_key;
        if pulse.probe.is_some() || !(silent || measure_due) {
            return;
        }
        pulse.probe = Some(now);
    }
    ask_alive(shared, false);
}

/// The fewest bytes a second that a line must bring for the heartbeat to take it as alive when no frame has been whole for a while: a pane with a
/// long history is sent as one frame (`Server::attach`), and a line that is slow is a long while in bringing it, and was cut as a silent one, looked
/// for again and sent the picture again from its first byte, for ever (b469). A drip of a byte every 100 ms brings a hundredth of this and is cut
/// as it was (`a_drip_that_never_completes_a_frame_is_cut_at_the_pace_of_the_line`).
const LIVE_BYTES_A_SECOND: f64 = 1024.0;

/// Whether a line that brought `brought` bytes in `took` is bringing at least `LIVE_BYTES_A_SECOND`.
fn brings_enough(brought: u64, took: Duration) -> bool {
    brought > 0 && brought as f64 >= LIVE_BYTES_A_SECOND * took.as_secs_f64()
}

/// Starts the thread that asks a far server whether it is there when it has been quiet for `quiet`, and cuts the
/// connection after two unanswered intervals. A sleep invalidates the old connection immediately.
/// A line that is bringing at least `LIVE_BYTES_A_SECOND` is heard from, though
/// the frame that it is bringing is not whole.
fn watch(shared: &Arc<Shared>, quiet: Duration, answer: Duration) -> std::io::Result<()> {
    let shared = shared.clone();
    std::thread::Builder::new().name("session watches".into()).spawn(move || {
        let (mut steady, mut wall) = (Instant::now(), SystemTime::now());
        let mut counted = shared.received.load(Ordering::Relaxed);
        while !shared.closed.load(Ordering::Acquire) {
            // Often enough to say that the computer does not answer within a quarter of the time that is waited for that.
            let unanswered = lock(&shared.feel.waits).0;
            std::thread::sleep((quiet / 4).min(unanswered / 4).clamp(Duration::from_millis(50), Duration::from_secs(1)));
            let (now_steady, now_wall) = (Instant::now(), SystemTime::now());
            let woke = slept(now_wall.duration_since(wall).unwrap_or_default(), now_steady.duration_since(steady));
            // What came since the last look, at no less than the floor for the time that has passed.
            let (received, took) = (shared.received.load(Ordering::Relaxed), now_steady.duration_since(steady));
            let bringing = brings_enough(received.saturating_sub(counted), took);
            counted = received;
            (steady, wall) = (now_steady, now_wall);
            if woke {
                cut(&shared);
                shared.nudge.ring();
                // The Threads that were at work hear that the computer is back, once, whoever else says it (`returns`).
                crate::returns::note(crate::returns::Signal::Woke);
                continue;
            }
            if bringing {
                heard(&shared);
            }
            if !matches!(*lock(&shared.link), Link::Up(_)) {
                continue;
            }
            let mut pulse = lock(&shared.pulse);
            // A question that has had no answer for a few seconds is told to the window, whether a key asked it or the heartbeat did; the
            // cut below looks at the heartbeat's question alone and at its own time, as it always did.
            let unanswered_now = pulse.probe.or(pulse.asked).is_some_and(|at| at.elapsed() >= unanswered);
            let beat = pulse.beat(now_steady, quiet, answer);
            if beat == Beat::Cut {
                // A reply or a new connection resets this pulse. Never cut its replacement on an old decision.
                cut(&shared);
                continue;
            }
            drop(pulse);
            say_quiet(&shared, unanswered_now);
            if matches!(beat, Beat::Ask | Beat::Confirm) {
                ask_alive(&shared, true);
            }
        }
    })?;
    Ok(())
}

/// Says something to the server, or keeps it for when the conversation is back, as its fate has it. Whether it went.
fn send_on(shared: &Shared, frame: Vec<u8>, fate: Fate) -> bool {
    let mut link = lock(&shared.link);
    // While the server turns into another build the words that a mended link keeps are kept the same way, though the link is still up: the server's connections end in a moment and the words would end with them.
    if shared.turning.keeps(&frame, &fate, None) {
        return false;
    }
    send_through(&mut link, frame, fate)
}

/// The same, for whoever holds the link already.
fn send_through(link: &mut Link, frame: Vec<u8>, fate: Fate) -> bool {
    match link {
        Link::Up(writer) => writer.send(frame).is_ok(),
        Link::Mending(waiting) => {
            let (starts, of) = match fate {
                Fate::Drop => return false,
                Fate::Keep => (None, None),
                Fate::KeepFor(pane) => (None, Some(pane)),
                Fate::Start(pane) => (Some(pane), None),
            };
            if waiting.len() >= WAITING {
                waiting.remove(0);
            }
            waiting.push(Waiting { frame, starts, of });
            false
        }
        Link::Down => false,
    }
}

/// Says something that is about `pane` and about no other: a pane that went with a server that is gone (`Shared::gone`) is no pane of the one
/// that came in its place, and what it says is said to nobody. The look is under the lock of the link, which `resume` holds as it says which
/// panes are gone, so that no word slips in between.
fn send_about(shared: &Shared, pane: u32, frame: Vec<u8>, fate: Fate) -> bool {
    let mut link = lock(&shared.link);
    if lock(&shared.gone).contains(&pane) {
        return false;
    }
    if shared.turning.keeps(&frame, &fate, None) {
        return false;
    }
    send_through(&mut link, frame, fate)
}

/// `send_about` for a message that is followed (`Session::input_marked`): it is sent only on a link that is up, as typing is, and the ledger of that connection tells what became of it.
fn send_about_marked(shared: &Shared, pane: u32, frame: Vec<u8>, attempt: Attempt) -> bool {
    let link = lock(&shared.link);
    if lock(&shared.gone).contains(&pane) {
        return false;
    }
    match &*link {
        Link::Up(writer) => writer.send_marked(frame, pane, attempt),
        Link::Mending(_) | Link::Down => false,
    }
}

/// The frame that asks a server for the list of its panes, which every server answers (once for each, in the order of the asking): the question that a followed message is put
/// before, and what is counted wherever it comes from.
fn list_frame() -> &'static [u8] {
    static FRAME: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    FRAME.get_or_init(|| wire::control(&Request::List))
}

/// Says to a pane what became of a message that it gave to the line (`Incoming::Attempt`), for the connection that `wire` is the ledger of. A pane that was let go of hears nothing.
fn bind_wire(shared: &Arc<Shared>, wire: &Wire) {
    let shared = Arc::downgrade(shared);
    wire.bind(move |report| {
        let Some(shared) = shared.upgrade() else { return };
        let sink = lock(&shared.sinks).get(&report.pane).cloned();
        if let Some(sink) = sink {
            sink.proxy.send(Incoming::Attempt(report.attempt, report.outcome));
        }
    });
}

/// The pane that a request of the window is about, for what it says of one pane by its number: what is typed into it, its size, that it is let
/// go of, ended or started anew, parked, floated, renamed, made a manager, put under one, or put in another's place. These are the words that
/// are not to reach a server that has no such pane (`send_about`): `Restart` ends the shell of whatever pane has the number there, and `Say`
/// types into its program.
fn about_pane(request: &Request) -> Option<u32> {
    match request {
        Request::Resize { pane, .. }
        | Request::Close { pane }
        | Request::Detach { pane }
        | Request::CloseSubtree { pane }
        | Request::Restart { pane }
        | Request::Park { pane, .. }
        | Request::Float { pane, .. }
        | Request::Keep { pane, .. }
        | Request::Rename { pane, .. }
        | Request::Manager { pane, .. }
        | Request::Adopt { pane, .. }
        | Request::ReplacePane { pane, .. }
        | Request::Say { pane, .. }
        | Request::Keys { pane, .. } => Some(*pane),
        _ => None,
    }
}

/// What a server said of its panes by their numbers (`Reply::Info`, `Reply::Feed` is cleared by `resume` itself): another that came in its
/// place numbers its own panes, and what the old one said is no fact of those.
fn forget_the_old_panes(shared: &Shared) {
    lock(&shared.quiet_panes).clear();
    lock(&shared.wake_panes).clear();
    lock(&shared.same_file_panes).clear();
    lock(&shared.shell_pids).clear();
    lock(&shared.subagent_wakes).clear();
    let closed: Vec<u32> = std::mem::take(&mut *lock(&shared.closed_panes)).into_keys().collect();
    for pane in closed {
        bring_news(shared, News::Closed(pane));
    }
}

/// Asks the server for the feed of the manager in `pane`, which also has it tell this window each new line. Not kept for a link that
/// is being mended: the feeds are asked for again when it is back (`resume`).
fn ask_feed(shared: &Shared, pane: u32) {
    // Nor to a server that does not read it: it would hang up (`Request::needs_manager`).
    if shared.manager.load(Ordering::Acquire) {
        send_on(shared, wire::control(&Request::Feed { pane }), Fate::Drop);
    }
}

/// Tells every pane something.
fn announce(shared: &Shared, event: impl Fn() -> Incoming) {
    let sinks: Vec<Arc<Sink>> = lock(&shared.sinks).values().cloned().collect();
    for sink in sinks {
        sink.proxy.send(event());
    }
}

/// The life of one window's conversation: listening, and when it breaks,
/// looking for the server again, until there is none to be found.
fn run(shared: Arc<Shared>, mut reader: BufReader<UnixStream>, mut wire: Arc<Wire>) {
    let mut mended: Option<Instant> = None;
    loop {
        listen_until_broken(&shared, &mut reader, &wire);
        if shared.closed.load(Ordering::Acquire) {
            break;
        }
        // A server that keeps hanging up on us is not helped by being
        // called back at once.
        if mended.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
            std::thread::sleep(Duration::from_millis(250));
        }
        match mend(&shared) {
            Some((next, fresh)) => {
                reader = next;
                wire = fresh;
                mended = Some(Instant::now());
            }
            None => break,
        }
    }
    *lock(&shared.link) = Link::Down;
    announce(&shared, || Incoming::Lost);
}

/// Looks for the server again. A server on this Mac that is running is found at once; one that is not is looked for a
/// little while, and then given up on. A far one is looked for for as long as the window shows it, with longer and
/// longer pauses; what no waiting mends is said, once, and waited out until a person asks for another try.
fn mend(shared: &Arc<Shared>) -> Option<(BufReader<UnixStream>, Arc<Wire>)> {
    let reach = shared.reach.as_ref()?;
    *lock(&shared.link) = Link::Mending(Vec::new());
    announce(shared, || Incoming::Reconnecting);
    shared.nudge.clear();

    let far = matches!(reach.pace, Pace::Far { .. });
    let started = Instant::now();
    let mut pause = Duration::from_millis(40);
    let mut tries = 0u32;
    loop {
        if shared.closed.load(Ordering::Acquire) {
            return None;
        }
        tries += 1;
        if far {
            tell(shared, Condition::Mending { tries });
        }
        let error = match (reach.existing)().and_then(|stream| greet(stream, reach.greeting)) {
            Ok(open) => {
                let (reader, wire) = resume(shared, open);
                if far {
                    tell(shared, Condition::Up);
                }
                return Some((reader, wire));
            }
            Err(error) => error,
        };
        if far
            && let Some(name) = lock(&shared.machine).clone()
        {
            let shared_for_ts = shared.clone();
            crate::tailscale::ask_once(&name, &reach.host, move |note| {
                if note.is_some() {
                    let cond = lock(&shared_for_ts.condition).clone();
                    if cond != Condition::Up {
                        bring_news(&shared_for_ts, News::Link(cond));
                    }
                }
            });
        }
        if !far {
            if started.elapsed() >= reach.give_up {
                return None;
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_secs(1));
        } else if let Some(needs) = crate::remote::needs_of(&error.to_string()) {
            tell(shared, Condition::Stuck { short: needs.short(), said: needs.hint(&reach.host) });
            // A person is asked for, and the next try is when they say so (or the window lets go of the computer).
            while !shared.nudge.wait(Duration::from_secs(60)) {}
            tries = 0;
        } else {
            shared.nudge.wait(pause_before(tries + 1, jitter()));
        }
    }
}

/// Picks the conversation up on a new connection. When it is the server we
/// knew, every pane asks for its screen again; when it is a different one (the
/// old one ended, and something started another), the panes are gone.
fn resume(shared: &Arc<Shared>, open: Open) -> (BufReader<UnixStream>, Arc<Wire>) {
    let Open {
        reader,
        writer,
        stream,
        server_id,
        chat_tokens,
        panes,
        parent_panes,
        plugins,
        manager,
        park,
        reads,
        build,
        wake,
        pid,
    } = open;
    // What was followed on the connection that ended was told when it ended: this one has a ledger of its own.
    let wire = writer.wire().clone();
    bind_wire(shared, &wire);
    if let Some(name) = lock(&shared.machine).clone() {
        crate::wake::clear_sent(&name);
        crate::tailscale::clear_episode(&name);
        if let Some(ref info) = wake {
            crate::config::State::remember_wake(&name, info.clone());
        }
    }
    *lock(&shared.wake) = wake;
    let same = shared.server_id.swap(server_id, Ordering::AcqRel) == server_id;
    if !same {
        forget_the_old_panes(shared);
    }
    shared.chat_tokens.store(chat_tokens, Ordering::Release);
    shared.plugins.store(plugins, Ordering::Release);
    shared.manager.store(manager, Ordering::Release);
    shared.park.store(park, Ordering::Release);
    *lock(&shared.reads) = reads;
    let ours = build.as_deref() == Some(crate::BUILD);
    *lock(&shared.build) = build;
    shared.server_pid.store(pid, Ordering::Release);
    // What a server that hosts no plugins (an older one came up in the place of the one that went) has to show of them is nothing.
    if !plugins && !std::mem::take(&mut *lock(&shared.plugin_list)).is_empty() {
        bring_news(shared, News::Plugins(Vec::new()));
    }
    {
        let mut map = lock(&shared.parent_panes);
        if !same {
            map.clear();
        }
        for (child, parent) in parent_panes
            .into_iter()
            .chain(panes.iter().filter_map(|p| p.parent.map(|parent| (p.id, parent))))
        {
            if child != parent {
                map.insert(child, parent);
            }
        }
    }
    // What the server says of the marks is what is true now: another window may have changed them while this one was away. The lines
    // of their feeds (and of any parent with children) are asked for again below.
    let managers: Vec<u32> = panes.iter().filter(|pane| pane.manager).map(|pane| pane.id).collect();
    let mut feed_heads: Vec<u32> = managers
        .iter()
        .copied()
        .chain(lock(&shared.parent_panes).values().copied())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    feed_heads.sort_unstable();
    *lock(&shared.managers) = managers.iter().copied().collect();
    // And how a helper wakes its Manager: what the server says now is what is true.
    *lock(&shared.wake_panes) = panes.iter().filter_map(|pane| pane.wake_mode.map(|mode| (pane.id, mode))).collect();
    lock(&shared.feeds).clear();
    // A press of Bring back that the old server held for a place is gone with its connection (the server drops a start with its window): what a row says of it is no longer so, and the press is asked again by the person.
    let held: Vec<u32> = std::mem::take(&mut *lock(&shared.held_backs)).into_iter().map(|back| back.manager).collect();
    for manager in held {
        bring_news(shared, News::Closed(manager));
    }
    *lock(&shared.pulse) = Pulse::now();
    // A question that was out when the link broke is not answered on the new one.
    lock(&shared.feel.trip).asked = None;
    let sinks: Vec<(u32, Arc<Sink>)> = lock(&shared.sinks)
        .iter()
        .map(|(id, sink)| (*id, sink.clone()))
        .collect();
    *lock(&shared.stream) = Some(stream);

    // Under the lock that everything sent goes through, so that nothing
    // slips in between what waited and what comes after.
    let mut link = lock(&shared.link);
    let mut waiting = match std::mem::replace(&mut *link, Link::Up(writer.clone())) {
        Link::Mending(waiting) => waiting,
        _ => Vec::new(),
    };
    // What was said while the server turned into another build comes after what waited, and goes to the same server: that it is the one that turned is the number of the server, which it kept.
    let (turned, kept) = shared.turning.take();
    waiting.extend(kept);
    if turned && same && ours {
        shared.turning.done.store(true, Ordering::Release);
    }
    if lock(&shared.reads).iter().any(|word| word == wire::READS_UPGRADE) && is_near(shared) {
        let _ = writer.send(wire::control(&Request::UpgradeNews));
    }
    if let Some(colors) = lock(&shared.palette).clone() {
        let _ = writer.send(wire::control(&Request::Palette { dark: wire::ground_is_dark(&colors), colors }));
    }
    // And whether this window is away, where the server reads it: a server that was started anew has not been told, and one that was there counts the old connection as gone.
    let away = *lock(&shared.away);
    if let Some(away) = away
        && lock(&shared.reads).iter().any(|word| word == wire::READS_AWAY)
    {
        let _ = writer.send(wire::control(&Request::Away { away }));
    }
    if manager {
        for pane in feed_heads {
            let _ = writer.send(wire::control(&Request::Feed { pane }));
        }
    }
    let started: HashSet<u32> = waiting.iter().filter_map(|message| message.starts).collect();
    for message in waiting {
        // What was kept for a pane of the server that is gone says a number that is another pane's here.
        if message.of.is_some() && !same {
            continue;
        }
        let _ = writer.send(message.frame);
    }
    let mut lost: Vec<u32> = Vec::new();
    for (id, sink) in sinks {
        if started.contains(&id) {
            // Being started just now: there is nothing to ask for yet.
            sink.proxy.send(Incoming::Reconnected);
        } else if same {
            let _ = writer.send(wire::control(&Request::Attach {
                pane: id,
                cols: 0,
                rows: 0,
                cell_w: 0,
                cell_h: 0,
            }));
            sink.proxy.send(Incoming::Reconnected);
        } else {
            sink.proxy.send(Incoming::Lost);
            lost.push(id);
        }
    }
    lock(&shared.gone).extend(lost.iter().copied());
    // The plugins are asked after again, on a server that hosts them: what it said while the window was away is not known here.
    if plugins {
        let _ = writer.send(wire::control(&Request::PluginList));
    }
    // A window that draws the questions of plugins is asked them again on the new connection, as the server forgot it with the old one: when the server says it asks.
    if plugins && shared.prompts.load(Ordering::Acquire) && lock(&shared.reads).iter().any(|word| word == wire::READS_PLUGIN_PROMPTS) {
        let _ = writer.send(wire::control(&Request::PluginPrompts));
    }
    // A window that shows the workflow runs says so again on the new connection, as the server forgot it with the old one: the answer is the runs as they stand, which is what
    // this window needs to hear after a break. A server that does not read it cannot tell the runs, so what was kept of an earlier one goes (below, once the link is let go).
    let serves_runs = lock(&shared.reads).iter().any(|word| word == wire::READS_WORKFLOW);
    let watching = shared.watching.load(Ordering::Acquire);
    if watching && serves_runs {
        let _ = writer.send(wire::control(&Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, pane: None }));
    }
    // A window that can carry out the arranging of panes that a command line asks for says so again on the new connection, as the server forgot it with the old one: when the server says it reads it.
    if shared.arranges.load(Ordering::Acquire) && lock(&shared.reads).iter().any(|word| word == wire::READS_ARRANGE) {
        let _ = writer.send(wire::control(&Request::Arranges));
    }
    // And, to a server that reads the verbs that came after the first seven, that it carries those out too: a server that does not is told nothing of them, and offers a window none.
    if shared.arranges_more.load(Ordering::Acquire) && lock(&shared.reads).iter().any(|word| word == wire::READS_ARRANGE_MORE) {
        let _ = writer.send(wire::control(&Request::ArrangesMore));
    }
    // Panes may have been started, from the command line, while nobody was
    // listening: this is how the window comes to hear of them.
    if same {
        shared.lists_wanted.store(1, Ordering::Release);
        let _ = writer.send(wire::control(&Request::List));
    }
    drop(link);
    // A server of another build than this window's that can turn is asked to again, where that is allowed (`ask_to_turn`).
    ask_to_turn(shared);
    if watching && !serves_runs && !std::mem::take(&mut *lock(&shared.workflows)).is_empty() {
        bring_news(shared, News::Workflow);
    }
    // A pane of the server that is gone is no pane of this one, and the window knows this one now: at the next mend it would be asked for
    // by its number, which may be another pane there (a new server numbers its own from the first), and said to be back.
    if !lost.is_empty() {
        lock(&shared.sinks).retain(|id, _| !lost.contains(id));
    }
    (reader, wire)
}

/// Whether this window's server is the standalone one of this Mac: the one that outlives the window and that the window may ask to turn into its own build.
fn is_near(shared: &Shared) -> bool {
    shared.persistent && matches!(shared.reach, Some(Reach { pace: Pace::Near, .. }))
}

/// Says to the server of this Mac, when it can turn into another build in place, that this window wants to hear of it (`Request::UpgradeNews`), and asks it to turn where it is of another build than this window's.
fn hear_of_turns(shared: &Arc<Shared>) {
    if !is_near(shared) || !lock(&shared.reads).iter().any(|word| word == wire::READS_UPGRADE) {
        return;
    }
    send_on(shared, wire::control(&Request::UpgradeNews), Fate::Drop);
    ask_to_turn(shared);
}

/// Asks the server of this Mac to turn into the build that this window is, in place and with every pane running (`Request::Upgrade`), when it says that it can and is of another build. The ask is made a few times at
/// most: once, and again after the refusals (`TURN_AGAIN`), for what a server refuses at the moment ends within seconds.
fn ask_to_turn(shared: &Arc<Shared>) {
    if shared.closed.load(Ordering::Acquire) || !is_near(shared) || shared.turning.on.load(Ordering::Acquire) {
        return;
    }
    if !lock(&shared.reads).iter().any(|word| word == wire::READS_UPGRADE) {
        return;
    }
    // The ids have no order: a server that is not of this build is asked, and it says whether it can turn into it. One that names none is from before the word, and does not read the ask.
    if lock(&shared.build).as_deref().is_none_or(|build| build == crate::BUILD) {
        return;
    }
    // Before the count is taken: an ask that was counted and never made would leave the row waiting for an answer that nobody was asked for.
    let Ok(binary) = std::env::current_exe() else {
        return;
    };
    ask_to_turn_from(shared, binary);
}

/// `ask_to_turn` for the program at `binary`, which a test gives. A window that runs from a disk image (or from the temporary place that macOS runs a downloaded app from) does not ask the server to become it: the
/// server would go on from a program that stands where it is ejected, and the panes that it holds, with their Threads, would stop with it. The server stays as it is, and the row `Server` of About says why, as it
/// does where the server would not turn.
fn ask_to_turn_from(shared: &Arc<Shared>, binary: std::path::PathBuf) {
    if !crate::mac_install::stays(&binary) {
        *lock(&shared.turning.refused) = Some(tr!("this window runs from a disk image or a temporary place").to_string());
        return;
    }
    let asked = shared.turning.asked.fetch_add(1, Ordering::AcqRel);
    if asked as usize > TURN_AGAIN.len() {
        shared.turning.asked.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    *lock(&shared.turning.asked_at) = Some(Instant::now());
    send_on(shared, wire::control(&Request::Upgrade { binary: binary.to_string_lossy().into_owned() }), Fate::Drop);
}

/// What the server said of turning into another build (`Reply::Swap`).
fn heard_swap(shared: &Arc<Shared>, news: wire::SwapNews) {
    match news {
        wire::SwapNews::Begins => shared.turning.begin(),
        wire::SwapNews::Off(why) => {
            eprintln!("cursio: the session server did not turn into this build: {why}");
            // What was kept is said now, in the order it was said: the server goes on as it was.
            {
                let mut link = lock(&shared.link);
                let (_, kept) = shared.turning.take();
                for waiting in kept {
                    let fate = fate_of(&waiting);
                    send_through(&mut link, waiting.frame, fate);
                }
            }
            *lock(&shared.turning.refused) = Some(why);
            let asked = shared.turning.asked.load(Ordering::Acquire) as usize;
            if let Some(&pause) = TURN_AGAIN.get(asked.saturating_sub(1)) {
                let shared = shared.clone();
                let _ = std::thread::Builder::new().name("session-asks-to-turn".into()).spawn(move || {
                    std::thread::sleep(pause);
                    ask_to_turn(&shared);
                });
            }
        }
    }
}

/// What a pane is told, once, when it says a conversation that cannot be heard because its server gives chats no key,
/// as a server of an older Cursio does. `host` is what the computer is called to ssh, empty for the server on this Mac.
fn keys_missing(host: &str) -> String {
    if host.is_empty() {
        tr!("This Thread is not heard: the session server here is from an older Cursio and gives Threads no key. End it with \
             `cursio --kill-server` (the programs it runs end with it), and start the Thread again.")
            .to_string()
    } else {
        tr_f!(
            "This Thread is not heard: the session server on {host} is from an older Cursio and gives Threads no key. \
             Update Cursio on {host} (Settings, Computers, Update Cursio), and end the old server with \
             `ssh {host} cursio --kill-server`: the programs it runs end with it.",
            host = host
        )
    }
}

fn bring_news(shared: &Shared, news: News) {
    if let Some(tx) = &*lock(&shared.news) {
        let _ = tx.unbounded_send(news);
    }
}

/// What the session keeps of a pane that appeared (`Reply::Appeared`, and the pane that a split of a command line started, `Reply::Arrange`): how it wakes the pane that started it, who started it, and the feed of that pane.
fn note_appeared(shared: &Shared, info: &PaneInfo) {
    if let Some(mode) = info.wake_mode {
        lock(&shared.wake_panes).insert(info.id, mode);
    }
    if let Some(parent) = info.parent.filter(|&p| p != info.id) {
        lock(&shared.parent_panes).insert(info.id, parent);
        if !lock(&shared.feeds).contains_key(&parent) {
            ask_feed(shared, parent);
        }
    }
}

/// The start of the key that a press of Bring back carries (`Launch::idem`), and so of the news that the server tells of it by that key (`Reply::Start`).
const BACK_KEY: &str = "bring-back-";

/// How long, in seconds, a press of Bring back is willing to wait for a place that is taken: what the server is told when it is asked to hold the start (`Request::QueuesApart`), as long as a command line waits.
const BACK_PATIENCE_SECS: u32 = 20 * 60;

/// How long what the server said of a held press is believed without a new word: the server says where a start stands when it changes and each minute, so a word older than this is of a start that is no more (the
/// words of a connection that broke are forgotten at once, `resume`).
const HELD_BACK_FRESH: Duration = Duration::from_secs(150);

/// A press of Bring back that the server holds for a place, as it last said where it stands.
struct HeldBack {
    manager: u32,
    /// The helper's entry in the Manager's memory (`wire::Closed::id`).
    id: u64,
    /// How many starts of the Manager asked before this one and still wait.
    ahead: u32,
    /// How many helpers are at work (none where the server cannot say).
    working: u32,
    /// When the server said it.
    at: Instant,
}

/// The key of the press of Bring back for the helper `id`: the same entry asked for twice is one helper.
fn back_key(id: u64) -> String {
    format!("{BACK_KEY}{id}")
}

/// The helper's entry that a key of Bring back names, none for any other key.
fn back_id(key: &str) -> Option<u64> {
    key.strip_prefix(BACK_KEY)?.parse().ok()
}

/// What the server told of a press of Bring back that it holds for a place (`Reply::Start`): where it stands while it waits, and how the wait ended, which is the helper appearing or the server's words for a refusal. The key
/// says which press it is; a key that is no press's is no news of this window's.
fn held_back_news(shared: &Shared, key: &str, manager: u32, what: wire::StartNews) {
    let Some(id) = back_id(key) else { return };
    let mut held = lock(&shared.held_backs);
    held.retain(|back| (back.manager, back.id) != (manager, id));
    match what {
        wire::StartNews::Waits { ahead, working } => {
            held.push(HeldBack { manager, id, ahead, working, at: Instant::now() });
            drop(held);
            bring_news(shared, News::Closed(manager));
        }
        wire::StartNews::Made { .. } => {
            drop(held);
            bring_news(shared, News::Closed(manager));
        }
        wire::StartNews::Refused { message } => {
            drop(held);
            bring_news(shared, News::BackFailed { manager, id, message });
        }
    }
}

/// Whether a press of Bring back waits for the server's answer. One that no answer came for in a minute is forgotten: the link broke.
fn presses_wait(shared: &Shared) -> bool {
    let mut held = lock(&shared.backs);
    held.retain(|&(_, _, sent)| sent.elapsed() < Duration::from_secs(60));
    !held.is_empty()
}

/// A reader that adds what it reads to a count that the heartbeat looks at (`Shared::received`).
struct Counting<'a, R> {
    inner: &'a mut R,
    total: &'a AtomicU64,
}

impl<R: std::io::Read> std::io::Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.total.fetch_add(read as u64, Ordering::Relaxed);
        Ok(read)
    }
}

/// Reads from the server until the conversation breaks.
fn listen_until_broken(shared: &Arc<Shared>, reader: &mut BufReader<UnixStream>, wire: &Wire) {
    let sink = |pane: u32| lock(&shared.sinks).get(&pane).cloned();
    while let Ok(frame) =
        wire::read_raw(&mut Counting { inner: &mut *reader, total: &shared.received }).and_then(|raw| raw.into_outgoing())
    {
        heard(shared);
        match frame {
            Outgoing::Output { pane, data } => {
                if let Some(sink) = sink(pane) {
                    // A Thread told again comes faster than the window applies it: the reader waits a little for the room, and never for long.
                    sink.proxy.wait_for_room(INBOX_MOST, INBOX_PATIENCE);
                    sink.feed(&data);
                }
            }
            Outgoing::Snapshot {
                pane,
                cols,
                rows,
                data,
            } => {
                if let Some(sink) = sink(pane) {
                    sink.restore(cols, rows, &data);
                }
            }
            Outgoing::Reply(Reply::Info { pane, process, cwd, status, ports, chat, pid, parent, quiet, same_file, closed, password, wake_mode, front }) => {
                let said_before = lock(&shared.wake_panes).get(&pane).copied().unwrap_or_default();
                match wake_mode {
                    Some(mode) => lock(&shared.wake_panes).insert(pane, mode),
                    None => lock(&shared.wake_panes).remove(&pane),
                };
                if said_before != wake_mode.unwrap_or_default() {
                    bring_news(shared, News::WakeMode(pane));
                }
                match same_file {
                    Some(same) => lock(&shared.same_file_panes).insert(pane, same),
                    None => lock(&shared.same_file_panes).remove(&pane),
                };
                // The window is told when the list changes. The time it was told at is not a difference: the same list said again is no news.
                let changed = {
                    let mut held = lock(&shared.closed_panes);
                    let same = held.get(&pane).map_or(closed.is_empty(), |(was, _)| {
                        was.len() == closed.len() && was.iter().zip(&closed).all(|(was, now)| wire::Closed { told_at: now.told_at, ..was.clone() } == *now)
                    });
                    if closed.is_empty() {
                        held.remove(&pane);
                    } else {
                        held.insert(pane, (closed, Instant::now()));
                    }
                    !same
                };
                if changed {
                    bring_news(shared, News::Closed(pane));
                }
                match quiet {
                    Some(minutes) => lock(&shared.quiet_panes).insert(pane, minutes),
                    None => lock(&shared.quiet_panes).remove(&pane),
                };
                // What the window cannot know of a pane that it made, and `Welcome` told only of the panes that were there then.
                if let Some(pid) = pid.filter(|&pid| pid > 0) {
                    lock(&shared.shell_pids).insert(pane, pid);
                }
                if let Some(parent) = parent.filter(|&parent| parent != pane) {
                    lock(&shared.parent_panes).insert(pane, parent);
                }
                if let Some(sink) = sink(pane) {
                    // The key of a chat pane, from the server itself: what its conversation is heard by.
                    if let Some(key) = chat {
                        sink.hold_key(key);
                    } else {
                        sink.key_withdrawn();
                    }
                    sink.proxy.send(Incoming::Info { process, cwd, status, ports, password });
                    if let Some(front) = front {
                        sink.proxy.send(Incoming::Front(front));
                    }
                }
            }
            Outgoing::Reply(Reply::Ask { pane, ask }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Ask(ask));
                }
            }
            Outgoing::Reply(Reply::Ran { pane, level }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Ran(level));
                }
            }
            Outgoing::Reply(Reply::Surface { pane, news }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Surface(news));
                }
            }
            Outgoing::Reply(Reply::Exited { pane, code }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Exited(code));
                }
            }
            Outgoing::Reply(Reply::Appeared(info)) => {
                note_appeared(shared, &info);
                bring_news(shared, News::Appeared(Box::new(info)));
            }
            // Work for this window (a split, a zoom, a move ...): a pane that a split started is noted as any pane that appears is, and the window does the rest.
            Outgoing::Reply(Reply::Arrange { ticket, what, new }) => {
                if let Some(info) = &new {
                    note_appeared(shared, info);
                }
                bring_news(shared, News::Arrange { ticket, what, new: new.map(Box::new) });
            }
            Outgoing::Reply(Reply::Named { pane, name }) => bring_news(shared, News::Named { pane, name }),
            Outgoing::Reply(Reply::Manager { pane, on }) => {
                {
                    let mut managers = lock(&shared.managers);
                    if on { managers.insert(pane) } else { managers.remove(&pane) };
                }
                // A manager has a feed to ask for, as of when it began to start others; one that is not any more has none to keep.
                if on {
                    ask_feed(shared, pane);
                } else {
                    lock(&shared.feeds).remove(&pane);
                }
                bring_news(shared, News::Manager { pane, on });
            }
            Outgoing::Reply(Reply::Feed { pane, events }) => {
                crate::manager::take_told(lock(&shared.feeds).entry(pane).or_default(), events, Instant::now());
                bring_news(shared, News::Feed(pane));
            }
            Outgoing::Reply(Reply::Gone { pane }) => {
                lock(&shared.parent_panes).retain(|&c, &mut p| c != pane && p != pane);
                lock(&shared.subagent_wakes).retain(|w| w.child_pane != pane && w.parent_pane != pane);
                lock(&shared.managers).remove(&pane);
                lock(&shared.wake_panes).remove(&pane);
                lock(&shared.feeds).remove(&pane);
                lock(&shared.shell_pids).remove(&pane);
                lock(&shared.closed_panes).remove(&pane);
                // What the server told of a pane's quiet minutes and of a file it shares with another pane is the pane's: a window that stays open for
                // weeks sees panes come and go, and the number of a pane that is gone is nobody's.
                lock(&shared.quiet_panes).remove(&pane);
                lock(&shared.same_file_panes).remove(&pane);
                crate::asked::clear_subagent_asks_for(pane);
                crate::asked::clear_refusal(pane);
                bring_news(shared, News::Gone(pane));
            }
            Outgoing::Reply(Reply::Parent { pane, parent }) => {
                let new_parent = parent.filter(|&p| p != pane);
                let left = {
                    let mut map = lock(&shared.parent_panes);
                    let before = map.get(&pane).copied();
                    match new_parent {
                        Some(p) => {
                            map.insert(pane, p);
                            // It got what it asked for after all: the note of an earlier refusal would be a stale one.
                            crate::asked::clear_refusal(p);
                        }
                        None => {
                            map.remove(&pane);
                        }
                    }
                    // The manager it was under, when it goes under another one.
                    before.filter(|&old| parent.is_some_and(|new| new != old))
                };
                if let Some(p) = new_parent
                    && !lock(&shared.feeds).contains_key(&p)
                {
                    ask_feed(shared, p);
                }
                // The server took the lines of the pane out of the ring of the manager it left (they would stand as the last word on a pane
                // that is another's now): what this window kept of them goes too.
                if let Some(old) = left
                    && let Some(lines) = lock(&shared.feeds).get_mut(&old)
                {
                    lines.retain(|told| told.event.pane != pane);
                }
                bring_news(shared, News::Parent(pane));
            }
            Outgoing::Reply(Reply::Refused { parent, message }) => {
                crate::asked::record_refusal(parent, &message);
                bring_news(shared, News::Refused(parent));
            }
            Outgoing::Reply(Reply::SubagentWake(wake)) => {
                if wake.child_pane != wake.parent_pane {
                    lock(&shared.parent_panes).insert(wake.child_pane, wake.parent_pane);
                }
                crate::asked::record_subagent_wake(&wake);
                {
                    let mut wakes = lock(&shared.subagent_wakes);
                    if wakes.len() >= 256 {
                        wakes.remove(0);
                    }
                    wakes.push(wake.clone());
                }
                if let Some(sink) = sink(wake.parent_pane) {
                    // What a person reads in the system's notification: the sentence of the Thread's own note (`reviewer needs you: Run the
                    // tests?`), with the agent's name over it, and not `Subagent pane 5 (reviewer) needs input`.
                    sink.proxy.send(Incoming::Notice(Notice {
                        title: Some(wake.child_name.clone().unwrap_or_else(|| "subagent".to_string())),
                        body: crate::manager::wake_text(&wake),
                    }));
                }
            }
            Outgoing::Reply(Reply::Runs(runs)) => bring_news(shared, News::Runs(runs)),
            Outgoing::Reply(Reply::Plugins { plugins }) => {
                *lock(&shared.plugin_list) = plugins.clone();
                bring_news(shared, News::Plugins(plugins));
            }
            Outgoing::Reply(Reply::PluginToast { plugin, level, title, sub, action }) => {
                bring_news(shared, News::PluginToast { plugin, level, title, sub, action });
            }
            Outgoing::Reply(Reply::PluginSurface { plugin, panel, news }) => {
                // Kept while nothing listens, as a tab group is (`news` says it again): the server says what every panel holds to a window that joins, at once.
                let news_guard = lock(&shared.news);
                if let Some(tx) = &*news_guard {
                    let _ = tx.unbounded_send(News::PluginSurface { plugin, panel, news });
                } else {
                    let mut kept = lock(&shared.plugin_surfaces);
                    if crate::tsp::panel::is_open(&news) {
                        kept.insert((plugin, panel), news);
                    } else {
                        kept.remove(&(plugin, panel));
                    }
                }
            }
            Outgoing::Reply(Reply::PluginFence { id, doc, error }) => bring_news(shared, News::PluginFence { id, doc, error }),
            Outgoing::Reply(Reply::PluginProgress { what, text, done, error }) => {
                bring_news(shared, News::PluginProgress { what, text, done, error });
            }
            Outgoing::Reply(Reply::PluginOpened { plugin, opener, path, doc, error }) => {
                bring_news(shared, News::PluginOpened { plugin, opener, path, doc, error })
            }
            Outgoing::Reply(Reply::PluginCompose { plugin, pane, text }) => bring_news(shared, News::PluginCompose { plugin, pane, text }),
            Outgoing::Reply(Reply::TurnHold { pane, hold }) => bring_news(shared, News::TurnHold { pane, hold }),
            Outgoing::Reply(Reply::Attached { others, away, away_for_ms }) => {
                bring_news(shared, News::Attached { others, away, away_for: away_for_ms.map(Duration::from_millis) });
            }
            Outgoing::Reply(Reply::Swap(news)) => heard_swap(shared, news),
            // The ground that the programs chose for, against the ground that this window sent with its palette: where they differ, the first key typed here takes the palette over (`Session::input`).
            Outgoing::Reply(Reply::ProgramsFor { dark }) => {
                let own = lock(&shared.palette).as_deref().and_then(wire::ground_is_dark);
                let other_ground = own.is_some_and(|own| own != dark);
                shared.other_ground.store(other_ground, Ordering::Release);
                bring_news(shared, News::ProgramsFor { dark, other_ground });
            }
            Outgoing::Reply(Reply::PluginPrompt { prompt, plugin, spec }) => bring_news(shared, News::PluginPrompt { prompt, plugin, spec }),
            Outgoing::Reply(Reply::PluginPromptClosed { prompt }) => bring_news(shared, News::PluginPromptClosed(prompt)),
            // The runs of the agents, as the server tells them whenever they change: kept for the cards of the agents, which are drawn again. The answer to a command that a window
            // gave (it names the run) is for that command alone: the news that the change brings follows it.
            Outgoing::Reply(Reply::Workflow { runs, id: None, .. }) => {
                *lock(&shared.workflows) = runs;
                bring_news(shared, News::Workflow);
            }
            Outgoing::Reply(Reply::Workflow { .. }) => {}
            Outgoing::Reply(Reply::Tape { pane, reach_ms, bursts, moment, said }) => bring_news(shared, News::Tape { pane, reach_ms, bursts, moment, said }),
            Outgoing::Reply(Reply::PluginPlace { plugin, place, chip }) => {
                // Kept while nothing listens, as the panels are: the server says what every place holds to a window that joins, at once.
                let news_guard = lock(&shared.news);
                if let Some(tx) = &*news_guard {
                    let _ = tx.unbounded_send(News::PluginPlace { plugin, place, chip });
                } else {
                    let mut kept = lock(&shared.plugin_places);
                    match chip {
                        Some(chip) => {
                            kept.insert((plugin, place), chip);
                        }
                        None => {
                            kept.remove(&(plugin, place));
                        }
                    }
                }
            }
            Outgoing::Reply(Reply::Elsewhere(list)) => {
                *lock(&shared.elsewhere) = list.clone();
                bring_news(shared, News::Elsewhere(list));
            }
            Outgoing::Reply(Reply::TabOpened {
                tab,
                name,
                panes,
                layout,
                ratio,
                focus,
            }) => {
                let item = News::TabOpened { tab, name, panes, layout, ratio, focus };
                let news_guard = lock(&shared.news);
                if let Some(tx) = &*news_guard {
                    let _ = tx.unbounded_send(item);
                } else {
                    let mut tabs = lock(&shared.tabs_opened);
                    tabs.retain(|old| !matches!(old, News::TabOpened { tab: old_tab, .. } if *old_tab == tab));
                    tabs.push(item);
                }
            }
            Outgoing::Reply(Reply::TabShown { tab, panes, .. }) => bring_news(shared, News::TabShown { tab, panes }),
            // `windows` and `dropped` are said to the command that asked: a window is told only what it is to show.
            Outgoing::Reply(Reply::Banner { pane, title, text, noted, .. }) => bring_news(shared, News::Banner { pane, title, text, noted }),
            // What was asked for on picking the conversation up again: the
            // panes that were started while it was down.
            // The answers to the question that only sees that the server is there (see `watch`) are not news.
            Outgoing::Reply(Reply::Panes(panes)) => {
                // The answer to a question that came after a message is what says that the server read it (`sends`).
                wire.answered();
                lock(&shared.feel.trip).answered(Instant::now());
                let wanted = shared.lists_wanted.try_update(Ordering::AcqRel, Ordering::Acquire, |left| left.checked_sub(1));
                for info in panes.into_iter().filter(|_| wanted.is_ok()) {
                    if let Some(parent) = info.parent.filter(|&p| p != info.id) {
                        lock(&shared.parent_panes).insert(info.id, parent);
                        if !lock(&shared.feeds).contains_key(&parent) {
                            ask_feed(shared, parent);
                        }
                    }
                    // Panes of a tab group are shown together as one tab (`News::TabOpened`).
                    if info.id >= wire::LAUNCHED_FROM && info.tab.is_none() {
                        bring_news(shared, News::Appeared(Box::new(info)));
                    }
                }
            }
            // The answer to a press of the Board's Bring back (`Session::bring_back`): the oldest press that waits is the one that was answered.
            Outgoing::Reply(Reply::Launched { .. }) => {
                lock(&shared.backs).pop_front();
            }
            // A server that holds a press for a place in a thread of its own tells it by the key of the press, whatever order the presses came in: it waits, was made, or was refused.
            Outgoing::Reply(Reply::Start { key, parent, what }) => held_back_news(shared, &key, parent, what),
            // What the server refused such a start with is for the row that asked, in the server's words. A plugin's error is its own, except
            // that `refused` is the word that the caps use too.
            Outgoing::Reply(Reply::Error { pane: None, message })
                if (!is_plugin_error(&message) || message.starts_with("refused:")) && presses_wait(shared) =>
            {
                let press = lock(&shared.backs).pop_front();
                if let Some((manager, id, _)) = press {
                    bring_news(shared, News::BackFailed { manager, id, message });
                }
            }
            // What went wrong with a plugin's command is for the window to word: it names whose it is.
            Outgoing::Reply(Reply::Error { message, .. }) if is_plugin_error(&message) => {
                bring_news(shared, News::PluginProblem(message))
            }
            Outgoing::Reply(Reply::Error {
                pane: Some(pane),
                message,
            }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Problem(message));
                }
            }
            Outgoing::Reply(_) => {}
        }
    }
    // The line is over: what was written whole and was not answered is told as unsure, and the messages that the writer was given and cannot write are told as not sent.
    wire.end();
}

/// What became of a message that the window gave to the line: said once for each, and never said again (`Writer`, `Wire`).
#[path = "session_sends.rs"]
mod sends;
pub(crate) use sends::{Attempt, Outcome};

/// The ledger of the messages that the window follows: what each says of a write that fails, a line that ends and a server that answers.
#[cfg(test)]
#[path = "session_sends_tests.rs"]
mod sends_tests;

/// What the window is told of a message that it gave to the line, over the real session and a far end that a test writes.
#[cfg(test)]
#[path = "session_sends_wire_tests.rs"]
mod sends_wire_tests;

/// The sessions of this process as the rows of the Diagnostics page, and what the stream of events is told of them (`links_now`).
#[path = "session_standing.rs"]
mod standing;

/// The end of a server that was asked to end and did not, by the signals of the system (`Session::shutdown_and_wait`).
#[path = "session_end_server.rs"]
mod end_server;

pub(crate) use standing::links_now;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use standing::{stand_in_condition, stand_in_session, was_asked_to_reconnect};

/// What the end of a test does to the session that it made (`ends_with_the_test`).
#[cfg(test)]
#[path = "session_ends_tests.rs"]
mod ends_tests;

/// How long a greeting is waited for on each road (`greeting_wait`).
#[cfg(test)]
#[path = "session_greeting_tests.rs"]
mod greeting_tests;

/// What the reader of the line does while a pane holds more chat text than the window has applied (`Proxy::wait_for_room`).
#[cfg(test)]
#[path = "session_back_pressure_tests.rs"]
mod back_pressure_tests;

/// What the sink says of the blocks of the terminal it feeds (`Sink::found`).
#[cfg(test)]
#[path = "session_found_tests.rs"]
mod found_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::wire::pane_info_for_test;
    use crate::theme::{Appearance, Theme};
    use crate::wire::Incoming as ToServer;
    use alacritty_terminal::term::Config;
    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use std::sync::atomic::AtomicUsize;

    /// What the fake server hears: one at a time, and looked at at once.
    #[derive(Debug, PartialEq)]
    #[allow(clippy::large_enum_variant)]
    enum Heard {
        Hello(usize),
        Request(usize, Request),
        Input(usize, u32, Vec<u8>),
    }

    /// A server that does nothing but listen. Every connection to it is
    /// numbered, greeted with the server's id, and reported to the test.
    struct Fake {
        connect: Connector,
        heard: mpsc::Receiver<Heard>,
        id: Arc<AtomicU64>,
        up: Arc<AtomicBool>,
        /// The server's ends of the connections, to hang up on a window.
        ends: Arc<Mutex<Vec<UnixStream>>>,
        /// The panes it says it runs, in the welcome and in the list.
        panes: Arc<Mutex<Vec<PaneInfo>>>,
        /// It hears, and answers nothing: a connection that the network broke without a word.
        silent: Arc<AtomicBool>,
        /// How many milliseconds it takes to answer the list of its panes (the question that measures a link): a road that is long.
        delay: Arc<AtomicU64>,
        /// It says in its welcome that it gives chats keys, as a server of this build does; a test that clears it has the
        /// welcome of an older one.
        tokens: Arc<AtomicBool>,
        /// It says in its welcome that it hosts plugins, as a server of this build does; a test that clears it has the welcome
        /// of an older one.
        plugins: Arc<AtomicBool>,
        /// It says in its welcome that it reads the requests of managers, as a server of this build does; a test that clears it has the
        /// welcome of an older one, which hangs up on a request it cannot read.
        manager: Arc<AtomicBool>,
        /// It says in its welcome that it reads `Request::Park`, as a server of this build does; a test that clears it has the welcome of an
        /// older one, which hangs up on a request it cannot read.
        park: Arc<AtomicBool>,
    }

    fn fake(id: u64) -> Fake {
        let (heard_tx, heard) = mpsc::channel();
        let id = Arc::new(AtomicU64::new(id));
        let up = Arc::new(AtomicBool::new(true));
        let ends: Arc<Mutex<Vec<UnixStream>>> = Arc::default();
        let panes: Arc<Mutex<Vec<PaneInfo>>> = Arc::default();
        let silent = Arc::new(AtomicBool::new(false));
        let delay = Arc::new(AtomicU64::new(0));
        let tokens = Arc::new(AtomicBool::new(true));
        // A fake says nothing of plugins until a test says it hosts them: the requests that the older tests count stay as they were.
        let plugins = Arc::new(AtomicBool::new(false));
        let manager = Arc::new(AtomicBool::new(true));
        let park = Arc::new(AtomicBool::new(true));
        let count = Arc::new(AtomicUsize::new(0));
        let connect: Connector = {
            let (id, up, ends, panes, silent) = (id.clone(), up.clone(), ends.clone(), panes.clone(), silent.clone());
            let (tokens, plugins, manager, park, delay) = (tokens.clone(), plugins.clone(), manager.clone(), park.clone(), delay.clone());
            Arc::new(move || {
                if !up.load(Ordering::SeqCst) {
                    return Err(std::io::ErrorKind::ConnectionRefused.into());
                }
                let (window, server) = UnixStream::pair()?;
                let number = count.fetch_add(1, Ordering::SeqCst);
                lock(&ends).push(server.try_clone()?);
                let heard = heard_tx.clone();
                let id = id.load(Ordering::SeqCst);
                let (panes, silent, tokens, plugins, manager, park) = (panes.clone(), silent.clone(), tokens.clone(), plugins.clone(), manager.clone(), park.clone());
                let delay = delay.clone();
                std::thread::spawn(move || {
                    let mut write = server.try_clone().unwrap();
                    let mut read = BufReader::new(server);
                    if wire::read_raw(&mut read).is_err() {
                        return;
                    }
                    let _ = heard.send(Heard::Hello(number));
                    let welcome = Reply::Welcome {
                        version: wire::VERSION,
                        server_id: id,
                        pid: 1,
                        panes: lock(&panes).clone(),
                        chat_tokens: tokens.load(Ordering::SeqCst),
                        parent_panes: Vec::new(),
                        plugins: plugins.load(Ordering::SeqCst),
                        manager: manager.load(Ordering::SeqCst),
                        wake: None,
                        park: park.load(Ordering::SeqCst),
                        // A fake says nothing of turning into another build in place (`upgrade`): the window says that it wants to hear of it to a server that does, and the requests that these tests count stay as they were.
                        reads: if park.load(Ordering::SeqCst) { wire::reads().into_iter().filter(|word| word != wire::READS_UPGRADE).collect() } else { Vec::new() },
                        build: None,
                    };
                    let _ = write.write_all(&wire::control(&welcome));
                    while let Ok(raw) = wire::read_raw(&mut read) {
                        match raw.into_incoming() {
                            Ok(ToServer::Request(request)) => {
                                if matches!(request, Request::List) && !silent.load(Ordering::SeqCst) {
                                    std::thread::sleep(Duration::from_millis(delay.load(Ordering::SeqCst)));
                                    let list = Reply::Panes(lock(&panes).clone());
                                    let _ = write.write_all(&wire::control(&list));
                                }
                                let _ = heard.send(Heard::Request(number, request));
                            }
                            Ok(ToServer::Input { pane, data }) => {
                                let _ = heard.send(Heard::Input(number, pane, data));
                            }
                            Err(_) => break,
                        }
                    }
                });
                Ok(window)
            })
        };
        Fake { connect, heard, id, up, ends, panes, silent, delay, tokens, plugins, manager, park }
    }

    fn info(id: u32, name: Option<&str>) -> PaneInfo {
        PaneInfo { name: name.map(str::to_string), ..pane_info_for_test(id) }
    }

    /// The news that has arrived, once it has had a moment to.
    fn news_within(news: &mut UnboundedReceiver<News>, count: usize) -> Vec<News> {
        let mut out = Vec::new();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while out.len() < count && Instant::now() < until {
            match news.try_recv() {
                Ok(item) => out.push(item),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        out
    }

    impl Fake {
        fn session(&self, give_up: Duration) -> Session {
            let reach = Reach {
                existing: self.connect.clone(),
                start: self.connect.clone(),
                give_up,
                greeting: GREETING,
                pace: Pace::Near,
                host: String::new(),
            };
            Session::over((self.connect)().unwrap(), true, Some(reach)).unwrap()
        }

        /// A session on a computer across the network, that asks after it when it has been quiet for `quiet` (and waits twice for `answer`: both
        /// are stretched by the slack, as the windows that wait them out are). The
        /// time that a server on this Mac would be looked for is short, to show that this one is not given up on.
        fn far_session(&self, quiet: Duration, answer: Duration) -> Session {
            let reach = Reach {
                existing: self.connect.clone(),
                start: self.connect.clone(),
                give_up: Duration::from_millis(300),
                greeting: GREETING,
                pace: Pace::Far { quiet: crate::testkit::slack_for(quiet), answer: crate::testkit::slack_for(answer) },
                host: "me@box".into(),
            };
            Session::over((self.connect)().unwrap(), true, Some(reach)).unwrap()
        }

        /// Everything heard so far, once it has had a moment to arrive: the moment is stretched by the slack, as a loaded machine needs more of it.
        fn heard_within(&self, wait: Duration) -> Vec<Heard> {
            let mut out = Vec::new();
            let until = Instant::now() + crate::testkit::slack_for(wait);
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match self.heard.recv_timeout(left) {
                    Ok(heard) => out.push(heard),
                    Err(_) => break,
                }
            }
            out
        }

        /// Waits for `count` items from the server's side of the connection, plus any more already queued.
        fn heard_count(&self, count: usize) -> Vec<Heard> {
            let mut out = Vec::with_capacity(count);
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
            while out.len() < count {
                let Some(left) = until.checked_duration_since(Instant::now()) else {
                    break;
                };
                match self.heard.recv_timeout(left) {
                    Ok(heard) => out.push(heard),
                    Err(_) => break,
                }
            }
            while let Ok(heard) = self.heard.try_recv() {
                out.push(heard);
            }
            out
        }

        /// Something the server tells the window, of its own accord.
        fn say(&self, reply: &Reply) {
            let mut end = lock(&self.ends).last().unwrap().try_clone().unwrap();
            end.write_all(&wire::control(reply)).unwrap();
        }

        /// The server hangs up on every window, as it does on one that
        /// stopped listening.
        fn hang_up(&self) {
            for end in lock(&self.ends).drain(..) {
                let _ = end.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    fn sink(session: &Session, pane: u32) -> UnboundedReceiver<Incoming> {
        looked_at(session, pane).1
    }

    /// The same, with the sink that the pane's output is fed into.
    fn looked_at(session: &Session, pane: u32) -> (Arc<Sink>, UnboundedReceiver<Incoming>) {
        let (tx, rx) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Term::new(
            Config::default(),
            &GridSize { cols: 80, rows: 24 },
            proxy.clone(),
        );
        let sink = Sink::new(Arc::new(FairMutex::new(term)), proxy);
        session.register(pane, sink.clone());
        (sink, rx)
    }

    /// The next thing a pane was told that is about the connection.
    fn next(rx: &mut UnboundedReceiver<Incoming>) -> Option<&'static str> {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while Instant::now() < until {
            match rx.try_recv() {
                Ok(Incoming::Reconnecting) => return Some("reconnecting"),
                Ok(Incoming::Reconnected) => return Some("reconnected"),
                Ok(Incoming::Lost) => return Some("lost"),
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        None
    }

    fn attach(pane: u32) -> Request {
        Request::Attach { pane, cols: 0, rows: 0, cell_w: 0, cell_h: 0 }
    }

    fn spawn(pane: u32) -> Spawn {
        Spawn {
            pane,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: None,
            input: None,
            scrollback: 100,
            history_at_once: true,
            shell_integration: true,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: None,
        }
    }

    #[test]
    fn panes_started_from_outside_are_news_and_have_numbers_of_their_own() {
        let server = fake(7);
        lock(&server.panes).extend([info(2, None), info(wire::LAUNCHED_FROM + 5, Some("ext"))]);
        let session = server.session(Duration::from_secs(2));
        // The window counts on from its own panes, not from the launched ones.
        assert_eq!(session.new_pane_id(), 3);
        assert_eq!(session.panes().len(), 2);

        let mut news = session.news();
        server.say(&Reply::Appeared(info(wire::LAUNCHED_FROM + 6, Some("builder"))));
        server.say(&Reply::Named { pane: 2, name: Some("x".into()) });
        server.say(&Reply::Gone { pane: 2 });
        assert_eq!(
            news_within(&mut news, 3),
            vec![
                News::Appeared(Box::new(info(wire::LAUNCHED_FROM + 6, Some("builder")))),
                News::Named { pane: 2, name: Some("x".into()) },
                News::Gone(2),
            ]
        );
    }

    #[test]
    fn a_tab_that_a_program_asked_the_windows_to_look_at_is_news_with_the_panes_that_it_has() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        server.say(&Reply::TabShown { tab: 4, panes: vec![wire::LAUNCHED_FROM + 1, wire::LAUNCHED_FROM + 2], windows: 0 });
        assert_eq!(news_within(&mut news, 1), vec![News::TabShown { tab: 4, panes: vec![wire::LAUNCHED_FROM + 1, wire::LAUNCHED_FROM + 2] }]);
    }

    #[test]
    fn what_was_started_while_the_conversation_was_down_is_found_when_it_is_back() {
        let server = fake(7);
        lock(&server.panes).push(info(2, None));
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        // Listening before the cut, or what is said about it may be missed.
        let mut pane = sink(&session, 2);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        // Meanwhile: one pane was started from outside, and the window's own
        // is not news.
        lock(&server.panes).push(info(wire::LAUNCHED_FROM, Some("late")));
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(
            news_within(&mut news, 1),
            vec![News::Appeared(Box::new(info(wire::LAUNCHED_FROM, Some("late"))))]
        );
        assert!(news_within(&mut news, 1).is_empty());
    }

    #[test]
    fn a_cut_connection_to_the_same_server_is_mended() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 3);
        let theme = Theme::new(Appearance::Dark);
        session.set_palette(&theme.term);
        let first = server.heard_within(Duration::from_millis(200));
        assert_eq!(first[0], Heard::Hello(0));
        assert!(matches!(first[1], Heard::Request(0, Request::Palette { .. })));

        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(session.server_id(), 7);

        // The new connection says hello, repeats the colours, and asks for the
        // screen it had.
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(heard[0], Heard::Hello(1), "{heard:?}");
        assert!(matches!(heard[1], Heard::Request(1, Request::Palette { .. })), "{heard:?}");
        assert_eq!(heard[2], Heard::Request(1, attach(3)), "{heard:?}");
        // And what panes there are now, for the ones nobody here started.
        assert_eq!(heard[3], Heard::Request(1, Request::List), "{heard:?}");
        assert_eq!(heard.len(), 4, "{heard:?}");

        // And what is typed now arrives.
        session.input(3, b"ls\r");
        assert_eq!(
            server.heard_within(Duration::from_millis(300)),
            vec![Heard::Input(1, 3, b"ls\r".to_vec())]
        );
    }

    #[test]
    fn what_was_asked_while_it_was_down_is_said_when_it_is_back() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(5));
        let mut old = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut old), Some("reconnecting"));

        // A pane is started, one is closed; typing and sizes are no use to
        // anyone later and are not kept.
        let mut young = sink(&session, 9);
        session.spawn(spawn(9));
        session.input(3, b"rm -rf nothing");
        session.request(&Request::Resize { pane: 3, cols: 90, rows: 30, cell_w: 8, cell_h: 16 });
        session.request(&Request::Close { pane: 4 });
        server.up.store(true, Ordering::SeqCst);

        assert_eq!(next(&mut old), Some("reconnected"));
        assert_eq!(next(&mut young), Some("reconnected"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(
            heard,
            vec![
                Heard::Hello(1),
                Heard::Request(1, Request::Spawn(spawn(9))),
                Heard::Request(1, Request::Close { pane: 4 }),
                // Only the pane that existed before asks for its screen.
                Heard::Request(1, attach(3)),
                Heard::Request(1, Request::List),
            ]
        );
    }

    #[test]
    fn a_different_server_means_the_old_panes_are_gone() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(5));
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        session.spawn(spawn(5));
        server.id.store(8, Ordering::SeqCst);
        server.up.store(true, Ordering::SeqCst);

        assert_eq!(next(&mut pane), Some("lost"));
        assert_eq!(session.server_id(), 8);
        let heard = server.heard_within(Duration::from_millis(300));
        // The pane that was being started is started; nothing asks for a
        // screen of a server that has none.
        assert_eq!(
            heard,
            vec![Heard::Hello(1), Heard::Request(1, Request::Spawn(spawn(5)))]
        );
    }

    #[test]
    fn a_server_that_is_gone_is_given_up_on_and_a_new_pane_starts_another() {
        let server = fake(7);
        let session = server.session(Duration::from_millis(300));
        let mut pane = sink(&session, 3);
        assert_eq!(server.heard_count(1), vec![Heard::Hello(0)]);

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("lost"));

        // Typing into a pane of the lost server goes nowhere, quietly.
        session.input(3, b"hello");
        // The user asks for a new pane: a server is started for it.
        server.id.store(9, Ordering::SeqCst);
        server.up.store(true, Ordering::SeqCst);
        session.spawn(spawn(4));
        assert_eq!(session.server_id(), 9);
        let heard = server.heard_count(2);
        assert_eq!(
            heard,
            vec![Heard::Hello(1), Heard::Request(1, Request::Spawn(spawn(4)))]
        );
        // The conversation is a live one again.
        session.input(4, b"x");
        assert_eq!(
            server.heard_count(1),
            vec![Heard::Input(1, 4, b"x".to_vec())]
        );
    }

    #[test]
    fn a_server_that_hangs_up_is_called_back() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.hang_up();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(heard[0], Heard::Hello(1), "{heard:?}");
        assert_eq!(heard[1], Heard::Request(1, attach(3)), "{heard:?}");
    }

    #[test]
    fn a_window_with_a_server_of_its_own_has_nothing_to_look_for() {
        let server = fake(7);
        let session = Session::over((server.connect)().unwrap(), false, None).unwrap();
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));
        session.sever();
        assert_eq!(next(&mut pane), Some("lost"));
        // And nobody was called.
        assert!(server.heard_within(Duration::from_millis(200)).is_empty());
    }

    #[test]
    fn a_server_that_never_answers_does_not_hold_up_the_window() {
        // Connects, and then says nothing at all. What `greet` does is to give up after the wait it is given, so the test gives it a short one:
        // the 3 s of a standalone server (and the other two waits) are pinned by value in `session_greeting_tests`, and with `GREETING` here the
        // test took 3 s and was red for a process that was not run for 5 s or more (16 of 24 held 5 s at moments over its time).
        let wait = Duration::from_millis(300);
        let (window, silent) = UnixStream::pair().unwrap();
        let started = Instant::now();
        let outcome = std::thread::spawn(move || {
            let _keep = silent;
            greet(window, wait).map(|_| ())
        })
        .join()
        .unwrap();
        assert!(outcome.is_err());
        // A wall-clock bound by nature (a read that waits uses no CPU to count), kept as it was: it is twenty times the wait, and a process
        // that is not run for up to 5 s, at any moment of the test, still ends within it.
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(6)));
    }

    #[test]
    fn a_synchronized_update_that_never_ends_is_drawn_when_its_time_is_up() {
        use alacritty_terminal::index::{Column, Line};
        let (tx, mut rx) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Term::new(Config::default(), &GridSize { cols: 20, rows: 4 }, proxy.clone());
        let term = Arc::new(FairMutex::new(term));
        let sink = Sink::new(term.clone(), proxy);
        let first_row = || {
            let term = term.lock();
            (0..20).map(|column| term.grid()[Line(0)][Column(column)].c).collect::<String>().trim().to_string()
        };

        // A program begins an update and the end never comes (it died, or it was cut off): nothing shows.
        sink.feed(b"\x1b[?2026hheld");
        assert_eq!(first_row(), "");
        // The window is told when to look again, and looking before then changes nothing.
        let until = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|told| if let Incoming::SyncUntil(until) = told { Some(until) } else { None })
            .expect("the window is told when the update is to be cut short");
        sink.expire_sync();
        assert_eq!(first_row(), "");
        // At its time it is drawn, and what follows is drawn as it comes.
        std::thread::sleep(until.saturating_duration_since(Instant::now()) + Duration::from_millis(30));
        sink.expire_sync();
        assert_eq!(first_row(), "held");
        sink.feed(b" on");
        assert_eq!(first_row(), "held on");
    }

    /// How the conversation stood, as it was published, in order.
    fn links(news: &mut UnboundedReceiver<News>) -> Vec<Condition> {
        std::iter::from_fn(|| news.try_recv().ok())
            .filter_map(|item| match item {
                News::Link(condition) => Some(condition),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_pauses_before_a_far_server_is_tried_again_grow_to_half_a_minute() {
        let seconds = |tries, jitter| pause_before(tries, jitter).as_secs_f64();
        let steps: Vec<f64> = (1..=9).map(|tries| seconds(tries, 0.0)).collect();
        assert_eq!(steps, [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 30.0, 30.0, 30.0]);
        // The jitter only takes time off, a quarter at most, and 30 s stays the longest.
        assert_eq!(seconds(4, 1.0), 3.0);
        assert_eq!(seconds(4, 7.0), 3.0);
        assert_eq!(seconds(4, -1.0), 4.0);
        assert!((0..40).all(|tries| pause_before(tries, 0.0) <= PAUSE_LONGEST));
        assert!((0..40).all(|tries| pause_before(tries, 1.0) >= pause_before(tries, 0.0).mul_f64(0.75)));
        assert!((0..200).map(|_| jitter()).all(|jitter| (0.0..1.0).contains(&jitter)));
    }

    #[test]
    fn a_stretch_that_the_wall_clock_has_and_the_steady_one_has_not_is_a_sleep() {
        let second = Duration::from_secs(1);
        assert!(!slept(second, second));
        assert!(!slept(second * 2, second));
        assert!(!slept(Duration::ZERO, second));
        assert!(slept(Duration::from_secs(3600), second));
        assert!(slept(second * 7, second));
    }

    #[test]
    fn a_far_server_is_looked_for_until_it_is_back_and_typing_is_refused_meanwhile() {
        let server = fake(7);
        let session = server.far_session(Duration::from_secs(60), Duration::from_secs(60));
        let mut news = session.news();
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));
        assert!(session.input(3, b"a"));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        // What is typed now goes nowhere, and the pane can say so, for it is told.
        assert!(!session.input(3, b"rm -rf nothing\r"));
        // Longer than a server on this Mac is looked for (300 ms here): it is not given up on.
        std::thread::sleep(Duration::from_millis(1500));
        assert!(matches!(session.condition(), Condition::Mending { tries } if tries >= 2), "{:?}", session.condition());

        server.up.store(true, Ordering::SeqCst);
        session.reconnect_now();
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(session.condition(), Condition::Up);
        assert!(session.input(3, b"ls\r"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert!(!heard.iter().any(|item| matches!(item, Heard::Input(_, _, data) if data.starts_with(b"rm"))), "{heard:?}");
        assert!(heard.contains(&Heard::Request(1, attach(3))), "{heard:?}");

        let seen = links(&mut news);
        assert_eq!(seen.first(), Some(&Condition::Mending { tries: 1 }), "{seen:?}");
        assert_eq!(seen.last(), Some(&Condition::Up), "{seen:?}");
        assert!(seen.iter().all(|link| !matches!(link, Condition::Stuck { .. })), "{seen:?}");
    }

    #[test]
    fn what_no_waiting_mends_is_said_once_and_not_tried_again_until_asked() {
        let server = fake(7);
        let tries = Arc::new(AtomicUsize::new(0));
        let mended = Arc::new(AtomicBool::new(false));
        let connect: Connector = {
            let (tries, mended, real) = (tries.clone(), mended.clone(), server.connect.clone());
            Arc::new(move || {
                tries.fetch_add(1, Ordering::SeqCst);
                if mended.load(Ordering::SeqCst) {
                    real()
                } else {
                    Err(std::io::Error::other("me@box: Permission denied (publickey)."))
                }
            })
        };
        let reach = Reach {
            existing: connect.clone(),
            start: connect,
            give_up: GIVE_UP,
            greeting: GREETING,
            pace: Pace::FAR,
            host: "me@box".into(),
        };
        let session = Session::over((server.connect)().unwrap(), true, Some(reach)).unwrap();
        let mut news = session.news();
        let mut pane = sink(&session, 3);

        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        std::thread::sleep(Duration::from_millis(1500));
        // Once, and not again and again.
        assert_eq!(tries.load(Ordering::SeqCst), 1);
        let Condition::Stuck { short, said } = session.condition() else {
            panic!("{:?}", session.condition());
        };
        assert_eq!(short, "needs a login");
        assert!(said.contains("ssh-copy-id") && said.contains("me@box"), "{said}");
        assert!(!session.input(3, b"x"));

        // A person asks for another try: it is made, at once, and is refused again.
        session.reconnect_now();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(tries.load(Ordering::SeqCst), 2);
        assert!(matches!(session.condition(), Condition::Stuck { .. }));

        // And then it is mended.
        mended.store(true, Ordering::SeqCst);
        session.reconnect_now();
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(session.condition(), Condition::Up);
        let seen = links(&mut news);
        assert_eq!(seen.last(), Some(&Condition::Up), "{seen:?}");
        assert_eq!(seen.iter().filter(|link| matches!(link, Condition::Stuck { .. })).count(), 2, "{seen:?}");
    }

    #[test]
    fn a_window_that_is_let_go_of_stops_waiting_for_a_person() {
        let server = fake(7);
        let connect: Connector = Arc::new(|| Err(std::io::Error::other("Permission denied (publickey).")));
        let reach = Reach {
            existing: connect.clone(),
            start: connect,
            give_up: GIVE_UP,
            greeting: GREETING,
            pace: Pace::FAR,
            host: "box".into(),
        };
        let session = Session::over((server.connect)().unwrap(), true, Some(reach)).unwrap();
        let mut pane = sink(&session, 3);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        std::thread::sleep(Duration::from_millis(300));
        assert!(matches!(session.condition(), Condition::Stuck { .. }));
        session.close();
        // The thread that was waiting ends, and tells its panes so.
        assert_eq!(next(&mut pane), Some("lost"));
    }

    /// Everything that holds a session's state: the handles, and each thread that works for it.
    fn holders(session: &Session) -> usize {
        Arc::strong_count(&session.shared)
    }

    /// Waits for the threads of a closed session to end: what is left is then the handles that are kept.
    fn ended_within(session: &Session, handles: usize, wait: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(wait);
        while holders(session) > handles && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        holders(session) <= handles
    }

    #[test]
    fn a_session_made_for_a_computer_that_was_let_go_of_meanwhile_is_closed_when_it_is_dropped() {
        let server = fake(7);
        // One that is only dropped runs on, with the threads that read and that watch, for as long as the process lives: this is
        // what a window left behind each time it let go of a computer that it was still reaching.
        let dropped = server.far_session(Duration::from_millis(200), Duration::from_millis(300));
        let seen = dropped.clone();
        drop(dropped);
        assert!(!ended_within(&seen, 1, Duration::from_millis(600)), "a dropped session ends on its own: {} holders", holders(&seen));
        seen.close();
        assert!(ended_within(&seen, 1, Duration::from_secs(5)), "{} holders after close", holders(&seen));

        // One that nobody took is closed by the drop, and its threads end.
        let held = Held::new(server.far_session(Duration::from_millis(200), Duration::from_millis(300)));
        let seen = held.0.clone().expect("a held session");
        assert!(holders(&seen) > 1);
        drop(held);
        assert!(ended_within(&seen, 1, Duration::from_secs(5)), "{} holders after the drop", holders(&seen));

        // One that was taken is the taker's, and goes on.
        let taken = Held::new(server.far_session(Duration::from_millis(200), Duration::from_millis(300))).take();
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(taken.condition(), Condition::Up);
        assert!(holders(&taken) > 1, "a session that was taken was closed");
        taken.close();
        assert!(ended_within(&taken, 1, Duration::from_secs(5)));
    }

    #[test]
    fn one_missed_heartbeat_is_confirmed_and_a_second_silent_interval_cuts_the_link() {
        let Pace::Far { quiet, answer } = Pace::FAR else { unreachable!() };
        let mut pulse = Pulse::now();
        let asked = pulse.heard + quiet;
        assert_eq!(pulse.beat(asked, quiet, answer), Beat::Ask);
        assert_eq!(pulse.beat(asked + answer, quiet, answer), Beat::Confirm);
        assert_eq!(pulse.beat(asked + answer + answer / 2, quiet, answer), Beat::Wait);
        assert_eq!(pulse.beat(asked + answer * 2, quiet, answer), Beat::Cut);
    }

    #[test]
    fn traffic_after_a_missed_heartbeat_restores_the_same_session_but_eof_does_not_wait() {
        let server = fake(7);
        server.silent.store(true, Ordering::SeqCst);
        let session = server.far_session(Duration::from_millis(500), Duration::from_secs(1));
        let mut pane = sink(&session, 3);
        let mut news = session.news();
        let mut probes = 0;
        while probes < 2 {
            match server.heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).unwrap() {
                Heard::Hello(0) => {}
                Heard::Request(0, Request::List) => probes += 1,
                other => panic!("unexpected traffic: {other:?}"),
            }
        }
        assert!(lock(&session.shared.pulse).missed);
        server.say(&Reply::Panes(Vec::new()));
        assert_eq!(news_within(&mut news, 2), vec![News::Quiet(true), News::Quiet(false)]);
        assert!(!lock(&session.shared.pulse).missed);
        assert_eq!(session.condition(), Condition::Up);
        server.hang_up();
        assert_eq!(server.heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(1))).unwrap(), Heard::Hello(1));
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
    }

    #[test]
    fn a_far_server_that_answers_is_left_alone_and_one_that_does_not_is_cut_and_looked_for_again() {
        let server = fake(7);
        lock(&server.panes).push(info(wire::LAUNCHED_FROM, Some("ext")));
        let session = server.far_session(Duration::from_millis(200), Duration::from_millis(300));
        let mut news = session.news();
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        // Asked after when it has been quiet, and as long as it answers, nothing is done about it.
        let heard = server.heard_within(Duration::from_millis(1000));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        assert!(!heard.iter().any(|item| matches!(item, Heard::Hello(_))), "{heard:?}");
        // What it answers is no news: that pane was there from the start.
        assert!(std::iter::from_fn(|| news.try_recv().ok()).next().is_none());

        // Then the network breaks without a word.
        server.silent.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert!(server.heard_within(Duration::from_millis(100)).contains(&Heard::Hello(1)));
    }

    // ---- who may say a conversation (see `chat::Token`) ------------------------------------------------------------

    const KEY: &str = "00112233445566778899aabbccddeeff";
    const OTHER_KEY: &str = "ffeeddccbbaa99887766554433221100";
    const HELLO: &str = r#"{"t":"hello","who":"Claude","cwd":"~","ready":true}"#;

    /// What a program prints to say a conversation: the command, with `rest` after its code.
    fn printed(rest: &str) -> Vec<u8> {
        format!("\x1b]7700;{rest}\x07").into_bytes()
    }

    /// What the server says to a window of a pane's program, with the key of the pane when it has one.
    fn info_with(pane: u32, key: Option<&str>) -> Reply {
        Reply::Info {
            pane,
            process: "cursio".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: key.and_then(chat::Token::parse),
            pid: None,
            parent: None,
            quiet: None,
            same_file: None,
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        }
    }

    /// Waits for the news of the program in the pane: the key of the pane comes with it, and is held by then.
    fn until_told(rx: &mut UnboundedReceiver<Incoming>) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until {
            match rx.try_recv() {
                Ok(Incoming::Info { .. }) => return,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("the pane was told nothing of its program");
    }

    /// Waits for the next number of the program in front that the pane was told (`Incoming::Front`).
    fn until_front(rx: &mut UnboundedReceiver<Incoming>) -> u32 {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until {
            match rx.try_recv() {
                Ok(Incoming::Front(run)) => return run,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("the pane was told no number of the program in front");
    }

    /// What was passed on to the window so far, from what a pane printed: the conversations it heard, and the words that the pane
    /// was told. (Both are sent while the output is fed: no waiting.)
    fn passed_on(rx: &mut UnboundedReceiver<Incoming>) -> (Vec<String>, Vec<String>) {
        let (mut chats, mut words) = (Vec::new(), Vec::new());
        while let Ok(incoming) = rx.try_recv() {
            match incoming {
                Incoming::Chat(json) => chats.push(json),
                Incoming::Problem(text) => words.push(text),
                _ => {}
            }
        }
        (chats, words)
    }

    #[test]
    fn a_pane_hears_a_conversation_only_with_the_key_that_its_server_gave_it() {
        let server = fake(4);
        let session = server.session(Duration::from_secs(2));
        let (first, mut first_rx) = looked_at(&session, 1);
        let (second, mut second_rx) = looked_at(&session, 2);
        // A pane that was told no key (a plain one) never hears a conversation, whatever it prints: none, a key, the key that
        // another pane will have, the old word.
        for rest in [HELLO.to_string(), format!("{KEY};{HELLO}"), format!("{OTHER_KEY};{HELLO}"), format!(";{HELLO}"), format!("1;{HELLO}")] {
            first.feed(&printed(&rest));
        }
        assert_eq!(passed_on(&mut first_rx), (vec![], vec![]), "a pane with no key is no chat, and says nothing of it");

        // The server tells the key of each chat pane, over its connection, and they are not the same.
        server.say(&info_with(1, Some(KEY)));
        server.say(&info_with(2, Some(OTHER_KEY)));
        until_told(&mut first_rx);
        until_told(&mut second_rx);
        // Heard: the frame with the key of the pane, and what is in it, whole.
        first.feed(&printed(&format!("{KEY};{HELLO}")));
        second.feed(&printed(&format!("{OTHER_KEY};{HELLO}")));
        assert_eq!(passed_on(&mut first_rx), (vec![HELLO.to_string()], vec![]));
        assert_eq!(passed_on(&mut second_rx), (vec![HELLO.to_string()], vec![]));
        // Not heard: no key, a made-up one, one that is a part of the key or goes on after it, the key in other letters, the
        // old word, and the key of the other pane. Not on one pane, and not on the other.
        let shorter = &KEY[..31];
        let forged = [
            HELLO.to_string(),
            format!(";{HELLO}"),
            format!("1;{HELLO}"),
            format!("{shorter};{HELLO}"),
            format!("{KEY}0;{HELLO}"),
            format!("{};{HELLO}", KEY.to_uppercase()),
            format!("0123456789abcdef0123456789abcdef;{HELLO}"),
            KEY.to_string(),
        ];
        for rest in forged.iter().chain([&format!("{OTHER_KEY};{HELLO}")]) {
            first.feed(&printed(rest));
        }
        for rest in forged.iter().chain([&format!("{KEY};{HELLO}")]) {
            second.feed(&printed(rest));
        }
        assert_eq!(passed_on(&mut first_rx), (vec![], vec![]));
        assert_eq!(passed_on(&mut second_rx), (vec![], vec![]));
        // A frame that comes in pieces is heard when it is whole, once.
        let whole = printed(&format!("{KEY};{HELLO}"));
        for piece in whole.chunks(7) {
            first.feed(piece);
        }
        assert_eq!(passed_on(&mut first_rx), (vec![HELLO.to_string()], vec![]));
        // What a server says that is no key does not give one: the old word is a key on no path.
        let (third, mut third_rx) = looked_at(&session, 3);
        server.say(&Reply::Info {
            pane: 3,
            process: "x".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: serde_json::from_str("\"1\"").ok(),
            pid: None,
            parent: None,
            quiet: None,
            same_file: None,
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        });
        until_told(&mut third_rx);
        third.feed(&printed(&format!("1;{HELLO}")));
        assert_eq!(passed_on(&mut third_rx), (vec![], vec![]));
    }

    #[test]
    fn attaching_after_the_link_missed_over_closes_only_the_previously_keyed_sink() {
        let server = fake(53);
        let session = server.session(Duration::from_secs(2));
        let (sink, mut rx) = looked_at(&session, 5);
        server.say(&info_with(5, None));
        until_told(&mut rx);
        assert!(passed_on(&mut rx).0.is_empty());
        server.say(&info_with(5, Some(KEY)));
        until_told(&mut rx);
        sink.feed(&printed(&format!("{KEY};{HELLO}")));
        assert_eq!(passed_on(&mut rx).0, [HELLO]);
        server.say(&info_with(5, None));
        let within = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        loop {
            assert!(Instant::now() < within);
            match rx.try_recv() {
                Ok(Incoming::Chat(words)) => {
                    assert!(chat::is_over(&words));
                    break;
                }
                Ok(Incoming::Info { .. }) => panic!("a retired key left the Thread open"),
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        until_told(&mut rx);
        assert!(!sink.knows_chat_key());
        for key in [None, Some(KEY), Some(OTHER_KEY)] {
            server.say(&info_with(5, key));
            until_told(&mut rx);
            assert!(!sink.knows_chat_key());
        }
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn interrupted_load_from_authenticated_output_reaches_the_terminal(cx: &mut gpui_kit::TestAppContext) {
        use crate::chat::Event;
        use crate::terminal::Terminal;
        use gpui_kit::AppContext as _;

        let server = fake(84);
        let session = server.session(Duration::from_secs(2));
        let palette = Theme::new(Appearance::Dark).term;
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(3), palette, cx)));
        session.unregister(3);
        let (sink, mut rx) = looked_at(&session, 3);
        server.say(&info_with(3, Some(KEY)));
        until_told(&mut rx);
        let hello = |ready| Event::Hello {
            who: "worker".into(), cwd: "/project".into(), ready, session: Some("track-9".into()),
        };
        let say = |key: &str, event: Event| {
            let frame = printed(&format!("{key};{}", serde_json::to_string(&event).unwrap()));
            for fragment in frame.chunks(7) {
                sink.feed(fragment);
            }
        };
        say(KEY, hello(false));
        say(KEY, hello(true));
        say(KEY, Event::Resumed { loaded: true, told: 0 });
        say(KEY, Event::User { text: "question".into(), queued: false, files: vec![] });
        say(KEY, Event::Said { text: "unfinished".into(), fresh: true });
        say(OTHER_KEY, Event::Reset);
        say(KEY, Event::Over);
        say(KEY, Event::Reset);
        let (frames, problems) = passed_on(&mut rx);
        assert!(problems.is_empty());
        cx.update(|cx| terminal.update(cx, |term, cx| {
            term.hears_batch(frames, cx);
            let log = term.chat().unwrap();
            assert!(log.over && log.ready && log.items.has_user());
            assert_eq!(log.resumed, Some((true, 0)));
            assert_eq!(term.session(), Some("track-9"));
            assert!(term.confirmed_return("track-9"));
        }));
        assert!(!sink.knows_chat_key());
        session.close();
    }

    #[test]
    fn a_pane_forgets_its_key_when_its_conversation_is_over_and_hears_nothing_after() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let (pane, mut rx) = looked_at(&session, 1);
        server.say(&info_with(1, Some(KEY)));
        until_told(&mut rx);
        let over = serde_json::to_string(&chat::Event::Over).unwrap();
        // An Over frame without the pane's key is dropped like any forged frame and forgets nothing.
        for rest in [over.clone(), format!(";{over}"), format!("1;{over}"), format!("{OTHER_KEY};{over}")] {
            pane.feed(&printed(&rest));
        }
        assert_eq!(passed_on(&mut rx), (vec![], vec![]));
        assert_eq!(lock(&pane.chatter).dropped, 4);
        pane.feed(&printed(&format!("{KEY};{HELLO}")));
        assert_eq!(passed_on(&mut rx), (vec![HELLO.to_string()], vec![]));
        // Once the program with the key says Over, that event is passed on and the key is forgotten: what is printed in the
        // pane afterwards, even with the key that the shell still has in its environment, is dropped.
        pane.feed(&printed(&format!("{KEY};{over}")));
        assert_eq!(passed_on(&mut rx), (vec![over.clone()], vec![]));
        server.say(&info_with(1, Some(KEY)));
        until_told(&mut rx);
        assert!(!pane.knows_chat_key());
        pane.feed(&printed(&format!("{KEY};{HELLO}")));
        pane.feed(&printed(&format!("{KEY};{over}")));
        assert_eq!(passed_on(&mut rx), (vec![], vec![]));
        assert_eq!(lock(&pane.chatter).dropped, 6);
    }

    #[test]
    fn a_frame_with_the_key_is_heard_up_to_the_size_that_a_window_scans_and_not_a_byte_more() {
        let server = fake(6);
        let session = server.session(Duration::from_secs(2));
        let (pane, mut rx) = looked_at(&session, 1);
        server.say(&info_with(1, Some(KEY)));
        until_told(&mut rx);
        // The scanner takes a command of `REPORT_LIMIT` bytes after `ESC ]`, which holds the code, the key and the JSON: the key is
        // part of the size.
        let (head, tail) = (r#"{"t":"said","text":""#, r#"","fresh":true}"#);
        let room = osc::REPORT_LIMIT - ("7700;".len() + KEY.len() + 1 + head.len() + tail.len());
        let said = |padding: usize| format!("{KEY};{head}{}{tail}", "x".repeat(padding));
        pane.feed(&printed(&said(room)));
        let (chats, words) = passed_on(&mut rx);
        assert_eq!((chats.len(), words.len()), (1, 0), "a frame of exactly the size is heard");
        assert_eq!(chats[0].len(), head.len() + room + tail.len());
        // One byte more is no frame to anything: it is not heard, not counted as a forged one, and what follows it is heard.
        pane.feed(&printed(&said(room + 1)));
        assert_eq!(passed_on(&mut rx), (vec![], vec![]));
        pane.feed(&printed(&format!("{KEY};{HELLO}")));
        assert_eq!(passed_on(&mut rx), (vec![HELLO.to_string()], vec![]));
    }

    #[test]
    fn a_pane_that_hears_nothing_of_a_conversation_says_so_once_when_its_server_is_older() {
        let server = fake(5);
        // A server of an older Cursio says nothing of keys in its welcome (what it sends is what `Fake` sends with this off).
        server.tokens.store(false, Ordering::SeqCst);
        let session = server.far_session(Duration::from_secs(30), Duration::from_secs(30));
        let (pane, mut rx) = looked_at(&session, 1);
        // What an older `cursio acp` there writes has no key: it is not heard, and the pane is told why, in its own place and
        // once, with the way out that a build of another make has (update it, and end the old server).
        pane.feed(&printed(HELLO));
        let (chats, words) = passed_on(&mut rx);
        assert_eq!(chats, Vec::<String>::new());
        assert_eq!(words.len(), 1, "{words:?}");
        assert!(words[0].contains("Update Cursio on me@box") && words[0].contains("ssh me@box cursio --kill-server"), "{words:?}");
        for _ in 0..5 {
            pane.feed(&printed(HELLO));
            pane.feed(&printed(&format!("{KEY};{HELLO}")));
        }
        assert_eq!(passed_on(&mut rx), (vec![], vec![]), "said once, and nothing is heard even when it says what a key says");

        // The server on this Mac says it the same way, with no computer to name.
        let near = server.session(Duration::from_secs(2));
        let (here, mut here_rx) = looked_at(&near, 2);
        here.feed(&printed(HELLO));
        let (_, words) = passed_on(&mut here_rx);
        assert_eq!(words.len(), 1, "{words:?}");
        assert!(words[0].contains("cursio --kill-server") && !words[0].contains("ssh") && !words[0].contains("Update Cursio on"), "{words:?}");

        // A server of this build is not asked for anything: what is printed in a pane of one that has no key is only dropped.
        server.tokens.store(true, Ordering::SeqCst);
        let fresh = server.session(Duration::from_secs(2));
        let (plain, mut plain_rx) = looked_at(&fresh, 3);
        plain.feed(&printed(HELLO));
        assert_eq!(passed_on(&mut plain_rx), (vec![], vec![]));
    }

    /// Every request that names a plugin, as a window would send them.
    fn plugin_requests() -> Vec<Request> {
        vec![
            Request::PluginList,
            Request::PluginSetEnabled { id: "stand".into(), enabled: true, from_pane: false, reviewed: None },
            Request::PluginReload { id: "stand".into() },
            Request::PluginRunCommand { id: "stand".into(), command: "hello".into(), pane: Some(1) },
            Request::PluginSetting { id: "stand".into(), key: "n".into(), value: serde_json::json!(3) },
            Request::PluginRemove { id: "stand".into(), from_pane: false },
        ]
    }

    fn a_plugin() -> crate::plugin_proto::PluginSummary {
        crate::plugin_proto::PluginSummary { id: "stand".into(), name: "Stand".into(), ..Default::default() }
    }

    #[test]
    fn the_errors_of_the_plugin_host_are_told_from_the_others() {
        for message in [
            "refused: the pane is not yours to type in",
            "busy_typing: someone is typing",
            "timeout: command `review` timed out",
            "no plugin is called `gone`",
            "plugin `reviewer` is not running (status: off)",
            "plugin host is not running",
            "plugin stopped",
            "plugin `reviewer` changed since you looked at it, so it was not turned on: look at it again",
        ] {
            assert!(is_plugin_error(message), "{message}");
        }
        for message in ["pane 7 is gone", "the runs could not be marked read", "cannot start: no such program"] {
            assert!(!is_plugin_error(message), "{message}");
        }
    }

    #[test]
    fn a_window_sends_no_plugin_request_to_a_server_that_did_not_say_it_hosts_plugins() {
        let server = fake(6);
        // What a server that an older app left running says: a welcome with no word of plugins (what `Fake` sends with this off).
        server.plugins.store(false, Ordering::SeqCst);
        let session = server.session(Duration::from_secs(2));
        assert!(!session.speaks_plugins());
        for request in plugin_requests() {
            session.request(&request);
        }
        // The question that every server has understood is asked after them: it is heard, and no plugin request is, so the older
        // server has nothing to hang up on and the window has nothing to reconnect from.
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, request) if request.is_plugin())), "{heard:?}");
        assert!(session.plugins().is_empty());

        // A server of this build is asked: by the window, and again by itself when the conversation is picked up.
        server.plugins.store(true, Ordering::SeqCst);
        let hosting = server.session(Duration::from_secs(2));
        assert!(hosting.speaks_plugins());
        hosting.request(&Request::PluginList);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(1, Request::PluginList)), "{heard:?}");
        hosting.sever();
        let heard = server.heard_within(Duration::from_secs(3));
        assert!(heard.contains(&Heard::Request(2, Request::PluginList)), "the list is asked for again by itself: {heard:?}");

        // An older server comes up where the one that hosted them was: its plugins are none, and no request goes to it.
        let mut news = hosting.news();
        server.say(&Reply::Plugins { plugins: vec![a_plugin()] });
        assert!(matches!(news_within(&mut news, 1).as_slice(), [News::Plugins(list)] if list.len() == 1));
        server.plugins.store(false, Ordering::SeqCst);
        hosting.sever();
        let told = news_within(&mut news, 3);
        assert!(told.iter().any(|one| matches!(one, News::Plugins(list) if list.is_empty())), "{told:?}");
        assert!(!hosting.speaks_plugins() && hosting.plugins().is_empty());
        for request in plugin_requests() {
            hosting.request(&request);
        }
        hosting.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, request) if request.is_plugin())), "{heard:?}");
    }

    #[test]
    fn what_a_server_says_of_its_plugins_and_what_they_say_reaches_the_window_and_a_late_listener() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        server.say(&Reply::Plugins { plugins: vec![a_plugin()] });
        server.say(&Reply::PluginToast { plugin: "stand".into(), level: "ok".into(), title: "Hello".into(), sub: Some("from stand".into()), action: None });
        let told = news_within(&mut news, 2);
        assert!(matches!(&told[0], News::Plugins(list) if list[0].id == "stand"), "{told:?}");
        assert!(
            matches!(&told[1], News::PluginToast { plugin, level, title, sub, action: None }
                if plugin == "stand" && level == "ok" && title == "Hello" && sub.as_deref() == Some("from stand")),
            "{told:?}"
        );
        // What starts listening late is told what the server said before: the window listens after its welcome.
        let mut late = session.news();
        assert!(matches!(news_within(&mut late, 1).as_slice(), [News::Plugins(list)] if list.len() == 1));
        assert_eq!(session.plugins().len(), 1);
    }

    #[test]
    fn a_window_that_draws_the_questions_of_plugins_says_so_hears_them_and_says_it_again_on_every_connection() {
        let server = fake(8);
        // A fake says nothing of plugins until a test says it hosts them.
        server.plugins.store(true, Ordering::SeqCst);
        let session = server.session(Duration::from_secs(2));
        assert!(!session.draws_prompts(), "a window says it only when it listens");
        session.request(&Request::PluginPrompts);
        assert!(session.draws_prompts());
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, Request::PluginPrompts)), "{heard:?}");

        // The question and the end of it reach the window as news.
        let mut news = session.news();
        let spec = crate::plugin_proto::prompt::PromptSpec { title: "Branch".into(), timeout: 300, ..Default::default() };
        server.say(&Reply::PluginPrompt { prompt: 4, plugin: "stand".into(), spec: spec.clone() });
        server.say(&Reply::PluginPromptClosed { prompt: 4 });
        let told = news_within(&mut news, 2);
        assert!(matches!(&told[0], News::PluginPrompt { prompt: 4, plugin, spec: got } if plugin == "stand" && *got == spec), "{told:?}");
        assert!(matches!(told[1], News::PluginPromptClosed(4)), "{told:?}");

        // What the window answers is sent to the server that asked.
        session.request(&Request::PluginPromptAnswer { prompt: 4, answer: crate::plugin_proto::prompt::PromptAnswer::Cancelled });
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, Request::PluginPromptAnswer { prompt: 4, answer: crate::plugin_proto::prompt::PromptAnswer::Cancelled })), "{heard:?}");

        // The connection is cut and made again: the server forgot the window with the old one, so the window says it again by itself.
        session.sever();
        let heard = server.heard_within(Duration::from_secs(3));
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(number, Request::PluginPrompts) if *number > 0)), "{heard:?}");
    }

    #[test]
    fn a_window_sends_nothing_of_the_questions_to_a_server_that_does_not_read_them_and_says_it_to_the_one_that_comes_later() {
        let server = fake(9);
        // A server that hosts plugins but is of a build before the words of the later requests (what `Fake` sends with `park` off).
        server.plugins.store(true, Ordering::SeqCst);
        server.park.store(false, Ordering::SeqCst);
        let session = server.session(Duration::from_secs(2));
        assert!(!session.serves(wire::READS_PLUGIN_PROMPTS));
        session.request(&Request::PluginPrompts);
        session.request(&Request::PluginPromptAnswer { prompt: 1, answer: crate::plugin_proto::prompt::PromptAnswer::Cancelled });
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, Request::PluginPrompts | Request::PluginPromptAnswer { .. }))), "an older server would hang up on what it cannot read: {heard:?}");
        assert!(session.draws_prompts(), "the window still means to draw them, for a server that comes later");

        // A server of this build comes up where it was: the first connection to it says it.
        server.park.store(true, Ordering::SeqCst);
        session.sever();
        let heard = server.heard_within(Duration::from_secs(3));
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(number, Request::PluginPrompts) if *number > 0)), "{heard:?}");
    }

    fn a_run(id: u64, pane: u32) -> crate::wire::WorkflowRun {
        crate::wire::WorkflowRun { id, title: format!("run {id}"), pane: Some(pane), ..Default::default() }
    }

    fn run_ids(runs: Vec<crate::wire::WorkflowRun>) -> Vec<u64> {
        runs.iter().map(|run| run.id).collect()
    }

    /// Whether the news that the runs changed comes within `wait`, passing what else the window is told meanwhile (a mended link says more than that).
    fn runs_told_within(news: &mut UnboundedReceiver<News>, wait: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(wait);
        while Instant::now() < until {
            match news.try_recv() {
                Ok(News::Workflow) => return true,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        false
    }

    #[test]
    fn the_runs_that_the_server_tells_a_watching_window_are_kept_for_the_agent_of_each_pane_and_asked_again_on_every_connection() {
        let server = fake(10);
        let session = server.session(Duration::from_secs(2));
        let watch = Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, pane: None };
        assert!(session.workflow_runs_of(3).is_empty(), "nothing is known before the server says it");
        session.request(&watch);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, watch.clone())), "{heard:?}");

        // What the server tells is kept by the pane of the agent that works each run, and the window is told that it changed.
        let mut news = session.news();
        server.say(&Reply::Workflow { runs: vec![a_run(2, 3), a_run(1, 4)], id: None, now: 50 });
        assert!(runs_told_within(&mut news, Duration::from_secs(3)), "the window is told that the runs changed");
        assert_eq!(run_ids(session.workflow_runs_of(3)), vec![2]);
        assert_eq!(run_ids(session.workflow_runs_of(4)), vec![1]);
        assert!(session.workflow_runs_of(9).is_empty());

        // The answer to a command names its run and changes nothing here: the news that the change brings does.
        server.say(&Reply::Workflow { runs: vec![a_run(7, 3)], id: Some(7), now: 51 });
        assert!(!runs_told_within(&mut news, Duration::from_millis(300)), "the answer to a command is no news of the list");
        assert_eq!(run_ids(session.workflow_runs_of(3)), vec![2], "and it is not a part of the list");
        server.say(&Reply::Workflow { runs: vec![a_run(2, 3)], id: None, now: 52 });
        assert!(runs_told_within(&mut news, Duration::from_secs(3)));
        assert_eq!(run_ids(session.workflow_runs_of(3)), vec![2]);
        assert!(session.workflow_runs_of(4).is_empty(), "the list is what the server said last, not a sum of what it said");

        // The connection is cut and made again: the server forgot the window with the old one, so the window says it again by itself.
        session.sever();
        let heard = server.heard_within(Duration::from_secs(3));
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(number, Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, .. }) if *number > 0)), "{heard:?}");
    }

    #[test]
    fn a_window_sends_no_watch_of_the_runs_to_a_server_that_does_not_read_it_and_says_it_to_the_one_that_comes_later() {
        let server = fake(11);
        // A server of a build before the words of the later requests, which would hang up on what it cannot read.
        server.park.store(false, Ordering::SeqCst);
        let session = server.session(Duration::from_secs(2));
        assert!(!session.serves(wire::READS_WORKFLOW));
        session.request(&Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, pane: None });
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(600));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, Request::Workflow { .. }))), "an older server would hang up on what it cannot read: {heard:?}");

        // A server of this build comes up where it was: the first connection to it says it.
        server.park.store(true, Ordering::SeqCst);
        session.sever();
        let heard = server.heard_within(Duration::from_secs(3));
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(number, Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, .. }) if *number > 0)), "{heard:?}");
    }

    #[test]
    fn the_runs_that_a_server_told_are_forgotten_when_the_window_meets_one_that_cannot_tell_them() {
        let server = fake(12);
        let session = server.session(Duration::from_secs(2));
        session.request(&Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, pane: None });
        let mut news = session.news();
        server.say(&Reply::Workflow { runs: vec![a_run(2, 3)], id: None, now: 50 });
        assert!(runs_told_within(&mut news, Duration::from_secs(3)));
        assert_eq!(run_ids(session.workflow_runs_of(3)), vec![2]);

        // The link comes back to a server of an older build: its runs, if it has any, are not told, and what stood is not left to be taken for them.
        server.park.store(false, Ordering::SeqCst);
        session.sever();
        assert!(runs_told_within(&mut news, Duration::from_secs(5)), "the cards are drawn again without the runs");
        assert!(session.workflow_runs_of(3).is_empty());
    }

    /// What `plugins_first_gui.sh` found on r163 (b709): the server tells a window that joins what every panel of a plugin holds at once, which is before the
    /// window has made the place where news is heard, and it was lost: `Open PRs` showed `Waiting for Open PRs...` until the plugin drew the panel again.
    #[test]
    fn what_a_plugins_panel_held_before_the_window_listened_is_told_to_it_when_it_does() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let doc = |text: &str| crate::tsp::panel::news(&serde_json::json!({ "k": "text", "p": { "text": text } })).expect("a document that a panel takes");
        let says = |panel: &str, news: crate::tsp::Native| server.say(&Reply::PluginSurface { plugin: "stand".into(), panel: panel.into(), news });
        says("main", doc("one"));
        says("main", doc("two"));
        says("side", doc("side"));
        says("side", crate::tsp::panel::closing());
        says("end", doc("end"));
        // The session reads them in order, so the last one being held means that all of them were read.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while !session.plugin_surfaces_kept().iter().any(|(_, panel)| panel == "end") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let held: Vec<String> = session.plugin_surfaces_kept().into_iter().map(|(_, panel)| panel).collect();
        assert_eq!(held, ["end", "main"], "a panel that was closed is held as nothing, and one that changed as its newest document");
        let mut late = session.news();
        let told = news_within(&mut late, 2);
        let panels: Vec<(&str, &crate::tsp::Native)> = told
            .iter()
            .filter_map(|one| match one {
                News::PluginSurface { panel, news, .. } => Some((panel.as_str(), news)),
                _ => None,
            })
            .collect();
        assert_eq!(panels.len(), 2, "{told:?}");
        assert_eq!(panels[0], ("end", &doc("end")));
        assert_eq!(panels[1], ("main", &doc("two")), "the newest document of the panel is the one that is told");
        assert!(session.plugin_surfaces_kept().is_empty(), "told once, as the tab groups are");
        // Once somebody listens a panel is told as it comes, and nothing is kept.
        says("main", doc("three"));
        let live = news_within(&mut late, 1);
        assert!(matches!(live.as_slice(), [News::PluginSurface { panel, news, .. }] if panel == "main" && *news == doc("three")), "{live:?}");
        assert!(session.plugin_surfaces_kept().is_empty());
    }

    /// The chip that a plugin put next to the title of a pane's head (b2701) is held for a window that listens late as the panels are, for the same reason: the server says what each
    /// place holds to a window that joins at once, before the window has made the place where news is heard.
    #[test]
    fn what_a_plugin_put_in_a_place_before_the_window_listened_is_told_to_it_when_it_does_and_a_chip_taken_away_is_not() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let chip = |text: &str| crate::plugin_proto::PlaceChip { text: text.into(), ..Default::default() };
        let says = |plugin: &str, chip: Option<crate::plugin_proto::PlaceChip>| server.say(&Reply::PluginPlace { plugin: plugin.into(), place: "pane.chip".into(), chip });
        says("one", Some(chip("a")));
        says("one", Some(chip("b")));
        says("two", Some(chip("c")));
        says("two", None);
        says("three", Some(chip("end")));
        // The session reads them in order, so the last one being held means that all of them were read.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while !session.plugin_places_kept().iter().any(|(plugin, _)| plugin == "three") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let held: Vec<String> = session.plugin_places_kept().into_iter().map(|(plugin, _)| plugin).collect();
        assert_eq!(held, ["one", "three"], "a chip that was taken away is held as nothing, and one that changed as its newest");
        let mut late = session.news();
        let told = news_within(&mut late, 2);
        let chips: Vec<(&str, &str)> = told
            .iter()
            .filter_map(|one| match one {
                News::PluginPlace { plugin, chip: Some(chip), .. } => Some((plugin.as_str(), chip.text.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(chips, [("one", "b"), ("three", "end")], "{told:?}");
        assert!(session.plugin_places_kept().is_empty(), "told once");
        // Once somebody listens a chip is told as it comes, and so is its going, and nothing is kept.
        says("one", Some(chip("live")));
        let live = news_within(&mut late, 1);
        assert!(matches!(live.as_slice(), [News::PluginPlace { plugin, place, chip: Some(chip) }] if plugin == "one" && place == "pane.chip" && chip.text == "live"), "{live:?}");
        says("one", None);
        let gone = news_within(&mut late, 1);
        assert!(matches!(gone.as_slice(), [News::PluginPlace { plugin, chip: None, .. }] if plugin == "one"), "{gone:?}");
        assert!(session.plugin_places_kept().is_empty());
    }

    /// A shell script that is run in a pane, in a folder of the test's own.
    #[cfg(unix)]
    fn script_in(name: &str, body: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cursio-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let program = crate::testkit::stage::executable(&dir.join("cursio"), body);
        (dir, program)
    }

    #[cfg(unix)]
    #[test]
    fn a_chat_pane_that_a_real_server_started_is_heard_by_its_key_and_a_plain_pane_never_is() {
        // Three conversations are printed by the program in each pane, as the stand-in of `cursio acp` and as a program that merely
        // prints would: with no key, with a made-up one, and with whatever the environment holds under the name of the key.
        let body = r#"#!/bin/sh
printf '\033]7700;{"t":"hello","who":"forged: no key","cwd":"~","ready":true}\007'
printf '\033]7700;0123456789abcdef0123456789abcdef;{"t":"hello","who":"forged: made up","cwd":"~","ready":true}\007'
printf '\033]7700;%s;{"t":"hello","who":"the program of the pane","cwd":"~","ready":true}\007' "$CURSIO_CHAT"
printf '\033]9;marker\007'
sleep 30
"#;
        let (dir, program) = script_in("chat-pane", body);
        let session = Session::connect(false).expect("a server of its own");
        let (_chat, mut chat_rx) = looked_at(&session, 1);
        let (_plain, mut plain_rx) = looked_at(&session, 2);
        // A pane whose first word is the program that runs a chat is one that was started to run a chat; the same script run
        // by `sh` is a program that prints.
        let chat_command = format!("{} acp -- agent\r", program.display());
        let plain_command = format!("sh {}\r", program.display());
        session.spawn(Spawn { input: Some(chat_command), cwd: Some(dir.to_string_lossy().into_owned()), ..spawn(1) });
        session.spawn(Spawn { input: Some(plain_command), cwd: Some(dir.to_string_lossy().into_owned()), ..spawn(2) });
        // Everything before the marker was fed before it was told.
        let heard_until_marker = |rx: &mut UnboundedReceiver<Incoming>| {
            let (mut chats, mut words) = (Vec::new(), Vec::new());
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
            while Instant::now() < until {
                match rx.try_recv() {
                    Ok(Incoming::Notice(notice)) if notice.body == "marker" => return Some((chats, words)),
                    Ok(Incoming::Chat(json)) => chats.push(json),
                    Ok(Incoming::Problem(text)) => words.push(text),
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
            None
        };
        let (chats, words) = heard_until_marker(&mut chat_rx).expect("the chat pane's program ran");
        assert_eq!(chats.len(), 1, "only what carried the key of the pane was heard: {chats:?}");
        assert!(chats[0].contains("the program of the pane"), "{chats:?}");
        assert!(words.is_empty(), "{words:?}");
        let (chats, words) = heard_until_marker(&mut plain_rx).expect("the plain pane's program ran");
        assert!(chats.is_empty(), "a pane that was not started to run a chat heard a conversation: {chats:?}");
        assert!(words.is_empty(), "{words:?}");
        session.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_window_has_the_pid_and_the_parent_of_a_pane_it_made_from_the_first_word_about_it_and_loses_them_with_the_pane() {
        let server = fake(9);
        let session = server.session(Duration::from_secs(2));
        let said = |pane: u32, pid: Option<u32>, parent: Option<u32>| Reply::Info {
            pane,
            process: "zsh".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: None,
            pid,
            parent,
            quiet: None,
            same_file: None,
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        };
        let (_first, mut first_rx) = looked_at(&session, 21);
        let (_second, mut second_rx) = looked_at(&session, 22);
        assert_eq!((session.shell_pid(21), session.parent_pane(21)), (None, None), "nothing is known of a pane before it is looked at");
        server.say(&said(21, Some(4242), Some(20)));
        until_told(&mut first_rx);
        assert_eq!((session.shell_pid(21), session.parent_pane(21)), (Some(4242), Some(20)));
        // A pid of 0 is none, a pane is not its own parent, and a server from before says neither: nothing is made up.
        server.say(&said(22, Some(0), Some(22)));
        until_told(&mut second_rx);
        assert_eq!((session.shell_pid(22), session.parent_pane(22)), (None, None));
        server.say(&said(21, None, None));
        until_told(&mut first_rx);
        assert_eq!((session.shell_pid(21), session.parent_pane(21)), (Some(4242), Some(20)), "a later word without them does not take them back");
        // The pane goes: so does what was known of it.
        server.say(&Reply::Gone { pane: 21 });
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while session.shell_pid(21).is_some() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!((session.shell_pid(21), session.parent_pane(21)), (None, None));
    }

    #[test]
    fn a_window_is_told_the_helpers_that_are_over_and_how_long_ago_and_loses_them_with_the_pane() {
        let server = fake(9);
        let session = server.session(Duration::from_secs(2));
        let row = |id: u64, at: u64, told_at: u64| crate::wire::Closed {
            id,
            name: format!("helper-{id}"),
            agent: Some("Claude Code".into()),
            how: crate::lineage::End::Done,
            at,
            told_at,
            said: Some("all tests pass".into()),
            folder: Some("/work/app".into()),
            way: Some("claude --resume aaaa-1111\r".into()),
            no_way: None,
        };
        let said = |closed: Vec<crate::wire::Closed>| Reply::Info {
            pane: 31,
            process: "claude".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: None,
            pid: None,
            parent: None,
            quiet: None,
            same_file: None,
            closed,
            password: false,
            wake_mode: None,
            front: None,
        };
        let (_manager, mut manager_rx) = looked_at(&session, 31);
        assert!(session.closed_helpers(31).is_empty(), "nothing is known of a pane before it is looked at");
        server.say(&said(vec![row(7, 940, 1000), row(6, 100, 1000)]));
        until_told(&mut manager_rx);
        let rows = session.closed_helpers(31);
        assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), vec![7, 6], "the server's order, newest end first");
        assert_eq!(rows.iter().map(|row| row.ago()).collect::<Vec<_>>(), vec![60, 900], "how long ago, by the server's own two readings");
        // A word from the pane with none says there are none now: the row of a helper that came back is gone.
        server.say(&said(Vec::new()));
        until_told(&mut manager_rx);
        assert!(session.closed_helpers(31).is_empty());
        server.say(&said(vec![row(8, 10, 20)]));
        until_told(&mut manager_rx);
        assert_eq!(session.closed_helpers(31).len(), 1);
        // The pane goes: so do its rows.
        server.say(&Reply::Gone { pane: 31 });
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while !session.closed_helpers(31).is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(session.closed_helpers(31).is_empty());
    }

    #[test]
    fn what_a_window_was_told_of_the_quiet_minutes_and_the_shared_file_of_a_pane_goes_with_the_pane() {
        let server = fake(9);
        let session = server.session(Duration::from_secs(2));
        let (_pane, mut rx) = looked_at(&session, 41);
        server.say(&Reply::Info {
            pane: 41,
            process: "claude".into(),
            cwd: None,
            status: None,
            ports: Vec::new(),
            chat: None,
            pid: None,
            parent: None,
            quiet: Some(20),
            same_file: Some(crate::wire::SameFile { name: "builder".into(), path: "src/lib.rs".into() }),
            closed: Vec::new(),
            password: false,
            wake_mode: None,
            front: None,
        });
        until_told(&mut rx);
        assert_eq!(session.quiet_minutes(41), Some(20));
        assert_eq!(session.same_file(41).map(|same| same.name), Some("builder".to_string()));
        // The pane goes: so does what was known of it, and a window that is open for weeks does not keep a word for every pane that ever was.
        server.say(&Reply::Gone { pane: 41 });
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while (session.quiet_minutes(41).is_some() || session.same_file(41).is_some()) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(session.quiet_minutes(41).is_none(), "the quiet minutes of a pane that is gone");
        assert!(session.same_file(41).is_none(), "the shared file of a pane that is gone");
    }

    /// What the server tells of a helper that is over, for the tests of what the window does with it.
    fn closed_row(id: u64, told_at: u64) -> crate::wire::Closed {
        crate::wire::Closed {
            id,
            name: "builder".into(),
            agent: Some("Claude Code".into()),
            how: crate::lineage::End::Done,
            at: 100,
            told_at,
            said: None,
            folder: Some("/work/app/wt".into()),
            way: Some(format!("claude --resume sess-{id}\r")),
            no_way: None,
        }
    }

    /// The word of a Manager's pane, with the helpers of it that are over.
    fn manager_says(pane: u32, closed: Vec<crate::wire::Closed>) -> Reply {
        Reply::Info { pane, process: "claude".into(), cwd: None, status: None, ports: Vec::new(), chat: None, pid: None, parent: None, quiet: None, same_file: None, closed, password: false, wake_mode: None, front: None }
    }

    #[test]
    fn bring_back_is_one_launch_under_the_manager_with_the_line_the_server_gave_and_a_row_with_no_way_sends_nothing() {
        let server = fake(60);
        let session = server.session(Duration::from_secs(2));
        let none = crate::wire::Closed { id: 7, way: None, no_way: Some(crate::lineage::NoWay::Session), ..closed_row(7, 200) };
        assert!(!session.bring_back(31, &none), "a helper with no way back is not asked for");
        assert!(session.bring_back(31, &closed_row(6, 200)));
        // A helper that had no name is started with none: the server names it.
        assert!(session.bring_back(31, &crate::wire::Closed { name: "  ".into(), ..closed_row(8, 200) }));
        let heard = server.heard_within(Duration::from_millis(500));
        let launches: Vec<&Heard> = heard.iter().filter(|one| matches!(one, Heard::Request(_, Request::Launch(_)))).collect();
        let launch = |name: Option<&str>, session: &str, idem: &str| {
            Heard::Request(
                0,
                Request::Launch(wire::Launch {
                    cwd: Some("/work/app/wt".into()),
                    name: name.map(str::to_string),
                    input: Some(format!("claude --resume {session}\r")),
                    parent_pane: Some(31),
                    idem: Some(idem.into()),
                }),
            )
        };
        let wanted = [launch(Some("builder"), "sess-6", "bring-back-6"), launch(None, "sess-8", "bring-back-8")];
        assert_eq!(launches, wanted.iter().collect::<Vec<_>>(), "{heard:?}");
    }

    #[test]
    fn the_answer_to_a_bring_back_goes_to_the_oldest_press_and_a_refusal_is_news_of_its_row_only_while_a_press_waits() {
        let server = fake(61);
        let session = server.session(Duration::from_secs(2));
        // Mended to the NEW fact: a server of this build holds a press for a place and tells it by its key (the tests below). The answers in the order of the presses are those of a server from before that
        // word, which this one says it is.
        lock(&session.shared.reads).retain(|word| word != wire::READS_QUEUED_APART);
        let mut news = session.news();
        assert!(session.bring_back(31, &closed_row(6, 200)));
        assert!(session.bring_back(31, &closed_row(7, 200)));
        // The server answers in the order of the presses: the first started, the second was refused (the cap's word is also a plugin's).
        server.say(&Reply::Launched { pane: 40 });
        let cap = "refused: pane 31 already started 6 agents; raise `orchestration.max_children`";
        server.say(&Reply::Error { pane: None, message: cap.into() });
        assert_eq!(news_within(&mut news, 1), vec![News::BackFailed { manager: 31, id: 7, message: cap.into() }]);
        // A word that is no cap's is the row's too while a press waits.
        assert!(session.bring_back(31, &closed_row(8, 200)));
        server.say(&Reply::Error { pane: None, message: "no such folder: /work/app/wt".into() });
        assert_eq!(news_within(&mut news, 1), vec![News::BackFailed { manager: 31, id: 8, message: "no such folder: /work/app/wt".into() }]);
        // With no press waiting the same words are the plugins' as ever, and nobody's row is told.
        server.say(&Reply::Error { pane: None, message: "refused: no plugin was asked".into() });
        server.say(&Reply::Manager { pane: 9, on: true });
        assert_eq!(
            news_within(&mut news, 2),
            vec![News::PluginProblem("refused: no plugin was asked".into()), News::Manager { pane: 9, on: true }]
        );
    }

    #[test]
    fn a_turn_on_that_the_host_held_back_is_the_windows_to_word_and_no_press_of_bring_back_takes_it() {
        let server = fake(63);
        let session = server.session(Duration::from_secs(2));
        lock(&session.shared.reads).retain(|word| word != wire::READS_QUEUED_APART);
        let mut news = session.news();
        assert!(session.bring_back(31, &closed_row(6, 200)));
        // The refusal of a turn-on names its plugin: it is said to the window, and the press that waits is still waiting for its own answer.
        let refused = "plugin `stand` changed since you looked at it, so it was not turned on: look at it again";
        server.say(&Reply::Error { pane: None, message: refused.into() });
        assert_eq!(news_within(&mut news, 1), vec![News::PluginProblem(refused.into())]);
        assert!(lock(&session.shared.backs).len() == 1, "the press was not answered by it");
        server.say(&Reply::Launched { pane: 40 });
        let answered = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while !lock(&session.shared.backs).is_empty() && Instant::now() < answered {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(lock(&session.shared.backs).is_empty(), "the press is answered by the start");
    }

    #[test]
    fn a_press_of_bring_back_says_how_long_it_will_wait_before_the_start_and_a_server_from_before_the_word_is_not_asked() {
        let server = fake(68);
        let session = server.session(Duration::from_secs(2));
        assert!(session.bring_back(31, &closed_row(6, 200)));
        let heard = server.heard_within(Duration::from_millis(500));
        let asked: Vec<&Request> = heard.iter().filter_map(|one| if let Heard::Request(_, request @ (Request::QueuesApart { .. } | Request::Launch(_))) = one { Some(request) } else { None }).collect();
        assert!(
            matches!(asked.as_slice(), [Request::QueuesApart { patience_secs }, Request::Launch(launch)] if *patience_secs == BACK_PATIENCE_SECS && launch.idem.as_deref() == Some("bring-back-6")),
            "the server is told how long the window waits, and then the start: {asked:?}"
        );
        // A server from before the word would hang up on a request that it cannot read: it is told the start, and nothing else.
        lock(&session.shared.reads).retain(|word| word != wire::READS_QUEUED_APART);
        assert!(session.bring_back(31, &closed_row(7, 200)));
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, Request::QueuesApart { .. }))), "{heard:?}");
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(_, Request::Launch(_)))), "{heard:?}");
    }

    #[test]
    fn what_the_server_says_of_a_press_it_holds_for_a_place_is_told_by_the_key_and_ends_when_the_press_is_made_or_refused() {
        let server = fake(69);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        assert!(session.bring_back(31, &closed_row(6, 200)));
        assert_eq!(session.back_waits(31, 6), None, "nothing is said of a press until the server says it");
        let waits = |key: &str, ahead: u32| Reply::Start { key: key.into(), parent: 31, what: wire::StartNews::Waits { ahead, working: 6 } };
        server.say(&waits("bring-back-6", 2));
        assert_eq!(news_within(&mut news, 1), vec![News::Closed(31)], "the row is drawn again");
        assert_eq!(session.back_waits(31, 6), Some((2, 6)));
        assert_eq!(session.back_waits(31, 7), None, "the row of another helper says nothing");
        assert_eq!(session.back_waits(32, 6), None, "nor does another Manager's");
        // It is said again as it changes, and what was said last stands.
        server.say(&waits("bring-back-6", 0));
        assert_eq!(news_within(&mut news, 1), vec![News::Closed(31)]);
        assert_eq!(session.back_waits(31, 6), Some((0, 6)));
        // A key that is no press's is no news of this window's.
        server.say(&waits("tab:shell", 1));
        server.say(&Reply::Manager { pane: 9, on: true });
        assert_eq!(news_within(&mut news, 1), vec![News::Manager { pane: 9, on: true }]);
        assert_eq!(session.back_waits(31, 6), Some((0, 6)));
        // The place came and the helper was made: the line goes.
        server.say(&Reply::Start { key: "bring-back-6".into(), parent: 31, what: wire::StartNews::Made { pane: 77 } });
        assert_eq!(news_within(&mut news, 1), vec![News::Closed(31)]);
        assert_eq!(session.back_waits(31, 6), None);
        // A press that waited and was refused ends with the server's words, for its row.
        server.say(&waits("bring-back-7", 1));
        assert_eq!(news_within(&mut news, 1), vec![News::Closed(31)]);
        assert_eq!(session.back_waits(31, 7), Some((1, 6)));
        let said = "refused: pane 31 already started 6 agents; this start waited 20 minutes for a place and none came free";
        server.say(&Reply::Start { key: "bring-back-7".into(), parent: 31, what: wire::StartNews::Refused { message: said.into() } });
        assert_eq!(news_within(&mut news, 1), vec![News::BackFailed { manager: 31, id: 7, message: said.into() }]);
        assert_eq!(session.back_waits(31, 7), None);
    }

    #[test]
    fn a_press_that_the_old_connection_held_is_gone_when_the_window_meets_the_server_again_and_what_is_not_said_again_goes_stale() {
        let server = fake(70);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        let mut pane = sink(&session, 3);
        server.say(&Reply::Start { key: "bring-back-6".into(), parent: 31, what: wire::StartNews::Waits { ahead: 1, working: 6 } });
        assert_eq!(news_within(&mut news, 1), vec![News::Closed(31)]);
        assert_eq!(session.back_waits(31, 6), Some((1, 6)));
        // A word that the server has not said again for longer than it says it is of a start that is no more.
        lock(&session.shared.held_backs)[0].at = Instant::now().checked_sub(HELD_BACK_FRESH + Duration::from_secs(1)).expect("a time that long ago");
        assert_eq!(session.back_waits(31, 6), None);
        lock(&session.shared.held_backs)[0].at = Instant::now();
        assert_eq!(session.back_waits(31, 6), Some((1, 6)));
        // The server drops a start with the connection of its window, so a window that has found it again says nothing of it, and draws the row again.
        server.hang_up();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(session.back_waits(31, 6), None);
        let mut told = Vec::new();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while !told.contains(&News::Closed(31)) && Instant::now() < until {
            told.extend(news_within(&mut news, 1));
        }
        assert!(told.contains(&News::Closed(31)), "the row is drawn again without its line: {told:?}");
    }

    #[test]
    fn the_window_is_told_when_the_helpers_that_are_over_change_and_not_when_the_server_says_the_same_again() {
        let server = fake(62);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        let (_manager, mut manager_rx) = looked_at(&session, 31);
        server.say(&manager_says(31, vec![closed_row(7, 1_000)]));
        until_told(&mut manager_rx);
        // The same list said again a minute later: only the time that it was told at moves, and that is no news.
        server.say(&manager_says(31, vec![closed_row(7, 1_060)]));
        until_told(&mut manager_rx);
        server.say(&Reply::Manager { pane: 9, on: true });
        assert_eq!(news_within(&mut news, 2), vec![News::Closed(31), News::Manager { pane: 9, on: true }], "told once, and the repeat is no news");
        // The list going is news, and so is a list that has another helper in it.
        server.say(&manager_says(31, Vec::new()));
        until_told(&mut manager_rx);
        server.say(&manager_says(31, vec![closed_row(8, 1_100)]));
        until_told(&mut manager_rx);
        assert_eq!(news_within(&mut news, 2), vec![News::Closed(31), News::Closed(31)]);
    }

    #[test]
    fn the_window_knows_how_a_helper_wakes_its_manager_from_the_server_and_is_told_only_of_a_change() {
        use crate::wire::WakeMode;
        let server = fake(64);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        let (_helper, mut helper_rx) = looked_at(&session, 41);
        let said = |wake_mode: Option<WakeMode>| match manager_says(41, Vec::new()) {
            Reply::Info { pane, process, cwd, status, ports, chat, pid, parent, quiet, same_file, closed, password, front, .. } => {
                Reply::Info { pane, process, cwd, status, ports, chat, pid, parent, quiet, same_file, closed, password, wake_mode, front }
            }
            other => other,
        };
        assert_eq!(session.wake_mode_of(41), WakeMode::End, "a pane that the server said nothing of wakes at every end");
        server.say(&said(Some(WakeMode::Stuck)));
        until_told(&mut helper_rx);
        assert_eq!(session.wake_mode_of(41), WakeMode::Stuck);
        // The same word said again is no news, and neither is a word of a pane that said none before; the word going is news.
        server.say(&said(Some(WakeMode::Stuck)));
        until_told(&mut helper_rx);
        server.say(&said(None));
        until_told(&mut helper_rx);
        server.say(&said(None));
        until_told(&mut helper_rx);
        server.say(&Reply::Manager { pane: 9, on: true });
        assert_eq!(news_within(&mut news, 3), vec![News::WakeMode(41), News::WakeMode(41), News::Manager { pane: 9, on: true }]);
        assert_eq!(session.wake_mode_of(41), WakeMode::End);
        // A pane that is closed takes its word with it.
        server.say(&said(Some(WakeMode::Off)));
        until_told(&mut helper_rx);
        assert_eq!(session.wake_mode_of(41), WakeMode::Off);
        server.say(&Reply::Gone { pane: 41 });
        server.say(&Reply::Manager { pane: 9, on: false });
        assert_eq!(news_within(&mut news, 3), vec![News::WakeMode(41), News::Gone(41), News::Manager { pane: 9, on: false }]);
        assert_eq!(session.wake_mode_of(41), WakeMode::End);
    }

    #[test]
    fn the_pane_is_told_the_number_of_the_program_in_front_as_the_server_says_it_and_none_from_a_server_that_says_none() {
        let server = fake(71);
        let session = server.session(Duration::from_secs(2));
        let (_pane, mut rx) = looked_at(&session, 45);
        let said = |front: Option<u32>| match manager_says(45, Vec::new()) {
            Reply::Info { pane, process, cwd, status, ports, chat, pid, parent, quiet, same_file, closed, password, wake_mode, .. } => {
                Reply::Info { pane, process, cwd, status, ports, chat, pid, parent, quiet, same_file, closed, password, wake_mode, front }
            }
            other => other,
        };
        // A server of the build before says no number, and the pane is told none: the first number it hears is the next one that is said.
        server.say(&said(None));
        server.say(&said(Some(3)));
        assert_eq!(until_front(&mut rx), 3, "what was said, and nothing for the word that said none");
        // Each word is passed on as it was said, the same number again too: the pane counts a change, the session only carries the number.
        server.say(&said(Some(3)));
        server.say(&said(Some(4)));
        assert_eq!((until_front(&mut rx), until_front(&mut rx)), (3, 4));
    }

    #[test]
    fn a_helper_is_told_to_wake_its_manager_another_way_only_by_a_server_that_reads_it() {
        use crate::wire::WakeMode;
        let server = fake(65);
        let session = server.session(Duration::from_secs(2));
        assert!(session.set_wake_mode(41, WakeMode::Stuck), "a server of this build reads it");
        assert_eq!(session.wake_mode_of(41), WakeMode::Stuck, "it is known here at once, as the mark of a manager is");
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.iter().any(|one| matches!(one, Heard::Request(_, Request::WakeMode { pane: 41, mode: WakeMode::Stuck }))), "{heard:?}");
        assert!(session.set_wake_mode(41, WakeMode::End));
        assert_eq!(session.wake_mode_of(41), WakeMode::End, "the usual is no entry");
        // A server of an older build hangs up on a request that it cannot read: it is not sent one, and nothing is kept that was not asked.
        let old = fake(66);
        old.park.store(false, Ordering::SeqCst);
        let session = old.session(Duration::from_secs(2));
        assert!(!session.set_wake_mode(41, WakeMode::Off));
        assert_eq!(session.wake_mode_of(41), WakeMode::End);
        let heard = old.heard_within(Duration::from_millis(300));
        assert!(!heard.iter().any(|one| matches!(one, Heard::Request(_, Request::WakeMode { .. }))), "{heard:?}");
    }

    #[test]
    fn a_refusal_the_server_tells_stays_with_the_pane_that_asked_until_a_pane_of_its_starts_or_it_goes() {
        // What is kept of a refusal is for the whole process (`asked`): these panes are no other test's.
        let server = fake(43);
        let _session = server.session(Duration::from_secs(2));
        let until_is = |wanted: bool, pane: u32| {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            while crate::asked::refusal_of(pane).is_some() != wanted && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(crate::asked::refusal_of(pane).is_some(), wanted, "pane {pane}");
        };
        // The sentence is the one the server says since fix92 (t1), the cap counts the agents at work, and since fix132 (r1) it names the agent's own
        // ways and says that the limit is the person's, where it once said to raise the number.
        server.say(&Reply::Refused {
            parent: 130,
            message: "refused: pane 130 already started 6 agents that are still at work (starting, working or waiting for you); workers that are finished do not count, so wait for one to finish, do the work yourself, or tell the person. The limit (`orchestration.max_children`) is the person's: Cursio's own settings and config.toml are not yours to change".into(),
        });
        until_is(true, 130);
        assert!(crate::asked::refusal_of(131).is_none(), "only the pane that asked has it");
        // A pane that it started after all: what was said is stale.
        server.say(&Reply::Parent { pane: 132, parent: Some(130) });
        until_is(false, 130);
        // Refused once more, and then the pane is closed.
        server.say(&Reply::Refused { parent: 131, message: "refused: worker orchestration is disabled".into() });
        until_is(true, 131);
        server.say(&Reply::Gone { pane: 131 });
        until_is(false, 131);
    }

    #[test]
    fn a_mark_as_manager_is_known_here_at_once_told_to_the_server_and_heard_from_another_window() {
        let server = fake(44);
        let mut lead = info(150, Some("lead"));
        lead.manager = true;
        lock(&server.panes).extend([lead, info(151, None)]);
        let session = server.session(Duration::from_secs(2));
        assert!(session.is_manager(150) && !session.is_manager(151), "what the welcome says of the panes is what the window knows");
        let mut news = session.news();
        // Marked here: known at once, and the server is asked to keep it (and to tell the other windows).
        session.set_manager(151, true);
        assert!(session.is_manager(151));
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(heard.contains(&Heard::Request(0, Request::Manager { pane: 151, on: true })), "{heard:?}");
        // Another window takes the first mark away: this one hears, and draws again.
        server.say(&Reply::Manager { pane: 150, on: false });
        assert_eq!(news_within(&mut news, 1), vec![News::Manager { pane: 150, on: false }]);
        assert!(!session.is_manager(150) && session.is_manager(151));
        // A pane that goes is no manager any more.
        server.say(&Reply::Gone { pane: 151 });
        assert_eq!(news_within(&mut news, 1), vec![News::Gone(151)]);
        assert!(!session.is_manager(151));
        // And a mark that another window made is heard as well.
        server.say(&Reply::Manager { pane: 150, on: true });
        assert_eq!(news_within(&mut news, 1), vec![News::Manager { pane: 150, on: true }]);
        assert!(session.is_manager(150));
    }

    #[test]
    fn the_feed_of_a_manager_is_asked_for_when_it_is_known_and_kept_by_line_newest_first_and_goes_with_the_mark() {
        use crate::wire::{FeedEvent, FeedKind};
        let line = |n: u64, pane: u32, kind: FeedKind, ago: u64| FeedEvent { n, pane, name: String::new(), kind, ago, took: None, said: None };
        let server = fake(46);
        let mut lead = info(160, Some("lead"));
        lead.manager = true;
        lock(&server.panes).extend([lead, info(161, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        // A manager that was there when the window came is asked about at once; a pane that is none is not.
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(heard.contains(&Heard::Request(0, Request::Feed { pane: 160 })), "{heard:?}");
        assert!(!heard.contains(&Heard::Request(0, Request::Feed { pane: 161 })), "{heard:?}");
        assert!(session.feed_of(160).is_empty());
        // The ring comes whole, newest first; then the one line that is new, and a line that was told twice is kept once.
        server.say(&Reply::Feed { pane: 160, events: vec![line(2, 162, FeedKind::Waiting, 5), line(1, 162, FeedKind::Started, 60)] });
        assert_eq!(news_within(&mut news, 1), vec![News::Feed(160)]);
        server.say(&Reply::Feed { pane: 160, events: vec![line(3, 162, FeedKind::Finished, 0)] });
        server.say(&Reply::Feed { pane: 160, events: vec![line(3, 162, FeedKind::Finished, 0)] });
        assert_eq!(news_within(&mut news, 2), vec![News::Feed(160), News::Feed(160)]);
        let kept = session.feed_of(160);
        assert_eq!(kept.iter().map(|told| (told.event.n, told.event.kind)).collect::<Vec<_>>(), [(3, FeedKind::Finished), (2, FeedKind::Waiting), (1, FeedKind::Started)]);
        assert!(kept[0].at > kept[2].at, "the newest happened last by this computer's clock too");
        assert!(session.feed_of(161).is_empty());
        // The mark taken away by another window: the lines go, and they are asked for again when it is marked again.
        server.say(&Reply::Manager { pane: 160, on: false });
        assert_eq!(news_within(&mut news, 1), vec![News::Manager { pane: 160, on: false }]);
        assert!(session.feed_of(160).is_empty());
        server.say(&Reply::Manager { pane: 160, on: true });
        assert_eq!(news_within(&mut news, 1), vec![News::Manager { pane: 160, on: true }]);
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(heard.contains(&Heard::Request(0, Request::Feed { pane: 160 })), "{heard:?}");
        // A pane that goes takes its feed with it.
        server.say(&Reply::Feed { pane: 160, events: vec![line(4, 162, FeedKind::Ended, 0)] });
        assert_eq!(news_within(&mut news, 1), vec![News::Feed(160)]);
        server.say(&Reply::Gone { pane: 160 });
        assert_eq!(news_within(&mut news, 1), vec![News::Gone(160)]);
        assert!(session.feed_of(160).is_empty());
    }

    #[test]
    fn a_pane_put_under_another_is_asked_of_the_server_and_the_family_is_drawn_again_when_the_server_says_so() {
        let server = fake(47);
        lock(&server.panes).extend([info(170, Some("lead")), info(171, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        session.adopt(171, 170);
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(heard.contains(&Heard::Request(0, Request::Adopt { pane: 171, parent: 170 })), "{heard:?}");
        // Nothing changes here until the server says it did: it may refuse.
        assert_eq!(session.parent_pane(171), None);
        server.say(&Reply::Parent { pane: 171, parent: Some(170) });
        assert_eq!(news_within(&mut news, 1), vec![News::Parent(171)]);
        assert_eq!(session.parent_pane(171), Some(170));
        // A pane that has no parent any more (told by another window): drawn again as well.
        server.say(&Reply::Parent { pane: 171, parent: None });
        assert_eq!(news_within(&mut news, 1), vec![News::Parent(171)]);
        assert_eq!(session.parent_pane(171), None);
        // What the server refuses with is what the row of the manager says.
        server.say(&Reply::Refused { parent: 170, message: "refused: pane 170 is under pane 171 already".into() });
        assert_eq!(news_within(&mut news, 1), vec![News::Refused(170)]);
        assert!(crate::asked::refusal_of(170).is_some());
        crate::asked::clear_refusal(170);
    }

    #[test]
    fn a_pane_that_goes_under_another_manager_takes_its_lines_out_of_the_feed_that_this_window_kept_of_the_one_it_left() {
        use crate::wire::{FeedEvent, FeedKind};
        let line = |n: u64, pane: u32, kind: FeedKind| FeedEvent { n, pane, name: String::new(), kind, ago: 0, took: None, said: None };
        let server = fake(49);
        let (mut lead, mut other) = (info(190, Some("lead")), info(191, Some("other")));
        (lead.manager, other.manager) = (true, true);
        lock(&server.panes).extend([lead, other, info(192, Some("builder")), info(193, Some("tester"))]);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        server.say(&Reply::Parent { pane: 192, parent: Some(190) });
        server.say(&Reply::Parent { pane: 193, parent: Some(190) });
        server.say(&Reply::Feed { pane: 190, events: vec![line(3, 192, FeedKind::Waiting), line(2, 193, FeedKind::Started), line(1, 192, FeedKind::Started)] });
        server.say(&Reply::Feed { pane: 191, events: vec![line(1, 192, FeedKind::Finished)] });
        assert_eq!(news_within(&mut news, 4).len(), 4);
        let numbers = |manager: u32| session.feed_of(manager).iter().map(|told| told.event.n).collect::<Vec<_>>();
        assert_eq!((numbers(190), numbers(191)), (vec![3, 2, 1], vec![1]));
        // 192 goes under 191: what 190's feed said of it goes (the server did the same in its ring), the other pane's lines stay, and the
        // lines in the feed of the manager it goes under are what that manager was told.
        server.say(&Reply::Parent { pane: 192, parent: Some(191) });
        assert_eq!(news_within(&mut news, 1), vec![News::Parent(192)]);
        assert_eq!(session.parent_pane(192), Some(191));
        assert_eq!((numbers(190), numbers(191)), (vec![2], vec![1]));
        // A pane that was begun by a manager is no move, and takes no line out of any feed.
        server.say(&Reply::Parent { pane: 194, parent: Some(190) });
        assert_eq!(news_within(&mut news, 1), vec![News::Parent(194)]);
        assert_eq!((numbers(190), numbers(191)), (vec![2], vec![1]));
    }

    #[test]
    fn a_server_that_does_not_say_it_reads_managers_is_sent_none_of_their_requests_until_it_is_one_that_does() {
        // The welcome of a server from before the managers has no word of them: it hangs up on a request it cannot read, and a window
        // that mends the link and sends it again would be in a loop. So none of the three is sent, and no mark is made that it cannot keep.
        let server = fake(48);
        server.manager.store(false, Ordering::SeqCst);
        lock(&server.panes).extend([info(180, Some("lead")), info(181, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 180);
        assert!(!session.serves_managers());
        session.set_manager(180, true);
        session.set_manager(180, false);
        session.adopt(181, 180);
        session.request(&Request::Feed { pane: 180 });
        assert!(!session.is_manager(180), "a mark that the server cannot keep is not shown");
        // The proof that they were left unsent, and are not only late: what goes after them is heard, and they are not there before it.
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        let sent: Vec<_> = heard.iter().filter(|heard| matches!(heard, Heard::Request(_, request) if request.needs_manager())).collect();
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!heard.contains(&Heard::Hello(1)), "the server was not hung up on and called back: {heard:?}");

        // The same server is replaced by one that says it, while the window is still there: the link is mended, the word is read again,
        // and the requests go as they always did.
        server.manager.store(true, Ordering::SeqCst);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert!(session.serves_managers());
        session.set_manager(181, true);
        session.adopt(181, 180);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(1, Request::Manager { pane: 181, on: true })), "{heard:?}");
        assert!(heard.contains(&Heard::Request(1, Request::Adopt { pane: 181, parent: 180 })), "{heard:?}");
        assert!(session.is_manager(181));
    }

    #[test]
    fn a_server_that_does_not_say_it_parks_is_sent_no_park_request_until_it_is_one_that_does() {
        // The welcome of a server from before parking has no word of it: it hangs up on a request it cannot read, and a window that mends the
        // link and sends it again would be in a loop. So none is sent: the pile is the window's own, and is saved in its layout.
        let server = fake(52);
        server.park.store(false, Ordering::SeqCst);
        lock(&server.panes).extend([info(210, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 210);
        assert!(!session.serves_park());
        session.set_parked(210, true);
        session.request(&Request::Park { pane: 210, on: true });
        // The proof that it was left unsent, and is not only late: what goes after it is heard, and it is not there before it.
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        let sent: Vec<_> = heard.iter().filter(|heard| matches!(heard, Heard::Request(_, request) if request.needs_park())).collect();
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!heard.contains(&Heard::Hello(1)), "the server was not hung up on and called back: {heard:?}");

        // The same server is replaced by one that says it, while the window is still there: the link is mended, the word is read again, and
        // the request goes as it should.
        server.park.store(true, Ordering::SeqCst);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert!(session.serves_park());
        session.set_parked(210, true);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(1, Request::Park { pane: 210, on: true })), "{heard:?}");
    }

    #[test]
    fn a_server_that_does_not_say_it_reads_float_is_sent_none_until_it_is_one_that_does() {
        // The welcome of a server from before the floating panes has no `reads`: a request that it cannot read would end the conversation, and
        // a window that mends the link and sends it again would be in a loop. `cursio ps` of such a server does not say what floats.
        let server = fake(53);
        server.park.store(false, Ordering::SeqCst);
        lock(&server.panes).extend([info(220, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 220);
        assert!(!session.serves(wire::READS_FLOAT));
        session.set_floating(220, true);
        session.request(&Request::Float { pane: 220, on: true });
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        let sent: Vec<_> = heard.iter().filter(|heard| matches!(heard, Heard::Request(_, request) if request.needs_read().is_some())).collect();
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!heard.contains(&Heard::Hello(1)), "the server was not hung up on and called back: {heard:?}");
        // The same server is replaced by one that says it: the word is read again, and the request goes.
        server.park.store(true, Ordering::SeqCst);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert!(session.serves(wire::READS_FLOAT));
        session.set_floating(220, true);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(1, Request::Float { pane: 220, on: true })), "{heard:?}");
    }

    #[test]
    fn a_restart_is_sent_only_to_a_server_that_says_it_reads_it_and_never_to_a_link_that_is_being_mended() {
        // As the float: the welcome of a server from before has no word for it, and a request that it cannot read would end the conversation.
        let server = fake(54);
        server.park.store(false, Ordering::SeqCst);
        lock(&server.panes).extend([info(230, None)]);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 230);
        assert!(!session.serves(wire::READS_RESTART) && !session.can_restart());
        assert!(!session.restart_shell(230), "nothing is sent, and the caller is told so");
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(0, Request::List)), "{heard:?}");
        let sent: Vec<_> = heard.iter().filter(|heard| matches!(heard, Heard::Request(_, Request::Restart { .. }))).collect();
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!heard.contains(&Heard::Hello(1)), "the server was not hung up on and called back: {heard:?}");
        // The same server is replaced by one that says it: the word is read again, and the request goes.
        server.park.store(true, Ordering::SeqCst);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert!(session.serves(wire::READS_RESTART) && session.can_restart());
        assert!(session.restart_shell(230));
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(1, Request::Restart { pane: 230 })), "{heard:?}");
        // While the link is being mended nothing is queued for later: a restart that came out of a stale menu would end a shell that the person
        // no longer meant to end.
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert!(!session.can_restart() && !session.restart_shell(230));
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnected"));
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(!heard.iter().any(|heard| matches!(heard, Heard::Request(_, Request::Restart { .. }))), "never sent late: {heard:?}");
    }

    #[test]
    fn marking_a_manager_or_adopting_while_the_connection_is_down_is_refused_and_never_sent_late() {
        let server = fake(50);
        let mut lead = info(200, Some("lead"));
        lead.manager = true;
        lock(&server.panes).extend([lead, info(201, Some("other")), info(202, Some("worker"))]);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 200);
        assert!(session.is_manager(200) && !session.is_manager(201));

        // Cut the connection and keep the server down while the person tries to mark/unmark a manager and adopt a pane.
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));

        session.set_manager(200, false);
        session.set_manager(201, true);
        session.adopt(202, 200);
        assert!(
            session.is_manager(200) && !session.is_manager(201),
            "marks are refused while the connection is down"
        );
        assert_eq!(session.parent_pane(202), None);

        // Bring the server back: none of those requests is sent late on reconnect.
        let _ = server.heard_within(Duration::from_millis(50));
        server.up.store(true, Ordering::SeqCst);
        session.reconnect_now();
        assert_eq!(next(&mut pane), Some("reconnected"));
        session.request(&Request::List);
        let heard = server.heard_within(Duration::from_millis(500));
        assert!(heard.contains(&Heard::Request(1, Request::List)), "{heard:?}");
        assert!(
            !heard.iter().any(|h| matches!(
                h,
                Heard::Request(_, Request::Manager { .. } | Request::Adopt { .. })
            )),
            "neither Manager nor Adopt is sent late when the connection comes back: {heard:?}"
        );
        assert!(session.is_manager(200) && !session.is_manager(201));
    }

    #[test]
    fn an_unmarked_parent_with_children_is_asked_for_its_feed_on_connect_and_when_a_child_is_linked() {
        let server = fake(51);
        let lead = info(210, Some("unmarked-lead"));
        let mut kid = info(211, Some("worker"));
        kid.parent = Some(210);
        lock(&server.panes).extend([lead, kid, info(212, Some("grandkid"))]);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        assert!(!session.is_manager(210));
        assert_eq!(session.parent_pane(211), Some(210));
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(
            heard.contains(&Heard::Request(0, Request::Feed { pane: 210 })),
            "unmarked parent with a child is asked for its feed on connect: {heard:?}"
        );
        assert!(!heard.contains(&Heard::Request(0, Request::Feed { pane: 211 })), "{heard:?}");

        // When pane 211 later becomes a parent of 212 (`Reply::Parent`), its feed is asked for too.
        server.say(&Reply::Parent { pane: 212, parent: Some(211) });
        assert_eq!(news_within(&mut news, 1), vec![News::Parent(212)]);
        let heard = server.heard_within(Duration::from_millis(400));
        assert!(
            heard.contains(&Heard::Request(0, Request::Feed { pane: 211 })),
            "unmarked pane that gains a child is asked for its feed: {heard:?}"
        );
    }

    #[test]
    fn subagent_wake_notifies_parent_pane_and_surfaces_ask_and_close_subtree_stops_descendants() {
        // The asks of the parents are kept for the whole process (`asked`), and the server's test of the same names its panes 10
        // to 12: these have panes of their own, so that the two tests do not clear each other's asks when they run together.
        let server = fake(42);
        let session = server.session(Duration::from_secs(2));
        let (_parent_sink, mut parent_rx) = looked_at(&session, 110);

        session.spawn(Spawn { parent_pane: None, ..spawn(110) });
        session.spawn(Spawn { parent_pane: Some(110), ..spawn(111) });
        session.spawn(Spawn { parent_pane: Some(111), ..spawn(112) });

        assert_eq!(session.parent_pane(111), Some(110));
        assert_eq!(session.parent_pane(112), Some(111));
        assert_eq!(session.subtree_panes(110), vec![110, 111, 112]);

        let wake = wire::SubagentWake {
            background: 0,
            parent_pane: 110,
            child_pane: 111,
            child_name: Some("worker-111".into()),
            state: wire::AgentState::Waiting,
            message: Some("Needs approval".into()),
            ask: Some("Allow file write?".into()),
            report: None,
            waited: false,
        };
        server.say(&Reply::SubagentWake(wake.clone()));

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        let mut saw_notice = false;
        while Instant::now() < until {
            // fix14_manager_words: the notification says the sentence of the Thread's note, titled by the agent (it said `Subagent pane 111
            // (worker-111) needs input: ...` under `Subagent pane 111`).
            if let Ok(Incoming::Notice(notice)) = parent_rx.try_recv()
                && notice.body == "worker-111 needs you: Allow file write?"
                && notice.title.as_deref() == Some("worker-111")
            {
                saw_notice = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(saw_notice, "parent pane sink should receive subagent wake notice");
        assert_eq!(session.subagent_wakes_for(110), vec![wake]);
        assert_eq!(
            crate::asked::subagent_ask_for(110).as_deref(),
            Some("pane 111 (worker-111): Allow file write?")
        );

        // Closing the parent's subtree terminates descendants in bottom-up order and clears asks.
        let closed = session.close_subtree(110);
        assert_eq!(closed, vec![112, 111, 110]);
        assert!(session.parent_pane(111).is_none());
        assert!(crate::asked::subagent_ask_for(110).is_none());
    }

    #[test]
    fn sink_feed_enqueues_chat_events_into_buffered_inbox_before_releasing_term_lock() {
        let (tx, _rx) = unbounded();
        let inbox = Arc::new(Mutex::new(Vec::new()));
        let proxy = Proxy::buffered(tx, inbox.clone(), Arc::new(AtomicBool::new(false)));
        let term = Arc::new(FairMutex::new(Term::new(
            Config::default(),
            &GridSize { cols: 80, rows: 24 },
            proxy.clone(),
        )));
        let sink = Sink::new(term, proxy);
        sink.hold_key(chat::Token::parse(KEY).unwrap());

        let user = r#"{"t":"user","text":"fix login flow"}"#;
        let said = r#"{"t":"said","text":"omp says: fix login flow","fresh":true}"#;
        let mut combined = printed(&format!("{KEY};{user}"));
        combined.extend_from_slice(&printed(&format!("{KEY};{said}")));
        combined.extend_from_slice(b"omp says: fix login flow\r\n");
        sink.feed(&combined);

        let events = std::mem::take(&mut *lock(&inbox));
        let chats: Vec<String> = events
            .into_iter()
            .filter_map(|inc| match inc {
                Incoming::Chat(json) => Some(json),
                _ => None,
            })
            .collect();
        assert_eq!(chats, vec![user.to_string(), said.to_string()]);
    }

    #[test]
    fn panes_reply_records_parent_panes_before_announcing_launched_children() {
        let server = fake(42);
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        session.shared.lists_wanted.store(1, Ordering::Release);

        let k1 = wire::LAUNCHED_FROM;
        let k2 = wire::LAUNCHED_FROM + 1;
        let mut first = info(k1, Some("omp-1"));
        first.parent = Some(4);
        let mut second = info(k2, Some("omp-2"));
        second.parent = Some(4);
        server.say(&Reply::Panes(vec![info(4, Some("omp")), first.clone(), second.clone()]));

        assert_eq!(
            news_within(&mut news, 2),
            vec![News::Appeared(Box::new(first)), News::Appeared(Box::new(second))],
        );
        assert_eq!(session.parent_pane(k1), Some(4));
        assert_eq!(session.parent_pane(k2), Some(4));
    }

    // ---- a computer that does not answer (the quiet chip), and how long an answer takes ----------------------------------

    /// A session on a far computer that does not look at it by itself (a minute of quiet before the heartbeat) and has the waits of a test: a
    /// question has no answer for 150 ms before it is said, and a key asks after 100 ms of silence.
    fn quiet_session(server: &Fake) -> Session {
        let session = server.far_session(Duration::from_secs(60), Duration::from_secs(60));
        *lock(&session.shared.feel.waits) = (Duration::from_millis(150), Duration::from_millis(100));
        session
    }

    /// How many times the server was asked for the list of its panes, which is the one question that is put to it.
    fn lists(heard: &[Heard]) -> usize {
        heard.iter().filter(|item| matches!(item, Heard::Request(_, Request::List))).count()
    }

    fn inputs(heard: &[Heard]) -> usize {
        heard.iter().filter(|item| matches!(item, Heard::Input(..))).count()
    }

    #[test]
    fn a_key_typed_to_a_silent_computer_asks_it_something_and_the_chip_comes_when_nothing_answers_and_goes_with_the_first_word() {
        let server = fake(3);
        let session = quiet_session(&server);
        let mut news = session.news();
        server.heard_within(Duration::from_millis(100));
        // The computer has said nothing for longer than a key waits before it asks, and from now on it answers nothing.
        std::thread::sleep(Duration::from_millis(150));
        server.silent.store(true, Ordering::SeqCst);
        assert!(session.input(5, b"a"));
        assert!(session.input(5, b"b"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!((lists(&heard), inputs(&heard)), (1, 2), "one question however many keys, and every key sent: {heard:?}");
        // The question has had no answer for a few moments: the window says so, and nothing else changes.
        assert_eq!(news_within(&mut news, 1), vec![News::Quiet(true)]);
        assert!(session.is_quiet());
        assert_eq!(session.condition(), Condition::Up, "a quiet link is an up link");
        std::thread::sleep(Duration::from_millis(500));
        assert!(session.is_quiet(), "and it stays so until something is heard");
        assert_eq!(session.condition(), Condition::Up, "a key never moves the cut: only the heartbeat's own question does");
        assert!(!server.heard_within(Duration::from_millis(50)).iter().any(|item| matches!(item, Heard::Hello(_))), "no new conversation is made for it");
        // The first word from the computer ends it, whatever the word is: nothing is asked again, nothing is resynced.
        server.say(&Reply::Panes(Vec::new()));
        assert_eq!(news_within(&mut news, 1), vec![News::Quiet(false)]);
        assert!(!session.is_quiet());
        assert!(!server.heard_within(Duration::from_millis(100)).iter().any(|item| matches!(item, Heard::Hello(_) | Heard::Request(_, Request::Attach { .. }))));
    }

    #[test]
    fn a_computer_that_has_just_been_heard_is_not_asked_when_a_key_is_typed_and_is_never_called_quiet() {
        let server = fake(3);
        let session = quiet_session(&server);
        *lock(&session.shared.feel.waits) = (Duration::from_millis(150), Duration::from_secs(5));
        // It was measured a moment ago, and it has been heard from since the window opened.
        lock(&session.shared.feel.trip).at = Some(Instant::now());
        server.heard_within(Duration::from_millis(100));
        for _ in 0..5 {
            assert!(session.input(5, b"x"));
        }
        let heard = server.heard_within(Duration::from_millis(400));
        assert_eq!((lists(&heard), inputs(&heard)), (0, 5), "{heard:?}");
        assert!(!session.is_quiet());
    }

    #[test]
    fn a_server_on_this_mac_is_never_asked_after_a_key_and_has_no_round_trip() {
        let server = fake(3);
        let session = server.session(Duration::from_secs(2));
        server.heard_within(Duration::from_millis(100));
        lock(&session.shared.pulse).heard = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        assert!(session.input(5, b"x"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!((lists(&heard), inputs(&heard)), (0, 1), "{heard:?}");
        assert_eq!(session.round_trip(), None);
        assert!(!session.is_quiet());
    }

    #[test]
    fn the_round_trip_is_what_an_answer_took_and_is_taken_again_when_it_is_old_and_forgotten_when_it_is_older() {
        let server = fake(3);
        server.delay.store(120, Ordering::SeqCst);
        let session = quiet_session(&server);
        // Only the age of the last measure asks for another here, not the silence of the computer.
        *lock(&session.shared.feel.waits) = (Duration::from_millis(150), Duration::from_secs(5));
        assert_eq!(session.round_trip(), None, "nothing is known before a key is typed");
        server.heard_within(Duration::from_millis(100));
        assert!(session.input(5, b"a"));
        let measured = |session: &Session| {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
            while session.round_trip().is_none() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            session.round_trip()
        };
        let took = measured(&session).expect("the answer was timed");
        assert!(took >= Duration::from_millis(100) && took < Duration::from_millis(900), "{took:?}");
        assert_eq!(lists(&server.heard_within(Duration::from_millis(200))), 1);
        // Another key a moment later does not ask again: the measure is fresh.
        for _ in 0..3 {
            session.input(5, b"b");
        }
        assert_eq!(lists(&server.heard_within(Duration::from_millis(300))), 0);
        // One that is nine seconds old is not old yet: a key typed now does not ask again (it is every ten seconds, and not every nine).
        lock(&session.shared.feel.trip).at = Some(Instant::now().checked_sub(Duration::from_secs(9)).unwrap());
        session.input(5, b"9");
        assert_eq!(lists(&server.heard_within(Duration::from_millis(300))), 0, "nine seconds is not ten");
        // One that is more than ten seconds old is taken again at the next key, and the new one counts for a third of the answer.
        let old = Instant::now().checked_sub(Duration::from_secs(11)).unwrap();
        lock(&session.shared.feel.trip).at = Some(old);
        session.input(5, b"c");
        assert_eq!(lists(&server.heard_within(Duration::from_millis(400))), 1);
        assert!(lock(&session.shared.feel.trip).at.unwrap() > old, "the new answer was timed");
        assert!(session.round_trip().is_some());
        // And a measure that is more than a minute old is no longer believed.
        lock(&session.shared.feel.trip).at = Some(Instant::now().checked_sub(Duration::from_secs(61)).unwrap());
        assert_eq!(session.round_trip(), None);
    }

    #[test]
    fn the_link_is_not_asked_a_second_question_while_one_has_no_answer_and_a_cut_forgets_it() {
        let server = fake(3);
        let session = quiet_session(&server);
        server.heard_within(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(150));
        server.silent.store(true, Ordering::SeqCst);
        for _ in 0..4 {
            session.input(5, b"k");
            std::thread::sleep(Duration::from_millis(120));
        }
        let heard = server.heard_within(Duration::from_millis(100));
        assert_eq!(lists(&heard), 1, "the question that has no answer is the only one: {heard:?}");
        assert!(lock(&session.shared.feel.trip).asked.is_some());
        // The link is cut and picked up again: the question that was out is not answered on the new one, and does not stop a new one.
        server.silent.store(false, Ordering::SeqCst);
        session.sever();
        assert!(server.heard_within(Duration::from_secs(2)).contains(&Heard::Hello(1)));
        assert!(lock(&session.shared.feel.trip).asked.is_none());
    }

    #[test]
    fn retry_now_cuts_a_link_that_does_not_answer_and_picks_it_up_at_once() {
        let server = fake(3);
        let session = quiet_session(&server);
        let mut news = session.news();
        server.heard_within(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(150));
        server.silent.store(true, Ordering::SeqCst);
        session.input(5, b"a");
        assert_eq!(news_within(&mut news, 1), vec![News::Quiet(true)]);
        server.silent.store(false, Ordering::SeqCst);
        session.reconnect_now();
        // The pulse waits 60 s before it would cut a link by itself, so a new conversation within 2 s is the button's doing.
        assert!(server.heard_within(Duration::from_secs(2)).contains(&Heard::Hello(1)), "a new conversation, not a wait for the old one");
        // The chip is gone before the banner of the link that is being mended comes, and the link ends up as it was.
        let told = news_within(&mut news, 3);
        assert_eq!(told, vec![News::Quiet(false), News::Link(Condition::Mending { tries: 1 }), News::Link(Condition::Up)]);
        assert!(!session.is_quiet());
    }

    #[test]
    fn retry_now_on_a_link_that_answers_only_wakes_the_wait_and_cuts_nothing() {
        let server = fake(3);
        let session = quiet_session(&server);
        server.heard_within(Duration::from_millis(100));
        session.reconnect_now();
        assert!(!server.heard_within(Duration::from_millis(300)).iter().any(|item| matches!(item, Heard::Hello(_))));
        assert_eq!(session.condition(), Condition::Up);
    }

    /// What a window says of itself to its server, and what it makes of the count that comes back (b3716).
    mod away;

    /// What a window does with a link that was lost while it was away, when it comes to the front (`Session::pick_up_if_lost`).
    mod front;
    mod appearance;
}

/// What a window is asked while a program prints a great deal (r3 of `build82_terminal_feel`): one wake for a burst, and nothing lost.
#[cfg(test)]
#[path = "session_burst_tests.rs"]
mod burst_tests;

/// A picture of a pane that is put in by pieces: a piece that ends in the middle of a letter, and the letters after it (`Sink::restore`).
#[cfg(test)]
#[path = "session_restore_letters_tests.rs"]
mod restore_letters_tests;

/// The far ends of the hostile tests of a Computer's wire, and the tests by topic (`night_computer_wire_hostile`).
#[cfg(test)]
#[path = "session_hostile_kit.rs"]
mod hostile_kit;

/// Text before the first frame, and what ssh and the far end say when the connection is refused.
#[cfg(test)]
#[path = "session_hostile_banner_tests.rs"]
mod hostile_banner_tests;

/// What a window does with a line that turns hostile after the first frame, and with a server of another build.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_hostile_stream_tests.rs"]
mod hostile_stream_tests;

/// Looking for a computer again and again, a computer that is dead, and the leaks of a thousand sessions.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_hostile_reconnect_tests.rs"]
mod hostile_reconnect_tests;

/// A line that is slow but brings the picture of a pane all the time, and a first connection that is refused once (b469).
#[cfg(test)]
#[path = "session_slow_snapshot_tests.rs"]
mod slow_snapshot_tests;

/// A pane that prints faster than a slow window reads is not held up by it, and the window is not cut for it (b480).
#[cfg(test)]
#[path = "session_slow_busy_pane_tests.rs"]
mod slow_busy_pane_tests;
/// A picture that a program names by a file: said when it is refused, and not asked of a pane of another computer (`fix150`, b461).
#[cfg(test)]
#[path = "session_kitty_files_tests.rs"]
mod kitty_files_tests;

/// Where the cursor is after a picture: past it, as in a terminal that shows pictures (b569).
#[cfg(test)]
#[path = "session_image_cursor_tests.rs"]
mod image_cursor_tests;

/// The end of the standalone server: that a window waits for its key file to be gone (`shutdown_and_wait`), and says so when it gives up.
#[cfg(test)]
#[path = "session_end_tests.rs"]
mod end_tests;

/// The build that a server names in its welcome, and what a window makes of it (`server_build`, `server_build_against`).
#[cfg(test)]
#[path = "session_build_tests.rs"]
mod build_tests;

/// The window's part of the server turning into this build in place: what it keeps while the server turns, what it asks, asks again and says to the row of About (`Turning`, `ask_to_turn`, `heard_swap`).
#[cfg(test)]
#[path = "session_turn_tests.rs"]
mod turn_tests;

/// The press of End all panes on a server that does not end when it is asked: told by a signal, then killed, with a real program that hears nothing (`end_server`).
#[cfg(all(test, unix))]
#[path = "session_end_server_tests.rs"]
mod end_server_tests;

/// What a window is told while a program rings the bell or asks of its terminal a great many times: one bell for a stretch, nothing for what only the server answers.
#[cfg(test)]
#[path = "session_bell_tests.rs"]
mod bell_tests;

/// What a pane's Thread at rest wakes the window for: a heartbeat that comes alone wakes it for nothing, and anything that comes with it wakes it as it did (`Sink::feed`).
#[cfg(test)]
#[path = "session_beat_tests.rs"]
mod beat_tests;

/// The clock of the row that says a server turns: how long a server that was asked, or said that it begins, is waited for when it says nothing more (`turn_unanswered`, `turn_at`).
#[cfg(test)]
#[path = "session_turn_clock_tests.rs"]
mod turn_clock_tests;

/// What a window shows of a pane when the server's picture of it is put in again while a program is in the middle of a letter, a sequence or a string: the cut at every byte, and after a line that was mended (`Sink::restore`).
#[cfg(test)]
#[path = "session_replay_split_tests.rs"]
mod replay_split_tests;

/// Who is told what the server says of a number that two panes of the window have had, when the one that went is closed after the one that has it now was shown (`Session::unregister_sink`).
#[cfg(test)]
#[path = "session_sink_owner_tests.rs"]
mod sink_owner_tests;
