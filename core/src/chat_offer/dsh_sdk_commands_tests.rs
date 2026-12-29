//! `/compact`, `/goal` and `/permission` in a Thread of dsh. Over its SDK dsh says that it has them (the bridge's own list, pinned where the bridge is tried: `acp/tests/dsh_sdk_wired/commands.rs`), so they are
//! the agent's commands, run in the Thread, and no door to a screen; over ACP dsh says nothing of commands, so they stay what its card lists them as: commands of its own screen, said where that is.

use super::screen_lists_tests::thread_of;
use super::*;
use crate::vendors::VendorId;

/// What dsh over its SDK says it has, each with the hint that it gives.
fn sdk_says() -> Vec<Command> {
    [("compact", "[instructions]"), ("goal", "[objective]"), ("permission", "<preset>")]
        .iter()
        .map(|(name, hint)| Command { name: (*name).into(), about: String::new(), hint: Some((*hint).into()) })
        .collect()
}

#[test]
fn a_thread_of_dsh_over_its_sdk_compacts_and_runs_goal_and_permission_as_the_agents_own() {
    let mut talk = thread_of(VendorId::Dsh.spec(), &[]);
    talk.commands = sdk_says();
    assert_eq!(talk.compact_word(), Some("compact"), "the ring's menu and the offer to compact a quiet Thread name it");
    assert!(talk.compacts());
    for text in ["/compact", "/compact keep the tests", "/goal make the build green", "/permission strict"] {
        assert_eq!(said(&talk, &[], text), Said::Agent, "{text:?} goes to dsh as it was typed, and is no door to its screen");
    }
    // The window's own `/compact` is not a second row for what the agent's row says, and no row of these is a door.
    assert!(!builtins(&talk).contains(&Builtin::Compact));
    for name in ["compact", "goal", "permission"] {
        let rows = offers(&talk, &[], name, usize::MAX);
        assert!(rows.iter().any(|row| matches!(row, Offer::Command(command) if command.name == name)), "{name}: {rows:?}");
        assert!(!rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name)), "{name} is no door: {rows:?}");
        assert!(!rows.iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Compact)), "{name}: the window's own `/compact` is no second row: {rows:?}");
    }
    // What dsh does not say it has stays the screen's.
    assert_eq!(said(&talk, &[], "/export"), Said::Away("export"));
}

#[test]
fn a_thread_of_dsh_over_acp_has_no_compact_and_says_that_the_three_are_commands_of_its_screen() {
    let talk = thread_of(VendorId::Dsh.spec(), &[]);
    assert_eq!(talk.compact_word(), None);
    assert!(!talk.compacts());
    for (text, name) in [("/compact", "compact"), ("/goal", "goal"), ("/permission", "permission")] {
        assert_eq!(said(&talk, &[], text), Said::Away(name), "{text}");
    }
    assert!(!builtins(&talk).contains(&Builtin::Compact), "nothing here runs a compaction that the agent does not offer");
}
