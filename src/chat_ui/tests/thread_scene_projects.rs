//! What a Thread wears when a project may have a scene of its own (A1145, `backdrops::worn_in`): the background that the table of the Thread's project says, the setting where it says none, what the card
//! tries over both, and that a Thread of a person whose projects say nothing of the kind is never asked which project it is in. The logic only: a folder is a path, no window and no disk.

use crate::chat_ui::backdrops;
use crate::config::{Config, ThreadBackground};
use std::cell::Cell;
use std::path::PathBuf;

/// A scene of the Open Scenes plugin as a setting: the stand-in for a look that is not the field and not the plain ground.
fn scene(word: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("open-scenes/{word}"))
}

/// What the file says, given to the Threads for the length of a test, and the field of letters put back when the guard goes (a slot that a test leaves is the next test's).
struct Told;

impl Told {
    fn new(text: &str) -> Told {
        let config = Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        backdrops::set_preview(None);
        crate::chat_ui::set_thread_background(&config.thread_background);
        crate::chat_ui::set_thread_projects(&config);
        Told
    }

    fn again(&self, text: &str) {
        let config = Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        crate::chat_ui::set_thread_background(&config.thread_background);
        crate::chat_ui::set_thread_projects(&config);
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        backdrops::set_preview(None);
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
        crate::chat_ui::set_thread_projects(&Config::default());
    }
}

/// The folder of a Thread, written as a Unix does (`/work/alpha`), as a whole path of the system that runs the test: on Windows `C:\work\alpha`, for a path with no drive is no whole path there and no table holds for it.
fn whole(folder: &str) -> PathBuf {
    PathBuf::from(crate::testkit::whole(folder))
}

/// The head of the table of a project, with its folder as the file spells the key of that path (on Windows the backslashes of `C:\work\alpha` are written twice), and the line end after it.
fn table_of(folder: &str) -> String {
    format!("[projects.\"{}\"]\n", crate::testkit::in_toml(&whole(folder)))
}

fn in_folder(folder: &str) -> ThreadBackground {
    backdrops::worn_in(|| None, || Some(whole(folder)))
}

#[test]
fn a_thread_in_a_project_that_says_a_background_wears_it_and_one_anywhere_else_wears_the_setting() {
    let _told = Told::new(&format!("thread_background = \"open-scenes/dots\"\n{}thread_background = \"open-scenes/aurora\"\n", table_of("/work/alpha")));
    assert_eq!(in_folder("/work/alpha"), scene("aurora"), "the project's folder");
    assert_eq!(in_folder("/work/alpha/src/deep"), scene("aurora"), "a folder under it");
    assert_eq!(in_folder("/work/beta"), scene("dots"), "another project says nothing: the setting");
    assert_eq!(in_folder("/elsewhere"), scene("dots"), "a folder that is in no project");
    assert_eq!(backdrops::worn_in(|| None, || None), scene("dots"), "a Thread on another computer is in no folder of this Mac");
    assert_eq!(backdrops::worn(), scene("dots"), "and one that is asked for no folder wears the setting");
}

#[test]
fn what_the_card_tries_is_worn_in_every_project_over_what_the_project_says() {
    let _told = Told::new(&format!("thread_background = \"open-scenes/dots\"\n{}thread_background = \"open-scenes/aurora\"\n", table_of("/work/alpha")));
    backdrops::set_preview(Some(scene("dusk")));
    assert_eq!(in_folder("/work/alpha"), scene("dusk"), "the project's own does not hide what the card tries");
    assert_eq!(in_folder("/work/beta"), scene("dusk"));
    backdrops::set_preview(None);
    assert_eq!(in_folder("/work/alpha"), scene("aurora"), "the card put away: the project's own again");
}

#[test]
fn a_scene_of_a_plugin_is_what_a_project_wears_when_its_table_names_it() {
    let _told = Told::new(&format!("{}thread_background = \"project-grounds/dusk\"\n", table_of("/work/alpha")));
    assert_eq!(in_folder("/work/alpha"), ThreadBackground::Scene("project-grounds/dusk".to_string()));
    assert_eq!(in_folder("/work/beta"), ThreadBackground::Glyphs, "a project that says nothing wears the setting, which is the field of letters here");
}

#[test]
fn where_no_project_says_a_background_no_folder_is_asked_for() {
    let _told = Told::new(&format!("thread_background = \"open-scenes/dusk\"\n{}chat_tools = \"none\"\n", table_of("/work/alpha")));
    let asked = Cell::new(0);
    let worn = backdrops::worn_in(
        || None,
        || {
            asked.set(asked.get() + 1);
            Some(whole("/work/alpha"))
        },
    );
    assert_eq!(worn, scene("dusk"));
    assert_eq!(asked.get(), 0, "a frame of a Thread of a person who has no scene of a project's spends nothing on its folder");
}

#[test]
fn a_change_of_the_file_is_read_by_the_next_frame_and_what_was_said_of_a_folder_is_not_kept_past_it() {
    let told = Told::new(&format!("{}thread_background = \"open-scenes/aurora\"\n", table_of("/work/alpha")));
    assert_eq!(in_folder("/work/alpha"), scene("aurora"));
    told.again(&format!("{}thread_background = \"open-scenes/dots\"\n", table_of("/work/alpha")));
    assert_eq!(in_folder("/work/alpha"), scene("dots"), "the project says another one now");
    told.again("thread_background = \"off\"\n");
    assert_eq!(in_folder("/work/alpha"), ThreadBackground::Off, "the project says nothing now: the setting");
}
