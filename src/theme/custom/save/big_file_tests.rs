//! What `save::write` does with a file that is there and is not a look of a few lines (b4905): it was read whole into memory to be kept as `ID.toml.old`, whatever its size and kind, and a link to a device
//! would have been read for ever. The reader of looks takes a plain file of at most `by_hand::MOST_BYTES`, and so does the keeping of the old words; what it does not take is left as it is.

use super::super::OwnList;
use super::*;
use crate::theme::schemes;

/// The plan for a sheet of Nord with this name, which is the file `ID.toml` of `dir` where the id is.
fn plan_for(name: &str, dir: &Path) -> Plan {
    let nord = *schemes::find("nord").expect("Nord is built in");
    let mut draft = Draft::new(&nord, false, &super::super::edit::looks_there_are());
    draft.set_name(name);
    plan(&draft, dir).expect("a name of its own")
}

#[test]
fn a_file_that_is_more_than_the_reader_takes_is_not_read_to_be_kept_and_is_not_written_over() {
    let dir = crate::testkit::import::tests_folder("save-over-a-big-file");
    let _own = OwnList::begin();
    let plan = plan_for("Big Old", &dir);
    assert_eq!(plan.id, "big-old");
    let big = vec![b'#'; by_hand::MOST_BYTES as usize + 1];
    std::fs::write(dir.join("big-old.toml"), &big).unwrap();
    let said = write(&dir, &plan).expect_err("a file that is not read is not taken away");
    assert!(said.contains("big-old.toml"), "the sheet says which file: {said}");
    assert_eq!(std::fs::read(dir.join("big-old.toml")).unwrap(), big, "the person's file is as it was");
    assert!(!dir.join("big-old.toml.old").exists(), "nothing was kept, as nothing was read");
}

#[test]
fn a_file_of_the_size_of_a_look_is_still_kept_and_written_over_and_a_look_that_is_new_is_just_written() {
    let dir = crate::testkit::import::tests_folder("save-over-a-small-file");
    let _own = OwnList::begin();
    let plan = plan_for("Small Old", &dir);
    let nothing_there = write(&dir, &plan).expect("a first save of the look");
    assert_eq!(std::fs::read_to_string(&nothing_there).unwrap(), plan.text);
    assert!(!dir.join("small-old.toml.old").exists(), "there was nothing to keep");
    // The most that the reader takes is a file that is read: a hand-made one at its limit is kept in full.
    let hand_made = format!("# mine\n{}", "#".repeat(by_hand::MOST_BYTES as usize - "# mine\n".len()));
    assert_eq!(hand_made.len() as u64, by_hand::MOST_BYTES);
    std::fs::write(dir.join("small-old.toml"), &hand_made).unwrap();
    write(&dir, &plan).expect("a file at the limit is read");
    assert_eq!(std::fs::read_to_string(dir.join("small-old.toml.old")).unwrap(), hand_made, "the words that were there are not lost");
    assert_eq!(std::fs::read_to_string(dir.join("small-old.toml")).unwrap(), plan.text);
}

#[test]
fn a_folder_where_the_file_goes_is_no_file_to_keep_and_is_said_so() {
    let dir = crate::testkit::import::tests_folder("save-over-a-folder");
    let _own = OwnList::begin();
    let plan = plan_for("Folder Look", &dir);
    std::fs::create_dir(dir.join("folder-look.toml")).unwrap();
    let said = write(&dir, &plan).expect_err("a folder is no file");
    assert!(said.contains("folder-look.toml"), "{said}");
    assert!(dir.join("folder-look.toml").is_dir() && !dir.join("folder-look.toml.old").exists());
}
