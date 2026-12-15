//! Copy and Paste of the Files tree (`b3369`, `files_ops.rs`): what a paste names, what it copies, what it will not do, and the lines of the menu that these are behind. The
//! files are those of a folder made for the test; a test that writes where it may not or that needs a link is for a system that has them.

use super::files_ops::{Trouble, free_name, more_items, paste, paste_noted, paste_onto, pasted_words};
use super::*;
use crate::testkit::scratch::Scratch;
use std::ffi::OsStr;
use std::fs;

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_paste_has_the_name_of_what_it_copies_and_a_free_one_after_it_when_that_is_taken() {
    let scratch = Scratch::new("ops-names");
    let dir = scratch.create();
    let free = |name: &str, folder: bool| free_name(dir, OsStr::new(name), folder).unwrap().file_name().unwrap().to_string_lossy().into_owned();

    assert_eq!(free("a.txt", false), "a.txt", "the name that is free is the name");
    fs::write(dir.join("a.txt"), "x").unwrap();
    assert_eq!(free("a.txt", false), "a copy.txt", "` copy` goes before the extension");
    fs::write(dir.join("a copy.txt"), "x").unwrap();
    assert_eq!(free("a.txt", false), "a copy 2.txt");
    fs::write(dir.join("a copy 2.txt"), "x").unwrap();
    assert_eq!(free("a.txt", false), "a copy 3.txt");

    // A name with no extension, a name that is only a dot and an extension, and a name with two dots keep what a person reads as the name.
    for (taken, wanted) in [("notes", "notes copy"), (".env", ".env copy"), ("archive.tar.gz", "archive.tar copy.gz"), ("Makefile", "Makefile copy")] {
        fs::write(dir.join(taken), "x").unwrap();
        assert_eq!(free(taken, false), wanted);
    }
    // A folder has no extension: the dot in `v1.2` is part of its name.
    fs::create_dir(dir.join("v1.2")).unwrap();
    assert_eq!(free("v1.2", true), "v1.2 copy");
    fs::create_dir(dir.join("v1.2 copy")).unwrap();
    assert_eq!(free("v1.2", true), "v1.2 copy 2");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_nowhere_is_a_name_that_is_taken() {
    let scratch = Scratch::new("ops-dangling");
    let dir = scratch.create();
    std::os::unix::fs::symlink("nowhere", dir.join("a.txt")).unwrap();
    assert_eq!(free_name(dir, OsStr::new("a.txt"), false).unwrap().file_name().unwrap(), "a copy.txt", "`exists` says no to such a link, and a paste would write through it");
}

#[test]
fn a_paste_copies_a_file_whole_and_never_writes_over_one_that_is_there() {
    let scratch = Scratch::new("ops-file");
    let root = scratch.create();
    let (from_dir, to_dir) = (root.join("from"), root.join("to"));
    fs::create_dir_all(&from_dir).unwrap();
    fs::create_dir_all(&to_dir).unwrap();
    let original = from_dir.join("a.txt");
    fs::write(&original, "one\ntwo\n").unwrap();

    let first = paste(&original, &to_dir).unwrap();
    assert_eq!(first, to_dir.join("a.txt"));
    assert_eq!(fs::read_to_string(&first).unwrap(), "one\ntwo\n");
    // The same file again is not written over the first copy, and the one that was copied from is as it was.
    fs::write(&first, "changed after the paste").unwrap();
    let second = paste(&original, &to_dir).unwrap();
    assert_eq!(second, to_dir.join("a copy.txt"));
    assert_eq!(fs::read_to_string(&second).unwrap(), "one\ntwo\n");
    assert_eq!(fs::read_to_string(&first).unwrap(), "changed after the paste", "what was there is not touched");
    assert_eq!(fs::read_to_string(&original).unwrap(), "one\ntwo\n");
    // Into the folder it is in, a file is copied beside itself.
    assert_eq!(paste(&original, &from_dir).unwrap(), from_dir.join("a copy.txt"));
    assert_eq!(names(&from_dir), ["a copy.txt", "a.txt"]);
}

#[cfg(unix)]
#[test]
fn a_copy_of_a_file_that_runs_still_runs() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("ops-mode");
    let root = scratch.create();
    fs::create_dir_all(root.join("into")).unwrap();
    let script = root.join("run.sh");
    fs::write(&script, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let made = paste(&script, &root.join("into")).unwrap();
    assert_eq!(fs::metadata(&made).unwrap().permissions().mode() & 0o777, 0o755);
}

#[cfg(unix)]
#[test]
fn a_paste_copies_a_folder_with_all_that_is_in_it_and_keeps_a_link_as_a_link_that_is_not_followed() {
    let scratch = Scratch::new("ops-folder");
    let root = scratch.create();
    let (project, into) = (root.join("proj"), root.join("into"));
    fs::create_dir_all(project.join("sub/deep")).unwrap();
    fs::create_dir_all(project.join("empty")).unwrap();
    fs::create_dir_all(&into).unwrap();
    fs::write(project.join("a.txt"), "a").unwrap();
    fs::write(project.join("sub/b.txt"), "b").unwrap();
    fs::write(project.join("sub/deep/c.bin"), [0u8, 1, 2, 255]).unwrap();
    std::os::unix::fs::symlink("a.txt", project.join("link")).unwrap();
    // A link to the folder's own parent: followed, it would be copied for ever.
    std::os::unix::fs::symlink("..", project.join("up")).unwrap();

    let made = paste(&project, &into).unwrap();
    assert_eq!(made, into.join("proj"));
    assert_eq!(names(&made), ["a.txt", "empty", "link", "sub", "up"]);
    assert_eq!(fs::read_to_string(made.join("a.txt")).unwrap(), "a");
    assert_eq!(fs::read_to_string(made.join("sub/b.txt")).unwrap(), "b");
    assert_eq!(fs::read(made.join("sub/deep/c.bin")).unwrap(), [0u8, 1, 2, 255]);
    assert!(made.join("empty").is_dir(), "a folder with nothing in it is copied too");
    for link in ["link", "up"] {
        let kind = fs::symlink_metadata(made.join(link)).unwrap().file_type();
        assert!(kind.is_symlink(), "{link} is a link in the copy");
    }
    assert_eq!(fs::read_link(made.join("link")).unwrap(), Path::new("a.txt"));
    assert_eq!(fs::read_link(made.join("up")).unwrap(), Path::new(".."));
    // The folder it was copied from is as it was.
    assert_eq!(names(&project), ["a.txt", "empty", "link", "sub", "up"]);
    // A second paste is a second folder, whole.
    let again = paste(&project, &into).unwrap();
    assert_eq!(again, into.join("proj copy"));
    assert_eq!(names(&again), names(&made));
}

#[test]
fn a_folder_is_not_pasted_into_itself_or_into_a_folder_inside_it_but_is_into_one_beside_it_with_a_name_that_starts_the_same() {
    let scratch = Scratch::new("ops-itself");
    let root = scratch.create();
    let project = root.join("proj");
    fs::create_dir_all(project.join("sub")).unwrap();
    fs::write(project.join("a.txt"), "a").unwrap();
    let neighbour = root.join("proj-two");
    fs::create_dir_all(&neighbour).unwrap();

    assert_eq!(paste(&project, &project), Err(Trouble::IntoItself));
    assert_eq!(paste(&project, &project.join("sub")), Err(Trouble::IntoItself));
    assert_eq!(names(&project), ["a.txt", "sub"], "nothing was made");
    assert!(names(&project.join("sub")).is_empty());
    // The name of the neighbour starts as the folder's does: it is beside it, and not in it.
    assert_eq!(paste(&project, &neighbour).unwrap(), neighbour.join("proj"));
}

#[cfg(unix)]
#[test]
fn a_folder_is_not_pasted_into_itself_by_a_link_to_it_either() {
    let scratch = Scratch::new("ops-alias");
    let root = scratch.create();
    let project = root.join("proj");
    fs::create_dir_all(&project).unwrap();
    std::os::unix::fs::symlink(&project, root.join("alias")).unwrap();
    assert_eq!(paste(&project, &root.join("alias")), Err(Trouble::IntoItself));
    assert!(names(&project).is_empty());
}

#[test]
fn a_paste_says_so_when_what_was_copied_or_the_folder_to_paste_into_is_gone_and_makes_nothing() {
    let scratch = Scratch::new("ops-gone");
    let root = scratch.create();
    let into = root.join("into");
    fs::create_dir_all(&into).unwrap();
    let file = root.join("a.txt");
    fs::write(&file, "a").unwrap();

    assert_eq!(paste(&root.join("missing.txt"), &into), Err(Trouble::Gone));
    assert_eq!(paste(&file, &root.join("no-such-folder")), Err(Trouble::NoFolder));
    assert_eq!(paste(&file, &file), Err(Trouble::NoFolder), "a file is not a folder to paste into");
    assert!(names(&into).is_empty());
    assert_eq!(Trouble::Gone.words(), "What was copied is not there any more.");
    assert_eq!(Trouble::NoFolder.words(), "The folder to paste into is not there any more.");
    assert_eq!(Trouble::IntoItself.words(), "A folder is not copied into itself.");
}

#[test]
fn a_paste_onto_a_row_goes_into_a_folder_and_beside_a_file_and_says_so_for_a_row_that_went() {
    let scratch = Scratch::new("ops-onto");
    let root = scratch.create();
    let folder = root.join("folder");
    let beside = root.join("beside");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(&beside).unwrap();
    let row = beside.join("row.txt");
    fs::write(&row, "row").unwrap();
    let file = root.join("a.txt");
    fs::write(&file, "a").unwrap();

    assert_eq!(paste_onto(&file, &folder), Ok(folder.join("a.txt")), "a row that is a folder takes the paste into it");
    assert_eq!(paste_onto(&file, &row), Ok(beside.join("a.txt")), "a row that is a file takes it beside the file");
    assert_eq!(paste_onto(&file, &root.join("went")), Err(Trouble::NoFolder), "a row that went since the list was drawn takes nothing");
    assert_eq!(names(&folder), vec!["a.txt".to_string()]);
    assert_eq!(names(&beside), vec!["a.txt".to_string(), "row.txt".to_string()]);
}

#[cfg(unix)]
#[test]
fn a_paste_that_the_system_refuses_says_why_in_a_sentence_and_leaves_what_was_copied() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("ops-refused");
    let root = scratch.create();
    let (shut, file) = (root.join("shut"), root.join("a.txt"));
    fs::create_dir_all(&shut).unwrap();
    fs::write(&file, "a").unwrap();
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o555)).unwrap();
    // A person who may write anywhere (the account that runs the test is root) has nothing to refuse.
    let writable = fs::write(shut.join(".probe"), "x").is_ok();
    let done = paste(&file, &shut);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        return;
    }
    match done {
        Err(Trouble::Failed(words)) => {
            assert!(words.starts_with("a.txt was not pasted: "), "{words}");
            assert!(words.ends_with('.') && !words.contains("os error"), "{words}");
        }
        other => panic!("a folder that may not be written into took a paste: {other:?}"),
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "a");
}

/// A socket and a pipe are neither files nor folders, so a copy stops at one: what is told is the one that stopped it (the path from the folder that was pasted) and what it is, and not the folder as
/// if all of it were refused.
#[cfg(unix)]
#[test]
fn a_paste_that_meets_a_socket_or_a_pipe_names_it_and_says_what_it_is() {
    let scratch = Scratch::for_socket_in(&std::env::temp_dir(), "ops-kinds", "app/run/s.sock");
    let root = scratch.create();
    let (app, into, pipe) = (root.join("app"), root.join("into"), root.join("p.fifo"));
    fs::create_dir_all(app.join("run")).unwrap();
    fs::create_dir_all(&into).unwrap();
    fs::write(app.join("a.txt"), "a").unwrap();
    let _bound = std::os::unix::net::UnixListener::bind(app.join("run").join("s.sock")).unwrap();
    let at = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", pipe.display());

    let words = |done: Result<PathBuf, Trouble>| match done {
        Err(Trouble::Failed(words)) => words,
        other => panic!("a socket or a pipe was copied as a file: {other:?}"),
    };
    assert_eq!(words(paste(&app, &into)), "app was not pasted: run/s.sock: it is a socket, not a file.");
    assert_eq!(words(paste(&pipe, &into)), "p.fifo was not pasted: it is a pipe, not a file.");
    // What stopped a copy is the thing that is refused, and a folder with only files in it is copied as it was.
    fs::remove_dir_all(app.join("run")).unwrap();
    let made = paste(&app, &into).unwrap();
    assert_eq!(fs::read_to_string(made.join("a.txt")).unwrap(), "a");
}

#[test]
fn the_menu_has_copy_for_a_file_and_a_folder_and_paste_once_something_was_copied_and_nothing_that_removes_for_good() {
    let keys = |dir: bool, far: bool, copied: bool| more_items(dir, far, copied).into_iter().map(|(_, key, _)| key).collect::<Vec<_>>();
    let trash = if cfg!(target_os = "macos") { vec!["trash"] } else { Vec::new() };
    let with = |mut lines: Vec<&'static str>| {
        lines.extend(trash.clone());
        lines.into_iter().map(String::from).collect::<Vec<_>>()
    };

    assert_eq!(keys(false, false, false), with(vec!["copy-remote-url", "copy-file"]));
    assert_eq!(keys(false, false, true), with(vec!["copy-remote-url", "copy-file", "paste-file"]));
    assert_eq!(keys(true, false, false), with(vec!["copy-file"]), "a folder has no page of its own on the remote");
    assert_eq!(keys(true, false, true), with(vec!["copy-file", "paste-file"]));
    assert!(keys(false, true, true).is_empty() && keys(true, true, false).is_empty(), "a file of another computer is not copied or trashed from here");

    let lines = more_items(false, false, true);
    let find = |key: &str| lines.iter().find(|(_, k, _)| k == key).map(|(label, _, what)| (label.as_str(), *what));
    assert_eq!(find("copy-remote-url"), Some(("Copy remote URL", FilesDo::CopyRemoteUrl)));
    assert_eq!(find("copy-file"), Some(("Copy", FilesDo::CopyFile)));
    assert_eq!(find("paste-file"), Some(("Paste", FilesDo::PasteFile)));
    #[cfg(target_os = "macos")]
    assert_eq!(find("trash"), Some(("Move to Trash", FilesDo::Trash)));
    // A removal that cannot be taken back is not a line of this menu, for any file or folder.
    for (dir, copied) in [(false, false), (false, true), (true, false), (true, true)] {
        for (label, key, _) in more_items(dir, false, copied) {
            let said = format!("{label} {key}").to_lowercase();
            assert!(!said.contains("delete") && !said.contains("remove") && !said.contains("erase"), "{said}");
        }
    }
}

#[test]
fn a_link_that_is_pasted_stays_a_link_or_is_made_as_what_an_account_that_may_not_make_one_can_make_and_the_paste_says_which() {
    use crate::os_fs::Linked;
    let scratch = Scratch::new("ops-link");
    let root = scratch.create();
    let (shared, into) = (root.join("shared"), root.join("into"));
    fs::create_dir_all(&shared).unwrap();
    fs::create_dir_all(&into).unwrap();
    fs::write(shared.join("inside.txt"), "inside").unwrap();
    fs::write(root.join("a.txt"), "a").unwrap();
    let is_link = |path: &Path| fs::symlink_metadata(path).unwrap().file_type().is_symlink();

    // A link to a folder, as this account can make one (a junction where it may not make a link): it is pasted as a link, or as a junction, and leads to the same files.
    let to_folder = root.join("to-shared");
    crate::os_fs::link_folder(&shared, &to_folder).unwrap();
    let (made, stood_in) = paste_noted(&to_folder, &into).unwrap();
    assert!(is_link(&made), "a link to a folder is not followed and its files are not copied: {made:?}");
    assert_eq!(fs::read_to_string(made.join("inside.txt")).unwrap(), "inside", "the link that was pasted leads where the first one did");
    assert!(stood_in.is_empty() || stood_in == [Linked::Junction], "{stood_in:?}");

    // A link to a file, where this account may make one: a copy of the file is made only where it may not.
    let to_file = root.join("to-a.txt");
    if crate::os_fs::symlink(root.join("a.txt"), &to_file).is_ok() {
        let (made, stood_in) = paste_noted(&to_file, &into).unwrap();
        assert_eq!(fs::read_to_string(&made).unwrap(), "a");
        assert!(stood_in.is_empty() == is_link(&made), "a link says nothing, and what stands in for one is told: {stood_in:?}");
        assert!(stood_in.is_empty() || stood_in == [Linked::Copy], "{stood_in:?}");
    }
}

#[test]
fn a_paste_says_what_the_links_in_it_were_made_as_only_when_they_were_not_made_as_links() {
    use crate::os_fs::Linked;
    let made = Path::new("folder").join("b.txt");
    assert_eq!(pasted_words(&made, &[]), "Pasted b.txt.");
    assert_eq!(pasted_words(&made, &[Linked::Symbolic]), "Pasted b.txt.", "a link that was made as a link is not told");
    let said = pasted_words(&made, &[Linked::Junction, Linked::Copy, Linked::Copy]);
    // MENDED to the new fact: the reason is one for both kinds, so the line says it once, at its end (`io_words::stood_in_words`), and not after each part.
    let why = "as making links needs Developer Mode or an administrator";
    let both = format!("Pasted b.txt. 1 link to a folder was made as a junction, 2 links to files were made as copies, {why}.");
    assert_eq!(said, both);
    assert!(said.contains("Developer Mode or an administrator") && said.ends_with('.'), "the line says what lets an account make links: {said}");
}
