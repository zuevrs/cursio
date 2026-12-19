//! The engine that changes a person's own files (the `config.toml` of Cursio above all) against a disk that fills up while it writes. `disk_failure_tests` cut the write with the size limit of a Unix process, and a
//! Windows has none, so here the cut is made by the writer's own seam (`kit::WRITE_CUT`: the new file keeps a few of its bytes and the write fails with the system's error of a full disk) and is the same on
//! every system. The ask of each is the one of `disk_failure_tests`: what the person has is whole afterwards (bytes compared), nothing is left beside it, the line says that nothing was changed, and the change
//! that comes after the failure is made whole.

use super::*;
use crate::atomic_file::kit::{self, DISK_FULL, WRITE_CUT, WriteCut};
use crate::config_edit::{Change, Setting, save_in};
use crate::testkit::scratch::names_in;

/// A settings file as a person keeps it: their own comment, a table of a newer Cursio that this one does not know, and letters that are not ASCII.
const MINE: &str = "# my own settings\ntheme = \"dark\"\nglass_amount = 1 # my glass\n\n# a table of a newer Cursio\n[future]\nkey = \"тест\"\n";

const OLD_JSON: &str = "{\n  \"model\": \"opus\",\n  \"theirs\": [1, 2, 3]\n}\n";

fn glass(amount: i64) -> [Change; 1] {
    [Change::Set { table: "", key: "glass_amount", value: Setting::Int(amount) }]
}

/// The next write on this thread lets `skip` writes go through, and is then cut: the new file keeps `kept` bytes and the disk says that it is full.
fn cut_after(skip: usize, kept: u64) {
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept, code: DISK_FULL })));
}

/// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that it is not met by whatever comes next.
fn was_met() -> bool {
    WRITE_CUT.with(std::cell::Cell::take).is_none()
}

fn full_words(path: &Path) -> String {
    format!("cannot write {}: the disk is full; nothing was changed", path.display())
}

#[test]
fn a_disk_that_fills_while_the_settings_are_written_leaves_the_file_whole_with_nothing_beside_it_and_the_save_after_it_is_whole() {
    let dir = kit::folder("cut-settings");
    let path = dir.join("config.toml");
    std::fs::write(&path, MINE).unwrap();
    // None of the new file gets to the disk, a little of it, and all of it but a byte.
    for kept in [0, 9, MINE.len() as u64 - 1] {
        cut_after(0, kept);
        let said = save_in(&path, &glass(2)).expect_err("the disk was full");
        assert!(was_met(), "kept {kept}: the write was not cut, so this shows nothing: {said}");
        assert_eq!(said, full_words(&path), "kept {kept}");
        assert_eq!(std::fs::read(&path).unwrap(), MINE.as_bytes(), "kept {kept}: the settings are whole");
        assert_eq!(names_in(&dir), ["config.toml"], "kept {kept}: no new file and no copy is left");
    }
    // There is room again: the change is made whole, and the copy is what the person had.
    let wrote = save_in(&path, &glass(2)).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), MINE.replace("glass_amount = 1", "glass_amount = 2"));
    assert_eq!(std::fs::read(backup_path(&path)).unwrap(), MINE.as_bytes(), "the copy is the file as it was");
    assert_eq!(names_in(&dir), ["config.toml", "config.toml.cursio-backup"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_disk_that_fills_while_the_copy_is_made_stops_the_change_and_leaves_the_settings_and_an_older_copy_whole() {
    let dir = kit::folder("cut-copy");
    let path = dir.join("config.toml");
    std::fs::write(&path, MINE).unwrap();
    // The new file is on the disk (the first write goes through) and the copy of the file as it was is cut: the change is not made, and no copy of it is left.
    cut_after(1, 4);
    let said = save_in(&path, &glass(2)).expect_err("the disk was full");
    assert!(was_met(), "the copy was not cut, so this shows nothing: {said}");
    assert_eq!(said, full_words(&path));
    assert_eq!(std::fs::read(&path).unwrap(), MINE.as_bytes(), "the settings are whole and are not the new file");
    assert_eq!(names_in(&dir), ["config.toml"], "neither the new file nor a piece of the copy is left");

    // A copy that an earlier change made is the last whole copy that the person has: a write that is cut leaves it as it was. The write that is cut here is the second one, which puts that copy under
    // a second name before the copy of the file is made over it (`a_disk_that_fills_while_the_copy_is_made_over_an_older_copy...` cuts the one after it).
    let json = dir.join("settings.json");
    std::fs::write(&json, OLD_JSON).unwrap();
    std::fs::write(backup_path(&json), "an older copy").unwrap();
    cut_after(1, 4);
    let said = rewrite(&json, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).expect_err("the disk was full");
    assert!(was_met(), "the copy was not cut, so this shows nothing: {said}");
    assert_eq!(said, full_words(&json));
    assert_eq!(std::fs::read_to_string(&json).unwrap(), OLD_JSON, "the settings are whole");
    assert_eq!(std::fs::read_to_string(backup_path(&json)).unwrap(), "an older copy", "the older copy is not lost to a copy that was cut");
    assert_eq!(names_in(&dir), ["config.toml", "settings.json", "settings.json.cursio-backup"]);

    // Room again: both are made whole.
    rewrite(&json, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).unwrap();
    assert_eq!(std::fs::read_to_string(&json).unwrap(), "{\"model\": \"sonnet\"}\n");
    assert_eq!(std::fs::read_to_string(backup_path(&json)).unwrap(), OLD_JSON, "the copy is what the person had, and the older one is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_disk_that_fills_while_the_copy_is_made_over_an_older_copy_leaves_both_whole_and_nothing_beside_them() {
    let dir = kit::folder("cut-copy-over-older");
    let json = dir.join("settings.json");
    std::fs::write(&json, OLD_JSON).unwrap();
    std::fs::write(backup_path(&json), "an older copy").unwrap();
    // The new file is on the disk (the first write) and the older copy is under its second name (the second): the copy of the file as it was is the third, and it is cut. The change is not made, the older
    // copy is where it was, and the one that was set aside is taken away again: nothing is left of a change that was not made.
    cut_after(2, 4);
    let said = rewrite(&json, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).expect_err("the disk was full");
    assert!(was_met(), "the copy was not cut, so this shows nothing: {said}");
    assert_eq!(said, full_words(&json));
    assert_eq!(std::fs::read_to_string(&json).unwrap(), OLD_JSON, "the settings are whole");
    assert_eq!(std::fs::read_to_string(backup_path(&json)).unwrap(), "an older copy", "the older copy is not lost to a copy that was cut");
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup"], "neither the older copy under its second name nor a piece of the cut copy is left");

    // Room again: the change is made once, and the copy is what the person had.
    rewrite(&json, |_| Ok(Some("{\"model\": \"sonnet\"}\n".to_string()))).unwrap();
    assert_eq!(std::fs::read_to_string(&json).unwrap(), "{\"model\": \"sonnet\"}\n");
    assert_eq!(std::fs::read_to_string(backup_path(&json)).unwrap(), OLD_JSON);
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_that_is_not_there_is_made_whole_or_not_at_all_when_the_disk_fills() {
    let dir = kit::folder("cut-first-config");
    let path = dir.join("not").join("yet").join("config.toml");
    cut_after(0, 20);
    let said = save_in(&path, &glass(2)).expect_err("the disk was full");
    assert!(was_met(), "the write was not cut, so this shows nothing: {said}");
    assert!(!path.exists(), "a config that is begun is the next start's config, with a piece of the template in it: {said}");
    assert!(names_in(path.parent().unwrap()).is_empty(), "nothing is left beside where it is to be: {:?}", names_in(path.parent().unwrap()));
    // And when there is room, the file is the template with the change in it, made at once.
    let wrote = save_in(&path, &glass(2)).unwrap();
    assert!(matches!(wrote, Wrote::Changed { .. }), "{wrote:?}");
    let now = std::fs::read_to_string(&path).unwrap();
    assert!(now.contains("glass_amount = 2"), "{now}");
    assert_eq!(names_in(path.parent().unwrap()), ["config.toml"], "a file that was not there has nothing to keep a copy of");
    let _ = std::fs::remove_dir_all(&dir);
}
