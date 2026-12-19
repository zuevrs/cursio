//! A settings transfer and its undo when the name of the settings file is pointed at another file while they are made. The window knows the file by a name, a link may lead somewhere else a moment after the name
//! was looked at, and the file that it then leads to may say the very thing that the transfer wrote, which is all that an undo asks of a key. No test here makes a link: the test says where a name leads and from
//! which asking on (`target::told`), for a name that is not there or for the place of a file that is. Every file and folder is made for the test.

use super::apply::{self, Fault, Undone};
use super::fixtures_tests::{Place, doc_text};
use super::preview::Preview;
use super::target::{self, told};
use std::path::{Path, PathBuf};
use toml::Value;

/// What the transfer brings: two keys of the look.
const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";

/// A file that the transfer changes, with words of its own that an undo must leave.
const FIRST: &str = "# the first file\ntheme = \"dark\"\nui_scale = 100\nlocal_note = \"first\"\n";

/// A file that already says what the transfer writes, though no transfer was made to it: what a name that led to it by mistake would give the old values of the first file.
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

/// The place of the settings file of `place`, as the system names it: what a name that leads to the file is told to lead to.
fn real(place: &Place) -> PathBuf {
    crate::os_fs::canonical(&place.config).expect("the file is there")
}

/// A name for the settings file of `place` that is not there, as a link to it would be: a test says where it leads.
fn name_for(place: &Place) -> PathBuf {
    place.config.parent().unwrap().parent().unwrap().join("by-name").join("config.toml")
}

/// The transfer is made to the file at `config`.
fn transfer(config: &Path, data: &Path) {
    let now = std::fs::read_to_string(config).ok();
    let preview = Preview::build(&doc_text(INCOMING, "mac"), now.as_deref(), None).expect("the file is previewed");
    apply::apply_in(config, data, &preview).expect("applies");
}

/// The way back as it is kept in the state folder `data`.
fn kept_way_back(data: &Path) -> String {
    std::fs::read_to_string(data.join(RECORD)).expect("a way back is kept")
}

/// How many keys the way back that is kept says it will put back.
fn written(data: &Path) -> usize {
    let record: serde_json::Value = serde_json::from_str(&kept_way_back(data)).unwrap();
    record["items"].as_array().expect("a list of keys").len()
}

/// Whether nothing was made at `name`, neither a file nor the folder that would hold it.
fn is_not_made(name: &Path) -> bool {
    !name.exists() && !name.parent().unwrap().exists()
}

#[test]
fn a_name_that_is_pointed_at_another_file_after_it_was_looked_at_writes_nothing_and_uses_nothing_up() {
    for (label, sibling) in [("a file that says what the transfer wrote", SAYS_THE_SAME), ("a file with other values", OTHER)] {
        let first = Place::new(Some(FIRST));
        let second = sharing_with(&first, Some(sibling));
        transfer(&first.config, &first.data);
        let (name, kept, keys) = (name_for(&first), kept_way_back(&first.data), written(&first.data));
        let (made, theirs) = (text(&first), text(&second));
        // Led to the second file from the first look, which is what a name pointed there before the look has always been refused for.
        told::leads(&name, &[&real(&second)]);
        assert_eq!(apply::undo_in(&name, &first.data), Err(Fault::OtherFile), "{label}: at the first look");
        // Led to the first file at the first look, and to the second after that.
        told::leads(&name, &[&real(&first), &real(&second)]);
        assert_eq!(apply::undo_in(&name, &first.data), Err(Fault::OtherFile), "{label}: at the last look");
        assert_eq!(text(&second), theirs, "{label}: nothing of the first file is written into the one that the name leads to by then");
        assert_eq!(text(&first), made, "{label}: and the first is not written either, since the name no longer leads to it");
        assert_eq!(kept_way_back(&first.data), kept, "{label}: the way back is as it was, for the file that it is for");
        // The name leads to the first file again: it takes the transfer back, and the second has what it had.
        told::leads(&name, &[&real(&first)]);
        assert_eq!(apply::undo_in(&name, &first.data), Ok(Undone { restored: keys, kept: 0 }), "{label}");
        assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())), "{label}");
        assert_eq!(text(&second), theirs, "{label}");
    }
}

#[test]
fn a_place_that_is_pointed_elsewhere_after_it_was_checked_is_not_written_either() {
    // The place that was checked is a path too: a file that was put over by a link since leads to another file, and a writer that is given the place follows it. The place leads to the first file at the check and
    // to the second after that, which the last look meets.
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(SAYS_THE_SAME));
    transfer(&first.config, &first.data);
    let (place, kept, keys) = (real(&first), kept_way_back(&first.data), written(&first.data));
    let (made, theirs) = (text(&first), text(&second));
    told::leads(&place, &[&place, &real(&second)]);
    assert_eq!(apply::undo_in(&place, &first.data), Err(Fault::OtherFile));
    assert_eq!((text(&first), text(&second), kept_way_back(&first.data)), (made, theirs.clone(), kept), "neither file is written and the way back is as it was");
    told::leads(&place, &[&place]);
    assert_eq!(apply::undo_in(&place, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    assert_eq!(text(&second), theirs);
}

#[test]
fn two_refused_attempts_with_an_edit_between_them_cost_neither_file_anything_and_the_next_one_keeps_the_edit() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(SAYS_THE_SAME));
    transfer(&first.config, &first.data);
    let (name, kept, keys) = (name_for(&first), kept_way_back(&first.data), written(&first.data));
    let theirs = text(&second);
    let made = text(&first);
    told::leads(&name, &[&real(&first), &real(&second)]);
    assert_eq!(apply::undo_in(&name, &first.data), Err(Fault::OtherFile));
    assert_eq!((text(&first), text(&second), kept_way_back(&first.data)), (made, theirs.clone(), kept.clone()), "the first refusal costs nothing");
    // The person changes the first file before they try again: one of the values that the transfer wrote, and a line of their own.
    first.edit(|now| now.replace("ui_scale = 110", "ui_scale = 125") + "# changed between the attempts\n");
    let edited = text(&first);
    told::leads(&name, &[&real(&first), &real(&second)]);
    assert_eq!(apply::undo_in(&name, &first.data), Err(Fault::OtherFile));
    assert_eq!((text(&first), text(&second), kept_way_back(&first.data)), (edited, theirs.clone(), kept), "the second costs nothing either, and what they changed is still there");
    // The name leads to the first file now: the value that they changed is theirs and stays, the other is put back, and so are their words.
    told::leads(&name, &[&real(&first)]);
    assert_eq!(apply::undo_in(&name, &first.data), Ok(Undone { restored: keys - 1, kept: 1 }));
    let now = text(&first);
    assert_eq!(at(&now, "theme"), Some(Value::String("dark".into())));
    assert_eq!(at(&now, "ui_scale"), Some(Value::Integer(125)));
    for words in ["# the first file", "# changed between the attempts", "local_note = \"first\""] {
        assert!(now.contains(words), "{words} was lost:\n{now}");
    }
    assert_eq!(text(&second), theirs);
}

#[test]
fn an_undo_is_written_at_the_place_the_name_led_to_and_not_at_the_name() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (name, keys) = (name_for(&first), written(&first.data));
    told::leads(&name, &[&real(&first)]);
    assert_eq!(apply::undo_in(&name, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    assert!(is_not_made(&name), "nothing is made at the name");
}

#[test]
fn a_transfer_is_written_at_the_place_the_name_led_to_and_its_way_back_names_that_place() {
    let first = Place::new(Some(FIRST));
    let preview = Preview::build(&doc_text(INCOMING, "mac"), Some(FIRST), None).expect("the file is previewed");
    let name = name_for(&first);
    told::leads(&name, &[&real(&first)]);
    apply::apply_in(&name, &first.data, &preview).expect("applies");
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("nord".into())));
    assert!(is_not_made(&name), "nothing is made at the name");
    let record: serde_json::Value = serde_json::from_str(&kept_way_back(&first.data)).unwrap();
    assert_eq!(record["target"].as_str(), target::identity(&first.config).as_deref(), "the way back names the file that was written");
    // The file that was written takes it back, by its own name.
    assert!(apply::undo_in(&first.config, &first.data).is_ok());
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
}

#[test]
fn a_transfer_whose_name_is_pointed_at_another_file_before_it_is_written_writes_neither_file_and_leaves_the_way_back_before_it() {
    let first = Place::new(Some(FIRST));
    // The second file has the very text that the preview is made from, so that nothing in the preview can tell it from the first.
    let second = sharing_with(&first, Some(FIRST));
    // A transfer that was made to a third file before: its way back is in the folder that the three share.
    let earlier = sharing_with(&first, Some(OTHER));
    transfer(&earlier.config, &earlier.data);
    let kept = kept_way_back(&first.data);
    let preview = Preview::build(&doc_text(INCOMING, "mac"), Some(FIRST), None).expect("the file is previewed");
    let name = name_for(&first);
    told::leads(&name, &[&real(&first), &real(&second)]);
    assert_eq!(apply::apply_in(&name, &first.data, &preview), Err(Fault::Changed));
    assert_eq!((text(&first), text(&second)), (FIRST.to_string(), FIRST.to_string()), "neither file is written");
    assert_eq!(kept_way_back(&first.data), kept, "the way back of the transfer before it is as it was");
    for place in [&first, &second] {
        assert!(!crate::install::backup_path(&place.config).exists(), "no copy is left of a change that was not made");
    }
    // The name leads to the first file: the transfer is made there, and the second file is as it was.
    told::leads(&name, &[&real(&first)]);
    apply::apply_in(&name, &first.data, &preview).expect("applies");
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("nord".into())));
    assert_eq!(text(&second), FIRST);
}

#[test]
fn a_transfer_to_a_place_that_is_pointed_elsewhere_after_it_was_checked_writes_neither_file_and_names_neither() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(FIRST));
    let earlier = sharing_with(&first, Some(OTHER));
    transfer(&earlier.config, &earlier.data);
    let kept = kept_way_back(&first.data);
    let preview = Preview::build(&doc_text(INCOMING, "mac"), Some(FIRST), None).expect("the file is previewed");
    // The place leads to the first file when it is checked, and to the second, which has the same text, after that.
    let place = real(&first);
    told::leads(&place, &[&place, &real(&second)]);
    assert_eq!(apply::apply_in(&place, &first.data, &preview), Err(Fault::Changed));
    assert_eq!((text(&first), text(&second)), (FIRST.to_string(), FIRST.to_string()), "neither file is written");
    assert_eq!(kept_way_back(&first.data), kept, "and no way back is kept in the place of the one before it");
    told::leads(&place, &[&place]);
    apply::apply_in(&place, &first.data, &preview).expect("applies");
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("nord".into())));
    assert_eq!(text(&second), FIRST);
}

#[test]
fn a_record_of_an_earlier_cursio_gets_the_same_last_look_and_is_used_where_it_always_was() {
    let first = Place::new(Some(SAYS_THE_SAME));
    let second = sharing_with(&first, Some(SAYS_THE_SAME));
    // What an earlier Cursio kept: the whole path of the file that it changed, and no place.
    std::fs::create_dir_all(&first.data).unwrap();
    let record = serde_json::json!({ "version": 1, "config": real(&first).to_str().unwrap(), "after": "0", "items": [{ "table": "", "key": "theme", "before": "dark", "after": "nord" }] });
    let kept = record.to_string();
    std::fs::write(first.data.join(RECORD), &kept).unwrap();
    let name = name_for(&first);
    let (one, other) = (text(&first), text(&second));
    told::leads(&name, &[&real(&first), &real(&second)]);
    assert_eq!(apply::undo_in(&name, &first.data), Err(Fault::OtherFile));
    assert_eq!((text(&first), text(&second)), (one, other.clone()), "neither file is written");
    assert_eq!(kept_way_back(&first.data), kept, "and the record is as it was");
    // Where the name leads to the file that the record names, it is used as it always was.
    told::leads(&name, &[&real(&first)]);
    assert_eq!(apply::undo_in(&name, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    assert_eq!(text(&second), other);
}

#[test]
fn the_file_takes_it_back_after_regular_writes_put_a_new_file_over_it() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let keys = written(&first.data);
    // Each write of the settings page puts a new file in place of the old one, so that after a few the file on the disk is not the one that the transfer wrote, and its place is the same.
    for note in ["one", "two", "three"] {
        crate::install::rewrite(&first.config, |now| Ok(Some(format!("{}# regular write {note}\n", now.unwrap_or_default())))).expect("a regular write");
    }
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    let now = text(&first);
    assert_eq!(at(&now, "theme"), Some(Value::String("dark".into())));
    assert!(now.contains("# regular write one") && now.contains("# regular write three"), "{now}");
}

#[test]
fn a_name_that_was_told_leads_in_turn_and_the_last_place_stays() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(FIRST));
    let name = name_for(&first);
    told::leads(&name, &[&real(&first), &real(&second)]);
    let (one, other) = (target::identity(&first.config), target::identity(&second.config));
    assert_ne!(one, other, "two files are two places");
    assert_eq!(target::identity(&name), one, "the first time that it is asked, it leads to the first");
    assert_eq!(target::identity(&name), other);
    assert_eq!(target::identity(&name), other, "and so it stays");
    assert_eq!(target::identity(&second.config), other, "a name that was not told is the system's");
}

#[test]
fn the_last_look_finds_the_place_it_was_given_and_no_other_and_none_where_none_can_be_told() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(FIRST));
    let place = target::identity(&first.config).expect("a place");
    assert!(target::still_reaches(&first.config, &place));
    assert!(!target::still_reaches(&second.config, &place), "a file with the same text is another place");
    let odd = first.config.with_file_name(super::target_tests::not_unicode());
    assert!(!target::still_reaches(&odd, &place), "a name that has no place leads to none");
}
