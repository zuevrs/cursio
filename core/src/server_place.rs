//! A start that every place for helpers refuses, held by the server and not refused (`Request::Queues`).
//!
//! The cap on helpers (`orchestration.max_children`) counts the ones at work, and a helper at work ends, so a start that finds every place taken has only to wait. The command line used to do the waiting
//! by itself: it asked again every two seconds and laid a ticket in a folder to keep the order (`control/place_queue.rs`, `place_line.rs`), and it said nothing of where it stood but on its own screen. A command
//! line that says `Request::Queues` (a server that says `queued` in its welcome reads it) is held here instead. Its `Launch` is not refused: the start is told `Reply::Queued` (how many starts of the same
//! Manager asked before it, how many helpers are at work), looked at quietly every second, and answered when a place is free, when the patience that the command line said has passed, or when its
//! connection is gone.
//!
//! The starts of one Manager go in the order that they asked. The line is kept here, in memory, and each start in it belongs to its connection: a start that is killed leaves the line with its connection, at once, and
//! no ticket outlives its owner. A start that finds no one waiting and a place free goes at once and is never in the line. The windows are told of the refusal once, when the wait begins, and not at each look.
//!
//! A window cannot be held the same way: the server reads one request at a time from a connection, so a start that waited on the window's own connection would stop what it types for as long as the wait lasts. A window
//! that says `Request::QueuesApart` has its starts that carry a key and name a Manager held in a thread of the server's own, one at a time, and told by the key (`Reply::Start`). The thread waits in the same line,
//! with the same looks, as a command line's start, and is over when its window is gone: a start of a window that has left is never made, whatever place came free, and leaves no ticket behind.

use super::*;
use crate::wire::{Reply, StartNews};

/// How long between two looks at the places. Nothing but this one thread looks for the start that waits, so it is shorter than the two seconds that a command line took.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How often a start that waits says that it still does, when nothing about where it stands has changed.
const SAY_EVERY: Duration = Duration::from_secs(60);

/// The longest that a connection may ask to be held for a place: an hour, which nothing may take over (a start that waits longer is a fault of the plan and not of the wait).
const MOST_PATIENCE: u32 = 60 * 60;

/// The most starts of one window that the server holds in threads of their own at once (`Request::QueuesApart`): a start that asks while another of the same window waits is made or refused at once, as it was before a start could wait.
const MOST_APART: usize = 1;

/// What a start is refused with when its connection ended while it waited for a place.
const GONE: &str = "the connection ended while the start waited for a place";

/// What the server keeps of the starts that wait for a place.
#[derive(Default)]
pub(super) struct PlaceBook {
    /// The connections (by `Client::id`) that said `Request::Queues` on the connection they have now, and the seconds that each is willing to wait for a place.
    readers: HashMap<u64, u32>,
    /// The windows (by `Client::id`) that said `Request::QueuesApart` on the connection they have now, with what the server holds apart for each.
    apart: HashMap<u64, Apart>,
    /// The starts that wait, oldest first.
    rows: Vec<Row>,
    /// The number of the last row that was made: the next one is the one after.
    last: u64,
}

/// What the server keeps of a window that said `Request::QueuesApart`.
struct Apart {
    /// The seconds that the window is willing to wait for a place.
    patience: u32,
    /// The starts of it that wait in a thread of their own, by their keys, with where each stood when the window was last told (none before the first word).
    held: Vec<(String, Option<Standing>)>,
}

/// What `PlaceBook::take_apart` says of a start that a window asks to have held.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Taking {
    /// The start is held now: a thread of its own waits for it.
    Taken,
    /// A start with this key waits already: it is one start, and where it stands is told again.
    Again(Option<Standing>),
    /// The window has as many starts held as one connection may (`MOST_APART`): this one is made or refused at once.
    Busy,
}

/// One start that waits.
struct Row {
    ticket: u64,
    /// The connection that made the start, whose end ends the wait.
    client: u64,
    /// The Manager that the start is for: the places are its own, and so is the line.
    parent: u32,
}

impl PlaceBook {
    /// Whether any start waits for a place, held for a command line or apart for a window: the server does not turn into another build while one does, for its connection would end and the start with it (`server_swap`).
    #[cfg(unix)]
    pub(super) fn any_waiting(&self) -> bool {
        !self.rows.is_empty() || self.apart.values().any(|apart| !apart.held.is_empty())
    }

    /// Whether no start of the Manager `parent` waits.
    pub(super) fn is_clear(&self, parent: u32) -> bool {
        !self.rows.iter().any(|row| row.parent == parent)
    }

    /// Whether the start `ticket` is the first of the starts that wait for its Manager's places.
    pub(super) fn is_first(&self, ticket: u64) -> bool {
        let Some(parent) = self.rows.iter().find(|row| row.ticket == ticket).map(|row| row.parent) else { return false };
        self.rows.iter().find(|row| row.parent == parent).is_some_and(|first| first.ticket == ticket)
    }

    /// A start of `client` for the Manager `parent` takes the end of the line, and its number.
    pub(super) fn join(&mut self, client: u64, parent: u32) -> u64 {
        self.last += 1;
        self.rows.push(Row { ticket: self.last, client, parent });
        self.last
    }

    /// How many starts of the same Manager asked before `ticket` and still wait.
    pub(super) fn ahead(&self, ticket: u64) -> u32 {
        let Some(parent) = self.rows.iter().find(|row| row.ticket == ticket).map(|row| row.parent) else { return 0 };
        u32::try_from(self.rows.iter().filter(|row| row.parent == parent && row.ticket < ticket).count()).unwrap_or(u32::MAX)
    }

    /// The start `ticket` is over, made or not to be made: its turn goes to the next.
    pub(super) fn leave(&mut self, ticket: u64) {
        self.rows.retain(|row| row.ticket != ticket);
    }

    /// A connection ended: what it said of itself goes, and so does every start of it that was in the line or held apart.
    pub(super) fn forget(&mut self, client: u64) {
        self.readers.remove(&client);
        self.apart.remove(&client);
        self.rows.retain(|row| row.client != client);
    }

    /// The seconds that `client` said it would wait for a place, none for a connection that did not say `Request::Queues`.
    pub(super) fn patience_of(&self, client: u64) -> Option<u32> {
        self.readers.get(&client).copied()
    }

    /// A window said `Request::QueuesApart`: its starts that carry a key are held apart for as long as it is willing to wait. A window says it again with each press, so what it already has held stays.
    pub(super) fn declare_apart(&mut self, client: u64, patience_secs: u32) {
        let patience = patience_secs.clamp(1, MOST_PATIENCE);
        self.apart.entry(client).and_modify(|apart| apart.patience = patience).or_insert(Apart { patience, held: Vec::new() });
    }

    /// The seconds that `client` said it would wait for a place apart, none for a connection that did not say `Request::QueuesApart`.
    pub(super) fn apart_patience_of(&self, client: u64) -> Option<u32> {
        self.apart.get(&client).map(|apart| apart.patience)
    }

    /// A start of `client` with the key `key` asks to be held apart.
    pub(super) fn take_apart(&mut self, client: u64, key: &str) -> Taking {
        let Some(apart) = self.apart.get_mut(&client) else { return Taking::Busy };
        if let Some((_, standing)) = apart.held.iter().find(|(held, _)| held == key) {
            return Taking::Again(*standing);
        }
        if apart.held.len() >= MOST_APART {
            return Taking::Busy;
        }
        apart.held.push((key.to_string(), None));
        Taking::Taken
    }

    /// Where the held start `key` of `client` stands, as the window was last told.
    pub(super) fn said_apart(&mut self, client: u64, key: &str, standing: Standing) {
        let held = self.apart.get_mut(&client).and_then(|apart| apart.held.iter_mut().find(|(held, _)| held == key));
        if let Some((_, said)) = held {
            *said = Some(standing);
        }
    }

    /// The held start `key` of `client` is over, made or not: another may be held in its place.
    pub(super) fn let_go_apart(&mut self, client: u64, key: &str) {
        if let Some(apart) = self.apart.get_mut(&client) {
            apart.held.retain(|(held, _)| held != key);
        }
    }

    /// How many starts wait, for a test to count them.
    #[cfg(any(test, test_support))]
    pub(super) fn waiting(&self) -> usize {
        self.rows.len()
    }

    /// How many connections said `Request::Queues` and have not ended, for a test to count them.
    #[cfg(any(test, test_support))]
    pub(super) fn declared(&self) -> usize {
        self.readers.len()
    }

    /// How many starts are held apart, for a test to count them.
    #[cfg(any(test, test_support))]
    pub(super) fn held_apart(&self) -> usize {
        self.apart.values().map(|apart| apart.held.len()).sum()
    }

    /// How many connections said `Request::QueuesApart` and have not ended, for a test to count them.
    #[cfg(any(test, test_support))]
    pub(super) fn declared_apart(&self) -> usize {
        self.apart.len()
    }
}

/// Where a start that waits stands: what a command line is told (`Reply::Queued`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    /// How many starts of the same Manager asked before it and still wait.
    pub ahead: u32,
    /// How many helpers are at work, as the last refusal said (none before it was refused).
    pub working: u32,
}

/// Waits for this start's turn and a place: runs `attempt` when it is the first of the starts that wait for the Manager's places (or none waits) and, as long as the helpers at work refuse it for want of
/// a place, again after each `LOOK_EVERY`, until it is not refused so, `gone` says that the connection ended, or `patience` has passed. What `attempt` says in any other case is given back at once,
/// a start that was made and a refusal that no wait mends alike. `say` is told where the start stands when it begins to wait, whenever that changes and each minute; `pause` is the wait itself. Both are given so
/// that a test needs no clock. The start leaves the line however it ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn wait_held<T>(
    book: &Mutex<PlaceBook>,
    client: u64,
    parent: u32,
    patience: Duration,
    mut attempt: impl FnMut() -> Result<T, String>,
    mut gone: impl FnMut() -> bool,
    mut pause: impl FnMut(Duration),
    mut say: impl FnMut(Standing),
) -> Result<T, String> {
    let mut ticket: Option<u64> = None;
    let mut waited = Duration::ZERO;
    let mut refusal: Option<String> = None;
    let mut said: Option<(Duration, Standing)> = None;
    let result = loop {
        let may_go = match ticket {
            Some(ticket) => lock(book).is_first(ticket),
            None => lock(book).is_clear(parent),
        };
        if may_go {
            match attempt() {
                Err(message) if waits_for_a_place(&message) => {
                    refusal = Some(message);
                    if ticket.is_none() {
                        ticket = Some(lock(book).join(client, parent));
                    }
                }
                done => break done,
            }
        } else if ticket.is_none() {
            // Others wait for this Manager's places: this start takes the end of the line, and tries when it is the first.
            ticket = Some(lock(book).join(client, parent));
        }
        if gone() {
            break Err(GONE.to_string());
        }
        let ahead = ticket.map_or(0, |ticket| lock(book).ahead(ticket));
        if waited >= patience {
            break Err(gave_up(refusal.as_deref(), waited, ahead));
        }
        let standing = Standing { ahead, working: refusal.as_deref().and_then(refusal_count).unwrap_or(0) };
        if said.is_none_or(|(at, before)| before != standing || waited >= at + SAY_EVERY) {
            say(standing);
            said = Some((waited, standing));
        }
        pause(LOOK_EVERY);
        waited += LOOK_EVERY;
    };
    if let Some(ticket) = ticket {
        lock(book).leave(ticket);
    }
    result
}

/// The refusal as it is given back when no place came free: the server's own words, and how long the start waited (and for its turn, where starts that asked first stood before it). A start that
/// was never let to try has no words of the server's to give, and says what it waited for; it begins as every refusal of the caps does, so that a command line ends with the code for one (`wire::REFUSED`).
fn gave_up(refusal: Option<&str>, waited: Duration, ahead: u32) -> String {
    match (refusal, ahead) {
        (Some(refusal), 0) => format!("{refusal}; it waited {} for a place and none came free", span(waited)),
        (Some(refusal), ahead) => format!("{refusal}; it waited {} for its turn and a place, with {} before it, and none came free", span(waited), starts(ahead)),
        (None, ahead) => format!(
            "{}this start waited {} for its turn, with {} that asked before it still waiting for a place, and none came",
            wire::REFUSED,
            span(waited),
            starts(ahead.max(1))
        ),
    }
}

/// A number of starts, as a person says it.
fn starts(count: u32) -> String {
    if count == 1 { "1 start".to_string() } else { format!("{count} starts") }
}

/// A time in the words a person says it: whole minutes where it is a whole number of them, else seconds.
fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    match (seconds / 60, seconds % 60) {
        (0, 1) => "1 second".to_string(),
        (1, 0) => "1 minute".to_string(),
        (minutes, 0) if minutes > 1 => format!("{minutes} minutes"),
        _ => format!("{seconds} seconds"),
    }
}

/// Whether the other end of the connection has hung up: a look at the line that takes nothing off it and never waits. A line that has something to read, or that is quiet, is not hung up. The wait of a start
/// whose client has left is ended by it (`wait_held`), and not left to its turn or its patience alone.
#[cfg(unix)]
pub(super) fn peer_has_left(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut byte = 0_u8;
    // SAFETY: `recv` with `MSG_PEEK | MSG_DONTWAIT` takes nothing off the socket and never blocks; the buffer is one byte that lives for the call.
    let got = unsafe { libc::recv(stream.as_raw_fd(), (&raw mut byte).cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) };
    got == 0
}

/// The same look on Windows, where the connection is a port on the loopback and the system has no flag to peek without waiting: the line is asked whether it can be read and how many bytes it has (`os_query::socket_has_hung_up`).
#[cfg(windows)]
pub(super) fn peer_has_left(stream: &UnixStream) -> bool {
    stream.has_hung_up()
}

impl Server {
    /// A command line said `Request::Queues`: a start of this connection that every place refuses is held, for as long as the line is willing to wait (and no more than an hour).
    pub(super) fn queues_declared(&self, client: &Arc<Client>, patience_secs: u32) {
        lock(&self.place_book).readers.insert(client.id, patience_secs.clamp(1, MOST_PATIENCE));
    }

    /// A connection ended: the starts of it that waited for a place leave the line, so that the next goes.
    pub(super) fn forget_waiter(&self, client: u64) {
        lock(&self.place_book).forget(client);
    }

    /// `launch` for a connection that may be held (`Request::Queues`): a start under a Manager that every place refuses waits here, in the order the starts of that Manager asked, and is told where it
    /// stands. Any other start, and a connection that did not say it reads the news, is made or refused at once as it was.
    pub(super) fn launch_held(self: &Arc<Self>, client: &Arc<Client>, launch: Launch) -> Result<u32, String> {
        self.launch_held_with(client, launch, |spec, name| self.start(None, spec, name), std::thread::sleep)
    }

    /// `launch_held`, with the start of the pane and the wait between two looks given (a test starts a pane that has no terminal, and waits for no second).
    pub(super) fn launch_held_with(
        self: &Arc<Self>,
        client: &Arc<Client>,
        launch: Launch,
        starter: impl Fn(&Spawn, Option<String>) -> Result<(), String>,
        pause: impl FnMut(Duration),
    ) -> Result<u32, String> {
        let patience = lock(&self.place_book).patience_of(client.id);
        let (Some(patience), Some(parent)) = (patience, launch.parent_pane) else {
            return self.launch_with(launch, starter);
        };
        let told_windows = std::cell::Cell::new(false);
        let keyless = launch.idem.as_deref().map(str::trim).is_none_or(str::is_empty);
        wait_held(
            &self.place_book,
            client.id,
            parent,
            Duration::from_secs(u64::from(patience)),
            || match self.caps_quietly(parent) {
                // The look that `launch` takes tells every window of a refusal, which a start that waits would make every second: the windows are told once, when the wait begins (the row of the pane
                // says why it did not get a place yet), and the start is looked at here and made when a place is free. A start that passes the look, and any other refusal, goes through `launch_with` as
                // it always did, and so does a start that carries a key of idempotency: a repeat of one that is running is answered with its pane whatever the caps say.
                Err(message) if keyless && waits_for_a_place(&message) => {
                    if !told_windows.replace(true) {
                        self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
                    }
                    Err(message)
                }
                _ => self.launch_with(launch.clone(), &starter),
            },
            || peer_has_left(&client.stream),
            pause,
            |standing| {
                client.reply(&Reply::Queued { parent, ahead: standing.ahead, working: standing.working });
            },
        )
    }

    /// What the caps say of a start under `parent` now, said to no one.
    fn caps_quietly(&self, parent: u32) -> Result<(), String> {
        let config = config::Config::load().0;
        check_orchestration_caps(&config.orchestration, &self.relations(&config), Some(parent))
    }

    /// A window said `Request::QueuesApart`: its starts that carry a key and name a Manager are made or held by the server in a thread of its own, told by their keys (`Reply::Start`), for as long as the window is willing
    /// to wait (and no more than an hour).
    pub(super) fn queues_apart_declared(&self, client: &Arc<Client>, patience_secs: u32) {
        lock(&self.place_book).declare_apart(client.id, patience_secs);
    }

    /// The key, the Manager and the seconds of patience of a start that a window has held apart, none for any other start: a connection that did not say `Request::QueuesApart`, a start with no key (the window could not tell
    /// which start an answer is about) and a start with no Manager (it has no places to wait for).
    fn apart_start(&self, client: &Client, launch: &Launch) -> Option<(String, u32, u32)> {
        let key = launch.idem.as_deref().filter(|key| !key.trim().is_empty())?;
        let parent = launch.parent_pane?;
        let patience = lock(&self.place_book).apart_patience_of(client.id)?;
        Some((key.to_string(), parent, patience))
    }

    /// What a request is answered with when it was refused before it was tried (`check_power`): a start that a window has held apart is answered by its key, as all of that start is, and any other with the error that it always was.
    pub(super) fn refusal_reply(&self, client: &Client, request: &Request, message: String) -> Reply {
        match request {
            Request::Launch(launch) => match self.apart_start(client, launch) {
                Some((key, parent, _)) => Reply::Start { key, parent, what: StartNews::Refused { message } },
                None => Reply::Error { pane: None, message },
            },
            _ => Reply::Error { pane: None, message },
        }
    }

    /// `launch_held` for a window that said `Request::QueuesApart`: a start that carries a key and names a Manager is made or held in a thread of the server's own and told by its key (`Reply::Start`), so that the
    /// connection goes on serving the window while the start waits. What is not such a start is given back, to be answered as it always was.
    pub(super) fn launch_apart(self: &Arc<Self>, client: &Arc<Client>, launch: Launch) -> Option<Launch> {
        let server = self.clone();
        self.launch_apart_with(client, launch, move |spec, name| server.start(None, spec, name), std::thread::sleep)
    }

    /// `launch_apart`, with the start of the pane and the wait between two looks given (a test starts a pane that has no terminal, and waits for no second). One start of a window waits at a time (`MOST_APART`): a second
    /// that asks meanwhile is made or refused at once, and the same key asked again is the start that waits, told where it stands again.
    pub(super) fn launch_apart_with<S, P>(self: &Arc<Self>, client: &Arc<Client>, launch: Launch, starter: S, pause: P) -> Option<Launch>
    where
        S: Fn(&Spawn, Option<String>) -> Result<(), String> + Send + 'static,
        P: FnMut(Duration) + Send + 'static,
    {
        let Some((key, parent, patience)) = self.apart_start(client, &launch) else { return Some(launch) };
        let taking = lock(&self.place_book).take_apart(client.id, &key);
        match taking {
            Taking::Taken => {}
            Taking::Again(standing) => {
                if let Some(Standing { ahead, working }) = standing {
                    tell_start(client, &key, parent, StartNews::Waits { ahead, working });
                }
                return None;
            }
            Taking::Busy => {
                let what = match self.launch_with(launch, starter) {
                    Ok(pane) => StartNews::Made { pane },
                    Err(message) => StartNews::Refused { message },
                };
                tell_start(client, &key, parent, what);
                return None;
            }
        }
        let (server, window, held) = (self.clone(), client.clone(), key.clone());
        let spawned = threads::named(format!("client {} start waits", client.id)).spawn(move || server.hold_apart(&window, launch, held, parent, patience, starter, pause));
        if let Err(error) = spawned {
            lock(&self.place_book).let_go_apart(client.id, &key);
            let message = format!("the start could not be held: {}", crate::io_words::why(&error));
            tell_start(client, &key, parent, StartNews::Refused { message });
        }
        None
    }

    /// The thread of a start that is held apart: it waits for its turn and a place as a command line's start does (`wait_held`), tells the window by the key where it stands, and then what it came to. The window is looked at
    /// before each try, so that a start of a window that has left is never made, whatever place came free.
    #[allow(clippy::too_many_arguments)]
    fn hold_apart(
        self: &Arc<Self>,
        client: &Arc<Client>,
        launch: Launch,
        key: String,
        parent: u32,
        patience: u32,
        starter: impl Fn(&Spawn, Option<String>) -> Result<(), String>,
        pause: impl FnMut(Duration),
    ) {
        let told_windows = std::cell::Cell::new(false);
        let left = || !client.alive.load(Ordering::Acquire) || peer_has_left(&client.stream);
        let held = wait_held(
            &self.place_book,
            client.id,
            parent,
            Duration::from_secs(u64::from(patience)),
            || if left() { Err(GONE.to_string()) } else { self.held_attempt(&launch, parent, &told_windows, &starter) },
            left,
            pause,
            |standing| {
                lock(&self.place_book).said_apart(client.id, &key, standing);
                tell_start(client, &key, parent, StartNews::Waits { ahead: standing.ahead, working: standing.working });
            },
        );
        lock(&self.place_book).let_go_apart(client.id, &key);
        let what = match held {
            Ok(pane) => StartNews::Made { pane },
            Err(message) => StartNews::Refused { message },
        };
        tell_start(client, &key, parent, what);
    }

    /// One try of a start that waits apart. The caps are looked at quietly, so that the windows are told of the refusal once, when the wait begins (the row of the pane says why it did not get a place yet), and not at each look. A start
    /// that passes the look, a start that is answered before the caps are (`answered_before_the_caps`) and any other refusal go through `launch_with` as they always did.
    fn held_attempt(
        self: &Arc<Self>,
        launch: &Launch,
        parent: u32,
        told_windows: &std::cell::Cell<bool>,
        starter: &impl Fn(&Spawn, Option<String>) -> Result<(), String>,
    ) -> Result<u32, String> {
        match self.caps_quietly(parent) {
            Err(message) if waits_for_a_place(&message) && !self.answered_before_the_caps(launch) => {
                if !told_windows.replace(true) {
                    self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
                }
                Err(message)
            }
            _ => self.launch_with(launch.clone(), starter),
        }
    }

    /// Whether a start is answered before the caps are looked at (`launch_unannounced`): its key repeats a start that is running, which is answered with its pane, or was used for another command, which is refused.
    fn answered_before_the_caps(&self, launch: &Launch) -> bool {
        let Some(key) = launch.idem.as_deref().map(str::trim).filter(|key| !key.is_empty()) else { return false };
        let outcome = check_idem_table(&mut lock(&self.idem), launch.parent_pane, key, launch.input.as_deref(), Instant::now());
        match outcome {
            IdemOutcome::Replay(pane) => self.is_running(pane),
            IdemOutcome::Mismatch(_) => true,
            IdemOutcome::Fresh => false,
        }
    }
}

/// Tells a window what has become of the start that it holds apart under `key` (`Reply::Start`).
fn tell_start(client: &Client, key: &str, parent: u32, what: StartNews) {
    client.reply(&Reply::Start { key: key.to_string(), parent, what });
}
