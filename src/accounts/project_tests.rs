//! One account for a project (`products.<agent>.projects` of the store, what Settings, Agents writes): a project that has an account of its own is read on it, whatever folder inside the
//! project is asked about, and every other folder on the one in use, as it always was. A name that is renamed goes with the account, and one that is removed lets the project go back to the
//! one in use. Every file is in a folder of the test's own, and no real agent's store is read.

use super::*;
use crate::atomic_file::kit;

/// A store of Claude Code with two accounts, `alpha` in use and `work`, and the folders of two projects, `acme` and `other`.
fn stand(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = kit::folder(name);
    add_in(&base, Product::Claude, "alpha", 100).unwrap();
    add_in(&base, Product::Claude, "work", 100).unwrap();
    use_profile_in(&base, Product::Claude, "alpha", 100).unwrap();
    (base, kit::folder(&format!("{name}-acme")), kit::folder(&format!("{name}-other")))
}

/// The account that the project at `folder` was given, and not the one of a project that holds it.
fn own_account(base: &Path, folder: &Path) -> Option<String> {
    projects_in(base, Product::Claude).into_iter().find(|(project, _)| project == folder).map(|(_, account)| account)
}

/// The folder of the account that an agent that works in `folder` is pointed at.
fn account_for(base: &Path, folder: &Path) -> Option<PathBuf> {
    active_env_for_in(base, Product::Claude, Some(folder), 101).map(|(_, dir)| dir)
}

#[test]
fn a_project_with_an_account_is_read_on_it_in_every_folder_inside_it_and_any_other_folder_on_the_one_in_use() {
    let (base, acme, other) = stand("accounts-project-reads");
    let (alpha, work) = (profile_dir_in(&base, Product::Claude, "alpha"), profile_dir_in(&base, Product::Claude, "work"));
    // Before anything is said every folder is on the one in use, with or without a folder asked about.
    assert_eq!(account_for(&base, &acme), Some(alpha.clone()));
    assert_eq!(active_env_for_in(&base, Product::Claude, None, 101).map(|(_, dir)| dir), Some(alpha.clone()));
    assert_eq!(active_env_in(&base, Product::Claude, 101).map(|(_, dir)| dir), Some(alpha.clone()), "the one-in-use door is what it was");
    use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    assert_eq!(own_account(&base, &acme), Some("work".to_string()));
    for folder in [acme.clone(), acme.join("src"), acme.join("src").join("deep")] {
        assert_eq!(account_for(&base, &folder), Some(work.clone()), "{folder:?}");
    }
    assert_eq!(account_for(&base, &other), Some(alpha.clone()), "another project is on the one in use");
    assert_eq!(active_env_for_in(&base, Product::Claude, None, 101).map(|(_, dir)| dir), Some(alpha.clone()), "so is a pane in no project");
    assert_eq!(active_env_in(&base, Product::Claude, 101).map(|(_, dir)| dir), Some(alpha.clone()), "and the account in use is not moved by it");
    assert!(active_env_for_in(&base, Product::Gemini, Some(&acme), 101).is_none(), "an agent that has no account has none for a project either");
    // The choice of the one in use does not touch the project's, and the project's clears.
    use_profile_in(&base, Product::Claude, "work", 102).unwrap();
    use_profile_in(&base, Product::Claude, "alpha", 103).unwrap();
    assert_eq!(own_account(&base, &acme), Some("work".to_string()));
    use_for_project_in(&base, Product::Claude, &acme, None).unwrap();
    assert_eq!(account_for(&base, &acme), Some(alpha));
    assert_eq!(own_account(&base, &acme), None);
    assert!(projects_in(&base, Product::Claude).is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_account_that_is_renamed_keeps_its_projects_and_one_that_is_removed_lets_them_go_back_to_the_one_in_use() {
    let (base, acme, other) = stand("accounts-project-upkeep");
    use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    use_for_project_in(&base, Product::Claude, &other, Some("work")).unwrap();
    assert_eq!(projects_in(&base, Product::Claude).len(), 2);
    rename_in_a_click(&base, Product::Claude, "work", "job", 101).unwrap();
    assert_eq!(own_account(&base, &acme), Some("job".to_string()), "the project follows the account's name");
    assert_eq!(account_for(&base, &other), Some(profile_dir_in(&base, Product::Claude, "job")));
    remove_in_a_click(&base, Product::Claude, "job").unwrap();
    assert_eq!(own_account(&base, &acme), None, "an account that is gone is no project's");
    assert!(projects_in(&base, Product::Claude).is_empty());
    assert_eq!(account_for(&base, &acme), Some(profile_dir_in(&base, Product::Claude, "alpha")), "the project is back on the one in use");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_project_is_given_an_account_that_is_there_and_a_whole_path_and_nothing_else() {
    let (base, acme, _) = stand("accounts-project-refused");
    for (folder, profile, says) in [
        (acme.as_path(), "nobody", "There is no account called nobody"),
        (acme.as_path(), "../work", "is not a valid profile name"),
        (acme.as_path(), "two words", "is not a valid profile name"),
        (Path::new("acme"), "work", "whole path"),
        (Path::new(""), "work", "whole path"),
    ] {
        let why = use_for_project_in(&base, Product::Claude, folder, Some(profile)).unwrap_err();
        assert!(why.contains(says), "{folder:?} {profile:?}: {why}");
    }
    assert!(projects_in(&base, Product::Claude).is_empty(), "nothing was written");
    assert!(use_for_project_in(&base, Product::Gemini, &acme, Some("work")).is_err(), "an agent with no account has none to give");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_name_in_the_store_that_is_no_account_is_not_read_and_a_store_with_no_projects_reads_as_it_did() {
    let (base, acme, _) = stand("accounts-project-ghost");
    let file = base.join("accounts.json");
    let mut store: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    store["products"]["claude"]["projects"] = serde_json::json!({ acme.to_str().unwrap(): "ghost", "/elsewhere": "../work" });
    std::fs::write(&file, serde_json::to_string(&store).unwrap()).unwrap();
    assert_eq!(account_for(&base, &acme), Some(profile_dir_in(&base, Product::Claude, "alpha")), "a name that is no account is the one in use");
    assert_eq!(own_account(&base, &acme), None);
    let plain = kit::folder("accounts-project-plain");
    assert_eq!(active_env_for_in(&plain, Product::Claude, Some(&acme), 101), None, "no store, no account, as before");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_sessions_of_a_project_are_looked_for_in_the_home_of_its_account_and_those_of_every_other_folder_in_the_one_in_use() {
    let (base, acme, other) = stand("accounts-project-homes");
    let (alpha, work) = (profile_dir_in(&base, Product::Claude, "alpha"), profile_dir_in(&base, Product::Claude, "work"));
    // An account is where the agent keeps its sessions once it has some: a new one is empty, and the sessions are where they were.
    for dir in [&alpha, &work] {
        std::fs::create_dir_all(dir.join("projects").join("any")).unwrap();
    }
    use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    let user = kit::folder("accounts-project-homes-user");
    let homes = |folder: Option<&Path>| crate::sessions::Homes::here_for_in(&user, &base, |_| None, 101, folder).claude;
    assert_eq!(homes(Some(&acme)), work, "the sessions of the project are in its account");
    assert_eq!(homes(Some(&acme.join("src"))), work, "and those of a folder inside it");
    assert_eq!(homes(Some(&other)), alpha, "those of another folder are in the one in use");
    assert_eq!(homes(None), alpha, "and so are those of no folder");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn omp_keeps_its_things_in_the_account_of_the_project_and_in_the_one_in_use_elsewhere() {
    let base = kit::folder("accounts-project-omp");
    let (acme, other) = (kit::folder("accounts-project-omp-acme"), kit::folder("accounts-project-omp-other"));
    let (home, team) = (kit::folder("accounts-project-omp-home"), add_in(&base, Product::Omp, "team", 100).unwrap());
    let main = add_in(&base, Product::Omp, "main", 100).unwrap();
    use_profile_in(&base, Product::Omp, "main", 100).unwrap();
    use_for_project_in(&base, Product::Omp, &acme, Some("team")).unwrap();
    crate::vendors::omp::with_test_omp_env(&home, &[], Some(&base), || {
        assert_eq!(crate::vendors::omp::omp_folder_for(Some(&acme)), team.dir, "in the project that has an account of its own");
        assert_eq!(crate::vendors::omp::omp_folder_for(Some(&other)), main.dir, "in any other folder it is the one in use");
        assert_eq!(crate::vendors::omp::omp_folder(), main.dir, "and with no folder, as it was");
    });
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_limit_that_a_project_runs_into_is_noted_against_its_own_account_and_a_folder_in_no_project_has_none_to_note() {
    let (base, acme, other) = stand("accounts-project-limit");
    use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    let words = "HTTP 429: rate_limit_error";
    assert_eq!(note_limit_of_project_in(&base, Product::Claude, Some(&other), Some("alpha"), words, 101), None, "a folder in no project runs into the limit of the one in use, which is `on_rate_limit_in`'s");
    assert_eq!(note_limit_of_project_in(&base, Product::Claude, None, Some("work"), words, 101), None, "and so does an agent that is in no folder");
    assert_eq!(note_limit_of_project_in(&base, Product::Gemini, Some(&acme), Some("work"), words, 101), None, "an agent that has no accounts has none to note");
    let standing = |name: &str| list_in(&base, Some(Product::Claude), 102).into_iter().find(|info| info.profile == name).expect("an account");
    assert!(!standing("work").status.is_exhausted(102) && !standing("alpha").status.is_exhausted(102), "nothing was noted yet");
    assert_eq!(note_limit_of_project_in(&base, Product::Claude, Some(&acme.join("src")), Some("work"), words, 101), Some(("work".to_string(), None)), "a folder inside the project runs into its account's limit");
    assert!(standing("work").status.is_exhausted(102), "which is stored against that account");
    assert!(!standing("alpha").status.is_exhausted(102) && standing("alpha").active, "and the one in use is neither marked nor moved");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn another_account_is_ready_to_switch_to_for_a_thread_on_the_one_in_use_and_for_none_that_works_on_an_account_of_its_own() {
    let (base, acme, other) = stand("accounts-project-switch");
    let ready = |folder: Option<&Path>| another_ready_profile_for_in(&base, Product::Claude, folder, 101).map(|info| info.profile);
    assert_eq!(ready(Some(&acme)), Some("work".to_string()), "before a project has an account of its own every Thread is on the one in use");
    use_for_project_in(&base, Product::Claude, &acme, Some("work")).unwrap();
    assert_eq!(ready(Some(&acme.join("src"))), None, "the switch would move the one in use, which a Thread of the project is not on");
    assert_eq!(ready(Some(&other)), Some("work".to_string()), "a Thread of another project is on the one in use, and the switch moves it");
    assert_eq!(ready(None), Some("work".to_string()), "so is a Thread that is in no folder");
    assert_eq!(ready(None), another_ready_profile_in(&base, Product::Claude, 101).map(|info| info.profile), "and the answer is the one it always was");
    let _ = std::fs::remove_dir_all(&base);
}