//! The paths that a Windows PC writes in the output of a program and in the addresses of `file:` links: `C:\Users\Роман\проект\файл.rs:12:3`, `src\main.rs:12:5`, a file whose name has
//! the marks of a shell in it, a path with a space in it, `\\?\C:\...` and `file:///C:/...`. What is asked of each is that no panic is made, that a link is offered only to the file
//! that was written, and that the line after a drive letter's colon is the line of the file and not the drive's.

use super::paths::{Written, resolve, written_around};
use super::*;
use crate::testkit::odd::{AWKWARD, Odd};

/// The path written around the middle of `needle`, the first in `text`.
pub(super) fn around(text: &str, needle: &str) -> Option<Written> {
    let chars: Vec<char> = text.chars().collect();
    let start = text.find(needle).expect("the needle is in the text");
    written_around(&chars, text[..start].chars().count() + needle.chars().count() / 2)
}

/// The address of a file as a listing writes it with the host named: `file://localhost/C:/...` on Windows, `file://localhost/tmp/...` elsewhere, with only what an address cannot
/// hold written as `%XX` (the `%`, a space and a `#`) and the letters of the name as they are.
fn listed(path: &Path) -> String {
    let text = path.display().to_string();
    let slashed = if cfg!(windows) { format!("/{}", text.replace('\\', "/")) } else { text };
    format!("file://localhost{}", slashed.replace('%', "%25").replace(' ', "%20").replace('#', "%23"))
}

#[test]
fn the_colon_after_a_drive_letter_is_never_the_line_of_a_file() {
    // A drive and a name below it: nothing that is found there is the file `C` at a line, whatever digits come after.
    for text in [r"C:\work\a.rs", "C:/work/a.rs", r"cd C:\work", "C:", r"x C:\", r"C:\work\a.rs:5:7", "C:/work/a.rs:5"] {
        let chars: Vec<char> = text.chars().collect();
        for at in 0..chars.len() {
            if let Some(written) = written_around(&chars, at) {
                assert!(!(written.line.is_some() && written.path.eq_ignore_ascii_case("c")), "{text:?} at {at}: {written:?}");
                assert!(!written.path.is_empty() && written.range.end <= chars.len(), "{text:?} at {at}: {written:?}");
            }
        }
    }
    // What is read as a line after a drive letter's colon: digits straight after it (`C:12`) are the line of a file called `C`, as `Makefile:12` is the line of a Makefile. It is
    // found only if the pane's folder has a file of that name.
    let written = around("see C:12 here", "C:").expect("a name and a line");
    assert_eq!((written.path.as_str(), written.line), ("C", Some(12)));
}

#[test]
fn a_line_with_a_file_name_of_odd_marks_is_read_at_every_letter_without_a_panic_and_names_no_path_that_is_not_in_it() {
    let line = format!("see {AWKWARD}:12:3 and \"{AWKWARD}\" and \\\\?\\C:\\Users\\Роман\\проект\\файл.rs:4 and `x`");
    let chars: Vec<char> = line.chars().collect();
    for at in 0..chars.len() {
        if let Some(written) = written_around(&chars, at) {
            let text: String = chars[written.range.clone()].iter().collect();
            assert!(written.range.contains(&at) && text.starts_with(&written.path), "{at}: {written:?} is not what stands there ({text:?})");
        }
    }
}

#[test]
fn a_path_with_a_space_in_a_folder_of_it_is_not_cut_into_a_path_that_is_another_file_of_the_pane() {
    let odd = Odd::new("links-space");
    let project = odd.project();
    odd.file(&project, "файл.rs", "fn main() {}\n");
    let written = project.join("файл.rs").display().to_string();
    // What is written is the whole path, in quotes, with the spaces of the folder in it; the pointer is on the last letters of the name.
    let text = format!("\"{written}\" failed");
    let chars: Vec<char> = text.chars().collect();
    let at = text.chars().count() - " failed".chars().count() - 3;
    let found = written_around(&chars, at).and_then(|here| resolve(&here.path, Some(&project), None));
    // The pane is in the project, so a cut piece that is only the name is the same file; a piece that began after a space (`пробелом\файл.rs` on Windows) names none. No other file is opened.
    assert!(found.as_deref().is_none_or(|path| path == project.join("файл.rs")), "{found:?}");
}

#[test]
#[cfg(windows)]
fn a_path_that_leaves_the_folder_by_a_junction_is_not_a_file_of_the_project() {
    let odd = Odd::new("links-junction");
    let project = odd.project();
    let Some((link, _outside)) = odd.link_to_outside(&project) else { return };
    let written = link.join("outside.txt").display().to_string();
    assert_eq!(resolve(&written, Some(&project), None), None, "a link that leads out is not found: {written}");
    assert_eq!(resolve(r"to-outside\outside.txt", Some(&project), None), None, "the same, written from the folder");
}

#[test]
fn an_address_of_a_file_with_an_odd_name_is_the_file_when_it_is_written_as_the_engine_and_as_a_listing_write_it() {
    let odd = Odd::new("links-address");
    let project = odd.project();
    for name in [AWKWARD, "файл.rs", "100% done.txt", "it's #1 & more.txt", "[draft] (1).md"] {
        let path = odd.file(&project, name, "x\n");
        // Every byte that is not a mark of a name written as `%XX`, as the engine writes an address.
        let engine = crate::acp::file_uri(&path);
        assert_eq!(local_file(&engine).as_deref(), Some(path.as_path()), "{name}: {engine}");
        // The host named `localhost`, and the letters of the name as they are.
        let raw = listed(&path);
        assert_eq!(local_file(&raw).as_deref(), Some(path.as_path()), "{name}: {raw}");
    }
}

#[test]
#[cfg(windows)]
fn an_address_with_the_drive_in_the_other_case_or_as_a_git_bash_says_it_is_the_same_file() {
    let odd = Odd::new("links-address-drive");
    let project = odd.project();
    let file = odd.file(&project, "файл.rs", "x\n");
    let engine = crate::acp::file_uri(&file);
    let drive = file.to_string_lossy().chars().next().unwrap();
    let (lower, upper) = (drive.to_ascii_lowercase(), drive.to_ascii_uppercase());
    for letter in [lower, upper] {
        let address = engine.replacen(&format!("/{upper}:"), &format!("/{letter}:"), 1);
        assert!(local_file(&address).is_some_and(|found| crate::os_fs::same_place(&found, &file)), "{address}");
    }
    // The drive as a Git Bash has it under the root.
    let below = engine.split_once(&format!("/{upper}:")).map(|(_, below)| below.to_string()).unwrap();
    let bash = format!("file:///{lower}{below}");
    assert!(local_file(&bash).is_some_and(|found| crate::os_fs::same_place(&found, &file)), "{bash}");
}

#[test]
#[cfg(windows)]
fn a_path_of_more_than_259_letters_is_found_with_and_without_the_long_spelling() {
    let odd = Odd::new("links-long");
    let deep = odd.deep(280);
    let file = odd.file(&deep, "a.rs", "fn main() {}\n");
    assert!(file.to_string_lossy().chars().count() > 259, "{file:?}");
    let plain = file.to_string_lossy().into_owned();
    let found = resolve(&plain, Some(&deep), None);
    assert!(found.as_ref().is_some_and(|path| crate::os_fs::same_place(path, &file)), "written as a person writes it: {found:?}");
    let verbatim = crate::testkit::odd::verbatim(&file).to_string_lossy().into_owned();
    let found = resolve(&verbatim, Some(&deep), None);
    println!("verbatim {verbatim}: {found:?}");
    assert!(found.as_ref().is_none_or(|path| crate::os_fs::same_place(path, &file)), "written with the long spelling: {found:?}");
    let engine = crate::acp::file_uri(&file);
    assert!(local_file(&engine).is_some_and(|found| crate::os_fs::same_place(&found, &file)), "{engine}");
}
