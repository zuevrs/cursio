//! What a button of a failure puts on the clipboard is pasted into a message to somebody else, as a report is sent: the secrets are out of it, and so is the folder
//! the person's home is (the name that they log in with is in it).

use crate::testkit::home::ThrowawayHome;

#[test]
fn what_a_failure_copies_has_neither_a_secret_nor_the_home_folder_of_the_person_in_it() {
    let home = ThrowawayHome::new("copied-no-home");
    let file = home.path().join("projects").join("app").join("main.rs");
    let said = format!("error: cannot open {}: permission denied (token=PLANTEDCOPIEDTOKEN)", file.display());
    let copies = [
        ("a failed turn", crate::chat_msgs::failure_copy(&said, "Claude Code", 1_800_000_000)),
        ("a Thread that did not open", crate::thread_states::details_to_copy(&said, &["another line".to_string()])),
        ("the reason of a failed place", crate::controls::Why::said(&said, "Menlo").copy_text("The files did not open").unwrap_or_default()),
    ];
    let home_text = home.path().to_string_lossy().into_owned();
    for (which, copied) in copies {
        assert!(!copied.contains(&home_text), "{which} copies the home folder: {copied}");
        assert!(!copied.contains("PLANTEDCOPIEDTOKEN"), "{which} copies a token: {copied}");
        assert!(copied.contains("projects"), "{which} copies no more than the words that a failure has: {copied}");
    }
}
