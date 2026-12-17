//! The replies that the Thread completes while its side is open, in the card of the side (`side/fresh.rs`, `side/fresh_block.rs`): the card lists them, the person picks the ones to
//! go along with the next question, and they go once, in the same message as the question and never by themselves. What the Thread has is only read; the side's question is the one
//! call. No agent runs: the Thread and the side are told by hand.

use super::asking_states::{QUESTION, ask, names, press_named, works};
use super::*;
use crate::chat_restart::{displayed_user_text, picked_context};

const REPLY: &str = "The Thread's new reply.";

fn answered(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs starts it.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    (guard, handle, terminal, view, standing)
}

/// The Thread goes on: the person says something, and the agent replies with `words` and is done.
fn thread_goes_on(cx: &mut TestAppContext, terminal: &Entity<Terminal>, words: &str) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and then?"), Event::Started, Event::Said { text: words.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }], cx);
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn a_reply_that_the_thread_completes_while_the_side_is_open_is_listed_picked_and_goes_once_with_the_next_question(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    let before = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!before.contains_key("chat-side-fresh"), "nothing new: {:?}", names(&before));
    thread_goes_on(cx, &terminal, REPLY);
    let had = what_the_thread_has(cx, &terminal);
    forget_told();
    let listed = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(listed.contains_key("chat-side-fresh-head"), "the card says that the Thread has something new: {:?}", names(&listed));
    assert!(!listed.contains_key("chat-side-fresh-pick-0"), "the lines are shut until the head is pressed");
    press_named(cx, handle, "chat-side-fresh-head");
    let open = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(open.contains_key("chat-side-fresh-0") && open.contains_key("chat-side-fresh-pick-0"), "a line for the reply, with the word that picks it: {:?}", names(&open));
    assert!(said_so().is_empty(), "listing sends nothing: {:?}", said_so());
    press_named(cx, handle, "chat-side-fresh-pick-0");
    let picked = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(picked.contains_key("chat-side-context-0"), "what is picked is shown above the field, before the question: {:?}", names(&picked));
    assert!(said_so().is_empty(), "picking sends nothing: {:?}", said_so());
    // The question goes with the pick: one message.
    ask(cx, handle, &view, "what did it say?");
    let told = said_so();
    assert_eq!(told.len(), 1, "one call, not two: {told:?}");
    let expected = format!("{}what did it say?", picked_context(&[REPLY.to_string()]));
    assert_eq!(told[0], crate::chat::Input::Say { text: expected.clone(), files: Vec::new() });
    assert_eq!(displayed_user_text(&expected), "what did it say?", "and the rows show the question alone");
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread was only read");
    let after = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!after.contains_key("chat-side-context") && !after.contains_key("chat-side-fresh"), "the pick went, and the reply is not offered again: {:?}", names(&after));
}

#[gpui_kit::test]
fn a_reply_that_went_with_a_question_is_not_sent_with_the_next_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = answered(cx);
    thread_goes_on(cx, &terminal, REPLY);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "chat-side-fresh-head");
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "chat-side-fresh-pick-0");
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    ask(cx, handle, &view, "first");
    side_hears(cx, &standing, works("first"));
    side_hears(cx, &standing, vec![Event::Said { text: "done.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    ask(cx, handle, &view, "second");
    let told = said_so();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[1], crate::chat::Input::Say { text: "second".into(), files: Vec::new() }, "no replay: the second question goes as it was written");
}

#[gpui_kit::test]
fn a_reply_that_nobody_picked_goes_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    thread_goes_on(cx, &terminal, REPLY);
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    ask(cx, handle, &view, "plain question");
    assert_eq!(said_so(), [crate::chat::Input::Say { text: "plain question".into(), files: Vec::new() }], "the Thread's new reply is offered, never sent for the person");
}

#[gpui_kit::test]
fn a_pick_that_the_thread_changed_is_let_go_of_and_the_card_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    thread_goes_on(cx, &terminal, REPLY);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "chat-side-fresh-head");
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "chat-side-fresh-pick-0");
    assert!(drawn(cx, handle, &view, 860.0, 700.0).contains_key("chat-side-context-0"));
    // The Thread went back and said another reply in that place.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: true, session: Some("s1".into()) },
                    message("what does main do?"),
                    Event::Started,
                    Event::Said { text: "It starts the app.".into(), fresh: true },
                    Event::Done { how: How::Fine, words: String::new(), secs: 1 },
                    message("and then?"),
                    Event::Started,
                    Event::Said { text: "Something else entirely.".into(), fresh: true },
                    Event::Done { how: How::Fine, words: String::new(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        })
    });
    forget_told();
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-context"), "the pick is not what the Thread says now: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-side-note"), "and the card says why");
    ask(cx, handle, &view, "q");
    assert_eq!(said_so(), [crate::chat::Input::Say { text: "q".into(), files: Vec::new() }], "the changed words are not sent");
}

#[gpui_kit::test]
fn a_thread_that_went_on_in_another_session_offers_the_side_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = answered(cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: work_folder(), ready: true, session: Some("s9".into()) }], cx);
            cx.notify();
        })
    });
    thread_goes_on(cx, &terminal, REPLY);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-fresh"), "this side was made beside another session: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_card_that_is_opened_again_has_what_the_thread_said_meanwhile_in_its_fork_and_offers_none_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = answered(cx);
    thread_goes_on(cx, &terminal, REPLY);
    assert!(drawn(cx, handle, &view, 860.0, 700.0).contains_key("chat-side-fresh-head"));
    // Closed (the answer is over, so the side ends) and asked for again: the new fork has the Thread as it stands.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(!cx.update(|cx| view.read(cx).side_is_open()));
    assert!(open(cx, handle, &view), "asked for again");
    side_hears(cx, &standing, hello("s3"));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-fresh"), "nothing is replayed to the new side: {:?}", names(&boxes));
}
