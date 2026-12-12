//! What the list that keeps the words of `copy_name_in` for its rows (`CopyNames`) does at a frame when the disk that holds the entries of its copies does not answer: it waits for no one, and it keeps what
//! it has until the disk says something.

use super::copy_names_tests::{a_project, archive_copy, base, make_copy};
use super::*;
use crate::stuck_disk::{hold_out, place_of, until_back};

#[test]
fn a_look_that_the_disk_does_not_answer_keeps_what_was_kept_and_makes_the_words_again_when_it_does() {
    let dir = base("copy-names-stuck");
    let (app, copy) = (a_project(&dir), dir.join("fix-one"));
    let folder = copy.join("src");
    make_copy(&app, &copy);
    let names = CopyNames::new(&app);
    assert_eq!(names.name_in(&folder).as_deref(), Some("fix-one"));

    // The entries are kept in the `.git` of the project: a look at them is asked under that folder.
    let place = place_of("entries", &app.join(".git"));
    let release = hold_out(&place);
    archive_copy(&app, &copy);
    names.refresh();
    assert_eq!(names.name_in(&folder).as_deref(), Some("fix-one"), "the disk did not say: what was kept stays, and is not made again from what is not known");

    release.send(()).unwrap();
    until_back(&place);
    names.refresh();
    assert_eq!(names.name_in(&folder), None, "the disk says now that git took the entry away: the words are made again");
}

#[test]
fn a_list_that_is_made_while_the_disk_does_not_answer_is_made_at_once_and_looks_again_at_the_next_frame() {
    let dir = base("copy-names-stuck-new");
    let (app, copy) = (a_project(&dir), dir.join("fix-one"));
    make_copy(&app, &copy);

    let place = place_of("entries", &app.join(".git"));
    let release = hold_out(&place);
    let names = CopyNames::new(&app);
    assert!(names.kept.borrow().seen.is_empty(), "the disk did not say what the entries are: none are claimed");

    release.send(()).unwrap();
    until_back(&place);
    names.refresh();
    assert_eq!(names.kept.borrow().seen.len(), 1, "the entries are known at the first look that the disk answers");
    assert_eq!(names.name_in(&copy.join("src")).as_deref(), Some("fix-one"));
}
