//! The words of what goes wrong when a task is made, set up or archived: the cause of a failure of the disk in plain words, and the one
//! thing to do where there is one. A folder of the test's own holds everything.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-task-words-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // The way a task's own folder is named: by what the system calls it, so that a link on the way is not mistaken for a way out.
    crate::os_fs::canonical(&dir).unwrap()
}

/// The super-user opens what a mode says nobody may, so a test of a refused open cannot be shown by one.
#[cfg(unix)]
fn is_super_user() -> bool {
    // SAFETY: `geteuid` only reads the credentials of this process.
    unsafe { libc::geteuid() == 0 }
}

#[test]
fn a_git_that_said_nothing_is_told_so_and_one_that_said_something_is_not() {
    let nothing = Said { ok: false, out: String::new(), err: "\n  \n".to_string() };
    assert_eq!(nothing.complaint(), "git failed without saying why");
    let something = Said { ok: false, out: String::new(), err: "fatal: not a thing\n".to_string() };
    assert_eq!(something.complaint(), "not a thing");
}

#[test]
fn a_computer_with_no_git_is_told_what_to_do() {
    if cfg!(windows) {
        // A PC is told where to get Git for Windows, in words (`win_git`); a Mac and Linux are told as they always were.
        assert_eq!(NO_GIT, format!("git is not installed: get Git for Windows at {}, then try again", crate::win_git::GET_IT));
    } else {
        assert_eq!(NO_GIT, "git is not installed: install it, then try again");
    }
}

#[test]
fn a_git_that_does_not_answer_in_time_says_to_try_again() {
    if disk::git().is_none() {
        return;
    }
    let dir = folder("slow");
    // An alias that sleeps stands in for a slow disk or a slow network.
    let said = run(&dir, &["-c", "alias.nap=!sleep 3", "nap"], Duration::from_millis(100)).err().expect("git did not answer in time");
    assert!(said.starts_with("git did not answer in ") && said.ends_with(": try again"), "{said}");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg_attr(windows, ignore = "no words are given for a file where the folder of .cursio/worktree.toml should be: Windows says it is not there, not that part of the path is not a folder")]
#[test]
fn a_project_file_that_cannot_be_opened_says_why_in_plain_words() {
    let top = folder("settings");
    // `.cursio` is a file here, so the project's own file is not in a folder at all.
    fs::write(top.join(".cursio"), "x").unwrap();
    let (_, problem) = read_settings(&top);
    assert_eq!(problem, Some(format!("{SETTINGS} cannot be read: part of the path is not a folder")));
    let _ = fs::remove_dir_all(&top);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_carried_to_a_task_says_why_in_plain_words() {
    if is_super_user() {
        return;
    }
    let (top, new) = (folder("carry-top"), folder("carry-new"));
    let secret = top.join(".env");
    fs::write(&secret, "KEY=1\n").unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
    let said = carry_one(&top, &new, Path::new(".env"), false);
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(said, Err("permission was denied".to_string()));
    let _ = fs::remove_dir_all(&top);
    let _ = fs::remove_dir_all(&new);
}

#[test]
fn a_task_that_cannot_be_marked_says_why_in_plain_words() {
    let dir = folder("marker");
    let marker = Marker { name: "t".to_string(), branch: "task/t".to_string(), ..Marker::default() };
    // The folder that git keeps the task in is not there.
    assert_eq!(write_marker(&dir.join("gone"), &marker), Err("it is not there".to_string()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_setup_that_cannot_start_says_why_in_plain_words() {
    let (top, new) = (folder("setup-top"), folder("setup-new"));
    let done = run_setup(Path::new("/nonexistent/cursio-shell"), &["-c"], &new, &top, "t", "true", Duration::from_secs(5), &Stop::default());
    let Setup::Failed { why, .. } = done else { panic!("a shell that is not there ran a setup: {done:?}") };
    assert_eq!(why, "cannot run /nonexistent/cursio-shell: it is not there");
    let _ = fs::remove_dir_all(&top);
    let _ = fs::remove_dir_all(&new);
}
