//! What Thread usage keeps on disk (`thread-usage.json`), when the file is not what a write leaves: a file that was cut half way, or
//! one of another shape, is kept beside the new one and not thrown away by the record that comes next.

use super::*;
use crate::sessions::{Product, Usage};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(dir: &Path, session: &str) {
    let usage = Usage { fresh: 10, out: 1, cached: 0 };
    record_in(dir, Product::Cursor, session, Path::new("/work"), None, usage, 0, &mut None, SystemTime::now());
}

#[test]
fn a_file_that_was_cut_half_way_or_is_of_another_shape_is_kept_beside_the_new_one() {
    for (name, unread) in [
        ("cut", "{\"records\": [{\"product\": \"cursor\", \"session\": \"s1\", \"cwd\": \"/work\", \"day\": 20000, \"at\": 1, \"usage\": {\"fresh\": 5"),
        ("shape", "{\"records\": 5, \"baselines\": \"none\"}"),
        ("text", "not json at all"),
    ] {
        let dir = folder(name);
        let file = dir.join(FILE_NAME);
        fs::write(&file, unread).unwrap();
        record(&dir, "s2");
        assert_eq!(fs::read_to_string(dir.join("thread-usage.json.bad")).unwrap_or_default(), unread, "{name}: what could not be read was thrown away");
        assert!(fs::read_to_string(&file).unwrap().contains("s2"), "{name}: the record is kept");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn what_could_not_be_read_is_kept_for_the_person_alone_and_is_on_the_disk_before_the_record_takes_its_place() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("kept-private");
    let file = dir.join(FILE_NAME);
    fs::write(&file, "not json at all").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    let before = crate::atomic_file::kit::synced_here();
    record(&dir, "s1");
    let copy = dir.join("thread-usage.json.bad");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "not json at all");
    assert_eq!(fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600, "the copy is the person's alone, whoever could read the file");
    assert_eq!(crate::atomic_file::kit::synced_here() - before, 2, "the copy and then the record are each on the disk once, in that order");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn threads_that_record_at_once_lose_none_of_what_they_record() {
    let dir = folder("threads");
    let threads: Vec<_> = (0..6)
        .map(|who| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                for round in 0..12 {
                    record(&dir, &format!("t{who}-{round}"));
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let store: Store = serde_json::from_str(&fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap();
    assert_eq!(store.records.len(), 72, "a thread's record was erased by another's save");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_read_is_not_copied_and_a_record_is_added_to_it() {
    let dir = folder("whole");
    record(&dir, "s1");
    record(&dir, "s2");
    let text = fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    assert!(text.contains("s1") && text.contains("s2"), "{text}");
    assert!(!dir.join("thread-usage.json.bad").exists());
    let _ = fs::remove_dir_all(&dir);
}
