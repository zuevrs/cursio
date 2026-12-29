//! What is kept of a program's version is let go of when an update of it has ended (`Versions::forget`): the answer is kept by the size and the time of change of the file, which an update of a
//! launcher can leave as they were, and it would be believed for a day.

use super::*;

#[test]
fn what_was_kept_of_a_program_is_not_believed_after_it_is_forgotten_and_the_file_has_it_so() {
    let scratch = crate::testkit::scratch::Scratch::new("versions-forget");
    let dir = scratch.create().to_path_buf();
    let (program, file) = (dir.join("agent"), dir.join("program-versions.json"));
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    let versions = Versions::open(&file);
    assert_eq!(versions.version_of(&program, || Some("1.0".to_string())).as_deref(), Some("1.0"));
    versions.save();
    // The file looks the same after an update that changed what it says: the answer that was kept is believed.
    assert_eq!(versions.version_of(&program, || Some("2.0".to_string())).as_deref(), Some("1.0"));
    versions.forget(&program);
    versions.save();
    assert_eq!(versions.version_of(&program, || Some("2.0".to_string())).as_deref(), Some("2.0"), "forgotten: it is asked again");
    assert_eq!(Versions::open(&file).version_of(&program, || Some("3.0".to_string())).as_deref(), Some("3.0"), "and the file does not hold the old answer either");
}

#[test]
fn forgetting_a_program_that_was_never_kept_changes_nothing() {
    let scratch = crate::testkit::scratch::Scratch::new("versions-forget-none");
    let dir = scratch.create().to_path_buf();
    let file = dir.join("program-versions.json");
    let versions = Versions::open(&file);
    versions.forget(&dir.join("never-asked"));
    versions.save();
    assert!(!file.exists(), "nothing was known and nothing is written");
}

/// A folder of the test's own with two programs in it and the file that a list keeps its answers in.
fn two_programs(name: &str) -> (crate::testkit::scratch::Scratch, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let scratch = crate::testkit::scratch::Scratch::new(name);
    let dir = scratch.create().to_path_buf();
    let (program, other, file) = (dir.join("agent"), dir.join("other"), dir.join("program-versions.json"));
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    std::fs::write(&other, "#!/bin/sh\n").unwrap();
    (scratch, program, other, file)
}

#[test]
fn a_list_that_began_before_an_update_ended_does_not_put_the_old_answer_back_in_the_file() {
    let (_scratch, program, other, file) = two_programs("versions-forget-late-save");
    let earlier = Versions::open(&file);
    assert_eq!(earlier.version_of(&program, || Some("1.0".to_string())).as_deref(), Some("1.0"));
    earlier.save();
    // A list begins: it reads the file, which holds the answer that is about to be old.
    let list = Versions::open(&file);
    // An update of the program ends while the list is at work, and lets go of what was kept.
    let ended = Versions::open(&file);
    ended.forget(&program);
    ended.save();
    // The list asks the other program, which is new to it, and saves what it knows.
    assert_eq!(list.version_of(&other, || Some("5.0".to_string())).as_deref(), Some("5.0"));
    list.save();
    assert_eq!(Versions::open(&file).version_of(&program, || Some("2.0".to_string())).as_deref(), Some("2.0"), "the answer that the update made old is not in the file again");
    assert_eq!(Versions::open(&file).version_of(&other, || None).as_deref(), Some("5.0"), "and what the list learned of the other program is");
}

#[test]
fn an_answer_that_was_asked_before_an_update_ended_is_told_to_the_list_and_is_not_kept() {
    let (_scratch, program, _other, file) = two_programs("versions-forget-late-answer");
    let list = Versions::open(&file);
    let said = list.version_of(&program, || {
        // The update ends while the program is being asked: what it says was said before.
        let ended = Versions::open(&file);
        ended.forget(&program);
        ended.save();
        Some("1.0".to_string())
    });
    assert_eq!(said.as_deref(), Some("1.0"), "the list that asked is told what it was told");
    list.save();
    assert_eq!(Versions::open(&file).version_of(&program, || Some("2.0".to_string())).as_deref(), Some("2.0"), "but it was not kept: the next list asks again");
}

#[test]
fn a_list_that_began_before_an_update_ended_does_not_believe_the_answer_it_read() {
    let (_scratch, program, _other, file) = two_programs("versions-forget-held");
    let earlier = Versions::open(&file);
    assert_eq!(earlier.version_of(&program, || Some("1.0".to_string())).as_deref(), Some("1.0"));
    earlier.save();
    let list = Versions::open(&file);
    assert_eq!(list.version_of(&program, || Some("2.0".to_string())).as_deref(), Some("1.0"), "the file says it, and nothing has been let go of");
    Versions::open(&file).forget(&program);
    assert_eq!(list.version_of(&program, || Some("2.0".to_string())).as_deref(), Some("2.0"), "an update has ended since the list read it: it is asked again");
}
