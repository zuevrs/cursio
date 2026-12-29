//! Whether the config file was read to its end (b4838). `Config::load` gives the defaults for a file that is not TOML, and a person who saves the file in the middle of a line (the editor writes it
//! as it is typed) has such a file for a moment. A program that only shows the settings is right to show the defaults then; the plugin host is not: it stops every plugin that the config does not switch
//! on and takes the links of their skills away, so a half-typed `[plugins` stopped them all. `load_whole` is `None` for a file that was not read to its end, and the host leaves everything as it is.

use super::*;
use crate::testkit::scratch::Scratch;

/// `text` as the config file of a folder of its own, read for a program that acts on what it says.
fn whole(text: &str) -> Option<Config> {
    let dir = Scratch::new("config-whole");
    let path = dir.create().join("config.toml");
    std::fs::write(&path, text).unwrap();
    Config::load_whole_from(&path)
}

#[test]
fn a_file_that_is_whole_is_read_as_it_says() {
    let config = whole("tabs = \"vertical\"\n\n[plugin.demo.settings]\nkey = \"v\"\n").expect("a file that is TOML is read");
    assert_eq!(config.tabs, TabsLayout::Vertical);
    assert!(config.plugin_user_configs().contains_key("demo"));
}

#[test]
fn a_file_that_a_person_is_in_the_middle_of_typing_was_not_read_whole() {
    for half in ["[plugins\n", "[plugins]\nenabled = [\"demo\"\n", "[plugins]\nenabled = [\"demo\", \n\n[plugin.demo]\n", "tabs = \"vert\n", "= 3\n"] {
        assert_eq!(whole(half), None, "{half:?} is not a file that says what is switched on");
        // `load` says the same thing in the way it always did: the defaults and a line, which a window shows and a host must not act on.
    }
}

#[test]
fn a_file_that_is_not_there_is_the_persons_word_that_nothing_is_set() {
    let dir = Scratch::new("config-whole-absent");
    assert_eq!(Config::load_whole_from(&dir.join("config.toml")), Some(Config::default()));
}

#[test]
fn a_path_that_cannot_be_read_as_a_file_was_not_read_whole() {
    let dir = Scratch::new("config-whole-folder");
    let path = dir.create().join("config.toml");
    std::fs::create_dir_all(&path).unwrap();
    assert_eq!(Config::load_whole_from(&path), None, "a folder in the place of the file is not the person's word about the plugins");
}

#[test]
fn a_value_left_out_of_another_key_leaves_the_rest_as_it_says_and_one_left_out_of_the_plugin_tables_does_not() {
    let config = whole("tabs = \"vertical\"\ntheme = 3\n\n[plugin.demo]\nwatch = true\n").expect("a wrong theme costs the theme only");
    assert_eq!(config.tabs, TabsLayout::Vertical);
    assert!(config.plugin_user_configs().contains_key("demo"));
    // What a plugin's own tables say that was not read is a plugin that would be stopped for it.
    assert_eq!(whole("[plugins]\nenabled = \"demo\"\n"), None);
    assert_eq!(whole("plugin = 3\n"), None);
}
