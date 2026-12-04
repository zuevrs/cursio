//! A Return typed into a pane (`\r`) ends a line as a new line (`\n`) does: the terminal makes the one of the other, and a shell runs what stands before it. The reader of a start
//! (`power::asked_by`) ends a command, and a comment, at an `\n` only, and takes an `\r` for a blank, so a comment that is ended by an `\r` hid the agent that stood after it
//! (`echo hi # note`, a Return, `claude --dangerously-skip-permissions`), and so did the words of `cursio acp`, which end at a `--`: a start that the cap refuses as two lines was let
//! through as one. A helper that asks for more power than its Manager has is refused whatever line end its lines have.

use super::power_cap::set_test_words;
use super::*;

/// The Manager (an agent's pane) and the plain shell where a person typed (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const MANAGER: u32 = 3030;
const SHELL: u32 = 3031;

/// A Manager that asks before it acts: whatever asks for more is refused.
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];

const HIDDEN: [&str; 4] = ["echo hi # a comment", "cursio acp --name x", "cd work", "echo hi"];

fn server() -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _shell = server.add_test_shell(SHELL);
    set_test_words(MANAGER, SAFE);
    server
}

fn launch_of(input: String) -> Launch {
    Launch { cwd: None, name: None, input: Some(input), parent_pane: Some(MANAGER), idem: None, tab: false }
}

#[test]
fn a_start_is_refused_whichever_line_end_the_agent_stands_after() {
    let server = server();
    for before in HIDDEN {
        for end in ["\n", "\r", "\r\n"] {
            let line = format!("{before}{end}claude --dangerously-skip-permissions\r");
            let alone = server.check_power(&Request::Launch(launch_of(line.clone())));
            assert!(alone.is_err(), "a start of {line:?} was let through");
            let tabbed = server.check_power(&Request::OpenTab(wire::TabSpec { panes: vec![launch_of(line.clone())], ..wire::TabSpec::default() }));
            assert!(tabbed.is_err(), "a tab of {line:?} was let through");
        }
    }
}

#[test]
fn what_a_plugin_starts_is_refused_whichever_line_end_the_agent_stands_after() {
    let server = server();
    for before in HIDDEN {
        for end in ["\n", "\r", "\r\n"] {
            let line = format!("{before}{end}claude --dangerously-skip-permissions\r");
            let plain = Launch { parent_pane: None, ..launch_of(line.clone()) };
            assert!(server.check_plugin_power("demo", &plain).is_err(), "a start of {line:?} by a plugin that names no Manager was let through");
        }
    }
}

#[test]
fn what_is_typed_in_one_paste_is_refused_whichever_line_end_the_agent_stands_after() {
    let server = server();
    for before in HIDDEN {
        for end in ["\n", "\r", "\r\n"] {
            let text = format!("{before}{end}claude --dangerously-skip-permissions");
            let typed = typed_line::Typed::Text { text: &text, enter: true };
            let judged = server.check_plugin_typing("demo", SHELL, &typed);
            assert!(judged.is_err(), "{text:?} typed by a plugin was let through");
        }
    }
}

/// A paste that is too long to follow key by key is read whole (`typed_line`), with every Return that it has, so what the cap is given of it is one text that a Return may stand in.
#[test]
fn a_long_paste_is_refused_whichever_line_end_the_agent_stands_after() {
    let server = server();
    let long = "x".repeat(70_000);
    for end in ["\n", "\r", "\r\n"] {
        let text = format!("echo hi # {long}{end}claude --dangerously-skip-permissions");
        let typed = typed_line::Typed::Text { text: &text, enter: true };
        assert!(server.check_plugin_typing("demo", SHELL, &typed).is_err(), "a paste of {} bytes with {end:?} before the agent was let through for a plugin", text.len());
        // What an agent says with `Say` is read as `handle` reads it: as the line that the typing makes.
        let say = Request::Say { pane: SHELL, text: text.clone(), enter: true, from: Some(MANAGER), when_idle: false, force: false };
        let typing = server.typing_of(&say).expect("the pane is free").expect("a plain shell's line is followed");
        let line = Request::Say { pane: typing.pane, text: typing.text(), enter: false, from: Some(MANAGER), when_idle: false, force: false };
        assert!(server.check_power_floor(&line, typing.floor()).is_err(), "a paste of {} bytes with {end:?} before the agent was let through for an agent", text.len());
    }
}

#[test]
fn a_start_that_asks_for_nothing_more_is_let_through_with_any_line_end() {
    let server = server();
    for end in ["\n", "\r", "\r\n"] {
        let line = format!("echo hi # a comment{end}cargo test\r");
        assert_eq!(server.check_power(&Request::Launch(launch_of(line.clone()))), Ok(()), "{line:?}");
    }
}
