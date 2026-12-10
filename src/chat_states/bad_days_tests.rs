//! The bad days of the thirteen agents as the Thread words them: an agent that has lost its login, whose program is not there, or that speaks another version of the protocol is told in the
//! same shape for every card, with the agent named and the one thing to do first. The stand-in is a table of shapes, never an agent; what a person sees of it is `window_tests::bad_day_cards`.

use super::*;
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
    for &id in crate::vendors::all() {
        let who = id.spec().display_name;
        for said in SIGNED_OUT {
            let plain = plain_here(plain_error(said), who, true);
            assert_eq!(plain.line, format!("{who} is not signed in"), "{who}: {said}");
            assert_eq!(plain.action, Some(Action::SignIn), "{who}: {said}");
        }
    }
    // A Thread that has no name yet keeps the sentence that has none.
    assert_eq!(plain_here(plain_error(SIGNED_OUT[0]), "", true).line, "You are not signed in");
}

#[test]
fn a_program_that_is_not_there_leads_with_putting_it_there_wherever_its_card_has_a_line_to_type() {
    let _home = crate::testkit::vendors::dsh::TestHome::new("bad-days-not-installed");
    for &id in crate::vendors::all() {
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
    for &id in crate::vendors::all() {
        let who = id.spec().display_name;
        assert_eq!(reason_line(who, &said(PROTOCOL + 1)), format!("{who} is newer than this Cursio knows"), "{who}");
        assert_eq!(reason_line(who, &said(PROTOCOL - 1)), format!("{who} is too old for Cursio"), "{who}");
        assert_eq!(reason_line(who, NONE), format!("{who} is too old for Cursio"), "{who}: a program that says no version is told as the older");
    }
    assert_eq!(reason_line("", &said(PROTOCOL + 1)), "The agent is newer than this Cursio knows");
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
    for &id in crate::vendors::all() {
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
