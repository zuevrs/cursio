//! A repair of the same version can overlap a Thread still using the old
//! directory. Publish beside it, leaving the pointer switch to the installer.
use std::io;
use std::path::Path;

pub(crate) fn matches_version(folder: &str, wanted: &str) -> bool {
    folder == wanted || folder.strip_prefix(wanted).and_then(|tail| tail.strip_prefix("_repair_"))
        .is_some_and(|number| number.parse::<u32>().is_ok())
}

pub(crate) fn publish(home: &Path, staged: &Path, wanted: &str) -> io::Result<String> {
    for attempt in 0..1024 {
        let name = if attempt == 0 { wanted.to_owned() } else { format!("{wanted}_repair_{attempt}") };
        let target = home.join(&name);
        match target.symlink_metadata() {
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // The adapter's install lock serializes publishers. A failure leaves
        // both the previous tree and its pointers available for the next run.
        crate::os_fs::rename_over(staged, target)?;
        return Ok(name);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn failed_then_retried_install_keeps_the_running_copy() {
        let root = std::env::temp_dir().join(format!("cursio-publish-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let staging = root.join("stage");
        let wanted = "fake-2";
        let old = root.join(wanted);
        fs::create_dir(&old).unwrap();
        fs::write(old.join("program"), "running").unwrap();
        let session = fs::File::open(old.join("program")).unwrap();
        assert!(publish(&root, &staging, wanted).is_err());
        fs::create_dir(&staging).unwrap();
        fs::write(staging.join("program"), "replacement").unwrap();
        let installed = publish(&root, &staging, wanted).unwrap();
        assert!(matches_version(&installed, wanted));
        assert!(!matches_version(&installed, "fake-20"));
        assert_eq!(fs::read(old.join("program")).unwrap(), b"running");
        assert_eq!(fs::read(root.join(&installed).join("program")).unwrap(), b"replacement");
        drop(session);
        fs::remove_dir_all(root).unwrap();
    }
}
