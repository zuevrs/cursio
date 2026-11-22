//! `New Thread` on the card of a Thread that is too long (b3401). The messages are longer than the model takes, so the same would be refused again and the button was an
//! empty Thread: the person had to tell the agent again what the work was. Now the press is `New Thread with summary`: the agent is started again in this pane's place as a NEW
//! session, with the summary of the Thread in its field, not sent (`ChatEvent::CarryOn`, the way `Switch account` goes). The window's side of it is
//! `workspace::carry_summary_tests`.

use super::*;
use crate::chat::{Event, How};

const TOO_LONG: &str = "it failed: prompt is too long: 215000 tokens > 200000 maximum";

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn drawn(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn new_thread_on_a_thread_that_is_too_long_asks_for_a_new_session_with_the_summary_and_says_nothing(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I changed `src/lib.rs`.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::User { text: "Now read every log".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: TOO_LONG.into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let carried = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let empty = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let (listening, blank) = (carried.clone(), empty.clone());
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::CarryOn(text) => listening.borrow_mut().push(text.clone()),
            ChatEvent::NewChat => blank.set(blank.get() + 1),
            _ => {}
        })
        .detach()
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 860.0);
        assert!(boxes.contains_key("chat-error-new-thread"), "the card of a Thread that is too long has the button: {:?}", boxes.keys().collect::<Vec<_>>());
        forget_told();
        click_on(window, cx, "chat-error-new-thread");
    })
    .unwrap();
    let carried = carried.borrow();
    assert_eq!(empty.get(), 0, "no empty Thread is asked for");
    assert_eq!(carried.len(), 1, "the window is asked once to start the agent again: {carried:?}");
    let summary = &carried[0];
    assert!(summary.starts_with("This is a summary of an earlier session with"), "{summary}");
    assert!(summary.contains("> Fix the build"), "what was asked first: {summary}");
    assert!(summary.contains("> Now read every log"), "what was asked when the Thread was too long: {summary}");
    assert!(summary.contains("I changed `src/lib.rs`."), "what the agent said: {summary}");
    assert!(!summary.contains("too long") && !summary.contains("The last error"), "the refusal is the old Thread's, not the new one's: {summary}");
    assert!(said_so().is_empty(), "nothing is said to the agent, neither the failed turn nor the summary: {:?}", said_so());
}
