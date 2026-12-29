//! The hunks that an agent names are its own words about files of the folder, and the undo of one is asked of the window's own thread: the lines of the hunk are looked for in the file, and the
//! file is read. A file of one line repeated and a hunk of the same line that ends in another took the product of their lengths to be told that it does not fit, and a pipe in the place of
//! the file was read for ever.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a hunk against a file of a couple of hundred thousand lines is a fault; the search takes a few milliseconds.
const MOST: Duration = Duration::from_secs(1);

fn hunk_of(path: &str, lines: &[Detail]) -> ToolHunk {
    hunks_from_details(Some(path), lines).remove(0)
}

/// The places that a search from each line in turn finds: how the lines of a hunk were looked for before.
fn every_place(lines: &[(&str, &str)], want: &[&str]) -> Vec<usize> {
    (0..=lines.len().saturating_sub(want.len()))
        .filter(|&start| start + want.len() <= lines.len() && lines[start..start + want.len()].iter().zip(want).all(|((line, _), wanted)| line == wanted))
        .collect()
}

/// A small generator, so that the same cases are met on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

#[test]
fn the_first_two_places_are_the_first_two_that_a_search_from_every_line_finds_for_any_lines() {
    let words = ["a", "b", "c", "", "aa"];
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut met = [0usize; 4];
    for case in 0..60_000 {
        let alphabet = 1 + dice.below(4);
        let size = dice.below(30);
        let file: Vec<(&str, &str)> = (0..size).map(|_| (words[dice.below(alphabet)], "\n")).collect();
        let length = 1 + dice.below(8);
        let want: Vec<&str> = if dice.below(2) == 0 && size >= length {
            let at = dice.below(size - length + 1);
            file[at..at + length].iter().map(|(line, _)| *line).collect()
        } else {
            (0..length).map(|_| words[dice.below(alphabet)]).collect()
        };
        let every = every_place(&file, &want);
        let first_two: Vec<usize> = every.iter().copied().take(2).collect();
        assert_eq!(first_two_places(&file, &want), first_two, "case {case}: {file:?} for {want:?}");
        met[every.len().min(3)] += 1;
    }
    assert!(met.iter().all(|&count| count > 1000), "none, one, two and more places are all met: {met:?}");
    assert!(first_two_places(&[("a", "\n")], &[]).is_empty(), "no lines are no place");
}

#[test]
fn a_hunk_that_is_nearly_a_file_of_one_line_repeated_is_told_not_to_fit_or_to_fit_twice_in_linear_time() {
    let file = "a\n".repeat(200_000);
    let mut lines = vec![Detail::Same("a".into()); 100_000];
    lines.push(Detail::Removed("b".into()));
    lines.push(Detail::Added("c".into()));
    let ends_in_another = hunk_of("a.txt", &lines);
    let begun = thread_cpu_time();
    let none = patch_content_with_hunk(&file, "a.txt", &ends_in_another, false);
    let one = patch_content_with_hunk(&format!("{file}b\n"), "a.txt", &ends_in_another, false);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{cpu:?} for two hunks of a hundred thousand lines against two hundred thousand");
    // The words of the refusal are not pinned (they are the person's to read and were reworded); that a file with no `b` to take out is refused is.
    assert!(none.is_err(), "the file has no `b` to take out");
    let put = one.expect("the one place where the hunk fits");
    assert_eq!(put.len(), file.len() + 2, "a line of one byte is made another");
    assert!(put.ends_with("a\nc\n") && put.starts_with("a\na\n"));

    let mut alike = vec![Detail::Same("a".into()); 99_999];
    alike.push(Detail::Removed("a".into()));
    alike.push(Detail::Added("b".into()));
    let begun = thread_cpu_time();
    let twice = patch_content_with_hunk(&file, "a.txt", &hunk_of("a.txt", &alike), false);
    let cpu = thread_cpu_time().saturating_sub(begun);
    assert!(cpu < MOST, "{cpu:?} for a hunk that fits in a hundred thousand places");
    // The refusal was reworded to "fits more than one place": the pin is the new fact.
    assert!(twice.unwrap_err().contains("more than one place"), "a hunk that fits in many places is told so");
}

#[cfg(unix)]
#[test]
fn a_pipe_in_the_place_of_the_file_is_not_read_by_any_way_in_and_the_undo_comes_back() {
    let dir = crate::testkit::scratch::fresh("hunk-pipe");
    let at = std::ffi::CString::new(dir.join("pipe.txt").to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made");
    let hunk = || hunk_of("pipe.txt", &[Detail::Removed("old".into()), Detail::Added("new".into())]);
    let (tell, told) = std::sync::mpsc::channel();
    let cwd = dir.clone();
    std::thread::spawn(move || {
        let one = apply_hunk(&cwd, None, &hunk(), true);
        let all = revert_turn_hunks(&cwd, &[(None, hunk())]);
        let rest = revert_nonconflicting_turn_hunks(&cwd, &[(None, hunk())]);
        let _ = tell.send((one, all, rest));
    });
    let (one, all, rest) =
        told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("the undo of a hunk of a pipe comes back and does not wait for a writer");
    let said = one.unwrap_err();
    assert!(said.contains("pipe.txt") && said.contains("not text"), "{said}");
    assert!(all.is_err(), "the undo of the whole turn is refused");
    assert_eq!(rest, 0, "and nothing is put back of a pipe");
}

#[test]
fn a_file_of_more_than_the_most_is_not_read_for_a_hunk_and_a_folder_says_what_it_is() {
    let dir = crate::testkit::scratch::fresh("hunk-big");
    let big = std::fs::File::create(dir.join("big.txt")).unwrap();
    big.set_len(MOST_PATCHED + 1).unwrap();
    drop(big);
    std::fs::create_dir(dir.join("sub.txt")).unwrap();
    let lines = [Detail::Removed("old".into()), Detail::Added("new".into())];
    let said = apply_hunk(&dir, None, &hunk_of("big.txt", &lines), true).unwrap_err();
    assert!(said.contains("big.txt") && said.contains("not text"), "a file that no window should hold in memory: {said}");
    let said = apply_hunk(&dir, None, &hunk_of("sub.txt", &lines), true).unwrap_err();
    assert!(said.contains("folder"), "{said}");
}
