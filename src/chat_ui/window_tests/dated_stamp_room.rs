//! The room that the corner of his box keeps at the end of the last line of his words is as wide as the stamp that the message wears (`fix320` made the
//! stamp of an older message `Nov 8, 14:53` or `Nov 8, 2025, 14:53` while the room stayed that of `14:53`, so on an older message the time stood over his
//! words), and a stamp is made at the moment that the window reads as now, so that a message that comes after a night is of today.
//!
//! The test platform sets every glyph at 0.6 of its size, an em space too, so what is read here is the boxes that are drawn and what the window's own text
//! system measures, and never a number of points of a font that is not there. No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::cards::strip_facts;
use crate::chat_ui::user_box;
use std::time::Duration;

/// The widths of the pane that the corner is looked at in.
const WIDTHS: [f32; 2] = [520.0, 720.0];

/// A window as tall as the Thread that is told in it, so that every message of it is drawn.
const HEIGHT: f32 = 3_000.0;

const DAY: Duration = Duration::from_secs(86_400);

/// One turn: his words, a short answer and the end of it, which is what makes his message the one that began the last turn that is over.
fn turn(words: &str) -> Vec<Event> {
    vec![user(words), said("Done."), Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// How wide `words` are set on one line at `size` in the window's own font, as the layout of his box and of its corner sets them.
fn measured(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(words.len());
        f32::from(window.text_system().shape_line(SharedString::from(words.to_string()), px(size), &[run], None).width)
    })
    .unwrap()
}

/// What the corner of the message at `ix` says as its time (`StripFacts::stamp`), or none where it says none.
fn stamp_of(view: &Entity<ChatView>, terminal: &Entity<Terminal>, ix: usize, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()).expect("the message is in the Thread");
        strip_facts(ix, &item, &view.downgrade(), cx).expect("the conversation is there").stamp
    })
}

/// The message at `ix` was said `ago` before the moment that the window reads as now: the stamp that it was given when it came is put aside for that one.
fn said_ago(cx: &mut TestAppContext, view: &Entity<ChatView>, ix: usize, ago: Duration) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.stamps.insert(ix, crate::chat_ui::when::wall() - ago);
            cx.notify();
        })
    });
}

/// One line of words of `chars` characters, as plain words, that does not end in a space.
fn last_line(chars: usize) -> String {
    "tidy the notes for this release ".chars().cycle().take(chars).collect::<String>().trim_end().to_string()
}

#[gpui_kit::test]
fn the_corner_of_his_box_keeps_the_room_of_the_stamp_the_message_wears_and_a_clock_of_today_keeps_the_room_it_had(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, WIDTHS[0], HEIGHT);
    pass(cx, handle, &view, 2_000);
    // A first message says how wide the words of a box are at each width: the box less the padding at its two sides.
    tell(cx, handle, &terminal, &view, turn("fix the build"));
    pass(cx, handle, &view, 1_000);
    let mut text_room = Vec::new();
    for width in WIDTHS {
        size_to(cx, handle, width, HEIGHT);
        text_room.push(at(&boxes(cx, handle), "msg-box-0").2 - 2.0 * user_box::TEXT_IN);
    }
    let (em, glyph) = (measured(cx, handle, "\u{2003}", PROSE), measured(cx, handle, &"x".repeat(20), PROSE) / 20.0);
    // The room that a clock of today has always kept at the end of the last line, in em spaces as this window sets them.
    let clock_run = (user_box::CORNER_ROOM / em).ceil() * em;
    // The last line of his words, for each width, leaves the room of a clock and six glyphs more: the room that a clock keeps fits after it with a
    // little to spare (the box of the first message is a little wider than these), and the room of a stamp that says its day does not.
    let words: Vec<String> = text_room.iter().map(|room| last_line(((room - clock_run) / glyph).floor() as usize - 6)).collect();
    // The same words are said three times at each width, and the first two are given the day they were said on: last year and this year, the
    // stamp of the third is the moment it came.
    for words in &words {
        for _ in 0..3 {
            tell(cx, handle, &terminal, &view, turn(words));
        }
    }
    let kinds = ["of another year", "of this year", "of today"];
    let ix_of = |width: usize, kind: usize| 3 + 9 * width + 3 * kind;
    for width in 0..WIDTHS.len() {
        said_ago(cx, &view, ix_of(width, 0), 400 * DAY);
        said_ago(cx, &view, ix_of(width, 1), 40 * DAY);
    }
    pass(cx, handle, &view, 1_000);

    let one_line = 2.0 * S2 + PROSE_LINE_DRAWN;
    for (width, wide) in WIDTHS.into_iter().enumerate() {
        size_to(cx, handle, wide, HEIGHT);
        let found = boxes(cx, handle);
        let end_of_words = measured(cx, handle, &words[width], PROSE);
        for (kind, said_on) in kinds.iter().enumerate() {
            let ix = ix_of(width, kind);
            let stamp = stamp_of(&view, &terminal, ix, cx).unwrap_or_else(|| panic!("{wide} pt: the message {ix} {said_on} has a time"));
            let (card, time) = (at(&found, &format!("msg-box-{ix}")), at(&found, &format!("msg-time-{ix}")));
            // The words end where the last line of them ends; the corner is clear of them when its time begins after that, or under the line.
            let (text_end, line_bottom) = (card.0 + user_box::TEXT_IN + end_of_words, card.1 + S2 + PROSE_LINE_DRAWN);
            assert!(
                time.0 >= text_end - 0.5 || time.1 >= line_bottom - 0.5,
                "{wide} pt, a message {said_on} (its time says {stamp:?}): the time {time:?} stands over the last line of his words, which ends at x {text_end:.1} \
                 over the line that ends at y {line_bottom:.1}, in the box {card:?}"
            );
            if kind == 2 {
                assert_eq!(stamp.len(), "00:00".len(), "{wide} pt: a message of today says the clock alone: {stamp:?}");
                assert!(
                    (card.3 - one_line).abs() <= 1.0,
                    "{wide} pt: a clock of today keeps the room it had, so that the corner stays on the one line of the words: the box is {card:?}, a line is {one_line}"
                );
            } else {
                assert!(stamp.len() > "00:00".len(), "{wide} pt: a message {said_on} says its day: {stamp:?}");
                assert_eq!(stamp.contains("202"), kind == 0, "{wide} pt: the year is said for another year's message and for none other: {stamp:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_message_that_comes_after_the_clock_was_moved_is_stamped_at_the_moment_the_window_reads_as_now(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, HEIGHT);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, turn("fix the build"));
    // Three days go by with the window open, and the user comes back.
    pass(cx, handle, &view, 3 * 86_400 * 1_000);
    tell(cx, handle, &terminal, &view, turn("and the tests"));
    pass(cx, handle, &view, 1_000);
    let (older, today) = (stamp_of(&view, &terminal, 0, cx).expect("his first message has a time"), stamp_of(&view, &terminal, 3, cx).expect("his second has one"));
    assert!(older.contains(", "), "the first was said three days ago and says its day: {older:?}");
    assert_eq!(today.len(), "00:00".len(), "the second was said just now, on the clock that the row reads: the clock alone, and not a day that the window never lived: {today:?}");
}

#[gpui_kit::test]
fn the_rows_that_are_replaced_whole_are_stamped_at_the_moment_the_window_reads_as_now(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, HEIGHT);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, turn("fix the build"));
    pass(cx, handle, &view, 3 * 86_400 * 1_000);
    // The rows are replaced (`ChatView::rebuild_after_swap`): what was said is stamped again, as of now.
    cx.update(|cx| view.update(cx, |view, cx| view.rebuild_after_swap(cx)));
    pass(cx, handle, &view, 1_000);
    let now = stamp_of(&view, &terminal, 0, cx).expect("his message has a time");
    assert_eq!(now.len(), "00:00".len(), "a swap that is made now stamps with the clock that the row reads, which three days of it were moved: {now:?}");
}
