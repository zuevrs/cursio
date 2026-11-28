//! What `[[key_commands]]` is read as (`key_commands.rs`; b3659): the words of the table, what is left out with a line that says why, and the file kept whole
//! when something else in it is written. What the entries come to in the window (the keys, the commands, the run) is `keymap::run_commands_tests`.

use super::key_commands::*;

/// The entries of a file that says `text` (the TOML of the whole file).
fn read(text: &str) -> KeyCommands {
    let value: toml::Value = toml::from_str(text).expect("the text of the test is a table");
    KeyCommands::read(value.get("key_commands"))
}

#[test]
fn an_entry_with_a_key_and_commands_is_read_whole_and_the_commands_keep_the_order_of_the_file() {
    let read = read("[[key_commands]]\nkeys = [\"alt-cmd-r\"]\ncommands = [\"split-right\", \"focus-pane-right\", \"new-terminal\"]\nname = \"A terminal on the right\"\n");
    assert_eq!(read.problems, Vec::<String>::new());
    let [entry] = &read.entries[..] else { panic!("one entry: {:?}", read.entries) };
    assert_eq!(entry.keys, ["alt-cmd-r"]);
    assert_eq!(entry.commands, ["split-right", "focus-pane-right", "new-terminal"], "a person's order is the order they run in");
    assert_eq!(entry.name.as_deref(), Some("A terminal on the right"));
}

#[test]
fn a_key_or_a_command_may_be_a_bare_word_and_a_blank_one_is_dropped() {
    let read = read("[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = \"new-tab\"\n");
    assert_eq!(read.problems, Vec::<String>::new());
    assert_eq!((read.entries[0].keys.clone(), read.entries[0].commands.clone()), (vec!["alt-cmd-r".to_string()], vec!["new-tab".to_string()]));
    assert_eq!(read.entries[0].name, None, "no name is the names of the commands, which the window says");

    let spaced = read_text("[[key_commands]]\nkeys = [\" alt-cmd-r \"]\ncommands = [\" new-tab \", \"next-tab\"]\n");
    assert_eq!((spaced.keys, spaced.commands), (vec!["alt-cmd-r".to_string()], vec!["new-tab".to_string(), "next-tab".to_string()]));
}

/// The one entry of a file that has one.
fn read_text(text: &str) -> KeyCommand {
    read(text).entries.into_iter().next().expect("an entry")
}

#[test]
fn an_entry_with_no_commands_or_no_key_is_left_out_with_a_line_and_the_others_are_kept() {
    let read = read(
        "[[key_commands]]\nkeys = \"alt-cmd-r\"\n\n[[key_commands]]\ncommands = [\"new-tab\"]\nname = \"Tab\"\n\n[[key_commands]]\nkeys = [\"alt-cmd-j\"]\ncommands = [\"next-tab\", \"next-tab\"]\n",
    );
    let [kept] = &read.entries[..] else { panic!("only the whole one is kept: {:?}", read.entries) };
    assert_eq!(kept.commands, ["next-tab", "next-tab"], "a command twice runs twice: that is what a person wrote");
    assert_eq!(read.problems, ["key_commands 1 has no commands: it is left out", "key_commands \"Tab\" has no key: nothing would run it, so it is left out"]);
}

#[test]
fn a_command_or_a_key_that_is_not_text_is_told_while_the_rest_are_kept() {
    let list = read("[[key_commands]]\nname = \"x\"\nkeys = [\"alt-cmd-r\", 7]\ncommands = [\"new-tab\", 3, \"next-tab\"]\n");
    assert_eq!(list.entries[0].keys, ["alt-cmd-r"]);
    assert_eq!(list.entries[0].commands, ["new-tab", "next-tab"]);
    assert_eq!(list.problems, ["key_commands \"x\": a command that is not text is left out", "key_commands \"x\": a key that is not text is left out"]);

    let not_commands = read("[[key_commands]]\nname = \"x\"\nkeys = \"alt-cmd-r\"\ncommands = 3\n");
    assert!(not_commands.entries.is_empty(), "an entry with no command has nothing to run");
    assert_eq!(not_commands.problems[0], "key_commands \"x\": commands is not a command or a list of commands: the entry has none");
    let not_keys = read("[[key_commands]]\nname = \"x\"\nkeys = 3\ncommands = [\"new-tab\"]\n");
    assert!(not_keys.entries.is_empty(), "an entry with no key has nothing to run it");
    assert_eq!(not_keys.problems[0], "key_commands \"x\": keys is not a key or a list of keys: the entry has none");
}

#[test]
fn more_than_the_most_commands_or_keys_in_one_entry_are_cut_with_one_line_each() {
    let words = |count: usize, prefix: &str| (0..count).map(|at| format!("\"{prefix}{at}\"")).collect::<Vec<_>>().join(", ");
    let commands = read(&format!("[[key_commands]]\nname = \"x\"\nkeys = \"alt-cmd-r\"\ncommands = [{}]\n", words(MOST_COMMANDS + 2, "c")));
    assert_eq!(commands.entries[0].commands.len(), MOST_COMMANDS);
    assert_eq!(commands.problems, [format!("key_commands \"x\": more than {MOST_COMMANDS} commands, the rest are left out")]);
    let keys = read(&format!("[[key_commands]]\nname = \"x\"\nkeys = [{}]\ncommands = \"new-tab\"\n", words(MOST_KEYS + 2, "alt-cmd-")));
    assert_eq!(keys.entries[0].keys.len(), MOST_KEYS);
    assert_eq!(keys.problems, [format!("key_commands \"x\": more than {MOST_KEYS} keys, the rest are left out")]);
}

#[test]
fn more_than_the_most_entries_are_cut_with_one_line_that_says_from_which_one_on() {
    let mut text = String::new();
    for at in 0..MOST_ENTRIES + 3 {
        text.push_str(&format!("[[key_commands]]\nkeys = \"alt-cmd-{at}\"\ncommands = \"new-tab\"\n"));
    }
    let read = read(&text);
    assert_eq!(read.entries.len(), MOST_ENTRIES);
    assert_eq!(read.problems, [format!("key_commands: more than {MOST_ENTRIES} entries, from the {} on they are left out", MOST_ENTRIES + 1)]);
}

#[test]
fn a_value_that_is_not_a_list_of_tables_is_one_line_and_no_table_is_nothing_at_all() {
    let value: toml::Value = toml::from_str("key_commands = \"thing\"\n").unwrap();
    let read = KeyCommands::read(value.get("key_commands"));
    assert!(read.entries.is_empty());
    assert_eq!(read.problems, ["key_commands is not a list of tables ([[key_commands]]): it is left out"]);
    let value: toml::Value = toml::from_str("key_commands = [3]\n").unwrap();
    assert_eq!(KeyCommands::read(value.get("key_commands")).problems, ["key_commands 1 is not a table: it is left out"]);
    let none = KeyCommands::read(None);
    assert!(none.entries.is_empty() && none.problems.is_empty(), "a file with no table has no entries and nothing to say");
}

#[test]
fn a_setting_it_does_not_know_is_told_and_does_not_leave_the_entry_out() {
    let read = read("[[key_commands]]\nname = \"x\"\nkeys = \"alt-cmd-r\"\ncommands = \"new-tab\"\nin = \"pane\"\n");
    assert_eq!(read.entries.len(), 1, "a word that is not a setting is the file's own business: the entry still runs");
    assert_eq!(read.problems, ["key_commands \"x\": in is not a setting of a key that runs commands (keys, commands, name): ignored, and left in the file"]);
}

#[test]
fn a_name_is_cut_whole_at_forty_letters_and_a_cluster_is_not_cut_in_two_and_a_control_character_is_dropped() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let name = format!("{}{family}tail", "n".repeat(MOST_NAME - 3));
    let entry = read_text(&format!("[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = \"new-tab\"\nname = \"{name}\"\n"));
    assert_eq!(entry.name.as_deref(), Some("n".repeat(MOST_NAME - 3).as_str()), "the family of emoji does not fit, so none of it is kept");
    let tabbed = read_text("[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = \"new-tab\"\nname = \"a\\tb\\u0007c\"\n");
    assert_eq!(tabbed.name.as_deref(), Some("abc"));
}

/// The marks that set a stretch of text to run the other way round (`wire::is_turning`) are no control characters, and a name in a file that was copied from somewhere may have them: the name that the
/// entry keeps and the name in the line that tells of an entry that is left out have none, so that line is read from the left as it is written.
#[test]
fn a_name_has_none_of_the_marks_that_turn_a_line_round_in_the_entry_and_in_the_line_that_tells_of_it() {
    let marked = read_text("[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = \"new-tab\"\nname = \"ab\\u202ecd\\u2066\"\n");
    assert_eq!(marked.name.as_deref(), Some("abcd"));
    let told = read("[[key_commands]]\nname = \"ab\\u202ecd\"\nkeys = \"alt-cmd-r\"\n");
    assert_eq!(told.problems, ["key_commands \"abcd\" has no commands: it is left out"]);
}

#[test]
fn the_config_hands_the_entries_to_the_keys_whole_and_a_file_without_them_has_none() {
    let config = crate::config::Config::parse("[[key_commands]]\nkeys = \"alt-cmd-r\"\ncommands = [\"new-tab\", \"next-tab\"]\n").expect("a config");
    assert_eq!(config.keys.commands.entries.len(), 1);
    assert_eq!(config.keys.commands.entries[0].commands, ["new-tab", "next-tab"]);
    let none = crate::config::Config::parse("").expect("a config");
    assert_eq!(none.keys.commands, KeyCommands::default());
}

#[test]
fn the_file_keeps_its_key_commands_whole_when_another_setting_is_written() {
    let before = "theme = \"dark\"\n\n[[key_commands]]\nkeys = [\"alt-cmd-r\"]\ncommands = [\"split-right\", \"new-terminal\"]\nname = \"Two\"\n";
    let change = crate::config_edit::Change::Set { table: "", key: "theme", value: crate::config_edit::Setting::Text("light".into()) };
    let after = crate::config_edit::apply(before, &[change]).expect("the file is written");
    assert!(after.contains("theme = \"light\""), "{after}");
    assert!(after.contains("[[key_commands]]") && after.contains("commands = [\"split-right\", \"new-terminal\"]") && after.contains("name = \"Two\""), "{after}");
}
