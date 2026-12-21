//! A settings transfer and its undo when the name of the settings file is pointed at another file while they are made. The window knows the file by a name, a link may lead somewhere else a moment after the name
//! was looked at, and the file that it then leads to may say the very thing that the transfer wrote, which is all that an undo asks of a key. No test here makes a link: the test says where a name leads and from
//! which asking on (`target::told`), for a name that is not there or for the place of a file that is. Every file and folder is made for the test.
//!
//! The tests after those are of a second transfer that is refused, and of the way back of the first, which it would take the place of: the way back is the last thing that a transfer writes before its file is replaced, so the disk that fills for the new file, a way
//! back that cannot be put in place or a folder where the copy is kept leave the way back of the first as it was kept, and the one refusal that comes after it (the file is changed once more in the moment between, which a test makes happen there) puts it back (`give_back`).
//! Either way the first is still there to be used, once, and only for its own file. A disk that has no room to put it back beside the one that was kept is given the room that taking that one away makes, and the first is put back in it; where there is none even then
//! the first is lost, which the refusal says after its own words, with the one that was kept told as gone and not as staying (`Stuck`).
//!
//! The last tests are of a way back that is there and cannot be read (shut to this person, a folder where the file should be, not text): it is not a way back that is not there. A transfer is refused before it takes its place, an undo says that it cannot read it, and
//! neither takes away or puts over it or any other file of the state folder. Where there is none (no record, no state folder, a file for the folder) nothing is different.
//!
//! The tests at the very end are of the turn of the state folder, which every writer of the way back works under: a thread that is to put the way back in its place, give it back or take it away waits while another holds the turn, and does nothing to it until it
//! has it, so that a newer transfer is not made between its look at the way back and the step that follows it.

use super::apply::{self, Fault, Stuck, Undone};
use super::fixtures_tests::{Place, ReadOnly, doc_text, was_reached, when_the_way_back_is_kept};
use super::preview::Preview;
use super::target::{self, told};
use crate::testkit::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::Value;

/// What the transfer brings: two keys of the look.
const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";

/// What a second transfer brings: the same look and another size, so that its way back is not the way back of the first.
const LATER: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 125\n";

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

/// The next write on this thread lets `skip` writes go through, and is then cut: the new file keeps `kept` bytes and the disk says that it is full.
fn cut_after(skip: usize, kept: u64) {
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept, code: DISK_FULL })));
}

/// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that it is not met by whatever comes next.
fn was_met() -> bool {
    WRITE_CUT.with(std::cell::Cell::take).is_none()
}

/// A second transfer to the file of `place`, made from the file as it is now.
fn later_preview(place: &Place) -> Preview {
    Preview::build(&doc_text(LATER, "mac"), place.text().as_deref(), None).expect("the file is previewed")
}

/// What is in the state folder `data`, by name.
fn names_in(data: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(data).expect("the state folder is there").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// When the way back in the state folder `data` was last written.
fn dated(data: &Path) -> std::time::SystemTime {
    std::fs::metadata(data.join(RECORD)).and_then(|metadata| metadata.modified()).expect("the way back is dated")
}

/// In the next transfer on this thread the agent saves its own settings in the moment between the way back being kept and the file being replaced, which is what the writer looks for once more: a line of its own is added at the end of the file.
fn the_agent_saves_when_the_way_back_is_kept(config: &Path) {
    let config = config.to_path_buf();
    when_the_way_back_is_kept(move || {
        let now = std::fs::read_to_string(&config).expect("the file is there");
        std::fs::write(&config, format!("{now}{AGENT_LINE}")).expect("the agent saves its settings");
    });
}

/// What the agent adds to the file in that moment.
const AGENT_LINE: &str = "# saved by the agent in the meantime\n";

/// A second transfer to the file of `place`, made from the file as it is now, that the writer refuses in its last moment: the agent saves its own settings once the way back was kept, and `disturb` is done in the same moment (a write of this thread that a test makes
/// fail is set there when it is to meet a step that follows). What the refusal says, which is told in words whatever else was done.
fn refused_late(place: &Place, disturb: impl FnOnce() + 'static) -> String {
    let config = place.config.clone();
    when_the_way_back_is_kept(move || {
        let now = std::fs::read_to_string(&config).expect("the file is there");
        std::fs::write(&config, format!("{now}{AGENT_LINE}")).expect("the agent saves its settings");
        disturb();
    });
    let result = apply::apply_in(&place.config, &place.data, &later_preview(place));
    assert!(was_reached(), "the moment after the way back was kept was not reached, so this shows nothing: {result:?}");
    let Err(Fault::Words(said)) = result else { panic!("a refusal that comes after the way back was kept is told in words: {result:?}") };
    said
}

/// The way back of a transfer is the last thing that is written before its file is replaced (`install::rewrite_keeping_first_staged` asks for it once the new file is whole on the disk), so a disk that fills for the new file, or for the way back itself, refuses the
/// transfer with the way back of the first as it was kept: for the new file it is not so much as written to, and for the way back itself what was to take its place is cut short and taken away. The copy of the file as it was is as the first transfer made it.
#[test]
fn a_second_transfer_that_the_disk_refuses_leaves_the_way_back_of_the_first_to_be_used_once() {
    // A transfer to a file that has its copy already writes the new file first and the way back second.
    for (skip, cut, the_way_back_says) in [(0, "the new file", false), (1, "the way back", true)] {
        for kept_bytes in [0, 9] {
            let first = Place::new(Some(FIRST));
            transfer(&first.config, &first.data);
            let (kept, keys, made, copy, dated_then) = (kept_way_back(&first.data), written(&first.data), text(&first), copy_of(&first), dated(&first.data));
            let later = later_preview(&first);
            cut_after(skip, kept_bytes);
            let result = apply::apply_in(&first.config, &first.data, &later);
            assert!(was_met(), "{cut}, kept {kept_bytes}: the write was not cut, so this shows nothing: {result:?}");
            let Err(Fault::Words(said)) = result else { panic!("{cut}, kept {kept_bytes}: a write that the disk cuts is told in words: {result:?}") };
            assert!(said.contains("the disk is full"), "{cut}, kept {kept_bytes}: {said}");
            assert_eq!(said.contains("take it back"), the_way_back_says, "{cut}, kept {kept_bytes}: the way back is what the disk refuses only where the way back was what was cut: {said}");
            assert_eq!((text(&first), copy_of(&first)), (made, copy), "{cut}, kept {kept_bytes}: the file and the copy of it are as the first transfer left them");
            assert_eq!(kept_way_back(&first.data), kept, "{cut}, kept {kept_bytes}: the way back is the one of the first transfer, as it was kept");
            assert_eq!(dated(&first.data), dated_then, "{cut}, kept {kept_bytes}: and it was not put over, not even with the same bytes");
            assert_eq!(names_in(&first.data), [RECORD], "{cut}, kept {kept_bytes}: and nothing else is left in the state folder");
            // It is used once, for the file that it was kept for.
            assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }), "{cut}, kept {kept_bytes}");
            let now = text(&first);
            assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))), "{cut}, kept {kept_bytes}");
            assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "{cut}, kept {kept_bytes}: a way back is used once");
        }
    }
}

/// A way back that cannot be put in place, as it cannot be where a program holds the record that it would take the place of (the rename is refused, which a test makes happen on every system), refuses the transfer when the writer asks for it: after the new file is
/// whole and before the file is replaced. The writer takes away what it made and leaves the file as it was, and the way back is the first's; the same transfer is made once the record can be put over, and has a way back of its own.
#[test]
fn a_way_back_that_cannot_be_put_in_place_refuses_the_transfer_with_the_file_and_the_way_back_of_the_first_as_they_were() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, made, copy, dated_then) = (kept_way_back(&first.data), text(&first), copy_of(&first), dated(&first.data));
    let later = later_preview(&first);
    crate::testkit::atomic_file::kit::fail_next_rename(libc::EXDEV);
    let result = apply::apply_in(&first.config, &first.data, &later);
    let Err(Fault::Words(said)) = result else { panic!("a way back that cannot be put in place is told in words: {result:?}") };
    assert!(said.contains("cannot keep how to take it back") && said.contains("config.toml"), "{said}");
    assert_eq!((text(&first), copy_of(&first)), (made.clone(), copy), "the file and the copy of it are as the first transfer left them");
    assert_eq!((kept_way_back(&first.data), dated(&first.data), names_in(&first.data)), (kept.clone(), dated_then, vec![RECORD.to_string()]), "the way back is the first's, as it was kept, and nothing is left beside it");
    // The record can be put over now: the transfer is made, once, and the way back is its own.
    apply::apply_in(&first.config, &first.data, &later).expect("applies once the way back can be put in place");
    assert_ne!(kept_way_back(&first.data), kept, "the way back is the one of the second transfer");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    let back = text(&first);
    assert_eq!((at(&back, "theme"), at(&back, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once");
}

/// The one refusal that comes after the way back was kept: the agent saves its own settings in the moment between, the writer looks at the file once more and writes nothing, and the way back that the transfer kept is given back for the first's (`give_back`).
/// What the agent saved is as it saved it, nothing of the refused transfer is left, and the first transfer is taken back, once.
#[test]
fn a_transfer_that_is_refused_after_its_way_back_was_kept_gives_back_the_way_back_of_the_first() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, keys, copy) = (kept_way_back(&first.data), written(&first.data), copy_of(&first));
    let later = later_preview(&first);
    the_agent_saves_when_the_way_back_is_kept(&first.config);
    let result = apply::apply_in(&first.config, &first.data, &later);
    assert!(was_reached(), "the moment after the way back was kept was not reached, so this shows nothing: {result:?}");
    let Err(Fault::Words(said)) = result else { panic!("a write that is refused after its way back was kept is told in words: {result:?}") };
    assert!(said.contains("was changed by something else") && !said.contains("take it back"), "{said}");
    let saved = text(&first);
    assert!(saved.ends_with(AGENT_LINE) && saved.contains("ui_scale = 110"), "what the agent saved is in the file, and the transfer did not write over it:\n{saved}");
    assert_eq!((kept_way_back(&first.data), names_in(&first.data), copy_of(&first)), (kept, vec![RECORD.to_string()], copy), "the way back is the first's, as it was kept, and nothing of the refused transfer is left");
    // It is used once, for the file that it was kept for: the keys that the first transfer wrote are put back, and the line of the agent stays.
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))));
    assert!(now.ends_with(AGENT_LINE), "{now}");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once");
}

/// The same refusal, and the person says it again from the file as the agent left it: the transfer is made once, its way back is its own, and the way back of the first is not given back after it.
#[test]
fn a_transfer_that_is_said_again_after_a_refusal_that_came_after_its_way_back_was_kept_is_made_once() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let kept = kept_way_back(&first.data);
    the_agent_saves_when_the_way_back_is_kept(&first.config);
    let refused = apply::apply_in(&first.config, &first.data, &later_preview(&first));
    assert!(was_reached(), "the moment after the way back was kept was not reached, so this shows nothing: {refused:?}");
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    let again = later_preview(&first);
    let done = apply::apply_in(&first.config, &first.data, &again).expect("applies when it is said again");
    assert_eq!(done.rows, 1);
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(125))));
    assert_eq!((now.matches("ui_scale").count(), now.ends_with(AGENT_LINE)), (1, true), "the key is there once, and what the agent saved is kept:\n{now}");
    assert_ne!(kept_way_back(&first.data), kept, "the way back is the one of the second transfer");
    assert_eq!((written(&first.data), names_in(&first.data)), (1, vec![RECORD.to_string()]));
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    let back = text(&first);
    assert_eq!((at(&back, "theme"), at(&back, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once, and the one of the first transfer is not given back after it");
}

#[test]
fn a_refused_second_transfer_leaves_what_the_person_changed_since_the_first_and_the_first_takes_back_the_rest() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, keys) = (kept_way_back(&first.data), written(&first.data));
    // The person changes one of the values that the first transfer wrote and adds a line of their own, and then asks for the second transfer from the file as it is.
    first.edit(|now| now.replace("ui_scale = 110", "ui_scale = 130") + "# changed between the transfers\n");
    let edited = text(&first);
    let later = later_preview(&first);
    cut_after(1, 0);
    let result = apply::apply_in(&first.config, &first.data, &later);
    assert!(was_met(), "the write was not cut, so this shows nothing: {result:?}");
    assert!(matches!(result, Err(Fault::Words(_))), "{result:?}");
    assert_eq!((text(&first), kept_way_back(&first.data)), (edited, kept), "the file is as they left it, and the way back is the one of the first transfer");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys - 1, kept: 1 }));
    let now = text(&first);
    assert_eq!(at(&now, "theme"), Some(Value::String("dark".into())));
    assert_eq!(at(&now, "ui_scale"), Some(Value::Integer(130)), "the value that they changed is theirs");
    for words in ["# the first file", "# changed between the transfers", "local_note = \"first\""] {
        assert!(now.contains(words), "{words} was lost:\n{now}");
    }
}

/// The state folder is one for every settings file: a transfer to another file that is refused must leave the way back of the first file for the first file, and write neither.
#[test]
fn a_transfer_to_another_file_that_is_refused_for_its_copy_leaves_the_way_back_of_the_first_for_the_first() {
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(OTHER));
    transfer(&first.config, &first.data);
    let (kept, keys, made, dated_then) = (kept_way_back(&first.data), written(&first.data), text(&first), dated(&first.data));
    let later = later_preview(&second);
    // A folder stands where the copy of the second file is to be kept: the change is refused before its way back is kept, with no write cut at all.
    std::fs::create_dir(crate::install::backup_path(&second.config)).expect("a folder is made");
    let result = apply::apply_in(&second.config, &second.data, &later);
    let Err(Fault::Words(said)) = result else { panic!("a change that is refused is told in words: {result:?}") };
    assert!(said.contains("nothing was changed"), "{said}");
    assert_eq!((text(&first), text(&second)), (made, OTHER.to_string()), "neither file is written");
    assert_eq!((kept_way_back(&first.data), dated(&first.data)), (kept, dated_then), "the way back is the one of the first file, as it was kept, and it was not put over");
    // The second file is not the one that it is for: refused, and nothing is used up. The first file takes it back, once.
    assert_eq!(apply::undo_in(&second.config, &second.data), Err(Fault::OtherFile));
    assert_eq!(text(&second), OTHER, "the second file is not written by the way back of the first");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    assert_eq!(at(&text(&first), "theme"), Some(Value::String("dark".into())));
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once");
}

/// What stays open, and what of it is not lost: a refusal that comes after the way back was kept, and a disk that has no room in the same moment to put the way back of the first back beside the one that was kept. That one is of a transfer that was not made and goes in any
/// case, and the room that it leaves is the room that was not there: the first's is put back in it, as it was kept, and is used once, for its own file. Nothing is lost, so nothing is said of a loss: the refusal is the one that it is where nothing stops the first from being put back.
#[test]
fn a_way_back_that_finds_no_room_beside_the_one_that_was_kept_is_put_back_once_that_one_is_taken_away() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, keys, copy) = (kept_way_back(&first.data), written(&first.data), copy_of(&first));
    // What the refusal says where nothing stops the first from being put back, which is what it says here too.
    let usual = refused_late(&first, || {});
    assert_eq!(kept_way_back(&first.data), kept, "put back as it was kept, where nothing stops it");
    // The new file is the first write of a second transfer and its way back the second; the refusal that comes after them puts the way back of the first back, which is the third write, and the disk has no room for it.
    cut_after(2, 0);
    let said = refused_late(&first, || {});
    assert!(was_met(), "the write that puts the way back of the first back was not cut, so this shows nothing: {said}");
    assert_eq!(said, usual, "nothing was lost, and the refusal does not say that something was");
    assert_eq!((kept_way_back(&first.data), names_in(&first.data), copy_of(&first)), (kept, vec![RECORD.to_string()], copy), "the way back of the first is as it was kept, and nothing is left beside it: nothing of the refused transfer, no piece of the room that was made");
    assert!(text(&first).ends_with(AGENT_LINE), "the file is as the agent saved it");
    // It is used once, for the file that it was kept for.
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))));
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once");
}

/// What is lost, and said so: the same moment, and the disk has no room for the way back of the first even when the one that was kept is gone (the write that is made then is refused as well, which a test makes happen at its last step). Nothing can put the first back, and
/// the refusal says that it can no longer be undone and why, after what refused the transfer. What the refused transfer kept is taken away: it is told as gone and not as staying, since no record is left in the state folder, and no undo is of a transfer that was not made.
#[test]
fn a_way_back_that_cannot_be_put_back_even_when_the_one_that_was_kept_is_taken_away_is_lost_and_the_refusal_says_so() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let copy = copy_of(&first);
    let usual = refused_late(&first, || {});
    cut_after(2, 0);
    let said = refused_late(&first, || crate::testkit::atomic_file::kit::fail_next_rename(DISK_FULL));
    assert!(was_met(), "the write that puts the way back of the first back was not cut, so this shows nothing: {said}");
    let why = crate::io_words::why(&std::io::Error::from_raw_os_error(DISK_FULL));
    assert_eq!(said, format!("{}. {}", usual.trim_end_matches('.'), apply::lost_words(&why)), "what refused the transfer, and then that the transfer before it can no longer be undone, and why");
    assert_ne!(said, usual, "a loss is not told as no loss");
    assert!(!apply::has_undo(&first.data), "the way back of the first is lost, and none is left of the refused transfer: it is of a transfer that was not made");
    assert_eq!((names_in(&first.data), copy_of(&first)), (Vec::<String>::new(), copy), "nothing is left in the state folder, no piece of a write that was refused, and the copy of the file is as it was");
    assert!(text(&first).ends_with(AGENT_LINE), "the file is as the agent saved it");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo));
    // A transfer that is said again from the file as the agent left it is made, and its way back is its own: nothing of what was refused is in the way.
    apply::apply_in(&first.config, &first.data, &later_preview(&first)).expect("applies when it is said again");
    assert_eq!(written(&first.data), 1, "which has the one key that it wrote");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
}

#[test]
fn a_second_transfer_that_is_made_after_a_refusal_has_its_own_way_back_and_the_first_is_not_given_back() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let later = later_preview(&first);
    cut_after(1, 0);
    let refused = apply::apply_in(&first.config, &first.data, &later);
    assert!(was_met(), "the write was not cut, so this shows nothing: {refused:?}");
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    let of_the_first = kept_way_back(&first.data);
    // There is room again: the same transfer is made, and the way back that is kept is its own.
    apply::apply_in(&first.config, &first.data, &later).expect("applies");
    assert_ne!(kept_way_back(&first.data), of_the_first, "the way back is the one of the second transfer");
    assert_eq!(written(&first.data), 1, "which has the one key that it wrote");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once, and the one of the first transfer is not given back after it");
}

#[test]
fn a_second_transfer_that_changes_nothing_leaves_the_way_back_of_the_first_alone() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, keys, made) = (kept_way_back(&first.data), written(&first.data), text(&first));
    // The same file again, from the file as it is: it already says all of it.
    let again = Preview::build(&doc_text(INCOMING, "mac"), first.text().as_deref(), None).expect("the file is previewed");
    assert_eq!(apply::apply_in(&first.config, &first.data, &again), Err(Fault::Nothing));
    assert_eq!((text(&first), kept_way_back(&first.data)), (made, kept));
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }));
}

/// What the writer says of a settings file that is read only, after the name of the file.
const READ_ONLY: &str = "is read only, so nothing was changed; make it writable, then try again";

/// A transfer that the writer is going to refuse, because the file is read only, is refused before anything is written, the way back of the transfer before it included: a write of any kind is cut if it is made (the cut that is set for the first write is still
/// there when it is over), the way back is the very one that was kept, and the words are the writer's own. The person makes the file writable and brings the file in again (the sheet that refused has only Close): the transfer is made once, with a way back of its own,
/// and Apply pressed with either preview makes nothing twice.
#[test]
fn a_second_transfer_to_a_read_only_file_is_refused_before_the_way_back_of_the_first_is_touched_and_is_made_once_when_the_file_is_writable() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, made) = (kept_way_back(&first.data), text(&first));
    let later = later_preview(&first);
    let guard = ReadOnly::on(&first.config);

    // What the writer says of such a file is the end of what the transfer says.
    let writer = crate::install::rewrite_keeping_first(&first.config, |_| Ok(Some("theme = \"x\"\n".to_string()))).expect_err("the writer refuses a file that is read only");
    assert!(writer.ends_with(READ_ONLY), "{writer}");

    // A write of the new file or of the way back would meet this cut: none is made.
    cut_after(0, 0);
    let result = apply::apply_in(&first.config, &first.data, &later);
    assert!(!was_met(), "something was written, though the file was known to be refused: {result:?}");
    let Err(Fault::Words(said)) = result else { panic!("a file that is read only is told in words: {result:?}") };
    assert!(said.ends_with(READ_ONLY) && said.contains("config.toml"), "{said}");
    assert!(!said.contains("take it back"), "it is not the way back that refuses: {said}");
    assert_eq!((text(&first), kept_way_back(&first.data), names_in(&first.data)), (made.clone(), kept.clone(), vec![RECORD.to_string()]), "the file and the way back are as they were, and nothing is left beside it");

    // The same words, said again, for the same file.
    assert_eq!(apply::apply_in(&first.config, &first.data, &later), Err(Fault::Words(said)));

    // The person makes it writable and brings the file in again: a preview is made from the file as it is, and the transfer is made, once.
    guard.off();
    let retry = later_preview(&first);
    let done = apply::apply_in(&first.config, &first.data, &retry).expect("applies once the file is writable");
    assert_eq!(done.rows, 1);
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(125))));
    assert_eq!(now.matches("ui_scale").count(), 1, "the key is there once:\n{now}");
    assert!(now.contains("# the first file") && now.contains("local_note = \"first\""), "the words of the file are as they were:\n{now}");
    assert_ne!(kept_way_back(&first.data), kept, "the way back is the one of the second transfer");
    assert_eq!((written(&first.data), names_in(&first.data)), (1, vec![RECORD.to_string()]));
    // Apply pressed again, with the preview of the first try or of the second, makes nothing twice: the file is not the one that either was made from.
    for stale in [&later, &retry] {
        assert_eq!(apply::apply_in(&first.config, &first.data, stale), Err(Fault::Changed));
        assert_eq!((text(&first), written(&first.data), names_in(&first.data)), (now.clone(), 1, vec![RECORD.to_string()]));
    }

    // The way back is the second transfer's and is used once; the first transfer stands as it was made, and its way back is not given back after it.
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    let back = text(&first);
    assert_eq!((at(&back, "theme"), at(&back, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
    assert!(back.contains("# the first file") && back.contains("local_note = \"first\""), "the words of the file are as they were:\n{back}");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo), "a way back is used once");
}

/// An undo of a settings file that is read only is refused by the writer in its own words: nothing is written, and the way back is not used up, so that the same undo made once the file is writable puts the keys back, once.
#[test]
fn an_undo_that_is_refused_for_a_read_only_file_leaves_the_way_back_for_the_undo_that_is_asked_when_it_is_writable() {
    let place = Place::new(Some(FIRST));
    transfer(&place.config, &place.data);
    let (kept, keys, made) = (kept_way_back(&place.data), written(&place.data), text(&place));
    let guard = ReadOnly::on(&place.config);
    let refused = apply::undo_in(&place.config, &place.data);
    let Err(Fault::Words(said)) = refused else { panic!("a file that is read only is told in words: {refused:?}") };
    assert!(said.ends_with(READ_ONLY) && said.contains("config.toml"), "{said}");
    assert_eq!((text(&place), kept_way_back(&place.data), names_in(&place.data)), (made, kept, vec![RECORD.to_string()]), "the file and the way back are as they were");
    guard.off();
    assert_eq!(apply::undo_in(&place.config, &place.data), Ok(Undone { restored: keys, kept: 0 }));
    let now = text(&place);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("dark".into())), Some(Value::Integer(100))));
    assert!(names_in(&place.data).is_empty(), "the way back is gone once it is used");
    assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "and it is used once");
}

#[test]
fn a_way_back_is_given_back_only_while_it_is_the_one_that_the_refused_transfer_kept() {
    let place = Place::new(None);
    std::fs::create_dir_all(&place.data).unwrap();
    let record = place.data.join(RECORD);
    let (earlier, kept, newer) = ("the way back of the first transfer", "the way back of the refused one", "the way back of a transfer that was made since");
    let now = || std::fs::read_to_string(&record).ok();
    // `give_back` says what stops it, if anything does (`undo_held_tests` has the cases that a program that holds the record makes); nothing does in the first four of these.
    // The one that was kept is there: it is taken away, and the earlier one is put back.
    std::fs::write(&record, kept).unwrap();
    apply::give_back(&record, Some(earlier.as_bytes()), kept).expect("nothing stops it");
    assert_eq!(now().as_deref(), Some(earlier));
    // There was none before it: none is left.
    std::fs::write(&record, kept).unwrap();
    apply::give_back(&record, None, kept).expect("nothing stops it");
    assert_eq!(now(), None);
    // Another one is there, from a newer transfer: it is neither taken away nor put over, and no write is made for it at all (a write that is cut is not met).
    std::fs::write(&record, newer).unwrap();
    cut_after(0, 0);
    apply::give_back(&record, Some(earlier.as_bytes()), kept).expect("nothing stops it");
    apply::give_back(&record, None, kept).expect("nothing stops it");
    assert_eq!(now().as_deref(), Some(newer));
    assert!(!was_met(), "a write was made for a record that is a newer transfer's");
    // None is there (it was used, or taken away since): the earlier one is not made again.
    std::fs::remove_file(&record).unwrap();
    apply::give_back(&record, Some(earlier.as_bytes()), kept).expect("nothing stops it");
    assert_eq!(now(), None);
    // The earlier one finds no room beside the one that was kept: that one is taken away, and the earlier one is put back in the room that this makes.
    std::fs::write(&record, kept).unwrap();
    cut_after(0, 0);
    apply::give_back(&record, Some(earlier.as_bytes()), kept).expect("nothing stops it: the room is made by taking the one that was kept away");
    assert!(was_met(), "the write was not cut, so this shows nothing");
    assert_eq!(now().as_deref(), Some(earlier));
    assert_eq!(names_in(&place.data), [RECORD], "and no piece of the write that was refused is left");
    // There is no room even then (the write that is made after is refused as well): the earlier one is lost, and the cause is the one of the last write that was refused. None of the one that was kept is left.
    std::fs::write(&record, kept).unwrap();
    cut_after(0, 0);
    crate::testkit::atomic_file::kit::fail_next_rename(DISK_FULL);
    let why = crate::io_words::why(&std::io::Error::from_raw_os_error(DISK_FULL));
    assert_eq!(apply::give_back(&record, Some(earlier.as_bytes()), kept), Err(Stuck::Lost(why)));
    assert!(was_met(), "the write was not cut, so this shows nothing");
    assert_eq!((now(), names_in(&place.data)), (None, Vec::<String>::new()));
}

/// What else is in the state folder besides the way back: the importer keeps its own way back there, and a person may keep a note. None of it is the transfer's.
const THEIRS: [(&str, &str); 2] = [("import-undo.json", "{\"the importer's\": \"way back\"}"), ("notes.txt", "kept by a person\n")];

/// The files of `THEIRS`, put in the state folder `data`.
fn put_theirs(data: &Path) {
    std::fs::create_dir_all(data).expect("the state folder is made");
    for (name, words) in THEIRS {
        std::fs::write(data.join(name), words).expect("a file is put there");
    }
}

/// The state folder holds the way back and all of `THEIRS` as it was put there, and nothing else: nothing was added to it, and nothing was taken from it.
fn assert_only_theirs_and_the_record_are_in(data: &Path) {
    assert_eq!(names_in(data), ["import-undo.json", "notes.txt", RECORD], "nothing was added to the state folder, and nothing was taken from it");
    for (name, words) in THEIRS {
        assert_eq!(std::fs::read_to_string(data.join(name)).ok().as_deref(), Some(words), "{name} is as it was put there");
    }
}

/// What is to be said of a record that cannot be read: what the system says of this very read, in the words that a person is given for it. Asked while the record cannot be read, it is what an apply or an undo must say of it, and not another reason.
fn why_it_cannot_be_read(record: &Path) -> String {
    let error = std::fs::read_to_string(record).expect_err("the record cannot be read");
    crate::io_words::cannot_at("read", record, &error)
}

/// The way back in the state folder `data` as it is now, or none where there is none: for a test that must be able to say that it is gone.
#[cfg(unix)]
fn way_back_now(data: &Path) -> Option<String> {
    std::fs::read_to_string(data.join(RECORD)).ok()
}

/// The copy of the file as it was before Cursio first changed it, which a transfer keeps beside the file.
fn copy_of(place: &Place) -> Option<Vec<u8>> {
    std::fs::read(crate::install::backup_path(&place.config)).ok()
}

/// A way back that no one may read: its mode takes every right away, while the folder that holds it stays one that is written to (as when a program of the person's holds it, or a disk fails to read it). The mode is back when this is dropped. None where the
/// system reads it anyway (a super-user, a disk that has no modes), where there is no refusal to show.
#[cfg(unix)]
struct Shut(PathBuf);

#[cfg(unix)]
impl Shut {
    fn the(record: &Path) -> Option<Shut> {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(record, std::fs::Permissions::from_mode(0o000)).expect("the mode is taken away");
        let shut = Shut(record.to_path_buf());
        std::fs::File::open(record).is_err().then_some(shut)
    }
}

#[cfg(unix)]
impl Drop for Shut {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o644));
    }
}

#[cfg(unix)]
#[test]
fn a_way_back_that_cannot_be_read_is_not_replaced_by_a_transfer_that_the_disk_would_refuse() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    put_theirs(&first.data);
    let (kept, made, copy) = (kept_way_back(&first.data), text(&first), copy_of(&first));
    assert!(copy.is_some(), "the copy of the file as it was is kept");
    let record = first.data.join(RECORD);
    let Some(shut) = Shut::the(&record) else { return };
    let reason = why_it_cannot_be_read(&record);
    let later = later_preview(&first);
    // The disk would refuse the first write of the transfer, which is its new file: the way back that cannot be read is told before that, with nothing written at all.
    cut_after(0, 0);
    let result = apply::apply_in(&first.config, &first.data, &later);
    let a_write_was_made = was_met();
    drop(shut);
    assert_eq!(way_back_now(&first.data).as_deref(), Some(kept.as_str()), "the way back of the first transfer is still there, as it was kept");
    assert!(!a_write_was_made, "it was refused before anything was written: the write that the disk would have cut was never made");
    let Err(Fault::Words(said)) = result else { panic!("a way back that cannot be read is told in words: {result:?}") };
    assert!(said.ends_with(&reason), "it says why the way back could not be read, and nothing else: {said}");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!((text(&first), copy_of(&first)), (made, copy), "the file and the copy of it are as the first transfer left them");
    // Where it can be read again the same transfer is made, and its way back takes the place of the first transfer's, as the way back of a transfer does.
    apply::apply_in(&first.config, &first.data, &later).expect("applies where the way back can be read");
    assert_ne!(kept_way_back(&first.data), kept, "the way back is the one of the second transfer");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
    let now = text(&first);
    assert_eq!((at(&now, "theme"), at(&now, "ui_scale")), (Some(Value::String("nord".into())), Some(Value::Integer(110))), "the first transfer stands as it was made");
}

#[cfg(unix)]
#[test]
fn a_way_back_that_cannot_be_read_is_not_replaced_by_a_transfer_that_is_refused_for_another_reason_either() {
    // A folder stands where the copy of the second file is kept, so the transfer to it would be refused for its copy, with no write cut at all: the way back that cannot be read is told before that.
    let first = Place::new(Some(FIRST));
    let second = sharing_with(&first, Some(OTHER));
    transfer(&first.config, &first.data);
    put_theirs(&first.data);
    let (kept, keys, made) = (kept_way_back(&first.data), written(&first.data), text(&first));
    let record = first.data.join(RECORD);
    let Some(shut) = Shut::the(&record) else { return };
    let reason = why_it_cannot_be_read(&record);
    let later = later_preview(&second);
    std::fs::create_dir(crate::install::backup_path(&second.config)).expect("a folder is made");
    let result = apply::apply_in(&second.config, &second.data, &later);
    drop(shut);
    assert_eq!(way_back_now(&first.data).as_deref(), Some(kept.as_str()), "the way back of the first file is still there, as it was kept");
    let Err(Fault::Words(said)) = result else { panic!("a way back that cannot be read is told in words: {result:?}") };
    assert!(said.ends_with(&reason), "it says why the way back could not be read, and not that the copy of the file could not be written: {said}");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!((text(&first), text(&second)), (made, OTHER.to_string()), "neither file is written");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }), "it is used once, for the file that it was kept for");
}

#[cfg(unix)]
#[test]
fn an_undo_whose_way_back_cannot_be_read_says_so_and_leaves_it_for_when_it_can_be() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    put_theirs(&first.data);
    let (kept, keys, made) = (kept_way_back(&first.data), written(&first.data), text(&first));
    let record = first.data.join(RECORD);
    let Some(shut) = Shut::the(&record) else { return };
    let reason = why_it_cannot_be_read(&record);
    let result = apply::undo_in(&first.config, &first.data);
    drop(shut);
    assert_eq!(result, Err(Fault::Words(reason)), "a way back that cannot be read is told as that, and is not nothing to take back");
    assert_eq!((text(&first), kept_way_back(&first.data)), (made, kept), "neither the file nor the way back is touched");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: keys, kept: 0 }), "it is still the way back of the transfer, and it is used once");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::NothingToUndo));
}

#[test]
fn a_folder_where_the_way_back_is_kept_is_not_read_nor_replaced_and_both_the_apply_and_the_undo_say_so() {
    let first = Place::new(Some(FIRST));
    put_theirs(&first.data);
    let record = first.data.join(RECORD);
    std::fs::create_dir(&record).expect("a folder is made");
    std::fs::write(record.join("inside.txt"), "something of someone's").expect("a file is put in it");
    let reason = why_it_cannot_be_read(&record);
    let preview = Preview::build(&doc_text(INCOMING, "mac"), first.text().as_deref(), None).expect("the file is previewed");
    // A cut that waits for the first write: where a write is made at all, it is cut.
    cut_after(0, 0);
    let result = apply::apply_in(&first.config, &first.data, &preview);
    let a_write_was_made = was_met();
    assert!(!a_write_was_made, "it was refused before anything was written: the way back was not written over");
    let Err(Fault::Words(said)) = result else { panic!("a way back that cannot be read is told in words: {result:?}") };
    assert!(said.ends_with(&reason), "it says why the way back could not be read: {said}");
    assert_eq!(text(&first), FIRST, "the file is as it was");
    assert!(!crate::install::backup_path(&first.config).exists(), "no copy is left of a change that was not made");
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::Words(reason)), "a way back that cannot be read is told as that, and is not nothing to take back");
    assert_eq!(std::fs::read_to_string(record.join("inside.txt")).ok().as_deref(), Some("something of someone's"), "what is in the folder is not touched");
    assert_only_theirs_and_the_record_are_in(&first.data);
}

#[test]
fn a_way_back_that_is_not_text_is_told_by_the_undo_and_is_left_whole_by_a_transfer_that_is_refused_and_given_back_whole_by_one_that_is_refused_late() {
    let first = Place::new(Some(FIRST));
    put_theirs(&first.data);
    let record = first.data.join(RECORD);
    let bytes: &[u8] = &[0xff, 0xfe, 0xfd, b'{', 0x80];
    std::fs::write(&record, bytes).expect("a record is made");
    // An undo cannot read it as text, and says so.
    let reason = why_it_cannot_be_read(&record);
    assert_eq!(apply::undo_in(&first.config, &first.data), Err(Fault::Words(reason)), "a way back that cannot be read is told as that, and is not nothing to take back");
    assert_eq!(std::fs::read(&record).expect("it is there"), bytes, "it is left as it is");
    // A transfer reads it as the bytes that it is. A file that has no copy yet writes the new file first, the copy second and the way back third: the disk is full for the way back, and the bytes are as they were.
    let preview = Preview::build(&doc_text(INCOMING, "mac"), first.text().as_deref(), None).expect("the file is previewed");
    cut_after(2, 0);
    let refused = apply::apply_in(&first.config, &first.data, &preview);
    assert!(was_met(), "the write was not cut, so this shows nothing: {refused:?}");
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    assert_eq!(std::fs::read(&record).expect("it is there"), bytes, "the bytes are as they were");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!((text(&first), copy_of(&first)), (FIRST.to_string(), None), "the file is as it was, and no copy is left of a change that was not made");
    // The refusal after the way back was kept gives those very bytes back.
    the_agent_saves_when_the_way_back_is_kept(&first.config);
    let refused = apply::apply_in(&first.config, &first.data, &preview);
    assert!(was_reached(), "the moment after the way back was kept was not reached, so this shows nothing: {refused:?}");
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    assert_eq!(std::fs::read(&record).expect("it is there"), bytes, "the bytes are as they were");
    assert_only_theirs_and_the_record_are_in(&first.data);
    assert_eq!((text(&first), copy_of(&first)), (format!("{FIRST}{AGENT_LINE}"), None), "the file is as the agent saved it, and no copy is left of a change that was not made");
}

#[test]
fn a_way_back_that_is_not_there_is_nothing_to_take_back_and_a_transfer_is_refused_as_it_was() {
    // No state folder yet, and one that has something of its own and no way back in it.
    let place = Place::new(Some(FIRST));
    assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "no state folder");
    put_theirs(&place.data);
    assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo), "a state folder with no way back in it");
    // A first transfer that the disk refuses for its way back (the third write, after the new file and the copy of the file) leaves none, as there was none before it, and nothing else of the folder is touched.
    let preview = Preview::build(&doc_text(INCOMING, "mac"), Some(FIRST), None).expect("the file is previewed");
    cut_after(2, 0);
    let refused = apply::apply_in(&place.config, &place.data, &preview);
    assert!(was_met(), "the write was not cut, so this shows nothing: {refused:?}");
    assert!(matches!(refused, Err(Fault::Words(_))), "{refused:?}");
    assert_eq!(names_in(&place.data), ["import-undo.json", "notes.txt"], "none is left of the transfer that was refused, and the files of the folder are there");
    assert_eq!((text(&place), copy_of(&place)), (FIRST.to_string(), None), "the file is as it was, and no copy is left of a change that was not made");
    // A file where the state folder should be holds no way back either, and a transfer says that the folder cannot be made, not that a way back cannot be read.
    let odd = Place::new(Some(FIRST));
    std::fs::write(&odd.data, "a file where the folder should be").expect("a file is made");
    assert_eq!(apply::undo_in(&odd.config, &odd.data), Err(Fault::NothingToUndo), "a file holds no way back");
    let refused = apply::apply_in(&odd.config, &odd.data, &preview);
    let Err(Fault::Words(said)) = refused else { panic!("a folder that cannot be made is told in words: {refused:?}") };
    assert!(!said.contains(RECORD), "it is about the folder, not about a way back that could not be read: {said}");
    assert_eq!(std::fs::read_to_string(&odd.data).ok().as_deref(), Some("a file where the folder should be"), "the file is not taken for the folder");
    assert_eq!((text(&odd), copy_of(&odd)), (FIRST.to_string(), None), "the file is as it was, and no copy is left of a change that was not made");
}

#[test]
fn a_way_back_that_was_used_is_taken_away_only_while_it_is_the_one_that_was_read() {
    let place = Place::new(None);
    std::fs::create_dir_all(&place.data).expect("the state folder is made");
    let record = place.data.join(RECORD);
    let (used, newer) = ("the way back that the undo read", "the way back of a transfer that was made since");
    let now = || std::fs::read_to_string(&record).ok();
    // Mended to the new fact: `use_up` says whether anything stops it (`undo_held_tests` has the cases that something does), and nothing does in the first three.
    // The one that was read is there: it is taken away.
    std::fs::write(&record, used).unwrap();
    apply::use_up(&record, used).expect("nothing stops it");
    assert_eq!(now(), None);
    // Another is there, from a newer transfer (to this file or to another one that shares the folder): it stays.
    std::fs::write(&record, newer).unwrap();
    apply::use_up(&record, used).expect("nothing is wrong with a record of a newer transfer");
    assert_eq!(now().as_deref(), Some(newer));
    // None is there (it was used, or taken away since): nothing is made of it.
    std::fs::remove_file(&record).unwrap();
    apply::use_up(&record, used).expect("nothing is wrong with a record that is not there");
    assert_eq!(now(), None);
    // A folder is there where the record was: it and what is in it are left, and what the system says of reading it is said.
    std::fs::create_dir(&record).unwrap();
    std::fs::write(record.join("inside.txt"), "something of someone's").unwrap();
    let why = crate::io_words::why_at(&record, &std::fs::read(&record).expect_err("a folder is not read"));
    assert_eq!(apply::use_up(&record, used), Err(why));
    assert_eq!(std::fs::read_to_string(record.join("inside.txt")).ok().as_deref(), Some("something of someone's"));
}

/// A thread that does `work` and then says so on the channel that this gives back. It has begun to run when this returns, so the wait of a test for it is counted from there, and a thread that is slow to start on a busy machine does not make the
/// wait look short.
fn running<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> (std::thread::JoinHandle<T>, std::sync::mpsc::Receiver<()>) {
    let (told, heard) = std::sync::mpsc::channel();
    let (ready, going) = std::sync::mpsc::channel();
    let one = std::thread::spawn(move || {
        ready.send(()).expect("the test is waiting for it");
        let done = work();
        let _ = told.send(());
        done
    });
    going.recv().expect("the thread began");
    (one, heard)
}

/// How long a test waits to see that a thread that has to wait for the turn of the state folder has done nothing: it does nothing for as long as another holds the turn, so no wait ends it, and this only has to be long enough for one that does not
/// wait to have been seen doing it.
const NOTHING_DONE_IN: Duration = Duration::from_millis(300);

/// How long a test waits, once it has let go of the turn, for the thread that waited for it to be done. What that thread does then is files read and written, which a slow disk takes seconds for, so this is long: it is only the time that a test whose
/// thread is never done takes to fail.
const DONE_IN: Duration = Duration::from_secs(20);

#[test]
fn an_undo_takes_the_way_back_it_used_away_only_when_the_turn_of_the_state_folder_is_its_own() {
    let place = Place::new(None);
    std::fs::create_dir_all(&place.data).expect("the state folder is made");
    let record = place.data.join(RECORD);
    let used = "the way back that the undo read";
    std::fs::write(&record, used).expect("a way back is kept");
    // Another thread is in its turn on the state folder: between a look at the way back and the step that follows it.
    let turn = crate::install::hold(&record);
    let (one, heard) = running({
        let record = record.clone();
        move || apply::use_up(&record, used)
    });
    assert!(heard.recv_timeout(NOTHING_DONE_IN).is_err(), "the undo took the way back away while another thread held the turn");
    assert_eq!(std::fs::read_to_string(&record).ok().as_deref(), Some(used), "the way back is as it was");
    drop(turn);
    heard.recv_timeout(crate::testkit::slack_for(DONE_IN)).expect("the turn was not given to the undo when the thread that had it let go");
    one.join().expect("the undo ends").expect("nothing stops it from taking the way back away");
    assert!(!record.exists(), "it takes the way back that it used away once the turn is its own");
}

#[test]
fn a_refused_transfer_takes_its_own_way_back_away_only_when_the_turn_of_the_state_folder_is_its_own() {
    let place = Place::new(None);
    std::fs::create_dir_all(&place.data).expect("the state folder is made");
    let record = place.data.join(RECORD);
    let kept = "the way back of the refused one";
    std::fs::write(&record, kept).expect("a way back is kept");
    // There was none before it, so what it does is to take its own away: one step, which a thread that does not wait for the turn is seen to have made in the time that is waited.
    let turn = crate::install::hold(&record);
    let (one, heard) = running({
        let record = record.clone();
        move || apply::give_back(&record, None, kept)
    });
    assert!(heard.recv_timeout(NOTHING_DONE_IN).is_err(), "the refused transfer took its way back away while another thread held the turn");
    assert_eq!(std::fs::read_to_string(&record).ok().as_deref(), Some(kept), "the way back is as it was");
    drop(turn);
    heard.recv_timeout(crate::testkit::slack_for(DONE_IN)).expect("the turn was not given to the refused transfer when the thread that had it let go");
    one.join().expect("the refused transfer ends").expect("nothing stops it from taking its way back away");
    assert!(!record.exists(), "it takes its way back away once the turn is its own");
}

#[test]
fn a_transfer_waits_for_the_turn_of_the_state_folder_before_it_reads_the_way_back_and_holds_no_other_turn_meanwhile() {
    let first = Place::new(Some(FIRST));
    transfer(&first.config, &first.data);
    let (kept, made) = (kept_way_back(&first.data), text(&first));
    let later = later_preview(&first);
    let turn = crate::install::hold(&first.data.join(RECORD));
    let (one, heard) = running({
        let (config, data) = (first.config.clone(), first.data.clone());
        move || apply::apply_in(&config, &data, &later)
    });
    assert!(heard.recv_timeout(NOTHING_DONE_IN).is_err(), "the transfer was made while another thread held the turn");
    assert_eq!((kept_way_back(&first.data), text(&first)), (kept.clone(), made), "nothing is kept and nothing is written");
    assert!(!crate::install::hold_for(&first.config, Duration::ZERO, |_| {}).gave_up(), "the turn of the settings file is not held while it waits: the turn of the state folder is asked for first");
    drop(turn);
    heard.recv_timeout(crate::testkit::slack_for(DONE_IN)).expect("the turn was not given to the transfer when the thread that had it let go");
    one.join().expect("the transfer ends").expect("applies");
    assert_ne!(kept_way_back(&first.data), kept, "the way back is the one of this transfer once the turn is its own");
    assert_eq!(apply::undo_in(&first.config, &first.data), Ok(Undone { restored: 1, kept: 0 }));
}
