//! What a window does for an agent's adapter before a Thread of the agent asks for it, so that the Thread does not wait for it.
//!
//! The first is the person's own program: `own::too_old` runs it once for each file (`claude --version`, kept in `NAME.own`), and the first run of a file that was put on the Mac a
//! moment ago (an update of the agent) costs seconds for the system's first look at it. A Thread paid that before its adapter could start, so the window pays it as it starts.

use super::*;

/// Asks the person's own program of each agent whose card names a floor for its version, here and now, so that a Thread that follows finds the answer written (`own::version_of_own`:
/// the file's size and time are the key). Nothing is said of what it found: an old program is told by the Thread that needs it, and a program that cannot be run is no news. For a program
/// that did not change since it was asked, this is two small reads.
pub(super) fn ask_own_versions(w: &Where) {
    for adapter in known() {
        let _ = own::too_old(w, &adapter);
    }
}
