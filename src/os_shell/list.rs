//! The shells that a PC has, as a list to open a new tab in (b2507): PowerShell 7 (where the PATH has `pwsh`), Windows PowerShell, Command Prompt and Git Bash.
//! Each is the file that starts it and the words after the file, with the name that Windows Terminal gives the profile of the same program
//! (`profile::profile_name`), which is also how a pane running it is called until the program sets a title. A tab opened in one is started as the
//! one of `terminal_command` is (`Spawn.program`): the program and its words, with nothing read by a shell. A Mac and a Linux have no such list
//! (their one shell is `$SHELL`, and `terminal_command` names another), so there the list is empty.

use std::path::PathBuf;

// The names are `profile`'s, which a Windows build and a test have (only a PC has shells to name). Where it is not compiled no file has a name, and the list is empty.
#[cfg(any(windows, test))]
use super::profile::profile_name;
#[cfg(not(any(windows, test)))]
fn profile_name(_program: &str) -> Option<String> {
    None
}

/// One shell of the list: what a person calls it, the file that starts it and what it is given after its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListedShell {
    /// `PowerShell`, `Windows PowerShell`, `Command Prompt` or `Git Bash`.
    pub name: String,
    /// The file that starts it, by its whole path.
    pub program: PathBuf,
    /// The words after the program: none, but for Git Bash, which is a login shell that reads what a terminal's bash reads.
    pub args: Vec<String>,
}

impl ListedShell {
    /// What a pane is started with: the program and then its words, as `Spawn.program` takes them and as `terminal_command::prepare` hands them.
    pub(crate) fn words(&self) -> Vec<String> {
        std::iter::once(self.program.to_string_lossy().into_owned()).chain(self.args.iter().cloned()).collect()
    }

    /// The second line of the row of the shell: the place of its program, as a person reads a place (`os_paths::shown`).
    pub(crate) fn detail(&self) -> String {
        crate::os_paths::shown(&self.program)
    }

    /// The name of the program's file, without its ending (`pwsh`, `cmd`, `bash`): a word that finds the row besides its name.
    pub(crate) fn stem(&self) -> String {
        self.program.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// The words that Git Bash is started with: the login shell that Windows Terminal, VS Code and Git's own window start it as, which reads `/etc/profile` (and so
/// has the tools of Git's `usr/bin` on its path) and then the person's own files, with a prompt.
const GIT_BASH_WORDS: [&str; 2] = ["--login", "-i"];

/// The list from what was found, in the order that `default_shell` prefers: PowerShell 7, Windows PowerShell, Command Prompt, Git Bash. A shell that was not
/// found is not in it, and neither is a file that no name is known for (`profile_name`: a `ComSpec` that names some other program).
fn listed(pwsh: Option<PathBuf>, powershell: Option<PathBuf>, cmd: Option<PathBuf>, git_bash: Option<PathBuf>) -> Vec<ListedShell> {
    let none: &[&str] = &[];
    [(pwsh, none), (powershell, none), (cmd, none), (git_bash, &GIT_BASH_WORDS[..])]
        .into_iter()
        .filter_map(|(program, args)| {
            let program = program?;
            let name = profile_name(&program.to_string_lossy())?;
            Some(ListedShell { name, program, args: args.iter().map(|word| word.to_string()).collect() })
        })
        .collect()
}

/// The `bash.exe` of Git for Windows, where one stands. Looked for in the folders where its setup puts it (`win_git::folders`, whose `cmd` is below the
/// root), in the three folders above the `git.exe` that was found (a setup in a place of the person's own, with `cmd` on the PATH) and in Scoop's
/// (`%SCOOP%`, else `%USERPROFILE%\scoop`, `apps\git\current`). In each root `bin\bash.exe` comes first, which is the one that Git's own `Git Bash Here` and VS Code
/// start, and then `usr\bin\bash.exe`, which is the one Windows Terminal starts. A file is the bash of Git only where `profile_name` says so (a folder named
/// `git` is above it), so the `bash.exe` of WSL or of an MSYS2 that stands beside a `git.exe` is passed.
#[cfg(any(windows, test))]
fn git_bash(var: impl Fn(&str) -> Option<std::ffi::OsString>, git: Option<&std::path::Path>) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = crate::win_git::folders(&var).iter().filter_map(|cmd| cmd.parent().map(std::path::Path::to_path_buf)).collect();
    roots.extend(git.into_iter().flat_map(|git| git.ancestors().skip(1).take(3)).map(std::path::Path::to_path_buf));
    let scoop = var("SCOOP")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| var("USERPROFILE").filter(|home| !home.is_empty()).map(|home| PathBuf::from(home).join("scoop")));
    roots.extend(scoop.map(|scoop| scoop.join("apps").join("git").join("current")));
    roots
        .iter()
        .flat_map(|root| [root.join("bin").join("bash.exe"), root.join("usr").join("bin").join("bash.exe")])
        .find(|file| file.is_file() && profile_name(&file.to_string_lossy()).as_deref() == Some("Git Bash"))
}

/// The shells that this PC has: PowerShell 7 where the PATH has `pwsh` (as `default_shell` asks), the Windows PowerShell and the `cmd` of Windows where they are
/// files, and Git Bash where `git_bash` finds one. Each call looks at the disk again, so a shell that was installed since the last one is in the list.
pub(crate) fn installed() -> Vec<ListedShell> {
    #[cfg(windows)]
    {
        let powershell = super::system_dir().join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let cmd = super::cmd_program();
        listed(
            crate::agents::find("pwsh", &crate::agents::search_dirs()),
            powershell.is_file().then_some(powershell),
            cmd.is_file().then_some(cmd),
            git_bash(|name| std::env::var_os(name), crate::disk::git().as_deref()),
        )
    }
    // Nothing is found on a Mac or a Linux, and the list says so in the same words as a PC that has none.
    #[cfg(not(windows))]
    {
        listed(None, None, None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::ffi::OsString;
    use std::path::Path;

    fn vars<'a>(set: &'a [(&'a str, String)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| set.iter().find(|(var, _)| *var == name).map(|(_, value)| OsString::from(value))
    }

    /// A file where `bash.exe` of a setup stands: `<root>/<below>/bash.exe`.
    fn make_bash(root: &Path, below: &[&str]) -> PathBuf {
        let mut dir = root.to_path_buf();
        dir.extend(below);
        std::fs::create_dir_all(&dir).expect("a folder for bash");
        let file = dir.join("bash.exe");
        std::fs::write(&file, b"").expect("a file for bash");
        file
    }

    fn names(shells: &[ListedShell]) -> Vec<&str> {
        shells.iter().map(|shell| shell.name.as_str()).collect()
    }

    #[test]
    fn the_shells_found_are_listed_in_the_order_of_the_default_shell_each_with_the_name_of_windows_terminals_profile() {
        let pwsh = PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
        let powershell = PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
        let cmd = PathBuf::from(r"C:\Windows\System32\cmd.exe");
        let bash = PathBuf::from(r"C:\Program Files\Git\bin\bash.exe");
        let all = listed(Some(pwsh.clone()), Some(powershell.clone()), Some(cmd.clone()), Some(bash.clone()));
        assert_eq!(names(&all), ["PowerShell", "Windows PowerShell", "Command Prompt", "Git Bash"]);
        assert_eq!(all.iter().map(|shell| shell.program.clone()).collect::<Vec<_>>(), [pwsh, powershell.clone(), cmd.clone(), bash.clone()]);
        // Only Git Bash is given words: the others are started as they are.
        assert_eq!(all[3].args, ["--login", "-i"]);
        assert!(all[..3].iter().all(|shell| shell.args.is_empty()), "{all:?}");
        assert_eq!(all[3].words(), [bash.to_string_lossy().into_owned(), "--login".to_string(), "-i".to_string()]);
        assert_eq!(all[2].words(), [cmd.to_string_lossy().into_owned()], "a program with no words is the one word of the program");
        // A PC with no `pwsh` on its PATH and no Git has the two that Windows has, and one with nothing found has none.
        assert_eq!(names(&listed(None, Some(powershell), Some(cmd), None)), ["Windows PowerShell", "Command Prompt"]);
        assert!(listed(None, None, None, None).is_empty());
        // A program that people know by no name is not listed under another's.
        assert!(listed(None, None, Some(PathBuf::from(r"C:\tools\4nt.exe")), None).is_empty());
    }

    #[test]
    fn git_bash_is_found_where_the_setup_of_git_for_windows_puts_it_and_where_the_git_that_was_found_stands() {
        let root = Scratch::new("os-shell-list-git-bash");
        root.create();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let program_files = [("ProgramFiles", text(&root.join("pf")))];
        let git_of_pf = root.join("pf").join("Git");
        // Nothing is there: no Git Bash, and a folder that is called `bash.exe` is no file.
        assert_eq!(git_bash(vars(&program_files), None), None);
        std::fs::create_dir_all(git_of_pf.join("bin").join("bash.exe")).unwrap();
        assert_eq!(git_bash(vars(&program_files), None), None, "a folder is not a shell");
        // The `usr\bin\bash.exe` of the setup is found when `bin\bash.exe` is not there, and `bin` comes first when both are.
        std::fs::remove_dir_all(git_of_pf.join("bin")).unwrap();
        let usr = make_bash(&git_of_pf, &["usr", "bin"]);
        assert_eq!(git_bash(vars(&program_files), None), Some(usr));
        let bin = make_bash(&git_of_pf, &["bin"]);
        assert_eq!(git_bash(vars(&program_files), None), Some(bin));
        // A setup for one person is in `%LOCALAPPDATA%\Programs\Git`.
        let one_person = [("LOCALAPPDATA", text(&root.join("local")))];
        let mine = make_bash(&root.join("local").join("Programs").join("Git"), &["bin"]);
        assert_eq!(git_bash(vars(&one_person), None), Some(mine));
        // A setup in a place of the person's own is found from the `git.exe` that was found: in `cmd`, in `bin`, and in `mingw64\bin`, each below the root.
        let own_root = root.join("tools").join("Git");
        let own = make_bash(&own_root, &["bin"]);
        for below in [&["cmd"][..], &["bin"], &["mingw64", "bin"]] {
            let mut git = own_root.clone();
            git.extend(below);
            git.push("git.exe");
            assert_eq!(git_bash(vars(&[]), Some(&git)), Some(own.clone()), "{git:?}");
        }
        // Scoop keeps Git below its own folder: `%SCOOP%`, or `scoop` in the home folder.
        let scoop = root.join("scoop-root");
        let scoop_bash = make_bash(&scoop, &["apps", "git", "current", "bin"]);
        assert_eq!(git_bash(vars(&[("SCOOP", text(&scoop))]), None), Some(scoop_bash));
        let home = root.join("home");
        let homed = make_bash(&home.join("scoop"), &["apps", "git", "current", "bin"]);
        assert_eq!(git_bash(vars(&[("USERPROFILE", text(&home))]), None), Some(homed));
    }

    #[test]
    fn a_bash_that_is_not_the_one_of_git_is_not_listed_as_git_bash() {
        let root = Scratch::new("os-shell-list-other-bash");
        root.create();
        // An MSYS2 with a `git.exe` beside its bash: the folder above `usr\bin` has a `bash.exe` in it, and no folder named `git` is above it.
        make_bash(&root.join("msys64"), &["usr", "bin"]);
        let git = root.join("msys64").join("usr").join("bin").join("git.exe");
        assert_eq!(git_bash(|_| None, Some(&git)), None);
    }

    #[test]
    fn what_a_pc_has_is_the_list_of_this_pc_and_every_shell_in_it_is_a_file_that_is_there() {
        let shells = installed();
        for shell in &shells {
            assert!(shell.program.is_file(), "{shell:?}");
            assert_eq!(profile_name(&shell.program.to_string_lossy()).as_deref(), Some(shell.name.as_str()));
            assert!(!shell.detail().is_empty() && !shell.stem().is_empty(), "{shell:?}");
        }
        let order = ["PowerShell", "Windows PowerShell", "Command Prompt", "Git Bash"];
        let at: Vec<usize> = shells.iter().map(|shell| order.iter().position(|name| *name == shell.name).expect("one of the four")).collect();
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "in the order of the four, each once: {shells:?}");
        // A Windows has two of them, always; any other system has none.
        if cfg!(windows) {
            assert!(names(&shells).contains(&"Command Prompt"), "{shells:?}");
        } else {
            assert!(shells.is_empty(), "{shells:?}");
        }
    }
}
