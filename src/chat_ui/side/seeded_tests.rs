//! The offer of a side to an agent that cannot fork its session (`SideWay::seeded`: the unified Cursor Agent). Its line starts a session of its own and forks nothing, and it is
//! offered with none of what a fork needs of the Thread (a session), while every other door still holds. An agent whose card does not say so is refused for the fork as before
//! (`refusal_tests`). Pure: no pane, no window, no program.

use super::line::tokens;
use super::*;
use crate::chat::{ChatLog, Event};
use crate::vendors::power::{Level, asked_by};
use crate::vendors::{VendorId, VendorSpec};

fn command_of(card: &VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// A Thread of the unified Cursor Agent with a turn behind it; `forkable` is what the agent said of forking a session, if it said anything.
fn cursor_log(forkable: Option<bool>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Cursor Agent".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    if let Some(can) = forkable {
        log.apply(Event::Forkable { can });
    }
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    log
}

fn ask(log: &ChatLog, command: Option<&str>, session: Option<&str>) -> Result<Plan, Why> {
    offer(&Thread { log: Some(log), command, session, folder: Some(Path::new("/work")), local: true, pane: true })
}

#[test]
fn a_thread_of_cursor_agent_that_cannot_fork_is_offered_a_side_in_a_session_of_its_own() {
    let card = VendorId::Cursor.spec();
    let way = card.side.expect("its card has a side");
    assert!(way.seeded, "the card says that its side begins with a brief");
    let command = command_of(card);
    for (what, log) in [("said nothing of forking", cursor_log(None)), ("said it cannot fork", cursor_log(Some(false)))] {
        let plan = ask(&log, Some(&command), Some("s1")).unwrap_or_else(|why| panic!("{what}: no side: {}", why.words("Cursor Agent")));
        assert!(plan.seeded && plan.session.is_empty(), "{what}: {plan:?}");
        assert!(!tokens(&plan.line).iter().any(|word| word == "--fork"), "{what}: nothing is forked: {}", plan.line);
        assert!(plan.line.contains(&format!(" --side {}={} -- ", way.setting, way.value)), "{what}: held to the same mode as a fork's: {}", plan.line);
        assert!(plan.line.contains(" --approve ask --tools none "), "{what}: {}", plan.line);
        assert!(matches!(asked_by(&plan.line), Level::Safe | Level::Unknown), "{what}: {}", plan.line);
    }
}

#[test]
fn it_needs_no_session_of_the_threads_and_still_wants_everything_else_a_side_wants() {
    let command = command_of(VendorId::Cursor.spec());
    let log = cursor_log(Some(false));
    assert!(ask(&log, Some(&command), None).is_ok(), "no session to fork, none asked");
    assert!(ask(&log, Some(&command), Some("a;rm -rf")).is_ok(), "a session that cannot be typed into a line is not typed into it");
    assert_eq!(ask(&log, None, Some("s1")).err(), Some(Why::NoLine), "a Thread that was not started as a chat has no line to make the side's of");
    assert_eq!(ask(&log, Some("cursor-agent acp"), Some("s1")).err(), Some(Why::NoLine));
    let far = Thread { log: Some(&log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: false, pane: true };
    assert_eq!(offer(&far).err(), Some(Why::Far));
    let no_folder = Thread { folder: None, local: true, ..far };
    assert_eq!(offer(&no_folder).err(), Some(Why::NoFolder));
    let no_pane = Thread { folder: Some(Path::new("/work")), pane: false, ..no_folder };
    assert_eq!(offer(&no_pane).err(), Some(Why::NoPane));
    let mut empty = ChatLog::default();
    empty.apply(Event::Hello { who: "Cursor Agent".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    assert_eq!(ask(&empty, Some(&command), Some("s1")).err(), Some(Why::NothingSaid), "nothing was said: there is nothing to brief");
}

#[test]
fn an_agent_that_can_fork_is_forked_as_before_whatever_its_card_says_of_a_brief() {
    let command = command_of(VendorId::Cursor.spec());
    let plan = ask(&cursor_log(Some(true)), Some(&command), Some("s1")).expect("a side");
    assert!(!plan.seeded && plan.session == "s1", "{plan:?}");
    assert!(plan.line.contains(" --fork s1 --side "), "{}", plan.line);
}

#[test]
fn a_card_that_does_not_seed_is_refused_for_the_fork_where_the_agent_cannot_fork() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side.filter(|way| !way.answers_itself) else { continue };
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: card.display_name.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
        log.apply(Event::Forkable { can: false });
        log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
        let got = ask(&log, Some(&command_of(card)), Some("s1"));
        match way.seeded {
            true => assert!(got.is_ok_and(|plan| plan.seeded), "{}", card.key),
            false => assert_eq!(got.err(), Some(Why::CannotFork), "{}", card.key),
        }
    }
}

/// A Thread of Devin with a turn behind it: Devin says no `fork` among its `sessionCapabilities`.
fn devin_log() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Devin".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::Forkable { can: false });
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    log
}

#[test]
fn a_thread_of_devin_is_offered_a_side_in_its_mode_ask_and_a_session_of_its_own() {
    let card = VendorId::Devin.spec();
    let way = card.side.expect("its card has a side");
    assert!(way.seeded && (way.setting, way.value) == ("mode", "ask"), "{way:?}");
    let plan = ask(&devin_log(), Some(&command_of(card)), Some("s1")).unwrap_or_else(|why| panic!("no side: {}", why.words("Devin")));
    assert!(plan.seeded && plan.session.is_empty(), "{plan:?}");
    assert!(!tokens(&plan.line).iter().any(|word| word == "--fork"), "nothing is forked: {}", plan.line);
    assert!(plan.line.contains(" --approve ask --tools none --side mode=ask -- devin acp"), "{}", plan.line);
}

/// A Thread of Gemini CLI with a turn behind it: a real 0.73.0 says no `fork` in its `initialize`.
fn gemini_log() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Gemini CLI".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::Forkable { can: false });
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    log
}

#[test]
fn a_thread_of_gemini_cli_that_cannot_fork_is_offered_a_side_in_its_mode_plan_and_a_session_of_its_own() {
    let card = VendorId::Gemini.spec();
    let way = card.side.expect("its card has a side");
    assert!(way.seeded && (way.setting, way.value) == ("mode", "plan"), "{way:?}");
    let plan = ask(&gemini_log(), Some(&command_of(card)), Some("s1")).unwrap_or_else(|why| panic!("no side: {}", why.words("Gemini CLI")));
    assert!(plan.seeded && plan.session.is_empty(), "{plan:?}");
    assert!(!tokens(&plan.line).iter().any(|word| word == "--fork"), "nothing is forked: {}", plan.line);
    assert!(plan.line.contains(" --approve ask --tools none --side mode=plan -- "), "{}", plan.line);
    // A Gemini CLI that says it can fork is forked as before.
    let mut forks = gemini_log();
    forks.apply(Event::Forkable { can: true });
    let forked = ask(&forks, Some(&command_of(card)), Some("s1")).expect("a side");
    assert!(!forked.seeded && forked.session == "s1" && forked.line.contains(" --fork s1 --side mode=plan -- "), "{forked:?}");
}

#[test]
fn the_side_of_a_thread_of_devin_that_was_started_above_reading_is_not_started_so() {
    // A Thread of Devin that runs without asking: its side keeps the words that only limit it (`--sandbox`, a mode that asks) and drops the ones its card says raise it.
    let card = VendorId::Devin.spec();
    let way = card.side.expect("its card has a side");
    for raised in ["--permission-mode bypass", "--permission-mode dangerous", "--permission-mode accept-edits", "--permission-mode smart", "--permission-mode autonomous"] {
        let thread = format!("\"$CURSIO_BIN\" acp --name \"Devin\" -- devin {raised} --sandbox acp");
        let line = super::line::fresh_line(&thread, &way, card).expect("a line");
        assert!(!line.contains("--permission-mode"), "{raised}: the side keeps nothing of it: {line}");
        assert!(line.contains(" --sandbox"), "{raised}: what only limits it stays: {line}");
        assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown), "{raised}: {line}");
    }
}
