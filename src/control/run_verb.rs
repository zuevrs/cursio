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
//! command is then a line of `cmd`, as it is a line of `sh` on a Mac. A pane whose shell is PowerShell is refused with the reason, and
//! the shells that read a line as `sh` does (a Git Bash) and every pane of another computer (`--machine`) are typed the script of `sh`.
//!
//! What comes back is what the pane SHOWED, not the program's raw bytes: no colours, a line longer than the pane is wide (110 columns for a
//! pane that no window has looked at) is broken at it, and a row has no spaces at its end. `Panes` is the four things that a run asks of
//! the session, so a test can give it a stand-in that runs the typed line with `sh` and no terminal.

use super::*;
#[cfg(any(windows, test))]
use crate::os_shell::{Dialect, dialect_of};
use std::sync::atomic::{AtomicU32, Ordering};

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
fn cmd_command_line(words: &[String]) -> String {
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
        return Err("run wants a command: cursio run [--timeout SECONDS] [--json] -- COMMAND [ARGUMENT...]".into());
    }
    if line.chars().any(|ch| ch.is_ascii_control()) {
        return Err("a command with a line break, a tab or another control character cannot be typed into a pane of cmd: the console would read it as a key".into());
    }
    Ok(format!("echo {}& {line} & echo(& echo {}& exit\r", Marks::carets(&marks.begin), Marks::carets(&marks.end)))
}

/// The command line of a run and what is typed into its pane, for the shell `shell` that the pane has: the line of `cmd` for `cmd`, the script of
/// `sh` for the shells that read a line as `sh` does, and for PowerShell a fault that says why nothing is typed (its line is not spelt yet, and
/// a line of `cmd` typed into it would run nothing and be waited for to the end of `--timeout`).
#[cfg(any(windows, test))]
fn line_for_shell(shell: &Path, words: &[String], marks: &Marks) -> Result<(String, String), String> {
    match dialect_of(shell) {
        Dialect::Cmd => {
            let command = cmd_command_line(words);
            let typed = typed_for_cmd(&command, marks)?;
            Ok((command, typed))
        }
        Dialect::PowerShell => Err(
            "cursio run types its line into the shell of the pane, and the shell of the panes here is PowerShell, which it does not spell for yet: \
             set SHELL to cmd.exe (or to a Git Bash) for the panes that Cursio starts"
                .into(),
        ),
        Dialect::Posix => Ok(posix_line(words, marks)),
    }
}

/// The command line of a run and what is typed into its pane where the shell reads a line as `sh` does: the script of `sh`.
fn posix_line(words: &[String], marks: &Marks) -> (String, String) {
    let command = crate::agents::command_line(words);
    let typed = typed_for(&command, marks);
    (command, typed)
}

/// The command line of a run and what is typed into its pane. Where the pane is of this computer and this one is a Windows, it is spelt for the
/// shell that the pane starts (`pty::user_shell`: the same question that the server answers for it); on a Mac, on Linux and for another computer's
/// pane (`--machine`: its shell is not this one's) it is the script of `sh`, as it always was.
fn line_for_the_pane(words: &[String], marks: &Marks) -> Result<(String, String), String> {
    #[cfg(windows)]
    if machine().is_none() {
        return line_for_shell(Path::new(&crate::pty::user_shell()), words, marks);
    }
    Ok(posix_line(words, marks))
}

/// What a command wrote, as it is found in the text of the pane.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Found {
    /// What stands between the marks, its last `MOST_OUTPUT` bytes at the most.
    pub output: String,
    /// What came first is left out: it was more than `MOST_OUTPUT`, or the pane had let go of it.
    pub truncated: bool,
    /// The code that the script printed after the second mark: none while that mark is not on the screen yet, and none for a pane of `cmd`, whose
    /// second mark has no code after it (`typed_for_cmd`).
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
}

/// `cursio run`.
pub(super) fn run_command(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--same-folder", "--json"], &["--timeout", "--cwd"])?;
    if args.words.is_empty() {
        return Err("run wants a command: cursio run [--timeout SECONDS] [--json] -- COMMAND [ARGUMENT...]".into());
    }
    let timeout = args.seconds(&["--timeout"])?;
    let marks = Marks::new(&nonce());
    let (command, typed) = line_for_the_pane(&args.words, &marks)?;
    let caller = env_pane();
    check_machine_parent_caps(caller)?;
    check_machine_power(caller, &[typed.as_str()])?;
    let mut line = connect(true)?;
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
    let pane = match server.launch(request) {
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
