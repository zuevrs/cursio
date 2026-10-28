//! The table of commands (`table.rs`) and the bindings made from it (`bindings.rs`): that each row is well made, and that what a person's file says
//! changes the keys it names and no others. That the default table makes the same keys as the hand-written list did is `app/bind_keys_tests.rs`.

use super::bindings::bindings;
use super::chord::Chord;
use super::table::{Group, ROWS, row_of};
use crate::config::KeysConfig;
use gpui_kit::KeyBinding;
use std::collections::HashSet;

/// The bindings as `chord TAB action TAB context` lines.
fn lines(all: &[KeyBinding]) -> Vec<String> {
    all.iter()
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse()).collect::<Vec<_>>().join(" ");
            let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
            format!("{chord}\t{}\t{context}", binding.action().name())
        })
        .collect()
}

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

#[test]
fn every_row_has_its_own_id_in_the_words_a_config_key_can_have() {
    let mut seen = HashSet::new();
    for row in ROWS {
        assert!(seen.insert(row.id), "{} is twice in the table", row.id);
        assert!(
            !row.id.is_empty() && row.id.split('-').all(|word| !word.is_empty() && word.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())),
            "{} is not lower case words joined by hyphens, which a bare key of [keys] must be",
            row.id
        );
        assert!(!row.words.trim().is_empty() && !row.words.ends_with('.'), "{} says nothing", row.id);
    }
    assert!(row_of("next-tab").is_some() && row_of("no-such-command").is_none());
}

#[test]
fn every_chord_of_the_table_is_a_chord_that_is_written_as_gpui_writes_it() {
    for row in ROWS {
        assert!(!row.binds.is_empty(), "{} has no place for a key", row.id);
        assert!(row.hint < row.default_chords().len(), "{}: the hint is the chord that is not there", row.id);
        for bind in row.binds {
            assert!(!bind.chords.is_empty(), "{} has a context with no chord", row.id);
            for text in bind.chords {
                let chord = Chord::parse(text).unwrap_or_else(|| panic!("{}: {text} is not a chord", row.id));
                assert_eq!(chord.unparse(), *text, "{}: the table writes {text} as GPUI does not", row.id);
            }
        }
    }
}

#[test]
fn the_nine_tab_rows_go_to_the_tab_of_their_number() {
    for number in 1..=9usize {
        let row = row_of(&format!("tab-{number}")).expect("a row for each number");
        let action = (row.make)();
        assert_eq!(action.as_any().downcast_ref::<crate::actions::SelectTab>().map(|select| select.0), Some(number - 1));
        assert_eq!(row.default_chords(), [format!("cmd-{number}")]);
    }
}

#[test]
fn every_heading_of_the_page_has_commands_and_no_command_is_without_one() {
    for group in Group::ALL {
        assert!(ROWS.iter().any(|row| row.group == group), "{} has no command", group.words());
    }
    assert_eq!(Group::ALL.len(), 7);
}

#[test]
fn a_command_that_the_file_names_has_the_chords_of_the_file_in_each_of_its_contexts_and_no_other() {
    let own = lines(&bindings(&given(&[("close-pane", &["cmd-shift-x"]), ("next-tab", &["alt-cmd-y"])])));
    let ctrl_tab = own.iter().filter(|line| line.starts_with("ctrl-tab\t")).collect::<Vec<_>>();
    assert!(ctrl_tab.is_empty(), "ctrl-tab is no longer the next tab, and no longer quiet: {ctrl_tab:?}");
    assert!(!own.iter().any(|line| line.starts_with("cmd-shift-]\tcursio::NextTab")));
    assert!(own.contains(&"alt-cmd-y\tcursio::NextTab\tWorkspace".to_string()));
    // The chord that the file gave works wherever the old one did: the five places that Close pane has.
    for context in ["Workspace", "Settings", "Welcome", "Import", "QuickEntry"] {
        assert!(own.contains(&format!("cmd-shift-x\tcursio::ClosePane\t{context}")), "{context}");
        assert!(!own.contains(&format!("cmd-w\tcursio::ClosePane\t{context}")), "{context}");
    }
    // And with the palette open the new chord does nothing, as the old one did.
    assert!(own.contains(&"alt-cmd-y\tzed::NoAction\tPalette".to_string()));
    assert!(own.contains(&"cmd-shift-x\tzed::NoAction\tPalette".to_string()));
}

#[test]
fn a_command_named_with_no_chord_has_no_key_and_one_not_named_keeps_its_own() {
    let default = lines(&bindings(&KeysConfig::default()));
    let bare = lines(&bindings(&given(&[("split-right", &[])])));
    assert!(default.contains(&"cmd-d\tcursio::SplitRight\tWorkspace".to_string()));
    assert!(!bare.iter().any(|line| line.contains("cursio::SplitRight")), "no key for it");
    assert!(!bare.contains(&"cmd-d\tzed::NoAction\tPalette".to_string()), "and no quiet key for the palette");
    assert_eq!(bare.len(), default.len() - 2);
    assert!(bare.contains(&"cmd-shift-d\tcursio::SplitDown\tWorkspace".to_string()), "the others stay");
}

#[test]
fn the_palette_key_that_is_not_quiet_stays_not_quiet_when_it_is_given_another_chord() {
    let own = lines(&bindings(&given(&[("command-palette", &["cmd-shift-space"])])));
    for context in ["Workspace", "Chat", "Palette"] {
        assert!(own.contains(&format!("cmd-shift-space\tcursio::TogglePalette\t{context}")), "{context}: {own:#?}");
    }
    assert!(!own.iter().any(|line| line.starts_with("cmd-p\t") && line.contains("TogglePalette")), "cmd-p is not its key now");
    assert!(!own.iter().any(|line| line.contains("space") && line.contains("zed::NoAction\tPalette")), "the palette's own key is not quieted");
}

#[test]
fn a_command_that_is_not_rebindable_and_a_word_that_is_no_command_are_left_as_they_are() {
    let default = lines(&bindings(&KeysConfig::default()));
    let own = lines(&bindings(&given(&[("emoji-and-symbols", &["cmd-e"]), ("context-menu", &[]), ("no-such-command", &["cmd-e"])])));
    assert_eq!(own, default);
}

#[test]
fn a_word_in_the_file_that_is_not_a_chord_binds_nothing() {
    let own = lines(&bindings(&given(&[("find", &["cmd-+-+", "", "prefix %", "double-cmd", "cmd-shift-f"])])));
    let finds: Vec<&String> = own.iter().filter(|line| line.contains("cursio::OpenFind")).collect();
    assert_eq!(finds.len(), 1, "{finds:?}");
    assert!(finds[0].starts_with("cmd-shift-f\t"), "{finds:?}");
}
