//! The question before a cold resume (`cold_ask.rs`, b2780) stops the lines that go by `ChatView::tell` too (b2956): the field's own Return and what was said while the agent started were held back
//! while the card stands, and every other road of a line to the agent was not (the press of `Say again`, the words of an offer, a line that runs the agent's own command, `Send now` on a
//! line that waits). The card says that nothing is sent until it is answered. No agent runs: the Thread is told what a program would tell it, and what the window tells the agent is read where
//! `tell` is called.

use super::*;

fn say(words: &str) -> crate::chat::Input {
    crate::chat::Input::Say { text: words.into(), files: Vec::new() }
}

/// A cold Thread whose question stands: no line is told to the agent by any road until `Resume` is pressed, and then the same lines go, in the order they are said. What is no line (a setting that is
/// chosen, the stop of a turn) is not held back: it asks the agent for nothing that reads the Thread again.
#[gpui_kit::test]
fn nothing_goes_by_tell_while_the_question_stands_and_the_same_lines_go_after_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
    asks_after(cx, &view, Some(Duration::from_secs(4 * 3600)), true);
    assert!(card_is_up(&redrawn(cx, handle, &view)), "the question stands");
    // The window's link to its server counts as up, so that a line that is let through is sent and says so.
    let _link = crate::terminal::pretend_link_up();
    forget_told();
    let sent = cx.update(|cx| {
        view.update(cx, |view, cx| {
            [
                view.tell(&say("the words of an offer"), cx),
                view.say_again("said again".into(), Vec::new(), cx),
                view.tell(&crate::chat::Input::SendNow { at: 0, text: "go now".into() }, cx),
            ]
        })
    });
    assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "nothing reached the agent while the question stands: {:?}", said_so());
    assert_eq!(sent, [false; 3], "each of them says that it was not sent, so that whoever sent it keeps what it had");

    // What is no line goes.
    let sent = cx.update(|cx| view.update(cx, |view, cx| [view.tell(&crate::chat::Input::Set { id: "model".into(), value: "m2".into() }, cx), view.tell(&crate::chat::Input::Cancel, cx)]));
    assert_eq!(sent, [true; 2], "a setting and a stop are told while the question stands");

    // `Resume` answers it: the same lines go, in order.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-cold-ask-resume")).unwrap();
    forget_told();
    let sent = cx.update(|cx| view.update(cx, |view, cx| [view.tell(&say("the words of an offer"), cx), view.say_again("said again".into(), Vec::new(), cx)]));
    assert_eq!(sent, [true; 2], "after the answer the lines go");
    assert_eq!(said_so(), vec![say("the words of an offer"), say("said again")], "and each of them reached the agent");
}
