//! What a person is told of a clone that git refused for the sake of the disk is told in the words of `io_words`, as every other failure of the disk is, whatever the words
//! that git said it in: those of a Unix (`File name too long`), those of the C library of git for Windows (`Filename too long`) and those of the system itself.

use super::*;
use std::io::ErrorKind;

fn refused(output: &str) -> Error {
    Error::Failed { code: Some(128), output: output.to_string() }
}

#[test]
fn a_clone_that_the_disk_refused_is_told_in_the_words_of_the_disk_whichever_system_git_said_it_on() {
    for (said, kind) in [
        ("fatal: could not create work tree dir 'x': Permission denied", ErrorKind::PermissionDenied),
        ("error: unable to write file a.txt: No space left on device", ErrorKind::StorageFull),
        ("fatal: could not create leading directories of 'x': Read-only file system", ErrorKind::ReadOnlyFilesystem),
        ("error: unable to create file a/b.txt: File name too long", ErrorKind::InvalidFilename),
        // Git for Windows says the words of its C library and the words of the system.
        ("error: unable to create file a/b.txt: Filename too long", ErrorKind::InvalidFilename),
        ("error: unable to create file a/b.txt: The filename or extension is too long.", ErrorKind::InvalidFilename),
        ("error: unable to write file a.txt: There is not enough space on the disk.", ErrorKind::StorageFull),
        ("error: unable to write file a.txt: The disk is full.", ErrorKind::StorageFull),
        ("fatal: could not create work tree dir 'x': The media is write protected.", ErrorKind::ReadOnlyFilesystem),
    ] {
        let told = why(&refused(said), "o/r");
        assert_eq!(told, crate::io_words::why(&std::io::Error::from(kind)), "{said}");
    }
}

#[test]
fn a_refusal_that_is_not_the_disks_keeps_the_words_it_was_given() {
    // A sign-in that failed has `denied` and no `permission denied`; and a name that is not a disk's is told as it was.
    let publickey = refused("git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.");
    assert_eq!(why(&publickey, "o/r"), publickey.to_string());
    let other = refused("fatal: unable to access 'https://example.com/o/r/': the filename is fine");
    assert_eq!(why(&other, "o/r"), other.to_string());
}
