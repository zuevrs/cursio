//! `bring`: the keys of another terminal, brought to the keys a person has. Nothing a person has is taken away, a key that another command has is
//! not given again, a word that is no key is left, and a key after a prefix sets the prefix only when a key that needs it is written.

use super::*;
use crate::config::KeysConfig;
use crate::keymap::table::ROWS;

fn keys(rows: &[(&str, &[&str])], prefix: Option<&str>) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, words) in rows {
        keys.rows.insert((*id).to_string(), words.iter().map(|word| (*word).to_string()).collect());
    }
    keys.prefix = prefix.map(str::to_string);
    keys
}

fn ask<'a>(id: &'a str, word: &'a str) -> Wanted<'a> {
    Wanted { id, word, prefix: None }
}

fn after<'a>(id: &'a str, word: &'a str, prefix: &'a str) -> Wanted<'a> {
    Wanted { id, word, prefix: Some(prefix) }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_string()).collect()
}

#[test]
fn a_key_the_command_lacks_is_added_to_the_keys_it_has() {
    let brought = bring(&KeysConfig::default(), &[ask("new-tab", "ctrl-alt-t")]);
    assert_eq!(brought.fates, [Fate::Added]);
    assert_eq!(brought.rows, [("new-tab", words(&["cmd-t", "ctrl-alt-t"]))], "the list that is written has the key the command had");
    assert_eq!(brought.prefix, None);
    assert_eq!(brought.added(), 1);
}

#[test]
fn a_key_the_command_has_already_is_not_written_again() {
    let brought = bring(&KeysConfig::default(), &[ask("new-tab", "cmd-t")]);
    assert_eq!(brought.fates, [Fate::Has]);
    assert!(brought.rows.is_empty(), "{:?}", brought.rows);
    assert_eq!(Fate::Has.remark().as_deref(), Some("Cursio has this key for it already"));
}

#[test]
fn a_key_asked_twice_is_written_once() {
    let brought = bring(&KeysConfig::default(), &[ask("new-tab", "ctrl-alt-t"), ask("new-tab", "ctrl-alt-t")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::Has]);
    assert_eq!(brought.rows, [("new-tab", words(&["cmd-t", "ctrl-alt-t"]))]);
}

#[test]
fn a_command_the_person_gave_keys_to_keeps_them_and_says_so() {
    let mine = keys(&[("new-tab", &["cmd-shift-x"])], None);
    let brought = bring(&mine, &[ask("new-tab", "ctrl-alt-t"), ask("close-tab", "ctrl-alt-w")]);
    assert_eq!(brought.fates, [Fate::Theirs, Fate::Added]);
    // Mended to the new fact (b3822): the list that the command starts from is the table's one chord, Option-Command-W.
    assert_eq!(brought.rows, [("close-tab", words(&["alt-cmd-w", "ctrl-alt-w"]))], "the row of the person's own command is not touched");
    assert_eq!(Fate::Theirs.remark().as_deref(), Some("You chose keys for this command, and they stay"));
    // Even when the person's own list is empty (no key at all): it is theirs.
    let none = keys(&[("new-tab", &[])], None);
    assert_eq!(bring(&none, &[ask("new-tab", "ctrl-alt-t")]).fates, [Fate::Theirs]);
}

#[test]
fn a_key_another_command_has_is_not_given_again() {
    let brought = bring(&KeysConfig::default(), &[ask("zoom-pane", "cmd-t")]);
    assert_eq!(brought.fates, [Fate::Taken("New tab")], "cmd-t is New tab's");
    assert!(brought.rows.is_empty());
    assert_eq!(brought.added(), 0);
    // A key a person gave another command is theirs too.
    let mine = keys(&[("find", &["ctrl-alt-q"])], None);
    assert_eq!(bring(&mine, &[ask("zoom-pane", "ctrl-alt-q")]).fates, [Fate::Taken("Find")]);
    // And two keys of the same file that want one key: the first has it.
    let brought = bring(&KeysConfig::default(), &[ask("zoom-pane", "ctrl-alt-q"), ask("next-pane", "ctrl-alt-q")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::Taken("Zoom pane")]);
}

#[test]
fn a_word_that_is_no_key_or_no_command_that_can_change_is_left() {
    let brought = bring(
        &KeysConfig::default(),
        &[ask("no-such-command", "cmd-t"), ask("new-tab", "not a key"), ask("new-tab", ""), ask("emoji-and-symbols", "ctrl-alt-e")],
    );
    assert_eq!(brought.fates, [Fate::Fixed, Fate::Fixed, Fate::Fixed, Fate::Fixed]);
    assert!(brought.rows.is_empty());
    assert!(Fate::Fixed.remark().is_some());
}

#[test]
fn a_key_after_a_prefix_gives_the_prefix_when_there_is_none() {
    // `find` has no key after the prefix by default: its row is written, and so is the prefix.
    let brought = bring(&KeysConfig::default(), &[after("find", "prefix w", "ctrl-a")]);
    assert_eq!(brought.fates, [Fate::Added]);
    assert_eq!(brought.rows, [("find", words(&["cmd-f", "prefix w"]))]);
    assert_eq!(brought.prefix.as_deref(), Some("ctrl-a"));
}

#[test]
fn a_key_after_a_prefix_that_cursio_gives_the_command_anyway_needs_only_the_prefix() {
    // New tab has `prefix c` once there is a prefix (tmux's own), so only the prefix is written.
    let brought = bring(&KeysConfig::default(), &[after("new-tab", "prefix c", "ctrl-a"), after("split-right", "prefix %", "ctrl-a")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::Added]);
    assert!(brought.rows.is_empty(), "{:?}", brought.rows);
    assert_eq!(brought.prefix.as_deref(), Some("ctrl-a"));
    assert_eq!(brought.added(), 2);
}

#[test]
fn a_row_written_with_the_prefix_keeps_the_keys_after_it_that_the_command_has() {
    // Split right has `prefix %` by default once there is a prefix: the row for its other new key keeps it, so it is not lost to the row.
    let brought = bring(&KeysConfig::default(), &[ask("split-right", "ctrl-alt-d"), after("find", "prefix w", "ctrl-a")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::Added]);
    assert_eq!(brought.rows[0], ("split-right", words(&["cmd-d", "prefix %", "ctrl-alt-d"])));
    assert_eq!(brought.prefix.as_deref(), Some("ctrl-a"));
}

#[test]
fn a_person_with_a_prefix_keeps_it_and_the_keys_follow_it() {
    let mine = keys(&[], Some("ctrl-b"));
    let brought = bring(&mine, &[after("find", "prefix w", "ctrl-a")]);
    assert_eq!(brought.fates, [Fate::Added]);
    assert_eq!(brought.prefix, None, "the person's own prefix is not changed");
    assert_eq!(brought.rows, [("find", words(&["cmd-f", "prefix w"]))]);
}

#[test]
fn files_with_different_prefixes_are_not_mixed() {
    let brought = bring(&KeysConfig::default(), &[after("find", "prefix w", "ctrl-a"), after("equalize-panes", "prefix =", "ctrl-b")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::OtherPrefix]);
    assert_eq!(brought.prefix.as_deref(), Some("ctrl-a"), "the first file that has a prefix gives it");
    assert_eq!(brought.rows, [("find", words(&["cmd-f", "prefix w"]))]);
    // The same prefix written another way is the same one.
    let brought = bring(&KeysConfig::default(), &[after("find", "prefix w", "ctrl-a"), after("equalize-panes", "prefix =", "ctrl-a")]);
    assert_eq!(brought.fates, [Fate::Added, Fate::Added]);
}

#[test]
fn no_key_after_a_prefix_is_written_when_there_is_no_prefix_to_follow() {
    let brought = bring(&KeysConfig::default(), &[ask("find", "prefix w")]);
    assert_eq!(brought.fates, [Fate::NoPrefix]);
    assert!(brought.rows.is_empty());
    assert_eq!(brought.prefix, None);
}

#[test]
fn the_prefix_is_not_set_when_no_key_that_needs_it_is_written() {
    // Find is the person's own, so its key after the prefix is not written; nothing needs the prefix.
    let mine = keys(&[("find", &["cmd-f"])], None);
    let brought = bring(&mine, &[after("find", "prefix w", "ctrl-a"), ask("new-tab", "ctrl-alt-t")]);
    assert_eq!(brought.fates, [Fate::Theirs, Fate::Added]);
    assert_eq!(brought.prefix, None);
    // And the row that is written is worked out without the prefix: it has no key after one that the prefix would have given.
    assert_eq!(brought.rows, [("new-tab", words(&["cmd-t", "ctrl-alt-t"]))]);
}

#[test]
fn a_list_of_a_file_is_met_whatever_it_asks_for() {
    // Every command that can change, asked for a key of its own, and then asked again: a row for each, a fate for each, no panic.
    let ids: Vec<&'static str> = ROWS.iter().filter(|row| row.rebindable).map(|row| row.id).take(40).collect();
    let words_of: Vec<String> = (0..ids.len()).map(|at| format!("ctrl-alt-f{}", at % 12 + 1)).collect();
    let wanted: Vec<Wanted<'_>> = ids.iter().zip(&words_of).map(|(id, word)| Wanted { id, word, prefix: None }).collect();
    let brought = bring(&KeysConfig::default(), &wanted);
    assert_eq!(brought.fates.len(), wanted.len(), "one fate for each key asked");
    assert!(brought.added() >= 1);
    // Whatever was written is a list that the keymap reads back as it is.
    for (id, list) in &brought.rows {
        assert!(row_of(id).is_some(), "{id}");
        assert!(list.iter().all(|word| Token::parse(word).is_some()), "{id}: {list:?}");
    }
}

#[test]
fn the_line_says_how_many_keys_were_read_and_how_many_were_left_out() {
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert_eq!(read_line(&KeysConfig::default()), "Read 0 keys from your settings file");
    assert_eq!(read_line(&keys(&[("new-tab", &["cmd-t"])], None)), "Read 1 key from your settings file");
    let some = keys(&[("new-tab", &["cmd-t", "ctrl-alt-t"]), ("find", &["cmd-f"]), ("no-such-command", &["cmd-x"]), ("zoom-pane", &["not a key"])], None);
    // Three words are keys of commands that exist; two things are left out: a command that is none, and a word that is no key.
    assert_eq!(read_line(&some), "Read 3 keys from your settings file, 2 left out");
}

#[test]
fn a_prefix_that_is_no_key_is_left_out_and_a_command_that_cannot_change_is_not_counted() {
    let bad_prefix = keys(&[("new-tab", &["prefix c"])], Some("not a key"));
    let line = read_line(&bad_prefix);
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert!(line.starts_with("Read 1 key from your settings file, "), "{line}");
    assert!(line.ends_with(" left out"), "{line}");
    let fixed = keys(&[("emoji-and-symbols", &["ctrl-alt-e"])], None);
    assert_eq!(read_line(&fixed), "Read 0 keys from your settings file, 1 left out", "the system's own command keeps its key and is told");
}
