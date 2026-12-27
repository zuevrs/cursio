//! One file per stable identity. Hex keeps case-distinct IDs distinct on case-insensitive disks.
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

pub(crate) fn file(root: &Path, id: &str) -> Option<PathBuf> {
    if id.trim().is_empty() || id.len() > 120 {
        return None;
    }
    let key: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
    Some(root.join(format!("{key}.state")))
}

pub(crate) const fn bytes(paused: bool) -> &'static [u8] {
    if paused { b"paused\n" } else { b"active\n" }
}

pub(crate) fn paused(root: &Path, id: &str) -> bool {
    since(root, id).is_err()
}

/// Read the choice and its timestamp from the same open file even if another
/// window replaces the path between the metadata check and the read.
pub(crate) fn since(root: &Path, id: &str) -> Result<Option<i64>, ()> {
    stamp(root, id)?.map(|changed| i64::try_from(changed.as_secs()).map_err(|_| ())).transpose()
}

pub(crate) fn stamp(root: &Path, id: &str) -> Result<Option<std::time::Duration>, ()> {
    let path = file(root, id).ok_or(())?;
    match fs::symlink_metadata(root) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(meta) if meta.is_dir() => {}
        _ => return Err(()),
    }
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(meta) if meta.is_file() => {}
        _ => return Err(()),
    }
    let mut input = fs::File::open(path).map_err(|_| ())?;
    let meta = input.metadata().map_err(|_| ())?;
    let mut data = [0; bytes(false).len()];
    if !meta.is_file() || meta.len() != data.len() as u64 || input.read_exact(&mut data).is_err() || data != bytes(false) {
        return Err(());
    }
    let changed = meta.modified().map_err(|_| ())?.duration_since(std::time::UNIX_EPOCH).map_err(|_| ())?;
    Ok(Some(changed))
}

pub(crate) fn current(since: Result<Option<i64>, ()>, made: u64) -> bool {
    match since {
        Ok(None) => true,
        Ok(Some(start)) => u64::try_from(start).is_ok_and(|at| made > at),
        Err(()) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn redirected_switches_cannot_supply_a_new_active_period() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("switch-link-{stamp}"));
        fs::create_dir(&root).unwrap();
        let redirected = root.join("redirected");
        std::os::unix::fs::symlink(&root, &redirected).unwrap();
        assert!(since(&redirected, "north").is_err());
        let target = file(&root, "south").unwrap();
        fs::write(&target, bytes(false)).unwrap();
        let link = file(&root, "north").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(since(&root, "north").is_err());
        assert!(!paused(&root, "south"));
        for path in [link, target, redirected] {
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn old_work_stays_blocked_after_a_resume_and_restart() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("switch-{stamp}"));
        fs::create_dir(&root).unwrap();
        let id = "Oak";
        let record = file(&root, id).unwrap();
        assert!(current(since(&root, id), 0));
        for _ in 0..2 {
            fs::write(&record, bytes(true)).unwrap();
            assert!(!current(since(&root, id), u64::MAX));
            fs::write(&record, bytes(false)).unwrap();
            let start = since(&root, id).unwrap().unwrap() as u64;
            for old in [0, start - 1, start] {
                assert!(!current(since(&root, id), old));
                assert!(current(since(&root, "oak"), old));
            }
            assert!(current(since(&root, id), start + 1));
        }
        fs::remove_file(record).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn restart_and_isolation() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("availability-{stamp}"));
        fs::create_dir(&root).unwrap();
        let id = "../Bot";
        let record = file(&root, id).unwrap();
        assert_eq!(record.parent(), Some(root.as_path()));
        assert!(!paused(&root, id));
        for value in [true, false, true] {
            fs::write(&record, bytes(value)).unwrap();
            assert_eq!(paused(&root, id), value);
            assert!(!paused(&root, "../bot"));
        }
        for bad in [b"".as_slice(), b"broken\n", b"active\nx"] {
            fs::write(&record, bad).unwrap();
            assert!(paused(&root, id));
        }
        fs::remove_file(&record).unwrap();
        fs::create_dir(&record).unwrap();
        assert!(paused(&root, id));
        assert!(paused(&root, ""));
        assert!(paused(&root, &"a".repeat(121)));
        fs::remove_dir(record).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
