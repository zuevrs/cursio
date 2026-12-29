//! The folder that a clone is made in is given to git as text, so a folder whose name is not text is refused: git is never given another folder than the
//! one that was asked for, and no clone is left in that other one.

use super::*;
use crate::gitops::tests::Place;
use std::ffi::OsString;

/// A folder name that no text holds: a byte that is no letter on a Unix, half of a pair of marks on its own on Windows.
fn not_text() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(b"made-\xff".to_vec())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[0x6d, 0x61, 0x64, 0x65, 0x2d, 0xd800])
    }
}

#[test]
fn a_folder_whose_name_is_not_text_is_refused_and_no_other_folder_is_made_in_its_place() {
    let Some(place) = Place::new("clone-not-text") else { return };
    let seed = place.repo("seed");
    place.write(&seed, "README.md", "hello\n");
    place.save(&seed, "first");
    let remote = place.bare("remote.git");
    place.git(&seed, &["push", "-q", &remote.display().to_string(), "main"]);
    let source = Source::Url(format!("file://{}", remote.display()));

    let dest = place.dir.join(not_text());
    let result = clone(&source, &dest, Limits::USUAL, &Cancel::default(), &mut |_| {});

    assert!(matches!(result, Err(Error::BadPath { .. })), "{result:?}");
    let made: Vec<String> = std::fs::read_dir(&place.dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("made-"))
        .collect();
    assert_eq!(made, Vec::<String>::new(), "a clone was made in a folder that was not asked for");
}
