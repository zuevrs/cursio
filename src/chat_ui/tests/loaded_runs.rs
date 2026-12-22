//! A Thread that was loaded (`session/load`) has no end for any turn it was told again: a replay says what was said and done and nothing
//! else, so no turn of it has a footer, and a run of its work was never set as the work of a turn that is over (shut, one line). The log keeps
//! how many of its first items were told again (`ChatLog::history`), and the slots read a turn in them as one that is over, at no time that is
//! known. A turn that is lived in this window is as it was: open while it goes on, shut at its footer.

use super::*;
use crate::chat::Event;

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn asked(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn done(secs: u64) -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs }
}

/// `count` calls of one kind, each begun and ended, with ids from `first` on.
fn calls(first: usize, count: usize, kind: &str) -> Vec<Event> {
    (first..first + count)
        .flat_map(|id| {
            let (id, title) = (format!("t{id}"), format!("{kind} {id}"));
            [began(&id, &title, kind), ended(&id, &title)]
        })
        .collect()
}

/// A conversation as a window hears it when the agent was asked for a session that it had: the program starts for it, tells what was said in
/// it, says that it is up, and how the going back went (`session_ready`). No turn of it ends in a footer.
fn loaded(told: Vec<Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: false, session: Some("old".into()) });
    let count = told.len() as u64;
    for event in told {
        log.apply(event);
    }
    log.apply(Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("old".into()) });
    log.apply(Event::Resumed { loaded: true, told: count });
    log
}

/// How the rows of the log are set, from the first.
fn slots_of(log: &chat::ChatLog) -> Vec<Slot> {
    slots_when(Thoughts::On, Calls::Every, log.history, &log.items, &[], &chat_tools::Tree::of(&log.items), 0, &[], None)
}

/// Which of the things that the agent said are folded into the line of the work around them.
fn narration_of(log: &chat::ChatLog) -> Vec<bool> {
    turn::folded_narration_with(Thoughts::On, &log.items, &govern::PermissionPairs::of(&log.items), log.history)
}

#[test]
fn both_runs_of_a_thread_that_was_loaded_are_shut_to_a_line_that_says_what_was_done() {
    // His message, 18 calls, the answer; his second message, 3 calls, the answer: and no footer anywhere.
    let mut told = vec![asked("a")];
    told.extend(calls(0, 18, "execute"));
    told.extend([said("one"), asked("b")]);
    told.extend(calls(18, 3, "read"));
    told.push(said("two"));
    let log = loaded(told);
    assert_eq!(log.items.len(), 25);
    assert!(!log.items.iter().any(|item| matches!(item, Item::Footer { .. })), "a replay tells no end of a turn");
    let slots = slots_of(&log);
    assert_eq!((slots[1].shown, slots[21].shown), (Shown::Run(18), Shown::Run(3)), "{slots:?}");
    assert!(slots[1..=18].iter().all(|slot| slot.shut), "the first run is shut: the turn is over and the agent said something after it");
    assert!(slots[21..=23].iter().all(|slot| slot.shut), "and so is the second");
    assert_eq!((slots[1].worked, slots[21].worked), (None, None), "how long it took is not known: the line says what the run did");
    assert_eq!((slots[19].shown, slots[24].shown), (Shown::Plain, Shown::Plain), "the answers stay where they are");
}

#[test]
fn what_the_agent_said_between_the_work_of_a_loaded_turn_goes_into_its_line_and_the_answer_stays() {
    // `Fetched 3 pages, ran 18 commands` in his Thread stood under a sentence of the agent's and over its answer.
    let mut told = vec![asked("a"), said("I have enough, I will check the prices.")];
    told.extend(calls(0, 3, "fetch"));
    told.extend(calls(3, 18, "execute"));
    told.push(said("Done. This is the picture."));
    let log = loaded(told);
    let slots = slots_of(&log);
    let last = log.items.len() - 1;
    assert_eq!(slots[1].shown, Shown::Run(22), "the sentence is the first of the run: {slots:?}");
    assert!(slots[1..last].iter().all(|slot| slot.shut), "{slots:?}");
    assert_eq!(slots[last].shown, Shown::Plain, "the last thing that it said is the answer: it stays out");
    assert_eq!(narration_of(&log).iter().filter(|fold| **fold).count(), 1, "the sentence before the work, and no other");
    assert!(narration_of(&log)[1], "{:?}", narration_of(&log));
}

#[test]
fn a_loaded_turn_that_ends_in_its_work_stays_open_as_one_that_has_nothing_to_read_instead() {
    let mut told = vec![asked("a")];
    told.extend(calls(0, 4, "execute"));
    let log = loaded(told);
    let slots = slots_of(&log);
    assert_eq!(slots[1].shown, Shown::Run(4));
    assert!(slots[1..=4].iter().all(|slot| !slot.shut), "with no answer after the work there is nothing under the line to read: {slots:?}");
}

#[test]
fn two_loaded_turns_are_two_lines_and_one_that_has_one_call_is_its_row() {
    let mut told = vec![asked("a")];
    told.extend(calls(0, 3, "read"));
    told.extend([said("first answer"), asked("b")]);
    told.extend(calls(3, 1, "execute"));
    told.extend([said("second answer"), asked("c")]);
    told.extend(calls(4, 2, "search"));
    told.push(said("third answer"));
    let log = loaded(told);
    let slots = slots_of(&log);
    assert_eq!(slots[1].shown, Shown::Run(3));
    assert!(slots[1..=3].iter().all(|slot| slot.shut));
    // Cursor's way (`fix7_thread_look`): a turn of one call is that call, with no line over it (item 6; his messages are 0, 5 and 8).
    assert_eq!(slots[6].shown, Shown::Plain, "{slots:?}");
    assert!(!slots[6].shut);
    assert_eq!(slots[9].shown, Shown::Run(2));
    assert!(slots[9..=10].iter().all(|slot| slot.shut));
}

#[test]
fn a_turn_lived_after_a_loaded_history_is_open_while_it_goes_on_and_shut_when_its_footer_comes() {
    let mut told = vec![asked("a")];
    told.extend(calls(0, 5, "execute"));
    told.push(said("one"));
    let mut log = loaded(told);
    assert!(slots_of(&log)[1..=5].iter().all(|slot| slot.shut));
    // A message of his now, and the agent at work: this turn is lived here, and is read while it goes on.
    for event in [asked("b"), Event::Started].into_iter().chain(calls(5, 4, "execute")).chain([said("so far")]) {
        log.apply(event);
    }
    let going = slots_of(&log);
    assert!(going[1..=5].iter().all(|slot| slot.shut), "what was loaded stays shut: {going:?}");
    assert_eq!(going[8].shown, Shown::Run(4), "{going:?}");
    assert!(going[8..=11].iter().all(|slot| !slot.shut), "the turn that goes on is open: {going:?}");
    assert!(going[8].worked.is_none());
    // Its end shuts it, and says how long it took (the only run of the turn).
    log.apply(done(7));
    let over = slots_of(&log);
    assert!(over[1..=5].iter().all(|slot| slot.shut) && over[1].worked.is_none(), "{over:?}");
    assert!(over[8..=11].iter().all(|slot| slot.shut), "its footer shuts it: {over:?}");
    assert_eq!(over[8].worked, Some(7));
}

#[test]
fn a_message_that_steers_a_turn_that_is_lived_is_not_the_end_of_the_turn_before_it() {
    // A message sent while the agent works (`fix16_agent_steering`) is a message of his in the middle of a turn: what the agent did before it
    // is the same turn, and goes on. Only what was told again from the agent's history is over without a footer.
    let mut log = loaded(vec![asked("a"), said("one")]);
    for event in [asked("b"), Event::Started].into_iter().chain(calls(0, 3, "execute")).chain([said("looking")]) {
        log.apply(event);
    }
    log.apply(asked("steer: look at the other one"));
    for event in calls(3, 2, "execute").into_iter().chain([said("and now")]) {
        log.apply(event);
    }
    let slots = slots_of(&log);
    assert!(slots.iter().filter(|slot| matches!(slot.shown, Shown::Run(_))).all(|slot| !slot.shut), "a turn that goes on has no shut run: {slots:?}");
}

#[test]
fn a_history_of_seven_hundred_items_is_all_set_in_one_pass_and_from_its_last_turn_alike() {
    let mut told = Vec::new();
    for turn in 0..100 {
        told.push(asked(&format!("task {turn}")));
        told.extend(calls(turn * 5, 5, "execute"));
        told.push(said(&format!("answer {turn}")));
    }
    let mut log = loaded(told);
    assert_eq!(log.items.len(), 100 * 7);
    let from_start = slots_of(&log);
    let runs = from_start.iter().filter(|slot| matches!(slot.shown, Shown::Run(5))).count();
    assert_eq!(runs, 100, "a line for each turn");
    assert!(from_start.iter().filter(|slot| matches!(slot.shown, Shown::Run(_) | Shown::Inside(_))).all(|slot| slot.shut));
    // A message of his, and the agent's work: the turns before it are set as they were, from the last turn on.
    for event in [asked("one more"), Event::Started].into_iter().chain(calls(500, 3, "execute")).chain([said("here")]) {
        log.apply(event);
    }
    let all = slots_of(&log);
    let last_turn = 99 * 7;
    let tree = chat_tools::Tree::of(&log.items);
    let again = slots_when(Thoughts::On, Calls::Every, log.history, &log.items, &[], &tree, last_turn, &from_start, None);
    assert_eq!(again, all, "from the start of the last loaded turn it is what it is from the start");
    let now = slots_when(Thoughts::On, Calls::Every, log.history, &log.items, &[], &tree, 100 * 7, &all[..100 * 7], None);
    assert_eq!(now, all, "and from the turn that is lived here");
}

// ---- `ChatLog::history`: how many of the first items were told again ----

fn hello(ready: bool) -> Event {
    Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready, session: Some("old".into()) }
}

#[test]
fn the_history_is_what_was_told_when_the_agent_said_that_it_went_back_to_a_session_and_not_what_is_lived_after_it() {
    let mut log = loaded(vec![asked("a"), said("one"), asked("b"), said("two")]);
    assert_eq!(log.history, 4);
    for event in [asked("c"), Event::Started, said("three"), done(2)] {
        log.apply(event);
    }
    assert_eq!((log.history, log.items.len()), (4, 7), "a turn that is lived is not of it");
}

#[test]
fn a_session_that_told_nothing_of_what_was_said_has_no_history() {
    let mut log = chat::ChatLog::default();
    for event in [Event::Reset, hello(true), asked("typed here"), said("an answer"), Event::Resumed { loaded: false, told: 0 }] {
        log.apply(event);
    }
    assert_eq!(log.history, 0);
}

#[test]
fn a_message_that_waits_at_the_end_is_typed_here_and_is_no_part_of_the_history() {
    let mut log = chat::ChatLog::default();
    for event in [Event::Reset, hello(false), asked("a"), said("one")] {
        log.apply(event);
    }
    log.apply(Event::User { text: "typed while it loads".into(), queued: true, files: Vec::new() });
    log.apply(hello(true));
    log.apply(Event::Resumed { loaded: true, told: 2 });
    assert_eq!((log.history, log.items.len()), (2, 3));
}

#[test]
fn a_rollback_takes_the_history_with_it_and_a_new_start_empties_it() {
    let mut log = loaded(vec![asked("a"), said("one"), asked("b"), said("two")]);
    log.apply(Event::Truncated { keep: 2 });
    assert_eq!((log.history, log.items.len()), (2, 2), "a rollback into the history leaves all of what is left of it");
    log.apply(Event::Truncated { keep: 100 });
    assert_eq!(log.history, 2, "and one that cuts nothing changes nothing");
    log.apply(Event::Reset);
    assert_eq!(log.history, 0, "a conversation told again from its beginning has its own");
}

#[test]
fn a_window_that_comes_late_is_told_the_history_that_the_first_window_had() {
    // `window_resend`: the reset and the hello come first, then what was kept in the order that it was told in: the items, the word of the
    // going back, and what was lived since.
    let told = vec![asked("a"), said("one"), asked("b"), said("two")];
    let lived = || [asked("c"), Event::Started, said("three")];
    let mut first = loaded(told.clone());
    let mut late = chat::ChatLog::default();
    for event in [Event::Reset, hello(true)].into_iter().chain(told).chain([Event::Resumed { loaded: true, told: 4 }]) {
        late.apply(event);
    }
    for event in lived() {
        first.apply(event.clone());
        late.apply(event);
    }
    assert_eq!((late.history, late.items.len()), (first.history, first.items.len()));
    assert_eq!(slots_of(&late), slots_of(&first), "and sets its rows as the first did");
}

#[test]
fn a_message_that_says_what_a_message_of_the_history_said_is_not_taken_for_one_that_was_steered() {
    // A session that has no footers: the turn that goes on begins after the history, and the first message of that turn is the message
    // that began it. `continue` queued while the agent works is a message of its own, whatever the history holds.
    let mut log = loaded(vec![asked("continue"), said("ok"), asked("continue"), said("ok again")]);
    for event in [asked("continue"), Event::Started] {
        log.apply(event);
    }
    log.apply(Event::User { text: "continue".into(), queued: true, files: Vec::new() });
    let users: Vec<(&str, bool)> = log
        .items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued, .. } => Some((text.as_str(), *queued)),
            _ => None,
        })
        .collect();
    assert_eq!(users, [("continue", false), ("continue", false), ("continue", false), ("continue", true)], "no message of the history or of the turn is moved");
    assert_eq!(log.items.len(), 6, "four of the history, the message that began the turn, and the one that waits");
}

#[test]
fn a_steer_that_failed_goes_back_to_the_queue_after_a_history_as_it_did_before_it() {
    let mut log = loaded(vec![asked("a"), said("one")]);
    for event in [asked("go on"), Event::Started, asked("and also this")] {
        log.apply(event);
    }
    // Mended to the NEW fact: the program says that the steer came back by an event of its own, and a `User` that waits is a message of its own.
    log.apply(Event::SteerGivenBack { text: "and also this".into(), files: Vec::new() });
    let users: Vec<(&str, bool)> = log
        .items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued, .. } => Some((text.as_str(), *queued)),
            _ => None,
        })
        .collect();
    assert_eq!(users, [("a", false), ("go on", false), ("and also this", true)], "the steered copy is the one that waits again");
    assert_eq!(log.history, 2);
}

#[test]
fn the_same_words_said_again_after_a_steer_that_the_agent_took_are_a_message_of_their_own_after_a_history() {
    let mut log = loaded(vec![asked("a"), said("one")]);
    for event in [asked("go on"), Event::Started] {
        log.apply(event);
    }
    // A message that waits is moved into the turn and the agent takes it; the person says the same words once more.
    log.apply(Event::User { text: "and also this".into(), queued: true, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::User { text: "and also this".into(), queued: true, files: Vec::new() });
    let users: Vec<(&str, bool)> = log
        .items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued, .. } => Some((text.as_str(), *queued)),
            _ => None,
        })
        .collect();
    assert_eq!(users, [("a", false), ("go on", false), ("and also this", false), ("and also this", true)], "the one that the turn took in stays, and the new one waits behind it");
    assert_eq!(log.history, 2);
}
