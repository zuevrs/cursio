//! The kinds of Hermes Agent's modes, as a real run of 0.23.2 settled them: the card draws a lock only for a mode that asks before it runs a command, and none of its three does.
//!
//! What was SEEN (a real turn on 2026-12-08, in the mode `default`, whose own words are "Ask before edits."): a message that asked for `mkdir probe_dir && rm -rf probe_dir` was run, and the
//! result of the call says `Command was flagged (recursive delete) and auto-approved by smart approval`: no permission card came. So the mode asks before edits and decides about commands
//! itself, which no kind of the table says; `Other` claims nothing, and the row keeps the agent's own words.

use super::hermes;
use crate::vendors::mode_look::ModeKind;

#[test]
fn no_mode_of_hermes_is_the_lock_because_its_default_ran_a_command_with_no_ask() {
    let look = hermes().mode_look;
    assert!(!look.modes.is_empty() && !look.others.is_empty(), "the card names its modes under both vocabularies, or the real values of the option would draw as dots");
    assert!(look.modes.iter().all(|(_, kind)| *kind != ModeKind::AsksFirst), "the lock says the agent asks before a command, and a real run of the mode that asks before edits ran one with no ask");
    assert!(look.others.iter().all(|(_, _, kind)| *kind != ModeKind::AsksFirst));
}

#[test]
fn each_mode_of_hermes_wears_the_kind_that_its_words_and_its_real_run_say_under_both_vocabularies() {
    let look = hermes().mode_look;
    // The older list of modes and the option that is the mode of the real program name the same three rows: the same kind for each pair.
    let pairs = [("default", "ask", ModeKind::Other), ("accept_edits", "workspace_session", ModeKind::EditsOnly), ("dont_ask", "session", ModeKind::EditsOnly)];
    for (mode, value, kind) in pairs {
        assert_eq!(look.mode_kind(mode), Some(kind), "the mode `{mode}`");
        assert_eq!(look.other_kind("edit_approval_policy", value), Some(kind), "the value `{value}` of the option");
    }
    // The option's ids are not the mode's: a value of the mode named under the wrong setting is no kind, and a word that no row has is none either.
    assert_eq!(look.other_kind("model", "ask"), None);
    assert_eq!(look.mode_kind("ask"), None, "`ask` is a value of the option, never of the older list");
}
