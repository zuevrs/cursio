//! What Claude Code and Codex each said they can do when their session began, read through the engine from the answers that the pinned adapters really gave (`captures/`),
//! and the same answers as a later version of an adapter could give them, with its modes gone, or with less said than the card records. A Thread draws what the agent lists and
//! asks only for what it listed, so a chip that a version no longer lists is not drawn and asks nothing, and a capability that an agent no longer says is the agent's word, not the
//! card's, and not the other agent's. The older recordings (`said.rs`, `session_actions/tests`) stand as they are.

use super::*;
use crate::chat::ChatLog;
use crate::vendors::session_actions::{Fork, Live, Said, SessionActions, Target};

/// The last `Said` that the window was told.
fn declared(told: &[chat::Event]) -> Said {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Declared { said } => Some(said.clone()),
            _ => None,
        })
        .expect("the window is told what the agent said")
}

/// A Thread that began with what the agent said, and what the window was told while it did.
fn started(options: Options, heard: &Heard) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(options);
    talk.begins_with(heard);
    let told = talk.heard();
    (talk, told)
}

/// The view that a window makes of a Thread that is quiet, from what it was told.
fn view_of(told: &[chat::Event]) -> SessionActions {
    let mut log = ChatLog::default();
    for event in told {
        log.apply(event.clone());
    }
    log.session_actions(Target::default(), Live::idle())
}

/// The last word that the window was told of whether the agent takes a picture.
fn takes_pictures(told: &[chat::Event]) -> Option<bool> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Takes { image } => Some(*image),
        _ => None,
    })
}

/// A later version of the adapter that lists no modes: not the older list, and not the option, and for Codex not the collaboration mode either.
fn without_modes(mut heard: Heard, options: &[&str]) -> Heard {
    heard.init["agentInfo"]["version"] = json!("9.9.9");
    heard.session.as_object_mut().expect("an object").remove("modes");
    heard.session["configOptions"].as_array_mut().expect("a list").retain(|option| !options.iter().any(|id| option["id"] == *id));
    heard
}

/// A later version of the adapter that says less of itself than the card records of the pinned one: it does not go back to a session, takes no picture and has no word of steering.
fn saying_less(mut heard: Heard) -> Heard {
    heard.init["agentInfo"]["version"] = json!("9.9.9");
    heard.init["agentCapabilities"]["loadSession"] = json!(false);
    heard.init["agentCapabilities"]["sessionCapabilities"].as_object_mut().expect("an object").remove("resume");
    heard.init["agentCapabilities"]["sessionCapabilities"].as_object_mut().expect("an object").remove("fork");
    heard.init["agentCapabilities"]["promptCapabilities"]["image"] = json!(false);
    heard.init["_meta"].as_object_mut().expect("an object").remove("steering");
    heard
}

#[test]
fn what_each_pinned_adapter_said_is_what_the_window_is_told_of_it() {
    for (name, options, wire, version, whole) in [
        ("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, "0.115.1", true),
        ("Codex", codex_options as fn() -> Options, CODEX_WIRE, "2.13.0", false),
    ] {
        let (_, told) = started(options(), &heard_in(wire));
        let said = declared(&told);
        assert_eq!(said.version, version, "{name}");
        assert!(said.spoke && said.load && said.resume && said.image && said.embedded && said.steering, "{name}: {said:?}");
        assert_eq!(said.fork, Fork::Session, "{name}");
        // Claude Code takes the whole message into the turn by its own request; Codex's request carries words only, so its word of steering does not make it so.
        assert_eq!(said.whole_in_turn, whole, "{name}");
        assert_eq!(takes_pictures(&told), Some(true), "{name}");
        let view = view_of(&told);
        assert!(view.pictures.from_this_run() && view.pictures.is_confirmed(), "{name}: the picture is the agent's word: {:?}", view.pictures);
        assert!(view.resume.from_this_run() && view.fork.from_this_run(), "{name}: going back and forking are the agent's word too");
        assert_eq!(view.steer_files.is_confirmed(), whole, "{name}: the message with files goes into a turn only where the agent takes the whole of it");
        assert!(view.steer.is_confirmed(), "{name}: words go into a turn");
    }
}

#[test]
fn a_version_that_lists_no_modes_draws_no_mode_and_asks_for_none_though_the_card_of_the_pinned_one_has_them() {
    let cases = [
        ("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, vec!["mode"], vec![("mode", "plan")]),
        ("Codex", codex_options as fn() -> Options, CODEX_WIRE, vec!["mode", "collaboration_mode"], vec![("mode", "read-only"), ("collaboration_mode", "plan")]),
    ];
    for (name, options, wire, gone, picks) in cases {
        let (mut talk, told) = started(options(), &without_modes(heard_in(wire), &gone));
        assert_eq!(declared(&told).version, "9.9.9", "{name}: the version is the one that answered");
        let shown: Vec<String> = settings_told(&told).into_iter().map(|item| item.id).collect();
        assert!(gone.iter().all(|id| !shown.iter().any(|shown| shown == id)), "{name}: a mode that the version does not list is not drawn: {shown:?}");
        assert!(shown.iter().any(|id| id == "model"), "{name}: what it does list is: {shown:?}");
        let from = talk.sent.len();
        for (id, value) in &picks {
            set(&mut talk, id, value);
        }
        assert!(out_since(&talk, from).is_empty(), "{name}: a pick of a mode that is not listed asks the agent nothing: {:?}", out_since(&talk, from));
        // What the agent says of its mode by itself does not make a chip that it never listed.
        talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
        let now: Vec<String> = settings_now(&mut talk).into_iter().map(|item| item.id).collect();
        assert!(gone.iter().all(|id| !now.iter().any(|shown| shown == id)), "{name}: {now:?}");
    }
}

#[test]
fn a_version_that_says_less_than_the_card_records_is_held_to_what_it_said() {
    for (name, options, wire, whole_before) in [
        ("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, true),
        ("Codex", codex_options as fn() -> Options, CODEX_WIRE, false),
    ] {
        let (_, told) = started(options(), &saying_less(heard_in(wire)));
        let said = declared(&told);
        assert_eq!(said.version, "9.9.9", "{name}");
        assert!(said.spoke && !said.load && !said.resume && !said.image && !said.steering && !said.whole_in_turn, "{name}: {said:?}");
        assert_eq!(said.fork, Fork::None, "{name}");
        assert_eq!(takes_pictures(&told), Some(false), "{name}: the window is told that no picture is taken");
        let view = view_of(&told);
        assert!(view.pictures.is_unsupported() && view.resume.is_unsupported() && view.fork.is_unsupported(), "{name}: the agent's silence after it spoke is its answer: {:?}", view.all());
        assert!(view.pictures.from_this_run() && view.resume.from_this_run(), "{name}: and it is the agent's word, not the card's");
        // Claude Code's request is taken only where the agent says so; Codex's is its own, and what the adapter says of steering does not change it.
        assert_eq!(view.steer.is_confirmed(), !whole_before, "{name}: words into a turn: {:?}", view.steer);
        assert!(!view.steer_files.is_confirmed(), "{name}: the whole message into a turn: {:?}", view.steer_files);
        // The two that never rest on the agent's word are the same for every version.
        assert!(view.text.is_confirmed() && view.queue.is_confirmed(), "{name}");
    }
}

#[test]
fn a_session_that_lists_no_model_draws_no_model_and_asks_for_none() {
    for (name, options, wire, who) in [("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE, "claude"), ("Codex", codex_options as fn() -> Options, CODEX_WIRE, "codex")] {
        let mut heard = heard_in(wire);
        heard.session["configOptions"].as_array_mut().expect("a list").retain(|option| option["id"] != "model");
        heard.session.as_object_mut().expect("an object").remove("models");
        let (mut talk, told) = started(options(), &heard);
        assert!(settings_told(&told).iter().all(|item| item.id != "model"), "{name} ({who}): no model chip where none is listed");
        let from = talk.sent.len();
        set(&mut talk, "model", "gpt-6.2-sol");
        set(&mut talk, "model", "sonnet");
        assert!(out_since(&talk, from).is_empty(), "{name}: nothing is asked for a model that was never listed: {:?}", out_since(&talk, from));
    }
}
