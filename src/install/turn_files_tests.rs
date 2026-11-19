//! The files that stand for the folders whose turn is asked for on Windows (`install::open_turn`): one of Cursio's own for each folder, in `turns`, which nothing took away, so that
//! a folder that was changed once (a project that had hooks put in it, a folder of a test) left a file there for ever (b2825). The files that nobody has used for a long time go when
//! the first turn of a run is opened in a folder of `turns`, and nothing else does. The functions are the same on every system; only a Windows makes the files.

use super::*;
use crate::os_socket::{Lock, try_lock};
use std::time::{Duration, SystemTime};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-turn-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The file of a turn as an earlier run left it, last used `days` days ago.
fn left(turns: &Path, name: &str, days: u64) -> PathBuf {
    std::fs::create_dir_all(turns).unwrap();
    let path = turns.join(name);
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)).unwrap();
    path
}

#[test]
fn the_file_of_a_turn_that_nobody_has_used_for_a_long_time_is_gone_when_the_first_turn_of_a_run_is_opened() {
    let dir = folder("sweep");
    let turns = dir.join("turns");
    let stale = left(&turns, "0123456789abcdef-1a.lock", 40);
    let recent = left(&turns, "fedcba9876543210-2b.lock", 3);
    let nearly = left(&turns, "00000000000000aa-5.lock", 29);
    // A turn that a program holds is in use, however long ago its file was made.
    let busy = left(&turns, "aaaaaaaaaaaaaaaa-7.lock", 90);
    let holder = std::fs::OpenOptions::new().write(true).open(&busy).unwrap();
    assert!(matches!(try_lock(&holder), Lock::Taken), "the test holds the turn");
    // What is no file of a turn stays, however old it looks: a name of another shape, and a folder that has the name of one.
    let others = ["notes.lock", "0123456789abcdef.lock", "0123456789abcdeg-1.lock", "0123456789abcdef-1a.txt", "123-4.lock", "0123456789abcdef-.lock"];
    for other in others {
        left(&turns, other, 90);
    }
    std::fs::create_dir_all(turns.join("1111111111111111-3.lock")).unwrap();

    let own = open_turn_file(&turns, 0x1111, 5).expect("the file of a turn is made");
    let names: Vec<String> = std::fs::read_dir(&turns).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(!stale.exists(), "the file of a folder that was not changed for forty days is still there: {names:?}");
    assert!(recent.exists() && nearly.exists(), "a file that was used within the month was taken away: {names:?}");
    assert!(busy.exists(), "the file of a turn that a program holds was taken away: {names:?}");
    for other in others {
        assert!(turns.join(other).is_file(), "{other} is no file of a turn and was taken away: {names:?}");
    }
    assert!(turns.join("1111111111111111-3.lock").is_dir(), "a folder was taken away");
    // The file that was opened is the one of the folder, and used now: the next sweep leaves it alone.
    assert!(turns.join("0000000000001111-5.lock").is_file(), "{names:?}");
    let used = own.metadata().unwrap().modified().unwrap();
    assert!(SystemTime::now().duration_since(used).is_ok_and(|ago| ago < Duration::from_secs(300)), "the time of the file that was opened is not now: {used:?}");
    drop(holder);

    // Once in a run for the folder: the next turn that is opened does not look at them all again.
    let later = left(&turns, "bbbbbbbbbbbbbbbb-9.lock", 90);
    drop(open_turn_file(&turns, 0x2222, 5));
    assert!(later.exists(), "the sweep ran again for the same folder in the same run");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_a_name_that_open_turn_makes_is_said_by_its_shape() {
    for name in ["0123456789abcdef-1a.lock", "0000000000001111-5.lock", "FFFFFFFFFFFFFFFF-0.lock"] {
        assert!(is_turn_file_name(name), "{name}");
    }
    // The names that `open_turn` makes are of this shape.
    assert!(is_turn_file_name(&format!("{:016x}-{:x}.lock", 0xcbf2_9ce4_8422_2325_u64, 61_u64)));
    for name in ["", ".lock", "-.lock", "x-1.lock", "0123456789abcdef.lock", "0123456789abcdef-.lock", "0123456789abcdef-1a", "0123456789abcdef-1a.lock.bak", "0123456789abcde-1a.lock"] {
        assert!(!is_turn_file_name(name), "{name:?}");
    }
}
