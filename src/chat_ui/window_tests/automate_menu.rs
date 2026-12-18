//! `Make an automation…` in the menu of a message: the line is on what the person typed and on nothing that someone else wrote (an answer of the agent, the prompt that another agent sent), and a
//! press on it tells the window the words of that one message and does nothing else (`ChatEvent::Automate`: the settings open on the form of a new Automation, which saves nothing). No agent runs:
//! the Thread is told by hand.

use super::*;
use crate::chat::How;

const TYPED: &str = "Every weekday at 9am summarize the open PRs";

/// The person's message (item 0), the answer (1) and the line that ends the turn (2), then the prompt that another agent sent (3), the answer to it (4) and the line that ends that turn (5).
fn two_turns() -> Vec<Event> {
    vec![
        Event::User { text: TYPED.into(), queued: false, files: Vec::new() },
        Event::Said { text: "There are three open PRs.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: crate::control::tagged("Delete the old branches every night", Some(7), Some("builder")), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The menu of the message `ix`, open over the Thread, and the boxes that are drawn with it.
fn menu_of(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, ix: usize) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    view.update(cx, |view, cx| view.open_msg_menu(ix, gpui_kit::point(px(80.0), px(80.0)), window, cx));
    window.render_frame(cx);
    assert!(view.read(cx).msg_menu.is_some(), "the menu of the message {ix} is open");
    frames_of(window, cx)
}

#[gpui_kit::test]
fn only_the_message_a_person_typed_has_the_line_that_makes_an_automation_and_a_press_hands_the_window_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns());
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Automate(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach()
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(800.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let menu_lines = |boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>| boxes.keys().filter(|name| name.starts_with("msg-menu-")).cloned().collect::<Vec<_>>();
        // What an agent said, and the prompt that another agent sent, are words that someone else wrote: neither can be the start of a standing order.
        for other in [1, 3] {
            let boxes = menu_of(window, cx, &view, other);
            assert!(!boxes.contains_key(&format!("msg-menu-automate-{other}")), "message {other} has no such line: {:?}", menu_lines(&boxes));
            view.update(cx, |view, cx| view.close_msg_menu(window, cx));
        }
        assert!(heard.borrow().is_empty());
        // The person's own message has it, and a press tells the window its words as they were typed, once.
        let boxes = menu_of(window, cx, &view, 0);
        assert!(boxes.contains_key("msg-menu-automate-0"), "his message has the line: {:?}", menu_lines(&boxes));
        assert!(boxes.contains_key("msg-menu-copy-0"), "and keeps the lines it had: {:?}", menu_lines(&boxes));
        click_named(window, cx, "msg-menu-automate-0");
        assert!(view.read(cx).msg_menu.is_none(), "the pick shuts the menu");
    })
    .unwrap();
    assert_eq!(*heard.borrow(), [TYPED.to_string()], "the words of that message, once, and nothing else was asked of the window");
}
