//! The fold line of a run says how many of its calls failed, and says it once: the call that ended a turn badly has the card of the
//! footer already. The words of the line are tested in `activity::fold_failures`; the drawing of it is in `window_tests/fold_failures.rs`.

use super::*;
use turn::ended_the_turn;

fn call(id: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: "cargo test".into(),
        kind: "execute".into(),
        state,
        details,
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 1 }
}

#[test]
fn the_call_that_ended_a_failed_turn_is_not_counted_again_and_a_call_that_the_agent_went_on_from_is() {
    let failed = || call("1", ToolState::Failed, vec![]);
    let cases: [(&str, Vec<Item>, usize, bool); 8] = [
        ("a call failed and the turn failed", vec![user(), failed(), footer(How::Failed)], 1, true),
        ("a command ended with a code and the turn failed", vec![user(), call("1", ToolState::Done, vec![Detail::Exit(2)]), footer(How::Failed)], 1, true),
        ("a call failed and the turn ended well", vec![user(), failed(), footer(How::Fine)], 1, false),
        ("a call failed and the turn was stopped", vec![user(), failed(), footer(How::Stopped)], 1, false),
        ("a call failed, the agent went on, and the turn failed for what came later", vec![user(), failed(), Item::Said("again".into()), footer(How::Failed)], 1, false),
        ("a call that went well, and the turn failed", vec![user(), call("1", ToolState::Done, vec![]), footer(How::Failed)], 1, false),
        ("a call that was stopped, and the turn failed", vec![user(), call("1", ToolState::Stopped, vec![]), footer(How::Failed)], 1, false),
        ("a call failed and the turn goes on", vec![user(), failed()], 1, false),
    ];
    for (name, items, at, expected) in cases {
        assert_eq!(ended_the_turn(&items, at), expected, "{name}");
    }
}

#[test]
fn a_run_counts_its_failed_calls_and_not_those_of_a_child_agent() {
    let items = [
        user(),
        call("1", ToolState::Done, vec![]),
        call("2", ToolState::Failed, vec![]),
        call("3", ToolState::Failed, vec![]),
        call("4", ToolState::Done, vec![Detail::Exit(1)]),
        call("5", ToolState::Stopped, vec![]),
    ];
    let tally = run_tally(&items[1..], 1, |_| false);
    assert_eq!((tally.ran, tally.failed), (5, 3), "two failed and one ended with a code; the one that was stopped did not fail");
    // The call at place 3 is a step of a child agent: it is not a call of this run, as its kind is not counted either.
    let own = run_tally(&items[1..], 1, |at| at == 3);
    assert_eq!((own.ran, own.failed), (4, 2));
}

#[test]
fn what_the_agent_said_between_steps_is_taken_into_the_fold_only_in_a_turn_that_is_over_and_what_it_ends_with_stays() {
    let said = |text: &str| Item::Said(text.into());
    let work = |id: &str| call(id, ToolState::Done, vec![]);
    let cases: [(&str, Vec<Item>, Vec<bool>); 6] = [
        ("a turn that goes on keeps all its words, as they are being read", vec![user(), said("a"), work("1"), said("b"), work("2"), said("c")], vec![false; 6]),
        (
            "a turn that is over takes in the words that work comes after, and the answer stays",
            vec![user(), said("a"), work("1"), said("b"), work("2"), said("c"), footer(How::Fine)],
            vec![false, true, false, true, false, false, false],
        ),
        ("words with no work after them are its answer, over or not", vec![user(), work("1"), said("a"), footer(How::Fine)], vec![false; 4]),
        ("a turn of words alone has nothing to take in", vec![user(), said("a"), said("b"), footer(How::Fine)], vec![false; 4]),
        (
            "only the turn that is over takes its words in, and the one after it that goes on keeps them",
            vec![user(), said("a"), work("1"), said("b"), footer(How::Fine), user(), said("c"), work("2"), said("d")],
            vec![false, true, false, false, false, false, false, false, false],
        ),
        ("a turn that failed is as over as one that ended well", vec![user(), said("a"), work("1"), footer(How::Failed)], vec![false, true, false, false]),
    ];
    for (name, items, expected) in cases {
        assert_eq!(turn::folded_narration(&items), expected, "{name}");
    }
}
