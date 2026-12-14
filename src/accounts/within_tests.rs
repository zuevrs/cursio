//! What the thread that draws the window asks of the accounts (`active_env_within`, `project_account_within`) is read in a moment whatever a project's disk does: a project whose disk does not answer
//! holds the read for that moment and not for the disk's own time-out, counts as not holding the folder for this answer, and where every disk is well the answer is what the plain read gives.
//! Every file is in a folder of the test's own, and no real agent's store is read.

use super::*;
use crate::testkit::scratch::fresh;
use crate::testkit::{slack_below, slack_for};
use std::time::{Duration, Instant};

/// A store of Claude Code with three accounts, `alpha` in use, and two projects that each have an account of their own: `slow` on `work` and `quick` on `side`. The folders go when the thread of the test ends.
fn stand(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = fresh(name);
    for account in ["alpha", "work", "side"] {
        add_in(&base, Product::Claude, account, 100).unwrap();
    }
    use_profile_in(&base, Product::Claude, "alpha", 100).unwrap();
    let (slow, quick) = (fresh(&format!("{name}-slow")), fresh(&format!("{name}-quick")));
    use_for_project_in(&base, Product::Claude, &slow, Some("work")).unwrap();
    use_for_project_in(&base, Product::Claude, &quick, Some("side")).unwrap();
    (base, slow, quick)
}

#[test]
fn a_project_whose_disk_does_not_answer_holds_the_read_for_a_moment_and_the_other_projects_are_still_read() {
    let (base, slow, quick) = stand("accounts-within-stuck");
    let store = load_store(&base);
    let held = slow.clone();
    let looks = move |project: &Path, folder: &Path| {
        if project == held {
            std::thread::sleep(Duration::from_secs(3));
        }
        crate::projects::belongs_to(project, folder)
    };
    let began = Instant::now();
    let own = project_account_within(&base, &store, Product::Claude, &quick.join("src"), slack_for(Duration::from_millis(250)), looks.clone());
    assert!(began.elapsed() < slack_below(Duration::from_secs(1), Duration::from_secs(3)), "the read waited for the project whose disk does not answer");
    assert_eq!(own.as_deref(), Some("side"), "the project that answered is read on its own account");
    // A folder in the project that does not answer has nothing for this answer, and falls back to the one in use.
    let began = Instant::now();
    let none = project_account_within(&base, &store, Product::Claude, &slow.join("src"), slack_for(Duration::from_millis(250)), looks);
    assert!(began.elapsed() < slack_below(Duration::from_secs(1), Duration::from_secs(3)), "the read waited for the project whose disk does not answer");
    assert_eq!(none, None, "a project that has not answered is not taken to hold the folder");
}

#[test]
fn where_every_disk_answers_the_read_for_the_window_is_the_read_that_was_always_made() {
    let (base, slow, quick) = stand("accounts-within-well");
    let other = fresh("accounts-within-well-other");
    for folder in [slow.clone(), slow.join("src"), quick.clone(), quick.join("src").join("deep"), other] {
        let plain = active_env_for_in(&base, Product::Claude, Some(&folder), 101);
        let within = active_env_within(&base, Product::Claude, Some(&folder));
        assert_eq!(within, plain, "{folder:?}");
        assert!(plain.is_some());
    }
    assert_eq!(active_env_within(&base, Product::Claude, None), active_env_for_in(&base, Product::Claude, None, 101), "a pane in no project is on the one in use");
    let own = active_env_within(&base, Product::Claude, Some(&quick)).map(|(_, dir)| dir);
    assert_eq!(own, Some(profile_dir_in(&base, Product::Claude, "side")), "a project with an account of its own is read on it");
    assert!(active_env_within(&base, Product::Gemini, Some(&quick)).is_none(), "an agent that has no account has none for a project either");
}

#[test]
fn the_folders_of_a_stand_are_gone_when_the_thread_of_the_test_ends() {
    let (base, slow, quick) = std::thread::spawn(|| stand("accounts-within-gone")).join().unwrap();
    for folder in [base, slow, quick] {
        assert!(!folder.exists(), "{folder:?} was left in the temporary folder");
    }
}
