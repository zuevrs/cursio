//! The folder that `--cwd` names reaches the server whole (b436, `fix146`). The server is somewhere else: a standalone one that was started long ago
//! reads a folder from where it was started, so `cursio spawn --cwd sub/dir` named a folder that was not there for it (or, for `.`, the server's
//! own) and the pane began in another place than the one the person stood in. A path from here is made whole before it is sent; a whole one, a `~`
//! (which the server reads as the home of its own computer) and everything that is about another computer are sent as they were typed.
//! `spawn`, `agent start` and `tab new` take the folder from one place, `folder_given`.

use super::*;
use crate::testkit::small::{strings as words};

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

fn spawn_args(list: &[&str]) -> Args {
    Args::read(&words(list), &[], &["--name", "--cwd", "--run", "--idem"]).unwrap()
}

fn here_as_text() -> String {
    std::env::current_dir().expect("the folder the test runs in").to_string_lossy().into_owned()
}

/// The folder the test runs in with these names under it, joined as the system joins them (`/` on a Unix, `\` on Windows).
fn under(names: &[&str]) -> String {
    let mut folder = std::path::PathBuf::from(here_as_text());
    folder.extend(names);
    folder.to_string_lossy().into_owned()
}

#[test]
fn a_folder_that_is_a_path_from_here_is_sent_whole_by_spawn_and_agent_start() {
    let here = here_as_text();
    let sent = |typed: &str| spawn_launch(&spawn_args(&["--cwd", typed, "--run", "ls"]), None, None).cwd;
    assert_eq!(sent("sub/dir"), Some(under(&["sub", "dir"])));
    assert_eq!(sent("./sub//dir/"), Some(under(&["sub", "dir"])), "a dot and a doubled or a last slash say nothing");
    assert_eq!(sent("."), Some(here.clone()));
    assert_eq!(sent("../up"), Some(under(&["..", "up"])), "the system takes the two dots when it goes there");
    let options = ["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model"];
    let agent = Args::read(&words(&["--cwd", "sub/dir"]), &["--wait", "--terminal"], &options).unwrap();
    assert_eq!(agent_start_launch(&agent, "claude", None, None).cwd, Some(under(&["sub", "dir"])));
}

#[test]
fn a_start_in_another_projects_folder_still_carries_the_pane_that_began_it_which_is_what_the_family_is_decided_by() {
    // b4713: the Manager (the pane 7) starts a helper with `--cwd` in a second project. The folder and the Manager are two things that the start says, and the family is the second.
    let other = crate::testkit::whole("/work/second-project");
    let spawned = spawn_launch(&spawn_args(&["--cwd", &other, "--run", "ls"]), Some(7), None);
    assert_eq!((spawned.cwd, spawned.parent_pane), (Some(other.clone()), Some(7)));
    let options = ["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model"];
    let agent = Args::read(&words(&["--cwd", &other]), &["--wait", "--terminal"], &options).unwrap();
    let started = agent_start_launch(&agent, "claude", Some(7), None);
    assert_eq!((started.cwd, started.parent_pane), (Some(other), Some(7)));
}

#[test]
fn tab_new_takes_its_folder_from_the_same_place() {
    let tab = Args::read(&words(&["--cwd", "sub/dir"]), &["--json", "--focus", "--same-folder"], &["--name", "--cwd", "--layout", "--ratio", "--idem"]).unwrap();
    assert_eq!(folder_given(&tab, None), Some(under(&["sub", "dir"])));
}

#[test]
fn a_whole_folder_a_home_and_an_empty_word_are_what_they_were() {
    let here = here_as_text();
    // A whole folder is one that begins at a root of the system that runs the test: on Windows that is a drive, and a slash alone is from here.
    for typed in [crate::testkit::whole("/work/app"), "~".to_string(), "~/work".to_string(), crate::testkit::whole("/")] {
        assert_eq!(folder_given(&spawn_args(&["--cwd", &typed]), None), Some(typed.clone()), "{typed}");
    }
    // No folder named, or a word with nothing in it: the folder the command is run in, as it always was for the first.
    assert_eq!(folder_given(&spawn_args(&[]), None), Some(here.clone()));
    assert_eq!(folder_given(&spawn_args(&["--cwd", "  "]), None), Some(here), "a folder of no letters names none");
}

#[test]
fn a_folder_for_another_computer_is_sent_as_it_was_typed() {
    let machine = devbox();
    for typed in ["sub/dir", "/work/app", "~/work"] {
        assert_eq!(folder_given(&spawn_args(&["--cwd", typed]), Some(&machine)), Some(typed.to_string()), "{typed}");
        assert_eq!(spawn_launch(&spawn_args(&["--cwd", typed]), None, Some(&machine)).cwd, Some(typed.to_string()), "{typed}");
    }
    // Nothing of this computer's folders goes there (`here`).
    assert_eq!(folder_given(&spawn_args(&[]), Some(&machine)), None);
}
