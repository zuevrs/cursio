//! Where a Thread was read is kept for the next window in a file of its own (`reading_file`): what the file gives back, for which Thread and which project, and what is done
//! with a file that cannot be used. None of it is about how a row looks.

use crate::testkit::scratch::Scratch;
use crate::chat_ui::reading_file::{Left, MOST_AGE_SECS, MOST_ANCHORS, MOST_FILES, forget_in, forget_session_in, project_of, read_in, save_in};
use crate::chat_ui::reading_place::{Anchor, Of};

/// A place of two anchors: an answer, and the message of the person before it.
fn place(words: u64, later: usize) -> Vec<Anchor> {
    vec![Anchor { of: Of::Said, words, lead: words ^ 0xff, later }, Anchor { of: Of::User, words: words + 1, lead: 3, later: 0 }]
}

fn json_files(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).unwrap().flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json")).count()
}

#[test]
fn the_file_of_a_thread_gives_back_the_place_it_kept_and_nothing_that_is_not_its_own_or_is_old() {
    let folder = Scratch::new("reading_file_back");
    let dir = folder.create();
    let project = project_of("/work/app");
    save_in(dir, &project, "sess-1", &place(5, 2), 1_000, MOST_FILES).unwrap();
    assert_eq!(read_in(dir, &project, "sess-1", 1_000).unwrap(), place(5, 2), "what was kept");
    assert_eq!(read_in(dir, &project, "sess-2", 1_000), Err(Left::Nothing), "another Thread has none");
    // A file that is too old is not read.
    assert!(matches!(read_in(dir, &project, "sess-1", 1_000 + MOST_AGE_SECS + 1), Err(Left::Why(_))));
    assert!(read_in(dir, &project, "sess-1", 1_000 + MOST_AGE_SECS).is_ok(), "the last day is still in");
}

#[test]
fn the_same_session_in_two_projects_has_a_place_for_each_and_never_the_other_ones() {
    let folder = Scratch::new("reading_file_projects");
    let dir = folder.create();
    let (one, two) = (project_of("/work/one"), project_of("/work/two"));
    assert_ne!(one, two);
    save_in(dir, &one, "sess-1", &place(5, 0), 1_000, MOST_FILES).unwrap();
    assert_eq!(read_in(dir, &two, "sess-1", 1_000), Err(Left::Nothing), "the other project has none yet");
    save_in(dir, &two, "sess-1", &place(9, 1), 1_000, MOST_FILES).unwrap();
    assert_eq!(read_in(dir, &one, "sess-1", 1_000).unwrap(), place(5, 0));
    assert_eq!(read_in(dir, &two, "sess-1", 1_000).unwrap(), place(9, 1));
    // A file that was put under the name of another project says whose it is, and is not that project's.
    std::fs::copy(dir.join(format!("{one}-sess-1.json")), dir.join(format!("{}-sess-7.json", project_of("/work/three")))).unwrap();
    assert!(matches!(read_in(dir, &project_of("/work/three"), "sess-7", 1_000), Err(Left::Why(_))));
    // The folder of a Thread is the same folder with or without a slash at its end.
    assert_eq!(project_of("/work/one/"), one);
}

#[test]
fn a_file_that_cannot_be_used_gives_no_place_and_one_that_cannot_be_read_is_put_aside() {
    let folder = Scratch::new("reading_file_bad");
    let dir = folder.create();
    let project = project_of("/work/app");
    // Not a file of this shape: put aside, so that the next write does not take what it held.
    std::fs::write(dir.join(format!("{project}-sess-1.json")), b"{ not a file").unwrap();
    assert!(matches!(read_in(dir, &project, "sess-1", 1_000), Err(Left::Why(_))));
    assert!(!dir.join(format!("{project}-sess-1.json")).exists(), "put aside");
    // A build that is newer wrote it: it is left where it is for that build, and read by none other.
    let newer = format!(r#"{{"version":99,"session":"sess-2","project":"{project}","at":1000,"places":[]}}"#);
    std::fs::write(dir.join(format!("{project}-sess-2.json")), newer).unwrap();
    assert!(matches!(read_in(dir, &project, "sess-2", 1_000), Err(Left::Why(_))));
    assert!(dir.join(format!("{project}-sess-2.json")).exists(), "left for the build that wrote it");
    // An older one, and one that says another session than its name does.
    let older = format!(r#"{{"version":0,"session":"sess-3","project":"{project}","at":1000,"places":[]}}"#);
    std::fs::write(dir.join(format!("{project}-sess-3.json")), older).unwrap();
    assert!(matches!(read_in(dir, &project, "sess-3", 1_000), Err(Left::Why(_))));
    let other = format!(r#"{{"version":1,"session":"sess-9","project":"{project}","at":1000,"places":[]}}"#);
    std::fs::write(dir.join(format!("{project}-sess-4.json")), other).unwrap();
    assert!(matches!(read_in(dir, &project, "sess-4", 1_000), Err(Left::Why(_))));
    // A file that is far too big is not read whole.
    std::fs::write(dir.join(format!("{project}-sess-5.json")), vec![b' '; 64 * 1024]).unwrap();
    assert!(matches!(read_in(dir, &project, "sess-5", 1_000), Err(Left::Why(_))));
}

#[test]
fn a_thread_read_to_its_end_has_no_file_and_a_name_that_is_no_session_makes_none() {
    let folder = Scratch::new("reading_file_none");
    let dir = folder.create();
    let project = project_of("/work/app");
    save_in(dir, &project, "sess-1", &place(5, 0), 5, MOST_FILES).unwrap();
    assert!(dir.join(format!("{project}-sess-1.json")).exists());
    // The reader is back at the end: the place goes.
    save_in(dir, &project, "sess-1", &[], 6, MOST_FILES).unwrap();
    assert!(!dir.join(format!("{project}-sess-1.json")).exists(), "nothing to go back to: no file");
    for name in ["../outside", "", "-flag", "a b", "a/b"] {
        save_in(dir, &project, name, &place(5, 0), 7, MOST_FILES).unwrap();
    }
    // A project that is not what `project_of` gives names no file either.
    save_in(dir, "../x", "sess-1", &place(5, 0), 7, MOST_FILES).unwrap();
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0, "no file of a name that is not safe");
}

#[test]
fn only_a_few_anchors_are_kept_for_a_place() {
    let folder = Scratch::new("reading_file_few");
    let dir = folder.create();
    let project = project_of("/work/app");
    let many: Vec<Anchor> = (0..MOST_ANCHORS as u64 + 4).map(|n| Anchor { of: Of::Said, words: n, lead: n, later: 0 }).collect();
    save_in(dir, &project, "sess-1", &many, 10, MOST_FILES).unwrap();
    assert_eq!(read_in(dir, &project, "sess-1", 10).unwrap(), many[..MOST_ANCHORS].to_vec());
}

#[test]
fn the_folder_keeps_the_files_of_the_newest_threads_only() {
    let folder = Scratch::new("reading_file_newest");
    let dir = folder.create();
    let project = project_of("/work/app");
    for n in 0..MOST_FILES + 5 {
        save_in(dir, &project, &format!("sess-{n}"), &place(n as u64, 0), 100 + n as u64, MOST_FILES).unwrap();
    }
    assert_eq!(json_files(dir), MOST_FILES);
    // A Thread that already has a file does not make another.
    save_in(dir, &project, "sess-34", &place(1, 0), 500, MOST_FILES).unwrap();
    assert_eq!(json_files(dir), MOST_FILES);
}

#[test]
fn a_thread_closed_for_good_loses_the_files_of_its_session_in_every_project_and_no_other_session_loses_one() {
    let folder = Scratch::new("reading_file_forget");
    let dir = folder.create();
    let (one, two) = (project_of("/work/one"), project_of("/work/two"));
    for (project, session) in [(&one, "sess-1"), (&two, "sess-1"), (&one, "a-sess-1"), (&one, "xsess-1"), (&two, "sess-2")] {
        save_in(dir, project, session, &place(5, 0), 100, MOST_FILES).unwrap();
    }
    forget_session_in(dir, "sess-1");
    assert_eq!(read_in(dir, &one, "sess-1", 100), Err(Left::Nothing));
    assert_eq!(read_in(dir, &two, "sess-1", 100), Err(Left::Nothing));
    for (project, session) in [(&one, "a-sess-1"), (&one, "xsess-1"), (&two, "sess-2")] {
        assert!(read_in(dir, project, session, 100).is_ok(), "{session} is another session and keeps its place");
    }
    // One Thread of one project can also be let go of alone.
    forget_in(dir, &two, "sess-2");
    assert_eq!(read_in(dir, &two, "sess-2", 100), Err(Left::Nothing));
}
