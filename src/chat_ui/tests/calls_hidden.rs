//! The choice `Hide calls` of the settings (`HideCalls`, `Config::hide_calls`): which calls have no row, and how the rows round them are set. The rule that all of these say in
//! turn is that a call that has no row is nothing to the rest, as a thought that is not shown is: the rows are what they would be had the agent never made it, and the call
//! is still an item of the session. A call that failed or that asks is never one of them. The window that shows it is `window_tests/calls_hidden.rs`.

use super::*;

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn call(id: &str, kind: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: id.into(), title: format!("Read {id}"), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A call that ended well.
fn done(id: &str) -> Item {
    call(id, "read", ToolState::Done, Vec::new())
}

/// A call that is at work.
fn running(id: &str) -> Item {
    call(id, "read", ToolState::Running, Vec::new())
}

/// A call that the agent says failed.
fn failed(id: &str) -> Item {
    call(id, "read", ToolState::Failed, Vec::new())
}

/// A command that the agent calls done and that ended with a code that is not 0 (OpenCode says `completed` of such a command): it went badly all the same.
fn ended_with_a_code(id: &str) -> Item {
    call(id, "execute", ToolState::Done, vec![Detail::Exit(2)])
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

/// The question that a call waits on, with the answer it has: none while it asks.
fn asking(call_id: &str, answer: Option<bool>) -> Item {
    let shape = chat::Shape { call: Some(call_id.into()), ..Default::default() };
    Item::Ask(Box::new(Ask {
        id: 1,
        what: AskKind::Permission,
        title: format!("Read {call_id}"),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape,
        answer: answer.map(|ok| chat::Answer { label: Some(if ok { "Allowed" } else { "Refused" }.into()), ok }),
    }))
}

const WORDS: [HideCalls; 4] = [HideCalls::Nothing, HideCalls::Worked, HideCalls::All, HideCalls::Answers];

fn hides(hide: HideCalls, items: &[Item], at: usize) -> bool {
    hides_call(hide, items, at, &govern::PermissionPairs::of(items))
}

fn slots_with(hide: HideCalls, thoughts: Thoughts, calls: Calls, items: &[Item]) -> Vec<Slot> {
    slots_hiding(hide, thoughts, calls, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

fn shown_of(hide: HideCalls, calls: Calls, items: &[Item]) -> Vec<Shown> {
    slots_with(hide, Thoughts::On, calls, items).into_iter().map(|slot| slot.shown).collect()
}

// ---- which calls ----------------------------------------------------------------------------------------------------------------------

#[test]
fn each_word_leaves_out_the_calls_it_says_and_never_one_that_failed() {
    // The state of the call, and for each word (none, worked, all, answers) whether the call has no row.
    let table: [(&str, Item, [bool; 4]); 5] = [
        ("it worked", done("1"), [false, true, true, true]),
        ("it is at work", running("1"), [false, false, true, true]),
        ("it was stopped", call("1", "read", ToolState::Stopped, Vec::new()), [false, false, true, true]),
        ("the agent says it failed", failed("1"), [false, false, false, false]),
        ("it ended with a code that is not 0", ended_with_a_code("1"), [false, false, false, false]),
    ];
    for (state, item, wanted) in table {
        let items = [user(), item];
        for (hide, wanted) in WORDS.into_iter().zip(wanted) {
            assert_eq!(hides(hide, &items, 1), wanted, "{state}, {hide:?}");
        }
    }
}

#[test]
fn what_is_no_plain_call_is_never_left_out_whatever_the_word_says() {
    let mut step = done("2");
    if let Item::Tool(tool) = &mut step {
        tool.parent = Some("1".into());
    }
    let cards = [
        ("the reply to a slash command", call("1", crate::activity::SLASH, ToolState::Done, Vec::new())),
        ("a call that begins a helper", call("1", crate::activity::SUBAGENT, ToolState::Done, Vec::new())),
        ("a call that is a helper at work", call("1", crate::activity::SUBAGENT, ToolState::Running, Vec::new())),
        ("the approval of a plan", call("1", ask_card::PLAN_CALL, ToolState::Done, Vec::new())),
        ("a step that a helper takes", step),
    ];
    for (what, item) in cards {
        let items = [user(), call("1", crate::activity::SUBAGENT, ToolState::Running, Vec::new()), item];
        for hide in WORDS {
            assert!(!hides(hide, &items, 2), "{what}: {hide:?}");
            assert!(!hides(hide, &items, 1), "a helper's own call stays: {hide:?}");
        }
    }
}

#[test]
fn a_call_that_asks_is_never_left_out_and_one_that_was_let_is_a_call_like_the_others() {
    let mut printed = done("1");
    if let Item::Tool(tool) = &mut printed {
        tool.state = ToolState::Running;
        tool.details = vec![Detail::Output("reading".into())];
    }
    // It asks: the question is not answered, and the call has something to say beside it.
    let asks = [user(), printed.clone(), asking("1", None)];
    // It was refused, and the agent calls the call done all the same: the call has no row and the question says so (already so before the choice).
    let refused = [user(), done("1"), asking("1", Some(false))];
    // It was let: the question has no row (the call it let stands for it) and the call is one that worked.
    let allowed = [user(), done("1"), asking("1", Some(true))];
    for hide in WORDS {
        assert!(!hides(hide, &asks, 1), "a call that asks stays: {hide:?}");
        assert!(!hides(hide, &refused, 1), "a refused call is not hidden by the choice: {hide:?}");
        assert_eq!(hides(hide, &allowed, 1), hide != HideCalls::Nothing, "a call that was let and worked: {hide:?}");
        assert!(!hides(hide, &allowed, 2) && !hides(hide, &asks, 2), "a question is no call: {hide:?}");
    }
}

// ---- the rows -------------------------------------------------------------------------------------------------------------------------

#[test]
fn with_the_word_none_the_rows_are_what_they_were_before_the_choice() {
    let turn = |first: Vec<Item>| {
        let mut items = vec![user()];
        items.extend(first);
        items.push(footer());
        items
    };
    let cases = [
        turn(vec![done("1"), failed("2"), done("3"), said("done")]),
        turn(vec![thought("a"), done("1"), said("A"), running("2"), said("done")]),
        vec![user(), done("1"), done("2"), running("3")],
    ];
    for items in cases {
        for calls in [Calls::Every, Calls::Grouped] {
            let before = slots_when(Thoughts::On, calls, 0, &items, &[], &chat_tools::Tree::of(&items), 0, &[], None);
            assert_eq!(slots_with(HideCalls::Nothing, Thoughts::On, calls, &items), before, "{calls:?}");
        }
    }
}

#[test]
fn the_calls_that_worked_have_no_row_and_the_one_that_failed_is_a_row_of_its_own() {
    // 0 his message, 1 a call that worked, 2 one that failed, 3 one that worked, 4 the answer, 5 the end.
    let items = vec![user(), done("1"), failed("2"), done("3"), said("done"), footer()];
    assert_eq!(shown_of(HideCalls::Nothing, Calls::Every, &items)[1..4], [Shown::Run(3), Shown::Inside(1), Shown::Inside(1)], "as it was: one line of three calls");
    for hide in [HideCalls::Worked, HideCalls::All, HideCalls::Answers] {
        let shown = shown_of(hide, Calls::Every, &items);
        assert_eq!(shown[1..4], [Shown::Hidden, Shown::Plain, Shown::Hidden], "{hide:?}: the call that failed is a lone call, which is a row and no line");
        assert_eq!(shown[4], Shown::Plain, "the answer is a row, {hide:?}");
    }
}

#[test]
fn a_call_at_work_keeps_its_row_with_the_word_worked_and_loses_it_with_all() {
    // 0 his message, 1 a call that worked, 2 a call that failed, 3 a call at work (the turn goes on).
    let items = vec![user(), done("1"), failed("2"), running("3")];
    assert_eq!(shown_of(HideCalls::Worked, Calls::Grouped, &items), [Shown::Plain, Shown::Hidden, Shown::Run(2), Shown::Inside(2)], "the two rows that are drawn are one line (grouped)");
    assert_eq!(shown_of(HideCalls::All, Calls::Grouped, &items), [Shown::Plain, Shown::Hidden, Shown::Plain, Shown::Hidden], "the one that fails is the one row that is left");
    assert_eq!(shown_of(HideCalls::Worked, Calls::Every, &items)[3], Shown::Inside(2), "a row of the run that is open while the turn goes on");
}

#[test]
fn a_call_that_has_no_row_is_a_step_inside_a_run_and_does_not_cut_it_in_two_or_stay_at_its_end() {
    // 0 his message, then two calls that failed with a call that worked between them, and two that worked after them.
    let items = vec![user(), failed("1"), done("2"), failed("3"), done("4"), done("5")];
    let shown = shown_of(HideCalls::Worked, Calls::Every, &items);
    assert_eq!(shown[1], Shown::Run(3), "one run over the two rows that are drawn and the call between them, which the run stops before the end of");
    assert_eq!(shown[2], Shown::Hidden);
    assert_eq!(shown[3], Shown::Inside(1));
    assert_eq!(shown[4..], [Shown::Hidden, Shown::Hidden], "what worked after the run has no row and is no part of it");
}

#[test]
fn a_run_that_is_all_calls_that_worked_is_no_run() {
    let items = vec![user(), thought("a"), done("1"), done("2"), said("done"), footer()];
    let shown = shown_of(HideCalls::Worked, Calls::Every, &items);
    assert_eq!(shown[1], Shown::Run(1), "the thought that has no call with a row after it stands by itself, a run of one row");
    assert_eq!(shown[2..4], [Shown::Hidden, Shown::Hidden]);
}

#[test]
fn answers_only_is_all_the_calls_and_the_thoughts_left_out_as_the_switch_does() {
    let items = vec![user(), thought("a"), done("1"), said("A"), thought("b"), failed("2"), running("3"), said("done"), footer()];
    for calls in [Calls::Every, Calls::Grouped] {
        assert_eq!(slots_with(HideCalls::Answers, Thoughts::On, calls, &items), slots_with(HideCalls::All, Thoughts::Off, calls, &items), "{calls:?}");
        // And the thoughts of a Thread that shows them are rows with the word `all`.
        let all = shown_of(HideCalls::All, calls, &items);
        assert_ne!(all[1], Shown::Hidden, "{calls:?}: the thought has its row");
        assert_eq!(shown_of(HideCalls::Answers, calls, &items)[1], Shown::Hidden, "{calls:?}: and has none with the word answers");
    }
    // A turn that goes on, with words of the agent among its calls: the words are rows, and so is the call that failed.
    let going = vec![user(), thought("a"), done("1"), said("A"), failed("2"), running("3")];
    assert_eq!(shown_of(HideCalls::All, Calls::Every, &going), [Shown::Plain, Shown::Run(1), Shown::Hidden, Shown::Plain, Shown::Plain, Shown::Hidden], "all: the thought is still a row");
    assert_eq!(shown_of(HideCalls::Answers, Calls::Every, &going), [Shown::Plain, Shown::Hidden, Shown::Hidden, Shown::Plain, Shown::Plain, Shown::Hidden], "answers: what the agent says stays, with the call that failed");
}

#[test]
fn the_thoughts_stay_with_the_words_none_worked_and_all() {
    let items = vec![user(), thought("a"), done("1"), said("A"), footer()];
    for hide in [HideCalls::Nothing, HideCalls::Worked, HideCalls::All] {
        assert_ne!(shown_of(hide, Calls::Every, &items)[1], Shown::Hidden, "{hide:?}");
    }
}

#[test]
fn what_the_agent_said_while_it_worked_is_taken_in_by_a_run_only_where_a_call_that_has_a_row_follows_it() {
    let items = vec![user(), said("Let me look"), done("1"), said("Found it"), footer()];
    let pairs = govern::PermissionPairs::of(&items);
    let folded = |hide| turn::folded_narration_hiding(hide, Thoughts::On, &items, &pairs, 0);
    assert_eq!(folded(HideCalls::Nothing), [false, true, false, false, false], "as it was: it is folded into the work after it");
    for hide in [HideCalls::Worked, HideCalls::All, HideCalls::Answers] {
        assert_eq!(folded(hide), [false; 5], "{hide:?}: no call with a row is after it, so it stays where it is");
    }
    let failing = vec![user(), said("Let me look"), failed("1"), said("Found it"), footer()];
    assert_eq!(turn::folded_narration_hiding(HideCalls::All, Thoughts::On, &failing, &govern::PermissionPairs::of(&failing), 0), [false, true, false, false, false], "a call that failed is work that follows");
}

#[test]
fn the_slots_of_the_last_turn_are_set_again_with_the_calls_left_out_as_all_of_them_are() {
    let first = vec![user(), thought("a"), done("1"), failed("2"), said("done"), footer()];
    let mut items = first.clone();
    items.extend([user(), done("3"), thought("b"), failed("4"), running("5"), done("6")]);
    for hide in WORDS {
        for calls in [Calls::Every, Calls::Grouped] {
            let base = slots_hiding(hide, Thoughts::On, calls, 0, &first, &[], &chat_tools::Tree::of(&first), 0, &[], None);
            let tree = chat_tools::Tree::of(&items);
            let from_the_turn = slots_hiding(hide, Thoughts::On, calls, 0, &items, &[], &tree, first.len(), &base, None);
            assert_eq!(from_the_turn, slots_hiding(hide, Thoughts::On, calls, 0, &items, &[], &tree, 0, &[], None), "{hide:?}, {calls:?}");
        }
    }
}

#[test]
fn a_call_that_has_no_row_leaves_no_room_above_the_rows_round_it() {
    // The gap above a row is set by what is drawn before it: two calls that failed with calls that worked between them are neighbours.
    let with = vec![user(), failed("1"), done("2"), done("3"), failed("4")];
    let without = vec![user(), failed("1"), failed("4")];
    let gaps = |items: &[Item], hide| slots_with(hide, Thoughts::On, Calls::Every, items).into_iter().filter(|slot| slot.shown != Shown::Hidden).map(|slot| slot.gap).collect::<Vec<f32>>();
    assert_eq!(gaps(&with, HideCalls::Worked), gaps(&without, HideCalls::Worked), "as if the calls that worked were never made");
}

// ---- the find -------------------------------------------------------------------------------------------------------------------------

fn titled(id: &str, title: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: "read".into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

#[test]
fn a_call_that_has_no_row_is_not_found_and_is_found_again_when_the_rows_come_back() {
    let items = vec![
        user(),
        titled("1", "Read tokenizer.rs", ToolState::Done),
        titled("2", "Run tokenizer tests", ToolState::Failed),
        said("Fixed the tokenizer."),
        thought("The tokenizer drops a newline"),
        footer(),
    ];
    let mut find = find::Find::default();
    find.open(&items);
    find.ask(&items, "tokenizer");
    assert_eq!(find.count(), 4, "the two calls, the answer and the thought");
    find.leave_out_calls(HideCalls::Worked, &items);
    assert_eq!(find.count(), 3, "the call that worked has no row to light");
    assert!(find.hit(1).is_none() && find.hit(2).is_some(), "the call that failed has its row, and is lit");
    find.leave_out_calls(HideCalls::Answers, &items);
    assert_eq!(find.count(), 2, "the answer and the call that failed: the thought has no row either");
    assert!(find.hit(4).is_none());
    // Typed on: the matches are narrowed from the last pass, and still leave them out.
    find.ask(&items, "tokenizer tests");
    assert_eq!(find.count(), 1);
    find.leave_out_calls(HideCalls::Nothing, &items);
    assert_eq!(find.count(), 1, "only the call that failed says it");
    find.ask(&items, "tokenizer");
    assert_eq!(find.count(), 4, "every row is back, and so is what it says");
}

#[test]
fn what_the_find_leaves_out_is_the_threads_and_not_the_bars_so_it_stays_when_the_bar_is_shut_and_opened_again() {
    let items = vec![user(), titled("1", "Read parser.rs", ToolState::Done), said("done")];
    let mut find = find::Find::default();
    find.leave_out_calls(HideCalls::All, &items);
    find.ask(&items, "parser");
    find.open(&items);
    assert_eq!(find.count(), 0);
    find.close();
    find.open(&items);
    assert_eq!(find.count(), 0);
}
