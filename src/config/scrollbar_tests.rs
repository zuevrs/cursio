//! The bar over a pane's history, `[terminal] scrollbar`: what a file that says nothing gets (the library's own way, as it always was), each word read in
//! any case, a word that is none and a value that is no word costing only that key with the usual setting, and the template's line being valid.

use super::*;
use crate::atomic_file::kit;

fn read(text: &str) -> ScrollbarSetting {
    Config::parse(&format!("[terminal]\nscrollbar = {text}\n")).unwrap().terminal.scrollbar
}

#[test]
fn a_file_that_says_nothing_has_the_bar_as_it_always_was() {
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().terminal.scrollbar, ScrollbarSetting::Automatic, "{text:?}");
    }
    assert_eq!(Config::default().terminal.scrollbar, ScrollbarSetting::Automatic);
    assert_eq!(ScrollbarSetting::default(), ScrollbarSetting::Automatic);
}

#[test]
fn each_word_is_read_in_any_case_and_written_back_as_itself() {
    for (word, setting) in [("automatic", ScrollbarSetting::Automatic), ("always", ScrollbarSetting::Always), ("never", ScrollbarSetting::Never)] {
        for spelling in [word.to_string(), word.to_uppercase(), format!(" {word} "), format!("{}{}", word[..1].to_uppercase(), &word[1..])] {
            assert_eq!(read(&format!("\"{spelling}\"")), setting, "{spelling:?}");
        }
        assert_eq!(setting.word(), word);
        assert_eq!(ScrollbarSetting::from_word(setting.word()), Some(setting), "the word that is written is read back");
    }
    assert_eq!(read("\"auto\""), ScrollbarSetting::Automatic, "auto is the short word for automatic");
}

#[test]
fn a_word_that_is_none_and_a_value_that_is_no_word_are_the_usual_bar() {
    for text in ["\"sometimes\"", "\"\"", "\"hover\"", "true", "false", "1", "[\"always\"]", "{ a = 1 }", "1.5"] {
        assert_eq!(read(text), ScrollbarSetting::Automatic, "scrollbar = {text}");
    }
}

#[test]
fn a_value_that_is_no_word_costs_that_key_and_not_the_rest_of_the_file() {
    for wrong in ["7", "false", "[\"never\"]"] {
        let dir = kit::folder("scrollbar-wrong");
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("[terminal]\nscrollbar = {wrong}\ncopy_on_select = true\n")).unwrap();
        let (config, _problem) = Config::load_from(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(config.terminal.scrollbar, ScrollbarSetting::Automatic, "scrollbar = {wrong}");
        assert!(config.terminal.copy_on_select, "scrollbar = {wrong}: the key beside it is used");
    }
}

#[test]
fn the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# scrollbar = ")).expect("scrollbar is in the template");
    assert_eq!(read(line.trim_start_matches("# scrollbar = ")), ScrollbarSetting::Automatic, "{line}");
    for word in ["always", "never"] {
        let config = Config::parse(&format!("[terminal]\n{}\n", line[2..].replace("automatic", word))).unwrap();
        assert_eq!(config.terminal.scrollbar.word(), word, "{line}");
    }
}
