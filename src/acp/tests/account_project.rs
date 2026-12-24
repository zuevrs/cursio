//! One account for a project (`products.<agent>.projects` of `accounts.json`, what Settings, Agents writes): the agent that starts in a project that has an account of its own runs on
//! that account, and one that starts anywhere else on the one in use, as it did. The readers of the account all ask the store with the folder they work in; this is the one that puts the
//! account in the environment of a start (`cli::agent_command`).

use super::*;
use crate::accounts;
use crate::sessions::Product;
use serde_json::json;
use std::path::Path;

/// A time to give the store: it keeps names, and nothing here reads it back.
const NOW: i64 = 1_760_000_000;

/// A program that `accounts::product_for_command` takes for Claude (whose folder for an account is `CLAUDE_CONFIG_DIR`) and that no vendor card knows.
const PROGRAM: &str = "/opt/fake/fake_claude_acp";

#[test]
fn an_agent_that_starts_in_a_project_with_an_account_of_its_own_runs_on_it_and_one_that_starts_elsewhere_on_the_one_in_use() {
    let place = crate::testkit::scratch::fresh("account-project");
    let base = place.join("accounts");
    accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
    accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    let (project, elsewhere) = (place.join("acme"), place.join("other"));
    for folder in [project.join("src"), elsewhere.clone()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    // The store says that `acme` works on the account `work`: the folder of the project, as the person's settings name it, and the account's name.
    let file = base.join("accounts.json");
    let mut store: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    store["products"]["claude"]["projects"] = json!({ project.to_str().unwrap(): "work" });
    std::fs::write(&file, serde_json::to_string_pretty(&store).unwrap()).unwrap();

    let command = vec![PROGRAM.to_string()];
    let account_in = |folder: &Path| cli::agent_command(&cli::Start { command: &command, cwd: folder, omp_rpc: false, accounts: &base, own: &|_| false, direct: false }).account;
    let (alpha, work) = (accounts::profile_dir_in(&base, Product::Claude, "alpha"), accounts::profile_dir_in(&base, Product::Claude, "work"));
    assert_eq!(account_in(&project), Some(work.clone()), "an agent that starts in the project runs on the account the project has");
    assert_eq!(account_in(&project.join("src")), Some(work), "and so does one that starts in a folder inside it");
    assert_eq!(account_in(&elsewhere), Some(alpha), "an agent that starts anywhere else runs on the one in use, as it did");
}

/// The Thread of an agent that works in `folder`, begun on the account `began_on`, runs into a limit.
fn runs_into_the_limit(base: &Path, folder: &Path, began_on: &str) {
    limit_after_send(base, folder, began_on, || {});
}

fn limit_after_send(base: &Path, folder: &Path, began_on: &str, change: impl FnOnce()) {
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    talk.engine.watch_account(base.to_path_buf(), Product::Claude, Some(accounts::profile_dir_in(base, Product::Claude, began_on)));
    talk.engine.watches_folder(folder.to_path_buf());
    talk.up();
    talk.says(chat::Input::Say { text: "work on it".into(), files: Vec::new() });
    let id = last_id(&talk);
    change();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "rate_limit_error: 5-hour limit reached"}}));
}

#[test]
fn a_limit_that_a_project_runs_into_on_its_own_account_is_the_limit_of_that_account_and_moves_nothing_that_is_in_use() {
    let place = crate::testkit::scratch::fresh("account-project-limit");
    let base = place.join("accounts");
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let (project, elsewhere) = (place.join("acme"), place.join("other"));
    for folder in [project.join("src"), elsewhere.clone()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    accounts::use_for_project_in(&base, Product::Claude, &project, Some("work")).unwrap();
    let now = crate::limits::now();
    let exhausted = |name: &str| accounts::list_in(&base, Some(Product::Claude), now).into_iter().find(|info| info.profile == name).expect("an account").status.is_exhausted(now);
    let in_use = || accounts::active_env_in(&base, Product::Claude, now).expect("an account is in use").1;
    let alpha = accounts::profile_dir_in(&base, Product::Claude, "alpha");

    runs_into_the_limit(&base, &project.join("src"), "work");
    assert!(exhausted("work"), "the limit is the account that the project works on's");
    assert!(!exhausted("alpha"), "the one in use did not run into it");
    assert_eq!(in_use(), alpha, "and the rotation does not move it: the project stays on the account it was given");

    runs_into_the_limit(&base, &elsewhere, "alpha");
    assert!(exhausted("alpha"), "a folder that is in no project runs into the limit of the one in use, as it did");
    assert_ne!(in_use(), alpha, "and the rotation moves it, as it did");
}

#[test]
fn a_thread_that_runs_into_the_limit_of_the_account_it_began_on_after_the_one_in_use_moved_writes_that_account_off_and_moves_nothing() {
    let place = crate::testkit::scratch::fresh("account-left-limit");
    let base = place.join("accounts");
    for name in ["alpha", "beta", "gamma"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let folder = place.join("other");
    std::fs::create_dir_all(&folder).unwrap();
    let now = crate::limits::now();
    let exhausted = |name: &str| accounts::list_in(&base, Some(Product::Claude), now).into_iter().find(|info| info.profile == name).expect("an account").status.is_exhausted(now);
    let in_use = || accounts::active_env_in(&base, Product::Claude, now).expect("an account is in use").1;
    let beta = accounts::profile_dir_in(&base, Product::Claude, "beta");

    // Two Threads began on `alpha`. The first runs into its limit: `alpha` is written off and the rotation moves to `beta`.
    runs_into_the_limit(&base, &folder, "alpha");
    assert!(exhausted("alpha"));
    assert_eq!(in_use(), beta);
    // The second runs into the same limit afterwards, still on `alpha`: the limit is `alpha`'s. `beta` did not run into it, so it is not written off and the account in use does not move on to `gamma`.
    runs_into_the_limit(&base, &folder, "alpha");
    assert!(!exhausted("beta") && !exhausted("gamma"), "the account that did not run into the limit is not written off");
    assert_eq!(in_use(), beta, "and the account in use stays where the first limit moved it");
}
#[test]
fn a_thread_whose_project_is_given_another_account_asks_for_the_agent_to_begin_again_on_it_and_the_account_in_use_does_not_move_it() {
    let place = crate::testkit::scratch::fresh("account-project-moved");
    let base = place.join("accounts");
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    let (project, elsewhere) = (place.join("acme"), place.join("other"));
    for folder in [project.join("src"), elsewhere.clone()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    // A Thread of Claude that works in `folder`, begun on the account `on`: the engine looks at the store with the folder it works in (`watches_folder`).
    let thread_in = |folder: &Path, on: &str| {
        let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
        talk.engine.watch_account(base.clone(), Product::Claude, Some(accounts::profile_dir_in(&base, Product::Claude, on)));
        talk.engine.watches_folder(folder.to_path_buf());
        talk.up();
        talk
    };
    let go_on = |talk: &mut Talk| talk.says(chat::Input::Say { text: "go on".into(), files: Vec::new() });
    let (mut in_project, mut in_other) = (thread_in(&project.join("src"), "alpha"), thread_in(&elsewhere, "alpha"));

    // The person gives the project the account `work` while both Threads are up: the one in the project is begun again on it, the other is on the one in use, which did not move.
    accounts::use_for_project_in(&base, Product::Claude, &project, Some("work")).unwrap();
    go_on(&mut in_project);
    go_on(&mut in_other);
    assert_eq!(in_project.restarts, 1, "the Thread of the project is begun again, on the account that the project was given");
    assert_eq!(in_other.restarts, 0, "a Thread in another folder is on the one in use, which did not move");

    // The account in use moves: a Thread that works on the project's own account is where it was, and one that works on the account in use is begun again.
    let (mut on_work, mut on_use) = (thread_in(&project, "work"), thread_in(&elsewhere, "alpha"));
    accounts::use_profile_in(&base, Product::Claude, "spare", NOW).unwrap();
    go_on(&mut on_work);
    go_on(&mut on_use);
    assert_eq!(on_work.restarts, 0, "the account in use is not the account of a project that has one of its own");
    assert_eq!(on_use.restarts, 1, "a Thread on the account in use follows it");
}

#[test]
fn a_limit_met_by_a_thread_that_began_on_another_account_than_its_project_has_now_is_the_limit_of_the_account_it_began_on() {
    let place = crate::testkit::scratch::fresh("account-project-late-limit");
    let base = place.join("accounts");
    for name in ["alpha", "work", "spare"] {
        accounts::add_in(&base, Product::Claude, name, NOW).unwrap();
    }
    accounts::use_profile_in(&base, Product::Claude, "alpha", NOW).unwrap();
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let project = place.join("acme");
    std::fs::create_dir_all(project.join("src")).unwrap();
    let now = crate::limits::now();
    let exhausted = |name: &str| accounts::list_in(&base, Some(Product::Claude), now).into_iter().find(|info| info.profile == name).expect("an account").status.is_exhausted(now);
    let in_use = || accounts::active_env_in(&base, Product::Claude, now).expect("an account is in use").1;
    let alpha = accounts::profile_dir_in(&base, Product::Claude, "alpha");

    // The project worked on `work`, then on `spare`, then on `work` again. A Thread that began while it was on `spare` is still on `spare`.
    for account in ["work", "spare"] {
        accounts::use_for_project_in(&base, Product::Claude, &project, Some(account)).unwrap();
    }
    // A move before Say now requires a verified restart. Move during the in-flight request to exercise a late limit.
    limit_after_send(&base, &project.join("src"), "spare", || {
        accounts::use_for_project_in(&base, Product::Claude, &project, Some("work")).unwrap();
    });
    assert!(exhausted("spare"), "the limit is the limit of the account the Thread began on");
    assert!(!exhausted("work"), "and not of the account the project has now, which did not meet it");
    assert_eq!(in_use(), alpha, "nothing is rotated either: the account in use did not meet it");

    // A Thread that began on the account the project has now meets the limit afterwards: that one is the project's, which stays on it.
    runs_into_the_limit(&base, &project.join("src"), "work");
    assert!(exhausted("work"), "the account of the project is written off for the limit that its own Thread met");
    assert_eq!(in_use(), alpha, "and the account in use is not moved for it");
}
