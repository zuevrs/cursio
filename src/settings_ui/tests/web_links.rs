//! The row `Open web links in` of the Terminal page without a window: what each of its two choices writes into `[terminal]`, read back from a file of someone's own and from
//! the template, with what a person wrote beside it left as it was, and the key of the links that open other programs untouched. (The row as it is drawn is
//! `window_tests/web_links_row.rs`.)

use super::*;
use crate::config::{AppLinks, WebLinks};
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[terminal]\n# history\nscrollback = 5000\napp_links = \"never\" # nothing asks\nweb_links = \"cursio\" # my browser\n";

#[test]
fn each_choice_writes_its_word_into_the_terminal_table_and_only_that() {
    for (setting, word) in [(WebLinks::System, "system"), (WebLinks::Cursio, "cursio")] {
        assert_eq!(
            Pick::WebLinks(setting).changes(),
            [Change::Set { table: "terminal", key: "web_links", value: Setting::Text(word.to_string()) }],
            "{word}"
        );
    }
}

#[test]
fn each_choice_is_read_back_as_itself_from_a_file_that_began_as_any_of_them() {
    for start in [OWN, config::TEMPLATE, ""] {
        for setting in [WebLinks::Cursio, WebLinks::System] {
            let text = crate::config_edit::apply(start, &Pick::WebLinks(setting).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().terminal.web_links, setting, "{setting:?}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("web_links = ")).count(), 1, "the key is in the file once: {text}");
        }
    }
}

#[test]
fn what_a_person_wrote_of_their_own_is_still_there_and_the_links_that_open_programs_are_as_they_were() {
    let text = crate::config_edit::apply(OWN, &Pick::WebLinks(WebLinks::System).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("# nothing asks"), "{text}");
    let (before, after) = (Config::parse(OWN).unwrap(), Config::parse(&text).unwrap());
    assert_eq!((before.terminal.web_links, after.terminal.web_links), (WebLinks::Cursio, WebLinks::System));
    assert_eq!((before.terminal.app_links, after.terminal.app_links), (AppLinks::Never, AppLinks::Never), "the key beside it is not moved");
    assert_eq!(before.terminal.scrollback, after.terminal.scrollback);
    assert_eq!(before.theme, after.theme);
}
