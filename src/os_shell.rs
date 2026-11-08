//! The shell: which one a line is given to, what it is asked with, and how an agent's hook is worded for it.
//!
//! On a Mac and on Linux each of these has one answer, and the callers used to spell it out where they stood: the person's `$SHELL` (else
//! the one in the password file), run as `-l -i -c` so that it reads what a terminal's shell reads, or `/bin/sh -c` for a line that needs no
//! profile. A Windows has three shells (PowerShell 7, which is `pwsh`; Windows PowerShell; `cmd`), no login mode, and a PATH that comes from
//! the registry and not from a profile, so what is asked here is told per shell. Every answer that a Unix gave before is what it gives now.

use std::path::{Path, PathBuf};

/// How the line of a shell is written and handed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialect {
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

fn dialect_of(shell: &Path) -> Dialect {
    match program_name(&shell.to_string_lossy()).as_str() {
        "pwsh" | "powershell" => Dialect::PowerShell,
        "cmd" => Dialect::Cmd,
        _ => Dialect::Posix,
    }
}

/// The shell a person gets in a pane when nothing else is said. On a Unix it is `$SHELL`, else the one in the password file, else zsh on
/// a Mac and sh elsewhere (what `pty::user_shell` has always worked out, byte for byte: nothing on a Unix asks here yet, and the first
/// place that does takes the `cfg(test)` off); on Windows the first of PowerShell 7 (where the PATH has `pwsh`), Windows PowerShell and
/// `cmd`.
#[cfg(any(windows, test))]
pub fn default_shell() -> PathBuf {
    #[cfg(unix)]
    {
        if let Some(shell) = std::env::var_os("SHELL").filter(|shell| !shell.is_empty()) {
            return PathBuf::from(shell);
        }
        // SAFETY: getpwuid returns a pointer into static storage, or null.
        unsafe {
            let entry = libc::getpwuid(libc::getuid());
            if !entry.is_null() && !(*entry).pw_shell.is_null()
                && let Ok(shell) = std::ffi::CStr::from_ptr((*entry).pw_shell).to_str()
                    && !shell.is_empty() {
                        return PathBuf::from(shell);
                    }
        }
        PathBuf::from(if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" })
    }
    #[cfg(windows)]
    {
        let system = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|root| root.is_absolute())
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join("System32");
        let powershell = system.join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        let cmd = std::env::var_os("ComSpec").map(PathBuf::from).filter(|spec| spec.is_absolute()).unwrap_or_else(|| system.join("cmd.exe"));
        choose_shell(crate::agents::find("pwsh", &crate::agents::search_dirs()), powershell.is_file().then_some(powershell), cmd)
    }
}

/// The first of the three that is there, in the order of what a person on Windows wants to find: the new PowerShell, the one every
/// install has, and `cmd`, which is always there and is the one nobody wants.
#[cfg(any(windows, test))]
fn choose_shell(pwsh: Option<PathBuf>, powershell: Option<PathBuf>, cmd: PathBuf) -> PathBuf {
    pwsh.or(powershell).unwrap_or(cmd)
}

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
/// the line exactly as it was written.
pub fn push_line<'a>(command: &'a mut std::process::Command, shell: &Path, line: &str) -> &'a mut std::process::Command {
    #[cfg(windows)]
    if dialect_of(shell) == Dialect::Cmd {
        use std::os::windows::process::CommandExt as _;
        return command.raw_arg(line);
    }
    let _ = shell;
    command.arg(line)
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

/// What an agent is set to run as its hook where only the environment says which program that is (`CURSIO_BIN`): one PowerShell line,
/// so that it is read the same by `cmd`, by PowerShell and by a Git Bash, which are the shells that an agent on Windows runs a hook
/// with. It has no `$` and no `%`, which each of them would read by its own rules; nothing runs where `CURSIO_BIN` is not set, and
/// Gemini CLI, which wants an object on standard output from whoever runs the command, is given one.
#[cfg(any(windows, test))]
pub fn hook_line(agent: &str) -> String {
    let bin = "[Environment]::GetEnvironmentVariable('CURSIO_BIN')";
    let otherwise = if agent == "gemini" { " else { Write-Output '{}' }" } else { "" };
    format!(r#"powershell.exe -NoProfile -NonInteractive -Command "if ({bin}) {{ & ({bin}) hook {agent} }}{otherwise}""#)
}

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
    fn of_the_three_shells_of_a_windows_the_first_that_is_there_is_taken() {
        let (pwsh, powershell, cmd) = (PathBuf::from("pwsh.exe"), PathBuf::from("powershell.exe"), PathBuf::from("cmd.exe"));
        assert_eq!(choose_shell(Some(pwsh.clone()), Some(powershell.clone()), cmd.clone()), pwsh);
        assert_eq!(choose_shell(None, Some(powershell.clone()), cmd.clone()), powershell);
        assert_eq!(choose_shell(None, None, cmd.clone()), cmd);
        assert_eq!(choose_shell(Some(pwsh.clone()), None, cmd), pwsh);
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
}
