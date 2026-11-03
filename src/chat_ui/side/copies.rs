//! The copy of a session that a side of omp ran in. omp cannot fork a session it is not in, so its bridge copies the Thread's session file and sends the
//! side's program into the copy (`acp::omp_copy`): the copy is a session file in omp's own folder, which omp lists and the Sessions card would list, and
//! it is no part of the person's work. It goes when the side ends. A copy that cannot be taken away stays where it is, whole and named as a copy in its
//! header (`parentSession`), and is told by nothing: no row of the window waits for it.

#[cfg(not(test))]
use std::time::Duration;

/// How long the program of a side is given to end before its copy is taken away: it holds the file open while it runs, and the pane is closed at the
/// moment the card ends.
#[cfg(not(test))]
const GIVEN: Duration = Duration::from_secs(2);

/// Takes away the copy `copy` of the session `parent` among omp's sessions, once the program has had the time to end (at once in a test). Only a file that
/// says it is that copy (`omp_copy::remove`) is touched, so a mistaken id takes away nothing.
pub(super) fn leave_none(parent: String, copy: String) {
    let work = move || {
        let Some(homes) = crate::sessions::homes_here() else { return };
        let _ = crate::acp::omp_copy::remove(&homes.omp.join("sessions"), &copy, &parent);
    };
    #[cfg(test)]
    work();
    #[cfg(not(test))]
    std::thread::spawn(move || {
        std::thread::sleep(GIVEN);
        work();
    });
}
