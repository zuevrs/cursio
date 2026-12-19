//! What `save::write` does with a file that the folder holds under another spelling of the look's file name (`Midnight.toml` where the look is `midnight`). Windows, and the usual volume of a Mac,
//! read the two spellings as one file: `exists` said yes for `midnight.toml`, the look was written into the person's `Midnight.toml` under ITS spelling, the old words were copied beside it, and the
//! reader of looks (lower-case ids, `.toml`) did not list the look that had just been saved, so what the person pressed `Save` for was gone and their file held the words of another look.
//! A disk that tells the two names apart (a Linux disk) has no such file: the look is a file of its own beside the other one, as it always was, and each test says what that disk does.

use super::*;

/// The words of a look that a person wrote by hand.
const HAND: &str = "# a scheme that a person wrote by hand\nname = \"Midnight\"\nfamily = \"dark\"\n";

/// The words of a look that the sheet saves.
const NEW: &str = "# A scheme made in the scheme editor of Cursio's settings.\nname = \"Midnight\"\nfamily = \"light\"\n";

/// A plan for the look `id`, as `plan` would make it: the writer reads no sheet, only the plan.
fn plan_of(id: &str) -> Plan {
    Plan { id: id.to_string(), name: id.to_string(), replaces: false, text: NEW.to_string() }
}

/// The names in the folder as the disk keeps them (the case is the disk's own), in order.
fn on_disk(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// Whether this folder reads `A.toml` and `a.toml` as one file: NTFS and the usual volume of a Mac do, a Linux disk does not.
pub(super) fn folds_case(dir: &Path) -> bool {
    std::fs::write(dir.join("Probe-Case.toml"), "").unwrap();
    let folds = dir.join("probe-case.toml").exists();
    std::fs::remove_file(dir.join("Probe-Case.toml")).unwrap();
    folds
}

/// Whether the reader of looks takes a file of the folder for the look `id`: a stem that is an id a look may have.
fn listed(dir: &Path, id: &str) -> bool {
    by_hand::files_in(dir).iter().any(|(stem, _)| stem == id && import::hand_id_ok(stem))
}

#[test]
fn a_look_is_not_written_into_a_file_that_has_its_name_in_other_letters() {
    let dir = crate::testkit::scratch::fresh("save-alias-case");
    std::fs::write(dir.join("Midnight.toml"), HAND).unwrap();
    let wrote = write(&dir, &plan_of("midnight"));
    if folds_case(&dir) {
        let said = wrote.expect_err("the disk reads midnight.toml as Midnight.toml");
        assert!(said.contains("midnight") && said.contains("already"), "{said}");
        assert_eq!(std::fs::read_to_string(dir.join("Midnight.toml")).unwrap(), HAND, "the person's file is as it was");
        assert_eq!(on_disk(&dir), ["Midnight.toml"], "nothing was added: no copy of the old words and no new file");
        assert!(!listed(&dir, "midnight"), "and the file is no look, as it was");
    } else {
        wrote.expect("a disk that tells the two names apart has no such file");
        assert_eq!(on_disk(&dir), ["Midnight.toml", "midnight.toml"]);
        assert_eq!(std::fs::read_to_string(dir.join("Midnight.toml")).unwrap(), HAND);
        assert_eq!(std::fs::read_to_string(dir.join("midnight.toml")).unwrap(), NEW);
        assert!(listed(&dir, "midnight"));
    }
}

#[test]
fn a_file_with_a_capital_extension_or_a_name_in_capitals_is_the_same_file_in_the_same_way() {
    for (case, file) in [("extension", "midnight.TOML"), ("capitals", "MIDNIGHT.toml"), ("both", "Midnight.Toml")] {
        let dir = crate::testkit::scratch::fresh(&format!("save-alias-{case}"));
        std::fs::write(dir.join(file), HAND).unwrap();
        let wrote = write(&dir, &plan_of("midnight"));
        if folds_case(&dir) {
            assert!(wrote.is_err(), "{file}: {wrote:?}");
            assert_eq!(std::fs::read_to_string(dir.join(file)).unwrap(), HAND, "{file}: the person's file is as it was");
            assert_eq!(on_disk(&dir), [file.to_string()], "{file}: nothing was added");
        } else {
            wrote.expect("a disk that tells the names apart");
            assert_eq!(on_disk(&dir).len(), 2, "{file}: the look is a file of its own beside it");
            assert!(listed(&dir, "midnight"));
        }
    }
}

#[test]
fn after_the_refusal_another_name_is_a_file_of_its_own_and_the_file_of_the_person_is_as_it_was() {
    let dir = crate::testkit::scratch::fresh("save-alias-retry");
    std::fs::write(dir.join("Midnight.toml"), HAND).unwrap();
    let first = write(&dir, &plan_of("midnight"));
    if folds_case(&dir) {
        assert!(first.is_err());
    } else {
        first.expect("a disk that tells the names apart");
        std::fs::remove_file(dir.join("midnight.toml")).unwrap();
    }
    let file = write(&dir, &plan_of("midnight-2")).expect("the retry with a word more in the name");
    assert_eq!(file, dir.join("midnight-2.toml"));
    assert_eq!(on_disk(&dir), ["Midnight.toml", "midnight-2.toml"], "no copy of old words: nothing of that name was there");
    assert_eq!(std::fs::read_to_string(dir.join("Midnight.toml")).unwrap(), HAND);
    assert_eq!(std::fs::read_to_string(dir.join("midnight-2.toml")).unwrap(), NEW);
    assert!(listed(&dir, "midnight-2"));
}

#[test]
fn the_file_of_the_very_name_is_still_made_over_and_the_old_words_are_still_kept() {
    let dir = crate::testkit::scratch::fresh("save-alias-exact");
    std::fs::write(dir.join("midnight.toml"), HAND).unwrap();
    assert!(!under_another_spelling(&dir, "midnight.toml"), "a file of the very name is the file");
    write(&dir, &plan_of("midnight")).expect("a look that is changed where it stands");
    assert_eq!(std::fs::read_to_string(dir.join("midnight.toml")).unwrap(), NEW);
    assert_eq!(std::fs::read_to_string(dir.join("midnight.toml.old")).unwrap(), HAND, "the words that were there are kept");
    assert_eq!(on_disk(&dir), ["midnight.toml", "midnight.toml.old"]);
    // Saved again with the same words: nothing more is kept, and the copy is as it was.
    write(&dir, &plan_of("midnight")).expect("the same words again");
    assert_eq!(std::fs::read_to_string(dir.join("midnight.toml.old")).unwrap(), HAND);
    assert!(listed(&dir, "midnight"));
}

#[test]
fn a_name_that_no_file_has_is_a_new_file_and_a_folder_that_is_not_there_has_no_file() {
    let dir = crate::testkit::scratch::fresh("save-alias-new");
    assert!(!under_another_spelling(&dir, "midnight.toml"));
    assert!(!under_another_spelling(&dir.join("not-yet"), "midnight.toml"), "a folder that is not there has no file in it");
    let file = write(&dir, &plan_of("midnight")).expect("a first save of the look");
    assert_eq!(file.file_name().unwrap(), "midnight.toml");
    assert_eq!(on_disk(&dir), ["midnight.toml"], "nothing was there to keep");
    assert!(listed(&dir, "midnight"));
}

#[test]
fn a_file_of_another_name_is_no_spelling_of_this_one() {
    let dir = crate::testkit::scratch::fresh("save-alias-other");
    for other in ["Midnight-2.toml", "midnight.toml.old", "midnights.toml", "my-midnight.toml"] {
        std::fs::write(dir.join(other), HAND).unwrap();
    }
    assert!(!under_another_spelling(&dir, "midnight.toml"), "no file of the folder is that name in any letters");
    write(&dir, &plan_of("midnight")).expect("a name that no file has");
    assert_eq!(std::fs::read_to_string(dir.join("midnight.toml")).unwrap(), NEW);
}

/// A look that is a link to a file somewhere else (a folder of dotfiles that a person keeps) is `midnight.toml` by its name, and is written as it always was: through the link.
#[test]
fn a_link_with_the_very_name_is_the_file_of_that_name() {
    let dir = crate::testkit::scratch::fresh("save-alias-link");
    let elsewhere = crate::testkit::scratch::fresh("save-alias-link-target");
    std::fs::write(elsewhere.join("Kept-Elsewhere.toml"), HAND).unwrap();
    // A Windows makes a link only for a process that has the right to (Developer Mode, or an administrator): without it there is nothing to look at.
    if crate::os_fs::symlink(elsewhere.join("Kept-Elsewhere.toml"), dir.join("midnight.toml")).is_err() {
        return;
    }
    assert!(!under_another_spelling(&dir, "midnight.toml"));
    write(&dir, &plan_of("midnight")).expect("a link is a file");
    assert!(std::fs::symlink_metadata(dir.join("midnight.toml")).unwrap().file_type().is_symlink(), "the link is still a link");
    assert_eq!(std::fs::read_to_string(elsewhere.join("Kept-Elsewhere.toml")).unwrap(), NEW, "the words went where the link goes");
    assert_eq!(std::fs::read_to_string(dir.join("midnight.toml.old")).unwrap(), HAND);
}
