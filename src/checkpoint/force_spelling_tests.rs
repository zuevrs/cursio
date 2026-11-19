//! What a person types after `--force` of `cursio checkpoint undo`: the path of a file as a prompt writes it when it completes one, and not only as git spells it (`src/a.txt`).
//! PowerShell puts `.\src\a.txt` on the line for a file of the folder it is in, and a shell of a Mac puts `./src/a.txt`: the file that was changed since the turn ended was
//! left, with no word of what was typed, as if the option had not been there. They run real git in a folder of their own and are skipped where there is none.

use super::*;

/// What git did, in a folder; the test fails with what git said where it did not do what it was asked.
fn said(dir: &Path, args: &[&str]) {
    let mut command = Command::new(crate::disk::git().expect("git"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().expect("git ran");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

/// A project that has turn 1 of the scope `s` in it, and a file that the person has changed since the turn ended: `src/a.txt` was `one`, the agent made it `two`, and the
/// person `three`. So the undo of the turn leaves it, unless the person names it after `--force`. None where there is no git.
fn a_file_changed_since_the_turn_ended(name: &str) -> Option<(crate::testkit::scratch::Scratch, PathBuf)> {
    crate::disk::git()?;
    let place = crate::testkit::scratch::Scratch::new(name);
    let dir = crate::os_fs::canonical(place.create()).unwrap();
    said(&dir, &["init", "-q"]);
    said(&dir, &["config", "core.autocrlf", "false"]);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src").join("a.txt"), "one\n").unwrap();
    said(&dir, &["add", "-A"]);
    said(&dir, &["commit", "-q", "-m", "base"]);
    on_turn_start("s", &dir).unwrap().expect("a checkpoint at the start");
    std::fs::write(dir.join("src").join("a.txt"), "two\n").unwrap();
    on_turn_end("s", &dir).unwrap().expect("a checkpoint at the end");
    std::fs::write(dir.join("src").join("a.txt"), "three\n").unwrap();
    Some((place, dir))
}

/// The exit code of `cursio checkpoint undo 1 --scope s --root DIR --force PATH`, with `--dry-run` where `dry` is true: 0 where the file is put back (or would be), 3 where it is left.
fn undo_forcing(dir: &Path, path: &str, dry: bool) -> i32 {
    let mut words: Vec<String> = ["undo", "1", "--scope", "s", "--root"].iter().map(|word| word.to_string()).collect();
    words.extend([dir.display().to_string(), "--force".to_string(), path.to_string()]);
    if dry {
        words.push("--dry-run".to_string());
    }
    command(&words)
}

fn a_file(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("src").join("a.txt")).unwrap()
}

#[test]
fn a_file_forced_as_a_prompt_completes_it_with_a_dot_and_a_slash_is_the_file_that_git_calls_by_its_plain_path() {
    let Some((_place, dir)) = a_file_changed_since_the_turn_ended("force-dot-slash") else { return };
    assert_eq!(undo_forcing(&dir, "src/other.txt", true), 3, "a path that is none of the files that were changed forces nothing: the file is left");
    assert_eq!(undo_forcing(&dir, "src/a.txt", true), 0, "as git spells it, which has always been taken");
    assert_eq!(undo_forcing(&dir, "./src/a.txt", true), 0, "as a prompt completes it: the file is left, as if the option had not been given");
    assert_eq!(a_file(&dir), "three\n", "the plan changed nothing");
    assert_eq!(undo_forcing(&dir, "./src/a.txt", false), 0);
    assert_eq!(a_file(&dir), "one\n", "the file is back as it was before the turn");
}

/// What Windows does with the backslash: it is the separator of the names of a path there, and what the prompt writes. The test of what a Unix does with it is below.
#[cfg(windows)]
#[test]
fn on_windows_a_file_forced_with_backslashes_is_the_file_that_git_calls_with_slashes() {
    let Some((_place, dir)) = a_file_changed_since_the_turn_ended("force-backslash") else { return };
    for spelling in [".\\src\\a.txt", "src\\a.txt", ".\\src/a.txt"] {
        assert_eq!(undo_forcing(&dir, spelling, true), 0, "{spelling}: the file is left, as if the option had not been given");
    }
    assert_eq!(undo_forcing(&dir, ".\\src\\other.txt", true), 3, "a path that is none of the files that were changed forces nothing");
    assert_eq!(undo_forcing(&dir, ".\\src\\a.txt", false), 0);
    assert_eq!(a_file(&dir), "one\n", "the file is back as it was before the turn");
}

/// What a Unix does with the words above: a backslash is a letter of a name there, so `src\a.txt` is the name of no file of the project and forces none.
#[cfg(unix)]
#[test]
fn on_unix_a_backslash_after_force_is_a_letter_of_a_name_and_forces_no_file() {
    let Some((_place, dir)) = a_file_changed_since_the_turn_ended("force-backslash") else { return };
    assert_eq!(undo_forcing(&dir, "src\\a.txt", true), 3);
    assert_eq!(undo_forcing(&dir, ".\\src\\a.txt", true), 3);
    assert_eq!(a_file(&dir), "three\n");
}
