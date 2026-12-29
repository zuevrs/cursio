//! `[keys]` of the config (k3 of `build83_keys_layer`): how it is read, what it says when it is wrong, and how the settings write it and take it out
//! again. What a key means is `keymap/` and is not here: the headless build, which has no window, keeps and writes this table all the same.

use super::*;
use crate::config_edit::{self, Pick};

fn parse(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn write(text: &str, pick: &Pick) -> String {
    config_edit::apply(text, &pick.changes()).unwrap_or_else(|error| panic!("{pick:?}: {error}"))
}

fn one(id: &'static str, chords: &[&str]) -> Pick {
    Pick::Keys(vec![(id, Some(chords.iter().map(|chord| chord.to_string()).collect()))])
}

#[test]
fn a_file_that_says_nothing_of_the_keys_is_the_keys_cursio_gives() {
    let config = parse("");
    assert_eq!(config.keys, KeysConfig::default());
    assert_eq!(config.keymap_prefix, None);
    assert!(Config::default().keys.rows.is_empty() && Config::default().keys.problems.is_empty());
}

#[test]
fn a_command_names_one_key_as_a_string_or_any_number_of_them_as_a_list() {
    let config = parse("[keys]\nnew-tab = \"cmd-shift-x\"\nnext-tab = [\"cmd-shift-y\", \"ctrl-tab\"]\nquit = []\n");
    let rows = &config.keys.rows;
    assert_eq!(rows["new-tab"], ["cmd-shift-x"]);
    assert_eq!(rows["next-tab"], ["cmd-shift-y", "ctrl-tab"]);
    assert_eq!(rows["quit"], Vec::<String>::new(), "a list of none is a command with no key");
    assert!(config.keys.problems.is_empty(), "{:?}", config.keys.problems);
}

#[test]
fn what_is_not_a_key_is_kept_as_it_is_for_the_window_to_say_and_what_is_not_text_is_told_here() {
    let config = parse("[keys]\nnew-tab = \"banana\"\nfind = 5\nhide = [\"cmd-h\", 7]\npaste = [\"\", \"cmd-v\"]\n");
    // A word that is no key is the window's to say (it can name the chords); here it is kept so that it is written back as it was.
    assert_eq!(config.keys.rows["new-tab"], ["banana"]);
    assert_eq!(config.keys.rows["paste"], ["cmd-v"], "an empty word is nothing");
    assert!(!config.keys.rows.contains_key("find") && !config.keys.rows.contains_key("hide"), "a value of the wrong kind leaves the command as it is");
    assert_eq!(config.keys.problems.len(), 2, "{:?}", config.keys.problems);
    assert!(config.keys.problems[0].starts_with("keys.find is not a chord or a list of chords"), "{:?}", config.keys.problems);
    assert!(config.keys.problems[1].starts_with("keys.hide has an entry that is not text"), "{:?}", config.keys.problems);
    let not_a_table = parse("keys = 3\n");
    assert_eq!(not_a_table.keys.problems, ["`keys` is not a [keys] table"]);
}

#[test]
fn the_key_that_opens_a_chain_is_a_key_of_the_top_and_is_kept_with_the_keys() {
    let config = parse("keymap_prefix = \"ctrl-b\"\n");
    assert_eq!(config.keymap_prefix.as_deref(), Some("ctrl-b"));
    assert_eq!(config.keys.prefix.as_deref(), Some("ctrl-b"));
    assert_eq!(parse("keymap_prefix = \"  \"\n").keys.prefix, None, "spaces are none");
    assert_ne!(parse("").keys, config.keys, "a change of the prefix is a change of the keys, which the window binds again for");
}

#[test]
fn a_command_that_is_given_keys_is_written_in_a_table_that_is_made_for_it_and_put_back_it_leaves_the_file_as_it_was() {
    let text = "# my settings\ntheme = \"dark\"\n";
    let after = write(text, &one("new-tab", &["cmd-shift-x"]));
    assert!(after.starts_with(text), "what was there stays first: {after}");
    assert!(after.contains("[keys]") && after.contains("new-tab = [\"cmd-shift-x\"]"), "{after}");
    assert_eq!(parse(&after).keys.rows["new-tab"], ["cmd-shift-x"]);
    let two = write(&after, &one("next-tab", &["cmd-shift-y", "ctrl-tab"]));
    assert!(two.contains("next-tab = [\"cmd-shift-y\", \"ctrl-tab\"]"), "{two}");
    assert!(two.contains("new-tab = [\"cmd-shift-x\"]"), "the other command is as it was: {two}");
    // Another key for the same command is the same line, changed.
    let changed = write(&two, &one("new-tab", &["cmd-shift-z"]));
    assert_eq!(changed.matches("new-tab").count(), 1, "{changed}");
    // Put back: the line is taken out, and the table with the last of them, so the file is as it was.
    let one_less = write(&two, &Pick::Keys(vec![("new-tab", None)]));
    assert!(!one_less.contains("new-tab") && one_less.contains("next-tab"), "{one_less}");
    let back = write(&one_less, &Pick::Keys(vec![("next-tab", None)]));
    assert_eq!(back, text, "nothing is left of what was set and put back");
}

#[test]
fn a_command_with_no_key_is_an_empty_list_and_a_command_put_back_that_was_never_set_changes_nothing() {
    let after = write("", &one("quit", &[]));
    assert!(after.contains("quit = []"), "{after}");
    assert_eq!(parse(&after).keys.rows["quit"], Vec::<String>::new());
    let text = "theme = \"light\"\n";
    assert_eq!(write(text, &Pick::Keys(vec![("quit", None)])), text);
}

#[test]
fn restoring_every_key_takes_the_whole_table_out_and_nothing_else() {
    let text = "theme = \"dark\"\n\n[keys]\n# a note of mine\nnew-tab = [\"cmd-shift-x\"]\nzzz = [\"cmd-q\"]\n\n[font]\nsize = 15\n";
    let after = write(text, &Pick::KeysRestore);
    assert!(!after.contains("[keys]") && !after.contains("new-tab") && !after.contains("zzz"), "{after}");
    assert!(after.contains("theme = \"dark\"") && after.contains("[font]") && after.contains("size = 15"), "{after}");
    assert_eq!(parse(&after).keys, KeysConfig::default());
}

/// b901: an entry that types a key (`send-ctrl-u`) has no command to go back to the key of: the page does not list it, so a person who wrote it in
/// the file would lose it with no sign when every command's key is put back.
#[test]
fn restoring_every_key_leaves_the_entries_that_type_a_key_and_a_file_with_only_those_has_nothing_to_restore() {
    let text = "theme = \"dark\"\n\n[keys]\nnew-tab = [\"cmd-shift-x\"]\nsend-ctrl-u = \"cmd-shift-u\"\n# the program reads F5\nsend-f5 = [\"alt-cmd-r\"]\nzzz = [\"cmd-q\"]\n\n[font]\nsize = 15\n";
    let after = write(text, &Pick::KeysRestore);
    assert!(!after.contains("new-tab") && !after.contains("zzz"), "every command's key and every id that is no command are taken out: {after}");
    assert!(after.contains("send-ctrl-u = \"cmd-shift-u\"") && after.contains("# the program reads F5\nsend-f5 = [\"alt-cmd-r\"]"), "{after}");
    assert!(after.contains("theme = \"dark\"") && after.contains("[font]") && after.contains("size = 15"), "{after}");
    assert_eq!(parse(&after).keys.rows.keys().collect::<Vec<_>>(), ["send-ctrl-u", "send-f5"]);
    assert_eq!(write(&after, &Pick::KeysRestore), after, "what is left is no command's key: a second Restore changes nothing");
    // With no entry of the kind in the table the whole table still goes with the last key.
    let plain = write("[keys]\nnew-tab = [\"cmd-shift-x\"]\n", &Pick::KeysRestore);
    assert!(!plain.contains("[keys]") && !plain.contains("new-tab"), "{plain:?}");
    // And `keys` that is no table at all has nothing in it to keep: it goes as it always did.
    assert_eq!(write("theme = \"dark\"\nkeys = 3\n", &Pick::KeysRestore), "theme = \"dark\"\n");
}

#[test]
fn the_prefix_is_set_changed_and_taken_out_with_nothing_else_touched() {
    let text = "# top\ntheme = \"dark\"\n\n[font]\nsize = 15\n";
    let set = write(text, &Pick::KeymapPrefix(Some("ctrl-b".to_string())));
    assert!(set.contains("keymap_prefix = \"ctrl-b\"") && set.contains("# top") && set.contains("[font]"), "{set}");
    // A key of the top that is written after a table would be read as a key of the table: it has to be above the first one.
    assert!(set.find("keymap_prefix").unwrap() < set.find("[font]").unwrap(), "{set}");
    assert_eq!(parse(&set).keys.prefix.as_deref(), Some("ctrl-b"));
    let other = write(&set, &Pick::KeymapPrefix(Some("ctrl-a".to_string())));
    assert_eq!(other.matches("keymap_prefix").count(), 1);
    assert_eq!(write(&other, &Pick::KeymapPrefix(None)), text);
}

#[test]
fn a_hand_that_made_the_keys_a_mess_still_leaves_a_config_that_is_read() {
    // A table that is not a table, written to: the editor says why and writes nothing.
    let refused = config_edit::apply("keys = 3\n", &one("new-tab", &["cmd-t"]).changes());
    assert!(refused.is_err(), "{refused:?}");
    // And the file as it is is read, with the line that says what is wrong.
    assert_eq!(parse("keys = 3\n").keys.problems.len(), 1);
}
