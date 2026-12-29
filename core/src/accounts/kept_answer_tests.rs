//! The account that a Thread works on is read by the timers of the window from memory (`active_env_kept`): a project whose disk holds its question for seconds holds no read, the account in use is the
//! answer meanwhile, and the project's own comes in when its disk gives it. Every file is in a folder of the test's own, and no real agent's store is read.

use super::kept_belongs::stand_in::{DeadDisk, HELD_FOR};
use super::kept_belongs::ask_with;
use super::*;
use crate::testkit::scratch::fresh;
use crate::testkit::{slack_below, slack_for};
use std::time::{Duration, Instant};

/// A store of Claude Code with two accounts, `alpha` in use, and a project that has `work` of its own; the folder in it that is asked about. The folders go when the thread of the test ends.
fn stand(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = fresh(name);
    for account in ["alpha", "work"] {
        add_in(&base, Product::Claude, account, 100).unwrap();
    }
    use_profile_in(&base, Product::Claude, "alpha", 100).unwrap();
    let project = fresh(&format!("{name}-project"));
    use_for_project_in(&base, Product::Claude, &project, Some("work")).unwrap();
    let folder = project.join("src");
    (base, project, folder)
}

#[test]
fn the_folders_of_a_stand_are_gone_when_the_thread_of_the_test_ends() {
    let (base, project, _folder) = std::thread::spawn(|| stand("accounts-kept-gone")).join().unwrap();
    for folder in [base, project] {
        assert!(!folder.exists(), "{folder:?} was left in the temporary folder");
    }
}

#[test]
fn where_the_disks_are_well_the_kept_read_is_what_the_plain_read_gives() {
    let (base, _project, folder) = stand("accounts-kept-well");
    let plain = active_env_for_in(&base, Product::Claude, Some(&folder), 0);
    assert_eq!(active_env_kept(&base, Product::Claude, Some(&folder)), plain);
    assert_eq!(plain, Some(("CLAUDE_CONFIG_DIR", profile_dir_in(&base, Product::Claude, "work"))), "the folder of the project works on the project's account");
    assert_eq!(active_env_kept(&base, Product::Claude, None), active_env_for_in(&base, Product::Claude, None, 0), "no folder is the account in use");
}

#[test]
fn a_project_whose_disk_holds_its_question_holds_no_read_and_the_account_in_use_stands_until_it_answers() {
    let (base, _project, folder) = stand("accounts-kept-held");
    let in_use = Some(("CLAUDE_CONFIG_DIR", profile_dir_in(&base, Product::Claude, "alpha")));
    let project_own = Some(("CLAUDE_CONFIG_DIR", profile_dir_in(&base, Product::Claude, "work")));
    let _dead = DeadDisk::of_the_projects();
    let began = Instant::now();
    let reads: Vec<_> = (0..20).map(|_| active_env_kept(&base, Product::Claude, Some(&folder))).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "twenty reads waited {took:?} for a disk that holds its question for {HELD_FOR:?}");
    assert!(reads.iter().all(|read| *read == in_use), "the account in use stands while the project's disk has not said: {reads:?}");
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while active_env_kept(&base, Product::Claude, Some(&folder)) != project_own {
        assert!(Instant::now() < until, "the answer of the project's disk never came in");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A project whose disk is held for seconds, as a share that is gone holds a question; any other project is in no time.
fn disk_of(project: &Path, folder: &Path) -> bool {
    if project.ends_with("held-project") {
        std::thread::sleep(HELD_FOR);
    }
    folder.starts_with(project)
}

#[test]
fn a_project_that_does_not_answer_in_time_says_nothing_and_the_others_are_answered() {
    let (held, quick) = (PathBuf::from("/folders-of-a-path/held-project"), PathBuf::from("/folders-of-a-path/quick-project"));
    let wanted = vec![((held.clone(), held.join("src")), None), ((quick.clone(), quick.join("src")), None), ((quick.clone(), PathBuf::from("/folders-of-a-path/elsewhere")), None)];
    let began = Instant::now();
    let answers = ask_with(&wanted, Duration::from_millis(100), disk_of);
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "the question waited {took:?} for a project whose disk holds it for {HELD_FOR:?}");
    assert_eq!(answers, vec![None, Some(true), Some(false)], "a silent project is no answer, which keeps what was kept for it; the others say yes and no");
}
