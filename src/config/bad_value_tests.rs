//! One value of the config file that is not what its key takes does not cost the person the good keys of the file (`fix150`, b460). The file
//! stays as it is and one line says where the mistake is and which key it is (Tern fixed the same two lines in 0.9.7 and 0.9.8).
//!
//! What is left out is read as if the key were not in the file, so the key has its default; what is not TOML at all still gives the defaults
//! and a line, as it always did, for there is no key to leave out of a file that cannot be read.

use super::*;
use crate::atomic_file::kit;

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is not touched by being read");
    let _ = std::fs::remove_dir_all(&dir);
    read
}

#[test]
fn a_file_with_tabs_vertical_and_theme_3_is_read_with_tabs_vertical_and_theme_is_the_mistake() {
    let (config, problem) = load("bad-value-theme", "tabs = \"vertical\"\ntheme = 3\n");
    assert_eq!(config.tabs, TabsLayout::Vertical, "the good key is used: {problem:?}");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("theme"), "the line says which key is the mistake: {problem}");
    assert!(problem.contains("line 2"), "and where it is: {problem}");
}

#[test]
fn the_key_that_is_wrong_has_its_default_and_the_rest_of_the_file_is_what_it_says() {
    let text = "tabs = \"vertical\"\ntheme = 3\nglass = true\n";
    let (config, problem) = load("bad-value-rest", text);
    assert_eq!(config.theme, Config::default().theme, "what is left out is as if it were not written");
    assert!(config.glass, "a key after the wrong one is read: {problem:?}");
    let problem = problem.expect("the mistake is told");
    assert!(problem.ends_with(REST_IS_USED) && !problem.contains('\n'), "one line that says what is used: {problem:?}");
    // The file without the wrong key is the file that is used: nothing else was made of it.
    assert_eq!(config, Config::parse("tabs = \"vertical\"\nglass = true\n").unwrap());
}

#[test]
fn a_bad_value_inside_a_table_costs_that_key_and_not_the_table_nor_the_file() {
    let text = "tabs = \"vertical\"\n\n[terminal]\nscrollback = \"lots\"\ncopy_on_select = true\n\n[[machine]]\nname = \"devbox\"\nhost = \"me@devbox.example.com\"\n";
    let (config, problem) = load("bad-value-table", text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("terminal.scrollback") && problem.contains("line 4"), "{problem}");
    assert_eq!(config.terminal.scrollback, Config::default().terminal.scrollback, "the key that is wrong has its default");
    assert!(config.terminal.copy_on_select, "the key beside it is used");
    assert_eq!((config.tabs, config.machines.len()), (TabsLayout::Vertical, 1), "and the rest of the file");
}

#[test]
fn a_bad_value_in_one_item_of_a_list_costs_that_key_and_the_other_items_stay() {
    let text = "[[machine]]\nname = \"one\"\nhost = \"a\"\n\n[[machine]]\nname = \"two\"\nhost = \"b\"\nwatch = \"yes\"\n\n[[machine]]\nname = \"three\"\nhost = \"c\"\n";
    let (config, problem) = load("bad-value-item", text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("machine[1].watch") && problem.contains("line 8"), "{problem}");
    let names: Vec<&str> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
    assert_eq!(names, ["one", "two", "three"], "the computer with the wrong key is still there");
    assert!(!config.machines[1].watch);
}

#[test]
fn an_item_of_a_list_that_lacks_what_it_needs_is_left_out_and_the_others_stay() {
    let text = "[[machine]]\nname = \"one\"\nhost = \"a\"\n\n[[machine]]\nname = \"two\"\n\n[[machine]]\nname = \"three\"\nhost = \"c\"\n";
    let (config, problem) = load("bad-value-lacks", text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("machine[1]") && problem.contains("line 5"), "{problem}");
    let names: Vec<&str> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
    assert_eq!(names, ["one", "three"]);
}

#[test]
fn a_bad_word_in_a_list_of_words_costs_the_whole_list_and_never_just_that_word() {
    // `["-p", 2222]` with the number gone is `["-p"]`, a list that means another thing: the key goes, not one word of it.
    let text = "[[machine]]\nname = \"one\"\nhost = \"a\"\nssh_args = [\"-p\", 2222]\n";
    let (config, problem) = load("bad-value-words", text);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("machine[0].ssh_args") && problem.contains("line 4"), "{problem}");
    assert_eq!(config.machines.len(), 1);
    assert!(config.machines[0].ssh_args.is_empty(), "{:?}", config.machines[0].ssh_args);
}

#[test]
fn several_bad_values_are_all_left_out_and_told_in_one_line() {
    let text = "theme = 3\nglass = \"yes\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = \"lots\"\nvisual_bell = 4\n\n[rail]\nside = \"top\"\n";
    let (config, problem) = load("bad-value-several", text);
    let problem = problem.expect("the mistakes are told");
    assert!(!problem.contains('\n'), "{problem:?}");
    assert!(problem.contains("line 1, column ") && problem.contains("theme is left out"), "the first is told in full: {problem}");
    assert!(problem.contains("also left out: glass at line 2, terminal.scrollback at line 6, terminal.visual_bell at line 7"), "{problem}");
    assert!(problem.contains(", and 1 more"), "{problem}");
    assert_eq!(config.tabs, TabsLayout::Vertical);
    assert_eq!(config.rail.side, Config::default().rail.side);
}

#[test]
fn a_file_that_is_not_toml_is_still_given_up_with_its_line_and_the_defaults_are_used() {
    let (config, problem) = load("bad-value-syntax", "tabs = \"vertical\"\nthis is not toml\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("line 2, column "), "{problem}");
    assert!(!problem.ends_with(REST_IS_USED), "nothing of it is used: {problem}");
    assert_eq!(config, Config::default(), "there is no key to leave out of a file that cannot be read");
}

#[test]
fn a_file_that_is_fine_and_one_that_is_not_there_are_told_of_by_nothing() {
    let (config, problem) = load("bad-value-fine", "tabs = \"vertical\"\ntheme = \"dark\"\n");
    assert_eq!((config.tabs, problem), (TabsLayout::Vertical, None));
    let dir = kit::folder("bad-value-none");
    assert_eq!(Config::load_from(&dir.join("config.toml")), (Config::default(), None));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_reader_that_a_change_from_the_settings_is_checked_with_stays_strict() {
    // `config_edit` writes only what `Config::parse` reads: a change that would leave a value the key does not take is not made, as before.
    assert!(Config::parse("theme = 3\n").is_err());
    let before = "tabs = \"vertical\"\n";
    let made = crate::config_edit::apply(before, &[crate::config_edit::Change::Set { table: "", key: "theme", value: crate::config_edit::Setting::Int(3) }]);
    assert!(made.is_err(), "a theme of 3 is not written: {made:?}");
}
