//! The menu of the funnel for a person who has not chosen (his b4160): both words stand, `Session` and `Needs you first`, and the one that a person's own window has until the file says is
//! the one that is ticked. What a config with no key gives is pinned by `config::activity_default_tests`, and what the menu writes by `eye_group_tests`.

use super::sidebar::eye_menu_lines;
use crate::config::{Config, EyeGroup};
use crate::testkit::config::OwnWindow;

#[test]
fn the_menu_of_the_funnel_keeps_both_words_and_ticks_the_one_a_new_person_has() {
    let _own = OwnWindow::now();
    let lines = eye_menu_lines(Config::default().eye_group);
    assert_eq!(lines.iter().map(|line| line.label).collect::<Vec<_>>(), ["Session", "Needs you first"], "both words stand, in this order");
    assert_eq!(lines.iter().map(|line| line.group).collect::<Vec<_>>(), [EyeGroup::Session, EyeGroup::NeedsYou]);
    assert_eq!(lines.iter().map(|line| line.ticked).collect::<Vec<_>>(), [false, true], "`Needs you first` is the one in force for a person who has not chosen");
}

#[test]
fn the_menu_ticks_the_other_word_for_a_person_whose_file_says_session() {
    let _own = OwnWindow::now();
    let kept = Config::parse("eye_group = \"session\"\n").unwrap().eye_group;
    let lines = eye_menu_lines(kept);
    assert_eq!(lines.iter().map(|line| line.ticked).collect::<Vec<_>>(), [true, false], "the stored choice is the one ticked");
}
