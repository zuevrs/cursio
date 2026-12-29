//! What the Rex-list pack (`build116`) brings from the other terminals: the Option key by side (Ghostty `macos-option-as-alt`, Alacritty
//! `option_as_alt`, WezTerm's two `send_composed_key_when_*_alt_is_pressed`).

use super::*;

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

fn alacritty(text: &str) -> Imported {
    alacritty::parse_toml(text, &|_| None)
}

fn wezterm(text: &str) -> Imported {
    wezterm::parse(text)
}

// ---- t1: the Option key by side -------------------------------------------------------------------------------------------------------------

#[test]
fn ghostty_says_the_option_key_in_four_words_and_all_four_come_whole() {
    for (word, key) in [("true", OptionKey::Alt), ("false", OptionKey::Special), ("left", OptionKey::Left), ("right", OptionKey::Right), ("LEFT", OptionKey::Left)] {
        let imported = ghostty(&format!("macos-option-as-alt = {word}\n"));
        assert_eq!(imported.option_key, Some(key), "{word}");
        assert_eq!(imported.option_as_meta, Some(key != OptionKey::Special), "{word}: the yes or no is there for a reader that knows no side");
        assert!(imported.notes.is_empty(), "{word}: nothing is left behind any more: {:?}", imported.notes);
        assert!(imported.comes().iter().any(|(label, _)| *label == "Option key"), "{word}");
    }
    assert_eq!(ghostty("macos-option-as-alt = sideways\n").option_key, None, "a word that is not Ghostty's is not carried");
}

#[test]
fn alacritty_says_it_in_four_words_in_toml_and_in_yaml() {
    for (word, key) in [("Both", OptionKey::Alt), ("OnlyLeft", OptionKey::Left), ("OnlyRight", OptionKey::Right), ("None", OptionKey::Special)] {
        let imported = alacritty(&format!("[window]\noption_as_alt = \"{word}\"\n"));
        assert_eq!(imported.option_key, Some(key), "toml {word}");
        assert_eq!(imported.option_as_meta, Some(key != OptionKey::Special), "toml {word}");
        assert!(imported.notes.is_empty(), "toml {word}: {:?}", imported.notes);
        let yaml = alacritty::parse_yaml(&format!("window:\n  option_as_alt: {word}\n"));
        assert_eq!(yaml.option_key, Some(key), "yaml {word}");
    }
    assert_eq!(alacritty("[window]\noption_as_alt = \"Sideways\"\n").option_key, None);
}

#[test]
fn wezterm_says_it_by_whether_each_option_key_composes_and_a_key_it_does_not_name_has_the_default_of_a_mac() {
    let both = |left: &str, right: &str| wezterm(&format!("local config = {{}}\nconfig.send_composed_key_when_left_alt_is_pressed = {left}\nconfig.send_composed_key_when_right_alt_is_pressed = {right}\nreturn config\n"));
    assert_eq!(both("false", "false").option_key, Some(OptionKey::Alt));
    assert_eq!(both("true", "true").option_key, Some(OptionKey::Special));
    assert_eq!(both("false", "true").option_key, Some(OptionKey::Left), "the left key is Meta and the right one composes");
    assert_eq!(both("true", "false").option_key, Some(OptionKey::Right));
    let only_left = wezterm("local config = {}\nconfig.send_composed_key_when_left_alt_is_pressed = false\nreturn config\n");
    assert_eq!(only_left.option_key, Some(OptionKey::Left), "WezTerm's own default for the right key is to compose");
    assert_eq!(only_left.option_as_meta, Some(true));
    let only_right = wezterm("local config = {}\nconfig.send_composed_key_when_right_alt_is_pressed = false\nreturn config\n");
    assert_eq!(only_right.option_key, Some(OptionKey::Alt), "the left key is Meta by default, and now the right one too");
    assert_eq!(wezterm("local config = {}\nreturn config\n").option_key, None, "a file that says nothing brings nothing");
}

#[test]
fn what_comes_is_written_with_the_side_in_the_picks_and_the_words_of_the_dialog() {
    let imported = ghostty("macos-option-as-alt = right\n");
    assert!(imported.comes().iter().any(|(label, text)| *label == "Option key" && text.contains("right Option key sends Escape")), "{:?}", imported.comes());
    let json = json_of(&imported, std::path::Path::new("config"));
    assert_eq!(json["option_key"], serde_json::json!("right"));
    assert_eq!(json["option_as_meta"], serde_json::json!(true));
    // Alt and Special are written as the yes and no that every Cursio reads; a side as its word.
    for (word, expected) in [("true", "option_as_meta = true"), ("false", "option_as_meta = false"), ("left", "option_as_meta = \"left\"")] {
        let imported = ghostty(&format!("macos-option-as-alt = {word}\n"));
        let text = config_edit::apply("", &[imported.option_key.map(|key| Pick::OptionKey(key).changes()).unwrap()].concat()).unwrap();
        assert!(text.contains(expected), "{word}: {text}");
    }
}
