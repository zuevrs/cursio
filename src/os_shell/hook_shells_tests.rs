//! The line of a hook, read by the three shells that an agent on Windows hands it to: `cmd` (`/c`), Windows PowerShell (`-Command`) and the bash of Git for Windows (`-c`). An agent runs
//! the `command` of a hook through the one that it has, and Cursio does not know which, so what is written there is ONE line that all three read the same, and that runs nothing, says
//! nothing and ends well where no pane of Cursio started the agent: a hook that fails can hold up the tool call it was run for.
//!
//! The one form that is quiet in all three is `powershell.exe -NoProfile -NonInteractive -Command "BODY"`. Each of the others was tried by hand in the three shells and is refused, for it fails in
//! at least one of them: the line of one shell is a syntax error in the others (`if defined CURSIO_BIN ...` for `cmd`, `[ -z "$CURSIO_BIN" ] || ...` for a bash, `if ($env:CURSIO_BIN) { ... }` for
//! PowerShell); a bare `"$CURSIO_BIN" hook claude` is no command in `cmd` (which never reads `$`) or in PowerShell (a string and a word after it are a parse error), and a bash outside a pane runs the empty word (`: command not found`, 127); `cmd /c
//! "if defined ..."` as a launcher is mangled by a Git Bash (it reads `/c` as a path and starts a `cmd` that waits for more input), and `cmd //c "..."`, which a Git Bash passes on whole, is no option to
//! `cmd` or to PowerShell (a launcher would take 0.18 s to the 0.6 s of the line, which is why both were tried); a program by its bare name is not on the PATH of a hook;
//! and `pwsh` is not on every Windows. `-NoProfile` and `-NonInteractive` keep a person's profile and a prompt out of a hook, and both are in the line. The tests that run the shells say what
//! each did, and skip a shell that the machine does not have.

use super::*;

/// The quotes that PowerShell reads as its own and that are not the ASCII ones: its tokenizer takes `‘ ’ ‚ ‛` for a single quote and `“ ” „` for a double quote, so a place with one of them in
/// it ends the quoted place of the line, and the line is a parse error (`The string is missing the terminator`) or reads another line than the one that was written.
const POWERSHELL_QUOTES: [char; 7] = ['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}', '\u{201c}', '\u{201d}', '\u{201e}'];

const PROGRAM: &str = r"C:\Users\me\AppData\Local\Cursio\cursio.exe";
const SOCKET: &str = r"C:\Users\me\AppData\Roaming\cursio\cursio.sock";

#[test]
fn a_place_with_a_quote_that_powershell_reads_as_its_own_is_no_part_of_the_line() {
    for quote in POWERSHELL_QUOTES {
        let program = format!(r"C:\Users\it{quote}s\AppData\Local\Cursio\cursio.exe");
        let socket = format!(r"C:\Users\it{quote}s\AppData\Roaming\cursio\cursio.sock");
        assert_eq!(hook_line_outside("claude", &program, SOCKET), None, "{quote:?} in the program");
        assert_eq!(hook_line_outside("claude", PROGRAM, &socket), None, "{quote:?} in the socket");
    }
    // What a person's names have besides those stays in it, as they come.
    for name in ["Zoë work", "Иван Петров", "a b", "a#b@c", "a{b}", "a,b=c+d~e", "a\u{a0}b", "a\u{2013}b", "O'Neil", "'tis", "a''b'"] {
        let program = format!(r"C:\Users\{name}\cursio.exe");
        assert!(hook_line_outside("claude", &program, SOCKET).is_some(), "{name:?} is one word in each of the shells");
    }
}

#[cfg(windows)]
mod in_the_shells {
    use super::*;
    use std::io::Write as _;
    use std::os::windows::process::CommandExt as _;
    use std::process::{Command, Stdio};

    /// The report that an agent hands to its hook on standard input.
    const REPORT: &str = r#"{"hook_event_name":"Stop","session_id":"s"}"#;

    /// A shell that an agent hands the line of a hook to.
    enum ShellKind {
        Cmd,
        PowerShell,
        GitBash(PathBuf),
    }

    impl ShellKind {
        fn name(&self) -> &'static str {
            match self {
                ShellKind::Cmd => "cmd",
                ShellKind::PowerShell => "PowerShell",
                ShellKind::GitBash(_) => "Git Bash",
            }
        }

        /// The shell as an agent starts it for one line: `cmd /d /s /c "LINE"` (`/s` takes the quotes round all of it off), PowerShell's `-Command` with the line as one argument, and a
        /// bash's `-c`.
        fn command(&self, line: &str) -> Command {
            match self {
                ShellKind::Cmd => {
                    let mut command = Command::new(cmd_program());
                    command.raw_arg(format!("/d /s /c \"{line}\""));
                    command
                }
                ShellKind::PowerShell => {
                    let mut command = Command::new(system_dir().join("WindowsPowerShell").join("v1.0").join("powershell.exe"));
                    command.args(["-NoProfile", "-NonInteractive", "-Command"]).arg(line);
                    command
                }
                ShellKind::GitBash(bash) => {
                    let mut command = Command::new(bash);
                    command.arg("-c").arg(line);
                    command
                }
            }
        }
    }

    /// The bash of Git for Windows, where this machine has one: beside the `git` of the PATH (`...\Git\cmd\git.exe` has `...\Git\usr\bin\bash.exe`, and the shim of a package manager has the
    /// program in `apps\git\current`), or where the installer of Git puts it. Not the `bash.exe` of `System32`, which starts WSL.
    fn git_bash() -> Option<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            if let (true, Some(up)) = (dir.join("git.exe").is_file(), dir.parent()) {
                roots.push(up.to_path_buf());
                roots.push(up.join("apps").join("git").join("current"));
            }
        }
        for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
            roots.extend(std::env::var_os(variable).map(|base| PathBuf::from(base).join("Git")));
        }
        roots.into_iter().flat_map(|root| [root.join("usr").join("bin").join("bash.exe"), root.join("bin").join("bash.exe")]).find(|bash| bash.is_file())
    }

    /// The shells that this machine has, and a line that says so for the one that it has not.
    fn shells() -> Vec<ShellKind> {
        let mut found = vec![ShellKind::Cmd, ShellKind::PowerShell];
        match git_bash() {
            Some(bash) => found.push(ShellKind::GitBash(bash)),
            None => println!("SKIPPED: this machine has no Git Bash, and the line is run by cmd and PowerShell only"),
        }
        found
    }

    /// What a shell did with a line: how it ended and what it said on each of its two streams.
    #[derive(Debug)]
    struct Ran {
        code: Option<i32>,
        said: String,
        complained: String,
    }

    impl Ran {
        fn quiet_and_well(&self) -> bool {
            self.code == Some(0) && self.said.is_empty() && self.complained.is_empty()
        }
    }

    /// The line run by `shell` with the report on its standard input; the program of a pane (`CURSIO_BIN`) is `pane`, or none.
    fn run(shell: &ShellKind, line: &str, pane: Option<&Path>) -> Ran {
        let mut command = shell.command(line);
        command.env_remove("CURSIO_BIN");
        if let Some(program) = pane {
            command.env("CURSIO_BIN", program);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap_or_else(|error| panic!("{} did not start: {error}", shell.name()));
        // A shell that runs nothing never reads it, and the pipe may be shut by then.
        let _ = child.stdin.take().unwrap().write_all(REPORT.as_bytes());
        let ended = child.wait_with_output().unwrap();
        Ran {
            code: ended.status.code(),
            said: String::from_utf8_lossy(&ended.stdout).trim().to_string(),
            complained: String::from_utf8_lossy(&ended.stderr).trim().to_string(),
        }
    }

    /// A program that keeps what it was run with and what it was told, as the one that a pane runs would be told by an agent, in `dir`, and the file of a server's socket beside it.
    fn recorder_in(dir: &Path) -> (PathBuf, PathBuf) {
        std::fs::create_dir_all(dir).unwrap();
        let program = dir.join("record.cmd");
        std::fs::write(&program, "@echo off\r\n>\"%~dp0words.txt\" echo %*\r\nfindstr \"^\" >\"%~dp0told.txt\"\r\n").unwrap();
        let socket = dir.join("cursio.sock");
        std::fs::write(&socket, "").unwrap();
        (program, socket)
    }

    /// What the recorder in `dir` kept (the words it was run with, and what it was told), which it forgets: nothing for a program that did not run.
    fn kept_in(dir: &Path) -> (String, String) {
        let kept = |file: &str| {
            let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default().trim().to_string();
            let _ = std::fs::remove_file(dir.join(file));
            text
        };
        (kept("words.txt"), kept("told.txt"))
    }

    /// Each shell asked at once (a start of PowerShell is half a second), and what is wrong with each of them, as lines.
    fn in_each(shells: &[ShellKind], check: impl Fn(&ShellKind) -> Vec<String> + Sync) -> Vec<String> {
        std::thread::scope(|scope| {
            let asked: Vec<_> = shells.iter().map(|shell| scope.spawn(|| check(shell))).collect();
            asked.into_iter().flat_map(|one| one.join().unwrap()).collect()
        })
    }

    /// Whether a program run with `words` and told `told` is what a pane's agent has done: the words of the hook, and the report.
    fn did_the_hook((words, told): &(String, String)) -> bool {
        words == "hook claude" && told == REPORT
    }

    /// The line of a pane's agent, and the line of an agent that may be outside one, in the shells: with the program of a pane there and not, and a server there and not.
    #[test]
    fn the_line_of_a_hook_is_run_alike_by_cmd_powershell_and_git_bash_and_says_nothing_where_it_has_nothing_to_run() {
        let scratch = crate::testkit::scratch::Scratch::new("hook-shells");
        let probe = recorder_in(&scratch.join("probe"));
        if hook_line_outside("claude", &probe.0.to_string_lossy(), &probe.1.to_string_lossy()).is_none() {
            println!("SKIPPED: the temporary folder {} is a place that the line does not take", scratch.display());
            return;
        }
        let gone = hook_line_outside("claude", r"C:\nonexistent\cursio.exe", r"C:\nonexistent\cursio.sock").unwrap();
        let pane_only = hook_line("claude");
        let faults = in_each(&shells(), |shell| {
            let mut faults = Vec::new();
            let name = shell.name();
            let dir = scratch.join(name.replace(' ', "-"));
            let (program, socket) = recorder_in(&dir);
            let outside = hook_line_outside("claude", &program.to_string_lossy(), &socket.to_string_lossy()).unwrap();
            // In a pane the program that `CURSIO_BIN` names is run with the words of the hook and is told the report, whichever of the two lines it is.
            for (which, line) in [("the line of a pane", &pane_only), ("the line that may be outside one", &outside)] {
                let ran = run(shell, line, Some(&program));
                let kept = kept_in(&dir);
                if !(ran.quiet_and_well() && did_the_hook(&kept)) {
                    faults.push(format!("{name}, {which}, in a pane: {ran:?}, the program kept {kept:?}"));
                }
            }
            // Outside a pane with no server to tell, nothing is run, nothing is said and the agent is not held up; Gemini CLI is told `{}`, which it wants from whoever runs the command.
            for (which, line) in [("the line of a pane", &pane_only), ("the line that may be outside one", &gone)] {
                let ran = run(shell, line, None);
                if !ran.quiet_and_well() || kept_in(&dir) != (String::new(), String::new()) {
                    faults.push(format!("{name}, {which}, outside a pane: {ran:?}"));
                }
            }
            let ran = run(shell, &hook_line("gemini"), None);
            if (ran.code, ran.said.as_str(), ran.complained.as_str()) != (Some(0), "{}", "") {
                faults.push(format!("{name}, Gemini CLI, outside a pane: {ran:?}"));
            }
            // Outside a pane with a server listening (its file is there, and so is the program) the program is run with the same words, and told the report.
            let ran = run(shell, &outside, None);
            let kept = kept_in(&dir);
            if !(ran.quiet_and_well() && did_the_hook(&kept)) {
                faults.push(format!("{name}, outside a pane with a server: {ran:?}, the program kept {kept:?}"));
            }
            faults
        });
        assert!(faults.is_empty(), "the line is not read alike:\n{}", faults.join("\n"));
    }

    /// A program and a socket in folders with the names that a person has: each is one word in every shell, or the line has no such place in it (the quotes of PowerShell, which the first test
    /// of this file holds out of it), so a name never makes the line fail where it should be quiet.
    #[test]
    fn a_place_that_a_person_names_is_one_word_in_each_shell() {
        let scratch = crate::testkit::scratch::Scratch::new("hook-names");
        let names = ["plain", "a b", "Zoë work", "Иван Петров", "a#b@c", "a{b}", "a,b=c+d~e", "a\u{a0}b", "a\u{2013}b", "it\u{2019}s", "it\u{2018}s", "say \u{201c}hi\u{201d}", "O'Neil", "'tis", "a''b'"];
        let shells = shells();
        // Every shell with every name at once: a start of a shell is most of a second, and there are three shells and a dozen names.
        let pairs: Vec<(&ShellKind, usize, &str)> = shells.iter().flat_map(|shell| names.iter().enumerate().map(move |(at, name)| (shell, at, *name))).collect();
        let faults: Vec<String> = std::thread::scope(|scope| {
            let scratch = &scratch;
            let asked: Vec<_> = pairs.into_iter().map(|(shell, at, name)| scope.spawn(move || place_is_one_word(shell, scratch, at, name))).collect();
            asked.into_iter().flat_map(|one| one.join().unwrap()).collect()
        });
        assert!(faults.is_empty(), "a place is not one word in every shell:\n{}", faults.join("\n"));
    }

    /// What is wrong with the line when a program and a socket stand in a folder called `name`, in `shell`: the program is run with the words of the hook, is told the report, and nothing is
    /// said. (That a line with no program in its place says nothing is the first test's, in each shell.)
    fn place_is_one_word(shell: &ShellKind, scratch: &Path, at: usize, name: &str) -> Vec<String> {
        let dir = scratch.join(shell.name().replace(' ', "-")).join(format!("{at} {name}"));
        let (program, socket) = recorder_in(&dir);
        let Some(line) = hook_line_outside("claude", &program.to_string_lossy(), &socket.to_string_lossy()) else {
            // A place that the line does not take: what is written is the line of a pane, which has no place in it.
            return Vec::new();
        };
        let ran = run(shell, &line, None);
        let kept = kept_in(&dir);
        if ran.quiet_and_well() && did_the_hook(&kept) {
            Vec::new()
        } else {
            vec![format!("{}, the place {name:?}: {ran:?}, the program kept {kept:?}", shell.name())]
        }
    }

    /// Why the line is the form it is: the line of one shell is not read by the others. Each of these was tried by hand and fails, outside a pane, in the shells that are named, which is also what
    /// shows that the runs above can tell a line that is noisy from one that is quiet.
    #[test]
    fn the_line_of_one_shell_is_not_read_by_the_others_and_so_is_not_the_line_of_a_hook() {
        let refused: [(&str, &str, &[&str]); 6] = [
            ("the line of cmd", r#"if defined CURSIO_BIN "%CURSIO_BIN%" hook claude"#, &["PowerShell", "Git Bash"]),
            ("the line of a bash", r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook claude"#, &["cmd", "PowerShell"]),
            ("the line of PowerShell", "if ($env:CURSIO_BIN) { & $env:CURSIO_BIN hook claude }", &["cmd", "Git Bash"]),
            ("the bare program of a pane", r#""$CURSIO_BIN" hook claude"#, &["cmd", "PowerShell", "Git Bash"]),
            // The line of cmd, started by `cmd` itself (all of it takes 0.18 s, where the line of the hook takes 0.6 s): with `/c` it is quiet in cmd and in PowerShell and not in a Git Bash,
            // which reads `/c` as a path, and with `//c`, which is what a Git Bash wants, it is quiet there and not in the others.
            ("the line of cmd with a launcher", r#"cmd /c "if defined CURSIO_BIN "%CURSIO_BIN%" hook claude""#, &["Git Bash"]),
            ("the line of cmd with a launcher for a bash", r#"cmd //c "if defined CURSIO_BIN "%CURSIO_BIN%" hook claude""#, &["cmd", "PowerShell"]),
        ];
        let faults = in_each(&shells(), |shell| {
            let mut faults = Vec::new();
            for (which, line, fails_in) in refused {
                if fails_in.contains(&shell.name()) && run(shell, line, None).quiet_and_well() {
                    faults.push(format!("{which} says nothing and ends well in {} outside a pane", shell.name()));
                }
            }
            faults
        });
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}
