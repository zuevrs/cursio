//! A file that is not UTF-8 text is staged, unstaged and taken back by the bytes that it has. Windows-1251 (Cyrillic) and Windows-1252 (the west) are what the PCs of Windows kept their
//! source files in, and `git diff` writes such a file as it is: the lines of a hunk that were read as text have U+FFFD where a letter was, and a patch made of them puts those three
//! bytes in the index or the folder in the place of the letter (or is refused, where it has to find the letter in what is there).

use super::tests::Place;
use super::*;
use std::fs;

/// "Привет" in Windows-1251.
const OLD: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2 1251";
/// "Мир" in Windows-1251.
const OTHER: &[u8] = b"\xCC\xE8\xF0 1251";
/// "café" in Windows-1252: one byte of the letter, and no whole letter of UTF-8.
const CAFE: &[u8] = b"caf\xE9 1252";
const PLAIN: &[u8] = b"plain ascii";

/// A line of the file before and after the person changed it: each of the cases of a letter that is not UTF-8, put in, taken out and changed.
const CASES: &[(&str, &[u8], &[u8])] = &[("put in", PLAIN, OLD), ("taken out", OLD, PLAIN), ("changed", OLD, OTHER), ("in Windows-1252", CAFE, PLAIN)];

/// A file of seven lines whose fourth is `line`: the lines about it, which a hunk has for its context, are plain.
fn file_with(line: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in [&b"one"[..], b"two", b"three", line, b"five", b"six", b"seven"] {
        bytes.extend_from_slice(row);
        bytes.push(b'\n');
    }
    bytes
}

/// The bytes with every one that is no plain letter in view, so that a letter of Windows-1251 and its replacement in UTF-8 are not the same on the screen.
fn shown(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| match byte {
        b'\n' => "\\n".to_string(),
        0x20..=0x7e => (*byte as char).to_string(),
        _ => format!("\\x{byte:02X}"),
    }).collect()
}

/// A project with `f.txt` committed with `committed` for its fourth line and written with `edited`: the place, the project, and the two files.
fn project(name: &str, committed: &[u8], edited: &[u8]) -> Option<(Place, std::path::PathBuf, Vec<u8>, Vec<u8>)> {
    let place = Place::new(name)?;
    let repo = place.repo("p");
    let (committed, edited) = (file_with(committed), file_with(edited));
    fs::write(repo.join("f.txt"), &committed).unwrap();
    place.save(&repo, "first");
    fs::write(repo.join("f.txt"), &edited).unwrap();
    Some((place, repo, committed, edited))
}

/// What the index holds as `f.txt`.
fn indexed(place: &Place, repo: &Path) -> Vec<u8> {
    place.raw(repo, &["cat-file", "blob", ":f.txt"]).stdout
}

/// Every case that came out as something else than `wanted` says, with what was done and what was found.
fn all_as_they_are(name: &str, what: &str, mut result: impl FnMut(&Place, &Path, &[u8], &[u8]) -> (Result<(), Error>, Vec<u8>, Vec<u8>)) {
    let mut wrong = Vec::new();
    for (case, committed, edited) in CASES {
        let Some((place, repo, committed, edited)) = project(name, committed, edited) else { return };
        let (said, found, wanted) = result(&place, &repo, &committed, &edited);
        if said.is_err() || found != wanted {
            wrong.push(format!("{case}: {said:?}, {what} has {} and not {}", shown(&found), shown(&wanted)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_hunk_of_a_file_that_is_not_utf8_is_staged_with_the_bytes_that_it_has() {
    all_as_they_are("legacy-stage", "the index", |place, repo, _, edited| {
        let head = hunks(repo, "f.txt", Scope::Unstaged).unwrap()[0].head.clone();
        let said = stage_hunk(repo, "f.txt", &head);
        (said, indexed(place, repo), edited.to_vec())
    });
}

#[test]
fn a_hunk_of_a_file_that_is_not_utf8_is_unstaged_with_the_bytes_that_it_has() {
    all_as_they_are("legacy-unstage", "the index", |place, repo, committed, _| {
        place.git(repo, &["add", "f.txt"]);
        let head = hunks(repo, "f.txt", Scope::Staged).unwrap()[0].head.clone();
        let said = unstage_hunk(repo, "f.txt", &head);
        (said, indexed(place, repo), committed.to_vec())
    });
}

#[test]
fn a_hunk_of_a_file_that_is_not_utf8_is_taken_back_with_the_bytes_that_it_has() {
    all_as_they_are("legacy-revert", "the file", |_, repo, committed, _| {
        let head = hunks(repo, "f.txt", Scope::Unstaged).unwrap()[0].head.clone();
        let said = revert_hunk(repo, "f.txt", &head);
        (said, fs::read(repo.join("f.txt")).unwrap(), committed.to_vec())
    });
}

/// The patch of a hunk is made of the bytes of the diff as they are: the letters of Windows-1251 in its lines, a line that ends with CR LF among lines that end with LF, and the name of the place in
/// a head that a git wrote with a byte that is no UTF-8 (the head that a window holds of it has the replacement character there, and finds the hunk by it).
#[test]
fn the_patch_of_a_hunk_is_made_of_the_bytes_of_the_diff_as_they_are() {
    let diff: &[u8] = b"diff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n@@ -2,4 +2,4 @@ caf\xE9\n two\n-\xCF\xF0\xE8\n+\xCC\xE8\xF0\r\n five\r\n six\n";
    let head = "@@ -2,4 +2,4 @@ caf\u{FFFD}";
    let put = patch_bytes_for("f.txt", diff, head, false).unwrap();
    assert_eq!(
        shown(&put),
        shown(b"diff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n@@ -2,4 +2,4 @@ caf\xEF\xBF\xBD\n two\n-\xCF\xF0\xE8\n+\xCC\xE8\xF0\r\n five\r\n six\n")
    );
    let taken = patch_bytes_for("f.txt", diff, head, true).unwrap();
    assert_eq!(
        shown(&taken),
        shown(b"diff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n@@ -2,4 +2,4 @@ caf\xEF\xBF\xBD\n two\n+\xCF\xF0\xE8\n-\xCC\xE8\xF0\r\n five\r\n six\n")
    );
    assert_eq!(patch_bytes_for("f.txt", diff, "@@ -9,4 +9,4 @@", false), None, "a head that is not in the diff");
}
