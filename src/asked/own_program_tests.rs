//! Which program `Place::ask` runs to ask an agent for its sessions: this Cursio's own, by its way from the root, or nothing (fix114 q1, a door
//! that fix107 s7 left). `Place::here` used to say the bare name `cursio` when `current_exe` failed, and a bare name is looked up by the system on
//! the PATH that the child has, a folder of which can be the project's own. The stand-ins here are programs of the test's own folder; no real
//! `cursio` and no real agent is started, and no environment variable is set.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A place that has no agent to ask, and `exe` for the program that asks.
fn place_of(exe: PathBuf) -> Place {
    Place { candidates: Vec::new(), found: HashSet::new(), exe }
}

/// A program called `cursio` that leaves a file behind it, in `folder`.
#[cfg(unix)]
fn planted_cursio(folder: &Path) -> PathBuf {
    stage::executable(&folder.join("cursio"), format!("#!/bin/sh\necho started > '{}'\n", folder.join("started").display()))
}

#[cfg(unix)]
#[test]
fn a_program_that_is_only_a_name_is_not_started_to_ask_what_the_path_names() {
    let scratch = Scratch::new("asked-bare");
    let folder = scratch.create();
    planted_cursio(folder);
    // What `here` made when `current_exe` failed.
    let place = place_of(PathBuf::from("cursio"));
    let told = place.command(folder, &["agent".to_string()]);
    if let Ok(mut command) = told {
        // Whatever is handed back is started with a PATH that names the planted program first, in the folder that the planted program is in.
        let _ = command.env("PATH", folder).current_dir(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    assert!(!folder.join("started").exists(), "a program called cursio on the PATH was started to ask the agent");
    assert!(place.command(folder, &["agent".to_string()]).is_err(), "it is told that there is no way to this program");
}

#[test]
fn a_program_with_no_way_at_all_is_not_started_either() {
    let scratch = Scratch::new("asked-empty");
    let folder = scratch.create();
    let told = place_of(PathBuf::new()).command(folder, &["agent".to_string()]);
    assert!(told.is_err(), "an empty way is no program");
}

#[cfg(unix)]
#[test]
fn the_program_that_has_a_way_from_the_root_is_the_one_that_asks() {
    let scratch = Scratch::new("asked-whole");
    let folder = scratch.create();
    let exe = planted_cursio(folder);
    let command = place_of(exe.clone()).command(folder, &["agent".to_string(), "--acp".to_string()]).expect("a way from the root is run");
    assert_eq!(command.get_program(), exe.as_os_str());
    let words: Vec<String> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
    assert_eq!(&words[..2], ["acp", "--list"], "the same command line as `command_for` gives: {words:?}");
}
