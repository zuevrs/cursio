//! A project's own scene (`thread_background` in `[projects."FOLDER"]`, A1145): what stands behind the Threads may differ for one project, as a project's agent or notifications may. What its table may
//! say of it, what a folder under the project sees, what is told of a word that is no background, and what the card of scenes writes for one project and takes out again. The logic only; the card is
//! `chat_ui::scene_card` and what a Thread wears is `chat_ui::backdrops::worn_in`.

use super::project::{ALLOWED, Key, Power};
use super::{Config, ThreadBackground};
use crate::config_edit::{self, Change, Pick};
use std::path::Path;

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

fn view_of(config: &Config, folder: &str) -> super::project::View {
    config.for_folder_at(Path::new(folder), None)
}

#[test]
fn a_project_may_say_what_stands_behind_its_threads_and_the_key_has_nothing_to_do_with_power() {
    let row = Key::ThreadBackground.row();
    assert_eq!((row.table, row.name, row.power), ("", "thread_background", Power::Free), "it says what is shown, never what an agent may do");
    assert!(ALLOWED.iter().any(|row| row.key == Key::ThreadBackground));
    assert_eq!(Key::of("", "thread_background"), Some(Key::ThreadBackground));
    assert_eq!(Key::ThreadBackground.path(), "thread_background");
}

#[test]
fn a_table_that_says_a_background_gives_it_to_its_folder_and_to_the_folders_under_it_and_to_no_other() {
    let config = read("thread_background = \"dots\"\n[projects.\"/work/alpha\"]\nthread_background = \"aurora\"\n");
    let own = view_of(&config, "/work/alpha");
    assert_eq!(own.thread_background, ThreadBackground::Aurora);
    assert!(own.is_set(Key::ThreadBackground));
    let under = view_of(&config, "/work/alpha/src/deep");
    assert_eq!((under.thread_background.clone(), under.is_set(Key::ThreadBackground)), (ThreadBackground::Aurora, true), "a folder under the project is the project's");
    for other in ["/work/beta", "/work"] {
        let view = view_of(&config, other);
        assert_eq!((view.thread_background.clone(), view.is_set(Key::ThreadBackground)), (ThreadBackground::Dots, false), "{other}: the general one");
    }
    assert_eq!(config.general_view().thread_background, ThreadBackground::Dots, "what no table changes is the general setting");
    assert_eq!(config.thread_background, ThreadBackground::Dots, "and the general setting is not moved by a project's");
}

#[test]
fn a_scene_of_a_plugin_is_a_background_a_project_may_say_and_it_is_kept_as_written() {
    let config = read("[projects.\"/work/alpha\"]\nthread_background = \"project-grounds/dusk\"\n");
    assert_eq!(view_of(&config, "/work/alpha").thread_background, ThreadBackground::Scene("project-grounds/dusk".to_string()));
}

#[test]
fn a_word_that_is_no_background_is_told_and_the_general_one_stands() {
    let config = read("thread_background = \"dusk\"\n[projects.\"/work/alpha\"]\nthread_background = \"plasma\"\n");
    let view = view_of(&config, "/work/alpha");
    assert_eq!((view.thread_background.clone(), view.is_set(Key::ThreadBackground)), (ThreadBackground::Dusk, false));
    assert!(config.projects.problems.iter().any(|line| line.contains("thread_background is not a background")), "{:?}", config.projects.problems);
    let number = read("[projects.\"/work/alpha\"]\nthread_background = 3\n");
    assert!(number.projects.problems.iter().any(|line| line.contains("thread_background")), "a number is told too: {:?}", number.projects.problems);
    assert!(!number.projects_say_thread_background(), "and it is no word of the project's");
}

#[test]
fn it_is_known_whether_any_project_says_a_background_so_that_a_frame_asks_only_when_one_does() {
    assert!(!read("").projects_say_thread_background());
    assert!(!read("thread_background = \"off\"\n").projects_say_thread_background(), "the general setting is no project's");
    assert!(!read("[projects.\"/work/alpha\"]\nchat_tools = \"none\"\n").projects_say_thread_background(), "a table that says other things");
    assert!(read("[projects.\"/work/alpha\"]\nchat_tools = \"none\"\n[projects.\"/work/beta\"]\nthread_background = \"off\"\n").projects_say_thread_background());
}

#[test]
fn the_pick_of_a_background_for_a_project_is_written_in_its_table_and_taken_out_again() {
    let text = "thread_background = \"dots\"\n";
    let set = config_edit::apply(text, &Pick::ThreadBackground(ThreadBackground::Aurora).changes_for("/work/alpha")).unwrap();
    assert!(set.contains("[projects.\"/work/alpha\"]") && set.contains("thread_background = \"aurora\""), "{set}");
    assert!(set.starts_with("thread_background = \"dots\"\n"), "the general key stays where it was: {set}");
    let config = read(&set);
    assert_eq!(config.thread_background, ThreadBackground::Dots, "the general one did not move");
    assert_eq!(view_of(&config, "/work/alpha").thread_background, ThreadBackground::Aurora);
    let forget = Change::ResetForProject { folder: "/work/alpha".to_string(), table: "", key: "thread_background" };
    let reset = config_edit::apply(&set, &[forget]).unwrap();
    assert!(!reset.contains("[projects"), "a table that is left with nothing goes with its key: {reset}");
    assert_eq!(view_of(&read(&reset), "/work/alpha").thread_background, ThreadBackground::Dots, "the project follows the general one again");
}

#[test]
fn a_choice_for_a_project_leaves_what_else_its_table_says() {
    let text = "[projects.\"/work/alpha\"]\nchat_tools = \"read\"\n";
    let set = config_edit::apply(text, &Pick::ThreadBackground(ThreadBackground::Off).changes_for("/work/alpha")).unwrap();
    let config = read(&set);
    let view = view_of(&config, "/work/alpha");
    assert_eq!((view.thread_background, view.chat_tools), (ThreadBackground::Off, crate::config::ChatTools::Read), "{set}");
    let forget = Change::ResetForProject { folder: "/work/alpha".to_string(), table: "", key: "thread_background" };
    let reset = config_edit::apply(&set, &[forget]).unwrap();
    assert!(reset.contains("chat_tools = \"read\"") && !reset.contains("thread_background"), "the key goes and the rest stays: {reset}");
}
