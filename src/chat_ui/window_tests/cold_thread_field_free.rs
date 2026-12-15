//! An old Claude Thread has its field free. The question that stood over it when it was gone back to after hours (`Resume` or `Not now`, b2780) is out: what an old Thread says of the cost of its next
//! message it says in two places and asks nothing, the dim clause of the wait while the session loads (`chat_states/cold.rs`) and, once a turn has lived in this window and the cache has run out,
//! the one quiet line (`cache_hint.rs`). This is the window that proves it: the session was last written to two hours ago, as the Sessions list says; while it loads the wait has its clause; when it is
//! loaded the field takes a message and the message goes, and no control of the old card is drawn; and a Thread that lived here and whose cache has run out has the line and still takes a message. A
//! Thread that was gone back to after a restart has no line once it has loaded: nothing here saw a turn, so nobody here knows when the cache was last used (`cache_hint_window.rs` says it). Nothing
//! here pins a word, a size or a colour. No agent runs: the Thread is told by hand, and the age of the session is a closure, as the Sessions list would give it.

use super::message_time::{Boxes, boxes, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use std::rc::Rc;
use std::time::Duration;

const MINUTE: u64 = 60_000;

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready, session: Some("old-1".into()) }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// What the window drew under a name of the question before a cold resume: none of it is drawn any more.
fn old_card_in(found: &Boxes) -> Vec<&String> {
    found.keys().filter(|name| name.starts_with("chat-cold")).collect()
}

/// What a person typed in the field and pressed Return on.
fn types_and_sends(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.send(window, cx);
        })
    })
    .unwrap();
}

/// The words that the window told the agent as the person's own since `forget_told`.
fn said_words() -> Vec<String> {
    said_so().into_iter().filter_map(|input| if let crate::chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect()
}

#[gpui_kit::test]
fn an_old_claude_thread_has_its_field_free_and_its_one_quiet_line_where_the_cache_has_run_out(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _link = crate::terminal::pretend_link_up();
    // The session was last written to two hours ago, as the Sessions list says it, and the Thread is on its way to it.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Reset, hello(false)]);
    cx.update(|cx| view.update(cx, |view, cx| view.set_age_source(Rc::new(|_: &gpui_kit::App, _: &str| Some(Duration::from_secs(2 * 3600))), cx)));
    size_to(cx, handle, 860.0, 760.0);
    // MENDED to the new fact: the page of the wait has its words at `SAYS_AT` and not in its first frame, and the clause comes with the words (the first frame decided it, as it did).
    pass(cx, handle, &view, crate::wait_ladder::SAYS_AT.as_millis() as u64);
    let waiting = boxes(cx, handle);
    assert!(waiting.contains_key("chat-state-loading"), "the wait for the session is drawn: {:?}", waiting.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    // Mended to the new fact: the page is the spinner alone at first, and the words of the wait, with the dim clause under them, come at `SAYS_AT` (`wait_ladder`), as `cold_window_tests` has it.
    crate::widgets::advance_clock(crate::wait_ladder::SAYS_AT);
    pass(cx, handle, &view, 0);
    let waiting = boxes(cx, handle);
    assert!(waiting.contains_key("chat-state-cold"), "and under its words the one dim clause that says what going back to it costs: {:?}", waiting.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(old_card_in(&waiting).is_empty(), "and no card asks anything while it loads: {:?}", old_card_in(&waiting));

    // The session is up and tells its past whole, as a session that is gone back to does: no turn of it was lived in this window.
    let usage = Event::Usage { used: 84_000, size: 200_000, cost: None };
    tell(cx, handle, &terminal, &view, vec![hello(true), usage, user("an old question"), said("An old answer."), done()]);
    pass(cx, handle, &view, 2_000);
    let loaded = boxes(cx, handle);
    assert!(loaded.contains_key("chat-field"), "the Thread has its field: {:?}", loaded.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(old_card_in(&loaded).is_empty(), "no card stands over it: {:?}", old_card_in(&loaded));
    forget_told();
    types_and_sends(cx, handle, &view, "go on with the tests");
    assert_eq!(said_words(), ["go on with the tests"], "the field took the message and the message went: {:?}", said_so());

    // A turn is lived here: the person's message is answered, the cache is used, and then nothing is said for as long as a cache is kept and more.
    tell(cx, handle, &terminal, &view, vec![user("go on with the tests"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("The tests pass."), done()]);
    pass(cx, handle, &view, 1_000);
    pass(cx, handle, &view, 6 * MINUTE);
    let cold = boxes(cx, handle);
    assert!(cold.contains_key("chat-cache-notice"), "the cache has run out: the one quiet line says so: {:?}", cold.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(old_card_in(&cold).is_empty(), "and still no card asks anything: {:?}", old_card_in(&cold));
    forget_told();
    types_and_sends(cx, handle, &view, "and the rest");
    assert_eq!(said_words(), ["and the rest"], "the field still takes a message, and it goes: {:?}", said_so());
}

#[test]
fn a_file_that_still_has_the_key_of_the_old_card_loads_with_no_warning() {
    // `ask_before_cold_resume` was the switch of the card that is out. A config file of a person who set it is read and the key is let go of: it is no mistake of the file, and the keys around it are read.
    let dir = crate::testkit::scratch::dir("cold-card-key");
    for (at, value) in ["true", "false"].into_iter().enumerate() {
        let path = dir.join(format!("config-{at}.toml"));
        std::fs::write(&path, format!("ask_before_cold_resume = {value}\nlimit_near = false\n")).unwrap();
        let (config, warning) = crate::config::Config::load_from(&path);
        assert_eq!(warning, None, "the key of a card that is out, set to {value}, is no warning");
        assert!(!config.limit_near, "and the key beside it is read as it was written");
    }
}
