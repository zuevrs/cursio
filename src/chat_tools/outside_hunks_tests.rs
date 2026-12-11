//! A turn that is put back by the patches of its changes puts back the hunks of the files that its folder holds and leaves the others (`revert_turn_hunks_marking` refuses a path outside the folder, and used to refuse the whole turn
//! for one). Which hunks are those, and what is said of them, is read here from their paths and the places of the disk.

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

/// A project with a file in it and a folder beside it with another: `(project, beside)`.
fn places(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let base = crate::testkit::scratch::fresh(name);
    let (project, beside) = (base.join("project"), base.join("beside"));
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::write(project.join("src/a.rs"), "x\n").unwrap();
    std::fs::write(beside.join("notes.md"), "y\n").unwrap();
    (project, beside)
}

#[test]
fn each_hunk_is_told_inside_or_outside_the_folder_by_where_its_file_stands() {
    let (project, beside) = places("outside-hunks-each");
    let inside = of(&project.join("src/a.rs"));
    let outside = of(&beside.join("notes.md"));
    // A relative path that climbs out of the folder, one that climbs and comes back, and one that names a file that is not there any more (the folder that held it tells its place).
    let climbing = (None, hunk_at(Some("../beside/notes.md")));
    let comes_back = (None, hunk_at(Some("src/../src/a.rs")));
    let gone = of(&beside.join("gone/old.txt"));
    let own = (None, hunk_at(Some("src/a.rs")));
    let told = hunks_outside_the_folder(&project, &[inside, outside, climbing, comes_back, gone, own]);
    // A `..` is refused by the patches whatever it comes to, so it is a place that they leave.
    assert_eq!(told, [false, true, true, true, true, false]);
}

#[test]
fn the_words_of_the_hunks_that_are_left_are_the_patches_own_and_are_said_once_for_each_file() {
    let (_, beside) = places("outside-hunks-words");
    let (one, other) = (of(&beside.join("notes.md")), of(&beside.join("more.md")));
    let told = outside_hunks_words(&[one.clone(), one, other]);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].starts_with("Refused path outside the folder") && told[0].contains("notes.md"), "{told:?}");
    assert!(told[1].contains("more.md"), "{told:?}");
    assert!(outside_hunks_words(&[(None, hunk_at(None))]).is_empty(), "a hunk that names no file has nothing to say of");
}

#[test]
fn without_a_folder_no_hunk_is_outside_it_and_the_patches_say_so_in_their_own_words() {
    let (_, beside) = places("outside-hunks-no-folder");
    let hunks = [of(&beside.join("notes.md")), (None, hunk_at(Some("a.rs")))];
    assert_eq!(hunks_outside_the_folder(std::path::Path::new(""), &hunks), [false, false]);
    assert!(hunks_outside_the_folder(std::path::Path::new("/nowhere"), &[]).is_empty());
}
