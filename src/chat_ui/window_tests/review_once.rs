//! One review at a time for a turn, asking again, and a reviewer that is never started by itself, in a window (item 5 of `build235_review_with_another_agent`): while a review reads, the
//! list says it is under way and offers nobody; once one has answered the list says `Reviewed already`, the agent that did is a row that cannot be chosen, and another agent is a NEW card
//! under the first; a card that is dismissed or one that failed gives the plain list back; and no turn, card or window that is opened begins a review. No agent runs: the reviewers are
//! stand-in panes and what they say is told by hand.

use super::composer_and_bar::frames_of;
use super::review_action::press_named;
use super::review_run::{Standing, frames_of_has, resized, review_with, reviewer_hears, runs, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::reviewer::{Candidate, State, Verdict};
use std::cell::RefCell;
use std::rc::Rc;

/// What a stand-in reviewer finds: two paragraphs.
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

/// The cards under the answer of the first turn (row 2).
fn cards(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<Verdict> {
    cx.update(|cx| view.read(cx).review_cards_for_tests(2, cx)).map(|(_, cards)| cards).unwrap_or_default()
}

fn starts(standing: &Rc<RefCell<Standing>>) -> usize {
    standing.borrow().starts.len()
}

fn thread_hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: Vec<Event>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn while_a_review_reads_the_list_says_it_is_under_way_and_a_pick_that_was_on_its_way_begins_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    assert_eq!((runs(cx, &view).len(), starts(&standing)), (1, 1));
    resized(cx, handle, &view);
    press_named(cx, handle, "msg-review-2");
    for name in ["chat-review-menu", "chat-review-busy", "chat-review-note"] {
        assert!(frames_of_has(cx, handle, name), "{name} is drawn: the list says a review is under way");
    }
    assert!(!frames_of_has(cx, handle, "chat-review-already"), "it is not yet `Reviewed already`");
    assert!(
        !["codex", "pi", "claude-code"].iter().any(|agent| frames_of_has(cx, handle, &format!("chat-review-agent-{agent}"))),
        "nobody is offered while a review reads: one at a time for a turn"
    );
    // A pick that was on its way when the review began is held by the model itself, and not only by what the list offers.
    let other = Candidate { id: "claude-code".into(), name: "Claude Code".into(), same: true, refused: None, line: Some("claude line".into()) };
    cx.update(|cx| view.update(cx, |view, cx| view.begin_review_for_tests(2, other, cx)));
    assert_eq!((runs(cx, &view).len(), starts(&standing), cards(cx, &view).len()), (1, 1, 1), "no second review, no second pane and no second card");
}

#[gpui_kit::test]
fn a_turn_that_was_reviewed_says_reviewed_already_and_another_agent_is_a_new_card_under_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    answered(cx, handle, &view, &standing, "codex");
    assert_eq!(starts(&standing), 1);
    press_named(cx, handle, "msg-review-2");
    for name in ["chat-review-menu", "chat-review-already", "chat-review-note"] {
        assert!(frames_of_has(cx, handle, name), "{name} is drawn: asking again says the turn was reviewed already");
    }
    assert!(!frames_of_has(cx, handle, "chat-review-busy"));
    for agent in ["codex", "pi", "claude-code"] {
        assert!(frames_of_has(cx, handle, &format!("chat-review-agent-{agent}")), "{agent} is still a row");
    }
    // The agent that reviewed it cannot be chosen again: a press begins nothing, and the list stays.
    press_named(cx, handle, "chat-review-agent-codex");
    assert_eq!((starts(&standing), cards(cx, &view).len()), (1, 1));
    assert!(frames_of_has(cx, handle, "chat-review-already"), "the list is still open");
    // Another agent is chosen: its card stands under the first.
    press_named(cx, handle, "chat-review-agent-claude-code");
    assert_eq!(starts(&standing), 2, "the second reviewer was started");
    assert_eq!(runs(cx, &view).len(), 1);
    reviewer_hears(cx, &standing, hello("rev-2"));
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    let found = cards(cx, &view);
    assert_eq!(found.iter().map(|card| (card.who.as_str(), card.answer())).collect::<Vec<_>>(), [("Codex", Some(FOUND)), ("Claude Code", Some(FOUND))], "both cards, in the order they were asked for");
    let (first, second) = cx
        .update_window(handle, |_, window, cx| {
            let all = frames_of(window, cx);
            (all.get("chat-review-card-1").copied().expect("the first card"), all.get("chat-review-card-2").copied().expect("the second card"))
        })
        .unwrap();
    assert!(second.1 >= first.1 + first.3, "the new card stands under the first: {first:?} then {second:?}");
}

#[gpui_kit::test]
fn the_list_is_the_plain_one_again_when_the_card_is_dismissed_and_a_review_that_failed_does_not_close_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    answered(cx, handle, &view, &standing, "codex");
    press_named(cx, handle, "chat-review-dismiss-1");
    assert!(cards(cx, &view).is_empty());
    press_named(cx, handle, "msg-review-2");
    assert!(frames_of_has(cx, handle, "chat-review-menu") && !frames_of_has(cx, handle, "chat-review-already"), "no card stands, so the turn was not reviewed");
    // Codex is asked again, and this time it cannot review.
    press_named(cx, handle, "chat-review-agent-codex");
    assert_eq!(starts(&standing), 2);
    let why = "Codex did not take `read-only` for its `mode`";
    reviewer_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    resized(cx, handle, &view);
    assert_eq!(cards(cx, &view).iter().map(|card| card.state.clone()).collect::<Vec<_>>(), [State::Failed(why.to_string())]);
    // A review that could not be done is no review: the list is the plain one, and asking Codex again takes the place of its failed card.
    press_named(cx, handle, "msg-review-2");
    assert!(frames_of_has(cx, handle, "chat-review-menu") && !frames_of_has(cx, handle, "chat-review-already") && !frames_of_has(cx, handle, "chat-review-busy"));
    press_named(cx, handle, "chat-review-agent-codex");
    assert_eq!(starts(&standing), 3);
    assert_eq!(cards(cx, &view).iter().map(|card| card.state.clone()).collect::<Vec<_>>(), [State::Reading], "one card: the failed one is gone");
}

#[gpui_kit::test]
fn no_turn_card_or_window_begins_a_review_by_itself(cx: &mut TestAppContext) {
    let held = crate::chat_ui::reviewer::use_test_dir("review-once-never");
    let (_guard, handle, terminal, view, standing) = thread(cx);
    forget_told();
    resized(cx, handle, &view);
    // The turn is over and changed a file: the button is there, and nothing was begun, started or told.
    assert!(frames_of_has(cx, handle, "msg-review-2"));
    let nothing = |cx: &mut TestAppContext, view: &Entity<ChatView>, standing: &Rc<RefCell<Standing>>| runs(cx, view).is_empty() && starts(standing) == 0 && said_so().is_empty();
    assert!(nothing(cx, &view, &standing), "a turn that changed a file begins no review");
    // The Thread goes on with a turn that changes another file, and the window is drawn many times: still nothing.
    thread_hears(
        cx,
        &terminal,
        vec![
            message("and the tests"),
            Event::Started,
            Event::ToolBegan { id: "e2".into(), title: "Edit src/app_tests.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: "e2".into(),
                title: "Edit src/app_tests.rs".into(),
                ok: true,
                details: vec![crate::chat::Detail::File("src/app_tests.rs".into()), crate::chat::Detail::Added("b".into())],
                stopped: false,
            },
            Event::Said { text: "Added the tests.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ],
    );
    for _ in 0..5 {
        resized(cx, handle, &view);
    }
    assert!(nothing(cx, &view, &standing), "a second turn that changed a file begins none either");
    // One review is asked by a person; it ends and its card is drawn. The window is opened again over the same Thread (a new view reads the card): none begins by itself.
    answered(cx, handle, &view, &standing, "codex");
    assert_eq!(starts(&standing), 1, "the one that was asked for");
    let reopened = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| {
                let mut again = ChatView::new(terminal.clone(), Theme::new(Appearance::Dark), "Menlo".into(), true, window, cx);
                again.draft_task = None;
                again
            })
        })
        .unwrap();
    cx.update(|cx| reopened.update(cx, |again, cx| again.verdicts_load(cx)));
    cx.run_until_parked();
    assert_eq!(starts(&standing), 1, "a window that is opened again begins no review, and a card that stands begins none");
    assert!(runs(cx, &reopened).is_empty());
    drop(held);
}
