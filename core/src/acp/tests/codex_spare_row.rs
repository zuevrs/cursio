//! Codex's question has no spare row (`fix185` t2, b741; the study `research28`, and the real check C67 of 2026-11-03 23:3x).
//!
//! A client that says `elicitation` is asked Codex's own question as a form (codex-acp 2.3.0): the choice, and a line for a note beside it
//! (`<key>_note`, `_meta.codex.role: user_note`). For a question that allows an answer of its own the adapter ends the choice with a row for it,
//! `None of the above` with the words `Provide a different answer in the note field`. The Thread already has a row for words of its own, so the
//! two rows stood side by side, and the real card showed `ONE`, `TWO`, `None of the above` and the free row `Other` (the row that the adapter
//! worded `Other`, in what it said before, was already taken out: `elicit.rs` pops it). Now it pops this one too, and what is typed goes back as
//! the row's own value, which is what the adapter expects for an answer in the note field.

use super::*;

/// The question of Codex's Plan mode as C67 had it: two choices and the adapter's own last row, with the note field beside them.
fn codex_question(id: u64, last_row: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form",
        "message": "Codex needs your input to continue.",
        "requestedSchema": {
            "type": "object",
            "properties": {
                "q_word": {
                    "type": "string",
                    "title": "Which word should the file say?",
                    "description": "Word",
                    "oneOf": [
                        {"const": "ONE", "title": "ONE", "description": "The first word"},
                        {"const": "TWO", "title": "TWO", "description": "The second word"},
                        last_row,
                    ],
                },
                "q_word_note": {"type": "string", "title": "Additional answer or note", "_meta": {"codex": {"questionId": "q_word", "role": "user_note"}}},
            },
            "required": ["q_word"],
        },
    }})
}

fn none_of_the_above() -> Value {
    json!({"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."})
}

/// A Thread with the question put to it, and what its window was told of it.
fn asked(last_row: Value) -> (Talk, u64, Vec<String>, chat::Shape) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(codex_question(31, last_row));
    let told = talk.heard();
    let Some(chat::Event::Ask { id, offers, shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question in {told:?}");
    };
    let (id, offers, shape) = (*id, offers.clone(), shape.clone());
    (talk, id, offers, shape)
}

#[test]
fn the_row_that_the_adapter_adds_for_an_answer_of_its_own_is_not_offered_beside_the_free_row() {
    let (_, _, offers, shape) = asked(none_of_the_above());
    assert_eq!(offers, ["ONE", "TWO"], "the adapter's own last row is the note field's door, and the Thread has one of its own");
    assert_eq!(shape.notes, ["The first word", "The second word"]);
    assert_eq!(shape.free.as_deref(), Some("Other"), "the one row for words of their own");
}

#[test]
fn words_typed_in_its_place_go_back_in_the_note_field_with_the_row_that_the_adapter_made_for_them() {
    let (mut talk, ask, _, _) = asked(none_of_the_above());
    talk.says(chat::Input::Reply { ask, text: "  THREE  ".into() });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 31);
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"q_word": "None of the above", "q_word_note": "THREE"}}),
        "the choice is the adapter's own row, and the words are its note"
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn a_choice_that_is_picked_is_sent_as_before() {
    let (mut talk, ask, _, _) = asked(none_of_the_above());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"q_word": "TWO"}}));
}

#[test]
fn the_older_row_that_was_worded_other_is_still_taken_out_and_still_goes_back_as_other() {
    let (mut talk, ask, offers, _) = asked(json!({"const": "Other", "title": "Other", "description": "Provide a different answer in the note field."}));
    assert_eq!(offers, ["ONE", "TWO"]);
    talk.says(chat::Input::Reply { ask, text: "THREE".into() });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"q_word": "Other", "q_word_note": "THREE"}}));
}

#[test]
fn the_row_may_carry_the_adapters_sentence_after_its_name_and_is_taken_out_all_the_same() {
    for row in [
        json!({"const": "None of the above", "title": "None of the above - Provide a different answer in the note field", "description": ""}),
        json!({"const": "None of the above", "title": "None of the above"}),
        json!({"const": "Something else", "title": "Something else", "description": "Provide a different answer in the note field."}),
        json!({"const": "none of the above", "title": "None Of The Above."}),
    ] {
        let (_, _, offers, _) = asked(row.clone());
        assert_eq!(offers, ["ONE", "TWO"], "{row}");
    }
}

#[test]
fn a_row_of_the_agents_own_that_is_worded_alike_stays_where_there_is_no_note_field_beside_the_choice() {
    // Claude Code's and omp's questions have a companion of their own, and a question with none keeps every row it was given: the row is the
    // agent's own option, and nothing else says what to do with words.
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 32, "method": "elicitation/create", "params": {
        "mode": "form",
        "message": "Which word?",
        "requestedSchema": {"type": "object", "properties": {"q": {
            "type": "string",
            "title": "Which word?",
            "oneOf": [{"const": "ONE", "title": "ONE"}, {"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."}],
        }}},
    }}));
    let told = talk.heard();
    let (_, _, _, offers) = ask_of(&told);
    assert_eq!(offers, ["ONE", "None of the above"]);
}

#[test]
fn an_option_that_only_begins_with_the_same_words_is_the_agents_own_and_stays() {
    let (_, _, offers, _) = asked(json!({"const": "none", "title": "None of the above files", "description": "Leave every file as it is"}));
    assert_eq!(offers, ["ONE", "TWO", "None of the above files"]);
    let (_, _, offers, _) = asked(json!({"const": "other", "title": "Others", "description": "The other files"}));
    assert_eq!(offers, ["ONE", "TWO", "Others"]);
}
