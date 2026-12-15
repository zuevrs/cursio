//! The ways out of a wait are whole in the pane or are left out, at every width and in the language with the longest words: a door that does not fit beside the words of its line is never cut by the
//! pane's edge, and the words of the start are never squeezed into a column of one word to a line by the doors that stand beside them. The room's line of a start sends the doors that do not fit to
//! a line of their own under the words (they are all still there); the line over the rows and the pill over the field are one line high and leave out the doors that do not fit whole, the Stop first
//! to stay. What is pinned is where the boxes are and not how they look: no door's right edge is past the column that holds it.

use super::composer_and_bar::boxes_drawn;
use super::silent_start::{at, steady};
use super::*;
use crate::chat::Event;
use crate::chat_ui::live_line::START_AFTER;
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;
use std::collections::BTreeMap;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// The window at `width` by 800, drawn until it settles, and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(800.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn right(one: (f32, f32, f32, f32)) -> f32 {
    one.0 + one.2
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn the_doors_of_a_start_in_the_room_are_all_in_the_column_at_every_width_and_the_words_keep_their_own_line(cx: &mut TestAppContext) {
    // A picture that takes no clock has no doors (they come from the tenth second of the wait).
    if steady() {
        return;
    }
    let _clock = widgets::step_clock_in_test();
    let _speaking = speak(Lang::Ru);
    let (_guard, handle, _terminal, _view) = super::silent_start::starting(cx, "Claude Code");
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        widgets::advance_clock(START_AFTER);
        drawn_at(window, cx, 900.0);
        widgets::advance_clock(Duration::from_secs(12));
        let wide = drawn_at(window, cx, 900.0);
        let (stop, screen) = (at(&wide, "chat-start-stop"), at(&wide, "chat-start-terminal"));
        let one_line = at(&wide, "chat-starting-words").3;
        assert!(bottom(stop) <= bottom(at(&wide, "chat-starting")) + 0.5 && bottom(screen) <= bottom(at(&wide, "chat-starting")) + 0.5, "in a wide pane both doors stand beside the words: {stop:?} {screen:?}");
        for width in [700.0, 520.0, 440.0, 380.0, 320.0, 280.0] {
            let boxes = drawn_at(window, cx, width);
            let column = right(at(&boxes, "chat-field"));
            for door in ["chat-start-stop", "chat-start-terminal"] {
                let seen = at(&boxes, door);
                assert!(right(seen) <= column + 0.5, "{door} at {width}: its right edge {} is past the column's {column}", right(seen));
            }
            let words = at(&boxes, "chat-starting-words");
            // Two lines at the narrowest, where the words themselves are longer than the column; a word to a line, which is what the doors beside them made of it, is more.
            assert!(words.3 <= one_line * 2.0 + 1.0, "at {width} the words of the start are {} high, a line is {one_line}: the doors squeezed them", words.3);
        }
    })
    .expect("the window is open");
}

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

#[gpui_kit::test]
fn the_ways_out_of_a_stalled_turn_are_whole_in_the_line_and_the_stop_stays_at_every_width(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Reached, as the press that keeps its words needs (`stall_retry`): else the line would not offer it.
    let _link = crate::terminal::pretend_link_up();
    let _speaking = speak(Lang::Ru);
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 860.0);
        widgets::advance_clock(Duration::from_millis(300));
        drawn_at(window, cx, 860.0);
        widgets::advance_clock(Duration::from_secs(181));
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Beat, Event::Working { doing: None, secs: 181 }], cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.sync(cx));
        let wide = drawn_at(window, cx, 1100.0);
        let line = at(&wide, "chat-live-line");
        for door in ["chat-live-stop", "chat-live-send-again"] {
            let seen = at(&wide, door);
            assert!(bottom(seen) <= bottom(line) + 0.5 && right(seen) <= right(line) + 0.5, "{door}: in a wide pane every way out stands in the line: {seen:?} {line:?}");
        }
        for width in [860.0, 600.0, 480.0, 440.0, 380.0, 320.0] {
            let boxes = drawn_at(window, cx, width);
            let line = at(&boxes, "chat-live-line");
            // A door that is drawn is in the line and whole in it, never cut by the pane's edge; one that the wrap sent to the line under it (that the box has no height for) is left out, and is not drawn at all.
            for door in ["chat-live-stop", "chat-live-send-again"] {
                if let Some(seen) = boxes.get(door) {
                    assert!(bottom(*seen) <= bottom(line) + 0.5 && right(*seen) <= right(line) + 0.5, "{door} at {width}: it is drawn and is not whole in the line: {seen:?} {line:?}");
                }
            }
            let stop = at(&boxes, "chat-live-stop");
            assert!(bottom(stop) <= bottom(line) + 0.5 && right(stop) <= right(line) + 0.5, "at {width} the Stop stays in the line, whole: {stop:?} {line:?}");
            // Where the second door cannot stand whole beside the Stop (the Russian words of it are longer than the pane has room for), it is not drawn: nothing of it can be seen, pressed or tabbed to.
            if width <= 320.0 {
                assert!(!boxes.contains_key("chat-live-send-again"), "at {width} the second door is left out and not drawn: {:?}", boxes.keys().collect::<Vec<_>>());
            }
        }
    })
    .expect("the window is open");
}
