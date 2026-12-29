//! `TabSays`: the one choice of the dot and the words on a tab reads the two keys in every way they can stand, and a press writes both keys and nothing else of the file.

use super::*;
use crate::config_edit::{Pick, apply};

const FOUR: [(TabSays, bool, bool); 4] = [(TabSays::Nothing, false, false), (TabSays::Mark, true, false), (TabSays::Words, false, true), (TabSays::Both, true, true)];

#[test]
fn the_choice_reads_the_two_keys_in_every_way_they_can_stand() {
    let _script = OwnWindow::scripted();
    for (says, mark, words) in FOUR {
        let text = format!("tab_status = {mark}\ntab_words = {words}\n");
        assert_eq!(TabSays::of(&Config::parse(&text).unwrap()), says, "{text}");
        assert_eq!((says.mark(), says.words()), (mark, words));
    }
    assert_eq!(TabSays::of(&Config::parse("").unwrap()), TabSays::Mark, "a file that says nothing has the dot, and the words only in a person's own window");
    drop(_script);
    let _own = OwnWindow::now();
    assert_eq!(TabSays::of(&Config::parse("").unwrap()), TabSays::Both, "a person's own window has both until the file says otherwise");
}

#[test]
fn a_press_writes_both_keys_and_leaves_the_rest_of_the_file_as_it_was() {
    let _script = OwnWindow::scripted();
    let start = "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n";
    let before = Config::parse(start).unwrap();
    for (says, mark, words) in FOUR {
        let written = apply(start, &Pick::TabSays(says).changes()).unwrap();
        let config = Config::parse(&written).unwrap();
        assert_eq!((config.tab_status, config.tab_words), (mark, Some(words)), "{written}");
        assert_eq!(TabSays::of(&config), says, "what the row shows after the press is the press");
        assert_eq!((config.tabs, config.terminal.scrollback), (before.tabs, before.terminal.scrollback), "the rest of the file is as it was:\n{written}");
    }
}
