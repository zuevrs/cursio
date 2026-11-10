//! Which mode is the usual one (`is_usual_mode`, `ModeControl::usual`), and the name that the agent gives the setting (`ModeControl::name`):
//! the bar tells a mode only while it is not the usual (`build16_form_calm`), so the words that count as the usual must be few and plain, and
//! a mode that nobody listed here must be told. The lists are of values and names that the agents of the fixtures say; no agent runs.

use super::{fixtures, footer, is_usual_mode};
use crate::chat;

fn mode(current: &str, name: &str) -> chat::Setting {
    chat::Setting {
        id: "mode".into(),
        name: "Mode".into(),
        category: "mode".into(),
        current: current.into(),
        choices: vec![chat::Choose { value: current.into(), name: name.into(), note: String::new(), group: String::new() }],
        note: String::new(),
    }
}

#[test]
fn the_plain_ways_that_the_agents_work_are_the_usual_mode_and_nothing_a_person_chooses_is() {
    // (value, the agent's name for it, whether it is the usual): the first rows are what each agent begins in.
    let table = [
        ("default", "Default", true),
        ("default", "Default (recommended)", true),
        ("auto", "Default", true),
        ("agent", "Agent", true),
        ("agent", "Auto review", true),
        ("build", "Build", true),
        ("", "", true),
        ("plan", "Plan", false),
        ("plan", "Plan Mode", false),
        ("ask", "Ask", false),
        ("acceptEdits", "Accept Edits", false),
        ("autoEdit", "Auto Edit", false),
        ("yolo", "YOLO", false),
        ("read-only", "Read Only", false),
        ("workspace-write", "Workspace access", false),
        ("full-access", "Full Access", false),
        ("bypassPermissions", "Bypass Permissions", false),
        // A word that nobody listed is told: the rule errs towards showing.
        ("auto", "Auto", false),
        ("careful", "Careful", false),
    ];
    for (value, name, usual) in table {
        assert_eq!(is_usual_mode(&mode(value, name)), usual, "{value} / {name}");
    }
}

#[test]
fn every_agent_of_the_fixtures_begins_in_the_usual_mode_and_says_what_it_calls_the_setting() {
    // (who, what it says, what it calls the setting of its mode); Pi has no mode, its levels are how much it thinks.
    let agents = [
        ("omp", fixtures::omp_non_reasoning(), Some("Mode")),
        ("omp", fixtures::omp_reasoning(), Some("Mode")),
        ("Claude", fixtures::claude_code(), Some("Mode")),
        ("Codex", fixtures::codex(), Some("Approval Preset")),
        ("Codex", fixtures::codex_new(), Some("Mode")),
        ("Cursor", fixtures::cursor_select(), Some("Mode")),
        ("Cursor", fixtures::cursor_boolean(), Some("Mode")),
        ("OpenCode", fixtures::opencode(), Some("Session Mode")),
        ("dsh", fixtures::dsh(), Some("Mode")),
        ("Pi", fixtures::pi(), None),
    ];
    for (who, said, name) in agents {
        let found = footer(who, &fixtures::learned(&said));
        match (found.mode, name) {
            (Some(control), Some(name)) => {
                assert!(control.usual, "{who}: begins in `{}`, the usual", control.chip);
                assert_eq!(control.name, name, "{who}: the agent's own name for the setting");
            }
            (None, None) => {}
            (control, name) => panic!("{who}: a mode {control:?} where {name:?} was wanted"),
        }
    }
}

#[test]
fn a_mode_that_a_person_chose_is_not_the_usual_and_goes_back_to_it_when_chosen_again() {
    let mut items = fixtures::learned(&fixtures::omp_reasoning());
    let at = |items: &[chat::Setting]| footer("omp", items).mode.expect("omp has a mode").usual;
    assert!(at(&items));
    items.iter_mut().find(|setting| setting.id == "mode").expect("a mode").current = "plan".into();
    assert!(!at(&items), "Plan is a choice");
    items.iter_mut().find(|setting| setting.id == "mode").expect("a mode").current = "default".into();
    assert!(at(&items), "and Default is the usual again");
}

#[test]
fn the_mode_that_the_card_says_a_start_begins_in_is_the_usual_one_of_that_agent_and_of_no_other() {
    // Claude Code begins in `auto` since the adapter 0.101.0 (`PowerTable::bare`, build224), so the bar does not tell it as it does not tell `Default`. The same
    // id from another agent, or from one that is not known, is a choice that a person made and is told (the table above keeps `("auto", "Auto", false)` as it was).
    let auto = || mode("auto", "Auto");
    for who in ["Claude", "Claude Code", "claude-code", "claude"] {
        assert!(footer(who, &[auto()]).mode.expect("a mode").usual, "{who}: auto is where it begins");
    }
    for who in ["Codex", "omp", "Cursor", "OpenCode", "Gemini CLI", "dsh", "Pi", "Somebody Else", ""] {
        assert!(!footer(who, &[auto()]).mode.expect("a mode").usual, "{who}: auto is a choice there");
    }
    // Only the id of the mode counts, and the other modes of Claude Code stay told.
    for (value, name) in [("plan", "Plan"), ("acceptEdits", "Accept edits"), ("bypassPermissions", "Bypass permissions"), ("dontAsk", "Don't ask")] {
        assert!(!footer("Claude", &[mode(value, name)]).mode.expect("a mode").usual, "{value}");
    }
    // The card and the bar say the same: the mode that the bar leaves out is the one that the power table reads a plain start at (`power_bare_tests`).
    let bare = crate::vendors::VendorId::Claude.spec().power.bare.expect("Claude Code's card says what a plain start begins in");
    assert_eq!(bare.mode, "auto");
}
