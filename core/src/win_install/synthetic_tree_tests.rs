//! An install in a synthetic profile, and what the update leaves of everything that is not the install: the work of the person, the preferences and saved tabs of Cursio and another install of the same
//! kind beside this one stay as they were through an update, one that fails and a way back; an install in a path with spaces, brackets, other alphabets and a drive letter in the other case is the same
//! install; a try that was cut while it opened a zip leaves the next one a clean start; and a build that is no build (a name that is no folder's, a program that is not there, one that says another version)
//! is never made current, and never takes the place of the working copy. Nothing is started: the programs are bytes, and a program that runs is a file that the test holds open. The zips are opened by
//! the `tar` of the system, as an update opens them.

#![cfg(windows)]

use super::beside::{check, install_around, put_beside, switch};
use super::says::Said;
use super::swap_failure_tests::{arrives, both, computer, held, named, names, on_disk, strings};
use super::zip_tests::{release, write_zip};
use super::{EXE, STAGE, version_that_runs};
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};

/// Every file and folder under `dir`, by its place below `dir`, with what a file holds: the tree as it is.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(base: &Path, dir: &Path, found: &mut Vec<(String, Option<Vec<u8>>)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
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
    found
}

/// What an update must leave as it was: the whole of `world` but the builds, the pointers and the small program of the install at `root`. What a person put in the folder of the builds stays too.
fn untouched(world: &Path, root: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let inside = format!("{}\\", root.strip_prefix(world).unwrap().to_string_lossy());
    tree(world)
        .into_iter()
        .filter(|(place, _)| match place.strip_prefix(inside.as_str()) {
            Some(below) => below.starts_with("my notes.txt") || below.starts_with("notes"),
            None => true,
        })
        .collect()
}

#[test]
fn an_update_one_that_fails_and_a_way_back_touch_nothing_outside_the_builds_and_their_pointers() {
    let world = fresh("win-tree-untouched");
    let profile = world.join("Users").join("Иван Петров");
    let programs = profile.join("AppData").join("Local").join("Programs");
    let (root, other) = (programs.join("Cursio"), programs.join("Cursio Dev"));
    let data = profile.join("AppData").join("Roaming").join("Cursio");
    let projects = profile.join("Documents").join("Проекты").join("приложение");

    // The work of the person, and what Cursio keeps of theirs.
    for (file, text) in [
        (projects.join("src").join("main.rs"), "fn main() {}\n"),
        (projects.join(".git").join("HEAD"), "ref: refs/heads/main\n"),
        (projects.join("README.md"), "# a project\n"),
        (data.join("config.toml"), "theme = \"dark\"\n"),
        (data.join("state.json"), "{\"version\":1,\"tabs\":[]}\n"),
        (data.join("sessions").join("one.jsonl"), "{}\n"),
        (data.join("update-tried"), "0.1.0-alpha.9\n"),
        (data.join("launches"), "a record of starts\n"),
    ] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    // Another install of the same kind beside this one, with builds of the same names, one of which runs (its program is held).
    computer(&other, &["v1", "v2", "v3"], Some("v3"), Some("v2"));
    let running = held(&other.join("v1").join(EXE));
    // This install, and what a person put in the folder of its builds: a note, and a folder whose name could be a build's and that holds no program.
    let install = computer(&root, &["v1", "v2", "v3", "v4", "v5"], Some("v4"), Some("v3"));
    std::fs::write(root.join("my notes.txt"), "to do\n").unwrap();
    std::fs::create_dir_all(root.join("notes")).unwrap();
    std::fs::write(root.join("notes").join("a.txt"), "x\n").unwrap();
    let before = untouched(&world, &root);
    assert!(before.len() > 20, "the tree that is looked at is the whole profile: {} entries", before.len());

    // An update: a build comes beside the others, is made current, and the builds beyond the newest three are taken away.
    arrives(&root, "v6");
    let applied = switch(&install, "v6").unwrap();
    assert_eq!(applied.removed, strings(&["v3", "v2", "v1"]));
    assert_eq!(both(&install), named("v6", "v4"));
    // An update that fails at its pointer, and a retry that goes through.
    arrives(&root, "v7");
    let hold = held(&root.join(super::CURRENT));
    assert!(switch(&install, "v7").is_err());
    assert_eq!(both(&install), named("v6", "v4"), "a swap that did not happen leaves the way back as it was");
    drop(hold);
    switch(&install, "v7").unwrap();
    assert_eq!(both(&install), named("v7", "v6"));
    // A way back, as the card of the recovery makes it.
    let back = crate::remote_update::plan_rollback(&install.there()).unwrap();
    install.apply(&back).unwrap();
    assert_eq!(both(&install), named("v6", "v7"));

    assert_eq!(untouched(&world, &root), before, "the projects, the preferences and saved tabs, the other install with the same names, and what the person put in the folder of the builds are as they were");
    assert_eq!(std::fs::read(other.join("v1").join(EXE)).unwrap(), b"program v1", "the program of the other install that runs is not touched");
    drop(running);
}

#[test]
fn an_install_in_a_path_with_spaces_brackets_and_other_alphabets_is_one_install_in_either_case_of_its_drive() {
    let world = fresh("win-odd-paths");
    let root = world.join("Пользователь Ünal (тест)").join("AppData").join("Local").join("Programs").join("Cursio 新");
    let install = computer(&root, &["v1", "v2", "v3", "v4"], Some("v3"), Some("v2"));

    // The same place with the letter of its drive in the other case: Windows takes the two for one folder.
    let text = root.to_string_lossy().into_owned();
    let (drive, rest) = text.split_at(1);
    let other_case = if drive.chars().all(|letter| letter.is_ascii_uppercase()) { drive.to_ascii_lowercase() } else { drive.to_ascii_uppercase() };
    let flipped = PathBuf::from(format!("{other_case}{rest}"));
    assert_ne!(flipped.to_string_lossy(), text, "the scratch folder is on a drive that has a letter: {text}");
    assert!(flipped.join("v3").join(EXE).is_file(), "Windows reads both as one file");

    let program = flipped.join("v3").join(EXE);
    assert_eq!(version_that_runs(&root, &program).as_deref(), Some("v3"), "a program is the build of its folder, whatever the case of the drive that names it");
    assert_eq!(install.runs_current(&program), Some(true));
    assert_eq!(install.runs_current(&flipped.join("v2").join(EXE)), Some(false), "the build before is not the one that is current");
    let around = install_around(&program).expect("an install is found from a program in it, whichever way its drive is written");
    assert_eq!(both(&around), named("v3", "v2"), "and it reads the same pointers");

    // An update in that place: made current, and the builds beyond the newest three taken away, folders and all.
    arrives(&root, "v5");
    let applied = switch(&around, "v5").unwrap();
    assert_eq!(applied.removed, strings(&["v2", "v1"]));
    assert_eq!(both(&install), named("v5", "v3"));
    assert_eq!(names(&root), strings(&["current", "cursio-launch.exe", "previous", "v3", "v4", "v5"]));
}

#[test]
fn a_try_that_was_cut_while_it_opened_a_zip_leaves_the_next_try_a_clean_start() {
    let world = fresh("win-cut-in-staging");
    // The `tar` of the system reads the path that it opens a zip into in the ANSI page of the computer, so this root keeps to ASCII; the other alphabets are tried where no `tar` runs (the test of the drive's case).
    let root = world.join("Programs (x86)").join("Cursio beta");
    let install = computer(&root, &["v1", "v2"], Some("v2"), Some("v1"));
    let zip = write_zip(&world, "cursio-v3-windows-x64.zip", &release("v3", b"the new program"));
    let before = on_disk(&install);

    // What a kill leaves: the folder of the try with a build in it that is whole and was not yet moved, and with the half of a program, and the folder of the build itself with no program.
    let stage = root.join(format!("{STAGE}v3"));
    std::fs::create_dir_all(stage.join("v3")).unwrap();
    std::fs::write(stage.join("v3").join(EXE), b"the program of a try that was cut").unwrap();
    std::fs::write(stage.join("v3").join("cursio.exe.part"), b"half a program").unwrap();
    std::fs::create_dir_all(root.join("v3")).unwrap();
    std::fs::write(root.join("v3").join("LICENSE"), b"left by a cut").unwrap();

    put_beside(&install, "v3", &zip).unwrap();
    assert_eq!(std::fs::read(root.join("v3").join(EXE)).unwrap(), b"the new program", "the build is the one in the zip, and nothing a cut left is in it");
    assert_eq!(std::fs::read(root.join("v3").join("LICENSE")).unwrap(), b"licence LICENSE");
    assert!(!root.join("v3").join("cursio.exe.part").exists() && !stage.exists());
    assert_eq!(both(&install), named("v2", "v1"), "putting a build beside the others is no swap");
    assert_eq!(names(&root), strings(&["current", "cursio-launch.exe", "previous", "v1", "v2", "v3"]));
    let after = on_disk(&install);
    assert_eq!((&before.0, &before.1), (&after.0, &after.1), "the pointers are as they were, byte for byte");
}

fn said(version: &str, wire: u32) -> Result<Said, String> {
    Ok(Said { version: version.to_string(), wire })
}

#[test]
fn a_staged_build_that_is_no_build_is_never_made_current_and_never_takes_the_place_of_the_working_copy() {
    let world = fresh("win-not-a-build");
    let root = world.join("Programs").join("Cursio");
    let install = computer(&root, &["v1", "v2", "v3"], Some("v2"), Some("v1"));
    let ours = crate::wire::VERSION;
    let before = tree(&root);

    // A name that is no folder's is not asked and not made current, whichever way it is written.
    let too_long = "x".repeat(41);
    for name in ["", ".", "..", "..\\v2", "v2\\..", "v2/", "C:v2", "CON", "nul.x", "v2.", "v2 ", " v2", "v2:stream", "-v2", too_long.as_str()] {
        assert!(check(&install, name, ours, |_| panic!("{name:?} is no name of a build's folder, and nothing is asked of it")).is_err(), "{name:?}");
        assert!(switch(&install, name).is_err(), "{name:?}");
    }
    assert_eq!(tree(&root), before, "not a file of the install is changed by them");

    // A program that says another version is no build to start, and where it is the build that runs or the one before it, its folder is not taken away for it.
    for working in ["v2", "v1"] {
        let words = check(&install, working, ours, |_| said("v9", ours)).unwrap_err();
        assert!(words.contains("v9"), "{words}");
    }
    assert_eq!(tree(&root), before, "the working copy and the way back are whole after a check that failed");
    // One that is neither is taken away for it, and the next try opens the zip again.
    assert!(check(&install, "v3", ours, |_| said("v9", ours)).is_err());
    assert!(!root.join("v3").exists());
    assert_eq!(both(&install), named("v2", "v1"));

    // A build that has no program, or is not there at all, is not made current.
    arrives(&root, "v4");
    std::fs::remove_file(root.join("v4").join(EXE)).unwrap();
    for version in ["v4", "v5"] {
        assert!(check(&install, version, ours, |_| panic!("there is no program to ask in {version}")).is_err());
        assert!(switch(&install, version).is_err(), "{version}");
    }
    assert_eq!(both(&install), named("v2", "v1"));
    assert_eq!(std::fs::read(root.join("v2").join(EXE)).unwrap(), b"program v2");
}

#[test]
fn a_zip_whose_program_is_empty_or_not_in_it_opens_into_no_build_and_leaves_nothing() {
    let world = fresh("win-empty-program");
    let root = world.join("Programs").join("Cursio");
    let install = computer(&root, &["v1", "v2"], Some("v2"), Some("v1"));
    let before = on_disk(&install);

    let empty = write_zip(&world, "empty.zip", &release("v3", b""));
    let words = put_beside(&install, "v3", &empty).unwrap_err();
    assert!(words.contains("v3/cursio.exe"), "{words}");
    assert_eq!(on_disk(&install), before, "no folder of a try and no build is left");

    let mut entries = release("v3", b"a program");
    entries.retain(|(name, _)| name != "v3/cursio.exe");
    let missing = write_zip(&world, "missing.zip", &entries);
    assert!(put_beside(&install, "v3", &missing).is_err());
    assert_eq!(on_disk(&install), before);
}
