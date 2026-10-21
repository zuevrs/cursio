//! The names that the settings sheet of an agent gives its controls, and what it forgets of them before each frame
//! (`agent_sheet::OWN_NAMES`). The Agents page of Settings has controls that begin with `agent-` too, and a frame of the sheet must not
//! take their names away from a script that is driving that window.

use crate::chat_ui::agent_sheet::OWN_NAMES;

const SHEET: &str = include_str!("../agent_sheet.rs");
/// The files of the Settings window that name controls `agent-...`.
const SETTINGS: [(&str, &str); 4] = [
    ("src/settings_ui.rs", include_str!("../../settings_ui.rs")),
    ("src/settings_ui/teach_page.rs", include_str!("../../settings_ui/teach_page.rs")),
    ("src/settings_ui/catalogue_page/rows.rs", include_str!("../../settings_ui/catalogue_page/rows.rs")),
    ("src/settings_ui/terminal_page.rs", include_str!("../../settings_ui/terminal_page.rs")),
];

/// Every name that begins `agent-` between quotes in a source, up to the end of the word: a name made with `format!` ends where its
/// number or its key begins. With `probes_only` not the ids that GPUI is given for an element (`.id(("agent-row", at))`), which no script clicks.
fn names_in(text: &str, probes_only: bool) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("\"agent-") {
        let rest = &text[at + 1..];
        let end = rest.find(['"', '{']).unwrap_or(rest.len());
        let before = &text[..at];
        if probes_only && before.ends_with(".id((") {
            continue;
        }
        found.push(rest[..end].to_string());
    }
    found.sort();
    found.dedup();
    found
}

#[test]
fn every_name_that_the_sheet_draws_is_forgotten_by_a_prefix_of_its_own() {
    let names = names_in(SHEET, true);
    assert!(names.len() > 20, "the sheet's names were read: {names:?}");
    for name in &names {
        assert!(OWN_NAMES.iter().any(|prefix| name.starts_with(prefix)), "{name} is not forgotten before the next frame: no prefix of OWN_NAMES begins it");
    }
}

#[test]
fn no_prefix_of_the_sheet_forgets_a_control_of_the_agents_page_of_settings() {
    let mut theirs = Vec::new();
    for (path, text) in SETTINGS {
        for name in names_in(text, false) {
            theirs.push((path, name));
        }
    }
    assert!(theirs.iter().any(|(_, name)| name == "agent-name") && theirs.iter().any(|(_, name)| name == "agent-more-"), "Settings' names were read: {theirs:?}");
    for (path, name) in &theirs {
        for prefix in OWN_NAMES {
            assert!(!name.starts_with(prefix), "the sheet would forget {name} of {path}: its prefix {prefix} begins it");
        }
    }
}
