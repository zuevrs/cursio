//! A zip that is refused because the folder it was to be opened into has too long a path, and the try again in a shorter folder. A program is started in a folder of 258 letters at most (`io_words::MOST_LETTERS_TO_START_IN`),
//! and the `tar` that opens the zip goes into a folder by a call of its own that has the same limit: a folder of one letter more is refused, in words, and nothing is written in it or beside it. Nothing here goes round that.
//! The way on is a shorter folder: the same zip, opened there, is whole, and the builds and the files that were in the install are as they were all the while. These tests run the real `tar` of the system on zips of text
//! that nothing runs, in folders of their own: long names of plain letters, of Russian letters and of letters that no ANSI page has, each with spaces, and names that a command line would give a meaning to.

#![cfg(windows)]

use super::{extract, names_of, told_as_it_is};
use crate::os_fs::rename_over;
use crate::testkit::scratch::fresh;
use crate::win_install::swap_failure_tests::{computer, names};
use crate::win_install::zip_tests::{release, write_zip};
use crate::win_install::{EXE, Install, STAGE};
use std::collections::BTreeSet;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

/// The most letters (UTF-16, as Windows counts them) of the path of a folder that a program is started in and that `tar` goes into: a folder of one letter more is refused.
const MOST: usize = 258;

/// The program of a build in the zips of these tests: text that stands for one, which nothing runs.
const PROGRAM: &[u8] = b"text that stands for a program, which no test runs";

/// The names that long folders are made of, each with spaces: plain letters, Russian letters (the ANSI page of a Russian computer has them and that of most others has not) and Georgian letters, which no page has. Where the
/// page of the computer holds every letter of a place, `tar` is told the place as a word of its command line; where it does not, another way (`told_as_it_is`), and the two refuse a folder that is too long in their own words.
const NAMES: [(&str, &str); 3] = [
    ("plain", "A folder of plain letters"),
    // "Documents and settings" in Russian.
    ("russian", "\u{414}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b} \u{438} \u{43d}\u{430}\u{441}\u{442}\u{440}\u{43e}\u{439}\u{43a}\u{438}"),
    ("georgian", "\u{10d0}\u{10d1}\u{10d2}\u{10d3} \u{10d4}\u{10d5}\u{10d6} \u{10d7}\u{10d8}\u{10d9}"),
];

/// Names that a command line gives a meaning to, or that a careless one splits: spaces, brackets, a quote, a percent sign, a caret, a bang, an ampersand, marks of a list, two spaces and dots in the middle, and Russian letters.
const AWKWARD: [&str; 6] = [
    "Program Files (x86)",
    "O'Brien's files",
    "100% done ^caret^ !bang! &and",
    "a,b;c=d [e] {f} #g @h ~i $j +k",
    "two  spaces and trailing dots...x",
    // "My documents (a copy)" in Russian.
    "\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b} (\u{43a}\u{43e}\u{43f}\u{438}\u{44f})",
];

/// The letters of `path` as Windows counts them (UTF-16).
fn letters(path: &Path) -> usize {
    path.as_os_str().encode_wide().count()
}

/// A folder below `base` whose whole path is exactly `wanted` letters long, made of names cut from the letters of `kind` (each at most 60 letters, none that begins or ends with a space or a dot, which Windows takes off a name).
/// It is made.
fn folder_of(base: &Path, kind: &str, wanted: usize) -> PathBuf {
    let of_kind: Vec<char> = kind.chars().collect();
    assert!(of_kind.iter().all(|letter| letter.len_utf16() == 1), "every letter is one unit of UTF-16, so that the count is of the letters of the names: {kind}");
    let plain = of_kind.iter().copied().find(|letter| letter.is_alphabetic()).expect("a name has a letter");
    let mut path = base.to_path_buf();
    let mut left = wanted.checked_sub(letters(base)).expect("the base is shorter than the folder");
    let mut next = 0;
    while left > 0 {
        // A name costs its letters and the separator before it, so a single letter left over would be no name: the name before it is a letter shorter.
        assert!(left >= 2, "no folder of {wanted} letters is made below {base:?}");
        let mut size = (left - 1).min(60);
        if left - 1 - size == 1 {
            size -= 1;
        }
        let mut name: Vec<char> = (0..size).map(|at| of_kind[(next + at) % of_kind.len()]).collect();
        next += size;
        for end in [0, size - 1] {
            if !name[end].is_alphabetic() {
                name[end] = plain;
            }
        }
        path.push(name.into_iter().collect::<String>());
        left -= size + 1;
    }
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// Every folder and file below `dir`, by its place below it and in order, with what a file holds: what a refusal must leave as it was.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(base: &Path, dir: &Path, found: &mut Vec<(String, Option<Vec<u8>>)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let place = path.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                found.push((place, None));
                walk(base, &path, found);
            } else {
                found.push((place, Some(std::fs::read(&path).unwrap())));
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found);
    found.sort();
    found
}

/// `tree` of `world` without what is at or below `skip`, which is the build that an update was to add.
fn tree_without(world: &Path, skip: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let skip = skip.strip_prefix(world).unwrap().to_string_lossy().into_owned();
    tree(world).into_iter().filter(|(at, _)| *at != skip && !at.starts_with(&format!("{skip}\\"))).collect()
}

/// What a folder holds when the zip of `entries` is opened in it: the folders that the names have, and each file with the bytes of the zip.
fn opened(entries: &[(String, Vec<u8>)]) -> Vec<(String, Option<Vec<u8>>)> {
    let place = |name: &str| name.replace('/', "\\");
    let folders: BTreeSet<String> = entries.iter().filter_map(|(name, _)| name.rsplit_once('/')).map(|(folder, _)| place(folder)).collect();
    let mut want: Vec<(String, Option<Vec<u8>>)> = folders.into_iter().map(|folder| (folder, None)).collect();
    want.extend(entries.iter().map(|(name, bytes)| (place(name), Some(bytes.clone()))));
    want.sort();
    want
}

#[test]
fn a_folder_one_letter_too_long_is_refused_with_nothing_written_and_the_longest_that_is_allowed_opens_the_same_zip() {
    let world = fresh("win-unzip-long-retry");
    let entries = release("9.9.9", PROGRAM);
    for (slug, name) in NAMES {
        let at = world.join(slug);
        // The zip is in a folder whose path is much longer than a program is started in: where the zip is makes no limit, and it is listed and opened from there.
        let zip = write_zip(&folder_of(&at.join("zips"), name, 300), "cursio-9.9.9-windows-x64.zip", &entries);
        let (too_long, longest) = (folder_of(&at.join("refused"), name, MOST + 1), folder_of(&at.join("shorter"), name, MOST));
        assert_eq!((letters(&too_long), letters(&longest)), (MOST + 1, MOST), "{slug}");
        assert!(letters(&zip) > MOST, "{slug}: the zip is at a long path");
        assert_eq!(names_of(&zip).unwrap_or_else(|said| panic!("{slug}: {said}")).len(), entries.len(), "{slug}: the list of the zip");
        let by_word = told_as_it_is(&zip) && told_as_it_is(&too_long);
        let (zips, refused) = (tree(&at.join("zips")), tree(&at.join("refused")));

        // One letter past the longest: where `tar` is told the folder by a word it says that it could not go into it, and where it is started in the folder it is not started, and the system's words for that are the name is too long.
        // Nothing is written, in the folder or beside it, and the same press is the same refusal. (A computer that opens a zip there says so, and what it opened is whole.)
        let outcome = extract(&zip, &too_long);
        match &outcome {
            Err(said) if by_word => assert!(said.starts_with("tar could not unpack the zip: "), "{slug}: {said}"),
            Err(said) => assert_eq!(said, "tar did not start: the name is too long", "{slug}"),
            Ok(()) => println!("NOTE: {slug}: this computer opens a zip in a folder of {} letters", MOST + 1),
        }
        if outcome.is_err() {
            assert_eq!(tree(&at.join("refused")), refused, "{slug}: a refusal writes nothing, in the folder or beside it");
            assert_eq!(extract(&zip, &too_long), outcome, "{slug}: the same press is the same refusal");
        } else {
            assert_eq!(tree(&too_long), opened(&entries), "{slug}: a zip that is said to be opened is opened whole");
        }

        // The try again, in a folder of the longest path that is allowed: the same zip opens, whole, and the zip and the folder that was refused are as they were.
        extract(&zip, &longest).unwrap_or_else(|said| panic!("{slug}: the longest folder that is allowed opens the zip: {said}"));
        assert_eq!(tree(&longest), opened(&entries), "{slug}: what the zip holds, and nothing else");
        assert_eq!(tree(&at.join("zips")), zips, "{slug}: the zip is as it was");
        if outcome.is_err() {
            assert_eq!(tree(&at.join("refused")), refused, "{slug}: the try in the other folder wrote nothing in the one that was refused");
        }
    }
}

#[test]
fn an_update_refused_in_a_long_install_leaves_the_builds_and_the_files_as_they_were_and_opens_when_the_install_is_in_a_shorter_folder() {
    let world = fresh("win-unzip-long-install");
    let below = format!("\\Programs\\Cursio\\{STAGE}9.9.9").encode_utf16().count();
    for (slug, name) in [NAMES[0], NAMES[1]] {
        let at = world.join(slug);
        let updates = folder_of(&at.join("updates"), name, 280);
        let zip = write_zip(&updates, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", PROGRAM));

        // At the limit the update opens: the folder of the try is the longest that `tar` goes into, and the build is moved from it to a program path of four letters more, which is past what a program is started from (the check of
        // the build that follows is the one to say so, and not the opening). The old build and its pointer are as they were.
        let edge = folder_of(&at.join("edge"), name, MOST - below).join("Programs").join("Cursio");
        let at_the_limit = computer(&edge, &["v1"], Some("v1"), None);
        let edge_before = tree(&edge);
        let exe = at_the_limit.stage_zip("9.9.9", &zip).unwrap_or_else(|refusal| panic!("{slug}: a folder of the try at the limit opens the zip: {refusal}"));
        assert_eq!((letters(&edge.join(format!("{STAGE}9.9.9"))), letters(&exe)), (MOST, MOST + 4), "{slug}");
        assert_eq!(std::fs::read(&exe).unwrap(), PROGRAM, "{slug}: the program is the bytes of the zip");
        assert_eq!(names(&edge), ["9.9.9", "current", "cursio-launch.exe", "v1"], "{slug}: the folder of the try is gone");
        assert_eq!(tree_without(&edge, &edge.join("9.9.9")), edge_before, "{slug}: the old build and the pointer are as they were");

        // The way down to the install is made so long that the folder of the try, which is in the folder of the builds, is one letter past what `tar` goes into, while the folder of the builds is not.
        let home = folder_of(&at.join("Users"), name, MOST + 1 - below);
        let root = home.join("Programs").join("Cursio");
        let stage = root.join(format!("{STAGE}9.9.9"));
        assert_eq!(letters(&stage), MOST + 1, "{slug}");
        let install = computer(&root, &["v1", "v2"], Some("v2"), Some("v1"));
        std::fs::write(root.join("my notes.txt"), b"what a person keeps beside the builds").unwrap();
        let other = home.join("Programs").join("Cursio Dev");
        computer(&other, &["v1", "v2", "v3"], Some("v3"), Some("v2"));
        let (everything, in_root) = (tree(&at), tree(&root));

        // The press: refused, and every build, pointer, file of the person, the other install and the zip is as it was; no folder of the try is left. The same press is the same refusal, and nothing is current that was not.
        let said = match install.stage_zip("9.9.9", &zip) {
            Ok(exe) => {
                // A computer that opens a zip in such a folder has nothing to be refused: what it opened is whole, and there is no try again to make.
                println!("NOTE: {slug}: this computer opens a zip in a folder of {} letters", MOST + 1);
                assert_eq!(std::fs::read(exe).unwrap(), PROGRAM, "{slug}: the program is the bytes of the zip");
                continue;
            }
            Err(refusal) => refusal.to_string(),
        };
        if told_as_it_is(&stage) && told_as_it_is(&zip) {
            assert!(said.starts_with("tar could not unpack the zip: "), "{slug}: {said}");
        } else {
            assert_eq!(said, "tar did not start: the name is too long", "{slug}");
        }
        assert_eq!(tree(&at), everything, "{slug}: nothing is changed, and no folder of the try is left");
        assert_eq!(install.stage_zip("9.9.9", &zip).unwrap_err().to_string(), said, "{slug}: the same press is the same refusal");
        assert_eq!(tree(&at), everything, "{slug}");
        assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some("v2"), Some("v1")), "{slug}: the pointers are as they were");

        // The way on is the person's: the install is in a shorter folder, which is where a person who has read the words puts it, and the same zip is pressed again.
        let moved = at.join(name);
        rename_over(&root, &moved).unwrap();
        assert_eq!(tree(&moved), in_root, "{slug}: the install is whole where it is now");
        let (updates_before, other_before) = (tree(&updates), tree(&other));
        let install = Install::at(&moved);
        let exe = install.stage_zip("9.9.9", &zip).unwrap_or_else(|refusal| panic!("{slug}: the same zip in a shorter folder: {refusal}"));
        assert_eq!(exe, moved.join("9.9.9").join(EXE), "{slug}");
        assert_eq!(std::fs::read(&exe).unwrap(), PROGRAM, "{slug}: the program is the bytes of the zip");
        assert_eq!(names(&moved.join("9.9.9")), [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "cursio.exe"], "{slug}");
        assert_eq!(names(&moved), ["9.9.9", "current", "cursio-launch.exe", "my notes.txt", "previous", "v1", "v2"], "{slug}: the folder of the try is gone, and nothing of the root of the zip is written beside the builds");
        assert_eq!(tree_without(&moved, &moved.join("9.9.9")), in_root, "{slug}: the old builds, the pointers and the file of the person are as they were");
        assert_eq!(install.current().as_deref(), Some("v2"), "{slug}: a build that is only put beside the others is not current");
        assert_eq!((tree(&updates), tree(&other)), (updates_before, other_before), "{slug}: the zip and the other install are as they were");
    }
}

#[test]
fn a_name_with_spaces_and_marks_is_one_word_of_the_command_line_and_the_zip_opens_in_that_folder_and_in_none_beside_it() {
    let world = fresh("win-unzip-awkward");
    let entries = release("9.9.9", PROGRAM);
    for (at, name) in AWKWARD.into_iter().enumerate() {
        let parent = world.join(format!("case-{at}"));
        // The pieces of the name, as a command line that is split at its spaces would read them, are folders of their own beside it, and stay empty.
        let pieces: Vec<PathBuf> = name.split(' ').filter(|piece| !piece.is_empty() && *piece != name).map(|piece| parent.join(piece)).collect();
        for piece in &pieces {
            std::fs::create_dir_all(piece).unwrap();
        }
        let zips = parent.join("zips and (more) zips");
        std::fs::create_dir_all(&zips).unwrap();
        let zip = write_zip(&zips, "cursio 9.9.9 (windows x64).zip", &entries);
        assert_eq!(names_of(&zip).unwrap_or_else(|said| panic!("{name}: {said}")).len(), entries.len(), "{name}: the list of the zip");

        // The folder as a word of the command line, and with a separator at its end, which a word that is quoted wrongly reads as a quote that is escaped.
        let into = parent.join(name);
        let ended = PathBuf::from(format!("{}\\", parent.join(format!("{name} ended")).display()));
        for folder in [&into, &ended] {
            std::fs::create_dir_all(folder).unwrap();
            extract(&zip, folder).unwrap_or_else(|said| panic!("{name}: {folder:?}: {said}"));
            assert_eq!(tree(folder), opened(&entries), "{name}: {folder:?}");
        }

        // The whole of the way of an update, in an install whose folder has such a name: the list, the check of the names, the opening and the move beside the builds.
        let root = parent.join(format!("{name} install"));
        let install = computer(&root, &["v1"], Some("v1"), None);
        let before = tree(&root);
        let exe = install.stage_zip("9.9.9", &zip).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        assert_eq!(std::fs::read(&exe).unwrap(), PROGRAM, "{name}");
        assert_eq!(tree_without(&root, &root.join("9.9.9")), before, "{name}: the old build and the pointer are as they were, and no folder of the try is left");
        for piece in &pieces {
            assert!(tree(piece).is_empty(), "{name}: nothing is written in {piece:?}");
        }
    }
}
