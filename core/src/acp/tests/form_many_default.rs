//! A form's choice of many that the agent ticked beforehand (b1443). The protocol words it as a `default` that is a list of the values that are
//! ticked; the card used to come with every box empty, so a person who sent it as it stood sent nothing of what the agent had ticked. Now the card
//! comes with those boxes ticked, in the window and at the terminal, and sending it as it stands sends them.

use super::*;

/// What omp sends for a question with answers of which any may be chosen (the shape of `dialog_of_two`'s second question: a key `q0`, the titles in
/// `anyOf`, the line for words of one's own beside it), with a `default` that ticks one of the three, names a value that is none of them, and
/// names the first one twice.
fn dialog() -> Value {
    json!({"jsonrpc": "2.0", "id": 70, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Which parts?",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "array", "title": "Which parts?",
                   "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}, {"const": "lint", "title": "Lint"}]},
                   "default": ["tests", "gone", "tests"]},
            "q0__other": {"type": "string", "title": "Other (type your own)"},
        }},
    }})
}

#[test]
fn the_boxes_that_the_agent_ticked_beforehand_are_ticked_in_the_card_and_sent_as_they_stand() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(dialog());
    // The window's card: several may be chosen, and the one that the agent ticked is picked (a value that is no option, and a value said twice,
    // pick nothing more).
    let told = talk.heard();
    let shape = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Ask { shape, .. } => Some(shape.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"));
    assert_eq!((shape.multi, shape.picked.as_slice()), (true, &[1][..]), "{shape:?}");
    // The terminal's card: the same box is ticked, and the others are not.
    let screen = talk.plain();
    for row in ["1. [ ] Docs", "2. [x] Tests", "3. [ ] Lint", "4. [ ] Other (type your own)"] {
        assert!(screen.contains(row), "{row:?} is not in\n{screen}");
    }
    // The last row sends what stands ticked, and it is what the agent ticked: none of the values that it did not offer, and none twice.
    talk.types(b"5");
    assert_eq!(talk.sent.last().unwrap()["id"], 70);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"q0": ["tests"]}}));
    assert!(talk.asks_is_empty());
}
