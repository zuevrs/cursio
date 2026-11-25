//! The card of the windows that the agent looks at, in a window (his A1105): what a Thread hands it of the conversation as the conversation is told, and what it draws of it. A stand-in session; no
//! agent runs and the screen is never looked at: the pictures are files that a test writes, the ones that a call of computer use would have brought. The model alone is `tests::computer_card`.

use super::failed_command_press::press;
use super::live_line::{drawn, hear};
use super::*;
use crate::acp::Detail;
use crate::chat::{Event, How};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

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

/// The files of the pictures that the Thread asks the window to look at, as the window's one viewer is asked for them.
fn looks(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<PathBuf>>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ViewPicture(picture) = event
                && let crate::chat_ui::picture_menu::Of::File(path) = &picture.of
            {
                heard.borrow_mut().push(path.clone());
            }
        })
    });
    (asked, listening)
}

/// A press at a place of the window, the pointer brought there first, through the window's real input path.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The files that the frames of the card hold, the one in front first.
fn files(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<PathBuf> {
    cx.update(|cx| view.read(cx).computer_card.frames().iter().map(|frame| frame.picture.clone()).collect())
}

/// The keyboard put on a stop of the Thread by its name, as Tab would leave it there, and a frame drawn.
fn keyboard_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle(name, cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_press_on_a_frame_asks_the_window_to_look_at_the_picture_it_holds_and_changes_nothing_else(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("press-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("press-b", 640, 400)]));
    let boxes = wide(cx, handle, &view);
    let (asked, _listening) = looks(cx, &view);
    let held = files(cx, &view);
    press(cx, handle, "computer-card-frame-0");
    assert_eq!(asked.borrow().as_slice(), [held[0].clone()], "a press on the front frame asks for the file of its picture, the one that the row of its call shows");
    // The middle of the older frame is under the front one: its words, which stand above the front frame's top, are where a hand presses it.
    let older = boxes["computer-card-frame-1"];
    press_at(cx, handle, older.0 + 40.0, older.1 + 8.0);
    assert_eq!(asked.borrow().as_slice(), [held[0].clone(), held[1].clone()], "and a press on the older one for its own");
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "a press only looks: both frames and the card stand as they did");
    assert_eq!(frames(cx, &view), ["w:13", "w:12"]);
}

#[gpui_kit::test]
fn the_close_button_hides_the_card_and_only_a_picture_that_is_new_brings_it_back_with_that_picture_alone(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("close-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("close-b", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4);
    let (asked, _listening) = looks(cx, &view);
    press(cx, handle, "computer-card-close");
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "the close button hides the card: {:?}", cards(&boxes));
    assert!(asked.borrow().is_empty(), "and it is no press on a frame: the viewer was not asked for anything");
    // The conversation is told again with nothing new in it: the pictures that were taken in are no new picture, and the card stays away.
    hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs: 3 }]);
    assert!(cards(&wide(cx, handle, &view)).is_empty(), "nothing new, nothing back");
    hear(cx, handle, &terminal, &view, call("c", SHOT, "window: 14", &[picture("close-c", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)), ["computer-card", "computer-card-close", "computer-card-frame-0"], "a new picture brings the card back with that picture alone");
    assert_eq!(frames(cx, &view), ["w:14"]);
}

#[gpui_kit::test]
fn tab_reaches_the_frames_and_the_close_button_and_enter_presses_a_frame_as_a_click_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    cx.update(crate::app::bind_keys);
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("keys-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("keys-b", 640, 400)]));
    wide(cx, handle, &view);
    // The keyboard is in the field and Tab walks the stops of the Thread, the card's among them.
    keyboard_on(cx, handle, &view, "computer-card-close");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..80 {
        cx.simulate_keystrokes(handle, "tab");
        cx.run_until_parked();
        let here = cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).expect("the window is open");
        if let Some(name) = here.filter(|name| name.starts_with("computer-card")) {
            if !seen.contains(&name) {
                seen.push(name);
            }
        }
    }
    seen.sort();
    assert_eq!(seen, ["computer-card-close", "computer-card-frame-0", "computer-card-frame-1"], "Tab came to each frame and to the close button");
    // Enter on a frame is a press on it.
    let (asked, _listening) = looks(cx, &view);
    let held = files(cx, &view);
    keyboard_on(cx, handle, &view, "computer-card-frame-1");
    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(asked.borrow().as_slice(), [held[1].clone()], "Enter on the older frame asks for its picture");
}

#[gpui_kit::test]
fn escape_in_the_card_closes_it_and_gives_the_keyboard_back_to_the_field_and_escape_in_the_field_is_not_the_cards(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    cx.update(crate::app::bind_keys);
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("escape-a", 640, 400)]));
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("escape-b", 640, 400)]));
    wide(cx, handle, &view);
    for stop in ["computer-card-frame-1", "computer-card-close"] {
        keyboard_on(cx, handle, &view, stop);
        assert!(cx.update_window(handle, |_, window, cx| view.read(cx).computer_card_has_the_keyboard(window, cx)).expect("the window is open"), "{stop} has the keyboard");
        cx.update_window(handle, |_, window, cx| {
            window.press("escape", cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        assert!(frames(cx, &view).is_empty(), "Escape with the keyboard on {stop} closes the card");
        let (card_stop, field) = cx.update_window(handle, |_, window, cx| (view.read(cx).computer_card_has_the_keyboard(window, cx), view.read(cx).focus.is_focused(window))).expect("the window is open");
        assert!(!card_stop && field, "and the keyboard is back in the field, and not on a stop that is gone ({stop})");
        hear(cx, handle, &terminal, &view, call(if stop.ends_with("close") { "d" } else { "c" }, SHOT, "window: 14", &[picture("escape-c", 640, 400)]));
        hear(cx, handle, &terminal, &view, call(if stop.ends_with("close") { "f" } else { "e" }, SHOT, "window: 15", &[picture("escape-d", 640, 400)]));
        assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "the next pictures bring the card back");
    }
    // With the keyboard in the field Escape is not the card's: it leaves the card as it is.
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(frames(cx, &view).len(), 2, "Escape in the field leaves the card as it is");
}

#[gpui_kit::test]
fn the_keyboard_on_a_frame_goes_back_to_the_field_when_the_card_stands_no_more(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("lost-a", 640, 400)]));
    wide(cx, handle, &view);
    keyboard_on(cx, handle, &view, "computer-card-frame-0");
    // The pane is narrowed under the width that has room for the card: the stop is not drawn, and the keyboard on it would reach nothing.
    drawn(cx, handle, &view, 380.0, 900.0);
    cx.run_until_parked();
    let (card_stop, field) = cx.update_window(handle, |_, window, cx| (view.read(cx).computer_card_has_the_keyboard(window, cx), view.read(cx).focus.is_focused(window))).expect("the window is open");
    assert!(!card_stop && field, "the keyboard is in the field again: on the card {card_stop}, in the field {field}");
}

#[gpui_kit::test]
fn a_frame_goes_when_half_a_minute_passes_without_a_new_picture_of_its_window_and_a_new_picture_keeps_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("age-a", 640, 400)]));
    super::live_line::pass(20_000);
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("age-b", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "two windows looked at inside half a minute are two frames");
    // Eleven seconds on, the first window has had nothing new for thirty-one and the second for eleven: the first goes by itself, with nothing told.
    super::live_line::pass(11_000);
    let boxes = wide(cx, handle, &view);
    assert_eq!(cards(&boxes), ["computer-card", "computer-card-close", "computer-card-frame-0"], "the window that was not looked at for half a minute is gone and the other stays: {:?}", cards(&boxes));
    // A new picture of the window that stays starts its half minute again.
    hear(cx, handle, &terminal, &view, call("c", SHOT, "window: 13", &[picture("age-c", 640, 400)]));
    super::live_line::pass(20_000);
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 3, "a window that was looked at again keeps its frame");
    super::live_line::pass(11_000);
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "and the card goes with its last frame: {:?}", cards(&boxes));
}

#[gpui_kit::test]
fn the_switch_of_the_settings_leaves_the_card_out_and_brings_it_back_with_what_was_looked_at_meanwhile(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("switch-a", 640, 400)]));
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 3, "the card is there while the switch is on, as it is until the file says it is not");
    keyboard_on(cx, handle, &view, "computer-card-frame-0");
    cx.update(|cx| view.update(cx, |view, cx| view.set_computer_card(false, cx)));
    let boxes = wide(cx, handle, &view);
    assert!(boxes.contains_key("chat-transcript") && cards(&boxes).is_empty(), "off leaves the card out: {:?}", cards(&boxes));
    cx.run_until_parked();
    let (card_stop, field) = cx.update_window(handle, |_, window, cx| (view.read(cx).computer_card_has_the_keyboard(window, cx), view.read(cx).focus.is_focused(window))).expect("the window is open");
    assert!(!card_stop && field, "the keyboard that was on the card is in the field again: on the card {card_stop}, in the field {field}");
    // The pictures that the agent's calls bring are still taken in, so that the card that is switched on again shows the windows of the last half minute.
    hear(cx, handle, &terminal, &view, call("b", SHOT, "window: 13", &[picture("switch-b", 640, 400)]));
    assert!(cards(&wide(cx, handle, &view)).is_empty(), "a picture that comes while the switch is off brings no card");
    cx.update(|cx| view.update(cx, |view, cx| view.set_computer_card(true, cx)));
    assert_eq!(cards(&wide(cx, handle, &view)).len(), 4, "on again, the card stands with both windows");
    assert_eq!(frames(cx, &view), ["w:13", "w:12"]);
}

#[gpui_kit::test]
fn a_thread_made_under_a_file_that_leaves_the_card_out_draws_none_and_one_made_under_a_file_that_says_nothing_draws_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (file, wanted) in [("", 3), ("computer_card = true", 3), ("computer_card = false", 0)] {
        let config = crate::config::Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
        let (_guard, handle, terminal, view) = with_test_config(config, || chat_window(cx, true, at_work()));
        hear(cx, handle, &terminal, &view, call("a", SHOT, "window: 12", &[picture("made-a", 640, 400)]));
        let boxes = wide(cx, handle, &view);
        assert!(boxes.contains_key("chat-transcript"), "{file:?}: the Thread is drawn");
        assert_eq!(cards(&boxes).len(), wanted, "{file:?}: {:?}", cards(&boxes));
    }
}

#[gpui_kit::test]
fn the_card_hangs_from_the_foot_of_the_message_that_sticks_to_the_top_and_covers_neither_it_nor_the_arrow_on_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work());
    // Three calls that each bring a picture, in a window that is shorter than they are together: the list follows the end, so the message that is being answered has gone out of sight and sticks.
    for (id, window) in [("a", 12), ("b", 13), ("c", 14)] {
        hear(cx, handle, &terminal, &view, call(id, SHOT, &format!("window: {window}"), &[picture(&format!("stand-{id}"), 640, 400)]));
    }
    drawn(cx, handle, &view, 860.0, 520.0);
    let boxes = drawn(cx, handle, &view, 860.0, 520.0);
    let (Some(message), Some(arrow), Some(card)) = (boxes.get("chat-sticky-prompt").copied(), boxes.get("chat-sticky-revert").copied(), boxes.get("computer-card").copied()) else {
        panic!("the message sticks at the top and the card is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-") || name.starts_with("computer-")).take(24).collect::<Vec<_>>());
    };
    assert!(card.1 >= message.1 + message.3 - 0.5, "the card hangs under the message that sticks and does not cover it: {card:?} under {message:?}");
    assert!(card.1 >= arrow.1 + arrow.3 - 0.5, "and not the arrow on it: {card:?} under {arrow:?}");
    assert!(card.0 + card.2 <= message.0 + message.2 + 0.5, "at the right of the column, as it is where nothing sticks: {card:?} in {message:?}");
}
