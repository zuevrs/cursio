//! The card of a review under its turn, in a window: what the reviewer found comes back as ONE card under the turn that was
//! reviewed (its name, the first paragraph, `Open`, `Send to`, `Dismiss`), it stays under that turn as the Thread goes on, it comes back when the window is opened again, it is no
//! row of the Thread and no message of the person, and nothing of it is said to the Thread's own agent: `Send to` only quotes the findings into the field. No agent runs: the
//! reviewer is a stand-in pane and what it says is told by hand.

use super::review_action::press_named;
use super::review_run::{Standing, frames_of_has, resized, review_with, reviewer_hears, rows_of, runs, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::reviewer::State;
use std::cell::RefCell;
use std::rc::Rc;

/// What the stand-in reviewer finds: two paragraphs, so that the card has more to open than the first.
const FINDINGS: &str = "The change drops the check for an empty folder in src/app.rs, so a Thread with no folder now fails at its first read.\n\nTwo smaller things: the new name `reads` is not used by the test, and the comment above it is stale.";

/// What the reviewer's turn says, from its brief to its end.
fn answer_events() -> Vec<Event> {
    vec![
        message("What the person asked:\nfix the build"),
        Event::Started,
        Event::Said { text: FINDINGS.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
    ]
}

/// A review of the first turn by Codex, from the pick to its end, and the window drawn after it.
fn reviewed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, standing: &Rc<RefCell<Standing>>) {
    review_with(cx, handle, view, "codex");
    reviewer_hears(cx, standing, hello("rev-1"));
    reviewer_hears(cx, standing, answer_events());
    resized(cx, handle, view);
}

/// The cards under the row `ix` of the Thread, as a window would draw them: who the Thread's own agent is, and the cards.
fn cards_at(cx: &mut TestAppContext, view: &Entity<ChatView>, ix: usize) -> Option<(String, Vec<crate::chat_ui::reviewer::Verdict>)> {
    cx.update(|cx| view.read(cx).review_cards_for_tests(ix, cx))
}

fn thread_hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: Vec<Event>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_answer_comes_back_as_one_card_under_that_turn_and_it_is_no_row_of_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    let had = rows_of(cx, &terminal);
    resized(cx, handle, &view);
    assert!(!frames_of_has(cx, handle, "chat-review-card-1"), "no card before a review was asked for");
    reviewed(cx, handle, &view, &standing);
    for name in ["chat-review-card-1", "chat-review-title-1", "chat-review-words-1", "chat-review-open-1", "chat-review-send-1", "chat-review-dismiss-1"] {
        assert!(frames_of_has(cx, handle, name), "{name} is part of the card");
    }
    // The rows: 0 the person's message, 1 the edit, 2 the answer, 3 the footer. The card is under the answer, and under no other row.
    let (main, cards) = cards_at(cx, &view, 2).expect("a card under the answer of the turn");
    assert_eq!(main, "Claude", "`Send to` names the Thread's own agent");
    assert_eq!(cards.len(), 1);
    assert_eq!((cards[0].who.as_str(), cards[0].agent.as_str(), cards[0].answer()), ("Codex", "codex", Some(FINDINGS)));
    for ix in [0, 1, 3] {
        assert!(cards_at(cx, &view, ix).is_none(), "row {ix} is not the last answer of the turn");
    }
    assert_eq!(rows_of(cx, &terminal), had, "no row of the Thread says it: the card is the window's own, and the agent's session never holds it");
    assert_eq!(runs(cx, &view), Vec::<(u64, &str)>::new(), "the reviewer's pane is closed");
}

// MENDED to the new fact: the foot of a card that reads is ONE button that says what it does, `Stop` (`chat-review-stop-ID`), and not `Dismiss`; the other two states keep `Dismiss`.
#[gpui_kit::test]
fn a_review_that_is_still_reading_is_a_card_that_can_only_be_stopped_and_stopping_it_puts_it_away(cx: &mut TestAppContext) {
    let held = crate::chat_ui::reviewer::use_test_dir("review-card-reading");
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    let (_, cards) = cards_at(cx, &view, 2).expect("the card stands from the pick");
    assert_eq!(cards[0].state, State::Reading);
    assert!(frames_of_has(cx, handle, "chat-review-card-1") && frames_of_has(cx, handle, "chat-review-stop-1"));
    assert!(!frames_of_has(cx, handle, "chat-review-dismiss-1"), "while it reads the one button is Stop");
    assert!(!frames_of_has(cx, handle, "chat-review-send-1") && !frames_of_has(cx, handle, "chat-review-open-1"), "there is nothing to send or to open yet");
    assert!(!held.path().join("s1.json").exists(), "a review that was not done is not kept for a window that comes later");
    // Stopped, it is gone and its pane with it: an answer that comes after is not wanted.
    press_named(cx, handle, "chat-review-stop-1");
    assert!(cards_at(cx, &view, 2).is_none() && runs(cx, &view).is_empty());
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    assert!(cards_at(cx, &view, 2).is_none() && !frames_of_has(cx, handle, "chat-review-card-1"), "nothing comes back for a review that was put away");
}

#[gpui_kit::test]
fn a_review_that_fails_is_a_card_that_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    let why = "Codex did not take `read-only` for its `mode`: it cannot be asked on the side, which only reads";
    reviewer_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    resized(cx, handle, &view);
    let (_, cards) = cards_at(cx, &view, 2).expect("the card says it could not review");
    assert_eq!(cards[0].state, State::Failed(why.to_string()));
    assert!(frames_of_has(cx, handle, "chat-review-card-1") && frames_of_has(cx, handle, "chat-review-dismiss-1"));
    assert!(!frames_of_has(cx, handle, "chat-review-send-1"), "there are no findings to send");
}

#[gpui_kit::test]
fn the_card_stays_under_its_turn_as_the_thread_goes_on_and_no_other_turn_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    reviewed(cx, handle, &view, &standing);
    thread_hears(
        cx,
        &terminal,
        vec![message("now the tests"), Event::Started, Event::Said { text: "Added.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }],
    );
    resized(cx, handle, &view);
    // The rows: 4 the person's second message, 5 its answer, 6 the footer.
    assert!(cards_at(cx, &view, 2).is_some(), "the card is still under the turn that was reviewed");
    assert!(cards_at(cx, &view, 5).is_none(), "and the turn that came after has none");
    assert!(frames_of_has(cx, handle, "chat-review-card-1"));
}

#[gpui_kit::test]
fn the_card_comes_back_when_the_window_is_closed_and_opened_again_and_not_after_it_is_dismissed(cx: &mut TestAppContext) {
    let held = crate::chat_ui::reviewer::use_test_dir("review-card-reopen");
    let (_guard, handle, terminal, view, standing) = thread(cx);
    reviewed(cx, handle, &view, &standing);
    assert!(held.path().join("s1.json").exists(), "the card was filed with the session when the review ended");
    let reopened = |cx: &mut TestAppContext| {
        // A view that is made again over the Thread (the pane was shown as a Terminal and back, or the window was opened again) reads the file of the session.
        let fresh = cx
            .update_window(handle, |_, window, cx| {
                cx.new(|cx| {
                    let mut again = ChatView::new(terminal.clone(), Theme::new(Appearance::Dark), "Menlo".into(), true, window, cx);
                    again.draft_task = None;
                    again
                })
            })
            .unwrap();
        cx.update(|cx| fresh.update(cx, |again, cx| again.verdicts_load(cx)));
        fresh
    };
    let again = reopened(cx);
    let (_, cards) = cards_at(cx, &again, 2).expect("the card came back under the same turn");
    assert_eq!((cards[0].who.as_str(), cards[0].answer()), ("Codex", Some(FINDINGS)));
    // Put away, it is not kept: the file goes with the last card, and a view made after reads none.
    press_named(cx, handle, "chat-review-dismiss-1");
    assert!(!held.path().join("s1.json").exists());
    let later = reopened(cx);
    assert!(cards_at(cx, &later, 2).is_none());
}

#[gpui_kit::test]
fn open_shows_all_of_the_answer_and_close_shows_the_first_paragraph_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    reviewed(cx, handle, &view, &standing);
    let open = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).review_is_open(1));
    assert!(!open(cx), "closed: the first paragraph");
    press_named(cx, handle, "chat-review-open-1");
    assert!(open(cx), "open: all of the answer");
    assert!(frames_of_has(cx, handle, "chat-review-words-1"));
    press_named(cx, handle, "chat-review-open-1");
    assert!(!open(cx), "the same button shuts it again");
}

#[gpui_kit::test]
fn send_to_quotes_the_findings_in_the_field_and_sends_nothing_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx);
    reviewed(cx, handle, &view, &standing);
    let had = rows_of(cx, &terminal);
    forget_told();
    press_named(cx, handle, "chat-review-send-1");
    let field = cx.update(|cx| view.read(cx).composer.read(cx).value().to_string());
    assert!(field.starts_with("Codex reviewed this turn and found:\n\n> The change drops the check"), "{field}");
    assert!(field.contains("\n>\n> Two smaller things"), "every line of the findings is quoted, the blank one too: {field}");
    assert!(said_so().is_empty(), "nothing was sent to the agent: {:?}", said_so());
    assert_eq!(rows_of(cx, &terminal), had, "and no row was added to the Thread");
    assert!(cards_at(cx, &view, 2).is_some(), "the card stays: the person decides what to do with the field");
}
