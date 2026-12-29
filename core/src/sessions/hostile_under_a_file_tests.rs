//! What the second hostile pass over the sessions left (b1592): a folder of sessions that is under a file, which Windows answers with `not found`. In the cells of that pass (`hostile_night2_tests`, which this is a part of, so that its lab and its lines are the same).

use super::*;

#[test]
fn a_folder_that_is_under_a_file_is_told_where_the_system_says_only_that_it_is_not_there() {
    let scratch = Scratch::new("unlisted-under-a-file");
    let base = scratch.create().to_path_buf();
    std::fs::write(base.join("claude"), b"a file where a home was").unwrap();
    let under = base.join("claude").join("projects");
    UNLISTED.with(|said| said.borrow_mut().clear());
    // Windows answers a folder under a file with `path not found`, which is `NotFound` as well as a folder that was never there, and the list
    // that is empty for it is not one of an agent that was never used.
    unlisted("Claude Code", &under, &std::io::Error::from(std::io::ErrorKind::NotFound));
    let told = UNLISTED.with(|said| said.borrow().clone());
    assert_eq!(told, [format!("cannot list the sessions of Claude Code in {}: part of the path is not a folder", under.display())]);
    // A folder that is not there, with no file above it, is an agent that was never used, and says nothing.
    UNLISTED.with(|said| said.borrow_mut().clear());
    unlisted("Claude Code", &base.join("nowhere").join("projects"), &std::io::Error::from(std::io::ErrorKind::NotFound));
    assert_eq!(UNLISTED.with(|said| said.borrow().clone()), Vec::<String>::new());
    // What a Unix says of the same folder is what it said.
    UNLISTED.with(|said| said.borrow_mut().clear());
    let error = std::fs::read_dir(&under).unwrap_err();
    unlisted("Claude Code", &under, &error);
    let told = UNLISTED.with(|said| said.borrow().clone());
    assert!(told.len() == 1 && told[0].ends_with(": part of the path is not a folder"), "{error:?}: {told:?}");
}
