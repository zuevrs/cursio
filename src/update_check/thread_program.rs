//! What the next Thread of an agent runs, asked of the cards, the places and the person's own words, and whether an update that took on one copy is one for it (`thread_tie` decides that).
//!
//! Two ends of an update ask it: the press of `Update`, which runs the line itself (`agent_update_run::in_place`), and the end of a line that was typed into a tab (`agents::read_after_update`, which the
//! window runs once when the tab's line is over and again every `follow::POLL_EVERY` after it). Both say a version for the agent, and both must say it of the program that a Thread will start: the copy that
//! the places have then, or what the person's environment names (Claude Code: `CLAUDE_CODE_EXECUTABLE`; Codex: `CODEX_PATH`, then `CURSIO_CODEX`).
//!
//! The person's words are asked by name and never kept (`person_says`), the program that they name is only asked its version, and nothing is run, moved or written. A test hands in the words of its own
//! (`hear`, or the argument of the function that takes them): no test is given the environment of the computer that runs it.

use super::agents;
use super::thread_tie::{self, Next, Tie};
use crate::vendors::VendorId;
use crate::vendors::npm_spec::Reach;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The word of the person's environment that Codex's adapter runs as its `codex`, which is also what keeps Cursio's relay out of the way (`acp::cli::agent_command`).
const ADAPTER_WORD: &str = "CODEX_PATH";

/// The word of the person's environment that the relay runs as its `codex` where there is no `ADAPTER_WORD` (`codex_bridge::named_codex`).
const RELAY_WORD: &str = "CURSIO_CODEX";

/// What the person's environment holds under `name`, as a Thread that begins now would find it. A test is never given the environment of the computer that runs it
/// (`adapters_own::own_of` is the same): it hears what it says it hears (`hear`), and nothing else.
pub(crate) fn person_says(name: &str) -> Option<OsString> {
    #[cfg(test)]
    return HEARD.with(|heard| heard.borrow().iter().find(|(word, _)| word == name).map(|(_, value)| value.clone()));
    #[cfg(not(test))]
    std::env::var_os(name)
}

#[cfg(test)]
thread_local! {
    static HEARD: std::cell::RefCell<Vec<(OsString, OsString)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What a test holds while it says, for its own thread, what the person's environment holds: what it heard before comes back when this is let go of.
#[cfg(test)]
pub(crate) struct Hearing(Vec<(OsString, OsString)>);

/// Says, for this thread until what comes back is let go of, what the person's environment holds under each name (`person_says`): nothing else is held.
#[cfg(test)]
pub(crate) fn hear(words: &[(&str, &std::ffi::OsStr)]) -> Hearing {
    let said = words.iter().map(|(name, value)| (OsString::from(name), value.to_os_string())).collect();
    Hearing(HEARD.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), said)))
}

#[cfg(test)]
impl Drop for Hearing {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        HEARD.with(|heard| *heard.borrow_mut() = before);
    }
}

/// What the next Thread of `vendor`'s agent runs, as its adapter is handed it when the Thread begins. Claude Code: the copy that `dirs` have where the person's environment names no program of its own
/// (`acp::cli::own_program_env`), else the program that the person named, which the adapter runs as it is. Codex: the order of `thread_tie::codex_next`. `says` is what the person's environment holds under a name,
/// `is_cursio` whether this file is Cursio's own (the relay of Codex stands in the adapter's place only then). Any other agent has no program of its own handed to its adapter: none is known.
pub(crate) fn next_thread(vendor: VendorId, dirs: &[PathBuf], says: &dyn Fn(&str) -> Option<OsString>, is_cursio: bool) -> Next {
    let spec = vendor.spec();
    match spec.acp_quirks.own_program().map(|own| own.reach) {
        Some(Reach::Variable(name)) => {
            let Some(command) = spec.default_acp_command else { return Next::Unknown };
            let command: Vec<String> = command.split_whitespace().map(str::to_string).collect();
            if let Some((_, program)) = crate::acp::cli::own_program_env(&command, false, &|word| says(word).is_some(), dirs) {
                return Next::Found(program);
            }
            says(name).and_then(|word| thread_tie::named_program(&word)).map_or(Next::Unknown, Next::Named)
        }
        Some(Reach::Relay) if vendor == VendorId::Codex => {
            thread_tie::codex_next(says(ADAPTER_WORD).as_deref(), says(RELAY_WORD).as_deref(), is_cursio, crate::agents::find(spec.tui_binary, dirs))
        }
        _ => Next::Unknown,
    }
}

/// What an update that left the copy `updated` on `now` comes to for the program that the next Thread runs (`next_thread`, asked among `dirs` and what the person's shell has told Cursio since). Only a
/// program that is another file than `updated` is started, and only for the version that it says.
pub(crate) fn tie_to_thread(vendor: VendorId, dirs: &[PathBuf], says: &dyn Fn(&str) -> Option<OsString>, is_cursio: bool, updated: &Path, now: &str) -> Tie {
    let next = next_thread(vendor, &crate::agents::with_shell_dirs(dirs), says, is_cursio);
    thread_tie::tie(now, updated, &next, crate::agents::copies::same_file, crate::update_version::is_newer, |run| agents::read_exactly(vendor, run))
}

/// `read`, the version that the agent's copy says after a line that was typed into a tab (`agents::read_after_update`), as it stands for the program that the next Thread runs. The copy that was read is the
/// one that the places have (`agents::find`). Where the next Thread runs another file than that (`next_thread`), a version that the program says too is the version that the row may say, and one that it
/// does not say is a version that nothing proves for it: what that program said before the line was never read, so whether the line changed it is not known, and the end is neither an update that took nor one
/// that did not (`agents::OTHER_COPY`), which a poll reads as nothing. A program that does not say its version is told as it is, and so is a read that failed. Where nothing is known of what a Thread
/// runs, or it is the copy that was read, the read stands.
pub(crate) fn tied_read(vendor: VendorId, dirs: &[PathBuf], read: Result<String, String>) -> Result<String, String> {
    tied_read_with(vendor, dirs, read, &person_says, crate::codex_bridge::is_cursio_itself())
}

/// `tied_read` with the person's words and the fact that this file is Cursio's own handed in.
pub(super) fn tied_read_with(
    vendor: VendorId,
    dirs: &[PathBuf],
    read: Result<String, String>,
    says: &dyn Fn(&str) -> Option<OsString>,
    is_cursio: bool,
) -> Result<String, String> {
    let Ok(now) = &read else { return read };
    let Some(updated) = crate::agents::find(vendor.spec().tui_binary, dirs) else { return read };
    match tie_to_thread(vendor, dirs, says, is_cursio, &updated, now) {
        Tie::Took => read,
        Tie::Stayed { .. } => Err(agents::OTHER_COPY.to_string()),
        Tie::Unread { why } => Err(why),
    }
}
