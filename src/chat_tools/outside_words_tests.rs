//! A turn that is put back through its checkpoints gets back the files that its project holds, and a file outside the project was never in them. What says which files of a turn those are, and says each once, is read here from the paths of
//! the hunks and the places of the disk.

use super::*;

fn hunk_at(path: Option<&str>) -> ToolHunk {
    ToolHunk {
        index: 0,
        path: path.map(str::to_string),
        skipped_before: None,
        added: 1,
        removed: 1,
        lines: vec![Detail::Removed("a".into()), Detail::Added("b".into())],
        starts: None,
        made: false,
    }
}

fn of(path: &std::path::Path) -> (Option<String>, ToolHunk) {
    (None, hunk_at(Some(&path.to_string_lossy())))
}

/// A project with a file in it and a folder beside it with another: `(base, project, beside)`.
fn places(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let base = crate::testkit::scratch::fresh(name);
    let project = base.join("project");
    let beside = base.join("beside");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::write(project.join("src/a.rs"), "x\n").unwrap();
    std::fs::write(beside.join("notes.md"), "y\n").unwrap();
    (base, project, beside)
}

#[test]
fn a_file_of_the_project_is_not_told_and_a_file_beside_it_is_told_once() {
    let (_, project, beside) = places("outside-words-once");
    let inside = of(&project.join("src/a.rs"));
    let outside = of(&beside.join("notes.md"));
    assert!(left_outside_words(&project, &project, std::slice::from_ref(&inside)).is_empty());
    // Two hunks of one file are one sentence, and the sentence is the one that the patches refuse such a path with.
    let told = left_outside_words(&project, &project, &[inside, outside.clone(), outside]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("notes.md"), "{told:?}");
    assert!(told[0].starts_with("Refused path outside the folder"), "{told:?}");
}

#[test]
fn a_relative_path_is_read_from_the_folder_of_the_thread_and_one_that_climbs_out_of_the_project_is_told() {
    let (_, project, _) = places("outside-words-relative");
    let thread_folder = project.join("src");
    let own = (None, hunk_at(Some("a.rs")));
    assert!(left_outside_words(&project, &thread_folder, &[own]).is_empty());
    // From `project/src`, two steps up and into the folder beside the project.
    let climbing = (None, hunk_at(Some("../../beside/notes.md")));
    let told = left_outside_words(&project, &thread_folder, &[climbing]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("../../beside/notes.md"), "{told:?}");
}

#[test]
fn a_file_that_was_taken_away_is_told_by_the_folder_that_held_it() {
    let (_, project, beside) = places("outside-words-gone");
    // Neither file is there any more: the place of each is the place of the folder that is.
    let gone_inside = of(&project.join("src/deep/gone.rs"));
    let gone_outside = of(&beside.join("gone/deeper/old.txt"));
    assert!(left_outside_words(&project, &project, &[gone_inside]).is_empty());
    let told = left_outside_words(&project, &project, &[gone_outside]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("old.txt"), "{told:?}");
}

#[cfg(unix)]
#[test]
fn a_link_decides_by_where_it_leads_and_not_by_how_the_path_is_spelled() {
    let (base, project, beside) = places("outside-words-links");
    // The project under another name is the project; a link inside the project that leads out of it is outside.
    std::os::unix::fs::symlink(&project, base.join("alias")).unwrap();
    std::os::unix::fs::symlink(&beside, project.join("exit")).unwrap();
    assert!(left_outside_words(&project, &project, &[of(&base.join("alias/src/a.rs"))]).is_empty());
    let told = left_outside_words(&project, &project, &[of(&project.join("exit/notes.md"))]);
    assert_eq!(told.len(), 1, "{told:?}");
}

#[test]
fn the_words_of_the_tool_stand_where_a_hunk_names_no_file_and_nothing_is_told_without_a_folder() {
    let (_, project, beside) = places("outside-words-fallback");
    let outside = beside.join("notes.md").to_string_lossy().into_owned();
    let told = left_outside_words(&project, &project, &[(Some(outside.clone()), hunk_at(None))]);
    assert_eq!(told.len(), 1, "{told:?}");
    // A hunk with no file of its own and no words of its tool has nothing to say of.
    assert!(left_outside_words(&project, &project, &[(None, hunk_at(None))]).is_empty());
    // No folder of the project: there is nothing to tell outside of. No folder of the Thread: a relative path has no place to be read from and nothing is said of it, and a path that is whole needs none.
    assert!(left_outside_words(std::path::Path::new(""), &project, &[(Some(outside.clone()), hunk_at(None))]).is_empty());
    assert!(left_outside_words(&project, std::path::Path::new(""), &[(None, hunk_at(Some("a.rs")))]).is_empty());
    assert_eq!(left_outside_words(&project, std::path::Path::new(""), &[(Some(outside), hunk_at(None))]).len(), 1);
}
