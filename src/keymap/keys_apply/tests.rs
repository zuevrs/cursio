//! Which of the keys that another terminal had are Cursio's now (`moved`, for the welcome's short list): only the ones that are in `[keys]`, a command once,
//! and none for a person who moved nothing.

use super::*;
use crate::import::KeyPlan;
use crate::import::KeySource;
use crate::testkit::import::tests_folder;

fn keys_of(rows: &[(&str, &[&str])], prefix: Option<&str>) -> KeysConfig {
    KeysConfig {
        rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(),
        prefix: prefix.map(str::to_string),
        problems: Vec::new(),
        ..KeysConfig::default()
    }
}

fn read_of(plans: Vec<KeyPlan>) -> KeyRead {
    KeyRead { plans, ..KeyRead::default() }
}

fn title(id: &str) -> String {
    row_of(id).expect("a command of the table").words.to_string()
}

#[test]
fn a_key_that_is_in_the_config_now_is_listed_with_its_command_and_the_key_as_cursio_shows_it() {
    let read = read_of(vec![
        KeyPlan::mapped("cmd+j", "new_tab", "new-tab", "cmd-j".to_string()),
        KeyPlan::mapped("C-a |", "split-window -h", "split-right", "prefix |".to_string()),
        KeyPlan::left("C-a r", "source-file", "Cursio has no command for this"),
    ]);
    let keys = keys_of(&[("new-tab", &["cmd-j"]), ("split-right", &["prefix |"])], Some("ctrl-a"));
    let got = moved(&[&read], &keys, 5);
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!((got[0].theirs.as_str(), got[0].command.as_str()), ("cmd+j", title("new-tab").as_str()));
    assert!(!got[0].glyphs.is_empty());
    assert_eq!(got[1].theirs, "C-a |");
    assert_eq!(got[1].command, title("split-right"));
    let shown = Token::parse("prefix |").expect("a key after the prefix").glyphs_after(Chord::parse("ctrl-a").as_ref());
    assert_eq!(got[1].glyphs, shown, "the key after the prefix is shown with the prefix that the config has");
}

#[test]
fn nothing_is_listed_when_nothing_was_moved() {
    let read = read_of(vec![KeyPlan::mapped("cmd+j", "new_tab", "new-tab", "cmd-j".to_string())]);
    assert!(moved(&[&read], &KeysConfig::default(), 5).is_empty(), "no row: nothing was moved");
    // A row of the command that holds another key is not this key.
    assert!(moved(&[&read], &keys_of(&[("new-tab", &["cmd-k"])], None), 5).is_empty());
    // A row of another command that holds the key is not this command.
    assert!(moved(&[&read], &keys_of(&[("close-tab", &["cmd-j"])], None), 5).is_empty());
    // No file at all.
    assert!(moved(&[], &keys_of(&[("new-tab", &["cmd-j"])], None), 5).is_empty());
    // A file of keys that all have no counterpart.
    let left = read_of(vec![KeyPlan::left("C-a r", "source-file", "Cursio has no command for this")]);
    assert!(moved(&[&left], &keys_of(&[("new-tab", &["cmd-j"])], None), 5).is_empty());
}

#[test]
fn a_command_is_listed_once_even_when_two_keys_of_the_file_go_to_it() {
    let read = read_of(vec![
        KeyPlan::mapped("cmd+j", "new_tab", "new-tab", "cmd-j".to_string()),
        KeyPlan::mapped("ctrl+shift+j", "new_tab", "new-tab", "ctrl-shift-j".to_string()),
    ]);
    let got = moved(&[&read], &keys_of(&[("new-tab", &["cmd-j", "ctrl-shift-j"])], None), 5);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].theirs, "cmd+j", "the first is the one that is shown");
}

#[test]
fn no_more_than_the_most_asked_for_come_out_in_the_order_of_the_files() {
    let commands = ["new-tab", "close-tab", "next-tab", "previous-tab", "split-right", "split-down", "close-pane", "find"];
    let words = ["cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8"];
    let first = read_of(commands[..4].iter().zip(words).map(|(id, word)| KeyPlan::mapped(word, "x", id, word.to_string())).collect());
    let second = read_of(commands[4..].iter().zip(&words[4..]).map(|(id, word)| KeyPlan::mapped(word, "x", id, word.to_string())).collect());
    let rows: Vec<(&str, &[&str])> = commands.iter().zip(words.iter()).map(|(id, word)| (*id, std::slice::from_ref(word))).collect();
    let keys = keys_of(&rows, None);
    let got = moved(&[&first, &second], &keys, 5);
    assert_eq!(got.iter().map(|one| one.theirs.as_str()).collect::<Vec<_>>(), ["cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5"]);
    assert_eq!(moved(&[&first, &second], &keys, 1).len(), 1);
    assert!(moved(&[&first, &second], &keys, 0).is_empty());
    assert_eq!(moved(&[&first, &second], &keys, 100).len(), 8);
}

#[test]
fn a_word_of_the_file_that_is_no_key_and_a_command_that_is_no_command_do_not_break_the_list() {
    let read = read_of(vec![
        KeyPlan::mapped("x", "x", "no-such-command", "cmd-9".to_string()),
        KeyPlan::mapped("y", "y", "new-tab", "not a key".to_string()),
        KeyPlan::mapped("cmd+j", "new_tab", "new-tab", "cmd-j".to_string()),
    ]);
    let keys = keys_of(&[("no-such-command", &["cmd-9"]), ("new-tab", &["not a key", "cmd-j"])], None);
    let got = moved(&[&read], &keys, 5);
    // The unknown command still has a row in the config that holds the key, so it is shown by its id; the word that is no key is left out.
    assert_eq!(got.iter().map(|one| one.theirs.as_str()).collect::<Vec<_>>(), ["x", "cmd+j"]);
    assert_eq!(got[0].command, "no-such-command");
}

#[test]
fn the_files_are_read_as_the_sheet_reads_them_and_one_that_cannot_be_read_has_no_keys_here() {
    let folder = tests_folder("keys-apply-moved");
    let tmux = folder.join("tmux.conf");
    std::fs::write(&tmux, "set -g prefix C-a\nbind c new-window\nbind r source-file ~/.tmux.conf\n").unwrap();
    let wide = folder.join("kitty.conf");
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend("map cmd+t new_tab\n".encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&wide, bytes).unwrap();
    let gone = folder.join("gone.conf");
    let found = [
        KeyFound { source: KeySource::Tmux, path: tmux },
        KeyFound { source: KeySource::Kitty, path: wide },
        KeyFound { source: KeySource::Zellij, path: gone },
    ];
    let keys = keys_of(&[("new-tab", &["prefix c"])], Some("ctrl-a"));
    let got = moved_in(&found, &keys, 5);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].theirs, "C-a c");
    assert!(moved_in(&found, &KeysConfig::default(), 5).is_empty());
    assert!(moved_in(&[], &keys, 5).is_empty());
}
