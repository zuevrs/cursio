//! omp's own protocol has two modes, `--mode rpc` and `--mode rpc-ui` (fix187, backlog b772): the same JSON lines on the same pipes, and in the
//! second omp also sends the questions of its tools (`ask`, a plan to approve) over the pipe as `extension_ui_request`, where in the first it has no
//! `ask` tool at all (`rpc-mode.ts`: `--mode rpc-ui` calls `setToolUIContext(rpcUiContext, true)`). This file is the ONE place that says what a start
//! line is: whether it names either mode, where, and what the line is with the other one. Every place that read the words `--mode rpc` to know that a
//! line is omp's own protocol (the bridge's start, the fallback to `omp acp`, the going back to a session, the list of sessions, the flags carried
//! over to omp's screen) asks it, so a line in `rpc-ui` is no longer taken for another agent's flag.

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
