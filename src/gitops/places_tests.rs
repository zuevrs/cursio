//! The programs that git starts (a hook that calls `npx` or `cargo`, the filter of `git-lfs`, a credential helper) are found as they are from a terminal,
//! though the window that runs git was started from the Dock and has the bare path of one, `/usr/bin:/bin` (`b224`): the places that `gh` is given
//! come after the person's own folders (`gh::with_usual_places`, one function for both), never before them.

#[cfg(unix)]
use super::tests::{Place, set_places};
use super::*;
#[cfg(unix)]
use std::fs;

#[test]
fn the_places_come_after_the_persons_own_folders_and_only_once() {
    let places: Vec<String> = ["/opt/homebrew/bin", "/usr/bin", "/home/me/.local/bin"].iter().map(|place| place.to_string()).collect();
    // The folders of a path are told apart by what the system puts between them: `:` on a Unix and `;` on Windows.
    let path = |folders: &[&str]| std::env::join_paths(folders).unwrap().to_string_lossy().into_owned();
    assert_eq!(gh::path_with(&path(&["/usr/bin", "/bin"]), &places), path(&["/usr/bin", "/bin", "/opt/homebrew/bin", "/home/me/.local/bin"]));
    assert_eq!(gh::path_with("", &places), path(&["/opt/homebrew/bin", "/usr/bin", "/home/me/.local/bin"]), "a path that is not set is the places");
    assert_eq!(
        gh::path_with(&path(&["/mine/bin", "", "/usr/bin", ""]), &places),
        path(&["/mine/bin", "/usr/bin", "/opt/homebrew/bin", "/home/me/.local/bin"]),
        "an empty entry is no folder"
    );
    assert_eq!(
        gh::path_with(&path(&["/opt/homebrew/bin", "/mine"]), &places),
        path(&["/opt/homebrew/bin", "/mine", "/usr/bin", "/home/me/.local/bin"]),
        "a place that the person has is where they have it"
    );
    assert_eq!(gh::path_with(&path(&["/a", "/b"]), &[]), path(&["/a", "/b"]));
}

/// A program of this name that says `word` in the file that it is given, in a folder of the test's own.
#[cfg(unix)]
fn tool_in(folder: &Path, word: &str) {
    fs::create_dir_all(folder).unwrap();
    crate::testkit::stage::executable(&folder.join("lint-tool"), format!("#!/bin/sh\necho {word} >> \"$1\"\n"));
}

#[cfg(unix)]
#[test]
fn a_hook_finds_a_program_in_a_usual_place_though_the_window_has_a_bare_path() {
    let Some(place) = Place::new("bare-path") else { return };
    let repo = place.repo("r");
    // What a window that was started from the Dock has for a path, and a folder that stands for `/opt/homebrew/bin`, with a program in it.
    let usual = place.dir.join("usual");
    tool_in(&usual, "linted");
    place.path_is("/usr/bin:/bin");
    set_places(Some(vec![usual.display().to_string()]));
    let marker = place.dir.join("marker");
    place.hook("pre-commit", &format!("lint-tool {}", marker.display()));
    place.write(&repo, "a.txt", "a\n");
    stage(&repo, &["a.txt".to_string()]).unwrap();
    let made = commit(&repo, "with a hook that needs a usual place", false);
    assert!(made.is_ok(), "the hook is found in the usual place: {made:?}");
    assert_eq!(fs::read_to_string(&marker).unwrap(), "linted\n", "and it ran, once");
}

#[cfg(unix)]
#[test]
fn what_is_first_on_the_persons_own_path_runs_before_what_is_in_a_usual_place() {
    let Some(place) = Place::new("own-path-first") else { return };
    let repo = place.repo("r");
    let (mine, usual) = (place.dir.join("mine"), place.dir.join("usual"));
    tool_in(&mine, "mine");
    tool_in(&usual, "usual");
    place.path_is(&format!("/usr/bin:/bin:{}", mine.display()));
    set_places(Some(vec![usual.display().to_string()]));
    let marker = place.dir.join("marker");
    place.hook("pre-commit", &format!("lint-tool {}", marker.display()));
    place.write(&repo, "a.txt", "a\n");
    stage(&repo, &["a.txt".to_string()]).unwrap();
    commit(&repo, "with a hook", false).unwrap();
    assert_eq!(fs::read_to_string(&marker).unwrap(), "mine\n", "a folder of the person's own is not behind a usual place");
}
