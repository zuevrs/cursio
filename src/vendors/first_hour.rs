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
