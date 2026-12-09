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

use super::*;
use crate::wire::Reply;

/// How long between two looks at the places. Nothing but this one thread looks for the start that waits, so it is shorter than the two seconds that a command line took.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How often a start that waits says that it still does, when nothing about where it stands has changed.
const SAY_EVERY: Duration = Duration::from_secs(60);

/// The longest that a connection may ask to be held for a place: an hour, which nothing may take over (a start that waits longer is a fault of the plan and not of the wait).
const MOST_PATIENCE: u32 = 60 * 60;

/// What the server keeps of the starts that wait for a place.
#[derive(Default)]
pub(super) struct PlaceBook {
    /// The connections (by `Client::id`) that said `Request::Queues` on the connection they have now, and the seconds that each is willing to wait for a place.
    readers: HashMap<u64, u32>,
    /// The starts that wait, oldest first.
    rows: Vec<Row>,
    /// The number of the last row that was made: the next one is the one after.
    last: u64,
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

    /// A connection ended: what it said of itself goes, and so does every start of it that was in the line.
    pub(super) fn forget(&mut self, client: u64) {
        self.readers.remove(&client);
        self.rows.retain(|row| row.client != client);
    }

    /// The seconds that `client` said it would wait for a place, none for a connection that did not say `Request::Queues`.
    pub(super) fn patience_of(&self, client: u64) -> Option<u32> {
        self.readers.get(&client).copied()
    }

    /// How many starts wait, for a test to count them.
    #[cfg(test)]
    pub(super) fn waiting(&self) -> usize {
        self.rows.len()
    }

    /// How many connections said `Request::Queues` and have not ended, for a test to count them.
    #[cfg(test)]
    pub(super) fn declared(&self) -> usize {
        self.readers.len()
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
            break Err("the connection ended while the start waited for a place".to_string());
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

/// Whether the other end of the connection has hung up: a look at the line that takes nothing off it and never waits. A line that has something to read, or that is quiet, is not hung up. No look is
/// taken where the system has no such call (Windows, below): the wait of a start whose client has left is then ended by its turn or its patience alone (`wait_held`), and nothing said into the line ends it.
#[cfg(unix)]
pub(super) fn peer_has_left(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut byte = 0_u8;
    // SAFETY: `recv` with `MSG_PEEK | MSG_DONTWAIT` takes nothing off the socket and never blocks; the buffer is one byte that lives for the call.
    let got = unsafe { libc::recv(stream.as_raw_fd(), (&raw mut byte).cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) };
    got == 0
}

/// Windows takes no look at the line, so no connection is hung up here: a start that waits for a place stays in line after its client left, until its turn comes or its patience is over.
#[cfg(not(unix))]
fn peer_has_left(_stream: &UnixStream) -> bool {
    false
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
}
