//! The link to one setting (b3477), without a window: how a title becomes the name of a row in it, what a link is read as, and what is none.

use super::*;
use crate::settings_ui::row_link::{anchor, link_of, parse, Link, SCHEME};

#[test]
fn the_name_of_a_row_is_the_letters_and_digits_of_its_title_with_one_dash_between_words() {
    assert_eq!(anchor("Line height"), "line-height");
    assert_eq!(anchor("Resize the window with the tab list"), "resize-the-window-with-the-tab-list");
    // A run of what is not a letter or a digit is one dash, and none is left at either end.
    assert_eq!(anchor("  Copy / paste (smart)!  "), "copy-paste-smart");
    assert_eq!(anchor("Tab list"), anchor("tab   LIST"));
}

#[test]
fn the_link_to_a_row_names_the_page_by_the_name_that_scripts_know_and_the_row_by_its_title() {
    assert_eq!(link_of(Page::Terminal, "Line height"), "cursio://settings/terminal/line-height");
    assert_eq!(link_of(Page::Shortcuts, "Dictation"), "cursio://settings/shortcuts/dictation");
    assert!(link_of(Page::General, "Language").starts_with(SCHEME));
}

#[test]
fn a_link_is_read_back_as_the_page_and_the_row_it_was_made_from() {
    for page in Page::ALL {
        let link = link_of(page, "Line height");
        assert_eq!(parse(&link), Some(Link { page, row: Some("line-height".to_string()) }), "{link}");
    }
}

#[test]
fn a_link_with_no_row_is_a_page_and_a_slash_or_spaces_round_it_change_nothing() {
    for text in ["cursio://settings/about", "cursio://settings/about/", "  cursio://settings/about\n"] {
        assert_eq!(parse(text), Some(Link { page: Page::About, row: None }), "{text:?}");
    }
}

#[test]
fn what_is_no_link_of_the_settings_is_none() {
    for text in [
        "",
        "cursio://settings/",
        "cursio://settings/no-such-page",
        "cursio://settings/terminal/line-height/extra",
        "cursio://open/terminal",
        "https://example.com/settings/terminal",
        "settings/terminal",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}
