//! Why a read of an agent's models gave no list, kept as a fact and not as a line that nobody reads (the owner's A1196: the tab of Codex said `No list until a Thread of it opens.`
//! and neither he nor the window knew whether the agent had not been fetched yet, had taken too long or had refused).
//!
//! The places where a read fails (`read_in`, `run_command`, `acp::read_models_within`) each say it as one plain line, which the tests of those places pin. `Why::of` takes such a line apart
//! once, as a pure function of it, into a reason; the reason is what the tab says in a person's words (`Why::words`) and what the window's log keeps as ONE line (`log_line`: the agent's key,
//! how long the read took, the kind of reason, and the agent's own words cut to one line and with whatever looks like a path or a key left out).

use super::not_here_yet;
use std::time::Duration;

/// The longest the agent's own words are kept in: one line of the tab, and of the log.
const MOST_SAID: usize = 120;

/// The reason a read gave no list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The read was given `secs` seconds and the agent had not answered by then.
    TimedOut { secs: u64 },
    /// The adapter that starts the agent is not on this computer yet: `npx` would fetch it at the agent's first start, which is a download, and a list of models is no reason for one.
    NotFetched,
    /// The program that lists is not in the places where programs are looked for.
    NotFound,
    /// The program is there and could not be started: what the system says, in the words of `io_words`.
    CouldNotRun { said: String },
    /// The agent wants a person signed in before it lists.
    SignIn,
    /// The agent turned the connection or the session down, in its own words, cut to one line.
    Refused { said: String },
    /// The agent or its command ended before it had listed, with the last line it said where it said one.
    Ended { said: Option<String> },
    /// It answered, and the answer holds no model that can be read.
    NoModels,
    /// Anything else, as the place that failed said it, cut to one line.
    Other { said: String },
}

/// The words of a line made one short line: its first line, nothing that turns the text round, blanks as one, cut between whole clusters.
fn one_line(said: &str) -> String {
    let first = said.lines().next().unwrap_or_default();
    let line = crate::wire::without_turning(first).split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&line, MOST_SAID).to_string()
}

impl Why {
    /// The reason for the line that a read of the agent called `who` failed with, where it was given `within` (the limit that a line that says it did not answer does not carry in a form
    /// that is read back: `elapsed::span`).
    pub(crate) fn of(raw: &str, who: &str, within: Duration) -> Why {
        const NO_ANSWER: &str = "did not answer in";
        if raw == not_here_yet(who) {
            return Why::NotFetched;
        }
        if raw.contains(NO_ANSWER) {
            return Why::TimedOut { secs: within.as_secs() };
        }
        if raw.ends_with("was not found where programs are looked for") {
            return Why::NotFound;
        }
        if let Some(rest) = raw.strip_prefix("cannot run ") {
            // `cannot run PATH: WHY`: the path is the caller's own and is not told again.
            let said = rest.split_once(": ").map_or(rest, |(_, why)| why);
            return Why::CouldNotRun { said: one_line(said) };
        }
        if raw == "the agent wants you signed in before it lists its models" {
            return Why::SignIn;
        }
        for opening in ["it would not start: ", "it would not make a session: "] {
            if let Some(said) = raw.strip_prefix(opening) {
                return Why::Refused { said: one_line(said) };
            }
        }
        if let Some(rest) = raw.strip_prefix("the agent ended") {
            // `the agent ended (exit code N) before it listed its models[: LAST LINE]`.
            let last = rest.split_once("before it listed its models").and_then(|(_, tail)| tail.strip_prefix(": ")).map(one_line).filter(|line| !line.is_empty());
            return Why::Ended { said: last };
        }
        if let Some(rest) = raw.strip_prefix("it ended with code ") {
            // `it ended with code N[: LAST LINE]`.
            let last = rest.split_once(": ").map(|(_, line)| one_line(line)).filter(|line| !line.is_empty());
            return Why::Ended { said: last };
        }
        if raw == "it was ended before it printed the models" {
            return Why::Ended { said: None };
        }
        if matches!(raw, "it listed no model that could be read" | "the agent listed no model" | "the agent's first answer lists no model") {
            return Why::NoModels;
        }
        Why::Other { said: one_line(raw) }
    }

    /// What the tab says, in a person's words: one line, with the agent's name where the sentence is about the agent.
    pub(crate) fn words(&self, who: &str) -> String {
        match self {
            Why::TimedOut { secs } => tr_f!("{agent} did not answer in {secs} s", agent = who, secs = secs),
            Why::NotFetched => tr_f!("{agent} is not on this computer yet; its first Thread puts it there", agent = who),
            Why::NotFound => tr_f!("{agent} was not found on this computer", agent = who),
            Why::CouldNotRun { said } => tr_f!("{agent} could not be started: {said}", agent = who, said = said),
            // The one reason that is a thing to do and not a thing that happened: the `Try again` under it is the second half of the sentence.
            Why::SignIn => tr_f!("Sign in to {agent}, then try again", agent = who),
            Why::Refused { said } => tr_f!("{agent} said: {said}", agent = who, said = said),
            Why::Ended { said: None } => tr_f!("{agent} stopped before it listed its models", agent = who),
            Why::Ended { said: Some(said) } => tr_f!("{agent} stopped before it listed its models: {said}", agent = who, said = said),
            Why::NoModels => tr_f!("No model came from {agent}", agent = who),
            Why::Other { said } => tr_f!("{agent}: {said}", agent = who, said = said),
        }
    }

    /// The kind of the reason as the log says it: fixed words of the window's own.
    fn kind(&self) -> &'static str {
        match self {
            Why::TimedOut { .. } => "timed out",
            Why::NotFetched => "adapter not fetched yet",
            Why::NotFound => "program not found",
            Why::CouldNotRun { .. } => "could not run",
            Why::SignIn => "needs a sign-in",
            Why::Refused { .. } => "refused",
            Why::Ended { .. } => "ended early",
            Why::NoModels => "listed no model",
            Why::Other { .. } => "failed",
        }
    }

    /// The agent's own words, where the reason has some.
    fn said(&self) -> Option<&str> {
        match self {
            Why::CouldNotRun { said } | Why::Refused { said } | Why::Other { said } => Some(said),
            Why::Ended { said } => said.as_deref(),
            _ => None,
        }
    }
}

/// The ONE line that the window's log gets when a read fails: the key of the card (never the agent's name, which a person may have written), how many seconds the read took, which try it was,
/// and the kind of reason. The agent's own words are added, cut to one line and through `window_log::clean`: what stands between quotes, a word that looks like a path, an address or a key is left
/// out, so that no token, no credential file and no more of an answer than one short line goes into it.
pub(crate) fn log_line(key: &str, secs: u64, tries: u8, why: &Why) -> String {
    let head = format!("models of {key}: read failed after {secs} s (try {tries}): {}", why.kind());
    match why.said().map(|said| crate::window_log::clean(said, MOST_SAID)).filter(|said| !said.is_empty()) {
        Some(said) => format!("{head}: {said}"),
        None => head,
    }
}
