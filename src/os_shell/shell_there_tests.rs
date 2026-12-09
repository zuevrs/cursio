//! The shell of a Unix is one that can be started: `$SHELL` where it names a program that is there, else the one of the password file where that is there, else zsh on a Mac and sh elsewhere.
//! A `$SHELL` that names a shell that was taken away gave a pane that died as it opened.

use super::first_shell_there;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn fallback() -> PathBuf {
    PathBuf::from(if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" })
}

fn only(there: &'static [&'static str]) -> impl Fn(&Path) -> bool {
    move |shell| there.iter().any(|name| Path::new(name) == shell)
}

fn environment(shell: &str) -> Option<OsString> {
    Some(OsString::from(shell))
}

fn password_file(shell: &'static str) -> impl FnOnce() -> Option<PathBuf> {
    move || Some(PathBuf::from(shell))
}

#[test]
fn a_shell_in_the_environment_that_is_there_is_the_shell() {
    let there = only(&["/opt/homebrew/bin/fish", "/bin/zsh"]);
    assert_eq!(first_shell_there(environment("/opt/homebrew/bin/fish"), password_file("/bin/zsh"), there), PathBuf::from("/opt/homebrew/bin/fish"));
}

#[test]
fn a_shell_in_the_environment_that_was_taken_away_gives_way_to_the_one_of_the_password_file() {
    let there = only(&["/bin/bash"]);
    assert_eq!(first_shell_there(environment("/opt/homebrew/bin/fish"), password_file("/bin/bash"), there), PathBuf::from("/bin/bash"));
}

#[test]
fn when_neither_is_there_the_shell_is_the_one_that_every_system_has() {
    let nothing = only(&[]);
    assert_eq!(first_shell_there(environment("/opt/homebrew/bin/fish"), password_file("/opt/homebrew/bin/nu"), nothing), fallback());
    assert_eq!(first_shell_there(None, || None, only(&[])), fallback());
}

#[test]
fn a_variable_that_says_nothing_says_nothing_and_a_password_file_that_has_no_shell_has_none() {
    assert_eq!(first_shell_there(Some(OsString::new()), password_file("/bin/bash"), only(&["/bin/bash"])), PathBuf::from("/bin/bash"));
    assert_eq!(first_shell_there(environment("/bin/bash"), || None, only(&["/bin/bash"])), PathBuf::from("/bin/bash"));
    assert_eq!(first_shell_there(None, password_file(""), only(&[""])), fallback(), "an empty name of a shell is none");
}

#[test]
fn the_password_file_is_not_read_while_the_environment_has_a_shell_that_is_there() {
    let there = only(&["/bin/zsh"]);
    let shell = first_shell_there(environment("/bin/zsh"), || panic!("the password file was read, and `$SHELL` names a shell that is there"), there);
    assert_eq!(shell, PathBuf::from("/bin/zsh"));
}

#[cfg(unix)]
#[test]
fn a_file_that_nothing_may_run_is_no_shell_and_a_bare_name_is_left_to_the_path() {
    use super::can_be_started;
    use crate::testkit::scratch::Scratch;
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("shell-there");
    let folder = scratch.create();
    let program = folder.join("sh2");
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(can_be_started(&program), "a program that is there");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!can_be_started(&program), "a file that no one may run");
    assert!(!can_be_started(&folder), "a folder");
    assert!(!can_be_started(&folder.join("gone")), "a path to nothing");
    assert!(can_be_started(Path::new("zsh")), "a name with no folder in it is found on the PATH by whoever starts it");
}
