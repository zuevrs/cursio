//! What a card knows of its agent on Windows (`build180` t1, the last slice of the card): whether the agent has a way of its own there, where
//! its program and its files stand under the person's profile, and what it asks of the computer beside itself.
//!
//! Only what was read on a page that the plan of the Windows port kept is written here, with the page named in the card; an agent that no
//! page was read for stays `Way::Unknown` with nothing under it, and the window says of it what it says everywhere. What the machine
//! decides is not repeated: that a program may be `claude.exe` or a `.cmd` shim of npm comes from `os_exec::program_names` and the PATHEXT of
//! the machine, and where the profile is comes from `os_paths`.

use super::VendorSpec;
use super::first_hour::InstallWay;
#[cfg(any(windows, any(test, test_support)))]
use std::path::{Path, PathBuf};

/// How an agent is had on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Nobody read a page that says: no claim is made, and the line that gets the agent is the one the card has for every system.
    Unknown,
    /// The agent has a program of its own for Windows.
    Native,
    /// The agent has no native way there and runs inside WSL: a line that installs it on Windows is not offered, for it would hand a person
    /// something that does not run.
    NeedsWsl,
}

/// The Windows facts of one card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnWindows {
    pub way: Way,
    /// Folders under the profile (`%USERPROFILE%`, written with the backslashes of Windows) where the agent's own installer puts its program,
    /// beside the folders of the PATH. `agents::search_dirs` looks in them, so the program is found as it is on a computer whose PATH was not
    /// told of them.
    pub program_dirs: &'static [&'static str],
    /// Files and folders under the profile where the agent keeps what is its own: its settings, its sessions and the versions of its program.
    /// The card's own home folder and the file of its MCP servers are among them (`windows_facts_tests` keeps that).
    pub places: &'static [&'static str],
    /// What the agent asks of the computer beside itself, in a few words (`Node.js 22.19 or newer`); none where nothing was read.
    pub needs: Option<&'static str>,
    /// The word that heads the ONE line of the card that gets the agent on Windows (`npm`, which a PowerShell, a `cmd` and a Git Bash all run),
    /// where the card's other lines are for a Unix shell (`curl ... | bash`); none says that every line of the card is for Windows too.
    pub install_with: Option<&'static str>,
    /// Where no line of the card is for Windows and none is known to be right there (the agent has a program for Windows, and no page that was read says how
    /// it is put there): the words that are shown in the place of a line, and that say where to look. No line is shown then, and none is made up.
    pub install_words: Option<&'static str>,
}

impl OnWindows {
    /// What a card says when no page was read for it.
    pub const UNKNOWN: OnWindows = OnWindows { way: Way::Unknown, program_dirs: &[], places: &[], needs: None, install_with: None, install_words: None };

    /// A native agent with nothing known of its places yet.
    pub const NATIVE: OnWindows = OnWindows { way: Way::Native, ..OnWindows::UNKNOWN };

    /// An agent that runs in WSL only.
    pub const NEEDS_WSL: OnWindows = OnWindows { way: Way::NeedsWsl, ..OnWindows::UNKNOWN };

    /// What the agent's row says on Windows in the place where a line that installs it would be: that it needs WSL where no distribution of it is listed on this
    /// computer (`wsl_listed`: asked once, where a card is first read), or, for a card that has no line for Windows and says where to look (`install_words`), those words.
    /// None for every other card, which has nothing to add to what the row says everywhere.
    pub fn words(&self) -> Option<&'static str> {
        self.words_when(self.way == Way::NeedsWsl && wsl_listed())
    }

    /// `words` for a computer that is said to have a distribution of WSL listed or not. Where one is listed the sentence that the agent needs WSL is not said: the person has it,
    /// and no word of the card says more of an agent that is run in it than the row says everywhere, so the card says nothing (the card's own lines for a Unix shell stay unoffered
    /// on Windows, `install_for`, since none of them is known to be run in the distribution that the person has).
    pub const fn words_when(&self, listed: bool) -> Option<&'static str> {
        match (self.way, self.install_words) {
            (Way::NeedsWsl, _) if listed => None,
            (Way::NeedsWsl, _) => Some("Needs WSL on Windows: it has no native way there."),
            (Way::Unknown | Way::Native, words) => words,
        }
    }
}

/// The names of the distributions of WSL in what `wsl.exe -l -q` printed, one to a line. The program writes UTF-16 (little-endian, with a mark or without), and some builds of it
/// write UTF-8 where `WSL_UTF8=1` is set; a computer that has no WSL, or none with a distribution, gets a message in the same coding in the place of a list, and its lines have
/// words in them (a name of a distribution has none, and `(Default)` after one is the mark of the one that starts when none is named). A computer that was said nothing, or
/// a message, lists none. Only Windows asks for it, and the tests, which read it on every system.
#[cfg(any(windows, any(test, test_support)))]
pub fn wsl_distributions(printed: &[u8]) -> Vec<String> {
    let text = wsl_text(printed);
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0');
        let name = line.strip_suffix("(Default)").map_or(line, str::trim_end);
        if name.is_empty() {
            continue;
        }
        // A line with words in it is the message: the output is no list.
        if name.contains(char::is_whitespace) {
            return Vec::new();
        }
        names.push(name.to_string());
    }
    names
}

/// What `wsl.exe` printed, as text: UTF-16 (little-endian with a mark, big-endian with a mark, or little-endian with none, which is what the program writes) or UTF-8 (with a mark or
/// without). A lone byte at the end, which no unit is made of, is dropped, and so is nothing else.
#[cfg(any(windows, any(test, test_support)))]
pub fn wsl_text(printed: &[u8]) -> String {
    match printed {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, false),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        // No mark: a letter and a zero byte after it is UTF-16 (little-endian) with an ASCII name first, which is what `wsl.exe` writes.
        [first, 0, ..] if *first != 0 => utf16(printed, false),
        // A name first that is in other letters has no zero byte in its units; what says the coding then is the end of its line, a carriage return or a line feed that is a unit of its own
        // (`\r\0\n\0`), where a text of UTF-8 has no zero byte after a line end.
        _ if printed.as_chunks::<2>().0.iter().any(|unit| matches!(unit, [b'\r' | b'\n', 0])) => utf16(printed, false),
        _ => String::from_utf8_lossy(printed).into_owned(),
    }
}

#[cfg(any(windows, any(test, test_support)))]
fn utf16(bytes: &[u8], big_endian: bool) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| if big_endian { u16::from_be_bytes(*pair) } else { u16::from_le_bytes(*pair) }).collect();
    String::from_utf16_lossy(&units)
}

/// Whether a distribution of WSL is listed on this computer, or could not be told: either way a card does not say that WSL is missing. It is asked of `wsl.exe -l -q` the first
/// time a card that needs WSL is read, which is where the cards are built, and kept for the session; the program is asked on a thread of its own and is not waited for (`Listed`): until it has answered a
/// card says nothing of WSL, and where it says that none is listed the windows are drawn again with the sentence. Only Windows is asked, and a test starts no program: a Mac, a Linux and a test have none
/// listed, which is what a card that says it needs WSL said before it was asked.
fn wsl_listed() -> bool {
    #[cfg(all(windows, not(any(test, test_support))))]
    {
        static LISTED: Listed = Listed::new();
        LISTED.read(ask_wsl, crate::os_exec::tell_windows)
    }
    #[cfg(not(all(windows, not(any(test, test_support)))))]
    {
        false
    }
}

/// What `wsl.exe` said of the distributions, kept for the session: asked once, on a thread of its own, and read without waiting by whoever draws a card. A card is built on the thread of the window, and
/// the program of a WSL that is stopped or half installed takes long to answer, or never does.
#[cfg(any(windows, any(test, test_support)))]
pub(super) struct Listed {
    state: std::sync::Mutex<Asked>,
}

/// Where the question to `wsl.exe` stands.
#[cfg(any(windows, any(test, test_support)))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Nobody has asked.
    Not,
    /// The question is out: the program has not answered.
    Out,
    /// The program answered: whether a distribution is listed (or it said nothing that could be read, which is as good as one: no card says that WSL is missing for that).
    Said(bool),
}

#[cfg(any(windows, any(test, test_support)))]
impl Listed {
    pub(super) const fn new() -> Listed {
        Listed { state: std::sync::Mutex::new(Asked::Not) }
    }

    fn set(&self, to: Asked) {
        *self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = to;
    }

    /// What `wsl.exe` said, none while it has not: what a test waits for.
    #[cfg(any(test, test_support))]
    pub(super) fn known(&self) -> Option<bool> {
        match *self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
            Asked::Said(listed) => Some(listed),
            Asked::Not | Asked::Out => None,
        }
    }

    /// Whether a distribution is listed, as far as it is known: what the program said, and until it has said it, yes, so that a card says nothing of WSL, as it says nothing where a distribution is listed.
    /// The first read starts the question (`ask`) on a thread of its own and does not wait for it; where the program says that none is listed, `changed` is called, so that the windows that drew the cards
    /// are drawn again with the sentence that WSL is needed (`os_exec::tell_windows`). Where no thread can be made the program is never asked, and that is read as a program that said nothing that could be read.
    pub(super) fn read(&'static self, ask: impl FnOnce() -> bool + Send + 'static, changed: fn()) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match *state {
                Asked::Said(listed) => return listed,
                Asked::Out => return true,
                Asked::Not => *state = Asked::Out,
            }
        }
        let started = std::thread::Builder::new().name("wsl-list".to_string()).spawn(move || {
            let listed = ask();
            self.set(Asked::Said(listed));
            if !listed {
                changed();
            }
        });
        if started.is_err() {
            self.set(Asked::Said(true));
        }
        true
    }
}

/// What `wsl.exe -l -q` says, within three seconds: a distribution is listed (or it said nothing that could be read, so none is claimed missing), or none is. A program that is not
/// found is a computer without WSL, which is where it says the same as one that has no distribution.
#[cfg(all(windows, not(any(test, test_support))))]
fn ask_wsl() -> bool {
    match ask_wsl_list(crate::agents::on_path("wsl.exe"), std::time::Duration::from_secs(3)) {
        Some(Ok(out)) => !wsl_distributions(&out.stdout).is_empty(),
        Some(Err(error)) => error.kind() != std::io::ErrorKind::NotFound,
        None => true,
    }
}

/// `wsl.exe -l -q`, run from `program` with no console window and nothing to read, and given `limit` to answer: what it printed, or why it could not be started, or none where it did
/// not answer in time (it is left to end by itself). The one place that starts the program to ask for the list: the card of an agent that needs WSL asks it (`ask_wsl`), and so does the
/// list of the shells of a new tab (`os_shell::wsl`).
#[cfg(all(windows, not(any(test, test_support))))]
pub fn ask_wsl_list(program: std::path::PathBuf, limit: std::time::Duration) -> Option<std::io::Result<std::process::Output>> {
    let (told, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = told.send(crate::os_exec::command(program).args(["-l", "-q"]).stdin(std::process::Stdio::null()).output());
    });
    heard.recv_timeout(limit).ok()
}

/// `OnWindows::words` where this program runs on Windows, and nothing elsewhere.
pub fn words_here(spec: &VendorSpec) -> Option<&'static str> {
    if cfg!(windows) { spec.windows.words() } else { None }
}

/// The lines that get an agent, as they are shown on a computer that is Windows or is not: the card's own, except that on Windows an agent with
/// no native way there has none (`Way::NeedsWsl`), so the first screen, the Thread's band and the Agents page send a person to the agent's
/// homepage and not to a line that does not give what it says, and so has an agent whose card says where to look instead (`install_words`: the
/// words are shown, see `OnWindows::words`), and an agent whose card names the line that is for Windows (`install_with`) has that line only, in
/// place of one for a Unix shell that PowerShell cannot run. Every other card, and every other system, is as the card has it.
pub fn install_for(spec: &VendorSpec, windows: bool) -> &'static [InstallWay] {
    let lines: &'static [InstallWay] = spec.install;
    if !windows {
        return lines;
    }
    match (spec.windows.way, spec.windows.install_words, spec.windows.install_with) {
        (Way::NeedsWsl, _, _) | (_, Some(_), _) => &[],
        (_, None, Some(label)) => lines.iter().position(|way| way.label == label).map_or(&[], |at| &lines[at..=at]),
        (_, None, None) => lines,
    }
}

/// `install_for` for the computer this program runs on.
pub fn install_here(spec: &VendorSpec) -> &'static [InstallWay] {
    install_for(spec, cfg!(windows))
}

/// A place of a card (`.local\bin`, written as Windows writes it) under `home`: each part is joined on its own, so the path is the same
/// whichever system reads it. Only Windows asks for it and the tests, which read it on every system: a Mac's build has no use for it.
#[cfg(any(windows, any(test, test_support)))]
pub fn under(home: &Path, rel: &str) -> PathBuf {
    rel.split('\\').filter(|part| !part.is_empty()).fold(home.to_path_buf(), |path, part| path.join(part))
}

/// The folders of `program_dirs` of the cards given, in the order of the cards and without a folder twice: the places an installer of an agent puts its program in, on a Windows
/// account (`agents::search_dirs` asks for them there only). A folder that the card writes below `AppData\Local` is in `local`, which is what `%LOCALAPPDATA%` says and is
/// not under the profile on an account that has it moved (an administrator's redirection, a profile on another drive); any other is under `home`.
#[cfg(any(windows, any(test, test_support)))]
pub fn program_dirs_under(home: &Path, local: &Path, cards: &[&VendorSpec]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for card in cards {
        for rel in card.windows.program_dirs {
            let dir = match rel.strip_prefix("AppData\\Local\\") {
                Some(inside) => under(local, inside),
                None => under(home, rel),
            };
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}
