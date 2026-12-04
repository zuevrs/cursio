//! One account for a project, the window's side of the warm adapter (`warm_watch.rs`): a holder is started against the account that the agent works on in the folder of its Thread, and
//! the number that says what it was started against (`stamp_of`) is what lets it go when that is no longer so. A project that is given an account of its own (or has it taken away) moves
//! the number of the holders in that project and no other, and the account in use moves those of the projects that have none of their own. Every file is in a folder of the test's own,
//! and the store of accounts is the thread's own (`accounts_dir_for_test`): nothing of whoever runs the tests is read or written.

use crate::accounts;
use crate::sessions::Product;
use crate::workspace::warm_watch::stamp_of;
use std::path::Path;

/// A time to give the store: it keeps names, and nothing here reads it back.
const NOW: i64 = 1_760_000_000;

#[test]
fn the_account_of_a_project_is_part_of_what_a_holder_was_started_against_and_the_account_in_use_moves_only_the_projects_that_have_none() {
    let place = crate::testkit::scratch::fresh("warm-account-project");
    let base = place.join("accounts");
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    let _store = crate::testkit::accounts::accounts_dir_for_test(&base);
    let (acme, other) = (place.join("acme"), place.join("other"));
    for folder in [acme.join("src"), other.clone()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let agent: Vec<String> = ["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"].iter().map(|word| word.to_string()).collect();
    let stamp = |folder: &Path| stamp_of(Product::Claude, &agent, "none", folder);
    let (acme_at_first, other_at_first) = (stamp(&acme), stamp(&other));
    assert_eq!(acme_at_first, stamp(&acme.join("src")), "before a project has an account of its own, a folder inside it is what the folder is");

    // The project is given an account of its own: a holder that was started in it before is of another number and is let go of; the other project's is not.
    accounts::use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    let acme_on_work = stamp(&acme);
    assert_ne!(acme_on_work, acme_at_first, "the project's account reaches the number of the holder");
    assert_eq!(stamp(&acme.join("src")), acme_on_work, "a folder inside the project is on the project's account too");
    assert_eq!(stamp(&other), other_at_first, "another project is on the one in use, as it was");

    // The account in use moves the project that has none, and leaves the one that works on an account of its own where it is.
    accounts::use_profile_in(&base, Product::Claude, "spare", NOW).unwrap();
    assert_eq!(stamp(&acme), acme_on_work, "the account in use does not move a project that has an account of its own");
    assert_ne!(stamp(&other), other_at_first, "and moves the project that has none");

    // The account taken away from the project: it is on the one in use again, which is what another project is on.
    accounts::use_for_project_in(&base, Product::Claude, &acme, None).unwrap();
    assert_eq!(stamp(&acme), stamp(&other), "back on the one in use");
    assert_ne!(stamp(&acme), acme_on_work, "which is another number than the project's own account made");
}
