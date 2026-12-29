//! The files of the messages when a restart gives the panes their numbers again (`later_kept::carry`): they change places as a whole or not at all. A step that the system refuses, whichever step it is, leaves the
//! folder as it was to the byte, and the same carry asked again does what it was asked, once. Nothing of a message is copied or written again: the files that were there are the files that are there after, moved by
//! name, and none is written over before the move is made whole. The refusals are made by the rename that the carry is given (`carry_by`), counted from the first step of the carry to the last.

use super::*;
use std::cell::Cell;
use std::collections::BTreeMap;

/// The carry of `numbers` where the system refuses the `fails`th rename that the carry asks (counted from 1, the ones that take a step back as well) and, where `to_the_end`, every one after it, as a disk that
/// has given up refuses them.
fn carry_refused_at(dir: &Path, numbers: &[(u32, u32)], fails: usize, to_the_end: bool) -> std::io::Result<()> {
    let asked = Cell::new(0usize);
    carry_by(dir, &moves(numbers), |from, to| {
        asked.set(asked.get() + 1);
        if asked.get() == fails || (to_the_end && asked.get() > fails) {
            return Err(std::io::Error::other("the system refused the rename"));
        }
        fs::rename(from, to)
    })
}

/// Every file in the folder of the messages with what it holds, by its name: the pieces that a carry makes on the way are in it too.
fn everything(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(folder(dir)) else { return BTreeMap::new() };
    entries.flatten().map(|entry| (entry.file_name().to_string_lossy().into_owned(), fs::read(entry.path()).unwrap_or_default())).collect()
}

/// How many files hold each text, whatever they are named: a message that is lost is one fewer, and a copy that is made is one more (a Thread's message stands under the key of its session and under its number,
/// two files with the same text).
fn copies(files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<Vec<u8>, usize> {
    let mut count = BTreeMap::new();
    for bytes in files.values() {
        *count.entry(bytes.clone()).or_insert(0usize) += 1;
    }
    count
}

/// What stands after the panes of `left_by(.., 1, ..)` and `left_by(.., 3, ..)` changed places: each has the other's number, the files of the sessions are as they were, and no file was added.
fn swapped(dir: &Path, note: &str) {
    assert_eq!(ids_under(dir, &pane(3)), ["a-1"], "{note}: the first has the number that it has now");
    assert_eq!(ids_under(dir, &pane(1)), ["b-1"], "{note}: the second has the number that it has now");
    assert_eq!(ids_under(dir, "chat-session::sess-a"), ["a-1"], "{note}");
    assert_eq!(ids_under(dir, "chat-session::sess-b"), ["b-1"], "{note}");
    assert_eq!(everything(dir).len(), 4, "{note}: no file was added, and none is left over");
}

#[test]
fn a_swap_of_two_panes_that_the_system_refuses_at_any_step_changes_nothing_and_asked_again_hands_both_on() {
    let mut refused = 0;
    for fails in 1..50 {
        let dir = state(&format!("carry-swap-{fails}"));
        left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
        left_by(&dir, "sess-b", 3, "b-1", "from the second Thread");
        let before = everything(&dir);
        if carry_refused_at(&dir, &[(1, 3), (3, 1)], fails, false).is_ok() {
            swapped(&dir, "no step was refused");
            let _ = fs::remove_dir_all(&dir);
            break;
        }
        refused += 1;
        assert_eq!(everything(&dir), before, "step {fails} refused: the folder is as it was, to the byte, with no piece of the carry left in it");
        carry(&dir, &moves(&[(1, 3), (3, 1)])).expect("asked again, with nothing refused");
        swapped(&dir, &format!("step {fails} refused, then asked again"));
        let _ = fs::remove_dir_all(&dir);
    }
    assert!(refused >= 2, "a swap is at least two moves, and each of them was refused in its turn: {refused}");
}

#[test]
fn a_move_over_the_file_of_a_pane_that_is_gone_refused_at_any_step_changes_nothing_and_asked_again_replaces_it_once() {
    let mut refused = 0;
    for fails in 1..50 {
        let dir = state(&format!("carry-chain-{fails}"));
        // The pane that had 1 has 3 now, where a pane that is gone left a message, and the pane that had 4 has 1.
        left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
        left_by(&dir, "sess-b", 4, "b-1", "from the second Thread");
        left_by(&dir, "sess-x", 3, "gone-1", "a pane that is gone");
        let before = everything(&dir);
        let finish = |note: &str| {
            assert_eq!(ids_under(&dir, &pane(3)), ["a-1"], "{note}: the first has the number that it has now, over what a pane that is gone left there");
            assert_eq!(ids_under(&dir, &pane(1)), ["b-1"], "{note}: the second has the number that it has now");
            assert!(ids_under(&dir, &pane(4)).is_empty(), "{note}: the number that no pane has now holds nothing");
            assert_eq!(ids_under(&dir, "chat-session::sess-x"), ["gone-1"], "{note}: what a session keeps is its own");
            assert_eq!(everything(&dir).len(), 5, "{note}: the three files of the sessions and the two of the numbers, and nothing else");
        };
        if carry_refused_at(&dir, &[(1, 3), (4, 1)], fails, false).is_ok() {
            finish("no step was refused");
            let _ = fs::remove_dir_all(&dir);
            break;
        }
        refused += 1;
        assert_eq!(everything(&dir), before, "step {fails} refused: the folder is as it was, to the byte, the file of the pane that is gone included");
        carry(&dir, &moves(&[(1, 3), (4, 1)])).expect("asked again, with nothing refused");
        finish(&format!("step {fails} refused, then asked again"));
        let _ = fs::remove_dir_all(&dir);
    }
    assert!(refused >= 2, "{refused}");
}

#[test]
fn where_the_system_gives_up_from_some_step_on_no_message_is_lost_though_the_carry_cannot_take_its_steps_back() {
    let mut refused = 0;
    for fails in 1..50 {
        let dir = state(&format!("carry-gave-up-{fails}"));
        left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
        left_by(&dir, "sess-b", 4, "b-1", "from the second Thread");
        left_by(&dir, "sess-x", 3, "gone-1", "a pane that is gone");
        let before = everything(&dir);
        if carry_refused_at(&dir, &[(1, 3), (4, 1)], fails, true).is_ok() {
            let _ = fs::remove_dir_all(&dir);
            break;
        }
        refused += 1;
        assert_eq!(
            copies(&everything(&dir)),
            copies(&before),
            "step {fails} refused and every one after it: every file that was there is there still, under some name, and none was made"
        );
        for key in ["chat-session::sess-a", "chat-session::sess-b", "chat-session::sess-x"] {
            assert_eq!(ids_under(&dir, key).len(), 1, "step {fails}: the file of {key} is where it was, for no number moves it");
        }
        let _ = fs::remove_dir_all(&dir);
    }
    assert!(refused >= 2, "{refused}");
}

#[test]
fn a_message_that_changes_places_is_the_same_file_and_nothing_of_it_is_copied() {
    let dir = state("carry-same-file");
    left_by(&dir, "sess-a", 4, "a-1", "private words that nobody else keeps a copy of");
    let before = fs::read(path(&dir, &pane(4))).unwrap();
    let files = everything(&dir).len();
    carry(&dir, &moves(&[(4, 9)])).unwrap();
    assert_eq!(fs::read(path(&dir, &pane(9))).unwrap(), before, "the bytes that moved are the bytes that were written: the message is not made again from what was read of it");
    assert!(!path(&dir, &pane(4)).exists(), "and the number that no pane has now holds nothing");
    assert_eq!(everything(&dir).len(), files, "no copy of the words is left anywhere in the folder");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(fs::metadata(path(&dir, &pane(9))).unwrap().permissions().mode() & 0o777, 0o600, "it is as private as it was");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_message_that_a_carry_moved_is_as_fresh_as_the_move_so_that_no_sweep_takes_it_for_an_old_one() {
    let dir = state("carry-fresh");
    left_by(&dir, "sess-a", 4, "a-1", "mine");
    // The file of its number was written a long time ago, as the file of a message that waits for days is until its Thread writes it again.
    let long_ago = std::time::SystemTime::now() - crate::scrollsave::MAX_AGE - std::time::Duration::from_secs(3600);
    fs::OpenOptions::new().write(true).open(path(&dir, &pane(4))).unwrap().set_modified(long_ago).unwrap();
    carry(&dir, &moves(&[(4, 9)])).unwrap();
    sweep(&dir);
    assert_eq!(ids_under(&dir, &pane(9)), ["a-1"], "the move is a touch: the file under its new number is not as old as the file that it came from");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_that_had_no_message_is_given_none_and_the_number_that_it_leaves_holds_nothing() {
    let dir = state("carry-one-empty");
    left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
    carry(&dir, &moves(&[(1, 3), (3, 1)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(3)), ["a-1"], "the first has the number that it has now");
    assert!(ids_under(&dir, &pane(1)).is_empty(), "and the second, which had none, is given none");
    // And the other way about.
    carry(&dir, &moves(&[(3, 1), (1, 3)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(1)), ["a-1"]);
    assert!(ids_under(&dir, &pane(3)).is_empty());
    assert_eq!(ids_under(&dir, "chat-session::sess-a"), ["a-1"]);
    // No folder is made for a carry that has nothing to move.
    let empty = state("carry-nothing");
    fs::remove_dir_all(&empty).unwrap();
    carry(&empty, &moves(&[(1, 3), (3, 1)])).unwrap();
    assert!(!folder(&empty).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_where_a_file_of_the_carry_stands_refuses_the_whole_carry_before_any_file_moves() {
    for (number, note) in [(3, "where a file would be put"), (7, "where a file would be taken from")] {
        let dir = state(&format!("carry-folder-{number}"));
        left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
        left_by(&dir, "sess-b", 4, "b-1", "from the second Thread");
        fs::create_dir_all(path(&dir, &pane(number))).unwrap();
        let before = everything(&dir);
        assert!(carry(&dir, &moves(&[(1, 3), (4, 1), (7, 8)])).is_err(), "a folder {note}");
        assert_eq!(everything(&dir), before, "a folder {note}: the file of no other pane moved either");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn moves_that_name_a_number_twice_are_refused_and_a_pane_that_kept_its_number_moves_nothing() {
    let dir = state("carry-named-twice");
    left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
    left_by(&dir, "sess-b", 2, "b-1", "from the second Thread");
    let before = everything(&dir);
    assert!(carry(&dir, &moves(&[(1, 5), (2, 5)])).is_err(), "two panes made into one number: nobody can say whose it is");
    assert!(carry(&dir, &moves(&[(1, 5), (1, 6)])).is_err(), "and one pane made into two");
    assert_eq!(everything(&dir), before, "nothing was moved by either");
    // A pane that kept its number is not moved, and the same pair twice is one pair.
    carry(&dir, &moves(&[(2, 2), (1, 5), (1, 5)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(5)), ["a-1"]);
    assert_eq!(ids_under(&dir, &pane(2)), ["b-1"]);
    assert!(ids_under(&dir, &pane(1)).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_that_a_carry_left_when_the_system_gave_up_is_swept_once_it_is_old_and_not_before() {
    let dir = state("carry-swept");
    fs::create_dir_all(folder(&dir)).unwrap();
    let (old, fresh) = (folder(&dir).join("0000000000000001.later.json.1-1.moving"), folder(&dir).join("0000000000000002.later.json.1-2.moving"));
    fs::write(&old, b"{}").unwrap();
    fs::write(&fresh, b"{}").unwrap();
    let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    fs::OpenOptions::new().write(true).open(&old).unwrap().set_modified(ago).unwrap();
    sweep(&dir);
    assert!(!old.exists(), "a piece that nothing has touched for minutes is left by a carry that is over");
    assert!(fresh.exists(), "and one that a carry may be at work on is not touched");
    let _ = fs::remove_dir_all(&dir);
}
