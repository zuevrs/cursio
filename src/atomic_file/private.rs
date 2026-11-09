//! Places that are this person's alone, made where anyone can write.
//!
//! The temporary folder of a Mac is the person's own (`$TMPDIR` is under `/var/folders`, shut to every other account), but `/tmp` is
//! anyone's, and so is a temporary folder that `TMPDIR` names as `/tmp`. A folder or a file that a program makes there under a name that
//! can be worked out (the number of its process, a count) is one that another account may have made first: `create_dir_all` takes it and
//! goes on, and what is written lands in their place, or through a link that they left in it. These make the folder for the person
//! alone, and say no to one that someone else holds.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Error, ErrorKind, Result};
use crate::os_fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// How many names `fresh_private_folder` tries before it says that all of them are taken.
const MOST_TRIES: u32 = 1000;

/// A folder that is this person's alone: made, with the folders above it, with mode 0700 where it is not there. One that is there
/// already is looked at, and is refused unless it is a folder itself (not a link to one), is this person's, and is shut to the group
/// and the others: whoever made it first may be someone else, and what is written in it is then written in their place.
pub fn private_folder(dir: &Path) -> Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let seen = std::fs::symlink_metadata(dir)?;
    if crate::os_fs::is_private_folder(&seen) {
        return Ok(());
    }
    Err(Error::new(ErrorKind::PermissionDenied, "the folder is not the user's alone"))
}

/// A folder, and the folders above it that are missing, made with mode 0700 where Cursio keeps what is the person's (`create_dir_all` takes
/// the mask of the process, 0755: where the first of Cursio's folders is made by a command and not by the server, which makes the data
/// folder 0700, the whole store is open to the other accounts of a Linux machine until the server runs). A folder that is there is left as it
/// is: unlike `private_folder` it does not look at it, for it is a folder of Cursio's own that an older build may have made 0755.
pub fn make_private_folders(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)
    }
    // A file in the way is told by Windows as `it is there already`, which is the matter the other way round (a Unix says that part of
    // the path is not a folder): `folder_cause` looks at the path and says which it is.
    #[cfg(windows)]
    {
        DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|error| super::folder_cause(dir, error))
    }
}

/// A folder made new, for this person alone, under `base`, named `STEM-PID-COUNT`: the next count where a name is taken, by anyone and by
/// anything (a folder, a file or a link that was made before is never the one that is used: `mkdir` says that it is there). The folder is
/// empty and mode 0700 from the start.
pub fn fresh_private_folder(base: &Path, stem: &str) -> Result<PathBuf> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    fresh_folder_counting(base, stem, &MADE)
}

/// `fresh_private_folder` with the count that it goes on from given (a test starts it where the names that it laid are).
fn fresh_folder_counting(base: &Path, stem: &str, made: &AtomicU32) -> Result<PathBuf> {
    // A temporary folder that is not there is made, as `create_dir_all` did where this replaced it.
    DirBuilder::new().recursive(true).mode(0o700).create(base)?;
    for _ in 0..MOST_TRIES {
        let path = base.join(format!("{stem}-{}-{}", std::process::id(), made.fetch_add(1, Ordering::Relaxed)));
        match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(Error::new(ErrorKind::AlreadyExists, "every name that was tried was taken"))
}

/// A file to add lines to, made with mode 0600 where it is not there: a log may hold what a person typed, a path or an address. A file that
/// is there keeps the mode that it has, and a link is followed (a person may keep a log as one, or point it at `/dev/null`).
pub fn append_private(path: &Path) -> Result<File> {
    OpenOptions::new().create(true).append(true).mode(0o600).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    #[cfg(unix)]
    use crate::os_fs::symlink;

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        std::fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_is_not_there_is_made_for_the_person_alone_with_the_folders_above_it() {
        let root = Scratch::new("ob-private-made");
        root.create();
        let deep = root.join("a").join("b");
        private_folder(&deep).unwrap();
        assert_eq!(mode_of(&deep), 0o700);
        assert_eq!(mode_of(&root.join("a")), 0o700, "a folder that was made on the way is the person's alone too");
        private_folder(&deep).expect("the folder of the person's own is used again");
    }

    #[cfg(unix)]
    #[test]
    fn folders_that_are_made_for_cursios_own_files_are_0700_and_one_that_was_there_is_left_as_it_is() {
        let root = Scratch::new("ob-private-folders");
        root.create();
        let old = root.join("old");
        std::fs::create_dir(&old).unwrap();
        crate::os_fs::set_mode(&old, 0o755).unwrap();
        let deep = old.join("a").join("b");
        make_private_folders(&deep).unwrap();
        assert_eq!(mode_of(&deep), 0o700);
        assert_eq!(mode_of(&old.join("a")), 0o700, "a folder made on the way is the person's alone too");
        assert_eq!(mode_of(&old), 0o755, "one that was there is left as it was (an older build made it so, and is not to be refused)");
        make_private_folders(&deep).expect("again");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_someone_else_could_have_made_is_not_one_to_write_in() {
        let root = Scratch::new("ob-private-refused");
        root.create();
        for (name, mode) in [("group", 0o770), ("others-read", 0o755), ("others-write", 0o777), ("sticky", 0o1777)] {
            let dir = root.join(name);
            std::fs::create_dir(&dir).unwrap();
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
            let error = private_folder(&dir).expect_err(name);
            assert_eq!(error.kind(), ErrorKind::PermissionDenied, "{name}");
        }
        // A link to a good folder is still a link: where it leads is not what the person made.
        let good = root.join("good");
        private_folder(&good).unwrap();
        let link = root.join("link");
        symlink(&good, &link).unwrap();
        assert_eq!(private_folder(&link).expect_err("a link").kind(), ErrorKind::PermissionDenied);
        // And a file under the name is no folder.
        let file = root.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(private_folder(&file).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_fresh_folder_is_new_empty_and_the_persons_alone_and_is_never_a_name_that_was_taken() {
        let root = Scratch::new("ob-private-fresh");
        root.create();
        let victim = root.join("victim");
        std::fs::create_dir(&victim).unwrap();
        let pid = std::process::id();
        // The names that this count would give next: a link to a folder of the person's, a folder that is open to all, a file.
        symlink(&victim, root.join(format!("x-{pid}-0"))).unwrap();
        std::fs::create_dir(root.join(format!("x-{pid}-1"))).unwrap();
        crate::os_fs::set_mode(&root.join(format!("x-{pid}-1")), 0o777).unwrap();
        std::fs::write(root.join(format!("x-{pid}-2")), b"x").unwrap();
        let made = AtomicU32::new(0);
        let fresh = fresh_folder_counting(&root, "x", &made).unwrap();
        assert_eq!(fresh, root.join(format!("x-{pid}-3")), "the three that were there are passed over");
        assert_eq!(mode_of(&fresh), 0o700);
        assert_eq!(std::fs::read_dir(&fresh).unwrap().count(), 0, "it is empty");
        assert_eq!(std::fs::read_dir(&victim).unwrap().count(), 0, "and nothing was put where the link leads");
        let next = fresh_folder_counting(&root, "x", &made).unwrap();
        assert_ne!(next, fresh, "a second one is another");
    }

    #[test]
    fn when_every_name_is_taken_no_folder_is_made_and_the_error_says_so() {
        let root = Scratch::new("ob-private-all-taken");
        root.create();
        let pid = std::process::id();
        for n in 0..MOST_TRIES {
            std::fs::create_dir(root.join(format!("y-{pid}-{n}"))).unwrap();
        }
        let before = std::fs::read_dir(&root).unwrap().count();
        let error = fresh_folder_counting(&root, "y", &AtomicU32::new(0)).expect_err("all of them were taken");
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), before, "nothing was made");
    }

    #[cfg(unix)]
    #[test]
    fn a_log_is_made_for_the_person_alone_keeps_the_mode_it_has_and_follows_a_link() {
        use std::io::Write as _;
        let root = Scratch::new("ob-private-log");
        root.create();
        let log = root.join("a.log");
        writeln!(append_private(&log).unwrap(), "one").unwrap();
        assert_eq!(mode_of(&log), 0o600);
        crate::os_fs::set_mode(&log, 0o640).unwrap();
        writeln!(append_private(&log).unwrap(), "two").unwrap();
        assert_eq!(mode_of(&log), 0o640, "a person who changed the mode of a log has it as he changed it");
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "one\ntwo\n");
        let link = root.join("link.log");
        symlink(&log, &link).unwrap();
        writeln!(append_private(&link).unwrap(), "three").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "one\ntwo\nthree\n", "a log that is a link is the file it leads to");
    }
}
