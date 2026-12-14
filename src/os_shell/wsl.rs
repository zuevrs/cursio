//! The distributions of WSL that a PC has, as rows of the list of shells for a new tab (`list::installed`): `New Tab: WSL (Ubuntu)` opens a tab that runs `wsl.exe -d Ubuntu`, in the folder
//! of the project, and says its marks as the login shell of a WSL pane does (`marked`). What `wsl.exe -l -q` printed is read from its bytes, so that every system reads the same ones.
//! The list is asked of the program once, when a window first needs it, and again only when a list is opened a minute or more after that; it is never asked where `wsl.exe` is not
//! on the PATH, the program is given three seconds, and what it was asked is kept between the asks.

#[cfg(any(windows, test))]
use super::list::ListedShell;
#[cfg(any(windows, test))]
use std::path::Path;
#[cfg(any(windows, test))]
use std::time::{Duration, Instant};

/// How long the list that `wsl.exe` gave is believed: a list that is opened after this asks again.
#[cfg(any(windows, test))]
const KEPT: Duration = Duration::from_secs(60);

/// How long `wsl.exe` is given to answer.
#[cfg(all(windows, not(test)))]
const LIMIT: Duration = Duration::from_secs(3);

/// How long a window that opens its list for the first time waits for the answer, so that the rows are in that first list when the program is quick (it mostly is): a program that
/// takes longer is not waited for, and its rows are in the next list that is opened.
#[cfg(all(windows, not(test)))]
const PATIENCE: Duration = Duration::from_millis(300);

/// The names of the distributions in what `wsl.exe -l -q` printed (`vendors::windows::wsl_text` reads UTF-16 with a mark or without, or UTF-8), one to a line, each once, in the
/// order they were printed. A line that is no name is dropped: a PC that has no WSL, or no distribution, prints a message in its own language in the place of the list, and a
/// message has words, stops, a place or a code in it, where a name has none. The mark of the distribution that starts with no name (`(Default)`) is not part of its name.
#[cfg(any(windows, test))]
pub(super) fn distributions(printed: &[u8]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in crate::vendors::windows::wsl_text(printed).lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0');
        let name = line.strip_suffix("(Default)").map_or(line, str::trim_end);
        if is_a_name(name) && !names.iter().any(|seen| seen == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// Whether a line is the name of a distribution: one word of letters and digits (of any alphabet) with `-`, `_`, `.` and `+` in it, that begins with a letter or a digit and is
/// not longer than a name that anybody types (sixty-four letters).
#[cfg(any(windows, test))]
fn is_a_name(line: &str) -> bool {
    line.chars().next().is_some_and(char::is_alphanumeric) && line.chars().count() <= 64 && line.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

/// Whether a distribution is one that a program keeps for itself and no person opens a tab in (the two that tools which run containers make, and the one each keeps its
/// data in): it has no shell worth the name, and the list would offer it beside the ones a person installed.
#[cfg(any(windows, test))]
fn is_kept_by_a_tool(name: &str) -> bool {
    let name = name.to_lowercase();
    // The machines of Podman are `podman-machine-NAME` (the first one it makes is `podman-machine-default`), and the tunnel of `wsl-vpnkit` is a distribution that nobody opens a tab in.
    name.starts_with("podman-machine-") || name == "wsl-vpnkit" || ["docker-desktop", "rancher-desktop"].iter().any(|own| name == *own || name.strip_prefix(own).is_some_and(|rest| rest == "-data"))
}

/// The rows for the distributions that a PC has, each started by the `wsl.exe` at `program` asked for the distribution by its name (`-d NAME`); the folder is added where a tab
/// is opened (`ListedShell::words_in`). None for none: a PC with no distribution has no row of WSL.
#[cfg(any(windows, test))]
pub(super) fn rows(program: &Path, names: &[String]) -> Vec<ListedShell> {
    names
        .iter()
        .filter(|name| !is_kept_by_a_tool(name))
        .map(|name| ListedShell {
            name: tr_f!("WSL ({name})", name = name.as_str()),
            program: program.to_path_buf(),
            args: vec!["-d".to_string(), name.clone()],
            default: false,
            distribution: Some(name.clone()),
        })
        .collect()
}

/// What this program knows of the distributions of this PC: the names that `wsl.exe` last gave, when it was asked, and whether an ask is out now.
#[cfg(any(windows, test))]
pub(super) struct Known {
    names: Vec<String>,
    asked: Option<Instant>,
    out: bool,
}

/// What a list that is opened has to do about the distributions.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// Nothing: what is known is what the list shows, or an ask is out already.
    No,
    /// Nobody asked yet: ask, and wait a little for the answer.
    First,
    /// The answer is a minute old or more: ask again while the list shows what is known.
    Again,
}

#[cfg(any(windows, test))]
impl Known {
    pub(super) const fn new() -> Known {
        Known { names: Vec::new(), asked: None, out: false }
    }

    /// What a list that is opened at `now` does. The first one asks. Another asks again only when the last ask was a minute ago or more, and one that is out is not asked twice.
    pub(super) fn opened(&mut self, now: Instant) -> Ask {
        if self.out {
            return Ask::No;
        }
        let ask = match self.asked {
            None => Ask::First,
            Some(at) if now.saturating_duration_since(at) >= KEPT => Ask::Again,
            Some(_) => Ask::No,
        };
        if ask != Ask::No {
            self.out = true;
            self.asked = Some(now);
        }
        ask
    }

    /// The answer of an ask: the names it gave, which replace what was known (a distribution that was taken away is gone from the list), or none where the program could not be
    /// started or did not answer in time, which leaves what was known as it was.
    pub(super) fn heard(&mut self, names: Option<Vec<String>>) {
        self.out = false;
        if let Some(names) = names {
            self.names = names;
        }
    }

    pub(super) fn names(&self) -> &[String] {
        &self.names
    }
}

/// The distributions of this PC as rows, for a list that is opened now. Nothing where `wsl.exe` is not on the PATH (it is not started, and nothing is asked), as the window last heard of it
/// (`list::kept_program`: the folders of the PATH are not walked here, on the thread that draws the window); else what was asked of it before, and the ask itself where `Known::opened` says one
/// is due: the first waits a little for the answer, the later ones are made while the list shows what it has.
#[cfg(all(windows, not(test)))]
pub(super) fn listed() -> Vec<ListedShell> {
    static KNOWN: std::sync::Mutex<Known> = std::sync::Mutex::new(Known::new());
    let Some(program) = super::list::kept_program("wsl.exe") else {
        return Vec::new();
    };
    let lock = || KNOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let ask = lock().opened(Instant::now());
    if ask != Ask::No {
        let (told, heard) = std::sync::mpsc::channel();
        let from = program.clone();
        std::thread::spawn(move || {
            let names = match crate::vendors::windows::ask_wsl_list(from, LIMIT) {
                // A program that says it failed has no list to give (the message of a PC with no WSL is printed with a failure), and one that gave none says there are none.
                Some(Ok(out)) if out.status.success() => Some(distributions(&out.stdout)),
                Some(Ok(_)) => Some(Vec::new()),
                _ => None,
            };
            KNOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).heard(names);
            let _ = told.send(());
        });
        if ask == Ask::First {
            let _ = heard.recv_timeout(PATIENCE);
        }
    }
    rows(&program, lock().names())
}

/// A start of a distribution as the list offers it, with what makes its shell say its marks (`os_shell::unix_marks`): the words with the start of the shell after them, and the
/// variables that the start reads.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Marked {
    pub words: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// The program `words` as a start that says its marks, where it is `wsl.exe` asked for a distribution, a user and a folder and for no program to run in it (`-d NAME`, `-u USER`,
/// `--cd DIR`, or none of them): it is started with the folder of the scripts of ours that the shell reads (`shellint::installed`), as the login shell of a WSL pane is, and
/// only where the pane is to have marks at all. A program that is anything else, or that asks for a program to run (`-e`, `--`), is as the person said it.
pub(crate) fn marked(words: &[String], enabled: bool) -> Option<Marked> {
    if !cfg!(windows) || !enabled {
        return None;
    }
    let dir = crate::shellint::installed()?;
    marked_in(words, &dir.to_string_lossy(), std::env::var("WSLENV").ok().as_deref())
}

/// `marked` for a folder of scripts and a `WSLENV` that are given.
pub(super) fn marked_in(words: &[String], dir: &str, wslenv: Option<&str>) -> Option<Marked> {
    let (program, options) = words.split_first()?;
    if super::unix_shell(program) != Some(super::UnixShell::Wsl) {
        return None;
    }
    // Pairs of a flag and its value, and nothing else: a word that is none of these is a program to run, or an option that this does not know how to leave alone.
    let only_where_to_start = options.chunks(2).all(|pair| matches!(pair, [flag, value] if matches!(flag.as_str(), "-d" | "--distribution" | "-u" | "--user" | "--cd") && !value.starts_with('-')));
    if !only_where_to_start {
        return None;
    }
    let marks = super::unix_marks(program, dir, wslenv)?;
    Some(Marked { words: words.iter().cloned().chain(marks.args).collect(), env: marks.env })
}
