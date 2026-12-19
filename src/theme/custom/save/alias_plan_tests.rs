//! What `save::plan` says to a name whose file is in the folder under another spelling (`Midnight.toml` for the look `midnight`; `alias_tests` has what the writer does with the same file): the sheet is told in
//! words that the file name is taken and nothing is written, and a name that has a file of its very spelling, or none, is planned as it always was.

use super::super::OwnList;
use super::alias_tests::folds_case;
use super::*;
use crate::theme::schemes;

/// The plan for a sheet of Nord with this name, in `dir`.
fn plan_for(name: &str, dir: &Path) -> Result<Plan, String> {
    let nord = *schemes::find("nord").expect("Nord is built in");
    let mut draft = Draft::new(&nord, false, &super::super::edit::looks_there_are());
    draft.set_name(name);
    plan(&draft, dir)
}

#[test]
fn a_name_whose_file_is_there_in_other_letters_is_refused_in_words_and_nothing_is_written() {
    let dir = crate::testkit::import::tests_folder("save-alias-plan");
    let _own = OwnList::begin();
    std::fs::write(dir.join("Midnight.toml"), "# by hand\n").unwrap();
    let planned = plan_for("Midnight", &dir);
    if folds_case(&dir) {
        let said = planned.expect_err("the disk reads midnight.toml as Midnight.toml");
        assert!(said.contains("midnight") && said.contains("already"), "{said}");
    } else {
        // A disk that tells the two names apart has no such file: the look is a file of its own, and nothing of that name is made over.
        assert!(!planned.expect("a disk that tells the names apart").replaces);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "a plan writes nothing");
    // The same sheet with a word more in its name is planned.
    let again = plan_for("Midnight 2", &dir).expect("another name");
    assert_eq!((again.id.as_str(), again.replaces), ("midnight-2", false));
}

#[test]
fn a_name_whose_file_is_there_with_its_very_name_is_planned_as_it_was() {
    let dir = crate::testkit::import::tests_folder("save-alias-plan-exact");
    let _own = OwnList::begin();
    std::fs::write(dir.join("midnight.toml"), "# by hand\n").unwrap();
    let planned = plan_for("Midnight", &dir).expect("a file of the very name is the file of the look");
    assert_eq!((planned.id.as_str(), planned.replaces), ("midnight", true));
}
