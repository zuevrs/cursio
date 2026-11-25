//! Putting Cursio on another computer from a PC of Windows, and what a computer says of its shell. The far end is a computer that has `sh`: here the bash of Git for Windows stands for it (the program that
//! stands for ssh, `stand_in_windows`, gives it the line that ssh is asked to run, as a login shell reads one), and what `uname` says is what the test says the computer is. A window on Windows puts a program
//! on a Linux computer that was made for it (it has none of its own kind to send): the programs that are sent are the builds for each kind of Linux that a folder holds, and what runs there is a script.

use super::stand_in_windows::{StandIn, far};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;

/// A folder of its own for a test of putting a program somewhere, and the program: a script that says what version it is.
struct Place {
    _scratch: Scratch,
    root: std::path::PathBuf,
    exe: std::path::PathBuf,
}

impl Place {
    fn new(name: &str, says: &str) -> Place {
        let scratch = Scratch::new(&format!("install-{name}"));
        let root = scratch.create().to_path_buf();
        let exe = stage_windows::shell_script(&root.join("program"), format!("#!/bin/sh\necho '{says}'\n"));
        Place { _scratch: scratch, root, exe }
    }

    /// Where the far end is told to put it: a place of the far end, which has `/` for a separator as a place there has.
    fn bin(&self) -> String {
        format!("{}/far/bin", self.root.to_string_lossy().replace('\\', "/"))
    }

    /// A folder with a build for each kind of Linux, each a copy of the program of this place: what a window on Windows finds beside it and sends to a Linux computer.
    fn builds(&self) -> Vec<std::path::PathBuf> {
        let dir = self.root.join("builds");
        std::fs::create_dir_all(&dir).unwrap();
        for kind in ["linux-x86_64", "linux-aarch64"] {
            std::fs::copy(&self.exe, dir.join(format!("cursio-{kind}"))).unwrap();
        }
        vec![dir]
    }
}

/// A folder with a program for each kind of Linux, each saying which it is.
fn helpers_in(place: &Place) -> std::path::PathBuf {
    let dir = place.root.join("helpers");
    std::fs::create_dir_all(&dir).unwrap();
    for kind in ["linux-x86_64", "linux-aarch64"] {
        stage_windows::shell_script(&dir.join(format!("cursio-{kind}")), format!("#!/bin/sh\n# for {kind}\necho 'cursio 9.9.9'\n"));
    }
    dir
}

#[test]
fn the_program_is_put_where_cursio_is_looked_for_and_found_to_be_the_right_one_from_a_pc_of_windows() {
    let Some(fake) = far("ssh-here-copy", Some("Linux x86_64")) else { return };
    let place = Place::new("copy", "cursio 9.9.9");
    let put = install_with(fake.program(), &machine(), &place.exe, &place.builds(), Some(&place.bin()), "9.9.9").unwrap();
    assert_eq!(put, format!("{}/cursio", place.bin()));
    let there = std::path::Path::new(&place.bin()).join("cursio");
    assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&place.exe).unwrap());
    assert!(!std::path::Path::new(&place.bin()).join(".cursio-new").exists(), "no half of it is left");
    // A newer one replaces it, as one file.
    let newer = Place::new("newer", "cursio 10.0.0");
    install_with(fake.program(), &machine(), &newer.exe, &newer.builds(), Some(&place.bin()), "10.0.0").unwrap();
    assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&newer.exe).unwrap());
}

#[test]
fn a_computer_of_another_kind_is_not_given_a_program_that_would_not_run_from_a_pc_of_windows() {
    let Some(fake) = far("ssh-other", Some("Plan9 mips")) else { return };
    let place = Place::new("other", "cursio 9.9.9");
    let error = install_with(fake.program(), &machine(), &place.exe, &place.builds(), Some(&place.bin()), "9.9.9").unwrap_err();
    assert!(error.contains("Plan9 mips"), "{error}");
    assert!(error.contains(&own_platform()), "{error}");
    assert!(!std::path::Path::new(&place.bin()).exists(), "nothing was written there");
}

#[test]
fn what_was_put_there_must_say_it_is_this_version_from_a_pc_of_windows() {
    let Some(fake) = far("ssh-here-version", Some("Linux x86_64")) else { return };
    let place = Place::new("old", "cursio 1.0.0");
    let error = install_with(fake.program(), &machine(), &place.exe, &place.builds(), Some(&place.bin()), "9.9.9").unwrap_err();
    assert!(error.contains("cursio 1.0.0") && error.contains("cursio 9.9.9"), "{error}");
    assert!(error.contains("nothing was replaced"), "{error}");
    // It does not stay there: no `cursio`, and no half-made file.
    let bin = std::path::Path::new(&place.bin()).to_path_buf();
    assert!(!bin.join("cursio").exists(), "it was not put in place");
    assert!(!bin.join(".cursio-new").exists(), "and not left beside");
}

#[test]
fn a_program_that_does_not_run_there_does_not_replace_the_one_that_did_from_a_pc_of_windows() {
    let Some(fake) = far("ssh-here-replace", Some("Linux x86_64")) else { return };
    let good = Place::new("good", "cursio 9.9.9");
    install_with(fake.program(), &machine(), &good.exe, &good.builds(), Some(&good.bin()), "9.9.9").unwrap();
    let there = std::path::Path::new(&good.bin()).join("cursio");
    let before = std::fs::read(&there).unwrap();
    // A program that will not run at all (not one that says anything).
    let broken = Place::new("broken", "cursio 9.9.9");
    std::fs::write(&broken.exe, "this is not a program\n").unwrap();
    let error = install_with(fake.program(), &machine(), &broken.exe, &broken.builds(), Some(&good.bin()), "9.9.9").unwrap_err();
    assert!(error.contains("nothing was replaced"), "{error}");
    assert_eq!(std::fs::read(&there).unwrap(), before, "what ran before still is there");
    assert!(!std::path::Path::new(&good.bin()).join(".cursio-new").exists());
}

#[test]
fn the_program_for_a_kind_of_computer_is_the_one_made_for_it_when_the_folders_are_those_of_a_pc_of_windows() {
    let place = Place::new("kinds", "cursio 9.9.9");
    let dir = helpers_in(&place);
    let dirs = [place.root.join("nowhere"), dir.clone()];
    let found = |theirs: &str| program_for("devbox", theirs, "Darwin arm64", &place.exe, &dirs);
    assert_eq!(found("Linux x86_64").unwrap(), dir.join("cursio-linux-x86_64"));
    assert_eq!(found("Linux arm64").unwrap(), dir.join("cursio-linux-aarch64"));
    assert_eq!(found("Linux aarch64").unwrap(), dir.join("cursio-linux-aarch64"));
    // A computer of this kind is given this program, whatever is in the folders.
    assert_eq!(program_for("devbox", "Darwin arm64", "Darwin arm64", &place.exe, &dirs).unwrap(), place.exe);
    // Kinds that have none are told to build it there.
    let error = found("Darwin x86_64").unwrap_err();
    assert!(error.contains("Darwin x86_64") && error.contains("cargo build"), "{error}");
    assert!(!is_missing(&error), "{error}");
}

#[test]
fn a_linux_computer_is_given_the_program_made_for_it_and_not_this_one_from_a_pc_of_windows() {
    let platform = "Linux aarch64";
    let Some(fake) = far("ssh-linux", Some(platform)) else { return };
    let place = Place::new("linux", "cursio 9.9.9");
    let dir = helpers_in(&place);
    let put = install_with(fake.program(), &machine(), &place.exe, std::slice::from_ref(&dir), Some(&place.bin()), "9.9.9").unwrap();
    assert_eq!(put, format!("{}/cursio", place.bin()));
    let there = std::path::Path::new(&place.bin()).join("cursio");
    let made_for = dir.join(format!("cursio-{}", kind_of(platform).unwrap()));
    assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&made_for).unwrap());
    assert_ne!(std::fs::read(&there).unwrap(), std::fs::read(&place.exe).unwrap());
}

#[test]
fn a_linux_computer_is_told_that_a_window_on_windows_cannot_put_the_program_made_for_it_in_when_there_is_none() {
    let platform = "Linux aarch64";
    let Some(fake) = far("ssh-linux-none", Some(platform)) else { return };
    let place = Place::new("linux-none", "cursio 9.9.9");
    let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
    // What is said is what `linux_from_windows` says of this pair of computers, and not what a Mac's bundle would say.
    assert_eq!(error, linux_from_windows(&machine().host, platform, &own_platform()));
    assert!(!std::path::Path::new(&place.bin()).exists(), "nothing was written there");
}

#[test]
fn a_machine_that_cannot_be_reached_is_told_as_when_it_is_connected_to_from_a_pc_of_windows() {
    let fake = StandIn::new("ssh-closed", "err me@devbox: Permission denied (publickey).\nexit 255");
    let place = Place::new("closed", "cursio 9.9.9");
    let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
    assert!(error.contains("Permission denied (publickey)"), "{error}");
    assert_eq!(needs_of(&error), Some(Needs::Login), "{error}");
    assert!(!is_missing(&error), "{error}");
}

#[test]
fn the_history_of_another_computer_is_what_its_shell_kept_after_whatever_a_login_says_from_a_pc_of_windows() {
    let Some(bash) = stage_windows::git_bash() else {
        println!("SKIPPED: there is no bash of Git for Windows to stand for the far end");
        return;
    };
    let scratch = Scratch::new("install-history");
    let home = scratch.create().to_path_buf();
    let file = home.join(".zsh_history");
    std::fs::write(&file, ": 1:0;ls -la\n: 2:0;git status\n").unwrap();
    // A login says a few things first, and then the command runs there, in a shell that has its home and says which shell is its own.
    let there = |name: &str, shell: &str| {
        StandIn::new(
            name,
            &format!(
                "echo Welcome to the box\nerr Last login: yesterday\nenv HOME={}\nenv ZDOTDIR=\nenv XDG_DATA_HOME=\nenv SHELL={shell}\nhere {}",
                home.to_string_lossy().replace('\\', "/"),
                bash.display()
            ),
        )
    };
    let fake = there("ssh-history-zsh", "/usr/bin/zsh");
    let (shell, bytes) = history_with(fake.program(), &machine(), 1 << 20).unwrap();
    assert_eq!(shell, "zsh");
    assert_eq!(bytes, b": 1:0;ls -la\n: 2:0;git status\n");
    // What is asked for is the end of the file.
    let (_, end) = history_with(fake.program(), &machine(), 10).unwrap();
    assert_eq!(end, b"it status\n");
    // A shell whose file is not known is told, and has no commands.
    let fake = there("ssh-history-nu", "/usr/bin/nu");
    assert_eq!(history_with(fake.program(), &machine(), 1 << 20).unwrap(), ("nu".to_string(), Vec::new()));
    // A shell that has kept nothing.
    std::fs::remove_file(&file).unwrap();
    let fake = there("ssh-history-none", "/usr/bin/zsh");
    assert_eq!(history_with(fake.program(), &machine(), 1 << 20).unwrap(), ("zsh".to_string(), Vec::new()));
    // Something that answers, but not like this, is not believed.
    let fake = StandIn::new("ssh-history-odd", "echo hello");
    let error = history_with(fake.program(), &machine(), 1 << 20).unwrap_err();
    assert!(error.contains("did not answer as it should"), "{error}");
    // And ssh that cannot get in is told as it says.
    let fake = StandIn::new("ssh-history-refused", "err Permission denied (publickey).\nexit 255");
    assert!(history_with(fake.program(), &machine(), 1 << 20).is_err());
}

#[test]
fn what_a_program_says_there_that_is_not_the_one_meant_is_quoted_up_to_where_a_whole_cluster_ends_from_a_pc_of_windows() {
    let Some(fake) = far("ssh-here-hostile", Some("Linux x86_64")) else { return };
    // Each run puts a program there and runs it through the stand-in for ssh: a shell and a few programs of it. So the cut that is tested is the one that tears each kind of cluster at its first letter
    // (a flag, a family, a letter with its accent, a key cap), and not every place inside it.
    crate::testkit::hostile::each_cluster_at_the_cut(300, " and the rest of the line", |what, line, kept| {
        if kept.chars().count() != 299 {
            return;
        }
        let place = Place::new("hostile", line);
        let error = install_with(fake.program(), &machine(), &place.exe, &place.builds(), Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains(&format!("what runs there says {kept:?}, not ")), "{what}: {error}");
    });
}
