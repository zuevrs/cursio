//! Whether a handed-over task can be held: nothing is until a starter says so, and no card that cannot say how is taken on trust.

use super::confine::{Cards, Confinement, Held, Unconfined};
use crate::assistant_tasks::record::Access;
use crate::vendors::power::Level;

#[test]
fn nothing_is_held_until_something_says_it_is() {
    for access in [Access::Read, Access::Edit] {
        let held = Unconfined.hold("claude", access);
        assert!(matches!(held, Held::No { .. }), "{held:?}");
    }
}

#[test]
fn a_task_that_reads_begins_in_a_plan_or_read_only_mode_where_the_agent_has_one() {
    assert_eq!(Cards::mode_for("claude", Access::Read).unwrap().id, "plan");
    assert_eq!(Cards::mode_for("codex", Access::Read).unwrap().id, "read-only");
    assert!(Cards.hold("claude", Access::Read).is_held());
}

#[test]
fn a_task_that_changes_files_begins_where_files_change_and_commands_ask() {
    let mode = Cards::mode_for("claude", Access::Edit).unwrap();
    assert_eq!((mode.id, mode.level), ("acceptEdits", Level::Edits));
    assert!(Cards.hold("claude", Access::Edit).is_held());
}

#[test]
fn an_agent_with_no_approval_step_is_held_to_nothing() {
    assert!(Cards::mode_for("pi", Access::Read).is_err());
    assert!(!Cards.hold("pi", Access::Edit).is_held());
}

#[test]
fn an_agent_that_has_no_card_is_held_to_nothing() {
    assert!(Cards::mode_for("no-such-agent", Access::Read).is_err());
    assert!(!Cards.hold("", Access::Edit).is_held());
}

#[test]
fn no_card_ever_gives_a_mode_that_asks_nothing_or_that_the_agents_own_screen_alone_takes() {
    for &vendor in crate::vendors::all() {
        let card = vendor.spec();
        for access in [Access::Read, Access::Edit] {
            let Ok(mode) = Cards::mode_for(card.key, access) else { continue };
            assert!(matches!(mode.level, Level::Safe | Level::Edits), "{} {access:?}: {:?}", card.key, mode.level);
            assert!(!card.power.is_terminal_only(mode.id), "{} {access:?}: {} is a mode of the agent's own screen", card.key, mode.id);
            if access == Access::Read {
                assert_eq!(mode.level, Level::Safe, "{}: a task that only reads is never begun where files change without asking", card.key);
            }
        }
    }
}
