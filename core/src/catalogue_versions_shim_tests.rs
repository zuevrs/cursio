//! What a script shim on Windows (`pi.cmd`, which is what npm puts on the path for an agent) says when it is asked for its version is read and kept, and it is not started again while it
//! is the file it was (`catalogue_versions.rs`). The shims are scripts of the test's own in a folder of the test's: no agent is run.

use crate::catalogue::{RosterEntry, agent_roster_with};
use crate::config::Config;
use crate::testkit::scratch;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a shim is given: the first start of a program is held back by the system's security software, and the test asks what the shim says and not how soon it starts.
const SHIM_WITHIN: Duration = Duration::from_secs(60);

/// A folder of this test's own with a `bin` and a `home` in it.
fn folder(name: &str) -> PathBuf {
    let dir = scratch::fresh(name);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

/// A `pi.cmd` that says `said` for `--version` and writes a line to the file `count` of the test's folder each time that it is asked. It names the file by its own place (`%~dp0`), which
/// `cmd` fills in as the system spells it: a path written into a script is read in the code page of the console, and the folder of an account with a name of another alphabet is not the folder
/// it was.
fn shim(dir: &Path, said: &str) -> PathBuf {
    let program = dir.join("bin").join("pi.cmd");
    std::fs::write(&program, format!("@echo off\r\nif \"%~1\"==\"--version\" (\r\n  echo run>>\"%~dp0..\\count\"\r\n  echo {said}\r\n)\r\n")).unwrap();
    program
}

fn runs(count: &Path) -> usize {
    std::fs::read_to_string(count).map_or(0, |text| text.lines().count())
}

/// The list as a person's window has it, kept in `file`.
fn list(dir: &Path, file: &Path) -> Vec<RosterEntry> {
    agent_roster_with(&Config::default(), &[dir.join("bin")], Some(&dir.join("home")), SHIM_WITHIN, Some(file))
}

fn version_of(roster: &[RosterEntry]) -> Option<String> {
    roster.iter().find(|entry| entry.id == "pi").and_then(|entry| entry.version.clone())
}

#[test]
fn a_script_shim_says_its_version_and_the_second_list_does_not_start_it_again() {
    let dir = folder("versions-shim");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    shim(&dir, "pi 1.0");
    let cold = list(&dir, &file);
    assert_eq!(version_of(&cold).as_deref(), Some("pi 1.0"));
    assert_eq!(runs(&count), 1);
    assert!(file.exists(), "what the shim said is kept");
    let warm = list(&dir, &file);
    assert_eq!(runs(&count), 1, "the shim was not started again");
    assert_eq!(warm, cold, "the list is the same list");
}

#[test]
fn a_shim_that_is_written_again_is_asked_again_by_its_size_and_by_its_time() {
    let dir = folder("versions-shim-again");
    let (file, count) = (dir.join("versions.json"), dir.join("count"));
    let program = shim(&dir, "pi 1.0");
    assert_eq!(version_of(&list(&dir, &file)).as_deref(), Some("pi 1.0"));
    // A file of another size is another file.
    shim(&dir, "pi 1.10.2");
    assert_eq!(version_of(&list(&dir, &file)).as_deref(), Some("pi 1.10.2"), "a shim of another size is asked again");
    assert_eq!(runs(&count), 2);
    // A file of the same size that was changed at another time is another file too.
    let changed = std::fs::metadata(&program).unwrap().modified().unwrap();
    std::fs::File::options().write(true).open(&program).unwrap().set_modified(changed + Duration::from_secs(5)).unwrap();
    assert_eq!(version_of(&list(&dir, &file)).as_deref(), Some("pi 1.10.2"));
    assert_eq!(runs(&count), 3, "a shim of another time is asked again");
    // What it said then is kept: the next list does not ask.
    list(&dir, &file);
    assert_eq!(runs(&count), 3);
}

#[test]
fn a_file_that_cannot_be_read_or_written_is_no_error_and_the_list_is_the_one_that_was_asked_for() {
    let dir = folder("versions-shim-broken");
    let count = dir.join("count");
    shim(&dir, "pi 1.0");
    // Not what `save` writes, and a file of another kind that is far too big.
    for junk in [b"not json at all".to_vec(), b"{\"programs\":{\"/x\":{\"size\":\"big\"}}}".to_vec(), vec![b' '; 300 * 1024], b"null".to_vec()] {
        let file = dir.join("versions.json");
        std::fs::write(&file, &junk).unwrap();
        let before = runs(&count);
        assert_eq!(version_of(&list(&dir, &file)).as_deref(), Some("pi 1.0"));
        assert_eq!(runs(&count), before + 1, "asked, as it was before the file");
        let kept = std::fs::read_to_string(&file).unwrap();
        assert!(kept.contains("pi 1.0"), "and what it said is kept in its place: {kept}");
    }
    // A folder where the file should be, and a file where its folder should be: it is read as nothing and cannot be written.
    let plain = dir.join("plain");
    std::fs::write(&plain, "x").unwrap();
    for file in [dir.join("home"), plain.join("versions.json")] {
        let before = runs(&count);
        assert_eq!(version_of(&list(&dir, &file)).as_deref(), Some("pi 1.0"));
        assert_eq!(runs(&count), before + 1);
    }
}
