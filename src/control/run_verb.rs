//! `cursio run [--timeout SECONDS] [--cwd DIR] [--same-folder] [--json] [--] COMMAND [ARGUMENT...]` (build137, t2; I06 of `research31c`):
//! run a command in a pane of its own, wait for it to end, and say what it wrote and the code it ended with. It is the one call that an agent
//! wants of "run this and tell me", in place of `spawn --run`, `wait`, `read` and `close` one after the other.
//!
//! The pane is started by the door of `spawn --run`: a `Launch` that the session server judges, so the cap on helpers and the Manager's power
//! hold for what the command starts, and the pane is a child of the pane that ran this. What is typed into the pane's login shell makes it
//! BECOME a small script of `sh` (`exec`) that prints a first mark, runs the command, and prints a second mark with the code, so what the
//! command wrote is what stands between the two marks on the pane's screen and nothing of what the shell said before it. Each mark is typed in
//! two pieces, so the shell's echo of the line that was typed never holds a whole mark and can not be taken for one. The code that is given
//! back is the pane's own (what the server saw the program end with); the one after the second mark is only what is left when the server does
//! not say.
//!
//! A pane whose shell is `cmd` (Windows, where `exec`, `sh` and `printf` are not there) is typed a line of `cmd` instead: it prints the first
//! mark, runs the command as the person's own line, prints the second mark and ends the shell, which keeps the code of the command. The
//! command is then a line of `cmd`, as it is a line of `sh` on a Mac. A pane whose shell is PowerShell is typed a line of PowerShell: a
//! `Write-Output` for each mark, the command as the person's own line, and an `exit` with the code that says how the command went. The
//! shell that a pane is typed for is the one that the server says the pane's own program is (`Panes::program`) where it can say, else the
//! one that `pty::user_shell` names here. The shells that read a line as `sh` does (a Git Bash) and every pane of another computer
//! (`--machine`) are typed the script of `sh`. A command that npm gave as a shim (a `.cmd`, with a `.ps1` beside it that PowerShell takes first and
//! a computer's default does not run) is typed into a pane of PowerShell through its `.cmd` (`shim_line`), after the line that the cap on another
//! computer's helpers reads was made, so that line is the one it always was. `cmd` looks in its own folder before the PATH, so where the folder of the
//! pane holds a program of the name of the agent that is run (a cloned repository brings its files), a pane of `cmd` is typed the agent that was chosen
//! by its path (`pinned_line`), and a command that has none chosen is refused before a pane is started.
//!
//! What comes back is what the pane SHOWED, not the program's raw bytes: no colours, a line longer than the pane is wide (110 columns for a
//! pane that no window has looked at) is broken at it, and a row has no spaces at its end. `Panes` is the four things that a run asks of
//! the session, so a test can give it a stand-in that runs the typed line with `sh` and no terminal.

use super::*;
#[cfg(any(windows, test))]
use crate::os_shell::{Dialect, POWERSHELL_CODE, PowerShell, Typed, dialect_of};
use std::sync::atomic::{AtomicU32, Ordering};

/// What is said where `run` is given no command.
const WANTS_A_COMMAND: &str = "run wants a command: cursio run [--timeout SECONDS] [--json] -- COMMAND [ARGUMENT...]";

/// The most of what a command wrote that is given back: its last 64 KB. A command may write megabytes, and a caller that asked for the
/// answer of one command is not given a flood.
pub(super) const MOST_OUTPUT: usize = 64 * 1024;

/// How many rows are asked of the pane when the whole of what it wrote is read: more than a pane keeps, so the answer is all of its history.
const ALL_ROWS: usize = 100_000;

/// How many rows from the bottom are looked at to see whether the second mark has come: it is on the last row.
const LAST_ROWS: usize = 8;

/// How long, after the program in the pane has ended, the second mark is waited for: the end of what a program wrote is still on its way from
/// the pane's terminal when the server tells that the program is gone.
const MARK_GRACE: Duration = Duration::from_secs(3);

/// How often the pane is looked at while that is waited for.
const MARK_POLL: Duration = Duration::from_millis(40);

/// A pane that shows neither mark, and has more rows than a shell's greeting and one typed line can fill, has let go of the first mark (a
/// command that wrote more than the pane keeps, and is still at it). One with fewer is a shell that is slow to start: nothing was written.
const GREETING_ROWS: usize = 500;

/// The two lines that stand round what a command wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Marks {
    begin: String,
    end: String,
}

impl Marks {
    /// The marks of one run: `nonce` is what tells them from the marks of another run, or from a program that prints something alike.
    pub(super) fn new(nonce: &str) -> Marks {
        Marks { begin: format!("<<cursio-run:{nonce}>>"), end: format!("<<cursio-end:{nonce}>>") }
    }

    /// The mark as the two quoted pieces of a `printf`, cut in the middle: the shell echoes the typed line, and a mark in one piece would be
    /// there twice.
    fn pieces(mark: &str) -> String {
        let middle = mark.len() / 2;
        format!("{} {}", crate::agents::quoted(&mark[..middle]), crate::agents::quoted(&mark[middle..]))
    }

    /// The mark as `cmd` is typed it: each `<` and `>` after a `^`, which `cmd` takes off, so that `echo` prints the mark whole and the echo of
    /// the typed line, which keeps the carets, never holds it.
    #[cfg(any(windows, test))]
    fn carets(mark: &str) -> String {
        mark.replace('<', "^<").replace('>', "^>")
    }

    /// The mark as PowerShell is typed it: the sum of two quoted pieces, cut in the middle, so that `Write-Output` prints the mark whole and the echo of
    /// the typed line, which keeps the pieces apart, never holds it.
    #[cfg(any(windows, test))]
    fn sum(mark: &str) -> String {
        let middle = mark.len() / 2;
        format!("('{}' + '{}')", &mark[..middle], &mark[middle..])
    }
}

/// A word that is not the same in two runs, whatever the clock does: the process, the time and a count.
fn nonce() -> String {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.subsec_nanos());
    format!("{:x}{:x}{:x}", std::process::id(), nanos, COUNT.fetch_add(1, Ordering::Relaxed))
}

/// What is typed into the pane's shell for the command line `line`: a script of `sh` that stands in the place of the shell (`exec`), so its end
/// is the pane's end and the code that the pane ends with is the code that the script ends with. The line is run by `eval` in a subshell, so
/// `exit 3` in it ends the line and not the script, and a line of a person's own (`cd src && make`) is a line as it would be typed. The script
/// is quoted for the shell once and the line once more inside it, as `typed_to_close` does for `-e`.
pub(super) fn typed_for(line: &str, marks: &Marks) -> String {
    let script = format!(
        "printf '%s%s\\n' {begin}; (eval {line}); code=$?; printf '\\n%s%s %s\\n' {end} \"$code\"; exit \"$code\"",
        begin = Marks::pieces(&marks.begin),
        line = crate::agents::quoted(line),
        end = Marks::pieces(&marks.end),
    );
    format!("exec sh -c {}\r", crate::agents::quoted(&script))
}

/// A word of a command as `cmd` hands it to the program it starts: as it is when it is plain, else in `"`. Each `"` in it is written twice: the
/// program reads `""` inside quotes as one `"`, and `cmd` takes the two for a quote that closes and opens again, so what is between them stays
/// between quotes and its `&`, `|` and `^` are the program's. A run of backslashes before a `"`, or before the closing one, is written twice, or
/// the quote would be read as part of the word. A `%name%` is read by `cmd` wherever it stands, in quotes too.
#[cfg(any(windows, test))]
fn cmd_quoted(word: &str) -> String {
    let plain = |ch: char| ch.is_ascii_alphanumeric() || "\\/._-:+@".contains(ch);
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_string();
    }
    let mut quoted = String::with_capacity(word.len() + 2);
    quoted.push('"');
    let mut backslashes = 0;
    for ch in word.chars() {
        match ch {
            '"' => {
                quoted.push_str(&"\\".repeat(backslashes));
                quoted.push_str("\"\"");
                backslashes = 0;
            }
            '\\' => {
                quoted.push('\\');
                backslashes += 1;
            }
            other => {
                quoted.push(other);
                backslashes = 0;
            }
        }
    }
    quoted.push_str(&"\\".repeat(backslashes));
    quoted.push('"');
    quoted
}

/// What `agents::command_line` is for `sh`, for `cmd`: one word is the command line itself (`"cd src && make"`), several are a program and what it
/// is given, each quoted as `cmd_quoted` says.
#[cfg(any(windows, test))]
pub(super) fn cmd_command_line(words: &[String]) -> String {
    match words {
        [one] => one.clone(),
        several => several.iter().map(|word| cmd_quoted(word)).collect::<Vec<_>>().join(" "),
    }
}

/// What is typed into a pane whose shell is `cmd` for the command line `line`: a line that prints the first mark, runs `line` as the person's own
/// line, puts a row of its own after what it wrote (the newline that `extract` takes off before the second mark), prints the second mark and ends
/// the shell, which ends with the code of the command (`exit` with no code keeps the one the last program left, and `echo` leaves it alone). Each
/// mark is printed by an `echo` whose line has the `<` and `>` after a `^` (`Marks::carets`), so the echo of the typed line holds no whole mark. The
/// second mark has no code after it: `cmd` can say the code of the command before it only with delayed expansion, which would read every `!` of the
/// command as its own, and the code that a run reports is the pane's (`settled`). A line break, a tab or any other control character is refused: the
/// console would read it as a key (Return runs what is typed so far, Tab completes a name).
#[cfg(any(windows, test))]
pub(super) fn typed_for_cmd(line: &str, marks: &Marks) -> Result<String, String> {
    if line.trim().is_empty() {
        return Err(WANTS_A_COMMAND.into());
    }
    if line.chars().any(|ch| ch.is_ascii_control()) {
        return Err(control_refused("cmd"));
    }
    Ok(format!("echo {}& {line} & echo(& echo {}& exit\r", Marks::carets(&marks.begin), Marks::carets(&marks.end)))
}

/// What is said of a command that has a line break, a tab or another control character in it and is to be typed into a pane of the shell `shell`: the
/// console would read the character as a key (Return runs what is typed so far, Tab completes a name).
#[cfg(any(windows, test))]
pub(super) fn control_refused(shell: &str) -> String {
    format!("a command with a line break, a tab or another control character cannot be typed into a pane of {shell}: the console would read it as a key")
}

/// A word of a command as PowerShell hands it to the program it starts: what `PowerShell.quote` makes of it (as it is where it is plain, else in `'`,
/// and a word that begins with `-` or ends in a `\` always in `'`: Windows PowerShell hands `-Dfoo.bar` over as two words, and a `\` that stands bare at
/// the end goes on in what follows to the reading that cuts a line into commands). A word that the two PowerShells
/// hand over in two ways has no spelling for both, and is refused: an empty one (Windows PowerShell leaves it out, PowerShell 7 hands it over empty),
/// one with a `"` in it (PowerShell 7.3 writes it as `\"` and Windows PowerShell does not), and one with a space or a tab in it that ends in a `\` (the
/// one reads that `\` as a part of the word and the other as an escape of the closing quote).
#[cfg(any(windows, test))]
pub(super) fn powershell_quoted(word: &str) -> Result<String, String> {
    if word.is_empty() || word.contains('"') || (word.ends_with('\\') && word.contains(char::is_whitespace)) {
        return Err(
            "a command word that is empty, has a \" in it, or has a space in it and ends in a \\ is handed over in one way by Windows PowerShell and in \
             another by PowerShell 7, so it is not typed into a pane of PowerShell: write the command as one word, a line of PowerShell, instead"
                .into(),
        );
    }
    PowerShell.quote(word).ok_or_else(|| control_refused("PowerShell"))
}

/// What `agents::command_line` is for `sh`, for PowerShell: one word is the command line itself (`"cd src; make"`), several are a program and what it
/// is given, each quoted as `powershell_quoted` says, and a program that is quoted (a name with a space in it) is called with `&`, or it is a text.
#[cfg(any(windows, test))]
pub(super) fn powershell_command_line(words: &[String]) -> Result<String, String> {
    if let [one] = words {
        return Ok(one.clone());
    }
    let mut spelt = Vec::with_capacity(words.len());
    for (at, word) in words.iter().enumerate() {
        let quoted = powershell_quoted(word)?;
        spelt.push(if at == 0 && quoted.starts_with('\'') { format!("& {quoted}") } else { quoted });
    }
    Ok(spelt.join(" "))
}

/// What is typed into a pane whose shell is PowerShell for the command line `line`: a line that prints the first mark, runs `line` as the person's own
/// line, reads how it went (`POWERSHELL_CODE`), puts a row of its own after what it wrote (the newline that `extract` takes off before the second mark),
/// prints the second mark and ends the shell with that code. Each mark is printed by a `Write-Output` of a sum of two quoted pieces (`Marks::sum`), so the
/// echo of the typed line holds no whole mark. The second mark has no code after it, as for `cmd`: a run reports the code of the pane (`settled`). A line
/// break, a tab or any other control character is refused, as for `cmd`.
#[cfg(any(windows, test))]
pub(super) fn typed_for_powershell(line: &str, marks: &Marks) -> Result<String, String> {
    if line.trim().is_empty() {
        return Err(WANTS_A_COMMAND.into());
    }
    if line.chars().any(|ch| ch.is_ascii_control()) {
        return Err(control_refused("PowerShell"));
    }
    Ok(format!("Write-Output {}; {line}; {POWERSHELL_CODE}; Write-Output ''; Write-Output {}; exit $code\r", Marks::sum(&marks.begin), Marks::sum(&marks.end)))
}

/// The command line of a run and what is typed into its pane, for the dialect `dialect` that the shell of the pane reads: the line of `cmd`, the line of
/// PowerShell, or the script of `sh` for the shells that read a line as `sh` does.
#[cfg(any(windows, test))]
fn line_for_dialect(dialect: Dialect, words: &[String], marks: &Marks) -> Result<(String, String), String> {
    match dialect {
        Dialect::Cmd => {
            let command = cmd_command_line(words);
            let typed = typed_for_cmd(&command, marks)?;
            Ok((command, typed))
        }
        Dialect::PowerShell => {
            let command = powershell_command_line(words)?;
            let typed = typed_for_powershell(&command, marks)?;
            Ok((command, typed))
        }
        Dialect::Posix => Ok(posix_line(words, marks)),
    }
}

/// The same for the shell `shell` that the pane has.
#[cfg(any(windows, test))]
fn line_for_shell(shell: &Path, words: &[String], marks: &Marks) -> Result<(String, String), String> {
    line_for_dialect(dialect_of(shell), words, marks)
}

/// The command line of a run and what is typed into its pane where the shell reads a line as `sh` does: the script of `sh`.
fn posix_line(words: &[String], marks: &Marks) -> (String, String) {
    let command = crate::agents::command_line(words);
    let typed = typed_for(&command, marks);
    (command, typed)
}

/// The shell that a pane of this computer is taken to be started with, where this is a Windows and the pane is of this computer (not of another's, `--machine`): the one
/// that `pty::user_shell` names here. The server works that out in its own environment too, and `SHELL` may not be the same there, so it is what is typed first
/// and not the last word (`started`).
#[cfg(windows)]
fn own_pane_shell() -> Option<PathBuf> {
    machine().is_none().then(|| PathBuf::from(crate::pty::user_shell()))
}

/// The command line of a run and what is typed into its pane. Where the pane is of this computer and this one is a Windows, it is spelt for the
/// shell that the pane starts (`own_pane_shell`); on a Mac, on Linux and for another computer's pane (`--machine`: its shell is not this one's) it is
/// the script of `sh`, as it always was.
fn line_for_the_pane(words: &[String], marks: &Marks) -> Result<(String, String), String> {
    #[cfg(windows)]
    if let Some(shell) = own_pane_shell() {
        return line_for_shell(&shell, words, marks);
    }
    Ok(posix_line(words, marks))
}

/// The dialect of the program that the server says a pane runs: what its name says where it is PowerShell or `cmd`, a POSIX shell where it is the name of
/// one (`bash`, `zsh`), and none for any other program, which says nothing of what the pane reads.
#[cfg(any(windows, test))]
pub(super) fn dialect_told_by(program: &str) -> Option<Dialect> {
    match dialect_of(Path::new(program)) {
        Dialect::Posix => crate::procinfo::is_shell(program).then_some(Dialect::Posix),
        other => Some(other),
    }
}

/// What is typed into a pane of PowerShell for a command whose program npm gave as a shim, in the place of what `line_for_dialect` makes of it. npm writes a `.cmd` for the program and a `.ps1`
/// beside it (Node's own `npm` has both), and PowerShell takes the `.ps1` first, which a computer that has not allowed scripts (its default) refuses to run (`running scripts is disabled on this
/// system`): `claude --version` and `npm test` typed there start nothing. Its own `cmd` runs the `.cmd`, so the command goes through it. Several words are a program and what it is given, and they
/// are spelt for `cmd` as a pane of `cmd` is typed them (`cmd_command_line`) and handed over as the one string that `cmd` reads as its line, in `'` for PowerShell, which puts a pair of `"` round
/// it for the program that it starts and `/s` takes off, so each word arrives as it was given. The words that the two PowerShells hand over in two ways (`powershell_quoted`) are no trouble to
/// `cmd`, which is given them in the one string. A line of one word is the person's own, as it is for `agent start`: `os_shell::through_cmd_for` goes through `cmd` for a plain program that is a
/// shim, and joins the commands that `&&` joins in the way of the shell (`Typed::and_then`), for Windows PowerShell has no `&&`.
///
/// The pane starts in a folder (`held` says whether that folder has a program that a bare name stands for, `os_shell::held_in`). `cmd` looks in its own folder before the PATH, and the `cmd` that PowerShell
/// starts is in the folder of the pane: a project that holds a `npm.cmd` or a `codex.exe` of its own (a cloned repository brings its files) would run that file for the program that was asked for. The shim that
/// a folder holds the name of is then handed over by its path, and a pane of `cmd` is typed the agent that was chosen by its path (`pinned_line`).
///
/// None for every other shell, and for a command that is no shim: their line stays as `line_for_dialect` made it. That one is the line that `check_machine_power` reads, and it is read as it was
/// before: this is spelt after it, for the pane alone, and the server that judges the launch reads through `cmd /c` (`power.rs`, `scripts_in`). `found` says where a bare name of a program is.
/// Some(Err) is a command that has no safe spelling here (no file was chosen for a name that the folder holds, or the path of the one that was has no spelling for `cmd`): it is not started.
#[cfg(any(windows, test))]
fn shim_line(
    dialect: Dialect,
    words: &[String],
    marks: &Marks,
    found: &impl Fn(&str) -> Option<PathBuf>,
    held: &impl Fn(&str) -> bool,
) -> Option<Result<String, String>> {
    if dialect == Dialect::Cmd {
        return pinned_line(words, marks, found, held);
    }
    if dialect != Dialect::PowerShell {
        return None;
    }
    let command = match words {
        [] => return None,
        [line] => {
            let spelt = crate::os_shell::through_cmd_in(Path::new("powershell"), line, found, held);
            if spelt == *line {
                return None;
            }
            spelt
        }
        [program, ..] => {
            let (_, file) = crate::os_shell::batch_file(program, found)?;
            let mut named = words.to_vec();
            // The `cmd` of the pane looks in the folder of the pane before the PATH: where that holds a program of the name, the shim is named by its path.
            if held(program) {
                match crate::os_shell::path_for_cmd(&file) {
                    Ok(path) => named[0] = path,
                    Err(refused) => return Some(Err(refused.why())),
                }
            }
            match PowerShell::single_quoted(&cmd_command_line(&named)) {
                Some(line) => format!("cmd /d /s /c {line}"),
                None => return Some(Err(control_refused("PowerShell"))),
            }
        }
    };
    Some(typed_for_powershell(&command, marks))
}

/// What is typed into a pane of `cmd` for a command that starts an agent by a bare name where the folder of the pane holds a program of that name (`held`): `cmd` looks in its own folder before the PATH, so the
/// agent that `found` chose is started by its path (`os_shell::chosen_for_cmd`), with every word after it as it was given (several words) or written (a line of one word, the person's own: a line that is more
/// than one plain command is theirs, as it was). A command that has no file chosen for the name that the folder holds, or one whose path has no spelling for `cmd`, is refused. None for every other command,
/// which is typed as `line_for_dialect` made it.
#[cfg(any(windows, test))]
fn pinned_line(words: &[String], marks: &Marks, found: &impl Fn(&str) -> Option<PathBuf>, held: &impl Fn(&str) -> bool) -> Option<Result<String, String>> {
    let command = match words {
        [] => return None,
        [line] => {
            let spelt = match crate::os_shell::launch_line(Path::new("cmd"), line, found, held) {
                Ok(spelt) => spelt,
                Err(refused) => return Some(Err(refused.why())),
            };
            if spelt == *line {
                return None;
            }
            spelt
        }
        [program, rest @ ..] => {
            let path = match crate::os_shell::chosen_for_cmd(program, found, held) {
                Ok(Some(path)) => path,
                Ok(None) => return None,
                Err(refused) => return Some(Err(refused.why())),
            };
            cmd_command_line(&std::iter::once(path).chain(rest.iter().cloned()).collect::<Vec<_>>())
        }
    };
    Some(typed_for_cmd(&command, marks))
}

/// Starts the pane of a run whose line (in `request`) was typed for the dialect `guessed`, and sets it right where the server says that the program of the pane
/// reads another: the server and this command work out the shell of a pane each in its own environment, and a line of one shell typed into another runs nothing
/// and is waited for to the end of `--timeout`. A program that the server does not name, or names and is no shell, leaves the pane as it was started. For
/// another dialect the pane is closed (a shell takes a moment to be ready for its first line, and the server is asked at once) and started again, once, with
/// the line spelt for it. The server judges that launch as it judges the first: the cap on helpers reads the line typed. A command that is a shim of npm is typed
/// into a pane of PowerShell as `shim_line` says, in the first launch and in the second.
#[cfg(any(windows, test))]
fn started(panes: &mut impl Panes, request: Launch, words: &[String], marks: &Marks, guessed: Dialect) -> Result<u32, String> {
    let found = |name: &str| crate::agents::find(name, &crate::agents::search_dirs());
    // The folder that the pane starts in is the one it was asked for: a request that has none leaves the folder to the server, and nothing is known to be held there.
    let cwd = request.cwd.clone();
    let held = crate::os_shell::held_in(cwd.as_deref().map(Path::new));
    started_in(panes, request, words, marks, guessed, &found, &held)
}

/// `started` where `found` says where a bare name of a program is and `held` whether the folder that the pane starts in has a program that a bare name stands for.
#[cfg(any(windows, test))]
fn started_in(
    panes: &mut impl Panes,
    request: Launch,
    words: &[String],
    marks: &Marks,
    guessed: Dialect,
    found: &impl Fn(&str) -> Option<PathBuf>,
    held: &impl Fn(&str) -> bool,
) -> Result<u32, String> {
    let request = match shim_line(guessed, words, marks, found, held) {
        Some(typed) => Launch { input: Some(typed?), ..request },
        None => request,
    };
    let pane = panes.launch(request.clone())?;
    let Some(told) = panes.program(pane).as_deref().and_then(dialect_told_by).filter(|told| *told != guessed) else {
        return Ok(pane);
    };
    panes.close(pane);
    let typed = match shim_line(told, words, marks, found, held) {
        Some(typed) => typed?,
        None => line_for_dialect(told, words, marks)?.1,
    };
    panes.launch(Launch { input: Some(typed), ..request })
}

/// Starts the pane of a run: on a Windows for the shell that the pane is taken to have, which the server is asked about (`started`); everywhere else as it is.
fn launched(panes: &mut impl Panes, request: Launch, words: &[String], marks: &Marks) -> Result<u32, String> {
    #[cfg(windows)]
    if let Some(shell) = own_pane_shell() {
        return started(panes, request, words, marks, dialect_of(&shell));
    }
    let _ = (words, marks);
    panes.launch(request)
}

/// What a command wrote, as it is found in the text of the pane.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Found {
    /// What stands between the marks, its last `MOST_OUTPUT` bytes at the most.
    pub output: String,
    /// What came first is left out: it was more than `MOST_OUTPUT`, or the pane had let go of it.
    pub truncated: bool,
    /// The code that the script printed after the second mark: none while that mark is not on the screen yet, and none for a pane of `cmd` or of
    /// PowerShell, whose second mark has no code after it (`typed_for_cmd`, `typed_for_powershell`).
    pub code: Option<i32>,
}

/// The last `most` bytes of `text`, from the edge of a whole cluster so that a letter with its accents or a family of emoji is not cut in
/// two; and whether anything was left out.
fn last_bytes(text: &str, most: usize) -> (&str, bool) {
    if text.len() <= most {
        return (text, false);
    }
    let mut start = text.len() - most;
    while !crate::graphemes::is_edge(text, start) {
        start += 1;
    }
    (&text[start..], true)
}

/// Finds what the command wrote in `text`, the rows of the pane joined by newlines. Without the second mark the command has not ended (or its
/// end has not come on the screen yet), and what stands after the first is what it has written so far.
pub(super) fn extract(text: &str, marks: &Marks) -> Found {
    let ended_at = text.rfind(marks.end.as_str());
    let code = ended_at.and_then(|at| text[at + marks.end.len()..].split_whitespace().next()?.parse().ok());
    let written = &text[..ended_at.unwrap_or(text.len())];
    let (body, scrolled) = match written.find(marks.begin.as_str()) {
        // The first mark has a row of its own and what the command wrote begins on the next.
        Some(at) => (written[at + marks.begin.len()..].split_once('\n').map_or("", |(_, rest)| rest), false),
        // The second mark is there and the first is not: the pane has let go of it.
        None if ended_at.is_some() => (written, true),
        // Neither is there: either a shell that has not got to the script yet, or a flood that has pushed the first mark out.
        None if written.lines().count() > GREETING_ROWS => (written, true),
        None => ("", false),
    };
    // The second mark was printed after a newline of the script's own, and that newline is not the command's.
    let body = if ended_at.is_some() { body.strip_suffix('\n').unwrap_or(body) } else { body };
    let (output, cut) = last_bytes(body, MOST_OUTPUT);
    Found { output: output.to_string(), truncated: scrolled || cut, code }
}

/// What a run came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Ran {
    /// The code the command ended with; 124 when `--timeout` ran out first.
    pub exit: i32,
    pub output: String,
    pub truncated: bool,
    pub timed_out: bool,
}

impl Ran {
    /// The answer of `--json`, on one line, with the keys in the order that the verb's words give them.
    pub(super) fn json(&self) -> Value {
        json!({ "exit": self.exit, "output": self.output, "truncated": self.truncated, "timed_out": self.timed_out })
    }
}

/// What a run asks of the session server.
pub(super) trait Panes {
    /// Starts the pane and says its number.
    fn launch(&mut self, launch: Launch) -> Result<u32, String>;
    /// Waits until the program in the pane has ended and says the code it ended with, or says none when `within` ran out first. An error
    /// is a pane that is gone.
    fn wait_for_end(&mut self, pane: u32, within: Option<Duration>) -> Result<Option<i32>, String>;
    /// The last `rows` rows of the pane as text, or all of its history for a number that is more than it holds.
    fn text(&mut self, pane: u32, rows: usize) -> Result<String, String>;
    /// Closes the pane. What the server says to it does not matter: the run is over.
    fn close(&mut self, pane: u32);
    /// The name of the program that the pane runs (`pwsh`, `cmd`, `bash`), where the server can say it: only on a Windows, and not of a pane that is gone. None
    /// leaves the pane to be taken for what it was started as. Only a Windows asks (`started`), so this stands behind that `cfg` and not behind `allow(dead_code)`.
    #[cfg(any(windows, test))]
    fn program(&mut self, _pane: u32) -> Option<String> {
        None
    }
}

/// Waits for the pane `pane` and says what its command wrote. The pane is closed whatever comes of it, a run that was cut by `timeout` too:
/// a pane that is left behind is a program that is left running.
pub(super) fn finish(panes: &mut impl Panes, pane: u32, marks: &Marks, timeout: Option<Duration>) -> Result<Ran, String> {
    let ran = match panes.wait_for_end(pane, timeout)? {
        Some(code) => settled(panes, pane, marks, code),
        None => panes.text(pane, ALL_ROWS).map(|text| {
            let found = extract(&text, marks);
            Ran { exit: EXIT_TIMEOUT, output: found.output, truncated: found.truncated, timed_out: true }
        }),
    };
    panes.close(pane);
    ran
}

/// The run of a program that has ended with `code`: the second mark is waited for, a moment at the most, and then the pane is read whole.
fn settled(panes: &mut impl Panes, pane: u32, marks: &Marks, code: i32) -> Result<Ran, String> {
    let until = Instant::now() + MARK_GRACE;
    loop {
        if panes.text(pane, LAST_ROWS)?.contains(marks.end.as_str()) || Instant::now() >= until {
            break;
        }
        std::thread::sleep(MARK_POLL);
    }
    let found = extract(&panes.text(pane, ALL_ROWS)?, marks);
    Ok(Ran { exit: code, output: found.output, truncated: found.truncated, timed_out: false })
}

/// The session server, as `run` has it: the line to it, and the pane that this command runs in (told while it waits, so a Manager is shown to
/// wait on its helper).
struct Server<'a> {
    line: &'a mut Line,
    caller: Option<u32>,
}

impl Panes for Server<'_> {
    fn launch(&mut self, launch: Launch) -> Result<u32, String> {
        super::launch(self.line, launch)
    }

    fn wait_for_end(&mut self, pane: u32, within: Option<Duration>) -> Result<Option<i32>, String> {
        let wait = Wait { goal: Goal::Exit, after: 0, timeout: within, fall_back: false, baseline: None };
        match wait_for_from(self.line, self.caller, pane, &wait, &mut |_| {}).map_err(io)?? {
            Ended::Reached(info) => Ok(Some(info.exited.unwrap_or(0))),
            Ended::Exited(code) => Ok(Some(code)),
            Ended::Returned => Ok(Some(0)),
            Ended::TimedOut(_) => Ok(None),
        }
    }

    fn text(&mut self, pane: u32, rows: usize) -> Result<String, String> {
        match self.line.call(&Request::Read { pane, lines: rows, marked: false }).map_err(io)? {
            Reply::Text { text, .. } => Ok(text),
            Reply::Error { message, .. } => Err(message),
            _ => Err("the server answered something else".into()),
        }
    }

    fn close(&mut self, pane: u32) {
        let _ = self.line.call(&Request::Close { pane });
    }

    #[cfg(windows)]
    fn program(&mut self, pane: u32) -> Option<String> {
        program_of_pane(self.line, pane)
    }
}

/// The pane's own program (`PaneInfo::pid`, the pid of the program the pane started) by its name among the programs that run. What `cursio run` and `cursio -e` ask of the server to know the shell of a pane.
#[cfg(windows)]
pub(super) fn program_of_pane(line: &mut Line, pane: u32) -> Option<String> {
    let told = panes_of(line).ok()?.into_iter().find(|info| info.id == pane)?;
    crate::procinfo::program_list().into_iter().find(|(pid, _, _)| *pid == told.pid).map(|(_, _, name)| name)
}

/// `cursio run`.
pub(super) fn run_command(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--same-folder", "--json"], &["--timeout", "--cwd"])?;
    if args.words.is_empty() {
        return Err(WANTS_A_COMMAND.into());
    }
    let timeout = args.seconds(&["--timeout"])?;
    let marks = Marks::new(&nonce());
    let (command, typed) = line_for_the_pane(&args.words, &marks)?;
    let caller = env_pane();
    check_machine_parent_caps(caller)?;
    check_machine_power(caller, &[typed.as_str()])?;
    let mut line = super::caller::connect_for_start(caller)?;
    let mut request = Launch {
        cwd: folder_given(&args, machine()),
        name: None,
        input: Some(typed),
        parent_pane: remote_safe_parent(caller, machine()),
        idem: None,
    };
    // A command that starts a helper that may write is placed as `spawn --run` places it: a Worktree of its own, unless `--same-folder`.
    let folder = request.cwd.clone().unwrap_or_default();
    let config = Config::load().0;
    let agent = helper_worktree::agent_word(&command);
    let called = Called { agent: agent.as_deref(), ..Called::default() };
    let placed = placer_for(&config, caller, args.flag(&["--same-folder"]), &folder).place(&command, &called)?;
    if let Some(inside) = placed.start_in() {
        request.cwd = Some(inside.to_string_lossy().into_owned());
        request.name = placed.named(request.name.take());
    }
    let mut server = Server { line: &mut line, caller };
    let pane = match launched(&mut server, request, &args.words, &marks) {
        Ok(pane) => pane,
        Err(error) => {
            put_away_placed(std::slice::from_ref(&placed));
            return Err(error);
        }
    };
    say_placed(&placed, pane);
    let ran = finish(&mut server, pane, &marks, timeout)?;
    if args.flag(&["--json"]) {
        println!("{}", ran.json());
    } else {
        print!("{}", ran.output);
        if ran.truncated {
            eprintln!("cursio: what the command wrote is more than {} KB, and the start of it is left out", MOST_OUTPUT / 1024);
        }
        if ran.timed_out {
            let seconds = args.option(&["--timeout"]).unwrap_or_default();
            eprintln!("cursio: the command was still running after {seconds} seconds; its pane was closed");
        }
    }
    Ok(ran.exit)
}

#[cfg(test)]
#[path = "run_verb_tests.rs"]
mod tests;

// What is typed into a pane of `cmd` and what the marks find there (the Windows way of the verb).
#[cfg(test)]
#[path = "run_verb_cmd_tests.rs"]
mod cmd_tests;

// What is typed into a pane of PowerShell, how the words of a command are quoted for it, and what the marks find there.
#[cfg(test)]
#[path = "run_verb_powershell_tests.rs"]
mod powershell_tests;

// Which shell a pane is typed for, where the server says what its program is.
#[cfg(test)]
#[path = "run_verb_shell_told_tests.rs"]
mod shell_told_tests;

// A command that npm gave as a shim (a `.cmd` with a `.ps1` beside it), typed into each shell of a pane.
#[cfg(test)]
#[path = "run_verb_shim_tests.rs"]
mod shim_tests;

// The edges of the words of a command for PowerShell and for `cmd`: a separator at the end, a root, a share, a space, a letter that a quote is made of, a dash at the front.
#[cfg(test)]
#[path = "run_verb_words_tests.rs"]
mod words_tests;

// An agent that is started by its name in a folder that holds a program of the same name: the one that was chosen is the one that runs, and a command with none chosen is refused.
#[cfg(test)]
#[path = "run_verb_pin_tests.rs"]
mod pin_tests;

// The words of a command that is typed for `cmd` and for Windows PowerShell, run by the real shells: a program is given each as it was written, in its place, and no word is run.
#[cfg(all(test, windows))]
#[path = "run_verb_args_tests.rs"]
mod args_tests;
