//! The names that only a running computer can say, for the completions of the `cursio` command line: the panes and tabs of the session server
//! on this computer, and the machines that the config has. They are never written into a script (a script would be out of date as soon as a pane
//! closed): the script asks `cursio completions names panes|tabs|machines` when a name is being typed. That answers within `WITHIN` and says
//! nothing, and ends well, for every way it can fail (no server, a server that is slow or of another build, a config that cannot be read), so that
//! a completion is never a message in the middle of a prompt and never a prompt that waits.
//!
//! `POINTING` is the table of where a name stands on the line, and the three scripts are made from it, as they are from `VERBS`.

use super::Shell;
use crate::wire::PaneInfo;
use std::io::Write;
use std::time::Duration;

/// What a word of the command line names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    /// The panes of the session server on this computer (`cursio ps`).
    Panes,
    /// The tabs that were opened as a group on it (`cursio tab ls`).
    Tabs,
    /// The `[[machine]]` entries of the config (`--machine NAME`).
    Machines,
}

impl Names {
    pub const ALL: [Names; 3] = [Names::Panes, Names::Tabs, Names::Machines];

    /// How the scripts say it to `cursio completions names`.
    pub fn word(self) -> &'static str {
        match self {
            Names::Panes => "panes",
            Names::Tabs => "tabs",
            Names::Machines => "machines",
        }
    }

    pub fn of_word(word: &str) -> Option<Names> {
        Names::ALL.into_iter().find(|names| names.word() == word)
    }
}

/// Where a name stands after a verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// The first word after the verb that is not a flag (`cursio read PANE`, `cursio close --subtree PANE`).
    First,
    /// The first word that is not a flag after this word, which itself follows the verb (`cursio tab go TAB`).
    After(&'static str),
}

/// A place on the command line where a name is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointing {
    pub verb: &'static str,
    pub at: At,
    pub names: Names,
}

const fn pointing(verb: &'static str, at: At, names: Names) -> Pointing {
    Pointing { verb, at, names }
}

/// Every place where a name is typed after a verb. (After a flag, the flags say it: `flag_names`.)
pub const POINTING: &[Pointing] = &[
    pointing("read", At::First, Names::Panes),
    pointing("send", At::First, Names::Panes),
    pointing("keys", At::First, Names::Panes),
    pointing("answer", At::First, Names::Panes),
    pointing("wait", At::First, Names::Panes),
    pointing("name", At::First, Names::Panes),
    pointing("close", At::First, Names::Panes),
    pointing("restart", At::First, Names::Panes),
    pointing("agent", At::After("prompt"), Names::Panes),
    pointing("agent", At::After("stop"), Names::Panes),
    pointing("agent", At::After("explain"), Names::Panes),
    pointing("tab", At::After("go"), Names::Tabs),
    pointing("tab", At::After("close"), Names::Tabs),
    pointing("machine", At::First, Names::Machines),
    pointing("machine", At::After("update"), Names::Machines),
];

/// What the word after a flag names: the machine after `--machine`, the pane after `--pane`.
pub fn flag_names(flag: &str) -> Option<Names> {
    match flag {
        "--machine" => Some(Names::Machines),
        "--pane" => Some(Names::Panes),
        _ => None,
    }
}

/// The places of one verb.
pub fn pointing_of(verb: &str) -> impl Iterator<Item = &'static Pointing> + '_ {
    POINTING.iter().filter(move |place| place.verb == verb)
}

/// How long a completion waits for what it asks.
pub const WITHIN: Duration = Duration::from_millis(300);

/// The most that is offered: a computer that runs more panes than this has a list too long to read in a menu.
const MOST: usize = 200;

/// The most characters of what is said beside a name (fish shows it, in a column that has the room of a terminal's width).
const ABOUT: usize = 50;

/// `work`, run on a thread of its own, and what it gave when it was quick: nothing after `limit`, and nothing when it panicked. A thread that is
/// still waiting for a server is left to the end of the process, which is about to come.
pub fn bounded<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("completion names".into())
        .spawn(move || {
            let _ = send.send(work());
        })
        .ok()?;
    receive.recv_timeout(limit).ok()
}

/// A name and the few words that say what it is.
pub type Line = (String, String);

/// What is said beside a pane or tab: its name where it has one, else its program or folder.
fn said_of(name: Option<&str>, program: &str, folder: Option<&str>) -> String {
    let words = match (name.map(str::trim).filter(|name| !name.is_empty()), folder) {
        (Some(name), _) => name.to_string(),
        (None, Some(folder)) if program.trim().is_empty() => folder.to_string(),
        (None, _) => program.trim().to_string(),
    };
    beside(&words)
}

/// Words as they stand beside a name, in the one line that a menu has for them. A program and a folder are named by whoever made them, and the host of a Computer is what a file
/// says, and a shell prints these words as they come: a control character in them (a line end that begins another name, a tab, an escape that sets a title, a bell) is a space, and a mark that
/// turns the line round is left out.
fn beside(words: &str) -> String {
    let words: String = words.chars().filter(|ch| !crate::wire::is_turning(*ch)).map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    crate::graphemes::head(words.trim(), ABOUT).to_string()
}

/// The panes as names to offer: their numbers, in order, each with its name or its program.
pub fn pane_lines(panes: &[PaneInfo]) -> Vec<Line> {
    let mut found: Vec<&PaneInfo> = panes.iter().collect();
    found.sort_by_key(|pane| pane.id);
    found.into_iter().map(|pane| (pane.id.to_string(), said_of(pane.name.as_deref(), &pane.process, pane.cwd.as_deref()))).collect()
}

/// The tabs that were opened as a group as names to offer: their numbers, in order, each with the first name that one of its panes has, or else the
/// first folder (what `cursio tab ls` says of it).
pub fn tab_lines(panes: &[PaneInfo]) -> Vec<Line> {
    let mut found: Vec<(u32, Option<String>, Option<String>)> = Vec::new();
    let mut sorted: Vec<&PaneInfo> = panes.iter().filter(|pane| pane.tab.is_some()).collect();
    sorted.sort_by_key(|pane| pane.id);
    for pane in sorted {
        let Some(tab) = pane.tab else { continue };
        let name = pane.name.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string);
        match found.iter_mut().find(|(have, _, _)| *have == tab) {
            Some((_, kept_name, kept_folder)) => {
                if kept_name.is_none() {
                    *kept_name = name;
                }
                if kept_folder.is_none() {
                    *kept_folder = pane.cwd.clone();
                }
            }
            None => found.push((tab, name, pane.cwd.clone())),
        }
    }
    found.sort_by_key(|(tab, _, _)| *tab);
    found.into_iter().map(|(tab, name, folder)| (tab.to_string(), said_of(name.as_deref(), "", folder.as_deref()))).collect()
}

/// The machines of the config as names to offer, in the order they are written, each with the host it reaches.
pub fn machine_lines(config: &crate::config::Config) -> Vec<Line> {
    config.machines.iter().map(|machine| (machine.name.trim().to_string(), beside(&machine.host))).collect()
}

/// Whether the script of `shell` takes `name` for the one word that it is, which is the question that is put to the shell the completion is written for: the helper is told
/// it with `--shell`, and a script that does not say (`None`: an older one, or a person who asks by hand) is held to the strictest of them. A name that is a Computer's own,
/// called anything, is not to be run or changed by a Tab.
///
/// bash's `compgen -W` expands what it is given: `$(...)`, a backquote and `<(...)` are run, `$HOME`, `{a,b}`, `~root`, quotes and a `\` are read, and `*`, `?`, `[a-z]` and
/// `@(a|b)` are matched against the files of the folder the person is in, and the word that comes back is split at white space: so for bash a name is left out that has any of those in it.
/// zsh and fish are held to the same list for now: their scripts hand a name on as it is, but no zsh or fish was here to try a name like those, and a name that is left out costs a person
/// a word typed in full, where one that is run costs more.
///
/// The script of PowerShell reads nothing of a name: what it is not bare it writes in single quotes (`$add`: a quote of a name is doubled), where PowerShell reads nothing at all, so a
/// space, a `$`, a quote, a bracket or a `*` in a name is that letter and no more, and the person is given the name quoted whole. What no quote makes one word is a name that has a
/// line end in it (it would begin the line of another name), a tab (it ends the name, and begins the words beside it) or another control character (an escape is read by the terminal
/// that shows the menu): those are left out, and so is a name that is nothing.
fn is_one_word(name: &str, shell: Option<Shell>) -> bool {
    if name.is_empty() || name.chars().any(|mark| mark.is_control() || matches!(mark, '\u{2028}' | '\u{2029}')) {
        return false;
    }
    match shell {
        Some(Shell::PowerShell) => true,
        Some(Shell::Bash | Shell::Zsh | Shell::Fish) | None => {
            !name.starts_with('~') && !name.chars().any(|mark| mark.is_whitespace() || "$`\\'\"<>{}*?[]()".contains(mark))
        }
    }
}

/// What `cursio completions names` prints: one name to a line, and with `described` a tab and the few words after each. A name that is not one word
/// to the shell that asks (`is_one_word`) is left out, and no more than `MOST` are offered.
pub fn render(lines: &[Line], described: bool, shell: Option<Shell>) -> String {
    let mut text = String::new();
    for (name, about) in lines.iter().filter(|(name, _)| is_one_word(name, shell)).take(MOST) {
        text.push_str(name);
        if described && !about.is_empty() {
            text.push('\t');
            text.push_str(about);
        }
        text.push('\n');
    }
    text
}

/// What is known now of one kind of name, from where it is asked: nothing when it cannot be had.
fn lines_of(kind: Names, panes: fn() -> Option<Vec<PaneInfo>>, config: fn() -> crate::config::Config) -> Vec<Line> {
    match kind {
        Names::Panes => panes().map(|panes| pane_lines(&panes)).unwrap_or_default(),
        Names::Tabs => panes().map(|panes| tab_lines(&panes)).unwrap_or_default(),
        Names::Machines => machine_lines(&config()),
    }
}

/// The panes of the session server on this computer, when one answers: it is never started for a completion.
fn panes_here() -> Option<Vec<PaneInfo>> {
    let mut line = crate::control::connect_to(None, false).ok()?;
    crate::control::panes_of(&mut line).ok()
}

/// The config as it is now; a file that cannot be read gives the defaults, which name no machine, and nothing is said of it.
fn load_config() -> crate::config::Config {
    crate::config::Config::load().0
}

/// `cursio completions names KIND [--described] [--shell SHELL]`: the names, written to `out` as `render` has them for the shell that asks. Always 0: a completion that cannot be
/// had is an empty one, and no word of it is an error.
pub fn command(kind: Names, described: bool, shell: Option<Shell>, out: &mut dyn Write) -> i32 {
    command_in(kind, described, shell, WITHIN, panes_here, load_config, out)
}

/// `command` with the time it may take and where the names come from given, for a test that has no session server (and must not ask the one of
/// the person who runs it).
pub fn command_in(
    kind: Names,
    described: bool,
    shell: Option<Shell>,
    within: Duration,
    panes: fn() -> Option<Vec<PaneInfo>>,
    config: fn() -> crate::config::Config,
    out: &mut dyn Write,
) -> i32 {
    let lines = bounded(within, move || lines_of(kind, panes, config)).unwrap_or_default();
    let _ = out.write_all(render(&lines, described, shell).as_bytes());
    0
}
