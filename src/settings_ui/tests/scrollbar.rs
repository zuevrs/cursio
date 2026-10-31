//! The Scrollbar row of the Terminal page without a window: what each of its three choices writes into `[terminal]`, read back from a file of someone's own
//! and from the template, with what a person wrote beside it left as it was. (The row as it is drawn is `window_tests/scrollbar.rs`.)

use super::*;
use crate::config::ScrollbarSetting;
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\nscrollbar = \"never\" # no bars\n";

#[test]
fn each_choice_writes_its_word_into_the_terminal_table() {
    for (setting, word) in [(ScrollbarSetting::Automatic, "automatic"), (ScrollbarSetting::Always, "always"), (ScrollbarSetting::Never, "never")] {
        assert_eq!(
            Pick::TerminalScrollbar(setting).changes(),
            [Change::Set { table: "terminal", key: "scrollbar", value: Setting::Text(word.to_string()) }],
            "{word}"
        );
    }
}

#[test]
fn each_choice_is_read_back_as_itself_from_a_file_that_began_as_any_of_them() {
    for start in [OWN, config::TEMPLATE, ""] {
        for setting in [ScrollbarSetting::Always, ScrollbarSetting::Never, ScrollbarSetting::Automatic] {
            let text = crate::config_edit::apply(start, &Pick::TerminalScrollbar(setting).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().terminal.scrollbar, setting, "{setting:?}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("scrollbar = ")).count(), 1, "the key is in the file once: {text}");
        }
    }
}

#[test]
fn what_a_person_wrote_of_their_own_is_still_there_and_the_other_keys_are_as_they_were() {
    let text = crate::config_edit::apply(OWN, &Pick::TerminalScrollbar(ScrollbarSetting::Always).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("# no bars"), "{text}");
    let (before, after) = (Config::parse(OWN).unwrap(), Config::parse(&text).unwrap());
    assert_eq!((before.terminal.scrollbar, after.terminal.scrollbar), (ScrollbarSetting::Never, ScrollbarSetting::Always));
    assert_eq!(before.terminal.scrollback, after.terminal.scrollback);
    assert_eq!(before.theme, after.theme);
}
