//! The headings of a Markdown page and the rules that say when a long page has its list of them beside it (`outline.rs`, b3389): pinned on text and on numbers,
//! with no window. The page that is drawn and the press on a row of the list are in `outline_window_tests.rs`.

use super::lines;
use super::outline::*;
use std::path::Path;

fn titles(text: &str) -> Vec<(u8, String)> {
    headings(text).into_iter().map(|heading| (heading.level, heading.title)).collect()
}

fn one(level: u8, title: &str) -> (u8, String) {
    (level, title.to_string())
}

#[test]
fn the_lines_that_begin_with_hashes_are_the_headings_in_the_order_they_stand() {
    let text = "# One\n\nwords\n\n## Two ##\n\n### Three   \n\n#### C#\n\n   ## Three spaces in\n";
    assert_eq!(titles(text), [one(1, "One"), one(2, "Two"), one(3, "Three"), one(4, "C#"), one(2, "Three spaces in")]);
    // Where the words are: the bytes that the page's view is asked to show, and not the hashes, the closing hashes or the line's end.
    let words: Vec<&str> = headings(text).iter().map(|heading| &text[heading.at.clone()]).collect();
    assert_eq!(words, ["One", "Two", "Three", "C#", "Three spaces in"]);
    let crlf = "# One\r\n\r\n## Two\r\n";
    let words: Vec<&str> = headings(crlf).iter().map(|heading| &crlf[heading.at.clone()]).collect();
    assert_eq!(words, ["One", "Two"], "a line end of two bytes is not in the words");
}

#[test]
fn a_row_of_equals_or_dashes_under_a_line_of_words_makes_it_a_heading() {
    let text = "Title\n=====\n\nSub\n---\n\n- item\n---\n\n---\n\n| a |\n|---|\n\nwords\n";
    assert_eq!(titles(text), [one(1, "Title"), one(2, "Sub")], "a list item, a rule and a table row are not the words of one");
    let found = headings(text);
    assert_eq!(&text[found[0].at.clone()], "Title");
    assert_eq!(&text[found[1].at.clone()], "Sub");
}

#[test]
fn what_is_in_a_fence_or_indented_as_code_or_says_nothing_is_no_heading() {
    let text = "#nospace\n\n####### seven\n\n    # indented code\n\n```\n# in a fence\n```\n\n~~~sh\n# in another\n~~~\n\n#\n\n## \n\n# Real\n";
    assert_eq!(titles(text), [one(1, "Real")]);
    // A fence of four marks holds a row of three, and ends at a row of four.
    let longer = "````md\n```\n# inside\n```\n````\n\n# After\n";
    assert_eq!(titles(longer), [one(1, "After")]);
    // A fence that is never closed holds the rest of the page.
    assert_eq!(titles("# Before\n\n```\n# never closed\n"), [one(1, "Before")]);
}

#[test]
fn the_front_matter_of_a_page_is_a_block_of_code_and_has_no_heading_in_it() {
    let text = "---\nname: x\n# not a heading\ndescription: y\n---\n\n# Real\n";
    let page = lines::page_of(Path::new("SKILL.md"), text, false).expect("a Markdown file makes a page");
    assert_eq!(titles(&page), [one(1, "Real")]);
}

#[test]
fn a_heading_says_what_a_reader_sees_and_not_the_marks_it_is_written_with() {
    let said = |text: &str| titles(text).pop().map(|(_, title)| title).unwrap_or_default();
    assert_eq!(said("## The `config` **file** and _more_"), "The config file and more");
    assert_eq!(said("## [Install](#install) it"), "Install it");
    assert_eq!(said("## [By name][ref] and on"), "By name and on");
    assert_eq!(said("## ![logo](a.png) Name"), "logo Name");
    assert_eq!(said("## `__init__` and snake_case_name"), "__init__ and snake_case_name", "code is as it was written and a name keeps its underscores");
    assert_eq!(said("## 5 * 3 = 15"), "5 * 3 = 15", "a star between spaces is a star");
    assert_eq!(said("## Why \\* matters"), "Why * matters");
    assert_eq!(said("## [a [nested] one](u) after"), "a [nested] one after");
    assert_eq!(said("## ~~gone~~ kept"), "gone kept");
}

#[test]
fn a_row_of_the_list_is_moved_in_for_its_level_against_the_shallowest_the_page_has() {
    assert_eq!(indent_of(2, 2), 0.0, "the shallowest level is not moved in");
    assert!(indent_of(3, 2) > indent_of(2, 2) && indent_of(4, 2) > indent_of(3, 2), "each level is a step in");
    assert_eq!(indent_of(6, 2), indent_of(5, 2), "no deeper than three steps");
    assert_eq!(indent_of(1, 2), indent_of(2, 2), "a level over the shallowest is not a step back");
}

#[test]
fn a_page_has_its_list_when_it_is_over_three_screens_has_three_headings_and_the_card_has_the_room() {
    // A view shows a page of `SCREENS` screens with all but its own screen left to scroll: what scrolls more than that is over them.
    let (view, room) = (600.0, FROM_WIDTH + 100.0);
    let at_the_edge = (SCREENS - 1.0) * view;
    assert!(!wanted(AT_LEAST + 2, room, view, at_the_edge - 300.0), "a page of fewer screens");
    assert!(!wanted(AT_LEAST + 2, room, view, at_the_edge), "the screens exactly are not over them");
    assert!(wanted(AT_LEAST + 2, room, view, at_the_edge + 100.0), "a page of more screens");
    assert!(wanted(AT_LEAST, room, view, 5000.0));
    assert!(!wanted(AT_LEAST - 1, room, view, 5000.0), "too few headings are no list to look in");
    assert!(!wanted(AT_LEAST + 2, FROM_WIDTH - 1.0, view, 5000.0), "a card that is narrow keeps its room for the page");
    assert!(wanted(AT_LEAST + 2, FROM_WIDTH, view, 5000.0));
    assert!(!wanted(AT_LEAST + 2, room, 0.0, 5000.0), "a page that has not been measured has none yet");
}

#[test]
fn the_headings_are_looked_for_only_where_the_page_may_be_long_and_the_card_wide() {
    let (view, room) = (600.0, FROM_WIDTH + 100.0);
    let at_the_edge = (SCREENS - 1.0) * view;
    assert!(may_be_long(room, 0.0, 0.0), "a page that is not measured yet may be");
    assert!(may_be_long(room, view, at_the_edge + 100.0));
    assert!(!may_be_long(room, view, at_the_edge), "a page that is measured and is short is not read for headings");
    assert!(!may_be_long(FROM_WIDTH - 100.0, 0.0, 0.0), "nor is one in a card that is narrow");
}

#[test]
fn the_page_is_scrolled_to_stand_a_line_a_little_under_the_top_and_never_past_its_ends() {
    // The line is 500 under the top of the view, and the page is at its top: it goes up by that, less the air.
    assert_eq!(offset_to_show(600.0, 100.0, 0.0, 3000.0), -(500.0 - AIR));
    // The line is 300 over the top of the view, the page being 800 down: it comes back down by that, and the air.
    assert_eq!(offset_to_show(-200.0, 100.0, -800.0, 3000.0), -(800.0 - 300.0 - AIR));
    // The first heading of a page that is at its top is where the page's own room puts it, and the page stays.
    assert_eq!(offset_to_show(100.0 + AIR, 100.0, 0.0, 3000.0), 0.0);
    // Near the end the page cannot go further, and near its top it cannot go over.
    assert_eq!(offset_to_show(4000.0, 100.0, -100.0, 300.0), -300.0);
    assert_eq!(offset_to_show(-5000.0, 100.0, -100.0, 300.0), 0.0);
    assert_eq!(offset_to_show(50.0, 100.0, 0.0, 0.0), 0.0, "a page that does not scroll stays");
}
