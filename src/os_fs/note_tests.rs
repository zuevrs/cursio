//! The folder of an archive or of a stranger holds what its maker put there, and a note that a program keeps in it (the `.git` file of a Worktree, `commondir`) may be a pipe that never
//! answers or a link to a device that has no end: the plain read of one waited for ever, or filled the memory, where the project was only being opened.

use super::*;
use std::time::Duration;

#[test]
fn a_plain_file_of_the_size_of_a_note_is_read_and_nothing_else_is() {
    let dir = crate::testkit::scratch::fresh("note-plain");
    let note = dir.join("commondir");
    std::fs::write(&note, "../..\n").unwrap();
    assert_eq!(read_note(&note).as_deref(), Some("../..\n"));
    std::fs::write(&note, "x".repeat(MOST_NOTE as usize)).unwrap();
    assert_eq!(read_note(&note).map(|text| text.len()), Some(MOST_NOTE as usize), "a note of the most that is read");
    std::fs::write(&note, "x".repeat(MOST_NOTE as usize + 1)).unwrap();
    assert!(read_note(&note).is_none(), "one byte more is no note");
    std::fs::write(&note, [0xff, 0xfe, b'x']).unwrap();
    assert!(read_note(&note).is_none(), "bytes that are no text are no note");
    assert!(read_note(&dir.join("missing")).is_none());
    assert!(read_note(&dir).is_none(), "a folder is no note");
}

#[cfg(unix)]
#[test]
fn a_pipe_or_a_link_to_a_device_is_no_note_and_a_project_that_has_one_for_its_git_file_still_opens() {
    let dir = crate::testkit::scratch::fresh("note-pipe");
    let at = std::ffi::CString::new(dir.join(".git").to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made");
    std::os::unix::fs::symlink("/dev/zero", dir.join("zero")).unwrap();
    std::os::unix::fs::symlink("/dev/null", dir.join("null")).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    let look = dir.clone();
    std::thread::spawn(move || {
        let _ = tell.send((read_note(&look.join(".git")), read_note(&look.join("zero")), read_note(&look.join("null")), crate::watch::git_dir(&look)));
    });
    let (pipe, zero, null, git) = told.recv_timeout(Duration::from_secs(20)).expect("the read of a pipe comes back and does not wait for a writer");
    assert!(pipe.is_none() && zero.is_none() && null.is_none(), "{pipe:?} {zero:?} {null:?}");
    assert!(git.is_none(), "a project whose `.git` is a pipe has no git folder, and is looked at all the same");
}

#[test]
fn the_git_file_of_a_worktree_is_still_followed_to_the_folder_it_names() {
    let dir = crate::testkit::scratch::fresh("note-gitfile");
    let admin = dir.join("admin");
    let project = dir.join("project");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    assert_eq!(crate::watch::git_dir(&project), canonical(&admin).ok());
}
