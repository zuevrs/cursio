//! The folder that the server tells of a pane while an agent is in front of it (`fix181_agents_by_hand`, t5, b712).
//!
//! Every 0.7 s `watch_panes` looks at the program in front of each pane and tells the windows its name and its folder (`Reply::Info`), and `cursio ps`,
//! the Board and a window that comes up later read the same words. The folder of the program in front is the folder of the PANE while that program is a
//! shell or anything a person works in, but an agent can move itself: omp started in the home folder moved to `/tmp` before it did anything (b714), and the
//! pane that held it was `/tmp` for every reader while the shell under it had not moved. A window that had seen the pane before the agent came keeps the
//! folder it knew (`Terminal::folder_while_agent`), and one that came later, or `cursio ps`, did not. The server says it for all of them: while an agent
//! is in front of the shell that a person began, the folder is the shell's, which no agent can change. A pane that was made WITH an agent's command has
//! no shell of the person's to ask, and keeps the agent's own. A server of the build before tells the agent's folder as it always did.

use std::path::PathBuf;

/// The folder to tell for a pane: `its_folder` is that of the program in front (`in_front` is its name), `shells` asks for the folder of the pane's
/// shell and is looked at only when an agent is in front, and `made_with_an_agent` is a pane that was started with a command (`agent start`, a Thread).
/// A program that is no agent of a card, a pane that was made with a command, and a shell that cannot be asked, all tell the folder of the program in front.
pub(super) fn to_tell(in_front: &str, its_folder: Option<PathBuf>, shells: impl FnOnce() -> Option<PathBuf>, made_with_an_agent: bool) -> Option<PathBuf> {
    if made_with_an_agent || crate::vendors::by_binary(in_front).is_none() {
        return its_folder;
    }
    shells().or(its_folder)
}

/// The folder of the shell of a pane that the system tells, for the look at the pane on Windows: asked for a shell that has said no folder of its own (`says_its_own`; `cmd` with no `PROMPT`
/// of ours, a bash that reads no script of ours, a program that the pane was started with: none of them has another way to say where it is), and never for one that has. PowerShell says it,
/// and its `Set-Location` moves no folder of the process, so what the system tells of it is where it began, which would put its own word back.
pub(super) fn of_a_silent_shell(says_its_own: bool, system: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    if says_its_own { None } else { system() }
}

/// Whether two writings of a folder name the same place on Windows: the same letters in any case, with `/` or `\` between them, with or without one at the end. The system writes a folder its
/// own way (the block of a program has a `\` at the end of it), and a folder that was told in words that name the same place is not told again in other words.
fn same_place(one: &str, other: &str) -> bool {
    let spelt = |folder: &str| folder.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    spelt(one) == spelt(other)
}

/// The folder that the windows are told of a pane on Windows after a look that found `found` (`PaneInner::folder_to_tell`): the folder that was found, in the words that the windows were told
/// if those name the same place; none found, the folder that the shell last said it went to (`said`), else the one that the windows were told (`told`).
pub(super) fn told_on_windows(found: Option<String>, said: Option<&str>, told: Option<&str>) -> Option<String> {
    match found {
        Some(folder) => Some(told.filter(|told| same_place(told, &folder)).map_or(folder, str::to_string)),
        None => said.or(told).map(str::to_string),
    }
}
