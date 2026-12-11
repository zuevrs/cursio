//! The files that a Thread worked on last, as the `@` list is given them: the latest first, each once, as paths from the folder of the project, and only those that are there.

use super::super::recent_files::recent_files;
use crate::chat::{ChatLog, Detail, Event};
use std::path::{Path, PathBuf};

fn project(name: &str) -> PathBuf {
    let root = crate::testkit::scratch::fresh(name);
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    for file in ["src/a.rs", "src/b.rs", "src/deep/c.rs", "README.md"] {
        std::fs::write(root.join(file), "x\n").unwrap();
    }
    root
}

/// A call that read `path` and ended.
fn read(log: &mut ChatLog, id: &str, path: &str) {
    log.apply(Event::ToolBegan { id: id.into(), title: format!("Read {path}"), kind: "read".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: id.into(), title: format!("Read {path}"), ok: true, details: vec![Detail::File(path.into())], stopped: false });
}

fn recent(log: &ChatLog, root: &Path) -> Vec<String> {
    recent_files(&log.items, root)
}

#[test]
fn the_files_of_the_calls_come_the_latest_first_and_each_once_as_paths_from_the_folder() {
    let root = project("at_recent_calls");
    let mut log = ChatLog::default();
    read(&mut log, "t1", "src/a.rs");
    // A path that the agent wrote in full is the same file as one from the folder.
    read(&mut log, "t2", &format!("{}/src/b.rs", root.display()));
    read(&mut log, "t3", "src/a.rs");
    assert_eq!(recent(&log, &root), ["src/a.rs", "src/b.rs"]);
}

#[test]
fn a_file_outside_the_folder_or_not_there_is_not_offered() {
    let root = project("at_recent_outside");
    let mut log = ChatLog::default();
    read(&mut log, "t1", "src/deep/c.rs");
    read(&mut log, "t2", "/etc/hosts");
    read(&mut log, "t3", "../elsewhere.rs");
    read(&mut log, "t4", "src/gone.rs");
    read(&mut log, "t5", "~/notes.md");
    read(&mut log, "t6", "src/deep");
    read(&mut log, "t7", "");
    assert_eq!(recent(&log, &root), ["src/deep/c.rs"], "the folder, the paths that leave the project and the file that was taken away are no file of it");
}

#[test]
fn the_files_that_came_along_with_a_message_are_among_them() {
    let root = project("at_recent_messages");
    let mut log = ChatLog::default();
    log.apply(Event::User { text: "look at these".into(), queued: false, files: vec![format!("{}/README.md", root.display()), format!("{}/src/a.rs", root.display())] });
    read(&mut log, "t1", "src/b.rs");
    assert_eq!(recent(&log, &root), ["src/b.rs", "src/a.rs", "README.md"]);
}

#[test]
fn only_the_last_files_are_kept_and_a_thread_with_none_has_none() {
    let root = project("at_recent_many");
    for at in 0..40 {
        std::fs::write(root.join(format!("f{at:02}.txt")), "x\n").unwrap();
    }
    let mut log = ChatLog::default();
    assert!(recent(&log, &root).is_empty());
    for at in 0..40 {
        read(&mut log, &format!("t{at}"), &format!("f{at:02}.txt"));
    }
    let found = recent(&log, &root);
    assert_eq!(found.len(), 24);
    assert_eq!(found.first().map(String::as_str), Some("f39.txt"), "the latest is the first");
    assert_eq!(found.last().map(String::as_str), Some("f16.txt"));
}

/// An agent that asks the system where it is writes the folder with every link resolved (`/private/tmp/proj` for `/tmp/proj`), and the window says the folder as the pane has it: a file that the agent
/// names through the one is in the folder that the other names, and stands first in the list as one named through the window's own text does.
#[cfg(unix)]
#[test]
fn a_file_named_through_the_real_path_of_a_linked_folder_is_taken_as_inside_it() {
    let outer = crate::testkit::scratch::fresh("at_recent_link");
    let real = outer.join("real").join("proj");
    std::fs::create_dir_all(real.join("src")).unwrap();
    for file in ["src/a.rs", "src/b.rs"] {
        std::fs::write(real.join(file), "x\n").unwrap();
    }
    let link = outer.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let spelled = std::fs::canonicalize(&real).unwrap();
    assert_ne!(spelled, link, "the two spell one folder");
    let mut log = ChatLog::default();
    read(&mut log, "t1", &format!("{}/src/b.rs", spelled.display()));
    read(&mut log, "t2", &format!("{}/src/a.rs", link.display()));
    assert_eq!(recent(&log, &link), ["src/a.rs", "src/b.rs"], "both are the project's, the one that was named through the real path as well");
}
