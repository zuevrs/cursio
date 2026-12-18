//! The filters of the search of Settings as words (`search_filters.rs`) and the list of what projects say for themselves (`project_overrides.rs`): read from text, with no window.

use super::*;
use crate::config::project::{self, Key};
use crate::i18n::Lang;
use project_overrides::{own, row_title};
use search_filters::{Asked, Filter, asked, nothing_said};

const ALPHA: &str = if cfg!(windows) { "C:/projects/alpha" } else { "/projects/alpha" };
const BETA: &str = if cfg!(windows) { "C:/projects/beta" } else { "/projects/beta" };

fn parsed(text: &str) -> Config {
    Config::parse(text).expect("a config that reads")
}

#[test]
fn the_first_word_after_an_at_sign_asks_for_a_filter_by_any_beginning_of_its_name_and_what_follows_narrows_it() {
    assert_eq!(asked("@changed"), Some(Asked::Filter(Filter::Changed, "")));
    assert_eq!(asked("  @Chan  keep awake "), Some(Asked::Filter(Filter::Changed, "keep awake")));
    assert_eq!(asked("@m"), Some(Asked::Filter(Filter::Changed, "")), "`modified` is the same filter");
    assert_eq!(asked("@pro"), Some(Asked::Filter(Filter::Project, "")));
    assert_eq!(asked("@overrides bell"), Some(Asked::Filter(Filter::Project, "bell")));
}

#[test]
fn a_bare_at_sign_asks_for_the_help_and_any_other_text_is_a_search_like_every_other() {
    assert_eq!(asked("@"), Some(Asked::Hint));
    assert_eq!(asked("@   "), Some(Asked::Hint));
    for typed in ["@nothing", "changed", "bell @changed", "", "project"] {
        assert_eq!(asked(typed), None, "{typed:?}");
    }
    assert_ne!(nothing_said("@"), nothing_said("@zzz"), "the help is not the line of a search that found nothing");
    assert!(nothing_said("@changed zzz").contains("zzz") && nothing_said("zzz").contains("zzz"), "a word that found nothing is told back");
}

#[test]
fn a_filter_is_asked_for_in_russian_as_well_as_in_english() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(asked("@изм"), Some(Asked::Filter(Filter::Changed, "")));
    assert_eq!(asked("@проект бан"), Some(Asked::Filter(Filter::Project, "бан")));
    assert_eq!(asked("@changed"), Some(Asked::Filter(Filter::Changed, "")), "the English word asks as well");
    assert_eq!(asked("@Project"), Some(Asked::Filter(Filter::Project, "")));
}

#[test]
fn a_projects_table_says_its_settings_with_what_all_projects_say_beside_them() {
    let config = parsed(&format!("[notifications]\nbell = true\n[projects.\"{ALPHA}\".notifications]\nbell = false\n"));
    let lines = own(&config);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let one = &lines[0];
    assert_eq!((one.key, one.now.as_str(), one.general.as_str(), one.same), (Key::NotifyBell, "Off", "On", false));
    assert_eq!(one.table, ALPHA, "the table is known by the folder as the file wrote it");
}

#[test]
fn a_project_that_says_what_all_projects_say_is_listed_all_the_same() {
    let same = parsed(&format!("checkpoints = true\n[projects.\"{ALPHA}\"]\ncheckpoints = true\n"));
    assert_eq!(own(&same).iter().map(|one| (one.key, one.same)).collect::<Vec<_>>(), [(Key::Checkpoints, true)]);
    let moved_on = parsed(&format!("checkpoints = false\n[projects.\"{ALPHA}\"]\ncheckpoints = true\n"));
    assert_eq!(own(&moved_on).iter().map(|one| (one.key, one.same)).collect::<Vec<_>>(), [(Key::Checkpoints, false)], "and it stays when the general value moves");
}

#[test]
fn projects_are_listed_one_after_the_other_in_the_order_of_the_file_and_a_name_is_no_setting() {
    let config = parsed(&format!("[projects.\"{BETA}\"]\ncheckpoints = false\nname = \"Beta\"\n[projects.\"{ALPHA}\".notifications]\nbell = false\n"));
    let lines = own(&config);
    assert_eq!(lines.iter().map(|one| (one.table.as_str(), one.key)).collect::<Vec<_>>(), [(BETA, Key::Checkpoints), (ALPHA, Key::NotifyBell)]);
}

#[test]
fn no_project_means_no_line_and_the_scene_of_a_thread_is_no_row_of_settings() {
    assert!(own(&Config::default()).is_empty());
    assert_eq!(row_title(Key::ThreadBackground), None);
    for row in project::ALLOWED {
        assert_eq!(row_title(row.key).is_some(), row.key != Key::ThreadBackground, "{:?}", row.key);
    }
}
