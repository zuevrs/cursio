//! How Grok's card says its question tool when the call is first told (`reword_call`). The frame is the real one of 1.0.89 (`captures/grok-1206-question-list-run`): the title is the name of the
//! tool and the call carries the `questions` it was given; the frame that gives the call a better title comes after it and is not what a row is told. The name that the row is given is one that the
//! live line already turns into `Asking questions` (`chat_ui::tests::live_line_says` holds `AskUserQuestion`, which `step_words` reads as the same name).

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

/// What the card says of a call with this title, of the kind that Grok gave it, and what it was given.
fn said(title: &str, input: Option<&Value>) -> Option<Reworded> {
    VendorId::Grok.spec().acp_quirks.reword_call(&CallWords { title, kind: "other", meta: None, input, places: None })
}

fn asked() -> Value {
    json!({"questions": [{"question": "You haven't given me a task yet - what should I do first in this Thread?",
        "options": [{"label": "Explore the workspace (Recommended)", "description": "I list the files here."}, {"label": "Nothing yet", "description": "I stand by."}]}]})
}

#[test]
fn the_question_tool_is_said_in_words_and_not_by_the_name_of_the_tool() {
    assert_eq!(said("ask_user_question", Some(&asked())), Some(Reworded::titled("Ask User Question")));
    assert_eq!(said("  ASK_USER_QUESTION ", Some(&asked())), Some(Reworded::titled("Ask User Question")));
}

#[test]
fn a_call_that_only_has_that_name_or_that_asks_nothing_is_left_as_it_came() {
    // The frame that retitles the call with the question says nothing new.
    assert_eq!(said("Ask: You haven't given me a task yet - what should I do first in this Thread?", Some(&asked())), None);
    // A call of that name that was given no questions is no question of the person's to be said.
    assert_eq!(said("ask_user_question", None), None);
    assert_eq!(said("ask_user_question", Some(&json!({}))), None);
    assert_eq!(said("ask_user_question", Some(&json!({"questions": "what next?"}))), None);
    // Another tool that was given questions is not this one.
    assert_eq!(said("survey", Some(&asked())), None);
}
