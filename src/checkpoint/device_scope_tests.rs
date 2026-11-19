//! A scope named for a device of Windows (`con`, `nul`, `aux`, `com1`): the ref of a checkpoint is a file in a folder of the scope's name, and Windows makes no folder of that name.
//! Git says so with a `cannot lock ref` in it, and a `lock` was read as another maker that had the number: the number was tried eight times over six seconds, and the person was
//! told that it was always taken. They run real git in a folder of their own and are skipped where there is none.

use super::*;

/// A repository in a folder of its own with a file in it, taken away when the test is done. None where there is no git.
fn a_project(name: &str) -> Option<(crate::testkit::scratch::Scratch, PathBuf)> {
    let git = crate::disk::git()?;
    let place = crate::testkit::scratch::Scratch::new(name);
    let dir = crate::os_fs::canonical(place.create()).unwrap();
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        let mut command = Command::new(&git);
        command.args(args).current_dir(&dir).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE");
        assert!(crate::testkit::git::hermetic(&mut command).output().unwrap().status.success(), "git {args:?}");
    }
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    Some((place, dir))
}

#[cfg(windows)]
#[test]
fn on_windows_a_scope_that_is_the_name_of_a_device_fails_with_what_git_says_and_not_with_a_number_that_was_always_taken() {
    let Some((_place, dir)) = a_project("device-scope") else { return };
    for scope in ["con", "nul", "com1", "con.txt"] {
        let error = snapshot(&dir, scope, "t").expect_err(scope).to_string();
        assert!(error.contains("unable to create directory"), "{scope}: what git said is not in it: {error}");
        assert!(!error.contains("always taken"), "{scope}: {error}");
    }
    // A scope that no device has the name of is made as it always was, and is the first in its folder.
    assert_eq!(snapshot(&dir, "plain", "t").unwrap().n, 1);
}

/// What a Unix does with the words above: they are the name of an ordinary folder there, and the scope is made.
#[cfg(unix)]
#[test]
fn on_unix_a_scope_that_is_the_name_of_a_device_of_windows_is_an_ordinary_scope() {
    let Some((_place, dir)) = a_project("device-scope") else { return };
    for scope in ["con", "nul", "com1", "con.txt"] {
        assert_eq!(snapshot(&dir, scope, "t").expect(scope).n, 1, "{scope}");
    }
}
