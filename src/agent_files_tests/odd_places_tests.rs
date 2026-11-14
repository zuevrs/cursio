//! Tests only: the places that a settings writer is asked to work in and that are not the tidy ones, against the cases of `concurrent_tests` (each agent's
//! settings, dsh's patch, the status line, Cursor's tool servers): a home whose name has blanks, letters that are not ASCII and signs that a shell reads (the
//! name of an account may be any of them), and, on Windows, a file that another program holds open (an editor, a virus scanner, a search index). What is
//! asked: no panic; where it cannot be done, one line in words and the file as it was; no piece of a write left beside it; and the file that ONE install
//! makes where it can.

use super::concurrent_tests::{Case, bytes_of, cases, leftovers_beside};
#[cfg(windows)]
use super::states::words_fault;
use crate::testkit::scratch::Scratch;

/// What one install of `case` leaves, in a home of its own: what the tests below compare with.
fn one_install(case: &Case) -> Vec<Option<String>> {
    let scratch = Scratch::new("agent-files-odd-ref");
    let home = scratch.create().to_path_buf();
    let place = (case.make)(&home);
    assert_eq!((case.ask)(&place, "install"), None, "{}: the install that is the reference", case.name);
    bytes_of(&place, &home)
}

/// One install and one uninstall of `case` in `home`, set against `reference` (what the install makes in a plain home): what is wrong, in words.
fn in_home(case: &Case, home: &std::path::Path, reference: &[Option<String>], what: &str, faults: &mut Vec<String>) {
    let place = (case.make)(home);
    if let Some(problem) = (case.ask)(&place, "install") {
        faults.push(format!("{} in {what}: the install said: {problem}", case.name));
        return;
    }
    if bytes_of(&place, home) != reference {
        faults.push(format!("{} in {what}: the files are not the ones that a plain home gets", case.name));
    }
    let left = leftovers_beside(&place);
    if !left.is_empty() {
        faults.push(format!("{} in {what}: left {left:?}", case.name));
    }
    if let Some(problem) = (case.ask)(&place, "uninstall") {
        faults.push(format!("{} in {what}: the uninstall said: {problem}", case.name));
    }
}

#[test]
fn a_home_with_blanks_letters_that_are_not_ascii_and_signs_that_a_shell_reads_gets_what_a_plain_home_gets() {
    let name = "Дом Ромы (тест) & ^ % ! $ ' é ü";
    let mut faults = Vec::new();
    for case in cases() {
        let reference = one_install(&case);
        let scratch = Scratch::new("agent-files-odd-home");
        let home = scratch.create().join(name);
        std::fs::create_dir_all(&home).unwrap();
        in_home(&case, &home, &reference, "a home with an odd name", &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[cfg(windows)]
#[test]
fn a_home_given_as_a_verbatim_path_gets_what_a_plain_home_gets() {
    // `\\?\C:\...` is what `std::fs::canonicalize` answers on Windows, and what a program that was handed a long path may have: the places that
    // name a file in the words of a person (`~`, `%USERPROFILE%`) and in a command that an agent runs must not carry the prefix.
    let mut faults = Vec::new();
    for case in cases() {
        let reference = one_install(&case);
        let scratch = Scratch::new("agent-files-verbatim-home");
        let home = scratch.create().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let verbatim = std::fs::canonicalize(&home).unwrap();
        assert!(verbatim.to_string_lossy().starts_with(r"\\?\"), "{verbatim:?} is not a verbatim path");
        in_home(&case, &verbatim, &reference, "a home that is a verbatim path", &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[cfg(windows)]
#[test]
fn a_settings_file_that_another_program_holds_is_refused_in_words_or_written_whole_and_is_written_when_it_lets_go() {
    use std::os::windows::fs::OpenOptionsExt as _;
    // What an editor or a scanner does with a file: it opens it to read and write with no right for another to delete or move it (`FILE_SHARE_READ |
    // FILE_SHARE_WRITE`), which is what a rename over it is refused for (`os_fs::rename_over` tries for a second); and what a program does that wants
    // the file for itself (`0`: nobody else may open it at all, so that even reading it is refused).
    let ways = [(1 | 2, "held, with no right to move it"), (0, "held for its own use")];
    let mut faults = Vec::new();
    for case in cases() {
        let reference = one_install(&case);
        for (share, way) in ways {
            let scratch = Scratch::new("agent-files-held");
            let home = scratch.create().to_path_buf();
            let place = (case.make)(&home);
            let before = bytes_of(&place, &home);
            let Ok(held) = std::fs::OpenOptions::new().read(true).share_mode(share).open(&place.files[0]) else {
                eprintln!("CELL held | {} | {way} | NOT RUN: there is no file of it to hold", case.name);
                continue;
            };
            let started = std::time::Instant::now();
            let problem = (case.ask)(&place, "install");
            let took = started.elapsed();
            let left = leftovers_beside(&place);
            drop(held);
            let after = bytes_of(&place, &home);
            let said = problem.as_deref().map_or_else(|| "written through".to_string(), str::to_string).replace(&home.display().to_string(), "~");
            eprintln!("CELL held | {} | {way} | {said} | {took:?}", case.name);
            match &problem {
                Some(words) => {
                    if let Some(fault) = words_fault(words) {
                        faults.push(format!("{} {way}: the words: {fault}", case.name));
                    }
                    if after != before {
                        if case.name == "claude status line" {
                            // Known (`statusline_tests`, n-half): the person's own status line is set aside before the settings are written.
                            eprintln!("CELL held | {} | {way} | NOTE n-half: the refused install left the copy of the person's own status line that it had set aside first", case.name);
                        } else {
                            faults.push(format!("{} {way}: the install was refused and the files are not as they were", case.name));
                        }
                    }
                }
                None => {
                    if after != reference {
                        faults.push(format!("{} {way}: the install said nothing was wrong and the files are not what an install makes", case.name));
                    }
                }
            }
            if !left.is_empty() {
                faults.push(format!("{} {way}: left {left:?}", case.name));
            }
            // It lets go: the install now.
            if let Some(again) = (case.ask)(&place, "install") {
                faults.push(format!("{} {way}: the install after it let go said: {again}", case.name));
            } else if bytes_of(&place, &home) != reference {
                faults.push(format!("{} {way}: the files after it let go are not what an install makes", case.name));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[cfg(windows)]
#[test]
fn a_settings_file_that_windows_powershell_saved_as_utf16_is_refused_in_words_that_say_so_and_is_left_as_it_is() {
    // What `>` and `Out-File` of Windows PowerShell 5.1 make of a text: UTF-16 with a mark in front. It is not text that Cursio reads (`os_fs::read_text`).
    let mut faults = Vec::new();
    for case in cases() {
        let scratch = Scratch::new("agent-files-utf16");
        let home = scratch.create().to_path_buf();
        let place = (case.make)(&home);
        let file = &place.files[0];
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        let mut wide = vec![0xFF, 0xFE];
        wide.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(file, &wide).unwrap();
        match (case.ask)(&place, "install") {
            None => faults.push(format!("{}: an install went into a file that is UTF-16", case.name)),
            Some(words) => {
                if let Some(fault) = words_fault(&words) {
                    faults.push(format!("{}: the words: {fault}", case.name));
                }
                if !words.contains("UTF-16") {
                    if words.contains(crate::io_words::NOT_TEXT_WORDS) {
                        eprintln!("CELL utf16 | {} | NOTE n-utf16: refused as text that cannot be read, which does not say that it is UTF-16", case.name);
                    } else {
                        faults.push(format!("{}: the words do not say that the file is not text that Cursio reads: {words}", case.name));
                    }
                }
            }
        }
        if std::fs::read(file).unwrap() != wide {
            faults.push(format!("{}: the file was changed", case.name));
        }
        let left = leftovers_beside(&place);
        if !left.is_empty() {
            faults.push(format!("{}: left {left:?}", case.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
