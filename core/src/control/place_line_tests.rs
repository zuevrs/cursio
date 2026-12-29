//! The order in which the starts that wait for a place go (`place_line`): the tickets are files in a folder that each test gives its own, so no server, no second process and no clock are
//! needed. A start of another process or thread is one more `Turn` with another thread's number; a start whose process is gone is a ticket that names a process number that no process has.

use super::place_line::{Order, Turn, order_of};
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The number of this process: the tickets of the other "starts" of a test are made by threads of a process that is there.
fn here() -> u32 {
    std::process::id()
}

/// A process number that no process has (the system's numbers stop below it), as the ticket of a start that has ended names it.
const GONE: u32 = u32::MAX;

/// What stands in the folder, sorted; none when there is no folder.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// When a start of this process may have laid its ticket at the very earliest, in milliseconds: just after the process began, as no ticket is laid before its process is there. Mended to the new fact:
/// the tickets of "starts" of this process that were put there by hand came at 1 and 2 milliseconds after 1970, and a ticket that names a process that began after the ticket was laid is the
/// number of another program (`owner_is_gone`), so they are laid after the process began now.
fn soon_after_it_began() -> u64 {
    crate::procinfo::started_secs(here() as crate::os_process::Pid).map_or(1, |began| began * 1000 + 1)
}

/// A ticket of another start, put there by hand: it came at `arrival` (milliseconds), from the process `pid` and its thread `thread`.
fn ticket(folder: &Path, arrival: u64, pid: u32, thread: u32) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let path = folder.join(format!("{arrival:016}-{pid}-{thread}"));
    std::fs::File::create(&path).unwrap();
    path
}

#[test]
fn a_start_that_finds_no_one_waiting_goes_and_lays_no_ticket() {
    let scratch = Scratch::new("place-line-alone");
    let folder = scratch.path().join("7");
    let mut turn = Turn::at(folder.clone(), here(), "1");
    assert!(turn.may_go());
    assert_eq!(turn.ahead(), 0);
    assert!(names(&folder).is_empty(), "a start that finds its place free is not in the line");
    turn.leave();
    assert!(names(&folder).is_empty());
}

#[test]
fn the_start_that_asked_first_goes_first_and_one_that_comes_later_stands_behind_it() {
    let scratch = Scratch::new("place-line-order");
    let folder = scratch.path().join("7");
    let mut first = Turn::at(folder.clone(), here(), "1");
    let mut second = Turn::at(folder.clone(), here(), "2");
    assert!(first.may_go());
    first.refused();
    assert_eq!(names(&folder).len(), 1, "the first start that is refused holds a ticket");
    assert!(!second.may_go(), "a start that finds another waiting stands behind it, though no place was refused to it yet");
    assert_eq!(second.ahead(), 1);
    assert_eq!(names(&folder).len(), 2);
    // The second looks again and again, and is not the first while the first holds its ticket: the place that frees is the first's.
    assert!(!second.may_go());
    assert!(first.may_go());
    assert_eq!(first.ahead(), 0);
    first.leave();
    assert!(second.may_go(), "when the first has gone the second is the first");
    assert_eq!(second.ahead(), 0);
    second.leave();
    assert!(!folder.exists(), "the folder goes with the last ticket");
}

#[test]
fn three_starts_that_wait_go_in_the_order_they_came() {
    let scratch = Scratch::new("place-line-three");
    let folder = scratch.path().join("7");
    let mut starts: Vec<Turn> = (1..=3).map(|thread| Turn::at(folder.clone(), here(), &thread.to_string())).collect();
    assert!(starts[0].may_go());
    starts[0].refused();
    assert!(!starts[1].may_go());
    assert!(!starts[2].may_go());
    assert_eq!((starts[1].ahead(), starts[2].ahead()), (1, 2));
    // Each time a place frees, every start that still waits looks, and only the first of them is let to try; it goes, and the next is the first.
    let mut waiting: Vec<usize> = vec![0, 1, 2];
    let mut went: Vec<usize> = Vec::new();
    while !waiting.is_empty() {
        let those_that_may: Vec<usize> = waiting.iter().copied().filter(|&at| starts[at].may_go()).collect();
        assert_eq!(those_that_may.len(), 1, "one start only is let to try for the place that frees: {waiting:?}");
        let at = those_that_may[0];
        went.push(at);
        starts[at].leave();
        waiting.retain(|&other| other != at);
    }
    assert_eq!(went, vec![0, 1, 2]);
    assert!(!folder.exists());
}

#[test]
fn a_start_holds_its_turn_from_one_wait_to_the_next() {
    let scratch = Scratch::new("place-line-hold");
    let folder = scratch.path().join("7");
    let mut before_the_worktree = Turn::at(folder.clone(), here(), "1");
    assert!(before_the_worktree.may_go());
    before_the_worktree.refused();
    // The command that waited for a place now makes its Worktree; the start itself is a second wait of the same process and thread, which is a turn of its own that finds the ticket.
    let mut the_start = Turn::at(folder.clone(), here(), "1");
    let mut another = Turn::at(folder.clone(), here(), "2");
    assert!(!another.may_go(), "a start that asked later does not go in front of it while its Worktree is made");
    assert!(the_start.may_go(), "the start finds the turn that the first wait took");
    assert_eq!(names(&folder).len(), 2, "and lays no second ticket");
    the_start.leave();
    assert!(another.may_go());
    another.leave();
    assert!(!folder.exists());
}

#[test]
fn the_ticket_of_a_start_that_is_gone_or_has_stopped_looking_is_taken_away_by_whoever_finds_it() {
    let scratch = Scratch::new("place-line-stale");
    let folder = scratch.path().join("7");
    let gone = ticket(&folder, 1, GONE, 1);
    let silent = ticket(&folder, soon_after_it_began() + 1, here(), 8);
    std::fs::File::options().write(true).open(&silent).unwrap().set_modified(SystemTime::now() - Duration::from_secs(10 * 60)).unwrap();
    // A file that is no ticket is nobody's to take away, and holds nobody up.
    std::fs::write(folder.join("README"), "").unwrap();
    let mut turn = Turn::at(folder.clone(), here(), "1");
    assert!(turn.may_go(), "the starts that stood before it are not there any more");
    assert!(!gone.exists() && !silent.exists());
    assert_eq!(names(&folder), vec!["README".to_string()]);
}

#[test]
fn a_start_that_is_there_and_has_looked_lately_stands_before_one_that_came_after_it_and_not_behind_one_that_came_later() {
    let scratch = Scratch::new("place-line-live");
    let folder = scratch.path().join("7");
    let ahead = ticket(&folder, soon_after_it_began(), here(), 8);
    let mut turn = Turn::at(folder.clone(), here(), "1");
    assert!(!turn.may_go());
    assert_eq!(turn.ahead(), 1);
    assert!(ahead.exists(), "a ticket of a start that is there is not taken away");
    // The start ahead goes, and one that asked after this one lays its ticket: it is behind this one, whoever laid it first.
    std::fs::remove_file(&ahead).unwrap();
    ticket(&folder, 9_999_999_999_999_999, here(), 9);
    assert!(turn.may_go(), "a ticket that came later is behind this one");
    assert_eq!(turn.ahead(), 0);
}

#[test]
fn a_line_that_cannot_be_kept_holds_no_start() {
    let scratch = Scratch::new("place-line-blocked");
    scratch.create();
    // A file where the folder of the tickets should be: nothing can be laid under it.
    let blocked = scratch.path().join("7");
    std::fs::write(&blocked, "not a folder").unwrap();
    let mut turn = Turn::at(blocked.clone(), here(), "1");
    assert!(turn.may_go());
    turn.refused();
    assert!(turn.may_go(), "with no ticket to lay the start goes whenever it finds a place, and is not held for ever");
    turn.leave();
    assert!(blocked.is_file(), "what is not the line's is left as it was");
}

#[test]
fn a_start_with_no_manager_keeps_no_order() {
    let mut order = order_of(None);
    assert!(order.may_go());
    order.refused();
    assert!(order.may_go());
    assert_eq!(order.ahead(), 0);
    order.leave();
}
