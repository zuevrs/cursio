//! The pieces that a write which did not go through could not take away, because a program held them (Windows alone: a Unix takes away a file
//! that another program has open at once). A virus scanner or a sync program that is looking at the file that was just made does not let it be taken
//! away or renamed, and a write that gave up on the rename has its answer to give and no time to wait for the program. The piece is kept here, and
//! the next write of this process asks again, when the program has let go.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// The most pieces that are kept to be asked for again. A folder that a scanner holds file by file is not a list that grows without end: a piece that does
/// not fit is left where it is, and the first write of a later run takes it away (`clean_after_crashes`, which asks after the pieces of a process that is gone).
pub(super) const MOST: usize = 8;

/// `use_list`, given the pieces that were not taken away, the oldest first. One list for the process; in a test, one for each test, which runs on a thread of
/// its own: what a test keeps is not what another one finds, or fills up.
fn with_kept<R>(use_list: impl FnOnce(&mut Vec<PathBuf>) -> R) -> R {
    #[cfg(not(any(test, test_support)))]
    {
        static KEPT: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
        use_list(&mut KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }
    #[cfg(any(test, test_support))]
    {
        thread_local! {
            static KEPT: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        KEPT.with(|kept| use_list(&mut kept.borrow_mut()))
    }
}

/// Whether the refusal to take `piece` away is the one that a program which holds the file gives (`access denied`, `in use`, `locked`) and the piece is on a
/// disk of this computer. Only such a piece is kept to be asked for again. A piece that was not taken away for another reason (the folder or the disk is gone, the
/// network is) will not be taken away by asking again, and one on a share is not asked about again at all: the next write may be on the thread that draws the
/// window, and a question to a share that does not answer waits until the system gives up (`os_fs::is_far`).
pub(super) fn worth_keeping(piece: &Path, error: &Error) -> bool {
    let held = error.kind() == ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33));
    held && !crate::os_fs::is_far(piece)
}

/// Takes the piece of a write that failed away. A refusal that a program's hold gives keeps it for `again`; a piece that is not there needs nothing.
pub(super) fn take_away(piece: &Path) {
    let Err(error) = std::fs::remove_file(piece) else { return };
    if !worth_keeping(piece, &error) {
        return;
    }
    with_kept(|kept| {
        if kept.len() < MOST && !kept.iter().any(|already| already == piece) {
            kept.push(piece.to_path_buf());
        }
    });
}

/// Asks again for each piece that was kept. The ones that are gone or that the program has let go of are taken away and forgotten, and the
/// ones that are held still stay. The list is empty (and this costs one lock) for every write that came after no refusal.
pub(super) fn again() {
    with_kept(|kept| {
        kept.retain(|piece| std::fs::remove_file(piece).is_err_and(|error| worth_keeping(piece, &error)));
    });
}

/// How many pieces are kept, for a test of the bound.
#[cfg(any(test, test_support))]
pub(super) fn len() -> usize {
    with_kept(|kept| kept.len())
}
