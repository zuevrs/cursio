//! The words about each option of a choice, as Devin 3000.14.30821 sends them (a real run of 2026-12-09): under its own key of `_meta`, not under `description`.

use super::*;

/// The form that Devin's own question tool sent, as it came over the wire.
fn devin_form() -> Value {
    json!({
        "mode": "form",
        "sessionId": "ninth-bamboo",
        "message": "Which word should the file say?",
        "requestedSchema": {
            "type": "object",
            "properties": {
                "q0": {
                    "type": "string",
                    "title": "Word choice",
                    "description": "Which word should the file say?",
                    "oneOf": [
                        {"const": "ONE", "title": "ONE", "_meta": {"cognition.ai/description": "The file should say ONE"}},
                        {"const": "TWO", "title": "TWO", "_meta": {"cognition.ai/description": "The file should say TWO"}}
                    ]
                }
            },
            "required": ["q0"]
        },
        "_meta": {"cognition.ai/allowOther": true, "cognition.ai/toolCallId": "call_1"}
    })
}

#[test]
fn the_words_that_devin_keeps_under_its_own_key_go_with_their_options() {
    let form = form_of(&devin_form()).expect("a form");
    assert_eq!(form.fields[0].title, "Word choice");
    assert_eq!(form.fields[0].notes, ["The file should say ONE", "The file should say TWO"], "its words about each option are read from its own key");
}

#[test]
fn the_description_of_an_option_is_read_before_the_key_of_devin() {
    let mut params = devin_form();
    params["requestedSchema"]["properties"]["q0"]["oneOf"][0]["description"] = json!("Plain words");
    let form = form_of(&params).expect("a form");
    assert_eq!(form.fields[0].notes, ["Plain words", "The file should say TWO"]);
}
