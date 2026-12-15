//! The doors to the id of a request (b3381), as the window has them. The card of a failed turn has `Copy request ID` where the service gave an id, and the press copies the id with
//! what goes with it (`chat_msgs::failure_copy`); the menu of a message of that turn has a line for it too; where the service gave no id the menu says so in a line that cannot be
//! pressed, and the card has `Copy details` in the place of the button of the id. (What is copied, and which turns have which line, is `chat_msgs::request_line_tests`.)

use super::*;
use crate::chat::{Event, How};

const WITH_ID: &str = "it failed: 503 Service Unavailable (request_id: req_019abcdef01)";
const NO_ID: &str = "it failed: 503 Service Unavailable";
const BEFORE: &str = "before";

fn thread(failure: &str) -> Vec<Event> {
    vec![
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I changed the file.".into(), fresh: true },
        Event::Done { how: How::Failed, words: failure.into(), secs: 1 },
    ]
}

fn clipboard(cx: &mut App) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn menu_lines(boxes: &Boxes) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("msg-menu-")).cloned().collect()
}

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The window at the width of a Thread, drawn.
fn drawn(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(860.0), px(900.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn where_the_service_gave_an_id_the_card_and_the_menu_copy_it_with_what_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(WITH_ID));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        assert!(boxes.contains_key("chat-error-copy-request-id"), "the card has its button: {:?}", boxes.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(BEFORE.to_string()));
        click_on(window, cx, "chat-error-copy-request-id");
        let from_card = clipboard(cx).expect("the press copied something");
        assert!(from_card.lines().next().is_some_and(|first| first.contains("req_019abcdef01")), "the id is the first line: {from_card}");
        assert!(from_card.lines().count() > 1 && from_card.contains("503 Service Unavailable"), "and what goes with it follows: {from_card}");

        // The menu of the answer of that turn has the line, and the press on it copies the same.
        view.update(cx, |view, cx| view.open_msg_menu(1, gpui_kit::point(px(80.0), px(80.0)), window, cx));
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        let line = "msg-menu-copy-request-id-1";
        assert!(boxes.contains_key(line), "the menu has the line: {:?}", menu_lines(&boxes));
        assert!(!boxes.contains_key("msg-menu-no-request-id-1"), "and not the one that says there is none: {:?}", menu_lines(&boxes));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(BEFORE.to_string()));
        click_named(window, cx, line);
        let from_menu = clipboard(cx).expect("the line copied something");
        assert_eq!(from_menu.lines().next(), from_card.lines().next(), "the id is the same");
        assert_eq!(from_menu.lines().count(), from_card.lines().count(), "with the same things after it");
        assert!(view.read(cx).msg_menu.is_none(), "the line shut the menu");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_the_service_gave_none_the_menu_says_so_and_has_nothing_to_press_and_the_card_has_copy_details_in_the_place_of_the_id(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(NO_ID));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        // Mended to the new fact: a failure that gave no id has `Copy details` as the quiet word of its foot (`failure_ways`), so the card has a button to copy with, and the one of the id is still not there.
        assert!(!boxes.contains_key("chat-error-copy-request-id"), "no id, no button of the id on the card: {:?}", boxes.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-error-copy-details"), "and `Copy details` is there: {:?}", boxes.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
        view.update(cx, |view, cx| view.open_msg_menu(1, gpui_kit::point(px(80.0), px(80.0)), window, cx));
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("msg-menu-no-request-id-1"), "the menu says that there is none: {:?}", menu_lines(&boxes));
        assert!(!boxes.contains_key("msg-menu-copy-request-id-1"), "and has no line that copies: {:?}", menu_lines(&boxes));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(BEFORE.to_string()));
        click_named(window, cx, "msg-menu-no-request-id-1");
        assert_eq!(clipboard(cx).as_deref(), Some(BEFORE), "a press on it copies nothing");
    })
    .unwrap();
}

/// The buttons of the card that are not where they were, one line each: a name of the card that stands in one frame and not in the other is one of them. The layout rounds to half a point and the probe to a whole one.
fn card_moved(before: &Boxes, after: &Boxes) -> Vec<String> {
    let names: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).filter(|name| name.starts_with("chat-error-")).collect();
    names
        .into_iter()
        .filter_map(|name| match (before.get(name), after.get(name)) {
            (Some(was), Some(now)) if [was.0 - now.0, was.1 - now.1, was.2 - now.2, was.3 - now.3].iter().all(|gap| gap.abs() <= 1.5) => None,
            (was, now) => Some(format!("{name} was {was:?} and is {now:?}")),
        })
        .collect()
}

/// A button that copies is pressed on the card of a failed turn: it says so for a moment, in the box it had, and goes back when the time is up. What is read is the state of the sign (`ChatView::copied`, the row and
/// the time) and where each button of the card was drawn, by its name; no word, size, colour or gap is pinned.
fn the_copy_says_copied_for_a_moment(cx: &mut TestAppContext, failure: &str, name: &str) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread(failure));
    let row = cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))).expect("the failed turn has its foot"));
    let (before, said) = cx
        .update_window(handle, |_, window, cx| {
            let before = drawn(window, cx);
            assert!(before.contains_key(name), "the card has its button: {:?}", before.keys().filter(|name| name.starts_with("chat-error")).collect::<Vec<_>>());
            assert!(view.read(cx).copied.is_none(), "nothing was copied yet");
            click_on(window, cx, name);
            assert!(clipboard(cx).is_some_and(|text| text.contains("503 Service Unavailable")), "the press copied");
            assert_eq!(view.read(cx).copied.map(|(at, _)| at), Some(row), "and says so for the row of the card");
            (before, drawn(window, cx))
        })
        .unwrap();
    let moved = card_moved(&before, &said);
    assert!(moved.is_empty(), "no button of the card moves when the copy says Copied:\n{}", moved.join("\n"));
    // Its time goes by on the window's own clock and on the executor's: the sign is taken down, and the card is as it was. The window's clock goes first: the task that takes the sign down wakes inside the executor's
    // `advance_clock`, as its timer is up, and reads the window's clock then (`copy_failure`); a window's clock that moved after it would be read before its time.
    let time = crate::chat_ui::cards::COPIED;
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
    let after = cx
        .update_window(handle, |_, window, cx| {
            assert!(view.read(cx).copied.is_none(), "when its time is up the sign is taken down");
            drawn(window, cx)
        })
        .unwrap();
    let moved = card_moved(&before, &after);
    assert!(moved.is_empty(), "and the card is as it was:\n{}", moved.join("\n"));
}

#[gpui_kit::test]
fn copy_request_id_on_the_card_says_copied_for_a_moment_and_nothing_of_the_card_moves(cx: &mut TestAppContext) {
    the_copy_says_copied_for_a_moment(cx, WITH_ID, "chat-error-copy-request-id");
}

#[gpui_kit::test]
fn copy_details_on_the_card_says_copied_for_a_moment_and_nothing_of_the_card_moves(cx: &mut TestAppContext) {
    the_copy_says_copied_for_a_moment(cx, NO_ID, "chat-error-copy-details");
}
