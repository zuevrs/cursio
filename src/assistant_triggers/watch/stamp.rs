use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Stamp {
    pub(super) fn of(meta: &Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
        }
    }

    pub(super) fn reusable(&self) -> bool {
        // A replacement on Windows can carry the old length and timestamp.
        // Only the Unix stamp also includes identity and change time.
        cfg!(unix) && self.modified.is_some()
    }
}

// A concurrent truncate or append must not publish a partial fingerprint.
pub(super) fn read_exact_file(path: &Path, len: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(len.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(bytes)
}

#[test]
fn replacing_a_file_with_preserved_size_and_time_invalidates_the_cached_read() {
    let root = std::env::temp_dir().join(format!("trigger-scan-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("source.rs");
    let next = root.join("next.rs");
    std::fs::write(&path, b"old").unwrap();
    let before = Stamp::of(&path.metadata().unwrap());
    assert_eq!(before.reusable(), cfg!(unix));
    std::fs::write(&next, b"new").unwrap();
    File::options().write(true).open(&next).unwrap().set_modified(before.modified.unwrap()).unwrap();
    crate::os_fs::rename_over(next, &path).unwrap();
    #[cfg(unix)]
    assert_ne!(before, Stamp::of(&path.metadata().unwrap()));
    assert_eq!(read_exact_file(&path, 3).unwrap(), b"new");
    assert!(read_exact_file(&path, 2).is_err());
    assert!(read_exact_file(&path, 4).is_err());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
