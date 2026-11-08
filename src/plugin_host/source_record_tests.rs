//! The record that Cursio itself writes for each plugin it installed (`plugins/<id>/source.json`): one that cannot be read is read as
//! none, and the write that comes next would take it away with whatever it held, so it is kept as `source.json.bad` first (b46); and
//! it is written whole or not at all through a link at its path, as every other file of Cursio's own is (b53). Every file is in a
//! folder of the test's own.

use super::*;
use crate::atomic_file::kit;

fn record(rev: &str) -> PluginSource {
    PluginSource { url: "https://example.com/notes.git".to_string(), rev: rev.to_string(), installed_at: 1_760_000_000, ..PluginSource::default() }
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The data folder of the test, with `text` as the record of the plugin `notes`.
fn data_with_record(name: &str, text: &str) -> (PathBuf, PathBuf) {
    let dir = kit::folder(name);
    let path = source_record_path(&dir, "notes");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn a_record_that_was_cut_is_kept_as_source_json_bad_when_the_next_write_replaces_it() {
    let cut = "{\"url\": \"https://example.com/notes.git\", \"rev\": \"abc12";
    let (dir, path) = data_with_record("source-cut", cut);
    assert!(read_source_record(&dir, "notes").is_none(), "a record that was cut was read as data");
    write_source_record(&dir, "notes", &record("1111111")).unwrap();
    let bad = path.with_extension("json.bad");
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), cut, "what was cut is not kept as it was");
    assert_eq!(read_source_record(&dir, "notes").unwrap().rev, "1111111");
    // A second one that cannot be read replaces the copy: there is never a pile.
    std::fs::write(&path, "[1, 2").unwrap();
    write_source_record(&dir, "notes", &record("2222222")).unwrap();
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), "[1, 2");
    assert_eq!(entries(path.parent().unwrap()), ["source.json", "source.json.bad"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_record_with_nothing_in_it_or_one_that_reads_leaves_no_copy() {
    for (name, text) in [("empty", ""), ("blank", " \n"), ("whole", "{\"url\": \"https://example.com/notes.git\", \"rev\": \"abc1234\"}")] {
        let (dir, path) = data_with_record(&format!("source-{name}"), text);
        write_source_record(&dir, "notes", &record("1111111")).unwrap();
        assert_eq!(entries(path.parent().unwrap()), ["source.json"], "{name}: a copy was made of a record that held nothing lost");
        assert_eq!(read_source_record(&dir, "notes").unwrap().rev, "1111111", "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(unix)]
#[test]
fn a_link_at_the_record_stays_a_link_and_the_file_it_points_at_has_the_record() {
    let dir = kit::folder("source-links");
    let path = source_record_path(&dir, "notes");
    let old = serde_json::to_vec(&record("1111111")).unwrap();
    kit::links_stay_links(&path, &old, || {
        let _ = write_source_record(&dir, "notes", &record("2222222"));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_record_is_on_the_disk_once_for_each_write_and_once_more_when_a_copy_is_kept_first() {
    let (dir, _) = data_with_record("source-sync", "{\"url\": ");
    let before = kit::synced_here();
    write_source_record(&dir, "notes", &record("1111111")).unwrap();
    assert_eq!(kit::synced_here() - before, 2, "the copy and then the record");
    write_source_record(&dir, "notes", &record("2222222")).unwrap();
    assert_eq!(kit::synced_here() - before, 3, "the record that is read has no copy");
    let _ = std::fs::remove_dir_all(&dir);
}
