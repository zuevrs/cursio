//! The keys that the Rex-list pack (`build116`) adds to `[terminal]` and `[font]`: each is read in every word it has, a wrong value costs that
//! key and not the file (`fix150`: `bad_value_tests.rs` is the rule, this file is its rows for these keys), and a file written for an older
//! Cursio reads as it did.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{self, Pick};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The row of the `[terminal]` section of the reference, where each key of this pack is told.
fn terminal_row() -> &'static str {
    REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("REFERENCE.md has the row of the [terminal] section")
}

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

fn terminal(text: &str) -> TerminalConfig {
    Config::parse(text).unwrap().terminal
}

// ---- t1: the Option key by side -------------------------------------------------------------------------------------------------------------

#[test]
fn the_option_key_is_read_in_its_five_words_and_the_words_it_always_had() {
    for (text, key) in [
        ("true", OptionKey::Alt),
        ("false", OptionKey::Special),
        ("\"alt\"", OptionKey::Alt),
        ("\"special\"", OptionKey::Special),
        ("\"left\"", OptionKey::Left),
        ("\"right\"", OptionKey::Right),
        ("\"auto\"", OptionKey::Auto),
        ("\"Left\"", OptionKey::Left),
        ("\" RIGHT \"", OptionKey::Right),
        ("\"both\"", OptionKey::Alt),
        ("\"on\"", OptionKey::Alt),
        ("\"off\"", OptionKey::Special),
        ("\"none\"", OptionKey::Special),
    ] {
        let table = terminal(&format!("[terminal]\noption_as_meta = {text}\n"));
        assert_eq!((table.option(), table.option_as_meta), (key, key != OptionKey::Special), "{text}");
        let above = terminal(&format!("option_as_meta = {text}\n"));
        assert_eq!((above.option(), above.option_as_meta), (key, key != OptionKey::Special), "above the table: {text}");
    }
}

#[test]
fn a_file_that_says_nothing_is_alt_as_the_panes_have_always_been() {
    let table = terminal("");
    assert_eq!((table.option(), table.option_as_meta, table.option_key), (OptionKey::Alt, true, OptionKey::Alt));
    assert_eq!(TerminalConfig::default().option(), OptionKey::Alt);
}

#[test]
fn the_old_yes_or_no_rules_first_so_a_flag_that_only_one_place_flips_is_still_special() {
    // `CURSIO_OPTION_AS_META=0` sets the yes or no and nothing else; the pane goes by `option()`.
    let mut table = terminal("[terminal]\noption_as_meta = \"left\"\n");
    table.option_as_meta = false;
    assert_eq!(table.option(), OptionKey::Special);
    // And a `true` with no side said is Alt, not a Special that nothing asked for.
    let table = TerminalConfig { option_key: OptionKey::Special, ..TerminalConfig::default() };
    assert_eq!(table.option(), OptionKey::Alt);
}

#[test]
fn the_key_inside_the_table_is_read_over_the_one_above_it() {
    let both = terminal("option_as_meta = \"left\"\n[terminal]\noption_as_meta = \"right\"\n");
    assert_eq!(both.option(), OptionKey::Right);
    let above_only = terminal("option_as_meta = \"left\"\n[terminal]\nscrollback = 500\n");
    assert_eq!(above_only.option(), OptionKey::Left);
}

#[test]
fn each_choice_written_by_the_settings_is_read_back_as_itself_and_the_two_old_ones_stay_a_yes_and_a_no() {
    for key in [OptionKey::Alt, OptionKey::Special, OptionKey::Left, OptionKey::Right, OptionKey::Auto] {
        assert_eq!(OptionKey::from_word(key.word()), Some(key), "{key:?}: the word is one it reads");
        let text = config_edit::apply("", &Pick::OptionKey(key).changes()).unwrap();
        assert_eq!(terminal(&text).option(), key, "{key:?}: {text}");
        match key {
            OptionKey::Alt => assert!(text.contains("option_as_meta = true"), "{text}"),
            OptionKey::Special => assert!(text.contains("option_as_meta = false"), "{text}"),
            _ => assert!(text.contains(&format!("option_as_meta = \"{}\"", key.word())), "{text}"),
        }
    }
    // A choice that replaces another in a file that has one: the file has the one key.
    let start = "[terminal]\noption_as_meta = false\ncopy_on_select = true\n";
    let text = config_edit::apply(start, &Pick::OptionKey(OptionKey::Left).changes()).unwrap();
    assert_eq!(text.matches("option_as_meta").count(), 1, "{text}");
    assert_eq!(terminal(&text).option(), OptionKey::Left);
    assert!(terminal(&text).copy_on_select, "the key beside it is kept: {text}");
}

#[test]
fn a_wrong_option_value_costs_that_key_and_not_the_file() {
    for wrong in ["\"sideways\"", "7", "1.5", "[]", "\"\"", "{ left = true }", "\"left right\""] {
        let (config, problem) = load("option-key-wrong", &format!("[terminal]\noption_as_meta = {wrong}\ncopy_on_select = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("option_as_meta"), "{wrong}: the line says which key: {problem}");
        assert_eq!(config.terminal.option(), OptionKey::Alt, "{wrong}: the key has its default");
        assert!(config.terminal.copy_on_select, "{wrong}: the key beside it is used");
    }
}

#[test]
fn the_reference_tells_each_word_of_the_option_key() {
    let row = terminal_row();
    for word in ["`option_as_meta` says which Option key sends Alt", "`\"alt\"`", "`\"special\"`", "`\"left\"`", "`\"right\"`", "`\"auto\"`", "`\"both\"`"] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
}
