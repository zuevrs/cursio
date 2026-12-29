//! A `git worktree add` that ran at the same moment as another one in the same repository, and read the other's folder before its files were written, is asked again (another agent mended
//! the same fault in its own worktrees: starting several isolated agents at once sometimes failed with "failed to read commondir"). Only that failure is asked again, and only so many times.

use super::*;

fn said(ok: bool, err: &str) -> Said {
    Said { ok, out: String::new(), err: err.to_string() }
}

const RACED: &str = "Preparing worktree (new branch 'task')\nfatal: failed to read .git/worktrees/task1/commondir: Undefined error: 0\n";

#[test]
fn the_failure_of_an_add_that_read_a_worktree_before_it_was_whole_is_told_from_every_other_failure() {
    for complaint in [
        "failed to read .git/worktrees/task1/commondir: Undefined error: 0",
        "failed to read '/p/.git/worktrees/task1/gitdir': Undefined error: 0",
        "Failed to read C:/p/.git/worktrees/task1/commondir",
    ] {
        assert!(raced_with_another_add(complaint), "{complaint}");
    }
    for complaint in [
        "'/p/wt' already exists",
        "a branch named 'task' already exists",
        "failed to read /p/.git/config: Permission denied",
        "invalid reference: task",
        "cannot lock ref 'refs/heads/task': File exists",
        "",
    ] {
        assert!(!raced_with_another_add(complaint), "{complaint}");
    }
}

#[test]
fn what_git_says_of_a_raced_add_is_read_through_the_complaint_the_window_uses() {
    assert!(raced_with_another_add(&said(false, RACED).complaint()));
}

#[test]
fn a_raced_add_is_asked_again_until_it_goes_through() {
    let mut asked = Vec::new();
    let result = add_again(&[Duration::ZERO; 3], |round| {
        asked.push(round);
        Ok(if round < 2 { said(false, RACED) } else { said(true, "") })
    })
    .unwrap();
    assert!(result.ok);
    assert_eq!(asked, vec![0, 1, 2], "two failures and the third ask went through");
}

#[test]
fn a_raced_add_that_never_goes_through_is_asked_four_times_and_the_last_failure_is_given_back() {
    let mut asked = 0;
    let result = add_again(&[Duration::ZERO; 3], |_| {
        asked += 1;
        Ok(said(false, RACED))
    })
    .unwrap();
    assert!(!result.ok);
    assert_eq!(asked, 4, "the first ask and one more after each pause");
    assert!(raced_with_another_add(&result.complaint()));
}

#[test]
fn a_failure_that_is_no_race_is_not_asked_again_and_neither_is_an_add_that_went_through() {
    let mut asked = 0;
    let result = add_again(&[Duration::ZERO; 3], |_| {
        asked += 1;
        Ok(said(false, "fatal: '/p/wt' already exists\n"))
    })
    .unwrap();
    assert!(!result.ok);
    assert_eq!(asked, 1);

    let mut asked = 0;
    let result = add_again(&[Duration::ZERO; 3], |_| {
        asked += 1;
        Ok(said(true, ""))
    })
    .unwrap();
    assert!(result.ok);
    assert_eq!(asked, 1);
}

#[test]
fn git_that_could_not_be_run_is_given_back_at_once_and_a_pause_is_waited_before_each_new_ask() {
    let mut asked = 0;
    let error = add_again(&[Duration::ZERO; 3], |_| {
        asked += 1;
        Err::<Said, String>("cannot run git: not found".to_string())
    })
    .err()
    .unwrap();
    assert_eq!(error, "cannot run git: not found");
    assert_eq!(asked, 1);

    let pause = Duration::from_millis(30);
    let begun = Instant::now();
    let mut asked = 0;
    add_again(&[pause, pause], |_| {
        asked += 1;
        Ok(said(false, RACED))
    })
    .unwrap();
    assert_eq!(asked, 3);
    assert!(begun.elapsed() >= pause * 2, "each new ask waits its pause: {:?}", begun.elapsed());
    assert!(RACE_PAUSES.windows(2).all(|pair| pair[0] < pair[1]), "the pauses grow");
    assert!(RACE_PAUSES.iter().sum::<Duration>() < Duration::from_secs(3), "a person making a task does not wait long for a raced add");
}
