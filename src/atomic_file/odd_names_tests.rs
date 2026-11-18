//! `write` and `write_quick` with the targets of a PC with odd names: a project with a space and Cyrillic letters in its name, a file named with the marks that a shell reads, a target
//! that another program holds open, a target that is marked read-only, a path of more than 259 letters (written as a person writes it and with the `\\?\` in front), the names that
//! Windows keeps for itself (`NUL`, `CON`, `aux.txt`) and the ones it refuses (`a*b`, `a:b`). What is asked of each: the old bytes are whole afterwards where the write was refused, no
//! piece of the write is left in the folder, and the refusal is told in the person's words by `io_words::why` and never as `(os error 32)`.

use super::*;
use crate::testkit::odd::{AWKWARD, Odd};

fn why(error: &Error) -> String {
    crate::io_words::why(error)
}

/// The names in `dir`, sorted: the file and nothing of the write.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// What each of the two writes says of the same bytes.
fn both(path: &Path, bytes: &[u8]) -> [(&'static str, Result<()>); 2] {
    [("write", write(path, bytes, Mode::Usual)), ("write_quick", write_quick(path, bytes, Mode::Usual))]
}

#[test]
fn a_file_with_the_marks_of_a_shell_in_its_name_is_written_whole_in_a_project_with_cyrillic_letters_and_leaves_no_piece() {
    let odd = Odd::new("atomic-awkward");
    let project = odd.project();
    let target = project.join(AWKWARD);
    for (name, written) in both(&target, b"first\n") {
        written.unwrap_or_else(|error| panic!("{name}: {}", why(&error)));
        assert_eq!(std::fs::read(&target).unwrap(), b"first\n", "{name}");
    }
    write(&target, "второй\n".as_bytes(), Mode::Usual).unwrap();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "второй\n");
    assert_eq!(names_in(&project), [AWKWARD], "nothing of the writes is left beside the file");
    // A copy of it, kept before it is replaced, is made under a name of the same marks.
    let copy = project.join(format!("{AWKWARD}.bak"));
    keep_copy(&target, &copy, "второй\n".as_bytes()).unwrap();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "второй\n");
}

#[test]
#[cfg(windows)]
fn a_target_that_another_program_holds_is_refused_in_words_and_is_as_it_was_in_a_project_with_odd_names() {
    let odd = Odd::new("atomic-held");
    let project = odd.project();
    let target = odd.file(&project, AWKWARD, "old\n");
    let held = crate::testkit::odd::hold(&target);
    for (name, written) in both(&target, b"new\n") {
        let refused = written.expect_err("a file that is held without FILE_SHARE_DELETE cannot be replaced");
        let words = why(&refused);
        println!("a target that is held, {name}: {words}");
        assert!(words.contains("another program holds it"), "{name}: {words}");
        assert!(!words.contains("os error") && !words.contains("32"), "{name}: the number is not told: {words}");
    }
    drop(held);
    assert_eq!(std::fs::read(&target).unwrap(), b"old\n", "the file is as it was");
    assert_eq!(names_in(&project), [AWKWARD], "no piece is left");
    write(&target, b"new\n", Mode::Usual).expect("a file that is let go of is written");
    assert_eq!(std::fs::read(&target).unwrap(), b"new\n");
}

#[test]
#[cfg(windows)]
fn a_read_only_target_is_refused_at_once_in_words_and_is_written_when_the_mark_is_off() {
    let odd = Odd::new("atomic-read-only");
    let project = odd.project();
    let target = odd.read_only(&project, AWKWARD, "old\n");
    let began = std::time::Instant::now();
    for (name, written) in both(&target, b"new\n") {
        let refused = written.expect_err("a read-only file is not replaced on Windows");
        assert_eq!(why(&refused), "it is marked read-only", "{name}");
    }
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(900)), "no wait is spent on a mark that no wait mends: {:?}", began.elapsed());
    assert_eq!(std::fs::read(&target).unwrap(), b"old\n");
    assert_eq!(names_in(&project), [AWKWARD], "no piece is left");
    crate::testkit::odd::mark_read_only(&target, false).unwrap();
    write(&target, b"new\n", Mode::Usual).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"new\n");
}

#[test]
#[cfg(windows)]
fn a_path_of_more_than_259_letters_is_written_as_a_person_writes_it_and_with_the_long_spelling() {
    let odd = Odd::new("atomic-long");
    let deep = odd.deep(280);
    assert!(deep.to_string_lossy().chars().count() > 259);
    let plain = deep.join("state.json");
    let long = crate::testkit::odd::verbatim(&deep).join("state.json");
    for (what, target) in [("as a person writes it", &plain), ("with the long spelling", &long)] {
        for (name, written) in both(target, format!("{what}\n").as_bytes()) {
            written.unwrap_or_else(|error| panic!("{name} {what}: {}", why(&error)));
            assert_eq!(std::fs::read_to_string(target).unwrap(), format!("{what}\n"), "{name} {what}");
        }
        assert_eq!(names_in(&deep), ["state.json"], "{what}: no piece is left");
    }
    // The folder of a path that is longer than any limit of a name is told in words, and nothing is made.
    let too_long = deep.join("x".repeat(300)).join("state.json");
    let refused = write(&too_long, b"x", Mode::Usual).expect_err("a name of 300 letters is no name");
    let words = why(&refused);
    assert!(!words.contains("os error"), "{words}");
    println!("a name of 300 letters: {words}");
}

#[test]
#[cfg(windows)]
fn the_names_that_windows_keeps_or_refuses_are_written_to_the_place_they_name_or_refused_in_words_and_nothing_of_the_write_is_left() {
    let odd = Odd::new("atomic-names");
    let project = odd.project();
    // Names that no program of Windows makes a file of: a device, or a name with a letter that is not allowed. Windows ignores a dot or a space at the end of a name.
    for name in ["a*b.txt", "a?b.txt", "a:b.txt", "a|b.txt", "a<b>.txt", "a\"b.txt", "CON", "NUL", "aux.txt", "COM1", "LPT1.md", "con.log", "trailing.", "trailing "] {
        let target = project.join(name);
        for (how, written) in both(&target, b"bytes\n") {
            match written {
                Ok(()) => println!("{how} {name:?}: written"),
                Err(error) => {
                    let words = why(&error);
                    println!("{how} {name:?}: {words}");
                    assert!(!words.contains("os error"), "{how} {name:?}: {words}");
                }
            }
        }
        // Nothing of the write is left, whatever the name was: a piece has the name of the file with a number and `.part` after it.
        let left: Vec<String> = names_in(&project).into_iter().filter(|name| name.ends_with(".part")).collect();
        assert!(left.is_empty(), "{name:?}: pieces left: {left:?}");
    }
    // The names that are plain files are read back; the devices are never read (CON waits for the keyboard).
    for name in ["trailing.", "trailing "] {
        let trimmed = name.trim_end_matches(['.', ' ']);
        if let Ok(bytes) = std::fs::read(project.join(name)) {
            assert_eq!(bytes, b"bytes\n", "{name:?}");
            assert_eq!(std::fs::read(project.join(trimmed)).unwrap(), b"bytes\n", "Windows keeps the file under {trimmed:?}");
        }
    }
}

#[test]
#[cfg(windows)]
fn the_longest_names_that_ntfs_takes_are_written_whole_in_any_letters_and_leave_no_piece() {
    let odd = Odd::new("atomic-longest");
    let project = odd.project();
    // 250 Cyrillic letters are 500 bytes and 250 units of a name to NTFS, which takes up to 255 units: the name of the piece that the write makes first is cut at a whole letter.
    for name in ["я".repeat(250), "a".repeat(255), format!("{}.txt", "ж".repeat(240))] {
        let letters = name.chars().count();
        let target = project.join(&name);
        for (how, written) in both(&target, b"bytes\n") {
            written.unwrap_or_else(|error| panic!("{how}, a name of {letters} letters: {}", why(&error)));
            assert_eq!(std::fs::read(&target).unwrap(), b"bytes\n", "{how}, {letters} letters");
        }
        assert_eq!(names_in(&project), std::slice::from_ref(&name), "{letters} letters: nothing of the write is left beside the file");
        std::fs::remove_file(&target).unwrap();
    }
}
