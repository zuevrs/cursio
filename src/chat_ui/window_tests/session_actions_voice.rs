//! A conversation that began in one session does not hand its words to another (`vendors::session_actions`). At the moment words are handed over the Thread is asked again what its session can do:
//! a session that the account in use would replace is not the one that the person was talking to, and an agent that was put in the place of the one in front is the one that is asked.
//! No agent runs: what the program of the pane tells is told by hand.

use super::*;
use crate::chat::Input;
use crate::vendors::session_actions::{Ability, Route, Said};
use crate::voice::turns::Refusal;

const WORDS: &str = "run the tests";

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("voice-{who}")) }
}

/// What the program of `agent` tells once the agent has answered: the piece, under an account whose folder the engine watches.
fn told(agent: &str, run: u32, account: &str) -> Event {
    let mut said = Said { spoke: true, load: true, resume: true, ..Said::starting(run, agent, Route::Acp) };
    said.on_account(Some(std::path::Path::new(&format!("/accounts/{account}"))), true);
    Event::Declared { said }
}

fn said_by_voice(cx: &mut TestAppContext, view: &Entity<ChatView>, words: &str, account_moved: bool) -> Result<crate::session::Attempt, Refusal> {
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice(words, account_moved, cx)))
}

#[gpui_kit::test]
fn words_are_not_handed_to_a_session_that_the_account_in_use_would_replace(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for (who, agent) in [("Claude Code", "claude"), ("Codex", "codex"), ("omp", "omp")] {
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello(who), told(agent, 1, "work")]);
        forget_told();
        crate::chat_ui::forget_spoken();
        // Under another account than the one the run began on, the next message would begin the agent again, in a session of its own: the words are refused, and nothing is told.
        assert_eq!(said_by_voice(cx, &view, WORDS, true), Err(Refusal::Target), "{who}: the session in front is not the one that the words were said to");
        assert!(said_so().is_empty(), "{who}: nothing was told to the agent: {:?}", said_so());
        assert!(crate::chat_ui::spoken().is_empty(), "{who}: nothing was handed over");
        // The same Thread with the account as the run began on it: the words go, as a turn of their own.
        let sent = said_by_voice(cx, &view, WORDS, false);
        assert!(sent.is_ok(), "{who}: with the account as the run began on it the words go: {sent:?}");
        assert!(matches!(&said_so()[..], [Input::Say { text, .. }] if text == WORDS), "{who}: {:?}", said_so());
    }
}

#[gpui_kit::test]
fn the_view_asked_at_the_moment_of_dispatch_is_the_one_of_the_agent_that_is_there_then(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex"), told("codex", 1, "work")]);
    let first = view.read_with(cx, |view, cx| view.session_actions(false, cx)).expect("a conversation");
    assert_eq!((first.target.agent.as_str(), first.target.account.as_str()), ("codex", "work"));
    assert_eq!(first.fork, Ability::Unsupported(crate::vendors::session_actions::Evidence::Said), "it spoke, and said no fork");
    // Another agent is put in the place of the one in front: its program begins, and has told nothing of the agent yet.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[hello("Claude Code"), Event::Declared { said: Said::starting(1, "claude", Route::Acp) }], cx);
        })
    });
    let second = view.read_with(cx, |view, cx| view.session_actions(false, cx)).expect("a conversation");
    assert_eq!(second.target.agent, "claude");
    assert_ne!(second.target, first.target, "a caller that kept the first view and asks again sees that the target is another one");
    assert_eq!(second.fork, Ability::Unknown, "what the first agent said of forking is not said of the second");
    assert_eq!(second.steer, Ability::Unknown, "Claude Code is steered where its answer says so, and has not answered");
    // And the first again: whatever it said the first time, it has not said it in this start.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Codex"), Event::Declared { said: Said::starting(1, "codex", Route::Acp) }], cx))
    });
    let third = view.read_with(cx, |view, cx| view.session_actions(false, cx)).expect("a conversation");
    assert_eq!(third.target.agent, "codex");
    assert_eq!(third.fork, Ability::Unknown, "a start that has not spoken has no word about forking");
}
