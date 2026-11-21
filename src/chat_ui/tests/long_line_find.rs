//! The Thread's find over an item that is one line of a million characters (a minified bundle a tool printed, a blob an agent pasted in
//! its answer): how long the first pass of `Find` takes on the thread's CPU clock, for each kind of item and for lines of Markdown whose
//! marks do not pair, which is where the reading of an answer into plain words could grow with the square of the line. Measured on
//! 2026-10-27 with the crate built at opt-level 0, the slowest it is: 5 to 87 ms for the first pass and 2.4 ms or less for the next key,
//! so nothing is capped and these pin that it need not be.

use super::*;
use crate::acp::Detail;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

fn tool_printing(text: String) -> Item {
    Item::Tool(chat::Tool {
        id: "t-1".into(),
        title: "cat bundle.min.js".into(),
        kind: "execute".into(),
        state: chat::ToolState::Done,
        details: vec![Detail::Output(text)],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn user_saying(text: String) -> Item {
    Item::User { text, queued: false, files: Vec::new() }
}

/// Runs of backticks of every length from 1 up, each followed by a space. A run is closed by the end of the next one, so this pairs.
fn growing_ticks(total: usize) -> String {
    let mut out = String::new();
    let mut run = 1;
    while out.len() < total {
        out.push_str(&"`".repeat(run));
        out.push(' ');
        run += 1;
    }
    out
}

/// Each shape of an item of about a million characters, with the word that is asked for at the very end of it.
fn shapes() -> Vec<(&'static str, Item)> {
    let ending = |text: String| format!("{text} needle");
    vec![
        ("a tool's output of one letter", tool_printing(ending("x".repeat(1_000_000)))),
        ("a tool's output of Cyrillic", tool_printing(ending("Привет МИР ".repeat(90_000)))),
        ("what a person typed", user_saying(ending("lorem ipsum dolor sit amet ".repeat(37_000)))),
        ("an answer of plain prose", Item::Said(ending("lorem ipsum dolor sit amet ".repeat(37_000)))),
        ("an answer of Markdown that pairs", Item::Said(ending("*a* **b** `c` [d](e) _f_ ~~g~~ ".repeat(32_000)))),
        ("an answer of stars that do not shut", Item::Said(ending("*a ".repeat(333_000)))),
        ("an answer of underscores that do not shut", Item::Said(ending("_a ".repeat(333_000)))),
        ("an answer of opening brackets", Item::Said(ending("[a](b ".repeat(166_000)))),
        ("an answer of runs of ticks that grow", Item::Said(ending(growing_ticks(1_000_000)))),
        ("an answer of one run of ticks and nothing after", Item::Said(ending(format!("`{}", "a".repeat(999_999))))),
        ("an answer of escapes", Item::Said(ending("\\*a".repeat(333_000)))),
    ]
}

#[test]
fn a_find_over_an_item_of_a_million_characters_takes_what_it_is_worth_and_finds_the_word_at_its_end() {
    for (what, item) in shapes() {
        let items = vec![user_saying("hello".into()), item];
        let mut find = find::Find::default();
        let began = thread_cpu_time();
        find.open(&items);
        find.ask(&items, "needle");
        let first = thread_cpu_time().saturating_sub(began);
        // Ten times what the slowest took, so that a loaded machine does not fail it and a pass that costs the square of the line always does.
        assert!(first < Duration::from_secs(1), "{what}: the first pass took {first:?} of CPU time");
        assert_eq!(find.count(), 1, "{what}: the item that says it");
        assert_eq!(find.item(), Some(1), "{what}: the item that is looked at");
        let began = thread_cpu_time();
        find.ask(&items, "needles");
        let next = thread_cpu_time().saturating_sub(began);
        assert!(next < Duration::from_millis(500), "{what}: the next key took {next:?} of CPU time");
        assert_eq!(find.count(), 0, "{what}: a word that it does not say");
    }
}

#[test]
fn the_time_of_a_find_in_an_answer_grows_with_its_length_and_not_faster() {
    // Ten times the answer is about ten times the time: a reading that cost the square of the length would cost a hundred times. The least of
    // four passes is taken, the first of which warms what the others find ready.
    let said = |text: &str| vec![user_saying("hello".into()), Item::Said(format!("{text} needle"))];
    let marks = "*a* **b** `c` [d](e) _f_ ~~g~~ ";
    let (small, big) = (said(&marks.repeat(3_200)), said(&marks.repeat(32_000)));
    let least = |items: &[Item]| {
        (0..4)
            .map(|_| {
                let mut find = find::Find::default();
                let began = thread_cpu_time();
                find.ask(items, "needle");
                thread_cpu_time().saturating_sub(began)
            })
            .min()
            .expect("a time")
    };
    let (small_took, big_took) = (least(&small).max(Duration::from_millis(1)), least(&big));
    assert!(big_took < small_took * 40, "100,000 characters took {small_took:?} and 1,000,000 took {big_took:?}");
}
