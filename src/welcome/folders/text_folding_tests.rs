//! The home folder of a person is never a row of the folders to start in, however a session spelled it. `rows` is given `real`, the one spelling that tells whether two folders are
//! one, and uses it for the folders against each other; the home folder is a folder too. A disk that does not tell a capital from a small letter (a Windows one: `C:\Users\Me` and
//! `c:\users\me` are one folder, as a session says it when its person typed the folder with the keyboard in small letters) has the one spelling for both.
use super::*;
use crate::testkit::whole;
use std::time::Duration;

/// A session in `cwd`, last written `secs` before `now`.
fn session_in(cwd: &str, secs: u64, now: SystemTime) -> Past {
    Past {
        product: Product::Claude,
        id: format!("{cwd}-{secs}"),
        title: "t".to_string(),
        cwd: PathBuf::from(whole(cwd)),
        at: now - Duration::from_secs(secs),
        file: None,
        archived: false,
        named: false,
    }
}

/// The spelling of a disk that does not tell the case: the small one.
fn spelled_by_a_disk_that_ignores_case(dir: &Path) -> PathBuf {
    PathBuf::from(dir.to_string_lossy().to_lowercase())
}

#[test]
fn a_folder_that_the_disk_spells_as_the_home_folder_is_no_row_whatever_the_case_a_session_wrote_it_in() {
    let now = SystemTime::now();
    let home = PathBuf::from(whole("/Users/Me"));
    let list = [session_in("/users/me", 60, now), session_in("/USERS/ME/Projects", 120, now), session_in("/Users/Me", 180, now)];
    let folders = rows(&list, now, Some(home.as_path()), |_| true, |_| None, spelled_by_a_disk_that_ignores_case);
    let names: Vec<&str> = folders.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Projects"], "the home folder is no row, in whichever case it is said: {names:?}");
}

#[test]
fn a_disk_that_tells_the_case_leaves_the_folders_as_they_were_said() {
    let now = SystemTime::now();
    let home = PathBuf::from(whole("/Users/Me"));
    let list = [session_in("/users/me", 60, now), session_in("/Users/Me/Projects", 120, now)];
    let folders = rows(&list, now, Some(home.as_path()), |_| true, |_| None, |dir| dir.to_path_buf());
    let names: Vec<&str> = folders.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["me", "Projects"], "a disk that spells the two as two keeps two: {names:?}");
}
