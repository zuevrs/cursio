//! What the page of one agent in Settings may do to the files of an agent (`agent_page`, its `starts`): his answer `d69_writes` is that Cursio writes NO key of an agent's own file
//! beyond the four of Codex's that it always wrote (`approval_policy`, `sandbox_mode`, `network_access`, `model_reasoning_effort`), one at a time, by the press of a person, through the
//! one writer of the settings sheet (`agent_sheet::write`) and with an Undo; every other value of the rows is a word of Cursio's own table that a start gives the agent. These tests read
//! the sources and the cards, so a call, a card or a key that changes that fails here until a person has read it.

use crate::agent_page::starts::WRITES_FILE_OF;
use crate::vendors::VendorId;

/// The keys that a card lets the sheet write, as `(agent, id)`: what `agent_sheet::write` asks of a card before it touches a file.
fn written_keys() -> Vec<(VendorId, &'static str)> {
    let mut found = Vec::new();
    for vendor in VendorId::ALL {
        let Some(sheet) = vendor.spec().settings_sheet else { continue };
        found.extend(sheet.keys.iter().filter(|key| key.kind.is_written()).map(|key| (vendor, key.id)));
    }
    found
}

#[test]
fn the_cards_let_the_sheet_write_the_four_keys_of_codex_and_no_other_key_of_any_agent() {
    assert_eq!(written_keys(), [(VendorId::Codex, "approval"), (VendorId::Codex, "sandbox"), (VendorId::Codex, "network"), (VendorId::Codex, "effort")]);
    assert_eq!(WRITES_FILE_OF, VendorId::Codex, "the rows write the file of Codex and of no other agent");
    let sheet = VendorId::Codex.spec().settings_sheet.expect("Codex has a sheet");
    let paths: Vec<&[&str]> = sheet.keys.iter().filter(|key| key.kind.is_written()).flat_map(|key| key.paths.iter().copied()).collect();
    assert_eq!(paths, [&["approval_policy"][..], &["sandbox_mode"][..], &["sandbox_workspace_write", "network_access"][..], &["model_reasoning_effort"][..]]);
}

#[test]
fn the_page_calls_the_writer_from_two_functions_and_nothing_but_a_press_reaches_them() {
    let source = include_str!("../agent_page/starts.rs");
    let (mut inside, mut calls) = (String::new(), Vec::new());
    for line in source.lines() {
        if line.starts_with("#[cfg(test)]") {
            break;
        }
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("fn ").or_else(|| trimmed.strip_prefix("pub(super) fn ")).or_else(|| trimmed.strip_prefix("pub fn ")) {
            inside = rest.split(['(', '<']).next().unwrap_or_default().to_string();
        }
        let code = line.split("//").next().unwrap_or_default();
        for call in ["write::set(", "write::unset(", "write::put_back("] {
            if code.contains(call) {
                calls.push(format!("{inside}: {call}"));
            }
        }
    }
    assert_eq!(calls, ["agent_page_write: write::set(", "agent_page_write: write::unset(", "agent_page_undo: write::put_back("], "the writer is called from a press and an Undo only");
    // Those two are reached from one place each: a press on an entry of a menu and a press on Undo.
    let reaches = |name: &str| source.lines().filter(|line| line.split("//").next().unwrap_or_default().contains(&format!(".{name}("))).count();
    assert_eq!(reaches("agent_page_write"), 1, "a press on an entry of a menu is the one way to the write");
    assert_eq!(reaches("agent_page_undo"), 1, "a press on Undo is the one way to the undo");
}

#[test]
fn the_page_has_no_other_call_that_writes_makes_moves_or_starts() {
    for (path, text) in [
        ("src/settings_ui/agent_page.rs", include_str!("../agent_page.rs")),
        ("src/settings_ui/agent_page/starts.rs", include_str!("../agent_page/starts.rs")),
        ("src/settings_ui/agent_page/cursio.rs", include_str!("../agent_page/cursio.rs")),
        ("src/agent_page.rs", include_str!("../../agent_page.rs")),
        ("src/agent_page/starts.rs", include_str!("../../agent_page/starts.rs")),
        ("src/agent_page/cursio.rs", include_str!("../../agent_page/cursio.rs")),
    ] {
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for writer in ["fs::write(", "File::create", "create_dir", "OpenOptions", "remove_file(", "remove_dir", "fs::rename(", "fs::copy(", "Command::new(", "toml_edit", "to_writer(", "atomic_file::write"] {
                assert!(!code.contains(writer), "{path}:{}: {writer}: the page of an agent writes its files only through `agent_sheet::write`: {}", number + 1, line.trim());
            }
        }
    }
}

#[test]
fn a_row_that_is_not_one_of_the_four_keys_never_names_a_key_of_a_file() {
    use crate::agent_page::starts::{Inputs, Writes, rows};
    // Whatever a card says, a row of another agent than Codex writes the table and never a file.
    for vendor in VendorId::ALL.into_iter().filter(|vendor| *vendor != VendorId::Codex) {
        let inputs = Inputs { card: vendor, file: &[], label: None, can_write: true, unreadable: false, table: None, models: &[] };
        for row in rows(&inputs) {
            for control in row.controls {
                assert!(matches!(control.writes, Writes::Table(_)), "{vendor:?}: {:?} would write a file of the agent", control.part);
            }
        }
    }
}
