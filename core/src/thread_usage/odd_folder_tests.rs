//! A record of Thread usage in a folder whose name is not text (half of a letter in a Windows name, a byte that no letter begins with in a Unix one). `serde` writes no path that is not
//! UTF-8, so the store that held such a record could not be made into text, and `save_in` gave up in silence: what that Thread used was never in the file, and the Used block never told of it.
//! The folder is written in its lossy form, as the folder of a pane is in the layout (`workspace::settings`).

use super::*;
use crate::sessions::{Product, Usage};

/// A folder with a name that is no text: on Windows a surrogate that has no other half, on a Unix a byte that no letter begins with.
#[cfg(windows)]
fn odd_folder() -> PathBuf {
    use std::os::windows::ffi::OsStringExt as _;
    PathBuf::from("C:\\work").join(std::ffi::OsString::from_wide(&[0x0065, 0xD800, 0x0066]))
}

#[cfg(unix)]
fn odd_folder() -> PathBuf {
    use std::os::unix::ffi::OsStringExt as _;
    PathBuf::from("/work").join(std::ffi::OsString::from_vec(b"e\xFFf".to_vec()))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-odd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(dir: &Path, session: &str, cwd: &Path) {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(dir, Product::Cursor, session, cwd, None, usage, 0, &mut None, SystemTime::now());
}

#[test]
fn the_folder_that_these_tests_make_is_no_text() {
    assert!(odd_folder().to_str().is_none(), "the fixture of these tests: a name that is no text");
}

#[test]
fn the_record_of_a_folder_that_is_not_text_is_kept_and_so_is_the_record_of_a_folder_that_is_after_it() {
    let dir = folder("kept");
    record(&dir, "s-odd", &odd_folder());
    record(&dir, "s-text", Path::new("/work"));
    let store = load_in(&dir);
    let sessions: Vec<&str> = store.records.iter().map(|record| record.session.as_str()).collect();
    assert_eq!(sessions, ["s-odd", "s-text"], "what a Thread in a folder that is no text used is in the file, as what the other used is");
    assert_eq!(store.records[0].cwd, PathBuf::from(odd_folder().to_string_lossy().into_owned()), "the folder is kept in its lossy form");
    assert_eq!(store.baselines.len(), 2, "and the baselines of both Threads, so that the next report of each adds only what is new");
    let _ = fs::remove_dir_all(&dir);
}
