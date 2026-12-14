//! What a Thread wears when it chose a scene for itself (`This Thread` of the card, `backdrops::thread_scene`): its own over its project's and the setting, a Thread that chose none following its
//! project, what the card tries over every one of them, and that a Thread of a person who chose none is never asked for its id. The logic only: an id is a text and the file is in a scratch folder.

use crate::chat_ui::backdrops::{self, thread_scene};
use crate::config::{Config, ThreadBackground};
use crate::testkit::scratch::Scratch;
use std::cell::Cell;
use std::path::PathBuf;

/// A scene of the Open Scenes plugin as a setting: the stand-in for a look that is not the field and not the plain ground.
fn scene(word: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("open-scenes/{word}"))
}

/// What the file says of the projects, and a folder of its own for the Threads' choices, for the length of a test; everything is put back when the guard goes.
struct Told {
    _folder: Scratch,
}

impl Told {
    fn new(text: &str) -> Told {
        let config = Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
        let folder = Scratch::new("thread-scene-worn");
        thread_scene::use_folder(Some(folder.create()));
        backdrops::set_preview(None);
        crate::chat_ui::set_thread_background(&config.thread_background);
        crate::chat_ui::set_thread_projects(&config);
        Told { _folder: folder }
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        backdrops::set_preview(None);
        crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
        crate::chat_ui::set_thread_projects(&Config::default());
        thread_scene::use_folder(None);
    }
}

/// The folder of a Thread, written as a Unix does (`/work/alpha`), as a whole path of the system that runs the test: on Windows `C:\work\alpha`, for a path with no drive is no whole path there and no table holds for it.
fn whole(folder: &str) -> PathBuf {
    PathBuf::from(crate::testkit::whole(folder))
}

/// The file's words: the setting, and a project with a scene of its own, its folder spelled as the file spells the key of that path (on Windows the backslashes of `C:\work\alpha` are written twice).
fn projects() -> String {
    format!(
        "thread_background = \"open-scenes/dots\"\n[projects.\"{}\"]\nthread_background = \"open-scenes/aurora\"\n",
        crate::testkit::in_toml(&whole("/work/alpha"))
    )
}

fn worn(thread: Option<&str>, folder: &str) -> ThreadBackground {
    backdrops::worn_in(|| thread.map(str::to_string), || Some(whole(folder)))
}

#[test]
fn a_thread_that_chose_wears_its_scene_over_its_project_and_the_setting_and_another_thread_follows_its_project() {
    let _told = Told::new(&projects());
    thread_scene::choose("one", &scene("dusk")).expect("kept");
    assert_eq!(worn(Some("one"), "/work/alpha"), scene("dusk"), "its own, over the table of its project");
    assert_eq!(worn(Some("one"), "/work/beta"), scene("dusk"), "and over the setting");
    assert_eq!(worn(Some("two"), "/work/alpha"), scene("aurora"), "a Thread that chose none follows its project");
    assert_eq!(worn(Some("two"), "/work/beta"), scene("dots"), "or the setting where its project says none");
    assert_eq!(worn(None, "/work/alpha"), scene("aurora"), "a Thread whose agent has not told the session has no id and follows its project");
}

#[test]
fn what_the_card_tries_is_worn_over_a_thread_s_own_and_the_thread_s_own_is_back_when_the_card_is_put_away() {
    let _told = Told::new(&projects());
    thread_scene::choose("one", &ThreadBackground::Off).expect("kept");
    backdrops::set_preview(Some(scene("dusk")));
    assert_eq!(worn(Some("one"), "/work/alpha"), scene("dusk"), "the card shows what it tries on every Thread");
    backdrops::set_preview(None);
    assert_eq!(worn(Some("one"), "/work/alpha"), ThreadBackground::Off, "put away: the Thread's own again, nothing was written");
}

#[test]
fn a_thread_that_follows_its_project_again_wears_what_its_project_says() {
    let _told = Told::new(&projects());
    thread_scene::choose("one", &scene("dusk")).expect("kept");
    thread_scene::forget("one").expect("kept");
    assert_eq!(worn(Some("one"), "/work/alpha"), scene("aurora"));
}

#[test]
fn where_no_thread_chose_a_scene_no_id_is_asked_for() {
    let _told = Told::new(&projects());
    let asked = Cell::new(0);
    let wore = backdrops::worn_in(
        || {
            asked.set(asked.get() + 1);
            Some("one".to_string())
        },
        || Some(whole("/work/alpha")),
    );
    assert_eq!(wore, scene("aurora"));
    assert_eq!(asked.get(), 0, "a frame of a person who never chose a scene for a Thread spends nothing on the id");
}

#[test]
fn a_scene_of_a_plugin_that_a_thread_chose_is_worn_by_its_key_whether_or_not_the_plugin_is_there() {
    let _told = Told::new("");
    let key = ThreadBackground::Scene("open-scenes/night-reef".to_string());
    thread_scene::choose("one", &key).expect("kept");
    assert_eq!(worn(Some("one"), "/anywhere"), key, "the choice is the key; what the list draws for a key it does not hold is `backdrops::of`'s to say");
}
