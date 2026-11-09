//! What Cursio starts by a NAME, and what the update feed can make it show (`fix102_security_inbound`, s7). A program that is started by its
//! bare name is looked up on the PATH, and an entry of the PATH that is empty, `.` or `node_modules/.bin` is searched in the folder that the
//! process (or the child, which starts in a project) happens to be in: a cloned repository with a file called `git` or `claude` at its top
//! would run. The claims are about EVERY place in `src/`, so the text of the files is read and not the program run.

use crate::agents;
use crate::inbound_doors_tests::code;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;
#[cfg(unix)]
use std::path::Path;

/// A way to `target` that does not start at the root, from where the tests run: `../../tmp/x`. What it names is the same folder.
#[cfg(unix)]
pub(crate) fn from_here(target: &Path) -> PathBuf {
    let here = std::env::current_dir().unwrap();
    let mut way = PathBuf::new();
    for _ in 1..here.components().count() {
        way.push("..");
    }
    way.join(target.strip_prefix("/").unwrap())
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_named_from_the_root_is_no_place_to_look_for_a_program() {
    let scratch = Scratch::new("program-doors-relative");
    let folder = scratch.create().to_path_buf();
    let _ = crate::testkit::stage::executable(&folder.join("claude"), "#!/bin/sh\nexit 0\n");
    let near = from_here(&folder);
    assert!(!near.is_absolute() && near.join("claude").is_file(), "the way {near:?} must reach the stand-in");
    // Named from the root, the folder is a place, and what is found is a way from the root, so that it is run as it stands.
    assert_eq!(agents::find("claude", std::slice::from_ref(&folder)), Some(folder.join("claude")));
    assert!(agents::installed(&["claude"], std::slice::from_ref(&folder)).contains("claude"));
    // Named from where the process stands, it is whatever folder the process was started in: the project of a window that was started
    // from a terminal there, or the project that a child is given for its own.
    assert_eq!(agents::find("claude", std::slice::from_ref(&near)), None, "a program in a folder that is named from the current one was found");
    let none = [near, PathBuf::new(), PathBuf::from("."), PathBuf::from("node_modules/.bin"), PathBuf::from("~/bin")];
    assert!(agents::installed(&["claude"], &none).is_empty(), "a program in a relative folder was taken for an installed one");
}

#[test]
fn only_the_folders_named_from_the_root_are_kept_of_a_path() {
    // Written from the root as a Unix writes them, made whole for the system that runs the test and cut where it cuts a PATH (a semicolon on Windows).
    let whole = crate::testkit::whole;
    let entries = ["/usr/bin", "", ".", "bin", "node_modules/.bin", "~/bin", "/opt/homebrew/bin", "./x", "/"];
    let path = std::env::join_paths(entries.iter().map(|entry| whole(entry))).expect("folders with no separator in their names");
    let kept = agents::path_dirs(&path);
    assert_eq!(kept, [PathBuf::from(whole("/usr/bin")), PathBuf::from(whole("/opt/homebrew/bin")), PathBuf::from(whole("/"))]);
    assert!(agents::path_dirs(std::ffi::OsStr::new("")).is_empty());
    // A bare name stays a bare name where nothing has it, and a name with a slash is the caller's own.
    assert_eq!(agents::on_path("cursio-no-such-program-anywhere"), PathBuf::from("cursio-no-such-program-anywhere"));
    assert_eq!(agents::on_path("./here/claude"), PathBuf::from("./here/claude"));
    // A program of the system is found as a way from the root: `Command::new` is never left to look it up.
    let shell = if cfg!(windows) { "cmd" } else { "sh" };
    if let Some(found) = [shell, "ls"].iter().map(|name| agents::on_path(name)).find(|found| found.is_absolute()) {
        assert!(found.is_file(), "{found:?}");
    } else {
        panic!("neither `{shell}` nor `ls` was found as a way from the root");
    }
}

/// The lines of the code (not the tests) that say a PATH is split by a place of its own: `std::env::split_paths` is only in
/// `os_exec::split_search_path` (since build111 t5: the one place that knows where a PATH is cut, a colon or a semicolon, and
/// `agents::path_dirs` takes from it only the folders named from the root), and a string that is a PATH is not cut at its colons where it
/// is read (`"PATH"` and `.split(':')` on one line, or a name that ends in `path` and is cut so).
fn splitters() -> Vec<String> {
    let mut found = Vec::new();
    for (rel, lines) in code() {
        for line in &lines {
            let splits_a_path = line.contains(".split(':')") && (line.contains("\"PATH\"") || line.contains("path.split(':')") || line.contains("path().split(':')"));
            if line.contains("split_paths(") || splits_a_path {
                found.push(format!("{rel}: {}", line.trim()));
            }
        }
    }
    found
}

#[test]
fn a_path_is_split_in_one_place_and_only_the_folders_named_from_the_root_are_searched() {
    let found = splitters();
    let own: Vec<&String> = found.iter().filter(|line| line.starts_with("src/os_exec.rs:")).collect();
    assert_eq!(own.len(), 1, "`os_exec::split_search_path` is the one place that splits a PATH, and it does it once: {own:?}");
    let others: Vec<&String> = found.iter().filter(|line| !line.starts_with("src/os_exec.rs:")).collect();
    assert!(
        others.is_empty(),
        "these cut a PATH into folders themselves, and so search an empty or relative one (the folder the process, or a project, is in); \
         they take `crate::agents::path_dirs` instead:\n{}",
        others.iter().map(|line| line.as_str()).collect::<Vec<_>>().join("\n")
    );
}

/// The bare names that are started and are not code: a test that the walker of `inbound_doors_tests` takes for code, because a Rust source
/// that the test holds in a string has a closing brace at the left edge and ends the module for it.
const NOT_CODE: [(&str, &str); 1] = [("src/chat_ui/context.rs", "git")];

/// The programs that the code starts by a bare name, with the file: none. A name is given to `agents::on_path`, which gives back the way
/// from the root that is run, or is a way that begins at the root (`/bin/sh`).
#[test]
fn no_program_is_started_by_a_bare_name_that_the_current_folder_could_answer() {
    let mut bare = Vec::new();
    for (rel, lines) in code() {
        for line in lines {
            // `os_exec::command(` is the same start with no console window on Windows, and what a helper is started with since the Windows port.
            for start in ["Command::new(\"", "os_exec::command(\""] {
                let mut rest = line.as_str();
                while let Some(at) = rest.find(start) {
                    let after = &rest[at + start.len()..];
                    let name = after.split('"').next().unwrap_or("");
                    if !name.contains('/') && !NOT_CODE.contains(&(rel.as_str(), name)) {
                        bare.push(format!("{rel}: {start}{name}\")"));
                    }
                    rest = after;
                }
            }
        }
    }
    assert!(
        bare.is_empty(),
        "a program started by its bare name is looked up on the PATH by the system, entries that are empty or relative included; give \
         `Command::new` `crate::agents::on_path(name)` or a way from the root:\n{}",
        bare.join("\n")
    );
}

#[test]
fn a_version_that_an_answer_names_is_a_version_and_not_text_that_hangs_after_a_plus() {
    use crate::update_version::{from_tag, tag_of};
    // The label after a plus is no part of the order, but the text is what a card SHOWS and what the page of the release is made of
    // (`update_check::release_url`): up to sixty letters of anything, a line turned round, a `/../` that leads to another repository.
    for tag in [
        "v1.0.0+\u{202e}evil",
        "1.2.3+\u{2066}x\u{2069}",
        "1.2.3+a/../../other/repo",
        "1.2.3+a b",
        "1.2.3+line\nbreak",
        "1.2.3+a?b#c",
        "1.2.3+%2e%2e",
        "1.2.3+a+b",
        "1.2.3+",
        "1.2.3+a..b",
        "rust-v0.164.0+\u{7}",
    ] {
        assert_eq!(from_tag(tag), None, "{tag:?} was taken for a version");
    }
    for (tag, version) in [
        ("v0.1.0-alpha.2", "0.1.0-alpha.2"),
        ("rust-v0.164.0", "0.164.0"),
        ("1.0.0+20130313144700", "1.0.0+20130313144700"),
        ("v1.2.3+build.5-x", "1.2.3+build.5-x"),
    ] {
        assert_eq!(from_tag(tag).as_deref(), Some(version), "{tag:?}");
    }
    // What is built from one is a page of the repository, at the tag, with nothing else in it.
    let page = crate::update_check::release_url("cursio-dev/cursio", &from_tag("v1.2.3+build.5").unwrap());
    assert_eq!(page, "https://github.com/cursio-dev/cursio/releases/tag/v1.2.3+build.5");
    assert_eq!(tag_of("1.2.3"), "v1.2.3");
}
