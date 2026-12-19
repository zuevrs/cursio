//! Where a restart looks for the session of a Thread (`carry_on::session_exists_for`): on the account that the Thread goes back on, which is the account of its folder (the project's own where the
//! project has one, else the one in use). The session of another account is not there for it, and the session of its project's account is, whichever account is in use. The accounts are stand-ins: a
//! store and folders of a scratch place of the test's own, with a session kept in each. No agent is started, no account is signed in, and the environment and the home of whoever runs the test are not read.

use super::carry_on::{disk_looked_at_in_test, session_exists_for};
use crate::accounts;
use crate::config::SavedAgent;
use crate::sessions::Product;
use std::path::Path;

const NOW: i64 = 1_790_000_000;

/// The ids of the sessions that are kept, one in the folder of each account.
const KEPT: [&str; 3] = ["of-alpha", "of-work", "of-spare"];

/// The record of a pane of Claude Code that held a session: a Thread, or the agent's own screen.
fn record(chat: bool) -> SavedAgent {
    SavedAgent { product: Some(Product::Claude), agent: "Claude Code".into(), chat, ..SavedAgent::default() }
}

/// Which of the kept sessions a restart finds for `saved`, which stood in `folder`.
fn found(saved: &SavedAgent, folder: Option<&Path>) -> [bool; 3] {
    KEPT.map(|id| session_exists_for(saved, folder, Product::Claude, id))
}

#[test]
fn a_thread_goes_back_to_the_session_of_the_account_its_folder_works_on_and_never_to_another_accounts() {
    // A machine that sets the folder of Claude Code itself is no stand for this: what the person set is read before any account.
    if crate::vendors::claude::SPEC.config_env_vars.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let place = crate::testkit::scratch::fresh("carry-on-account");
    let _home = crate::testkit::home::ThrowawayHome::new("carry-on-account-home");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&place);
    let _disk = disk_looked_at_in_test();
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&place, Product::Claude, name, NOW).unwrap();
        // A session as Claude Code files it, in the folder of the account: `projects/<folder>/<id>.jsonl`.
        let kept = accounts::profile_dir_in(&place, Product::Claude, name).join("projects").join("-app");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join(format!("of-{name}.jsonl")), "{}\n").unwrap();
    }
    accounts::use_profile_in(&place, Product::Claude, "alpha", NOW).unwrap();
    let (project, elsewhere) = (place.join("acme"), place.join("other"));
    let (project, deeper, elsewhere) = (project.as_path(), project.join("src"), elsewhere.as_path());
    for folder in [project, elsewhere] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let (thread, screen) = (record(true), record(false));

    // No project has an account of its own: every Thread is on the account in use, and only its session is there.
    assert_eq!(found(&thread, Some(project)), [true, false, false]);

    // The project is given the account `work`. Its Thread goes back to the session of that account, which was in that account's folder all along, and the session of the account in use is not one that
    // it can go back to. A Thread of another folder, and one whose folder is not known, are on the account in use.
    accounts::use_for_project_in(&place, Product::Claude, project, Some("work")).unwrap();
    assert_eq!(found(&thread, Some(deeper.as_path())), [false, true, false], "the project's account holds it");
    assert_eq!(found(&thread, Some(elsewhere)), [true, false, false], "another folder is on the one in use");
    assert_eq!(found(&thread, None), [true, false, false], "so is a pane that never said its folder");

    // The person turns to another account: the Thread of the project is where it was, and the other one follows the account in use.
    accounts::use_profile_in(&place, Product::Claude, "spare", NOW).unwrap();
    assert_eq!(found(&thread, Some(project)), [false, true, false], "the project's account did not move with the one in use");
    assert_eq!(found(&thread, Some(elsewhere)), [false, false, true], "and the other Thread follows it");
    // The agent's own screen runs in the person's shell, where no account is put: it is looked for where it always was, among the sessions of the account in use, whatever its folder.
    assert_eq!(found(&screen, Some(project)), [false, false, true], "a screen is not moved by the account of a project");

    // The project is taken off its account: it is on the one in use again, and the session of `work` is another account's now.
    accounts::use_for_project_in(&place, Product::Claude, project, None).unwrap();
    assert_eq!(found(&thread, Some(project)), [false, false, true], "back on the account in use");

    // The project is given the account again and the account is removed: the project is on the account in use, and the session that went with the account is gone. A folder that is not
    // there holds no files, which an agent's store takes for a new setup that nothing was lost from: the session must not be found for that.
    accounts::use_for_project_in(&place, Product::Claude, project, Some("work")).unwrap();
    accounts::remove_in_a_click(&place, Product::Claude, "work").unwrap();
    assert_eq!(found(&thread, Some(project)), [false, false, true], "an account that is not there holds nothing, and is no account of the project");
}
