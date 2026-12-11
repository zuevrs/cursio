//! The kinds of the modes (`mode_look`, the last row of each agent's card): what each card names, and that the two rows of one card that speak of the
//! same mode (`power::PowerTable::mode_power` says what it may do, this says what picture it wears) never contradict each other.

use super::mode_look::{ModeKind, NO_MODE_LOOK};
use super::power::Level;
use super::*;

#[test]
fn no_card_names_a_mode_twice() {
    for &vendor in all() {
        let card = vendor.spec();
        let mut seen = std::collections::HashSet::new();
        for (id, _) in card.mode_look.modes {
            assert!(seen.insert(*id), "{vendor:?} names the mode {id} twice");
        }
        let mut seen = std::collections::HashSet::new();
        for (setting, value, _) in card.mode_look.others {
            assert!(seen.insert((*setting, *value)), "{vendor:?} names {setting}={value} twice");
        }
    }
}

#[test]
fn a_kind_never_says_more_than_the_power_table_of_the_same_card() {
    for &vendor in all() {
        let card = vendor.spec();
        for row in card.power.mode_power {
            let Some(kind) = card.mode_look.mode_kind(row.id) else { continue };
            let allowed: &[ModeKind] = match row.level {
                // A card that says nothing of what the mode may do names no kind that says it.
                Level::Unknown => &[ModeKind::Other],
                Level::Safe => &[ModeKind::AsksFirst, ModeKind::Plan, ModeKind::ReadOnly, ModeKind::Other],
                Level::Edits => &[ModeKind::EditsOnly, ModeKind::Auto],
                Level::Full => &[ModeKind::FullAccess],
            };
            assert!(allowed.contains(&kind), "{vendor:?}: the mode {} is {:?} in its power table and {kind:?} in its look", row.id, row.level);
        }
    }
}

#[test]
fn the_kind_of_full_access_is_a_mode_that_the_power_table_calls_full() {
    // The other way round: a row that is `Full` is the open lock, so that a mode that asks nothing is never drawn as a quiet one.
    for &vendor in all() {
        let card = vendor.spec();
        for row in card.power.mode_power.iter().filter(|row| row.level == Level::Full) {
            if let Some(kind) = card.mode_look.mode_kind(row.id) {
                assert_eq!(kind, ModeKind::FullAccess, "{vendor:?}: {} asks nothing", row.id);
            }
        }
    }
}

#[test]
fn every_card_names_the_kind_of_each_mode_its_power_table_knows_but_the_one_whose_words_no_kind_says() {
    // Mended to the new fact: this named three cards (Claude Code, Codex, Gemini CLI) and now holds every card, since Devin and Droid have their kinds. Droid's `auto-medium` "Auto-approves
    // medium-risk actions" is read as the higher step by its power table, and no kind says that, so it is a quiet dot on purpose (`droid.rs`).
    const QUIET: [(VendorId, &str); 1] = [(VendorId::Droid, "auto-medium")];
    for &vendor in all() {
        let card = vendor.spec();
        for row in card.power.mode_power {
            let quiet = QUIET.contains(&(vendor, row.id));
            assert_eq!(card.mode_look.mode_kind(row.id).is_none(), quiet, "{vendor:?}: the mode {} {}", row.id, if quiet { "is quiet on purpose and has a kind" } else { "has no kind" });
        }
    }
}

#[test]
fn the_kinds_of_devin_and_droid_are_the_ones_the_agents_own_lines_say() {
    let devin = VendorId::Devin.spec().mode_look;
    assert_eq!(devin.mode_kind("accept-edits"), Some(ModeKind::EditsOnly), "Code, \"Write and edit code\": the edits of the workspace go through and a command still asks");
    assert_eq!(devin.mode_kind("smart"), Some(ModeKind::Auto), "\"Auto-approve actions the model judges safe\": a judge of its own");
    assert_eq!(devin.mode_kind("ask"), Some(ModeKind::ReadOnly), "\"Answer questions without code changes\"");
    assert_eq!(devin.mode_kind("plan"), Some(ModeKind::Plan), "\"Plan changes before implementing\"");
    assert_eq!(devin.mode_kind("bypass"), Some(ModeKind::FullAccess), "\"Auto-approve all tool calls\"");
    let droid = VendorId::Droid.spec().mode_look;
    assert_eq!(droid.mode_kind("normal"), Some(ModeKind::AsksFirst), "\"Auto-approves only read operations\"");
    assert_eq!(droid.mode_kind("spec"), Some(ModeKind::Plan), "\"Build feature specs (read-only)\"");
    assert_eq!(droid.mode_kind("auto-low"), Some(ModeKind::EditsOnly), "\"Auto-approves file edits and low-risk actions\"");
    assert_eq!(droid.mode_kind("auto-medium"), None, "\"Auto-approves medium-risk actions\": no kind says that");
    assert_eq!(droid.mode_kind("auto-high"), Some(ModeKind::FullAccess), "\"Auto-approves all actions\"");
}

#[test]
fn the_kinds_of_claude_are_the_ones_its_own_words_say() {
    let look = VendorId::Claude.spec().mode_look;
    assert_eq!(look.mode_kind("default"), Some(ModeKind::AsksFirst), "prompts for dangerous operations");
    assert_eq!(look.mode_kind("acceptEdits"), Some(ModeKind::EditsOnly), "auto-accept file edit operations");
    assert_eq!(look.mode_kind("plan"), Some(ModeKind::Plan));
    assert_eq!(look.mode_kind("auto"), Some(ModeKind::Auto), "Claude handles permission decisions");
    assert_eq!(look.mode_kind("bypassPermissions"), Some(ModeKind::FullAccess));
    assert_eq!(look.mode_kind("dontAsk"), Some(ModeKind::Other), "it asks nothing and refuses what it was not told it may do: no kind says that");
}

#[test]
fn the_kinds_of_codex_follow_its_four_presets_and_its_older_three() {
    let look = VendorId::Codex.spec().mode_look;
    assert_eq!(look.mode_kind("read-only"), Some(ModeKind::ReadOnly));
    assert_eq!(look.mode_kind("workspace-write"), Some(ModeKind::EditsOnly), "Edit workspace files; ask before writing outside the workspace");
    assert_eq!(look.mode_kind("auto"), Some(ModeKind::EditsOnly), "the older adapter's Auto is the workspace preset");
    assert_eq!(look.mode_kind("agent"), Some(ModeKind::Auto), "Auto review: only ask for actions detected as potentially unsafe");
    assert_eq!(look.mode_kind("agent-full-access"), Some(ModeKind::FullAccess));
    assert_eq!(look.mode_kind("full-access"), Some(ModeKind::FullAccess));
    assert_eq!(look.other_kind("collaboration_mode", "plan"), Some(ModeKind::Plan));
    assert_eq!(look.other_kind("sandbox", "read-only"), Some(ModeKind::ReadOnly));
    assert_eq!(look.other_kind("sandbox", "danger-full-access"), Some(ModeKind::FullAccess));
}

#[test]
fn a_mode_that_no_card_names_has_no_kind_and_a_card_that_says_nothing_says_nothing() {
    assert_eq!(VendorId::Claude.spec().mode_look.mode_kind("something-new"), None);
    assert_eq!(VendorId::Claude.spec().mode_look.other_kind("sandbox", "read-only"), None, "a setting of another agent");
    assert_eq!(VendorId::Pi.spec().mode_look, NO_MODE_LOOK, "Pi has no modes that were seen");
    // Mended to the new fact: Grok's program is the unified one since 2.0.9, and its `--permission-mode` names `default` and `plan` (`grok_unified_tests.rs`); no other word is a mode of it.
    let grok = VendorId::Grok.spec().mode_look;
    assert_eq!((grok.mode_kind("plan"), grok.mode_kind("default"), grok.mode_kind("something-new")), (Some(ModeKind::Plan), Some(ModeKind::Other), None));
}

#[test]
fn every_agent_with_a_plan_mode_draws_it_as_a_plan() {
    for &vendor in all() {
        let card = vendor.spec();
        if let Some(kind) = card.mode_look.mode_kind("plan") {
            assert_eq!(kind, ModeKind::Plan, "{vendor:?}");
        }
    }
}

#[test]
fn both_programs_that_cursor_agent_can_be_name_their_agent_mode() {
    // The unified program (2.0.9) calls its Agent mode `default` and Cursor's own program calls it `agent`: a mode that the card does not name leaves the chip with the look it had, so going back
    // from Plan to Agent kept the Plan look.
    let look = VendorId::Cursor.spec().mode_look;
    assert_eq!(look.mode_kind("agent"), Some(ModeKind::Other));
    assert_eq!(look.mode_kind("default"), Some(ModeKind::Other));
    assert_eq!(look.mode_kind("plan"), Some(ModeKind::Plan));
    assert_eq!(look.mode_kind("ask"), Some(ModeKind::ReadOnly));
}
