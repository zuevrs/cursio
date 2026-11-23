//! The two ways of setting the work of a turn that Cursor has beside `Grouped` and `Every call` (b3269), as data in `slots_when`, with no window: `Diff focus` and `Detailed` give each call its row as
//! `Every call` does, and they do not fold the rows into one line when the turn ends, since what they are for is to leave the diffs and what the commands printed in sight.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn read(n: usize) -> Item {
    Item::Tool(Tool {
        id: format!("r{n}"),
        title: format!("Read src/file{n}.rs"),
        kind: "read".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn set(calls: Calls, items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, calls, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

#[test]
fn the_ways_that_open_things_keep_the_work_of_a_finished_turn_as_it_was_and_every_call_folds_it() {
    let items = vec![user("go"), read(1), read(2), read(3), Item::Said("Read three files.".into()), Item::Footer { how: How::Fine, words: "done".into(), secs: 9 }];
    for (calls, folds) in [(Calls::Every, true), (Calls::DiffFocus, false), (Calls::Detailed, false)] {
        let going = set(calls, &items[..4]);
        assert!(!going[1].shut, "{calls:?}: open while the turn goes on");
        assert_eq!(going[1].shown, Shown::Run(3), "{calls:?}: the three reads are one run, as they are with every call");
        let over = set(calls, &items);
        assert_eq!(over[1].shut, folds, "{calls:?}: the run of a turn that is over is folded into one line only where the way folds it");
    }
    // Grouped is shut all the time, as it was.
    assert!(set(Calls::Grouped, &items[..4])[1].shut && set(Calls::Grouped, &items)[1].shut);
}
