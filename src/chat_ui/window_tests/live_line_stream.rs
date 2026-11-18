//! The line that says what the agent does, while an answer that is longer than the pane streams in (b1951): the scene of the looker (`06 latest_pill_streaming`: a pane of
//! 1000 by 640, 150 words a second, the reader at the end) showed the line whole in two of six stills, half cut in one and gone in the last two, and the question was whether
//! a window shows the line going under the card of the field and the pill on its top edge. The test counts the frames, as the scene does, and reads for each where the line
//! was drawn against the card and the pill. No agent runs: the answer is told by hand, three words to a frame of 20 ms, and the time is the window's motion clock.
//!
//! MENDED to the new fact (b2493, his A987a «Writing нет»): while the answer streams the line says nothing (it said `Writing`: the text is the sign that the agent works), so there
//! is no line to stand above the card. What stands is the ROOM that the Thread keeps under the end of the answer for the line (`Facts::writes`: nothing moves when the line
//! comes or goes), so the test reads the foot of that room, the end of the answer and `ROOM` under it, where it read the foot of the line, and adds that no line is drawn.

use super::live_line::{at_send, pass};
use super::*;
use crate::chat::Event;

#[gpui_kit::test]
fn the_room_of_the_line_stands_above_the_card_and_the_pill_in_every_frame_of_a_long_answer_that_streams_and_no_line_is_drawn(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    let (mut frames, mut missing, mut under_card, mut under_pill, mut lines) = (0usize, Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut cards, mut pills, mut closest) = (0usize, 0usize, f32::MAX);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1000.0), px(640.0)));
        window.bounds_changed(cx);
        for n in 0..(200 + 250) {
            let text = if n % 40 == 0 { format!("\n\n## Part {}\n\nword{n} ", n / 40) } else { format!("word{n} word{n}b word{n}c ") };
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text, fresh: n == 0 }], cx));
            view.update(cx, |view, cx| view.sync(cx));
            pass(20);
            // What a frame names is what that frame drew: the boxes of the frames before it are let go of first, so that a line that was not drawn is not found where it was.
            crate::probe::forget();
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            if n < 200 {
                continue;
            }
            frames += 1;
            let boxes = boxes_drawn();
            let (card, pill) = (boxes.get("chat-field").copied(), boxes.get("chat-edge").copied());
            cards += usize::from(card.is_some());
            pills += usize::from(pill.is_some());
            if boxes.contains_key("chat-live-line") {
                lines.push(n);
            }
            // The end of the answer is the box of the highest number: where the line would stand is `ROOM` under its foot (`AIR` of air and the line's own `LINE`).
            let answer = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse::<usize>().ok()).max().and_then(|last| boxes.get(&format!("chat-said-{last}")).copied());
            let Some(answer) = answer else {
                missing.push(n);
                continue;
            };
            let foot = answer.1 + answer.3 + crate::chat_ui::live_line::ROOM;
            if let Some(card) = card {
                closest = closest.min(card.1 - foot);
            }
            if let Some(card) = card.filter(|card| foot > card.1 + 0.5) {
                under_card.push(format!("frame {n}: room's foot {foot:.1}, answer {answer:?}, card {card:?}"));
            }
            if let Some(pill) = pill.filter(|pill| foot > pill.1 + 0.5) {
                under_pill.push(format!("frame {n}: room's foot {foot:.1}, answer {answer:?}, pill {pill:?}"));
            }
        }
    })
    .unwrap();
    eprintln!(
        "b1951: of {frames} frames the card was drawn in {cards} and the pill in {pills}, the answer was missing in {}, a line was drawn in {}, and the foot of its room stood {closest:.1} pt over the card's top at the least",
        missing.len(),
        lines.len()
    );
    assert_eq!(cards, frames, "the card of the field is drawn in every frame, or what is said of the room against it says nothing");
    assert!(lines.is_empty(), "the text says the work, so no line is drawn while the answer streams: frames {:?}", lines.iter().take(12).collect::<Vec<_>>());
    assert!(
        missing.is_empty() && under_card.is_empty() && under_pill.is_empty(),
        "of {frames} frames the answer was missing in {} ({:?}), the room under it was under the card in {} and under the pill in {}: {:?} {:?}",
        missing.len(),
        missing.iter().take(12).collect::<Vec<_>>(),
        under_card.len(),
        under_pill.len(),
        under_card.iter().take(3).collect::<Vec<_>>(),
        under_pill.iter().take(3).collect::<Vec<_>>()
    );
}
