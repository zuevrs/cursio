//! Going back to a session needs the folder it ran in, and a row of the Sessions list may name a folder on a mount that does not answer (a share that is gone, a disk that does not wake). The
//! window asks the disk about that folder on a thread of its own and waits for it a moment (`stuck_disk`), so a click on such a row says that the folder is not answering and holds nothing; the
//! folder is not taken for gone, as a share may come back.

use super::*;
use crate::stuck_disk;

/// How the folder of a session stands, as the disk says it to a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Folder {
    There,
    Gone,
    /// The disk did not say within the time that a click waits: the folder is not known to be gone.
    NotAnswering,
}

/// Asks the disk whether `folder` is a folder, waiting for it only as long as a click waits for what it asked for by hand.
pub(super) fn standing_of(folder: &Path) -> Folder {
    let asked = folder.to_path_buf();
    match stuck_disk::within(folder, stuck_disk::PATIENCE_ASKED, move || asked.is_dir()) {
        None => Folder::NotAnswering,
        Some(false) => Folder::Gone,
        Some(true) => Folder::There,
    }
}

impl Workspace {
    /// Whether the folder of a session of this computer is there to go back to. When it is not there, or does not answer, the window says which and the click ends: a folder that does not
    /// answer is not forgotten.
    pub(super) fn resume_folder_is_there(&self, folder: &Path, cx: &mut Context<Self>) -> bool {
        let standing = standing_of(folder);
        if standing == Folder::There {
            return true;
        }
        let shown = projects::shown(folder, crate::procinfo::home().as_deref());
        let words = match standing {
            Folder::Gone => tr_f!("{shown} is not there any more.", shown = shown),
            _ => tr_f!("{shown} is not answering.", shown = shown),
        };
        cx.emit(WorkspaceEvent::Tell(words));
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_folder_that_is_there_is_there_and_one_that_is_not_is_gone() {
        let dir = crate::testkit::scratch::fresh("resume-folder");
        assert_eq!(standing_of(&dir), Folder::There);
        assert_eq!(standing_of(&dir.join("gone")), Folder::Gone);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_does_not_answer_holds_no_click_and_is_not_taken_for_gone() {
        let dir = crate::testkit::scratch::fresh("resume-folder-stuck");
        let release = crate::testkit::stuck_disk::hold_out(&dir);
        let began = Instant::now();
        assert_eq!(standing_of(&dir), Folder::NotAnswering, "the question that stands out for the folder is not asked a second time, and nothing waits for it");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the click did not wait for the disk");
        release.send(()).unwrap();
        crate::testkit::stuck_disk::until_back(&dir);
        assert_eq!(standing_of(&dir), Folder::There, "the folder is asked again once it has come back");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
