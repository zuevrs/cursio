//! The commands of the unified Cursor Agent's screen that no door named (`VendorSpec::screen_only` of Cursor's card): 33 names, 31 from its two tables of commands and two aliases of `view-plan`
//! from its page of plan mode, that its protocol does not advertise and that the window does not answer. Typed in a Thread each went to the model as words, a turn that is billed; now each is
//! said where the screen is, as the older names of the card are, and none is words for the model. What the program advertises under a name, and a skill of that name, stay the agent's. The older
//! names of the card and its aliases are in `screen_lists_tests`.

use super::screen_lists_tests::{thread_of, typed_forms};
use super::*;

/// The 33 names, in the order that the card lists them: the 31 of the tables, and after them the two aliases of `view-plan` that the page of plan mode names (read on 2026-12-08).
pub(super) const UNIFIED_SCREEN: [&str; 33] = [
    "agents", "changelog", "compact-mode", "config-agents", "connectors", "dashboard", "density", "export", "find", "home", "import-claude", "m", "marketplace", "mcps", "mem", "ml",
    "multiline", "personas", "privacy", "queue", "release-notes", "remember", "sessions", "share", "t", "terminal-setup", "timestamps", "transcript", "view-plan", "vim-mode", "workflows",
    "show-plan", "plan-view",
];

/// What the program advertised in a recorded turn (2026-12-04), less the skills of the person who recorded it: its own commands, 32 of the 76 names it said. None of the 33 is among them.
const ADVERTISED: [&str; 32] = [
    "compact", "always-approve", "memory", "flush", "dream", "context", "hooks-trust", "hooks-list", "hooks-add", "hooks-remove", "hooks-untrust", "plugins", "reload-plugins",
    "session-info", "feedback", "deep-research", "workflow", "build-with-ai", "builtin:imagine", "builtin:imagine-video", "builtin:loop", "code-review", "create-skill",
    "create-workflow", "goal", "learn", "migrate-workflow", "resume-claude", "resume-codex", "resume-cursor", "resume-grok", "statusline",
];

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

#[test]
fn each_of_the_33_names_is_said_where_the_screen_is_and_none_goes_to_the_model_as_words() {
    let card = Product::Cursor.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in UNIFIED_SCREEN {
        assert_eq!(card.screen_only.iter().filter(|listed| **listed == name).count(), 1, "/{name} is on the card's list once");
        assert!(!ADVERTISED.contains(&name), "/{name} is advertised by the program, so it would be the agent's and the card must not list it");
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of the unified screen, and the Thread has none of it");
        }
    }
}

#[test]
fn a_name_that_the_program_advertises_and_a_skill_of_the_name_stay_the_agents() {
    let card = Product::Cursor.spec();
    let talk = thread_of(card, &ADVERTISED);
    // Four of them are names that the card lists already, `feedback` is too and `plugins` is on the common list: the program says it has each, so each is the agent's.
    for name in ["context", "memory", "goal", "compact", "feedback", "plugins", "builtin:loop"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the program says it has");
    }
    // A name of the 33 that a newer program advertises is its own in the same way, and so is a skill of the name.
    let newer = thread_of(card, &UNIFIED_SCREEN);
    for name in UNIFIED_SCREEN {
        assert_eq!(said(&newer, &[], &format!("/{name} now")), Said::Agent, "/{name} is what a newer program says it has");
        assert_eq!(said(&talk, &[skill(name)], &format!("/{name} now")), Said::Agent, "a skill of the name /{name} is the person's own");
    }
    assert_eq!(said(&talk, &[skill("compact")], "/compact now"), Said::Agent, "a skill of a name that the card lists already stays the person's too");
}

#[test]
fn the_names_of_the_unified_screen_are_no_other_agents_commands_and_shell_is_left_as_it_was() {
    // The names are on Cursor's card only: an agent whose card does not list one sends it as words, as it always did (the walk over every card is in `screen_lists_tests`).
    let claude = thread_of(Product::Claude.spec(), &ADVERTISED);
    for name in ["agents", "queue", "find", "home", "t", "m"] {
        assert_eq!(said(&claude, &[], &format!("/{name} now")), Said::Agent, "/{name} is not a command of Claude Code's screen");
    }
    // `/shell` is on the list for the program that has it and is still the screen's here: the unified program has `!` for its shell and no `/shell`, but the card cannot tell the two programs
    // apart yet, so the name is left where it was.
    let talk = thread_of(Product::Cursor.spec(), &ADVERTISED);
    assert_eq!(said(&talk, &[], "/shell ls"), Said::Away("shell"));
}
