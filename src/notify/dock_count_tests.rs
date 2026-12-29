//! What the number on the Dock icon counts (`build105`, t3): the asks as ever, unless the person chose `waiting_and_done`, which adds the tabs
//! whose agent ended unseen. The number is a sum that must not wrap, and the label is as it was: none while the window is in front, none when
//! the badge is off, and `99+` past 99.

use super::*;
use crate::config::grid::{self, Held, Standing, State};
use crate::config::{Config, DockCounts};

/// What the number is for `asks` asks and `done` tabs that each hold a finish, under the choice `counts` alone (no cell is said in the file).
/// Mended to the NEW fact (fix163, t2): the sum is the grid's (`config::grid::dock_number`) and `notify::dock_count` is gone; the choice is the
/// default of the Error and the Done Badge cells, so the numbers that these tests assert are the ones they asked of the old function.
fn dock_count(asks: usize, done: usize, counts: DockCounts) -> usize {
    let config = Config { dock_badge_counts: Some(counts), ..Config::default() };
    let standing = Standing::of_tabs(asks, Held::NONE.with(State::Done), done);
    grid::dock_number(&standing, &config.notifications, config.dock())
}

#[test]
fn the_default_counts_the_asks_and_nothing_else() {
    assert_eq!(Config::default().dock_badge_counts(), DockCounts::Waiting);
    assert_eq!(DockCounts::default(), DockCounts::Waiting);
    // Whatever tabs ended unseen, the number is the asks: this is the Dock icon as it was before the setting.
    for (asks, done) in [(0, 0), (0, 4), (3, 0), (3, 5), (120, 2)] {
        assert_eq!(dock_count(asks, done, DockCounts::Waiting), asks);
    }
    assert_eq!(dock_label(true, dock_count(0, 4, DockCounts::Waiting), false), None, "tabs that ended make no badge on their own by default");
}

#[test]
fn waiting_and_done_adds_the_tabs_that_ended_unseen_to_the_asks() {
    assert_eq!(dock_count(3, 5, DockCounts::WaitingAndDone), 8);
    assert_eq!(dock_count(0, 2, DockCounts::WaitingAndDone), 2);
    assert_eq!(dock_count(2, 0, DockCounts::WaitingAndDone), 2, "no tab that ended is no change");
    assert_eq!(dock_count(0, 0, DockCounts::WaitingAndDone), 0);
    assert_eq!(dock_label(true, dock_count(0, 2, DockCounts::WaitingAndDone), false), Some("2".to_string()));
}

#[test]
fn the_label_keeps_its_own_rules_for_the_new_count() {
    let counted = dock_count(1, 1, DockCounts::WaitingAndDone);
    // The window in front takes the number away, as it always did.
    assert_eq!(dock_label(true, counted, true), None);
    // The switch of the badge takes it away whatever it would count.
    assert_eq!(dock_label(false, counted, false), None);
    assert_eq!(dock_label(true, counted, false), Some("2".to_string()));
    // A badge has no room past 99.
    assert_eq!(dock_label(true, dock_count(90, 20, DockCounts::WaitingAndDone), false), Some("99+".to_string()));
}

#[test]
fn a_count_that_is_hostile_does_not_wrap() {
    assert_eq!(dock_count(usize::MAX, 1, DockCounts::WaitingAndDone), usize::MAX);
    assert_eq!(dock_count(usize::MAX, usize::MAX, DockCounts::WaitingAndDone), usize::MAX);
    assert_eq!(dock_label(true, dock_count(usize::MAX, 7, DockCounts::WaitingAndDone), false), Some("99+".to_string()));
}

#[test]
fn the_key_is_read_from_the_file_and_a_word_that_is_not_a_choice_is_left_out() {
    let said = |text: &str| Config::parse(text).expect("a config").dock_badge_counts();
    assert_eq!(said(""), DockCounts::Waiting, "not said is the default");
    assert_eq!(said("dock_badge_counts = \"waiting\""), DockCounts::Waiting);
    assert_eq!(said("dock_badge_counts = \"waiting_and_done\""), DockCounts::WaitingAndDone);
    // A word of a newer build, or a slip of the hand, costs this key and not the file (`parse_keeping_the_good_keys`).
    let (config, left_out) = Config::parse_keeping_the_good_keys("dock_badge = false\ndock_badge_counts = \"everything\"\n").expect("the rest is read");
    assert_eq!(config.dock_badge_counts(), DockCounts::Waiting);
    assert!(!config.dock_badge(), "the other key of the file is read");
    assert_eq!(left_out.len(), 1);
    // The loop that said each choice's word back and read it again is gone with `DockCounts::word` (his A1163d, "the same thing twice":
    // Settings no longer writes this key, so nothing of ours says the word); the two words of the file are read to their choices above.
}

#[test]
fn the_template_and_the_reference_say_the_key_at_its_default() {
    let template = crate::config::TEMPLATE;
    let lines: Vec<&str> = template.lines().filter(|line| line.starts_with("# dock_badge_counts = ")).collect();
    assert_eq!(lines.len(), 1, "the template has one line for the key");
    // A person uncomments it as it stands: it is the default, and it is read apart from the tables before it, as the line of `dock_badge`
    // is. Mended to the NEW fact: the key stands beside `dock_badge` (after the first table, where the template keeps its keys by topic),
    // not among the keys before the first table as the first version of this test asked; the keys of the Teach page still stand there
    // (`config::agents_told_tests`).
    let uncommented = format!("{}\n", &lines[0][2..]);
    assert_eq!(Config::parse(&uncommented).expect("it parses").dock_badge_counts(), DockCounts::Waiting);
    let at = template.lines().position(|line| line.starts_with("# dock_badge_counts = ")).expect("the line is there");
    let sibling = template.lines().position(|line| line.starts_with("# dock_badge = ")).expect("the sibling is there");
    assert!(sibling < at && at - sibling < 8, "the key stands right under `dock_badge`, which it is about");
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    assert!(reference.lines().any(|line| line.starts_with("| `dock_badge_counts` | `\"waiting\"` |")), "docs/REFERENCE.md has the row");
}
