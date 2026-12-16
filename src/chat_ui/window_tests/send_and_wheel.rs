//! Where the rows of the Thread stand after a message is sent, and what a hand moves while the answer under it is written (`send_top`, `scroller::page`). The message stands at the top of the
//! box with the room for its answer under it; from there a turn of the hand moves every row by what it turned and by nothing else, an answer that grows below moves no row of a reader who went
//! up, the card that sticks to the top comes and goes with no row moving for it, and once the answer has filled the box the list follows its end as it does for any turn. The agent is told by
//! hand and the window asks for less motion, so that a row has the height that it says in the frame in which it says it; every number is read from the rows that were drawn, as `scroll_scan` does.

use super::follow_and_line::hear;
use super::jump_glide::Quiet;
use super::prompt_walk::long_turns;
use super::scroll_scan::*;
use super::send_top::{paragraph, turns};
use super::*;
use crate::chat_ui::scroller::page::SLACK;

/// How far a turn of the pad takes the reader.
const STEP: f32 = 40.0;

/// A window over `history`, at the end of the Thread, that asks for less motion. The flag is the process's and is given back before the window lock goes: `quiet` is dropped first.
pub(super) fn open(cx: &mut TestAppContext, history: Vec<Event>) -> (Opened, Quiet) {
    let opened = Scene { name: "send_and_wheel", history, later: Vec::new(), front: true, find: false }.open(cx, (860.0, 640.0));
    let quiet = Quiet::on(cx);
    (opened, quiet)
}

/// He writes `go` and sends it, the agent tells the message back with the first paragraph of its answer, and the frames are drawn until the list is at rest. Returns the item of the message.
pub(super) fn send(opened: &Opened, cx: &mut TestAppContext) -> usize {
    let ask = cx.update(|cx| opened.terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    cx.update_window(opened.handle, |_, window, cx| {
        opened.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("go", window, cx));
            view.send(window, cx);
        });
    })
    .expect("the window is open");
    hear(cx, opened.handle, &opened.terminal, &opened.view, vec![Event::Started, user("go"), said(paragraph(0), true)]);
    opened.settle(cx, 300);
    ask
}

/// The answer grows by the paragraph `n`, and the first frame that draws it.
pub(super) fn tell_more(opened: &Opened, cx: &mut TestAppContext, n: usize) {
    hear(cx, opened.handle, &opened.terminal, &opened.view, vec![said(paragraph(n), false)]);
}

/// How far the end of the list is below its box.
fn below(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    opened.view.read_with(cx, |view, cx| view.list.read(cx).below())
}

#[gpui_kit::test]
fn a_message_that_is_sent_stands_at_the_top_of_the_box_with_the_room_for_its_answer_under_it(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, turns());
    let before = opened.read(cx);
    assert!(before.follows && !before.up, "the reader stands at the end of the Thread, where the list follows it");
    let ask = send(&opened, cx);
    let now = opened.read(cx);
    let top = now.top_of(ask).expect("the message is drawn");
    assert!(top >= now.top - 0.5 && top - now.top <= (now.bottom - now.top) / 4.0, "the message stands in the upper part of the box ({}..{}), not at its foot: its top is {top}", now.top, now.bottom);
    assert!(now.rows.iter().filter(|(item, ..)| *item < ask).all(|(_, _, bottom)| *bottom <= top + 0.5), "what was said before is over the message: {:?}", now.rows);
    assert!(!now.follows, "the list does not follow its end while the room is kept for the answer");
    let room = below(&opened, cx);
    assert!(room <= SLACK + 1.0, "the room under the answer is the box's own and no more: the end of the list is {room} below the box");
}

#[gpui_kit::test]
fn a_turn_of_the_hand_after_a_send_moves_every_row_by_what_it_turned_and_by_nothing_else(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, turns());
    send(&opened, cx);
    let mut last = opened.settle(cx, 300);
    let mut off = 0.0;
    for (turn, by) in [STEP, STEP, -STEP, STEP, 2.0 * STEP, -2.0 * STEP].into_iter().enumerate() {
        opened.wheel(cx, Wheel::Pixels(by));
        let now = opened.frame(cx);
        let step = last.step_to(&now);
        assert!(step.reliable, "turn {turn}: the rows of the frame can be read: {:?}", step.rows);
        assert!((step.scroll - by).abs() <= 1.0 && step.strays == 0, "turn {turn}: the rows went {:.1} for a hand of {by}, with {} strays: {:?}", step.scroll, step.strays, step.rows);
        off += by;
        last = now;
    }
    let rest = opened.settle(cx, 600);
    assert!(!rest.follows, "a reader who is {off} points off the page is not given the end of the list");
}

#[gpui_kit::test]
fn an_answer_that_grows_below_moves_no_row_of_a_reader_who_went_up(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, turns());
    let ask = send(&opened, cx);
    for _ in 0..4 {
        opened.wheel(cx, Wheel::Pixels(STEP));
        opened.frame(cx);
    }
    let away = opened.settle(cx, 300);
    let read: Vec<(usize, f32)> = away.seen().filter(|(item, ..)| *item < ask).map(|(item, top, _)| (*item, *top)).collect();
    assert!(read.len() >= 2, "older turns are in sight where he went: {:?}", away.rows);
    for n in 1..=24 {
        tell_more(&opened, cx, n);
        let first = opened.read(cx);
        for (item, top) in &read {
            let now = first.top_of(*item).unwrap_or_else(|| panic!("paragraph {n}: item {item}, which he reads, is not drawn in the first frame after it: {:?}", first.rows));
            assert!((now - top).abs() <= 0.5, "paragraph {n}: item {item}, which he reads, went from {top} to {now} in the first frame after it");
        }
        let rest = opened.settle(cx, 100);
        for (item, top) in &read {
            assert_eq!(rest.top_of(*item).map(|now| (now - top).abs() <= 0.5), Some(true), "paragraph {n}: item {item} is where he left it when the frames have settled");
        }
    }
    assert!(!opened.read(cx).follows, "he was not taken to the end by the answer that went on");
}

#[gpui_kit::test]
fn the_card_that_sticks_comes_and_goes_with_no_row_moving_for_it_as_a_reader_walks_up_from_a_message_that_was_sent(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, long_turns(8));
    send(&opened, cx);
    let mut last = opened.settle(cx, 300);
    let (mut flips, mut believed, mut gone, mut last_moved) = (0, 0, 0.0_f32, 0);
    let mut faults: Vec<(usize, String)> = Vec::new();
    for k in 0..400 {
        opened.wheel(cx, Wheel::Pixels(24.0));
        let now = opened.frame(cx);
        let step = last.step_to(&now);
        if step.scroll.abs() < 1.0 {
            // The top of the Thread: the list has no more to give.
            break;
        }
        last_moved = k;
        gone += step.scroll;
        if step.reliable {
            believed += 1;
            if (step.scroll - 24.0).abs() > 1.0 || step.strays > 0 {
                faults.push((k, format!("frame {k}: the rows went {:.1} for a hand of 24, with {} strays: {:?}; the card was {:?} and is {:?}", step.scroll, step.strays, step.rows, last.sticky, now.sticky)));
            }
        }
        if last.sticky.is_some() != now.sticky.is_some() {
            flips += 1;
        }
        last = now;
    }
    // The last frames come to the top of the Thread, where the list gives only what it has left: they say nothing of the card.
    let faults: Vec<String> = faults.into_iter().filter(|(k, _)| k + 4 < last_moved).map(|(_, text)| text).collect();
    assert!(gone > 3000.0, "the walk went up through more than two answers: {gone} points");
    assert!(flips >= 2 && believed >= 100, "the card came and went along the way ({flips} times), in frames that can be read ({believed})");
    assert!(faults.is_empty(), "{} frames moved the rows by more or less than the hand, the first ones:\n{}", faults.len(), faults.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}

#[gpui_kit::test]
fn once_the_answer_fills_the_box_the_list_follows_its_end_and_a_turn_of_the_hand_moves_the_rows_by_what_it_turned(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, turns());
    send(&opened, cx);
    let mut told = 0;
    while !opened.read(cx).follows && told < 120 {
        told += 1;
        tell_more(&opened, cx, told);
        opened.settle(cx, 100);
    }
    let at_end = opened.settle(cx, 600);
    assert!(at_end.follows, "the answer was told for {told} paragraphs and the list follows its end again: {:?}", at_end.rows);
    assert!(told > 1, "the room held the answer for more than its first paragraph");
    opened.wheel(cx, Wheel::Pixels(STEP));
    let now = opened.frame(cx);
    let step = at_end.step_to(&now);
    assert!(step.reliable, "the rows of the frame can be read: {:?}", step.rows);
    assert!((step.scroll - STEP).abs() <= 1.0 && step.strays == 0, "the rows went {:.1} for a hand of {STEP}, with {} strays", step.scroll, step.strays);
    let rest = opened.settle(cx, 600);
    assert!(!rest.follows, "a hand that is {STEP} points from the end is not taken back to it");
    let kept = at_end.step_to(&rest).scroll;
    assert!((kept - STEP).abs() <= 1.0, "the rows stand where the hand left them: {kept} for {STEP}");
}
