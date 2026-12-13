//! Tests only: a folder in the temporary folder that goes away with the test, and files that a test made in a folder that is not its own.
//!
//! A test that makes `cursio-NAME-PID` under `std::env::temp_dir()` and removes it as its LAST line leaves it when an assert fails, and a
//! test that never removes it leaves it for good: the system clears that folder at a boot only, so a run of one window test kept 20 MB
//! there for each run (19.7 GB on a Mac by 2026-10-25). `Scratch` removes its folder when it is dropped, a pass or a panic alike;
//! `dir` is the same for a helper that hands out paths and has no place to hold a guard (it lives as long as the test's thread);
//! `fresh` is `dir` for a helper that gives a new empty folder at each call; `Made` takes away the files that a test caused in a folder that
//! other tests share; `process_dir` and `remove_at_exit` are for what belongs to the whole test process (a lock file, the folder that the
//! window code itself names): they are taken away when the process ends. `CURSIO_KEEP_SCRATCH=1` keeps all of it, so that a person may
//! look into a failed run.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, Once};

/// Set to `1` to keep what a test made, for a person who looks into a failed run.
const KEEP: &str = "CURSIO_KEEP_SCRATCH";

fn keeping() -> bool {
    std::env::var(KEEP).is_ok_and(|value| value == "1")
}

/// A folder of this test's own under the temporary folder, `cursio-NAME-PID-N`: the number is for the tests of one process that ask for
/// the same name at once, so that the one that ends does not take the other's folder away. It is not made until `create` is asked.
pub struct Scratch {
    path: PathBuf,
}

/// The most bytes of a path at which a test binds a Unix socket. The system takes 103 of them on a Mac and 107 on Linux (`sun_path`) and refuses
/// a longer one ("path must be shorter than SUN_LEN"), so a test that puts its socket under a long temporary folder (a runner's, or a gate's that
/// names its run in it) fails for the length of the place it runs in and not for what it tests. On a Mac `$TMPDIR` is 49 bytes of itself, which
/// left the longest of the socket tests of `server.rs` two bytes to spare. 90 is a margin of 13 for what a test adds after its folder.
pub const SOCKET_ROOM: usize = 90;

impl Scratch {
    /// The place, and nothing on the disk yet (a test that wants the code under test to make the folder itself leaves it so).
    pub fn new(name: &str) -> Scratch {
        Scratch::new_in(&std::env::temp_dir(), name)
    }

    /// The same under a temporary folder that is given, which `new` takes from the system (a test of what happens under a long one gives it).
    pub fn new_in(base: &Path, name: &str) -> Scratch {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = base.join(format!("cursio-{name}-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        Scratch { path }
    }

    /// A place that the test names itself (it is taken away when this is dropped, as the others are).
    pub fn at(path: PathBuf) -> Scratch {
        Scratch { path }
    }

    /// The place for a test that binds a socket called `socket` in it: `cursio-NAME-PID-N` under `base` when `socket` in it is within
    /// `SOCKET_ROOM` bytes, and `/tmp/cursio-t-PID-N` when it is not (a path that does not depend on what the temporary folder is, and does not
    /// carry the test's name: a person who looks for what a failed run left finds it by its process and its number).
    pub fn for_socket_in(base: &Path, name: &str, socket: &str) -> Scratch {
        let roomy = Scratch::new_in(base, name);
        if roomy.path.join(socket).as_os_str().len() <= SOCKET_ROOM {
            return roomy;
        }
        Scratch::new_in(Path::new("/tmp"), "t")
    }

    /// The folder, made, and the user's alone (`os_fs::set_private`: 0700 on a Unix, and on Windows the person's own rights, which every folder
    /// under `%TEMP%` has).
    pub fn create(&self) -> &Path {
        std::fs::create_dir_all(&self.path).unwrap();
        crate::os_fs::set_private(&self.path, crate::os_fs::Private::Folder).unwrap();
        &self.path
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !keeping() {
            remove(&self.path);
        }
    }
}

/// A folder and all in it, whatever its permissions have become (a test may have shut it or opened it), or a file.
fn remove(path: &Path) {
    if std::fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_dir()) {
        let _ = std::fs::remove_file(path);
        return;
    }
    let _ = crate::os_fs::set_private(path, crate::os_fs::Private::Folder);
    let _ = std::fs::remove_dir_all(path);
}

thread_local! {
    /// What `dir` made on this thread, by name: a test runs on one thread, and when the thread ends the folders go.
    static KEPT: RefCell<BTreeMap<String, Scratch>> = const { RefCell::new(BTreeMap::new()) };
}

/// The folder `cursio-NAME-PID-N`, made, the same one for every call with this name on this thread, and removed when the thread of the
/// test ends. For a helper (`picture_file`) that many tests call and that returns a path.
pub fn dir(name: &str) -> PathBuf {
    KEPT.with(|kept| kept.borrow_mut().entry(name.to_string()).or_insert_with(|| Scratch::new(name)).create().to_path_buf())
}

thread_local! {
    /// What `fresh` made on this thread: the folders go when the thread of the test ends.
    static FRESH: RefCell<Vec<Scratch>> = const { RefCell::new(Vec::new()) };
}

/// A new empty folder `cursio-NAME-PID-N` for each call, removed when the thread of the test ends. For a helper that a test calls to get
/// a folder of its own and that has no place to hold a guard (`dir` gives the same folder for one name, `fresh` never does).
pub fn fresh(name: &str) -> PathBuf {
    FRESH.with(|kept| {
        let scratch = Scratch::new(name);
        let path = scratch.create().to_path_buf();
        kept.borrow_mut().push(scratch);
        path
    })
}

/// A new project folder for a test: `project` inside a new folder of the test's own (`fresh`). What asks the disk about a project is keyed by the folder that holds it
/// (`stuck_disk::looked_in`: the paths of one mount are one place, and a question that is out for a place turns the next one away at once), so a project straight under the
/// shared temporary folder is one place for every test of the process that asks at the same moment. Inside a folder of its own, a project is a place that no other test asks.
pub fn fresh_project(name: &str) -> PathBuf {
    let project = fresh(name).join("project");
    std::fs::create_dir_all(&project).unwrap();
    project
}

/// A new empty folder for a test that binds a socket called `socket` in it, removed when the thread of the test ends, as `fresh` does:
/// `cursio-NAME-PID-N` under the temporary folder, or `/tmp/cursio-t-PID-N` where that would put the socket past `SOCKET_ROOM` bytes
/// (`Scratch::for_socket_in`). A test names the socket it will bind so that the longest name it uses is the one that is measured.
pub fn socket_folder(name: &str, socket: &str) -> PathBuf {
    socket_folder_in(&std::env::temp_dir(), name, socket)
}

/// `socket_folder` under a temporary folder that is given, so that a test can ask what happens under a long one without changing the
/// process's `TMPDIR`, which every test of the process reads.
pub fn socket_folder_in(base: &Path, name: &str, socket: &str) -> PathBuf {
    FRESH.with(|kept| {
        let scratch = Scratch::for_socket_in(base, name, socket);
        let path = scratch.create().to_path_buf();
        kept.borrow_mut().push(scratch);
        path
    })
}

/// What is to be taken away when the process ends, and the one call that asks the system to do it.
static AT_EXIT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static REGISTERED: Once = Once::new();

extern "C" fn sweep() {
    // The tests are over, and a thread that is still about holds no lock that this needs: a lock that is held is skipped, never waited for.
    let Ok(mut paths) = AT_EXIT.try_lock() else { return };
    for path in paths.drain(..) {
        remove(&path);
    }
}

/// Takes `path` (a file or a folder) away when the test process ends. For what is made once for all the tests of a process and shared by
/// its threads, so that no test can take it away: the lock file of the windows, the home that `config::data_dir()` names in a test.
pub fn remove_at_exit(path: impl Into<PathBuf>) {
    if keeping() {
        return;
    }
    REGISTERED.call_once(|| {
        // SAFETY: `sweep` takes no argument, returns nothing and does not unwind.
        unsafe { libc::atexit(sweep) };
    });
    if let Ok(mut paths) = AT_EXIT.lock() {
        paths.push(path.into());
    }
}

/// The place `NAME` in the folder `cursio-tests-PID`, which is made once for the process (the user's alone) and taken away when it ends:
/// where the folders that the code under test names for itself (`chat::context_dir()`, the pictures of an agent) are put in a test build,
/// so that a pass of the tests leaves none of them in the temporary folder. `NAME` itself is not made: the code that asks makes it, as it
/// does for the folder it names in production (it sets the folder's mode and refuses one that is not the user's). Never for the production
/// path: a caller asks under `cfg(test)`.
pub fn process_dir(name: &str) -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let root = ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("cursio-tests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        remove_at_exit(&root);
        std::fs::create_dir_all(&root).unwrap();
        crate::os_fs::set_private(&root, crate::os_fs::Private::Folder).unwrap();
        root
    });
    root.join(name)
}

/// Files that a test made in a folder that it shares with others (what the window keeps for a message is in one folder of the temporary
/// folder for every window): named as they appear, and taken away when this is dropped, also when an assert between them fails.
#[derive(Default)]
pub struct Made {
    files: Vec<PathBuf>,
}

impl Made {
    pub fn add(&mut self, file: impl AsRef<Path>) {
        self.files.push(file.as_ref().to_path_buf());
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        if !keeping() {
            for file in &self.files {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// The names in a folder, sorted.
pub fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scratch_folder_is_gone_when_it_is_dropped_and_two_of_one_name_are_two() {
        let (one, two) = (Scratch::new("scratch-two"), Scratch::new("scratch-two"));
        assert_ne!(one.path(), two.path());
        assert!(!one.path().exists(), "nothing is made until it is asked");
        let (a, b) = (one.path().to_path_buf(), two.create().to_path_buf());
        std::fs::write(one.create().join("file"), "x").unwrap();
        assert!(a.join("file").exists() && b.exists());
        drop(one);
        assert!(!a.exists(), "the folder and what is in it are gone");
        assert!(b.exists(), "and the other is not touched");
        drop(two);
        assert!(!b.exists());
    }

    #[test]
    fn a_scratch_folder_is_gone_when_the_test_panics() {
        let place = std::panic::catch_unwind(|| {
            let scratch = Scratch::new("scratch-panic");
            std::fs::write(scratch.create().join("file"), "x").unwrap();
            let place = scratch.path().to_path_buf();
            std::panic::resume_unwind(Box::new(place));
        })
        .unwrap_err()
        .downcast::<PathBuf>()
        .unwrap();
        assert!(!place.exists(), "an assert that fails is no reason to leave the folder");
    }

    #[test]
    fn the_folder_of_a_thread_is_the_same_for_one_name_and_goes_with_the_thread() {
        let (first, again) = std::thread::spawn(|| (dir("scratch-thread"), dir("scratch-thread"))).join().unwrap();
        assert_eq!(first, again);
        assert!(!first.exists(), "the thread ended, and its folder with it");
        let other = std::thread::spawn(|| dir("scratch-thread")).join().unwrap();
        assert_ne!(first, other, "another thread, another folder");
    }

    #[test]
    fn a_fresh_folder_is_new_each_time_and_goes_with_the_thread_and_a_process_folder_is_one() {
        let (one, two, again) = std::thread::spawn(|| {
            let (one, two) = (fresh("scratch-fresh"), fresh("scratch-fresh"));
            assert!(one.is_dir() && two.is_dir() && std::fs::read_dir(&one).unwrap().next().is_none());
            (one, two, process_dir("scratch-process"))
        })
        .join()
        .unwrap();
        assert_ne!(one, two);
        assert!(!one.exists() && !two.exists(), "the thread ended, and its folders with it");
        assert_eq!(again, process_dir("scratch-process"), "the process's folder is the same for every thread");
        assert!(again.parent().unwrap().is_dir() && !again.exists(), "the root is made and the place is the caller's to make");
        assert!(again.parent().unwrap().ends_with(format!("cursio-tests-{}", std::process::id())));
    }

    // Its subject is the cap that the path of a Unix socket has (104 bytes on a Mac) and the short folder in `/tmp` that goes round it: a Windows socket is a key file with no such
    // cap, and Windows has no `/tmp`.
    #[cfg(unix)]
    #[test]
    fn a_folder_for_a_socket_stays_under_the_temporary_folder_while_the_socket_fits_and_goes_to_tmp_when_it_does_not() {
        let (short, long) = (PathBuf::from("/tmp").join("s".repeat(10)), PathBuf::from("/tmp").join("l".repeat(65)));
        let near = Scratch::for_socket_in(&short, "scratch-socket", "cursio.sock");
        assert!(near.path().starts_with(&short), "{:?}", near.path());
        // Past the room: the folder is the short one in /tmp, with no name of the test in it, and the long folder is not made.
        for (base, name, socket, why) in [
            (long.clone(), "scratch-socket".to_string(), "cursio.sock".to_string(), "a temporary folder of 70 bytes"),
            (short.clone(), "scratch-socket".to_string(), "n".repeat(SOCKET_ROOM), "a socket whose name is long itself"),
            (short.clone(), "m".repeat(SOCKET_ROOM), "cursio.sock".to_string(), "a test whose name is long"),
        ] {
            let far = Scratch::for_socket_in(&base, &name, &socket);
            let said = far.path().to_string_lossy().into_owned();
            assert!(said.starts_with("/tmp/cursio-t-") && far.path().components().count() == 3, "{why}: {said}");
            assert!(!long.exists() && !far.path().exists(), "{why}: nothing is made until it is asked");
        }
        // What the thread asks for is made, is within the room, and goes with the thread as `fresh` does.
        let (made, within) = std::thread::spawn(|| {
            let made = socket_folder_in(&PathBuf::from("/tmp").join("l".repeat(65)), "scratch-socket", "cursio.sock");
            assert!(made.is_dir());
            (made.clone(), made.join("cursio.sock").as_os_str().len() <= SOCKET_ROOM)
        })
        .join()
        .unwrap();
        assert!(within && !made.exists(), "{made:?}: within the room, and gone with the thread");
        let here = socket_folder("scratch-socket", "cursio.sock");
        assert!(here.is_dir() && here.join("cursio.sock").as_os_str().len() <= SOCKET_ROOM, "{here:?}");
    }

    /// Set in the process that the test below starts: it makes what lives until the end of a process and ends.
    const CHILD: &str = "CURSIO_SCRATCH_EXIT_TEST_CHILD";
    const EXIT_TEST: &str = "a_file_and_a_process_folder_are_gone_when_the_process_that_made_them_ends";

    #[test]
    fn a_file_and_a_process_folder_are_gone_when_the_process_that_made_them_ends() {
        if std::env::var_os(CHILD).is_some() {
            let file = std::env::temp_dir().join(format!("cursio-scratch-exit-file-{}", std::process::id()));
            std::fs::write(&file, "x").unwrap();
            remove_at_exit(&file);
            let inside = process_dir("scratch-exit");
            std::fs::create_dir_all(&inside).unwrap();
            std::fs::write(inside.join("inside"), "y").unwrap();
            assert!(file.exists());
            return;
        }
        let outer = Scratch::new("scratch-exit-outer");
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--test-threads", "1", EXIT_TEST])
            .env(CHILD, "1")
            .env("TMPDIR", outer.create())
            .env_remove(KEEP)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = crate::catalogue::spawn_until(&mut command, std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("this test binary starts again");
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the child did not run the test:\n{said}");
        let left: Vec<_> = std::fs::read_dir(&*outer).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert!(left.is_empty(), "the process that ended left {left:?}");
    }

    #[test]
    fn what_a_test_made_in_a_shared_folder_is_taken_away_and_only_that() {
        let shared = Scratch::new("scratch-shared");
        let (mine, theirs) = (shared.create().join("mine"), shared.path().join("theirs"));
        std::fs::write(&mine, "x").unwrap();
        std::fs::write(&theirs, "y").unwrap();
        let mut made = Made::default();
        made.add(&mine);
        drop(made);
        assert!(!mine.exists() && theirs.exists());
    }

    #[test]
    fn what_a_test_made_in_a_shared_folder_is_taken_away_when_the_test_panics_too() {
        // The two 20 MB paste tests write a file that big in the folder of what the window made; an assert that fails after the write must not
        // leave it behind, as the leaks that the top of this file tells of did.
        let shared = Scratch::new("scratch-shared-panic");
        let mine = shared.create().join("mine");
        let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut made = Made::default();
            std::fs::write(&mine, "x").unwrap();
            made.add(&mine);
            assert!(mine.exists());
            std::panic::resume_unwind(Box::new("an assert that fails after the file is written"));
        }));
        assert!(said.is_err(), "the test panicked");
        assert!(!mine.exists(), "and the file that it made is gone");
    }
}
