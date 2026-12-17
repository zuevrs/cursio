//! The line that starts a help Thread, which has to be private: no folder of the person's, no tools of Cursio's, and nothing the agent may do without asking.
//!
//! A help Thread asks an agent that already works about a connection that does not. It is given a report that the person has read, and nothing else: it works in a folder that is made empty
//! for it, it is handed none of Cursio's tools (`--tools none`), every request for leave goes to the person (`--approve ask`), and its start is read against the agent's card
//! (`vendors::power::asked_by`) and refused unless it can do no more than answer and ask. An agent whose plain start would change files without asking (Claude Code begins in a mode that
//! does) is started in the mode of its card that asks first, and one whose card has no such mode, or says nothing of what its start may do, is not asked at all: the sheet then offers the steps
//! on this computer instead.

use super::offer::Unavailable;
use crate::catalogue::{Entry, Kind};
use crate::vendors::power::{self, Level};

/// The line that starts the private Thread of an agent, or why there can be none. It names no folder: the folder is the one that was made for the Thread, which the window gives the pane.
pub fn private_line(entry: &Entry) -> Result<String, Unavailable> {
    if entry.kind != Kind::Acp {
        return Err(Unavailable::Terminal);
    }
    // A folder that the person said for this agent in the configuration is theirs: the help Thread is not started in it.
    let alone = Entry { cwd: None, ..entry.clone() };
    let base = with_words(&alone.start_line(), " --tools none --approve ask").ok_or(Unavailable::Terminal)?;
    let asked = match power::asked_by(&base) {
        Level::Safe => return Ok(base),
        Level::Unknown => return Err(Unavailable::Unreadable),
        higher => higher,
    };
    // The mode of the card that asks before it does anything, where the card has one that a Thread takes.
    let mode = crate::vendors::by_name(&entry.name)
        .map(|id| id.spec())
        .and_then(|card| card.power.mode_power.iter().find(|row| row.level == Level::Safe && !card.power.is_terminal_only(row.id)));
    let Some(row) = mode else { return Err(Unavailable::Power(asked)) };
    let with_mode = with_words(&base, &format!(" --mode {}", row.id)).ok_or(Unavailable::Terminal)?;
    match power::asked_by(&with_mode) {
        Level::Safe => Ok(with_mode),
        other => Err(Unavailable::Power(other)),
    }
}

/// The line with `words` put among Cursio's own, before the ` -- ` that begins the agent's.
fn with_words(line: &str, words: &str) -> Option<String> {
    let at = line.find(" -- ")?;
    Some(format!("{}{}{}", &line[..at], words, &line[at..]))
}

#[cfg(test)]
mod tests;
