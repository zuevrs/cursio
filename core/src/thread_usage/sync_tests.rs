//! Which writers wait for the disk (b38): Thread usage does, once for each record that changes what was used, and not for one that
//! changes nothing (an agent says its usage again as it was).

use super::*;
use crate::atomic_file::kit;
use crate::sessions::{Product, Usage};

#[test]
fn a_record_that_changes_what_was_used_is_on_the_disk_once_and_one_that_changes_nothing_is_not_written() {
    let dir = kit::folder("usage-sync");
    let (now, work) = (SystemTime::now(), Path::new("/work"));
    let mut prev = None;
    let before = kit::synced_here();
    let first = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(&dir, Product::Cursor, "s1", work, None, first, 0, &mut prev, now);
    assert_eq!(kit::synced_here() - before, 1, "a new session is one write");
    record_in(&dir, Product::Cursor, "s1", work, None, first, 0, &mut prev, now);
    assert_eq!(kit::synced_here() - before, 1, "what is said again as it was is no write, and no wait");
    record_in(&dir, Product::Cursor, "s1", work, None, Usage { fresh: 20, out: 2, cached: 0, ..Default::default() }, 0, &mut prev, now);
    assert_eq!(kit::synced_here() - before, 2, "more used is one more");
    record_in(&dir, Product::Cursor, "", work, None, first, 0, &mut None, now);
    assert_eq!(kit::synced_here() - before, 2, "a record of no session is none");
    let _ = std::fs::remove_dir_all(&dir);
}
