//! The small hands of the Thread, through the real input path of a window of GPUI's test context (`t2` and `t3` of
//! `build98_g2_threads_small_hands`): the right button on a link and on a picture of what an agent wrote, the menus they open and what their
//! lines do, and a double click on a picture. No agent runs: the Thread is told by hand, the clock is the window's motion clock and the files
//! are of this run's own.

use super::message_time::{Boxes, at, boxes, live_thread_saying, middle, pass, settle};
use super::*;
use gpui_kit::MouseButton;

/// A press of a mouse button at a point of the window, by the real input path: the pointer comes there first, as a hand's does, and the
/// frames after it are drawn.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, button: MouseButton, count: usize) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(x), px(y));
        let moved = gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        let down = gpui_kit::MouseDownEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: count, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: count };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    settle(cx, handle);
}

/// A press on the middle of what is drawn under `name`.
fn press_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, button: MouseButton, count: usize) {
    let found = boxes(cx, handle);
    let (x, y) = middle(at(&found, name));
    press(cx, handle, x, y, button, count);
}

/// The names of what is drawn that begin with `start`.
fn named(found: &Boxes, start: &str) -> Vec<String> {
    found.keys().filter(|name| name.starts_with(start)).cloned().collect()
}

/// The answer of the Thread as the first line of its first block is: a place that is on the words of a line that is all one link.
fn on_first_line(found: &Boxes) -> (f32, f32) {
    let answer = at(found, "chat-said-1");
    (answer.0 + 40.0, answer.1 + 12.0)
}

/// What is on the clipboard as text.
fn clipboard_text(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

// ---- t2: the menu of a link --------------------------------------------------------------------------------------------------------

const DOCS: &str = "https://example.com/docs";

#[gpui_kit::test]
fn the_right_button_on_a_link_opens_its_menu_and_open_and_copy_do_what_they_say(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &format!("[Read the whole documentation of the project here]({DOCS})"));
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-link-menu-open") && found.contains_key("chat-link-menu-copy"), "both lines are drawn: {:?}", named(&found, "chat-link-menu"));
    assert!(named(&found, "msg-menu-").is_empty(), "the answer's own menu does not open over the link's: {:?}", named(&found, "msg-menu-"));
    // Copy link: the address is on the clipboard, and the menu is gone.
    let (copy_x, copy_y) = middle(at(&found, "chat-link-menu-copy"));
    press(cx, handle, copy_x, copy_y, MouseButton::Left, 1);
    assert_eq!(clipboard_text(cx).as_deref(), Some(DOCS));
    assert!(named(&boxes(cx, handle), "chat-link-menu").is_empty(), "a line puts the menu away");
    // Open link: what a click on it does.
    press(cx, handle, x, y, MouseButton::Right, 1);
    let (open_x, open_y) = middle(at(&boxes(cx, handle), "chat-link-menu-open"));
    press(cx, handle, open_x, open_y, MouseButton::Left, 1);
    assert_eq!(cx.opened_url().as_deref(), Some(DOCS));
    assert!(named(&boxes(cx, handle), "chat-link-menu").is_empty());
}

#[gpui_kit::test]
fn a_click_on_a_link_asks_first_and_open_link_opens_it_and_no_menu_comes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &format!("[Read the whole documentation of the project here]({DOCS})"));
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Left, 1);
    // Mended to the new fact (b3266): a click on a link of another computer asks first (`link_ask`), and `Open Link` is what opens it, where the setting says.
    assert_eq!(cx.opened_url(), None, "a click asks before it opens");
    let (open_x, open_y) = middle(at(&boxes(cx, handle), "chat-link-ask-open"));
    press(cx, handle, open_x, open_y, MouseButton::Left, 1);
    assert_eq!(cx.opened_url().as_deref(), Some(DOCS), "and Open Link opens it");
    assert!(named(&boxes(cx, handle), "chat-link-menu").is_empty(), "and no menu comes");
}

#[gpui_kit::test]
fn a_link_that_a_click_does_not_open_has_the_copy_line_only(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "[Run it now with the shortcuts app](shortcuts://run-shortcut?name=x)");
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-link-menu-copy"), "it can be copied: {:?}", named(&found, "chat-link-menu"));
    assert!(!found.contains_key("chat-link-menu-open"), "and is never offered to the system");
    // Escape puts the menu away, and a click on the link does nothing, as it did.
    key(cx, handle, "escape");
    assert!(named(&boxes(cx, handle), "chat-link-menu").is_empty(), "Escape puts the menu away");
    press(cx, handle, x, y, MouseButton::Left, 1);
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn the_right_button_on_an_address_in_a_code_span_opens_the_answers_menu_and_not_a_link_menu(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &format!("Run `{DOCS}/a/long/way/to/a/page` now, and say what it printed."));
    let answer = at(&boxes(cx, handle), "chat-said-1");
    press(cx, handle, answer.0 + 110.0, answer.1 + 12.0, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(named(&found, "chat-link-menu").is_empty(), "a span of code is no link: {:?}", named(&found, "chat-link-menu"));
    assert!(!named(&found, "msg-menu-").is_empty(), "the menu of the answer opens, as it did: {:?}", found.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_right_button_on_words_that_are_no_link_still_opens_the_answers_menu_where_it_is_let_go(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, "It is fixed, and the tests pass. Nothing here is a link at all, not even one.");
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(!named(&found, "msg-menu-").is_empty(), "the answer's menu opens: {:?}", found.keys().collect::<Vec<_>>());
    assert!(named(&found, "chat-link-menu").is_empty());
}

#[gpui_kit::test]
fn a_link_made_of_a_family_of_emoji_a_flag_accents_and_right_to_left_words_has_its_menu_and_copies_the_whole_address(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let words = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} \u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{1F1F7}\u{1F1FA} cafe\u{301} and a long line after it";
    let url = "https://example.com/%D7%A9%D7%9C%D7%95%D7%9D?family=%F0%9F%91%A8";
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &format!("[{words}]({url})"));
    let (x, y) = on_first_line(&boxes(cx, handle));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-link-menu-copy"), "the menu opens: {:?}", found.keys().collect::<Vec<_>>());
    press_on(cx, handle, "chat-link-menu-copy", MouseButton::Left, 1);
    assert_eq!(clipboard_text(cx).as_deref(), Some(url), "the address is copied whole, as it was written");
}

// ---- t3: the menu of a picture ------------------------------------------------------------------------------------------------------

/// A real PNG of this size, in a folder of this run's own.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let dir = crate::testkit::scratch::dir("small-hands");
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// An answer with the picture on a line of its own, between two paragraphs, as an agent writes it.
fn picture_words(path: &Path, alt: &str) -> String {
    format!("The page:\n\n![{alt}]({})\n\nThat is all.", crate::testkit::file_address(path))
}

fn clipboard_image(cx: &mut TestAppContext) -> Option<gpui_kit::Image> {
    cx.update(|cx| {
        cx.read_from_clipboard().and_then(|item| {
            item.entries().iter().find_map(|entry| match entry {
                gpui_kit::ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
        })
    })
}

#[gpui_kit::test]
fn the_right_button_on_a_picture_of_an_answer_opens_the_menu_of_the_picture_and_copy_puts_the_picture_on_the_clipboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = picture_file("login.png", 240, 150);
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &picture_words(&path, "the login page"));
    let name = "chat-said-picture-the-login-page";
    assert!(boxes(cx, handle).contains_key(name), "the picture is drawn: {:?}", boxes(cx, handle).keys().collect::<Vec<_>>());
    press_on(cx, handle, name, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    for line in ["copy", "save", "open"] {
        assert!(found.contains_key(&format!("chat-picture-menu-{line}")), "the line {line} is drawn: {:?}", named(&found, "chat-picture-menu"));
    }
    assert!(named(&found, "msg-menu-").is_empty(), "the answer's own menu does not open over the picture's");
    press_on(cx, handle, "chat-picture-menu-copy", MouseButton::Left, 1);
    cx.run_until_parked();
    let image = clipboard_image(cx).expect("a picture is on the clipboard");
    assert_eq!(image.bytes, std::fs::read(&path).unwrap(), "the picture as it came, in its own kind: nothing is decoded and drawn again");
    assert!(named(&boxes(cx, handle), "chat-picture-menu").is_empty(), "a line puts the menu away");
}

#[gpui_kit::test]
fn save_image_as_asks_where_and_writes_the_picture_there_and_the_thread_says_so(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = picture_file("shot.png", 120, 80);
    let target = crate::testkit::scratch::dir("small-hands-saved").join("kept.png");
    let (_guard, handle, terminal, _view) = live_thread_saying(cx, &picture_words(&path, "a shot"));
    press_on(cx, handle, "chat-said-picture-a-shot", MouseButton::Right, 1);
    press_on(cx, handle, "chat-picture-menu-save", MouseButton::Left, 1);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog is asked");
    let wanted = target.clone();
    cx.simulate_new_path_selection(move |_| Some(wanted));
    cx.run_until_parked();
    assert_eq!(std::fs::read(&target).unwrap(), std::fs::read(&path).unwrap(), "the file is the picture");
    let notes: Vec<String> = cx.update(|cx| {
        terminal.read(cx).chat().map(|log| log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()).unwrap_or_default()
    });
    assert!(notes.iter().any(|note| note.starts_with("Saved ") && note.contains("kept.png")), "the Thread says where it went: {notes:?}");
}

#[gpui_kit::test]
fn a_picture_that_is_only_bytes_has_copy_and_save_and_no_open_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let png = std::fs::read(picture_file("inline.png", 64, 40)).unwrap();
    let words = format!("![inline](data:image/png;base64,{})", crate::mcp::base64(&png));
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &words);
    press_on(cx, handle, "chat-said-picture-inline", MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(found.contains_key("chat-picture-menu-copy") && found.contains_key("chat-picture-menu-save"), "{:?}", named(&found, "chat-picture-menu"));
    assert!(!found.contains_key("chat-picture-menu-open"), "there is no file of its own to open");
    press_on(cx, handle, "chat-picture-menu-copy", MouseButton::Left, 1);
    cx.run_until_parked();
    assert_eq!(clipboard_image(cx).expect("a picture is on the clipboard").bytes, png);
}

#[gpui_kit::test]
fn a_picture_that_could_not_be_loaded_has_no_menu_of_its_own_and_the_answers_menu_opens_as_before(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dir = crate::testkit::scratch::dir("small-hands-broken");
    let broken = dir.join("broken.png");
    std::fs::write(&broken, b"these words are no picture at all, whatever the name says").unwrap();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, &picture_words(&broken, "broken one"));
    // The picture is read away from the window, and the words that stand in its place come with a later frame.
    for _ in 0..4 {
        cx.run_until_parked();
        pass(cx, handle, &view, 100);
    }
    let found = boxes(cx, handle);
    let drawn = named(&found, "chat-said-picture-broken-one");
    assert!(!drawn.is_empty(), "something stands where it was: {:?}", found.keys().collect::<Vec<_>>());
    let (x, y) = middle(at(&found, &drawn[0]));
    press(cx, handle, x, y, MouseButton::Right, 1);
    let found = boxes(cx, handle);
    assert!(named(&found, "chat-picture-menu").is_empty(), "a picture that is not one has nothing to copy or keep: {:?}", named(&found, "chat-picture-menu"));
}

#[gpui_kit::test]
fn the_open_line_of_a_picture_that_is_a_file_hands_it_to_the_system_by_the_one_door_and_nothing_else(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = picture_file("open-me.png", 100, 60);
    let (_guard, handle, _terminal, _view) = live_thread_saying(cx, &picture_words(&path, "open me"));
    press_on(cx, handle, "chat-said-picture-open-me", MouseButton::Right, 1);
    press_on(cx, handle, "chat-picture-menu-open", MouseButton::Left, 1);
    let asked = crate::files::opened();
    assert!(asked.iter().any(|arguments| arguments.ends_with(&path.display().to_string())), "the file went to `files::open`: {asked:?}");
}

#[gpui_kit::test]
fn a_double_click_on_a_picture_of_an_answer_asks_the_window_to_look_at_it_and_one_click_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = picture_file("wide.png", 300, 120);
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, &picture_words(&path, "the wide one"));
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<PathBuf>::new()));
    let heard = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ViewPicture(picture) = event
                && let crate::chat_ui::picture_menu::Of::File(path) = &picture.of
            {
                heard.borrow_mut().push(path.clone());
            }
        })
    });
    press_on(cx, handle, "chat-said-picture-the-wide-one", MouseButton::Left, 1);
    assert!(asked.borrow().is_empty(), "one click is not a look");
    press_on(cx, handle, "chat-said-picture-the-wide-one", MouseButton::Left, 2);
    assert_eq!(asked.borrow().as_slice(), [path], "the double click asks for the picture's file");
}
