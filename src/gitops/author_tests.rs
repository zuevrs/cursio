//! Telling git who the person is (`set_author`), in a home of the test's own: the global config that is written is the one that `Place` made, never the real one.

use super::tests::Place;
use super::*;
use std::fs;

#[test]
fn a_person_who_has_not_told_git_who_they_are_is_set_for_every_project_and_git_then_knows() {
    let Some(place) = Place::new("setauthor") else { return };
    place.identify(false);
    let repo = place.repo("fresh");
    assert_eq!(author(&repo), Err(Error::NoIdentity));

    set_author(&repo, "  Ada Lovelace ", "ada@example.com").unwrap();
    assert_eq!(author(&repo).unwrap(), "Ada Lovelace <ada@example.com>");
    assert_eq!(knows_who(&repo), Ok(()));
    // The config of the person is where it was written: another project has it as well.
    let other = place.repo("other");
    assert_eq!(author(&other).unwrap(), "Ada Lovelace <ada@example.com>");

    // A second time replaces the first.
    set_author(&repo, "Ada King", "ada.king@example.com").unwrap();
    assert_eq!(author(&other).unwrap(), "Ada King <ada.king@example.com>");
}

#[test]
fn a_name_or_an_email_that_cannot_be_a_value_is_refused_and_nothing_is_written() {
    let Some(place) = Place::new("setauthor-refused") else { return };
    place.identify(false);
    let repo = place.repo("fresh");
    for (name, email) in [("", "a@b.c"), ("Ada", ""), ("  ", "a@b.c"), ("-x", "a@b.c"), ("Ada", "-a@b.c"), ("Ada\nLovelace", "a@b.c"), ("Ada", "a@b.c\n[core]\n\tpager = evil")] {
        assert!(matches!(set_author(&repo, name, email), Err(Error::Failed { .. })), "{name:?} {email:?}");
    }
    assert_eq!(author(&repo), Err(Error::NoIdentity), "nothing was written");
    let config = fs::read_to_string(place.dir.join("home/gitconfig")).unwrap();
    assert!(!config.contains("evil") && !config.contains("[user]"), "{config}");
}
