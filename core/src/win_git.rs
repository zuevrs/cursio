//! Git for Windows, which Worktrees and Changes cannot do without (`build183`, t5): where it is looked for besides the PATH, when Cursio
//! starts looks for it, and the words that say where to get it. A Mac says the same of its own git in `disk::GIT_NOT_INSTALLED`; here the
//! sentence has a place to go to, written out, since the places that show it have no link to press (the terminal that the program runs in, and the
//! log that keeps it: a start by double-click has no console, so there the log is the only place).

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;

/// Where Git for Windows is got, as words: a person types or copies it.
pub const GET_IT: &str = "https://git-scm.com/download/win";

/// What is said when git was not found: what needs it, where to get it, and what to do after.
pub fn missing_words() -> String {
    format!("Git for Windows was not found, and Worktrees and Changes need it: get it at {GET_IT}, then start Cursio again")
}

/// The variable that Windows sets for a place, and the folders below it where the setup of Git for Windows puts its `cmd` folder (the one that
/// the setup means a PATH to hold: the choice "Use Git from Git Bash only" leaves it off). `ProgramW6432` is the 64-bit folder, also for a
/// 32-bit process; `LOCALAPPDATA` is for the setup that is for one person.
const SETUPS: [(&str, &[&str]); 4] = [("ProgramW6432", &["Git"]), ("ProgramFiles", &["Git"]), ("ProgramFiles(x86)", &["Git"]), ("LOCALAPPDATA", &["Programs", "Git"])];

/// The `cmd` folders of the setups of Git for Windows, from what the environment says (`var`, so that a test gives its own); a place that two
/// variables name is listed once.
pub fn folders(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for (name, below) in SETUPS {
        let Some(base) = var(name).filter(|base| !base.is_empty()) else {
            continue;
        };
        let mut dir = PathBuf::from(base);
        dir.extend(below);
        dir.push("cmd");
        if !found.contains(&dir) {
            found.push(dir);
        }
    }
    found
}

/// The first `git.exe` that one of the folders has.
fn first_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().map(|dir| dir.join("git.exe")).find(|file| file.is_file())
}

/// The git of a Windows that has Git for Windows off its PATH: the first `git.exe` in the folders of its setup. Nothing on any other system,
/// where `disk::git` has its own places.
pub fn standard_git() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    first_in(&folders(|name| std::env::var_os(name)))
}

/// At start, on Windows: looks for git and, where there is none, says so in words: to standard error, which shows in the terminal that the program
/// runs in (a start by double-click has no console: the window lets it go, `os_console`, and the words go nowhere there), and to the window's log,
/// whose place `cursio doctor` gives. One line to each, and nothing where git is found or on another system. The look is made on a thread of its own
/// (`look_by`): it walks the folders of the PATH (`disk::git`), and a folder on a share that is gone holds a walk for half a minute, which the start of
/// the window does not wait for; the window is there while git is looked for, and the words come when the look has ended.
pub fn look_at_start() {
    if !cfg!(windows) {
        return;
    }
    let _ = look_by(crate::disk::git, |words| {
        let _ = writeln!(std::io::stderr(), "cursio: {words}");
        crate::window_log::note(words);
    });
}

/// The look of `look_at_start`, where `ask` is what finds git and `say` what says the words where there is none. Both are done on a thread of their own, which is given back for whoever wants to wait for the
/// end of it (a test); none where no thread could be made, and then the look is not made: Worktrees and Changes tell a person who needs git in their own words (`disk::GIT_NOT_INSTALLED`).
fn look_by(ask: impl FnOnce() -> Option<PathBuf> + Send + 'static, say: impl FnOnce(&str) + Send + 'static) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("git-look".to_string())
        .spawn(move || {
            if ask().is_none() {
                say(&missing_words());
            }
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use crate::testkit::slack_for;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::Duration;

    fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| set.iter().find(|(var, _)| *var == name).map(|(_, value)| OsString::from(*value))
    }

    /// A file that `git` can be: `git.exe` in the folder.
    fn make_git_in(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir).expect("a folder for git");
        let file = dir.join("git.exe");
        std::fs::write(&file, b"").expect("a file for git");
        file
    }

    #[test]
    fn the_folders_are_the_ones_the_setup_of_git_for_windows_uses_and_only_what_windows_names() {
        let all = [
            ("ProgramW6432", r"C:\Program Files"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("LOCALAPPDATA", r"C:\Users\anna\AppData\Local"),
        ];
        let found = folders(vars(&all));
        let want: Vec<PathBuf> = [r"C:\Program Files", r"C:\Program Files (x86)"]
            .iter()
            .map(|base| PathBuf::from(base).join("Git").join("cmd"))
            .chain([PathBuf::from(r"C:\Users\anna\AppData\Local").join("Programs").join("Git").join("cmd")])
            .collect();
        assert_eq!(found, want, "the folder that two variables name is listed once, and the one for one person is last");
        // A variable that is not set or is empty names nothing, and a PC with none of them looks nowhere.
        assert!(folders(vars(&[("ProgramFiles", ""), ("LOCALAPPDATA", "")])).is_empty());
        assert!(folders(vars(&[])).is_empty());
    }

    #[test]
    fn the_first_git_exe_of_the_folders_is_the_git_and_a_folder_without_one_is_passed() {
        let root = Scratch::new("win-git-first");
        root.create();
        let (none, first, second) = (root.join("none").join("cmd"), root.join("first").join("cmd"), root.join("second").join("cmd"));
        std::fs::create_dir_all(&none).unwrap();
        let (a, b) = (make_git_in(&first), make_git_in(&second));
        assert_eq!(first_in(&[none.clone(), first, second.clone()]), Some(a));
        assert_eq!(first_in(&[none.clone(), second]), Some(b));
        assert_eq!(first_in(&[none, root.join("not-made")]), None);
        // A folder that is called git.exe is not a git.
        std::fs::create_dir_all(root.join("odd").join("git.exe")).unwrap();
        assert_eq!(first_in(&[root.join("odd")]), None);
    }

    #[test]
    fn the_words_of_a_missing_git_say_what_needs_it_where_to_get_it_and_what_to_do_after() {
        let words = missing_words();
        assert!(words.contains(GET_IT) && GET_IT.starts_with("https://git-scm.com/"), "{words}");
        assert!(words.contains("Worktrees") && words.contains("Changes") && words.ends_with("then start Cursio again"), "{words}");
        assert!(!words.contains('\n'), "one line: it is written to a console and to a log");
        // No other system looks in these folders: its git is the one that `disk::git` finds.
        if !cfg!(windows) {
            assert_eq!(standard_git(), None);
        }
    }

    /// The look is made at the start of the window, on the thread that goes on to open it, and a folder of the PATH on a share that is gone holds the walk for git for half a minute. The git here never
    /// answers (a channel that nobody sends on), and the start is made on a thread of the test that is waited for a moment: a look that waited for git would never come back.
    #[test]
    fn the_look_for_git_at_start_comes_back_while_git_has_not_answered_and_says_so_when_it_answers_none() {
        let (release, held) = mpsc::channel::<()>();
        let (said, heard) = mpsc::channel::<String>();
        let (back, came) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _ = look_by(
                move || {
                    let _ = held.recv();
                    None
                },
                move |words| {
                    let _ = said.send(words.to_string());
                },
            );
            let _ = back.send(());
        });
        let returned = came.recv_timeout(slack_for(Duration::from_secs(2))).is_ok();
        // Git answers now, and there is none: whatever the thread of the look was waiting in is let go.
        drop(release);
        assert!(returned, "the look for git held the thread that starts the window while git had not answered");
        let words = heard.recv_timeout(slack_for(Duration::from_secs(10))).expect("a git that is none is told when it answers");
        assert_eq!(words, missing_words(), "the words are the ones that say what to do");
    }

    #[test]
    fn a_git_that_is_found_is_not_told_of() {
        let (said, heard) = mpsc::channel::<String>();
        let look = look_by(|| Some(PathBuf::from("git.exe")), move |words| {
            let _ = said.send(words.to_string());
        });
        look.expect("a thread for the look").join().expect("the look ended");
        assert!(heard.try_recv().is_err(), "git is there: nothing is said");
    }
}
