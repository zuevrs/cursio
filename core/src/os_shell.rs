//! The shell: which one a line is given to, what it is asked with, and how an agent's hook is worded for it.
//!
//! On a Mac and on Linux each of these has one answer, and the callers used to spell it out where they stood: the person's `$SHELL` (else
//! the one in the password file), run as `-l -i -c` so that it reads what a terminal's shell reads, or `/bin/sh -c` for a line that needs no
//! profile. A Windows has three shells (PowerShell 7, which is `pwsh`; Windows PowerShell; `cmd`), no login mode, and a PATH that comes from
//! the registry and not from a profile, so what is asked here is told per shell. Every answer that a Unix gave before is what it gives now.

use std::path::{Path, PathBuf};

// What a person calls the program that a pane runs, and the title that a console gives it before it has said one: only Windows has that title.
#[cfg(any(windows, any(test, test_support)))]
pub mod profile;
// The shells that a PC has, to open a new tab in (b2507): the rows `New Tab: SHELL` of the palette and the lines of the `+` menu. The window is the only caller.
pub mod list;
// The distributions of WSL, as more rows of that list (`New Tab: WSL (Ubuntu)`), and the marks that a tab opened in one says.
pub mod wsl;

/// How the line of a shell is written and handed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// sh, bash, zsh, fish, dash, ksh, and a Git Bash on Windows: `-c LINE`.
    Posix,
    /// PowerShell 7 (`pwsh`) and Windows PowerShell (`powershell`): `-Command LINE`.
    PowerShell,
    /// `cmd`: `/C LINE`.
    Cmd,
}

/// The name of the program that `shell` is: the last piece of a path written with `/` or with `\` (a Windows path is read the same on
/// every machine, so that a table of them can be tried anywhere), in lower case and without `.exe`.
fn program_name(shell: &str) -> String {
    let last = shell.rsplit(['/', '\\']).next().unwrap_or(shell).to_ascii_lowercase();
    last.strip_suffix(".exe").unwrap_or(&last).to_string()
}

pub fn dialect_of(shell: &Path) -> Dialect {
    match program_name(&shell.to_string_lossy()).as_str() {
        "pwsh" | "powershell" => Dialect::PowerShell,
        "cmd" => Dialect::Cmd,
        _ => Dialect::Posix,
    }
}

/// The shell a person gets in a pane when nothing else is said. On a Unix it is `$SHELL`, else the one in the password file, else zsh on
/// a Mac and sh elsewhere, each of the first two only where a program is there to start (`first_shell_there`); `pty::user_shell` asks this, so that
/// a pane, the server's lines and the start of a warm adapter (`acp::warm::login_command`) all name the same one; on Windows the first of PowerShell 7
/// (where the PATH has `pwsh`, as the window last heard of it: no folder is walked here, `default_shell_within`), Windows PowerShell and `cmd`.
pub fn default_shell() -> PathBuf {
    #[cfg(unix)]
    {
        let in_the_password_file = || {
            // SAFETY: getpwuid returns a pointer into static storage, or null.
            unsafe {
                let entry = libc::getpwuid(libc::getuid());
                if entry.is_null() || (*entry).pw_shell.is_null() {
                    return None;
                }
                std::ffi::CStr::from_ptr((*entry).pw_shell).to_str().ok().map(PathBuf::from)
            }
        };
        first_shell_there(std::env::var_os("SHELL"), in_the_password_file, can_be_started)
    }
    #[cfg(windows)]
    {
        let powershell = system_dir().join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        default_shell_within(crate::os_exec::dirs_within(), powershell, cmd_program())
    }
}

/// `default_shell` of a Windows, where `powershell` is the file of Windows PowerShell and `cmd` is the last of the three. The engine, the server and the window ask it (the window types a line into a pane in the
/// spelling of its shell, `pty::user_shell`), and a plain walk of the folders of the PATH (`agents::find` over `agents::search_dirs`) is held for half a minute by a folder on a share that is gone. Where PowerShell 7
/// is comes from the kept answer of the folders (`agents::kept_find`), read from memory; a program that nobody has asked about is asked for now, with the folders asked together, and waited for `within` at the most,
/// once (`agents::kept_programs::kept_find_or_first_within`). Folders that have not answered by then leave PowerShell 7 not known, which is not "not installed": Windows PowerShell, which is a file of the system folder,
/// stands in until they have (a pane that starts then runs PowerShell all the same, in its other edition).
#[cfg(any(windows, any(test, test_support)))]
fn default_shell_within(within: std::time::Duration, powershell: PathBuf, cmd: PathBuf) -> PathBuf {
    let pwsh = match crate::agents::kept_programs::kept_find_or_first_within("pwsh", within) {
        crate::agents::Seen::At(path) => Some(path),
        crate::agents::Seen::Missing | crate::agents::Seen::NotKnownYet => None,
    };
    choose_shell(pwsh, powershell.is_file().then_some(powershell), cmd)
}

/// The shell of a Unix: what `$SHELL` says, else what the password file says, each only where `there` finds a program to start, else zsh on a Mac and sh elsewhere. A `$SHELL` that
/// names a shell that was taken away (a Homebrew one that was uninstalled while the person's account still names it) gave every pane that dies at once with `No such file or directory`.
#[cfg(any(unix, any(test, test_support)))]
fn first_shell_there(environment: Option<std::ffi::OsString>, password_file: impl FnOnce() -> Option<PathBuf>, there: impl Fn(&Path) -> bool) -> PathBuf {
    environment
        .filter(|shell| !shell.is_empty())
        .map(PathBuf::from)
        .filter(|shell| there(shell))
        .or_else(|| password_file().filter(|shell| !shell.as_os_str().is_empty() && there(shell)))
        .unwrap_or_else(|| PathBuf::from(if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" }))
}

/// Whether a shell can be started: a name with no folder in it (`zsh`) is looked for on the PATH by whoever starts it, as it always was, and a path is a file that something may run. The file is
/// asked about for a moment at the most (`os_exec::asked_of_dirs`, one question out at a time): this is asked by the window (the shell's name, for a line that is typed) as well as by the thread that
/// starts a pane, and a shell on a share that is gone holds a plain look for half a minute. A shell that has not answered is the person's own word and is started as it says, as it was before there was a check.
#[cfg(unix)]
fn can_be_started(shell: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    can_be_started_by(shell, crate::os_exec::dirs_within(), |shell| {
        std::fs::metadata(shell).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    })
}

/// `can_be_started` where `runs` is the look at the file, and `within` how long it is waited for.
#[cfg(unix)]
fn can_be_started_by(shell: &Path, within: std::time::Duration, runs: impl Fn(&Path) -> bool + Send + Sync + 'static) -> bool {
    if shell.components().count() < 2 {
        return true;
    }
    crate::os_exec::asked_of_dirs(&[shell.to_path_buf()], within, runs).into_iter().next().flatten().unwrap_or(true)
}

/// The system folder of this Windows (`C:\Windows\System32`), where `SystemRoot` says it is.
#[cfg(windows)]
fn system_dir() -> PathBuf {
    system_dir_in(&|name| std::env::var_os(name))
}

/// `system_dir` for the environment that `var` says, so that the list of the shells of a PC (`list::installed`) can be tried against a table of its own.
#[cfg(any(windows, any(test, test_support)))]
fn system_dir_in(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    var("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32")
}

/// `cmd.exe` of this Windows: the one `ComSpec` names where it names a file by its whole path, else the one in the system folder. It is the
/// program that makes a junction (`os_fs::link_folder`), and the last of the shells a pane falls back to.
#[cfg(windows)]
pub fn cmd_program() -> PathBuf {
    cmd_program_in(&|name| std::env::var_os(name))
}

/// `cmd_program` for the environment that `var` says.
#[cfg(any(windows, any(test, test_support)))]
fn cmd_program_in(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    var("ComSpec").map(PathBuf::from).filter(|spec| spec.is_absolute()).unwrap_or_else(|| system_dir_in(var).join("cmd.exe"))
}

/// The first of the three that is there, in the order of what a person on Windows wants to find: the new PowerShell, the one every
/// install has, and `cmd`, which is always there and is the one nobody wants.
#[cfg(any(windows, any(test, test_support)))]
fn choose_shell(pwsh: Option<PathBuf>, powershell: Option<PathBuf>, cmd: PathBuf) -> PathBuf {
    pwsh.or(powershell).unwrap_or(cmd)
}

/// The shell of a pane on Windows: the one a person has set in `SHELL` (Git Bash and MSYS set it; one that says nothing is none, and one that names a file that is not
/// there is none as well: `pty::shell_set` leaves it out, `shell_is_there`), else `found`,
/// which is asked only then: the first of PowerShell 7, Windows PowerShell and `cmd` that is there (`default_shell`).
#[cfg(any(windows, any(test, test_support)))]
pub fn pane_shell(configured: Option<std::ffi::OsString>, found: impl FnOnce() -> PathBuf) -> PathBuf {
    match configured.filter(|shell| !shell.is_empty()) {
        Some(shell) => PathBuf::from(shell),
        None => found(),
    }
}

/// Whether the shell that `SHELL` names is a program that can be started, where `there` says which of the files that it is asked about are files (and none when the disk did not answer in a blink). A name with no
/// folder in it (`bash`) is looked for on the PATH by whoever starts it; a path is a file, with the `.exe` that a start adds where the path has no extension (an MSYS shell writes `C:\Program Files\Git\usr\bin\bash`).
/// A path that is no file (a Git for Windows that was taken away while `SHELL` still names its bash, `/usr/bin/bash`, which no program of Windows can open) is not a shell, as a `$SHELL` of a Unix that names nothing
/// that can be started is none (`first_shell_there`): a pane that is given it dies at once with `cannot start`. A disk that did not answer is the person's own word, as it was before there was a look.
#[cfg(any(windows, any(test, test_support)))]
pub fn shell_is_there_by(shell: &Path, there: impl FnOnce(&[PathBuf]) -> Option<Vec<bool>>) -> bool {
    if shell.components().count() < 2 {
        return true;
    }
    let mut files = vec![shell.to_path_buf()];
    if shell.extension().is_none() {
        files.push(shell.with_extension("exe"));
    }
    there(&files).is_none_or(|found| found.contains(&true))
}

/// `shell_is_there_by` for the disk, asked for a blink at the most (`stuck_disk::among`): the shell of a pane is asked by the thread that draws the window as well as by the one that starts a pane.
#[cfg(windows)]
pub fn shell_is_there(shell: &Path) -> bool {
    shell_is_there_by(shell, |files| crate::stuck_disk::among("pane_shell", files, |file| file.is_file()))
}

/// What a shell of a pane is started with so that its prompts say where they begin and where they end, and which folder the shell is in: the
/// marks of Cursio (`OSC 133 ; A` and `B`, with `C` and `D` where the shell can say them, each with `cursio` in it, and `OSC 9 ; 9 ; folder`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptMarks {
    /// What the shell is given to start with.
    pub args: Vec<String>,
    /// What its environment has besides the person's.
    pub env: Vec<(String, String)>,
}

/// The marks for a shell of Windows, which has no startup file of ours to read (nothing is written to a profile, a file or the registry, and the
/// person's own `prompt` and `PROMPT` stay in use, inside ours). Windows PowerShell and PowerShell 7 are given a script to run after their profile
/// (`-NoExit -Command`), `cmd` a `PROMPT`, which is its only hook: it can say no start or end of a command. `prompt` is the `PROMPT` the person has,
/// if one is set. None for any other shell, which says its own marks or none.
pub fn prompt_marks(shell: &str, prompt: Option<&str>) -> Option<PromptMarks> {
    match program_name(shell).as_str() {
        "pwsh" | "powershell" => Some(PromptMarks {
            args: ["-NoLogo", "-NoExit", "-Command", POWERSHELL_MARKS].map(String::from).to_vec(),
            env: Vec::new(),
        }),
        "cmd" => Some(PromptMarks { args: Vec::new(), env: vec![("PROMPT".to_string(), cmd_prompt(prompt))] }),
        _ => None,
    }
}

/// The variable that says where the scripts of Cursio's are, as the start of a bash on a Mac gives it (`shellint::plan`).
const INTEGRATION_DIR: &str = "CURSIO_SHELL_INTEGRATION_DIR";

/// A shell of Windows that is not PowerShell and not `cmd` and has marks all the same, since it reads the script that a bash on a Mac reads
/// (`assets/shell/bash/cursio.bash`, written by `shellint` to a folder of Cursio's own: nothing is put into a file of the person's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnixShell {
    /// The bash of Git for Windows, or of an MSYS: a `bash.exe` that a path names.
    GitBash,
    /// The shell of a WSL distribution, which `wsl.exe` starts.
    Wsl,
}

/// Which of the two `shell` is, if it is either. `wsl.exe` is known by its name. `bash.exe` only by a path that is a whole place and is not in a folder of
/// Windows itself: the `bash.exe` in `System32` is the launcher of WSL (it starts a Linux and not this bash), and a `bash` with no folder to it may be that one
/// or any other, so neither is told for Git Bash, and both are started as they always were.
pub fn unix_shell(shell: &str) -> Option<UnixShell> {
    match program_name(shell).as_str() {
        "wsl" => Some(UnixShell::Wsl),
        "bash" if crate::marks::is_a_whole_place(shell) && !in_a_folder_of_windows(shell) => Some(UnixShell::GitBash),
        _ => None,
    }
}

/// Whether a path is in a folder where Windows keeps its own programs, among them the `bash.exe` of WSL: `System32`, `Sysnative` (what a 32-bit program
/// sees of it on a 64-bit Windows) and `SysWOW64`.
fn in_a_folder_of_windows(path: &str) -> bool {
    let path = path.replace('/', "\\").to_ascii_lowercase();
    ["\\windows\\system32\\", "\\windows\\sysnative\\", "\\windows\\syswow64\\"].iter().any(|folder| path.contains(folder))
}

/// What `sh` is given to start the shell of a WSL distribution (`wsl.exe -e sh -c START`: `-e` runs the program with no shell of the distribution asked first, and
/// the script is the one word after `-c`). It does what `wsl.exe` alone does, which is to start the shell of the person's account as a login shell (`$SHELL`, and
/// where a program started with `-e` has none, the shell that `/etc/passwd` gives the account, and failing that `sh`),
/// and for bash it does what the start on a Mac does: bash is started with the script of ours as its `--rcfile`, which reads what a login shell would have
/// read (`CURSIO_BASH_LOGIN`) and then says the marks; where that script cannot be read (the variable did not come across, a drive that is not mounted) bash is
/// started as it would have been. zsh and fish are started as login shells and have no marks there yet; any other shell is started as it is, since not every one
/// takes `-l`. The folder of the scripts is `$CURSIO_SHELL_INTEGRATION_DIR`, which WSL made a WSL path of (`carried_by_wslenv`). Nothing in the line needs a quote, so none is
/// there, and no `\`, no `%` and no new line: `IFS=` and `set -f` keep a space in a path from cutting it and a `*` from being read.
pub const WSL_START: &str = concat!(
    "IFS=;set -f;d=$CURSIO_SHELL_INTEGRATION_DIR;s=${SHELL:-$(getent passwd $(id -u)|cut -d: -f7)};s=${s:-/bin/sh};",
    "case $s in ",
    "*/bash)if [ -r $d/bash/cursio.bash ];then CURSIO_BASH_LOGIN=1;export CURSIO_BASH_LOGIN;exec $s --rcfile $d/bash/cursio.bash -i;fi;exec $s -l;;",
    "*/zsh|*/fish)exec $s -l;;",
    "esac;exec $s"
);

/// What a Git Bash or a WSL shell is started with so that its prompts say the marks of Cursio (the same OSC 133 and OSC 7 that a bash on a Mac says): `shell` is
/// the program of the pane, `dir` the folder that the scripts of Cursio's are in, as Windows writes it, and `wslenv` what `WSLENV` is now. None for any other shell.
///
/// Git Bash is started as it always was, with the one script of ours in the place of the person's `.bashrc` (`--rcfile`; `-i` so that bash reads it): the script reads
/// `/etc/bash.bashrc` and `~/.bashrc` first, as an interactive bash that is not a login shell does, and edits no file. The path is written with `/`, which MSYS and Windows read alike.
///
/// A shell of WSL is given the folder in a variable that is named in `WSLENV` with the flag `/p`: WSL turns the value into a path of the distribution itself, as `wslpath -u`
/// does (`C:\Users\me\x` into `/mnt/c/Users/me/x`, with the mount point that the distribution has), when it starts the program, so nothing here has to know where the drives are
/// mounted, and nothing has to run `wsl.exe` to ask.
pub fn unix_marks(shell: &str, dir: &str, wslenv: Option<&str>) -> Option<PromptMarks> {
    let kind = unix_shell(shell)?;
    let dir = dir.trim_end_matches(['\\', '/']);
    Some(match kind {
        UnixShell::GitBash => {
            let at = dir.replace('\\', "/");
            PromptMarks {
                args: vec!["--rcfile".to_string(), format!("{at}/bash/cursio.bash"), "-i".to_string()],
                env: vec![(INTEGRATION_DIR.to_string(), format!("{at}/"))],
            }
        }
        UnixShell::Wsl => PromptMarks {
            args: ["-e", "sh", "-c", WSL_START].map(String::from).to_vec(),
            env: vec![(INTEGRATION_DIR.to_string(), dir.to_string()), ("WSLENV".to_string(), carried_by_wslenv(wslenv))],
        },
    })
}

/// `WSLENV` (the names, separated by `:`, of the variables that are handed to a program of the distribution, each with the flags that say how: `/p` turns a path of
/// Windows into one of the distribution) with the folder of the scripts in it, and what the person has in it kept. A name that is there already is put once, with our flag.
fn carried_by_wslenv(current: Option<&str>) -> String {
    let ours = format!("{INTEGRATION_DIR}/p");
    let mut names: Vec<&str> = current
        .unwrap_or_default()
        .split(WSLENV_SEPARATOR)
        .filter(|name| !name.is_empty() && name.split('/').next() != Some(INTEGRATION_DIR))
        .collect();
    names.push(&ours);
    names.join(WSLENV_SEPARATOR)
}

/// What stands between two names in `WSLENV`: a colon, on Windows too, since it is a list of names for the distribution and no list of places (`PATH`, which has `;` there).
const WSLENV_SEPARATOR: &str = ":";

/// What PowerShell runs after its profile has, so that the `prompt` it ends up with (the person's, where the profile made one) says the marks: the
/// start of a prompt (`OSC 133 ; A`), the folder (`OSC 9 ; 9`), the end of the prompt (`B`), and, before the next prompt, how the last command
/// ended (`D`, which is 0 or 1: PowerShell says whether a command failed and not always how). `PSConsoleHostReadLine`, which PSReadLine gives, says
/// that a command begins (`C`) when a line that is not empty was read. It is one line of statements with no quote, no `%`, no `\` and no new line, so
/// that no command line or shell reads it in a way of its own. In a session that is not allowed to call methods (a constrained one) it makes no marks
/// and says so in one quiet line (the dim and italic that a note of a pane has), once, when the pane starts: the one place that knows the language
/// mode is the session itself, and a session that has the marks says nothing. Nothing in it is written to a file.
const POWERSHELL_MARKS: &str = concat!(
    "if ($ExecutionContext.SessionState.LanguageMode -eq 'FullLanguage') { ",
    "$global:__cursio_prompt = $function:prompt; ",
    "$global:__cursio_ran = $false; ",
    "function global:prompt { ",
    "$ok = $global:?; ",
    "$e = [string][char]27; $b = [string][char]7; ",
    "$text = & $global:__cursio_prompt; ",
    "$head = ''; ",
    "if ($global:__cursio_ran) { $head = $e + ']133;D;' + [int](-not $ok) + ';cursio' + $b; $global:__cursio_ran = $false }; ",
    "$where = $ExecutionContext.SessionState.Path.CurrentLocation; ",
    "$folder = ''; ",
    "if ($where.Provider.Name -eq 'FileSystem') { $folder = $e + ']9;9;' + $where.ProviderPath + $b }; ",
    "$head + $e + ']133;A;cursio' + $b + $folder + $text + $e + ']133;B;cursio' + $b ",
    "}; ",
    "if (Get-Module PSReadLine) { ",
    "$global:__cursio_read = $function:PSConsoleHostReadLine; ",
    "function global:PSConsoleHostReadLine { ",
    "$line = & $global:__cursio_read; ",
    "if ($line -and $line.Trim()) { $global:__cursio_ran = $true; [Console]::Out.Write([string][char]27 + ']133;C;cursio' + [string][char]7) }; ",
    "$line ",
    "} } } else { ",
    "Write-Host (([string][char]27) + '[2;3m' + 'this PowerShell cannot run Cursio''s marks (constrained language): the Thread''s command rows and the folder follow stay quiet in this pane' + ([string][char]27) + '[0m') ",
    "}"
);

/// The `PROMPT` of `cmd` with the marks round the person's own (`$P$G`, the one `cmd` shows, where they have none): `$E` is the escape, and `$E\` ends
/// a command (a `cmd` can say no BEL). One that has the marks already is what a pane in a pane inherits from the pane above, and is kept as it is.
fn cmd_prompt(person: Option<&str>) -> String {
    let theirs = person.filter(|prompt| !prompt.is_empty()).unwrap_or("$P$G");
    if theirs.to_ascii_lowercase().contains("$e]133;a;cursio") {
        return theirs.to_string();
    }
    format!("$E]133;A;cursio$E\\$E]9;9;$P$E\\{theirs}$E]133;B;cursio$E\\")
}

/// The line that the scheduler types for a program that is to end its pane with it (`PROGRAM; exit`, which a shell of a Unix reads, and a Git Bash),
/// spelt as `shell` reads it. `cmd` has no `;` between two commands (to it a `;` is a space, and the `exit` would be one more word handed to the
/// program: the pane would stay), its word for it is `&`, and its `exit` ends with the code of what ran. Windows PowerShell and PowerShell 7 end with 0
/// when `exit` is given no code, whatever the program ended with, and a run is judged by that code, so they are given the one the program left. A
/// line that does not end in `; exit` is typed as it is, in any shell.
#[cfg(any(windows, any(test, test_support)))]
pub fn with_exit_for(shell: &Path, line: &str) -> String {
    let Some(program) = line.strip_suffix("; exit") else {
        return line.to_string();
    };
    match dialect_of(shell) {
        Dialect::Cmd => format!("{program} & exit"),
        Dialect::PowerShell => format!("{program}; exit $LASTEXITCODE"),
        Dialect::Posix => line.to_string(),
    }
}

/// What PowerShell is typed right after a command, so that the shell can end with the code that says how the command went: 0 where it went well, what
/// a program left where one failed, and 1 where it failed and left no code (a name that is no program, a cmdlet that raised an error), for which
/// `$LASTEXITCODE` alone is empty or is the code of a program that ran before. It reads `$?`, so nothing may be typed between it and the command.
#[cfg(any(windows, any(test, test_support)))]
pub const POWERSHELL_CODE: &str = "$code = if ($?) { 0 } elseif ($LASTEXITCODE) { $LASTEXITCODE } else { 1 }";

/// The shell that runs a line that a file or a person wrote when nothing asks for the person's own (a status line command of an agent
/// that was there before Cursio's): `/bin/sh` on a Unix, as it was written out in place; on Windows what `default_shell` says.
pub fn plain_shell() -> PathBuf {
    #[cfg(unix)]
    {
        PathBuf::from("/bin/sh")
    }
    #[cfg(windows)]
    {
        default_shell()
    }
}

/// What a login shell is given in front of the script it is to run, so that it is started as a terminal's shell is: a login shell that
/// is also interactive (it reads the files that put a version manager on the PATH), and the word that says the next argument is the
/// script. A Windows has no login mode, so nothing there; the callers that want a login shell have `os_paths::login_shell_path`, which is
/// none on Windows, and never get this far.
pub fn login_args(shell: &Path) -> Vec<&'static str> {
    let _ = shell;
    if cfg!(windows) { Vec::new() } else { vec!["-l", "-i", "-c"] }
}

/// What a shell is given in front of a line to run it with no profile read and nothing asked of a person: `-c` for a shell of the POSIX
/// kind; for PowerShell no logo, no profile, no prompt and `-Command`; for `cmd` no AutoRun and `/C`. A line of `cmd` reads its own
/// quotes (it is not the quoting of `Command::arg`), so what hands one a line with quotes in it does so with `raw_arg`.
pub fn command_args(shell: &Path) -> Vec<&'static str> {
    match dialect_of(shell) {
        Dialect::Posix => vec!["-c"],
        Dialect::PowerShell => vec!["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"],
        Dialect::Cmd => vec!["/D", "/C"],
    }
}

/// Puts the line that a shell is to run after its words (`command_args` or `login_args`): as one argument, which `Command` quotes for the
/// shells of a Windows that read an argument the way a program does, except for `cmd`, which reads quotes by rules of its own and is given
/// the line exactly as it was written, and for a Git Bash, whose runtime reads the command line of its own way (`msys_quoted`) and takes no more than `MSYS_SCRIPT_MOST` bytes of it
/// (a longer line is in the environment of the bash, `long_line_script`).
pub fn push_line<'a>(command: &'a mut std::process::Command, shell: &Path, line: &str) -> &'a mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        if dialect_of(shell) == Dialect::Cmd {
            return command.raw_arg(line);
        }
        if matches!(unix_shell(&shell.to_string_lossy()), Some(UnixShell::GitBash)) {
            if line.len() > MSYS_SCRIPT_MOST {
                command.env(LONG_LINE_VARIABLE, line);
                return command.raw_arg(msys_quoted(&long_line_script()));
            }
            return command.raw_arg(msys_quoted(line));
        }
    }
    let _ = shell;
    command.arg(line)
}

/// The most of a script that the runtime of a Git Bash is given by `-c` and keeps: a longer one is cut at 8,186 bytes, and what stands after that is not run, with no word said (a line of 12,000 bytes ran as its first 8,186; measured
/// with Git for Windows 2.56, and the same whatever the length of the path of the program is). The line of a command that an agent asks to have run can be as long as the file it writes with a here-document.
#[cfg(any(windows, any(test, test_support)))]
const MSYS_SCRIPT_MOST: usize = 8_000;

/// The variable that holds a line that is longer than `MSYS_SCRIPT_MOST` for the bash that runs it (`long_line_script`): an environment has room for 32,767 characters of one value.
#[cfg(any(windows, any(test, test_support)))]
const LONG_LINE_VARIABLE: &str = "CURSIO_SHELL_LINE";

/// The short script that runs the line that is in `LONG_LINE_VARIABLE`: the bash takes the line into a variable of its own, and the variable of the environment is gone before the line is run, so that no program that the line starts
/// is given it again.
#[cfg(any(windows, any(test, test_support)))]
fn long_line_script() -> String {
    format!("__cursio_line=\"${LONG_LINE_VARIABLE}\"; unset {LONG_LINE_VARIABLE}; eval \"$__cursio_line\"")
}

/// `line` as one word of the command line of a program of MSYS, which a Git Bash is: in `"`, and with a `\` in front of each `\` and each `"` of it. That runtime reads the command line of its own way, halving each run of
/// backslashes wherever it stands, where `Command::arg` writes a `\` of its own only in front of a `"` (the rules of the C runtime): `echo 'a\\b'` was run as `echo 'a\b'`. This spelling was run through a real Git Bash
/// with every printable character in fourteen forms and came out as it went in each time (`git_bash_line_tests`).
#[cfg(any(windows, any(test, test_support)))]
fn msys_quoted(line: &str) -> String {
    let mut word = String::with_capacity(line.len() + 2);
    word.push('"');
    for ch in line.chars() {
        if matches!(ch, '\\' | '"') {
            word.push('\\');
        }
        word.push(ch);
    }
    word.push('"');
    word
}

/// What a login shell is given to run `program` with `args` as one command, in which no word is quoted by us and none is read by the
/// shell as more than the one word it is: the arguments of `login_args`, the script `exec "$0" "$@"`, and then the words. A Windows
/// has no login shell to hand them to and PowerShell and `cmd` read their own quotes, so there it is the words alone, an argument
/// vector for `Command`, and the program is run by the system and not by a shell.
pub fn command_line(shell: &Path, program: &str, args: &[String]) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    if cfg!(not(windows)) {
        words.extend(login_args(shell).iter().map(|word| (*word).to_string()));
        words.push("exec \"$0\" \"$@\"".to_string());
    }
    words.push(program.to_string());
    words.extend(args.iter().cloned());
    words
}

/// How the line of a hook (`hook_line`) names the program that runs it: the variable `CURSIO_BIN`, as PowerShell reads it. What tells a process that
/// runs that line from one that does not looks for these words, so they are said once.
pub const HOOK_BIN: &str = "[Environment]::GetEnvironmentVariable('CURSIO_BIN')";

/// Whether the agent of the card `agent` wants an object on standard output from whoever runs its hook (`HookWords::wants_object`): the card says, as it does for the line of a Unix
/// (`hooks::run_for`), and no agent is named here.
#[cfg(any(windows, any(test, test_support)))]
fn wants_object(agent: &str) -> bool {
    crate::hooks::card_named(agent).is_some_and(|spec| spec.hook_words.wants_object)
}

/// What an agent is set to run as its hook where only the environment says which program that is (`CURSIO_BIN`): one PowerShell line,
/// so that it is read the same by `cmd`, by PowerShell and by a Git Bash, which are the shells that an agent on Windows runs a hook
/// with. It has no `$` and no `%`, which each of them would read by its own rules; nothing runs where `CURSIO_BIN` is not set, and
/// Gemini CLI, which wants an object on standard output from whoever runs the command, is given one.
///
/// What it costs, and why it still starts `powershell.exe`: the line takes about 0.6 s (under `cmd`) to 0.8 s (under PowerShell) on a PC at
/// rest, of which the start of PowerShell alone is 0.3 s; the same hook as a line for `cmd` only takes 0.18 s. But the first word of the line
/// is read by whichever shell the agent has, and no spelling of `cmd` is read alike by the three: `cmd /c "..."` is quiet in `cmd` and in
/// PowerShell, and a Git Bash reads `/c` as a path and starts a `cmd` of its own that says its banner; `cmd //c` is quiet in a Git Bash and
/// is no option to `cmd` (`hook_shells_tests` runs both). A launcher by its absolute path would be read alike, but it is a file to ship and to find.
#[cfg(any(windows, any(test, test_support)))]
pub fn hook_line(agent: &str) -> String {
    let bin = HOOK_BIN;
    let otherwise = if wants_object(agent) { " else { Write-Output '{}' }" } else { "" };
    format!(r#"powershell.exe -NoProfile -NonInteractive -Command "if ({bin}) {{ & ({bin}) hook {agent} }}{otherwise}""#)
}

/// `hook_line` for an agent that may also run outside a pane (`build228` t2): where `CURSIO_BIN` is not set and a server is listening (its socket's file is
/// there, and so is this program), the program `bin` is run with the same words, which tells the server of an agent started in a terminal of the person's own
/// (Windows Terminal, the terminal of an editor). The two paths are written in the line as they are, but for a `'`, which is written twice (`in_single_quotes`: a person with
/// `C:\Users\O'Neil` has hooks outside a pane too, b2466), so each has to be one that the three shells read alike (`plain_place`); with another the line is none, and the caller writes
/// `hook_line`, which only a pane's agent has anything to say to.
#[cfg(any(windows, any(test, test_support)))]
pub fn hook_line_outside(agent: &str, bin: &str, socket: &str) -> Option<String> {
    if !plain_place(bin) || !plain_place(socket) {
        return None;
    }
    let (bin, socket) = (in_single_quotes(bin), in_single_quotes(socket));
    let pane = HOOK_BIN;
    let otherwise = if wants_object(agent) { " else { Write-Output '{}' }" } else { "" };
    Some(format!(
        r#"powershell.exe -NoProfile -NonInteractive -Command "if ({pane}) {{ & ({pane}) hook {agent} }} elseif ((Test-Path -LiteralPath '{socket}') -and (Test-Path -LiteralPath '{bin}')) {{ & '{bin}' hook {agent} }}{otherwise}""#
    ))
}

/// A place as it stands between the single quotes of PowerShell, which the line of a hook has it in: each `'` in it written twice, which PowerShell reads as the one letter. The line is
/// read before that by a `cmd`, a PowerShell or a Git Bash, and in the double quotes that the whole of it is in the `'` is a letter like another to each of them, so the doubling is
/// all that a `'` needs; the other quotes of PowerShell (the curly ones) are kept out of the place by `plain_place`.
#[cfg(any(windows, any(test, test_support)))]
fn in_single_quotes(place: &str) -> String {
    place.replace('\'', "''")
}

/// Whether a place can be written in the line of a hook as it is, but for the `'` that `in_single_quotes` doubles: a drive and `\` between the names, spaces, accents and
/// apostrophes as they come, and none of the letters that a shell reads by its own rules. In `cmd` they are `%` and `^` and `&` and the brackets of a group; in PowerShell the
/// backtick, `$`, the brackets of a wildcard and the call operator's friends, and also the curly quotes (`‘ ’ ‚ ‛` are a single quote to it and `“ ” „` a double one: a folder with a
/// curly apostrophe in its name ends the quoted place early, and the line is a parse error in all three shells that run it, since each hands it to PowerShell); in a Git Bash a `\\`
/// (which a double quote reads as one `\`), the double quote, `$`, the backtick and `!`. A place that has a letter of these in it is not written, and no part of it is quoted for each
/// shell: the line goes without it (`hook_line_outside`).
#[cfg(any(windows, any(test, test_support)))]
fn plain_place(place: &str) -> bool {
    let mut letters = place.chars();
    let (Some(drive), Some(':'), Some('\\')) = (letters.next(), letters.next(), letters.next()) else { return false };
    drive.is_ascii_alphabetic()
        && place.len() > 3
        && !place.ends_with('\\')
        && !place.contains("\\\\")
        && !place.chars().any(|letter| {
            letter.is_control()
                || matches!(letter, '"' | '`' | '$' | '%' | '&' | '^' | ';' | '|' | '<' | '>' | '(' | ')' | '!' | '[' | ']' | '/' | '*' | '?')
                || matches!(letter, '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' | '\u{201c}' | '\u{201d}' | '\u{201e}')
        })
}

/// Which of `places` the line of a hook outside a pane is not written with (`hook_line_outside`), as they were given: the ones that `plain_place` refuses, which the line does by the
/// same rule. Where one is, the hook of an agent that runs outside a pane is silent, and `cursio doctor` says so in one line (b2461).
#[cfg(any(windows, any(test, test_support)))]
pub fn hook_places_refused<'a>(places: &[&'a str]) -> Vec<&'a str> {
    places.iter().copied().filter(|place| !plain_place(place)).collect()
}

/// How many bytes at the start of `rest`, which begins with a quote, are the words in it: up to and with the closing quote, and all of it where there is none.
/// A `\` keeps the `"` after it inside a double quote.
#[cfg(any(windows, any(test, test_support)))]
fn quoted_len(rest: &str) -> usize {
    let quote = rest.as_bytes()[0];
    let mut escaped = false;
    for (at, byte) in rest.bytes().enumerate().skip(1) {
        if escaped {
            escaped = false;
        } else if byte == b'\\' && quote == b'"' {
            escaped = true;
        } else if byte == quote {
            return at + 1;
        }
    }
    rest.len()
}

/// A line typed to start Cursio's own program, as the code writes it everywhere (`"$CURSIO_BIN" acp --name ...`, and `$CURSIO_BIN` or `${CURSIO_BIN}` with or
/// without the quotes), spelt as `shell` reads it. A POSIX shell reads it as it is. Windows PowerShell reads `"$CURSIO_BIN"` as a variable of its own that
/// nobody has set, so what is left is an empty string and a word (`Unexpected token 'acp'`) and a Thread never starts; `cmd` looks for a program of that
/// name. Every pane has `CURSIO_BIN` in its environment, so for PowerShell the line calls what that says, and for `cmd` it names `%CURSIO_BIN%`. The words
/// that are in a quote are a person's and stay as they are (`'a $CURSIO_BIN'`, `"a $CURSIO_BIN"`), and `$CURSIO_BIN_DIR` is another variable. The name is
/// where a program is named, which is the one place that the code puts it.
#[cfg(any(windows, any(test, test_support)))]
pub fn with_bin_for(shell: &Path, line: &str) -> String {
    let spelt = match dialect_of(shell) {
        Dialect::Posix => return line.to_string(),
        Dialect::PowerShell => r#"& "$env:CURSIO_BIN""#,
        Dialect::Cmd => r#""%CURSIO_BIN%""#,
    };
    const NAMES: [&str; 4] = [r#""$CURSIO_BIN""#, r#""${CURSIO_BIN}""#, "${CURSIO_BIN}", "$CURSIO_BIN"];
    let mut out = String::with_capacity(line.len() + 16);
    let mut rest = line;
    'scan: while let Some(first) = rest.chars().next() {
        if first == '"' || first == '$' {
            for name in NAMES {
                let Some(after) = rest.strip_prefix(name) else {
                    continue;
                };
                if name == "$CURSIO_BIN" && after.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_') {
                    continue;
                }
                out.push_str(spelt);
                rest = after;
                continue 'scan;
            }
        }
        let taken = if first == '"' || first == '\'' { quoted_len(rest) } else { first.len_utf8() };
        out.push_str(&rest[..taken]);
        rest = &rest[taken..];
    }
    out
}

/// The line that starts an agent in a pane (`agent start`, the palette, `Open in Terminal`), typed into the shell of the pane. What npm makes of an agent
/// is a `.cmd` shim with a `.ps1` beside it, and PowerShell takes the `.ps1` first, which a computer that has not allowed scripts (its default) refuses to run
/// (`running scripts is disabled on this system`): `codex` typed there starts nothing. Its own `cmd` runs the shim, so for PowerShell a line of one plain
/// program whose file is a `.cmd` or a `.bat` (`found` says where a bare name is: `agents::find` of the folders of the search) goes through `cmd /c`, and each word of it in `'` that `cmd` would read as
/// more than the word (a prompt `a>b`) is spelt as `cmd` reads it (`spelt_for_cmd`).
/// A Git Bash runs a file by the name that it has and adds no ending to it, so where the only file of the program is a `.cmd` (the installer of Cursor Agent
/// leaves `cursor-agent.cmd` and `cursor-agent.ps1`, and nothing that a bash finds by the bare name: `bash: cursor-agent: command not found`) the line names
/// that file with its ending. npm leaves a script with no ending beside its shim, which the bare name finds, and that is left as it was. `cmd` reads a bare
/// name as it is, a program that is an `.exe` needs nothing, and a line that is more than one command, or names a way, or is a quote or a variable
/// (`"$CURSIO_BIN" acp`, spelt by `with_bin_for`) is the person's and goes as it was.
///
/// Windows PowerShell 5.1 has no `&&` (`The token '&&' is not a valid statement separator in this version`), and the line that pi's card types to mend an old
/// version is two commands of npm that `&&` joins. A line of commands that `&&` joins, typed into PowerShell, is spelt with the joiner of that shell
/// (`Typed::and_then`: the next command only when the one before went well), each command as a line of one would be.
#[cfg(any(windows, any(test, test_support)))]
pub fn through_cmd_for(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>) -> String {
    through_cmd_in(shell, line, found, |_| false)
}

/// `through_cmd_for` for a pane that starts in a folder, where `held` says whether that folder has a program that `cmd` runs for a bare name (`os_exec::program_in`). `cmd` looks in the folder
/// it is in before it looks in the PATH and PowerShell never does (`agents::shell_search_tests` watched both), and the `cmd` that PowerShell starts is in the folder of the pane: where a project
/// holds a `codex.cmd` or a `codex.exe` of its own (a cloned repository brings its files), `cmd /c codex` runs that file, and a Thread of the same agent, which starts the file that `found`
/// says, runs another. For a shim whose name the folder holds the line names the shim by its ending instead (`codex.cmd`), which PowerShell finds in the PATH only and runs by itself, with no
/// script of PowerShell in the way, whatever the folder holds. Every other line is as `through_cmd_for` has it.
#[cfg(any(windows, any(test, test_support)))]
pub fn through_cmd_in(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> String {
    let dialect = dialect_of(shell);
    let git_bash = dialect == Dialect::Posix && matches!(unix_shell(&shell.to_string_lossy()), Some(UnixShell::GitBash));
    if dialect != Dialect::PowerShell && !git_bash {
        return line.to_string();
    }
    let body = line.trim_end_matches(['\r', '\n']);
    // A line that ends its pane with its program (`PROGRAM; exit`, which the scheduler types and `with_exit_for` spells for the shell) is read for the program before that exit.
    let body = body.strip_suffix(if dialect == Dialect::PowerShell { "; exit $LASTEXITCODE" } else { "; exit" }).unwrap_or(body);
    if dialect == Dialect::PowerShell {
        let commands = commands_of(body);
        if commands.len() > 1 {
            return powershell_chain(&commands, &line[body.len()..], &found, &held).unwrap_or_else(|| line.to_string());
        }
    }
    let Some((program, file)) = batch_file(body, &found) else {
        return line.to_string();
    };
    if !git_bash {
        return shim_command(line, program, &file, held(program));
    }
    // The script that npm leaves beside its shim is what a bash runs by the bare name, and it is not asked to run the shim instead.
    if file.with_extension("").is_file() {
        return line.to_string();
    }
    let kind = file.extension().and_then(|kind| kind.to_str()).unwrap_or("cmd");
    let at = body.find(program).unwrap_or(0);
    format!("{}{program}.{kind}{}", &body[..at], &line[at + program.len()..])
}

/// The line that starts a program in a pane, as the shell of the pane needs it said: `through_cmd_for` where the program is a shim of npm, and the call operator in front of a line that
/// begins in quotes. PowerShell reads such a line as a string and then words that are no command (`"C:\Program Files\x\agent.exe" --acp`: `Unexpected token '--acp'`), and a program that
/// is named by a path with a space in it is typed so (`catalogue::shell_word_on`, or the person's own line); `&` makes it the command it was written as (`limits::spelt_for`). Every other
/// line, and every other shell, is read as it is. This is the line for a folder that holds nothing of the names that it is asked about: a pane and a setup are given `launch_line`, for the folder
/// that they start in, so only a test asks for this one.
#[cfg(any(test, test_support))]
pub fn start_line_for(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>) -> String {
    start_line_in_folder(shell, line, found, |_| false)
}

/// `start_line_for` for a pane that starts in a folder: `held` says whether the folder has a program that `cmd` runs for a bare name, and a shim of that name is then typed by its ending,
/// which no file of the folder can take the place of (`through_cmd_in`).
#[cfg(any(windows, any(test, test_support)))]
pub fn start_line_in_folder(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> String {
    crate::limits::spelt_for(shell, &through_cmd_in(shell, line, found, held))
}

/// Why a line that starts a program is not typed or run: nothing of it is, and whoever asked for it says why (`why`).
#[cfg(any(windows, any(test, test_support)))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The folder that the line is run in holds a program of the name of an agent, and none of that name is in the folders of the search: `cmd` would run the file of the folder, which nobody chose.
    NoneChosen(String),
    /// The program that was chosen is at a path that `cmd` has no spelling of: one that does not begin at a drive (or a share), or has a `%` or a `"` in it.
    NoSpelling(String),
}

#[cfg(any(windows, any(test, test_support)))]
impl Refused {
    /// What is said of the refusal, in English as the refusals of the control line are: it is a word to a caller and not a text of a window.
    pub fn why(&self) -> String {
        match self {
            Refused::NoneChosen(program) => format!(
                "{program} was not started: the folder holds a program of that name, which `cmd` runs before any other, and no program of that name is in the folders of the PATH to run in its place"
            ),
            Refused::NoSpelling(file) => format!(
                "a program was not started: the path {file} cannot be given to `cmd` as the name of a program, for it has a % or a \" in it or does not begin at a drive"
            ),
        }
    }
}

/// The line that starts a program, for the shell `shell` and the folder that the line is run in, where `held` says whether that folder has a program that a bare name stands for (`held_in`). PowerShell and a
/// Git Bash never look in their own folder for a program, and the line is as `start_line_in_folder` has it. `cmd` does, before the PATH, so a line that starts an agent by its bare name in a project that holds a
/// program of that name (a cloned repository brings its files) runs that file, and a Thread of the same agent, which starts what `found` says, runs another: the line is given the file that was chosen by its path
/// (`pinned_for_cmd`), and is refused (`Err`: nothing is typed or run, and the caller says why) where none was chosen or its path has no spelling for `cmd`. A line of the person's own, which names no agent by
/// a bare name, is as it was in every shell.
#[cfg(any(windows, any(test, test_support)))]
pub fn launch_line(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> Result<String, Refused> {
    if dialect_of(shell) == Dialect::Cmd {
        return pinned_for_cmd(line, &found, &held).map(|pinned| crate::limits::spelt_for(shell, &pinned));
    }
    Ok(start_line_in_folder(shell, line, found, held))
}

/// `launch_line` for a line that is given to the shell as the argument of its `/C` (a setup, an update, the status line of a person: `push_line`) and not typed into a pane. `cmd` takes the first quote of
/// such a line, where it begins with one, off, and the last quote of the whole line with it (`cmd /?`), so a line that was given the path of its program in quotes (`launch_line`) with a quote among its
/// words is given a pair more, which `cmd` takes off. A line that was not given a path, and every other shell's, is as `launch_line` has it.
#[cfg(any(windows, any(test, test_support)))]
pub fn launch_line_for_c(shell: &Path, line: &str, found: impl Fn(&str) -> Option<PathBuf>, held: impl Fn(&str) -> bool) -> Result<String, Refused> {
    let spelt = launch_line(shell, line, found, held)?;
    if dialect_of(shell) == Dialect::Cmd && spelt != line && spelt.trim_start().starts_with('"') {
        return Ok(format!("\"{spelt}\""));
    }
    Ok(spelt)
}

/// Whether `folder`, where a line is to be run, has a program that is started by the bare name `name` (`os_exec::program_in`: the first of the names that PATHEXT makes of it that is a file that can be run).
/// None where no folder is known: nothing is held then, and a line is as it would be for a folder that has none.
#[cfg(any(windows, any(test, test_support)))]
pub fn held_in(folder: Option<&Path>) -> impl Fn(&str) -> bool + '_ {
    move |name| folder.is_some_and(|dir| crate::os_exec::program_in(dir, name).is_some())
}

/// The folder that a program that is started with `cwd` begins in: `cwd` where it is a folder, else the folder of this process, which a pane that is given none inherits (`pty`).
#[cfg(windows)]
pub fn start_folder_of(cwd: Option<&str>) -> Option<PathBuf> {
    cwd.map(PathBuf::from).filter(|dir| dir.is_dir()).or_else(|| std::env::current_dir().ok())
}

/// A line for `cmd` with the program of each of its commands (`commands_of`) named by the path of the chosen file, where `chosen_for_cmd` says so, and everything else as it was: the words after the program, the
/// `&&` between the commands, the ` & exit` that ends a pane with its program (`with_exit_for`) and the Return. Err where any command of it is refused.
#[cfg(any(windows, any(test, test_support)))]
fn pinned_for_cmd(line: &str, found: &impl Fn(&str) -> Option<PathBuf>, held: &impl Fn(&str) -> bool) -> Result<String, Refused> {
    let body = line.trim_end_matches(['\r', '\n']);
    let ending = &line[body.len()..];
    let (body, exit) = match body.strip_suffix(" & exit") {
        Some(commands) => (commands, " & exit"),
        None => (body, ""),
    };
    let mut spelt = Vec::new();
    for command in commands_of(body) {
        spelt.push(pinned_command(command, found, held)?);
    }
    Ok(format!("{}{exit}{ending}", spelt.join(" && ")))
}

/// One command of a line for `cmd` (`pinned_for_cmd`): where it is one plain command, whose program is one that `chosen_for_cmd` names a path for, the program is that path (in `"` where it needs them), and the
/// space before it and every word after it are as they were: an empty one (`""`), a quoted one, a `&` inside quotes. Any other command (a pipe, a redirection, a list, a program named by a way, a quote or a
/// variable) is the person's own and is as it was.
#[cfg(any(windows, any(test, test_support)))]
fn pinned_command(command: &str, found: &impl Fn(&str) -> Option<PathBuf>, held: &impl Fn(&str) -> bool) -> Result<String, Refused> {
    let said = command.trim();
    let Some(program) = said.split_whitespace().next() else {
        return Ok(command.to_string());
    };
    if !crate::agents::one_simple_command(said) {
        return Ok(command.to_string());
    }
    let Some(path) = chosen_for_cmd(program, found, held)? else {
        return Ok(command.to_string());
    };
    let word = Cmd.quote(&path).ok_or_else(|| Refused::NoSpelling(path.clone()))?;
    let at = command.find(program).unwrap_or(0);
    Ok(format!("{}{word}{}", &command[..at], &command[at + program.len()..]))
}

/// The path that a line of `cmd` is to start `program` by, where it starts it by a bare name and the folder that it is run in holds a program of that name (`held`): `cmd` looks in its own folder before the PATH,
/// so a project that has a `codex.cmd` or a `codex.exe` of its own is run for the agent that was asked for. Only the name of an agent (`power::names_an_agent`) is read so: a name that is no agent's (`build`, a
/// script of the project that a person types) is theirs, and None says that it is left as it was. `Ok(Some(path))` is the file that `found` chose, as it is to be written; `Err` is a folder that holds such a
/// program where `found` chose none (what would run is a file nobody chose), and a chosen file whose path `cmd` can not be given (`rooted_for_cmd`, a `%` that `cmd` reads even in quotes, a `"`, a control character).
#[cfg(any(windows, any(test, test_support)))]
pub fn chosen_for_cmd(program: &str, found: &impl Fn(&str) -> Option<PathBuf>, held: &impl Fn(&str) -> bool) -> Result<Option<String>, Refused> {
    let bare = !program.is_empty() && program.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'));
    // The folder is asked about the name of an agent only, which is the one that is read so.
    if !bare || !crate::vendors::power::names_an_agent(program) || !held(program) {
        return Ok(None);
    }
    let Some(file) = found(program) else {
        return Err(Refused::NoneChosen(program.to_string()));
    };
    path_for_cmd(&file).map(Some)
}

/// The text of the path `file` as `cmd` is to be given it for the name of a program, or why it has none: a path that does not begin at a drive or a share (`rooted_for_cmd`), one with a `%` in it, which `cmd`
/// reads even between quotes, a `"`, a control character, and one that is no text.
#[cfg(any(windows, any(test, test_support)))]
pub fn path_for_cmd(file: &Path) -> Result<String, Refused> {
    let Some(text) = file.to_str().map(str::to_string) else {
        return Err(Refused::NoSpelling(file.display().to_string()));
    };
    if !rooted_for_cmd(&text) || text.contains(['%', '"']) || text.chars().any(|ch| ch.is_ascii_control()) {
        return Err(Refused::NoSpelling(text));
    }
    Ok(text)
}

/// Whether `text` is a path that begins at a drive (`C:\` or `C:/`) or at a share (`\\`): `cmd` reads any other as a way from the folder that it is in, which is the lookup that the path is there to stop.
#[cfg(any(windows, any(test, test_support)))]
fn rooted_for_cmd(text: &str) -> bool {
    let bytes = text.as_bytes();
    (bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/')) || text.starts_with("\\\\")
}

/// The program of a plain command and the file that its bare name stands for, when that is a `.cmd` or a `.bat` (`found` says where a bare name is). None for
/// a command that is more than one, or names a way, or is a quote or a variable, and for a program that is not found or is an `.exe`.
#[cfg(any(windows, any(test, test_support)))]
pub fn batch_file<'a>(command: &'a str, found: &impl Fn(&str) -> Option<PathBuf>) -> Option<(&'a str, PathBuf)> {
    let program = command.split_whitespace().next()?;
    // A bare name: letters, digits, dashes and underscores. A folder, a quote, a variable, an extension or the call operator is the person's own way of naming a program.
    let bare = program.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'));
    if !bare || !crate::agents::one_simple_command(command) {
        return None;
    }
    let is_batch = |path: &PathBuf| path.extension().and_then(|kind| kind.to_str()).is_some_and(|kind| kind.eq_ignore_ascii_case("cmd") || kind.eq_ignore_ascii_case("bat"));
    found(program).filter(is_batch).map(|file| (program, file))
}

/// The commands of a line as `&&` joins them: where it stands alone between two spaces and is not in a quote. A line that has none is one command.
#[cfg(any(windows, any(test, test_support)))]
fn commands_of(body: &str) -> Vec<&str> {
    let mut commands = Vec::new();
    let (mut from, mut at) = (0, 0);
    while at < body.len() {
        let rest = &body[at..];
        if rest.starts_with(['"', '\'']) {
            at += quoted_len(rest);
        } else if rest.starts_with(" && ") {
            commands.push(&body[from..at]);
            at += " && ".len();
            from = at;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    commands.push(&body[from..]);
    commands
}

/// A line of `commands` that `&&` joined, as PowerShell is typed it: each command through `cmd /c` where it is a shim (as a line of one is), and the next inside the
/// braces of the one before it, so that it runs only when that one ran and went well. None when a command is empty or is not a plain one (a list, a pipe, a
/// redirection, a group): the line is then the person's and goes as it was. `ending` is what the line ended with (its Return). `held` is asked as `through_cmd_in` asks it.
#[cfg(any(windows, any(test, test_support)))]
fn powershell_chain(commands: &[&str], ending: &str, found: &impl Fn(&str) -> Option<PathBuf>, held: &impl Fn(&str) -> bool) -> Option<String> {
    let mut spelt = Vec::with_capacity(commands.len());
    for command in commands {
        let command = command.trim();
        if command.is_empty() || !crate::agents::one_simple_command(command) {
            return None;
        }
        spelt.push(match batch_file(command, found) {
            Some((program, file)) => shim_command(command, program, &file, held(program)),
            None => command.to_string(),
        });
    }
    let last = spelt.pop()?;
    let joined = spelt.iter().rev().fold(last, |after, command| PowerShell.and_then(command, &after));
    Some(format!("{joined}{ending}"))
}

/// A command whose program is a shim of npm (`file`, which `batch_file` found for `program`), as PowerShell is typed it: through `cmd /c` with its words spelt for `cmd` (`spelt_for_cmd`),
/// or, where `held` says that the folder that the pane starts in has a program of that name (`through_cmd_in`), named by the ending of the shim, which PowerShell finds in the PATH only.
#[cfg(any(windows, any(test, test_support)))]
fn shim_command(command: &str, program: &str, file: &Path, held: bool) -> String {
    let spelt = spelt_for_cmd(command);
    if held && let Some(named) = named_by_its_ending(&spelt, program, file) {
        return named;
    }
    format!("cmd /c {spelt}")
}

/// `line`, whose first word is `program`, with that word given the ending of the file that it stands for (`codex 'a'` and `codex.cmd` make `codex.cmd 'a'`), as `file` has the ending, in the
/// case that the disk has it. None where the line does not hold the word.
#[cfg(any(windows, any(test, test_support)))]
fn named_by_its_ending(line: &str, program: &str, file: &Path) -> Option<String> {
    let at = line.find(program)?;
    let kind = file.extension().and_then(|kind| kind.to_str()).unwrap_or("cmd");
    Some(format!("{}{program}.{kind}{}", &line[..at], &line[at + program.len()..]))
}

/// Whether `ch` is a single quote to PowerShell: `'` and the typographic ones (`PowerShell::single_quoted`).
#[cfg(any(windows, any(test, test_support)))]
fn is_single_quote(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}')
}

/// The text of the word in single quotes that `rest` begins with, as PowerShell reads it (a quote that is followed by another is that quote, once), and the bytes that the word takes up to and with its closing quote.
/// None where `rest` does not begin with such a word, or it has no end.
#[cfg(any(windows, any(test, test_support)))]
fn single_quoted_word(rest: &str) -> Option<(String, usize)> {
    let mut chars = rest.char_indices();
    if !is_single_quote(chars.next()?.1) {
        return None;
    }
    let mut text = String::new();
    while let Some((at, ch)) = chars.next() {
        if !is_single_quote(ch) {
            text.push(ch);
            continue;
        }
        let end = at + ch.len_utf8();
        match rest[end..].chars().next() {
            Some(next) if is_single_quote(next) => {
                chars.next();
                text.push(next);
            }
            _ => return Some((text, end)),
        }
    }
    None
}

/// `text` as `cmd` has to be given it for the program that `cmd /c` runs to get exactly that one word, where `cmd` would read more than the word: what Windows PowerShell and PowerShell 7 write into the command line of `cmd` is the
/// word as it is, put in `"` only when it has a space in it, with a `"` of its own unmarked, and `cmd` reads `&`, `|`, `<`, `>`, `^` and a bracket outside a quote as its own, a `"` as the end of a quote, and `%NAME%` even
/// between quotes (a prompt `a>b` made a file `b` of the folder and the program was given `a`). So a word that has a `"` or a `%`, one with none of them and no space that has one of the others, and one with a space that ends in
/// `\` (which the program reads as the escape of the quote after it) is put in `"` the way that Rust spells an argument for a batch file: `"` is written `""`, each `\` before a `"` or the end twice, and each `%` as `%%cd:~,%`, which `cmd`
/// reads as that `%` and no start of a name. Every other word is as it was. None for a word with a control character, which has no spelling.
#[cfg(any(windows, any(test, test_support)))]
fn cmd_word(text: &str) -> Option<String> {
    if text.chars().any(char::is_control) {
        return None;
    }
    let spaced = text.contains(char::is_whitespace);
    let reads_more = text.contains(['"', '%']) || (spaced && text.ends_with('\\')) || (!spaced && text.contains(['&', '|', '<', '>', '^', '(', ')']));
    if !reads_more {
        return Some(text.to_string());
    }
    let mut word = String::with_capacity(text.len() + 2);
    word.push('"');
    let mut backslashes = 0;
    for ch in text.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
                word.push(ch);
                continue;
            }
            '"' => {
                word.push_str(&"\\".repeat(backslashes));
                word.push_str("\"\"");
            }
            '%' => word.push_str("%%cd:~,%"),
            _ => word.push(ch),
        }
        backslashes = 0;
    }
    word.push_str(&"\\".repeat(backslashes));
    word.push('"');
    Some(word)
}

/// A line of PowerShell that `cmd /c` is put in front of, with each word in single quotes that `cmd` would read as more than that word written as `cmd_word` has it (a word in `'` is what a prompt is typed as, and PowerShell hands
/// `cmd` the text of it, and not the word). A word in `"`, a bare word and the rest of the line are as they were.
#[cfg(any(windows, any(test, test_support)))]
fn spelt_for_cmd(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        if let Some((text, taken)) = single_quoted_word(rest) {
            let spelt = cmd_word(&text).filter(|spelt| *spelt != text).and_then(|spelt| PowerShell::single_quoted(&spelt));
            out.push_str(spelt.as_deref().unwrap_or(&rest[..taken]));
            rest = &rest[taken..];
            continue;
        }
        let taken = if first == '"' { quoted_len(rest) } else { first.len_utf8() };
        out.push_str(&rest[..taken]);
        rest = &rest[taken..];
    }
    out
}

/// How a line that is typed into a shell is spelt: a name quoted so that the shell reads it as one word, a folder entered, and two commands
/// run one after the other, the second only when the first went well. Each shell reads these in its own way and what one reads right another
/// reads wrong: `&&` is no word of Windows PowerShell 5.1 (it joins with `;` and asks `$?`), `cmd` takes no single quote, and PowerShell reads
/// `[old]` in the name of a folder as a wildcard unless the folder is given as a literal path. They are told here, once, and a place that types
/// a line asks for the spelling of the shell it types into. The trait and `PowerShell` are in every build, and not only in the window's: the
/// scripts that a window sends to a Windows computer (`remote_windows`) are PowerShell, in the headless program too.
pub trait Typed {
    /// `text` as one word of a line. None when it holds a control character (a byte below 0x20, or 0x7f): no quotes make that safe for every
    /// shell, for the line editor of a shell sees such a byte as a key (a line break sends the line, Ctrl-C or Esc cuts it) whatever is round
    /// it. Whoever was to type the text types nothing, and says why.
    fn quote(&self, text: &str) -> Option<String>;
    /// The line that goes into a folder that is already quoted.
    fn enter(&self, folder: &str) -> String;
    /// The line that runs `first`, and `second` only when `first` went well.
    fn and_then(&self, first: &str, second: &str) -> String;
    /// The line that runs `command` with the variable `name` set to `value`. A POSIX shell sets it for that one program (`env`); PowerShell and
    /// `cmd` have no `env`, so they set it first, and it stays set in that shell. None where `value` has no spelling (see `quote`).
    fn with_variable(&self, name: &str, value: &str, command: &str) -> Option<String>;
}

/// sh, bash, zsh and the shells that read as they do, fish among them: a word in `'` with a `'` inside it written as `'\''`, and a plain path as it is.
pub struct Posix;

/// `text` as one word in `'`, spelt so that every shell of the POSIX family and fish read it as exactly this text. In `'` a POSIX shell reads each character as itself, but fish reads `\\` as one
/// backslash and `\'` as a quote, so `'a\\b'` is `a\b` to fish and `a\\b` to the others, and `'a\'` is a word with no end to fish (it waits for more on a line that was typed). A backslash that
/// stands before a backslash, a quote or the end of the word is therefore written outside the quotes as `'\\'`, which both read as one backslash; every other backslash stays where it is, so that
/// the path of a folder in a Git Bash reads as it always did.
fn single_quoted(text: &str) -> String {
    let mut word = String::with_capacity(text.len() + 2);
    word.push('\'');
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => word.push_str("'\\''"),
            '\\' if matches!(chars.peek(), None | Some('\\' | '\'')) => word.push_str("'\\\\'"),
            _ => word.push(ch),
        }
    }
    word.push('\'');
    word
}

impl Typed for Posix {
    fn quote(&self, text: &str) -> Option<String> {
        if text.chars().any(|ch| ch.is_ascii_control()) {
            return None;
        }
        // A word that begins with `=` is not plain: zsh reads `=ls` as the path of the command `ls`.
        let plain = !text.is_empty()
            && !text.starts_with('=')
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | '+' | ',' | ':' | '@' | '%' | '='));
        Some(if plain { text.to_string() } else { single_quoted(text) })
    }

    fn enter(&self, folder: &str) -> String {
        format!("cd {folder}")
    }

    fn and_then(&self, first: &str, second: &str) -> String {
        format!("{first} && {second}")
    }

    fn with_variable(&self, name: &str, value: &str, command: &str) -> Option<String> {
        Some(format!("env {name}={} {command}", self.quote(value)?))
    }
}

/// PowerShell 7 and Windows PowerShell: a word in `'` with a `'` inside it written twice, and so is each of the typographic single quotes, which
/// PowerShell reads as a `'` (a name with an apostrophe from a word processor ends the word early otherwise). A name that begins with `-` is
/// quoted as well, or it is read as the name of an option.
pub struct PowerShell;

impl PowerShell {
    /// `text` in `'`, each quote inside it written twice: the one spelling that PowerShell reads as a string wherever it stands. `quote` leaves a plain word
    /// bare, which is a word in a command's arguments, but where a value is expected (`$env:NAME=`) a bare word is the name of a command and is run.
    pub fn single_quoted(text: &str) -> Option<String> {
        if text.chars().any(|ch| ch.is_ascii_control()) {
            return None;
        }
        let mut word = String::with_capacity(text.len() + 2);
        word.push('\'');
        for ch in text.chars() {
            word.push(ch);
            if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
                word.push(ch);
            }
        }
        word.push('\'');
        Some(word)
    }

    /// Whether Windows PowerShell hands a program `text` as it is, when `text` is the one word in `'` that a line gives the program (a prompt). It writes the command line of the program itself: a `"` of the word
    /// goes into it as it is, so the program reads it as a quote of its own (`say "hi"` arrives as `say hi`, `a " b` as two words); a word with a space in it is put in `"`, and a `\` at its end then escapes the quote
    /// that closes it (`C:\My Dir\` arrives as `C:\My Dir"`); an empty word is left out. PowerShell 7.3 and later write all of them right, so this is asked of Windows PowerShell only (`is_windows_powershell`).
    #[cfg(any(windows, any(test, test_support)))]
    pub fn windows_powershell_keeps(text: &str) -> bool {
        !text.is_empty() && !text.contains('"') && !(text.ends_with('\\') && text.contains(char::is_whitespace))
    }
}

/// Whether `shell` is Windows PowerShell (`powershell`, version 5.1) and not PowerShell 7 (`pwsh`).
#[cfg(any(windows, any(test, test_support)))]
fn is_windows_powershell(shell: &Path) -> bool {
    program_name(&shell.to_string_lossy()) == "powershell"
}

impl Typed for PowerShell {
    fn quote(&self, text: &str) -> Option<String> {
        // A `\` at the end of a bare word is in quotes: to the reading that decides whether a line is one command (`agents::one_simple_command`) a `\` at the end of a line goes on in the next, and the line of an
        // agent that is a shim then goes through `cmd` no more.
        let plain = !text.is_empty()
            && !text.starts_with('-')
            && !text.ends_with('\\')
            && text.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '\\' | '/' | '.' | '_' | '-' | ':'));
        if plain { Some(text.to_string()) } else { Self::single_quoted(text) }
    }

    fn enter(&self, folder: &str) -> String {
        format!("Set-Location -LiteralPath {folder}")
    }

    fn and_then(&self, first: &str, second: &str) -> String {
        format!("{first}; if ($?) {{ {second} }}")
    }

    fn with_variable(&self, name: &str, value: &str, command: &str) -> Option<String> {
        Some(format!("$env:{name}={}; {command}", Self::single_quoted(value)?))
    }
}

/// `cmd`: a word in `"`, the only quote it has. A text with a `"` in it has no spelling (a Windows name never has one), and a `%name%` that names a
/// variable is read by `cmd` even between quotes, which no spelling of a typed line stops, so it is left as it is.
pub struct Cmd;

impl Typed for Cmd {
    fn quote(&self, text: &str) -> Option<String> {
        if text.chars().any(|ch| ch.is_ascii_control() || ch == '"') {
            return None;
        }
        let plain = !text.is_empty() && text.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '\\' | '.' | '_' | '-' | ':'));
        if plain {
            return Some(text.to_string());
        }
        // A program that is started reads `\"` as a quote that belongs to the word, so a `\` at the end of the word is written twice.
        let ends = text.len() - text.trim_end_matches('\\').len();
        Some(format!("\"{text}{}\"", "\\".repeat(ends)))
    }

    fn enter(&self, folder: &str) -> String {
        format!("cd /d {folder}")
    }

    fn and_then(&self, first: &str, second: &str) -> String {
        format!("{first} && {second}")
    }

    fn with_variable(&self, name: &str, value: &str, command: &str) -> Option<String> {
        // `set "NAME=value"` is read to its closing quote whatever the value holds (a space, `&`, `|`, `^`), and a `\` before that quote is the value's own:
        // `quote` writes it twice for a program that is started, and `set` is none. A `"` is the one thing that has no spelling in it.
        if value.chars().any(|ch| ch.is_ascii_control() || ch == '"') {
            return None;
        }
        Some(self.and_then(&format!("set \"{name}={value}\""), command))
    }
}

/// The spelling of the shell that `shell` is: that of the shell a Windows starts a new pane with (`typed_form`), and of the program that a pane was asked to run in place of
/// the login shell (`typed_form_in`).
pub fn form_of(shell: &Path) -> &'static dyn Typed {
    match dialect_of(shell) {
        Dialect::Posix => &Posix,
        Dialect::PowerShell => &PowerShell,
        Dialect::Cmd => &Cmd,
    }
}

/// The spelling of what is typed into a pane that runs `program` (`Terminal::program`: the program and its words that the pane was asked to run in place of the login shell): that of
/// the shell the program is (a Git Bash pane is spelt for Git Bash where PowerShell is the default, a PowerShell pane for PowerShell where the login shell is another), and where the
/// pane runs the login shell, or a program that is no shell of known words (an agent, an editor), that of the shell a new pane starts with (`typed_form`), as it was for every pane.
pub fn typed_form_in(program: Option<&[String]>) -> &'static dyn Typed {
    typed_form_or(program, typed_form())
}

/// `typed_form_in` with the spelling for a pane that runs no shell of known words given as `otherwise`, so that a table can try each of them on any system.
fn typed_form_or(program: Option<&[String]>, otherwise: &'static dyn Typed) -> &'static dyn Typed {
    let shell = program.and_then(<[String]>::first).filter(|first| is_a_known_shell(&program_name(first)));
    shell.map_or(otherwise, |first| form_of(Path::new(first)))
}

/// Whether the name of a program (`program_name`) is that of a shell whose words are known: the shells that the window knows by name (`procinfo::is_shell`), PowerShell and `cmd`
/// wherever a pane is asked to run them, and `wsl`, which starts the POSIX shell of a distribution.
fn is_a_known_shell(name: &str) -> bool {
    matches!(name, "pwsh" | "powershell" | "cmd" | "wsl") || crate::procinfo::is_shell(name)
}

/// The spelling of what is typed into the shell that a new pane starts: on a Unix always the POSIX one, as every line was written before; on
/// Windows that of the shell the pane is started with (`pty::user_shell`: the `SHELL` that Git Bash or MSYS set, else the first of PowerShell 7,
/// Windows PowerShell and `cmd` that is there), so that a line typed into a Git Bash pane is not spelt for PowerShell. A pane that runs another
/// shell in place of that one is spelt for that shell (`typed_form_in`).
pub fn typed_form() -> &'static dyn Typed {
    #[cfg(unix)]
    {
        &Posix
    }
    #[cfg(windows)]
    {
        form_of(Path::new(&crate::pty::user_shell()))
    }
}

/// The line that starts `command` in a new pane with `prompt` as the one word after it, typed into the shell `shell` that the pane starts with: what the server types for
/// the `agents.start` of a plugin. A prompt of white space alone is none. A Unix types into the POSIX shell always (`typed_form`), and so does a Git Bash on Windows: the
/// prompt is a word in `'` with a `'` inside it written `'\''`, a line break and a tab kept, as this line was always written; one that begins with `/` has a second `/` in front of it, which
/// the runtime of Git Bash would take for a path of its own (`git_bash_word`). None where `shell` has no spelling of the prompt (`start_line_in`), or where the line that is typed would give the
/// program another prompt than the one that was written (`prompt_is_kept`): the caller says why, and nothing is typed.
pub fn start_line(command: &str, prompt: Option<&str>, shell: &Path) -> Option<String> {
    start_line_with(command, prompt, shell, &|name| crate::agents::find(name, &crate::agents::search_dirs()))
}

/// `start_line` where `found` says where a bare program name is, as `start_line_for` asks it when the line is typed: what a prompt becomes on the way depends on whether the program is started itself or by
/// way of `cmd` (a shim of npm), so the same question is asked here, of the same thing, and a test hands in its own.
pub fn start_line_with(command: &str, prompt: Option<&str>, shell: &Path, found: &dyn Fn(&str) -> Option<PathBuf>) -> Option<String> {
    #[cfg(windows)]
    let dialect = dialect_of(shell);
    #[cfg(not(windows))]
    let dialect = {
        let _ = (shell, found);
        Dialect::Posix
    };
    // The runtime of a Git Bash writes a word that looks like a path as a Windows path for the program that it starts (`git_bash_word`).
    #[cfg(windows)]
    let slashed;
    #[cfg(windows)]
    let prompt = match prompt {
        Some(prompt) if matches!(unix_shell(&shell.to_string_lossy()), Some(UnixShell::GitBash)) => {
            slashed = git_bash_word(prompt)?;
            Some(slashed.as_str())
        }
        other => other,
    };
    let line = start_line_in(dialect, command, prompt)?;
    #[cfg(windows)]
    if let Some(prompt) = prompt.map(str::trim).filter(|prompt| !prompt.is_empty())
        && !prompt_is_kept(shell, command, &line, prompt, found)
    {
        return None;
    }
    Some(line)
}

/// Whether the program that `line` starts is given `prompt` as it was written, by the way that the line is typed (`start_line_for`). Windows PowerShell writes the command line of a program itself, and it writes some words wrong
/// (`PowerShell::windows_powershell_keeps`); where the program is a shim of npm the line goes through `cmd` instead (`through_cmd_for`), and the word is spelt for `cmd` (`cmd_word`), so that it arrives whatever it is. A Git Bash
/// names the `.cmd` of such a shim itself, and the runtime of the bash makes the command line that `cmd` reads, which has no spelling of some words (`git_bash_cmd_keeps`); the program itself is given what the bash was given.
/// A line of more than one command is read as if it started the program itself: the way it is typed is not asked for each of the commands.
#[cfg(windows)]
fn prompt_is_kept(shell: &Path, command: &str, line: &str, prompt: &str, found: &dyn Fn(&str) -> Option<PathBuf>) -> bool {
    let git_bash = matches!(unix_shell(&shell.to_string_lossy()), Some(UnixShell::GitBash));
    if !git_bash && !(dialect_of(shell) == Dialect::PowerShell && is_windows_powershell(shell)) {
        return true;
    }
    let by_cmd = commands_of(command.trim()).len() == 1 && through_cmd_for(shell, line, found) != line;
    if git_bash { !by_cmd || git_bash_cmd_keeps(prompt) } else { by_cmd || PowerShell::windows_powershell_keeps(prompt) }
}

/// Whether the runtime of a Git Bash takes `first`, the first word of a prompt, for a path, and writes it as a Windows path in the command line of a program that is not a bash's own (`/review` is
/// `C:/Program Files/Git/review`, `/a/b` is `A:/b`). That is a word with a `/` that begins with it, one that has a mark in front of the `/` (`@/x`, `$/x`, `(/x)`), one with `=` or `"` right before it (`--dir=/x`,
/// `name=/x`), and one that is a dash and a letter and the `/` (`-I/x`); as it was tried, a word that begins with a letter, a digit, a dot or a `~` is left as it is (`src/main.rs`, `./x`, `~/x`,
/// `http://x/y`), and so is every word after the first.
#[cfg(any(windows, any(test, test_support)))]
fn git_bash_reads_a_path(first: &str) -> bool {
    let Some(slash) = first.find('/') else { return false };
    let before = &first[..slash];
    let mut letters = before.chars();
    let Some(head) = letters.next() else { return true };
    if before.ends_with(['=', '"']) || (head == '-' && before.ends_with([',', ':'])) {
        return true;
    }
    if head == '-' && before.len() == 2 {
        return letters.next().is_some_and(char::is_alphabetic);
    }
    !(head.is_alphanumeric() || "'*-.:?[\\]`~".contains(head))
}

/// The prompt as it is typed into a Git Bash, so that a program that it starts is given the prompt and not a path: `//` at the start of a word is read as one `/` that is no path, as long as no other `/` is in
/// the word (`//review` is `/review`, `//a/b` is a place on a network and stays as it is), so a prompt that begins with `/` and has no other (`/init`, `/model sonnet`: the commands of an agent) is typed with one more. The
/// runtime leaves the whole word alone where it has a `'`, a `*`, a `?`, a `[`, a `]`, a backtick, a `:` or a `;` in it (`/review it's` arrives as it is, and the second `/` of `//review it's` would stay in it), so such a prompt is typed
/// as it is. Where a letter and a `:` follow the `/` (`/c: what is it`) the runtime reads a drive and writes `c:` without the `/`, and a `:` or a `;` of the word keeps nothing: there only a quote, a `*`, a `?`, a `[`, a `]`, a backtick or
/// two `:` side by side make it leave the word alone, and the rest is typed with the second `/`. A `\` of the word is written as a `/` by the runtime whatever is done, and a `~` or an `@` right after the `/` keeps the second one: those
/// prompts have no spelling. None for a prompt that would be read as a path and has no spelling that is not (`/review src/lib.rs`, `--dir=/x`).
#[cfg(any(windows, any(test, test_support)))]
fn git_bash_word(prompt: &str) -> Option<String> {
    let prompt = prompt.trim();
    if !git_bash_reads_a_path(prompt.split_whitespace().next().unwrap_or_default()) {
        return Some(prompt.to_string());
    }
    if !prompt.starts_with('/') || prompt[1..].contains('/') || prompt.contains('\\') {
        return None;
    }
    let mut after_the_slash = prompt[1..].chars();
    let drive = after_the_slash.next().is_some_and(|ch| ch.is_ascii_alphabetic()) && after_the_slash.next() == Some(':');
    let left_alone = if drive { prompt.contains(['\'', '*', '?', '[', ']', '`']) || prompt.contains("::") } else { prompt.contains(['\'', '*', '?', '[', ']', '`', ':', ';']) };
    if left_alone {
        return Some(prompt.to_string());
    }
    (!prompt[1..].starts_with(['~', '@'])).then(|| format!("/{prompt}"))
}

/// Whether `cmd` reads `prompt` as the one word that it is, when a Git Bash starts a shim by the name of its `.cmd` (`through_cmd_for`). The runtime of the bash writes the command line of the program itself and Windows runs `cmd`
/// on it (measured with Git for Windows 2.56 and a shim that writes down the words it is given): a word is in `"` where it has a space or a tab in it and bare where it has none, a `"` of the word is written `\"` and
/// `cmd` reads it as the end of a quote, `&`, `|`, `<`, `>` and `^` of a bare word are `cmd`'s own (`x&ver` ran `ver`, `x>y` made a file `y`), and a `%name%` is read even between quotes. The words that have none of these,
/// and no break of a line, arrive as they were written.
#[cfg(any(windows, any(test, test_support)))]
fn git_bash_cmd_keeps(prompt: &str) -> bool {
    let quoted = prompt.contains([' ', '\t']);
    !prompt.contains('"') && prompt.matches('%').count() < 2 && (quoted || !prompt.contains(['&', '|', '<', '>', '^'])) && !prompt.chars().any(|ch| ch.is_control() && ch != '\t')
}

/// `start_line` for a shell of this `dialect`. PowerShell reads `'` doubled where POSIX reads `'\''`, and `cmd` has the `"` only, so a prompt typed in the POSIX form is a
/// different prompt in each (`claude 'it'\''s'` is the end of the line in PowerShell). Neither has a spelling of a control character (`Typed::quote`: the line editor of the
/// shell reads it as a key, a line break sends the line), so a prompt with a line break or a tab has no line there; `cmd` has none of a `"` either.
pub fn start_line_in(dialect: Dialect, command: &str, prompt: Option<&str>) -> Option<String> {
    let Some(prompt) = prompt.map(str::trim).filter(|prompt| !prompt.is_empty()) else { return Some(format!("{command}\n")) };
    let word = match dialect {
        Dialect::Posix => single_quoted(prompt),
        Dialect::PowerShell => PowerShell.quote(prompt)?,
        Dialect::Cmd => Cmd.quote(prompt)?,
    };
    Some(format!("{command} {word}\n"))
}

#[cfg(test)]
mod bin_tests;

#[cfg(test)]
mod shim_tests;
/// The line that starts a shim in a pane of PowerShell that starts in a project which holds a program of the shim's name: `cmd` would run the file of the project.
#[cfg(test)]
mod folder_shim_tests;
/// The shells of a Windows pane in one table: how a word and a prompt are typed for `cmd`, Windows PowerShell, PowerShell 7 and a Git Bash, with a space, Russian letters, a `\` at the end, an empty word and a `"`.
#[cfg(test)]
mod shell_matrix_tests;

#[cfg(test)]
mod cmd_pin_tests;
/// The line that starts an agent in a Git Bash, where the agent's only file is a `.cmd` (b1551).
#[cfg(test)]
mod git_bash_cmd_tests;
/// The line of a hook run by `cmd`, PowerShell and a Git Bash: the same line, quiet outside a pane.
#[cfg(test)]
mod hook_shells_tests;
/// The line of more than one command typed into PowerShell (b1552).
#[cfg(test)]
mod joiner_tests;
/// The list of the shells that a new tab can open: the one a pane starts with stands first and says so, and the finder is told where PowerShell 7 is, reads the folders of Windows and starts nothing.
#[cfg(test)]
mod shell_default_tests;
/// The distributions of WSL as rows of that list: the names that `wsl.exe -l -q` printed in each coding it writes, when the list is asked, and how a tab in one starts.
#[cfg(test)]
mod wsl_tests;
/// The line of a schedule, which ends its pane with its program: a shim of npm is read before the exit.
#[cfg(test)]
mod exit_shim_tests;
/// The line that starts a program in a pane, where it begins in quotes: PowerShell reads it as a string unless the call operator is put before it.
#[cfg(test)]
mod start_line_tests;
#[cfg(test)]
mod outside_tests;
/// The places that `cursio doctor` says the hooks are silent for: the ones that the line outside a pane is not written with (b2461).
#[cfg(test)]
mod silent_places_tests;
/// The one quiet line of a PowerShell that cannot run the marks (constrained language).
#[cfg(test)]
mod constrained_note_tests;

#[cfg(test)]
mod shell_there_tests;

/// A name or a prompt typed into a shell is one word that the shell reads as that text (`Posix`, fish, PowerShell).
#[cfg(test)]
mod quote_tests;

/// A pane that runs a program of its own is typed to in that program's spelling, and one that runs the login shell in the default shell's.
#[cfg(test)]
mod typed_in_tests;

// The look at a shell that a pane is started with is bounded: a shell on a disk that does not answer is started as it was said.
#[cfg(all(test, unix))]
mod bounded_presses_tests;

// The shell of a pane on Windows is asked for where nothing may wait: PowerShell 7 is read from the kept answer of the folders of the PATH, and the first question is bounded.
#[cfg(test)]
mod default_shell_asked_tests;

#[cfg(test)]
mod windows_powershell_tests;

// A prompt that begins with `/` is no path to the program that a Git Bash starts with it.
#[cfg(test)]
mod git_bash_paths_tests;

// A word in single quotes that `cmd /c` runs a shim with is read by `cmd` as the word and no more.
#[cfg(test)]
mod cmd_words_tests;

// The line that a Git Bash is run with is in quotes for the runtime of MSYS.
#[cfg(test)]
mod git_bash_line_tests;

// A line is handed to a shell that is started with it by `push_line` and no other door.
#[cfg(test)]
mod shell_line_door_tests;

// A prompt that is typed for an agent that is a `.cmd` shim, in the two shells that start it by way of `cmd`.
#[cfg(test)]
mod shim_prompts_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_is_known_by_the_name_of_its_program_whichever_way_its_path_is_written() {
        for (shell, name) in [
            ("/bin/zsh", "zsh"),
            ("zsh", "zsh"),
            ("/opt/homebrew/bin/fish", "fish"),
            (r"C:\Program Files\PowerShell\7\pwsh.exe", "pwsh"),
            (r"c:\windows\system32\windowspowershell\v1.0\PowerShell.EXE", "powershell"),
            (r"C:\Windows\System32\cmd.exe", "cmd"),
            ("CMD.EXE", "cmd"),
            (r"C:\Program Files\Git\usr\bin\bash.exe", "bash"),
            ("", ""),
        ] {
            assert_eq!(program_name(shell), name, "{shell}");
        }
    }

    #[test]
    fn a_line_is_handed_to_each_shell_in_the_words_that_shell_reads() {
        let posix = ["/bin/sh", "/bin/zsh", "bash", r"C:\Program Files\Git\usr\bin\bash.exe", "/usr/bin/fish", "/usr/local/bin/nu"];
        for shell in posix {
            assert_eq!(command_args(Path::new(shell)), ["-c"], "{shell}");
        }
        for shell in [r"C:\Program Files\PowerShell\7\pwsh.exe", "pwsh", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"] {
            assert_eq!(command_args(Path::new(shell)), ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"], "{shell}");
        }
        for shell in [r"C:\Windows\System32\cmd.exe", "cmd"] {
            assert_eq!(command_args(Path::new(shell)), ["/D", "/C"], "{shell}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_line_is_one_argument_after_the_words_of_its_shell() {
        let shell = Path::new("/bin/sh");
        let mut command = std::process::Command::new(shell);
        command.args(command_args(shell));
        push_line(&mut command, shell, "echo 'a b' \"c\" $HOME");
        let words: Vec<_> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["-c", "echo 'a b' \"c\" $HOME"], "the line is not split and not quoted by us");
    }

    #[cfg(unix)]
    #[test]
    fn a_unix_asks_for_what_the_callers_wrote_out_in_place() {
        assert_eq!(login_args(Path::new("/bin/zsh")), ["-l", "-i", "-c"]);
        assert_eq!(login_args(Path::new("")), ["-l", "-i", "-c"], "the shell does not change what a login shell is asked");
        assert_eq!(plain_shell(), PathBuf::from("/bin/sh"));
        assert!(!default_shell().as_os_str().is_empty(), "there is always a shell to start");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_run_through_the_login_shell_with_its_words_as_they_are_and_none_is_read_by_the_shell() {
        let shell = Path::new("/bin/zsh");
        let words = command_line(shell, "claude", &["--flag".to_string(), "a b".to_string(), "$HOME;`x`".to_string(), String::new()]);
        assert_eq!(
            words,
            ["-l", "-i", "-c", "exec \"$0\" \"$@\"", "claude", "--flag", "a b", "$HOME;`x`", ""],
            "each word is one word of the vector and the script is the one that was always written"
        );
        assert_eq!(command_line(shell, "npx", &[]), ["-l", "-i", "-c", "exec \"$0\" \"$@\"", "npx"]);
    }

    #[test]
    fn the_line_that_ends_a_pane_with_its_program_is_spelt_for_the_shell_that_reads_it() {
        let line = r"C:\jobs\nightly.cmd; exit";
        for shell in [r"C:\Windows\System32\cmd.exe", "cmd", "CMD.EXE"] {
            assert_eq!(with_exit_for(Path::new(shell), line), r"C:\jobs\nightly.cmd & exit", "{shell}: cmd has no `;`, and its exit keeps the code of the program");
        }
        for shell in [r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", "pwsh", r"C:\Program Files\PowerShell\7\pwsh.exe"] {
            assert_eq!(
                with_exit_for(Path::new(shell), line),
                r"C:\jobs\nightly.cmd; exit $LASTEXITCODE",
                "{shell}: an exit with no code ends with 0, whatever the program ended with"
            );
        }
        for shell in ["/bin/zsh", "sh", r"C:\Program Files\Git\usr\bin\bash.exe", ""] {
            assert_eq!(with_exit_for(Path::new(shell), line), line, "{shell}: the shells that read `;` get the line as it was");
        }
        for shell in ["cmd", "pwsh", "zsh"] {
            assert_eq!(with_exit_for(Path::new(shell), "claude --flag"), "claude --flag", "{shell}: a line that does not end the pane is not touched");
            assert_eq!(with_exit_for(Path::new(shell), "a; exit; b"), "a; exit; b", "{shell}: nor is an exit that is not at its end");
        }
    }

    #[test]
    fn of_the_three_shells_of_a_windows_the_first_that_is_there_is_taken() {
        let (pwsh, powershell, cmd) = (PathBuf::from("pwsh.exe"), PathBuf::from("powershell.exe"), PathBuf::from("cmd.exe"));
        assert_eq!(choose_shell(Some(pwsh.clone()), Some(powershell.clone()), cmd.clone()), pwsh);
        assert_eq!(choose_shell(None, Some(powershell.clone()), cmd.clone()), powershell);
        assert_eq!(choose_shell(None, None, cmd.clone()), cmd);
        assert_eq!(choose_shell(Some(pwsh.clone()), None, cmd), pwsh);
    }

    #[test]
    fn a_pane_starts_the_shell_a_person_set_and_else_the_first_of_the_three_that_is_there() {
        let pwsh = || PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
        let bash = r"C:\Program Files\Git\usr\bin\bash.exe";
        let asked = std::cell::Cell::new(0);
        let found = || {
            asked.set(asked.get() + 1);
            pwsh()
        };
        assert_eq!(pane_shell(Some(bash.into()), found), PathBuf::from(bash), "what a person set wins over what is found");
        assert_eq!(asked.get(), 0, "nothing is looked for where the person has said");
        assert_eq!(pane_shell(None, found), pwsh(), "a person who has said nothing gets the first that is there");
        assert_eq!(pane_shell(Some("".into()), found), pwsh(), "a variable that says nothing says nothing");
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn a_shell_that_a_path_names_is_there_where_a_file_is_and_a_name_with_no_folder_is_left_to_the_path() {
        let folder = std::env::temp_dir().join("a folder of no one's").join("Git").join("usr").join("bin");
        let answer = |is: bool| move |files: &[PathBuf]| Some(vec![is; files.len()]);
        let with_exe = folder.join("bash.exe");
        assert!(!shell_is_there_by(&with_exe, answer(false)), "a path where no file stands is no shell: a pane that is given it dies at once");
        assert!(shell_is_there_by(&with_exe, answer(true)), "a path where a file stands is the shell");
        assert!(shell_is_there_by(&with_exe, |_| None), "a disk that did not answer in a blink is the person's word, as it was before there was a look");
        assert!(shell_is_there_by(Path::new("bash"), |_| panic!("a name has no folder: whoever starts it looks on the PATH, and nothing is asked of the disk")));
        assert!(shell_is_there_by(Path::new(""), |_| panic!("no name is asked of the disk")));
        // The `.exe` that a start adds where a path has no extension is a file that is asked about too, and where the path has one it is not.
        let asked = std::cell::RefCell::new(Vec::new());
        let ask = |files: &[PathBuf]| {
            asked.borrow_mut().extend_from_slice(files);
            Some(vec![false; files.len()])
        };
        let bare = folder.join("bash");
        assert!(!shell_is_there_by(&bare, ask));
        assert!(!shell_is_there_by(&with_exe, ask));
        assert_eq!(*asked.borrow(), [bare.clone(), bare.with_extension("exe"), with_exe.clone()]);
        let only_the_exe = |files: &[PathBuf]| Some(files.iter().map(|file| file.extension().is_some()).collect());
        assert!(shell_is_there_by(&bare, only_the_exe), "bash.exe is there, and `bash` is the shell of an MSYS that wrote it so");
    }

    #[cfg(windows)]
    #[test]
    fn a_shell_that_is_a_file_of_the_disk_is_there_with_or_without_its_exe_and_a_path_of_no_file_is_not() {
        let scratch = crate::testkit::scratch::Scratch::new("shell there");
        let folder = scratch.create();
        std::fs::write(folder.join("bash.exe"), b"").expect("a file");
        std::fs::create_dir(folder.join("zsh.exe")).expect("a folder with the name of a program");
        assert!(shell_is_there(&folder.join("bash.exe")));
        assert!(shell_is_there(&folder.join("bash")), "the start adds the .exe");
        assert!(shell_is_there(Path::new("bash")), "a name is for the PATH");
        assert!(!shell_is_there(&folder.join("fish")), "a file that is not there");
        assert!(!shell_is_there(&folder.join("fish.exe")));
        assert!(!shell_is_there(&folder.join("zsh.exe")), "a folder is no program");
        assert!(!shell_is_there(folder), "a folder is no program");
        assert!(!shell_is_there(Path::new(r"\no folder of this name\usr\bin\bash")), "the path of an MSYS shell that no program of Windows can open");
    }

    #[test]
    fn a_powershell_is_handed_a_script_that_marks_its_prompts_and_a_cmd_a_prompt_that_does_and_no_other_shell_is_touched() {
        for shell in [r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", "pwsh", r"C:\Program Files\PowerShell\7\PWSH.EXE"] {
            let marks = prompt_marks(shell, Some("$P$G")).unwrap_or_else(|| panic!("{shell} is given marks"));
            assert_eq!(marks.args[..3], ["-NoLogo", "-NoExit", "-Command"], "{shell}: the profile still runs, and the shell stays");
            assert_eq!(marks.args.len(), 4, "{shell}: the script is one argument");
            assert!(marks.env.is_empty(), "{shell}");
            let script = &marks.args[3];
            // What a command line, a shell or a file would read in a way of its own is not in it, and no file is named: nothing is written anywhere.
            assert!(!script.contains(['"', '%', '\\', '\n', '`', '\r']), "{shell}: {script}");
            assert!(!script.to_ascii_lowercase().contains("$profile"), "{shell}: {script}");
            for mark in ["133;A;cursio", "133;B;cursio", "133;C;cursio", "133;D;", "]9;9;"] {
                assert!(script.contains(mark), "{shell}: the script says {mark}");
            }
            assert!(script.contains("FullLanguage"), "{shell}: a session that is not allowed to call methods is left as it is");
        }
        // `cmd` has the person's prompt inside ours, and the one it shows when none is set (`$P$G`) where none is.
        let wrapped = |prompt: &str| format!("$E]133;A;cursio$E\\$E]9;9;$P$E\\{prompt}$E]133;B;cursio$E\\");
        for shell in [r"C:\Windows\System32\cmd.exe", "cmd", "CMD.EXE"] {
            let marks = prompt_marks(shell, None).unwrap_or_else(|| panic!("{shell} is given marks"));
            assert!(marks.args.is_empty(), "{shell}: cmd is started as it always was");
            assert_eq!(marks.env, vec![("PROMPT".to_string(), wrapped("$P$G"))], "{shell}");
        }
        assert_eq!(prompt_marks("cmd", Some("")).unwrap().env[0].1, wrapped("$P$G"), "a PROMPT that says nothing says nothing");
        assert_eq!(prompt_marks("cmd", Some("[$T] $P$G")).unwrap().env[0].1, wrapped("[$T] $P$G"), "the person's is kept whole, inside");
        // A pane that is started in a pane has the prompt of the one above, with its marks in it already: they are not said twice.
        let above = wrapped("$P$G");
        assert_eq!(prompt_marks("cmd", Some(&above)).unwrap().env[0].1, above);
        assert_eq!(prompt_marks("cmd", Some(&above.to_ascii_lowercase())).unwrap().env[0].1, above.to_ascii_lowercase());
        // Any other shell is not given these: Git Bash and WSL have a start of their own (`unix_marks`), and zsh and nu say their own marks or none.
        for shell in ["/bin/zsh", r"C:\Program Files\Git\usr\bin\bash.exe", r"C:\Windows\System32\wsl.exe", "fish", "nu", "/bin/sh", ""] {
            assert_eq!(prompt_marks(shell, None), None, "{shell:?}");
        }
    }

    const SCRIPTS: &str = r"C:\Users\me\AppData\Local\cursio\shell-integration\0123abcd";

    #[test]
    fn a_git_bash_is_known_by_the_place_of_its_bash_and_the_launcher_of_wsl_and_a_bare_bash_are_not_it() {
        for shell in [
            r"C:\Program Files\Git\usr\bin\bash.exe",
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Users\me\scoop\apps\git\current\usr\bin\BASH.EXE",
            "C:/Program Files/Git/bin/bash",
            r"D:\msys64\usr\bin\bash.exe",
            r"\\server\tools\git\bin\bash.exe",
        ] {
            assert_eq!(unix_shell(shell), Some(UnixShell::GitBash), "{shell}");
        }
        // What is in the folders of Windows is WSL's, and a name with no folder may be anything: both are started as they always were.
        for shell in [
            r"C:\Windows\System32\bash.exe",
            r"c:\windows\sysnative\bash.exe",
            "C:/Windows/SysWOW64/bash.exe",
            "bash",
            "bash.exe",
            "/usr/bin/bash",
            r"bin\bash.exe",
            r"C:\Program Files\Git\bin\bash.cmd",
        ] {
            assert_eq!(unix_shell(shell), None, "{shell}");
        }
        for shell in ["wsl.exe", "wsl", "WSL.EXE", r"C:\Windows\System32\wsl.exe", r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\wsl.exe"] {
            assert_eq!(unix_shell(shell), Some(UnixShell::Wsl), "{shell}");
        }
        // The launcher of a distribution, the other shells of Windows and the ones of a Mac are none of the two.
        for shell in ["ubuntu.exe", r"C:\Windows\System32\wslg.exe", "pwsh", "cmd.exe", "nu.exe", "/bin/zsh", ""] {
            assert_eq!(unix_shell(shell), None, "{shell}");
        }
    }

    #[test]
    fn a_git_bash_is_started_with_our_script_as_its_rc_file_and_told_where_the_scripts_are_and_nothing_else_is_asked_of_it() {
        for shell in [r"C:\Program Files\Git\usr\bin\bash.exe", "C:/Program Files/Git/bin/bash"] {
            let marks = unix_marks(shell, SCRIPTS, None).unwrap_or_else(|| panic!("{shell} is given marks"));
            // The path is written with `/`, which MSYS and Windows read alike; bash is made interactive, so that it reads the file; no `--login`: a pane starts bash as it always did.
            assert_eq!(marks.args, ["--rcfile", "C:/Users/me/AppData/Local/cursio/shell-integration/0123abcd/bash/cursio.bash", "-i"], "{shell}");
            assert_eq!(marks.env, [(INTEGRATION_DIR.to_string(), "C:/Users/me/AppData/Local/cursio/shell-integration/0123abcd/".to_string())], "{shell}");
            assert!(!marks.args.iter().any(|word| word == "--login" || word == "-l"), "{shell}");
            // What the person has in `WSLENV` is nothing of its, and it is not touched.
            assert_eq!(unix_marks(shell, SCRIPTS, Some("PATH/l")), Some(marks), "{shell}");
        }
        // A folder that ends in a separator is the same folder; a name with a space or a Russian letter in it is one word, written as it is.
        let russian = r"D:\Данные\Cursio Data\shell-integration\f00d\";
        let marks = unix_marks(r"D:\msys64\usr\bin\bash.exe", russian, None).unwrap();
        assert_eq!(marks.args[1], "D:/Данные/Cursio Data/shell-integration/f00d/bash/cursio.bash");
        assert_eq!(marks.env[0].1, "D:/Данные/Cursio Data/shell-integration/f00d/");
        assert_eq!(unix_marks(r"\\server\share\git\bin\bash.exe", r"\\server\share\cursio", None).unwrap().args[1], "//server/share/cursio/bash/cursio.bash");
    }

    #[test]
    fn a_wsl_shell_is_started_by_a_line_that_finds_our_script_by_a_variable_that_wsl_makes_a_wsl_path_of() {
        for shell in ["wsl.exe", r"C:\Windows\System32\wsl.exe", "wsl"] {
            let marks = unix_marks(shell, SCRIPTS, None).unwrap_or_else(|| panic!("{shell} is given marks"));
            assert_eq!(marks.args, ["-e", "sh", "-c", WSL_START], "{shell}: the program is run with no shell asked first, and the line is one word");
            // The folder goes in as Windows writes it, and `WSLENV` names it with the flag that turns it into a path of the distribution.
            assert_eq!(marks.env, [(INTEGRATION_DIR.to_string(), SCRIPTS.to_string()), ("WSLENV".to_string(), "CURSIO_SHELL_INTEGRATION_DIR/p".to_string())], "{shell}");
        }
        assert_eq!(unix_marks("wsl.exe", &format!("{SCRIPTS}\\"), None).unwrap().env[0].1, SCRIPTS);
        // What the person has in `WSLENV` stays, in its order and with its flags, and ours is there once, with our flag, where it was there already.
        let with = |current: &str| unix_marks("wsl.exe", SCRIPTS, Some(current)).unwrap().env[1].1.clone();
        assert_eq!(with("WT_SESSION:PATH/l"), "WT_SESSION:PATH/l:CURSIO_SHELL_INTEGRATION_DIR/p");
        assert_eq!(with(""), "CURSIO_SHELL_INTEGRATION_DIR/p");
        assert_eq!(with("CURSIO_SHELL_INTEGRATION_DIR/p"), "CURSIO_SHELL_INTEGRATION_DIR/p");
        assert_eq!(with("A:CURSIO_SHELL_INTEGRATION_DIR/u:B::"), "A:B:CURSIO_SHELL_INTEGRATION_DIR/p");
        assert_eq!(with("CURSIO_SHELL_INTEGRATION_DIR_OTHER/p:A"), "CURSIO_SHELL_INTEGRATION_DIR_OTHER/p:A:CURSIO_SHELL_INTEGRATION_DIR/p");
        // Another shell of the pair's is not given the line.
        assert_eq!(unix_marks("ubuntu.exe", SCRIPTS, None), None);
    }

    #[test]
    fn the_line_that_starts_a_wsl_shell_is_one_word_for_a_command_line_and_names_what_the_scripts_are_called() {
        // What a command line, `wsl.exe` or `cmd` would read in a way of its own is not in it: it is one word, quoted for its spaces and nothing else.
        assert!(WSL_START.is_ascii() && !WSL_START.contains(['"', '\'', '`', '\\', '%', '\n', '\r']), "{WSL_START}");
        let mut line = String::new();
        crate::os_conpty::quote_argument(WSL_START, &mut line);
        assert_eq!(line, format!("\"{WSL_START}\""));
        // It reads the folder from the variable that is carried, and starts the shell of the account, which is what `wsl.exe` alone starts: `$SHELL`, else the shell
        // that the account has in `/etc/passwd`, else `sh`, so that a program started with `-e` that has no `SHELL` still gets its bash.
        assert!(WSL_START.contains(&format!("d=${INTEGRATION_DIR};")), "{WSL_START}");
        assert!(WSL_START.contains("s=${SHELL:-$(getent passwd $(id -u)|cut -d: -f7)};s=${s:-/bin/sh};case $s in "), "{WSL_START}");
        // Every shell that is started ends in `exec`, so that nothing is left running above it; bash is given the script of the Mac's route and is told it stands for a login shell.
        for start in ["exec $s --rcfile $d/bash/cursio.bash -i", "exec $s -l", "exec $s"] {
            assert!(WSL_START.contains(start), "{start}");
        }
        assert!(WSL_START.contains("CURSIO_BASH_LOGIN=1;export CURSIO_BASH_LOGIN;"), "{WSL_START}");
        assert!(WSL_START.starts_with("IFS=;set -f;") && WSL_START.ends_with(";exec $s"), "{WSL_START}");
        // Parts are balanced, as a person reading the line would count them.
        assert_eq!(WSL_START.matches("if ").count(), WSL_START.matches("fi;").count());
        assert_eq!(WSL_START.matches("case ").count(), WSL_START.matches("esac;").count());
    }

    #[test]
    fn the_hook_of_a_windows_is_one_powershell_line_that_cmd_and_powershell_and_bash_read_alike() {
        for agent in ["claude", "codex", "gemini", "cursor", "grok"] {
            let line = hook_line(agent);
            assert!(line.starts_with("powershell.exe -NoProfile -NonInteractive -Command \""), "{line}");
            assert!(!line.contains('$') && !line.contains('%') && !line.contains('`') && !line.contains('~'), "a character that a shell reads by its own rules: {line}");
            assert!(line.contains("CURSIO_BIN") && line.contains(&format!("hook {agent}")), "{line}");
            assert_eq!(line.matches('"').count(), 2, "one quoted line and no quote inside it: {line}");
            assert_eq!(line.matches('\'').count() % 2, 0, "{line}");
            assert_eq!(line.matches('{').count(), line.matches('}').count(), "{line}");
            assert_eq!(line.matches('(').count(), line.matches(')').count(), "{line}");
            assert!(crate::install::ours(&line, agent), "the file of an agent that has this line is known as Cursio's: {line}");
            assert!(!line.contains('\n') && !line.contains('\r'), "{line}");
        }
        assert!(hook_line("gemini").contains("else { Write-Output '{}' }"), "Gemini CLI is given the object it wants");
        for agent in ["claude", "codex", "cursor", "grok"] {
            assert!(!hook_line(agent).contains("Write-Output"), "{agent} wants nothing said");
        }
    }

    #[test]
    fn a_name_with_a_space_or_in_cyrillic_is_one_word_in_each_shell_in_the_quotes_of_that_shell() {
        let windows = r"C:\Users\Иван Петров\Мой проект";
        assert_eq!(Posix.quote(windows).as_deref(), Some(r"'C:\Users\Иван Петров\Мой проект'"));
        assert_eq!(PowerShell.quote(windows).as_deref(), Some(r"'C:\Users\Иван Петров\Мой проект'"));
        assert_eq!(Cmd.quote(windows).as_deref(), Some(r#""C:\Users\Иван Петров\Мой проект""#));
        let unix = "/home/Иван Петров/My Files/отчёт.txt";
        assert_eq!(Posix.quote(unix).as_deref(), Some("'/home/Иван Петров/My Files/отчёт.txt'"));
        assert_eq!(PowerShell.quote(unix).as_deref(), Some("'/home/Иван Петров/My Files/отчёт.txt'"));
        assert_eq!(Cmd.quote(unix).as_deref(), Some("\"/home/Иван Петров/My Files/отчёт.txt\""));
        // A name that is all letters of a script is not plain: the shell is not told which letters it reads as a word.
        assert_eq!(PowerShell.quote("Проект").as_deref(), Some("'Проект'"));
        assert_eq!(Cmd.quote("Проект").as_deref(), Some("\"Проект\""));
        // And one that has nothing in it that a shell reads is left as it is.
        assert_eq!(Posix.quote("/usr/local/bin").as_deref(), Some("/usr/local/bin"));
        assert_eq!(PowerShell.quote(r"C:\Windows\notepad.exe").as_deref(), Some(r"C:\Windows\notepad.exe"));
        assert_eq!(Cmd.quote(r"C:\Windows\notepad.exe").as_deref(), Some(r"C:\Windows\notepad.exe"));
    }

    #[test]
    fn a_quote_inside_a_name_is_written_as_the_shell_reads_it_and_a_control_character_has_no_spelling() {
        assert_eq!(Posix.quote("it's").as_deref(), Some("'it'\\''s'"));
        assert_eq!(PowerShell.quote("it's").as_deref(), Some("'it''s'"));
        assert_eq!(PowerShell.quote("it\u{2019}s \u{2018}x\u{2018}").as_deref(), Some("'it\u{2019}\u{2019}s \u{2018}\u{2018}x\u{2018}\u{2018}'"));
        assert_eq!(PowerShell.quote("-rf").as_deref(), Some("'-rf'"), "a name that begins with a dash is not read as an option");
        assert_eq!(PowerShell.quote(r"C:\p [old]").as_deref(), Some(r"'C:\p [old]'"));
        assert_eq!(Cmd.quote("say \"hi\""), None, "cmd has no way to write a quote inside a word");
        assert_eq!(Cmd.quote(r"C:\My Dir\").as_deref(), Some(r#""C:\My Dir\\""#), "a backslash at the end of a quoted word is written twice");
        assert_eq!((Posix.quote("").as_deref(), PowerShell.quote("").as_deref(), Cmd.quote("").as_deref()), (Some("''"), Some("''"), Some("\"\"")));
        let forms: [&dyn Typed; 3] = [&Posix, &PowerShell, &Cmd];
        for form in forms {
            for text in ["a\nb", "a\rb", "a\u{1b}b", "a\tb", "a\u{7f}b"] {
                assert_eq!(form.quote(text), None, "{text:?}");
            }
        }
    }

    #[test]
    fn two_commands_are_joined_the_way_each_shell_reads_and_windows_powershell_is_never_given_two_ampersands() {
        assert_eq!(Posix.and_then("cd '/a b'", "claude"), "cd '/a b' && claude");
        assert_eq!(Cmd.and_then(r#"cd /d "C:\a b""#, "claude"), r#"cd /d "C:\a b" && claude"#);
        // Windows PowerShell 5.1 has no `&&` (a line with one is a parse error and nothing of it runs); `;` goes on whatever came before, so the
        // second command is asked to wait for `$?`.
        let line = PowerShell.and_then(r"Set-Location -LiteralPath 'C:\a b'", "claude --flag 'x y'");
        assert_eq!(line, r"Set-Location -LiteralPath 'C:\a b'; if ($?) { claude --flag 'x y' }");
        assert!(!line.contains("&&"), "{line}");
    }

    #[test]
    fn a_variable_is_set_for_a_command_in_the_words_of_each_shell_and_a_whole_path_is_one_word_of_it() {
        let work = r"C:\Users\me\AppData\Local\Cursio\accounts\claude\work";
        // sh: `env` sets it for that one program, and a path that needs no quote has none (as the line of a Mac always was).
        assert_eq!(Posix.with_variable("CLAUDE_CONFIG_DIR", "/tmp/a b/claude/work", "claude auth login").as_deref(), Some("env CLAUDE_CONFIG_DIR='/tmp/a b/claude/work' claude auth login"));
        assert_eq!(Posix.with_variable("CODEX_HOME", "/tmp/a/codex/work", "codex login").as_deref(), Some("env CODEX_HOME=/tmp/a/codex/work codex login"));
        assert_eq!(Posix.with_variable("X", work, "x").as_deref(), Some(r"env X='C:\Users\me\AppData\Local\Cursio\accounts\claude\work' x"), "a Git Bash on Windows");
        // PowerShell has no `env`, and a value with no quotes is a command there (`$env:X=C:\a` runs `C:\a`): the whole path is always in `'`.
        assert_eq!(
            PowerShell.with_variable("CLAUDE_CONFIG_DIR", work, "claude auth login").as_deref(),
            Some(r"$env:CLAUDE_CONFIG_DIR='C:\Users\me\AppData\Local\Cursio\accounts\claude\work'; claude auth login")
        );
        assert_eq!(PowerShell.with_variable("X", r"C:\it's [old]\a", "x").as_deref(), Some(r"$env:X='C:\it''s [old]\a'; x"));
        // `cmd` has no `env` either, and `set "NAME=value"` keeps a space, `&` and a `\` at the end of the value as they are.
        assert_eq!(
            Cmd.with_variable("CLAUDE_CONFIG_DIR", work, "claude auth login").as_deref(),
            Some(r#"set "CLAUDE_CONFIG_DIR=C:\Users\me\AppData\Local\Cursio\accounts\claude\work" && claude auth login"#)
        );
        assert_eq!(Cmd.with_variable("X", r"C:\a & b\", "x").as_deref(), Some(r#"set "X=C:\a & b\" && x"#));
        // A line that is typed holds no control character, and `cmd` has no way to write a `"` in the value.
        let forms: [&dyn Typed; 3] = [&Posix, &PowerShell, &Cmd];
        for form in forms {
            assert_eq!(form.with_variable("X", "a\nb", "x"), None);
        }
        assert_eq!(Cmd.with_variable("X", "a\"b", "x"), None);
    }

    #[test]
    fn a_folder_is_entered_with_the_word_of_each_shell_and_a_wildcard_in_its_name_is_no_wildcard() {
        let folder = r"C:\Users\Иван Петров\Мой проект [old]";
        let said = |form: &dyn Typed| form.enter(&form.quote(folder).expect("a name with no control character"));
        assert_eq!(said(&Posix), r"cd 'C:\Users\Иван Петров\Мой проект [old]'");
        assert_eq!(said(&PowerShell), r"Set-Location -LiteralPath 'C:\Users\Иван Петров\Мой проект [old]'");
        assert_eq!(said(&Cmd), r#"cd /d "C:\Users\Иван Петров\Мой проект [old]""#);
    }

    #[test]
    fn a_shell_is_spelt_in_the_form_of_its_own_program_and_a_unix_types_the_posix_one() {
        for (shell, one_word) in [
            (r"C:\Program Files\PowerShell\7\pwsh.exe", "'a b'"),
            (r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", "'a b'"),
            (r"C:\Windows\System32\cmd.exe", "\"a b\""),
            (r"C:\Program Files\Git\usr\bin\bash.exe", "'a b'"),
            ("/bin/zsh", "'a b'"),
            ("fish", "'a b'"),
        ] {
            assert_eq!(form_of(Path::new(shell)).quote("a b").as_deref(), Some(one_word), "{shell}");
        }
        assert_eq!(form_of(Path::new("pwsh")).quote("it's").as_deref(), Some("'it''s'"));
        assert_eq!(form_of(Path::new("zsh")).quote("it's").as_deref(), Some("'it'\\''s'"));
        assert_eq!(form_of(Path::new("cmd")).enter("x"), "cd /d x");
        #[cfg(unix)]
        assert_eq!(typed_form().and_then("cd 'a b'", "claude"), "cd 'a b' && claude");
    }
}
