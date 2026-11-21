//! A turn of nothing but replies to slash commands has no fold. A reply is no tool that ran (`activity::count_tool` counts none of them), so a run of two replies was a closed line
//! with no words in it. The list sets each reply as the row it is, and whatever the turn is made of, every run that it does set has something in its count. As data, in
//! `slots_when`, with no window.

use super::*;
use crate::activity::SLASH;

fn user() -> Item {
    Item::User { text: "/status".into(), queued: false, files: Vec::new() }
}

fn call(id: &str, kind: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("/{id}"),
        kind: kind.into(),
        state: ToolState::Done,
        details: vec![Detail::Output("ok".into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 3 }
}

fn set(calls: Calls, items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, calls, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

#[test]
fn a_turn_of_nothing_but_replies_to_slash_commands_is_no_fold_and_every_fold_that_the_list_sets_has_words_to_say() {
    let reply = |id: &str| call(id, SLASH);
    let read = |id: &str| call(id, "read");
    let turns: [(&str, Vec<Item>); 4] = [
        ("two replies and nothing else", vec![user(), reply("status"), reply("context"), footer()]),
        ("two replies where the turn goes on", vec![user(), reply("status"), reply("context")]),
        ("a read, and then two replies", vec![user(), read("a"), reply("status"), reply("context"), footer()]),
        ("two replies, and then two reads", vec![user(), reply("status"), reply("context"), read("a"), read("b"), footer()]),
    ];
    for (name, items) in turns {
        for calls in [Calls::Every, Calls::Grouped] {
            let slots = set(calls, &items);
            for (at, item) in items.iter().enumerate() {
                if matches!(item, Item::Tool(tool) if tool.kind == SLASH) {
                    assert_eq!(slots[at].shown, Shown::Plain, "{name} ({calls:?}): a reply is a row of its own, in no fold: {:?}", slots[at].shown);
                }
                // The line of a fold says what its items did: a fold of items that count for nothing is a line with no words.
                if let Shown::Run(count) = slots[at].shown {
                    let tally = run_tally(&items[at..at + count], at, |_| false);
                    assert!(!tally.is_empty(), "{name} ({calls:?}): the fold of {count} items from {at} has nothing to say: {tally:?}");
                }
            }
        }
    }
}
