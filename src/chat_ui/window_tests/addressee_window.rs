//! Whom a Thread is with, where it is an assistant's (his A1592): the empty field asks for the assistant by name and a line over the Thread says who it is and where it works. A Thread that is
//! no assistant's has neither. No agent runs: the Thread is told by hand, and what the field says is read from the view after the frames have settled.

use super::composer_axis::drawn_in;
use super::*;
use crate::chat_ui::Addressee;

fn hello() -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]
}

fn ada() -> Addressee {
    Addressee { name: "ada".into(), role: Some("reviews diffs".into()), project: Some("cursio".into()), avatar: crate::mark::GLYPHS[0].1 }
}

/// What the empty field says and whether the line of the addressee was drawn, once the window `width` points wide has been drawn until it settled.
fn seen(cx: &mut TestAppContext, said: Vec<Event>, addressee: Option<Addressee>) -> (String, bool) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    if let Some(one) = addressee {
        cx.update(|cx| view.update(cx, |chat, _| chat.set_addressee_source(std::rc::Rc::new(move |_| Some(one.clone())))));
    }
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        let says = view.read(cx).says.clone();
        (says, crate::probe::drawn_of("chat-addressee").is_some())
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_empty_field_of_an_assistants_thread_asks_for_the_assistant_by_name(cx: &mut TestAppContext) {
    let (says, head) = seen(cx, hello(), Some(ada()));
    assert!(says.contains("ada") && !says.starts_with("Ask anything"), "the field names whom it asks: {says}");
    assert!(head, "and the line over the Thread says whose it is");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_says_what_it_always_said(cx: &mut TestAppContext) {
    let (says, head) = seen(cx, hello(), None);
    assert!(says.starts_with("Ask anything"), "{says}");
    assert!(!head, "and has no line over it");
}

fn an_exchange() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn after_an_exchange_the_field_of_an_assistants_thread_still_asks_for_the_assistant(cx: &mut TestAppContext) {
    let (says, head) = seen(cx, an_exchange(), Some(ada()));
    assert!(says.contains("ada") && !says.contains("follow-up"), "it is one conversation with the assistant, from the first message on: {says}");
    assert!(head, "and the line over the Thread stays while the Thread is open");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_is_a_follow_up_after_an_exchange_as_always(cx: &mut TestAppContext) {
    let (says, head) = seen(cx, an_exchange(), None);
    assert!(says.contains("follow-up") && !says.contains("ada"), "{says}");
    assert!(!head, "and has no line over it");
}
