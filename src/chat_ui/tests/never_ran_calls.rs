//! A call that never ran is no work of its turn. `activity::count_tool` counts none of them (the run was aborted before the call began, and the words of a fold never say that it was
//! made), so a fold that took them in as rows had more rows than its line had things to say, and a run of nothing else was a closed line with no words in it. The list sets each as the
//! row it is, and whatever the turn is made of, every run that it does set says each of the rows that it holds. As data, in `slots_when`, with no window.

use super::*;
use crate::activity::Tally;

/// What omp says in the result of a call that the abort of the run came before.
const NEVER_RAN: &str = "Tool was not executed because the run was aborted: Interrupted by user.";

fn user() -> Item {
    Item::User { text: "start three agents".into(), queued: false, files: Vec::new() }
}

/// A call that went and read a file.
fn read(id: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Read src/{id}.rs"),
        kind: "read".into(),
        state: ToolState::Done,
        details: vec![Detail::File(format!("src/{id}.rs"))],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
    })
}

/// A call that the abort came before: the write that starts an agent, which omp says was not executed.
fn never(id: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: "agent_start".into(),
        kind: "other".into(),
        state: ToolState::Stopped,
        details: vec![Detail::Output(NEVER_RAN.into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: How::Stopped, words: "stopped".into(), secs: 3 }
}

fn set(calls: Calls, items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, calls, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

/// How many things the words of a tally say were done: each kind of call, and the thoughts.
fn counted(tally: &Tally) -> u32 {
    tally.read + tally.searched + tally.fetched + tally.ran + tally.edited + tally.agents + tally.other + tally.thoughts
}

#[test]
fn a_call_that_never_ran_is_no_work_of_its_turn_and_every_fold_that_the_list_sets_says_each_row_that_it_holds() {
    let turns: [(&str, Vec<Item>); 5] = [
        ("two calls that never ran and nothing else", vec![user(), never("a"), never("b"), footer()]),
        ("two calls that never ran where the turn goes on", vec![user(), never("a"), never("b")]),
        ("a read, and then a call that never ran", vec![user(), read("a"), never("b"), footer()]),
        ("two reads, and then two calls that never ran", vec![user(), read("a"), read("b"), never("c"), never("d"), footer()]),
        ("a call that never ran, and then two reads", vec![user(), never("a"), read("b"), read("c"), footer()]),
    ];
    for (name, items) in turns {
        for calls in [Calls::Every, Calls::Grouped] {
            let slots = set(calls, &items);
            for (at, item) in items.iter().enumerate() {
                if matches!(item, Item::Tool(tool) if tool.title == "agent_start") {
                    assert_eq!(slots[at].shown, Shown::Plain, "{name} ({calls:?}): a call that never ran is a row of its own, in no fold: {:?}", slots[at].shown);
                }
                // The line of a fold says what its rows did: a row that the words leave out is a row more than the line has to say.
                if let Shown::Run(count) = slots[at].shown {
                    let tally = run_tally(&items[at..at + count], at, |_| false);
                    assert_eq!(counted(&tally) as usize, count, "{name} ({calls:?}): the fold of {count} rows from {at} says {} of them: {tally:?}", counted(&tally));
                }
            }
        }
    }
}
