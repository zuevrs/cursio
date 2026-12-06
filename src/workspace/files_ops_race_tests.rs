//! A paste never writes over what is at the name it chose, and never through it (`files_ops::copy_file`): `free_name` looks at a name and the copy comes after, and in between
//! a file or a link may have come to it. The tests give the copy a name that is taken, which is what that moment looks like to it.

use super::files_ops::copy_file;
#[cfg(unix)]
use super::files_ops::paste;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::io;

#[test]
fn a_file_that_came_to_the_name_since_it_was_chosen_is_not_written_over() {
    let scratch = Scratch::new("ops-race-file");
    let root = scratch.create();
    let (from, to) = (root.join("from.txt"), root.join("to.txt"));
    fs::write(&from, "the copy").unwrap();
    fs::write(&to, "what came first").unwrap();
    assert_eq!(copy_file(&from, &to).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&to).unwrap(), "what came first");
    assert_eq!(fs::read_to_string(&from).unwrap(), "the copy");
}

#[cfg(unix)]
#[test]
fn a_link_that_came_to_the_name_since_it_was_chosen_is_not_written_through() {
    let scratch = Scratch::new("ops-race-link");
    let root = scratch.create();
    let from = root.join("from.txt");
    fs::write(&from, "the copy").unwrap();
    // A link to a file that is somewhere else, and a link that leads nowhere yet: the first would have its file written over, the second would make the file it names.
    let victim = root.join("victim.txt");
    fs::write(&victim, "not to be touched").unwrap();
    let (to_file, to_nowhere) = (root.join("to-file.txt"), root.join("to-nowhere.txt"));
    std::os::unix::fs::symlink(&victim, &to_file).unwrap();
    std::os::unix::fs::symlink(root.join("made-by-the-link.txt"), &to_nowhere).unwrap();
    for to in [&to_file, &to_nowhere] {
        assert_eq!(copy_file(&from, to).unwrap_err().kind(), io::ErrorKind::AlreadyExists, "{to:?}");
    }
    assert_eq!(fs::read_to_string(&victim).unwrap(), "not to be touched");
    assert!(!root.join("made-by-the-link.txt").exists(), "the link was not written through");
}

#[cfg(unix)]
#[test]
fn a_name_that_is_free_gets_the_bytes_and_a_file_that_may_only_be_read_is_copied_as_one() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("ops-race-free");
    let root = scratch.create();
    let (from, to) = (root.join("from.txt"), root.join("to.txt"));
    let bytes: Vec<u8> = (0..=255u8).cycle().take(100_000).collect();
    fs::write(&from, &bytes).unwrap();
    fs::set_permissions(&from, fs::Permissions::from_mode(0o444)).unwrap();
    copy_file(&from, &to).unwrap();
    assert_eq!(fs::read(&to).unwrap(), bytes, "every byte, past the size of one read");
    assert_eq!(fs::metadata(&to).unwrap().permissions().mode() & 0o777, 0o444, "what could only be read can only be read in the copy");
    // A file that is pasted is the same: the name is the free one, and the bytes are all there.
    fs::create_dir_all(root.join("into")).unwrap();
    let made = paste(&from, &root.join("into")).unwrap();
    assert_eq!(fs::read(&made).unwrap(), bytes);
}
