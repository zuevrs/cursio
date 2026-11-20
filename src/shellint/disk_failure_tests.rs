//! The scripts that every new shell of a terminal reads first (`shellint::install_in`) against a crash in the middle of writing them
//! and a disk that cuts the write. The ask: a shell finds a folder of scripts that is whole or none, a failure leaves no scratch folder
//! behind, and the scratch folder of a program that was cut off is taken away at the next start. The limit is the child's
//! (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn the_scratch_folder_of_a_program_that_was_cut_off_is_taken_away_at_the_next_install_and_no_other() {
    let base = kit::folder("shellint-crash");
    let root = base.join("shell-integration");
    // A number that no process has (the largest a pid can be on this system is far below), one that does and is not ours to signal (launchd; `System`
    // on Windows, which the system keeps from being opened and which is there all the same), and our own.
    let always = if cfg!(windows) { 4 } else { 1 };
    let dead = root.join(".writing-4000000-17");
    let running = root.join(format!(".writing-{always}-17"));
    let own = root.join(format!(".writing-{}-17", std::process::id()));
    let persons = root.join(".writing-notes");
    let other = root.join("not-a-scratch-folder");
    for folder in [&dead, &running, &own, &persons, &other] {
        std::fs::create_dir_all(folder.join("zsh")).unwrap();
        std::fs::write(folder.join("zsh/.zshenv"), "half of a script").unwrap();
    }
    let dir = install_in(&base).unwrap();
    assert!(complete(&dir), "the scripts are whole");
    assert!(!dead.exists(), "what a program that is gone left is taken away");
    for stays in [&running, &own, &persons, &other] {
        assert!(stays.join("zsh/.zshenv").is_file(), "{} is not ours to take away", stays.display());
    }
    let version = dir.file_name().unwrap().to_str().unwrap().to_string();
    let mut want = vec![version, ".writing-notes".to_string(), "not-a-scratch-folder".to_string(), format!(".writing-{always}-17"), format!(".writing-{}-17", std::process::id())];
    want.sort();
    assert_eq!(names_in(&root), want, "and nothing else is in the folder");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn each_script_is_written_whole_and_waits_for_the_disk_once_before_the_folder_is_put_in_place() {
    let base = kit::folder("shellint-synced");
    let before = kit::synced_here();
    let dir = install_in(&base).unwrap();
    assert_eq!(kit::synced_here() - before, FILES.len(), "each script is on the disk once, and no other write waited");
    assert!(complete(&dir), "the scripts are whole");
    // A folder that is whole is left as it is: nothing is written again, so nothing waits.
    install_in(&base).unwrap();
    assert_eq!(kit::synced_here() - before, FILES.len());
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn a_size_limit_that_cuts_a_script_leaves_no_folder_of_scripts_and_no_scratch_folder() {
    if let Some(base) = kit::child_folder() {
        kit::limit_files_to(64);
        let error = install_in(&base).expect_err("the limit cuts the first script");
        assert_eq!(crate::io_words::why(&error), "file too large");
        let root = base.join("shell-integration");
        assert_eq!(names_in(&root), Vec::<String>::new(), "no half of a folder of scripts, and no scratch folder, is left for a shell to read");
        return;
    }
    let base = kit::folder("shellint-fsize");
    kit::run_child_to_pass("shellint::disk_failure_tests::a_size_limit_that_cuts_a_script_leaves_no_folder_of_scripts_and_no_scratch_folder", &base);
    let _ = std::fs::remove_dir_all(&base);
}
