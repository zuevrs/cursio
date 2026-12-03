//! A project's own scene (`thread_background` in `[projects."FOLDER"]`, A1145): what stands behind the Threads may differ for one project, as a project's agent or notifications may. What its table may
//! say of it, what a folder under the project sees, what is told of a word that is no background, and what the card of scenes writes for one project and takes out again. The logic only; the card is
//! `chat_ui::scene_card` and what a Thread wears is `chat_ui::backdrops::worn_in`.

use super::project::{ALLOWED, Key, Power};
use super::{Config, ThreadBackground};
use crate::config_edit::{self, Change, Pick};
use std::path::Path;

/// A scene of the Open Scenes plugin as a setting: the stand-in for a look that is not the field and not the plain ground.
fn scene(word: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("open-scenes/{word}"))
}

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

fn view_of(config: &Config, folder: &str) -> super::project::View {
    config.for_folder_at(Path::new(folder), None)
}

/// A folder written as a Unix does (`/work/alpha`), spelled as a whole path of the system that runs the test. On Windows that is `C:\work\alpha`: a path with no drive is no whole path there,
/// `entry_for` looks at no folder that is not one, and a table of `/work/alpha` would hold for nothing.
fn whole(folder: &str) -> String {
    crate::testkit::whole(folder)
}

/// A folder as the text of a key between double quotes, in a table that a hand writes.
fn written(folder: &str) -> String {
    crate::testkit::in_toml(Path::new(folder))
}

/// How the file spells the key of a table that Settings makes new: between double quotes, and between single quotes where the path has a backslash (the writer keeps what a Windows path says as it says it).
fn made_key(folder: &str) -> String {
    if folder.contains('\\') { format!("'{folder}'") } else { format!("\"{folder}\"") }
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
    let alpha = whole("/work/alpha");
    let config = read(&format!("thread_background = \"open-scenes/dots\"\n[projects.\"{}\"]\nthread_background = \"open-scenes/aurora\"\n", written(&alpha)));
    let own = view_of(&config, &alpha);
    assert_eq!(own.thread_background, scene("aurora"));
    assert!(own.is_set(Key::ThreadBackground));
    let under = view_of(&config, &whole("/work/alpha/src/deep"));
    assert_eq!((under.thread_background.clone(), under.is_set(Key::ThreadBackground)), (scene("aurora"), true), "a folder under the project is the project's");
    for other in ["/work/beta", "/work"].map(whole) {
        let view = view_of(&config, &other);
        assert_eq!((view.thread_background.clone(), view.is_set(Key::ThreadBackground)), (scene("dots"), false), "{other}: the general one");
    }
    assert_eq!(config.general_view().thread_background, scene("dots"), "what no table changes is the general setting");
    assert_eq!(config.thread_background, scene("dots"), "and the general setting is not moved by a project's");
}

#[test]
fn a_scene_of_a_plugin_is_a_background_a_project_may_say_and_it_is_kept_as_written() {
    let alpha = whole("/work/alpha");
    let config = read(&format!("[projects.\"{}\"]\nthread_background = \"project-grounds/dusk\"\n", written(&alpha)));
    assert_eq!(view_of(&config, &alpha).thread_background, ThreadBackground::Scene("project-grounds/dusk".to_string()));
}

#[test]
fn a_word_that_is_no_background_is_told_and_the_general_one_stands() {
    let alpha = whole("/work/alpha");
    let config = read(&format!("thread_background = \"open-scenes/dusk\"\n[projects.\"{}\"]\nthread_background = \"plasma\"\n", written(&alpha)));
    let view = view_of(&config, &alpha);
    assert_eq!((view.thread_background.clone(), view.is_set(Key::ThreadBackground)), (scene("dusk"), false));
    assert!(config.projects.problems.iter().any(|line| line.contains("thread_background is not a background")), "{:?}", config.projects.problems);
    let number = read(&format!("[projects.\"{}\"]\nthread_background = 3\n", written(&alpha)));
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
    let text = "thread_background = \"open-scenes/dots\"\n";
    let alpha = whole("/work/alpha");
    let set = config_edit::apply(text, &Pick::ThreadBackground(scene("aurora")).changes_for(&alpha)).unwrap();
    assert!(set.contains(&format!("[projects.{}]", made_key(&alpha))) && set.contains("thread_background = \"open-scenes/aurora\""), "{set}");
    assert!(set.starts_with("thread_background = \"open-scenes/dots\"\n"), "the general key stays where it was: {set}");
    let config = read(&set);
    assert_eq!(config.thread_background, scene("dots"), "the general one did not move");
    assert_eq!(view_of(&config, &alpha).thread_background, scene("aurora"));
    let forget = Change::ResetForProject { folder: alpha.clone(), table: "", key: "thread_background" };
    let reset = config_edit::apply(&set, &[forget]).unwrap();
    assert!(!reset.contains("[projects"), "a table that is left with nothing goes with its key: {reset}");
    assert_eq!(view_of(&read(&reset), &alpha).thread_background, scene("dots"), "the project follows the general one again");
}

#[test]
fn a_choice_for_a_project_leaves_what_else_its_table_says() {
    let alpha = whole("/work/alpha");
    let text = format!("[projects.\"{}\"]\nchat_tools = \"read\"\n", written(&alpha));
    let set = config_edit::apply(&text, &Pick::ThreadBackground(ThreadBackground::Off).changes_for(&alpha)).unwrap();
    let config = read(&set);
    let view = view_of(&config, &alpha);
    assert_eq!((view.thread_background, view.chat_tools), (ThreadBackground::Off, crate::config::ChatTools::Read), "{set}");
    let forget = Change::ResetForProject { folder: alpha, table: "", key: "thread_background" };
    let reset = config_edit::apply(&set, &[forget]).unwrap();
    assert!(reset.contains("chat_tools = \"read\"") && !reset.contains("thread_background"), "the key goes and the rest stays: {reset}");
}
