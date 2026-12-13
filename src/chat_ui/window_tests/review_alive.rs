//! A review that reads is seen to be at work. Its card shows the mark that tells work everywhere in the window (the sign of three dots, `work_motion`) and the seconds since the press, from the
//! first frame, plain and in digits of one width (`Reviewing with Codex · 12s`), and under its name what the reviewer is doing: `Starting Codex…` until its pane is up and what it reads after.
//! The card reads no clock: the window tells it the seconds, so these tests move the motion clock and read the words from the names of the boxes. When the review ends the mark and the seconds
//! go in the frame that draws the answer, and nothing beside them moves. No agent runs: the reviewer is a stand-in pane and what it says is told by hand.

use super::composer_and_bar::frames_of;
use super::glyph_field::without_motion;
use super::review_run::{resized, review_with, reviewer_hears, thread};
use super::side::{hello, message};
use super::tabular_figures::over_figures;
use super::*;
use crate::chat::{Event, How};
use crate::widgets;
use std::collections::BTreeMap;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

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

/// The boxes of the window as they are drawn now, with nothing left in them from an earlier frame.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// What the card says it has read, from the name of the box of its seconds (`chat-review-secs-1-12s`).
fn seconds(boxes: &Boxes) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-review-secs-1-")).map(str::to_string)
}

/// What the card says under its name, from the name of the line (`chat-review-line-1-starting-codex`).
fn under_the_name(boxes: &Boxes) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-review-line-1-")).map(str::to_string)
}

/// The names of the mark of the card in a frame, for a failure to say what stood.
fn of_the_mark(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.contains("chat-review-mark")).collect()
}

fn the_clock_goes_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    widgets::advance_clock(Duration::from_millis(ms));
    resized(cx, handle, view);
}

#[gpui_kit::test]
fn a_review_that_reads_shows_the_mark_and_its_seconds_from_the_first_frame_and_the_clock_tells_them(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    let first = boxes(cx, handle);
    assert!(first.contains_key("chat-review-card-1"), "the card stands from the pick: {:?}", first.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    assert!(first.contains_key("work-turning-chat-review-mark-1"), "the mark that tells work is on the card from its first frame: {:?}", of_the_mark(&first));
    assert_eq!(seconds(&first).as_deref(), Some("0s"), "and so are the seconds, from the first: {:?}", first.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    // The window tells the card the seconds, a second at a time.
    for secs in 1..=12u64 {
        the_clock_goes_on(cx, handle, &view, 1_000);
        let now = boxes(cx, handle);
        assert_eq!(seconds(&now).as_deref(), Some(format!("{secs}s").as_str()), "{secs} s after the press");
        assert!(now.contains_key("work-turning-chat-review-mark-1"), "{secs} s: the mark goes on");
    }
    the_clock_goes_on(cx, handle, &view, 53_000);
    assert_eq!(seconds(&boxes(cx, handle)).as_deref(), Some("1m-5s"), "a minute and five seconds say so in the words of the live line");
}

#[gpui_kit::test]
fn under_its_name_the_card_says_that_the_reviewer_starts_until_it_is_up_and_what_it_reads_after(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    assert_eq!(under_the_name(&boxes(cx, handle)).as_deref(), Some("starting-codex"), "the reviewer's pane is not up yet");
    the_clock_goes_on(cx, handle, &view, 3_000);
    assert_eq!(under_the_name(&boxes(cx, handle)).as_deref(), Some("starting-codex"), "and it goes on saying so while the pane is not up");
    reviewer_hears(cx, &standing, hello("rev-1"));
    resized(cx, handle, &view);
    assert_eq!(under_the_name(&boxes(cx, handle)).as_deref(), Some("reading-what-this-turn-changed"), "once the pane is up it reads");
}

#[gpui_kit::test]
fn when_a_review_ends_the_mark_and_the_seconds_go_in_the_frame_that_draws_the_answer_and_nothing_beside_them_moves(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    reviewer_hears(cx, &standing, hello("rev-1"));
    the_clock_goes_on(cx, handle, &view, 7_000);
    let reading = boxes(cx, handle);
    assert!(reading.contains_key("work-turning-chat-review-mark-1") && seconds(&reading).as_deref() == Some("7s"), "it reads, with its mark and its seconds: {:?}", of_the_mark(&reading));
    assert!(!reading.contains_key("chat-review-words-1"), "and has nothing to show yet");
    let (card, title) = (reading["chat-review-card-1"], reading["chat-review-title-1"]);
    reviewer_hears(cx, &standing, answer_events());
    resized(cx, handle, &view);
    let said = boxes(cx, handle);
    assert!(said.contains_key("chat-review-words-1"), "the card has the answer: {:?}", said.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>());
    assert!(of_the_mark(&said).is_empty(), "the mark went in the frame that has the answer: {:?}", of_the_mark(&said));
    assert_eq!(seconds(&said), None, "and so did the seconds");
    assert!(said.keys().all(|name| !name.starts_with("chat-review-secs-")), "no box of the seconds is left");
    let (card_now, title_now) = (said["chat-review-card-1"], said["chat-review-title-1"]);
    assert!((card_now.0 - card.0).abs() < 0.01 && (card_now.1 - card.1).abs() < 0.01 && (card_now.2 - card.2).abs() < 0.01, "the card stands where it stood: {card_now:?} and {card:?}");
    assert!((title_now.0 - title.0).abs() < 0.01 && (title_now.1 - title.1).abs() < 0.01, "and its name does not jump: {title_now:?} and {title:?}");
}

#[gpui_kit::test]
fn a_review_that_fails_loses_the_mark_and_the_seconds_in_the_frame_that_says_why(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    the_clock_goes_on(cx, handle, &view, 4_000);
    let reading = boxes(cx, handle);
    assert!(reading.contains_key("work-turning-chat-review-mark-1") && seconds(&reading).is_some(), "it reads: {:?}", of_the_mark(&reading));
    let title = reading["chat-review-title-1"];
    let why = "Codex did not take `read-only` for its `mode`: it cannot be asked on the side, which only reads";
    reviewer_hears(cx, &standing, vec![Event::Reset, Event::Note { text: why.into(), bad: true }, Event::Over]);
    resized(cx, handle, &view);
    let failed = boxes(cx, handle);
    assert!(of_the_mark(&failed).is_empty() && seconds(&failed).is_none(), "neither the mark nor the seconds stay on a card that says why: {:?}", of_the_mark(&failed));
    let now = failed["chat-review-title-1"];
    assert!((now.0 - title.0).abs() < 0.01 && (now.1 - title.1).abs() < 0.01, "its name does not jump: {now:?} and {title:?}");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_mark_of_the_card_stands_still_in_the_box_it_turns_in(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    let turning = boxes(cx, handle).get("work-turning-chat-review-mark-1").copied().expect("the mark turns where motion is wanted");
    without_motion(cx, |cx| {
        for ms in [0, 300, 1_000] {
            the_clock_goes_on(cx, handle, &view, ms);
            let still = boxes(cx, handle);
            assert!(still.contains_key("work-still-chat-review-mark-1") && !still.contains_key("work-turning-chat-review-mark-1"), "{ms} ms: it stands still: {:?}", of_the_mark(&still));
            let at = still["work-still-chat-review-mark-1"];
            assert!(
                (at.0 - turning.0).abs() < 0.01 && (at.1 - turning.1).abs() < 0.01 && (at.2 - turning.2).abs() < 0.01 && (at.3 - turning.3).abs() < 0.01,
                "{ms} ms: in the box of the mark that turns, so that nothing beside it moves when it stops: {at:?} and {turning:?}"
            );
            assert!(seconds(&still).is_some(), "{ms} ms: and the seconds are still told, where nothing moves");
        }
    });
}

fn the_seconds_of_the_card_are_one_width_for_every_number_of_the_same_length(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view, _standing) = thread(cx);
    review_with(cx, handle, &view, "codex");
    resized(cx, handle, &view);
    let mut widths: Vec<(u64, f32, f32)> = Vec::new();
    for secs in 0..=19u64 {
        if secs > 0 {
            the_clock_goes_on(cx, handle, &view, 1_000);
        }
        let now = boxes(cx, handle);
        let at = *now.get("chat-review-secs-1").unwrap_or_else(|| panic!("the seconds have a box at {secs} s: {:?}", now.keys().filter(|name| name.starts_with("chat-review")).collect::<Vec<_>>()));
        widths.push((secs, at.0, at.2));
    }
    for shape in [0..=9u64, 10..=19] {
        let of_shape: Vec<&(u64, f32, f32)> = widths.iter().filter(|(secs, ..)| shape.contains(secs)).collect();
        assert!(of_shape.iter().all(|(_, left, width)| (width - of_shape[0].2).abs() < 0.01 && (left - of_shape[0].1).abs() < 0.01), "the seconds of {shape:?} are one width, from one edge: {of_shape:?}");
    }
}

#[gpui_kit::test]
fn the_seconds_of_the_card_are_told_one_width_for_every_digit(cx: &mut TestAppContext) {
    the_seconds_of_the_card_are_one_width_for_every_number_of_the_same_length(cx);
}

#[test]
fn the_seconds_of_the_card_are_told_one_width_for_every_digit_in_a_text_system_with_narrow_ones() {
    over_figures("the_seconds_of_the_card_are_told_one_width_for_every_digit", the_seconds_of_the_card_are_one_width_for_every_number_of_the_same_length);
}