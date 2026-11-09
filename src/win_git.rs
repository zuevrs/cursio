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
/// whose place `cursio doctor` gives. One line to each, and nothing where git is found or on another system.
pub fn look_at_start() {
    if !cfg!(windows) || crate::disk::git().is_some() {
        return;
    }
    let words = missing_words();
    let _ = writeln!(std::io::stderr(), "cursio: {words}");
    crate::window_log::note(&words);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::path::Path;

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
}
