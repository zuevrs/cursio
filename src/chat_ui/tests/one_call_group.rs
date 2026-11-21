//! A thought with ONE call after it is a group line, and only a LONE call is a row (b2494, his A987a «они не упираются прямо в чат», Cursor 3.30): the thought and the call were two rows
//! with nothing over them, and are one line now (`Ran 1 command`) with the two rows under it, as the work of a turn is drawn where it is two things. A thought that stands alone stays a
//! row of its own, and so does a call that stands alone (a line over one row opens to the same row twice). As data, in `slots_when`, with no window; `window_tests::live_line_rows`
//! draws the open group.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn call(n: usize, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: format!("c{n}"),
        title: format!("cargo test step{n}"),
        kind: "execute".into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 9 }
}

fn set(calls: Calls, items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, calls, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

const WAYS: [(Calls, &str); 2] = [(Calls::Grouped, "grouped"), (Calls::Every, "every call")];

#[test]
fn a_thought_with_one_call_after_it_is_a_group_line_however_the_calls_are_set() {
    for (calls, way) in WAYS {
        let items = vec![user("go"), thought("Mapping the loader"), call(1, ToolState::Done), said("Done."), footer()];
        let slots = set(calls, &items);
        assert_eq!((slots[1].shown, slots[2].shown), (Shown::Run(2), Shown::Inside(1)), "{way}: the thought and the call are one line over two rows");
        assert_eq!(slots[3].shown, Shown::Plain, "{way}: and the answer is a row of its own, where it was");
    }
}

#[test]
fn a_call_with_a_thought_after_it_is_the_same_group() {
    for (calls, way) in WAYS {
        let items = vec![user("go"), call(1, ToolState::Done), thought("hm"), said("Done."), footer()];
        let slots = set(calls, &items);
        assert_eq!((slots[1].shown, slots[2].shown), (Shown::Run(2), Shown::Inside(1)), "{way}");
    }
}

#[test]
fn a_lone_call_is_a_row_of_its_own_however_the_calls_are_set() {
    for (calls, way) in WAYS {
        let items = vec![user("go"), call(1, ToolState::Done), said("Done."), footer()];
        let slots = set(calls, &items);
        assert_eq!(slots[1].shown, Shown::Plain, "{way}: one call is no line with a row under it");
    }
}

#[test]
fn a_call_that_goes_on_alone_is_a_row_too() {
    for (calls, way) in WAYS {
        let items = vec![user("go"), call(1, ToolState::Running)];
        assert_eq!(set(calls, &items)[1].shown, Shown::Plain, "{way}");
    }
}

#[test]
fn a_thought_that_stands_alone_stays_a_row_and_is_drawn_bare_while_the_turn_goes_on() {
    let items = vec![user("go"), thought("hm")];
    assert_eq!(set(Calls::Every, &items)[1].shown, Shown::Run(1), "its own run of one, as it was: no group of two");
    assert_eq!(set(Calls::Grouped, &items)[1].shown, Shown::Plain, "grouped, a run of less than two rows is the row it is");
    assert!(turn::is_bare(1, true, false, None), "a run of one that nothing has shut and that has no time to tell is the row alone, with no line over it");
}

#[test]
fn a_group_of_two_has_its_line_and_is_no_bare_row() {
    assert!(!turn::is_bare(2, true, false, None), "a thought and a call are two rows: the line is over them");
    assert!(!turn::is_bare(1, false, false, None), "a run that is shut has its line");
}

#[test]
fn two_thoughts_and_a_call_and_two_calls_are_groups_as_they_were() {
    for (calls, way) in WAYS {
        let two_and_one = vec![user("go"), thought("a"), thought("b"), call(1, ToolState::Done), said("Done."), footer()];
        assert_eq!(set(calls, &two_and_one)[1].shown, Shown::Run(3), "{way}: two thoughts and a call");
        let two_calls = vec![user("go"), call(1, ToolState::Done), call(2, ToolState::Done), said("Done."), footer()];
        assert_eq!(set(calls, &two_calls)[1].shown, Shown::Run(2), "{way}: two calls");
    }
}

#[test]
fn the_group_of_a_thought_and_a_call_stands_open_while_the_turn_goes_on_where_the_calls_are_every_one_and_shut_where_they_are_grouped() {
    let going = vec![user("go"), thought("Mapping the loader"), call(1, ToolState::Running)];
    let every = set(Calls::Every, &going);
    assert_eq!((every[1].shown, every[2].shown), (Shown::Run(2), Shown::Inside(1)));
    assert!(!every[1].shut && !every[2].shut, "every call is shown while the turn goes on: the call that goes on has its row in sight");
    let grouped = set(Calls::Grouped, &going);
    assert!(grouped[1].shut && grouped[2].shut, "grouped is shut from the first call on: the line says what the agent does, as it does for a longer run");
    let over = vec![user("go"), thought("Mapping the loader"), call(1, ToolState::Done), said("Done."), footer()];
    assert!(set(Calls::Every, &over)[1].shut, "and every call shuts it once the turn is over and has its answer");
}
