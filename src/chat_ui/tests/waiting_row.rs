//! A call that waits for the person's yes says so on its row and its verb stands still: it is not at work, whatever its state says. A call that no ask holds up, one whose ask is answered, a question
//! that is put to the person and a plan are not waited for in this way, and say what they did. The tables are the data: what the log holds of a call and its ask, what the clock of the Thread
//! reads of it, and the verb that its row says and whether that verb shimmers.

use super::*;
use std::time::{Duration, Instant};

/// An ask of the kind `what` about the call `call`, answered or not, with the head that an extension's select has when `select` is set.
fn ask(what: AskKind, call: &str, answered: bool, select: bool) -> Item {
    Item::Ask(Box::new(Ask {
        id: 7,
        what,
        title: "Edit src/main.rs?".into(),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape: chat::Shape { call: Some(call.into()), head: select.then(|| "Pick one".to_string()), ..Default::default() },
        answer: answered.then(|| chat::Answer { label: Some("Allowed".into()), ok: true }),
    }))
}

/// Whether the clock of the Thread holds the call `1` as waiting for a yes, with what the Thread holds of it.
fn waits(state: ToolState, asks: Vec<Item>) -> bool {
    let mut items = vec![user("go"), tool("1", "Edit src/main.rs", "edit", state)];
    items.extend(asks);
    let mut took = HashMap::new();
    note_times_at(&mut took, &items, 1, Instant::now());
    took.get(&1).is_some_and(|seen| seen.asking.is_some())
}

#[test]
fn a_call_is_waited_on_for_a_yes_only_while_a_permission_that_is_about_it_is_open() {
    let cases = [
        ("no ask", ToolState::Running, vec![], false),
        ("a permission that waits", ToolState::Running, vec![ask(AskKind::Permission, "1", false, false)], true),
        ("a permission that was answered", ToolState::Running, vec![ask(AskKind::Permission, "1", true, false)], false),
        ("a permission about another call", ToolState::Running, vec![ask(AskKind::Permission, "2", false, false)], false),
        ("a permission, and the call is done", ToolState::Done, vec![ask(AskKind::Permission, "1", false, false)], false),
        ("a question that waits", ToolState::Running, vec![ask(AskKind::Question, "1", false, false)], false),
        ("a plan that waits", ToolState::Running, vec![ask(AskKind::Plan, "1", false, false)], false),
        ("the select of an extension, which is a question", ToolState::Running, vec![ask(AskKind::Permission, "1", false, true)], false),
    ];
    for (name, state, asks, waiting) in cases {
        assert_eq!(waits(state, asks), waiting, "{name}");
    }
}

#[test]
fn the_row_of_a_call_that_waits_for_a_yes_says_so_and_stands_still_in_every_kind_and_nothing_else_is_said_for_it() {
    // The words are the ones that the card of a helper says of one that waits for a yes, from the same function.
    let words = subagent_card::phase_words(subagent_card::Phase::Waiting);
    assert!(!words.is_empty());
    for kind in ["read", "edit", "delete", "move", "search", "fetch", "execute", "call", "other"] {
        assert_eq!(rich::verb_instead(kind, ToolState::Running, false, true), Some(words), "{kind}: it waits");
        assert_eq!(rich::verb_instead(kind, ToolState::Running, false, false), None, "{kind}: a call at work says what it does");
        // A call that is over is not waited for, whatever the clock says of it.
        for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
            assert_eq!(rich::verb_instead(kind, state, false, true), rich::verb_instead(kind, state, false, false), "{kind} {state:?}: it does not wait any more");
        }
    }
    // The shimmer is the sign that a call is at work: it goes on for a call that runs, and not for one that waits or is over.
    for (state, waiting, shimmers) in [
        (ToolState::Running, false, true),
        (ToolState::Running, true, false),
        (ToolState::Done, false, false),
        (ToolState::Failed, false, false),
        (ToolState::Stopped, false, false),
    ] {
        assert_eq!(rich::shimmers(state, waiting), shimmers, "{state:?} waiting={waiting}");
    }
}

#[test]
fn the_row_goes_back_to_what_it_said_when_the_yes_is_given() {
    let start = Instant::now();
    let mut took = HashMap::new();
    let call = tool("1", "Edit src/main.rs", "edit", ToolState::Running);
    let waiting = |took: &HashMap<usize, rows::Took>| took.get(&1).is_some_and(|seen| seen.asking.is_some());
    note_times_at(&mut took, &[user("go"), call.clone()], 1, start);
    assert!(!waiting(&took), "it is at work");
    note_times_at(&mut took, &[user("go"), call.clone(), ask(AskKind::Permission, "1", false, false)], 2, start + Duration::from_secs(2));
    assert!(waiting(&took), "the card asks for the yes");
    note_times_at(&mut took, &[user("go"), call, ask(AskKind::Permission, "1", true, false)], 2, start + Duration::from_secs(9));
    assert!(!waiting(&took), "the yes is given, and the call goes on");
}
