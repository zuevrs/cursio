//! The line that ends a turn that the person stopped is quiet (his A942, after A933g «как везде»): at rest it is the mark of the stop and its words and nothing else, and `Try again` and
//! `Continue` keep their room on it, so that nothing moves when they come, and are seen where the pointer is on the line and where the keyboard is among them, as the buttons of an
//! older answer are. A press on either is what it was. Whether a button is seen is the paint's, which a box does not say: what is pinned here is that both stay on the line, in
//! their place and at their size, before and after the pointer comes, and that both still say what they said.

use super::*;
use crate::chat::{Event, How};

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn stopped() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "I will look at the build first.".into(), fresh: true },
        Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 1 },
    ]
}

/// The window at the width a Thread is read at, drawn until it settles, and the boxes of the line that ends the turn and of its two buttons.
fn the_line(window: &mut Window, cx: &mut App) -> (String, Boxes) {
    window.resize(gpui_kit::size(px(860.0), px(900.0)));
    window.bounds_changed(cx);
    let boxes = frames_of(window, cx);
    let name = boxes.keys().find(|name| name.starts_with("chat-stopped-line-")).cloned().expect("the turn that was stopped ends in its line");
    (name, boxes)
}

#[gpui_kit::test]
fn the_last_stopped_line_holds_its_words_and_keeps_the_room_of_both_buttons_whether_or_not_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped());
    cx.update_window(handle, |_, window, cx| {
        let (name, rest) = the_line(window, cx);
        let at = name.trim_start_matches("chat-stopped-line-");
        let ways_name = format!("chat-retry-ways-{at}");
        let (line, ways, retry, go) = (rest[&name], *rest.get(&ways_name).unwrap_or_else(|| panic!("the two buttons are in one box that the pointer shows: {ways_name}")), rest["chat-retry"], rest["chat-stopped-continue"]);
        // The words come first: the mark and `You stopped this after 1s` stand between the edge of the line and the first button.
        assert!(retry.0 >= line.0 + 90.0, "the mark and its words stand before the buttons: {retry:?} {line:?}");
        // The buttons are on the line, in its row, one after the other, in the box that the pointer shows, and the line is no taller than they are.
        for (what, button) in [("Try again", retry), ("Continue", go)] {
            assert!(button.0 >= ways.0 - 0.5 && button.0 + button.2 <= ways.0 + ways.2 + 0.5 && button.1 >= ways.1 - 0.5 && button.1 + button.3 <= ways.1 + ways.3 + 0.5, "{what} is in the box of the two: {button:?} {ways:?}");
            assert!(button.1 >= line.1 - 0.5 && button.1 + button.3 <= line.1 + line.3 + 0.5, "{what} stands on the line: {button:?} {line:?}");
            assert!(button.0 + button.2 <= line.0 + line.2 + 0.5, "{what} is inside the line: {button:?} {line:?}");
        }
        assert!(go.0 >= retry.0 + retry.2 - 0.5 && (go.1 - retry.1).abs() <= 1.5, "Continue stands after Try again, on the same row: {go:?} {retry:?}");
        assert!(line.3 <= 24.5, "the line is one row of buttons high: {line:?}");
        // The pointer comes onto the line: nothing moves (the buttons were there all the time), and it is the same line.
        point_at(window, cx, &name);
        let pointed = frames_of(window, cx);
        assert_eq!((pointed[&name], pointed[&ways_name], pointed["chat-retry"], pointed["chat-stopped-continue"]), (line, ways, retry, go), "the buttons do not move when the pointer comes");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ways_and_the_time_of_the_stopped_line_are_inside_it_in_a_narrow_pane_where_they_go_under_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped());
    cx.update_window(handle, |_, window, cx| {
        // The words never wrap (`You stopped this after 1s` is one line), so what a pane has no room for is the buttons' and the time's: they take a line of their own under the words, whole, and
        // are never cut at the pane's edge (a Thread of 340 points had them past it).
        for width in (360u32..=860).step_by(20) {
            window.resize(gpui_kit::size(px(width as f32), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let name = boxes.keys().find(|name| name.starts_with("chat-stopped-line-")).cloned().expect("the turn that was stopped ends in its line");
            let at = name.trim_start_matches("chat-stopped-line-");
            let ways_name = format!("chat-retry-ways-{at}");
            let (line, ways, retry, go) = (boxes[&name], *boxes.get(&ways_name).unwrap_or_else(|| panic!("the two ways are one box: {ways_name}")), boxes["chat-retry"], boxes["chat-stopped-continue"]);
            // The copy button of the answer stands at the very end of the line, where the time is: when the turn has an answer, it is the last piece that could be past the edge.
            let copy = boxes.iter().find(|(name, b)| name.starts_with("chat-copy-") && b.1 < line.1 + line.3 && b.1 + b.3 > line.1).map(|(_, b)| *b);
            let pieces = [("the two ways", Some(ways)), ("Try again", Some(retry)), ("Continue", Some(go)), ("the copy button", copy)];
            for (what, part) in pieces.into_iter().filter_map(|(what, part)| part.map(|part| (what, part))) {
                assert!(part.0 >= line.0 - 0.5 && part.0 + part.2 <= line.0 + line.2 + 0.5, "{what} is inside the line across at {width}px: {part:?} in {line:?}");
                assert!(part.1 >= line.1 - 0.5 && part.1 + part.3 <= line.1 + line.3 + 0.5, "{what} is inside the line down at {width}px: {part:?} in {line:?}");
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn try_again_on_the_last_stopped_line_still_says_the_question_once_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped());
    cx.update_window(handle, |_, window, cx| {
        the_line(window, cx);
        forget_told();
        click_on(window, cx, "chat-retry");
    })
    .unwrap();
    let says: Vec<chat::Input> = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { .. })).collect();
    assert!(matches!(says.as_slice(), [chat::Input::Say { text, files }] if text == "fix the build" && files.is_empty()), "Try again said the message once more: {says:?}");
}

#[gpui_kit::test]
fn continue_on_the_last_stopped_line_still_tells_the_agent_to_go_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped());
    cx.update_window(handle, |_, window, cx| {
        the_line(window, cx);
        forget_told();
        click_on(window, cx, "chat-stopped-continue");
    })
    .unwrap();
    let says: Vec<chat::Input> = said_so().into_iter().filter(|input| matches!(input, chat::Input::Say { .. })).collect();
    assert!(
        matches!(says.as_slice(), [chat::Input::Say { text, files }] if text.starts_with("Continue where you stopped.") && text.contains("still running") && files.is_empty()),
        "Continue told the agent to go on, and to check before it repeats (b2412): {says:?}"
    );
}
