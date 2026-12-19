//! An undo that a program holds off (Windows alone: a Unix lets a file that is open be read, replaced and taken away). What a try that is refused leaves on the disk is what its words say, a file that
//! cannot be read is told as that, and the try said again after the program lets go is the undo, once.
use super::*;

/// A program that has the file open and lets nobody read it, as a virus scanner does with a file that is new, for a moment.
fn hold_exclusively(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().read(true).share_mode(0).open(path).expect("the file is opened to be held")
}

/// The config has been saved by its person since the import, and the undo that puts the first one back keeps the save in a copy first. That copy is made before the config is written over, so a
/// write that is refused (the config is held by a program, or is read only) must not leave it: the config still has the save, the words of the refusal do not name a copy, and the undo said
/// again would make another one.
#[test]
fn an_undo_that_is_refused_leaves_no_copy_of_what_was_saved_and_the_undo_said_again_keeps_it_once() {
    for refusal in ["held", "read-only"] {
        let stand = Stand::new(&format!("wt-held-undo-save-{refusal}"));
        imported_before(&stand);
        let saved = format!("{}\n# written after the import\n", stand.config_text());
        std::fs::write(&stand.config, &saved).unwrap();
        let copies_before = stand.copies();

        let said = if refusal == "held" {
            let held = hold(&stand.config);
            let said = undo_in(&stand.data, T0 + 100);
            drop(held);
            said
        } else {
            mark_read_only(&stand.config, true);
            let said = undo_in(&stand.data, T0 + 100);
            mark_read_only(&stand.config, false);
            said
        };
        let said = said.expect_err("a config that a program holds, or that is read only, is not put back");
        assert!(said.starts_with("cannot put the settings file back: "), "{refusal}: {said}");
        assert!(!said.contains("The config had been changed since"), "{refusal}: nothing was kept, so nothing is said of a copy: {said}");
        assert_eq!(stand.copies(), copies_before, "{refusal}: the copy of the save was made for a write that did not happen, and is not left: {said}");
        assert_eq!(stand.config_text(), saved, "{refusal}: the config is what the person saved: {said}");
        assert!(stand.record().is_file(), "{refusal}: the record stays for the undo that is said again: {said}");

        // The program lets go: the undo goes through once, and what was saved is in one copy.
        let said = undo_in(&stand.data, T0 + 200).expect("the undo said again goes through");
        assert!(said.contains("is kept in "), "{refusal}: {said}");
        assert_eq!(stand.copies().iter().filter(|copy| **copy == saved).count(), 1, "{refusal}: what the person saved is kept in one copy: {:?}", stand.copies());
        assert_eq!(stand.config_text(), MINE, "{refusal}");
        assert_eq!(undo_in(&stand.data, T0 + 300).unwrap_err(), "there is no import to undo", "{refusal}: the undo is done once");
    }
}

/// A record that a program holds (and lets nobody read) is there. It is not told as no import to undo; the config, the look and the record stay as they were, and the undo said again goes through.
#[test]
fn a_record_of_the_undo_that_a_program_holds_is_not_told_as_no_import_to_undo() {
    let stand = Stand::new("wt-held-undo-record-unread");
    let first = imported_before(&stand);
    let look = first.scheme_file.expect("the colours came as a look");
    let (config, record, kept_look) = (std::fs::read(&stand.config).unwrap(), std::fs::read(stand.record()).unwrap(), std::fs::read(&look).unwrap());

    let held = hold_exclusively(&stand.record());
    let said = undo_in(&stand.data, T0 + 100);
    drop(held);
    let said = said.expect_err("a record that a program holds cannot be read");
    assert!(said.starts_with("cannot read ") && said.contains("import-undo.json"), "the record is named, and the words say that it cannot be read: {said}");
    assert!(!said.contains("no import to undo"), "{said}");
    assert_eq!(std::fs::read(&stand.config).unwrap(), config, "{said}");
    assert_eq!(std::fs::read(stand.record()).unwrap(), record, "{said}");
    assert_eq!(std::fs::read(&look).unwrap(), kept_look, "{said}");

    let said = undo_in(&stand.data, T0 + 200).expect("the undo said again goes through");
    assert!(said.contains("is as it was"), "{said}");
    assert_eq!(stand.config_text(), MINE);
}

/// A look that a program holds and lets nobody read is not known to be changed: it is not taken away, and the words say that it could not be read and not that it was changed since the import. The
/// undo is not done, as it is not when a look cannot be taken away; the config is back, and the record goes with the rest.
#[test]
fn a_look_that_a_program_will_not_let_be_read_is_told_as_that_and_not_as_changed() {
    let stand = Stand::new("wt-held-undo-look-unread");
    let first = imported_before(&stand);
    let look = first.scheme_file.expect("the colours came as a look");
    let kept_look = std::fs::read(&look).unwrap();

    let held = hold_exclusively(&look);
    let said = undo_in(&stand.data, T0 + 100);
    drop(held);
    let said = said.expect_err("a look that cannot be read stays, and that is told as the end of the undo");
    assert!(said.contains(look.file_name().unwrap().to_str().unwrap()), "the file that stays is named: {said}");
    assert!(said.contains("could not be read") && !said.contains("was changed since the import"), "{said}");
    assert_eq!(stand.config_text(), MINE, "the config is back: {said}");
    assert!(!stand.record().exists(), "the record goes with the rest, so that the undo is not run again over a config that is back: {said}");
    assert_eq!(std::fs::read(&look).unwrap(), kept_look, "the look is as it was: {said}");
}
