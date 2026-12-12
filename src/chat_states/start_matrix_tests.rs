//! The window's part of the start matrix: what the Thread of each agent shows when its start went wrong, read from what the start tells the window, for the start line
//! of each card (the line is the card's, so the program, the name and what follows are the ones that a Thread of that agent is started with). Every way ends in words
//! and in a way on that can work: the band or card that names the agent, and none of the buttons that cannot work for it. No agent is run.

use super::ended::{DeadEnd, DeadEndButton, Ended, Why, ended_details_in, ended_line, exit_code_in, install_line_of, install_words_of, not_installed_reason, start_buttons, state_buttons_of};
use super::window_tests::{click, room_of, spots};
use super::*;
use crate::testkit::acp::{parse_args as parse_acp_args, spawn_failure_events};
use crate::testkit::thread_states::describe_with;
use crate::chat::{ChatLog, Event};
use crate::vendors::VendorId;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

const AGENTS: [VendorId; 10] = [
    VendorId::Omp,
    VendorId::Claude,
    VendorId::Codex,
    VendorId::Cursor,
    VendorId::OpenCode,
    VendorId::Dsh,
    VendorId::Pi,
    VendorId::Gemini,
    VendorId::Grok,
    VendorId::Devin,
];

/// What the engine says of a start that was given up on, for an agent whose card has no words of its own for it.
const QUESTION: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";

/// The words of the card's start line: the program, and what it is run with.
fn line_of(id: VendorId) -> Vec<String> {
    id.spec().default_acp_command.expect("a card with a start line").split_whitespace().map(str::to_string).collect()
}

/// What a pane of this agent is started with: Cursio's own words (`--name`), then the card's line, its program as `program` where one is given.
fn command_of(id: VendorId, program: Option<&str>) -> String {
    let line = line_of(id);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {} {}", id.spec().display_name, program.unwrap_or(&line[0]), line[1..].join(" "))
}

/// What the start tells the window when it could not run the agent's program for `kind`.
fn told_by_a_start_that_could_not_run(id: VendorId, kind: std::io::ErrorKind) -> (i32, ChatLog) {
    let line = line_of(id);
    let mut args: Vec<String> = ["--name", id.spec().display_name, "--"].into_iter().map(str::to_string).collect();
    args.extend(line.iter().cloned());
    let options = parse_acp_args(&args, true, true, 80).expect("the card's line is one that `cursio acp` reads");
    let (code, _, events) = spawn_failure_events(&options, &line[0], &std::io::Error::from(kind));
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    (code, log)
}

/// The Thread of `id` after the engine said `events` (a Thread that was asked for `session` has `Hello` name it).
fn log_of(id: VendorId, session: Option<&str>, events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: id.spec().display_name.into(), cwd: "/w".into(), ready: false, session: session.map(str::to_string) });
    for event in events {
        log.apply(event);
    }
    log
}

fn bad(text: &str) -> Event {
    Event::Note { text: text.into(), bad: true }
}

fn quiet(text: &str) -> Event {
    Event::Note { text: text.into(), bad: false }
}

#[test]
fn the_program_of_each_agent_that_is_not_there_is_an_agent_not_installed_with_the_ways_on_that_its_card_has() {
    for id in AGENTS {
        let spec = id.spec();
        let who = spec.display_name;
        let command = command_of(id, None);
        let (code, log) = told_by_a_start_that_could_not_run(id, std::io::ErrorKind::NotFound);
        assert_eq!(code, 127, "{who}");
        assert!(log.over && !did_not_open(&log), "{who}: a new Thread that never came up is a band, and no card of a session that did not open");
        // The quiet note of what could not be run settles it whether or not the program is on this computer's PATH.
        assert_eq!(ended_from_log(&log, Some(&command)), Ended { code: Some(127), why: Why::NotInstalled }, "{who}");
        // What is not there is Node's launcher for the agents that go through one, and that is what the words say; for the others it is the agent.
        let reason = not_installed_reason(who, Some(127), Some(&command));
        if line_of(id)[0] == "npx" {
            assert_eq!(reason, crate::welcome::plan::node_words(&[who]), "{who}: it is Node.js that is not there");
        } else {
            assert_eq!(reason, format!("{who} is not installed"), "{who}");
        }
        // A way to install is shown where the card has one for this system, and a card that has none shows none and has the one way that is left: to try again.
        let on_here = !crate::vendors::windows::install_here(spec).is_empty() || crate::vendors::windows::words_here(spec).is_some();
        let has_install = install_line_of(who, Some(&command)).is_some() || install_words_of(who, Some(&command)).is_some();
        assert_eq!(has_install, on_here, "{who}: the window shows how to install where the card says how");
        let buttons = state_buttons_of(DeadEnd::NotInstalled, who, has_install, true, false, true);
        // Mended to the new fact: where the card says how to install the program, putting it there is the first way (the window draws the button that types for a line only), and `Try again` is the first where it does not.
        let first = if has_install { DeadEndButton::InstallInTerminal } else { DeadEndButton::TryAgain };
        assert_eq!(buttons.first(), Some(&first), "{who}: {buttons:?}");
        assert!(buttons.contains(&DeadEndButton::TryAgain), "{who}: `Try again` stays: {buttons:?}");
        assert!(!buttons.contains(&DeadEndButton::OpenInTerminal) && !buttons.contains(&DeadEndButton::ResumeThread), "{who}: nothing that needs the program is offered: {buttons:?}");
        assert_eq!(buttons.contains(&DeadEndButton::ShowInstall), has_install, "{who}: {buttons:?}");
    }
}

#[test]
fn a_program_that_is_there_and_may_not_be_run_is_stopped_with_its_code_for_every_agent_and_is_no_install() {
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-denied");
    home.make_the_screen();
    for id in AGENTS {
        let who = id.spec().display_name;
        let (code, log) = told_by_a_start_that_could_not_run(id, std::io::ErrorKind::PermissionDenied);
        assert_eq!(code, 126, "{who}");
        // The program is there (the pane's command names one that is): it ended, with the code that the start told, and the way back is the agent's own screen.
        let command = command_of(id, Some(&crate::testkit::program_that_is_there()));
        assert_eq!(ended_from_log(&log, Some(&command)), Ended { code: Some(126), why: Why::Stopped }, "{who}");
        assert_eq!(ended_line(who, Some(126), Why::Stopped), format!("{who} stopped (exit code 126)"));
        assert_eq!(ended_details_in(&log), [format!("cursio: acp: cannot run {}: permission was denied", line_of(id)[0])], "{who}: the cause is behind Details, in words");
        let buttons = state_buttons_of(DeadEnd::Stopped, who, true, false, false, true);
        assert_eq!(buttons, [DeadEndButton::ResumeThread, DeadEndButton::OpenInTerminal], "{who}");
    }
}

#[test]
fn a_program_that_ran_and_ended_before_the_session_is_a_band_with_its_code_and_what_it_printed_for_every_agent() {
    for id in AGENTS {
        let who = id.spec().display_name;
        let command = command_of(id, Some(&crate::testkit::program_that_is_there()));
        // A flag that the agent dropped (it prints its usage and exits), and an end right after `initialize`, with a code and with none.
        for (said, printed, code) in [
            ("the agent ended (exit code 2); the first it printed was: error: unknown option '--acp'", Some("error: unknown option '--acp'\nUsage: agent [options] [command]"), Some(2)),
            ("the agent ended (exit code 1)", None, Some(1)),
            ("the agent ended", None, None),
        ] {
            let mut events = vec![bad(said)];
            events.extend(printed.map(quiet));
            events.push(Event::Over);
            let log = log_of(id, None, events);
            assert!(log.over && !did_not_open(&log), "{who}: {said}");
            assert_eq!(ended_from_log(&log, Some(&command)), Ended { code, why: Why::Stopped }, "{who}: {said}");
            assert_eq!(exit_code_in(&log), code, "{who}: {said}");
            let behind_details: Vec<String> = printed.map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default();
            assert_eq!(ended_details_in(&log), behind_details, "{who}: what it printed is behind Details");
            let plain = plain_error(said);
            assert!(plain.line.starts_with("The agent ended"), "{who}: {plain:?}");
            assert_eq!(plain.action, Some(Action::TryAgain), "{who}: {plain:?}");
        }
    }
}

#[test]
fn a_start_that_was_given_up_on_is_one_sentence_that_names_the_agent_and_a_card_with_words_of_its_own_says_them_for_every_agent() {
    for id in AGENTS {
        let who = id.spec().display_name;
        let command = command_of(id, Some(&crate::testkit::program_that_is_there()));
        let own = id.spec().acp_quirks.silent_start_note();
        let words = own.unwrap_or(QUESTION);
        let log = log_of(id, None, vec![bad(words), Event::Over]);
        let plain = plain_error(words);
        assert_eq!(plain.action, Some(Action::TryAgain), "{who}: {plain:?}");
        match own {
            None => {
                assert_eq!(ended_from_log(&log, Some(&command)), Ended { code: None, why: Why::TimedOut }, "{who}: {words}");
                assert_eq!(ended_line(who, None, Why::TimedOut), format!("{who} did not start in time"));
                assert_eq!(reason_line(who, words), format!("{who} did not start in time"), "{who}: the card says the same words as the band");
            }
            Some(note) => {
                // The agent's own words are said as they are (they name the agent, and what to do), and the band says that it stopped.
                assert_eq!(ended_from_log(&log, Some(&command)), Ended { code: None, why: Why::Stopped }, "{who}: {words}");
                assert_eq!(plain.line, note.split_once(". ").map_or(note.trim_end_matches('.'), |(first, _)| first), "{who}: {plain:?}");
                assert!(plain.details.contains(note), "{who}: the rest of the words are behind Details: {plain:?}");
            }
        }
    }
}

#[test]
fn a_session_that_cannot_be_gone_back_to_is_a_card_of_the_agents_own_words_with_try_again_for_every_agent() {
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-gone");
    home.make_the_screen();
    for id in AGENTS {
        let who = id.spec().display_name;
        let log = log_of(id, Some("sess-gone"), vec![bad("no session: Resource not found"), Event::Over]);
        assert!(did_not_open(&log), "{who}");
        let said = describe_with(&state_of(&log, None, false), who, None);
        // Since the table of causes decides the line of a failure by the form of what the agent said, `no session: Resource not found` is the ONE cause
        // `SessionGone`: the card says it in the Thread's own voice with the agent's name, and the agent's own words are behind Details (one line).
        // Mended to the new fact: the title of the card names the agent.
        assert!(said.starts_with(&format!("failed: {who} did not open this Thread: {who} no longer has the earlier messages")), "{who}: {said}");
        assert!(said.ends_with("[1 lines]"), "{who}: the agent's own words stand behind Details: {said}");
        assert_eq!(state_buttons_of(DeadEnd::DidNotOpen, who, false, false, false, true), [DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal], "{who}");
    }
}

#[gpui_kit::test]
fn the_card_of_a_session_that_cannot_be_gone_back_to_is_drawn_with_the_buttons_that_work_for_each_agent(cx: &mut TestAppContext) {
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-card");
    home.make_the_screen();
    for id in AGENTS {
        let who = id.spec().display_name;
        let told = vec![
            Event::Reset,
            Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: Some("sess-gone".into()) },
            bad("no session: Resource not found"),
            Event::Over,
        ];
        let room = room_of(cx, true, told);
        let seen = spots(cx, room.handle);
        for name in ["chat-state-card", "chat-state-reason", "chat-state-retry", "chat-state-terminal"] {
            assert!(seen.contains_key(name), "{who}: {name} is not drawn: {seen:?}");
        }
        assert!(!seen.contains_key("chat-ended-install"), "{who}: a program that ran is not one to install: {seen:?}");
        drop(room);
    }
}

/// What the agent's program says when it speaks another version of the protocol than Cursio does (`Engine::initialized`), and when it says none.
const TOO_OLD: &str = "the agent speaks version 2 of the Agent Client Protocol; Cursio speaks 1";
const NO_VERSION: &str = "the agent did not say which version of the Agent Client Protocol it speaks";

/// The buttons of the card that a Thread of `id` that was asked for a session and did not open draws for what the start `said`: the words as the card reads them (`state_of`).
fn card_buttons(id: VendorId, said: &str, local: bool) -> Vec<DeadEndButton> {
    let who = id.spec().display_name;
    let log = log_of(id, Some("sess-gone"), vec![bad(said), Event::Over]);
    let State::Failed { words, .. } = state_of(&log, None, false) else { panic!("{who}: a card of a Thread that did not open: {said}") };
    start_buttons(DeadEnd::DidNotOpen, who, &words, false, false, is_held_failure(&words), local)
}

#[test]
fn a_session_that_the_agent_no_longer_has_offers_a_new_thread_between_try_again_which_asks_for_the_same_one_and_the_screen_for_every_agent() {
    // b2231: `Try again` goes back to the session that is gone, and fails the same way. The new Thread is the way on that works, and it is offered besides.
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-gone-new");
    home.make_the_screen();
    for id in AGENTS {
        let who = id.spec().display_name;
        assert_eq!(card_buttons(id, "no session: Resource not found", true), [DeadEndButton::TryAgain, DeadEndButton::NewThread, DeadEndButton::OpenInTerminal], "{who}");
        // The agent's own sentences for it (`is_session_gone`) are the same cause, and so is a named session that is not there.
        for said in ["Session not found", "no conversation found with that id", "Session \"sess-gone\" does not exist"] {
            assert!(card_buttons(id, said, true).contains(&DeadEndButton::NewThread), "{who}: {said}");
        }
        // A Thread of another computer is begun anew on it, as `/new` does: the way is offered there too.
        assert!(card_buttons(id, "no session: Resource not found", false).contains(&DeadEndButton::NewThread), "{who}: another computer");
        // What is not a session that is gone has no new Thread to offer: a session that another program holds is gone back to as a copy, and a program that ended or was slow to start has its own.
        for said in ["session is in use by another process", "the agent ended (exit code 2)", QUESTION, TOO_OLD] {
            assert!(!card_buttons(id, said, true).contains(&DeadEndButton::NewThread), "{who}: {said}");
        }
    }
}

#[test]
fn a_program_too_old_for_cursio_and_a_program_that_is_not_there_with_no_way_to_install_it_offer_the_agents_page_besides_try_again() {
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-open-agents");
    home.make_the_screen();
    for id in AGENTS {
        let who = id.spec().display_name;
        // b2232: the program speaks version 2, or none: the page of Agents says the floor, so it is offered right after `Try again`.
        for said in [TOO_OLD, NO_VERSION] {
            assert_eq!(card_buttons(id, said, true), [DeadEndButton::TryAgain, DeadEndButton::OpenAgents, DeadEndButton::OpenInTerminal], "{who}: {said}");
            // That page is the one of this computer: a Thread of another one is not sent to it.
            assert!(!card_buttons(id, said, false).contains(&DeadEndButton::OpenAgents), "{who}: {said}: another computer");
        }
        // A band of a new Thread whose program stopped for the same words has it too, and a band of any other stop has not.
        assert_eq!(start_buttons(DeadEnd::Stopped, who, TOO_OLD, false, false, false, true), [DeadEndButton::ResumeThread, DeadEndButton::OpenAgents, DeadEndButton::OpenInTerminal], "{who}");
        assert!(!start_buttons(DeadEnd::Stopped, who, "the agent ended (exit code 2)", false, false, false, true).contains(&DeadEndButton::OpenAgents), "{who}");
    }
    // A program that is not there, and a card with no line or words that say how to get it: `Try again` was all there was. Mended to the new fact (the real look of 2026-11-21, item 4): dsh's card was the
    // last that had neither and has its npm line now, so no card of the matrix is in this case; the flag says it, and the name is a label (the window test below draws it for a program that no card names).
    assert_eq!(start_buttons(DeadEnd::NotInstalled, "dsh", "dsh is not installed", false, true, false, true), [DeadEndButton::TryAgain, DeadEndButton::OpenAgents]);
    assert_eq!(
        state_buttons_of(DeadEnd::NotInstalled, "dsh", false, true, false, true),
        [DeadEndButton::TryAgain],
        "the buttons of the kind are as they were: the one that the cause adds is `start_buttons`' own"
    );
    // Where the card does say how to install it, that is the way on, and the page is not offered besides.
    for id in AGENTS {
        let who = id.spec().display_name;
        let command = command_of(id, None);
        if install_line_of(who, Some(&command)).is_some() || install_words_of(who, Some(&command)).is_some() {
            let buttons = start_buttons(DeadEnd::NotInstalled, who, &format!("{who} is not installed"), true, true, false, true);
            assert!(!buttons.contains(&DeadEndButton::OpenAgents), "{who}: {buttons:?}");
        }
    }
    // A Thread of another computer is not sent to the page of this one for a program that is not there.
    assert_eq!(start_buttons(DeadEnd::NotInstalled, "dsh", "dsh is not installed", false, true, false, false), [DeadEndButton::TryAgain]);
}

#[gpui_kit::test]
fn the_cards_that_got_a_second_way_draw_it_and_a_press_on_it_says_so(cx: &mut TestAppContext) {
    let home = crate::testkit::vendors::dsh::TestHome::new("start-matrix-second-way");
    home.make_the_screen();
    let hello = |who: &str, session: Option<&str>| Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: session.map(str::to_string) };
    // An agent whose program is not there and whose way to install it is not known: the engine's own frames for a start that could not run it, in a pane that was started with its line. Mended to the new fact
    // (the real look of 2026-11-21, item 4): this was dsh, the last card with no line to install it; its card has the npm line now and the band shows how to install it (and no Agents page besides), so the
    // case is a program that no card names.
    let program = "/nonexistent/mine";
    let command = format!("\"$CURSIO_BIN\" acp --name \"Mine\" -- {program} acp");
    let args: Vec<String> = ["--name", "Mine", "--", program, "acp"].into_iter().map(str::to_string).collect();
    let options = parse_acp_args(&args, true, true, 80).expect("the card's line is one that `cursio acp` reads");
    let (_, _, not_there) = spawn_failure_events(&options, program, &std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory (os error 2)"));
    // A session that is gone, a program that is too old, and a program that is not there and has no way to install it: who, what the engine said, the line the pane
    // was started with, the button, and what a press on it says.
    type Case = (&'static str, Vec<Event>, Option<String>, &'static str, Way);
    let cases: [Case; 3] = [
        ("Claude Code", vec![Event::Reset, hello("Claude Code", Some("sess-gone")), bad("no session: Resource not found"), Event::Over], None, "chat-state-new-thread", Way::NewThread),
        ("Codex", vec![Event::Reset, hello("Codex", Some("sess-old")), bad(TOO_OLD), Event::Over], None, "chat-state-open-agents", Way::OpenAgents),
        ("Mine", Vec::new(), Some(command), "chat-state-open-agents", Way::OpenAgents),
    ];
    for (who, told, command, button, way) in cases {
        let room = room_of(cx, true, told);
        if let Some(command) = &command {
            cx.update(|cx| {
                room.terminal.update(cx, |terminal, cx| {
                    terminal.started_as(command);
                    terminal.hears(&not_there, cx);
                });
            });
        }
        let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
        cx.update(|cx| {
            let asked = asked.clone();
            cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
        });
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-state-card") && seen.contains_key("chat-state-retry"), "{who}: {seen:?}");
        assert!(seen.contains_key(button), "{who}: {button} is drawn: {seen:?}");
        assert!(seen["chat-state-retry"][0] < seen[button][0], "{who}: after Try again: {seen:?}");
        click(cx, room.handle, button);
        assert_eq!(*asked.borrow(), vec![way], "{who}");
        drop(room);
    }
}
