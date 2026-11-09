//! A program that a test writes and then runs, or hands to something that runs it: a stand-in for ssh, for `gh` or for an agent,
//! a hook for git. Written here, it is whole when its name can be seen, it can be run the moment the call returns, and nothing
//! of the writing is left under another name.
//!
//! The way: the text goes to a name of its own in the same folder (`.NAME.PID.N.stage`, made with `create_new`, so no one
//! else's), the bytes are synced, the mode is set, the file is closed, and only then does `rename` put it under its name. A
//! reader that sees the name sees all of it, and a name that was there before is replaced whole (a program that is running from
//! it goes on).
//!
//! Why there is a wait at the end, on Linux. A file that is open for writing cannot be run there (`ETXTBSY`). The descriptor of
//! the staged file is ours and is closed, but a thread of the same test binary that forks at that moment gives its child a copy
//! of every descriptor that is open, ours too, and the copy lives until that child's `exec`. A `rename` does not take it away:
//! it belongs to the file and not to its name. So the staged file is locked (`flock`: the lock belongs to the open file
//! description and is kept as long as one descriptor of it is open, a copy in a child included), and after the rename the helper
//! waits until it can take the lock itself. When it can, no child holds the file for writing any more, and none can again:
//! nothing opens it for writing. macOS refuses nothing (a file that is open for writing is run there; tried on macOS 15.6), and
//! the wait there would be as long as a child's own wait for the system to look at the program that it starts, so it is not made.
//!
//! What macOS does ask for instead: a program that was never run is looked at by the system the first time it is run, about
//! 0.2 s for a script and 0.09 s for a binary, one program at a time over the whole Mac (a thousand started together took two
//! minutes), and what is learned is kept for the file (the second run takes 7 ms). A program with a short patience of its
//! own (the extension of pi waits 5 s for the first answer of `cursio mcp`) can lose that wait in a gate: `first_run` pays it
//! in the time of the test instead.

#[cfg(unix)]
use std::fs::{File, OpenOptions, Permissions};
#[cfg(unix)]
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::io::AsRawFd;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::sync::atomic::AtomicU64;
#[cfg(unix)]
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// What a program is given: its owner writes it, everyone runs it.
#[cfg(unix)]
pub const PROGRAM: u32 = 0o755;

/// How long the wait for a child that holds the file may go on before the helper stops waiting and returns: the program is then
/// as it would have been with no wait at all (a run of it may be refused). A child holds it from its `fork` to its `exec`, which
/// is milliseconds; a child that forks and goes on without an `exec` would hold it for good.
#[cfg(unix)]
const LET_GO_WITHIN: Duration = Duration::from_secs(10);

/// How long `first_run` gives a program to end: the first run of a program is held back by the system's look at it, one program
/// at a time over the whole Mac.
#[cfg(unix)]
const FIRST_RUN_WITHIN: Duration = Duration::from_secs(60);

/// Whether a file that something holds open for writing is refused when it is run: Linux does, macOS does not.
#[cfg(unix)]
const REFUSES_A_FILE_THAT_IS_BEING_WRITTEN: bool = cfg!(not(target_os = "macos"));

/// So that two stagings in one process never share a name.
#[cfg(unix)]
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Writes `text` to `path` as a program that can be run the moment this returns, and returns `path`. Panics when it cannot, as
/// a test's own setup does.
#[cfg(unix)]
pub fn executable(path: &Path, text: impl AsRef<[u8]>) -> PathBuf {
    with_mode(path, text, PROGRAM)
}

/// The same with a mode of the test's own: a file that is looked at but is not to be run (`0o644`), or one that only its owner
/// may run (`0o700`).
#[cfg(unix)]
pub fn with_mode(path: &Path, text: impl AsRef<[u8]>, mode: u32) -> PathBuf {
    match stage(path, text.as_ref(), mode, REFUSES_A_FILE_THAT_IS_BEING_WRITTEN, |_| {}) {
        Ok(()) => path.to_path_buf(),
        Err(error) => panic!("cannot stage {}: {error}", path.display()),
    }
}

/// Runs the program once, with no arguments and nothing to read, and waits for it to end (or for `FIRST_RUN_WITHIN`), whatever it
/// says and however it ends. For a program that does nothing when it has nothing to read, so that its first run, which the
/// system holds back, is not the one that something with a short patience waits for. A program that counts its runs or answers
/// without being asked is not one to run here.
#[cfg(unix)]
pub fn first_run(program: &Path) {
    first_run_with(program, |_| {});
}

/// `first_run` for a program that must be told to end at once (it is run as a program that does something, a stand-in for ssh that holds its
/// line open, and a switch of its environment says that this run is only its first): `setup` is given the command before it is started.
#[cfg(unix)]
pub fn first_run_with(program: &Path, setup: impl FnOnce(&mut Command)) {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    setup(&mut command);
    let deadline = Instant::now() + FIRST_RUN_WITHIN;
    let Ok(mut child) = crate::catalogue::spawn_until(&mut command, deadline) else { return };
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(2)),
            _ => return,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The work of `with_mode`. `wait` says whether to wait for a copy of the open file that something else holds; `while_open` is
/// called with the file when it is written and not yet closed (a test makes a holder there).
#[cfg(unix)]
fn stage(path: &Path, text: &[u8], mode: u32, wait: bool, while_open: impl FnOnce(&File)) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let name = path.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no file name"))?;
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let staged = folder.join(format!(".{}.{}.{number}.stage", name.to_string_lossy(), std::process::id()));
    if let Err(error) = write_and_close(&staged, text, mode, while_open).and_then(|()| std::fs::rename(&staged, path)) {
        let _ = std::fs::remove_file(&staged);
        return Err(error);
    }
    if wait {
        wait_until_unheld(path);
    }
    Ok(())
}

/// Makes the file at `staged`, writes it, gives it its mode, syncs it and closes it. It is private to its maker (`0o600`) until
/// the mode is set, and locked for as long as any descriptor of it is open.
#[cfg(unix)]
fn write_and_close(staged: &Path, text: &[u8], mode: u32, while_open: impl FnOnce(&File)) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(staged)?;
    // SAFETY: `flock` is given a descriptor that is open, which `file` keeps so. A place that does not know locks says so and
    // the wait at the end is then not made (see `unheld`).
    let _ = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
    file.write_all(text)?;
    file.sync_all()?;
    file.set_permissions(Permissions::from_mode(mode))?;
    while_open(&file);
    Ok(())
}

/// Whether no descriptor of a writer of the file is open any more anywhere: the lock that `write_and_close` took is kept by
/// the open file description of the writer and goes when the last descriptor of it is closed, a copy in a child that has not
/// yet run `exec` included. None when its place knows no locks: then there is nothing to wait for.
#[cfg(unix)]
fn unheld(probe: &File) -> Option<bool> {
    // SAFETY: as in `write_and_close`.
    if unsafe { libc::flock(probe.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0 {
        return Some(true);
    }
    match io::Error::last_os_error().kind() {
        io::ErrorKind::WouldBlock => Some(false),
        io::ErrorKind::Interrupted => unheld(probe),
        _ => None,
    }
}

/// Waits until `unheld`, for `LET_GO_WITHIN` at most. Says whether the file was found free. A child's lock goes a few microseconds
/// before its descriptor does (the kernel drops the lock first, then the write count that `exec` reads), so after a wait that was
/// needed there is a short settle.
#[cfg(unix)]
fn wait_until_unheld(path: &Path) -> bool {
    let Ok(probe) = File::open(path) else { return true };
    let deadline = Instant::now() + crate::testkit::slack_for(LET_GO_WITHIN);
    let mut nap = Duration::from_micros(100);
    let mut waited = false;
    loop {
        match unheld(&probe) {
            Some(false) if Instant::now() < deadline => {
                waited = true;
                std::thread::sleep(nap);
                nap = (nap * 2).min(Duration::from_millis(10));
            }
            Some(false) => return false,
            _ => {
                if waited {
                    std::thread::sleep(Duration::from_millis(2));
                }
                return true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;
    #[cfg(unix)]
    use std::os::unix::process::CommandExt as _;
    #[cfg(unix)]
    use std::sync::atomic::AtomicBool;
    #[cfg(unix)]
    use std::sync::{Arc, Barrier};

    #[cfg(unix)]
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-stage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    fn names(dir: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(dir).unwrap().flatten();
        let mut names: Vec<String> = entries.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    fn no_input(program: &Path) -> Command {
        let mut command = Command::new(program);
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        command
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_can_be_seen_is_whole_and_runnable_and_the_only_name_in_the_folder() {
        let dir = folder("whole");
        let path = dir.join("prog");
        let marker = dir.join("ran");
        // Long enough for a write in place to be seen half done by a reader that looks all the time.
        let padding = "# a line that makes the write take a while\n".repeat(40_000);
        let text = format!("#!/bin/sh\n{padding}echo ran > '{}'\n", marker.display());
        let reader = {
            let (path, text) = (path.clone(), text.clone());
            std::thread::spawn(move || {
                let began = Instant::now();
                loop {
                    if let Ok(seen) = std::fs::read(&path) {
                        return (seen == text.as_bytes(), mode_of(&path));
                    }
                    assert!(began.elapsed() < Duration::from_secs(60), "the name was never seen");
                    std::thread::yield_now();
                }
            })
        };
        executable(&path, &text);
        let (whole, mode) = reader.join().unwrap();
        assert!(whole, "the first sight of the name was of a file that was not all there");
        assert_eq!(mode, PROGRAM, "and not yet with its mode");
        assert!(no_input(&path).status().unwrap().success(), "it runs the moment it is there");
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "ran\n");
        assert_eq!(names(&dir), ["prog", "ran"], "no name of the staging is left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_name_is_untouched_until_the_whole_file_is_in_place_and_only_a_hidden_name_is_there_before() {
        // The reader above can only be sure to see what is whole by luck of timing; here the file is held open on purpose.
        let dir = folder("untouched");
        let path = dir.join("prog");
        stage(&path, b"first", PROGRAM, false, |_| {
            let seen = names(&dir);
            assert!(seen.len() == 1 && seen[0].starts_with(".prog.") && seen[0].ends_with(".stage"), "{seen:?}");
        })
        .unwrap();
        // A name that is there already has the old program, whole, until the new one takes its place.
        stage(&path, b"second", PROGRAM, false, |_| assert_eq!(std::fs::read(&path).unwrap(), b"first")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
        assert_eq!(names(&dir), ["prog"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_staging_that_fails_leaves_nothing_under_any_name() {
        let dir = folder("failed");
        let nowhere = stage(&dir.join("missing/prog"), b"x", PROGRAM, false, |_| {}).unwrap_err();
        assert_eq!(nowhere.kind(), io::ErrorKind::NotFound, "{nowhere}");
        // The name is a folder: the rename is refused, and the staged file is taken away again.
        std::fs::create_dir(dir.join("taken")).unwrap();
        assert!(stage(&dir.join("taken"), b"x", PROGRAM, false, |_| {}).is_err());
        assert_eq!(names(&dir), ["taken"]);
        assert!(stage(Path::new("/"), b"x", PROGRAM, false, |_| {}).is_err(), "a path with no name is no program");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_mode_that_is_asked_for_is_the_mode_the_file_has_whatever_the_umask() {
        let dir = folder("modes");
        for mode in [0o755, 0o700, 0o644, 0o555, 0o750] {
            assert_eq!(mode_of(&with_mode(&dir.join(format!("m{mode:o}")), "x", mode)), mode, "{mode:o}");
        }
        assert_eq!(mode_of(&executable(&dir.join("e"), b"#!/bin/sh\n")), PROGRAM);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stagers_of_one_name_do_not_meet_and_what_is_there_is_one_whole_text() {
        let dir = folder("same");
        let path = dir.join("prog");
        let stagers: Vec<_> = (0..8)
            .map(|who| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for round in 0..10 {
                        executable(&path, format!("#!/bin/sh\n# {who} {round}\n"));
                    }
                })
            })
            .collect();
        for stager in stagers {
            stager.join().unwrap();
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("#!/bin/sh\n# ") && text.ends_with('\n') && text.lines().count() == 2, "{text:?}");
        assert_eq!(names(&dir), ["prog"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_helper_comes_back_only_after_a_copy_of_the_open_file_that_something_else_holds_is_closed() {
        let dir = folder("copy");
        let path = dir.join("prog");
        // A copy of the descriptor is what a child that was forked while the file was open has: the same open file description.
        let released = Arc::new(AtomicBool::new(false));
        let after_a_while = released.clone();
        stage(&path, b"x", PROGRAM, true, move |file| {
            let copy = file.try_clone().unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                after_a_while.store(true, Ordering::SeqCst);
                drop(copy);
            });
        })
        .unwrap();
        assert!(released.load(Ordering::SeqCst), "the helper came back while a copy of the open file was still held");
        assert_eq!(unheld(&File::open(&path).unwrap()), Some(true));
        // What is tried is the wait and not the copy: with no wait the same copy is still there when the helper is back.
        let (let_go, told) = std::sync::mpsc::channel::<()>();
        let hurried = dir.join("hurried");
        stage(&hurried, b"x", PROGRAM, false, move |file| {
            let copy = file.try_clone().unwrap();
            std::thread::spawn(move || {
                let _ = told.recv();
                drop(copy);
            });
        })
        .unwrap();
        assert_eq!(unheld(&File::open(&hurried).unwrap()), Some(false), "the copy was held");
        let_go.send(()).unwrap();
        assert!(wait_until_unheld(&hurried), "and it is let go of when the copy is closed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_child_that_was_forked_with_the_open_file_keeps_it_held_after_the_helper_has_closed_it() {
        // The premise of the wait, tried on whatever runs the tests.
        let dir = folder("child");
        let path = dir.join("prog");
        let mut holder = None;
        stage(&path, b"x", PROGRAM, false, |file| {
            let fd = file.as_raw_fd();
            let mut command = Command::new("sleep");
            command.arg("60").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            // SAFETY: only `fcntl` runs between fork and exec; it takes the close-on-exec flag off the copy that the child keeps.
            unsafe {
                command.pre_exec(move || {
                    libc::fcntl(fd, libc::F_SETFD, 0);
                    Ok(())
                });
            }
            holder = Some(command.spawn().unwrap());
        })
        .unwrap();
        let mut holder = holder.unwrap();
        // The helper has closed its descriptor and renamed the file; the child still has one.
        let held = unheld(&File::open(&path).unwrap());
        holder.kill().unwrap();
        holder.wait().unwrap();
        assert_eq!(held, Some(false), "a copy in a child does not keep the lock");
        assert!(wait_until_unheld(&path), "and it is let go of when the child is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The most threads, up to `want`, that the limit of open files lets stage and run at once (four descriptors each and 512 for
    /// the rest of the binary), after the limit is raised as far as it may go: a shell may open 256 files at most.
    #[cfg(unix)]
    #[allow(clippy::unnecessary_cast)] // `rlim_t` is `u64` on the platforms that are built, and a narrower integer on some that are not: the casts stay for those
    fn threads_that_fit(want: usize) -> usize {
        let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        // SAFETY: both calls are given a limit that lives here.
        unsafe {
            libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit);
            let goal = (want as u64 * 4 + 512).min(10_240);
            if (limit.rlim_cur as u64) < goal {
                let most = goal.min(limit.rlim_max as u64) as libc::rlim_t;
                libc::setrlimit(libc::RLIMIT_NOFILE, &libc::rlimit { rlim_cur: most, rlim_max: limit.rlim_max });
                libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit);
            }
        }
        want.min((limit.rlim_cur as usize).saturating_sub(512) / 4).max(1)
    }

    #[cfg(unix)]
    #[test]
    fn two_hundred_threads_that_stage_and_run_a_program_at_once_see_no_spawn_error() {
        // On macOS the first run of each program is held back by the system for about 0.2 s, one program at a time over the
        // whole Mac: two hundred of them take half a minute, and every other test of a gate that starts a program waits behind
        // them. There two hundred threads stage and eight of them run; where nothing holds a first run back, all of them do.
        let runners = if cfg!(target_os = "macos") { 8 } else { usize::MAX };
        let threads = threads_that_fit(200);
        let dir = folder("crowd");
        let start = Arc::new(Barrier::new(threads));
        let crowd: Vec<_> = (0..threads)
            .map(|who| {
                let (dir, start) = (dir.clone(), start.clone());
                std::thread::Builder::new()
                    .stack_size(256 * 1024)
                    .spawn(move || {
                        start.wait();
                        let path = dir.join(format!("p{who}"));
                        let marker = dir.join(format!("p{who}.ran"));
                        executable(&path, format!("#!/bin/sh\necho {who} > '{}'\n", marker.display()));
                        (who < runners).then(|| no_input(&path).status().map(|status| status.success()))
                    })
                    .unwrap()
            })
            .collect();
        let mut ran = 0;
        for (who, thread) in crowd.into_iter().enumerate() {
            match thread.join().unwrap() {
                None => {}
                Some(Ok(true)) => {
                    ran += 1;
                    assert_eq!(std::fs::read_to_string(dir.join(format!("p{who}.ran"))).unwrap(), format!("{who}\n"));
                }
                Some(other) => panic!("program {who} did not run: {other:?}"),
            }
        }
        assert_eq!(ran, threads.min(runners));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_first_run_runs_the_program_once_with_nothing_to_read_and_returns_when_it_has_ended() {
        let dir = folder("first");
        let marker = dir.join("ran");
        let text = format!("#!/bin/sh\nwhile read line; do :; done\necho x >> '{}'\n", marker.display());
        let path = executable(&dir.join("prog"), text);
        first_run(&path);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "x\n", "it ran, once, and had ended when the call came back");
        first_run(&dir.join("not-there"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
