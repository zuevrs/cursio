//! Words that a conversation kept for a turn at work, as the Thread hands them over when the person presses for a place (`ChatView::say_by_voice_as`): behind the turn (`Queue`) or into it
//! (`Steer`), each only where the session of the Thread says at that moment that it takes them there, never in place of the other, never by stopping the turn, and with the field, its files
//! and the held words as the person left them. No agent runs: what the program of the pane tells is told by hand.

use super::*;
use crate::chat::{AskKind, Input};
use crate::voice::turns::{AtWork, Delivery, Refusal, offered};

const WORDS: &str = "also check the logs";
const DRAFT: &str = "half of a thought that is not for the agent yet";

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("follow-up-{who}")) }
}

/// What the program of an agent tells while a turn of it is at work.
fn at_work(who: &str) -> Vec<Event> {
    vec![hello(who), Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }]
}

fn ask() -> Event {
    Event::Ask { id: 7, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

/// The field has these words in it, and its flag of being empty is set as its change would set it (`set_value` makes no change that the view hears).
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = words.trim().is_empty();
        });
    })
    .expect("the window is open");
}

/// A person's half-written message: words in the field and a file with them, which a hand-over must find as it left them.
fn a_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    write(cx, handle, view, DRAFT);
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None });
        })
    });
}

/// What the person has in the Thread's field: the words, how many files, how many held lines.
fn kept(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, usize, usize) {
    view.read_with(cx, |view, cx| (view.draft(cx), view.files.len(), view.held.len()))
}

fn said_as(cx: &mut TestAppContext, view: &Entity<ChatView>, words: &str, delivery: Delivery) -> Result<crate::session::Attempt, Refusal> {
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_as(words, false, delivery, cx)))
}

/// Where the strip may offer to put `WORDS` that were kept for the turn that is at work, as the conversation asks it of the facts of the Thread.
fn places(cx: &mut TestAppContext, view: &Entity<ChatView>) -> AtWork {
    view.read_with(cx, |view, cx| offered(&view.voice_facts(cx), WORDS))
}

#[gpui_kit::test]
fn words_kept_for_a_turn_at_work_go_behind_it_or_into_it_only_where_the_session_takes_them_there(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    // Codex and omp take a message into the turn that is at work; Claude Code does where its answer says so, and it has not said so.
    for (who, steers) in [("Claude Code", false), ("Codex", true), ("omp", true)] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(who));
        a_draft(cx, handle, &view);
        let before = kept(cx, &view);
        assert_eq!(before, (DRAFT.to_string(), 1, 0), "{who}: the person's half-written message and its file");
        assert_eq!(places(cx, &view), AtWork { queues: true, steers }, "{who}: what the strip may offer is what the session says now");
        // The plain way never joins or waits behind a turn that is at work.
        forget_told();
        assert_eq!(said_as(cx, &view, WORDS, Delivery::Turn), Err(Refusal::Busy), "{who}");
        assert!(said_so().is_empty(), "{who}: {:?}", said_so());
        // Behind the turn: one message, as the field's own queue would take it, and nothing of the field with it.
        let queued = said_as(cx, &view, WORDS, Delivery::Queue);
        assert!(queued.is_ok(), "{who}: {queued:?}");
        assert!(matches!(&said_so()[..], [Input::Say { text, files }] if text == WORDS && files.is_empty()), "{who}: {:?}", said_so());
        assert_eq!(kept(cx, &view), before, "{who}: the field and its file are as the person left them");
        // Into the turn: the same message, said as one that waits at the end and then taken in at its place.
        forget_told();
        let steered = said_as(cx, &view, WORDS, Delivery::Steer);
        if steers {
            assert!(steered.is_ok(), "{who}: {steered:?}");
            match &said_so()[..] {
                [Input::Say { text, files }, Input::SendNow { at, text: again }] => {
                    assert_eq!((text.as_str(), again.as_str()), (WORDS, WORDS), "{who}");
                    assert!(files.is_empty(), "{who}");
                    assert_eq!(*at, 0, "{who}: nothing waits ahead of it");
                }
                other => panic!("{who}: told {other:?}"),
            }
        } else {
            assert_eq!(steered, Err(Refusal::Busy), "{who}: a session that did not say it steers is not steered, and the words are not queued in its place");
            assert!(said_so().is_empty(), "{who}: {:?}", said_so());
        }
        assert_eq!(kept(cx, &view), before, "{who}");
        assert!(said_so().iter().all(|input| !matches!(input, Input::Cancel | Input::SendNowStopping { .. })), "{who}: no turn was stopped");
    }
}

// Each Thread of this test is opened and let go of before the next: a window opened while the guard of another is held waits for itself (`probe::lock_window`).
#[gpui_kit::test]
fn nothing_is_handed_over_beside_a_turn_while_something_else_stands_in_the_way(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    {
        // A message of the person's that waits for the turn comes first: a spoken one does not take a place in the line, so neither place is offered or taken.
        let mut waiting = at_work("Codex");
        waiting.push(Event::User { text: "typed while it works".into(), queued: true, files: Vec::new() });
        let (_guard, handle, _terminal, view) = chat_window(cx, true, waiting);
        a_draft(cx, handle, &view);
        let before = kept(cx, &view);
        forget_told();
        assert_eq!(places(cx, &view), AtWork::default());
        for delivery in [Delivery::Queue, Delivery::Steer] {
            assert_eq!(said_as(cx, &view, WORDS, delivery), Err(Refusal::Busy), "{delivery:?}");
        }
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(kept(cx, &view), before);
    }
    {
        // A question that waits on the screen is answered there: no place is offered or taken, and the reason is the question.
        let mut asking = at_work("Codex");
        asking.push(ask());
        let (_guard, handle, _terminal, view) = chat_window(cx, true, asking);
        a_draft(cx, handle, &view);
        forget_told();
        assert_eq!(places(cx, &view), AtWork::default());
        for delivery in [Delivery::Queue, Delivery::Steer] {
            assert_eq!(said_as(cx, &view, WORDS, delivery), Err(Refusal::AskWaits), "{delivery:?}");
        }
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 0));
    }
    {
        // What would run a command is no message in any place, and is refused as the turn that is at work refuses everything.
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work("Codex"));
        forget_told();
        for delivery in [Delivery::Queue, Delivery::Steer] {
            assert_eq!(said_as(cx, &view, "/compact", delivery), Err(Refusal::Busy), "{delivery:?}");
        }
        assert!(said_so().is_empty(), "{:?}", said_so());
    }
}

#[gpui_kit::test]
fn a_thread_that_is_free_takes_the_words_of_a_press_as_a_turn_of_their_own_and_steers_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for who in ["Claude Code", "Codex", "omp"] {
        for delivery in [Delivery::Queue, Delivery::Steer] {
            let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello(who)]);
            a_draft(cx, handle, &view);
            let before = kept(cx, &view);
            forget_told();
            assert_eq!(places(cx, &view), AtWork::default(), "{who}: nothing is at work, so there is no place beside a turn to offer");
            let sent = said_as(cx, &view, WORDS, delivery);
            assert!(sent.is_ok(), "{who} {delivery:?}: {sent:?}");
            assert!(matches!(&said_so()[..], [Input::Say { text, .. }] if text == WORDS), "{who} {delivery:?}: one message and no steer: {:?}", said_so());
            assert_eq!(kept(cx, &view), before, "{who} {delivery:?}");
        }
    }
}

#[gpui_kit::test]
fn a_session_that_the_account_in_use_would_replace_is_handed_nothing_in_any_place(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work("Codex"));
    forget_told();
    for delivery in [Delivery::Queue, Delivery::Steer] {
        let sent = cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_as(WORDS, true, delivery, cx)));
        assert!(sent.is_err(), "{delivery:?}: the next message would begin the agent again in a session of its own, which is not the one that was talked to: {sent:?}");
    }
    assert!(said_so().is_empty(), "{:?}", said_so());
}
