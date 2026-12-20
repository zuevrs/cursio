//! The window's part of choosing a Computer for new work (`dispatch`): what the roster over a Manager's field says of the starts that are no pane yet, and the timer that keeps it while the
//! window is open.
//!
//! The ledger is the file `dispatch/assignments.json` of this Computer. The window never reads it as it draws: every few seconds, away from its thread, it looks at the file's date and length
//! and reads it only when they changed (`dispatch::shown::look`), and the rows that come of it are what `chat_waiting` hands to the roster. While a start waits for a Computer or is
//! being made, the same timer goes through what waits, once every quarter of a minute (`dispatch::drive::tick`), so that a Computer that was freed takes the work that waited for it without a
//! command being run; the go is a start of Cursio's own that takes the same ledger turn a command line takes, and it is never made twice for one assignment.
//!
//! The same timer is what brings what a worker on another Computer asks, and how it ends, back to the Manager that handed it out (`dispatch::relay`): where such a worker is followed it goes through
//! the ledger though no row waits, closely while the worker is at work and now and then once it is over. A window that is closed does not.
//!
//! A window of another Computer has no ledger of this one to look at, and a Manager of this window is the only kind that asks (`CURSIO_PANE` names its pane). `Stop` on a row takes a start back
//! where it still waits and lets go of one that is held for the person; it never touches a start that was sent.

use super::*;
use crate::dispatch::ledger::Store;
use crate::dispatch::shown::{self, Stand};
use crate::dispatch::drive::{self, Computers};
use crate::dispatch::real;
use crate::family;

/// How long between two beats of the timer, which look at the file, and how many beats between two goes through what waits: a quarter of a minute. Beats are counted, and no clock is asked,
/// so that a window whose time is held still (a scripted run, a test that moves the clock by hand) goes at the pace of its own timer.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(3);
const GO_EVERY: u32 = 5;
/// How many beats between two goes when no row waits and what is followed is over: a minute. A worker that is over is looked at for what it does next, once its Manager gives it more work.
const IDLE_GO_EVERY: u32 = 20;

/// What the window keeps of it: the timer, the look and the go that are out now (one of each at a time), and what the last look found.
#[derive(Default)]
pub(super) struct State {
    timer: Option<Task<()>>,
    look: Option<Task<()>>,
    go: Option<Task<()>>,
    /// The rows as the last look found them, and how the file stood then.
    pub(super) rows: Vec<shown::Row>,
    /// The workers on other Computers that the last look found (`shown::helpers_of`), for a reply to the helpers of a Manager (`reply_sheet`).
    pub(super) helpers: Vec<shown::Helper>,
    mark: Option<shown::Mark>,
    /// How many beats ago the starts that wait were last gone through; none if they never were, so that the first go is at the first beat that finds something waiting.
    since_go: Option<u32>,
    /// How closely the workers on other Computers that are followed are to be looked at, as the last look at the file found it.
    watching: shown::Watching,
    /// The ledger and the Computers that a test gives in place of this Computer's own; none in a window of a person.
    pub(super) store: Option<Store>,
    pub(super) world: Option<Arc<dyn Computers + std::marker::Send>>,
}

impl State {
    /// The ledger of this Computer, or the one a test gave.
    fn store(&self) -> Store {
        self.store.clone().unwrap_or_else(Store::here)
    }

    /// Whether the timer that looks at the ledger is started, for a test that waits for it.
    #[cfg(test)]
    pub(super) fn is_looking(&self) -> bool {
        self.timer.is_some()
    }
}

/// The row of a start that is no pane yet, in the window's own words.
fn waiting_of(row: &shown::Row) -> family::Waiting {
    let place = match &row.computer {
        Some(Some(name)) => Some(crate::graphemes::head(name, 40).to_string()),
        Some(None) => Some(tr!("this computer").to_string()),
        None => None,
    };
    let (word, says) = match row.stand {
        // The sentence is the one the command line says (`dispatch::words::why`): it begins with the Computer the work waits for.
        Stand::Waiting => (tr!("Waiting"), Some(row.why.clone().unwrap_or_else(|| tr!("Waiting for a Computer").to_string()))),
        Stand::Starting => (tr!("Starting"), place.map(|place| tr_f!("Starting on {}", place))),
        Stand::Held => (
            tr!("Not sure"),
            Some(match place {
                Some(place) => tr_f!("May be running on {}. It is not started again: Stop lets it go.", place),
                None => tr!("May be running. It is not started again: Stop lets it go.").to_string(),
            }),
        ),
    };
    family::Waiting { id: row.id.clone(), name: row.name.clone(), word: word.to_string(), says, waits: row.stand == Stand::Waiting }
}

impl Workspace {
    /// The starts of the Manager in pane `chat` that are no pane yet, in the order they were asked, as the roster over its field says them. A Thread that has the number of a pane of an earlier run of the
    /// session server (it was started again, and the numbers began again) is not the Manager that asked for what is left of that run in the ledger (`shown::rows_for`).
    pub(in crate::workspace) fn chat_waiting(&self, chat: PaneId) -> Vec<family::Waiting> {
        let run = Some(self.session.server_id()).filter(|run| *run != 0);
        shown::rows_for(&self.dispatch.rows, chat, run).map(waiting_of).collect()
    }

    /// Starts the timer that looks at the ledger while the window is open, when the window is this Computer's (the ledger of another Computer is its own window's to look at). It does nothing
    /// to a ledger that is not there: a person who never chose a Computer for new work has no file and no cost but the date of a path every few seconds.
    pub(super) fn start_dispatch_watch(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.dispatch.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update(cx, |this, cx| this.dispatch_beat(cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// One beat of the timer: a look at the file, and, when something waits (or a worker on another Computer is followed) and the last go is old enough, a go through the ledger: a quarter of a
    /// minute for what waits and what is at work, a minute for what is over.
    fn dispatch_beat(&mut self, cx: &mut Context<Self>) {
        self.dispatch_look(cx);
        let beats = self.dispatch.since_go.map(|beats| beats.saturating_add(1));
        self.dispatch.since_go = beats;
        let every = match (shown::busy(&self.dispatch.rows), self.dispatch.watching) {
            (true, _) | (false, shown::Watching::Active) => GO_EVERY,
            (false, shown::Watching::Idle) => IDLE_GO_EVERY,
            (false, shown::Watching::Off) => return,
        };
        if self.dispatch.go.is_some() || beats.is_some_and(|beats| beats < every) {
            return;
        }
        self.dispatch.since_go = Some(0);
        let (store, stand_in) = (self.dispatch.store(), self.dispatch.world.clone());
        self.dispatch.go = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    // A Computer's answers and a start are waited for here, away from the window's thread; a pass that cannot be made (the program cannot be found, the file is busy) is made again at the
                    // next go, and nothing it did not do is said as done.
                    match stand_in {
                        Some(world) => {
                            let _ = drive::tick(&store, world.as_ref());
                        }
                        None => {
                            if let Ok(world) = real::World::this() {
                                let _ = drive::tick(&store, &world);
                            }
                        }
                    }
                })
                .await;
            // What the go did is read at once, not at the next beat.
            this.update(cx, |this, cx| {
                this.dispatch.go = None;
                this.dispatch.mark = None;
                this.dispatch_look(cx);
            })
            .ok();
        }));
    }

    /// A look at the ledger's file, away from the window's thread, when none is out.
    pub(super) fn dispatch_look(&mut self, cx: &mut Context<Self>) {
        if self.dispatch.look.is_some() {
            return;
        }
        let (mark, store) = (self.dispatch.mark, self.dispatch.store());
        self.dispatch.look = Some(cx.spawn(async move |this, cx| {
            let looked = cx.background_executor().spawn(async move { shown::look(&store, mark) }).await;
            this.update(cx, |this, cx| {
                this.dispatch.look = None;
                this.dispatch_seen(looked, cx);
            })
            .ok();
        }));
    }

    /// What a look found: the rows are kept, and the roster is drawn again where they changed.
    fn dispatch_seen(&mut self, looked: shown::Looked, cx: &mut Context<Self>) {
        self.dispatch.mark = looked.seen;
        if let Some(watching) = looked.watching {
            self.dispatch.watching = watching;
        }
        if let Some(rows) = looked.rows
            && rows != self.dispatch.rows
        {
            self.dispatch.rows = rows;
            cx.notify();
        }
        // A sheet that writes a reply to the helpers of a Manager reads the workers on other Computers again: what the person ticked and wrote stays as it was.
        if let Some(helpers) = looked.helpers
            && helpers != self.dispatch.helpers
        {
            self.dispatch.helpers = helpers;
            self.reply_refresh(cx);
        }
    }

    /// `Stop` on the row of a start: the assignment is taken back (or let go of) away from the window's thread, and the rows are read again at once. Where it was sent in the meantime it
    /// cannot be taken back, and the row says how it stands now.
    pub(super) fn dispatch_cancel(&mut self, id: String, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let store = self.dispatch.store();
        cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move {
                    let _ = drive::cancel(&store, &id);
                    shown::look(&store, None)
                })
                .await;
            this.update(cx, |this, cx| this.dispatch_seen(looked, cx)).ok();
        })
        .detach();
    }
}
