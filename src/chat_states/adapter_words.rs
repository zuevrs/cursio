//! What a Thread says when the adapter of its agent could not be put on this computer (`adapters::Reason`): the reason in plain words, and what to do.
//!
//! The reason is read from what npm itself printed (`adapters::reason_of`) by the `cursio acp` that tried to start the agent, which ends the start at once and tells the window
//! in one note (`adapters::not_put_in_place_note`); the window reads the note back (`adapters::reason_in_note`) and says the reason here, in its own words and its own language,
//! as it says `did_not_start_line`. What npm printed is under `Details`, as it printed it.

use super::*;
use crate::adapters::Reason;

/// The line that a Thread says for a reason: what could not be done for the agent and why, then the one thing to do about it, joined as every line of the window joins them
/// (`io_words::with_next`). Only the causes that `npx` would meet again end a start (`Reason::npx_meets_it`); any other, which a start goes on past, is told only where the start then
/// ended as well and npm's own words said why (`ended::not_ready_in`): a folder of npm's that may not be written. The install that was slow and the start that did not end are the line
/// of a start that was given up on.
pub fn line(who: &str, reason: Reason) -> String {
    let who = match who.trim() {
        "" => tr!("The agent"),
        named => named,
    };
    let (what, next) = match reason {
        Reason::Certificate => (
            tr_f!("{agent} could not be downloaded: this network's certificate is not trusted", agent = who),
            tr!("Ask whoever runs it for its root certificate"),
        ),
        Reason::Offline => (tr_f!("{agent} could not be downloaded: the network did not answer", agent = who), tr!("Check the connection, then try again")),
        Reason::ProxyLogin => (
            tr_f!("{agent} could not be downloaded: the proxy on your network wants a sign-in first", agent = who),
            tr!("Sign in to it in a browser, then try again"),
        ),
        Reason::Registry => (
            tr_f!("{agent} could not be downloaded: the server did not give it", agent = who),
            tr!("Try again in a few minutes, or ask whoever runs this network"),
        ),
        Reason::DiskFull => (tr_f!("{agent} could not be installed: the disk is full", agent = who), tr!(super::errors_form::say::FREE_SPACE)),
        // The folder that npm may not write to: npm's own words about it are under `Details` (the start that went on through `npx` keeps only the last lines that npm printed, which
        // may not name the folder, so the line does not promise that they do).
        Reason::NoRight => (
            tr_f!("{agent} could not be installed: npm may not write to its folder", agent = who),
            tr!("Fix its permissions (see Details), then try again"),
        ),
        // The person's own Stop, an install that lost the big part of the package, and a program of their own that is too old for the Thread: the three that the first Thread of an agent
        // that has to be fetched came with (`adapters::own`). The last has the agent's own way to update in the button under the line.
        Reason::Stopped => (tr_f!("{agent} was not downloaded: you stopped it", agent = who), tr!("Press Try again to download it")),
        Reason::NoProgram => (
            tr_f!("{agent} was only partly downloaded: the connection may have dropped", agent = who),
            tr!("Check the connection, then try again"),
        ),
        Reason::OldProgram => (tr_f!("{agent} on this computer is too old for its Thread", agent = who), tr!("Update it, then try again")),
        Reason::TooSlow | Reason::Busy => return did_not_start_line(who),
    };
    crate::io_words::with_next(&what, next)
}
