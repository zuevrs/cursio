//! What a window on a disk image may offer (`offer::offer`): to open the Cursio that is installed, and to put this one in Applications. The facts about places (can it be written, is it the person's, is it on Cursio's own disk)
//! are the test's own answers, so that a folder that is read-only or an app of another account is a line of the test and not a change to the machine that runs it.

use super::IDENTIFIER;
use super::offer::{Places, Refusal, System, offer};
use super::standing::{look, read};
use super::standing_tests::{World, app, world};
use std::path::{Path, PathBuf};

/// The answers about places that a test gives: which folders cannot be written, which apps are another account's, which folders are on another disk.
#[derive(Default)]
pub(super) struct Stand {
    pub(super) read_only: Vec<PathBuf>,
    pub(super) not_mine: Vec<PathBuf>,
    pub(super) other_disk: Vec<PathBuf>,
}

impl Places for Stand {
    fn writable(&self, folder: &Path) -> bool {
        !self.read_only.iter().any(|path| path == folder)
    }

    fn is_mine(&self, path: &Path) -> bool {
        !self.not_mine.iter().any(|not| not == path)
    }

    fn on_own_disk(&self, folder: &Path) -> bool {
        !self.other_disk.iter().any(|other| other == folder)
    }
}

fn offered(world: &World, stand: &Stand) -> super::offer::Offer {
    offer(&look(&world.image_app, &world.folders()), &world.home, stand)
}

#[test]
fn with_nothing_installed_applications_is_the_place_and_nothing_is_replaced() {
    let world = world("offer_empty", "0.1.0-alpha.5");
    let offered = offered(&world, &Stand::default());
    assert!(offered.open.is_none());
    let plan = offered.put.expect("a place is offered");
    assert_eq!(plan.target, world.system.join("Cursio.app"));
    assert!(plan.replaces.is_none());
    assert_eq!(plan.source.version.as_deref(), Some("0.1.0-alpha.5"));
}

#[test]
fn where_applications_cannot_be_written_the_persons_own_folder_is_offered() {
    let world = world("offer_own_folder", "0.1.0-alpha.5");
    let stand = Stand { read_only: vec![world.system.clone()], ..Stand::default() };
    let plan = offered(&world, &stand).put.expect("the folder of the person is offered");
    assert_eq!(plan.target, world.mine.join("Cursio.app"));
}

#[test]
fn a_persons_own_folder_that_is_not_made_yet_is_offered_when_the_home_can_hold_it() {
    let world = world("offer_made_later", "0.1.0-alpha.5");
    std::fs::remove_dir_all(&world.mine).unwrap();
    let stand = Stand { read_only: vec![world.system.clone()], ..Stand::default() };
    let plan = offered(&world, &stand).put.expect("the folder is to be made");
    assert_eq!(plan.target, world.mine.join("Cursio.app"));
    assert!(!world.mine.exists(), "an offer makes nothing");
}

#[test]
fn where_no_folder_can_be_written_the_refusal_names_the_first_folder() {
    let world = world("offer_read_only", "0.1.0-alpha.5");
    let stand = Stand { read_only: vec![world.system.clone(), world.mine.clone()], ..Stand::default() };
    assert_eq!(offered(&world, &stand).put, Err(Refusal::ReadOnly(world.system.clone())));
}

#[test]
fn an_older_copy_is_the_place_to_replace_and_the_plan_names_it() {
    let world = world("offer_older", "0.1.0-alpha.5");
    let installed = app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let offered = offered(&world, &Stand::default());
    assert_eq!(offered.open.as_ref().map(|open| open.app.clone()), Some(installed.clone()), "the installed one can be opened instead");
    let plan = offered.put.expect("the older copy is to be replaced");
    assert_eq!(plan.target, installed);
    assert_eq!(plan.replaces, Some(read(&installed)));
}

#[test]
fn a_copy_of_the_same_version_or_a_later_one_is_never_replaced_but_can_be_opened() {
    for (name, version) in [("offer_same", "0.1.0-alpha.5"), ("offer_later", "0.1.0-alpha.8")] {
        let world = world(name, "0.1.0-alpha.5");
        let installed = app(&world.system, "Cursio.app", IDENTIFIER, Some(version));
        let offered = offered(&world, &Stand::default());
        assert_eq!(offered.put, Err(Refusal::NothingToPut), "{version}");
        assert_eq!(offered.open.map(|open| open.app), Some(installed), "{version}");
    }
}

#[test]
fn a_copy_that_belongs_to_another_account_is_not_replaced() {
    let world = world("offer_not_yours", "0.1.0-alpha.5");
    let installed = app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let stand = Stand { not_mine: vec![installed.clone()], ..Stand::default() };
    assert_eq!(offered(&world, &stand).put, Err(Refusal::NotYours(installed)));
}

#[test]
fn a_replacement_that_cannot_be_written_ends_the_offer_and_makes_no_second_copy_in_another_folder() {
    let world = world("offer_no_second", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let stand = Stand { read_only: vec![world.system.clone()], ..Stand::default() };
    assert_eq!(offered(&world, &stand).put, Err(Refusal::ReadOnly(world.system.clone())));
}

#[test]
fn an_app_of_another_maker_under_the_name_is_left_alone_and_the_next_folder_is_used() {
    let world = world("offer_taken", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", "com.example.other", Some("1.0"));
    let plan = offered(&world, &Stand::default()).put.expect("the next folder is free");
    assert_eq!(plan.target, world.mine.join("Cursio.app"));
    assert!(plan.replaces.is_none());
    assert_eq!(read(&world.system.join("Cursio.app")).identifier.as_deref(), Some("com.example.other"), "what is not ours is not touched");
}

#[cfg(unix)]
#[test]
fn a_link_with_the_name_is_taken_like_an_app_of_another_maker() {
    let world = world("offer_link", "0.1.0-alpha.5");
    std::os::unix::fs::symlink("/nowhere", world.system.join("Cursio.app")).unwrap();
    let plan = offered(&world, &Stand::default()).put.expect("the next folder is free");
    assert_eq!(plan.target, world.mine.join("Cursio.app"));
}

#[test]
fn where_every_folder_has_something_else_under_the_name_the_refusal_names_the_first() {
    let world = world("offer_all_taken", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", "com.example.other", Some("1.0"));
    std::fs::write(world.mine.join("Cursio.app"), b"a plain file").unwrap();
    assert_eq!(offered(&world, &Stand::default()).put, Err(Refusal::Taken(world.system.join("Cursio.app"))));
}

#[test]
fn a_folder_on_another_disk_is_refused_and_the_next_is_used() {
    let world = world("offer_other_disk", "0.1.0-alpha.5");
    let stand = Stand { other_disk: vec![world.system.clone()], ..Stand::default() };
    assert_eq!(offered(&world, &stand).put.expect("the folder of the person").target, world.mine.join("Cursio.app"));
    let stand = Stand { other_disk: vec![world.system.clone(), world.mine.clone()], ..Stand::default() };
    assert_eq!(offered(&world, &stand).put, Err(Refusal::OtherDisk(world.system.clone())));
}

#[test]
fn a_version_that_cannot_be_put_in_order_is_not_called_older() {
    let world = world("offer_unclear", "0.1.0-alpha.5");
    let installed = app(&world.system, "Cursio.app", IDENTIFIER, Some("nightly"));
    let offered = offered(&world, &Stand::default());
    assert_eq!(offered.put, Err(Refusal::Unclear(installed.clone())));
    assert_eq!(offered.open.map(|open| open.app), Some(installed), "it can still be opened");
}

#[test]
fn a_running_app_that_says_no_version_has_nothing_to_copy() {
    let world = world("offer_no_source", "0.1.0-alpha.5");
    app(&world.base.join("Volumes").join("Cursio"), "Cursio.app", IDENTIFIER, None);
    assert_eq!(offered(&world, &Stand::default()).put, Err(Refusal::NoSource));
}

#[test]
fn a_later_copy_in_one_folder_means_nothing_is_put_over_an_older_one_in_the_other_and_the_later_one_is_opened() {
    // Mended to the new fact: the offer used to replace the older copy even where a later one stood in the other folder, which left the person with two stale ones and a newer one.
    let world = world("offer_both", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.3"));
    let late = app(&world.mine, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.9"));
    let offered = offered(&world, &Stand::default());
    assert_eq!(offered.open.map(|open| open.app), Some(late));
    assert_eq!(offered.put, Err(Refusal::NothingToPut));
}

#[test]
fn a_copy_under_another_name_that_is_as_late_is_enough_and_nothing_is_put_beside_it() {
    let world = world("offer_other_name", "0.1.0-alpha.5");
    let other = app(&world.mine, "Cursio 2.app", IDENTIFIER, Some("0.1.0-alpha.5"));
    let offered = offered(&world, &Stand::default());
    assert_eq!(offered.put, Err(Refusal::NothingToPut));
    assert_eq!(offered.open.map(|open| open.app), Some(other));
}

#[test]
fn an_older_copy_in_the_persons_own_folder_is_replaced_there_and_the_free_system_folder_gets_no_second_copy() {
    let world = world("offer_older_mine", "0.1.0-alpha.5");
    let installed = app(&world.mine, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let plan = offered(&world, &Stand::default()).put.expect("the older copy is the place");
    assert_eq!(plan.target, installed);
    assert_eq!(plan.replaces, Some(read(&installed)));
    assert!(!world.system.join("Cursio.app").exists(), "an offer makes nothing");
}

#[test]
fn an_older_copy_under_another_name_is_not_the_place_and_a_free_folder_is_used() {
    let world = world("offer_older_other_name", "0.1.0-alpha.5");
    let older = app(&world.system, "Cursio Old.app", IDENTIFIER, Some("0.1.0-alpha.2"));
    let offered = offered(&world, &Stand::default());
    assert_eq!(offered.put.expect("the name is free").target, world.system.join("Cursio.app"));
    assert_eq!(offered.open.map(|open| open.app), Some(older), "it is still the one that is installed");
}

#[test]
fn the_words_of_a_refusal_name_the_place_with_the_home_as_a_tilde() {
    let world = world("offer_words", "0.1.0-alpha.5");
    let words = Refusal::ReadOnly(world.mine.clone()).words(Some(world.home.as_path()));
    assert!(words.contains("~/Applications"), "{words}");
    assert!(!words.contains(&world.home.display().to_string()), "{words}");
}

#[test]
fn the_places_of_this_computer_say_what_a_folder_is() {
    let world = world("offer_system", "0.1.0-alpha.5");
    let root = world.base.join("data");
    let places = System { root: &root };
    assert!(places.writable(&world.system));
    assert!(places.on_own_disk(&world.system), "a folder of the same scratch place is on the same disk");
    assert!(places.is_mine(&world.system));
    assert!(!places.writable(&world.system.join("not there")));
}
