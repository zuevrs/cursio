//! What `[[key_run]]` is read as (`key_runs.rs`; k3 of `build184`): the words of the table, what is left out with a line that says why, the file kept
//! whole when something else in it is written, and the lines that were said yes to kept in the layout.

use super::key_runs::*;

/// The entries of a file that says `text` (the TOML of the whole file).
fn read(text: &str) -> KeyRuns {
    let value: toml::Value = toml::from_str(text).expect("the text of the test is a table");
    KeyRuns::read(value.get("key_run"))
}

#[test]
fn an_entry_with_a_key_and_a_line_is_read_whole_and_goes_to_the_background_when_it_says_no_place() {
    let read = read("[[key_run]]\nkeys = [\"cmd-shift-u\"]\nrun = \"~/bin/thing --flag\"\nname = \"Thing\"\ncwd = \"~/work\"\n");
    assert_eq!(read.problems, Vec::<String>::new());
    let [run] = &read.runs[..] else { panic!("one entry: {:?}", read.runs) };
    assert_eq!(run.keys, ["cmd-shift-u"]);
    assert_eq!((run.run.as_str(), run.name.as_deref(), run.cwd.as_deref()), ("~/bin/thing --flag", Some("Thing"), Some("~/work")));
    assert_eq!(run.place, Place::Background, "an entry that says nothing about where runs out of sight");
}

#[test]
fn in_is_one_of_three_words_and_a_capital_or_an_underscore_does_no_harm() {
    for (word, place) in
        [("background", Place::Background), ("pane", Place::Pane), ("new-terminal", Place::NewTerminal), ("New_Terminal", Place::NewTerminal), (" PANE ", Place::Pane)]
    {
        let read = read(&format!("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"x\"\nin = \"{word}\"\n"));
        assert_eq!(read.problems, Vec::<String>::new(), "{word:?}");
        assert_eq!(read.runs[0].place, place, "{word:?}");
    }
    assert_eq!([Place::Background.word(), Place::Pane.word(), Place::NewTerminal.word()], ["background", "pane", "new-terminal"]);
}

#[test]
fn a_place_that_is_none_of_the_three_leaves_the_entry_out_and_says_which_word_it_was() {
    // An entry that is left out is never run somewhere else than it was meant to: a typo does not make a program run in the background.
    let window = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"thing\"\nin = \"window\"\n");
    assert!(window.runs.is_empty(), "{:?}", window.runs);
    assert_eq!(window.problems, ["key_run \"thing\": in is window, which is none of background, pane and new-terminal: it is left out"]);
    let not_text = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"thing\"\nin = 3\n");
    assert!(not_text.runs.is_empty());
    assert_eq!(not_text.problems, ["key_run \"thing\": in is not background, pane or new-terminal: it is left out"]);
}

#[test]
fn an_entry_with_no_line_or_no_key_is_left_out_with_a_line_and_the_others_are_kept() {
    let read = read("[[key_run]]\nkeys = \"cmd-u\"\n\n[[key_run]]\nrun = \"thing\"\n\n[[key_run]]\nkeys = [\"cmd-j\"]\nrun = \"other\"\n");
    let [kept] = &read.runs[..] else { panic!("only the whole one is kept: {:?}", read.runs) };
    assert_eq!(kept.run, "other");
    assert_eq!(read.problems, ["key_run 1 has no run: it is left out", "key_run \"thing\" has no key: nothing would run it, so it is left out"]);
}

#[test]
fn a_line_of_more_than_one_line_is_left_out_and_so_is_one_longer_than_a_thousand_letters() {
    let two = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"a\\nb\"\n");
    assert!(two.runs.is_empty());
    assert!(two.problems.len() == 1 && two.problems[0].contains("run is more than one line"), "{:?}", two.problems);

    let long = read(&format!("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"{}\"\n", "a".repeat(MOST_LINE + 1)));
    assert!(long.runs.is_empty());
    assert!(long.problems.len() == 1 && long.problems[0].contains("run is longer than 1000 letters"), "{:?}", long.problems);

    let fits = read(&format!("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"{}\"\n", "a".repeat(MOST_LINE)));
    assert_eq!((fits.runs.len(), fits.problems.len()), (1, 0), "{:?}", fits.problems);

    let empty = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"   \"\n");
    assert!(empty.runs.is_empty() && empty.problems[0].contains("run is empty"), "{:?}", empty.problems);
    let number = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = 3\n");
    assert!(number.runs.is_empty() && number.problems[0].contains("run is not text"), "{:?}", number.problems);
}

#[test]
fn keys_may_be_a_word_or_a_list_and_a_key_that_is_not_text_is_told_while_the_rest_are_kept() {
    assert_eq!(read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"x\"\n").runs[0].keys, ["cmd-u"]);
    let list = read("[[key_run]]\nkeys = [\"cmd-u\", 7, \"cmd-j\"]\nrun = \"x\"\n");
    assert_eq!(list.runs[0].keys, ["cmd-u", "cmd-j"]);
    assert_eq!(list.problems, ["key_run \"x\": a key that is not text is left out"]);
    let not_keys = read("[[key_run]]\nkeys = 3\nrun = \"x\"\n");
    assert!(not_keys.runs.is_empty(), "an entry with no key has nothing to run it");
    assert_eq!(not_keys.problems[0], "key_run \"x\": keys is not a key or a list of keys: the entry has none");
}

#[test]
fn more_than_the_most_keys_in_one_entry_are_cut_with_one_line() {
    let keys: Vec<String> = (0..MOST_KEYS + 2).map(|at| format!("\"cmd-{}\"", (b'a' + at as u8) as char)).collect();
    let read = read(&format!("[[key_run]]\nkeys = [{}]\nrun = \"x\"\n", keys.join(", ")));
    assert_eq!(read.runs[0].keys.len(), MOST_KEYS);
    assert_eq!(read.problems, [format!("key_run \"x\": more than {MOST_KEYS} keys, the rest are left out")]);
}

#[test]
fn more_than_the_most_entries_are_cut_with_one_line_that_says_from_which_one_on() {
    let mut text = String::new();
    for at in 0..MOST_RUNS + 3 {
        text.push_str(&format!("[[key_run]]\nkeys = \"cmd-{at}\"\nrun = \"x{at}\"\n"));
    }
    let read = read(&text);
    assert_eq!(read.runs.len(), MOST_RUNS);
    assert_eq!(read.problems, [format!("key_run: more than {MOST_RUNS} entries, from the {} on they are left out", MOST_RUNS + 1)]);
}

#[test]
fn a_value_that_is_not_a_list_of_tables_is_one_line_and_no_entry_and_no_table_is_nothing_at_all() {
    let value: toml::Value = toml::from_str("key_run = \"thing\"\n").unwrap();
    let read = KeyRuns::read(value.get("key_run"));
    assert!(read.is_empty());
    assert_eq!(read.problems, ["key_run is not a list of tables ([[key_run]]): it is left out"]);
    let value: toml::Value = toml::from_str("key_run = [3]\n").unwrap();
    assert_eq!(KeyRuns::read(value.get("key_run")).problems, ["key_run 1 is not a table: it is left out"]);
    let none = KeyRuns::read(None);
    assert!(none.is_empty() && none.problems.is_empty(), "a file with no table has no scripts and nothing to say");
}

#[test]
fn a_setting_it_does_not_know_is_told_and_does_not_leave_the_entry_out() {
    let read = read("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"x\"\nshell = \"zsh\"\n");
    assert_eq!(read.runs.len(), 1, "a word that is not a setting is the file's own business: the entry still runs");
    assert_eq!(
        read.problems,
        ["key_run \"x\": shell is not a setting of a key that runs a program (keys, run, in, cwd, name): ignored, and left in the file"]
    );
}

#[test]
fn a_name_is_cut_whole_at_forty_letters_and_a_cluster_is_not_cut_in_two_and_a_control_character_is_dropped() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let name = format!("{}{family}tail", "n".repeat(MOST_NAME - 3));
    let read = read(&format!("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"x\"\nname = \"{name}\"\n"));
    assert_eq!(read.runs[0].name.as_deref(), Some("n".repeat(MOST_NAME - 3).as_str()), "the family of emoji does not fit, so none of it is kept");
    let tabbed = read_name("a\\tb\\u0007c");
    assert_eq!(tabbed.as_deref(), Some("abc"));
}

/// The name that an entry with this (TOML-escaped) name is read with.
fn read_name(escaped: &str) -> Option<String> {
    read(&format!("[[key_run]]\nkeys = \"cmd-u\"\nrun = \"x\"\nname = \"{escaped}\"\n")).runs[0].name.clone()
}

#[test]
fn the_file_keeps_its_key_runs_and_its_key_modes_whole_when_another_setting_is_written() {
    let before = "theme = \"dark\"\n\n[[key_run]]\nkeys = [\"cmd-shift-u\"]\nrun = \"~/bin/thing\"\nin = \"pane\"\n\n[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\n";
    let change = crate::config_edit::Change::Set { table: "", key: "theme", value: crate::config_edit::Setting::Text("light".into()) };
    let after = crate::config_edit::apply(before, &[change]).expect("the file is written");
    assert!(after.contains("theme = \"light\""), "{after}");
    assert!(after.contains("[[key_run]]") && after.contains("run = \"~/bin/thing\"") && after.contains("in = \"pane\""), "{after}");
    assert!(after.contains("[[key_mode]]") && after.contains("h = \"focus-pane-left\""), "{after}");
}

#[test]
fn the_lines_that_were_said_yes_to_are_written_in_the_layout_and_a_layout_from_before_has_none() {
    let state = crate::config::State { key_runs_allowed: vec!["~/bin/thing --flag".into(), "make".into()], ..Default::default() };
    let text = serde_json::to_string(&state).expect("a layout is written");
    assert!(text.contains(r#""key_runs_allowed":["~/bin/thing --flag","make"]"#), "{text}");
    let back: crate::config::State = serde_json::from_str(&text).expect("and read again");
    assert_eq!(back.key_runs_allowed, state.key_runs_allowed);
    assert!(!serde_json::to_string(&crate::config::State::default()).unwrap().contains("key_runs_allowed"), "a layout with none writes no key");
    assert!(serde_json::from_str::<crate::config::State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().key_runs_allowed.is_empty());
}
