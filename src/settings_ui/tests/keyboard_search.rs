//! Which words a search takes for the Keyboard page itself and which it leaves to the settings that share the word with one of its commands: the order of the results is pinned in `settings_search`
//! (`page_after_the_rest`), the real rows in `window_tests/search_ranking.rs`; this is only the decision.

use super::keyboard_page::is_meant;

#[test]
fn a_word_that_commands_share_does_not_mean_the_page() {
    let titles = ["New tab", "Close tab", "Split pane"];
    for typed in ["tab", "pane", "split", "new", "clos"] {
        assert!(!is_meant(typed, titles), "{typed:?} is a word of some commands, and the settings that say it come first");
    }
    assert!(!is_meant("", titles), "nothing typed means nothing");
}

#[test]
fn the_old_name_of_the_page_means_it_from_three_letters() {
    for typed in ["sho", "short", "shortcut", "shortcuts"] {
        assert!(is_meant(typed, Vec::<&str>::new()), "{typed:?} begins the name that the page had");
    }
    assert!(!is_meant("sh", Vec::<&str>::new()), "two letters are no name");
    assert!(!is_meant("shortcutsx", Vec::<&str>::new()), "a word that goes on past the name is another word");
}

#[test]
fn the_whole_title_of_a_command_means_the_page_whatever_its_case() {
    assert!(is_meant("new tab", ["New tab", "Close tab"]));
    assert!(is_meant("split pane", ["Split Pane"]));
    assert!(!is_meant("new ta", ["New tab"]), "a part of a title is not the title");
}
