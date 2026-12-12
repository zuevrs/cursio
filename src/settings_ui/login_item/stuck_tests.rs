//! How the login item is asked of the system when the system is slow to say (`status_by`): the window that asks waits a moment, keeps what it had, and asks again at its next look.

use super::{LoginItemStatus, status_by};
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A place of this test's own, so that no other test holds the question that it asks.
fn place(name: &str) -> PathBuf {
    place_of(&format!("login-item-{name}"), Path::new("/stuck-disk-test"))
}

#[test]
fn what_the_system_says_is_what_the_row_shows() {
    let place = place("answers");
    assert_eq!(status_by(&place, || LoginItemStatus::Enabled, LoginItemStatus::NotRegistered), LoginItemStatus::Enabled);
    assert_eq!(status_by(&place, || LoginItemStatus::RequiresApproval, LoginItemStatus::Enabled), LoginItemStatus::RequiresApproval);
}

#[test]
fn a_system_that_does_not_say_leaves_the_row_as_it_was_and_is_asked_again_once_it_has_come_back() {
    let place = place("stuck");
    let release = hold_out(&place);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let shown = status_by(
        &place,
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            LoginItemStatus::Enabled
        },
        LoginItemStatus::NotRegistered,
    );
    assert_eq!(shown, LoginItemStatus::NotRegistered, "the row stays as it was while the system has not said");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "no second question is put to the system while the first is out");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(status_by(&place, || LoginItemStatus::Enabled, LoginItemStatus::NotRegistered), LoginItemStatus::Enabled, "the system is asked again once it has come back");
}
