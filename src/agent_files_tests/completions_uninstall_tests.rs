//! Tests only: `cursio completions uninstall` against a home that is the test's own, the way back of `cursio completions install` for the four shells. A test makes the
//! person's rc files, runs the two verbs as a person does, and looks at every file of the home (with its bytes) before the install and after the uninstall. It is red when a
//! file of the person's comes back changed, when a line of theirs goes, when a second run does not say that there is nothing to take out, when a link to an rc file is
//! replaced by a file, and when a dry run takes anything.
//!
//! Each test runs in a child process of the test binary (`run_child_with`) whose `HOME`, `XDG_DATA_HOME` and `SHELL` are the test's: the folders that `install` chooses
//! are asked of the environment, and zsh is not started to ask for its `fpath` (`SHELL` is `sh`). Nothing here reads or writes the real home.

use super::states::{child_folder, links_allowed, run_child_with};
use crate::completions::uninstall::{Ask, SHELLS, run};
use crate::completions::{self, MARKER, Shell};
use crate::os_fs::symlink;
use crate::testkit::scratch::Scratch;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The home of this test. In the process of the test run it makes the folder and runs the test again as a child that has it, and gives none; in the child it gives the home.
fn home_of(test: &str) -> Option<PathBuf> {
    if let Some(folder) = child_folder() {
        return Some(folder.join("home"));
    }
    let scratch = Scratch::new("completions-uninstall");
    let folder = scratch.create().to_path_buf();
    let home = folder.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let share = home.join(".local").join("share");
    run_child_with(&format!("agent_files_tests::completions_uninstall_tests::{test}"), &folder, &home, &[("XDG_DATA_HOME", &share), ("SHELL", Path::new("/bin/sh"))]);
    None
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Every file under `home`, from it, with its bytes; a link is listed as `-> where it goes`. Folders are not listed: `install` makes some and `uninstall` leaves them.
fn files(home: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            if meta.file_type().is_symlink() {
                into.insert(name, format!("-> {}", std::fs::read_link(&path).unwrap().display()).into_bytes());
            } else if meta.is_dir() {
                walk(root, &path, into);
            } else {
                into.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(home, home, &mut into);
    into
}

fn rc_of_bash(home: &Path) -> PathBuf {
    completions::plan(Shell::Bash, home, None, &[], &|_| false).rc.expect("bash has an rc file").file
}

fn install(shell: &str) {
    assert_eq!(completions::command(&words(&["install", shell, "--yes"])), 0, "completions install {shell}");
}

fn uninstall(args: &[&str]) -> i32 {
    let mut line = vec!["uninstall"];
    line.extend_from_slice(args);
    completions::command(&words(&line))
}

fn said_by_a_run(home: &Path, shells: &[Shell], dry: bool, summary: bool) -> (completions::uninstall::Outcome, String) {
    let mut out = Vec::new();
    let outcome = run(&Ask { shells, named: shells.len() == 1, folder: None, dry, summary }, home, &[], &mut out);
    (outcome, String::from_utf8(out).unwrap())
}

#[test]
fn install_then_uninstall_gives_every_file_back_byte_for_byte() {
    let Some(home) = home_of("install_then_uninstall_gives_every_file_back_byte_for_byte") else { return };
    write(&home.join(".zshrc"), "# mine\nexport EDITOR=vi\n");
    write(&rc_of_bash(&home), "export PAGER=less\n");
    let before = files(&home);
    for shell in ["zsh", "bash", "fish", "powershell"] {
        install(shell);
    }
    let installed = files(&home);
    for place in [".zsh/completions/_cursio", ".local/share/bash-completion/completions/cursio", ".config/fish/completions/cursio.fish", ".config/cursio/cursio-completions.ps1"] {
        assert!(installed.contains_key(place), "install did not write {place}: {:?}", installed.keys().collect::<Vec<_>>());
    }
    assert!(read(&home.join(".zshrc")).contains(MARKER) && read(&rc_of_bash(&home)).contains(MARKER), "install added its blocks");
    assert_eq!(uninstall(&[]), 0);
    assert_eq!(files(&home), before, "after the uninstall every file is as it was before the install");
    // The folders that `install` made are not Cursio's to take away, and they stay, empty.
    assert!(home.join(".zsh").join("completions").is_dir());
}

#[test]
fn the_lines_of_the_person_around_the_block_stay() {
    let Some(home) = home_of("the_lines_of_the_person_around_the_block_stay") else { return };
    let rc = home.join(".zshrc");
    // A line of the person's own that is the same as one that install writes, but has no comment of install's over it.
    let own = "autoload -Uz compinit && compinit\nexport A=1\n";
    write(&rc, own);
    install("zsh");
    let installed = read(&rc);
    assert!(installed.starts_with(own) && installed.contains(MARKER), "{installed}");
    // The person goes on writing in the file: a line above all of it, and lines after the block.
    write(&rc, &format!("alias first=true\n{installed}alias last=true\nexport B=2\n"));
    assert_eq!(uninstall(&["zsh"]), 0);
    assert_eq!(read(&rc), format!("alias first=true\n{own}alias last=true\nexport B=2\n"));
}

#[test]
fn a_second_uninstall_says_there_is_nothing_to_take_out() {
    let Some(home) = home_of("a_second_uninstall_says_there_is_nothing_to_take_out") else { return };
    write(&home.join(".zshrc"), "export A=1\n");
    install("zsh");
    install("fish");
    assert_eq!(uninstall(&[]), 0);
    let before = files(&home);
    let (outcome, said) = said_by_a_run(&home, &SHELLS, false, true);
    assert_eq!((outcome.taken, outcome.left.len(), outcome.failed.len()), (0, 0, 0), "{said}");
    assert_eq!(said, "Nothing to take out: no completions of Cursio's are in place.\n");
    // Named, it says which shell had none.
    let (_, said) = said_by_a_run(&home, &[Shell::Zsh], false, true);
    assert_eq!(said, "Nothing to take out: no zsh completions of Cursio's are in place.\n");
    assert_eq!(uninstall(&[]), 0, "nothing to take out is not a failure");
    assert_eq!(files(&home), before);
}

#[test]
fn an_rc_file_that_is_a_link_stays_a_link() {
    let Some(home) = home_of("an_rc_file_that_is_a_link_stays_a_link") else { return };
    if !links_allowed() {
        return;
    }
    let real = home.join("dotfiles").join("zshrc");
    write(&real, "export A=1\n");
    symlink(&real, home.join(".zshrc")).unwrap();
    install("zsh");
    assert!(read(&real).contains(MARKER), "install wrote through the link");
    assert_eq!(uninstall(&["zsh"]), 0);
    assert!(std::fs::symlink_metadata(home.join(".zshrc")).unwrap().file_type().is_symlink(), "the link to the rc file was replaced");
    assert_eq!(read(&real), "export A=1\n");
}

#[test]
fn a_dry_run_says_what_it_would_take_out_and_takes_nothing() {
    let Some(home) = home_of("a_dry_run_says_what_it_would_take_out_and_takes_nothing") else { return };
    write(&home.join(".zshrc"), "export A=1\n");
    install("zsh");
    install("bash");
    let before = files(&home);
    assert_eq!(uninstall(&["--dry-run"]), 0);
    assert_eq!(files(&home), before, "a dry run changed a file");
    let (outcome, said) = said_by_a_run(&home, &SHELLS, true, true);
    assert_eq!(outcome.taken, 4, "{said}");
    for line in ["Would take out the zsh completions: ~/.zsh/completions/_cursio", "Would take out the comment and the 2 lines under it", "Would take out the bash completions", "Nothing was taken out: this was a dry run."] {
        assert!(said.contains(line), "{line} is not in\n{said}");
    }
    assert_eq!(files(&home), before);
}

#[test]
fn what_is_not_cursios_is_left_where_it_is_and_said() {
    let Some(home) = home_of("what_is_not_cursios_is_left_where_it_is_and_said") else { return };
    // A script of the same name that Cursio did not write, and the comment of install over lines that the person changed.
    write(&home.join(".zsh/completions/_cursio"), "#compdef cursio\n# mine, and not made by Cursio\n");
    write(&home.join(".zshrc"), &format!("export A=1\n\n{MARKER}\nfpath=(~/.zsh/completions $fpath)\nautoload -Uz compinit\n"));
    let before = files(&home);
    let (outcome, said) = said_by_a_run(&home, &[Shell::Zsh], false, true);
    assert_eq!((outcome.taken, outcome.left.len(), outcome.failed.len()), (0, 2, 0), "{said}");
    assert!(said.contains("Left ~/.zsh/completions/_cursio: it is not a script that Cursio made"), "{said}");
    assert!(said.contains("Left ~/.zshrc: line 3 is the comment of `completions install`"), "{said}");
    assert_eq!(uninstall(&["zsh"]), 0);
    assert_eq!(files(&home), before);
}

#[cfg(unix)]
#[test]
fn an_rc_file_that_cannot_be_written_fails_that_one_thing_and_the_script_still_goes() {
    use std::os::unix::fs::PermissionsExt;
    let Some(home) = home_of("an_rc_file_that_cannot_be_written_fails_that_one_thing_and_the_script_still_goes") else { return };
    let rc = home.join(".zshrc");
    write(&rc, "export A=1\n");
    install("zsh");
    let text = read(&rc);
    std::fs::set_permissions(&rc, std::fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(uninstall(&["zsh"]), 1, "a thing that was not taken out is a failure");
    assert_eq!(read(&rc), text, "the file that could not be written is as it was");
    assert!(!home.join(".zsh/completions/_cursio").exists(), "the script went, whatever the rc file did");
}

#[test]
fn a_folder_that_is_named_is_the_only_place_looked_in_and_no_rc_file_is_touched() {
    let Some(home) = home_of("a_folder_that_is_named_is_the_only_place_looked_in_and_no_rc_file_is_touched") else { return };
    write(&home.join(".zshrc"), "export A=1\n");
    install("zsh");
    let elsewhere = home.join("elsewhere");
    let dir = elsewhere.display().to_string();
    assert_eq!(completions::command(&words(&["install", "zsh", "--dir", &dir, "--yes"])), 0);
    assert!(elsewhere.join("_cursio").is_file());
    let rc = read(&home.join(".zshrc"));
    assert_eq!(uninstall(&["zsh", "--dir", &dir]), 0);
    assert!(!elsewhere.join("_cursio").exists(), "the script in the named folder went");
    assert!(home.join(".zsh/completions/_cursio").is_file(), "the script of the usual place stays: it was not asked for");
    assert_eq!(read(&home.join(".zshrc")), rc, "no rc file is touched with --dir");
}
