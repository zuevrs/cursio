//! What a press of `Update` does off the window's thread, from the program that is found to what the row says: the copy that the window starts is found, the line of the way it came is run
//! (`Way::run`), the version is read from that same copy, and where the line left it as it was the other copies of the agent are looked at too, so that a new version that stands in a copy that
//! is not started is told and not taken for an update that did nothing. An update that took is told as one only where the next Thread runs what the line changed (`tie`). The window only begins
//! this and shows what comes back (`workspace/agent_update.rs`); there is no window in it, so a test tries it with stand-ins (`verify_tests.rs`, `thread_tests.rs`).

use super::{Elsewhere, Needs, State, Way, came_of, line_for, unread, update_of};
use crate::update_check::thread_tie::{Next, Tie};
use crate::update_check::{agents, thread_program};
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// Runs the update of `vendor`'s agent as `Update` was pressed for it: `line` is the card's, `dirs` the places that agents are looked for in,
/// and `before` the version that the row showed, none where it did not know one.
///
/// The program is the one that the window launches (`agents::find`). The card's own line updates the copy of its own installer; a copy that Homebrew or npm put there is updated by theirs
/// (`line_for`), and where the card has none for it nothing is run (`Needs::Way`): a line that is another way's would change another copy, or none, and the row would say that the update did
/// nothing. The version after the line is the one of THAT program, at its own place, and not of whichever copy the places have first once the line has run (`agents::read_at`). A line that ended well
/// and left the version where it was may have put the new one in place a moment after its end, so it is read once more before it is said that nothing changed; and a version that is still where it was
/// is looked for in the other copies of the agent (`newer_copy`). What was kept of a version of the copies that were read is let go of (`catalogue::forget_version_of`): the answer is kept by the size and
/// the time of the file, which an update can leave as they were. An update that took is last asked what the next Thread runs (`tied_to_thread`): the copy that the places have then, or the program
/// that the person named, which may be another file than the one that was changed. Where the person's setup starts the agent by a line of its own, the Thread is asked of that line (`Way::line`): a line that
/// an adapter does not identify leaves only the selected CLI available for verification.
pub fn in_place(way: &Way, vendor: VendorId, line: &str, dirs: &[PathBuf], before: Option<&str>) -> State {
    for_offer(way, vendor, line, dirs, before, None)
}

pub(crate) fn for_offer(way: &Way, vendor: VendorId, line: &str, dirs: &[PathBuf], before: Option<&str>, target: Option<&str>) -> State {
    // Two windows can hold the same old row. Serialize only this card,
    // then measure again inside the lock before deciding to install.
    use std::sync::{Arc, LazyLock, Mutex};
    static INSTALLERS: LazyLock<Mutex<std::collections::HashMap<VendorId, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);
    let installer = INSTALLERS.lock().unwrap_or_else(|error| error.into_inner()).entry(vendor).or_default().clone();
    let _guard = installer.lock().unwrap_or_else(|error| error.into_inner());
    let spec = vendor.spec();
    // Only the selected card can supply a command. Derive the package
    // manager from the measured installation below, never from caller text.
    if spec.update_line != Some(line) {
        return State::NeedsTerminal(Needs::Way);
    }
    // A configured direct launcher is authoritative even when PATH has a
    // saved preference. Never fall back to another installation if it vanishes.
    let direct = direct_launcher(vendor, way.line());
    let says = |name: &str| way.says(name);
    let next = thread_program::next_thread(vendor, dirs, way.line(), &says, crate::codex_bridge::is_cursio_itself());
    let pinned = direct && !way.line().is_empty();
    let program = if pinned {
        match &next {
            Next::Named(path) if path.is_absolute() => Some(path.clone()),
            _ => return State::NeedsTerminal(Needs::Way),
        }
    } else {
        crate::agents::find(spec.tui_binary, dirs)
    };
    let Some(program) = program.as_deref().filter(|path| path.is_absolute()) else {
        return State::NeedsTerminal(Needs::Way);
    };
    // A queued press can outlive a PATH change. Check the card's copy
    // before probing it and again before handing control to the installer.
    let selected = match &next {
        Next::Named(path) | Next::Found(path) => path.as_path(),
        Next::Unknown => program,
    };
    use crate::update_check::reread::Stamp;
    let Some(installer_stamp) = Stamp::of(program) else { return unread(agents::OTHER_COPY) };
    let selected_stamp = Stamp::of(selected);
    if let Some(word) = way.measured.as_deref()
        && selected_stamp.as_ref().is_none_or(|stamp| stamp.word() != word)
    {
        return unread(agents::OTHER_COPY);
    }
    let Some(line) = line_for(spec, came_of(program)) else {
        return State::NeedsTerminal(Needs::Way);
    };
    // A package manager has its own target. An explicit path is only
    // actionable when the card supplies a self-update for this very binary.
    if pinned && super::update_args(&line).is_none() {
        return State::NeedsTerminal(Needs::Way);
    }
    // Only the post-install probe of a managed migration can follow a move.
    let read = || if direct { agents::read_exactly(vendor, program) } else { agents::read_at(vendor, program, dirs) };
    // An adapter can already be on the target version. Equality after the
    // command proves availability, but only a transition proves a change.
    let named_before = match &next {
        Next::Named(path) if !pinned && program != path.as_path() => {
            Some(agents::read_exactly(vendor, path))
        }
        _ => None,
    };
    // A cached row can describe a different launcher, or a previous attempt
    // that wrote the file and then failed. Measure the actual baseline.
    let baseline = match agents::read_exactly(vendor, program) {
        Ok(version) => version,
        Err(why) => return unread(&why),
    };
    // A shim can print the target once and then fail, including after an
    // interrupted attempt. Check it before either skipping or running the card.
    if direct && let Err(why) = verified_launcher(way, vendor, dirs, Some(program), Some(&baseline)) {
        return unread(&why);
    }
    let covered = named_before.is_none() && super::verification::covered(before, target, &baseline);
    // A successful no-op must not promote a pre-existing newer PATH
    // neighbour. Only a new or measurably upgraded candidate can take over.
    let mut previous_copies = std::collections::HashMap::new();
    if direct && !pinned && target.is_some() && !covered {
        for path in crate::agents::find_all(spec.tui_binary, &crate::agents::with_shell_dirs(dirs)) {
            if path != program {
                let previous = agents::read_exactly(vendor, &path).ok();
                previous_copies.insert(path, previous);
            }
        }
    }
    let eligible = |path: &Path, now: &str| {
        super::reaches(target, now) && previous_copies.get(path).is_none_or(|old| {
            old.as_deref().is_some_and(|version| crate::update_version::is_newer(version, now))
        })
    };
    // The adapter and the installer may have different paths. Recheck
    // both after the probes, even for an unstamped Thread request.
    let resolved = thread_program::next_thread(vendor, dirs, way.line(), &says, crate::codex_bridge::is_cursio_itself());
    if resolved != next || (!pinned && crate::agents::find(spec.tui_binary, dirs).as_deref() != Some(program))
        || Stamp::of(program).as_ref() != Some(&installer_stamp)
        || (selected != program && Stamp::of(selected) != selected_stamp)
    {
        return unread(agents::OTHER_COPY);
    }
    if covered {
        if direct {
            return State::Done { now: baseline };
        }
        return tied_to_thread(State::Done { now: baseline }, way, vendor, Some(program), dirs);
    }
    let before = Some(baseline.as_str());
    let mut came = update_of(way, &line, Some(program), spec.install, before, read);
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
                // Verify the exact Thread command inside the selection
                // transaction, while the previous choice can still be restored.
                let confirm = |path: &Path, now: &str| {
                    verified_launcher(way, vendor, dirs, Some(path), Some(now)).is_ok()
                };
                if !pinned && let Some(now) = thread_program::recover_for_offer(vendor, dirs, way.line(), program, &still, eligible, confirm) {
                    crate::catalogue::forget_version_of(program);
                    return State::Done { now };
                }
                if let State::Stayed { elsewhere, .. } = &mut came {
                    *elsewhere = newer_copy(vendor, program, &still, dirs);
                }
            }
        }
    }
    crate::catalogue::forget_version_of(program);
    // A successful exit can still leave an older launcher in place.
    if let State::Done { now } = &came && !crate::update_version::is_newer(&baseline, now) {
        return State::Failed { why: tr_f!("{} went from {} to {}. Check the CLI path before retrying.", spec.display_name, baseline, now) };
    }
    let result = tied_to_thread(came, way, vendor, Some(program), dirs);
    if let (State::Done { now }, Some(previous)) = (&result, named_before) {
        match previous {
            Ok(still) if still == *now => return State::Stayed { still, elsewhere: None },
            Ok(still) if !crate::update_version::is_newer(&still, now) => return unread(agents::OTHER_COPY),
            Err(why) => return unread(&why),
            _ => {}
        }
    }
    // A manager can exit successfully after installing only an intermediate
    // release. Keep the offer retryable until the actual launcher covers it.
    if let State::Done { now } = &result
        && let Some(goal) = target
        && !super::reaches(target, now)
    {
        return State::Failed { why: tr_f!("{} reports {}. The requested version is {}.", spec.display_name, now, goal) };
    }
    result
}

/// What an update that took comes to once it is asked what the next Thread runs. The Thread is not started from the copy that was found when `Update` was pressed: the shell may have told Cursio
/// which copy it runs since, the line may have put another copy ahead, and the person may have named a program of their own. Where that program is another file than the one the line changed, and it
/// says another version, the row says that the agent stayed (`State::Stayed`, with the other copy named where it is a copy that was found and is the older), and where its version cannot be read the
/// row says so. Nothing is moved and nothing is written: the person's word is only read.
pub(super) fn tied_to_thread(came: State, way: &Way, vendor: VendorId, program: Option<&Path>, dirs: &[PathBuf]) -> State {
    let State::Done { now } = &came else { return came };
    if direct_launcher(vendor, way.line()) {
        return match verified_launcher(way, vendor, dirs, program, Some(now)) {
            Ok(_) => came,
            Err(why) => unread(&why),
        };
    }
    // The copy that said `now`: the one that the line was run for, or where the line took it away the one that the places have (`agents::read_at` looked for it so).
    let updated = program.filter(|path| path.exists()).map(Path::to_path_buf).or_else(|| crate::agents::find(vendor.spec().tui_binary, dirs));
    let Some(updated) = updated else { return unread(agents::OTHER_COPY) };
    let says = |name: &str| way.says(name);
    match thread_program::tie_to_thread(vendor, dirs, way.line(), &says, crate::codex_bridge::is_cursio_itself(), &updated, now) {
        Tie::Took => {
            // The adapter tie skips a probe for the same file. A package
            // shim can keep that file while changing what it starts.
            let places = crate::agents::with_shell_dirs(dirs);
            let resolve = || launch_or_cli(vendor, &places, way.line(), &says);
            let actual = match resolve() {
                Next::Unknown => return unread(agents::OTHER_COPY),
                Next::Found(path) if path != updated => return unread(agents::OTHER_COPY),
                Next::Named(path) | Next::Found(path) => path,
            };
            match verify_launch(Some(&actual), Some(now), resolve, |path| agents::read_exactly(vendor, path)) {
                Ok(_) => came,
                Err(why) => unread(&why),
            }
        }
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

fn direct_launcher(vendor: VendorId, line: &[String]) -> bool {
    let spec = vendor.spec();
    // An absolute CLI command bypasses an adapter. Use the same binary
    // comparison as next_thread, including Windows executable extensions.
    if let Some(word) = line.first()
        && Path::new(word).is_absolute()
        && crate::vendors::without_program_extension(crate::os_paths::last_part(word)).eq_ignore_ascii_case(spec.tui_binary)
    {
        return true;
    }
    spec.default_acp_command.and_then(|command| command.split_whitespace().next()) == Some(spec.tui_binary)
}

/// Re-resolve after the installer, including a saved choice or an explicit
/// launcher. A link can change targets even if its pathname stays the same.
fn verified_launcher(way: &Way, vendor: VendorId, dirs: &[PathBuf], expected: Option<&Path>, version: Option<&str>) -> Result<String, String> {
    let dirs = crate::agents::with_shell_dirs(dirs);
    let resolve = || {
        thread_program::next_thread(vendor, &dirs, way.line(), &|name| way.says(name), crate::codex_bridge::is_cursio_itself())
    };
    verify_launch(expected, version, resolve, |path| {
        crate::catalogue::forget_version_of(path);
        agents::read_exactly(vendor, path)
    })
}

/// An opaque adapter supplies no trusted path. Verify the selected CLI
/// itself without starting the adapter or interpreting its arguments.
fn launch_or_cli(vendor: VendorId, dirs: &[PathBuf], line: &[String], says: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Next {
    match thread_program::next_thread(vendor, dirs, line, says, crate::codex_bridge::is_cursio_itself()) {
        Next::Unknown => crate::agents::find(vendor.spec().tui_binary, dirs).map_or(Next::Unknown, Next::Found),
        known => known,
    }
}

fn verify_launch(
    expected: Option<&Path>,
    version: Option<&str>,
    resolve: impl Fn() -> Next,
    read: impl Fn(&Path) -> Result<String, String>,
) -> Result<String, String> {
    let path = match resolve() {
        Next::Named(path) | Next::Found(path) if path.is_absolute() => path,
        _ => return Err(agents::OTHER_COPY.into()),
    };
    if expected.is_some_and(|selected| selected != path.as_path()) {
        return Err(agents::OTHER_COPY.into());
    }
    let target = std::fs::canonicalize(&path).map_err(|error| crate::io_words::why(&error))?;
    // A rename over the same pathname does not change canonicalize().
    let stamp = crate::update_check::reread::Stamp::of(&path).ok_or_else(|| agents::OTHER_COPY.to_string())?;
    let now = read(&path)?;
    // A passive terminal observation has no prior measurement.
    let second = version.is_none().then(|| read(&path)).transpose()?;
    if version.or(second.as_deref()) != Some(now.as_str()) {
        return Err(agents::OTHER_COPY.into());
    }
    match resolve() {
        Next::Named(next) | Next::Found(next) if next == path
            && std::fs::canonicalize(&next).ok().as_ref() == Some(&target)
            && crate::update_check::reread::Stamp::of(&next).as_ref() == Some(&stamp) => Ok(now),
        _ => Err(agents::OTHER_COPY.into()),
    }
}

pub(crate) fn terminal_version(vendor: VendorId, dirs: &[PathBuf], before: Option<&str>, line: &[String]) -> Result<String, String> {
    let way = Way::system().with_line(line.to_vec());
    let now = if direct_launcher(vendor, line) {
        // The poll also runs before Enter and after cancellation. A passive
        // observation must never commit a different PATH preference.
        verified_launcher(&way, vendor, dirs, None, None)?
    } else {
        let version = agents::read_after_update(vendor, dirs, before, line)?;
        let places = crate::agents::with_shell_dirs(dirs);
        let resolve = || launch_or_cli(vendor, &places, line, &|name| way.says(name));
        verify_launch(None, Some(&version), resolve, |path| agents::read_exactly(vendor, path))?
    };
    if before.is_some_and(|old| crate::update_version::is_newer(&now, old)) {
        return Err(agents::OTHER_COPY.into());
    }
    Ok(now)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testkit::fake_update::Computer;

    #[test]
    fn a_shim_retargeted_during_the_probe_needs_a_fresh_attempt() {
        let computer = Computer::new("changed-link");
        let link = computer.root().join("launcher");
        let first = computer.root().join("first");
        let second = computer.root().join("second");
        for file in [&first, &second] {
            std::fs::write(file, "8.3.2").unwrap();
        }
        std::os::unix::fs::symlink(&first, &link).unwrap();
        let resolve = || Next::Found(link.clone());
        let probe = |path: &Path| std::fs::read_to_string(path).map_err(|error| error.to_string());
        let changed = verify_launch(Some(&link), Some("8.3.2"), resolve, |path| {
            let version = probe(path)?;
            std::fs::remove_file(path).unwrap();
            std::os::unix::fs::symlink(&second, path).unwrap();
            Ok(version)
        });
        assert!(changed.is_err());
        assert_eq!(verify_launch(Some(&link), Some("8.3.2"), resolve, probe), Ok("8.3.2".into()));
        assert!(verify_launch(Some(&link), Some("8.4.0"), resolve, probe).is_err());
    }

    #[test]
    fn a_passive_read_needs_two_matching_launches_and_a_stable_choice() {
        let computer = Computer::new("passive-probe");
        let selected = computer.root().join("selected");
        let shadow = computer.root().join("shadow");
        std::fs::write(&selected, "3.7.2").unwrap();
        std::fs::write(&shadow, "3.7.2").unwrap();
        let resolve = || Next::Named(selected.clone());
        let probe = |path: &Path| std::fs::read_to_string(path).map_err(|error| error.to_string());
        assert!(verify_launch(Some(&selected), None, || Next::Found(shadow.clone()), |_| panic!("unselected")).is_err());
        let interrupted = verify_launch(None, None, resolve, |path| {
            let version = probe(path)?;
            std::fs::write(path, "3.6.1").unwrap();
            Ok(version)
        });
        assert!(interrupted.is_err());
        assert_eq!(verify_launch(None, None, resolve, probe), Ok("3.6.1".into()));
    }

    #[test]
    fn a_queued_card_does_not_run_the_replacement_on_path() {
        let computer = Computer::new("queued-copy");
        let selected = computer.install("chosen", "6.8.4");
        let other = computer.install("another", "6.8.4");
        let stamp = crate::update_check::reread::Stamp::of(selected.program()).unwrap();
        let way = Way::system().with_measurement(Some(stamp.word()));
        let vendor = VendorId::Claude;
        let line = vendor.spec().update_line.unwrap();
        let row = for_offer(&way, vendor, line, &[other.folder().to_owned()], Some("6.8.4"), Some("6.9.0"));
        assert_eq!(row, unread(agents::OTHER_COPY));
    }

    #[test]
    fn replacing_a_launcher_at_the_same_name_invalidates_the_result() {
        let computer = Computer::new("same-name");
        let path = computer.root().join("chosen");
        std::fs::write(&path, "7.4.0").unwrap();
        let resolve = || Next::Found(path.clone());
        let reply = verify_launch(Some(&path), Some("7.4.0"), resolve, |file| {
            let old = std::fs::read_to_string(file).unwrap();
            std::fs::write(file, "12.8.15").unwrap();
            Ok(old)
        });
        assert!(reply.is_err());
        let probe = |file: &Path| std::fs::read_to_string(file).map_err(|error| error.to_string());
        assert_eq!(verify_launch(Some(&path), Some("12.8.15"), resolve, probe).unwrap(), "12.8.15");
    }

    #[test]
    fn a_package_line_from_another_card_is_refused_before_lookup() {
        let way = Way::system();
        let line = VendorId::Gemini.spec().update_line.unwrap();
        assert_eq!(in_place(&way, VendorId::Omp, line, &[], None), State::NeedsTerminal(Needs::Way));
    }
}
