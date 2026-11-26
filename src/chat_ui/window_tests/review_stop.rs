//! The foot of the card of a review says what its button does. While the reviewer reads, the foot has ONE button, `Stop`, which puts the card away and closes the reviewer's pane (what
//! `Dismiss` did on a card that was still reading); once the reviewer has answered the foot has `Dismiss`, `Open` and `Send to` as it had, and a review that could not be done has `Dismiss`
//! alone. A script that presses a card of a review that reads presses `chat-review-stop-ID`; `chat-review-dismiss-ID` is the button of the other two. No agent runs: the reviewer is a
//! stand-in pane and what it says is told by hand.

use super::review_action::press_named;
use super::review_run::{frames_of_has, resized, review_with, reviewer_hears, runs, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Event, How};

const FOUND: &str = "The change drops a check in src/app.rs.\n\nA second paragraph that only Open shows.";

fn answer_events() -> Vec<Event> {
    vec![
        message("What the person asked:\nfix the build"),
        Event::Started,
        Event::Said { text: FOUND.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
    ]
}

/// The buttons of the foot of card 1 that are drawn now, by the names a script presses them with.
fn feet(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<&'static str> {
    ["stop", "dismiss", "open", "send"].into_iter().filter(|word| frames_of_has(cx, handle, &format!("chat-review-{word}-1"))).collect()
}

#[gpui_kit::test]
fn while_the_reviewer_reads_the_foot_has_one_button_and_it_says_stop(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    assert_eq!(feet(cx, handle), ["stop"], "one button, and it says what it does, while the reviewer starts");
    reviewer_hears(cx, &standing, hello("rev-1"));
    resized(cx, handle, &view);
    assert_eq!(feet(cx, handle), ["stop"], "and once it is up and reads");
}

#[gpui_kit::test]
fn a_press_of_stop_puts_the_card_away_and_closes_the_reviewers_pane_as_dismiss_did(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    assert_eq!(runs(cx, &view).len(), 1, "the review is going");
    press_named(cx, handle, "chat-review-stop-1");
    assert!(runs(cx, &view).is_empty(), "its pane is closed and the run is over");
    assert!(cx.update(|cx| view.read(cx).review_cards_for_tests(2, cx)).is_none(), "the card is put away");
    assert!(!frames_of_has(cx, handle, "chat-review-card-1"), "and not drawn");
    // An answer that comes after is not wanted, as it was not for a card that was dismissed.
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    assert!(!frames_of_has(cx, handle, "chat-review-card-1"), "nothing comes back for a review that was stopped");
    // The turn may be reviewed again, for what was stopped is not a review that was asked and answered.
    review_with(cx, handle, &view, "codex");
    assert_eq!(standing.borrow().starts.len(), 2, "a second pick starts a second pane");
    assert_eq!(runs(cx, &view).len(), 1);
}

#[gpui_kit::test]
fn after_the_answer_the_foot_has_dismiss_open_and_send_and_no_stop(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    assert_eq!(feet(cx, handle), ["dismiss", "open", "send"], "the foot of a card that has answered");
}

#[gpui_kit::test]
fn a_review_that_could_not_be_done_has_dismiss_alone(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    let why = "Codex did not take `read-only` for its `mode`: it cannot be asked on the side, which only reads";
    reviewer_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    resized(cx, handle, &view);
    assert_eq!(feet(cx, handle), ["dismiss"], "the foot of a card that says why");
    press_named(cx, handle, "chat-review-dismiss-1");
    assert!(!frames_of_has(cx, handle, "chat-review-card-1"), "Dismiss puts it away");
}
