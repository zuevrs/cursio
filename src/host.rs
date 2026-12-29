//! What the program that hosts the engine hands it when it starts, for the few things that only a program with a window has: the log that the libraries
//! under it write to, the languages that the system prefers, the check of a pattern with a regular expression, the decoder of pictures that the scripted
//! app carries, the listening to the files of a plugin's folder, the list of what happened to the window, the file of the window's own log, the squeezing of a program on its way
//! to another computer and the checks of strict mode that the tests and the scripted app run over the lines that are sent to an agent (`acp::strict`). `main` tells them once, at its start (the root names the features and the libraries),
//! and a program that told nothing is the session server: its words for the log go nowhere, it knows no language of the system, it can say nothing of a
//! pattern, it decodes only what the engine decodes itself, it sends a program as it is and it looks at a plugin's folder by reading it again. A test finds what its own build has,
//! which is what the code that named the libraries found.

use serde_json::Value;
use std::fmt::Arguments;
use std::sync::OnceLock;

/// How loud a word for the log is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Warn,
    Info,
}

/// Where a word for the log goes: how loud it is, the module that says it (as `log` names a target) and the words.
pub type Say = fn(Level, &str, Arguments<'_>);
/// How the system is asked for the languages that the person prefers, the most wanted first.
pub type Languages = fn() -> Vec<String>;
/// Whether a text matches the whole of a pattern, as a pattern of an `input` of a page does; none where it cannot be said.
pub type Matches = fn(&str, &str) -> Option<bool>;
/// How a picture that is not a PNG is decoded into its width, its height and its pixels (RGBA, row by row).
pub type Decoder = fn(&[u8]) -> Option<(u32, u32, Vec<u8>)>;

/// How what is read from a file is made a gzip stream, as `gzip -dc` takes it out, level and all.
pub type Squeeze = for<'a> fn(Box<dyn std::io::Read + 'a>) -> Box<dyn std::io::Read + 'a>;

/// A listening to a folder that is up: what keeps it up (it stops when that is dropped) and the wakes, one each time the files have been still.
pub type Listening = (Box<dyn std::any::Any + Send>, std::sync::mpsc::Receiver<()>);
/// How a folder of a plugin is listened to, if it can be.
pub type PluginWatch = fn(&std::path::Path) -> Option<Listening>;
/// Where a line of the window's own log is told to the page that lists what happened to the window (`diag_live`).
pub type WindowNote = fn(&str);
/// How a line is written into the file of the window's own log (`window_log`), which a program with no window has none of.
pub type WindowLog = fn(&str);

/// What strict mode asks of the lines that are built for an agent and of the requests that an agent made: they are held against the schema of the protocol,
/// as a real adapter holds them (`acp::strict`, which has the words of it). Only a test and the scripted app have the checks.
pub trait Strict: Sync {
    /// An agent made a request: its answer is checked against the answer of this method.
    fn heard(&self, id: &Value, method: &str);
    /// A request is built.
    fn on_request(&self, method: &str, params: &Value);
    /// A notice is built.
    fn on_notice(&self, method: &str, params: &Value);
    /// The answer to a request of the agent is built.
    fn on_reply(&self, id: &Value, result: &Value);
    /// A refusal is built.
    fn on_refuse(&self, id: &Value, code: i64, message: &str);
}

/// The host owns the setup locations and the details of a preview. The plan only chooses which agents to ask about.
pub(crate) trait SetupPreview {
    type Output;
    fn would_put_in(&self, agent: crate::welcome::Agent) -> Self::Output;
}

/// A window returns false when its channel has closed.
pub type MemoryListener = Box<dyn FnMut(crate::memory::pressure::Pressure) -> bool + Send>;

/// The optional services of the host. The session server supplies none.
#[derive(Clone, Copy, Default)]
pub struct Hooks {
    pub deterministic_clock: Option<fn() -> bool>,
    pub say: Option<Say>,
    pub languages: Option<Languages>,
    pub matches: Option<Matches>,
    pub decoder: Option<Decoder>,
    pub memory_watch: Option<fn(MemoryListener) -> bool>,
    pub plugin_watch: Option<PluginWatch>,
    pub window_note: Option<WindowNote>,
    pub window_log: Option<WindowLog>,
    pub squeeze: Option<Squeeze>,
    pub strict: Option<&'static dyn Strict>,
}

static TOLD: OnceLock<Hooks> = OnceLock::new();

/// The program tells what it has. The first word stands, so what was read cannot change under the code that read it.
pub fn set(hooks: Hooks) {
    let _ = TOLD.set(hooks);
}

fn told() -> Hooks {
    TOLD.get().copied().unwrap_or_else(untold)
}

/// Only a scripted host can request fixed times and a fixed time zone.
pub fn deterministic_clock() -> bool {
    told().deterministic_clock.is_some_and(|fixed| fixed())
}

/// A word for the log of the window, loud (`target` is the module that says it); nowhere in a program that has none.
pub fn warn(target: &str, words: Arguments<'_>) {
    if let Some(say) = told().say {
        say(Level::Warn, target, words);
    }
}

/// A word for the log of the window, quiet; nowhere in a program that has none.
pub fn info(target: &str, words: Arguments<'_>) {
    if let Some(say) = told().say {
        say(Level::Info, target, words);
    }
}

/// The languages that the person asked the system for, the most wanted first; none in a program that cannot ask.
pub fn system_languages() -> Vec<String> {
    told().languages.map_or_else(Vec::new, |languages| languages())
}

/// Whether the text matches the whole of the pattern, where that can be said (a program with no regular expressions says nothing).
pub fn pattern_matches(pattern: &str, text: &str) -> Option<bool> {
    told().matches.and_then(|matches| matches(pattern, text))
}

/// A picture that is not a PNG, decoded; nothing in a program that carries no decoder.
pub fn decode_image(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    told().decoder.and_then(|decode| decode(bytes))
}

/// Hosts without a source of memory notices leave the caller to poll.
pub fn listen_memory(heard: MemoryListener) -> bool {
    told().memory_watch.is_some_and(|watch| watch(heard))
}

/// The folder of a plugin listened to, as the system tells that its files changed; none in a program that cannot (it reads the folder again instead).
pub fn listen_to_plugin(root: &std::path::Path) -> Option<Listening> {
    told().plugin_watch.and_then(|listen| listen(root))
}

/// One thing that happened to the window, told to the page that lists them; nowhere in a program that has no window.
pub fn window_note(words: &str) {
    if let Some(note) = told().window_note {
        note(words);
    }
}

/// One line into the file of the window's own log, as it keeps it (`window_log::note`); nowhere in a program that has no window.
pub fn window_log(words: &str) {
    if let Some(write) = told().window_log {
        write(words);
    }
}

/// Whether this program can send a program to another computer compressed: the library that makes the stream is the window's.
pub fn can_squeeze() -> bool {
    told().squeeze.is_some()
}

/// What is read from `from`, as a gzip stream where this program can make one, and as it is where it cannot.
pub fn squeezed<'a>(from: Box<dyn std::io::Read + 'a>) -> Box<dyn std::io::Read + 'a> {
    match told().squeeze {
        Some(squeeze) => squeeze(from),
        None => from,
    }
}

/// An agent made a request (`Strict::heard`); nothing in a program that has no strict mode.
pub fn strict_heard(id: &Value, method: &str) {
    if let Some(checks) = told().strict {
        checks.heard(id, method);
    }
}

/// A request is built for an agent (`Strict::on_request`).
pub fn strict_request(method: &str, params: &Value) {
    if let Some(checks) = told().strict {
        checks.on_request(method, params);
    }
}

/// A notice is built for an agent (`Strict::on_notice`).
pub fn strict_notice(method: &str, params: &Value) {
    if let Some(checks) = told().strict {
        checks.on_notice(method, params);
    }
}

/// The answer to a request of an agent is built (`Strict::on_reply`).
pub fn strict_reply(id: &Value, result: &Value) {
    if let Some(checks) = told().strict {
        checks.on_reply(id, result);
    }
}

/// A refusal is built for an agent (`Strict::on_refuse`).
pub fn strict_refuse(id: &Value, code: i64, message: &str) {
    if let Some(checks) = told().strict {
        checks.on_refuse(id, code, message);
    }
}

#[cfg(not(test))]
fn untold() -> Hooks {
    Hooks::default()
}

/// What a test finds when nothing was told: what its own build has, which is what the window's program tells (`host_gui`), and strict mode, which every test has.
#[cfg(test)]
fn untold() -> Hooks {
    #[cfg(feature = "gui")]
    let own = crate::host_gui::hooks();
    #[cfg(not(feature = "gui"))]
    let own = Hooks::default();
    Hooks { strict: Some(&crate::acp::strict::CHECKS), ..own }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_nobody_listens_to_and_a_file_that_is_no_picture_come_to_nothing() {
        warn("cursio::hooks", format_args!("a word for a log that may not be there"));
        info("cursio::hooks", format_args!("and a quieter one"));
        assert_eq!(decode_image(b"this is not a picture"), None);
    }

    #[test]
    fn a_program_that_was_told_nothing_has_no_language_no_pattern_and_no_listening() {
        let plain = Hooks::default();
        assert!(plain.memory_watch.is_none());
        assert!(plain.deterministic_clock.is_none());
        assert!(plain.say.is_none() && plain.languages.is_none() && plain.matches.is_none() && plain.decoder.is_none() && plain.plugin_watch.is_none() && plain.window_note.is_none() && plain.window_log.is_none() && plain.squeeze.is_none() && plain.strict.is_none());
    }

    #[test]
    fn a_test_finds_what_its_own_build_has() {
        let found = untold();
        assert_eq!(found.deterministic_clock.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.say.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.languages.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.matches.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.memory_watch.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.plugin_watch.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.window_note.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.window_log.is_some(), cfg!(feature = "gui"));
        assert_eq!(found.squeeze.is_some(), cfg!(feature = "gui"));
        assert!(found.strict.is_some(), "every test is held to the protocol's schema");
        assert_eq!(found.decoder.is_some(), cfg!(feature = "offscreen"));
    }
}
