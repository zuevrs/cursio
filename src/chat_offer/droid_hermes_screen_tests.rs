//! The commands that only Droid's and Hermes Agent's own screens have (`VendorSpec::screen_only` of the two cards), typed in a Thread of that agent. Droid runs none of its built-in commands over
//! its protocol, so a line that began with one went to its model as words and the model made up an answer; Hermes's gateway refuses 28 commands of its screen with a note of its own. Either way
//! the Thread says where the screen is and sends nothing. The lists are of the screens as they were looked at on 2026-12-04 (Droid 1.25.0, Hermes Agent 0.23.2) and are walked with the helper of
//! `four_pages_tests`; the rules that every card's list obeys are in `screen_lists_tests`.

use super::four_pages_tests::walk_the_page;
use super::screen_lists_tests::{ADVERTISED, thread_of, typed_forms};
use super::*;
use crate::vendors::VendorId;

/// Droid 1.25.0's `/` menu, less the 18 skills that it advertises over its protocol and less the names that the window answers first: what the card lists, in the menu's order. `compact` is
/// here though the window has a command of that name: the window leaves `/compact` to an agent that compacts when it is told, and Droid does not say that it has it.
const DROID_SCREEN: &[&str] = &[
    "account", "cd", "cwd", "droids", "skills", "language", "statusline", "terminal-setup", "themes", "commands", "diagnostics", "limits", "context", "stats", "archive", "copy", "compact",
    "compress", "handoff", "favorite", "pin", "rename", "quit", "exit", "rewind-conversation", "sessions", "share", "bug", "create-skill", "help", "ide", "loop", "readiness-report",
    "readiness-fix", "missions", "workstreams",
];

/// The names of that menu that the window answers before the card's list is read: its own commands and the common list. The card lists none of them.
const DROID_WINDOW: &[&str] = &["fast", "hooks", "login", "logout", "plugins", "mcp", "model", "settings", "vim", "status", "btw", "clear", "new", "fork", "resume", "side", "tree"];

/// What Droid says it has over its protocol: skills, and none of its built-in commands.
const DROID_ADVERTISED: &[&str] = &[
    "excel", "fix-pull-request", "incident", "init", "install-code-review", "install-qa", "install-triage", "install-wiki", "migrate", "pdf-document", "powerpoint", "review", "security-review",
    "session-navigation", "simplify", "wiki", "wiki-video-gen", "word-document",
];

#[test]
fn every_command_of_droids_screen_is_said_where_it_is_or_answered_by_the_window_and_none_goes_to_the_model() {
    walk_the_page(VendorId::Droid, DROID_SCREEN, DROID_WINDOW);
    // The three lists are the whole menu that was looked at: 71 rows, no name twice.
    let menu: Vec<&str> = DROID_SCREEN.iter().chain(DROID_WINDOW).chain(DROID_ADVERTISED).copied().collect();
    assert_eq!(menu.len(), 71);
    assert!(menu.iter().enumerate().all(|(at, name)| !menu[..at].contains(name)), "a name is on two of the lists");
}

#[test]
fn what_droid_says_it_has_stays_its_own_and_is_on_no_list_of_the_card() {
    let card = VendorId::Droid.spec();
    let talk = thread_of(card, DROID_ADVERTISED);
    for &name in DROID_ADVERTISED {
        assert!(!card.screen_only.contains(&name), "/{name} is a skill that Droid advertises, so the card does not list it");
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} is a command that Droid says it has");
        }
    }
}

#[test]
fn compact_is_droids_screen_and_no_words_for_its_model_unless_it_says_it_has_the_command() {
    let card = VendorId::Droid.spec();
    // Droid did not run `/compact` over its protocol: its model answered "Nothing to compact yet" to the words, so the Thread says where the screen is, as dsh's and Cursor Agent's do.
    for text in typed_forms("compact") {
        assert_eq!(said(&thread_of(card, &ADVERTISED), &[], &text), Said::Away("compact"), "{text:?} is a command of Droid's screen, and the Thread has none of it");
    }
    assert_eq!(said(&thread_of(card, &ADVERTISED), &[], "/compact keep the tests"), Said::Away("compact"), "with words after it too");
    // A Droid that says it has the command is believed, as every agent is for every name of its list.
    assert_eq!(said(&thread_of(card, &["compact"]), &[], "/compact keep the tests"), Said::Agent);
}

/// Hermes Agent 0.23.2's screen: the 28 names that its table of what the gateway has marks as refused or unavailable over its protocol, in the order of its own `/help`.
const HERMES_SCREEN: &[&str] = &[
    "redraw", "history", "save", "prompt", "compose", "rewind", "handoff", "worktree", "rollback", "stop", "agents", "journey", "learning", "memory-graph", "statusbar", "sb", "timestamps", "ts", "skin",
    "wake", "palette", "copy", "paste", "image", "pet", "browser", "quit", "exit",
];

/// Names of that `/help` that the window answers before the card's list is read (its own commands and the common list). The card lists none of them.
const HERMES_WINDOW: &[&str] =
    &["new", "clear", "undo", "fork", "branch", "resume", "plan", "bg", "tasks", "btw", "config", "model", "status", "login", "update", "reload", "voice", "plugins", "diff"];

/// What Hermes says it has over its protocol.
const HERMES_ADVERTISED: &[&str] = &["help", "model", "tools", "context", "reset", "compress", "steer", "queue", "usage", "status", "version", "title", "undo", "retry"];

#[test]
fn every_command_of_hermes_screen_that_its_gateway_refuses_is_said_where_it_is_and_none_goes_to_the_gateway() {
    walk_the_page(VendorId::Hermes, HERMES_SCREEN, HERMES_WINDOW);
    assert_eq!(HERMES_SCREEN.len(), 28);
}

#[test]
fn what_hermes_says_it_has_stays_its_own_and_is_on_no_list_of_the_card() {
    let card = VendorId::Hermes.spec();
    let talk = thread_of(card, HERMES_ADVERTISED);
    for &name in HERMES_ADVERTISED {
        assert!(!card.screen_only.contains(&name), "/{name} is a command that Hermes advertises, so the card does not list it");
        // `model`, `status` and `undo` are answered by the window first, wherever an agent says it has them.
        if !HERMES_WINDOW.contains(&name) {
            assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
        }
    }
    // A name of the list that Hermes says it has some day is the agent's: the same rule as for every card.
    let later = thread_of(card, &["history", "copy"]);
    for name in ["history", "copy"] {
        assert_eq!(said(&later, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&later, &[], "/paste"), Said::Away("paste"), "a neighbour that it does not say it has is its screen's");
}
