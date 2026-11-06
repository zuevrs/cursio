//! An `input` that omp asks with `secret: true` (omp 18.13.2: a key, a password, a token) is asked masked and its answer is told to omp and to
//! nobody else: not to the Thread, not to the screen, not to the line's history. The frame is made by these tests from omp's own text for its
//! `InputUiRequest` (`secret?: boolean`, read with `strings` from the 18.16.0 program); no recorded wire holds one, and no real omp is run.

use super::omp_standin::*;
use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::chat::KEPT_PRIVATE;
use crate::ttyio::{Choice, Key, Picked};

const SECRET: &str = "sk-live-7f3a91c04b52";

/// One `input` frame of omp's wire, with the extra fields that a test names.
fn input_frame(extra: Value) -> String {
    let mut frame = json!({"type": "extension_ui_request", "id": "ui-input", "method": "input", "title": "API key", "placeholder": "paste it here"});
    for (key, value) in extra.as_object().expect("fields are an object") {
        frame[key] = value.clone();
    }
    frame.to_string()
}

/// A Thread of omp's protocol that was asked this frame: what it told the window, and the number of the ask.
fn asked(frame: &str) -> (Wired, chat::Shape, u64) {
    let folder = work_folder("omp-rpc-secret-input");
    let mut wired = Wired::start(omp_rpc_options(&folder, None), Vec::new());
    wired.heard();
    let (to_omp, told) = wired.bridge.from_rpc(frame);
    assert!(to_omp.is_empty(), "a question waits for the person: {to_omp:?}");
    for message in told {
        wired.talk.ev(Ev::Agent(message));
    }
    let heard = wired.heard();
    let Some(chat::Event::Ask { id, shape, .. }) = heard.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question in {heard:?}");
    };
    let (shape, id) = (shape.clone(), *id);
    (wired, shape, id)
}

/// What omp was answered, from the frames it received.
fn omp_was_answered(wired: &Wired) -> Value {
    wired.omp.got.iter().find(|frame| frame["type"] == "extension_ui_response").cloned().expect("omp was answered")
}

#[test]
fn a_secret_input_request_is_masked_and_never_logged() {
    let (mut wired, shape, ask) = asked(&input_frame(json!({"secret": true})));
    assert!(shape.secret, "the line that the person writes in is masked: {shape:?}");
    assert!(shape.free.is_some(), "and it is still a line to write: {shape:?}");

    wired.talk.says(chat::Input::Reply { ask, text: SECRET.into() });
    wired.run();

    // omp is told the key whole: it asked for it.
    assert_eq!(omp_was_answered(&wired)["value"], SECRET);
    // The Thread keeps the answer as the card's own line that says it was kept private (`KEPT_PRIVATE`, build151), never as the words.
    let heard = wired.heard();
    let answered: Vec<(Option<String>, bool)> = heard
        .iter()
        .filter_map(|event| match event {
            chat::Event::Answered { id, label, ok } if *id == ask => Some((label.clone(), *ok)),
            _ => None,
        })
        .collect();
    assert_eq!(answered, [(Some(KEPT_PRIVATE.to_string()), true)], "the answer that the Thread keeps: {heard:?}");
    // Nothing that the window was told, nothing on the screen and nothing the pane was told holds the words, or any part of them.
    let everywhere = format!("{:?}\n{:?}\n{:?}", wired.talk.chat, wired.talk.told, wired.talk.screen);
    for part in [SECRET, &SECRET[3..], &SECRET[..8]] {
        assert!(!everywhere.contains(part), "{part:?} is told to someone who is not omp: {everywhere}");
    }
}

#[test]
fn an_input_that_is_not_marked_is_asked_and_told_back_in_its_own_words() {
    // A title that does not sound like a secret: the landed card (build151) also hides a line whose words ask for a key or a token (`elicit::says_secret`).
    for extra in [json!({"title": "Your name"}), json!({"secret": false, "title": "Your name"})] {
        let (mut wired, shape, ask) = asked(&input_frame(extra));
        assert!(!shape.secret, "an input with no mark is a line like any other: {shape:?}");
        wired.talk.says(chat::Input::Reply { ask, text: "Bob".into() });
        wired.run();
        assert_eq!(omp_was_answered(&wired)["value"], "Bob");
        let heard = wired.heard();
        assert!(
            heard.iter().any(|event| matches!(event, chat::Event::Answered { label: Some(label), ok: true, .. } if label == "Bob")),
            "the words are the Thread's line: {heard:?}"
        );
        assert!(wired.talk.plain().contains("Bob"), "and the screen's: {}", wired.talk.plain());
    }
}

#[test]
fn the_form_of_a_secret_says_it_is_write_only_and_the_masked_line_is_never_remembered() {
    // The form that the engine is put (JSON Schema's own word for a value that is given and never read back).
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&input_frame(json!({"secret": true})));
    let Some(Message::Request { params, .. }) = told.iter().find(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")) else {
        panic!("a form in {told:?}");
    };
    let property = &params["requestedSchema"]["properties"]["value"];
    assert_eq!(property["writeOnly"], true, "{params}");
    // An input with no mark has no such word.
    let (_, told) = OmpRpcBridge::new().from_rpc(&input_frame(json!({})));
    let Some(Message::Request { params, .. }) = told.iter().find(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")) else {
        panic!("a form in {told:?}");
    };
    assert!(params["requestedSchema"]["properties"]["value"].get("writeOnly").is_none(), "{params}");

    // The line at the terminal shows a dot for each letter, and the arrows bring back nothing of what it was given.
    let mut line = Choice::secret("API key".to_string());
    for ch in "hunter22".chars() {
        assert!(line.apply(&Key::Char(ch)).is_none());
    }
    let drawn = line.redraw(60);
    assert!(drawn.contains("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"), "a dot for each letter: {drawn:?}");
    assert!(!drawn.contains("hunter"), "{drawn:?}");
    assert!(matches!(line.apply(&Key::Enter), Some(Picked::Text(words)) if words == "hunter22"));
    assert!(line.apply(&Key::Up).is_none());
    let after = line.redraw(60);
    assert!(!after.contains("hunter") && !after.contains('\u{2022}'), "the line is empty and the history has nothing: {after:?}");
}
