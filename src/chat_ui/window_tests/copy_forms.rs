//! The menu of an answer has two lines that copy: `Copy`, which puts the words as the window shows them on the clipboard, and `Copy as Markdown`, which puts what the agent wrote there as it
//! wrote it. The copy at the end of a turn that did not end well gives the words too, of every answer of the turn. No agent runs: the Thread is told by hand.

use super::*;
use crate::chat::How;

const WRITTEN: &str = "Run **cargo check**, then `cargo test`.\n\n- one\n- two";
const SHOWN: &str = "Run cargo check, then cargo test.\n\n- one\n- two";

/// One turn that ended well: his message is the item 0 and the answer the item 1.
fn one_turn() -> Vec<Event> {
    vec![
        Event::User { text: "what now?".into(), queued: false, files: Vec::new() },
        Event::Said { text: WRITTEN.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// One turn that was stopped, with two answers in it: his message is the item 0, the answers the items 1 and 2, and the line that ends the turn the item 3.
fn stopped_turn() -> Vec<Event> {
    vec![
        Event::User { text: "what now?".into(), queued: false, files: Vec::new() },
        Event::Said { text: WRITTEN.into(), fresh: true },
        Event::Said { text: "Then **stop**.".into(), fresh: true },
        Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 },
    ]
}

fn clipboard(cx: &mut App) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

/// The menu of the message `ix`, open over the Thread, and the boxes that are drawn with it.
fn menu_of(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, ix: usize) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    view.update(cx, |view, cx| view.open_msg_menu(ix, gpui_kit::point(px(80.0), px(80.0)), window, cx));
    window.render_frame(cx);
    assert!(view.read(cx).msg_menu.is_some(), "the menu of the message {ix} is open");
    frames_of(window, cx)
}

#[gpui_kit::test]
fn the_menu_of_an_answer_copies_the_words_as_shown_and_then_the_markdown_as_it_was_written(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let boxes = menu_of(window, cx, &view, 1);
        let (words, markdown) = (boxes.get("msg-menu-copy-1").copied(), boxes.get("msg-menu-copy-markdown-1").copied());
        let (words, markdown) = (words.expect("the menu has Copy"), markdown.expect("the menu has Copy as Markdown"));
        assert!(markdown.1 > words.1, "the second form is the line under the first: {words:?}, {markdown:?}");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        click_named(window, cx, "msg-menu-copy-markdown-1");
        assert_eq!(clipboard(cx).as_deref(), Some(WRITTEN), "the Markdown, as the agent wrote it");
        assert!(view.read(cx).msg_menu.is_none(), "the pick shuts the menu");

        menu_of(window, cx, &view, 1);
        click_named(window, cx, "msg-menu-copy-1");
        assert_eq!(clipboard(cx).as_deref(), Some(SHOWN), "Copy gives the words as the window shows them, no marks of the Markdown");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_person_typed_has_the_one_line_that_copies_in_its_menu(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let boxes = menu_of(window, cx, &view, 0);
        assert!(boxes.contains_key("msg-menu-copy-0"), "his message has Copy: {:?}", boxes.keys().filter(|name| name.starts_with("msg-menu-")).collect::<Vec<_>>());
        assert!(!boxes.contains_key("msg-menu-copy-markdown-0"), "and no second form: what is typed is plain already");
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_at_the_end_of_a_stopped_turn_puts_the_words_of_every_answer_of_it_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, stopped_turn());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let boxes = frames_of(window, cx);
        let (button, line) = (boxes["chat-copy-2"], boxes["chat-footer-3"]);
        assert!(button.1 >= line.1 - 0.5 && button.1 + button.3 <= line.1 + line.3 + 0.5, "the copy that is pressed is the one in the line that ends the turn: {button:?} in {line:?}");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        click_named(window, cx, "chat-copy-2");
        assert_eq!(clipboard(cx).as_deref(), Some(format!("{SHOWN}\n\nThen stop.").as_str()), "the words as shown of both answers, a blank line between them");
    })
    .unwrap();
}
