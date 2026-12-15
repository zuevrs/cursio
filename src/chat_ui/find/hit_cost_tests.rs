//! What an answer that says the words costs the find each time a letter is typed on: counted in the requests that the pass makes of the allocator (`testkit::alloc`), so that it is the same on
//! every machine. The places of the words in an answer are counted in the texts that its views draw (`Site`), and an answer that was read once is not read again; counting them makes no list.
use super::*;
use crate::testkit::alloc::{Asked, asked_in};

/// A conversation of `count` turns, the answer of each in several texts and a block of code, all of them saying `module`.
fn conversation(count: usize) -> Vec<Item> {
    (0..count)
        .flat_map(|n| {
            [
                Item::User { text: format!("Question {n}"), queued: false, files: Vec::new() },
                Item::Said(format!(
                    "### Module {n}\n\nThe first module of answer {n} says module again.\n\nA second paragraph that is about the module.\n\n- one module\n- another module\n\n```rust\nfn module() {{}}\nfn other_module() {{}}\n```"
                )),
            ]
        })
        .collect()
}

/// What the pass that comes of one more letter, typed after the words were asked for and narrowed once, asks of the allocator, in a conversation whose answers all say the words.
fn one_more_letter(turns: usize) -> Asked {
    let items = conversation(turns);
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "mod");
    find.ask(&items, "modu");
    let (_, asked) = asked_in(|| find.ask(&items, "modul"));
    assert_eq!(find.count(), turns, "every answer says the words");
    assert!(find.places() >= turns * 6, "the places of the words are counted one by one: {} for {turns} answers", find.places());
    asked
}

#[test]
fn a_letter_typed_on_asks_the_allocator_for_next_to_nothing_for_each_answer_that_says_the_words() {
    let (few, many) = (one_more_letter(50), one_more_letter(400));
    let more = 350;
    assert!(
        many.requests <= few.requests + more * 4 && many.bytes <= few.bytes + (more as u64) * 512,
        "a pass over 400 answers asks for more than one over 50 by more than a few requests for each: {few:?} against {many:?}"
    );
}
