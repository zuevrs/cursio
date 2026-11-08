//! The file of armed schedules (`schedule-armed.json`): it is written whole or not at all, so that a program that reads it meanwhile
//! (`cursio schedule`, a window) never meets half of it, and a write that cannot be finished leaves what was there. Every file is in a
//! folder of the test's own.

use super::*;
use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

/// 2025-10-09 08:53:20 UTC.
const T0: Unix = 1_760_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-armed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The super-user writes where a folder says nobody may, so a refused write cannot be shown by one.
#[cfg(unix)]
fn is_super_user() -> bool {
    // SAFETY: `geteuid` only reads the credentials of this process.
    unsafe { libc::geteuid() == 0 }
}

fn table(names: usize, at: Unix) -> BTreeMap<String, Unix> {
    (0..names).map(|n| (format!("schedule-{n}"), at + n as Unix)).collect()
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_table_that_is_saved_reads_back_whole_and_leaves_nothing_beside_it() {
    let dir = folder("whole");
    let path = dir.join("schedule-armed.json");
    let armed = table(40, T0);
    write_armed(&path, &armed).unwrap();
    let read: BTreeMap<String, Unix> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(read, armed);
    assert_eq!(entries(&dir), ["schedule-armed.json"], "something is left beside the file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_write_that_cannot_be_finished_leaves_the_old_file_whole() {
    if is_super_user() {
        return;
    }
    let dir = folder("cut");
    let path = dir.join("schedule-armed.json");
    let old = table(40, T0);
    write_armed(&path, &old).unwrap();
    let before = std::fs::read(&path).unwrap();
    // A folder that cannot be written in: the new file cannot be made in it, and the old one must not be touched.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let refused = write_armed(&path, &table(3, T0 + 100));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(refused.is_err(), "a write into a folder that cannot be written in said that it was done");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the old file is not whole");
    assert_eq!(entries(&dir), ["schedule-armed.json"], "something is left beside the file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_reader_that_has_the_file_open_while_it_is_written_over_reads_the_old_one_whole() {
    let dir = folder("reader");
    let path = dir.join("schedule-armed.json");
    let old = table(300, T0);
    write_armed(&path, &old).unwrap();
    let mut reader = std::fs::File::open(&path).unwrap();
    write_armed(&path, &table(2, T0 + 100)).unwrap();
    let mut seen = String::new();
    reader.read_to_string(&mut seen).unwrap();
    let read: BTreeMap<String, Unix> = serde_json::from_str(&seen).unwrap_or_else(|error| panic!("the reader met half a file ({error}): {seen:?}"));
    assert_eq!(read, old, "the reader met another file than the one it opened");
    let now: BTreeMap<String, Unix> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(now, table(2, T0 + 100), "the new table is not what is there");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file is the person's alone from its first moment, as the other files of the data folder that are written whole are.
#[cfg(unix)]
#[test]
fn the_file_is_private_to_the_person() {
    let dir = folder("mode");
    let path = dir.join("schedule-armed.json");
    write_armed(&path, &table(1, T0)).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
