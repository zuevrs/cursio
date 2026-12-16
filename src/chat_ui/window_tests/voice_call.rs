//! What a spoken conversation hands to a Thread, and what it leaves alone. The words go as a message of the person's by a way of their own (`ChatView::say_by_voice`): the draft in the field,
//! the files that stand in it, the words that are held for an agent that is not up, and the Thread's own checks are not the conversation's to touch, a question that waits is never answered by
//! what is said, and what cannot go is not sent, queued or put into the field. No agent runs: what the program of the pane tells is told by hand.

use super::*;
use crate::chat::{AskKind, Input};
use crate::voice::turns::{Agent, Refusal};

const WORDS: &str = "run the tests";
const DRAFT: &str = "half of a thought that is not for the agent yet";

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("voice-{who}")) }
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

/// A person's half-written message: words in the field, a file with them and words held for later, all of which a conversation must find as it left them.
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

fn said_by_voice(cx: &mut TestAppContext, view: &Entity<ChatView>, words: &str) -> Result<crate::session::Attempt, Refusal> {
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice(words, false, cx)))
}

#[gpui_kit::test]
fn words_that_are_said_go_to_the_agent_alone_and_leave_the_draft_and_its_files_as_they_were(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello(who)]);
        a_draft(cx, handle, &view);
        let before = kept(cx, &view);
        assert_eq!(before, (DRAFT.to_string(), 1, 0), "{who}: the person's half-written message is in the field");
        forget_told();
        crate::chat_ui::forget_spoken();
        let sent = said_by_voice(cx, &view, WORDS);
        assert!(sent.is_ok(), "{who}: the words of a Thread that is up and idle go: {sent:?}");
        match &said_so()[..] {
            [Input::Say { text, files }] => {
                assert_eq!(text, WORDS, "{who}: what the agent was told is what was said, and not the field");
                assert!(files.is_empty(), "{who}: no file of the field goes with spoken words: {files:?}");
            }
            other => panic!("{who}: the agent was told one message: {other:?}"),
        }
        assert_eq!(crate::chat_ui::spoken(), vec![WORDS.to_string()], "{who}");
        assert_eq!(kept(cx, &view), before, "{who}: the field, its file and the held words are as the person left them");
    }
}

#[gpui_kit::test]
fn a_question_that_waits_is_not_answered_by_what_is_said_and_the_words_are_not_sent(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello(who), Event::Started, ask()]);
        a_draft(cx, handle, &view);
        forget_told();
        crate::chat_ui::forget_spoken();
        for yes in ["yes", "allow it", "Yes, go ahead and allow it", "approve"] {
            assert_eq!(said_by_voice(cx, &view, yes), Err(Refusal::AskWaits), "{who}: {yes:?} does not answer a permission that waits on the screen");
        }
        assert!(said_so().is_empty(), "{who}: nothing was told to the agent: {:?}", said_so());
        assert!(crate::chat_ui::spoken().is_empty(), "{who}: nothing was handed over");
        assert!(terminal.read_with(cx, |terminal, _| terminal.chat().is_some_and(|log| log.asked().is_some())), "{who}: the question still waits for the person");
        assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 0), "{who}: the field is as it was");
    }
}

#[gpui_kit::test]
fn a_message_is_not_spoken_to_an_agent_at_work_and_nothing_of_the_field_is_touched(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let working = vec![hello("Codex"), Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, working);
    a_draft(cx, handle, &view);
    forget_told();
    assert_eq!(said_by_voice(cx, &view, WORDS), Err(Refusal::Busy), "a spoken message never steers a turn that is at work, and never waits behind it");
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 0));
}

#[gpui_kit::test]
fn words_that_wait_for_the_agent_stand_before_a_spoken_message_which_does_not_jump_the_line(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Claude Code")]);
    a_draft(cx, handle, &view);
    cx.update(|cx| view.update(cx, |view, _| view.held.push(held::Held { words: "first".into(), files: Vec::new() })));
    forget_told();
    assert_eq!(said_by_voice(cx, &view, WORDS), Err(Refusal::QueueWaits), "a line waits");
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 1), "the field and the held line are as they were");
}

#[gpui_kit::test]
fn what_would_run_a_command_or_says_nothing_is_not_sent(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("omp")]);
    forget_told();
    assert_eq!(said_by_voice(cx, &view, "/clear"), Err(Refusal::Command));
    assert_eq!(said_by_voice(cx, &view, "!rm -rf /"), Err(Refusal::Command));
    assert_eq!(said_by_voice(cx, &view, "   "), Err(Refusal::Empty));
    assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_whose_line_is_down_is_not_told_and_nothing_waits_to_be_sent_later(cx: &mut TestAppContext) {
    // No link is pretended: the session of this window is closed, as a far computer's is when its link drops.
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![hello("Codex")]);
    a_draft(cx, handle, &view);
    forget_told();
    assert_eq!(said_by_voice(cx, &view, WORDS), Err(Refusal::LinkDown));
    // What the Thread is recorded to have been asked to say is the ask before the line answers: the line took nothing, and the ask was made once and not made again.
    assert_eq!(said_so().len(), 1, "{:?}", said_so());
    assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 0), "the words are not put into the field, and the field is not touched");
    assert!(!terminal.read_with(cx, |terminal, _| terminal.has_lost_send()), "no message of the person's is in the book of the lost ones");
}

#[gpui_kit::test]
fn only_the_agents_that_have_their_replies_told_apart_have_a_conversation_to_begin(cx: &mut TestAppContext) {
    for (who, agent) in [("Claude Code", Some(Agent::Claude)), ("Codex", Some(Agent::Codex)), ("omp", Some(Agent::Omp)), ("Gemini CLI", None), ("OpenCode", None)] {
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello(who)]);
        assert_eq!(view.read_with(cx, |view, cx| view.voice_agent(cx)), agent, "{who}");
    }
}
