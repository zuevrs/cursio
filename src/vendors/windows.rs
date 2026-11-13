//! What a card knows of its agent on Windows (`build180` t1, the last slice of the card): whether the agent has a way of its own there, where
//! its program and its files stand under the person's profile, and what it asks of the computer beside itself.
//!
//! Only what was read on a page that the plan of the Windows port kept is written here, with the page named in the card; an agent that no
//! page was read for stays `Way::Unknown` with nothing under it, and the window says of it what it says everywhere. What the machine
//! decides is not repeated: that a program may be `claude.exe` or a `.cmd` shim of npm comes from `os_exec::program_names` and the PATHEXT of
//! the machine, and where the profile is comes from `os_paths`.

use super::VendorSpec;
use super::first_hour::InstallWay;
#[cfg(any(windows, test))]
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

    /// What the agent's row says on Windows in the place where a line that installs it would be: that it needs WSL, or, for a card that has no line
    /// for Windows and says where to look (`install_words`), those words. None for every other card, which has nothing to add to what the row says
    /// everywhere.
    pub const fn words(&self) -> Option<&'static str> {
        match (self.way, self.install_words) {
            (Way::NeedsWsl, _) => Some("Needs WSL on Windows: it has no native way there."),
            (Way::Unknown | Way::Native, words) => words,
        }
    }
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
#[cfg(any(windows, test))]
pub fn under(home: &Path, rel: &str) -> PathBuf {
    rel.split('\\').filter(|part| !part.is_empty()).fold(home.to_path_buf(), |path, part| path.join(part))
}

/// The folders of `program_dirs` of the cards given, under `home`, in the order of the cards and without a folder twice: the places an
/// installer of an agent puts its program in, on a Windows account (`agents::search_dirs` asks for them there only).
#[cfg(any(windows, test))]
pub fn program_dirs_under(home: &Path, cards: &[&VendorSpec]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for card in cards {
        for rel in card.windows.program_dirs {
            let dir = under(home, rel);
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}
