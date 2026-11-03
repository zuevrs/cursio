//! A side asked while the Thread's own turn runs (b457, fix148). bb #6514 found that a side reply inside a running turn forked an older checkpoint,
//! and now refuses it. Cursio does not: nothing in `offer` looks at the Thread's work, because asking beside a turn that runs is what a side is
//! for (`mod.rs`), and the fork is what the agent has of the session when `session/fork` reaches it, which Cursio cannot make later than that.
//! These tests pin what is, so that a change of it is a decision (the owner's: it takes away the side's use while an agent works, or keeps an
//! older state in it) and not an accident. Pure: no pane, no window, no program.

use super::*;
use crate::chat::{ChatLog, Event};
use crate::vendors::VendorId;

fn command_of(card: &crate::vendors::VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// A Thread that is up, that can fork, in which something was said, and whose turn is at work.
fn thread_at_work() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "claude".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::Forkable { can: true });
    log.apply(Event::User { text: "refactor the engine".into(), queued: false, files: vec![] });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: Some("Editing".into()), secs: 4 });
    log
}

#[test]
fn a_side_is_offered_while_the_threads_own_turn_runs_and_forks_the_session_as_the_agent_has_it() {
    let log = thread_at_work();
    assert!(log.working.is_some(), "the turn is at work");
    let command = command_of(VendorId::Claude.spec());
    let plan = offer(&Thread { log: Some(&log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true })
        .unwrap_or_else(|why| panic!("no side while the turn runs: {}", why.words("Claude")));
    // The session that is forked is the Thread's own, named whole: no point of it (a message, a turn) goes on the line.
    assert_eq!(plan.session, "s1");
    assert!(plan.line.contains(" --fork s1 --side "), "{}", plan.line);
    assert!(!plan.line.contains("--at") && !plan.line.contains("--turn") && !plan.line.contains("--message"), "{}", plan.line);
}

#[test]
fn what_the_thread_is_at_does_not_change_whether_a_side_may_be_asked() {
    let command = command_of(VendorId::Claude.spec());
    let at_rest = {
        let mut log = thread_at_work();
        log.apply(Event::Done { how: crate::chat::How::Fine, words: String::new(), secs: 5 });
        log
    };
    assert!(at_rest.working.is_none());
    let running = thread_at_work();
    let plan = |log: &ChatLog| offer(&Thread { log: Some(log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true });
    assert_eq!(plan(&at_rest), plan(&running));
}
