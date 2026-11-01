//! What a person needs in the first hour of an agent, as slices at the end of its card (`fix164_first_hour_agents`): how to get it
//! (`InstallWay`), the line that signs in to it, and the versions that are known not to work with Cursio. Every place that tells a person one
//! of these reads the card, so the first screen, the Thread's band of an agent that is not installed and the Agents page say the same thing
//! in the same order, and a new fact about one agent is one line in ITS card and no other table.

/// One way to get an agent. The line is only ever SHOWN, copied, or typed into a terminal for the person to send: Cursio never runs an install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallWay {
    /// The word that heads the line on the Agents page: the tool that runs it (`curl`, `npm`, `bun`, `brew`).
    pub label: &'static str,
    /// The line, whole and on one line, with no Return at its end.
    pub line: &'static str,
}

/// A window of versions of an agent's own program that is known not to work with Cursio, and what a person is told about it (A3). The program's own
/// `--version` is read once (`catalogue::known_bad_with`) and the words are shown, as one dim line, only when the version is inside the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownBad {
    /// The first version in the window (it is in it).
    pub from: &'static str,
    /// The first version that is out of it: every version from `from` up to just below this one is in.
    pub before: &'static str,
    /// What is wrong and what to do, in one sentence on one line.
    pub words: &'static str,
}

impl KnownBad {
    /// Whether `version` is in the window.
    pub fn covers(&self, version: &str) -> bool {
        // `is_newer(a, b)` is `b > a`, and a text that is no version is neither above nor below any: so it is in no window.
        !crate::update_version::is_newer(version, self.from) && crate::update_version::is_newer(version, self.before)
    }
}
