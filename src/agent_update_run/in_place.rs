//! What a press of `Update` does off the window's thread, from the program that is found to what the row says: the copy that the window starts is found, the line of the way it came is run
//! (`Way::run`), the version is read from that same copy, and where the line left it as it was the other copies of the agent are looked at too, so that a new version that stands in a copy that
//! is not started is told and not taken for an update that did nothing. An update that took is told as one only where the next Thread runs what the line changed (`tie`). The window only begins
//! this and shows what comes back (`workspace/agent_update.rs`); there is no window in it, so a test tries it with stand-ins (`verify_tests.rs`, `thread_tests.rs`).

use super::{Elsewhere, Needs, State, Way, came_of, line_for, unread, update_of};
use crate::update_check::thread_tie::{Next, Tie};
use crate::update_check::{agents, thread_program};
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
/// the time of the file, which an update can leave as they were. An update that took is last asked what the next Thread runs (`tied_to_thread`): the copy that the places have then, or the program
/// that the person named, which may be another file than the one that was changed. Where the person's setup starts the agent by a line of its own, the Thread is asked of that line (`Way::line`): a line that
/// the card does not know has no program that is known, and the update stands as it was told.
pub fn in_place(way: &Way, vendor: VendorId, line: &str, dirs: &[PathBuf], _before: Option<&str>) -> State {
    let spec = vendor.spec();
    // A configured direct launcher is authoritative even when PATH has a
    // saved preference. Never fall back to another installation if it vanishes.
    let direct = spec.default_acp_command.and_then(|cmd| cmd.split_whitespace().next()) == Some(spec.tui_binary);
    let says = |name: &str| way.says(name);
    let next = thread_program::next_thread(vendor, dirs, way.line(), &says, crate::codex_bridge::is_cursio_itself());
    // An absolute agent command also bypasses the default adapter.
    let named_directly = matches!(&next, Next::Named(path) if way.line().first().is_some_and(|word| Path::new(word) == path.as_path()));
    let pinned = !way.line().is_empty() && (direct || named_directly);
    let program = if pinned {
        match &next {
            Next::Named(path) if path.is_absolute() => Some(path.clone()),
            _ => return State::NeedsTerminal(Needs::Way),
        }
    } else {
        crate::agents::find(spec.tui_binary, dirs)
    };
    if vendor == VendorId::Omp && program.as_deref().is_none_or(|path| !path.is_absolute()) {
        return State::NeedsTerminal(Needs::Way);
    }
    let line = match program.as_deref().filter(|_| spec.update_line == Some(line)) {
        Some(program) => match line_for(spec, came_of(program)) {
            Some(line) => line,
            None => return State::NeedsTerminal(Needs::Way),
        },
        None => line.to_string(),
    };
    // A package manager has its own target. An explicit path is only
    // actionable when the card supplies a self-update for this very binary.
    if pinned && !super::self_update(&line) {
        return State::NeedsTerminal(Needs::Way);
    }
    let read = || match program.as_deref() {
        Some(program) if pinned || vendor == VendorId::Omp => agents::read_exactly(vendor, program),
        Some(program) => agents::read_at(vendor, program, dirs),
        None => agents::read_again(vendor, dirs),
    };
    // An adapter can already be on the target version. Equality after the
    // command proves availability, but only a transition proves a change.
    let named_before = match &next {
        Next::Named(path) if !pinned && program.as_deref() != Some(path.as_path()) => {
            Some(agents::read_exactly(vendor, path))
        }
        _ => None,
    };
    // A cached row can describe a different launcher, or a previous attempt
    // that wrote the file and then failed. Measure the actual baseline.
    let baseline = match read() {
        Ok(version) => version,
        Err(why) => return unread(&why),
    };
    let before = Some(baseline.as_str());
    let mut came = update_of(way, &line, program.as_deref(), spec.install, before, read);
    let stayed = match &came {
        State::Stayed { still, .. } => Some(still.clone()),
        _ => None,
    };
    if let Some(still) = stayed {
        std::thread::sleep(way.later());
        match read() {
            Ok(now) if now != still => came = State::Done { now },
            Err(why) => came = unread(&why),
            Ok(_) => {
                if !pinned && let Some(first) = program.as_deref()
                    && let Some(now) = thread_program::recover(vendor, dirs, way.line(), first, &still)
                {
                    came = State::Done { now };
                }
                if let (Some(first), State::Stayed { elsewhere, .. }) = (program.as_deref(), &mut came) {
                    *elsewhere = newer_copy(vendor, first, &still, dirs);
                }
            }
        }
    }
    if let Some(program) = program.as_deref() {
        crate::catalogue::forget_version_of(program);
    }
    // A successful exit can still leave an older launcher in place.
    if vendor == VendorId::Omp && let State::Done { now } = &came
        && crate::update_version::is_newer(now, &baseline)
    {
        return State::Failed { why: tr_f!("omp went from {} to {}. Check the CLI path before retrying.", baseline, now) };
    }
    let result = tied_to_thread(came, way, vendor, program.as_deref(), dirs);
    if let (State::Done { now }, Some(previous)) = (&result, named_before) {
        match previous {
            Ok(still) if still == *now => return State::Stayed { still, elsewhere: None },
            Err(why) => return unread(&why),
            _ => {}
        }
    }
    result
}

/// What an update that took comes to once it is asked what the next Thread runs. The Thread is not started from the copy that was found when `Update` was pressed: the shell may have told Cursio
/// which copy it runs since, the line may have put another copy ahead, and the person may have named a program of their own. Where that program is another file than the one the line changed, and it
/// says another version, the row says that the agent stayed (`State::Stayed`, with the other copy named where it is a copy that was found and is the older), and where its version cannot be read the
/// row says so. Nothing is moved and nothing is written: the person's word is only read.
pub(super) fn tied_to_thread(came: State, way: &Way, vendor: VendorId, program: Option<&Path>, dirs: &[PathBuf]) -> State {
    let State::Done { now } = &came else { return came };
    // The copy that said `now`: the one that the line was run for, or where the line took it away the one that the places have (`agents::read_at` looked for it so).
    let updated = program.filter(|path| path.exists()).map(Path::to_path_buf).or_else(|| crate::agents::find(vendor.spec().tui_binary, dirs));
    let Some(updated) = updated else { return unread(agents::OTHER_COPY) };
    let says = |name: &str| way.says(name);
    match thread_program::tie_to_thread(vendor, dirs, way.line(), &says, crate::codex_bridge::is_cursio_itself(), &updated, now) {
        Tie::Took => came,
        Tie::Stayed { still, elsewhere } => State::Stayed { still, elsewhere: elsewhere.map(|(first, at)| Elsewhere { first, at, now: now.clone() }) },
        Tie::Unread { why } => unread(&why),
    }
}

/// A copy of the agent other than `first` that says a version newer than `still`, which is what `first` says: the first of them in the order that the copies are found in. The copies are the
/// ones that the places have (`agents::find_all`, each file once); each is asked its version where it stands (`agents::read_at`), and what was kept of it is let go of.
fn newer_copy(vendor: VendorId, first: &Path, still: &str, dirs: &[PathBuf]) -> Option<Elsewhere> {
    let others: Vec<PathBuf> = crate::agents::find_all(vendor.spec().tui_binary, dirs).into_iter().filter(|copy| !crate::agents::copies::same_file(copy, first)).collect();
    others.into_iter().find_map(|copy| {
        crate::catalogue::forget_version_of(&copy);
        let now = agents::read_exactly(vendor, &copy).ok()?;
        crate::update_version::is_newer(still, &now).then(|| Elsewhere { first: first.to_path_buf(), at: copy, now })
    })
}
