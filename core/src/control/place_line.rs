//! The order in which the starts that wait for a place go (`place_queue`). Every command that waits is a process of its own, so the line that the starts of one Manager stand in is
//! kept on the disk: a start that cannot go at once lays a TICKET in a folder of that Manager, named by the time it came, and a start goes only when no ticket of a start that still
//! waits lies before its own. The one that asked first is served first, and not the one that happens to look at the moment a place is free.
//!
//! A start holds its ticket from its first refusal (or from the moment it finds others waiting) until it has been made, so the wait that comes before its Worktree and the wait of
//! the start itself are ONE turn, and no start that asked later goes in front of it while its Worktree is made; it gives the ticket back when it ends in any way (`Order::leave`). A
//! ticket that nothing keeps is taken away by whoever finds it, at once, when its owner is gone (`owner_is_gone`: its process is not there, or has ended and is only listed still, or began
//! after the ticket was laid and so is another program), and when it was not looked at for `STALE` (a start that waits looks at its ticket at each of its looks). A start that
//! finds no one waiting lays no ticket at all, so the way of a start that finds its place free costs a look at a folder that is not there.
//!
//! The line is an order among the commands only: a start that does not come through them (a window's own, a helper that a person brings back) takes a place when it finds one, and
//! a ticket that cannot be laid (a folder that cannot be written) keeps no order for that start rather than holding it.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a ticket may go unlooked at before it is taken for a start that has stopped (a process that was suspended, or hangs): a start that waits looks at its ticket every
/// `LOOK_EVERY`, and one that is busy with its Worktree or its start has no more than a few seconds to spare of this.
const STALE: Duration = Duration::from_secs(3 * 60);

/// What a wait asks of the order that its start keeps with the others that wait for the same place.
pub(super) trait Order {
    /// Whether this start may try for a place now: it holds the first ticket, or it finds no one waiting. A start that finds others waiting takes the end of the line and may not.
    fn may_go(&mut self) -> bool;

    /// This start tried and every place was taken: it holds its turn while it waits for one.
    fn refused(&mut self);

    /// How many starts that asked before this one still wait, as the last look found them.
    fn ahead(&self) -> usize;

    /// This start is over, made or not to be made: its turn goes to the next.
    fn leave(&mut self) {}
}

/// No order: the start tries at each look and takes the place it finds, as every start did before the line was kept.
pub(super) struct Unordered;

impl Order for Unordered {
    fn may_go(&mut self) -> bool {
        true
    }

    fn refused(&mut self) {}

    fn ahead(&self) -> usize {
        0
    }
}

/// The order that a start of the Manager in `parent` keeps: its turn in the line of that Manager's starts, or none for a start that has no Manager (a person's start meets no cap).
pub(super) fn order_of(parent: Option<u32>) -> Box<dyn Order> {
    match parent {
        Some(parent) => Box::new(Turn::of(parent)),
        None => Box::new(Unordered),
    }
}

/// One start's turn in the line of a Manager's starts. The ticket is a file in the Manager's folder, `ARRIVAL-PID-THREAD`: the time the start came in milliseconds (which is what
/// the names sort by), its process and its thread (a start that a window makes on a thread of its own shares a process with others). The state of the turn is the folder, so
/// the two waits of one start, which are two values of this, find the one ticket.
pub(super) struct Turn {
    /// The folder of the Manager's tickets.
    folder: PathBuf,
    /// What tells this start's ticket from another's: `PID-THREAD`.
    owner: String,
    /// How many tickets of starts that wait lay before this one at the last look.
    ahead: usize,
}

impl Turn {
    /// The turn of a start of the Manager in `parent`, as this process and this thread make it.
    pub(super) fn of(parent: u32) -> Turn {
        let folder = crate::config::data_dir().join("place-line").join(parent.to_string());
        Turn::at(folder, std::process::id(), &format!("{:?}", std::thread::current().id()))
    }

    /// The turn of the start of the process `pid` and its thread `thread` (only the digits of it are kept), in the folder of tickets `folder`.
    pub(super) fn at(folder: PathBuf, pid: u32, thread: &str) -> Turn {
        let thread: String = thread.chars().filter(char::is_ascii_digit).collect();
        Turn { folder, owner: format!("{pid}-{thread}"), ahead: 0 }
    }

    /// The tickets of the starts that still wait, the oldest first, as `(arrival, name, mine)`. The tickets of a start that is gone or silent are taken away on the way, whoever
    /// finds them; this start's own is never.
    fn tickets(&self) -> Vec<(u64, String, bool)> {
        let Ok(entries) = fs::read_dir(&self.folder) else { return Vec::new() };
        let now = SystemTime::now();
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((arrival, owner, pid)) = read_name(&name) else { continue };
            let mine = owner == self.owner;
            if !mine && (owner_is_gone(pid, arrival) || is_stale(&entry, now)) {
                let _ = fs::remove_file(entry.path());
                continue;
            }
            found.push((arrival, name, mine));
        }
        found.sort();
        found
    }

    /// Lays this start's ticket at the end of the line, and whether it was laid: where it cannot be, no order is kept for this start.
    fn queue(&self) -> bool {
        let arrival = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
        fs::create_dir_all(&self.folder).is_ok()
            && fs::OpenOptions::new().write(true).create_new(true).open(self.folder.join(format!("{arrival:016}-{}", self.owner))).is_ok()
    }

    /// Says that this start is still there, as the ticket named `name` shows: the time it was last looked at is what `is_stale` reads.
    fn look(&self, name: &str) {
        let _ = fs::OpenOptions::new().write(true).open(self.folder.join(name)).and_then(|file| file.set_modified(SystemTime::now()));
    }
}

impl Order for Turn {
    fn may_go(&mut self) -> bool {
        let tickets = self.tickets();
        let Some(at) = tickets.iter().position(|(_, _, mine)| *mine) else {
            // No ticket yet: a start that finds no one waiting goes at once and lays none, and one that finds others waiting takes the end of the line.
            self.ahead = tickets.len();
            return tickets.is_empty() || !self.queue();
        };
        self.look(&tickets[at].1);
        self.ahead = at;
        at == 0
    }

    fn refused(&mut self) {
        // A start that was refused with no one before it has no ticket yet, and lays it now: it is the first of the line.
        if !self.tickets().iter().any(|(_, _, mine)| *mine) {
            self.queue();
        }
    }

    fn ahead(&self) -> usize {
        self.ahead
    }

    fn leave(&mut self) {
        for (_, name, mine) in self.tickets() {
            if mine {
                let _ = fs::remove_file(self.folder.join(name));
            }
        }
        // The folder of a Manager that no start waits for goes with the last ticket; `remove_dir` leaves one that still holds some.
        let _ = fs::remove_dir(&self.folder);
    }
}

/// The parts of a ticket's name, `ARRIVAL-PID-THREAD`, as `(arrival, PID-THREAD, pid)`; none for a file that is no ticket.
fn read_name(name: &str) -> Option<(u64, &str, u32)> {
    let (arrival, owner) = name.split_once('-')?;
    let pid = owner.split('-').next()?.parse().ok()?;
    Some((arrival.parse().ok()?, owner, pid))
}

/// How many seconds after a ticket was laid a process may have begun and still be the one that laid it: the system tells when a process began in whole seconds, and a clock may be set back.
const BEGAN_AFTER_SLACK: u64 = 2;

/// Whether the process that laid a ticket at `arrival` (milliseconds since 1970) is gone: it is not there; it has ended and a parent that has not taken its end keeps it in the system's list (a start
/// that was killed under a shell or a tool that did not look at it, which a signal that does nothing finds "alive"); or it began after the ticket was laid, so that its number was given to another program
/// when the start ended. Without this the ticket of a killed start held up every start behind it until it went `STALE`, up to three minutes. Where the system will not say when a process began, its
/// number alone is believed, as it was.
fn owner_is_gone(pid: u32, arrival: u64) -> bool {
    if !crate::outside::is_alive(pid) {
        return true;
    }
    let Ok(pid) = crate::os_process::Pid::try_from(pid) else { return false };
    crate::procinfo::is_zombie(pid) || crate::procinfo::started_secs(pid).is_some_and(|began| began > arrival / 1000 + BEGAN_AFTER_SLACK)
}

/// Whether the ticket was last looked at longer ago than `STALE`: a file whose time cannot be read, or lies ahead of `now`, is not.
fn is_stale(entry: &fs::DirEntry, now: SystemTime) -> bool {
    entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|at| now.duration_since(at).ok()).is_some_and(|age| age > STALE)
}
