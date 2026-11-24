//! What the head of a run of the calls of helpers counts (b3987): a head that stands over rows says the number of them, or says what else it counts, and never a number that is smaller than
//! the rows under it and nothing more. Codex words each step of a child's life as a call of its own (`Start subagent`, `Interact with subagent`, `Complete subagent`), so a run of two
//! children has six rows under a head that counted two agents.

use super::*;

fn call(id: &str, title: &str) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: "subagent".into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// The numbers that a line says, in the order it says them.
fn numbers(words: &str) -> Vec<usize> {
    words.split(|letter: char| !letter.is_ascii_digit()).filter(|digits| !digits.is_empty()).map(|digits| digits.parse().expect("digits are a number")).collect()
}

/// A turn in which `children` helpers each get started, are spoken to `spoken` times and are ended: the calls of all of them are one run, which is the items after the message.
fn helpers(children: usize, spoken: usize) -> Vec<Item> {
    let mut items = vec![Item::User { text: "audit the loaders".into(), queued: false, files: Vec::new() }];
    for child in 0..children {
        items.push(call(&format!("start{child}"), &format!("Start subagent helper{child}")));
        for word in 0..spoken {
            items.push(call(&format!("word{child}-{word}"), &format!("Interact with subagent helper{child}")));
        }
        items.push(call(&format!("end{child}"), &format!("Complete subagent helper{child}")));
    }
    items
}

#[test]
fn the_head_of_a_run_of_helper_calls_says_all_the_rows_under_it_in_the_numbers_it_has() {
    for (children, spoken) in [(1, 0), (1, 2), (2, 1), (3, 2)] {
        let items = helpers(children, spoken);
        let rows = items.len() - 1;
        let (words, _) = rows::fold_words_of_run(&items, 1, rows, None, None, |_| false);
        let said = numbers(&words);
        assert!(!said.is_empty(), "the head counts what it heads: {words:?} over {rows} rows");
        assert_eq!(said.iter().sum::<usize>(), rows, "{children} helpers, each spoken to {spoken} times, are {rows} rows, and the head says {words:?}: what it counts is the rows, or it says what else it counts");
    }
}
