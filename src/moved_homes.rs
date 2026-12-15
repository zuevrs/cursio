//! The folders that a person moved their agents' files to with a variable of their shell (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME` and the rest of the ones that the cards of
//! the agents name for their folders, and `OPENCODE_DB`, which moves the file of OpenCode's database, and no others). The shell of a terminal reads the person's startup files, so an agent that is started in it finds its folder where the person put it. A window that
//! was opened from the Dock was not started by that shell and has none of the variables: it would list the sessions of the default folder, look for the sign-in there, and put the skills and the hooks
//! that Cursio installs where the agent does not look. The login shell is asked once, off the thread that draws, for the variables that it exports, and what it says is what Cursio reads wherever it
//! reads these names (`var_os`). A value that the process has itself always wins: a window that was started from a terminal, a script, a test.
//!
//! Only the names above are asked, each as one line of its own that prints the way and nothing else, and only that way is kept; nothing else the shell has is read or kept. A shell whose words are not
//! known is not asked, and says nothing. Nothing here is read in the programs that an agent runs (`cursio hooks`, `cursio mcp`): they have what the Thread's pane was given (`moved_for`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The variables that name an agent's folder, which a person may have moved and which this window reads: each is one of `config_env_vars` of a card, or the variable that moves a card's database
/// (a test says so), so that none that no card documents is ever asked for. A place that reads an agent's folder reads these through `var_os`.
pub(crate) const HOMES: &[&str] = &[
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "OMP_CODING_AGENT_DIR",
    "PI_CODING_AGENT_DIR",
    "GEMINI_CLI_HOME",
    "GROK_HOME",
    "HERMES_HOME",
    "OPENCODE_CONFIG_DIR",
    "FACTORY_HOME_OVERRIDE",
    "CURSOR_CONFIG_DIR",
    crate::vendors::opencode::DATABASE_VARIABLE,
];

/// What starts a line of the shell's answer that is one of ours (a startup file may print before it).
const MARK: &str = "cursio-home:";

/// How long the shell has the first time, and the second time when the first got no answer: a shell that reads a heavy startup file is slow when the Mac has just started.
const FIRST_ASK: Duration = Duration::from_secs(6);
const SECOND_ASK: Duration = Duration::from_secs(30);

/// How long the start of a Thread waits for the shell where it is still being asked: the first Thread of a window that was just opened is the one that can come before the answer.
pub(crate) const START_PATIENCE: Duration = Duration::from_secs(4);

/// How far the ask of the shell has got.
enum Ask {
    /// Nothing asked yet.
    NotYet,
    /// The shell is being asked, on a thread of its own.
    Out,
    /// The shell has said: the way of each variable that it exports, and none for those it does not.
    Said(HashMap<String, OsString>),
}

static ASK: Mutex<Ask> = Mutex::new(Ask::NotYet);
static SAID: Condvar = Condvar::new();

fn ask_state() -> MutexGuard<'static, Ask> {
    ASK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `name` is a word that a variable can be called without anything that a shell would take for more.
fn is_a_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
}

/// The line that makes `shell` say which of `names` it exports and what each is, in the shell's own words; none for a shell whose words are not known (what cannot be asked is left alone).
/// `printenv` is the program's, not the shell's: a name that the shell only set, and did not export, is not one that an agent that it starts would see.
fn script_for(shell: &Path, names: &[&str]) -> Option<String> {
    let names: Vec<&str> = names.iter().copied().filter(|name| is_a_name(name)).collect();
    if names.is_empty() {
        return None;
    }
    let each = |one: &dyn Fn(&str) -> String, join: &str| names.iter().map(|name| one(name)).collect::<Vec<_>>().join(join);
    match shell.file_name()?.to_str()? {
        "zsh" | "bash" | "sh" | "ksh" | "dash" => Some(each(&|name| format!("v=$(printenv {name}) && printf '{MARK}{name}=%s\\n' \"$v\""), "; ")),
        "fish" => Some(each(&|name| format!("set -qx {name}; and echo {MARK}{name}=${name}"), "; ")),
        _ => None,
    }
}

/// The variables whose agent reads a leading `~` of the value as the person's home folder: pi does it to `PI_CODING_AGENT_DIR` (`~` is the home folder and `~/x` is `x` in it), so a person who
/// wrote the variable where no shell expands it (in quotes, or in a file of the system) has a folder that pi finds and a way that is no place at all to a reader that takes it as it stands.
/// The variable of another agent is read as it stands: an agent that does not take the `~` would not have that place, and it is not read as if it did.
const HOME_TAKEN: &[&str] = &["PI_CODING_AGENT_DIR"];

/// `value` with a leading `~` or `~/` taken as the folder `home`, as pi takes it (`home` and the rest of the value put one after the other, so that `~//x` is as it is for pi). `~user`, a `~` that is
/// not the first letter, and a value that is not text are left as they are.
fn home_taken(value: OsString, home: &Path) -> OsString {
    let rest = value.to_str().and_then(|text| text.strip_prefix('~')).filter(|rest| rest.is_empty() || rest.starts_with('/')).map(str::to_string);
    match rest {
        Some(rest) => {
            let mut taken = home.as_os_str().to_owned();
            taken.push(rest);
            taken
        }
        None => value,
    }
}

/// Whether `value` is the way of a folder as an agent would take it: whole, from the root, with nothing in it that is no part of a path. A way that is not from the root is another place at each
/// prompt, and is not taken. Where the agent takes a leading `~` as the home folder (`HOME_TAKEN`) a way that begins with it is from the root.
fn is_a_way(name: &str, value: &str) -> bool {
    let from_home = HOME_TAKEN.contains(&name) && (value == "~" || value.starts_with("~/"));
    !value.trim().is_empty() && (Path::new(value).is_absolute() || from_home) && !value.chars().any(char::is_control)
}

/// What the shell said, as the way of each of `names` that it gave: the lines that carry the mark, whatever the startup files printed besides. The last line of a name wins.
fn parse(said: &str, names: &[&str]) -> HashMap<String, OsString> {
    let mut ways = HashMap::new();
    for line in said.lines() {
        let Some(rest) = line.find(MARK).map(|at| &line[at + MARK.len()..]) else { continue };
        let Some((name, value)) = rest.split_once('=') else { continue };
        if names.contains(&name) && is_a_way(name, value) {
            ways.insert(name.to_string(), OsString::from(value));
        }
    }
    ways
}

/// What `shell` says of `names`: the first time with `first` to answer and, when it was not done, once more with `second`. Slow, as it starts a shell.
fn ask(shell: &Path, names: &[&str], first: Duration, second: Duration) -> HashMap<String, OsString> {
    let Some(script) = script_for(shell, names) else { return HashMap::new() };
    parse(&crate::agents::login_shell_patiently(shell, &script, first, second), names)
}

/// Starts the ask of the person's login shell, once, on a thread of its own, unless it was started. Only the window and the server begin it, when they start: a program that an agent runs asks
/// nothing, for a hook is run at each step of a turn. It runs nowhere in a test, which never reads the shell that it was started from (`pin_in_test` is what a test gives it instead), and nowhere
/// where there is no login shell to ask.
pub(crate) fn begin() {
    if cfg!(test) {
        return;
    }
    let mut state = ask_state();
    if !matches!(*state, Ask::NotYet) {
        return;
    }
    let Some(shell) = crate::os_paths::login_shell_path() else {
        *state = Ask::Said(HashMap::new());
        return;
    };
    *state = Ask::Out;
    drop(state);
    let began = std::thread::Builder::new().name("moved-homes".into()).spawn(move || {
        let said = ask(&shell, HOMES, FIRST_ASK, SECOND_ASK);
        *ask_state() = Ask::Said(said);
        SAID.notify_all();
    });
    if began.is_err() {
        *ask_state() = Ask::Said(HashMap::new());
        SAID.notify_all();
    }
}

/// What the login shell exports as `name`, when it was asked and has said it: for a place that has its own way of reading the process's environment (one that a test pins) and takes only the shell's
/// word after it. Never waits and never asks.
pub(crate) fn from_the_shell(name: &str) -> Option<OsString> {
    // A test pins what the shell says (`pin_in_test`) and never asks it (`begin`), so the state holds no word there and the pinned ways are all there is.
    #[cfg(test)]
    if let Some(way) = PINNED.with(|slot| slot.borrow().get(name).cloned()) {
        return Some(way);
    }
    match &*ask_state() {
        Ask::Said(ways) => ways.get(name).cloned(),
        Ask::NotYet | Ask::Out => None,
    }
}

/// The value of the variable `name` as an agent that the person starts in a terminal would have it: the process's own where it has one, else what the login shell exports. Where the shell has not
/// been asked yet, or has not answered, it is the process's own or none: this never waits and never asks, so the thread that draws can call it. Where the agent takes a leading `~` of the value as the
/// person's home folder (`HOME_TAKEN`), the value is given with the home folder in its place, which is the place that the agent has.
pub(crate) fn var_os(name: &str) -> Option<OsString> {
    let value = std::env::var_os(name).or_else(|| from_the_shell(name))?;
    match crate::procinfo::home() {
        Some(home) => Some(as_taken(name, value, &home)),
        None => Some(value),
    }
}

/// `value` of the variable `name` as the agent that reads it takes it: where the agent takes a leading `~` as the person's home folder (`HOME_TAKEN`) the folder `home` is in its place,
/// and every other value, and every other variable, is as it stands. For a reader that has the value from somewhere that is not `var_os` (the line of a pane, the environment of a start).
pub(crate) fn as_taken(name: &str, value: OsString, home: &Path) -> OsString {
    if HOME_TAKEN.contains(&name) { home_taken(value, home) } else { value }
}

/// Waits, `patience` at most, for the ask of the shell where it was begun and has not answered.
fn wait_for_the_answer(patience: Duration) {
    let until = Instant::now() + patience;
    let mut state = ask_state();
    while matches!(*state, Ask::Out) {
        let Some(left) = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) else { break };
        state = SAID.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// The variables of `HOMES` that the shell exports and the process has not, with what the shell says of each: what the program of a Thread's pane is given besides what it inherits, so that its agent
/// finds its folder where the person's own terminal would. Where the shell is still being asked it is waited for, `patience` at most, on the thread that starts the pane and never on the one that
/// draws. Empty where the shell was not asked, or has nothing of them.
pub(crate) fn moved_for(patience: Duration) -> Vec<(&'static str, OsString)> {
    wait_for_the_answer(patience);
    HOMES.iter().copied().filter(|name| std::env::var_os(name).is_none()).filter_map(|name| from_the_shell(name).map(|way| (name, way))).collect()
}

#[cfg(test)]
thread_local! {
    /// What the shell is taken to have said, on ONE test thread while a `Pin` is held.
    static PINNED: std::cell::RefCell<HashMap<String, OsString>> = std::cell::RefCell::new(HashMap::new());
}

/// What a test holds while it stands in for the shell's answer: the ways that it gives, on this thread, put back to none when it is dropped.
#[cfg(test)]
pub(crate) struct Pin;

#[cfg(test)]
impl Drop for Pin {
    fn drop(&mut self) {
        PINNED.with(|slot| slot.borrow_mut().clear());
    }
}

/// The shell says these ways for the length of the test (`Pin`). The process's own environment is read first as always, so a test that pins a name keeps its own environment free of it.
#[cfg(test)]
pub(crate) fn pin_in_test(ways: &[(&str, &str)]) -> Pin {
    PINNED.with(|slot| *slot.borrow_mut() = ways.iter().map(|(name, way)| (name.to_string(), OsString::from(way))).collect());
    Pin
}

#[cfg(test)]
mod tests;
