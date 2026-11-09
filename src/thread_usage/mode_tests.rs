//! What was used by each Thread is kept for the person alone.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
#[test]
fn the_usage_of_the_threads_is_kept_for_the_person_alone() {
    let dir = crate::atomic_file::kit::folder("usage-mode");
    save_in(&dir, &Store::default());
    assert_eq!(std::fs::metadata(store_path(&dir)).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
