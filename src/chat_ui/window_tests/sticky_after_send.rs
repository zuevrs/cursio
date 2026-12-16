//! What stands over the list while a message that was sent rests at the top of it. The page puts the message under the room that the list keeps over its first row, and the card that
//! sticks is the one of the message BEFORE it (the row of the sent message begins under the top): it was pushed up by that message only until the air under it touched the row, so a thin
//! rounded strip of its foot stood over the list, above the card of the message that was being answered, for as long as the message rested, idle and while the agent worked. Now the card is
//! out of the list where the message rests, comes in from above as the reader goes up, goes out the same way as he goes down, and moves with no step that the list did not make. The agent is
//! told by hand and the window asks for less motion, so that every number is read from the boxes that a frame drew.

use super::scroll_scan::*;
use super::send_and_wheel::{open, send, tell_more};
use super::sticky_ground_glass::looks;
use super::*;
use crate::probe;

/// How much of the card that sticks is in the box of the list, from its top down, in points: none where no card was drawn.
fn card_in_the_list(now: &Snap) -> f32 {
    now.sticky.map_or(0.0, |(top, high)| ((top + high).min(now.bottom) - top.max(now.top)).max(0.0))
}

/// The foot of the ground that the stand stands on, where it was drawn.
fn ground_foot() -> Option<f32> {
    probe::drawn_of("chat-sticky-ground").map(|(_, y, _, h, ..)| y + h)
}

/// The box of the card of the message that was sent, as the row drew it.
fn card_of(ask: usize) -> Option<(f32, f32)> {
    probe::drawn_of(&format!("msg-box-{ask}")).map(|(_, y, _, h, ..)| (y, h))
}

/// How far the list stands the row of a message that is brought to the top under the top of its box.
fn rest_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    opened.view.read_with(cx, |view, cx| view.list.read(cx).top_padding())
}

/// What is wrong in a frame where the message `ask` is at its place of rest or above it: a part of the card that sticks is in the box of the list, or what the stand stands on reaches the card of
/// the message. `None` where the message is lower than its rest (the card of the message before it is coming in, and that is the other test) or is not drawn.
fn fault_at_rest(now: &Snap, ask: usize, rest: f32) -> Option<String> {
    let row = now.top_of(ask)?;
    if row - now.top > rest + 0.5 {
        return None;
    }
    let over = card_in_the_list(now);
    if over > 0.5 {
        return Some(format!("{over:.1} points of the card that sticks are in the list with the message {:.1} under its top, where it rests at {rest}: {:?}", row - now.top, now.sticky));
    }
    match (ground_foot(), card_of(ask)) {
        (Some(foot), Some((card_top, _))) if foot > card_top + 0.5 => Some(format!("what the stand stands on reaches {foot:.1}, over the card of the message, which is at {card_top:.1}")),
        _ => None,
    }
}

/// A Thread of eight turns whose last message is long, so that the card of the message that sticks is as high as a card gets, and the message that is sent comes after it.
fn long_last_prompt() -> Vec<Event> {
    let mut said = super::prompt_walk::long_turns(7);
    said.push(Event::User { text: "a long message, which goes on over several lines, with words enough to be cut short in the card that sticks over its answer, and more words than that, to make sure of it, and one more sentence for the same reason".into(), queued: false, files: Vec::new() });
    said.push(Event::Started);
    said.push(Event::Said { text: format!("Answer 7\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(24)), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

#[gpui_kit::test]
fn no_part_of_the_card_before_a_message_that_was_sent_is_over_the_list_where_it_rests_in_any_look_and_at_any_size(cx: &mut TestAppContext) {
    for (what, history) in [("short messages", super::prompt_walk::long_turns(8)), ("a long last message", long_last_prompt())] {
        let (opened, _quiet) = open(cx, history);
        // The card of the message that is answered sticks at the end of the Thread: the test says nothing where none does.
        let before = opened.read(cx);
        assert!(card_in_the_list(&before) > 8.0, "{what}: the card of the message that is answered sticks at the end of the Thread: {:?}", before.sticky);
        let ask = send(&opened, cx);
        let rest = rest_of(&opened, cx);
        let at = opened.read(cx);
        let row = at.top_of(ask).expect("the message is drawn");
        assert!((row - at.top - rest).abs() <= 1.0, "{what}: the page puts the message under the room that the list keeps over its first row: {} under the top, the room {rest}", row - at.top);
        let (mut checked, mut faults) = (0, Vec::new());
        for (look, theme, _) in looks() {
            opened.view.update(cx, |view, cx| view.set_theme(theme, cx));
            // The pane of each look, at three sizes of the window, drawn until it has settled.
            for (width, height) in [(860.0, 640.0), (640.0, 480.0), (1100.0, 760.0)] {
                cx.update_window(opened.handle, |_, window, cx| {
                    window.resize(gpui_kit::size(px(width), px(height)));
                    window.bounds_changed(cx);
                })
                .expect("the window is open");
                let now = opened.settle(cx, 300);
                if let Some(fault) = fault_at_rest(&now, ask, rest_of(&opened, cx)) {
                    faults.push(format!("{what}, {look}, {width} by {height}: {fault}"));
                }
                checked += usize::from(now.top_of(ask).is_some_and(|row| row - now.top <= rest + 0.5));
            }
        }
        assert!(checked >= 1, "{what}: the message was at its rest in no frame that was looked at");
        assert!(faults.is_empty(), "{} frames have what is over the message wrong, the first ones:\n{}", faults.len(), faults.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
    }
}

#[gpui_kit::test]
fn nothing_of_the_card_before_a_message_that_rests_comes_back_while_the_agent_works_and_the_answer_grows_under_it(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, super::prompt_walk::long_turns(8));
    let ask = send(&opened, cx);
    let rest = rest_of(&opened, cx);
    let at = opened.settle(cx, 300);
    let place = at.top_of(ask).expect("the message is drawn");
    let mut faults = Vec::new();
    for n in 1..=3 {
        tell_more(&opened, cx, n);
        for _ in 0..3 {
            let now = opened.frame(cx);
            assert!(now.top_of(ask).is_some_and(|row| (row - place).abs() <= 0.5), "paragraph {n}: the message rests where it was put while the answer grows: {:?}", now.top_of(ask));
            if let Some(fault) = fault_at_rest(&now, ask, rest) {
                faults.push(format!("paragraph {n}: {fault}"));
            }
        }
    }
    assert!(faults.is_empty(), "{} frames have what is over the message wrong, the first ones:\n{}", faults.len(), faults.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}

#[gpui_kit::test]
fn the_card_before_a_message_that_rests_comes_in_from_above_as_the_reader_goes_up_and_goes_out_as_he_goes_down_with_no_step(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, super::prompt_walk::long_turns(8));
    let ask = send(&opened, cx);
    let rest = rest_of(&opened, cx);
    let mut last = opened.settle(cx, 300);
    let (mut came, mut faults) = (0.0_f32, Vec::new());
    // Up, a few points at a time, until the card is whole and the message is well under it; then down again to where the message rests.
    for turn in 0..96 {
        let up = turn < 48;
        opened.wheel(cx, Wheel::Pixels(if up { 4.0 } else { -4.0 }));
        let now = opened.frame(cx);
        let (Some(was), Some(row)) = (last.top_of(ask), now.top_of(ask)) else { continue };
        let (gap_was, gap) = (was - last.top, row - now.top);
        let (over_was, over) = (card_in_the_list(&last), card_in_the_list(&now));
        let said = format!("turn {turn} ({}), the message {gap:.1} under the top ({rest} is its rest), {over:.1} of the card in the list", if up { "up" } else { "down" });
        // No step: what is of the card in the list moves by no more than the message moved.
        if (over - over_was).abs() > (gap - gap_was).abs() + 1.0 {
            faults.push(format!("{said}: it was {over_was:.1} a frame before, for {:.1} that the message moved", (gap - gap_was).abs()));
        }
        // The card does not come in further than the message has come down from its rest, and where the message is at its rest or above it none of it is in.
        if over > (gap - rest).max(0.0) + 0.5 {
            faults.push(format!("{said}: more than the message has come down from its rest"));
        }
        if let Some(fault) = fault_at_rest(&now, ask, rest) {
            faults.push(format!("{said}: {fault}"));
        }
        // What the stand stands on never reaches the card of the message, and the card of the message before it is never over that card.
        if let (Some(foot), Some((card_top, _))) = (ground_foot(), card_of(ask)) {
            if foot > card_top + 0.5 {
                faults.push(format!("{said}: what the stand stands on reaches {foot:.1}, over the card of the message at {card_top:.1}"));
            }
        }
        if let (Some((top, high)), Some((card_top, _))) = (now.sticky, card_of(ask)) {
            if top + high > card_top + 0.5 && over > 0.5 {
                faults.push(format!("{said}: the card that sticks, to {:.1}, is over the card of the message, from {card_top:.1}", top + high));
            }
        }
        came = came.max(over);
        last = now;
    }
    assert!(came > 20.0, "the card came into the list as far as {came} on the way up: the test looked at too little of the way");
    assert!(faults.is_empty(), "{} frames are wrong, the first ones:\n{}", faults.len(), faults.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
    let rested = opened.settle(cx, 300);
    assert!(card_in_the_list(&rested) <= 0.5, "back where the message rests, none of the card is in the list: {:?}", rested.sticky);
}

#[gpui_kit::test]
fn the_message_that_rests_takes_the_top_from_the_card_before_it_in_one_place_and_never_under_two_cards(cx: &mut TestAppContext) {
    let (opened, _quiet) = open(cx, super::prompt_walk::long_turns(8));
    let ask = send(&opened, cx);
    let rest = rest_of(&opened, cx);
    let (mut told, mut took, mut faults) = (0, 0, Vec::new());
    // The answer grows until it fills the box, and the list follows its end: the message goes up from its rest and out at the top, where its own card takes the place of the row.
    while told < 120 && (told < 8 || took < 6) {
        told += 1;
        tell_more(&opened, cx, told);
        let now = opened.settle(cx, 100);
        let pinned = opened.view.read_with(cx, |view, _| view.spans.borrow().pinned());
        let said = format!("paragraph {told}, the message {:?} under the top, the card is of {pinned:?}", now.top_of(ask).map(|row| row - now.top));
        if pinned == Some(ask) {
            took += 1;
            // The card of the message is in the list, and what it stands on covers the row where the row is known: nothing of the row is under it uncovered.
            let bottom = now.rows.iter().find(|(item, ..)| *item == ask).map(|(_, _, bottom)| *bottom);
            if card_in_the_list(&now) <= 0.5 || ground_foot().is_none() || bottom.is_some_and(|bottom| ground_foot().is_some_and(|foot| foot + 0.5 < bottom)) {
                faults.push(format!("{said}: the card of the message is on, its row reaches {bottom:?} and the stand reaches {:?}: {:?}", ground_foot(), now.sticky));
            }
        } else if let Some(fault) = fault_at_rest(&now, ask, rest) {
            faults.push(format!("{said}: {fault}"));
        }
    }
    assert!(took >= 1, "the card of the message took the top after {told} paragraphs: the test looked at too little of the way");
    assert!(faults.is_empty(), "{} frames are wrong, the first ones:\n{}", faults.len(), faults.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}
