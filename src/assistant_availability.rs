//! A pause belongs to the assistant across Projects and windows. It never changes a grant or an archive.
mod state;

fn folder() -> std::path::PathBuf {
    crate::config::data_dir().join("assistant_availability")
}

pub fn paused(id: &str) -> bool {
    state::paused(&folder(), id)
}

/// A timer from before the last switch-on may only be offered for review.
/// An assistant whose availability has never been changed has no such boundary.
pub(crate) fn active_since(id: &str) -> Result<Option<i64>, ()> {
    let dir = folder();
    let path = state::file(&dir, id).ok_or(())?;
    let meta = match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(meta) if meta.is_file() && !state::paused(&dir, id) => meta,
        _ => return Err(()),
    };
    let changed = meta.modified().map_err(|_| ())?.duration_since(std::time::UNIX_EPOCH).map_err(|_| ())?;
    Ok(Some(i64::try_from(changed.as_secs()).map_err(|_| ())?))
}

pub fn set_paused(id: &str, paused: bool) -> Result<(), String> {
    save(&folder(), id, paused)
}

fn save(dir: &std::path::Path, id: &str, paused: bool) -> Result<(), String> {
    let path = state::file(dir, id).ok_or_else(|| tr!("Invalid assistant ID").to_string())?;
    crate::atomic_file::make_private_folders(dir).map_err(|error| crate::io_words::why(&error))?;
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(crate::io_words::why(&error)),
        _ => return Err(tr!("Cannot save assistant availability").to_string()),
    }
    crate::atomic_file::write(&path, state::bytes(paused), crate::atomic_file::PRIVATE)
        .map_err(|error| crate::io_words::why(&error))
}

pub(crate) fn check(id: &str) -> Result<(), String> {
    if paused(id) {
        return Err(tr!("This assistant is paused").to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_windows_reopen_the_last_saved_choice() {
        let dir = crate::testkit::scratch::fresh("assistant-availability");
        for pause in [true, true, false, false] {
            save(&dir, "one", pause).unwrap();
            assert_eq!(state::paused(&dir, "one"), pause);
            assert!(!state::paused(&dir, "two"));
        }
        let blocked = state::file(&dir, "two").unwrap();
        std::fs::create_dir(blocked).unwrap();
        assert!(save(&dir, "two", false).is_err());
        assert!(state::paused(&dir, "two"));
        assert!(!state::paused(&dir, "one"));
    }
}

mod place;

/// Check before a watcher reads files, and again before a trial or a scheduled offer.
/// A disconnected volume can return. A replacement grant needs a person's review.
pub(crate) fn trigger_place(
    people: &crate::assistants::snapshot::Snapshot,
    computer: &str,
    trigger: &crate::assistant_triggers::record::Trigger,
) -> Result<(), crate::assistant_triggers::door::Barred> {
    use crate::assistant_triggers::door::Barred;
    use crate::assistants::boundary::Denied;
    use place::Problem;

    let approved = trigger.approved.as_ref().map(|one| (one.host.as_str(), &one.project, one.folder.as_str()));
    place::verify(computer, &trigger.source.host, approved, &trigger.project, &trigger.folder, |path| {
        let one = people.get(&trigger.assistant).ok_or(Problem::Project)?;
        if one.host != computer {
            return Err(Problem::Computer);
        }
        let grant = one.bound_folder(&trigger.project).ok_or(Problem::Project)?;
        if !path.starts_with(&grant.root) {
            return Err(Problem::Project);
        }
        match one.check_use(computer, path) {
            Ok(clear) => Ok((clear.project, clear.folder)),
            Err(Denied::FolderMissing | Denied::Unreadable(_)) => Err(Problem::Offline),
            Err(_) => Err(Problem::Project),
        }
    }).map_err(|why| match why {
        Problem::Computer => Barred::Changed(tr!("Reconnect to the assistant’s original computer").to_string()),
        Problem::Project => Barred::Scope(tr!("Review the original Project in assistant settings").to_string()),
        Problem::Offline => Barred::Trouble(tr!("Reconnect the Project folder and retry").to_string()),
    })
}
