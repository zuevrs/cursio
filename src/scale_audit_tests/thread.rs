//! The Thread's rows: what the log of a conversation does as events come into it, at the sizes of a long day and of a session that comes back from
//! its file. The list's own passes (slots, signatures, the find, the swap of a preview for a replay) live in `chat_ui` and are reached by the rows of
//! `thread_view.rs`. The size that a person meets is a Thread of 20,000 updates (the one number that failed once the machine changed: a swap of
//! that many took 166 ms in the gate of r120 and 322 to 464 ms alone on a Mac that swaps, `.par/ref/pins.md`).

use super::events::{many_turns, one_turn, session_back};
use crate::chat::{ChatLog, Event};
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

/// The log takes the events of one long turn: every result finds its call, every call looks back to where its turn began. Real: 6,000 calls
/// in one turn, which is 19,500 updates.
fn one_long_turn(calls: usize) -> impl FnOnce() -> ChatLog {
    let events = one_turn(&mut Rng::new(11), calls, false);
    move || told(events)
}

pub(super) fn log_one_long_turn() -> Grown {
    fixed("thread/log_one_long_turn", 4_000).grow(one_long_turn)
}

/// The same turn when every call is asked for: the log pairs each ask with the call it is for and looks for an ask that is told again. Real: a
/// turn of 4,000 calls that the person answers one by one (21,000 updates; no person has told how many asks a turn holds, so this is the largest
/// that is believed).
fn asks_in_a_turn(calls: usize) -> impl FnOnce() -> ChatLog {
    let events = one_turn(&mut Rng::new(15), calls, true);
    move || told(events)
}

pub(super) fn log_asks_in_a_turn() -> Grown {
    fixed("thread/log_asks_in_a_turn", 1_500).grow(asks_in_a_turn)
}

/// The log takes the events of a day of short turns: each turn begins, works, answers and ends. Real: 2,500 turns, which is 20,000 updates.
fn many_short_turns(turns: usize) -> impl FnOnce() -> ChatLog {
    let events = many_turns(&mut Rng::new(12), turns);
    move || told(events)
}

pub(super) fn log_many_turns() -> Grown {
    fixed("thread/log_many_turns", 3_200).grow(many_short_turns)
}

/// A session that comes back from its file: the preview of its last eight exchanges, then the agent's replay of ALL of them, then the Hello that
/// ends the preview. What the log does with it is the part of the swap that the view does not do. Real: 5,000 exchanges, which is 20,000 updates.
fn replay_swap(exchanges: usize) -> impl FnOnce() -> ChatLog {
    let (preview, replay, up) = session_back(&mut Rng::new(13), exchanges);
    move || told(preview.into_iter().chain(replay).chain(up).collect())
}

pub(super) fn log_replay_swap() -> Grown {
    fixed("thread/log_replay_swap", 2_000).grow(replay_swap)
}

#[test]
#[ignore = "the sizes of a real Thread; the orchestrator runs it alone on a quiet mini with CURSIO_FULL_OPT=1 (`.par/runs/night_scaling_not_quadratic/real_sizes.md`)"]
fn the_thread_rows_at_the_sizes_of_a_person() {
    once("thread/log_one_long_turn", 6_000, one_long_turn);
    once("thread/log_asks_in_a_turn", 4_000, asks_in_a_turn);
    once("thread/log_many_turns", 2_500, many_short_turns);
    once("thread/log_replay_swap", 5_000, replay_swap);
}
