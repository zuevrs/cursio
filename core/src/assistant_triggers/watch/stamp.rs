use std::fs::Metadata;
use std::io::{self, Read};
use std::path::Path;

pub(super) fn redirected(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    pub(super) len: u64,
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
pub(super) fn read_exact_file(path: &Path, expected: &Stamp) -> io::Result<Vec<u8>> {
    // A project may disappear or replace an entry between enumeration and
    // open. Never wait for a pipe writer or read through a substituted link.
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(target_os = "macos")]
        options.custom_flags(libc::O_NONBLOCK | 0x20000000); // O_NOFOLLOW_ANY
        #[cfg(not(target_os = "macos"))]
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || Stamp::of(&opened) != *expected {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let len = expected.len;
    let mut bytes = Vec::new();
    file.take(len.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(bytes)
}

#[test]
fn replacing_a_file_with_preserved_size_and_time_invalidates_the_cached_read() {
    use std::fs::File;
    let root = std::env::temp_dir().canonicalize().unwrap().join(format!("trigger-scan-{}", std::process::id()));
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
    assert!(read_exact_file(&path, &before).is_err());
    let current = Stamp::of(&path.metadata().unwrap());
    assert_eq!(read_exact_file(&path, &current).unwrap(), b"new");
    assert!(read_exact_file(&path, &Stamp { len: 2, ..current }).is_err());
    assert!(read_exact_file(&path, &Stamp { len: 4, ..current }).is_err());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_to_the_same_file_is_refused_and_a_restored_path_can_be_read() {
    let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("watch-link-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("input");
    let link = dir.join("alias");
    std::fs::write(&path, b"saved").unwrap();
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let expected = Stamp::of(&path.metadata().unwrap());
    assert!(read_exact_file(&link, &expected).is_err());
    std::fs::remove_file(link).unwrap();
    assert_eq!(read_exact_file(&path, &expected).unwrap(), b"saved");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
