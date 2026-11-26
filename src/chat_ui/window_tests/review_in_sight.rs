//! A review that is asked is seen to begin. When the Thread follows its end and the card of the review would stand below the rows that are in sight, the Thread shows the head of the card (by the
//! Thread's own follow of its end, `scroller.rs`, and no scroll of its own); a Thread that the person had scrolled up is not moved. The eye under the answer of the turn that is reviewed shows the
//! same mark as the card while the review goes, and says `Reviewing with Codex` where it said `Review with…`. No agent runs: the reviewer is a stand-in pane.

use super::composer_and_bar::frames_of;
use super::review_run::{frames_of_has, resized, review_with, reviewer_hears, rows_of, thread};
use super::side::{hello, message};
use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::reviewer::Candidate;
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// The line the stand-in Codex is started with (`review_run`'s own).
const CODEX_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --approve ask --tools none --side mode=read-only -- codex-acp";

fn codex() -> Candidate {
    Candidate { id: "codex".into(), name: "Codex".into(), same: false, refused: None, line: Some(CODEX_LINE.into()) }
}

/// A Thread of many turns that are over and a last one that changed a file, which `thread` has the first of: far more rows than the window below shows.
fn a_long_thread(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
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
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    cx.run_until_parked();
    // The rows end with the answer of the last turn and its footer.
    rows_of(cx, terminal).len() - 2
}

/// A window that is much lower than the Thread, drawn.
fn low(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(420.0)));
        view.update(cx, |_, cx| cx.notify());
        frames_of(window, cx)
    })
    .unwrap()
}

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

#[gpui_kit::test]
fn a_review_that_is_asked_while_the_thread_follows_its_end_shows_the_head_of_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx);
    let answer = a_long_thread(cx, &terminal);
    low(cx, handle, &view);
    let before = low(cx, handle, &view);
    assert_eq!(follows(cx, &view), (true, false), "the Thread follows its end, with the last answer at the foot");
    assert!(before.contains_key(&format!("msg-review-{answer}")), "and the last answer has its strip: {:?}", before.keys().filter(|name| name.starts_with("msg-")).collect::<Vec<_>>());
    cx.update(|cx| view.update(cx, |view, cx| view.begin_review_for_tests(answer, codex(), cx)));
    // A few frames: the card is measured when it comes and the Thread keeps its end.
    for _ in 0..3 {
        low(cx, handle, &view);
    }
    let now = low(cx, handle, &view);
    assert!(now.contains_key("chat-review-card-1"), "the card is under the last answer: {:?}", now.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    if let Err(why) = head_in_sight(&now) {
        panic!("{why}");
    }
    assert_eq!(follows(cx, &view), (true, false), "and the Thread follows its end still");
}

#[gpui_kit::test]
fn a_review_that_is_asked_when_the_person_had_scrolled_up_does_not_move_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = thread(cx);
    let answer = a_long_thread(cx, &terminal);
    low(cx, handle, &view);
    low(cx, handle, &view);
    // The person goes up by a page and a half.
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, _| list.scroll_by(-600.0))));
    low(cx, handle, &view);
    let (up_follows, up) = follows(cx, &view);
    assert!(!up_follows && up, "the person is above the end and the Thread lets him be");
    let was = cx.update(|cx| view.read(cx).list.read(cx).logical_scroll_top());
    cx.update(|cx| view.update(cx, |view, cx| view.begin_review_for_tests(answer, codex(), cx)));
    for _ in 0..3 {
        low(cx, handle, &view);
    }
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
