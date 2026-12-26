//! Preserve an unreadable composer before a later edit or clear replaces it.
//! Draft writes replace the directory entry atomically, so a private hard
//! link keeps even a future format intact without parsing or copying its body.
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Recovery {
    pub(super) files: Vec<PathBuf>,
    pub(super) separate: Vec<PathBuf>,
    pub(super) blocked: Vec<String>,
    pub(super) inspected: Vec<String>,
    pub(super) dismissed: bool,
}

impl Recovery {
    pub(super) fn inspect(&mut self, key: &str, path: &Path, readable: bool) {
        if !self.inspected.iter().any(|old| old == key) { self.inspected.push(key.to_owned()); }
        self.blocked.retain(|old| old != key);
        let backup = path.with_extension("unreadable");
        if !readable && self.preserve(path, &backup).is_err() {
            self.blocked.push(key.to_owned());
            self.offer(path.to_owned());
        }
        if fs::symlink_metadata(&backup).is_ok_and(|meta| meta.is_file()) {
            self.offer(backup);
        }
    }

    pub(super) fn unverified(&mut self, path: PathBuf) {
        if !self.separate.contains(&path) {
            self.separate.push(path.clone());
            self.offer(path);
        }
    }

    fn offer(&mut self, path: PathBuf) {
        if !self.files.contains(&path) {
            self.files.push(path);
            self.dismissed = false;
        }
    }

    fn preserve(&self, path: &Path, backup: &Path) -> io::Result<()> {
        let meta = match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            result => result?,
        };
        if !meta.is_file() {
            return Err(ErrorKind::InvalidData.into());
        }
        // Never replace an earlier recovery file. An occupied destination
        // requires the person to move it to safety before retrying.
        fs::hard_link(path, backup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replacement_keeps_the_unknown_record_and_a_second_failure_requires_recovery() {
        let dir = std::env::temp_dir().join(format!("composer-recovery-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("primary.draft");
        let mut recovery = Recovery::default();
        fs::write(&path, [0, 255, 17]).unwrap();
        recovery.inspect("primary", &path, false);
        assert!(recovery.blocked.is_empty());
        fs::remove_file(&path).unwrap();
        fs::write(&path, [254, 0]).unwrap();
        let mut reopened = Recovery::default();
        reopened.inspect("primary", &path, false);
        assert_eq!(reopened.blocked, ["primary"]);
        assert_eq!(fs::read(&reopened.files[0]).unwrap(), [254, 0]);
        assert_eq!(fs::read(&reopened.files[1]).unwrap(), [0, 255, 17]);
        fs::remove_file(&reopened.files[1]).unwrap();
        reopened.inspect("primary", &path, false);
        assert!(reopened.blocked.is_empty());
        assert_eq!(fs::read(&reopened.files[1]).unwrap(), [254, 0]);
        fs::remove_dir_all(dir).unwrap();
    }
}
