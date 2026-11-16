//! The turn to change the files of a folder (`install::hold`) is not asked for twice by the thread that has it: a writer that holds the
//! turn of a folder and then calls another writer of a file in that folder (the ledger of the Library beside an agent's file) would
//! otherwise wait for itself the whole of `HOLD_WAIT` and then go on without any turn at all. It says that it holds the turn
//! already, and does not wait (b47). A thread that does not have it still waits, as before. Every file is in a folder of the test's own.

use super::files_tests::turn_within;
use super::*;
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-hold-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_second_hold_of_a_folder_in_the_thread_that_has_it_does_not_wait_for_itself() {
    let dir = folder("itself");
    let file = dir.join("settings.json");
    let first = hold(&file);
    // The second is given no patience at all: a hold that had to wait for the turn would give up at once and say so, and one that knows the turn to be
    // its thread's own neither waits nor gives up. That is what is looked at, and not how long a hold took (the first makes the file that stands for the
    // folder, and on a Windows with a program that looks at every new file that takes a second).
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let second = hold_for(&file, Duration::ZERO, |words| said.borrow_mut().push(words.to_string()));
    assert!(said.borrow().is_empty(), "the second hold waited for the turn that this very thread has, and gave up: {:?}", said.borrow());
    assert!(!first.by_itself() && second.by_itself(), "the second one does not say that the turn is its own thread's already");
    drop(second);
    drop(first);
    // Let go of both, the folder's turn is free for whoever asks: it is asked for until it is given, for as long as a busy machine may take.
    assert!(turn_within(&dir, Duration::from_secs(10)).is_some(), "the turn was not free after both were let go");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_thread_still_waits_for_the_turn_and_the_second_hold_that_ends_does_not_give_it_up() {
    let dir = folder("others");
    let file = dir.join("settings.json");
    let first = hold(&file);
    drop(hold(&file));
    let (told, heard) = std::sync::mpsc::channel();
    let (ready, going) = std::sync::mpsc::channel();
    let there = file.clone();
    let other = std::thread::spawn(move || {
        ready.send(()).unwrap();
        let _turn = hold(&there);
        told.send(()).unwrap();
    });
    // The 300 ms are counted from the moment the other thread is running, not from when it was asked for: a thread that is slow to start
    // on a busy machine must not make the wait look short.
    going.recv().unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "another thread had the turn while this one still held it");
    drop(first);
    heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(4))).expect("the turn was not given when the thread that had it let go");
    other.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// b959: a writer whose wait for the turn is over goes on with no turn, as it always did, and now says so: one line, in words that name no file and no folder
/// of a person's. A hold that has the turn says nothing, and neither does one for a folder that is not there (nobody's turn to wait for). The wait is given
/// short here and the line is what `say` is told, so that the test neither waits for the 5 s of `HOLD_WAIT` nor writes in a log that other tests share.
#[test]
fn a_hold_that_gave_up_waiting_says_so_once_and_one_that_had_the_turn_or_had_none_to_wait_for_says_nothing() {
    let dir = folder("gave-up");
    let file = dir.join("thread-usage.json");
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let say = |words: &str| said.borrow_mut().push(words.to_string());
    // The turn is another's: a `flock` belongs to the open file description, so a second descriptor of this very thread is refused as another program's would be.
    let other = hold_within(&dir, Duration::from_secs(1)).expect("the first one has the turn");
    let held = hold_for(&file, Duration::from_millis(150), say);
    assert!(!held.by_itself(), "it was not a turn that this thread had already");
    assert_eq!(said.borrow().len(), 1, "one line for a hold that gave up: {:?}", said.borrow());
    let words = said.borrow()[0].clone();
    assert!(words.contains("went on without it") && words.contains("another program held the folder"), "{words}");
    assert!(
        !words.contains(dir.to_str().unwrap()) && !words.contains("thread-usage") && !words.contains('\n'),
        "no folder and no file of a person's, and one line: {words}"
    );
    // It went on with no turn, and a hold that has none is not listed: the next hold of this thread waits for the turn as it does for any.
    drop(held);
    drop(other);
    said.borrow_mut().clear();
    let held = hold_for(&file, crate::testkit::slack_for(Duration::from_secs(10)), say);
    assert!(said.borrow().is_empty(), "a hold that had the turn said {:?}", said.borrow());
    drop(held);
    // A folder that is not there is nobody's turn.
    let held = hold_for(&dir.join("nowhere").join("x.json"), Duration::from_secs(5), say);
    assert!(said.borrow().is_empty(), "a folder that is not there said {:?}", said.borrow());
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
}

/// b989: the same, through the real way out: `hold_for` with `window_log::note`, which the test above replaces by a closure so that nothing is written. A hold that
/// gave up writes ONE line into the window's log and one that had the turn writes none. The log is the test home of this process, which every other test writes
/// into as well, so the lines are counted by their words, and the wait of 0.3 s is one that no other test here gives.
#[test]
fn a_hold_that_gave_up_writes_one_line_into_the_window_log_and_one_that_had_the_turn_writes_none() {
    let dir = folder("log-line");
    let file = dir.join("thread-usage.json");
    // The log's own folder is made by the first line that is written into it, and a line for a folder that is not there is dropped.
    std::fs::create_dir_all(crate::window_log::path().parent().expect("the log has a folder")).unwrap();
    let lines = || {
        let log = std::fs::read_to_string(crate::window_log::path()).unwrap_or_default();
        log.lines().filter(|line| line.contains("waited 0.3 s for its turn and went on without it")).count()
    };
    let before = lines();
    let other = hold_within(&dir, Duration::from_secs(1)).expect("the first one has the turn");
    drop(hold_for(&file, Duration::from_millis(300), crate::window_log::note));
    assert_eq!(lines() - before, 1, "a hold that gave up wrote {} lines into the log, and not one", lines() - before);
    drop(other);
    drop(hold_for(&file, Duration::from_millis(300), crate::window_log::note));
    assert_eq!(lines() - before, 1, "a hold that had the turn wrote a line as well");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The folder is the turn, however it is called (`turn_id`: the device and the inode of a Unix, a hash of the whole real path on a Windows): two names
/// of one folder are one turn, a folder in it is another, and a folder that is not there has none to wait for.
#[test]
fn two_names_of_one_folder_are_one_turn_and_a_folder_that_is_not_there_has_none() {
    let dir = folder("names");
    let inner = dir.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let id = turn_id(&dir);
    assert!(id.is_some(), "a folder that is there has an id");
    assert_eq!(turn_id(&dir.join(".")), id, "`.` is the folder");
    assert_eq!(turn_id(&inner.join("..")), id, "`..` of a folder in it is the folder");
    assert_ne!(turn_id(&inner), id, "a folder in it is not the folder");
    assert_eq!(turn_id(&dir.join("nowhere")), None, "a folder that is not there has no id");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Windows names a folder in any case, and the real path that `turn_id` is made of is the same for all of them.
#[cfg(windows)]
#[test]
fn a_folder_named_in_another_case_is_the_same_turn_on_windows() {
    let dir = folder("case");
    let loud = PathBuf::from(dir.to_string_lossy().to_uppercase());
    assert!(turn_id(&dir).is_some(), "the folder is there");
    assert_eq!(turn_id(&loud), turn_id(&dir), "{} and {} are one folder", dir.display(), loud.display());
    // And the second name is the same turn for a writer, not only for the list: it waits for the first.
    let first = hold_within(&dir, Duration::from_secs(1)).expect("the first one has the turn");
    assert!(hold_within(&loud, Duration::from_millis(100)).is_none(), "the same folder in other letters was given its turn as well");
    drop(first);
    assert!(hold_within(&loud, crate::testkit::slack_for(Duration::from_secs(10))).is_some(), "the turn was not free when the first was let go of");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The turn is a lock and nothing is made in the folder for it: the folder may be an agent's own, and a file in it would be one that the agent did not make
/// (on a Windows, which cannot lock a folder, the lock is on a file of Cursio's own that stands for the folder: `open_turn`).
#[test]
fn the_turn_of_a_folder_makes_nothing_in_the_folder() {
    let dir = folder("nothing-made");
    let held = hold(&dir.join("settings.json"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "a file was made in the folder while the turn was held");
    drop(held);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "a file was left in the folder when the turn was let go of");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn folders_that_are_not_the_same_are_not_the_same_turn() {
    let (a, b) = (folder("a"), folder("b"));
    let first = hold(&a.join("x.json"));
    // The turn of `a` is held, and the turn of `b` is given all the same. It is asked for until it is given, and what is looked at is that it is given and
    // not how long that took (on a Windows with a program that looks at every new file, the file that stands for a folder takes a second to make).
    // The turn of `a`, asked for with no patience, is not given: the two are not one turn.
    let second = turn_within(&b, Duration::from_secs(10));
    assert!(second.is_some(), "the turn of a folder was not given while the turn of another was held");
    assert!(hold_within(&a, Duration::ZERO).is_none(), "the turn of a folder was given while it was held");
    drop((first, second));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}
