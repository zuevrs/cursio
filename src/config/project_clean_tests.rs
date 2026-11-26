//! The days of the clean-up of Worktrees, said by a project's own table (b1554): `worktree_clean_days` (after a merge) and `worktree_idle_days` (unused), each over the general one in
//! its folder and below it and nowhere else; a number that is not a number of days is told and the general one holds; and what Settings writes for a project is the key of its table,
//! with `0` kept as the project's own word for off.

use super::project::Key;
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{self, Pick};
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    crate::os_fs::canonical(kit::folder(name)).unwrap()
}

fn written(folder: &Path) -> String {
    crate::testkit::in_toml(folder)
}

fn parsed(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

#[test]
fn a_projects_own_days_win_in_its_folder_and_below_it_and_the_general_days_hold_elsewhere() {
    let (mine, other) = (place("clean-days-a"), place("clean-days-b"));
    std::fs::create_dir_all(mine.join("src/deep")).unwrap();
    let config = parsed(&format!("worktree_clean_days = 7\nworktree_idle_days = 30\n\n[projects.\"{}\"]\nworktree_clean_days = 2\nworktree_idle_days = 90\n", written(&mine)));
    assert!(config.projects.problems.is_empty(), "{:?}", config.projects.problems);
    for dir in [mine.clone(), mine.join("src"), mine.join("src/deep")] {
        let view = config.for_folder(&dir);
        assert_eq!((view.worktree_clean_days, view.worktree_idle_days), (2, 90), "{dir:?}");
        assert!(view.is_set(Key::WorktreeCleanDays) && view.is_set(Key::WorktreeIdleDays), "{dir:?}");
    }
    let elsewhere = config.for_folder(&other);
    assert_eq!((elsewhere.worktree_clean_days, elsewhere.worktree_idle_days), (7, 30));
    assert!(!elsewhere.is_set(Key::WorktreeCleanDays) && !elsewhere.is_set(Key::WorktreeIdleDays));
    assert_eq!(elsewhere, config.general_view());
    assert_eq!((config.general_view().worktree_clean_days, config.general_view().worktree_idle_days), (7, 30), "the general settings are what the file says at its top");
}

#[test]
fn a_project_that_says_one_of_the_two_leaves_the_other_to_the_general_setting_and_zero_is_its_own_off() {
    let mine = place("clean-days-one");
    let config = parsed(&format!("worktree_clean_days = 7\nworktree_idle_days = 30\n\n[projects.\"{}\"]\nworktree_idle_days = 0\n", written(&mine)));
    let view = config.for_folder(&mine);
    assert_eq!((view.worktree_clean_days, view.worktree_idle_days), (7, 0), "off for this project while it is on for the others");
    assert!(view.is_set(Key::WorktreeIdleDays) && !view.is_set(Key::WorktreeCleanDays));
    // The general setting is off and the project turns it on: the project's number is the one that counts in its folder only.
    let config = parsed(&format!("[projects.\"{}\"]\nworktree_clean_days = 3\n", written(&mine)));
    assert_eq!((config.general_view().worktree_clean_days, config.for_folder(&mine).worktree_clean_days), (0, 3));
}

#[test]
fn a_number_that_is_not_a_number_of_days_is_told_and_the_general_one_holds_and_a_huge_one_is_held_to_the_most() {
    let mine = place("clean-days-bad");
    for key in ["worktree_clean_days", "worktree_idle_days"] {
        for bad in ["-1", "\"soon\"", "2.5", "true", "[3]"] {
            let config = parsed(&format!("{key} = 21\n\n[projects.\"{}\"]\n{key} = {bad}\n", written(&mine)));
            let view = config.for_folder(&mine);
            assert_eq!((view.worktree_clean_days.max(view.worktree_idle_days), view.is_set(Key::of("", key).unwrap())), (21, false), "{key} = {bad}");
            assert!(config.projects.problems.iter().any(|problem| problem.contains(key)), "{key} = {bad}: {:?}", config.projects.problems);
        }
        let config = parsed(&format!("[projects.\"{}\"]\n{key} = 70000\n", written(&mine)));
        let view = config.for_folder(&mine);
        assert_eq!(view.worktree_clean_days.max(view.worktree_idle_days), MOST_CLEAN_DAYS, "{key}: as the general number is");
    }
}

#[test]
fn both_keys_are_on_the_list_of_what_a_project_may_say_with_a_reason_and_no_power() {
    for (key, word) in [(Key::WorktreeCleanDays, "worktree_clean_days"), (Key::WorktreeIdleDays, "worktree_idle_days")] {
        assert_eq!(Key::of("", word), Some(key));
        let row = key.row();
        assert_eq!((row.name, row.table, row.power), (word, "", project::Power::Free), "{word}: a number of days gives an agent no power");
        assert!(!row.reason.is_empty());
    }
}

#[test]
fn what_settings_writes_for_a_project_is_the_key_of_its_table_and_zero_stays_in_the_file() {
    let mine = place("clean-days-write");
    let folder = mine.display().to_string();
    let text = "worktree_clean_days = 7\nworktree_idle_days = 30\n";
    let idle = config_edit::apply(text, &Pick::CleanIdleAfter(0).changes_for(&folder)).unwrap();
    let view = parsed(&idle).for_folder(&mine);
    assert_eq!((view.worktree_clean_days, view.worktree_idle_days), (7, 0), "the project's idle days are 0 and its merged days are the general ones");
    assert!(idle.contains("worktree_idle_days = 30"), "the general line is where it was: {idle}");
    assert!(idle.contains("worktree_idle_days = 0"), "{idle}");
    let both = config_edit::apply(&idle, &Pick::CleanMergedAfter(2).changes_for(&folder)).unwrap();
    let view = parsed(&both).for_folder(&mine);
    assert_eq!((view.worktree_clean_days, view.worktree_idle_days), (2, 0));
    // The general pick writes the general key and not the table.
    let general = config_edit::apply(text, &Pick::CleanIdleAfter(14).changes()).unwrap();
    assert_eq!(parsed(&general).worktree_idle_days, 14);
    assert!(!general.contains("[projects"), "{general}");
    // And the way back takes the project's key out and nothing else.
    let back = config_edit::apply(&both, &[config_edit::Change::ResetForProject { folder, table: "", key: "worktree_idle_days" }]).unwrap();
    let view = parsed(&back).for_folder(&mine);
    assert_eq!((view.worktree_clean_days, view.worktree_idle_days), (2, 30), "the merged days stay the project's, the idle days are the general ones again");
    assert!(view.is_set(Key::WorktreeCleanDays) && !view.is_set(Key::WorktreeIdleDays));
}

#[test]
fn the_general_rule_is_off_unless_the_file_says_a_number_and_a_typing_mistake_is_held_to_a_year() {
    assert_eq!(Config::default().worktree_idle_days, 0, "off");
    assert_eq!(parsed("").worktree_idle_days, 0);
    assert_eq!(parsed("worktree_idle_days = 30").worktree_idle_days, 30);
    assert_eq!(parsed("worktree_idle_days = 0").worktree_idle_days, 0);
    assert_eq!(parsed("worktree_idle_days = 70000").worktree_idle_days, MOST_CLEAN_DAYS);
    for bad in ["-3", "\"soon\"", "true"] {
        assert!(Config::parse(&format!("worktree_idle_days = {bad}")).is_err(), "{bad} is a fault of the file that is told, never a clean-up");
    }
    assert_eq!(parsed("worktree_clean_days = 7").worktree_idle_days, 0, "the rule for merged Tasks does not turn this one on");
    assert_eq!(parsed("worktree_idle_days = 7").worktree_clean_days, 0, "nor this one that");
}
