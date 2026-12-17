//! What a Thread tells the window about files that were let go on its tab while another tab is in front (`workspace/tab_draft.rs`): whether its message takes
//! them, and what became of them. The Thread puts them on its message itself (`attach`), with its own checks, its own limit of files and its own notes, and keeps
//! the draft: the window only says which Thread, and tells the person what the Thread did.

use super::*;
use crate::reasons::Reason;

/// What `attach` did with the paths it was given, for a caller that tells the person: the files that went along with the message at once, the pictures
/// that are being made into ones the agent takes (they go along when they are done), and the files that were along already. Whatever is none of the
/// three was left out, and the Thread said why in a note of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Taken {
    pub(crate) now: usize,
    pub(crate) later: usize,
    pub(crate) already: usize,
}

impl ChatView {
    /// Whether the message takes files that are let go on the tab of this Thread, and when it does not, why: a Thread on another computer cannot be given a file of
    /// this one (the field of the Thread says the same to a drop on it).
    pub(crate) fn takes_dropped_files(&self) -> Result<(), Reason> {
        if self.local { Ok(()) } else { Err(Reason::NoFilesToAnotherComputer) }
    }

    /// `attach`, with what became of the paths.
    pub(crate) fn attach_counted(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) -> Taken {
        self.attach_judged(paths, true, cx)
    }
}
