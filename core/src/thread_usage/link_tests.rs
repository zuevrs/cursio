//! The file that Thread usage is kept in, when the person keeps their dotfiles in a repository and the file is a link into it: it is a
//! link after a record is added, and the file that it points at has the record.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use crate::sessions::{Product, Usage};

#[cfg(unix)]
fn record(dir: &Path, session: &str) {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(dir, Product::Cursor, session, Path::new("/work"), None, usage, 0, &mut None, SystemTime::now());
}

#[cfg(unix)]
#[test]
fn a_link_at_the_thread_usage_file_stays_a_link_and_the_file_it_points_at_has_the_record() {
    let dir = kit::folder("usage-links");
    let before = serde_json::to_vec(&Store::default()).unwrap();
    let mut times = 0;
    kit::links_stay_links(&store_path(&dir), &before, || {
        times += 1;
        record(&dir, &format!("s{times}"));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn what_was_recorded_through_a_link_is_read_back_and_the_next_record_adds_to_it() {
    let dir = kit::folder("usage-links-read");
    let theirs = dir.join("dotfiles").join("usage.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    crate::os_fs::symlink(&theirs, store_path(&dir)).unwrap();
    record(&dir, "first");
    record(&dir, "second");
    let text = fs::read_to_string(&theirs).unwrap();
    assert!(text.contains("first") && text.contains("second"), "{text}");
    assert_eq!(fs::read_link(store_path(&dir)).unwrap(), theirs);
    assert!(!dir.join("thread-usage.json.bad").exists(), "a file that was read is not copied");
    let _ = std::fs::remove_dir_all(&dir);
}
