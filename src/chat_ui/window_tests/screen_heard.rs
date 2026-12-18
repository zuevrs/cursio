//! What the Thread says of words that its screen control heard when they were SPOKEN, in a conversation or a dictation, as it says it of typed ones (`screen_share.rs`: `screen_heard`, the one place that
//! all three tell the Thread): words that it took are no message to the agent and a line says what came of them, and what they wait for is asked on the screen; words that it would not carry out go on
//! to the agent with the reason in a line; words that went on as ever leave no line. The hearings are made by hand: what makes them is the controller, held in `attended::ears_tests` and
//! `shell::call::ears`, and nothing here needs a microphone, a window of the system or an agent.

use super::screen_share::hello;
use super::*;
use crate::chat::Item;
use crate::screen::attended::{Hearing, Told};
use crate::testkit::screen::attended::ALONE;
use crate::unpoisoned::Locked as _;
use serde_json::json;

/// The plain notes of the Thread's conversation, in order.
fn lines(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).chat().map(|log| log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()).unwrap_or_default())
}

/// The Thread is told of `hearing`; whether it says the words were taken.
fn told(cx: &mut TestAppContext, view: &Entity<ChatView>, hearing: &Hearing) -> bool {
    cx.update(|cx| view.update(cx, |view, cx| view.screen_heard(hearing, cx)))
}

#[gpui_kit::test]
fn words_that_went_on_leave_no_line_and_words_that_were_refused_say_why_and_are_not_taken(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let before = lines(cx, &terminal);
    assert!(!told(cx, &view, &Hearing::Go), "the words go on as they always did");
    assert_eq!(lines(cx, &terminal), before, "and the Thread says nothing of them");
    let refused = Hearing::Refused { code: "paused".to_string(), reason: "The window is held back while you use it".to_string() };
    assert!(!told(cx, &view, &refused), "the screen did nothing, so the words are still the agent's");
    let after = lines(cx, &terminal);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert!(after.last().is_some_and(|line| line == "The window is held back while you use it"), "the reason is said as the screen control gave it: {after:?}");
}

#[gpui_kit::test]
fn words_that_were_taken_say_what_came_of_them_and_words_that_wait_for_the_persons_hand_are_taken_too(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let before = lines(cx, &terminal);
    let stopped = Hearing::Taken(Told { reply: json!({ "v": 1, "ok": true, "reason": "The window was taken back" }) });
    assert!(told(cx, &view, &stopped), "a stop is the request, and no message to the agent");
    let after = lines(cx, &terminal);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert!(after.last().is_some_and(|line| line == "The window was taken back"), "{after:?}");
    // Words that only ask for what the person gives by hand are taken as well: nothing was done, and this Thread shows no window, so the line says that one is to be shown first.
    let waits = Hearing::Taken(Told { reply: json!({ "v": 1, "ok": true, "reason": "That needs your yes on the screen", "evidence": { "needs": { "authority": { "needed": true } } } }) });
    assert!(told(cx, &view, &waits), "asking is taken: the words are not also a message");
    let asked = lines(cx, &terminal);
    assert_eq!(asked.len(), after.len() + 2, "what came of the words, and that a window is to be shown first: {asked:?}");
    assert!(asked[after.len()] == "That needs your yes on the screen", "{asked:?}");
}
