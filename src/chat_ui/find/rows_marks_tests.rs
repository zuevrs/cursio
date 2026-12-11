//! The find that stays open under the rows of a Thread (`Find::refresh_rows`): the rows know where they were changed (`Rows::first_changed_since`), so a chunk of an answer gives a signature to the row
//! that grew and to the rows after it, and not to every row of a conversation of a day. What it says is what a pass that reads every item says, in every change that a conversation has: a row that
//! grew, was put in, taken out, swapped, cut off, changed with no place said, or a question that was answered. What is counted is signatures and reads, which no machine changes.
use super::*;
use crate::chat::{Answer, Ask, AskKind, Rows, Shape, Tool, ToolState};
use crate::testkit::mutate::Rng;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(id: &str, title: &str, state: ToolState, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "execute".into(),
        state,
        details: printed.iter().map(|text| Detail::Output(text.to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn permission(id: u64, title: &str, call_id: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: vec![Detail::Added(format!("run {title}"))],
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: Some(call_id.into()), ..Default::default() },
        answer: None,
    }))
}

/// A conversation of `exchanges` turns: the message, a thought, two calls with what they printed, and the answer.
fn conversation(exchanges: usize) -> Vec<Item> {
    let mut items = Vec::with_capacity(exchanges * 5 + 1);
    for turn in 0..exchanges {
        items.push(user(&format!("Turn {turn}: look at module {turn} and say how the merge of its folds goes")));
        items.push(Item::Thought(format!("Reading module {turn}.")));
        items.push(call(&format!("a{turn}"), &format!("cargo test --lib mod_{turn}"), ToolState::Done, &["running 4 tests", "test smoke ... ok"]));
        items.push(call(&format!("b{turn}"), &format!("Edit src/mod_{turn}.rs"), ToolState::Done, &["+pub fn render_row() {}"]));
        items.push(Item::Said(format!("### Module {turn}\n\nThe layout pass of frame {turn} runs once and the **fold** of the rows is kept.")));
    }
    items
}

/// What a find that is opened on `rows` and asked `words` says, with the thoughts left out as the one under test leaves them out: every item is read.
fn from_scratch(rows: &Rows, words: &str, thoughts_left_out: bool) -> Vec<usize> {
    let mut find = Find::default();
    find.leave_out_thoughts(thoughts_left_out, rows);
    find.open(rows);
    find.ask(rows, words);
    find.matches
}

#[test]
fn a_chunk_of_an_answer_gives_a_signature_to_the_row_that_grew_and_not_to_every_row_of_the_conversation() {
    let mut rows = Rows::new(conversation(300));
    rows.push(Item::Said("Looking at it.".into()));
    let mut find = Find::default();
    find.open(&rows);
    find.ask(&rows, "needle");
    // The first pass over the rows makes the verdicts and says which rows they are of.
    find.refresh_rows(&rows);
    let _ = (take_sigs(), take_reads());
    for chunk in 0..40 {
        if let Some(Item::Said(text)) = rows.last_mut() {
            text.push_str(if chunk == 30 { " and the needle is here" } else { " and more words of it" });
        }
        find.refresh_rows(&rows);
        if chunk == 29 {
            assert!(find.matches.is_empty(), "the words are not said yet");
        }
    }
    let (sigs, reads) = (take_sigs(), take_reads());
    assert!(sigs <= 40 * 2, "40 chunks of an answer under {} rows gave a signature to {sigs} of them", rows.len());
    assert!(reads <= 40 * 2, "and read {reads}");
    assert_eq!(find.matches, [rows.len() - 1], "the answer says the words now, and only it");
    assert_eq!(find.matches, from_scratch(&rows, "needle", false));

    // The same chunks told to a find that is not told which rows changed give every row a signature, as every pass did before the rows said where they changed.
    let mut plain = Find::default();
    plain.open(&rows);
    plain.ask(&rows, "needle");
    plain.refresh(&rows);
    let _ = take_sigs();
    for _ in 0..5 {
        if let Some(Item::Said(text)) = rows.last_mut() {
            text.push_str(" and some more");
        }
        plain.refresh(&rows);
    }
    assert!(take_sigs() >= 5 * (rows.len() - 2), "a pass that does not know where the rows changed looks at each of them");
}

#[test]
fn a_change_that_does_not_say_where_it_is_made_is_read_from_the_first_row() {
    let mut rows = Rows::new(conversation(50));
    rows.push(Item::Said("Looking at it.".into()));
    let mut find = Find::default();
    find.open(&rows);
    find.ask(&rows, "needle");
    find.refresh_rows(&rows);
    let _ = take_sigs();
    // A row near the start says the words, and the change is made by a way through all the rows.
    for item in rows.iter_mut().take(3) {
        if let Item::Thought(text) = item {
            text.push_str(" and the needle is in it");
        }
    }
    find.refresh_rows(&rows);
    assert_eq!(find.matches, [1], "the thought that was changed under the bar says the words now");
    assert!(take_sigs() >= rows.len() - 2, "every row was given its signature again, for nobody said where the change was");
    assert_eq!(find.matches, from_scratch(&rows, "needle", false));
}

#[test]
fn a_question_that_is_answered_under_the_bar_is_read_again_whichever_rows_changed() {
    let mut rows = Rows::new(conversation(30));
    rows.push(call("run", "cargo needle", ToolState::Done, &["ok"]));
    rows.push(permission(1, "cargo needle", "run"));
    let ask_at = rows.len() - 1;
    let mut find = Find::default();
    find.open(&rows);
    find.ask(&rows, "needle");
    find.refresh_rows(&rows);
    let before = find.matches.clone();
    // The question is answered, and so is another row put after it: the rows before the answer are as they were.
    if let Some(Item::Ask(ask)) = rows.get_mut(ask_at) {
        ask.answer = Some(Answer { ok: true, label: Some("Allow".into()) });
    }
    rows.push(Item::Said("The needle is found.".into()));
    find.refresh_rows(&rows);
    assert_eq!(find.matches, from_scratch(&rows, "needle", false));
    assert_ne!(find.matches, before);
}

#[test]
fn what_the_find_says_of_rows_that_grow_are_put_in_are_taken_out_or_changed_is_what_a_pass_that_reads_everything_says() {
    let words = ["needle", "module 7", "fold", "no such file"];
    let kinds = |rng: &mut Rng, at: usize| -> Item {
        let word = ["needle", "fold", "no such file", "plain words"][rng.below(4)];
        match rng.below(6) {
            0 => user(&format!("Turn {at}: say {word}")),
            1 => Item::Thought(format!("Thinking about {word} at {at}.")),
            2 => call(&format!("c{at}"), &format!("cargo test {word}"), ToolState::Done, &["running 4 tests", word]),
            3 => {
                let said = format!("error: {word}");
                call(&format!("c{at}"), &format!("Run {at}"), ToolState::Failed, &[said.as_str()])
            }
            4 => Item::Said(format!("### Answer {at}\n\nThe {word} is said here.")),
            _ => Item::Note { text: format!("Note about {word}"), bad: false },
        }
    };
    for seed in [3_u64, 11, 29, 47] {
        let mut rng = Rng::new(seed);
        let mut rows = Rows::new(conversation(12));
        rows.push(call("run", "cargo run", ToolState::Running, &[]));
        rows.push(permission(1, "cargo run", "run"));
        let (mut query, mut thoughts_left_out) = (words[0], false);
        let mut find = Find::default();
        find.open(&rows);
        find.ask(&rows, query);
        find.refresh_rows(&rows);
        for step in 0..160 {
            let len = rows.len();
            let what = match rng.below(14) {
                0 | 1 | 2 => {
                    let item = kinds(&mut rng, step);
                    rows.push(item);
                    "push"
                }
                3 | 4 => {
                    if let Some(Item::Said(text)) = rows.last_mut() {
                        text.push_str(" and the needle again");
                    } else if let Some(last) = rows.last_mut() {
                        *last = Item::Said("An answer that began.".into());
                    }
                    "last_mut"
                }
                5 => {
                    let at = rng.below(len);
                    let item = kinds(&mut rng, step);
                    rows[at] = item;
                    "index_mut"
                }
                6 => {
                    let at = rng.below(len);
                    if let Some(Item::Said(text) | Item::Thought(text)) = rows.get_mut(at) {
                        text.push_str(" fold");
                    }
                    "get_mut"
                }
                7 => {
                    let at = rng.below(len + 1);
                    let item = kinds(&mut rng, step);
                    rows.insert(at, item);
                    "insert"
                }
                8 if len > 6 => {
                    let at = rng.below(len);
                    let _ = rows.remove(at);
                    "remove"
                }
                9 if len > 6 => {
                    let (one, other) = (rng.below(len), rng.below(len));
                    rows.swap(one, other);
                    "swap"
                }
                10 if len > 12 && rng.below(3) == 0 => {
                    rows.truncate(len - 1 - rng.below(4));
                    "truncate"
                }
                11 => {
                    let at = rng.below(len);
                    for item in rows.iter_mut().skip(at).take(2) {
                        if let Item::Said(text) = item {
                            text.push_str(" and the needle");
                        }
                    }
                    "iter_mut"
                }
                12 => {
                    let asks: Vec<usize> = rows.iter().enumerate().filter(|(_, item)| matches!(item, Item::Ask(_))).map(|(at, _)| at).collect();
                    if let Some(&at) = asks.get(rng.below(asks.len().max(1))) {
                        if let Some(Item::Ask(ask)) = rows.get_mut(at) {
                            ask.answer = Some(Answer { ok: true, label: Some("Allow".into()) });
                        }
                    }
                    "answer"
                }
                _ => {
                    // The bar's own changes: other words, or the thoughts left out or let in.
                    if rng.below(2) == 0 {
                        query = words[rng.below(words.len())];
                        find.ask(&rows, query);
                    } else {
                        thoughts_left_out = !thoughts_left_out;
                        find.leave_out_thoughts(thoughts_left_out, &rows);
                    }
                    "bar"
                }
            };
            find.refresh_rows(&rows);
            assert_eq!(find.matches, from_scratch(&rows, query, thoughts_left_out), "seed {seed}, step {step}, after `{what}` ({} rows, asking `{query}`)", rows.len());
        }
    }
}
