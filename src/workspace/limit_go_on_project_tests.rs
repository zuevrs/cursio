//! The account that a Thread goes on under after its limit (`limit_go_on::account_of`) is the one that the folder it works in is on: the account of the project that holds the folder where the
//! project has one of its own (`accounts::use_for_project_in`), and the one in use everywhere else. The Thread is held back when the account it would go on under is not the one that ran into the
//! limit, so a Thread of a project must be asked about its own account, and not about the one in use, which another folder may move at any time.

use super::limit_go_on::account_of;
use crate::accounts;
use crate::sessions::Product;

#[test]
fn the_account_that_a_thread_goes_on_under_is_the_one_its_folder_works_on() {
    let place = crate::testkit::scratch::fresh("go-on-project-account");
    // The guard borrows its argument for as long as it lives; the name of a scratch folder is a few bytes.
    let leaked: &'static std::path::Path = Box::leak(place.clone().into_boxed_path());
    let _store = crate::testkit::accounts::accounts_dir_for_test(leaked);
    let now = crate::limits::now();
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&place, Product::Claude, name, now).unwrap();
    }
    accounts::use_profile_in(&place, Product::Claude, "alpha", now).unwrap();
    let (project, elsewhere) = (place.join("acme"), place.join("other"));
    let dir = |name: &str| Some(accounts::profile_dir_in(&place, Product::Claude, name));
    assert_eq!(account_of("Claude Code", Some(&project)), dir("alpha"), "before a project has an account of its own its Threads are on the one in use");
    accounts::use_for_project_in(&place, Product::Claude, &project, Some("work")).unwrap();
    assert_eq!(account_of("Claude Code", Some(&project.join("src"))), dir("work"), "a Thread in the project is on the account the project works on");
    assert_eq!(account_of("Claude Code", Some(&elsewhere)), dir("alpha"), "a Thread in another folder is on the one in use");
    assert_eq!(account_of("Claude Code", None), dir("alpha"), "so is a Thread that has no folder");
    // The rotation of another folder moves the one in use: the Thread of the project is not held back for it, since its own account did not move.
    accounts::use_profile_in(&place, Product::Claude, "spare", now).unwrap();
    assert_eq!(account_of("Claude Code", Some(&project)), dir("work"), "the project's account did not move with the one in use");
    assert_eq!(account_of("Claude Code", Some(&elsewhere)), dir("spare"), "and the other Thread follows it");
}