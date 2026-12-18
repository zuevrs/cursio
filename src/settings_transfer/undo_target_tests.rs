//! A way back is for the settings file that it was kept for. The folder that it is kept in is one for every settings file, so a file that is not the one it names is never given what the transfer found
//! before, whatever that file says and whether it is there or not. Every file and folder here is made for the test.

use super::apply::{self, Fault, Undone};
use super::fixtures_tests::{Place, SENTINEL, doc_text};
use super::preview::Preview;
use super::target;
use std::path::Path;
use toml::Value;

/// What the transfer brings: two keys of the look.
const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";

/// A file that the transfer changes, with words of its own that an undo must leave.
const FIRST: &str = "# the first file\ntheme = \"dark\"\nui_scale = 100\nlocal_note = \"SENTINEL-first\"\n";

/// A file that already says what the transfer writes, though no transfer was made to it.
const SAYS_THE_SAME: &str = "# the second file\ntheme = \"nord\"\nui_scale = 110\nlocal_note = \"second\"\n";

/// A file with values that are neither.
const OTHER: &str = "# the second file\ntheme = \"light\"\nui_scale = 90\nlocal_note = \"second\"\n";

/// What the way back is kept as in the state folder.
const RECORD: &str = "settings-transfer-undo.json";

fn text(place: &Place) -> String {
    place.text().expect("the file is there")
}

fn at(text: &str, key: &str) -> Option<Value> {
    let all: toml::Table = toml::from_str(text).expect("the file is TOML");
    all.get(key).cloned()
}

/// A second settings file that keeps its way back in the state folder of `first`.
fn sharing_with(first: &Place, text: Option<&str>) -> Place {
    Place { data: first.data.clone(), ..Place::new(text) }
}

/// The transfer is made to the file at `config`.
fn transfer(config: &Path, data: &Path) {
    let now = std::fs::read_to_string(config).ok();
    let preview = Preview::build(&doc_text(INCOMING, "mac"), now.as_deref(), None).expect("the file is previewed");
    apply::apply_in(config, data, &preview).expect("applies");
}

/// How many keys the way back that is kept says it will put back.
fn written(data: &Path) -> usize {
    let kept = std::fs::read_to_string(data.join(RECORD)).expect("a way back is kept");
    let record: serde_json::Value = serde_json::from_str(&kept).unwrap();
    record["items"].as_array().expect("a list of keys").len()
}

/// The way back as the state folder of `place` has it, written by hand: what a record that no Cursio of today made looks like.
fn hand_written(place: &Place, record: &serde_json::Value) -> String {
    std::fs::create_dir_all(&place.data).unwrap();
    let kept = record.to_string();
    std::fs::write(place.data.join(RECORD), &kept).unwrap();
    kept
}

fn theme_back() -> serde_json::Value {
    serde_json::json!([{ "table": "", "key": "theme", "before": "dark", "after": "nord" }])
}

#[test]
fn a_second_file_that_says_what_the_transfer_wrote_is_not_given_what_the_first_one_was() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(SAYS_THE_SAME));
    transfer(&first.config, &first.data);
    let standing = text(&second);
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
    assert_eq!(text(&second), standing, "nothing of the first file is written into the second");
    assert!(apply::has_undo(&first.data), "the way back is still kept, for the file that it is for");
}

#[test]
fn a_refused_undo_does_not_use_up_the_way_back_of_the_file_it_is_for() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(SAYS_THE_SAME));
    transfer(&first.config, &first.data);
    let keys = written(&first.data);
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
    // The file that was changed takes it back, as it always did.
    let undone = apply::undo_in(&first.config, &first.data).expect("takes back");
    assert_eq!(undone, Undone { restored: keys, kept: 0 });
    let (now, was): (toml::Table, toml::Table) = (toml::from_str(&text(&first)).unwrap(), toml::from_str(FIRST).unwrap());
    assert_eq!(now, was, "every key is as it was");
    assert!(text(&first).contains("# the first file"), "and so are its words");
    assert!(!apply::has_undo(&first.data), "a way back is used once");
}

#[test]
fn a_second_file_with_other_values_is_refused_too_and_the_way_back_is_not_used_up() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(OTHER));
    transfer(&first.config, &first.data);
    let standing = text(&second);
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
    assert_eq!(text(&second), standing);
    assert!(apply::has_undo(&first.data), "what was asked of another file did not use it up");
    assert!(apply::undo_in(&first.config, &first.data).is_ok());
}

#[test]
fn only_the_file_that_took_the_last_transfer_takes_it_back() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(OTHER));
    // The second file takes the transfer, and then the first does: the way back is the first's, which is the last.
    transfer(&second.config, &second.data);
    transfer(&first.config, &first.data);
    let standing = text(&second);
    assert_eq!(at(&standing, "theme"), Some(Value::String("nord".into())), "the second file says what the transfer wrote, as the first does");
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
    assert_eq!(text(&second), standing, "it is not given the values that the first file had");
    let undone = apply::undo_in(&first.config, &first.data).expect("the first file takes back its own");
    assert_eq!(undone.kept, 0);
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    assert_eq!(at(&text(&first), "ui_scale"), Some(Value::Integer(100)));
    // The way back that the second file had was written over by the first's, and there is none now.
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::NothingToUndo));
}

#[test]
fn the_first_file_does_not_take_back_a_transfer_that_was_made_to_the_second() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(OTHER));
    transfer(&first.config, &first.data);
    transfer(&second.config, &second.data);
    let standing = text(&first);
    assert_eq!(at(&standing, "theme"), Some(Value::String("nord".into())), "the first file still says what its own transfer wrote");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::OtherFile));
    assert_eq!(text(&first), standing, "it is not given the values that the second file had");
    let undone = apply::undo_in(&second.config, &second.data).expect("the second file takes back its own");
    assert_eq!(undone.kept, 0);
    assert_eq!(at(&text(&second), "theme"), Some(Value::String("light".into())));
    assert_eq!(at(&text(&second), "ui_scale"), Some(Value::Integer(90)));
}

#[test]
fn a_file_that_is_not_there_is_not_made_from_the_way_back_of_another() {
    let first = Place::new(Some(FIRST));
    let no_file = sharing_with(&first, None);
    let no_folder = Place { config: first.config.parent().unwrap().join("not-made").join("config.toml"), data: first.data.clone() };
    transfer(&first.config, &first.data);
    for place in [&no_file, &no_folder] {
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::OtherFile), "{}", place.config.display());
        assert!(!place.config.exists(), "no file is made for it");
    }
    assert!(!no_folder.config.parent().unwrap().exists(), "nor a folder");
    assert!(apply::has_undo(&first.data));
}

#[test]
fn the_file_takes_it_back_through_another_name_of_it() {
    let first = Place::new(Some(FIRST));
    let folder = first.config.parent().unwrap();
    let alias = folder.with_file_name("alias");
    crate::os_fs::link_folder(folder, &alias).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
    // Made by the file, taken back by a name that leads to it.
    transfer(&first.config, &first.data);
    let keys = written(&first.data);
    assert_eq!(apply::undo_in(&alias.join("config.toml"), &first.data), Ok(Undone { restored: keys, kept: 0 }));
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    // Made by the link, taken back by the file.
    transfer(&alias.join("config.toml"), &first.data);
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    assert_eq!(at(&text(&first), "ui_scale"), Some(Value::Integer(100)));
}

#[test]
fn a_name_that_was_pointed_at_another_folder_since_is_not_the_file_the_transfer_was_made_to() {
    let first = Place::new(Some(FIRST));
    let moved_to = Place::new(Some(FIRST));
    let link = first.config.parent().unwrap().with_file_name("link");
    crate::os_fs::link_folder(first.config.parent().unwrap(), &link).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
    // The transfer is made by the name, to the file that the name leads to.
    transfer(&link.join("config.toml"), &first.data);
    let made = text(&first);
    // The name leads to another folder now, to a file that says what the transfer made of the first one.
    crate::os_fs::remove_link(&link).unwrap();
    crate::os_fs::link_folder(moved_to.config.parent().unwrap(), &link).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
    std::fs::write(&moved_to.config, &made).unwrap();
    assert_eq!(apply::undo_in(&link.join("config.toml"), &first.data), Err(Fault::OtherFile));
    assert_eq!(text(&moved_to), made, "nothing of the first file is written into the one that the name leads to");
    // The file that was changed takes it back, by a name of its own.
    assert!(apply::undo_in(&first.config, &first.data).is_ok());
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
}

#[cfg(windows)]
#[test]
fn windows_takes_the_name_in_capitals_for_the_same_file() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let keys = written(&first.data);
    let loud = std::path::PathBuf::from(first.config.to_string_lossy().to_uppercase());
    assert_eq!(apply::undo_in(&loud, &first.data), Ok(Undone { restored: keys, kept: 0 }));
}

#[test]
fn a_record_that_names_no_file_is_used_by_none_and_is_left_as_it_is() {
    let place = Place::new(Some(SAYS_THE_SAME));
    let kept = hand_written(&place, &serde_json::json!({ "version": 1, "items": theme_back() }));
    let standing = text(&place);
    assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::OtherFile));
    assert_eq!(text(&place), standing, "nothing is written by a record that cannot say whose it is");
    assert_eq!(std::fs::read_to_string(place.data.join(RECORD)).unwrap(), kept, "and it is as it was");
}

#[test]
fn a_record_of_an_earlier_cursio_is_used_by_the_file_whose_path_it_names_only() {
    let record_of = |config: &str| serde_json::json!({ "version": 1, "config": config, "after": "0", "items": theme_back() });
    // Its own whole path: the file that it names takes it back.
    let place = Place::new(Some(SAYS_THE_SAME));
    hand_written(&place, &record_of(place.config.to_str().unwrap()));
    assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: 1, kept: 0 }));
    assert_eq!(at(&text(&place), "theme"), Some(Value::String("dark".into())));
    // The whole path of another file, and paths that are not whole: it is for none of them, and it is kept.
    let other = Place::new(Some(SAYS_THE_SAME));
    for said in [other.config.to_str().unwrap(), "config.toml", ""] {
        let place = Place::new(Some(SAYS_THE_SAME));
        let kept = hand_written(&place, &record_of(said));
        assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::OtherFile), "{said:?}");
        assert_eq!(std::fs::read_to_string(place.data.join(RECORD)).unwrap(), kept);
        assert_eq!(text(&place), SAYS_THE_SAME);
    }
}

#[test]
fn the_way_back_names_the_place_of_the_file_and_keeps_nothing_that_the_file_says() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let kept = std::fs::read_to_string(first.data.join(RECORD)).unwrap();
    let record: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(record["target"].as_str(), target::identity(&first.config).as_deref(), "it names the file that was written");
    let mut names: Vec<&str> = record.as_object().unwrap().keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["after", "config", "items", "target", "version"], "a place and the keys that were written, and nothing of the rest of the file");
    for private in [SENTINEL, "the first file", "local_note"] {
        assert!(!kept.contains(private), "{private} is in what is kept:\n{kept}");
    }
}

#[test]
fn a_file_whose_place_cannot_be_told_is_not_written_and_the_way_back_that_is_kept_is_left() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let kept = std::fs::read_to_string(first.data.join(RECORD)).unwrap();
    let odd = first.config.with_file_name(super::target_tests::not_unicode());
    let preview = Preview::build(&doc_text(INCOMING, "mac"), None, None).expect("the file is previewed");
    let refused = apply::apply_in(&odd, &first.data, &preview);
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    assert!(!odd.exists(), "a file that could not be taken back is not written");
    assert_eq!(std::fs::read_to_string(first.data.join(RECORD)).unwrap(), kept, "the way back of the first transfer is as it was");
}
