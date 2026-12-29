//! The quarantine that a probe leaves when it is killed hard (`b78`): `cursio-probe-PID-N-NANOS` in the temporary folder, with the objects of a
//! merge that nobody asks for any more, and no `Drop` that ran to take it away. The next probe clears the old ones whose process is gone, and
//! no other folder.

use super::*;
use std::time::SystemTime;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A folder of the test's own in the temporary folder, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-sweep-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A folder as a killed probe left it, with an object in it, that nothing has changed for `ago`.
fn left(parent: &Path, name: &str, ago: Duration) -> PathBuf {
    let path = parent.join(name);
    std::fs::create_dir_all(path.join("pack")).unwrap();
    std::fs::write(path.join("pack").join("object"), b"a loose object").unwrap();
    // What is inside came first; the folder's own time is the last thing set, or writing in it would move it.
    crate::os_fs::set_modified(&path, SystemTime::now() - ago).unwrap();
    path
}

/// Sets the time of a link itself, which `File::set_modified` cannot: it follows the link.
#[cfg(unix)]
fn age_link(path: &Path, ago: Duration) {
    #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    let secs = (SystemTime::now() - ago).duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let when = libc::timespec { tv_sec: secs as _, tv_nsec: 0 };
    let times = [when, when];
    // SAFETY: `name` is a path ended by a NUL and `times` holds the two times that the call reads.
    let done = unsafe { libc::utimensat(libc::AT_FDCWD, name.as_ptr(), times.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
    assert_eq!(done, 0, "{}", std::io::Error::last_os_error());
}

#[test]
fn a_name_is_a_quarantine_only_when_the_whole_of_it_is_the_shape_that_make_gives() {
    assert_eq!(quarantine_pid("cursio-probe-123-4-5678"), Some(123));
    assert_eq!(quarantine_pid("cursio-probe-4294967295-18446744073709551615-999999999"), Some(u32::MAX));
    for other in [
        "cursio-probe-notes", "cursio-probe-", "cursio-probe-123", "cursio-probe-123-4", "cursio-probe-123-4-", "cursio-probe-123-4-5-6", "cursio-probe-123-4-5x",
        "cursio-probe-123-4-5-more", "cursio-probe--4-5", "cursio-probe-+1-2-3", "cursio-probe-1_0-2-3", "cursio-probe-\u{661}-2-3", " cursio-probe-1-2-3",
        "cursio-probe-1-2-3 ", "xcursio-probe-1-2-3", "Cursio-Probe-1-2-3", "cursio-probe-4294967296-1-1", "cursio-probe-1-18446744073709551616-1",
        "cursio-probe-1-1-4294967296", "cursio-probe-1-2-3/..", "cursio-probe-1-2-3\n", "", "cursio-probe",
    ] {
        assert_eq!(quarantine_pid(other), None, "{other:?}");
    }
}

#[cfg(unix)]
#[test]
fn only_a_folder_of_the_shape_that_is_a_day_old_and_whose_process_is_gone_is_removed() {
    let dir = folder("shapes");
    let alive = |pid: u32| pid == 4999;
    let old = 2 * DAY;
    let stale = [left(&dir, "cursio-probe-4001-1-1", old), left(&dir, "cursio-probe-4002-2-900000000", old)];
    let stays = [
        ("a fresh one: the probe of a process that cannot be seen may be at work", left(&dir, "cursio-probe-4003-1-1", Duration::from_secs(60))),
        ("one of a process that is alive", left(&dir, "cursio-probe-4999-1-1", old)),
        ("one that a day has not quite passed over", left(&dir, "cursio-probe-4004-1-1", DAY - Duration::from_secs(120))),
        ("a stranger's, with the start of the name", left(&dir, "cursio-probe-notes", old)),
        ("a name that goes on", left(&dir, "cursio-probe-4005-1-1-more", old)),
        ("a name with a number short", left(&dir, "cursio-probe-4006-1", old)),
        ("another program's", left(&dir, "cursio-other-4007-1-1", old)),
    ];
    // A file of the shape is no folder.
    let file = dir.join("cursio-probe-4008-1-1");
    std::fs::write(&file, b"somebody's notes").unwrap();
    crate::os_fs::set_modified(&file, SystemTime::now() - old).unwrap();
    // A link of the shape is no folder either, old as it is by its own time, and what it leads to is not touched.
    let target = left(&dir, "keep-this", old);
    let link = dir.join("cursio-probe-4009-1-1");
    crate::os_fs::symlink(&target, &link).unwrap();
    age_link(&link, old);

    assert_eq!(sweep(&dir, SystemTime::now(), &alive), 2);
    for path in &stale {
        assert!(!path.exists(), "{}: the quarantine of a killed probe is removed, and what is in it with it", path.display());
    }
    for (why, path) in &stays {
        assert!(path.join("pack").join("object").exists(), "{why}: {}", path.display());
    }
    assert!(std::fs::read(&file).is_ok_and(|text| text == b"somebody's notes"), "a file is left");
    assert!(link.symlink_metadata().is_ok_and(|kind| kind.is_symlink()) && target.join("pack").join("object").exists(), "a link is left, and so is its target");
    // And there is nothing more to do the next time.
    assert_eq!(sweep(&dir, SystemTime::now(), &alive), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_day_is_a_day_to_the_second_and_a_folder_that_the_clock_has_not_reached_is_left() {
    let dir = folder("clock");
    let path = left(&dir, "cursio-probe-4001-1-1", Duration::ZERO);
    let changed = path.metadata().unwrap().modified().unwrap();
    let nobody = |_: u32| false;
    assert_eq!(sweep(&dir, changed + DAY - Duration::from_secs(1), &nobody), 0);
    assert_eq!(sweep(&dir, changed - Duration::from_secs(5), &nobody), 0, "a clock that is behind the folder's own time says nothing of its age");
    assert!(path.exists());
    assert_eq!(sweep(&dir, changed + DAY, &nobody), 1);
    assert!(!path.exists());
    // A temporary folder that is not there, or is not a folder, is nothing to look through.
    assert_eq!(sweep(&dir.join("nowhere"), changed + 2 * DAY, &nobody), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_system_says_which_process_is_alive() {
    let dir = folder("system");
    let (mine, gone) = (std::process::id(), i32::MAX as u32);
    let here = left(&dir, &format!("cursio-probe-{mine}-1-1"), 2 * DAY);
    let there = left(&dir, &format!("cursio-probe-{gone}-1-1"), 2 * DAY);
    assert_eq!(sweep(&dir, SystemTime::now(), &crate::outside::is_alive), 1);
    assert!(here.exists() && !there.exists(), "the folder of this process stays, and the one of a pid that no process has goes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_next_probe_clears_the_quarantine_that_a_killed_one_left_in_the_temporary_folder() {
    let dir = folder("wired");
    // A process that has not probed yet: the first probe of a process reads the temporary folder, and the ones after it only once in a minute (`sweep_is_due`, b3062).
    as_a_new_process();
    // A git that is too old to do anything: the probe ends at its first question, which is also where it begins.
    let program = crate::testkit::stage::executable(&dir.join("old-git"), "#!/bin/sh\necho 'git version 2.34.1'\n");
    // The pid of no process (`kill` of it says there is none): the probe of this folder is gone. The other is the pid of this one.
    let name = |pid: u32| format!("cursio-probe-{pid}-{}-7", std::process::id());
    let gone = left(&std::env::temp_dir(), &name(i32::MAX as u32), 2 * DAY);
    let alive = left(&std::env::temp_dir(), &name(std::process::id()), 2 * DAY);
    let found = probe_with(&program, &dir, "main", Duration::from_secs(30)).unwrap();
    assert_eq!(found, Probe::Unknown { base: "main".into() });
    let (gone_still, alive_still) = (gone.exists(), alive.exists());
    let _ = std::fs::remove_dir_all(&gone);
    let _ = std::fs::remove_dir_all(&alive);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!gone_still, "{}: a day old, and the process that made it is gone", gone.display());
    assert!(alive_still, "{}: a folder of a process that is alive is left, old as it is", alive.display());
}
