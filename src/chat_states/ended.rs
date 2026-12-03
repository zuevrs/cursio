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
use crate::adapters::Reason;
use crate::probe::forget_exact;
use crate::welcome::Agent;
use crate::design::{Form, Shaped};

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
}

impl Why {
    /// Whether the start never came up and there is nothing of the person's to resume, for no word was said in it: the band's button is `Try again`.
    pub fn is_a_start(self) -> bool {
        matches!(self, Why::TimedOut | Why::NotReady(_))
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

/// The one line of the band: `Claude Code stopped`, with ` (exit code N)` only where the code is known and is not 0,
/// `Claude Code is not installed` for a program that was not found and `Claude Code did not start in time` for one that was given up on. No command line,
/// and no path.
pub fn ended_line(agent: &str, code: Option<i32>, why: Why) -> String {
    let agent = match agent.trim() {
        "" => tr!("The agent"),
        named => named,
    };
    match why {
        Why::NotInstalled => tr_f!("{agent} is not installed", agent = agent),
        Why::TimedOut => did_not_start_line(agent),
        Why::NotReady(reason) => adapter_words::line(agent, reason),
        Why::Stopped => match code.filter(|code| *code != 0) {
            Some(code) => tr_f!("{agent} stopped (exit code {code})", agent = agent, code = crate::acp::exit_words(code)),
            None => tr_f!("{agent} stopped", agent = agent),
        },
    }
}

/// The first line of the band of a Thread whose folder is gone (`States::folder_gone`): the folder's name, in place of the agent's `stopped (exit code 2)`, which a person cannot
/// act on. A folder without a name of its own (a drive's root) is told whole.
pub fn folder_gone_line(folder: &std::path::Path) -> String {
    let shown = folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned());
    tr_f!("Its folder is gone: {name}", name = shown)
}

/// The reason that the card of a Thread whose program is not there gives: `ended_line` for the program of the agent, and, where what is not there is the launcher of an npm
/// adapter (`npx`: Claude Code, Codex and pi go through one), the sentence of the first screen about Node.js (`plan::node_words`), for it is Node.js that is missing and the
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
/// not installed in one place and that Node.js was not found in another. `command` is what the pane was started with.
pub fn ended_reason(agent: &str, ended: &Ended, command: Option<&str>) -> String {
    match ended.why {
        Why::NotInstalled => not_installed_reason(agent, ended.code, command),
        why => ended_line(agent, ended.code, why),
    }
}

/// Whether the program of a command is `npx`, as a person writes it and as Windows has it: `npx`, `npx.cmd`, `C:\Program Files\nodejs\npx.cmd`.
fn is_npx(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let stem = name.rsplit_once('.').filter(|(_, ending)| ["cmd", "exe", "bat"].iter().any(|known| ending.eq_ignore_ascii_case(known))).map_or(name, |(stem, _)| stem);
    stem.eq_ignore_ascii_case("npx")
}

/// What the band says when `Resume Thread` was pressed and nothing was typed: the shell of the pane has something else to do.
pub const NOT_RESUMED_BUSY: &str = tr_const!("Not resumed: something else is running in this pane.");
/// The same where the pane cannot be reached for the moment (see `Terminal::send_chat`).
pub const NOT_RESUMED_RECONNECTING: &str = tr_const!("Not resumed: reconnecting. Try again when it is back.");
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
        Some(Item::Note { text, bad: true }) => says_the_end(text),
        Some(Item::Note { text, bad: false }) => {
            !super::is_refusal(text)
                && at
                    .checked_sub(1)
                    .and_then(|prev| items.get(prev))
                    .is_some_and(|prev| matches!(prev, Item::Note { text, bad: true } if says_the_end(text)))
        }
        _ => false,
    }
}

/// Whether the engine's note says the end that the band says: the program ended, its start was given up on (`is_start_timeout`), or its adapter could not be put on the
/// computer (`adapters::reason_in_note`).
fn says_the_end(text: &str) -> bool {
    is_ended_note(text) || super::is_start_timeout(text) || crate::adapters::reason_in_note(text).is_some()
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
    program_missing_in(command, &crate::agents::search_dirs())
}

/// `program_missing` looking in the folders it is given, so that a test is one computer's and not the one it runs on.
pub(super) fn program_missing_in(command: &str, dirs: &[std::path::PathBuf]) -> bool {
    let Some(program) = crate::agents::acp_command_of(command).and_then(crate::os_exec::program_of) else {
        return false;
    };
    if crate::os_exec::has_separator(program) {
        return crate::os_exec::way_is_no_program(program);
    }
    !crate::agents::installed(&[program], dirs).contains(program)
}

/// Whether the agent's own screen cannot be opened from a Thread that did not start, because the program it would run is not on this computer. A Thread of Claude Code, Codex or pi is
/// started through `npx` (Node runs its adapter), and a computer that has the agent and no Node has the agent's own program all the same: the card offers its screen then, where it
/// used to offer nothing but a retry that Node's absence made certain to fail again (the owner's A1223d: «не переключиться никак»). Every other Thread has the program of the Thread
/// for its screen, which is what `program_missing` says.
pub fn screen_program_missing(who: &str, command: &str) -> bool {
    screen_program_missing_in(who, command, &crate::agents::search_dirs())
}

pub(super) fn screen_program_missing_in(who: &str, command: &str, dirs: &[std::path::PathBuf]) -> bool {
    if !program_missing_in(command, dirs) {
        return false;
    }
    let argv: Vec<String> = crate::agents::acp_command_of(command).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    if !argv.first().is_some_and(|program| crate::adapters::runs_on_node(program)) {
        return true;
    }
    crate::vendors::acp_vendor(&argv, who, false).is_none_or(|vendor| crate::agents::installed(vendor.binaries, dirs).is_empty())
}

/// Whether `log` holds the technical note that `cursio acp` writes when the agent's program could not be found (`exit code 127`).
fn cannot_run_in(log: &ChatLog) -> bool {
    log.items.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("cursio: acp: cannot run ")))
}

/// How a conversation whose `ChatLog` is over (`log.over`) ended, from what the log and the pane's command say.
pub fn ended_from_log(log: &ChatLog, command: Option<&str>) -> Ended {
    let code = exit_code_in(log);
    let missing = !log.ready
        && ((code == Some(127) && (cannot_run_in(log) || command.is_some_and(program_missing)))
            || (code.is_none() && command.is_some_and(program_missing)));
    if missing {
        Ended { code, why: Why::NotInstalled }
    } else if let Some(reason) = not_ready_in(log, command) {
        Ended { code, why: Why::NotReady(reason) }
    } else if timed_out_in(log) {
        Ended { code, why: Why::TimedOut }
    } else {
        Ended::stopped(code)
    }
}

/// Whether the engine gave up on the start of this Thread's agent for taking too long: it was never up, and the engine said so (`is_start_timeout`).
fn timed_out_in(log: &ChatLog) -> bool {
    !log.ready && log.items.iter().any(|item| matches!(item, Item::Note { text, bad: true } if super::is_start_timeout(text)))
}

/// Why the adapter of this Thread's agent could not be put on the computer, when the start ended for that: it was never up, and either the last such note (`adapters::not_put_in_place_note`)
/// names the reason, or the agent starts through an npm adapter and the start went on through `npx` (the install had left it to it, for a cause that `npx` may not meet) and ended with the words
/// of npm's own error, read by their code (`adapters::reason_npm_gave`): a folder of npm's that may not be written, which `npx` met as the install did.
fn not_ready_in(log: &ChatLog, command: Option<&str>) -> Option<Reason> {
    if log.ready {
        return None;
    }
    let named = log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } => crate::adapters::reason_in_note(text),
        _ => None,
    });
    named.or_else(|| {
        // Only an agent that starts through an npm adapter has npm's words to read: the words of any other program that ended are its own.
        let agent: Vec<String> = crate::agents::acp_command_of(command?)?.split_whitespace().map(str::to_string).collect();
        crate::adapters::adapter_for(&agent)?;
        log.items.iter().rev().find_map(|item| match item {
            Item::Note { text, .. } => crate::adapters::reason_npm_gave(text),
            _ => None,
        })
    })
}

/// What becomes of a Thread when its program is gone and the pane goes on: nothing that was said is taken from it. It is told that it is
/// over (where the program did not say so itself: it was killed, or it never spoke) and how it ended is the answer. `shell_exit` is the
/// code the shell gave the command, when it said one; the engine's word for the agent's own code is the better one. `heard` is whether
/// the program ever spoke, and `command` what the pane was started with: a program that never spoke and whose command is not found
/// (the shell says 127, or the program is not on this computer) is not installed, as is one where `cursio acp` itself reported 127
/// because it could not run the program.
pub fn end_thread(log: &mut ChatLog, shell_exit: Option<i32>, heard: bool, command: Option<&str>) -> Ended {
    let code = exit_code_in(log).or(shell_exit.filter(|code| *code != 0));
    let missing = !log.ready
        && ((!heard && (shell_exit == Some(127) || command.is_some_and(program_missing)))
            || (code == Some(127) && (cannot_run_in(log) || command.is_some_and(program_missing))));
    if !log.over {
        log.apply(crate::chat::Event::Over);
    }
    if missing {
        Ended { code, why: Why::NotInstalled }
    } else if let Some(reason) = not_ready_in(log, command) {
        Ended { code, why: Why::NotReady(reason) }
    } else if timed_out_in(log) {
        Ended { code, why: Why::TimedOut }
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
#[cfg(test)]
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
            out.push(DeadEndButton::TryAgain);
            if has_install {
                out.push(DeadEndButton::ShowInstall);
                // The tab that types the line is a tab of THIS computer: for a Thread that runs on another one the line is only shown.
                if local {
                    out.push(DeadEndButton::InstallInTerminal);
                }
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
pub(super) fn update_line_for(who: &str, command: Option<&str>) -> Option<&'static str> {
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

/// What the line of a failed turn offers as its one thing to do: what its error calls for, but for signing in, which is done in the
/// agent's own screen (`Action::SignIn` goes there), and for switching the account, which is done in the store of this computer. Where the
/// agent has no screen to go to (one that Cursio does not know, dsh with no `tui` profile, dsh on another computer: `Product::has_screen`),
/// or the Thread runs on another computer, the line offers the retry that every line has, and no new words.
pub fn action_here(action: Action, who: &str, local: bool) -> Action {
    match action {
        Action::SignIn if !Product::named(who).is_some_and(|product| product.has_screen(local)) => Action::TryAgain,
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

/// What the card of a failure that wants a sign-in says besides its line, where `action_here` has turned `Sign in` into the retry that every line has because the agent has no screen to sign in on (b4743). Only dsh is such a
/// card: the screen that a Thread goes to is the profile `tui` that a person makes in dsh's home (`vendors::dsh::SCREEN_PROFILE`), so the true sentence is that a Thread opens it by that profile only. It does not say that Cursio
/// knows no way to sign in to dsh: the page of dsh in Settings, Agents has its `Sign in`, which runs dsh in a tab, and the sentence sends the person there. On another computer there is no screen to reach from here, and that tab
/// would be this computer's. None for every other agent, and for dsh where the profile is there: the line offers `Sign in` then.
pub fn no_screen_words(who: &str, local: bool) -> Option<String> {
    if !matches!(Product::named(who), Some(Product::Dsh)) || Product::Dsh.has_screen(local) {
        return None;
    }
    Some(if local {
        tr!("Cursio opens dsh\u{2019}s own screen from a Thread only by its profile tui, and dsh\u{2019}s home has none. Sign in to dsh in Settings, Agents instead.").to_string()
    } else {
        tr!("Cursio cannot open dsh\u{2019}s own screen on another computer, and knows no other way to sign in to dsh.").to_string()
    })
}

/// A failure as the Thread of `who` says it where `local` says whether the Thread is on this computer: where it wants a sign-in and the agent has no screen to do it in (`action_here` makes its button the retry that every
/// line has), the card carries the reason as a note of its own (`no_screen_words`), so that a line that offers `Try again` and nothing else is not left to be guessed at (b4743). The line stays the title it was: a
/// sentence put on the end of it ran on with no stop and was cut off by the head, which has one line. Every other failure is as it was.
pub fn plain_here(mut plain: Plain, who: &str, local: bool) -> Plain {
    if plain.action == Some(Action::SignIn)
        && let Some(why) = no_screen_words(who, local)
    {
        plain.note = Some(why);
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
fn vendor_of(who: &str, command: Option<&str>) -> Option<crate::vendors::VendorId> {
    crate::vendors::by_name(who).or_else(|| {
        let program = command
            .and_then(crate::agents::acp_command_of)
            .and_then(crate::agents::binary_of)?;
        crate::vendors::by_binary(program)
    })
}

/// The name that a script presses `Install in a terminal` by for this agent: the one of the Agents page and of the first screen
/// (`agent-install-terminal-ID`, the id being the slug of the card's name).
pub fn install_probe_of(who: &str, command: Option<&str>) -> Option<String> {
    let name = vendor_of(who, command)?.spec().display_name;
    Some(format!("agent-install-terminal-{}", crate::probe::slug(name, String::new)))
}

/// How wide, in points, a sentence of the band runs before it breaks to a second line.
const LINE_MEASURE: f32 = 560.0;

/// A sentence with the space before its last word made one that does not break: a sentence that goes over two lines then never leaves its last word alone on the second
/// (`... Check the connection, then try` and `again` under it), which is how a printed line is kept. A text of one word, or with no space in front of its last word, is as it was.
pub fn keep_last_two(text: &str) -> String {
    match text.rsplit_once(' ') {
        Some((head, last)) if !head.is_empty() && !last.is_empty() => format!("{head}\u{a0}{last}"),
        _ => text.to_string(),
    }
}

/// What the card of the field drew, which is not drawn while the band stands in its place: a script must not find it where it was.
const FIELD_PROBES: [&str; 4] = ["chat-field", "chat-input", "chat-ring", "chat-edge"];

impl States {
    /// The folder of this Thread when it is gone: the folder its agent said it works in, on this computer, that is no folder of the disk any more while the pane stands somewhere
    /// else. A pane whose folder is not there is started where the server is (`pty::spawn` leaves it out), so the agent that is asked for its session there stops at once with a
    /// code and a line that only the screen of the pane has, and the band told `stopped (exit code 2)` and no more (b2246). A pane whose place is not known says nothing: it may
    /// stand in the folder that is said, and a folder that a script names need not be one.
    pub(super) fn folder_gone(&self, cx: &App) -> Option<std::path::PathBuf> {
        if !self.local {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let folder = terminal.chat().and_then(ChatLog::folder)?;
        let elsewhere = terminal.cwd.as_ref().is_some_and(|shell| *shell != folder);
        (elsewhere && !folder.is_dir()).then_some(folder)
    }

    /// Whether a message typed in this Thread resumes it (b2415): the band stands (the program ended, or its start was given up on) and the folder it works in is there to go back
    /// to. The field then stands under the band and takes words, and the band's button, pressed with no message, is the other way on. Where the program is not installed, the
    /// Thread did not open, or its folder is gone, a message would only meet the same end again, and the band stands alone.
    pub(crate) fn resumes_on_message(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        if terminal.chat().is_some_and(did_not_open) {
            return false;
        }
        terminal.ended().is_some_and(|ended| ended.why != Why::NotInstalled) && self.folder_gone(cx).is_none()
    }

    /// The band that stands where the field was, when the Thread's program has ended: the line, and the way on. The window draws it in
    /// the field's place (`chat_ui`), as wide as the field is and no lower than `room` (the field at rest), with whatever is round the
    /// field staying round it, so that the list above does not move. Where a message resumes the Thread (`resumes_on_message`, b2415) the
    /// field stands under it instead, and the list gives way by the band.
    pub(crate) fn band(&mut self, room: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        // What a band that is gone drew is not there any more (the card and its controls: `chat-ended` and `chat-ended-...`).
        forget_named("chat-ended");
        let terminal = self.terminal.read(cx);
        // A Thread that never opened or whose program is not installed says so in one card of the room (`failed`): a band over the field
        // would say it a second time.
        if terminal.chat().is_some_and(did_not_open) {
            return None;
        }
        let ended = terminal.ended()?;
        if ended.why == Why::NotInstalled {
            return None;
        }
        FIELD_PROBES.iter().for_each(|name| forget_exact(name));
        let who = terminal.chat().map(|log| log.who.clone()).unwrap_or_default();
        let session = terminal.session().map(str::to_string);
        let command = terminal.chat_command().map(str::to_string);
        let details = terminal.chat().map(ended_details_in).unwrap_or_default();
        let Look { theme, red, dim, .. } = self.look;
        let line = match self.folder_gone(cx).filter(|_| ended.why == Why::Stopped) {
            Some(folder) => folder_gone_line(&folder),
            None => ended_line(&who, ended.code, ended.why),
        };
        // The person's own Stop of a fetch is no alarm: the dot is the quiet one.
        let alarming = ended.why != Why::NotReady(crate::adapters::Reason::Stopped) && (ended.code.is_some_and(|code| code != 0) || ended.why.is_a_start());
        let missing = command.as_deref().is_some_and(|command| screen_program_missing(&who, command));
        let said = terminal.chat().map(|log| super::failure_of(log).0).unwrap_or_default();
        let mut buttons: Vec<AnyElement> = Vec::new();
        let mut ways = start_buttons(DeadEnd::Stopped, &who, &said, false, missing, false, self.local);
        if ended.why.is_a_start() {
            ways.push(DeadEndButton::CloseTab);
        }
        for button in ways {
            match button {
                DeadEndButton::ResumeThread => {
                    // A start that was given up on, or whose adapter could not be put on the computer, has nothing to resume: it is tried again (the same press, the same probe).
                    let label = if ended.why.is_a_start() { tr!(words::TRY_AGAIN) } else { tr!("Resume Thread") };
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-resume", label, Way::Resume(session.clone()), cx));
                }
                DeadEndButton::OpenInTerminal => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-terminal", tr!(words::OPEN_IN_TERMINAL), Way::Terminal, cx));
                }
                DeadEndButton::OpenAgents => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-open-agents", tr!(words::OPEN_AGENTS), Way::OpenAgents, cx));
                }
                DeadEndButton::CloseTab => {
                    buttons.push(self.button_of(Tone::Sunken, "chat-ended-close", tr!("Close tab"), Way::CloseTab, cx));
                }
                DeadEndButton::TryAgain
                | DeadEndButton::ShowInstall
                | DeadEndButton::ContinueInCopy
                | DeadEndButton::InstallInTerminal
                | DeadEndButton::NewThread => {}
            }
        }
        // A program of the person's own that is too old for the Thread (`Reason::OldProgram`) has the agent's own line to update it, typed into a new tab and not run, and it is the first
        // way, for it is what a person is to do before `Try again` can succeed: Cursio never updates a program of theirs.
        if ended.why == Why::NotReady(crate::adapters::Reason::OldProgram)
            && self.local
            && let Some(line) = update_line_for(&who, command.as_deref())
        {
            buttons.insert(0, self.button_of(Tone::Sunken, "chat-ended-update", tr!("Update in Terminal"), Way::TypeInstall(line.to_string()), cx));
        }
        let toggle = (!details.is_empty()).then(|| {
            named(
                div()
                    .id("chat-ended-fold")
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(dim)
                    .hover(move |style| style.text_color(theme.text))
                    .child(details_trigger(self.open, theme.text_faint))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.open = !this.open;
                        cx.notify();
                    })),
                || "chat-ended-details".to_string(),
            )
            .into_any_element()
        });
        buttons.extend(toggle);
        let shown = (self.open && !details.is_empty()).then(|| {
            named(
                div()
                    .w_full()
                    .p(px(S2))
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    // What the program said, as it said it, in one text that a drag selects: the same as the card's own Details.
                    .child(crate::controls::said_words(&details.join("\n"), self.mono.clone(), META - 0.5, 16.0, dim)),
                || "chat-ended-detail-lines".to_string(),
            )
        });
        // Only S2 above and below, and less where the row that the field is at rest is lower than the buttons and S2 on both sides make (the one row is 40 and the buttons 28, so 6). Where
        // the line and the buttons stand in one row (a pane of about 540 points and more) the band is as high as the row that the field is at rest, and the list above does not move; where
        // the buttons wrap under the line the two rows take more than the 40 of the row, and the list above gives way once by what the second row takes (`window_tests/field_edges.rs` says
        // the numbers).
        let across = ((room - BUTTON) / 2.0).clamp(0.0, S2);
        let card = div()
            .id("chat-ended-card")
            .track_focus(&self.focus)
            .w_full()
            .min_w_0()
            .min_h(px(room))
            .px(px(S4))
            .py(px(across))
            .flex()
            .flex_wrap()
            .items_center()
            .content_center()
            .gap_x(px(S3))
            .gap_y(px(S2))
            .shaped(Form::Panel)
            .bg(theme.field_ground())
            // The line that the field has, where the field was: the band is a card of the Thread like the others.
            .edged(theme.outline_of(theme.field_ground()))
            .child(
                named(
                    div()
                        // The line takes the width that its words ask for (`flex: 1 1 auto`), so that the buttons stay beside it only where the whole sentence fits in one row with them and go under it
                        // where it would be squeezed into four short lines (a start that failed has three buttons and `Details`, and a sentence of a hundred letters).
                        .flex_auto()
                        .min_w(px(160.0))
                        .flex()
                        .items_start()
                        .gap(px(S2))
                        .text_size(px(ROW))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(super::reason_dot(if alarming { red } else { theme.text_faint }))
                        // A sentence runs about 75 letters before it breaks, and its last two words stay together, so that a sentence of two lines does not leave one word alone on the second
                        // (`Codex could not be downloaded: ... then try` and `again` under it, in a band as wide as the field).
                        .child(div().min_w_0().max_w(px(LINE_MEASURE)).child(SharedString::from(keep_last_two(&line)))),
                    || "chat-ended-line".to_string(),
                ),
            )
            .child(div().max_w_full().flex().flex_wrap().items_center().gap(px(S2)).children(buttons))
            .children(shown);
        Some(named(card, || "chat-ended".to_string()).into_any_element())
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
            ("Codex", Some(137), Why::Stopped, "Codex stopped (exit code 137)"),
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
    fn the_line_has_no_command_line_in_it() {
        for why in [Why::Stopped, Why::NotInstalled, Why::TimedOut] {
            let line = ended_line("Claude Code", Some(3), why);
            assert!(!line.contains("cursio") && !line.contains("--") && !line.contains('/') && !line.contains("npx"), "{line}");
        }
    }

    #[test]
    fn the_exit_code_is_what_the_engine_said_of_the_agent_and_nothing_else_that_was_said() {
        let said = |text: &str, bad| Item::Note { text: text.to_string(), bad };
        let log = |items: Vec<Item>| ChatLog { items, ..ChatLog::default() };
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
        let log = |items: Vec<Item>| ChatLog { items, ..ChatLog::default() };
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
}
