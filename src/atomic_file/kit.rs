//! What a test of a writer of Cursio's own files asks of it (a link at its path stays a link, whatever the link points at) and what it
//! can count (how many times the writer waited for the disk). The writers' own test files call these; every file is in a folder of
//! the test's own.

use std::cell::Cell;
use std::path::PathBuf;
#[cfg(any(unix, windows))]
use std::path::Path;

thread_local! {
    /// How many writes on this thread waited for the disk (`atomic_file::write`). A test of a writer runs on one thread, so what it
    /// reads here is its own and not a test's beside it.
    pub(super) static SYNCED: Cell<usize> = const { Cell::new(0) };
}

thread_local! {
    /// The error number that the next rename of a write on this thread fails with, once (`atomic_file::take_place`): a test of what a
    /// write does when the system refuses the last step, which a plain disk never does.
    pub(super) static RENAME_FAILS: Cell<Option<i32>> = const { Cell::new(None) };
}

thread_local! {
    /// A write of a new file on this thread that is cut short, once (`cut_here`): a full disk does not come at the moment that a test chooses, and the size limit of
    /// a process (`limit_files_to`) is for a Unix child alone, while this is the same on every system.
    pub(crate) static WRITE_CUT: Cell<Option<WriteCut>> = const { Cell::new(None) };
}

/// Where a write is cut: `skip` writes of the thread go through first, then the new file of the next one keeps its first `kept` bytes and the write fails with the error `code`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WriteCut {
    pub skip: usize,
    pub kept: u64,
    pub code: i32,
}

/// The error number of a full disk: `ERROR_DISK_FULL` on Windows, `ENOSPC` on a Mac and a Linux computer.
pub(crate) const DISK_FULL: i32 = if cfg!(windows) { 112 } else { 28 };

/// What a writer asks with its new file once it has put in all that the file is to hold and before the file is on the disk: where a cut is set (`WRITE_CUT`) the file is
/// cut to what a disk that fills up would have kept of it, and the write fails as that disk fails it.
pub(crate) fn cut_here(file: &mut std::fs::File) -> std::io::Result<()> {
    let Some(mut cut) = WRITE_CUT.with(Cell::take) else { return Ok(()) };
    if cut.skip > 0 {
        cut.skip -= 1;
        WRITE_CUT.with(|slot| slot.set(Some(cut)));
        return Ok(());
    }
    file.set_len(cut.kept)?;
    Err(std::io::Error::from_raw_os_error(cut.code))
}

thread_local! {
    /// How many times this thread has looked through a whole folder to keep it in order: for what a crash left, at the first write of a file in each process
    /// (`atomic_file::clean_after_crashes`), in the sweep of the filed outputs (`chat::filed_output`), and in holding a folder of pictures to its cap (`kept_pictures`).
    static LOOKS: Cell<usize> = const { Cell::new(0) };
}

/// Makes the next rename of a write on this thread fail, once, with the error of the system call `code` (`libc::EXDEV`): for a test of another module that
/// asks what its writer does when the last step of a write is refused.
pub fn fail_next_rename(code: i32) {
    RENAME_FAILS.with(|fails| fails.set(Some(code)));
}

/// How many writes on this thread have waited for the disk so far: a test reads it before and after, and the difference is its own.
pub fn synced_here() -> usize {
    SYNCED.with(Cell::get)
}

/// Counts one look through a whole folder on this thread.
pub fn note_look() {
    LOOKS.with(|looks| looks.set(looks.get() + 1));
}

/// How many looks through a whole folder this thread has made so far: a test reads it before and after, and the difference is its own.
pub fn looks_here() -> usize {
    LOOKS.with(Cell::get)
}

/// The variable that tells this test binary it was started by `run_child` for one test, and names the folder that the test works in.
#[cfg(unix)]
const CHILD: &str = "CURSIO_DISK_FAILURE_CHILD";

/// The folder that this process works in when it is the child of `run_child`, and None in the process of the test run itself: a test
/// that needs a limit of the whole process (a size limit, a signal) says `if let Some(dir) = child_folder() { ...; return; }` first.
#[cfg(unix)]
pub fn child_folder() -> Option<PathBuf> {
    std::env::var_os(CHILD).map(PathBuf::from)
}

/// What a child process came to.
#[cfg(unix)]
pub struct Ended {
    pub success: bool,
    /// The signal that ended it (`SIGKILL` for a crash made on purpose), None where it ended by itself.
    pub signal: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs the test with the whole path `test` again, alone, as a child process of this test binary that has `folder` for its folder
/// (`child_folder`). A size limit (`RLIMIT_FSIZE`) and a signal belong to the whole process, so the cases that need one run in a
/// process of their own and no other test meets it. `test` is the path that the test run prints, `atomic_file::disk_failure_tests::x`.
#[cfg(unix)]
pub fn run_child(test: &str, folder: &Path) -> Ended {
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt as _;
    let exe = std::env::current_exe().expect("the test binary");
    let out = std::process::Command::new(exe)
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, folder)
        .output()
        .expect("the child starts");
    Ended {
        success: out.status.success(),
        signal: out.status.signal(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// `run_child` for a test that must pass in the child: told with what the child printed when it does not, and when it ran nothing.
#[cfg(unix)]
pub fn run_child_to_pass(test: &str, folder: &Path) {
    let ended = run_child(test, folder);
    assert!(ended.success, "the child failed:\n{}\n{}", ended.stdout, ended.stderr);
    assert!(ended.stdout.contains("1 passed"), "the child did not run the test: {}", ended.stdout);
}

/// Makes a write that is more than `limit` bytes fail with the system's own error (`EFBIG`), as a full disk fails it, and not with the
/// signal that ends the process (`SIGXFSZ` is let go of). For the whole process: only in a child (`run_child`).
#[cfg(unix)]
pub fn limit_files_to(limit: u64) {
    // SAFETY: `signal` and `setrlimit` are given plain values; the child that calls this ends with its test.
    unsafe {
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        let both = libc::rlimit { rlim_cur: limit as libc::rlim_t, rlim_max: limit as libc::rlim_t };
        assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &both), 0, "the limit is set");
    }
}

/// A folder for the test's own files, empty.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-atomic-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A program that is looking at a file that was just made, as a virus scanner does (Windows alone): the first file in `folder` whose name `is_it` accepts is opened for reading, with reading and writing
/// shared and taking away not, so that it can be neither renamed nor deleted until the file that is given back is dropped.
#[cfg(windows)]
pub fn hold_a_piece(folder: &Path, is_it: impl Fn(&str) -> bool) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const SHARE_READ_AND_WRITE: u32 = 1 | 2;
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_it(name))
        .collect();
    names.sort();
    let name = names.first().unwrap_or_else(|| panic!("there is no file in {} to hold", folder.display()));
    std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ_AND_WRITE).open(folder.join(name)).expect("the file is opened to be held")
}

/// Whether this process is root, which no file mode stops: a test that needs a mode to refuse a write has nothing to show then.
#[cfg(unix)]
pub fn is_root() -> bool {
    // SAFETY: geteuid takes nothing and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// Temporary files that a write left in a folder: the names that the writers have given the file that is made beside the real one.
#[cfg(unix)]
fn leftovers(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| [".part", ".tmp", ".new"].iter().any(|end| name.ends_with(end)) || name.contains(".cursio-new"))
        .collect()
}

/// What a link at `path` becomes under a writer, in the three shapes that a person's dotfiles give it. `save` makes the writer write
/// at `path` (it does not say if it failed: a writer that is told to write over a folder is asked only not to panic, and its own test
/// says what the error is); `old` is what is in the file that the first link points at, and must be something that the writer can
/// read and that is not what `save` writes. `path` is where the writer writes, and is not there yet (its folder is made here). After
/// each of the three the link must be the link that it was:
/// - to a file that is there: the file has what was saved (and the link reads it),
/// - to a file that is not there, in a folder that is not there either: the file is made where the link points,
/// - to a folder: nothing is made in the folder.
///
/// And no temporary file is left in either folder.
#[cfg(unix)]
pub fn links_stay_links(path: &Path, old: &[u8], mut save: impl FnMut()) {
    use crate::os_fs::symlink;
    let dir = path.parent().expect("a writer's file is in a folder");
    std::fs::create_dir_all(dir).unwrap();
    let theirs = dir.join("dotfiles");
    let is_link_to = |to: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) && std::fs::read_link(path).is_ok_and(|now| now == to);

    std::fs::create_dir_all(&theirs).unwrap();
    let real = theirs.join("real");
    std::fs::write(&real, old).unwrap();
    symlink(&real, path).unwrap();
    save();
    assert!(is_link_to(&real), "a link to a file that is there was replaced by a file");
    let new = std::fs::read(&real).unwrap();
    assert!(!new.is_empty() && new != old, "the file that the link points at has what was saved: {:?}", String::from_utf8_lossy(&new));
    assert_eq!(std::fs::read(path).unwrap(), new, "and the link reads it");

    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(&real).unwrap();
    let nowhere = theirs.join("not-yet").join("real");
    symlink(&nowhere, path).unwrap();
    save();
    assert!(is_link_to(&nowhere), "a link to a file that is not there was replaced by a file");
    assert!(std::fs::read(&nowhere).is_ok_and(|bytes| !bytes.is_empty()), "the file is made where the link points");

    std::fs::remove_file(path).unwrap();
    let a_folder = theirs.join("a-folder");
    std::fs::create_dir_all(&a_folder).unwrap();
    symlink(&a_folder, path).unwrap();
    save();
    assert!(is_link_to(&a_folder), "a link to a folder was replaced by a file");
    assert_eq!(std::fs::read_dir(&a_folder).unwrap().count(), 0, "nothing was made in the folder that the link points at");

    let left: Vec<String> = [dir, &theirs, &theirs.join("not-yet")].into_iter().flat_map(leftovers).collect();
    assert!(left.is_empty(), "temporary files were left: {left:?}");
}
