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
