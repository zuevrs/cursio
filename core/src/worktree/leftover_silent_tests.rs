//! A Retry for a Worktree that git made whole and then stopped on, while git cannot be asked (`halt::resume`). The Worktree that is told as the leftover is the one that was being made, so a git that
//! does not answer decides nothing about it: it is not judged gone and made again beside the one that stands, on a second branch; nothing is written to it; and once git answers the next Retry goes on
//! in it, once. Real git in folders of the test's own and a hook of a few lines of `sh` that fails (`leftover_tests`); git is made unable to read its own config for the time of the question, as a
//! half-written file does. A test that finds no git, or a git that does not stop on a hook that fails, says SKIPPED.

use super::halt::resume;
use super::leftover_tests::left_whole;
use super::own_command_tests::git_ok;
use super::*;

/// The branches of the tasks, by their short names.
fn task_branches(top: &Path) -> Vec<String> {
    git_ok(top, &["for-each-ref", "--format=%(refname:short)", "refs/heads/cursio"]).lines().map(str::to_string).collect()
}

/// Makes git unable to read the config of the repository at `main`, as a half-written file does: every question that is asked of it ends with `fatal`. The text to put back.
fn silence(main: &Path) -> String {
    let config = main.join(".git/config");
    let kept = fs::read_to_string(&config).expect("the repository has a config");
    fs::write(&config, "[core\n").expect("a config that git cannot read is written");
    kept
}

#[test]
fn a_leftover_is_not_judged_gone_or_made_again_while_git_cannot_be_asked_and_is_gone_on_in_once_it_can() {
    let Some((_scratch, project, record, planned, unmade)) = left_whole("silent-go-on") else { return };
    let left = unmade.left.expect("the Worktree that git made whole is told with the failure");
    let admin = git_dir_of(&planned.path).expect("git's folder for the Worktree");
    let kept = silence(&project.main);
    assert!(list(&project.main).is_err(), "the premise: git cannot be asked");

    // The Retry is told that git did not answer, with the Worktree as the leftover still. It decided nothing and made nothing: it is no leftover that is gone, and no Worktree is made in its place.
    let said = resume(&left, &Stop::default()).expect("a git that cannot be asked is an answer, and no absence").err().expect("nothing was gone on in");
    assert!(said.silent.as_deref().is_some_and(|words| !words.is_empty()), "git's own complaint is kept: {said:?}");
    assert_eq!(said.left.as_ref().map(|now| now.admin().to_path_buf()), Some(admin.clone()), "it is the same Worktree, still the one to go on in");
    assert!(read_marker(&admin).is_none() && !planned.path.join(".env").exists(), "nothing was written to it and nothing was carried to it");

    // Git answers again: nothing was made in the meantime, and the Retry that comes goes on in the same Worktree, once.
    fs::write(project.main.join(".git/config"), kept).expect("git can read its config again");
    let one_of_each = (vec!["cursio/fix-the-build".to_string()], 2);
    assert_eq!((task_branches(&project.main), list(&project.main).unwrap().len()), one_of_each, "no second branch and no second Worktree");
    let made = resume(&left, &Stop::default()).expect("it stands as it was left").expect("and is gone on in");
    assert_eq!(made.path, crate::os_fs::canonical(&planned.path).unwrap());
    assert_eq!(made.carried.copied, [".env"], "the files of the project were carried to it, which the making that stopped had not come to");
    assert_eq!((task_branches(&project.main), list(&project.main).unwrap().len()), one_of_each, "still one branch and one Worktree");
    assert_eq!(fs::read_to_string(&record).map_or(0, |text| text.lines().count()), 1, "the hook that failed ran once, and git was asked for nothing again");
    assert!(resume(&left, &Stop::default()).is_none(), "a Worktree that is marked is no leftover, so a press that comes again finds nothing to do");
}
