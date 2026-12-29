//! omp's own protocol has two modes, `--mode rpc` and `--mode rpc-ui` (fix187, backlog b772): the same JSON lines on the same pipes, and in the
//! second omp also sends the questions of its tools (`ask`, a plan to approve) over the pipe as `extension_ui_request`, where in the first it has no
//! `ask` tool at all (`rpc-mode.ts`: `--mode rpc-ui` calls `setToolUIContext(rpcUiContext, true)`). This file is the ONE place that says what a start
//! line is: whether it names either mode, where, and what the line is with the other one. Every place that read the words `--mode rpc` to know that a
//! line is omp's own protocol (the bridge's start, the fallback to `omp acp`, the going back to a session, the list of sessions, the flags carried
//! over to omp's screen) asks it, so a line in `rpc-ui` is no longer taken for another agent's flag.
//!
//! It also says which of the two a Thread starts omp in (`started_with`): the card says that omp HAS the second mode (`VendorSpec::rpc_ui`), the
//! program's own `--help` says whether THIS omp lists it, and an omp that does not is started as it always was. And what a Thread does when omp ends
//! before its session began (`next_after_ended`): the next plainer way, each way once.

mod launcher;

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::vendors::{VendorSpec, rpc_ui::RpcUi};

/// The flag that names the mode in omp's start line.
pub const FLAG: &str = "--mode";
/// The mode without the questions of omp's tools: what the line of omp is by default (`default_acp_command`).
pub const RPC: &str = "rpc";
/// The mode with them.
pub const RPC_UI: &str = "rpc-ui";

/// One of the two modes of omp's own protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Rpc,
    RpcUi,
}

impl Mode {
    /// The word that names it after `--mode`.
    pub const fn word(self) -> &'static str {
        match self {
            Mode::Rpc => RPC,
            Mode::RpcUi => RPC_UI,
        }
    }

    /// The mode that a word names, whole: `rpcx` and `RPC` name none.
    fn of(word: &str) -> Option<Mode> {
        match word {
            RPC => Some(Mode::Rpc),
            RPC_UI => Some(Mode::RpcUi),
            _ => None,
        }
    }
}

/// Where a start line names one of the two modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    pub mode: Mode,
    /// The place of the first word that names it.
    pub at: usize,
    /// How many words name it: two for `--mode rpc`, one for `--mode=rpc`.
    pub len: usize,
}

impl Named {
    /// The place right after the words that name the mode.
    pub fn end(self) -> usize {
        self.at + self.len
    }
}

fn text<S: AsRef<str>>(word: &S) -> &str {
    word.as_ref()
}

/// Whether the word at `at` begins the words that name one of the two modes: `--mode rpc`, `--mode rpc-ui`, `--mode=rpc` or `--mode=rpc-ui`. A word
/// that only BEGINS with the letters of one (`rpcx`, `rpc-uix`) names none.
pub fn names_at<S: AsRef<str>>(command: &[S], at: usize) -> Option<Named> {
    let word = text(command.get(at)?);
    if word == FLAG {
        let mode = command.get(at + 1).and_then(|value| Mode::of(text(value)))?;
        return Some(Named { mode, at, len: 2 });
    }
    let value = word.strip_prefix(FLAG)?.strip_prefix('=')?;
    Mode::of(value).map(|mode| Named { mode, at, len: 1 })
}

/// The first place where `command` names one of the two modes, in either spelling.
pub fn named<S: AsRef<str>>(command: &[S]) -> Option<Named> {
    (0..command.len()).find_map(|at| names_at(command, at))
}

/// Whether `command` starts omp in either mode of its own protocol: the one question that every place asks.
pub fn is_rpc<S: AsRef<str>>(command: &[S]) -> bool {
    named(command).is_some()
}

/// Whether `command` asks omp for a mode that is no mode of its protocol (`--mode json`, `--mode=text`): omp is not taken over for such a line.
pub fn names_another<S: AsRef<str>>(command: &[S]) -> bool {
    command.iter().enumerate().any(|(at, word)| {
        let value = if text(word) == FLAG {
            command.get(at + 1).map(text)
        } else {
            text(word).strip_prefix(FLAG).and_then(|rest| rest.strip_prefix('='))
        };
        value.is_some_and(|value| Mode::of(value).is_none())
    })
}

/// `command` with the words that name its mode (where `found` says they are) put in the place of `words`.
pub fn with_words(command: &[String], found: Named, words: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(command.len() + 1);
    out.extend_from_slice(&command[..found.at]);
    out.extend(words.iter().map(|word| word.to_string()));
    out.extend_from_slice(&command[found.end()..]);
    out
}

// ---- which mode a Thread starts omp in (fix187 t2) ----

/// How long `omp --help` may take. It prints a text and ends; this is for a program that hangs.
const HELP_WITHIN: Duration = Duration::from_secs(3);
/// The most of its output that is read: omp's help is some 17 KB.
const HELP_AT_MOST: u64 = 128 * 1024;

/// Whether the text of a program's `--help` lists the mode of `fact`: the line of the flag (and the indented lines that go on from it) has the
/// mode's word among its words. A line of ANOTHER flag that names the mode in its own description (`--no-ui`: "With --mode rpc or rpc-ui: ...") is not
/// that, and neither is a line of a section that is not a flag's (an example).
pub fn help_lists(help: &str, fact: &RpcUi) -> bool {
    let words_have_it = |text: &str| text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).any(|word| word == fact.word);
    let mut in_flag = false;
    for line in help.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            in_flag = false;
        } else if trimmed.starts_with('-') {
            // The flags that begin the line (`-p, --print`, `--mode=<value>`): the line is the flag's when one of them is the one.
            in_flag = trimmed
                .split_whitespace()
                .take_while(|token| token.starts_with('-'))
                .any(|token| token.trim_end_matches(',').split('=').next() == Some(fact.flag));
        } else if line.starts_with(char::is_whitespace) {
            // Words that go on from the line above keep what it was.
        } else {
            in_flag = false;
        }
        if in_flag && words_have_it(trimmed) {
            return true;
        }
    }
    false
}

/// Where what was read from the `--help` of programs is kept: Cursio's own folder (`CURSIO_HOME` moves it), one file for the word of each mode.
fn kept_in(fact: &RpcUi) -> PathBuf {
    crate::config::data_dir().join(format!("program-help-{}.json", fact.word))
}

/// Whether the program at `path` lists the mode of `fact`, asking `help` for its text only when this file was not read before, by this process or by
/// an earlier one: the fact is kept in `kept` for the file as it is now (its path, size and time of change; a program that is replaced, an update, is
/// asked again, and so is one that was asked a day ago, as its `--version` is: `catalogue::said_once`). A text that could not be read (the program
/// does not run, or hangs) is no answer and is not kept: it says no, and the next start asks again.
///
/// Every Thread is a process of its own (`cursio acp`), so what was kept in the memory of one died with it, and each start of omp ran `omp --help`
/// first, a whole start of omp (a runtime that the system's security software looks at, a second or more on a loaded Mac), in line before the start
/// that mattered: it is the one program that `cursio acp` runs before it spawns omp (fix209, item 5: what else holds a Thread in `Starting`).
pub fn lists_kept(kept: &Path, path: &Path, fact: &RpcUi, help: impl FnOnce() -> Option<String>) -> bool {
    // A package manager can retarget a stable link to another release with
    // identical size and mtime. Only the cache follows the link, never argv[0].
    let Ok(target) = path.canonicalize() else { return help().is_some_and(|text| help_lists(&text, fact)) };
    let said = crate::catalogue::said_once(kept, &target, || help().map(|text| help_lists(&text, fact).to_string()));
    said.as_deref() == Some("true")
}

/// What `<program> --help` says, from the program itself (no model, no network: the help of omp is printed before anything else starts).
fn help_of(program: &Path) -> Option<String> {
    let (_, said, errors) = crate::catalogue::output_of_binary_within_up_to(program, &["--help"], HELP_WITHIN, HELP_AT_MOST)?;
    Some(format!("{said}\n{errors}"))
}

/// Whether the program that `program` names lists the mode of `fact` in its own help.
fn program_lists(program: &str, fact: &RpcUi) -> bool {
    let path = crate::agents::on_path(program);
    lists_kept(&kept_in(fact), &path, fact, || help_of(&path))
}

/// Whether `command` is a start of a side: the line has every word that the card adds to the line of a side (omp's `--no-tools --no-extensions`).
fn is_side(card: &VendorSpec, command: &[String]) -> bool {
    card.side.is_some_and(|way| !way.flags.is_empty() && way.flags.iter().all(|flag| command.iter().any(|word| word == flag)))
}

/// The line that a Thread starts omp with, from the line that it was given (already `--mode rpc`, as `resolve_omp_rpc_command` makes it): in the
/// mode with the questions of omp's tools where the program lists that mode in its own help, and as it was where it does not. The card says what the
/// mode is (`VendorSpec::rpc_ui`); `lists` says whether this program has it.
///
/// Left as it is: a line of a program that is not the card's (a stand-in, a wrapper of the person's own), a line that already names the other mode
/// (the person chose it), and the line of a SIDE (fix187 t4), which only reads: it is started with no tools and no extensions, so omp has no `ask`
/// tool in it and the mode that carries the questions of the tools has nothing to carry, and the plain mode is the one it was proven in (fix174,
/// `omp_side_real.py`). The card says which line is a side, never a name.
pub fn choose(card: &VendorSpec, command: &[String], lists: &dyn Fn(&str, &RpcUi) -> bool) -> Vec<String> {
    let Some(fact) = card.rpc_ui else { return command.to_vec() };
    let Some(found) = named(command).filter(|found| found.mode.word() == fact.plain) else { return command.to_vec() };
    let program = command.first().map(String::as_str).unwrap_or_default();
    if crate::vendors::by_binary(program) != Some(card.id) || is_side(card, command) || !lists(program, &fact) {
        return command.to_vec();
    }
    with_words(command, found, &[fact.flag, fact.word])
}

/// Resolve on the computer running ACP before probing help. Resume, wake and
/// protocol retries inherit this line even if an update changes the search.
pub(super) fn prepare(command: &mut Vec<String>) -> std::io::Result<()> {
    if command.first().is_some_and(|word| crate::vendors::by_binary(word) == Some(crate::vendors::VendorId::Omp)) {
        launcher::bind(command, |name| crate::agents::way_to(name, &crate::agents::search_dirs()))?;
    }
    *command = started_with(command);
    Ok(())
}

#[cfg(all(any(test, test_support), unix))]
#[test]
fn restored_omp_uses_the_selected_copy_when_search_order_changes_before_spawn() {
    use crate::testkit::programs_first;
    use super::cli;
    let _only = programs_first::alone();
    let first = programs_first::with(&["omp", "pi"]);
    let mut line = vec!["omp".to_owned(), FLAG.into(), RPC_UI.into()];
    prepare(&mut line).unwrap();
    let other = programs_first::with(&["omp"]);
    let resumed = super::omp_rpc::resumed_command(&line, "session-a");
    let cwd = first.folder();
    let own = |_: &str| false;
    let child = cli::agent_command(&cli::Start { command: &resumed, cwd, omp_rpc: true, accounts: cwd, own: &own, direct: false });
    assert_eq!(Path::new(child.cmd.get_program()), first.folder().join("omp"));
    let mut next = vec!["omp".to_owned(), FLAG.into(), RPC_UI.into()];
    prepare(&mut next).unwrap();
    assert_eq!(Path::new(&next[0]), other.folder().join("omp"));
    let mut wrapper = vec!["pi".to_owned(), FLAG.into(), RPC.into()];
    let original = wrapper.clone();
    prepare(&mut wrapper).unwrap();
    assert_eq!(wrapper, original);
}

/// The line that a Thread of omp's own protocol starts with: `choose` over the card of the program and the help of the program itself.
pub fn started_with(command: &[String]) -> Vec<String> {
    let program = command.first().map(String::as_str).unwrap_or_default();
    match crate::vendors::by_binary(program) {
        Some(id) => choose(id.spec(), command, &program_lists),
        None => command.to_vec(),
    }
}

// ---- what a Thread does when omp ends before its session began (fix187 t3) ----

/// The next way to start omp for a Thread whose omp ended before its session began (`cli::omp_falls_back`): the plainer one, each way ONCE, so there is
/// no loop: from the mode with the questions of omp's tools to the plain mode, and from the plain mode to `omp acp`. Nothing is below `omp acp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Next {
    /// The line that the Thread has from now on: what a wake starts and what the step after this one is made from.
    pub configured: Vec<String>,
    /// The line that is started now: the same, and with the session that the Thread goes back to where it has one (`--resume ID`).
    pub started: Vec<String>,
    /// Whether it is still omp's own protocol (`false` for `omp acp`, which is read as ACP).
    pub rpc: bool,
}

/// The step after the line that omp was started with, or `None` where there is none. `configured` is the line as the Thread has it, `started` the one
/// that was run (the same, with omp's own `--resume ID` where the Thread went back to a session: `omp acp` is not given that, it is asked for the session
/// by its id over ACP, as it always was).
pub fn next_after_ended(configured: &[String], started: &[String]) -> Option<Next> {
    let found = named(configured)?;
    if found.mode == Mode::RpcUi {
        let plain = |line: &[String]| named(line).map(|at| with_words(line, at, &[FLAG, RPC]));
        let configured = plain(configured)?;
        let started = plain(started).unwrap_or_else(|| configured.clone());
        return Some(Next { configured, started, rpc: true });
    }
    let acp = super::omp_rpc::fallback_omp_acp_command(configured)?;
    Some(Next { configured: acp.clone(), started: acp, rpc: false })
}
