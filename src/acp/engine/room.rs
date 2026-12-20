//! A turn waits for room when the person set how many Threads may work at once (`max_working_threads`) and that many are at work.
//!
//! The places are in `acp/places.rs`: files of this computer that the program of each working Thread holds a lock on. The rules, which `acp/tests/room.rs` pins:
//! - nothing changes until a person turns the limit on: with no limit a turn begins as it always did, and nothing is asked of the disk;
//! - a turn takes its place as it BEGINS (`start_turn`, which every turn goes through: a message, the first prompt, the report of a helper, a turn that was held
//!   for an account) and gives it back when the Thread leaves the turn, by whatever way (`enter`), or ends (`leave`); a Thread that holds its first message takes its place
//!   as its program begins, before its agent is started (`Places::for_a_launch`, `begins_in`), and if every place was held then, at its start, as it is told to the pane as
//!   at work from then (`tell_first_prompt`);
//! - a turn that finds no place free waits at the FRONT of the Thread's own queue, where the window already shows a message that waits (a row `Queued` that a Stop
//!   gives back, that can be taken back, moved by a drag and sent now, as any other). It is no turn, so the Thread is not working and not failed, and it tells the
//!   pane no state; it looks again every half second and goes when a place is free;
//! - the window is told how many work and how many may (`Event::WorkWait`), and says so over the first message that waits;
//! - Send now on a message that waits is the person's word: it goes whatever the limit says, in a place beyond the others, and is counted while it works;
//! - a Thread counts for the computer that runs it and for no other: the programs of another computer read the folder of that computer.
//!
//! A Thread that has messages queued behind its turn goes on to the next at once, in the place that it holds: the limit is on how many Threads work, and one that
//! has more to do is still the one that works. A Manager that waits inside one turn for its helper holds its place meanwhile, so that with a limit of one the
//! helper waits for the place that the Manager holds, and Send now on the helper's message is the way out.

use super::*;
use crate::acp::places::{Full, Place, Places};

/// How often a turn that waits looks for a place again: one is free within half a second of the turn that held it being over.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// A turn that found no place free, as the engine keeps it.
pub(super) struct Waiting {
    /// What the window was last told: how many places are held, and how many the limit allows.
    told: (u32, u32),
    /// The engine's time at which the places are looked at again.
    look_at: Duration,
}

/// What the engine keeps of the limit on how many Threads work at once.
#[derive(Default)]
pub(super) struct Work {
    /// Where the places are and how many there are (`limit_work_by`); none for an engine that was not told, which has no limit.
    places: Option<Places>,
    /// The place that the turn at work holds, until the Thread leaves the turn.
    place: Option<Place>,
    /// A turn that found no place free, and what it waits for.
    waiting: Option<Waiting>,
    /// The person pressed Send now on what waits: it goes whatever the limit says.
    beyond: bool,
}

impl Work {
    /// Whether the clock has something to do here: a turn that waits for a place looks again every half second, and a place that nothing at work holds is let go of at a tick.
    pub(super) fn counts_time(&self) -> bool {
        self.place.is_some() || self.waiting.is_some()
    }
}

impl Engine {
    /// Tells the engine where the places are, which the programs of the Threads of this computer take (`cli::run` does it for a Thread that runs): an
    /// engine that is not told has no limit.
    pub(crate) fn limit_work_by(&mut self, places: Places) {
        self.work.places = Some(places);
    }

    /// The program of a Thread that was started with its first message took a place as it began (`Places::for_a_launch`, which `cli::run` asks before the agent is started):
    /// the Thread holds it from then, its first turn begins in it and takes no other, and the place is let go of where a turn is, or the Thread, ended. A program that took none
    /// (nothing is limited, or every place was held) says `None`, and the engine asks for one at its start as it always did.
    pub(crate) fn begins_in(&mut self, place: Option<Place>) {
        if place.is_some() {
            self.work.place = place;
        }
    }

    /// Whether the turn that is to begin may: it holds a place already (a message that is said takes it before the window is told that it is sent, a first
    /// message takes it at the start, a turn that follows one goes on in its place), or it takes one now, or nothing limits it. On `Err` every place that the
    /// limit allows is held, and the turn waits (`hold_for_room`).
    pub(super) fn takes_a_place(&mut self) -> Result<(), Full> {
        if self.work.place.is_some() {
            return Ok(());
        }
        let Some(places) = self.work.places.as_ref() else {
            return Ok(());
        };
        let beyond = std::mem::take(&mut self.work.beyond);
        self.work.place = places.ask(beyond)?;
        Ok(())
    }

    /// The Thread left its turn: its place is free for the next that asks.
    pub(super) fn lets_go_of_place(&mut self) {
        self.work.place = None;
    }

    /// A turn found no place free. It goes first in the queue, so that it is what the window shows waiting, in its place, and what a Stop, a take-back or a
    /// send now finds there; the look that comes next begins it (`room_tick`).
    pub(super) fn hold_for_room(&mut self, prompt: Saying, announce: bool, full: Full, out: &mut Vec<Out>) {
        // Words that were not told to a window as they were said (the first message of a Thread, a line typed at the screen) are told as waiting.
        if announce {
            self.window(out, chat::Event::User { text: prompt.text.clone(), queued: true, files: prompt.files.clone() });
        }
        self.queue.push_front(prompt);
        self.save_queue();
        self.waits_on(full, out);
        // Not a turn and not a thing to do: the Thread is at rest, with a message that waits.
        self.enter(Phase::Idle);
    }

    /// What waits is still waiting: the window is told when the numbers that it was told have moved, and the screen says it once.
    pub(super) fn waits_on(&mut self, full: Full, out: &mut Vec<Out>) {
        let counts = (full.working, full.limit);
        let told = self.work.waiting.as_ref().map(|waiting| waiting.told);
        self.work.waiting = Some(Waiting { told: counts, look_at: self.now + LOOK_EVERY });
        if told != Some(counts) {
            self.window(out, chat::Event::WorkWait { wait: Some(chat::WorkWait { working: full.working, limit: full.limit }) });
        }
        if told.is_none() {
            let shown = self.look.dim(&format!("  waiting for a Thread to stop: {} of {} are working", full.working, full.limit));
            self.note(out, &shown);
        }
    }

    /// Nothing waits for room any more (the turn began, or what waited was given up): the window is told, if it was told that something did.
    pub(super) fn room_over(&mut self, out: &mut Vec<Out>) {
        self.work.beyond = false;
        if self.work.waiting.take().is_some() {
            self.window(out, chat::Event::WorkWait { wait: None });
        }
    }

    /// The person pressed Send now on a message that waits for room: it goes whatever the limit says. A message that waits for another reason is no concern of
    /// the limit's.
    pub(super) fn room_beyond(&mut self) {
        self.work.beyond = self.work.waiting.is_some();
    }

    /// Whether a message waits for room under the limit.
    pub(crate) fn waits_for_room(&self) -> bool {
        self.work.waiting.is_some()
    }

    /// What a window that comes later is told while a message waits for room (the state is not kept in the replay of the Thread).
    pub(super) fn room_told(&self) -> Option<chat::Event> {
        let (working, limit) = self.work.waiting.as_ref().filter(|_| self.phase == Phase::Idle)?.told;
        Some(chat::Event::WorkWait { wait: Some(chat::WorkWait { working, limit }) })
    }

    /// The look that a message that waits for room makes every half second: it takes a place if one is free and begins what is first in the queue, and
    /// if none is it says again how many work, when that moved. What was given up while it waited (every message taken back, the agent gone to sleep) ends the
    /// wait. A Thread at rest holds no place: one that took it for a first message that never began (the agent did not come up) lets it go.
    pub(super) fn room_tick(&mut self, out: &mut Vec<Out>) {
        if self.work.place.is_some() && self.phase == Phase::Idle && self.queue.is_empty() && self.first_prompt_task().is_none() {
            self.lets_go_of_place();
        }
        let Some(waiting) = self.work.waiting.as_ref() else {
            return;
        };
        if self.phase != Phase::Idle || self.queue.is_empty() {
            return self.room_over(out);
        }
        // What stops the queue from going for another reason goes on stopping it: a place is not taken for a message that cannot begin, and the prompt
        // is not drawn again at each look (`next` does).
        let held = self.queue_paused || self.side_wait || self.model_wait.is_some() || self.waits_for_compaction() || self.keep_waits();
        if held || self.now < waiting.look_at {
            return;
        }
        match self.takes_a_place() {
            Ok(()) => self.next(out),
            Err(full) => self.waits_on(full, out),
        }
    }
}

/// What the tests of `acp::tests::room` ask of an engine, which they cannot read from where they are.
#[cfg(test)]
impl Engine {
    /// Whether the Thread holds a place.
    pub(crate) fn holds_a_place(&self) -> bool {
        self.work.place.is_some()
    }

    /// Whether the Thread is at rest: no turn is at work.
    pub(crate) fn rests(&self) -> bool {
        self.phase == Phase::Idle
    }
}
