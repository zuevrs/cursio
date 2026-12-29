//! The folder that the server tells of a pane while an agent is in front (`fix181_agents_by_hand`, t5, b712): the decision as a table, and the one
//! reader of a process's folder against this very process. That a real agent that moves itself is not taken for the pane's folder, in a real pane, is
//! the script `agent_folder_cli.sh` of the Mac mini: a test here that opens a pseudo-terminal is not run by the unit tests of every Mac. On Windows the same reader is tried
//! against a `cmd` and a Git Bash that move themselves with a `cd`, which is how a pane of a shell that says no folder is followed (`of_a_silent_shell`).

use super::pane_folder::{of_a_silent_shell, to_tell, told_on_windows};
use std::path::PathBuf;

const SHELLS: &str = "/work/app";
const MOVED_TO: &str = "/tmp";

fn told(in_front: &str, folder: Option<&str>, shell: Option<&str>, made_with_an_agent: bool) -> Option<PathBuf> {
    to_tell(in_front, folder.map(PathBuf::from), || shell.map(PathBuf::from), made_with_an_agent)
}

#[test]
fn an_agent_that_moved_itself_does_not_move_the_pane_the_shell_under_it_is_where_it_was() {
    assert_eq!(told("omp", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
}

#[test]
fn every_agent_of_the_cards_is_known_by_each_of_its_binaries() {
    let mut seen = 0;
    for &vendor in crate::vendors::all() {
        for binary in vendor.spec().binaries {
            seen += 1;
            assert_eq!(told(binary, Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)), "{binary}: its own folder is not the pane's");
        }
    }
    assert!(seen >= 9, "the nine cards have at least a binary each ({seen} were looked at)");
}

#[test]
fn a_program_that_is_no_agent_tells_its_own_folder_and_the_shell_is_not_even_asked() {
    for program in ["zsh", "bash", "vim", "cargo", "python3", "ssh", "cursio", "omp-notes", ""] {
        let mut asked = false;
        let said = to_tell(program, Some(PathBuf::from("/where/it/is")), || { asked = true; Some(PathBuf::from(SHELLS)) }, false);
        assert_eq!(said, Some(PathBuf::from("/where/it/is")), "{program:?}");
        assert!(!asked, "{program:?}: the shell is looked at only while an agent is in front, it costs a system call");
    }
}

#[test]
fn a_pane_that_was_made_with_an_agents_command_tells_the_agents_own_folder() {
    assert_eq!(told("omp", Some(MOVED_TO), Some(SHELLS), true), Some(PathBuf::from(MOVED_TO)));
}

#[test]
fn a_shell_that_cannot_be_asked_leaves_the_agents_folder_and_a_folder_of_neither_is_none() {
    assert_eq!(told("claude", Some("/where/it/is"), None, false), Some(PathBuf::from("/where/it/is")));
    assert_eq!(told("claude", None, None, false), None);
    assert_eq!(told("claude", None, Some(SHELLS), false), Some(PathBuf::from(SHELLS)), "the shell's folder is told even when the agent's could not be read");
}

#[test]
fn a_path_that_looks_like_an_agent_is_known_as_the_card_knows_it() {
    assert_eq!(told("/usr/local/bin/codex", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
    assert_eq!(told("claude-agent-acp@0.99.0", Some(MOVED_TO), Some(SHELLS), false), Some(PathBuf::from(SHELLS)));
}

#[test]
fn the_folder_of_a_process_is_read_from_the_system_and_a_process_that_is_not_there_has_none() {
    // A test of this binary may move the folder of the whole process for a moment (`set_current_dir`), so what the system says is looked for
    // among the folders the process had just before the question and just after it.
    let before = std::env::current_dir().expect("a folder this test runs in");
    let said = crate::procinfo::cwd_of(std::process::id() as i32).expect("the system tells the folder of this very process");
    let after = std::env::current_dir().expect("a folder this test runs in");
    let said = crate::os_fs::canonical(&said).expect("the folder it told is there");
    let known = [before, after].map(|folder| crate::os_fs::canonical(&folder).expect("a folder that is there"));
    assert!(known.contains(&said), "the system said {said:?}, the process was in {known:?}");
    assert_eq!(crate::procinfo::cwd_of(0), None, "no process has the number 0");
    assert_eq!(crate::procinfo::cwd_of(-1), None, "and none a negative one");
}

#[test]
fn the_system_is_asked_for_the_folder_of_a_shell_that_says_none_and_never_of_one_that_says_its_own() {
    let mut asked = 0;
    assert_eq!(of_a_silent_shell(true, || { asked += 1; Some(PathBuf::from(SHELLS)) }), None);
    assert_eq!(asked, 0, "a shell that says its folder is not asked of the system: a `Set-Location` of PowerShell moves no folder of the process, so the system would say where it began");
    assert_eq!(of_a_silent_shell(false, || { asked += 1; Some(PathBuf::from(SHELLS)) }), Some(PathBuf::from(SHELLS)));
    assert_eq!(asked, 1, "a shell that says none is asked once for each look");
    assert_eq!(of_a_silent_shell(false, || None), None, "a shell that cannot be read has no folder");
}

#[test]
fn the_windows_are_told_the_folder_that_was_found_in_the_words_they_know_it_by_and_what_is_known_when_none_was_found() {
    const TOLD: &str = r"C:\work\app";
    let tell = |found: Option<&str>, said: Option<&str>, told: Option<&str>| told_on_windows(found.map(str::to_string), said, told);
    // The same place in other letters is the folder that the windows were told: the system writes a `\` at the end of it, or the drive in the case of the disk.
    for found in [r"C:\work\app", r"C:\work\app\", r"c:\WORK\App", "C:/work/app", r"C:\work\app\\"] {
        assert_eq!(tell(Some(found), Some(r"C:\said"), Some(TOLD)), Some(TOLD.to_string()), "{found}");
    }
    // Another place is told as it is found, whatever the shell said before and whatever the windows were told.
    assert_eq!(tell(Some(r"C:\work\app\src"), Some(TOLD), Some(TOLD)), Some(r"C:\work\app\src".to_string()));
    assert_eq!(tell(Some(r"C:\work\apple"), None, Some(TOLD)), Some(r"C:\work\apple".to_string()), "a name that begins with the same letters is no same place");
    assert_eq!(tell(Some(r"D:\work\app"), None, Some(TOLD)), Some(r"D:\work\app".to_string()), "nor is another drive");
    assert_eq!(tell(Some(TOLD), None, None), Some(TOLD.to_string()), "a folder was found and none was told yet");
    // Nothing found: the shell's own word, else what the windows were told, else nothing is known.
    assert_eq!(tell(None, Some(r"C:\said"), Some(TOLD)), Some(r"C:\said".to_string()));
    assert_eq!(tell(None, None, Some(TOLD)), Some(TOLD.to_string()));
    assert_eq!(tell(None, None, None), None);
}

/// A shell that the test started, ended when it goes out of scope whatever the test did: one that waits for lines from a pipe would be left running by itself.
#[cfg(windows)]
struct Started(std::process::Child);

#[cfg(windows)]
impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A folder as the test compares it: the system tells it in the letters of the disk, a shell keeps the letters that it was told, and neither says a `\` at the end of it the same way.
#[cfg(windows)]
fn spelt(folder: &std::path::Path) -> String {
    folder.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// `program` with `args`, started in `folder` with a pipe to give it lines by.
#[cfg(windows)]
fn shell_in(program: &std::path::Path, args: &[&str], folder: &std::path::Path) -> (Started, std::process::ChildStdin) {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program).args(args).current_dir(folder).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("the shell starts");
    let lines = child.stdin.take().expect("a pipe to give it lines by");
    (Started(child), lines)
}

/// Waits until the system tells `folder` for the process `pid`.
#[cfg(windows)]
fn follows(pid: u32, folder: &std::path::Path) {
    let wanted = spelt(folder);
    super::verbs_tests::within(std::time::Duration::from_secs(30), &format!("the system to tell {wanted} of the process {pid}"), || {
        crate::procinfo::cwd_of(pid as i32).filter(|said| spelt(said) == wanted).map(drop)
    });
}

/// A folder in which there is a `began` and a `there` for a shell to go between.
#[cfg(windows)]
fn two_folders(label: &str) -> (crate::testkit::scratch::Scratch, std::path::PathBuf, std::path::PathBuf) {
    let scratch = crate::testkit::scratch::Scratch::new(label);
    let (began, there) = (scratch.create().join("began"), scratch.path().join("there"));
    std::fs::create_dir_all(&began).unwrap();
    std::fs::create_dir_all(&there).unwrap();
    (scratch, began, there)
}

#[cfg(windows)]
#[test]
fn a_cd_of_a_cmd_moves_the_folder_that_the_system_tells_of_it() {
    use std::io::Write;
    let (scratch, began, there) = two_folders("cwd-of-cmd");
    let (shell, mut lines) = shell_in(std::path::Path::new("cmd"), &["/q", "/k"], &began);
    follows(shell.0.id(), &began);
    writeln!(lines, "cd /d \"{}\"", there.display()).unwrap();
    follows(shell.0.id(), &there);
    writeln!(lines, "cd ..").unwrap();
    follows(shell.0.id(), scratch.path());
}

/// The `bash.exe` of Git for Windows that this computer has, where one is: the places that its installer and a package manager of the person put it in.
#[cfg(windows)]
pub(super) fn a_git_bash() -> Option<std::path::PathBuf> {
    let under = |var: &str, tail: &str| std::env::var_os(var).map(|base| std::path::PathBuf::from(base).join(tail));
    [
        under("ProgramFiles", r"Git\usr\bin\bash.exe"),
        under("LOCALAPPDATA", r"Programs\Git\usr\bin\bash.exe"),
        Some(crate::os_paths::home_dir().join(r"scoop\apps\git\current\usr\bin\bash.exe")),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file())
}

#[cfg(windows)]
#[test]
fn a_cd_of_a_git_bash_moves_the_folder_that_the_system_tells_of_it() {
    use std::io::Write;
    let Some(bash) = a_git_bash() else {
        eprintln!("NOT RUN: no bash.exe of Git for Windows was found on this computer");
        return;
    };
    let (_scratch, began, there) = two_folders("cwd-of-bash");
    let (shell, mut lines) = shell_in(&bash, &["--noprofile", "--norc"], &began);
    follows(shell.0.id(), &began);
    writeln!(lines, "cd '{}'", there.to_string_lossy().replace('\\', "/")).unwrap();
    follows(shell.0.id(), &there);
}

#[cfg(windows)]
#[test]
fn a_process_that_this_one_may_not_read_has_no_folder_where_the_system_refuses_it() {
    // The process 4 of Windows is the system itself: no program of a person may read its memory.
    assert_eq!(crate::procinfo::cwd_of(4), None);
}
