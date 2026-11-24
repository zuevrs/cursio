//! The rows made for the commands of the palette that the table writes none for (`commands.rs`, b3549): that every command the palette lists has a row to give a key to, that the id
//! of a made row is the command's name and cannot be taken for another entry of `[keys]`, and that a key given to one is bound, found by the page's checks and shown beside the
//! command, as the key of a written row is. That the window runs the command when the key is pressed is `workspace/run_command_key_tests.rs`.

use super::bindings::bindings;
use super::commands::{has_a_row_in_settings, has_a_row_written, has_a_system_key_row, id_in_words};
use super::edit;
use super::table::{self, Group, ROWS, row_of};
use crate::config::KeysConfig;
use crate::palette::Command;
use std::collections::HashSet;

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// What `bindings` makes for a person's keys, as `chord TAB action TAB context` lines.
fn made(cx: &gpui_kit::TestAppContext, config: &KeysConfig) -> Vec<String> {
    cx.update(|cx| {
        bindings(config, cx)
            .iter()
            .map(|binding| {
                let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
                let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
                format!("{chord}\t{}\t{context}", binding.action().name())
            })
            .collect()
    })
}

#[test]
fn every_command_that_the_palette_lists_has_a_row_to_give_a_key_to_and_none_has_two() {
    let mut made_for: Vec<Command> = Vec::new();
    for row in table::all() {
        if let Some(command) = row.command {
            assert!(!made_for.contains(&command), "{command:?} has two made rows");
            made_for.push(command);
            assert!(!ROWS.iter().any(|written| written.id == row.id), "{}: a made row is under the id of a written one", row.id);
            assert!(!ROWS.iter().any(|written| written.words == row.words), "{}: a made row has the name {:?} of a written one: the page would list one name twice", row.id, row.words);
            assert_eq!(command.key_id(), None, "{command:?} has a row written and a row made");
        }
    }
    // The tests of the window read a Mac's palette, where the lines of the menu bar are not listed.
    for command in Command::ALL.iter().copied().filter(|command| command.listed_when(false)) {
        match (command.key_id(), command.bind_id()) {
            (Some(written), bound) => assert_eq!(bound, Some(written), "{command:?}: the row that is written is the one"),
            (None, Some(id)) => assert_eq!(row_of(id).and_then(|row| row.command), Some(command), "{command:?}: its row is the one made for it"),
            // A command that the table writes a row for under its own name, and `key_id` says none for it: it can be given a key there. So can the two whose key of the whole system has a row of its own.
            // Mended to the new fact (the stack of 2026-11-24, rule 8): the one command whose switch has its row on a page of Settings under the same name has none, for a setting has one control.
            (None, None) => assert!(
                has_a_row_written(command) || has_a_system_key_row(command) || has_a_row_in_settings(command),
                "{command:?} is listed and has no row that a key can be given to"
            ),
        }
    }
    // Where the palette does not list a command it has no row made: a key could not run it.
    for command in Command::ALL.iter().copied().filter(|command| !command.listed_when(false) && command.key_id().is_none()) {
        assert!(!made_for.contains(&command), "{command:?} is not listed here and has a row");
    }
}

#[test]
fn the_id_of_a_made_row_is_the_words_of_the_commands_name_and_is_no_other_entry_of_the_file() {
    assert_eq!(id_in_words("SplitBestFit"), "split-best-fit");
    assert_eq!(id_in_words("OpenInVsCode"), "open-in-vs-code");
    assert_eq!(id_in_words("About"), "about");
    // The entries that type a key (`send-ctrl-u`) are read by their start: a command whose name begins so is put behind `palette-`.
    assert_eq!(id_in_words("SendFile"), "palette-send-file");
    let mut seen = HashSet::new();
    for row in table::all() {
        assert!(seen.insert(row.id), "{} is twice in the table", row.id);
        assert!(
            !row.id.is_empty() && row.id.split('-').all(|word| !word.is_empty() && word.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())),
            "{} is not lower case words joined by hyphens, which a bare key of [keys] must be",
            row.id
        );
        assert!(!row.id.starts_with(super::send::PREFIX), "{} would be read as an entry that types a key", row.id);
        assert!(!row.id.starts_with(super::modes::ENTER_PREFIX) && row.id != super::modes::LEAVE, "{} would be read as an entry of a key mode", row.id);
    }
}

#[test]
fn a_made_row_is_the_command_in_the_group_more_with_no_chord_until_one_is_given_and_works_in_the_window() {
    let row = row_of("hide-tab-list").expect("the command Hide the tab list has a row");
    assert_eq!(row.command, Some(Command::HideTabList));
    assert_eq!(row.words, Command::HideTabList.title());
    assert_eq!(row.group, Group::More);
    assert!(row.rebindable, "a key can be given to it");
    assert!(row.default_chords().is_empty(), "Cursio gives it none: a command that had no key keeps having none");
    assert_eq!(row.contexts().collect::<Vec<_>>(), ["Workspace"], "it works in the window, as the palette's commands do");
    assert!(row.action().partial_eq(&crate::actions::RunCommand(Command::HideTabList)), "its key runs the command through the one door");
    // A row that is written is what it was: its action is its own.
    assert!(row_of("new-tab").expect("a row").action().partial_eq(&crate::actions::NewTab));
}

#[gpui_kit::test]
fn a_key_given_to_such_a_command_is_bound_to_its_run_and_quiet_while_the_palette_is_open_and_none_is_bound_before(cx: &mut gpui_kit::TestAppContext) {
    let before = made(cx, &KeysConfig::default());
    assert!(!before.iter().any(|line| line.contains("RunCommand")), "no key is given to a command that had none: {before:?}");
    let own = made(cx, &given(&[("hide-tab-list", &["alt-cmd-l"])]));
    assert!(own.contains(&"alt-cmd-l\tcursio::RunCommand\tWorkspace".to_string()), "{own:?}");
    assert!(own.contains(&"alt-cmd-l\tzed::NoAction\tPalette".to_string()), "the list that is open has the keyboard, as it has for the other commands' keys");
    let none: Vec<&String> = own.iter().filter(|line| line.contains("RunCommand")).collect();
    assert_eq!(none.len(), 1, "one key, one binding: {none:?}");
    // A command that has no key still and is named with none has no binding.
    let taken_away = made(cx, &given(&[("hide-tab-list", &[])]));
    assert!(!taken_away.iter().any(|line| line.contains("RunCommand")));
}

#[test]
fn the_file_that_names_a_made_row_has_no_fault_one_that_names_no_command_has_and_a_key_that_another_command_has_is_a_clash() {
    let keys = given(&[("hide-tab-list", &["alt-cmd-l"])]);
    assert_eq!(edit::problems(&keys), Vec::<String>::new(), "the id of a made row is a command's id");
    assert!(!edit::problems(&given(&[("hide-the-tab-list", &["alt-cmd-l"])])).is_empty(), "an id that is no row is still told");
    let row = row_of("hide-tab-list").expect("a row");
    assert!(edit::is_changed(row, &keys), "a key given to it is a change, and the page offers to put it back");
    assert!(!edit::is_changed(row, &KeysConfig::default()));
    // The key of New tab given to it: the pair is found, whichever of the two comes first in the table.
    let clash = given(&[("hide-tab-list", &["cmd-t"])]);
    assert!(
        edit::clashes(&clash).iter().any(|(first, second, _)| [first.id, second.id].contains(&"new-tab") && [first.id, second.id].contains(&"hide-tab-list")),
        "{:?}",
        edit::clashes(&clash).iter().map(|(first, second, chord)| format!("{} {} {}", first.id, second.id, chord.unparse())).collect::<Vec<_>>()
    );
}

#[test]
fn the_palette_shows_the_key_that_was_given_to_such_a_command_and_the_menu_of_its_row_can_change_it() {
    super::live::remember(&KeysConfig::default());
    assert_eq!(Command::HideTabList.shortcut(), None, "no key until one is given");
    assert!(Command::HideTabList.has_rebindable_key(), "`Change keybinding` on its row of the palette goes to its recorder");
    assert_eq!(Command::HideTabList.bind_id(), Some("hide-tab-list"));
    super::live::remember(&given(&[("hide-tab-list", &["alt-cmd-l"])]));
    assert_eq!(Command::HideTabList.shortcut(), Some("\u{2325}\u{2318}L"), "the key a person gave is the one shown");
    super::live::remember(&KeysConfig::default());
}
