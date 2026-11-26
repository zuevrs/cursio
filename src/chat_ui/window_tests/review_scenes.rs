//! What the script and the scenes of the review lean on: the names of its parts, in the order a person meets them, and the room that the
//! cards keep. `review_with_gui.sh` and the golden scenes `golden_review_*` press and read exactly these names, so a name that moves fails here first, and says which one. No agent runs:
//! the reviewers are stand-in panes and what they say is told by hand.

use super::composer_and_bar::frames_of;
use super::review_action::press_named;
use super::review_run::{Standing, resized, review_with, reviewer_hears, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Event, How};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What a stand-in reviewer finds: two paragraphs, so that its card has something to open.
const FOUND: &str = "The change drops a check in src/app.rs.\n\nA second paragraph that only Open shows.";

/// What the reviewer's turn says, from its brief to its end.
fn answer_events() -> Vec<Event> {
    vec![
        message("What the person asked:\nfix the build"),
        Event::Started,
        Event::Said { text: FOUND.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
    ]
}

/// A review of the first turn by `agent`, from the pick to its answer, and the window drawn after it.
fn answered(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, standing: &Rc<RefCell<Standing>>, agent: &str) {
    review_with(cx, handle, view, agent);
    reviewer_hears(cx, standing, hello("rev"));
    reviewer_hears(cx, standing, answer_events());
    resized(cx, handle, view);
}

/// The boxes of the window as they are drawn now.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, (f32, f32, f32, f32)> {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// The names of `wanted` that the window does not draw now.
fn missing(cx: &mut TestAppContext, handle: AnyWindowHandle, wanted: &[&str]) -> Vec<String> {
    let drawn: BTreeSet<String> = boxes(cx, handle).into_keys().collect();
    wanted.iter().filter(|name| !drawn.contains(**name)).map(|name| name.to_string()).collect()
}

#[gpui_kit::test]
fn the_script_and_the_scenes_find_each_part_of_a_review_by_its_name_in_the_order_a_person_meets_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    resized(cx, handle, &view);
    let none = Vec::<String>::new();
    // The action: the button under the last answer of the turn that changed a file (the strip's own family, `msg-NAME-ROW`, as Copy's `msg-copy-ROW`), and nothing of a review before it is asked.
    assert_eq!(missing(cx, handle, &["msg-review-2"]), none, "the button");
    assert!(boxes(cx, handle).keys().all(|name| !name.starts_with("chat-review-card") && name != "chat-review-menu"), "nothing is drawn before it is asked");
    // The list: the heading, and a row for each agent, the one that cannot be chosen as well.
    press_named(cx, handle, "msg-review-2");
    assert_eq!(missing(cx, handle, &["chat-review-menu", "chat-review-agent-codex", "chat-review-agent-pi", "chat-review-agent-claude-code"]), none, "the list");
    // The card, from the pick: it stands while the reviewer reads, and has all its parts when it has answered.
    press_named(cx, handle, "chat-review-agent-codex");
    resized(cx, handle, &view);
    // MENDED to the new fact: the one button of a card that reads is `Stop` (`chat-review-stop-ID`); `Dismiss` is the button of the card that has answered or failed.
    assert_eq!(missing(cx, handle, &["chat-review-card-1", "chat-review-title-1", "chat-review-stop-1"]), none, "the card while it reads");
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    assert_eq!(
        missing(cx, handle, &["chat-review-card-1", "chat-review-title-1", "chat-review-words-1", "chat-review-open-1", "chat-review-send-1", "chat-review-dismiss-1"]),
        none,
        "the card that has answered"
    );
    // Asking again: the same list says it was reviewed already, with its note, and still has the rows.
    press_named(cx, handle, "msg-review-2");
    assert_eq!(
        missing(cx, handle, &["chat-review-menu", "chat-review-already", "chat-review-note", "chat-review-agent-codex", "chat-review-agent-pi", "chat-review-agent-claude-code"]),
        none,
        "the list asked again"
    );
}

#[gpui_kit::test]
fn the_cards_stand_a_rows_gap_apart_and_the_card_that_follows_the_last_does_not_touch_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    answered(cx, handle, &view, &standing, "codex");
    answered(cx, handle, &view, &standing, "claude-code");
    let all = boxes(cx, handle);
    let (first, second) = (all.get("chat-review-card-1").copied().expect("the first card"), all.get("chat-review-card-2").copied().expect("the second card"));
    let gap = |upper: (f32, f32, f32, f32), lower_top: f32| lower_top - (upper.1 + upper.3);
    // The card at the end of the turn (what the agent changed) is drawn in the row under the answer, and it is the first box that begins under the cards.
    let after = all
        .iter()
        .filter(|(name, _)| name.starts_with("chat-turn-edits-") || name.starts_with("chat-footer-"))
        .map(|(_, at)| at.1)
        .fold(f32::MAX, f32::min);
    assert!(after < f32::MAX, "the turn's own card is drawn: {:?}", all.keys().collect::<Vec<_>>());
    assert!(gap(first, second.1) >= 8.0 - 0.5, "two cards are a row's gap apart: {first:?} then {second:?}");
    assert!(gap(second, after) >= 8.0 - 0.5, "the card that follows the last one stands a row's gap under it, not against it: {second:?} then a box at {after}");
}
