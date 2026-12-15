//! The bad days of the thirteen agents as the Thread words them: an agent that has lost its login, whose program is not there, or that speaks another version of the protocol is told in the
//! same shape for every card, with the agent named and the one thing to do first. The stand-in is a table of shapes, never an agent; what a person sees of it is `window_tests::bad_day_cards`.

use super::*;
#[cfg(unix)]
use crate::testkit::thread_states::ended::node_way_in;
use crate::thread_states::ended::{DeadEnd, DeadEndButton, Ended, Why, ended_line, install_line_of, plain_here, says_no_node, state_buttons_of, stopped_line};

/// What an agent that has lost its login says in the middle of a turn, in the three forms that the table of causes reads as a sign-in: a status, a kind, and a sentence with no code (Codex's
/// refresh token that was used up).
const SIGNED_OUT: [&str; 3] = [
    "HTTP 401 Unauthorized",
    "authentication_error: invalid x-api-key",
    "Your access token could not be refreshed because your refresh token was already used. Please log out and sign in again.",
];

#[test]
fn a_sign_in_that_is_wanted_names_the_agent_on_the_card_of_every_card() {
    // dsh's screen is looked for in its home, which is a folder made for the test and never the home of the person who runs it.
    let _home = crate::testkit::vendors::dsh::TestHome::new("bad-days-sign-in");
    let mut shapes = std::collections::BTreeSet::new();
    for &id in crate::testkit::vendors::all() {
        let who = id.spec().display_name;
        for said in SIGNED_OUT {
            let plain = plain_here(plain_error(said), who, true);
            assert!(plain.line.contains(who), "{who}: the card names the agent: {}", plain.line);
            assert_eq!(plain.action, Some(Action::SignIn), "{who}: {said}");
            shapes.insert(plain.line.replace(who, "{agent}"));
        }
    }
    assert_eq!(shapes.len(), 1, "the same event is worded the same for every agent: {shapes:?}");
    // A Thread that has no name yet keeps the sentence that has none.
    assert!(plain_here(plain_error(SIGNED_OUT[0]), "", true).line == tr!(super::words::NOT_SIGNED_IN));
}

#[test]
fn a_program_that_is_not_there_leads_with_putting_it_there_wherever_its_card_has_a_line_to_type() {
    let _home = crate::testkit::vendors::dsh::TestHome::new("bad-days-not-installed");
    for &id in crate::testkit::vendors::all() {
        let who = id.spec().display_name;
        let has_install = install_line_of(who, None).is_some();
        let here = state_buttons_of(DeadEnd::NotInstalled, who, has_install, true, false, true);
        let first = if has_install { DeadEndButton::InstallInTerminal } else { DeadEndButton::TryAgain };
        assert_eq!(here.first(), Some(&first), "{who}: {here:?}");
        assert!(here.contains(&DeadEndButton::TryAgain), "{who}: Try again stays: {here:?}");
        // A Thread of another computer is shown the line and is not given the tab that types it: `Try again` stays the first way there.
        let far = state_buttons_of(DeadEnd::NotInstalled, who, has_install, true, false, false);
        assert_eq!(far.first(), Some(&DeadEndButton::TryAgain), "{who}: {far:?}");
        assert!(!far.contains(&DeadEndButton::InstallInTerminal), "{who}: {far:?}");
    }
}

#[test]
fn a_program_of_another_protocol_version_is_told_as_newer_or_older_with_the_agent_named_for_every_card() {
    use crate::acp::PROTOCOL;
    let said = |theirs: u64| format!("the agent speaks version {theirs} of the Agent Client Protocol; Cursio speaks {PROTOCOL}");
    const NONE: &str = "the agent did not say which version of the Agent Client Protocol it speaks";
    for &id in crate::testkit::vendors::all() {
        let who = id.spec().display_name;
        let (newer, older) = (reason_line(who, &said(PROTOCOL + 1)), reason_line(who, &said(PROTOCOL - 1)));
        assert!(newer.contains(who) && older.contains(who), "{who}: both name the agent: {newer} / {older}");
        assert_ne!(newer, older, "{who}: newer and older are told apart");
        assert_eq!(reason_line(who, NONE), older, "{who}: a program that says no version is told as the older");
    }
    // A Thread with no name yet says it as well, and leaves no hole of the template in the line.
    assert!(!reason_line("", &said(PROTOCOL + 1)).contains('{'));
    // Words that are no version's are not this line.
    assert_eq!(crate::thread_states::program_version_line("Codex", "the agent ended (exit code 2)"), None);
}

#[test]
fn a_program_that_found_no_node_says_so_in_the_band_and_a_missing_file_does_not() {
    let said = |text: &str| vec![text.to_string()];
    // The words of the `env` of a Mac, of GNU, of dash, of bash and of zsh for a launcher that asks for Node.js and does not get it.
    for line in [
        "env: node: No such file or directory",
        "/usr/bin/env: \u{2018}node\u{2019}: No such file or directory",
        "sh: 1: node: not found",
        "bash: line 1: node: command not found",
        "zsh: command not found: node",
    ] {
        assert!(says_no_node(&said(line)), "{line}");
    }
    // A file that is missing, another program, a module and a word that only begins with `node` are none of it.
    for line in [
        "Error: ENOENT: no such file or directory, open '/home/me/node_modules/x/index.js'",
        "node: bad option: --foo",
        "Error: Cannot find module 'node-fetch'",
        "gemini: command not found",
        "env: python3: No such file or directory",
        "nodejs: not found",
    ] {
        assert!(!says_no_node(&said(line)), "{line}");
    }
    let ended = Ended { code: Some(127), why: Why::Stopped };
    let env = said("env: node: No such file or directory");
    for &id in crate::testkit::vendors::all() {
        let who = id.spec().display_name;
        assert_eq!(stopped_line(who, &ended, &env), crate::welcome::plan::node_words(&[who]), "{who}");
        // The same end with nothing printed, or with another code, or that is another kind of end, keeps its line.
        assert_eq!(stopped_line(who, &ended, &[]), ended_line(who, Some(127), Why::Stopped), "{who}");
        let other = Ended { code: Some(1), why: Why::Stopped };
        assert_eq!(stopped_line(who, &other, &env), ended_line(who, Some(1), Why::Stopped), "{who}");
        let not_there = Ended { code: Some(127), why: Why::NotInstalled };
        assert_eq!(stopped_line(who, &not_there, &env), ended_line(who, Some(127), Why::NotInstalled), "{who}");
    }
    assert_eq!(stopped_line("", &ended, &env), crate::welcome::plan::node_words(&["the agent"]));
}

#[test]
fn the_reason_of_a_thread_that_ended_says_that_node_js_was_not_found_where_the_program_printed_that_its_launcher_did_not_find_it() {
    use crate::thread_states::ended::ended_reason;
    let env = vec!["env: node: No such file or directory".to_string()];
    let ended = Ended { code: Some(127), why: Why::Stopped };
    for &id in crate::testkit::vendors::all() {
        let who = id.spec().display_name;
        // The band reads the lines that the program printed and says what is missing (`stopped_line`); the one line of the state and the card of a side say the same.
        assert_eq!(ended_reason(who, &ended, None, &env), stopped_line(who, &ended, &env), "{who}");
        assert_eq!(ended_reason(who, &ended, None, &env), crate::welcome::plan::node_words(&[who]), "{who}");
        // With no such line it is the code that a program of the person's stopped with, as it was.
        assert_eq!(ended_reason(who, &ended, None, &[]), ended_line(who, Some(127), Why::Stopped), "{who}");
        let other = Ended { code: Some(1), why: Why::Stopped };
        assert_eq!(ended_reason(who, &other, None, &env), ended_line(who, Some(1), Why::Stopped), "{who}: only the code 127 is a launcher that found no Node.js");
        // A program that is not there, and one that is too old, are said as they were: the printed lines change nothing for them.
        let not_there = Ended { code: Some(127), why: Why::NotInstalled };
        assert_eq!(ended_reason(who, &not_there, None, &env), ended_line(who, Some(127), Why::NotInstalled), "{who}");
        let old = Ended { code: Some(2), why: Why::NotReady(crate::adapters::Reason::OldProgram) };
        assert_eq!(ended_reason(who, &old, None, &env), ended_line(who, Some(2), old.why), "{who}");
    }
    let said = describe_with_command(&State::Ended(ended.clone()), "Gemini CLI", None, None, &env);
    assert_eq!(said, format!("ended: {}", crate::welcome::plan::node_words(&["Gemini CLI"])), "what a script reads of the state");
    assert_eq!(describe_with_command(&State::Ended(ended), "Gemini CLI", None, None, &[]), "ended: Gemini CLI stopped (exit code 127)");
}

/// What `cursio acp` leaves in a Thread whose program ended before it was up: the engine's words of an agent that ended, with the first line that it printed, and what it printed after.
fn ended_printing(who: &str, first: &str, rest: &str, ready: bool) -> crate::chat::ChatLog {
    use crate::chat::Event;
    let mut log = crate::chat::ChatLog::default();
    for event in [
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/w".into(), ready, session: None },
        Event::Note { text: format!("the agent ended (exit code 2); the first it printed was: {first}"), bad: true },
        Event::Note { text: rest.to_string(), bad: false },
        Event::Over,
    ] {
        log.apply(event);
    }
    log
}

/// The line that a pane of the card is started with, and the first word of its own start line that a parser could say it does not know (`None` for a card that starts through an npm adapter, or
/// whose line has no such word).
fn start_of(spec: &crate::vendors::VendorSpec) -> Option<(String, String)> {
    let default = spec.default_acp_command?;
    let argv: Vec<String> = default.split_whitespace().map(str::to_string).collect();
    if argv.first().is_some_and(|program| crate::adapters::runs_on_node(program)) || crate::adapters::adapter_for(&argv).is_some() {
        return None;
    }
    let word = default.split_whitespace().skip(1).map(|word| word.trim_start_matches('-')).find(|word| word.len() >= 3)?;
    Some((format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {default}", spec.display_name), word.to_string()))
}

#[test]
fn a_parser_that_does_not_know_a_word_of_the_cards_own_line_says_the_program_is_too_old_for_its_thread() {
    use crate::adapters::Reason;
    use crate::thread_states::ended::ended_from_log;
    let mut tried = 0;
    for &id in crate::testkit::vendors::all() {
        let spec = id.spec();
        let Some((command, word)) = start_of(spec) else { continue };
        tried += 1;
        let who = spec.display_name;
        let old = Why::NotReady(Reason::OldProgram);
        // The words of the parsers, each with the word as it quotes it: on the first line that the program printed, or after a usage that comes first.
        for first in [
            format!("error: unrecognized subcommand '{word}'"),
            format!("error: unknown option '--{word}'"),
            format!("error: unexpected argument '--{word}' found"),
            format!("Error: unknown command \"{word}\" for \"tool\""),
            format!("Unknown arguments: {word}"),
        ] {
            let ended = ended_from_log(&ended_printing(who, &first, "", false), Some(command.as_str()));
            assert_eq!(ended.why, old, "{who}: {first}");
            assert_eq!(stopped_line(who, &ended, &[]), ended_line(who, ended.code, ended.why), "{who}: {first}");
            assert_ne!(stopped_line(who, &ended, &[]), ended_line(who, ended.code, Why::Stopped), "{who}: it is not the line of a program that stopped: {first}");
        }
        let later = ended_printing(who, "usage: tool [-h] command", &format!("tool: error: argument command: invalid choice: '{word}' (choose from 'chat')"), false);
        assert_eq!(ended_from_log(&later, Some(command.as_str())).why, old, "{who}: the parser's line came after the usage");
        // Where the program printed words of the same kind about another word, or no parser's words about this one, it is no program too old.
        for first in [
            "error: unknown option '--verbose'".to_string(),
            format!("error: {word} failed to start"),
            format!("error: unknown command \"{word}-daemon\""),
            "Error: connect ECONNREFUSED 127.0.0.1:8080".to_string(),
        ] {
            assert_eq!(ended_from_log(&ended_printing(who, &first, "", false), Some(command.as_str())).why, Why::Stopped, "{who}: {first}");
        }
        // A Thread that came up and then ended is a program that stopped, a line of a person's own is theirs, and a command that is not known has no card to read the line from.
        let said = format!("error: unrecognized subcommand '{word}'");
        assert_eq!(ended_from_log(&ended_printing(who, &said, "", true), Some(command.as_str())).why, Why::Stopped, "{who}: it was up");
        let own = format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- my-wrapper {word}");
        assert_eq!(ended_from_log(&ended_printing(who, &said, "", false), Some(own.as_str())).why, Why::Stopped, "{who}: its own line");
        assert_eq!(ended_from_log(&ended_printing(who, &said, "", false), None).why, Why::Stopped, "{who}: no command");
    }
    assert!(tried >= 6, "the cards that start with their own program are read: {tried}");
}

#[test]
fn a_program_too_old_for_its_thread_that_has_no_line_to_update_it_is_sent_to_the_page_of_agents_after_try_again() {
    use crate::adapters::Reason;
    use crate::thread_states::ended::{old_program_way, update_line_for};
    let old = Why::NotReady(Reason::OldProgram);
    for &id in crate::testkit::vendors::all() {
        let spec = id.spec();
        let Some(default) = spec.default_acp_command else { continue };
        let who = spec.display_name;
        let command = format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- {default}");
        let before = vec![DeadEndButton::ResumeThread, DeadEndButton::OpenInTerminal, DeadEndButton::CloseTab];
        let mut ways = before.clone();
        old_program_way(&mut ways, old, who, Some(command.as_str()), true);
        if update_line_for(who, Some(command.as_str())).is_some() {
            assert_eq!(ways, before, "{who}: its own line updates it, and that is the first way");
        } else {
            assert_eq!(ways, vec![DeadEndButton::ResumeThread, DeadEndButton::OpenAgents, DeadEndButton::OpenInTerminal, DeadEndButton::CloseTab], "{who}");
        }
        // Not twice, not for a Thread of another computer, and not for any other end.
        let mut again = ways.clone();
        old_program_way(&mut again, old, who, Some(command.as_str()), true);
        assert_eq!(again, ways, "{who}: once");
        let mut far = before.clone();
        old_program_way(&mut far, old, who, Some(command.as_str()), false);
        assert_eq!(far, before, "{who}: another computer's");
        let mut other = before.clone();
        old_program_way(&mut other, Why::Stopped, who, Some(command.as_str()), true);
        assert_eq!(other, before, "{who}: a program that stopped");
        old_program_way(&mut other, Why::NotReady(Reason::Offline), who, Some(command.as_str()), true);
        assert_eq!(other, before, "{who}: another reason");
    }
}

/// One computer: a folder that holds the programs it is given and is the only folder a program is looked for in.
#[cfg(unix)]
fn computer(name: &str, programs: &[&str]) -> (crate::testkit::scratch::Scratch, Vec<std::path::PathBuf>) {
    let root = crate::testkit::scratch::Scratch::new(name);
    root.create();
    for program in programs {
        crate::testkit::stage::executable(&root.join(program), "#!/bin/sh\nexit 0\n");
    }
    let dirs = vec![root.path().to_path_buf()];
    (root, dirs)
}

#[cfg(unix)]
#[test]
fn a_thread_whose_node_is_missing_is_offered_the_line_that_puts_it_there_only_where_homebrew_is() {
    use crate::testkit::welcome::plan::node_install_line_in;
    let (_with, with_brew) = computer("bad_days_node_brew", &["brew"]);
    assert!(node_install_line_in(&with_brew).is_some_and(|line| line.starts_with("brew ") && line.contains("node")), "{:?}", node_install_line_in(&with_brew));
    let (_none, nothing) = computer("bad_days_node_nothing", &[]);
    assert_eq!(node_install_line_in(&nothing), None);
    // A computer that has Node's own programs and no Homebrew has no line either: the line is Homebrew's.
    let (_node, with_node) = computer("bad_days_node_only", &["node", "npx"]);
    assert_eq!(node_install_line_in(&with_node), None);
}

#[cfg(unix)]
#[test]
fn the_band_of_a_program_that_found_no_node_has_the_line_that_puts_it_there_only_where_homebrew_is_and_for_that_end_alone() {
    let (_with, with_brew) = computer("bad_days_band_brew", &["brew"]);
    let (_none, nothing) = computer("bad_days_band_nothing", &[]);
    let env = vec!["env: node: No such file or directory".to_string()];
    let ended = Ended { code: Some(127), why: Why::Stopped };
    assert_eq!(node_way_in(&ended, &env, true, &with_brew), Some("brew install node"));
    // Where Homebrew is not the words name the address and nothing is typed; a Thread of another computer is not given a tab of this one.
    assert_eq!(node_way_in(&ended, &env, true, &nothing), None);
    assert_eq!(node_way_in(&ended, &env, false, &with_brew), None);
    // Another code, another kind of end, a program that printed nothing of the kind and one that printed a missing file are none of it.
    assert_eq!(node_way_in(&Ended { code: Some(1), why: Why::Stopped }, &env, true, &with_brew), None);
    assert_eq!(node_way_in(&Ended { code: Some(127), why: Why::NotInstalled }, &env, true, &with_brew), None);
    assert_eq!(node_way_in(&ended, &[], true, &with_brew), None);
    let missing_file = vec!["Error: ENOENT: no such file or directory, open '/home/me/node_modules/x/index.js'".to_string()];
    assert_eq!(node_way_in(&ended, &missing_file, true, &with_brew), None);
}

#[gpui_kit::test]
fn the_card_of_a_thread_whose_node_is_missing_has_the_button_that_types_the_line_where_the_computer_has_one(cx: &mut gpui_kit::TestAppContext) {
    use std::{cell::RefCell, rc::Rc};
    // The line is Homebrew's, so what the card draws is read off the computer the test runs on: the button is there where there is a line to type, and nowhere else.
    let line = crate::welcome::plan::node_install_line();
    for command in [
        "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp",
        "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-2 -- npx -y @agentclientprotocol/codex-acp",
    ] {
        let room = super::window_tests::room_of(cx, true, Vec::new());
        cx.update(|cx| {
            room.terminal.update(cx, |terminal, cx| {
                terminal.started_as(command);
                terminal.command_over(Some(127), cx);
            });
        });
        let seen = super::window_tests::spots(cx, room.handle);
        assert_eq!(seen.contains_key("chat-state-install-node"), line.is_some(), "{command}: {seen:?}");
        if let Some(line) = line {
            let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
            cx.update(|cx| {
                let asked = asked.clone();
                cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
            });
            super::window_tests::click(cx, room.handle, "chat-state-install-node");
            assert_eq!(*asked.borrow(), vec![Way::TypeInstall(line.to_string())], "{command}: the line, whole, and nothing else is asked");
        }
        drop(room);
    }
}

/// What is drawn in the room of a Thread of `who` that was asked for a session on this computer, started with `command`, and whose program ended telling `told`. The window is let go of at the end.
fn card_names(cx: &mut gpui_kit::TestAppContext, who: &str, command: &str, told: Vec<crate::chat::Event>) -> Vec<String> {
    use crate::chat::Event;
    let mut events = vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/tmp/proj".into(), ready: false, session: Some("older-session".into()) }];
    events.extend(told);
    let room = super::window_tests::room_of(cx, true, events);
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.remember_chat_command(Some(command.to_string()));
            cx.notify();
        })
    });
    super::window_tests::spots(cx, room.handle).into_keys().collect()
}

#[gpui_kit::test]
fn the_card_of_a_session_that_a_program_too_old_for_its_start_line_could_not_go_back_to_has_the_page_of_agents_and_no_other_card_has_it(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::Event;
    let spec = crate::vendors::by_key("gemini").expect("a card that starts with its own program").spec();
    let (command, word) = start_of(spec).expect("its start line has a word that an older program does not know");
    let who = spec.display_name;
    let ended = |first: String| {
        vec![Event::Note { text: format!("the agent ended (exit code 2); the first it printed was: {first}"), bad: true }, Event::Over]
    };
    let has = |names: &[String], name: &str| names.iter().any(|seen| seen == name);
    // The parser's words about a word of the card's own line: the card says the program is too old and has the page of agents after `Try again`.
    let old = card_names(cx, who, &command, ended(format!("error: unrecognized subcommand '{word}'")));
    for name in ["chat-state-card", "chat-state-retry", "chat-state-open-agents"] {
        assert!(has(&old, name), "{who}: {name} is not drawn: {old:?}");
    }
    // The same Thread that ended with words that no parser says of its line is no program too old, and has the ways that it had.
    let other = card_names(cx, who, &command, ended("Error: connect ECONNREFUSED 127.0.0.1:8080".to_string()));
    assert!(has(&other, "chat-state-retry") && !has(&other, "chat-state-open-agents"), "{who}: {other:?}");
}

#[test]
fn what_copy_details_copies_is_the_reason_and_the_words_behind_details_and_nothing_else() {
    let lines = vec!["error: unknown option '--acp'".to_string(), "Usage: agent [options]".to_string()];
    assert_eq!(details_to_copy("This agent is too old", &lines), "This agent is too old\n\nerror: unknown option '--acp'\nUsage: agent [options]");
    // Nothing behind `Details`: the reason alone. No reason: the words alone. Neither: nothing.
    assert_eq!(details_to_copy(" This agent is gone \n", &[]), "This agent is gone");
    assert_eq!(details_to_copy("", &lines), lines.join("\n"));
    assert_eq!(details_to_copy("", &[]), "");
    // What a program printed may carry a key, and what is copied is pasted into a report: the secret is taken out and the words around it stay.
    let printed = vec!["request failed".to_string(), "Authorization: Bearer abcdefghij0123456789klmnop".to_string()];
    let copied = details_to_copy("This agent did not start", &printed);
    assert!(!copied.contains("abcdefghij0123456789klmnop"), "{copied}");
    assert!(copied.starts_with("This agent did not start\n\nrequest failed\nAuthorization: Bearer "), "{copied}");
}

#[gpui_kit::test]
fn the_card_of_a_start_with_words_behind_details_has_copy_details_and_the_press_copies_the_reason_and_the_words(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::Event;
    let said = "no session: Resource not found";
    let told = |said: &str| {
        vec![
            Event::Reset,
            Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("older-session".into()) },
            Event::Note { text: said.into(), bad: true },
            Event::Over,
        ]
    };
    let room = super::window_tests::room_of(cx, true, told(said));
    let seen = super::window_tests::spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-details") && seen.contains_key("chat-state-copy-details"), "the word that copies is there where Details is: {seen:?}");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    super::window_tests::click(cx, room.handle, "chat-state-copy-details");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the press copied something");
    // The card reads the words as the Thread keeps them (`failure_words`: without the engine's own prefix and without the id of the session).
    let words = failure_words(said, Some("older-session"));
    assert!(copied.starts_with(&reason_line("Claude Code", &words)), "the reason, as the card says it, comes first: {copied}");
    assert!(copied.contains("Resource not found"), "and the agent's words follow it: {copied}");
    drop(room);
    // A card with nothing behind `Details` has nothing to copy and no such word.
    let room = super::window_tests::room_of(cx, true, told("it stopped before it was up"));
    let seen = super::window_tests::spots(cx, room.handle);
    assert!(!seen.contains_key("chat-state-details") && !seen.contains_key("chat-state-copy-details"), "{seen:?}");
}

#[gpui_kit::test]
fn the_band_of_an_ended_thread_has_copy_details_under_the_words_that_details_opened_and_the_press_copies_the_line_and_the_words(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::Event;
    let told = |printed: &str| {
        let mut told = vec![Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }];
        if !printed.is_empty() {
            told.push(Event::Note { text: printed.into(), bad: false });
        }
        told.push(Event::Over);
        told
    };
    let room = super::window_tests::room(cx, true, "/w", told("boom: out of memory\nat run (agent.js:42:9)\nAuthorization: Bearer abcdefghij0123456789klmnop"));
    let seen = super::window_tests::spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-details") && !seen.contains_key("chat-ended-copy-details"), "shut, the band has the one word beside its buttons and no second: {seen:?}");
    super::window_tests::click(cx, room.handle, "chat-ended-details");
    let seen = super::window_tests::spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-detail-lines") && seen.contains_key("chat-ended-copy-details"), "open, the word that copies stands where the words are: {seen:?}");
    let (words, copy, band) = (seen["chat-ended-detail-lines"], seen["chat-ended-copy-details"], seen["chat-ended"]);
    assert!(copy[1] >= words[1] + words[3] - 0.5, "Copy details stands under the words that it copies: {words:?} {copy:?}");
    assert!(copy[0] + copy[2] <= band[0] + band[2] + 0.5 && copy[1] + copy[3] <= band[1] + band[3] + 0.5, "inside the band: {copy:?} in {band:?}");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    super::window_tests::click(cx, room.handle, "chat-ended-copy-details");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the press copied something");
    assert!(copied.starts_with("Claude Code stopped (exit code 3)\n\nboom: out of memory\nat run (agent.js:42:9)\n"), "the line of the band comes first and the program's words follow it: {copied}");
    assert!(!copied.contains("abcdefghij0123456789klmnop"), "what is copied is pasted into a report, so a secret in the program's words is taken out: {copied}");
    // The press did not shut `Details`: it is one word that copies, as the card's is.
    let after = super::window_tests::spots(cx, room.handle);
    assert!(after.contains_key("chat-ended-detail-lines"), "{after:?}");
    drop(room);
    // A band with nothing behind `Details` has nothing to copy and no such word.
    let room = super::window_tests::room(cx, true, "/w", told(""));
    let seen = super::window_tests::spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended") && !seen.contains_key("chat-ended-details") && !seen.contains_key("chat-ended-copy-details"), "{seen:?}");
}
