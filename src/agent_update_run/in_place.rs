//! What a press of `Update` does off the window's thread, from the program that is found to what the row says: the copy that the window starts is found, the line of the way it came is run
//! (`Way::run`), the version is read from that same copy, and where the line left it as it was the other copies of the agent are looked at too, so that a new version that stands in a copy that
//! is not started is told and not taken for an update that did nothing. The window only begins this and shows what comes back (`workspace/agent_update.rs`); there is no window in it, so a test
//! tries it with stand-ins (`verify_tests.rs`).

use super::{Elsewhere, Needs, State, Way, came_of, line_for, update_of};
use crate::update_check::agents;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// Runs the update of `vendor`'s agent as `Update` was pressed for it: `line` is the card's (or the jump to a newer major line that the row stands for), `dirs` the places that agents are looked for in,
/// and `before` the version that the row showed, none where it did not know one.
///
/// The program is the one that the window launches (`agents::find`). The card's own line updates the copy of its own installer; a copy that Homebrew or npm put there is updated by theirs
/// (`line_for`), and where the card has none for it nothing is run (`Needs::Way`): a line that is another way's would change another copy, or none, and the row would say that the update did
/// nothing. The version after the line is the one of THAT program, at its own place, and not of whichever copy the places have first once the line has run (`agents::read_at`). A line that ended well
/// and left the version where it was may have put the new one in place a moment after its end, so it is read once more before it is said that nothing changed; and a version that is still where it was
/// is looked for in the other copies of the agent (`newer_copy`). What was kept of a version of the copies that were read is let go of (`catalogue::forget_version_of`): the answer is kept by the size and
/// the time of the file, which an update can leave as they were.
pub fn in_place(way: &Way, vendor: VendorId, line: &str, dirs: &[PathBuf], before: Option<&str>) -> State {
    let spec = vendor.spec();
    let program = crate::agents::find(spec.tui_binary, dirs);
    let line = match program.as_deref().filter(|_| spec.update_line == Some(line)) {
        Some(program) => match line_for(spec, came_of(program)) {
            Some(line) => line,
            None => return State::NeedsTerminal(Needs::Way),
        },
        None => line.to_string(),
    };
    let read = || match program.as_deref() {
        Some(program) => agents::read_at(vendor, program, dirs),
        None => agents::read_again(vendor, dirs),
    };
    let mut came = update_of(way, &line, program.as_deref(), spec.install, before, read);
    let stayed = match &came {
        State::Stayed { still, .. } => Some(still.clone()),
        _ => None,
    };
    if let Some(still) = stayed {
        std::thread::sleep(way.later());
        match read() {
            Ok(now) if now != still => came = State::Done { now },
            _ => {
                if let (Some(first), State::Stayed { elsewhere, .. }) = (program.as_deref(), &mut came) {
                    *elsewhere = newer_copy(vendor, first, &still, dirs);
                }
            }
        }
    }
    if let Some(program) = program.as_deref() {
        crate::catalogue::forget_version_of(program);
    }
    came
}

/// A copy of the agent other than `first` that says a version newer than `still`, which is what `first` says: the first of them in the order that the copies are found in. The copies are the
/// ones that the places have (`agents::find_all`, each file once); each is asked its version where it stands (`agents::read_at`), and what was kept of it is let go of.
fn newer_copy(vendor: VendorId, first: &Path, still: &str, dirs: &[PathBuf]) -> Option<Elsewhere> {
    let others: Vec<PathBuf> = crate::agents::find_all(vendor.spec().tui_binary, dirs).into_iter().filter(|copy| !crate::agents::copies::same_file(copy, first)).collect();
    others.into_iter().find_map(|copy| {
        crate::catalogue::forget_version_of(&copy);
        let now = agents::read_at(vendor, &copy, dirs).ok()?;
        crate::update_version::is_newer(still, &now).then(|| Elsewhere { first: first.to_path_buf(), at: copy, now })
    })
}
