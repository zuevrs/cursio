//! The shells that a PC has, as a list to open a new tab in (b2507): PowerShell 7 (where the PATH has `pwsh`), Windows PowerShell, Command Prompt and Git Bash.
//! Each is the file that starts it and the words after the file, with the name that Windows Terminal gives the profile of the same program
//! (`profile::profile_name`), which is also how a pane running it is called until the program sets a title. A tab opened in one is started as the
//! one of `terminal_command` is (`Spawn.program`): the program and its words, with nothing read by a shell. A Mac and a Linux have no such list
//! (their one shell is `$SHELL`, and `terminal_command` names another), so there the list is empty.

use std::path::PathBuf;

// The names are `profile`'s, which a Windows build and a test have (only a PC has shells to name). Where it is not compiled no file has a name, and the list is empty.
#[cfg(any(windows, any(test, test_support)))]
use super::profile::profile_name;
#[cfg(not(any(windows, any(test, test_support))))]
fn profile_name(_program: &str) -> Option<String> {
    None
}

/// One shell of the list: what a person calls it, the file that starts it and what it is given after its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedShell {
    /// `PowerShell`, `Windows PowerShell`, `Command Prompt` or `Git Bash`.
    pub name: String,
    /// The file that starts it, by its whole path.
    pub program: PathBuf,
    /// The words after the program: none, but for Git Bash, which is a login shell that reads what a terminal's bash reads.
    pub args: Vec<String>,
    /// Whether a pane that is asked for no program starts this shell (`with_default_first`): its row stands first and says so (a window whose `terminal_command` names a program leaves the mark off).
    pub default: bool,
    /// The name of the distribution of WSL that this row starts (`wsl.exe -d NAME`), none for a shell of Windows.
    pub distribution: Option<String>,
}

impl ListedShell {
    /// What a pane is started with: the program and then its words, as `Spawn.program` takes them and as `terminal_command::prepare` hands them.
    pub fn words(&self) -> Vec<String> {
        std::iter::once(self.program.to_string_lossy().into_owned()).chain(self.args.iter().cloned()).collect()
    }

    /// What a tab that opens in `folder` is started with: `words`, and for a distribution of WSL the folder as `--cd FOLDER`, so that the shell in it begins in the project and not in the
    /// home folder of the distribution. A folder that is not there, one that does not answer in a moment (`is_a_folder`), or none, is not asked for. Any other shell is given the folder where it
    /// is started, and is told nothing.
    pub fn words_in(&self, folder: Option<&std::path::Path>) -> Vec<String> {
        let mut words = self.words();
        if let Some(distribution) = &self.distribution
            && let Some(folder) = folder.filter(|folder| is_a_folder(folder))
        {
            words.push("--cd".to_string());
            // A project that stands inside this distribution (`\\wsl.localhost\Ubuntu\home\me\project`) is entered by the path that the distribution has for it.
            words.push(linux_path_in(folder, distribution).unwrap_or_else(|| folder.to_string_lossy().into_owned()));
        }
        words
    }

    /// The place of its program, as a person reads a place (`os_paths::shown`).
    pub fn place(&self) -> String {
        crate::os_paths::shown(&self.program)
    }

    /// The second line of the row of the shell: the place of its program (for a distribution of WSL, with the words that name it), and in front of it, for the shell that a new pane starts
    /// with, that it is the default.
    pub fn detail(&self) -> String {
        let start = match &self.distribution {
            Some(name) => format!("{} -d {name}", self.place()),
            None => self.place(),
        };
        if self.default { tr_f!("Default shell · {place}", place = start) } else { start }
    }

    /// The name of the program's file, without its ending (`pwsh`, `cmd`, `bash`): a word that finds the row besides its name.
    pub fn stem(&self) -> String {
        self.program.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// Whether `folder` is a folder, as the disk says it within a moment (`stuck_disk::PATIENCE_ASKED`, the time that a press of a person waits for a folder): a tab in a distribution is opened on the
/// thread that draws the window, and the folder of the pane in front may stand on a share that does not answer (a distribution that is stopped, a server that is gone), which holds a plain look
/// for half a minute. One that does not answer is not known to be a folder, and a tab is not told to start in it. The look is asked under the folder that holds `folder`, as the others of a mount are.
fn is_a_folder(folder: &std::path::Path) -> bool {
    let asked = folder.to_path_buf();
    let place = crate::stuck_disk::place_of("shell_folder", folder.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(folder));
    crate::stuck_disk::within(&place, crate::stuck_disk::PATIENCE_ASKED, move || asked.is_dir()).unwrap_or(false)
}

/// The path that a distribution of WSL has for a folder that stands inside it, when the folder is a share of that distribution (`\\wsl.localhost\Ubuntu\home\me\project` is `/home/me/project` to
/// `Ubuntu`): none for a folder that is anywhere else, which `wsl.exe` is asked for as it is.
pub(super) fn linux_path_in(folder: &std::path::Path, distribution: &str) -> Option<String> {
    let text = folder.to_string_lossy();
    let lower = text.to_ascii_lowercase();
    let prefix = [r"\\wsl.localhost\", r"\\wsl$\"].into_iter().find(|prefix| lower.starts_with(*prefix))?;
    let rest = &text[prefix.len()..];
    let (name, below) = rest.split_once('\\').unwrap_or((rest, ""));
    name.eq_ignore_ascii_case(distribution).then(|| format!("/{}", below.trim_matches('\\').replace('\\', "/")))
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
            Some(ListedShell { name, program, args: args.iter().map(|word| word.to_string()).collect(), default: false, distribution: None })
        })
        .collect()
}

/// The list with the shell that a new pane starts with in front, and marked: `default` is the name that shell has in the list (`profile_name` of `pty::user_shell`: the `SHELL` that
/// Git Bash and MSYS set, else the first of PowerShell 7, Windows PowerShell and `cmd`). The others keep their order. A name that no shell of the list has (an MSYS bash, a program that
/// people know by no name) marks none, and the list is as it was.
#[cfg(any(windows, any(test, test_support)))]
pub fn with_default_first(mut shells: Vec<ListedShell>, default: Option<&str>) -> Vec<ListedShell> {
    if let Some(at) = default.and_then(|name| shells.iter().position(|shell| shell.name == name)) {
        let mut first = shells.remove(at);
        first.default = true;
        shells.insert(0, first);
    }
    shells
}

/// The files where the `bash.exe` of Git for Windows may stand, in the order that one is looked for. In the folders where its setup puts it (`win_git::folders`, whose `cmd` is below the
/// root), in the three folders above the `git.exe` that was found (a setup in a place of the person's own, with `cmd` on the PATH) and in Scoop's (`%SCOOP%`, else `%USERPROFILE%\scoop`,
/// `apps\git\current`). In each root `bin\bash.exe` comes first, which is the one that Git's own `Git Bash Here` and VS Code start, and then `usr\bin\bash.exe`, which is the one Windows Terminal starts.
#[cfg(any(windows, any(test, test_support)))]
fn git_bash_files(var: &impl Fn(&str) -> Option<std::ffi::OsString>, git: Option<&std::path::Path>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = crate::win_git::folders(var).iter().filter_map(|cmd| cmd.parent().map(std::path::Path::to_path_buf)).collect();
    roots.extend(git.into_iter().flat_map(|git| git.ancestors().skip(1).take(3)).map(std::path::Path::to_path_buf));
    let scoop = var("SCOOP")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| var("USERPROFILE").filter(|home| !home.is_empty()).map(|home| PathBuf::from(home).join("scoop")));
    roots.extend(scoop.map(|scoop| scoop.join("apps").join("git").join("current")));
    roots.iter().flat_map(|root| [root.join("bin").join("bash.exe"), root.join("usr").join("bin").join("bash.exe")]).collect()
}

/// The first of `files` that is there (`there` says for each) and is the bash of Git: a file is that only where `profile_name` says so (a folder named `git` is above it), so the `bash.exe` of WSL or of an MSYS2
/// that stands beside a `git.exe` is passed.
#[cfg(any(windows, any(test, test_support)))]
fn first_git_bash(files: Vec<PathBuf>, there: &[bool]) -> Option<PathBuf> {
    files.into_iter().zip(there).find(|(file, there)| **there && profile_name(&file.to_string_lossy()).as_deref() == Some("Git Bash")).map(|(file, _)| file)
}

/// The `bash.exe` of Git for Windows, where one stands (`git_bash_files`). The files are asked of the disk together (`stuck_disk::among`): a file in a folder on a share that is gone holds a plain look for
/// half a minute, and the list is made on the thread that draws the window. Where the disk does not answer in a blink there is none for now.
#[cfg(any(test, test_support))]
fn git_bash(var: impl Fn(&str) -> Option<std::ffi::OsString>, git: Option<&std::path::Path>) -> Option<PathBuf> {
    let files = git_bash_files(&var, git);
    let there = crate::stuck_disk::among("shell_list", &files, |file| file.is_file())?;
    first_git_bash(files, &there)
}

/// The shells of a PC that is given as values: where `pwsh` and `git.exe` are (as the window knows them, `kept_program`), and what its environment says (`SystemRoot` and `ComSpec` for the two shells of
/// Windows and the folders of the setups of Git) and the `shell` that was set (the `SHELL` that Git Bash and MSYS set, which names the default shell: `pty::shell_set`). Nothing is started and no folder of the PATH
/// is walked: each other shell is a file that is there or is not, asked of the disk together (`stuck_disk::among`: where it does not answer in a blink none of them is there for now, and the list that is opened
/// next asks again), so one that was taken away is not offered, and none is run to ask its version. The default shell stands first (`with_default_first`).
#[cfg(any(windows, any(test, test_support)))]
pub(super) fn found_in(
    pwsh: Option<PathBuf>,
    git: Option<&std::path::Path>,
    shell: Option<std::ffi::OsString>,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Vec<ListedShell> {
    let powershell = super::system_dir_in(&var).join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    let cmd = super::cmd_program_in(&var);
    let bashes = git_bash_files(&var, git);
    let files: Vec<PathBuf> = [powershell.clone(), cmd.clone()].into_iter().chain(bashes.iter().cloned()).collect();
    let there = crate::stuck_disk::among("shell_list", &files, |file| file.is_file()).unwrap_or_else(|| vec![false; files.len()]);
    let (powershell_there, cmd_there) = (there[0], there[1]);
    let git_bash = first_git_bash(bashes, &there[2..]);
    // The shell that a new pane starts with is what `default_shell` says (`pty::user_shell`), from the files that were just asked about and not from the disk again.
    let default = super::pane_shell(shell, || super::choose_shell(pwsh.clone(), powershell_there.then(|| powershell.clone()), cmd.clone()));
    let shells = listed(pwsh, powershell_there.then_some(powershell), cmd_there.then_some(cmd), git_bash);
    with_default_first(shells, profile_name(&default.to_string_lossy()).as_deref())
}

/// Where the program called `name` is, as the window last heard of it (`agents::kept_find`): the list of shells is made on the thread that draws the window, which must not walk the folders of the PATH
/// (one on a share that is gone holds a walk for half a minute, and the list is made at every open of the palette and of the menu of the plus). An answer that has not come in yet is what the last one
/// said, or none the first time: it is not "missing", and the list that is made after it comes in has the program (the window is drawn again when it does, `os_exec::tell_windows`).
#[cfg(any(windows, any(test, test_support)))]
pub(super) fn kept_program(name: &'static str) -> Option<PathBuf> {
    static LAST: std::sync::Mutex<Vec<(&'static str, Option<PathBuf>)>> = std::sync::Mutex::new(Vec::new());
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let before = last.iter().find(|(known, _)| *known == name).and_then(|(_, path)| path.clone());
    let now = match crate::agents::kept_find(name) {
        crate::agents::Seen::At(path) => Some(path),
        crate::agents::Seen::Missing => None,
        crate::agents::Seen::NotKnownYet => before,
    };
    match last.iter_mut().find(|(known, _)| *known == name) {
        Some(known) => known.1 = now.clone(),
        None => last.push((name, now.clone())),
    }
    now
}

/// The programs that the list of shells reads where they are (`kept_program`), for the window's first look at its programs (`agents::kept_programs::first_look`): asked there, the first list that is made
/// already has them. None on a Mac and a Linux, whose list is empty.
pub fn programs_asked() -> &'static [&'static str] {
    if cfg!(windows) { &["pwsh", "git", "wsl.exe"] } else { &[] }
}

/// The shells that this PC has: PowerShell 7 where the PATH has `pwsh` (as `default_shell` asks), the Windows PowerShell and the `cmd` of Windows where they are
/// files, and Git Bash where `found_in` finds one. Each call asks the disk again for the files (a shell that was installed since the last one is in the list) and the window for where the programs are
/// (`kept_program`): the folders of the PATH are not walked on the thread that makes the list.
pub fn installed() -> Vec<ListedShell> {
    #[cfg(windows)]
    {
        let shells = found_in(kept_program("pwsh"), kept_program("git").as_deref(), crate::pty::shell_set(), |name| std::env::var_os(name));
        // The distributions of WSL stand after the shells of Windows: `wsl.exe` is asked for them once, and not at all where it is not on the PATH. A test never asks it.
        #[cfg(not(any(test, test_support)))]
        let shells = [shells, super::wsl::listed()].concat();
        shells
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
    fn the_list_is_the_files_that_the_disk_says_are_there_with_the_shell_that_a_new_pane_starts_with_first() {
        let root = Scratch::new("os-shell-list-found");
        root.create();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let windows = root.join("Windows");
        let system = windows.join("System32");
        let (powershell, cmd) = (system.join("WindowsPowerShell").join("v1.0").join("powershell.exe"), system.join("cmd.exe"));
        std::fs::create_dir_all(powershell.parent().unwrap()).unwrap();
        std::fs::write(&powershell, b"").unwrap();
        std::fs::write(&cmd, b"").unwrap();
        let environment = [("SystemRoot", text(&windows))];
        let pwsh = PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
        // PowerShell 7 where the window knows of it, then the two of Windows; the one that a new pane starts with is the first, and says so.
        let all = found_in(Some(pwsh.clone()), None, None, vars(&environment));
        assert_eq!(names(&all), ["PowerShell", "Windows PowerShell", "Command Prompt"]);
        assert_eq!((all[0].program.clone(), all.iter().map(|shell| shell.default).collect::<Vec<_>>()), (pwsh.clone(), vec![true, false, false]));
        // With no PowerShell 7 the first of the two of Windows is that shell.
        let two = found_in(None, None, None, vars(&environment));
        assert_eq!(names(&two), ["Windows PowerShell", "Command Prompt"]);
        assert!(two[0].default && !two[1].default);
        // The `SHELL` that Git Bash or MSYS set names the shell of a new pane over all of these, and its row stands first.
        let named = found_in(Some(pwsh), None, Some(OsString::from(text(&cmd))), vars(&environment));
        assert_eq!(names(&named), ["Command Prompt", "PowerShell", "Windows PowerShell"]);
        assert!(named[0].default && named[1..].iter().all(|shell| !shell.default));
        // A file that was taken away is not offered: the disk is asked each time.
        std::fs::remove_file(&cmd).unwrap();
        assert_eq!(names(&found_in(None, None, None, vars(&environment))), ["Windows PowerShell"]);
    }

    /// The list is made on the thread that draws the window (the palette, the menu of the plus) and it walks no folder of the PATH there: a share that is gone holds a walk for as long as it is gone. Where
    /// a program is comes from the kept answer of the folders (`agents::kept_find`), which the thread reads from memory and is told nothing of while the folders hold their question.
    #[test]
    fn the_list_of_shells_reads_where_its_programs_are_from_memory_and_walks_no_folder_of_the_path_on_its_own_thread() {
        use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
        use crate::testkit::programs_first::asked_by_this_thread;
        // The folders of the PATH hold their question for seconds, as a share that is gone does.
        let _dead = DeadFolder::in_path();
        let before = asked_by_this_thread();
        let began = std::time::Instant::now();
        for _ in 0..20 {
            for name in ["pwsh", "git", "wsl.exe"] {
                let _ = kept_program(name);
            }
        }
        let took = began.elapsed();
        assert!(took < crate::testkit::slack_below(std::time::Duration::from_secs(2), HELD_FOR), "sixty looks waited {took:?} for folders that hold their question for {HELD_FOR:?}");
        assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread that makes the list");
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
        // Mended to the new fact: the shell that a new pane starts with stands first and is marked (`with_default_first`); the others keep the order of the four, each once.
        assert!(shells.iter().skip(1).all(|shell| !shell.default), "only the first can be the default: {shells:?}");
        let at: Vec<usize> = shells
            .iter()
            .filter(|shell| !shell.default)
            .map(|shell| order.iter().position(|name| *name == shell.name).expect("one of the four"))
            .collect();
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "in the order of the four, each once: {shells:?}");
        // A Windows has two of them, always; any other system has none.
        if cfg!(windows) {
            assert!(names(&shells).contains(&"Command Prompt"), "{shells:?}");
        } else {
            assert!(shells.is_empty(), "{shells:?}");
        }
    }
}
