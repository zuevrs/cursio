//! `Continue` pressed on the banner of a limit that has reset (`ChatView::continue_from_banner`): the Thread says the one word `continue` to
//! its agent as a message of the person's own, only to the conversation the banner was told for and only while it stands where the limit
//! left it, and says nothing when it does not. The Thread is a real one over a session of this process, up where the word is to go; no
//! agent runs, and what the Thread tells the agent is read from `said_so`.

use super::*;
use crate::workspace::notify_actions::Declined;

const LIMIT: &str = "it failed: You've hit your usage limit. Try again in 2 hours.";

type Opened = (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>);

/// A window whose Thread (the conversation `s1`) was asked to run the tests and ran into its limit, over a session that is up (`up`) or let
/// go of, told `more` after that.
fn stopped(cx: &mut TestAppContext, up: bool, more: Vec<Event>) -> Opened {
    let mut said = vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Done { how: chat::How::Failed, words: LIMIT.into(), secs: 4 },
    ];
    said.extend(more);
    let opened = chat_window(cx, up, said);
    forget_told();
    opened
}

/// The words that were said to the agent as a message since `forget_told`.
fn said_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|said| match said {
            chat::Input::Say { text, files } if files.is_empty() => Some(text),
            _ => None,
        })
        .collect()
}

/// The program of the Thread tells more.
fn hear(cx: &mut TestAppContext, (_, handle, terminal, _): &Opened, events: Vec<Event>) {
    cx.update_window(*handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx))).unwrap();
}

/// What the shell asks of the window when `Continue` is pressed on a banner that was told for the conversation `thread`.
fn press(cx: &mut TestAppContext, (_, handle, _, view): &Opened, thread: &str) -> Result<(), Declined> {
    cx.update_window(*handle, |_, _, cx| view.update(cx, |view, cx| view.continue_from_banner(thread, cx))).unwrap()
}

#[gpui_kit::test]
fn continue_says_the_one_word_to_the_thread_that_stands_at_its_limit_as_the_person_s_own_send_does(cx: &mut TestAppContext) {
    let o = stopped(cx, true, Vec::new());
    assert_eq!(press(cx, &o, "s1"), Ok(()));
    assert_eq!(said_words(), ["continue"], "one message, the word and nothing else");
    // It is on the way up in the field's history as any message of the person's is.
    let recalled = cx.update_window(o.1, |_, _, cx| o.3.read(cx).recall.said.last().map(|said| said.text.clone())).unwrap();
    assert_eq!(recalled.as_deref(), Some("continue"));
    // Nothing took the keyboard.
    let (card, _, field) = cx.update_window(o.1, |_, window, cx| o.3.read(cx).keyboard_place(window)).unwrap();
    assert!(!card && !field, "the press came from a banner, not from the field");
}

#[gpui_kit::test]
fn continue_is_not_said_to_another_conversation_than_the_banner_was_told_for(cx: &mut TestAppContext) {
    let o = stopped(cx, true, Vec::new());
    assert_eq!(press(cx, &o, "s2"), Err(Declined::Moved));
    assert_eq!(press(cx, &o, ""), Err(Declined::Moved), "a banner with no conversation names none");
    assert!(said_words().is_empty(), "nothing was said to the agent");
}

#[gpui_kit::test]
fn continue_is_not_said_to_a_thread_that_went_on_since_or_that_works_or_is_asked_something(cx: &mut TestAppContext) {
    let o = stopped(cx, true, Vec::new());
    // The person sent something of their own and the agent is at work on it.
    hear(cx, &o, vec![Event::User { text: "do this instead".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    assert_eq!(press(cx, &o, "s1"), Err(Declined::Moved), "it works");
    // The turn ended well: the limit is not what the Thread stands at any more.
    hear(cx, &o, vec![Event::Done { how: chat::How::Fine, words: "done".into(), secs: 3 }]);
    assert_eq!(press(cx, &o, "s1"), Err(Declined::Moved), "it went on");
    // The agent asks the person something: it is not for a banner to talk over.
    hear(cx, &o, vec![Event::User { text: "again".into(), queued: false, files: Vec::new() }]);
    hear(cx, &o, permission(1, "cargo test", "execute", Vec::new()));
    assert_eq!(press(cx, &o, "s1"), Err(Declined::Moved), "it asks");
    assert!(said_words().is_empty(), "nothing was said to the agent");
}

#[gpui_kit::test]
fn a_thread_that_failed_for_another_reason_than_a_limit_is_not_continued_by_a_banner(cx: &mut TestAppContext) {
    let o = stopped(cx, true, Vec::new());
    hear(cx, &o, vec![
        Event::User { text: "again".into(), queued: false, files: Vec::new() },
        Event::Done { how: chat::How::Failed, words: "it failed: ECONNRESET".into(), secs: 1 },
    ]);
    assert_eq!(press(cx, &o, "s1"), Err(Declined::Moved));
    assert!(said_words().is_empty());
}

#[gpui_kit::test]
fn a_word_that_could_not_go_is_not_waited_for_and_says_why_and_the_press_can_be_made_again(cx: &mut TestAppContext) {
    let o = stopped(cx, false, Vec::new());
    assert_eq!(press(cx, &o, "s1"), Err(Declined::NotSent("Not sent: reconnecting")));
    assert_eq!(said_words(), ["continue"], "it was tried once");
    // The Thread still stands at its limit, so a press that comes when the link is back can be given.
    assert_eq!(press(cx, &o, "s1"), Err(Declined::NotSent("Not sent: reconnecting")));
    assert_eq!(said_words(), ["continue", "continue"]);
}
