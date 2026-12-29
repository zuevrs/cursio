//! A Thread whose agent program has ended: it stays where it is, read-only, and says so in one line with the way on.
//!
//! The program behind a Thread (`cursio acp` and the agent it runs) can end under it: it crashes, it is killed, it leaves, or it was
//! never there. The pane keeps the Thread (what was said, the place in the list, the files that were touched) and draws a band where
//! the field was: what happened in one line (`ended_line`, no command line in it: the program's own words are on the screen of the
//! pane, in the Terminal), and the way on. The band is `States::band`; what its buttons ask of the window is `Way`.
//!
//! This file is the one place that knows what an ended Thread looks like: `Ended` is how it ended, `exit_code_in` reads the code
//! from what the engine said, and the rest is the band.

use super::*;
use crate::acp::names_an_unknown_word;
use crate::adapters::Reason;
use crate::welcome::Agent;

/// Why the program behind a Thread is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It ran and is gone: it crashed, was killed, or left.
    Stopped,
    /// It was never there: its command was not found.
    NotInstalled,
    /// It never came up: the engine gave up on its start for taking too long (`is_start_timeout`, build240, his A710). The band says that it did not start in
    /// time, and its button is `Try again`: there is nothing of the person's to resume, for no word was said in it.
    TimedOut,
    /// It never came up: the adapter that it goes through could not be put on this computer, for a cause that `npx` would meet again (`adapters::Reason`: the certificate of the
    /// network is not trusted, no network, a proxy that wants a sign-in, a registry that refuses), and the start ended at once with it (`adapters::reason_in_note`). The band says
    /// why in plain words and what to do (`adapter_words`), and its button is `Try again`, as for a start that was given up on.
    NotReady(Reason),
    /// It never came up: the agent answered the request for a NEW session with an error of its own (the engine's `no session: ...`, `refused_in`), as Devin does with `No allowed model
    /// available` when what it signs in with lists no model. There is no session to go back to, so the band says the cause in plain words (`refused_line`), keeps the agent's own words behind
    /// `Details`, and its button is `Try again`, as for a start that was given up on. A session that was asked for by its id and refused is another thing (`did_not_open`, its own card).
    Refused,
    /// It never came up: the pane that was to run the Thread could not be started, or ended before the program said a word (`Terminal::thread_not_started`). The server could not run the
    /// shell (a program that is not there, the person's limit of programs spent) and said why in the pane, or the shell died at once, and nothing else ends such a Thread: no command of a
    /// shell is over, for no shell ran it. The band says that it did not start and why in the server's words (`not_started_line`), and its button is `Try again`, as for a start that was given up on.
    NotStarted,
}

impl Why {
    /// Whether the start never came up and there is nothing of the person's to resume, for no word was said in it: the band's button is `Try again`.
    pub fn is_a_start(self) -> bool {
        matches!(self, Why::TimedOut | Why::NotReady(_) | Why::Refused | Why::NotStarted)
    }
}

/// How the program behind a Thread ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The exit code, when it is known: the engine tells it of the agent, the shell of the program in the pane.
    pub code: Option<i32>,
    pub why: Why,
}

impl Ended {
    pub fn stopped(code: Option<i32>) -> Ended {
        Ended { code, why: Why::Stopped }
    }
}

/// The one line of the band: `Claude Code stopped`, with ` (exit code N)` only where the code is known and is not 0, and the cause in a word where the code is the one that a signal leaves
/// (`Claude Code crashed (exit code 139)`: `signalled`), `Claude Code is not installed` for a program that was not found and `Claude Code did not start in time` for one that was
/// given up on. No command line, and no path.
pub fn ended_line(agent: &str, code: Option<i32>, why: Why) -> String {
    let agent = match agent.trim() {
        "" => tr!("The agent"),
        named => named,
    };
    match why {
        Why::NotInstalled => tr_f!("{agent} is not installed", agent = agent),
        Why::TimedOut => did_not_start_line(agent),
        Why::NotReady(reason) => adapter_words::line(agent, reason),
        Why::Refused | Why::NotStarted => tr_f!("{agent} did not start", agent = agent),
        Why::Stopped => match code.filter(|code| *code != 0) {
            Some(code) => {
                let number = crate::acp::exit_words(code);
                match signalled(code) {
                    Some(Signalled::Interrupted) => tr_f!("{agent} was interrupted (exit code {code})", agent = agent, code = number),
                    Some(Signalled::Killed) => {
                        tr_f!("{agent} was stopped by the system, often for lack of memory (exit code {code}). Close other programs and try again", agent = agent, code = number)
                    }
                    Some(Signalled::ShutDown) => tr_f!("{agent} was shut down (exit code {code})", agent = agent, code = number),
                    Some(Signalled::Crashed) => tr_f!("{agent} crashed (exit code {code})", agent = agent, code = number),
                    Some(Signalled::BadInstruction) => {
                        tr_f!("{agent} crashed, often because its program is built for another kind of chip (exit code {code})", agent = agent, code = number)
                    }
                    Some(Signalled::MemoryFault) => tr_f!("{agent} crashed on a bad memory access (exit code {code})", agent = agent, code = number),
                    Some(Signalled::BadSum) => tr_f!("{agent} crashed on a calculation error (exit code {code})", agent = agent, code = number),
                    None => tr_f!("{agent} stopped (exit code {code})", agent = agent, code = number),
                }
            }
            None => tr_f!("{agent} stopped", agent = agent),
        },
    }
}

/// How a program ended that the number of its exit code says: the code that a shell gives to a program that a signal ended is 128 and the number of the signal, and a program that handles
/// its own Ctrl-C ends with the same. The cause in a word is what a person can use where `exit code 137` is not (`ended_line`); any other code says nothing of the cause.
enum Signalled {
    /// SIGINT: the person's Ctrl-C reached it.
    Interrupted,
    /// SIGKILL: ended without a word, which the system does to a program that takes all of the memory. The line says that and what a person can try, for it is the end that a
    /// person meets most.
    Killed,
    /// SIGTERM: asked to end, by a `kill` or by the computer shutting down.
    ShutDown,
    /// SIGABRT and SIGSEGV: it fell over.
    Crashed,
    /// SIGILL: the chip met an instruction that it cannot run, as a build for another chip does.
    BadInstruction,
    /// SIGBUS: it reached memory that is not there. The signal is 7 on Linux and 10 on macOS, so the codes are 135 and 138; of the other meanings that each has on the other system
    /// (an emulator trap, a user signal) neither ends a program that a person started.
    MemoryFault,
    /// SIGFPE: it did a sum that cannot be done, such as a division by zero.
    BadSum,
}

fn signalled(code: i32) -> Option<Signalled> {
    Some(match code {
        130 => Signalled::Interrupted,
        137 => Signalled::Killed,
        143 => Signalled::ShutDown,
        134 | 139 => Signalled::Crashed,
        132 => Signalled::BadInstruction,
        135 | 138 => Signalled::MemoryFault,
        136 => Signalled::BadSum,
        _ => return None,
    })
}

/// The line of the band of a start that the agent refused (`Why::Refused`): our own sentence for what it said where the table of causes knows it (Devin's `No allowed model available` says that
/// it has no model that may be used and where to go: its own screen), and for words that no row knows, that it did not start. What it said is behind `Details` in both (`ended_details_in`).
pub fn refused_line(agent: &str, said: &str) -> String {
    let line = super::reason_line(agent.trim(), said);
    if line == tr!(errors_form::say::STOPPED) { ended_line(agent, None, Why::Refused) } else { line }
}

/// The words that the window puts in the log of a Thread whose pane could not be started (`tell_not_started`): the engine's note of an end, in the engine's shape, so that the one place that reads
/// how a Thread ended reads this too. It is no sentence of the window's: the band says it in `not_started_line`, and these are English in every language.
const NOT_STARTED_NOTE: &str = "the pane could not be started";

/// What the server said of a pane that it could not start, as the band says it after `could not be started:`: the words after the `cannot start ` that `pty::spawn_shell` begins its refusal
/// with (`/bin/zsh: there are too many programs running`: which program, and why), and any other words whole. Blank where it said nothing.
fn cause_of_refused_start(message: &str) -> &str {
    let message = message.trim();
    message.strip_prefix("cannot start ").unwrap_or(message).trim()
}

/// Puts into the log of a Thread whose pane ended before its program said a word, the note that says its pane could not be started and why (`message` is what the server said of the pane,
/// and may be none). `end_thread` and `ended_from_log` then read it as `Why::NotStarted`. A log that already says so is left as it is.
pub fn tell_not_started(log: &mut ChatLog, message: &str) {
    if not_started_in(log).is_some() {
        return;
    }
    let cause = cause_of_refused_start(message);
    let text = if cause.is_empty() { NOT_STARTED_NOTE.to_string() } else { format!("{NOT_STARTED_NOTE}: {cause}") };
    log.apply(crate::chat::Event::Note { text, bad: true });
}

/// The cause that the log says its pane could not be started for (`tell_not_started`): `Some("")` where it said none, and none where the log does not say so at all.
pub fn not_started_in(log: &ChatLog) -> Option<&str> {
    log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => not_started_cause(text),
        _ => None,
    })
}

/// The cause in a note that `tell_not_started` made, and none for any other text.
fn not_started_cause(text: &str) -> Option<&str> {
    let rest = text.trim().strip_prefix(NOT_STARTED_NOTE)?;
    match rest.strip_prefix(": ") {
        Some(cause) => Some(cause.trim()),
        None => rest.is_empty().then_some(""),
    }
}

/// The line of the band of a Thread whose pane could not be started (`Why::NotStarted`): `Claude Code could not be started: /bin/zsh: there are too many programs running`, with the
/// cause as the server said it, and `Claude Code did not start` where it said none. `cause` is what `not_started_in` found.
pub fn not_started_line(agent: &str, cause: Option<&str>) -> String {
    match cause.map(str::trim).filter(|cause| !cause.is_empty()) {
        Some(cause) => {
            let agent = match agent.trim() {
                "" => tr!("The agent"),
                named => named,
            };
            tr_f!("{agent} could not be started: {said}", agent = agent, said = cause)
        }
        None => ended_line(agent, None, Why::NotStarted),
    }
}

/// The folder that a Thread was asked to start in when its program ended before it said a word, and that folder is no folder: a pane whose folder is not there is started where the server is
/// (`pty::spawn` leaves it out), so the agent that stops at once says nothing the window can read of it, and the band told `stopped (exit code 2)` and no more. `asked` is the folder the
/// pane was asked to start in (`Terminal::asked_in`) and `heard` whether its program ever spoke: one that did said its own folder, which is `States::folder_gone`'s other way.
pub fn asked_folder_gone(asked: Option<&std::path::Path>, heard: bool) -> Option<std::path::PathBuf> {
    asked.filter(|folder| !heard && !folder.is_dir()).map(std::path::Path::to_path_buf)
}

/// Whether the lines that a program printed as it ended say that the launcher of its script found no Node.js: `env: node: No such file or directory` (the `env` of a Mac),
/// `/usr/bin/env: 'node': No such file or directory` (GNU), `sh: 1: node: not found`, `bash: node: command not found`, `zsh: command not found: node`. An agent that npm put on the
/// computer (Gemini CLI, Grok, dsh, OpenCode) starts with a line that asks `env` for `node`, so where Node.js was taken away afterwards the program is there and ends with 127 and one of
/// these lines, and the band said only `stopped (exit code 127)`. `node` has to stand alone between the colons: `ENOENT: no such file or directory, open '.../node_modules/x'` is a file
/// that is missing, and not Node.js.
pub fn says_no_node(lines: &[String]) -> bool {
    says_no_program("node", lines)
}

/// Whether the lines that a program printed as it ended say that the launcher of its script found no Bun, in the words of `says_no_node` with `bun` where they have `node`: omp is a script that Bun runs
/// (`#!/usr/bin/env bun`), so where Bun is off the PATH of the pane the program is there and ends with 127 and one of these lines, and the band said only `omp stopped (exit code 127)`. The line of a
/// Bun that is there and too old is another (`acp::omp_bun`).
pub fn says_no_bun(lines: &[String]) -> bool {
    says_no_program("bun", lines)
}

/// Whether one of `lines` says that a launcher asked for the program `name` and did not find it: `name` has to stand alone between the colons (a path that has it in a folder's name, a word that only begins with it
/// and a module that is missing are none of it) with the shell's words for a program that is not there.
fn says_no_program(name: &str, lines: &[String]) -> bool {
    lines.iter().any(|line| {
        let lower: String = line.to_lowercase().chars().filter(|ch| !matches!(ch, '\'' | '"' | '`' | '\u{2018}' | '\u{2019}')).collect();
        let parts: Vec<&str> = lower.split(':').map(str::trim).collect();
        parts.contains(&name) && parts.iter().any(|part| matches!(*part, "no such file or directory" | "command not found" | "not found"))
    })
}

/// Whether a program that was up ended because its launcher found no Node.js: it ended with 127 after it printed the line that says so (`says_no_node`). `details` is what `ended_details_in` read.
fn lost_node(ended: &Ended, details: &[String]) -> bool {
    ended.why == Why::Stopped && ended.code == Some(127) && says_no_node(details)
}

/// Whether a program that was up ended because its launcher found no Bun: it ended with 127 after it printed the line that says so (`says_no_bun`). `details` is what `ended_details_in` read.
fn lost_bun(ended: &Ended, details: &[String]) -> bool {
    ended.why == Why::Stopped && ended.code == Some(127) && says_no_bun(details)
}

/// The line that puts Node.js on this computer, for the band of a Thread whose program ended because its launcher found none (`lost_node`): typed into a new tab and never run, as the card of
/// an adapter whose `npx` is gone has it (`plan::node_install_line`). None for any other end, for a Thread of another computer, and where Homebrew is not: the words then name the address only.
pub fn node_way(ended: &Ended, details: &[String], local: bool) -> Option<&'static str> {
    if !local || !lost_node(ended, details) {
        return None;
    }
    crate::welcome::plan::node_install_line()
}

/// `node_way` looking for Homebrew in the folders it is given, so that a test is one computer's and not the one it runs on.
#[cfg(any(test, test_support))]
pub fn node_way_in(ended: &Ended, details: &[String], local: bool, dirs: &[std::path::PathBuf]) -> Option<&'static str> {
    if !local || !lost_node(ended, details) {
        return None;
    }
    crate::welcome::plan::node_install_line_in(dirs)
}

/// Whether the band of a Thread whose program ended because its launcher found no Node.js (`lost_node`) offers the official page of Node.js (`Open nodejs.org`), which is the way on where
/// `node_way` has no line to type: a Thread of this computer on a computer without Homebrew. Never for any other end, and never for a Thread of another computer, whose browser this is not.
pub fn node_page_way(ended: &Ended, details: &[String], local: bool) -> bool {
    local && lost_node(ended, details) && crate::welcome::plan::node_install_line_known() == Some(None)
}

/// `node_page_way` looking for Homebrew in the folders it is given, so that a test is one computer's and not the one it runs on.
#[cfg(any(test, test_support))]
pub fn node_page_way_in(ended: &Ended, details: &[String], local: bool, dirs: &[std::path::PathBuf]) -> bool {
    local && lost_node(ended, details) && crate::welcome::plan::node_install_line_in(dirs).is_none()
}

/// The first line of the band of a Thread whose program stopped: `ended_line`, except that a program that ended with 127 after it printed that it found no Node.js says what is missing
/// (`plan::node_words`, the sentence of the card of an adapter whose `npx` is gone), and one that printed that it found no Bun says so (`plan::bun_words`), where the line was `stopped (exit code 127)`
/// and the cause stood behind `Details`. A program that ended on its own, with no signal to say why, and printed what a row of the table of causes knows says that cause in the table's words
/// (`printed_cause`: `Claude Code stopped: This network could not find Claude's servers`), as a Thread that did not open does; the code of the end is behind `Details` with the rest of what it printed.
/// `details` is what `ended_details_in` read.
pub fn stopped_line(agent: &str, ended: &Ended, details: &[String]) -> String {
    if lost_node(ended, details) {
        let agent = match agent.trim() {
            "" => tr!("the agent"),
            named => named,
        };
        return crate::welcome::plan::node_words(&[agent]);
    }
    if lost_bun(ended, details) {
        let agent = match agent.trim() {
            "" => tr!("the agent"),
            named => named,
        };
        return crate::welcome::plan::bun_words(agent);
    }
    if ended.why == Why::Stopped
        && ended.code.is_none_or(|code| signalled(code).is_none())
        && let Some(cause) = printed_cause(agent, details)
    {
        let agent = match agent.trim() {
            "" => tr!("The agent"),
            named => named,
        };
        return tr_f!("{agent} stopped: {cause}", agent = agent, cause = cause);
    }
    ended_line(agent, ended.code, ended.why)
}

/// What the lines that a program printed as it ended say of the cause, as the one sentence that the table of causes has for it (`reason_line`, which names the servers of an agent that has some where the
/// words are of the road to them). None where it printed nothing, where no row knows it, where its words say nothing a person can use, and where the sentence is about the agent's own Thread and names
/// it already (`stopped:` would say it twice). The frames of a stack are no statement of what happened (`at Timeout._onTimeout (/app/cli.js:10:5)`: a timer that fired, or a function that is called
/// `authenticate`, is no cause of an end) and are left out before the table reads the rest.
fn printed_cause(agent: &str, details: &[String]) -> Option<String> {
    let said = details.iter().map(String::as_str).filter(|line| !is_a_frame(line)).collect::<Vec<_>>().join("\n");
    if said.trim().is_empty() {
        return None;
    }
    let agent = agent.trim();
    let line = super::reason_line(agent, &said);
    let says_nothing = line == tr!(errors_form::say::STOPPED) || line == tr!(words::NO_REASON);
    (!says_nothing && (agent.is_empty() || !line.starts_with(agent))).then_some(line)
}

/// Whether `line` is a frame of the stack that a program printed as it fell: `at run (/app/cli.js:10:5)`, `at async main (file:///app/x.mjs:3:1)`, `File "app.py", line 3, in run`. A frame of Node.js
/// ends in the row and the column of the place; a sentence that begins with `at` does not.
fn is_a_frame(line: &str) -> bool {
    let line = line.trim();
    if line.starts_with("File \"") {
        return true;
    }
    let Some(frame) = line.strip_prefix("at ") else {
        return false;
    };
    let mut place = frame.trim_end_matches(')').rsplit(':');
    let is_number = |part: Option<&str>| part.is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    is_number(place.next()) && is_number(place.next())
}

/// The first line of the band of a Thread whose folder is gone (`States::folder_gone`): the folder's name, in place of the agent's `stopped (exit code 2)`, which a person cannot
/// act on. A folder without a name of its own (a drive's root) is told whole.
pub fn folder_gone_line(folder: &std::path::Path) -> String {
    let shown = folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned());
    tr_f!("Its folder is gone: {name}", name = shown)
}

/// The reason that the card of a Thread whose program is not there gives: `ended_line` for the program of the agent, and, where what is not there is the launcher of an npm
/// adapter (`npx`: Claude Code, Codex and pi go through one), the sentence about Node.js (`plan::node_words`), for it is Node.js that is missing and the
/// agent may well be installed. `command` is what the pane was started with.
pub fn not_installed_reason(agent: &str, code: Option<i32>, command: Option<&str>) -> String {
    if node_is_missing(command) {
        let agent = match agent.trim() {
            "" => tr!("the agent"),
            named => named,
        };
        return crate::welcome::plan::node_words(&[agent]);
    }
    ended_line(agent, code, Why::NotInstalled)
}

/// Whether what a Thread did not find is the launcher of an npm adapter (`npx`) and so Node.js, and not the agent: the card then says that Node.js is missing (`not_installed_reason`), and neither
/// the agent's own install line nor the page of Agents is a way on, for neither of them gives a person Node.js. `command` is what the pane was started with.
pub fn node_is_missing(command: Option<&str>) -> bool {
    command.and_then(crate::agents::acp_command_of).and_then(crate::os_exec::program_of).is_some_and(is_npx)
}

/// What a Thread says of how its program ended, in one line, wherever it is said in words: the state of the Thread (`States::line`) and the card of a side. It is `ended_line`, and
/// for a program that was not found the reason that the card of the Thread gives (`not_installed_reason`), so that a Thread whose `npx` is missing does not say that its agent is
/// not installed in one place and that Node.js was not found in another; and for a program that ran and was gone, what its launcher found missing where the lines that it printed
/// say so (`stopped_line`), as the band says it. `command` is what the pane was started with and `details` what `ended_details_in` read.
pub fn ended_reason(agent: &str, ended: &Ended, command: Option<&str>, details: &[String]) -> String {
    match ended.why {
        Why::NotInstalled => not_installed_reason(agent, ended.code, command),
        Why::Stopped => stopped_line(agent, ended, details),
        why => ended_line(agent, ended.code, why),
    }
}

/// Whether what the lines that the program printed tell is more than the code that the engine's note of the end gives, and the Thread says it in words in the band: the program is too old for
/// its start line (`Reason::OldProgram`, which a parser's usage error says), or its launcher found no Node.js (`lost_node`). The note of the end is only the code in both. Every other end
/// has its own note that says as much as the band does, and a card that is given a reason by that note keeps it.
pub fn reads_in_words(ended: &Ended, details: &[String]) -> bool {
    ended.why == Why::NotReady(Reason::OldProgram) || lost_node(ended, details)
}

/// The name of a program without its folder and without the ending that Windows gives a program: `npx`, `npx.cmd` and `C:\Program Files\nodejs\npx.cmd` are all `npx`.
fn stem_of(program: &str) -> &str {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    name.rsplit_once('.').filter(|(_, ending)| ["cmd", "exe", "bat"].iter().any(|known| ending.eq_ignore_ascii_case(known))).map_or(name, |(stem, _)| stem)
}

/// Whether the program of a command is `npx`, as a person writes it and as Windows has it: `npx`, `npx.cmd`, `C:\Program Files\nodejs\npx.cmd`.
fn is_npx(program: &str) -> bool {
    stem_of(program).eq_ignore_ascii_case("npx")
}

/// The program that the quiet note of `cursio acp` says it could not run (`cursio: acp: cannot run claude: it is not there`), when the Thread's log has that note.
pub fn not_run_program(log: &ChatLog) -> Option<&str> {
    log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: false } => {
            let rest = text.strip_prefix("cursio: acp: cannot run ")?;
            // The program, a colon and a space, and why: the folder of a program on Windows has a colon of its own, and none that a space follows.
            rest.split_once(": ").map(|(program, _)| program).filter(|program| !program.trim().is_empty())
        }
        _ => None,
    })
}

/// The command that the words of a Thread whose program was not found are read from (`not_installed_reason`, `node_is_missing`, the ways on of its card): what the pane was started with,
/// except where the line runs the agent through the launcher `npx` and the note of `cursio acp` says that what could not be run was another program, the agent's own
/// (`adapters::missing_program`). `npx` is there then and Node.js is no fault, and a command that begins with it must not make the card say that Node.js was not found. A pane that was
/// started again with another program is read as it is.
pub fn command_for_reason<'a>(log: Option<&ChatLog>, command: Option<&'a str>) -> Option<&'a str> {
    let Some(ran) = log.and_then(not_run_program) else { return command };
    match command.and_then(crate::agents::acp_command_of).and_then(crate::os_exec::program_of) {
        Some(launcher) if is_npx(launcher) && !is_npx(ran) => None,
        _ => command,
    }
}

/// What the band says when `Resume Thread` was pressed and nothing was typed: the shell of the pane has something else to do.
pub const NOT_RESUMED_BUSY: &str = tr_const!("Not resumed: something else is running in this pane.");
/// The same where the pane cannot be reached for the moment (see `Terminal::send_chat`).
pub const NOT_RESUMED_RECONNECTING: &str = tr_const!("Not resumed: reconnecting. Try again when it is back.");
/// What the pill over the field of a Thread whose pane is lost says, and what a message that cannot be sent says of such a pane: the one thing that brings the Thread back, which the pill has a door for
/// (`Restart agent`: a new server is started and the agent goes back to the session it had).
pub const LOST_WAY_BACK: &str = tr_const!("Disconnected: restart to bring this Thread back");
/// The same for an agent that Cursio does not know how to start again.
pub const NOT_RESUMED_UNKNOWN: &str = tr_const!("Not resumed: Cursio does not know how to start this agent again.");

/// The words that the engine ends a Thread with when the agent's program ended (`acp::engine::turns`): its exit code, when it had one. They are the
/// engine's own, read as it wrote them, and are not a text of the window's: they are English in every language.
const ENDED_WITH: &str = "the agent ended (exit code ";

/// Whether `text` is the engine's plain note that the agent's program ended (`the agent ended`, `the agent ended (exit code N)`, or
/// `the agent ended; ...`).
pub fn is_ended_note(text: &str) -> bool {
    let text = text.trim();
    text == "the agent ended" || text.starts_with(ENDED_WITH) || text.starts_with("the agent ended; ")
}

/// Whether `items[at]` is the engine's end-of-agent note, or the quiet technical note (`bad: false`) of the program's last words that
/// immediately follows it: the bottom band says the stop and folds the program's last words under `Details`, so the transcript list
/// does not say the same stop a second time.
pub fn is_ended_item(items: &[Item], at: usize) -> bool {
    match items.get(at) {
        Some(Item::Note { text, bad: true }) => says_the_end(text) && says_it_in_the_band(items, at, text),
        Some(Item::Note { text, bad: false }) => {
            !super::is_refusal(text)
                && at.checked_sub(1).is_some_and(|prev| matches!(items.get(prev), Some(Item::Note { text, bad: true }) if says_the_end(text) && says_it_in_the_band(items, prev, text)))
        }
        _ => false,
    }
}

/// Whether the engine's note says the end that the band says: the program ended, its start was given up on (`is_start_timeout`), its adapter could not be put on the
/// computer (`adapters::reason_in_note`), or the agent would not give a session (`is_no_session_note`).
fn says_the_end(text: &str) -> bool {
    is_ended_note(text) || super::is_start_timeout(text) || crate::adapters::reason_in_note(text).is_some() || is_no_session_note(text) || not_started_cause(text).is_some()
}

/// Whether the engine's end note at `items[at]` is one that the band says, and the list may leave out. The words of a session that the agent would not give are said by the band only where the agent
/// never spoke in this Thread (`Why::Refused`): the person's queued words and the quiet notes of the start are all that stands above it. After a word of the agent's own it is a row of the conversation.
fn says_it_in_the_band(items: &[Item], at: usize, text: &str) -> bool {
    !is_no_session_note(text) || items.iter().take(at).all(|item| matches!(item, Item::User { .. } | Item::Note { .. }))
}

/// Whether `text` is the engine's note of a session that the agent would not give, with what the agent said after it (`super::after_no_session`).
fn is_no_session_note(text: &str) -> bool {
    super::after_no_session(text.trim_start()).is_some()
}

/// The program's last words when an agent ended: the quiet technical note (`bad: false`) immediately after the last end-of-agent note
/// in `log`, split into non-empty lines and capped at `MOST_DETAILS`.
pub fn ended_details_in(log: &ChatLog) -> Vec<String> {
    let Some(at) = log
        .items
        .iter()
        .rposition(|item| matches!(item, Item::Note { text, bad: true } if says_the_end(text)))
    else {
        return Vec::new();
    };
    // What the agent printed first is in the engine's words of a start that was given up on, and may have rolled out of the last lines that it printed.
    let first = match &log.items[at] {
        Item::Note { text, .. } if super::is_start_timeout(text) => super::printed_first_of(text),
        // What the agent said to the request for a session, as it said it: the line of the band is our sentence of it (`refused_line`), and these are its own words.
        Item::Note { text, .. } if is_no_session_note(text) => super::failure_words(text, None),
        _ => String::new(),
    };
    let printed = match log.items.get(at + 1) {
        Some(Item::Note { text, bad: false }) if !super::is_refusal(text) => text.as_str(),
        _ => "",
    };
    let mut lines: Vec<String> = Vec::new();
    for line in (!first.is_empty()).then_some(first.as_str()).into_iter().chain(printed.lines()).map(str::trim).filter(|line| !line.is_empty()) {
        if !lines.iter().any(|seen| seen == line) {
            lines.push(line.to_string());
        }
    }
    lines.truncate(super::MOST_DETAILS);
    lines
}

/// The exit code of the agent's program, as the engine said it in the Thread: the last failure that was told and that carries one.
pub fn exit_code_in(log: &ChatLog) -> Option<i32> {
    log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => {
            let rest = text.trim().strip_prefix(ENDED_WITH)?;
            crate::acp::exit_code_of(rest)
        }
        _ => None,
    })
}

/// What `--name` says in the command that starts a Thread (`cursio acp --name "Claude Code" -- ...`): who it is with, for a Thread that never
/// said it itself. Before the first ` -- ` only, where Cursio's own words are.
pub fn who_of_command(command: &str) -> Option<String> {
    let head = command.split(" -- ").next()?;
    let (_, after) = head.split_once(" --name ")?;
    let after = after.trim_start();
    let word = match after.chars().next()? {
        quote @ ('"' | '\'') => after[1..].split(quote).next()?,
        _ => after.split_whitespace().next()?,
    };
    (!word.trim().is_empty()).then(|| word.trim().to_string())
}

/// Whether the program that a command starts a Thread of is not on this computer: the first word after the `--` is a path that is
/// not a program, or a name that none of the folders a program is looked for in has. A path is one on Windows with a backslash or a drive in it
/// too, and one that names the file with no ending (`C:\tools\agent`) is the program that one of the endings of a program makes it (`agent.exe`,
/// `agent.cmd`); a path in double quotes may have spaces in it (`"C:\Program Files\nodejs\agent.cmd" --flag`).
pub fn program_missing(command: &str) -> bool {
    Programs::Kept.lack(command)
}

/// `program_missing` looking in the folders it is given, so that a test is one computer's and not the one it runs on.
#[cfg(any(test, test_support))]
pub fn program_missing_in(command: &str, dirs: &[std::path::PathBuf]) -> bool {
    Programs::Folders(dirs).lack(command)
}

/// `program_missing` for a Thread that runs on a Computer that said which programs it has (`told`: the names of those that its agents need). The folders of this Mac say nothing of
/// the Computer, whose own programs are what the Thread's is looked for among: a name that it did not tell is missing. A path is not judged, for the list holds names and this Mac's disk is not
/// the Computer's: what the Computer itself says when it cannot run the program (the 127 of its shell, `cursio acp`'s note of what it could not run) is what tells.
pub fn program_missing_among(command: &str, told: &std::collections::HashSet<String>) -> bool {
    Programs::Told(told).lack(command)
}

/// What the program of a Thread is looked for among: the folders of this Mac as the window last heard of them, or the names of the programs that a Computer said it has.
#[derive(Clone, Copy)]
enum Programs<'a> {
    /// The folders it is given, which a test hands in so that it is one computer's and not the one it runs on.
    #[cfg(any(test, test_support))]
    Folders(&'a [std::path::PathBuf]),
    Told(&'a std::collections::HashSet<String>),
    /// The folders of this Mac as the window last heard of them (`agents::kept_find`): what the draw of a window asks, which never waits for a disk. A program whose place is not known yet is not
    /// missing.
    Kept,
}

impl Programs<'_> {
    /// Whether the program that `command` starts a Thread of is not among them. A program that is not known yet is not missing.
    fn lack(self, command: &str) -> bool {
        self.lacks(command).unwrap_or(false)
    }

    /// `lack`, or none where the place of the program is not known yet (only the kept answer of this Mac's folders has none).
    fn lacks(self, command: &str) -> Option<bool> {
        let Some(program) = crate::agents::acp_command_of(command).and_then(crate::os_exec::program_of) else {
            return Some(false);
        };
        match self {
            #[cfg(any(test, test_support))]
            Programs::Folders(dirs) => {
                if crate::os_exec::has_separator(program) {
                    return Some(crate::os_exec::way_is_no_program(program));
                }
                Some(!crate::agents::installed(&[program], dirs).contains(program))
            }
            // A Computer may be of another system than this Mac: a way is told by either slash, not by this system's own.
            Programs::Told(told) => Some(!program.contains(['/', '\\']) && !told.contains(program)),
            Programs::Kept => {
                let seen = if crate::os_exec::has_separator(program) { crate::agents::kept_way(program, true) } else { crate::agents::kept_find(program) };
                (seen != crate::agents::Seen::NotKnownYet).then(|| seen.is_missing())
            }
        }
    }

    /// Whether the agent's own screen cannot be opened for a Thread started with `command`: its program is not among them, and neither is what the agent has for its own screen when the
    /// Thread goes through Node (`screen_program_missing`).
    fn lack_screen(self, who: &str, command: &str) -> bool {
        if !self.lack(command) {
            return false;
        }
        let argv: Vec<String> = crate::agents::acp_command_of(command).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
        if !argv.first().is_some_and(|program| crate::adapters::runs_on_node(program)) {
            return true;
        }
        crate::vendors::acp_vendor(&argv, who, false).is_none_or(|vendor| match self {
            #[cfg(any(test, test_support))]
            Programs::Folders(dirs) => crate::agents::installed(vendor.binaries, dirs).is_empty(),
            Programs::Told(told) => !vendor.binaries.iter().any(|binary| told.contains(*binary)),
            Programs::Kept => vendor.binaries.iter().all(|binary| crate::agents::kept_find(binary).is_missing()),
        })
    }
}

/// Whether the agent's own screen cannot be opened from a Thread that did not start, because the program it would run is not on this computer. A Thread of Claude Code, Codex or pi is
/// started through `npx` (Node runs its adapter), and a computer that has the agent and no Node has the agent's own program all the same: the card offers its screen then, where it
/// used to offer nothing but a retry that Node's absence made certain to fail again (the owner's A1223d: «не переключиться никак»). Every other Thread has the program of the Thread
/// for its screen, which is what `program_missing` says.
pub fn screen_program_missing(who: &str, command: &str) -> bool {
    Programs::Kept.lack_screen(who, command)
}

#[cfg(any(test, test_support))]
pub fn screen_program_missing_in(who: &str, command: &str, dirs: &[std::path::PathBuf]) -> bool {
    Programs::Folders(dirs).lack_screen(who, command)
}

/// `screen_program_missing` for a Thread that runs on a Computer that said which programs it has (`program_missing_among`).
pub fn screen_program_missing_among(who: &str, command: &str, told: &std::collections::HashSet<String>) -> bool {
    Programs::Told(told).lack_screen(who, command)
}

/// Whether `log` holds the technical note that `cursio acp` writes when the agent's program could not be found (`exit code 127`).
fn cannot_run_in(log: &ChatLog) -> bool {
    log.items.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("cursio: acp: cannot run ")))
}

/// How a conversation whose `ChatLog` is over (`log.over`) ended, from what the log and the pane's command say.
pub fn ended_from_log(log: &ChatLog, command: Option<&str>) -> Ended {
    ended_from_log_judging(log, command, &program_missing)
}

/// `ended_from_log` for a Thread that runs on a Computer that said which programs it has (`program_missing_among`).
pub fn ended_from_log_among(log: &ChatLog, command: Option<&str>, told: &std::collections::HashSet<String>) -> Ended {
    ended_from_log_judging(log, command, &|command| program_missing_among(command, told))
}

/// `ended_from_log` where `program_missing` says whether the program of a command is not where the Thread ran.
fn ended_from_log_judging(log: &ChatLog, command: Option<&str>, program_missing: &dyn Fn(&str) -> bool) -> Ended {
    let code = exit_code_in(log);
    let missing = !log.ready
        && ((code == Some(127) && (cannot_run_in(log) || command.is_some_and(program_missing)))
            || (code.is_none() && command.is_some_and(program_missing)));
    // A pane that could not be started is no program that was not found: the agent was never asked for (`tell_not_started`).
    if not_started_in(log).is_some() {
        Ended { code, why: Why::NotStarted }
    } else if missing {
        Ended { code, why: Why::NotInstalled }
    } else if let Some(reason) = not_ready_in(log, command) {
        Ended { code, why: Why::NotReady(reason) }
    } else if timed_out_in(log) {
        Ended { code, why: Why::TimedOut }
    } else if refused_in(log) {
        Ended { code, why: Why::Refused }
    } else {
        Ended::stopped(code)
    }
}

/// Whether the engine gave up on the start of this Thread's agent for taking too long: it was never up, and the engine said so (`is_start_timeout`).
fn timed_out_in(log: &ChatLog) -> bool {
    !log.ready && log.items.iter().any(|item| matches!(item, Item::Note { text, bad: true } if super::is_start_timeout(text)))
}

/// Whether the agent answered the request for a NEW session with an error and no Thread ever came up: it was never up, no session was asked for by its id (that is `did_not_open`, which has a
/// card of its own), and the engine said that the agent would not give one (`is_no_session_note`).
fn refused_in(log: &ChatLog) -> bool {
    !log.ready && log.session.is_none() && log.items.iter().any(|item| matches!(item, Item::Note { text, bad: true } if is_no_session_note(text)))
}

/// Why the adapter of this Thread's agent could not be put on the computer, when the start ended for that: it was never up, and either the last such note (`adapters::not_put_in_place_note`)
/// names the reason, or the agent starts through an npm adapter and the start went on through `npx` (the install had left it to it, for a cause that `npx` may not meet) and ended with the words
/// of npm's own error, read by their code (`adapters::reason_npm_gave`): a folder of npm's that may not be written, which `npx` met as the install did. A program that Cursio started with its
/// card's own line and that ended saying, in the words of a command-line parser, that it does not know a word of that line is too old (`usage_error_in`).
fn not_ready_in(log: &ChatLog, command: Option<&str>) -> Option<Reason> {
    if log.ready {
        return None;
    }
    let named = log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => crate::adapters::reason_in_note(text),
        _ => None,
    });
    named
        .or_else(|| {
            // Only an agent that starts through an npm adapter has npm's words to read: the words of any other program that ended are its own.
            let agent: Vec<String> = crate::agents::acp_command_of(command?)?.split_whitespace().map(str::to_string).collect();
            crate::adapters::adapter_for(&agent)?;
            log.items.iter().rev().find_map(|item| match item {
                Item::Note { text, .. } => crate::adapters::reason_npm_gave(text),
                _ => None,
            })
        })
        .or_else(|| usage_error_in(log, command).then_some(Reason::OldProgram))
}

/// Whether a program of a card that was started with the card's OWN line ended before it was up having told, in a parser's words, that it does not know a word of that line: it is older than
/// the Thread's start, which asks for a subcommand or a flag (`acp`, `--acp`, `--mode rpc`) that a program of an earlier day does not have. Only the card's own line is read: a line that a person
/// wrote has words of their own, and a program that does not know them is theirs to mend. An adapter agent is left to npm's words (`reason_npm_gave`) and the protocol's (`says_too_old_program`).
fn usage_error_in(log: &ChatLog, command: Option<&str>) -> bool {
    let Some(own) = command.and_then(crate::agents::acp_command_of) else {
        return false;
    };
    let argv: Vec<String> = own.split_whitespace().map(str::to_string).collect();
    if crate::adapters::adapter_for(&argv).is_some() {
        return false;
    }
    let Some(default) = crate::vendors::acp_vendor(&argv, &log.who, false).and_then(|card| card.default_acp_command) else {
        return false;
    };
    let (own_words, default_words): (Vec<&str>, Vec<&str>) = (own.split_whitespace().collect(), default.split_whitespace().collect());
    if !own_words.starts_with(&default_words) {
        return false;
    }
    let words: Vec<String> = default_words.iter().skip(1).map(|word| word.trim_start_matches('-').to_lowercase()).filter(|word| word.len() >= 3).collect();
    log.items.iter().any(|item| matches!(item, Item::Note { text, .. } if printed_lines(text).any(|line| names_an_unknown_word(line, &words))))
}

/// The lines of a note that the program printed. The engine's own sentence of an end (`the agent ended (exit code 2); the first it printed was: ...`) is not the program's, and it says `agent`,
/// which is also a word of some start lines (`grok agent stdio`): a program that printed `unknown option '--verbose'` was taken for one that is too old for the Thread by the word of the sentence
/// round it. So only what follows the engine's words is read there; any other note is a line of the program's, or of the card.
fn printed_lines(text: &str) -> impl Iterator<Item = &str> {
    let printed = text.split_once("the first it printed was: ").or_else(|| text.split_once("the last it printed was: ")).map_or(text, |(_, printed)| printed);
    printed.lines()
}

/// The page of Agents as the way after `Try again` for a start that ended because the program is too old for the Thread (`Reason::OldProgram`) and has no line of its own to update it
/// (`update_line_for`: Claude Code and Codex have one). `start_buttons` sends there on the protocol's own sentence (`says_too_old_program`); a parser's usage error is no such sentence, and a program
/// that is too old has nothing to try again until the page that says what it must be is read. A Thread of this computer only: that page is this computer's.
pub fn old_program_way(ways: &mut Vec<DeadEndButton>, why: Why, who: &str, command: Option<&str>, local: bool) {
    if why != Why::NotReady(Reason::OldProgram) || !local || ways.contains(&DeadEndButton::OpenAgents) || update_line_for(who, command).is_some() {
        return;
    }
    let after = ways.iter().position(|way| matches!(way, DeadEndButton::TryAgain | DeadEndButton::ResumeThread)).map_or(ways.len(), |at| at + 1);
    ways.insert(after, DeadEndButton::OpenAgents);
}

/// What becomes of a Thread when its program is gone and the pane goes on: nothing that was said is taken from it. It is told that it is
/// over (where the program did not say so itself: it was killed, or it never spoke) and how it ended is the answer. `shell_exit` is the
/// code the shell gave the command, when it said one; the engine's word for the agent's own code is the better one. `heard` is whether
/// the program ever spoke, and `command` what the pane was started with: a program that never spoke and whose command is not found
/// (the shell says 127, or the program is not on this computer) is not installed, as is one where `cursio acp` itself reported 127
/// because it could not run the program.
#[cfg(any(test, test_support))]
pub fn end_thread(log: &mut ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>) -> Ended {
    end_thread_judging(log, shell_exit, heard, command, &program_missing)
}

/// `end_thread` for a Thread of this Mac as the window judges it: by the programs as it last heard of them (`Programs::Kept`), which a draw asks without waiting for a disk. Whether the judgement was
/// sure comes with it: a program whose place is not known yet is taken as not missing, and an end that was judged so is judged again each time it is asked for (`ended_again`) until the folders have answered.
pub fn end_thread_kept(log: &mut ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>) -> (Ended, bool) {
    let unsure = std::cell::Cell::new(false);
    let judge = |command: &str| Programs::Kept.lacks(command).unwrap_or_else(|| {
        unsure.set(true);
        false
    });
    let ended = end_thread_judging(log, shell_exit, heard, command, &judge);
    (ended, !unsure.get())
}

/// How a Thread of this Mac whose end was judged unsure (`end_thread_kept`) ends by what the window knows of its programs now. The Thread is not touched: it has been told that it is over.
pub fn ended_again(log: &ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>) -> Ended {
    judge_end(log, shell_exit, heard, command, &program_missing)
}

/// `end_thread` for a Thread that runs on a Computer that said which programs it has (`program_missing_among`).
pub fn end_thread_among(log: &mut ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>, told: &std::collections::HashSet<String>) -> Ended {
    end_thread_judging(log, shell_exit, heard, command, &|command| program_missing_among(command, told))
}

/// `end_thread` where `program_missing` says whether the program of a command is not where the Thread ran.
fn end_thread_judging(log: &mut ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>, program_missing: &dyn Fn(&str) -> bool) -> Ended {
    if !log.over {
        log.apply(crate::chat::Event::Over);
    }
    judge_end(log, shell_exit, heard, command, program_missing)
}

/// What the end of a Thread that is over is, from its log and what the pane said of the end (`end_thread`). It reads the log and tells it nothing: the end of the program (`Event::Over`) adds a footer
/// and nothing that this reads.
fn judge_end(log: &ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>, program_missing: &dyn Fn(&str) -> bool) -> Ended {
    let code = exit_code_in(log).or(shell_exit.filter(|code| *code != 0));
    let missing = !log.ready
        && ((!heard && (shell_exit == Some(127) || command.is_some_and(program_missing)))
            || (code == Some(127) && (cannot_run_in(log) || command.is_some_and(program_missing))));
    if not_started_in(log).is_some() {
        Ended { code, why: Why::NotStarted }
    } else if missing {
        Ended { code, why: Why::NotInstalled }
    } else if let Some(reason) = not_ready_in(log, command) {
        Ended { code, why: Why::NotReady(reason) }
    } else if timed_out_in(log) {
        Ended { code, why: Why::TimedOut }
    } else if refused_in(log) {
        Ended { code, why: Why::Refused }
    } else {
        Ended::stopped(code)
    }
}

/// What a restart found when it went to bring a Thread back (`workspace::carry_on`), and did not start it for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBroughtBack {
    /// The agent has no session of that id any more: its file is gone.
    SessionGone(String),
    /// The agent's program is not on this computer: its name.
    NotInstalled(String),
}

/// What `cursio acp` would have told the window of a Thread that it failed to bring up for this reason, in the shape in which it tells it, so that the pane has what a Thread
/// that failed to open has and nothing else: the Thread, its card, the reason in the card's own words and the ways out of it (`Try again`, `Open in Terminal`, the lines that
/// install the agent). It is the same card that a start by hand gets (`state_of`, `ended_from_log`); only no program was run to fail, because the restart already knows that it would.
/// A gone session is the `Hello` that names it and the failure of the load; a program that is not there is the end with the code 127 and the quiet note that says what could
/// not be run.
pub fn not_brought_back_events(who: &str, cwd: &str, why: &NotBroughtBack) -> Vec<crate::chat::Event> {
    use crate::chat::Event;
    let hello = |session: Option<String>| Event::Hello { who: who.to_string(), cwd: cwd.to_string(), ready: false, session };
    match why {
        NotBroughtBack::SessionGone(session) => {
            vec![hello(Some(session.clone())), Event::Note { text: "no session: session not found".to_string(), bad: true }, Event::Over]
        }
        NotBroughtBack::NotInstalled(binary) => vec![
            hello(None),
            Event::Note { text: format!("{ENDED_WITH}127)"), bad: true },
            Event::Note { text: format!("cursio: acp: cannot run {binary}: {}", crate::io_words::why(&std::io::Error::from_raw_os_error(2))), bad: false },
            Event::Over,
        ],
    }
}

/// Why a Thread cannot go on: it could not open a session, its program stopped after it was up, or its program was not found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadEnd {
    DidNotOpen,
    Stopped,
    NotInstalled,
}

/// A button offered on the card or band of a Thread that cannot go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadEndButton {
    TryAgain,
    ResumeThread,
    ShowInstall,
    OpenInTerminal,
    ContinueInCopy,
    InstallInTerminal,
    /// A new Thread of the same agent in this pane: the way on where the session that was asked for is not there any more, which `Try again` would ask for
    /// again (b2231).
    NewThread,
    /// The Agents page of Settings, which says what the agent's program must be (the floor of the protocol) and how to get it: for a program that is too old for
    /// Cursio and for one that is not there and has no way to be installed from here (b2232).
    OpenAgents,
    /// `Close tab`: the way out of a Thread that cannot go on, so that a start that failed is never a tab that only its x can end. Always the LAST button.
    CloseTab,
}

/// Which buttons a dead-end state offers: the one place that decides for a Thread that did not open, one whose program stopped,
/// and one whose program is not installed. While the program is missing (`program_missing`), `"Open in Terminal"` is never offered;
/// as soon as the program is found on disk (`!program_missing`), an agent that has a screen of its own to go to offers `"Open in Terminal"`
/// again. Whether it has one is the agent's own fact (`Product::has_screen`, where `local` is whether the Thread runs on this computer):
/// every agent that Cursio knows has one, but dsh until the person made its `tui` profile, and a dsh on another computer. The window asks `start_buttons`, which adds to this
/// what the cause of a start that went wrong calls for; the pins of the kinds read this one.
#[cfg(any(test, test_support))]
pub fn state_buttons(kind: DeadEnd, who: &str, has_install: bool, program_missing: bool, local: bool) -> Vec<DeadEndButton> {
    state_buttons_of(kind, who, has_install, program_missing, false, local)
}

/// Like `state_buttons`, with `held` telling whether a `DeadEnd::DidNotOpen` state failed because another program holds the session. `has_install` is
/// whether something stands where the install line does: the line, or the words that say where to look where the card has no line for this system. The
/// window draws the button that types for a line only (`chat_states`: nothing is typed from words).
pub fn state_buttons_of(kind: DeadEnd, who: &str, has_install: bool, program_missing: bool, held: bool, local: bool) -> Vec<DeadEndButton> {
    let has_screen = Product::named(who).is_some_and(|product| product.has_screen(local));
    let mut out = Vec::new();
    match kind {
        DeadEnd::DidNotOpen => {
            out.push(DeadEndButton::TryAgain);
            if held {
                out.push(DeadEndButton::ContinueInCopy);
            }
            if has_screen && !program_missing {
                out.push(DeadEndButton::OpenInTerminal);
            }
        }
        DeadEnd::Stopped => {
            out.push(DeadEndButton::ResumeThread);
            if has_screen && !program_missing {
                out.push(DeadEndButton::OpenInTerminal);
            }
        }
        DeadEnd::NotInstalled => {
            // A program that is not there is to be put there, and `Try again` cannot pass before that: where its line can be typed into a tab, that is the first way and the bright button.
            // The tab that types the line is a tab of THIS computer: for a Thread that runs on another one the line is only shown, and `Try again` stays first.
            if has_install && local {
                out.push(DeadEndButton::InstallInTerminal);
            }
            out.push(DeadEndButton::TryAgain);
            if has_install {
                out.push(DeadEndButton::ShowInstall);
            }
            if has_screen && !program_missing {
                out.push(DeadEndButton::OpenInTerminal);
            }
        }
    }
    out
}

/// What the card or the band of a start that went wrong offers: the buttons of `state_buttons_of`, and the one that the cause adds, right after the one that asks again
/// (`words` is what is said of it: the agent's own words for a Thread that did not open, the reason for one that is not installed). A session that the agent no longer has
/// is asked for again by `Try again`, so a new Thread is offered besides (b2231; not for one that another program holds, which `Continue in a copy` is for). A program that
/// speaks another version of the protocol than Cursio does, and a program that is not there and has no line or words to install it, are sent to the page of Agents, which says the
/// floor and the install (b2232); that page is the one of THIS computer, so a Thread of another one is not sent there.
pub fn start_buttons(kind: DeadEnd, who: &str, words: &str, has_install: bool, program_missing: bool, held: bool, local: bool) -> Vec<DeadEndButton> {
    if kind == DeadEnd::DidNotOpen && !held && words == crate::acp::ASSISTANT_RESUME_UNAVAILABLE {
        return vec![DeadEndButton::NewThread, DeadEndButton::TryAgain];
    }
    let mut buttons = state_buttons_of(kind, who, has_install, program_missing, held, local);
    let added = match kind {
        DeadEnd::DidNotOpen if !held && super::says_session_gone(words) => Some(DeadEndButton::NewThread),
        DeadEnd::DidNotOpen | DeadEnd::Stopped if local && super::says_too_old_program(words) => Some(DeadEndButton::OpenAgents),
        DeadEnd::NotInstalled if local && !has_install => Some(DeadEndButton::OpenAgents),
        _ => None,
    };
    let after = buttons.iter().position(|button| matches!(button, DeadEndButton::TryAgain | DeadEndButton::ResumeThread)).map_or(buttons.len(), |at| at + 1);
    buttons.splice(after..after, added);
    buttons
}

/// The agent's own line that updates its program, for the Thread of a program of the person's that is too old (`OwnProgram::update`: `claude update`): from the card of the agent that
/// `who` and the pane's command name. None for an agent whose card has no such line.
pub fn update_line_for(who: &str, command: Option<&str>) -> Option<&'static str> {
    let program: Vec<String> = command.and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    crate::vendors::acp_vendor(&program, who, false)?.acp_quirks.own_program()?.update
}

/// `start_buttons` and the way out that a Thread that cannot go on always has, in the place where a person looks for one: `Close tab`, last. A start that failed was a tab that
/// only its x could end (the owner's A1223d: «не переключиться никак, только как то удалять»); the card asks this one, and `start_buttons` stays what the cause calls for.
/// The band over the field of a Thread whose start failed adds the same button itself (`States::band`); one that ran and ended has `Resume Thread` and is left as it was.
pub fn dead_end_buttons(kind: DeadEnd, who: &str, words: &str, has_install: bool, program_missing: bool, held: bool, local: bool) -> Vec<DeadEndButton> {
    let mut buttons = start_buttons(kind, who, words, has_install, program_missing, held, local);
    buttons.push(DeadEndButton::CloseTab);
    buttons
}

/// What `New Thread` carries on the card of a Thread that did not open because the agent no longer has its session (the words `says_session_gone` reads): the brief of the rows
/// that the Thread kept, as the pointer that a switch of agent makes (`handoff::gone_session_prompt`). A Thread whose agent was let go of and could not come back has all its rows,
/// and they are the only memory of the work that is left, for the agent's own file went with the session. None for a Thread that failed for any other cause (`Try again` is its
/// way on) and for one with nothing asked in it, which begins blank as it always did. The person presses the button; nothing here says anything to an agent.
pub fn new_thread_brief(log: &ChatLog, folder: &str) -> Option<String> {
    if !super::did_not_open(log) {
        return None;
    }
    let (words, _) = super::failure_of(log);
    if !super::says_session_gone(&words) || log.who.trim().is_empty() {
        return None;
    }
    crate::handoff::gone_session_prompt(log.who.trim(), folder, log.session.as_deref(), &log.items)
}

/// What the line of a failed turn offers as its one thing to do: what its error calls for, but for signing in, which is done in the
/// agent's own screen (`Action::SignIn` goes there), and for switching the account, which is done in the store of this computer. Where the
/// agent has no screen to go to (one that Cursio does not know, dsh with no `tui` profile, dsh on another computer: `Product::has_screen`),
/// or the Thread runs on another computer, the line offers the retry that every line has, and no new words. The one exception is an agent that Cursio knows, in a Thread of this computer: its page in
/// Settings, Agents has the `Sign in` that runs the agent in a tab, so the way on is that page, and a retry that cannot pass before the sign-in is not offered in its place (b5339).
pub fn action_here(action: Action, who: &str, local: bool) -> Action {
    match action {
        Action::SignIn if !Product::named(who).is_some_and(|product| product.has_screen(local)) => match Product::named(who).filter(|_| local) {
            Some(product) => Action::AgentSettings(product.spec().id),
            None => Action::TryAgain,
        },
        // The accounts that Cursio keeps are the ones of the computer it runs on, and an agent takes the account that it is given when it is
        // STARTED: a Thread of another computer is started there, so `Switch account` would change a store that it never reads and start it
        // again as the same account, with the same limit (`fix114`, q6). Such a Thread is offered what an agent with one login is.
        Action::SwitchAccount { .. } if !local => Action::TryAgain,
        // The agents that a Thread can go on with are the ones of this computer's own list: a Thread of another computer is started there,
        // and the list is not looked into from here (`Workspace::is_switchable_thread`).
        Action::ContinueWith(_) if !local => Action::TryAgain,
        other => other,
    }
}

/// What the card of a failure that wants a sign-in says besides its line, where the agent has no screen to sign in on (`action_here`, b4743). Only dsh is such a card: the screen that a Thread goes to is the profile `tui` that a person
/// makes in dsh's home (`vendors::dsh::SCREEN_PROFILE`), so the true sentence is that a Thread opens it by that profile only. The sentence says what to do FIRST, and why after it (b5339): the page of dsh in Settings, Agents has its
/// `Sign in`, which runs dsh in a tab, and the button of the card goes there. On another computer there is no screen to reach from here, and that tab would be this computer's: the sentence says so and there is no page to go to. None for
/// every other agent, and for dsh where the profile is there: the line offers `Sign in` then.
pub fn no_screen_words(who: &str, local: bool) -> Option<String> {
    if !matches!(Product::named(who), Some(Product::Dsh)) || Product::Dsh.has_screen(local) {
        return None;
    }
    Some(if local {
        tr!("Sign in to dsh in Settings, Agents. dsh has no profile named tui, so a Thread cannot open its own screen.").to_string()
    } else {
        tr!("Cursio cannot open dsh\u{2019}s own screen on another computer, and knows no other way to sign in to dsh.").to_string()
    })
}

/// A failure as the Thread of `who` says it where `local` says whether the Thread is on this computer: where it wants a sign-in and the agent has no screen to do it in (`action_here` makes its button the page of the agent in Settings,
/// or the retry that every line has on another computer), the card carries what to do and why as a note of its own (`no_screen_words`), so that its one button is not left to be guessed at (b4743). A certificate that is out of its dates carries a note too: it sends
/// the person to the clock (`errors_form::clock_note`). The line stays the title it was: a
/// sentence put on the end of it ran on with no stop and was cut off by the head, which has one line. Every other failure is as it was.
pub fn plain_here(plain: Plain, who: &str, local: bool) -> Plain {
    // A failure of the road to the servers of an agent that has servers of its own to name says which servers and whose side it is (`reach`).
    let mut plain = super::reach::named_plain(plain, who);
    // A sign-in that is wanted says whose, in the words that the card of a start has for it (`{name} is not signed in`): the same event is worded the same for every agent.
    if plain.action == Some(Action::SignIn) && plain.line == tr!(super::words::NOT_SIGNED_IN) && !who.trim().is_empty() {
        plain.line = tr_f!("{name} is not signed in", name = who.trim());
    }
    if plain.action == Some(Action::SignIn)
        && let Some(why) = no_screen_words(who, local)
    {
        plain.note = Some(why);
    }
    // A certificate that has run out or has not begun is what a clock that is wrong makes of every one: the card says where to look (`errors_form::clock_note`).
    if plain.note.is_none()
        && let Some(note) = super::errors_form::clock_note(&plain.details, local)
    {
        plain.note = Some(note);
    }
    plain
}

/// The line that installs an agent, which Settings already shows (never run by Cursio), by the name the Thread has for it or by the
/// program its command starts.
pub fn install_line_of(who: &str, command: Option<&str>) -> Option<&'static str> {
    crate::firstrun::install_line(Agent::from(vendor_of(who, command)?))
}

/// The one sentence that stands beside that line where the agent's card has it (dsh's npm line asks for a newer Node), by the same name or program. It is shown and nothing is typed from it.
pub fn install_note_of(who: &str, command: Option<&str>) -> Option<&'static str> {
    crate::firstrun::install_note(Agent::from(vendor_of(who, command)?))
}

/// The words that stand in the place of that line where the agent's card has none for this system and says where to look instead (Cursor Agent on
/// Windows), by the name the Thread has for it or by the program its command starts. They are shown and nothing is typed from them.
pub fn install_words_of(who: &str, command: Option<&str>) -> Option<&'static str> {
    match crate::firstrun::get_it(Agent::from(vendor_of(who, command)?))? {
        crate::firstrun::GetIt::Words(words) => Some(words),
        crate::firstrun::GetIt::Line(_) => None,
    }
}

/// The card of the agent that a Thread named `who` is, or that the program of its command is.
pub fn vendor_of(who: &str, command: Option<&str>) -> Option<crate::vendors::VendorId> {
    crate::vendors::by_name(who).or_else(|| {
        let program = command
            .and_then(crate::agents::acp_command_of)
            .and_then(crate::agents::binary_of)?;
        crate::vendors::by_binary(program)
    })
}

/// A sentence with the space before its last word made one that does not break: a sentence that goes over two lines then never leaves its last word alone on the second
/// (`... Check the connection, then try` and `again` under it), which is how a printed line is kept. A text of one word, or with no space in front of its last word, is as it was.
pub fn keep_last_two(text: &str) -> String {
    match text.rsplit_once(' ') {
        Some((head, last)) if !head.is_empty() && !last.is_empty() => format!("{head}\u{a0}{last}"),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_agent_and_the_exit_code_only_where_it_is_known_and_not_zero() {
        let table = [
            ("Claude Code", None, Why::Stopped, "Claude Code stopped"),
            ("Claude Code", Some(0), Why::Stopped, "Claude Code stopped"),
            ("Claude Code", Some(3), Why::Stopped, "Claude Code stopped (exit code 3)"),
            ("omp", Some(-1), Why::Stopped, "omp stopped (exit code -1)"),
            (" Claude Code ", Some(1), Why::Stopped, "Claude Code stopped (exit code 1)"),
            ("", None, Why::Stopped, "The agent stopped"),
            ("", Some(2), Why::Stopped, "The agent stopped (exit code 2)"),
            ("Claude Code", None, Why::NotInstalled, "Claude Code is not installed"),
            ("Claude Code", Some(127), Why::NotInstalled, "Claude Code is not installed"),
            ("", Some(127), Why::NotInstalled, "The agent is not installed"),
            ("Claude Code", None, Why::TimedOut, "Claude Code did not start in time"),
            ("Codex", Some(1), Why::TimedOut, "Codex did not start in time"),
            ("", None, Why::TimedOut, "The agent did not start in time"),
        ];
        for (agent, code, why, line) in table {
            assert_eq!(ended_line(agent, code, why), line, "{agent:?} {code:?} {why:?}");
        }
    }

    #[test]
    fn only_the_codes_that_a_signal_leaves_name_a_cause_of_the_end() {
        // A shell gives 128 and the number of the signal: 2 (Ctrl-C), 6 (abort), 9 (kill), 11 (segmentation fault), 15 (terminate).
        assert!(matches!(signalled(130), Some(Signalled::Interrupted)));
        assert!(matches!(signalled(137), Some(Signalled::Killed)));
        assert!(matches!(signalled(143), Some(Signalled::ShutDown)));
        assert!(matches!(signalled(134), Some(Signalled::Crashed)) && matches!(signalled(139), Some(Signalled::Crashed)));
        // Any other code, among them the ones that mean a command that is not there (127) or not to be run (126), says nothing of a cause.
        for code in [-1, 0, 1, 2, 3, 126, 127, 128, 129, 131, 255] {
            assert!(signalled(code).is_none(), "{code}");
        }
        // The line of such a code is not the line of a code that says no cause: the number is the only thing that they share.
        let ordinary = ended_line("Codex", Some(3), Why::Stopped).replace('3', "N");
        for code in [130, 137, 143, 139] {
            assert_ne!(ended_line("Codex", Some(code), Why::Stopped).replace(&code.to_string(), "N"), ordinary, "{code}");
        }
    }

    #[test]
    fn the_codes_that_the_chip_the_memory_and_the_system_end_a_program_with_each_read_as_a_cause_and_not_as_a_plain_stop() {
        // 128 and the signal: 4 (an instruction that the chip cannot run), 6 (abort), 7 (a bus error on Linux), 8 (a sum that cannot be done), 9 (the system's kill), 10 (a bus error on macOS).
        let plain = ended_line("Codex", Some(3), Why::Stopped).replace('3', "N");
        let read = |code: i32| ended_line("Codex", Some(code), Why::Stopped).replace(&code.to_string(), "N");
        for code in [132, 134, 135, 136, 137, 138] {
            assert!(signalled(code).is_some(), "{code} names no cause");
            let line = ended_line("Codex", Some(code), Why::Stopped);
            assert!(line.contains("Codex") && line.contains(&format!("exit code {code}")), "{code}: the band says whose it is and the code: {line}");
            assert_ne!(read(code), plain, "{code} reads as a plain stop: {line}");
        }
        // Causes that differ read apart, and the two codes of a bus error, one for each system, read alike.
        assert_eq!(read(135), read(138));
        let causes = [132, 134, 135, 136, 137];
        for (at, one) in causes.iter().enumerate() {
            for other in &causes[at + 1..] {
                assert_ne!(read(*one), read(*other), "{one} and {other} read alike");
            }
        }
    }

    #[test]
    fn a_start_that_was_given_up_on_is_a_band_of_its_own_with_what_the_agent_printed_behind_details() {
        use crate::chat::Event;
        let said = |ready| {
            told(vec![
                Event::Hello { who: "Claude Code".into(), cwd: "~/work".into(), ready, session: None },
                Event::Note { text: "the agent did not answer when Cursio started it; the first it printed was: npm WARN a".into(), bad: true },
                Event::Note { text: "npm WARN a\nnpm WARN b".into(), bad: false },
                Event::Over,
            ])
        };
        let log = said(false);
        assert_eq!(ended_from_log(&log, None).why, Why::TimedOut);
        assert_eq!(ended_details_in(&log), ["npm WARN a", "npm WARN b"], "what the agent printed, and its first line once");
        let at = log.items.iter().position(|item| matches!(item, Item::Note { bad: true, .. })).expect("the engine's note");
        assert!(is_ended_item(&log.items, at) && is_ended_item(&log.items, at + 1), "the band says it, so the list does not say it again");
        assert_eq!(ended_from_log(&said(true), None).why, Why::Stopped, "an agent that was up and ended is no start that was given up on");
    }

    #[test]
    fn a_new_session_that_the_agent_refuses_is_a_start_that_never_came_up_with_its_cause_in_plain_words_and_its_own_words_behind_details() {
        use crate::chat::Event;
        // What Devin answers to the request for a new session when what it signs in with lists no model (`No allowed model available`), what OpenCode 2.4.5 answered with no provider set up
        // and its own switched off (a real start of 2026-12-09, after 6.4 s: `Internal error: No models are available`), and what an agent says that no row knows, as the engine
        // tells a start that ended at once: a table of shapes, no agent is run. Nothing of ours is wrong, and there is no session to resume.
        let shapes = [
            ("Devin", "No allowed model available", "Devin has no model it may use. Open its own screen to pick one or sign in"),
            ("Devin", "Internal error (No allowed model available)", "Devin has no model it may use. Open its own screen to pick one or sign in"),
            ("OpenCode", "Internal error: No models are available", "OpenCode has no model it may use. Open its own screen to pick one or sign in"),
            ("OpenCode", "Internal error (No models are available)", "OpenCode has no model it may use. Open its own screen to pick one or sign in"),
            ("Droid", "the burrow is full of badgers", "Droid did not start"),
        ];
        for (who, said, line) in shapes {
            let note = Item::Note { text: format!("no session: {said}"), bad: true };
            let log = told(vec![
                Event::Hello { who: who.into(), cwd: "~/work".into(), ready: false, session: None },
                Event::Note { text: format!("no session: {said}"), bad: true },
                Event::Over,
            ]);
            let ended = ended_from_log(&log, None);
            assert_eq!(ended.why, Why::Refused, "{who}: {said}: a new session that was refused is no program that ran and stopped");
            assert!(ended.why.is_a_start(), "{who}: nothing of the person's is there to resume, so the button is Try again and not Resume Thread");
            assert_eq!(refused_line(who, &failure_of(&log).0), line, "{who}: {said}");
            assert_eq!(ended_details_in(&log), [failure_words(said, None)], "{who}: the agent's own words stand whole behind Details");
            let at = log.items.iter().position(|item| matches!(item, Item::Note { bad: true, .. })).expect("the engine's note");
            assert!(is_ended_item(&log.items, at), "{who}: the band says it, so the list does not show the raw note");
            // What the person said while it came up stands above the note and the band still says it; a word of the agent's own makes it a row of the conversation.
            let waiting = Item::User { text: "hi".into(), queued: true, files: Vec::new() };
            assert!(is_ended_item(&[waiting.clone(), note.clone()], 1), "{who}: the words that waited");
            assert!(!is_ended_item(&[waiting, Item::Said("Hello".into()), note], 2), "{who}: after a word of the agent");
        }
        // A session that was asked for by its id and refused is `did_not_open`, with a card of its own: the band is the one of a program that stopped.
        let asked = told(vec![
            Event::Hello { who: "Devin".into(), cwd: "~/work".into(), ready: false, session: Some("s1".into()) },
            Event::Note { text: "no session: gone".into(), bad: true },
            Event::Over,
        ]);
        assert_eq!(ended_from_log(&asked, None).why, Why::Stopped);
        assert_eq!(ended_line("Devin", None, Why::Refused), "Devin did not start");
    }

    #[test]
    fn the_line_has_no_command_line_in_it() {
        for why in [Why::Stopped, Why::NotInstalled, Why::TimedOut] {
            let line = ended_line("Claude Code", Some(3), why);
            assert!(!line.contains("cursio") && !line.contains("--") && !line.contains('/') && !line.contains("npx"), "{line}");
        }
    }

    #[test]
    fn the_exit_code_is_what_the_engine_said_of_the_agent_and_nothing_else_that_was_said() {
        let said = |text: &str, bad| Item::Note { text: text.to_string(), bad };
        let log = |items: Vec<Item>| ChatLog { items: items.into(), ..ChatLog::default() };
        assert_eq!(exit_code_in(&log(vec![said("the agent ended (exit code 3)", true), said("boom: out of memory", false)])), Some(3));
        assert_eq!(exit_code_in(&log(vec![said("the agent ended (exit code 137)", true)])), Some(137));
        assert_eq!(exit_code_in(&log(vec![said("the agent ended", true)])), None, "killed by a signal: no code");
        assert_eq!(exit_code_in(&log(vec![said("the agent ended (exit code 3)", false)])), None, "a quiet note is not the engine's word");
        assert_eq!(exit_code_in(&log(vec![said("no session: the session is gone", true)])), None);
        assert_eq!(exit_code_in(&log(vec![Item::Said("the agent ended (exit code 9)".to_string())])), None, "what the agent said is not the engine's");
        // The last one counts: a thread that was resumed and ended again.
        assert_eq!(exit_code_in(&log(vec![said("the agent ended (exit code 3)", true), said("the agent ended (exit code 4)", true)])), Some(4));
    }

    #[test]
    fn a_status_that_windows_ended_the_agent_with_is_in_the_band_in_words_and_is_read_back_from_the_note_of_the_engine() {
        let said = |text: &str| Item::Note { text: text.to_string(), bad: true };
        let log = |items: Vec<Item>| ChatLog { items: items.into(), ..ChatLog::default() };
        // Windows says the status in hex and in words, and the band has the code back from them and says them again; elsewhere there is no such status and a code is a number.
        let code = 0xC000_0135_u32 as i32;
        let note = format!("the agent ended (exit code {})", crate::acp::exit_words(code));
        assert_eq!(exit_code_in(&log(vec![said(&note)])), Some(code), "{note}");
        let line = ended_line("Claude Code", Some(code), Why::Stopped);
        assert_eq!(line, format!("Claude Code stopped (exit code {})", crate::acp::exit_words(code)));
        assert_eq!(line.contains("0xC0000135, a library it needs was not found"), cfg!(windows), "{line}");
        // The words of Windows are read the same wherever they are met.
        assert_eq!(exit_code_in(&log(vec![said("the agent ended (exit code 0xC0000005, access violation); the first it printed was: x")])), Some(0xC000_0005_u32 as i32));
    }

    /// A conversation as the engine tells it.
    fn told(events: Vec<crate::chat::Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    fn up() -> Vec<crate::chat::Event> {
        use crate::chat::Event;
        vec![
            Event::Hello { who: "Claude Code".into(), cwd: "~/work".into(), ready: true, session: Some("s1".into()) },
            Event::User { text: "hello".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Hello from the agent.".into(), fresh: true },
            Event::User { text: "crash".into(), queued: false, files: Vec::new() },
        ]
    }

    #[test]
    fn a_thread_whose_agent_crashed_keeps_its_transcript() {
        use crate::chat::Event;
        let mut events = up();
        events.extend([
            Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
            Event::Note { text: "boom: out of memory".into(), bad: false },
            Event::Over,
        ]);
        let mut log = told(events);
        let before = log.items.clone();
        assert!(before.len() >= 5, "{before:?}");
        // The shell came back with its own code, which is not the agent's.
        let ended = end_thread(&mut log, Some(1), true, Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y x"));
        assert_eq!(log.items, before, "not a row is taken from it, and none is added");
        assert!(log.over);
        assert_eq!(log.session.as_deref(), Some("s1"), "the session it was in stays known: it is what resuming goes back to");
        assert_eq!(ended, Ended { code: Some(3), why: Why::Stopped }, "the engine's word for the agent's code");
    }

    #[test]
    fn a_thread_whose_program_was_killed_is_told_it_is_over_and_has_the_shells_code_and_one_that_never_spoke_is_not_installed() {
        use crate::chat::Event;
        // Killed: the engine could not say anything, and the shell has 137.
        let mut log = told(up());
        let before = log.items.clone();
        assert!(!log.over);
        assert_eq!(end_thread(&mut log, Some(137), true, None), Ended { code: Some(137), why: Why::Stopped });
        assert!(log.over && log.items == before);
        // A shell that says 0 has no code to say; nor one that says nothing.
        assert_eq!(end_thread(&mut told(up()), Some(0), true, None), Ended { code: None, why: Why::Stopped });
        assert_eq!(end_thread(&mut told(up()), None, true, None), Ended { code: None, why: Why::Stopped });
        // A program that said it was there was there, whatever the shell says: 127 is the code of a program that is not found.
        assert_eq!(end_thread(&mut told(up()), Some(127), true, None).why, Why::Stopped);
        // One that never spoke, whose command is not found: not installed, by the shell's word and by the program's absence.
        let command = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /nonexistent/claude-agent-acp";
        let (mut never, mut also) = (ChatLog::default(), ChatLog::default());
        assert_eq!(end_thread(&mut never, Some(127), false, None), Ended { code: Some(127), why: Why::NotInstalled });
        assert_eq!(end_thread(&mut also, None, false, Some(command)), Ended { code: None, why: Why::NotInstalled });
        assert!(never.over && also.over && never.items.is_empty());
        // One that never spoke and whose program is there died of something else.
        let there = format!("/tmp/cursio acp -- {}", crate::testkit::program_that_is_there());
        assert_eq!(end_thread(&mut ChatLog::default(), Some(1), false, Some(&there)), Ended { code: Some(1), why: Why::Stopped });
        // Over already: the engine's own end is kept, and nothing is told twice.
        let mut over = told(vec![Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: None }, Event::Over]);
        let told_before = over.told;
        end_thread(&mut over, None, true, None);
        assert_eq!(over.told, told_before);
    }

    #[test]
    fn who_a_thread_is_with_is_read_from_the_name_in_the_command_that_started_it() {
        assert_eq!(who_of_command("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y x").as_deref(), Some("Claude Code"));
        assert_eq!(who_of_command("/tmp/cursio acp --thoughts --name omp --tools all -- omp acp").as_deref(), Some("omp"));
        assert_eq!(who_of_command("/tmp/cursio acp --name 'Cursor Agent' -- cursor-agent acp").as_deref(), Some("Cursor Agent"));
        assert_eq!(who_of_command("/tmp/cursio acp -- agent --name inside"), None, "the agent's own words are not Cursio's");
        assert_eq!(who_of_command("/tmp/cursio acp -- agent"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_there_is_missing_and_one_that_is_found_is_not() {
        assert!(program_missing("/tmp/cursio acp --name \"Claude Code\" -- /nonexistent/claude-agent-acp"));
        assert!(program_missing("/tmp/cursio acp -- cursio-test-no-such-agent --flag"));
        assert!(!program_missing("/tmp/cursio acp -- /bin/sh -c true"));
        assert!(!program_missing("/tmp/cursio acp -- env FAKE=1 /bin/sh"), "a word of the environment is not the program");
        assert!(!program_missing("claude --resume x"), "a command that is no Thread has none missing");
    }

    #[test]
    fn the_install_line_is_the_one_settings_has_for_the_agent_by_its_name_or_its_program() {
        assert_eq!(install_line_of("Claude Code", None), crate::firstrun::install_line(Agent::Claude));
        assert_eq!(install_line_of("", Some("/tmp/cursio acp -- codex acp")), crate::firstrun::install_line(Agent::Codex));
        assert_eq!(install_line_of("omp", None), crate::firstrun::install_line(Agent::Omp));
        // Mended to the new fact (build264, item 1): on Windows the line of Claude Code is its npm line; the one with its address is for a Unix shell.
        assert!(install_line_of("Claude Code", None).is_some_and(|line| line.contains(if cfg!(windows) { "@anthropic-ai/claude-code" } else { "claude.ai" })));
        assert_eq!(install_line_of("A custom agent", Some("/tmp/cursio acp -- /opt/mine/agent")), None);
    }

    /// The words that stand where the line would be (build264, item 1): Cursor Agent's on Windows, by its name and by its program; nothing for an agent that has a line, an agent
    /// that has none anywhere, one that is not a card's, or on another system.
    #[test]
    fn where_the_card_has_no_line_but_says_where_to_look_the_band_has_those_words_by_the_name_or_the_program_and_no_line() {
        let cursor = crate::vendors::VendorId::Cursor.spec();
        let words = cursor.windows.install_words.filter(|_| cfg!(windows));
        assert_eq!(install_words_of("Cursor Agent", None), words);
        assert_eq!(install_words_of("", Some("/tmp/cursio acp -- cursor-agent acp")), words);
        assert_eq!(install_line_of("Cursor Agent", None).is_none(), cfg!(windows), "on Windows the band has the words in the place of a line, and nowhere else");
        for who in ["Claude Code", "Codex", "omp", "Grok", "dsh"] {
            assert_eq!(install_words_of(who, None), None, "{who}");
        }
        assert_eq!(install_words_of("A custom agent", Some("/tmp/cursio acp -- /opt/mine/agent")), None);
    }

    #[test]
    fn of_the_note_of_an_end_only_what_the_program_printed_is_read_for_the_words_of_a_parser() {
        let ended = "the agent ended (exit code 2); the first it printed was: error: unknown option '--verbose'";
        assert_eq!(printed_lines(ended).collect::<Vec<_>>(), ["error: unknown option '--verbose'"], "not the engine's own sentence in front of it, which says `agent`");
        let slow = "the agent did not answer when Cursio started it; the last it printed was: usage: tool [-h]\nerror: unrecognized subcommand 'acp'";
        assert_eq!(printed_lines(slow).collect::<Vec<_>>(), ["usage: tool [-h]", "error: unrecognized subcommand 'acp'"]);
        assert_eq!(printed_lines("error: unrecognized subcommand 'acp'\nusage: tool").collect::<Vec<_>>(), ["error: unrecognized subcommand 'acp'", "usage: tool"], "a line of the program's own is read whole");
        let words = vec!["agent".to_string(), "stdio".to_string()];
        assert!(!printed_lines(ended).any(|line| names_an_unknown_word(line, &words)), "the word of the sentence is no word that the program did not know");
        assert!(printed_lines("error: unrecognized subcommand 'agent'").any(|line| names_an_unknown_word(line, &words)), "what the program itself names is");
    }
}

#[cfg(test)]
mod failed_wake_tests;
#[cfg(test)]
mod not_run_tests;
#[cfg(test)]
mod bun_gone_tests;
#[cfg(test)]
mod not_started_tests;
#[cfg(test)]
mod told_programs_tests;
