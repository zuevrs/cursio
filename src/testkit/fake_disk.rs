//! Tests only: a disk that is none, for what the program asks of the files that words name (`stuck_disk::files_among`).
//!
//! A test puts a `FakeDisk` on its thread, and every question that a look of that thread hands to a thread of the disk's own is answered here and not by the system: the path is written down, in the order
//! it was asked, and said to be a file when the test gave it as one. Nothing is ever given to the system, so a made-up share, a drive that is not there and a folder that no test may reach are asked about as
//! freely as a path of a scratch folder, and what the program asked is what the test reads back (`asked`). The computers and the drives of such a test are made up, and no name in it is looked up.
//!
//! A look is made on the thread of the test (or of the window) and read on another: the stand-in is taken on the first (`here`) and goes along with the question. A thread that has put none on is
//! asked of the system, as it always was. The wait (`slow_disk`, `held_disk`) is the one that those make, so a slow share is as slow with a stand-in as it is with a folder.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What the stand-in holds and what it was asked.
#[derive(Default)]
struct Book {
    /// The paths that are files here.
    files: Vec<PathBuf>,
    /// What was asked, in the order it came, each as the look gave it.
    asked: Vec<PathBuf>,
}

thread_local! {
    /// The stand-in that the looks of this thread are answered by, while a `FakeDisk` is held on it.
    static HERE: RefCell<Option<Arc<Mutex<Book>>>> = const { RefCell::new(None) };
}

fn locked(book: &Mutex<Book>) -> MutexGuard<'_, Book> {
    book.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A disk that holds the files a test gave it, for the looks of the thread that holds it, until it is dropped.
pub struct FakeDisk {
    book: Arc<Mutex<Book>>,
}

impl FakeDisk {
    /// A disk with `files` in it and nothing else: a path is a file when it is one of them as Windows spells them (`os_fs::same_place`), and is none for any other word.
    pub fn with_files<P: AsRef<Path>>(files: impl IntoIterator<Item = P>) -> FakeDisk {
        let book = Arc::new(Mutex::new(Book { files: files.into_iter().map(|file| file.as_ref().to_path_buf()).collect(), asked: Vec::new() }));
        HERE.with(|here| *here.borrow_mut() = Some(book.clone()));
        FakeDisk { book }
    }

    /// A file that comes to be there.
    pub fn holds(&self, file: impl AsRef<Path>) {
        locked(&self.book).files.push(file.as_ref().to_path_buf());
    }

    /// Everything that was asked since the disk was put on, in the order it came.
    pub fn asked(&self) -> Vec<PathBuf> {
        locked(&self.book).asked.clone()
    }

    /// What was asked since the last call, in the order it came.
    pub fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut locked(&self.book).asked)
    }
}

impl Drop for FakeDisk {
    fn drop(&mut self) {
        HERE.with(|here| *here.borrow_mut() = None);
    }
}

/// What reads for a look that was made on a thread that holds a disk: the way to the same book from the thread of the disk's own.
pub(crate) struct Reader(Arc<Mutex<Book>>);

impl Reader {
    /// Whether `path` is a file: written down, and answered from what the test gave.
    pub(crate) fn is_file(&self, path: &Path) -> bool {
        let mut book = locked(&self.0);
        book.asked.push(path.to_path_buf());
        book.files.iter().any(|file| crate::os_fs::same_place(file, path))
    }
}

/// The stand-in of the thread that asks, where it holds one.
pub(crate) fn here() -> Option<Reader> {
    HERE.with(|here| here.borrow().clone()).map(Reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// What the system was asked, by a look that has a stand-in on its thread: nothing.
    static SYSTEM_ASKED: AtomicUsize = AtomicUsize::new(0);

    fn the_system(_: &Path) -> bool {
        SYSTEM_ASKED.fetch_add(1, Ordering::SeqCst);
        false
    }

    /// A folder and a file of a drive of this machine that is made up for the test, in the spelling that the system has: no test puts a real folder in its way.
    fn made_up(tail: &str) -> PathBuf {
        if cfg!(windows) { PathBuf::from(format!(r"C:\fake-disk-{}\{tail}", std::process::id())) } else { PathBuf::from(format!("/fake-disk-{}/{tail}", std::process::id())) }
    }

    #[test]
    fn a_look_is_answered_by_the_stand_in_and_every_path_it_reads_is_written_down_in_order() {
        let (folder, there, gone) = (made_up("proj"), made_up("proj/src/a.rs"), made_up("proj/src/gone.rs"));
        let disk = FakeDisk::with_files([&there]);
        let before = SYSTEM_ASKED.load(Ordering::SeqCst);
        let groups = [(folder.clone(), vec![there.clone(), gone.clone()])];
        let told = crate::stuck_disk::files_among("fake-disk", &groups, the_system);
        assert_eq!(told, [[Some(true), Some(false)]], "the file that the test gave is there and the other is not");
        assert_eq!(disk.asked(), [there, gone], "each path that a thread of the disk's own read, in the order it was asked");
        assert_eq!(SYSTEM_ASKED.load(Ordering::SeqCst), before, "and the system was asked of none");
        assert_eq!(disk.take().len(), 2);
        assert!(disk.take().is_empty() && disk.asked().is_empty(), "what was told is told once");
    }

    #[cfg(windows)]
    #[test]
    fn a_share_and_a_drive_that_are_made_up_are_asked_of_the_stand_in_and_never_of_the_network() {
        let host = format!("fake-disk-{}", std::process::id());
        let share = format!(r"\\{host}\share\a.rs");
        let (mapped, long) = (r"Z:\fake-disk\a.rs".to_string(), format!(r"\\?\UNC\{host}\share\b.rs"));
        let disk = FakeDisk::with_files([share.as_str()]);
        let before = SYSTEM_ASKED.load(Ordering::SeqCst);
        let groups = [(PathBuf::from(format!(r"\\{host}\share")), vec![PathBuf::from(&share), PathBuf::from(&mapped), PathBuf::from(&long)])];
        let told = crate::stuck_disk::files_among("fake-disk-share", &groups, the_system);
        assert_eq!(told, [[Some(true), Some(false), Some(false)]]);
        assert_eq!(disk.asked(), [share, mapped, long].map(PathBuf::from), "a path of a share is written down as it was spelled");
        assert_eq!(SYSTEM_ASKED.load(Ordering::SeqCst), before, "and the system, which would go to the network for it, was asked of none");
    }

    #[test]
    fn the_stand_in_is_the_one_of_the_thread_that_made_the_look_and_ends_with_the_disk() {
        let file = made_up("proj/a.rs");
        let disk = FakeDisk::with_files([&file]);
        let beside = std::thread::spawn(|| crate::testkit::fake_disk::here().is_some()).join().expect("the thread ends");
        assert!(!beside, "a thread that put none on is asked of the system, as it always was");
        assert!(here().is_some());
        drop(disk);
        assert!(here().is_none(), "a disk that is dropped is let go");
    }

    #[test]
    fn a_question_that_is_held_is_as_slow_with_a_stand_in_as_a_folder_is_and_the_look_does_not_wait_for_it() {
        let (folder, file) = (made_up("slow"), made_up("slow/a.rs"));
        let disk = FakeDisk::with_files([&file]);
        let held = crate::stuck_disk::held_disk("fake-disk-slow", &folder);
        crate::stuck_disk::QUICK_HERE.with(|quick| quick.set(crate::stuck_disk::PATIENCE_QUICK));
        let began = std::time::Instant::now();
        let groups = [(folder.clone(), vec![file.clone()])];
        let told = crate::stuck_disk::files_among("fake-disk-slow", &groups, the_system);
        assert_eq!(told, [[None]], "a share that has not said is not known to hold the file");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the look went on without it");
        held.let_go();
        crate::stuck_disk::until_said("fake-disk-slow", &folder, 1);
        let late = crate::stuck_disk::files_among_as_last_said("fake-disk-slow", &groups, the_system);
        assert_eq!(late, [[Some(true)]], "what the share said late is told once it has said it, and was read by the stand-in");
        assert_eq!(disk.asked(), [file], "and it was asked once");
    }
}
