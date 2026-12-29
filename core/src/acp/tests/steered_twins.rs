//! A message said again while one in the same words was taken into the turn is a message of its own, in the window and in the Thread that a window that comes later is told. The program tells a message that
//! waits as `Event::User { queued: true }` every time it is said, and a steer that the agent did not take by an event of its own (`Event::SteerGivenBack`): no words tell the one from the other, and the
//! window never takes the one for the other by what they say. Stand-in agents only, never a real one.

use super::*;

/// The program of Codex's adapter, as a Thread starts it: the card of the agent is the card of its command, and Codex takes a message into the turn that runs (`turn/steer`).
fn codex() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

/// A Thread of Codex that is at work on `first` (the turn is id 3), and the log of a window that was told it.
fn at_work(first: &str) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { command: codex(), prompt: Some(first.into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    hear(&mut talk, &mut log);
    (talk, log)
}

/// What the window was told since it last looked, taken into its log.
fn hear(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

/// The messages of the person's in the log, in the order of its rows: the words, and `(waits)` after the ones that wait for their turn.
fn rows(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } => Some(if *queued { format!("{text} (waits)") } else { text.clone() }),
            _ => None,
        })
        .collect()
}

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: vec![] });
}

/// Send now is pressed on the first message that waits: the agent is asked to take it into the turn, and the request is returned.
fn steer(talk: &mut Talk, words: &str) -> Value {
    talk.says(chat::Input::SendNow { at: 0, text: words.into() });
    talk.sent.iter().rev().find(|line| line["method"] == "turn/steer").expect("the agent was asked to take the message into the turn").clone()
}

/// The agent takes the message into the turn.
fn takes(talk: &mut Talk, asked: &Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"turnId": asked["params"]["expectedTurnId"]}}));
}

/// The agent says that it cannot take the message into the turn.
fn refuses(talk: &mut Talk, asked: &Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "error": {"code": -32600, "message": "no active turn to steer"}}));
}

/// The turn that is at work (id 3) ends well.
fn turn_ends(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
}

#[test]
fn the_same_words_said_again_while_a_steer_is_taken_in_are_a_row_that_waits_and_go_once() {
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs"], "the message that was steered is a row of the turn: {:?}", log.items);
    // The person says it once more before the agent has answered: a message of its own, which waits.
    say(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs (waits)"], "{:?}", log.items);
    assert_eq!(talk.engine.waiting(), ["check the docs"]);
    // The agent takes the first in: nothing changes, in the Thread or in the queue.
    takes(&mut talk, &asked);
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs (waits)"], "{:?}", log.items);
    assert_eq!(talk.engine.waiting(), ["check the docs"]);
    // The turn ends well: the one that waits goes next, once, and begins in its own row.
    turn_ends(&mut talk);
    hear(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["go", "check the docs"], "{:?}", talk.sent_methods());
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs"], "{:?}", log.items);
    assert!(talk.engine.waiting().is_empty());
}

#[test]
fn the_same_words_said_again_after_a_steer_was_taken_in_are_a_row_that_waits() {
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    takes(&mut talk, &asked);
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs"], "{:?}", log.items);
    say(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs (waits)"], "the row of the turn stays, and the message that was said again waits: {:?}", log.items);
    assert_eq!(talk.engine.waiting(), ["check the docs"]);
}

#[test]
fn a_steer_that_is_refused_comes_back_by_its_own_event_and_the_same_words_said_again_stay_a_second_row() {
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    say(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs (waits)"], "{:?}", log.items);
    // The agent cannot take the first in: it is first in the queue again, and the one that was said again is behind it.
    refuses(&mut talk, &asked);
    let told = hear(&mut talk, &mut log);
    assert!(told.iter().any(|event| matches!(event, chat::Event::SteerGivenBack { text, .. } if text == "check the docs")), "the steer is given back: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { queued: true, .. })), "and no message is told as a new one that waits: {told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("Your message is back in the queue."))),
        "and the person is told: {told:?}"
    );
    assert_eq!(talk.engine.waiting(), ["check the docs", "check the docs"]);
    assert_eq!(rows(&log), ["go", "check the docs (waits)", "check the docs (waits)"], "two rows wait, as two messages wait: {:?}", log.items);
    // The turn ends: they go one after the other, and each once.
    turn_ends(&mut talk);
    hear(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["go", "check the docs"], "{:?}", talk.sent_methods());
    assert_eq!(rows(&log), ["go", "check the docs", "check the docs (waits)"], "{:?}", log.items);
    assert_eq!(talk.engine.waiting(), ["check the docs"]);
}

#[test]
fn an_unanswered_steer_returns_to_the_field_and_only_its_twin_runs_next() {
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    say(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    talk.later(std::time::Duration::from_secs(11));
    talk.ev(Ev::Tick);
    let told = hear(&mut talk, &mut log);
    // A missing reply, unlike a refusal, now gives the first copy back for manual review only.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    let returned: Vec<_> = told.iter().filter_map(|event| match event {
        chat::Event::QueueDropped { texts, .. } => Some(texts.as_slice()),
        _ => None,
    }).collect();
    assert_eq!(returned.len(), 1, "{told:?}");
    assert_eq!(returned[0], ["check the docs"], "{told:?}");
    assert_eq!(talk.engine.waiting(), ["check the docs"]);
    assert_eq!(rows(&log), ["go", "check the docs (waits)"], "{:?}", log.items);
    takes(&mut talk, &asked);
    turn_ends(&mut talk);
    hear(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["go", "check the docs"]);
    assert!(talk.engine.waiting().is_empty());
    assert_eq!(rows(&log), ["go", "check the docs"], "{:?}", log.items);
}

#[test]
fn a_window_that_comes_later_is_told_two_rows_for_two_messages_whichever_way_the_steer_ended() {
    // The steer is taken, and the same words are said again.
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    takes(&mut talk, &asked);
    say(&mut talk, "check the docs");
    hear(&mut talk, &mut log);
    let live = rows(&log);
    assert_eq!(live, ["go", "check the docs", "check the docs (waits)"], "{:?}", log.items);
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    hear(&mut talk, &mut later);
    assert_eq!(rows(&later), live, "the Thread that is told again says what the window that was there says: {:?}", later.items);

    // The steer is refused, and the same words are said again.
    let (mut talk, mut log) = at_work("go");
    say(&mut talk, "check the docs");
    let asked = steer(&mut talk, "check the docs");
    say(&mut talk, "check the docs");
    refuses(&mut talk, &asked);
    hear(&mut talk, &mut log);
    let live = rows(&log);
    assert_eq!(live, ["go", "check the docs (waits)", "check the docs (waits)"], "{:?}", log.items);
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    hear(&mut talk, &mut later);
    assert_eq!(rows(&later), live, "the Thread that is told again says what the window that was there says: {:?}", later.items);
}
