//! The files that the field offers are read against the folder of the Thread and no other. A Thread whose folder is gone, is empty of the file, or was never said offers no file that is only known by its name
//! because the folder that Cursio was started in has one of that name, and a press on the chip attaches nothing from there. The program of a test is started in a folder of the test's own for that: the
//! cases are run again by a process that was started in a launch folder that holds `src/file.rs` (`in_a_launch_folder`).

use super::*;
use crate::chat::Detail;
use crate::testkit::scratch;

/// What a process of the suite is told when a test above started it, in the launch folder that is named: the test that is run again by `in_a_launch_folder` does nothing otherwise.
const LAUNCHED_IN: &str = "CURSIO_TEST_LAUNCHED_IN";

/// Runs the test `child` of this module again in a process that was started in `launch`, with a home of its own, and says what it said.
fn in_a_launch_folder(launch: &Path, child: &str) {
    let home = scratch::fresh("launch-home");
    let name = format!("{}::{child}", module_path!().split_once("::").expect("a crate and a module").1);
    let ran = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([name.as_str(), "--exact", "--test-threads=1", "--nocapture"])
        .current_dir(launch)
        .env(LAUNCHED_IN, launch)
        .env("HOME", &home)
        .output()
        .expect("the test binary runs");
    let (said, told) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    assert!(said.contains("1 passed") && ran.status.success(), "{child} run in the folder {launch:?} did not pass:\n{said}\n{told}");
}

/// A Thread that works in `words`, with one read for each of the paths, which are what its calls name in their details.
fn log_naming(words: &str, paths: &[&str]) -> chat::ChatLog {
    let mut log = chat::ChatLog { cwd: words.to_string(), ..Default::default() };
    for (ix, path) in paths.iter().enumerate() {
        let id = format!("t{ix}");
        log.apply(chat::Event::ToolBegan { id: id.clone(), title: "Read".into(), kind: "read".into(), parent: None, agent: None, args: None });
        log.apply(chat::Event::ToolEnded { id, title: "Read".into(), ok: true, details: vec![Detail::File((*path).to_string())], stopped: false });
    }
    log
}

/// A project of the test's own with `src/file.rs` in it, as the folder of a Thread that has the file.
fn a_project_with_the_file() -> PathBuf {
    let project = scratch::fresh_project("named-with-file");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src/file.rs"), "pub fn b() {}\n").unwrap();
    project
}

#[test]
fn a_path_is_itself_where_it_is_whole_and_below_the_folder_of_the_thread_where_it_is_not_and_names_no_file_where_there_is_no_folder() {
    let base = scratch::fresh("named-base");
    let whole = base.join("a").join("b.rs");
    let said = whole.to_string_lossy().into_owned();
    assert_eq!(file_named(&said, None), Some(whole.clone()), "a whole path needs no folder");
    assert_eq!(file_named(&said, Some(&base)), Some(whole.clone()));
    assert_eq!(file_named("a/b.rs", Some(&base)), Some(whole.clone()), "a path that is not whole is below the folder");
    assert_eq!(file_named("  a/b.rs  ", Some(&base)), Some(whole), "a blank round it is no part of it");
    assert_eq!(file_named("a/b.rs", None), None, "with no folder it names no file: it is not read against the folder that the program was started in");
    assert_eq!(file_named("a/b.rs", Some(Path::new(""))), None, "an empty folder is none");
    assert_eq!(file_named("a/b.rs", Some(Path::new("project"))), None, "and so is one that is not whole, which would be read from wherever the program is");
    assert_eq!(file_named("", Some(&base)), None);
    assert_eq!(file_named("   ", Some(&base)), None);
}

#[test]
fn the_chip_is_drawn_and_pressed_by_one_rule_whatever_the_folder_is() {
    let with = a_project_with_the_file();
    let empty = scratch::fresh_project("named-empty");
    let gone = scratch::fresh("named-gone").join("project");
    let outside = scratch::fresh("named-outside");
    std::fs::write(outside.join("x.txt"), "x").unwrap();
    let outside_whole = outside.join("x.txt").to_string_lossy().into_owned();
    let cases = ["src/file.rs", "src/missing.rs", "Cargo.toml", "", outside_whole.as_str()];
    for base in [None, Some(with.as_path()), Some(empty.as_path()), Some(gone.as_path()), Some(Path::new("project"))] {
        for candidate in cases {
            let pressed = file_named(candidate, base).is_some_and(|file| file.is_file());
            assert_eq!(files_there(&[candidate], base), [pressed], "{candidate:?} in {base:?}: the chip that is drawn is the file that a press attaches");
            assert_eq!(is_a_file_here(candidate, base), pressed, "{candidate:?} in {base:?}: so is the file that the look of the calls finds");
        }
    }
}

#[test]
fn a_relative_file_of_the_folder_that_the_program_was_started_in_is_not_a_file_of_a_thread_that_has_no_folder() {
    // The run of the suite is started in the folder of the crate, which holds `Cargo.toml`: where it does not, there is nothing to be mistaken for.
    if !Path::new("Cargo.toml").is_file() {
        return;
    }
    assert_eq!(files_there(&["Cargo.toml"], None), [false], "no folder, no file of the folder that the program was started in");
    assert!(!is_a_file_here("Cargo.toml", None));
    let gone = scratch::fresh("named-gone-cargo").join("project");
    assert_eq!(files_there(&["Cargo.toml"], Some(&gone)), [false], "a folder that is gone is not read as the folder that the program was started in");
    let (files, _) = derive_suggestions(&log_naming(&gone.to_string_lossy(), &["Cargo.toml"]));
    assert!(files.is_empty(), "and the look at the calls of its Thread offers nothing of it: {files:?}");
    let (files, _) = derive_suggestions(&log_naming("", &["Cargo.toml"]));
    assert!(files.is_empty(), "a Thread that never said its folder offers nothing of it either: {files:?}");
}

#[test]
fn a_thread_whose_folder_is_gone_or_has_no_such_file_or_is_not_known_offers_nothing_of_the_launch_folder_and_one_that_has_the_file_offers_its_own() {
    let launch = scratch::fresh("launch-a");
    std::fs::create_dir_all(launch.join("src")).unwrap();
    std::fs::write(launch.join("src/file.rs"), "pub fn a() {}\n").unwrap();
    in_a_launch_folder(&launch, "the_launch_folder_cases");
}

#[test]
fn the_launch_folder_cases() {
    let Some(launch) = std::env::var_os(LAUNCHED_IN).map(PathBuf::from) else { return };
    assert_eq!(std::env::current_dir().unwrap().canonicalize().unwrap(), launch.canonicalize().unwrap(), "this process was started in the launch folder A");
    assert!(Path::new("src/file.rs").is_file(), "and A holds src/file.rs, which is what the system reads a relative path against");
    let offered = |words: &str, named: &[&str]| derive_suggestions(&log_naming(words, named)).0;

    // The folder B of the Thread is a whole path, and it vanishes.
    let gone = scratch::fresh("launch-b-gone").join("project");
    std::fs::create_dir_all(gone.join("src")).unwrap();
    std::fs::remove_dir_all(&gone).unwrap();
    assert!(offered(&gone.to_string_lossy(), &["src/file.rs"]).is_empty(), "B is gone: the file of A is not offered");
    assert_eq!(files_there(&["src/file.rs"], Some(&gone)), [false], "nor is it drawn when it is looked at again");
    assert_eq!(file_named("src/file.rs", Some(&gone)), Some(gone.join("src/file.rs")), "a press reads it against B, which is gone, and so attaches nothing: it is never A's");
    assert!(!is_a_file_here("src/file.rs", Some(&gone)));

    // B is there and has no such file.
    let empty = scratch::fresh_project("launch-b-empty");
    assert!(offered(&empty.to_string_lossy(), &["src/file.rs"]).is_empty(), "B is empty: the file of A is not offered");
    assert_eq!(files_there(&["src/file.rs"], Some(&empty)), [false]);

    // B is there and has the file: its own is offered, and it is B's that a press attaches.
    let with = a_project_with_the_file();
    assert_eq!(offered(&with.to_string_lossy(), &["src/file.rs"]), ["src/file.rs"], "B has the file: it is offered");
    assert_eq!(files_there(&["src/file.rs"], Some(&with)), [true]);
    assert_eq!(file_named("src/file.rs", Some(&with)), Some(with.join("src/file.rs")), "and a press attaches B's");

    // No folder is said, or one that is no whole path: A is none of the Thread's.
    for words in ["", "   ", "project", "./project"] {
        assert!(offered(words, &["src/file.rs"]).is_empty(), "{words:?} says no folder: the file of A is not offered");
    }
    assert_eq!(files_there(&["src/file.rs"], None), [false]);
    assert_eq!(file_named("src/file.rs", None), None, "and a press has no file");
    assert!(!is_a_file_here("src/file.rs", None));

    // A whole path is itself, whatever the folder is.
    let whole = launch.join("src/file.rs").to_string_lossy().into_owned();
    for words in [gone.to_string_lossy().into_owned(), empty.to_string_lossy().into_owned(), String::new()] {
        assert_eq!(offered(&words, &[whole.as_str()]), [whole.clone()], "a whole path is the file that it names, in the Thread of {words:?}");
    }
    assert_eq!(files_there(&[whole.as_str()], Some(&gone)), [true]);
    assert_eq!(file_named(&whole, None), Some(launch.join("src/file.rs")));
}

#[cfg(windows)]
#[test]
fn a_share_or_a_drive_that_a_path_does_not_have_whole_names_no_file_of_the_folder() {
    let proj = Path::new(r"C:\proj");
    assert_eq!(file_named(r"\\server\share\a.rs", None), None, "a share is another computer's file");
    assert_eq!(file_named(r"\\server\share\a.rs", Some(proj)), None, "unless the folder is on it");
    assert!(file_named(r"\\server\share\a.rs", Some(Path::new(r"\\server\share\proj"))).is_some());
    assert_eq!(file_named(r"\notes.md", Some(proj)), None, "a root with no drive is read against the drive of the program");
    assert_eq!(file_named(r"D:notes.md", Some(proj)), None, "and so is a drive with no root");
    assert_eq!(file_named(r"notes.md", Some(proj)), Some(Path::new(r"C:\proj\notes.md").to_path_buf()));
}
