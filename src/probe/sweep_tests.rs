//! A sweep of the table of names takes the names that begin with what it is given, and no other.

use super::*;

/// Names that stand beside one another in the table's order and begin alike in every way that matters: one name that is the beginning of another, names that differ in the last
/// letter, a letter that is not of the first alphabet, and the names of the tabs with their numbers and their two kinds of extras.
const NAMES: [&str; 19] = [
    "a", "ab", "abc", "abd", "b", "ta", "tab", "tab-", "tab-1", "tab-10", "tab-disc-1", "tab-more-2", "tab-x", "tabs-fill", "tac", "\u{e9}", "\u{e9}a", "z", "~",
];

fn at(x: f32) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    gpui_kit::Bounds { origin: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(8.0)), size: gpui_kit::size(gpui_kit::px(40.0), gpui_kit::px(20.0)) }
}

/// The table holds `NAMES` and nothing else, none of them stamped by a frame.
fn filled() {
    forget();
    for (ix, name) in NAMES.iter().enumerate() {
        note(name, at(ix as f32));
    }
}

fn left() -> Vec<String> {
    let mut names: Vec<String> = all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).collect();
    names.sort();
    names
}

fn expected(goes: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names: Vec<String> = NAMES.iter().filter(|name| !goes(name)).map(|name| name.to_string()).collect();
    names.sort();
    names
}

#[test]
fn a_sweep_by_a_beginning_takes_every_name_that_begins_so_and_no_other() {
    for prefix in ["", "a", "ab", "abc", "abcd", "abd", "b", "t", "ta", "tab", "tab-", "tab-1", "tab-d", "tabs", "tac", "\u{e9}", "z", "zz", "~", "\u{10ffff}"] {
        filled();
        forget_named(prefix);
        assert_eq!(left(), expected(|name| name.starts_with(prefix)), "the names that begin with {prefix:?} are gone and the rest stay");
    }
}

#[test]
fn a_sweep_of_the_tabs_takes_their_numbers_and_their_extras_and_not_the_names_that_only_begin_alike() {
    filled();
    forget_tabs();
    let tab = |name: &str| {
        let numbered = name.strip_prefix("tab-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
        numbered || name.starts_with("tab-disc-") || name.starts_with("tab-more-")
    };
    assert_eq!(left(), expected(tab));
    assert!(left().contains(&"tab-x".to_string()) && left().contains(&"tabs-fill".to_string()) && left().contains(&"tab-".to_string()), "{:?}", left());
}

#[test]
fn a_name_painted_again_is_where_it_was_painted_last_and_a_name_that_left_comes_back_at_the_size_it_opened_at() {
    forget();
    note("card-top", at(10.0));
    note("card-top", at(30.0));
    assert_eq!(centre("card-top"), Some((50.0, 18.0)), "the table says where the name was painted last");
    assert_eq!(first_size("card-top"), Some((40.0, 20.0)));
    forget_exact("card-top");
    assert_eq!(first_size("card-top"), None);
    let wide = gpui_kit::Bounds { size: gpui_kit::size(gpui_kit::px(90.0), gpui_kit::px(20.0)), ..at(10.0) };
    note("card-top", wide);
    assert_eq!(first_size("card-top"), Some((90.0, 20.0)), "a name that is painted after it was away opens again at the size it has now");
}
