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
    let Some(path) = file(root, id) else { return true };
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return false,
        Ok(meta) if meta.is_file() && meta.len() == bytes(false).len() as u64 => {}
        _ => return true,
    }
    let mut data = [0; bytes(false).len()];
    fs::File::open(path).and_then(|mut file| file.read_exact(&mut data)).is_err() || data != bytes(false)
}

#[cfg(test)]
mod tests {
    use super::*;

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
