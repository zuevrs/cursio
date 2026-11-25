//! The card of the windows that the agent looks at, in a window (his A1105): what a Thread hands it of the conversation as the conversation is told, and what it draws of it. A stand-in session; no
//! agent runs and the screen is never looked at: the pictures are files that a test writes, the ones that a call of computer use would have brought. The model alone is `tests::computer_card`.

use super::live_line::{drawn, hear};
use super::*;
use crate::acp::Detail;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

const SHOT: &str = "mcp__cursio__screen_screenshot";

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// The address of a real picture of this size in a folder of this test's own, as the engine writes it into the card of a call.
fn picture(name: &str, width: u32, height: u32) -> String {
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = crate::testkit::scratch::dir("computer-card-window").join(format!("{name}.png"));
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    crate::testkit::file_address(&path)
}

/// A person's message and the turn that begins on it: the Thread is at work, as the card wants it.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "look at the screen".into(), queued: false, files: Vec::new() }, Event::Started]
}

/// A call of `title` given `args` that has begun and has ended with these lines, a picture of each address told.
fn call(id: &str, title: &str, args: &str, pictures: &[String]) -> Vec<Event> {
    let mut details = vec![Detail::Output("the screen is 640x400".into())];
    details.extend(pictures.iter().map(|address| Detail::Output(format!("![image]({address})"))));
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: Some(args.into()) },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// The keys of the frames that the Thread's card holds, the one in front first.
fn frames(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).computer_card.frames().iter().map(|frame| frame.of.key.clone()).collect())
}

/// The names of the card's own boxes that the last frame drew.
fn cards(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("computer-card")).collect()
}

/// The Thread at a width where it has its room, drawn until it settles.
fn wide(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    drawn(cx, handle, view, 860.0, 900.0)
}

#[gpui_kit::test]
fn a_picture_that_a_call_of_computer_use_brings_reaches_the_card_as_the_conversation_is_told(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(frames(cx, &view).is_empty(), "no call, no frame");
    // The Thread is told by its terminal, as an agent's news is, and then reads the conversation as it does when the terminal changes (`hear` says `sync`, which the observer of the terminal
    // calls): nothing here hands the card a picture.
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("feed-a", 64, 40)]));
    assert_eq!(frames(cx, &view), ["w:12"], "the picture of a window the call named is a frame");
    let held = cx.update(|cx| view.read(cx).computer_card.frames().first().map(|frame| frame.picture.clone()));
    assert_eq!(held.and_then(|path| path.file_stem().map(|name| name.to_string_lossy().into_owned())).as_deref(), Some("feed-a"), "and it holds the very file that the row of the call shows");
    // A second window is a second frame, in front of the first.
    hear(cx, handle, &terminal, &view, call("b", SHOT, "app: Notes", &[picture("feed-b", 64, 40)]));
    assert_eq!(frames(cx, &view), ["a:notes", "w:12"]);
}

#[gpui_kit::test]
fn a_call_that_brings_no_picture_or_is_no_computer_use_hands_the_card_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", "mcp__cursio__screen_click", "x: 5, y: 6, window: 12", &[]));
    hear(cx, handle, &terminal, &view, call("b", "mcp__cursio__pane_list", "limit: 3", &[picture("feed-other", 64, 40)]));
    hear(cx, handle, &terminal, &view, call("c", SHOT, "window: 12", &["file:///no/such/folder/gone.png".into()]));
    assert!(frames(cx, &view).is_empty(), "a click that printed words, another tool's picture and a picture whose file is not there make no frame: {:?}", frames(cx, &view));
    // The same Thread does take a picture of a window that a call brought, so the three above were left out and not missed.
    hear(cx, handle, &terminal, &view, call("d", SHOT, "window: 15", &[picture("feed-ok", 64, 40)]));
    assert_eq!(frames(cx, &view), ["w:15"]);
}

#[gpui_kit::test]
fn a_thread_with_no_picture_has_no_card_and_a_call_that_brought_words_only_makes_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript"), "the Thread is drawn: {:?}", boxes.keys().take(8).collect::<Vec<_>>());
    assert!(cards(&boxes).is_empty(), "no call, no card: {:?}", cards(&boxes));
    hear(cx, handle, &terminal, &view, call("a", "mcp__cursio__screen_click", "x: 5, y: 6, window: 12", &[]));
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "a click that printed words only brings no picture and no card: {:?}", cards(&boxes));
}

#[gpui_kit::test]
fn one_picture_is_one_frame_and_a_close_button_in_the_upper_right_of_the_list(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("view-one", 640, 400)]));
    let boxes = wide(cx, handle, &view);
    assert_eq!(cards(&boxes), ["computer-card", "computer-card-close", "computer-card-frame-0"], "one frame and its close button");
    let (list, card, frame, close) = (boxes["chat-transcript"], boxes["computer-card"], boxes["computer-card-frame-0"], boxes["computer-card-close"]);
    assert!(card.0 + card.2 <= list.0 + list.2 + 0.5, "the card is inside the list at its right: {card:?} in {list:?}");
    assert!(card.0 >= list.0 + list.2 / 2.0, "and stands in its right half: {card:?} in {list:?}");
    assert!(card.1 >= list.1 && card.1 < list.1 + list.3 / 3.0, "and in its upper part: {card:?} in {list:?}");
    assert!(frame.0 >= card.0 && frame.0 + frame.2 <= card.0 + card.2 + 0.5, "the frame is in the card: {frame:?} in {card:?}");
    assert!(close.1 < frame.1 && close.0 < frame.0, "the close button hangs at the upper left corner of the frame, out of it: {close:?} and {frame:?}");
}

#[gpui_kit::test]
fn a_second_window_is_a_second_frame_with_the_newest_in_front_lower_and_further_right(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("view-two-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "app: Notes", &[picture("view-two-b", 400, 640)]));
    let boxes = wide(cx, handle, &view);
    assert_eq!(cards(&boxes), ["computer-card", "computer-card-close", "computer-card-frame-0", "computer-card-frame-1"], "two windows, two frames");
    let (card, front, older, close) = (boxes["computer-card"], boxes["computer-card-frame-0"], boxes["computer-card-frame-1"], boxes["computer-card-close"]);
    assert!(front.1 > older.1 && front.0 > older.0, "the window looked at last is in front, lower and further right than the one before it: {front:?} and {older:?}");
    assert!(front.1 + front.3 >= older.1 + older.3 - 0.5, "the front frame ends where the card ends, so the older one does not show under it: {front:?} and {older:?}");
    assert!(older.0 >= card.0 && front.0 + front.2 <= card.0 + card.2 + 0.5, "both frames are in the card: {card:?}");
    assert!(close.1 < older.1 && close.0 < older.0, "and the close button hangs at the corner of the older one: {close:?} and {older:?}");
    let told = cx.update(|cx| view.read(cx).computer_card.frames().iter().map(|frame| frame.of.caption.clone()).collect::<Vec<_>>());
    assert_eq!(told, ["Notes", "Window 12"], "the words over each picture are the app and the window that the call named");
}

#[gpui_kit::test]
fn a_pane_narrower_than_the_threads_room_shows_no_card_and_the_card_is_back_at_its_width(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("view-narrow-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("view-narrow-b", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "at a width that has room the card is there");
    let narrow = drawn(cx, handle, &view, 380.0, 900.0);
    assert!(narrow.contains_key("chat-transcript"), "the narrow Thread is drawn");
    assert!(cards(&narrow).is_empty(), "a pane under the width where the Thread has its room has no card: {:?}", cards(&narrow));
    assert_eq!(frames(cx, &view), ["w:13", "w:12"], "the pictures are kept: the card only does not stand there");
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "and at the wide width the card is back with both frames");
}

#[gpui_kit::test]
fn a_picture_that_cannot_be_read_makes_no_frame_and_the_card_goes_with_the_turn(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    // The file is a picture by its name and its size but holds no picture: the row of the call says it is unavailable, and the card has nothing to draw.
    let path = crate::testkit::scratch::dir("computer-card-window").join("view-broken.png");
    std::fs::write(&path, b"not a picture at all").unwrap();
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[crate::testkit::file_address(&path)]));
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "no frame for a picture that cannot be read: {:?}", cards(&boxes));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("view-turn", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)), ["computer-card", "computer-card-close", "computer-card-frame-0"], "a picture that can be read is a frame");
    hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "the turn is over and so is the card: {:?}", cards(&boxes));
}
