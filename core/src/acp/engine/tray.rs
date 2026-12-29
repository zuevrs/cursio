//! What the agent left running, as the engine tells it to the window (`build151`, t1; the list itself is `crate::running`, which is data in and data
//! out). The engine is given the calls of the agent's commands as they begin and end (`Draw::Began`, `Draw::Ended`) and, from a thread of the
//! program's own, a look at the processes under the agent (`Ev::Procs`): a process that began while a command ran and is still there after it
//! ended is what that command left, and the window is told the list (`Event::Running`) when it changes. A process that began when no command ran and
//! stays is the agent's own (the runner of its scripts, the servers of its plugins): it is told apart, as a list of its own (`Event::OwnRunning`, b2648),
//! that the window draws as one quiet line, with no Stop, and that is no reason to keep the Thread awake.
//!
//! The window is told again, with the same list, now and then, so that the time since each began and the lines of its output stay fresh while
//! the card is open; a change in the lines alone is told no more often than `LINES_EVERY`, since a server that prints all day would otherwise
//! be a message for each look.
//!
//! A Stop is pressed in the window (`Input::StopRun`) and the engine decides what it means (`Watch::stop`): the first press asks the program to
//! end, only a press after the wait ends it with no asking. The engine does not signal anything itself (it never touches the system): it says
//! it (`Out::Stop`) and the program of the pane does, and says if it could not (`Ev::StopFailed`).
//!
//! A Thread with a program left running is not let go of to save memory (`asleep.rs`, `busy`): letting the agent go ends its group, and the
//! program that the person was shown is in it.

use super::*;
use crate::running::{Left, Look, Seen, Watch};

/// How long the same list is left before it is told again, so that how long each has been there and its lines are not stale in an open card.
const TELL_AGAIN: Duration = Duration::from_secs(15);
/// How long a change that is only in the lines of what a program prints is left before it is told.
const LINES_EVERY: Duration = Duration::from_secs(3);

/// What the engine keeps of it.
#[derive(Default)]
pub(super) struct Tray {
    watch: Watch,
    /// What the window was last told, and when, by the engine's clock: a look that finds the same tells nothing.
    told: Vec<Left>,
    told_at: Duration,
    /// What the window was last told of the agent's own: a look that finds the same tells nothing.
    told_own: Vec<Left>,
}

impl Tray {
    /// Whether anything is listed that a command left. The agent's own is not: it ends with the agent, and was never the person's to lose.
    pub(super) fn any(&self) -> bool {
        self.watch.any()
    }

    /// The programs that a command left, as the window was last told them, with how far a Stop of each has got at engine time `now`.
    pub(super) fn listed(&self, now: Duration) -> Vec<Left> {
        self.watch.rows(now)
    }
}

/// The rows without their lines of output: what a person is told is new when one of these changes.
fn plain(rows: &[Left]) -> Vec<Left> {
    rows.iter().map(|left| Left { tail: Vec::new(), ..left.clone() }).collect()
}

impl Engine {
    /// A call of the agent began or ended: what began as a command (a shell tool: its kind is `execute`) is a time in which what starts is its
    /// own. What is replayed from a session that is gone back to is not: it is not now.
    pub(super) fn tray_draw(&mut self, draw: &Draw) {
        if self.is_replaying() {
            return;
        }
        match draw {
            Draw::Began { id, kind, .. } | Draw::Info { id, kind, .. } if kind == "execute" => self.tray.watch.began(id, self.now),
            Draw::Ended { id, .. } => self.tray.watch.ended(id, self.now),
            _ => {}
        }
    }

    /// A look at the processes under the agent. Only a Thread that a window shows has any use for it.
    pub(super) fn procs(&mut self, unix: u64, seen: Vec<Seen>, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        // Nothing is being run for the agent: a call that never said that it ended (a turn that was cut short) is over.
        if self.phase == Phase::Idle {
            self.tray.watch.close_all(self.now);
        }
        // No pane's program is among the processes under an agent (a pane is begun by the server and not by the agent), so none is named.
        // What the card names as the agent's own machinery is no command's leaving, wherever it began (`VendorAcpQuirks::own_programs`).
        let own: &[&str] = self.vendor().map_or(&[], |card| card.acp_quirks.own_programs());
        self.tray.watch.look(&Look { at: self.now, unix, seen: &seen, panes: &[], own });
        self.tell_tray(out);
        // A command that the agent said went to the background and that this look found left running is listed as the program it is, with its own Stop (`background.rs`).
        self.background_covered(out);
        // A command whose process the agent named and that no look finds any longer is over (`background.rs`).
        self.background_gone(&seen, out);
    }

    /// Tells the window the list, when it is a different one, or the same one after a while.
    fn tell_tray(&mut self, out: &mut Vec<Out>) {
        let rows = self.tray.watch.rows(self.now);
        let waited = self.now.saturating_sub(self.tray.told_at);
        let news = plain(&rows) != plain(&self.tray.told);
        let lines = rows != self.tray.told && waited >= LINES_EVERY;
        let again = !rows.is_empty() && waited >= TELL_AGAIN;
        if news || lines || again {
            self.tray.told = rows.clone();
            self.tray.told_at = self.now;
            self.window(out, chat::Event::Running { items: rows });
        }
        self.tell_own(out);
    }

    /// Tells the window the agent's own, when they are different ones. A name and the second each began are all there is to them, and the window counts
    /// how long with its own clock, so the same list is not told again (a window that comes late is given it with the rest of the state).
    fn tell_own(&mut self, out: &mut Vec<Out>) {
        let own = self.tray.watch.own_rows();
        if own != self.tray.told_own {
            self.tray.told_own = own.clone();
            self.window(out, chat::Event::OwnRunning { items: own });
        }
    }

    /// The person pressed Stop on a program of the list. A number that is not in it is nothing.
    pub(super) fn stop_run(&mut self, pid: i32, out: &mut Vec<Out>) {
        let Some(stop) = self.tray.watch.stop(pid, self.now) else {
            return;
        };
        out.push(Out::Stop(stop));
        self.tell_tray(out);
    }

    /// The signal of a Stop could not be sent: the card says so, in words.
    pub(super) fn stop_failed(&mut self, pid: i32, why: String, out: &mut Vec<Out>) {
        self.tray.watch.failed(pid, why);
        self.tell_tray(out);
    }
}
