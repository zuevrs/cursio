//! What the rail says of an agent that sleeps (`Agent::sleeping`): one thing, never a green `Done` and a crescent together. A result that nobody has seen is the news and is said instead of
//! the sleep, on every surface that asks the agent; the crescent comes back when nothing is left to read. What asks, what failed and what works never sleeps, so none of them is hidden.
//! The rule is logic, so a table holds it; how it is drawn is not pinned here.

use super::*;
use crate::mark::Sleep;

/// An agent with no history of its own at `pane`, in the state `look` says.
fn at(pane: u32, look: Look) -> Agent {
    let key: Key = (None, pane);
    reset_slot(&key);
    Agent {
        key,
        name: "OpenCode".to_string(),
        seat: None,
        place: Some("cursio".to_string()),
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

#[test]
fn an_agent_that_finished_unseen_says_done_and_not_that_it_sleeps() {
    let done = at(9101, Look::Done);
    set_sleep(&done.key, Some(Sleep::Asleep));
    assert_eq!(done.rests(), Some(Sleep::Asleep), "the pane does sleep: the window knows it");
    assert_eq!(done.sleeping(), None, "and the rail does not say it while a result waits to be read");
    assert_eq!(done.word(), Look::Done.word());
    assert!(done.mark().is_some(), "the tile keeps the disc of the result");
    set_sleep(&done.key, None);
}

#[test]
fn the_crescent_is_back_when_nothing_is_left_to_read() {
    let key = (None, 9102);
    // A result that does not pull the rail open carries no mark, and so says nothing that the sleep would contradict.
    let muted = at(9102, Look::Done).muted(true);
    set_sleep(&key, Some(Sleep::Asleep));
    assert_eq!(muted.mark(), None);
    assert_eq!(muted.sleeping(), Some(Sleep::Asleep));
    assert_eq!(muted.word(), Sleep::Asleep.word());
    // An agent that has said nothing and was let go of is asleep.
    let idle = at(9103, Look::Idle);
    set_sleep(&idle.key, Some(Sleep::Waking));
    assert_eq!(idle.sleeping(), Some(Sleep::Waking));
    assert_eq!(idle.word(), Sleep::Waking.word());
    set_sleep(&key, None);
    set_sleep(&idle.key, None);
}

#[test]
fn what_asks_what_failed_and_what_works_never_sleeps() {
    for (pane, look) in [(9104, Look::Waiting), (9105, Look::Error), (9106, Look::Working)] {
        let agent = at(pane, look);
        set_sleep(&agent.key, Some(Sleep::Asleep));
        assert_eq!(agent.sleeping(), None, "{look:?} is said as it is, whatever the pane is told");
        assert_eq!(agent.word(), look.word());
        set_sleep(&agent.key, None);
    }
}

#[test]
fn an_entry_that_is_gone_does_not_sleep() {
    let mut gone = at(9107, Look::Idle);
    set_sleep(&gone.key, Some(Sleep::Asleep));
    gone.gone = Some(Gone { last_seen_secs: None, agents: 0, waiting: 0, why: None, stuck: false });
    assert_eq!(gone.sleeping(), None);
    assert_eq!(gone.rests(), None);
    set_sleep(&gone.key, None);
}
