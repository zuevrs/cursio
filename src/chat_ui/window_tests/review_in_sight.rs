//! A review that is asked is seen to begin. When the Thread follows its end and the card of the review would stand below the rows that are in sight, the head of the card is in sight (the list
//! follows its end, `scroller.rs`, and nothing here scrolls); a reader who is a few points from the end is taken to it as a press on a row takes him (`near_end.rs`); a Thread that the person
//! had scrolled up is not moved. The eye under the answer of the turn that is reviewed shows the same mark as the card while the review goes, and says `Reviewing with Codex` where it said
//! `Ask an agent to review…`. No agent runs: the reviewer is a stand-in pane.

use super::composer_and_bar::frames_of;
use super::follow_and_line::{Boxes, hear, pass};
use super::follow_idle::frames;
use super::review_run::{frames_of_has, resized, review_with, reviewer_hears, rows_of, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::reviewer::Candidate;

/// How high the window is for the Thread below: much lower than its rows.
const LOW: f32 = 420.0;

/// The line the stand-in Codex is started with (`review_run`'s own).
const CODEX_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --approve ask --tools none --side mode=read-only -- codex-acp";

fn codex() -> Candidate {
    Candidate { id: "codex".into(), name: "Codex".into(), same: false, refused: None, line: Some(CODEX_LINE.into()) }
}

/// A Thread of many turns that are over and a last one that changed a file, after the turn that `thread` has: far more rows than the window above shows. The window is in front, and the
/// rows are told to it as a Thread is (the list learns of them), and the number of the row that is the last answer is given back.
fn a_long_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> usize {
    effort_card_frames::bring_to_front(cx, handle);
    let mut told = Vec::new();
    for n in 0..16 {
        told.extend([
            message(&format!("then number {n}")),
            Event::Started,
            Event::Said { text: "Done, and nothing else changed.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ]);
    }
    told.extend([
        message("and the build once more"),
        Event::Started,
        Event::ToolBegan { id: "e2".into(), title: "Edit src/lib.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "e2".into(),
            title: "Edit src/lib.rs".into(),
            ok: true,
            details: vec![Detail::File("src/lib.rs".into()), Detail::Removed("c".into()), Detail::Added("d".into())],
            stopped: false,
        },
        Event::Said { text: "Fixed it again.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]);
    hear(cx, handle, terminal, view, told);
    cx.run_until_parked();
    // The rows end with the answer of the last turn and its footer.
    rows_of(cx, terminal).len() - 2
}

/// Whether the list follows its end, and whether it is scrolled up from it.
fn follows(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (bool, bool) {
    cx.update(|cx| {
        let list = view.read(cx).list.read(cx);
        (list.is_following_tail(), list.is_scrolled_up())
    })
}

/// Whether the head of the card is in the rows that are in sight: the box of its name lies in the box of the list.
fn head_in_sight(boxes: &Boxes) -> Result<(), String> {
    let (list, title) = (boxes.get("chat-transcript").ok_or("no list")?, boxes.get("chat-review-title-1").ok_or("the head of the card is not drawn at all")?);
    if title.1 >= list.1 - 0.5 && title.1 + title.3 <= list.1 + list.3 + 0.5 {
        Ok(())
    } else {
        Err(format!("the head of the card stands at {title:?} and the rows in sight are {list:?}"))
    }
}

/// A review of the turn of the row `answer` is asked, and the window is drawn for the frames in which the card is measured and the Thread settles: the boxes of the last.
fn asked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, answer: usize) -> Boxes {
    cx.update(|cx| view.update(cx, |view, cx| view.begin_review_for_tests(answer, codex(), cx)));
    frames(cx, handle, view, LOW)
}

#[gpui_kit::test]
fn a_review_that_is_asked_while_the_thread_follows_its_end_shows_the_head_of_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx);
    let answer = a_long_thread(cx, handle, &terminal, &view);
    let before = frames(cx, handle, &view, LOW);
    assert_eq!(follows(cx, &view), (true, false), "the Thread follows its end, with the last answer at the foot");
    assert!(before.contains_key(&format!("msg-review-{answer}")), "and the last answer has its strip: {:?}", before.keys().filter(|name| name.starts_with("msg-")).collect::<Vec<_>>());
    let now = asked(cx, handle, &view, answer);
    assert!(now.contains_key("chat-review-card-1"), "the card is under the last answer: {:?}", now.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    if let Err(why) = head_in_sight(&now) {
        panic!("{why}");
    }
    assert_eq!(follows(cx, &view), (true, false), "and the Thread follows its end still");
}

#[gpui_kit::test]
fn a_review_that_is_asked_when_the_person_is_a_few_points_from_the_end_takes_him_to_the_head_of_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx);
    let answer = a_long_thread(cx, handle, &terminal, &view);
    frames(cx, handle, &view, LOW);
    // What the Thread does for a moment after rows are told (it measures them again, it takes the end back) is over before the wheel turns, however fast the machine draws four frames:
    // time goes by on the motion clock by hand, and the rows are drawn once more as they stand.
    pass(1_000);
    frames(cx, handle, &view, LOW);
    // A turn of the wheel takes the list off its end by a few points: it does not follow, and the reader is as near the end as a press on a row reads him.
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, _| list.scroll_by(-12.0))));
    frames(cx, handle, &view, LOW);
    let (follows_the_end, _) = follows(cx, &view);
    assert!(!follows_the_end, "the reader is a little way off the end and the list does not follow it");
    let (last, gap) = cx.update(|cx| {
        let view = view.read(cx);
        let last = crate::chat_ui::list_slots::last_drawn(&view.slots);
        (last, last.and_then(|last| view.spans.borrow().end_gap(last)))
    });
    assert!(cx.update(|cx| view.read(cx).near_the_end(cx)), "and the Thread reads him as near the end: the last row {last:?} ends {gap:?} points under the list");
    let now = asked(cx, handle, &view, answer);
    assert!(now.contains_key("chat-review-card-1"), "the card is under the last answer: {:?}", now.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    if let Err(why) = head_in_sight(&now) {
        panic!("{why}");
    }
    assert_eq!(follows(cx, &view), (true, false), "the reader is at the end, which the Thread follows from here on");
}

#[gpui_kit::test]
fn a_review_that_is_asked_when_the_person_had_scrolled_up_does_not_move_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx);
    let answer = a_long_thread(cx, handle, &terminal, &view);
    frames(cx, handle, &view, LOW);
    // The person goes up by a page and a half.
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, _| list.scroll_by(-600.0))));
    frames(cx, handle, &view, LOW);
    let (up_follows, up) = follows(cx, &view);
    assert!(!up_follows && up, "the person is above the end and the Thread lets him be");
    assert!(!cx.update(|cx| view.read(cx).near_the_end(cx)), "and he is not near the end");
    let was = cx.update(|cx| view.read(cx).list.read(cx).logical_scroll_top());
    asked(cx, handle, &view, answer);
    let after = cx.update(|cx| view.read(cx).list.read(cx).logical_scroll_top());
    assert_eq!((was.item_ix, f32::from(was.offset_in_item)), (after.item_ix, f32::from(after.offset_in_item)), "the rows did not move for the card that came below them");
    assert_eq!(follows(cx, &view), (false, true), "and the Thread still lets the person be");
}

#[gpui_kit::test]
fn the_eye_under_the_answer_of_a_turn_that_is_reviewed_carries_the_mark_and_says_what_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    resized(cx, handle, &view);
    let at_rest = cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap();
    assert!(at_rest.contains_key("msg-review-2") && !at_rest.keys().any(|name| name.contains("msg-review-mark")), "before a review the eye is the eye alone: {:?}", at_rest.keys().filter(|name| name.contains("review")).collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| view.read(cx).review_tip_for_tests(2, cx)), None, "and it says what it did: nothing is going");
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    let going = cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap();
    assert!(going.contains_key("msg-review-2"), "the eye is where it was");
    assert!(going.contains_key("work-turning-msg-review-mark-2"), "and carries the mark that tells work: {:?}", going.keys().filter(|name| name.contains("review")).collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| view.read(cx).review_tip_for_tests(2, cx)).as_deref(), Some("Reviewing with Codex"), "and says what goes on");
    // The answer comes: the eye is the eye again, in the frame that has the card's answer.
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(
        cx,
        &standing,
        vec![
            message("What the person asked:\nfix the build"),
            Event::Started,
            Event::Said { text: "One thing.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
        ],
    );
    resized(cx, handle, &view);
    let said = cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap();
    assert!(frames_of_has(cx, handle, "chat-review-words-1") && !said.keys().any(|name| name.contains("msg-review-mark")), "the mark is gone with the work: {:?}", said.keys().filter(|name| name.contains("review")).collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| view.read(cx).review_tip_for_tests(2, cx)), None);
}
