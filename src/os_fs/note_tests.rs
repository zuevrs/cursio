//! The folder of an archive or of a stranger holds what its maker put there, and a note that a program keeps in it (the `.git` file of a Worktree, `commondir`) may be a pipe that never
//! answers or a link to a device that has no end: the plain read of one waited for ever, or filled the memory, where the project was only being opened.

use super::*;
#[cfg(unix)]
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
fn a_pipe_or_a_link_to_a_device_is_no_note() {
    let dir = crate::testkit::scratch::fresh("note-pipe");
    pipe_at(&dir.join(".git"));
    std::os::unix::fs::symlink("/dev/zero", dir.join("zero")).unwrap();
    std::os::unix::fs::symlink("/dev/null", dir.join("null")).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    let look = dir.clone();
    std::thread::spawn(move || {
        let _ = tell.send((read_note(&look.join(".git")), read_note(&look.join("zero")), read_note(&look.join("null"))));
    });
    let (pipe, zero, null) =
        told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("the read of a pipe comes back and does not wait for a writer");
    assert!(pipe.is_none() && zero.is_none() && null.is_none(), "{pipe:?} {zero:?} {null:?}");
}

#[cfg(all(unix, feature = "gui"))]
#[test]
fn a_project_whose_git_file_is_a_pipe_has_no_git_folder_and_is_looked_at_all_the_same() {
    let dir = crate::testkit::scratch::fresh("note-pipe-project");
    pipe_at(&dir.join(".git"));
    let (tell, told) = std::sync::mpsc::channel();
    let look = dir.clone();
    std::thread::spawn(move || {
        let _ = tell.send(crate::watch::git_dir(&look));
    });
    let git = told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("a project whose `.git` is a pipe is opened and does not wait for a writer");
    assert!(git.is_none(), "{git:?}");
}

#[cfg(unix)]
fn pipe_at(path: &Path) {
    let at = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", path.display());
}

#[cfg(unix)]
#[test]
fn nothing_that_asks_a_clone_or_a_worktree_for_its_branch_or_its_folders_waits_on_a_pipe_in_gits_folder() {
    let dir = crate::testkit::scratch::fresh("note-git-folders");
    // A clone whose HEAD and list of packed refs are pipes, and a copy of it whose entry in git's folder has a pipe for its `gitdir`.
    let clone = dir.join("clone");
    let entry = clone.join(".git/worktrees/copy");
    std::fs::create_dir_all(&entry).unwrap();
    pipe_at(&clone.join(".git/HEAD"));
    pipe_at(&entry.join("gitdir"));
    pipe_at(&clone.join(".git/packed-refs"));
    // A linked worktree whose own folder in git has a pipe for its HEAD, its `commondir` and the mark of a task.
    let admin = dir.join("main/.git/worktrees/wt");
    let worktree = dir.join("wt");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&worktree).unwrap();
    for name in ["HEAD", "commondir", crate::worktree::MARKER] {
        pipe_at(&admin.join(name));
    }
    std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = crate::complete::git_refs_in(&clone);
        let _ = crate::complete::git_refs_in(&worktree);
        let _ = crate::gitops::overlap::find(std::slice::from_ref(&worktree));
        let _ = tell.send((
            crate::disk::branch_of(&clone),
            crate::handoff::branch_of(&clone),
            crate::disk::copies_of(&clone).len(),
            crate::worktree::made_in(&worktree).is_none(),
            crate::acp::git_roots::of(&worktree).len(),
        ));
    });
    let (branch, said, copies, no_task, roots) =
        told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("no question about a repository's folders waits for a writer to a pipe");
    assert!(branch.is_none() && said.is_none(), "a HEAD that is a pipe names no branch: {branch:?} {said:?}");
    assert_eq!(copies, 0, "a copy whose entry cannot be read is not listed");
    assert!(no_task, "a worktree whose HEAD and mark are pipes is no task");
    assert_eq!(roots, 1, "the worktree's own folder in git, and no clone to add where `commondir` cannot be read");
}

#[cfg(unix)]
#[test]
fn what_a_tab_reads_of_a_project_for_its_branch_and_its_remote_waits_on_no_pipe() {
    let dir = crate::testkit::scratch::fresh("note-tab-facts");
    // A clone whose HEAD, `commondir` and note of its remote's branch are pipes.
    let git = dir.join("clone/.git");
    std::fs::create_dir_all(git.join("refs/remotes/origin")).unwrap();
    for name in ["HEAD", "commondir", "refs/remotes/origin/HEAD"] {
        pipe_at(&git.join(name));
    }
    // A project whose `.git` is a pipe, and a worktree whose `.git` file names a folder that is real.
    let stranger = dir.join("stranger");
    std::fs::create_dir_all(&stranger).unwrap();
    pipe_at(&stranger.join(".git"));
    let admin = dir.join("admin");
    let worktree = dir.join("worktree");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/side\n").unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send((
            crate::disk::head_of(&git),
            crate::disk::remote_default(&git, "origin"),
            crate::disk::git_folder(&stranger),
            crate::disk::git_folder(&worktree).map(|folder| crate::disk::head_of(&folder)),
        ));
    });
    let (head, default, folder, side) =
        told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("the look at a project's branch does not wait for a writer to a pipe");
    assert_eq!(head, crate::facts::Head::Unknown, "a HEAD that is a pipe names no branch");
    assert_eq!(default, None);
    assert_eq!(folder, None, "a `.git` that is a pipe is no git folder");
    assert_eq!(side, Some(crate::facts::Head::Branch("side".to_string())), "a note that is a plain file is read as it was");
}

#[cfg(feature = "gui")]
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
