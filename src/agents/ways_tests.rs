//! The ways that a person gets an agent on a Mac, one by one. Each puts the program in a folder, and an app that was opened from the Dock, whose PATH is launchd's and has none of those
//! folders, finds the program there all the same (`agents::places_for`): the person who installed an agent and opened Cursio from the Dock is not asked to do anything. What no folder here
//! reaches is left to the person's own login shell (`login_shell_silence_tests`, `other_shell_tests`).
#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage::executable;
use std::ffi::OsStr;

/// The PATH that launchd gives an app that is opened from the Dock or from Finder.
const FROM_THE_DOCK: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// How a person gets an agent, and the folder under their home that the program is put in. The agents that come each way are in the words, and the name that the test puts there is its own: the
/// computer that runs the test may have an agent of the real name in a folder of its own.
const IN_THE_HOME: &[(&str, &str)] = &[
    ("the installer of Claude Code, Cursor Agent, Droid, Hermes, Antigravity and Devin (curl)", ".local/bin"),
    ("pipx and uv tool, which Hermes may come by", ".local/bin"),
    ("the installer that Claude Code had before", ".claude/local"),
    ("the installer of OpenCode", ".opencode/bin"),
    ("the folder of Droid's own installer", ".factory/bin"),
    ("bun install -g (omp)", ".bun/bin"),
    ("npm install -g with the prefix that the manual of npm gives for no sudo", ".npm-global/bin"),
    ("volta install", ".volta/bin"),
    ("pnpm add -g on a Mac", "Library/pnpm"),
    ("pnpm add -g elsewhere", ".local/share/pnpm"),
    ("yarn global", ".yarn/bin"),
    ("cargo install", ".cargo/bin"),
    ("go install", "go/bin"),
    ("pyenv", ".pyenv/shims"),
    ("the shims of mise", ".local/share/mise/shims"),
    ("npm install -g under the Node that mise activate chose", ".local/share/mise/installs/node/22.11.0/bin"),
    ("the shims of asdf", ".asdf/shims"),
    ("npm install -g under a Node that nvm keeps", ".nvm/versions/node/v22.11.0/bin"),
    ("npm install -g under a Node that fnm keeps", ".local/share/fnm/node-versions/v22.11.0/installation/bin"),
    ("amp's installer", ".amp/bin"),
];

#[test]
fn what_each_way_put_in_the_home_is_found_by_an_app_that_was_opened_from_the_dock() {
    for (at, (way, folder)) in IN_THE_HOME.iter().enumerate() {
        let home = Scratch::new(&format!("ways-in-home-{at}"));
        let folder = home.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let put = executable(&folder.join("cursio-way-agent"), "#!/bin/sh\nexit 0\n");
        let dirs = places_for(Some(OsStr::new(FROM_THE_DOCK)), Some(home.path()), &|_| None, &[]);
        assert_eq!(find("cursio-way-agent", &dirs), Some(put), "{way}");
    }
}

#[test]
fn the_homebrews_of_both_kinds_of_mac_are_looked_in_whatever_the_path_is_and_after_the_persons_own_folders() {
    let home = Scratch::new("ways-brew");
    let dirs = places_for(Some(OsStr::new(FROM_THE_DOCK)), Some(home.path()), &|_| None, &[]);
    let at = |folder: &Path| dirs.iter().position(|dir| dir == folder).unwrap_or_else(|| panic!("{folder:?} is looked in: {dirs:?}"));
    let own = at(&home.path().join(".local/bin"));
    for brew in ["/opt/homebrew/bin", "/usr/local/bin"] {
        assert!(own < at(Path::new(brew)), "{brew}: a copy that the person put in their own folder wins over the system's");
    }
    assert!(at(Path::new("/opt/homebrew/bin")) < at(Path::new("/usr/local/bin")), "the Homebrew of Apple Silicon is asked first");
}

#[test]
fn a_path_of_the_process_comes_first_and_a_folder_that_is_not_named_from_the_root_is_no_place() {
    let home = Scratch::new("ways-path");
    let dirs = places_for(Some(OsStr::new("/first/bin:relative/bin::.")), Some(home.path()), &|_| None, &[]);
    assert_eq!(dirs.first(), Some(&PathBuf::from("/first/bin")));
    assert!(dirs.iter().all(|dir| dir.is_absolute()), "{dirs:?}");
}

#[test]
fn a_process_with_no_home_is_looked_for_in_its_path_and_the_folders_of_the_system_only() {
    let dirs = places_for(Some(OsStr::new(FROM_THE_DOCK)), None, &|_| None, &[]);
    let from_the_dock: Vec<PathBuf> = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"].iter().map(PathBuf::from).collect();
    assert_eq!(dirs[..from_the_dock.len()].to_vec(), from_the_dock);
    assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")), "{dirs:?}");
    assert_eq!(dirs.len(), from_the_dock.len() + SYSTEM_DIRS.len(), "{dirs:?}");
}

#[test]
fn a_program_that_only_the_persons_shell_found_is_found_by_the_folder_that_the_shell_named_and_that_folder_is_the_last_place() {
    let home = Scratch::new("ways-shell");
    let tools = Scratch::new("ways-shell-tools");
    let folder = tools.create().to_path_buf();
    let put = executable(&folder.join("cursio-shell-agent"), "#!/bin/sh\nexit 0\n");
    let own = home.path().join(".local/bin");
    let without = places_for(Some(OsStr::new(FROM_THE_DOCK)), Some(home.path()), &|_| None, &[]);
    assert_eq!(find("cursio-shell-agent", &without), None, "no folder of the places has it");
    let dirs = places_for(Some(OsStr::new(FROM_THE_DOCK)), Some(home.path()), &|_| None, &[own.clone(), folder.clone()]);
    assert_eq!(find("cursio-shell-agent", &dirs), Some(put));
    assert_eq!(dirs.last(), Some(&folder), "what the shell named comes after every place that is known without it");
    assert_eq!(dirs.iter().filter(|dir| **dir == own).count(), 1, "a folder that the places already name is not named twice");
}
