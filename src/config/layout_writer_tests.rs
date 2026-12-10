//! The thread that writes the layout (b1626): the window that hands a layout over is not waited for, the newest of the layouts handed over is
//! what the file holds at the end, and a write that did not go through is told. The writes of these tests are stand-ins that wait for the
//! test to let them go, so that what is asked is not a matter of how fast the disk is; the last test writes real files.

use super::layout_writer::Writer;
use super::*;
use std::path::Path;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

/// A layout that is told from the others by the pane in front.
fn layout(active: usize) -> State {
    State { active, ..State::default() }
}

fn place(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("cursio-writer-{name}-{}", std::process::id())).join("state.json")
}

const A_WHILE: Duration = Duration::from_secs(10);

/// A writer whose writes wait to be let go, one `release` for each (a write that no one lets go gives up after a while), and say what they
/// were given when they begin: the file and the pane in front. The first `fails` writes do not go through.
struct Gated {
    writer: Writer,
    began: mpsc::Receiver<(PathBuf, usize)>,
    release: mpsc::Sender<()>,
}

fn gated(fails: usize) -> Gated {
    let (began_tx, began) = mpsc::channel();
    let (release, release_rx) = mpsc::channel::<()>();
    let release_rx = Mutex::new(release_rx);
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let writer = Writer::new(move |path, state| {
        began_tx.send((path.to_path_buf(), state.active)).unwrap();
        // A caller that is held up by the write is told by the test as a failure, and not as a test that never ends.
        let _ = release_rx.lock().unwrap().recv_timeout(A_WHILE);
        if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < fails { Err(std::io::Error::other("the disk said no")) } else { Ok(()) }
    });
    Gated { writer, began, release }
}

#[test]
fn the_window_that_hands_a_layout_over_is_not_waited_for_while_it_is_written() {
    let gate = gated(0);
    let path = place("not-waited-for");
    let at = Instant::now();
    gate.writer.hand_over(path.clone(), layout(1));
    let handed_over_in = at.elapsed();
    // The write has begun and is held; the window is on with what it does.
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap(), (path.clone(), 1));
    assert!(handed_over_in < crate::testkit::slack_for(Duration::from_secs(2)), "the caller waited {handed_over_in:?} for a write that was held");
    let at = Instant::now();
    for active in 2..6 {
        gate.writer.hand_over(path.clone(), layout(active));
    }
    assert!(at.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the caller waited for the write of the layouts that came after");
    assert!(!gate.writer.wait(Duration::from_millis(50)), "the writer said it was done with a write that was held");
    gate.release.send(()).unwrap();
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
}

#[test]
fn of_the_layouts_handed_over_while_one_is_written_only_the_newest_is_written_after_it() {
    let gate = gated(0);
    let path = place("newest-only");
    gate.writer.hand_over(path.clone(), layout(1));
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap().1, 1);
    for active in 2..=9 {
        gate.writer.hand_over(path.clone(), layout(active));
    }
    gate.release.send(()).unwrap();
    // The one that comes next is the last of the eight that were handed over, and nothing else is written after it.
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap().1, 9, "a layout that a newer one took the place of was written");
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(gate.began.try_recv().is_err(), "more than the first and the newest were written");
}

#[test]
fn each_file_has_its_own_newest_layout() {
    let gate = gated(0);
    let (one, other) = (place("each-one"), place("each-other"));
    gate.writer.hand_over(one.clone(), layout(1));
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap(), (one.clone(), 1));
    gate.writer.hand_over(other.clone(), layout(7));
    gate.writer.hand_over(one.clone(), layout(2));
    gate.writer.hand_over(other.clone(), layout(8));
    for _ in 0..3 {
        gate.release.send(()).unwrap();
    }
    assert!(gate.writer.wait(A_WHILE));
    let mut written: Vec<(PathBuf, usize)> = gate.began.try_iter().collect();
    written.sort();
    let mut wanted = vec![(one, 2), (other, 8)];
    wanted.sort();
    assert_eq!(written, wanted);
}

#[test]
fn what_is_waited_for_is_waited_for_no_longer_than_it_is_told() {
    let gate = gated(0);
    gate.writer.hand_over(place("bounded"), layout(1));
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap().1, 1);
    let at = Instant::now();
    assert!(!gate.writer.wait(Duration::from_millis(120)));
    let waited = at.elapsed();
    assert!(waited >= Duration::from_millis(100) && waited < crate::testkit::slack_for(Duration::from_secs(5)), "waited {waited:?}");
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    // Nothing was handed over, and nothing is waited for.
    assert!(Writer::new(|_, _| Ok(())).wait(Duration::ZERO));
}

#[test]
fn a_write_that_did_not_go_through_is_told_until_another_layout_is_handed_over() {
    let gate = gated(1);
    let path = place("failed");
    assert!(!gate.writer.failed(&path));
    gate.writer.hand_over(path.clone(), layout(1));
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(gate.writer.failed(&path), "the write that failed was not told");
    assert!(!gate.writer.failed(&place("failed-another-file")));
    gate.writer.hand_over(path.clone(), layout(2));
    assert!(!gate.writer.failed(&path), "the failure of the layout before is told of the one that is being written");
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(!gate.writer.failed(&path), "a write that went through is told as one that failed");
}

#[test]
fn a_write_that_panics_does_not_end_the_thread_that_writes() {
    let wrote = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&wrote);
    let writer = Writer::new(move |_, state| {
        assert_ne!(state.active, 1, "a write that panics, on purpose");
        seen.store(state.active, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    });
    let path = place("panics");
    writer.hand_over(path.clone(), layout(1));
    assert!(writer.wait(A_WHILE));
    assert!(writer.failed(&path));
    writer.hand_over(path.clone(), layout(2));
    assert!(writer.wait(A_WHILE));
    assert_eq!(wrote.load(std::sync::atomic::Ordering::SeqCst), 2, "the layout after the panic was not written");
    assert!(!writer.failed(&path));
}

#[test]
fn the_file_holds_the_newest_layout_that_was_handed_over_when_the_writer_is_done() {
    let path = place("real");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    let writer = Writer::new(|path, state| state.save_to(path));
    for active in 0..30 {
        writer.hand_over(path.clone(), layout(active));
    }
    assert!(writer.wait(A_WHILE), "the writes were not done in time");
    assert!(!writer.failed(&path));
    assert_eq!(in_front_in(&path), 29, "the file does not hold the newest layout");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The pane in front, as the file at `path` says it.
fn in_front_in(path: &Path) -> u64 {
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    written["active"].as_u64().unwrap()
}

#[test]
fn what_the_window_thread_pays_for_a_save_is_the_handing_over_and_the_file_has_the_newest_at_the_end() {
    // The writer of the window, with the disk of this machine: the layouts of a small window and of one with many projects.
    let path = place("window-cost");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    let big = |active: usize| State { active, projects: (0..3000).map(|n| PathBuf::from(format!("/work/project-{n}"))).collect(), ..State::default() };
    let best_of_nine = |make: &dyn Fn(usize) -> State, first: usize| {
        (0..9)
            .map(|round| {
                let state = make(first + round);
                let began = Instant::now();
                super::layout_writer::hand_over(path.clone(), state.clone());
                drop(state);
                began.elapsed()
            })
            .min()
            .unwrap()
    };
    let small_cost = best_of_nine(&layout, 100);
    let big_cost = best_of_nine(&big, 200);
    eprintln!("hand over a layout, best of 9: {small_cost:?} for a small one, {big_cost:?} for one of 3000 projects");
    // A save is written in most of a second on a disk that a virus scanner watches; handing it over is a lock and a move.
    assert!(small_cost < crate::testkit::slack_for(Duration::from_millis(100)), "handing a small layout over took {small_cost:?}");
    assert!(big_cost < crate::testkit::slack_for(Duration::from_millis(100)), "handing a big layout over took {big_cost:?}");
    super::layout_writer::hand_over(path.clone(), layout(300));
    assert!(super::layout_writer::wait(Duration::from_secs(60)), "the writes were not done in time");
    assert_eq!(in_front_in(&path), 300, "the file does not hold the newest layout that was handed over");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_save_that_waits_is_written_after_the_write_in_the_middle_and_takes_the_place_of_what_waits() {
    let gate = gated(0);
    let path = place("waits");
    gate.writer.hand_over(path.clone(), layout(1));
    assert_eq!(gate.began.recv_timeout(A_WHILE).unwrap().1, 1);
    gate.writer.hand_over(path.clone(), layout(2));
    std::thread::scope(|scope| {
        let saving = scope.spawn(|| gate.writer.write_and_wait(path.clone(), layout(3)));
        // The save that waits has handed its layout over once it is the one that waits to be written.
        let until = Instant::now() + A_WHILE;
        while gate.writer.waiting_in_front(&path) != Some(3) {
            assert!(Instant::now() < until, "the save that waits did not hand its layout over");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!saving.is_finished(), "the save returned before the disk was done with the write in the middle");
        gate.release.send(()).unwrap();
        gate.release.send(()).unwrap();
        saving.join().unwrap().expect("the write went through");
    });
    // The layout in the middle, and then the newest: the one that waited and was older than the save was never written.
    assert_eq!(gate.began.try_iter().map(|(_, active)| active).collect::<Vec<_>>(), vec![3]);
    assert!(gate.writer.wait(A_WHILE));
}

#[test]
fn a_save_that_waits_is_told_the_error_that_the_disk_gave() {
    let gate = gated(1);
    gate.release.send(()).unwrap();
    let error = gate.writer.write_and_wait(place("told"), layout(1)).expect_err("the write did not go through");
    assert_eq!((error.kind(), error.to_string()), (std::io::ErrorKind::Other, "the disk said no".to_string()));
    gate.release.send(()).unwrap();
    gate.writer.write_and_wait(place("told"), layout(2)).expect("the layout after it was written");
}

#[test]
fn a_wait_with_no_end_to_it_is_a_wait_with_no_limit() {
    assert!(Writer::new(|_, _| Ok(())).wait(Duration::MAX));
}

#[test]
fn a_failed_write_is_told_once_and_again_only_after_a_write_has_gone_through() {
    let gate = gated(2);
    let path = place("told-once");
    // The first write fails, and is told, once.
    gate.writer.hand_over(path.clone(), layout(1));
    gate.began.recv_timeout(A_WHILE).unwrap();
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(gate.writer.failure_to_tell(&path).is_some(), "the failure is there to be told");
    assert!(gate.writer.failure_to_tell(&path).is_none(), "and told once");
    // The second fails the same way: it is the same trouble, and the window has said it.
    gate.writer.hand_over(path.clone(), layout(2));
    gate.began.recv_timeout(A_WHILE).unwrap();
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(gate.writer.failed(&path));
    assert!(gate.writer.failure_to_tell(&path).is_none(), "the same trouble is not told again at every change");
    // A write that goes through ends the trouble; the next one that fails is a new one, and is told.
    gate.writer.hand_over(path.clone(), layout(3));
    gate.began.recv_timeout(A_WHILE).unwrap();
    gate.release.send(()).unwrap();
    assert!(gate.writer.wait(A_WHILE));
    assert!(gate.writer.failure_to_tell(&path).is_none(), "nothing failed");
    let failing = Writer::new(|_, _| Err(std::io::Error::from(std::io::ErrorKind::StorageFull)));
    failing.hand_over(path.clone(), layout(4));
    assert!(failing.wait(A_WHILE));
    assert_eq!(failing.failure_to_tell(&path).map(|(kind, _)| kind), Some(std::io::ErrorKind::StorageFull));
}

#[test]
fn what_a_failed_write_says_is_what_a_person_can_mend() {
    use super::layout_writer::failure_words_for_test as words;
    assert_eq!(words(std::io::ErrorKind::StorageFull, "No space left on device (os error 28)"), "the disk is full");
    assert_eq!(words(std::io::ErrorKind::ReadOnlyFilesystem, "Read-only file system (os error 30)"), "the disk is read-only");
    assert_eq!(words(std::io::ErrorKind::PermissionDenied, "Permission denied (os error 13)"), "permission was denied");
    assert_eq!(words(std::io::ErrorKind::Other, "The write of the layout stopped in the middle"), "the write of the layout stopped in the middle");
    assert_eq!(words(std::io::ErrorKind::Other, "Input/output error (os error 5)"), "input/output error");
}
