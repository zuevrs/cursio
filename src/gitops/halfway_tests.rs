//! A branch switch that a hook of the person's stopped halfway (b381, fix153 t2): the call says so, from what the folder holds, and nothing is put back.
//!
//! The real thing is made by git 2.50 and newer, which ask a `reference-transaction` hook for the move of HEAD at the end of `checkout`, after the index and
//! the files were written: `a_hook_that_refuses_the_move_of_head_is_told_where_git_asks_for_it` runs it as it is there, with the git that runs the tests (on
//! an older git, the Mac mini's 2.39, the hook is not asked and the switch is whole, which that test pins too). Every other test makes the state that such a
//! checkout leaves with the first half of it, `git read-tree -m -u HEAD other` (the two-tree merge that `checkout` does to the index and the files), so that
//! the same cells are asked on every git.

use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// A project on `main` with the branch `other`, which has another `a.txt`, a file `new.txt` that `main` has not, and lacks `gone.txt` that `main` has;
/// `same.txt` is the same on both. HEAD is on `main`, and nothing is changed.
fn project(place: &Place, name: &str) -> PathBuf {
    let repo = place.repo(name);
    fs::write(repo.join("a.txt"), "main\n").unwrap();
    fs::write(repo.join("gone.txt"), "only main has it\n").unwrap();
    fs::write(repo.join("same.txt"), "both\n").unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "main"]);
    place.git(&repo, &["switch", "-q", "-c", "other"]);
    fs::write(repo.join("a.txt"), "other\n").unwrap();
    fs::write(repo.join("new.txt"), "only other has it\n").unwrap();
    place.git(&repo, &["rm", "-q", "gone.txt"]);
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "other"]);
    place.git(&repo, &["switch", "-q", "main"]);
    repo
}

/// What a checkout to `other` leaves when a hook stops it at the move of HEAD: the index and the files are the branch's, HEAD is where it was.
fn stopped_halfway(place: &Place, repo: &Path) {
    place.git(repo, &["read-tree", "-m", "-u", "HEAD", "other"]);
}

/// The files of the folder (not git's own) with what they hold, in one line each.
fn held(repo: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(repo)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name() != ".git")
        .map(|entry| format!("{}={}", entry.file_name().to_string_lossy(), fs::read_to_string(entry.path()).unwrap().trim_end()))
        .collect();
    names.sort();
    names
}

const MAIN: [&str; 3] = ["a.txt=main", "gone.txt=only main has it", "same.txt=both"];
const OTHER: [&str; 3] = ["a.txt=other", "new.txt=only other has it", "same.txt=both"];

#[test]
fn a_folder_that_holds_the_files_of_the_other_branch_under_the_old_branch_is_halfway_and_a_whole_one_is_not() {
    let Some(place) = Place::new("halfway-state") else { return };
    let repo = project(&place, "p");
    assert_eq!(halfway(&repo, "main", "other"), Ok(None), "a folder that nothing was done to is whole");
    stopped_halfway(&place, &repo);
    assert_eq!(held(&repo), OTHER, "the state that git leaves has the files of the other branch");
    assert_eq!(halfway::head_branch(&repo), Some("main".to_string()), "and HEAD on the old one");
    assert_eq!(halfway(&repo, "main", "other"), Ok(Some("other".to_string())));
    assert_eq!(halfway(&repo, "other", "main"), Ok(None), "HEAD is not on the branch it is said to have been on");
    assert_eq!(halfway(&repo, "main", "nowhere"), Ok(None), "a branch that is not there is not one that the files are of");
    assert_eq!(halfway(&repo, "main", "main"), Ok(None), "nor is the branch itself");
}

#[test]
fn a_switch_that_went_through_leaves_a_folder_that_is_not_halfway() {
    let Some(place) = Place::new("halfway-whole") else { return };
    let repo = project(&place, "p");
    switch(&repo, "other").expect("the switch goes through where no hook stops it");
    assert_eq!(held(&repo), OTHER);
    assert_eq!(halfway(&repo, "main", "other"), Ok(None), "HEAD is on the branch that was gone to");
    assert_eq!(halfway(&repo, "other", "main"), Ok(None), "and it is not a switch back that was stopped");
}

#[test]
fn what_the_person_changed_does_not_make_a_whole_folder_halfway_or_a_halfway_one_whole() {
    let Some(place) = Place::new("halfway-own") else { return };
    let repo = project(&place, "p");
    fs::write(repo.join("same.txt"), "both\nmine\n").unwrap();
    fs::write(repo.join("mine.txt"), "mine\n").unwrap();
    place.git(&repo, &["add", "mine.txt"]);
    assert_eq!(halfway(&repo, "main", "other"), Ok(None), "a change of the person's, staged or not, is not a switch that stopped");
    stopped_halfway(&place, &repo);
    assert_eq!(held(&repo).iter().filter(|line| line.starts_with("same.txt") || line.starts_with("mine.txt")).count(), 2, "their files are still there");
    assert_eq!(halfway(&repo, "main", "other"), Ok(Some("other".to_string())), "and the folder that holds the files of the other branch is still halfway");
}

#[test]
fn a_branch_that_has_the_same_files_as_the_old_one_has_nothing_to_be_halfway_in() {
    let Some(place) = Place::new("halfway-same") else { return };
    let repo = project(&place, "p");
    place.git(&repo, &["branch", "twin"]);
    assert_eq!(halfway(&repo, "main", "twin"), Ok(None));
}

#[test]
fn a_detached_head_and_a_project_with_no_commit_have_no_branch_to_be_halfway_from() {
    let Some(place) = Place::new("halfway-detached") else { return };
    let repo = project(&place, "p");
    stopped_halfway(&place, &repo);
    place.git(&repo, &["update-ref", "--no-deref", "HEAD", &place.git(&repo, &["rev-parse", "main"])]);
    assert_eq!(halfway::head_branch(&repo), None, "HEAD is on a commit");
    assert_eq!(halfway(&repo, "main", "other"), Ok(None));
    let empty = place.repo("empty");
    assert_eq!(halfway(&empty, "main", "other"), Ok(None), "a project with no commit has no files of its branch");
}

#[test]
fn a_remotes_branch_that_a_switch_would_have_made_a_branch_of_is_told_by_the_name_it_has_there() {
    let Some(place) = Place::new("halfway-remote") else { return };
    let repo = project(&place, "p");
    let tip = place.git(&repo, &["rev-parse", "other"]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/feature", &tip]);
    place.git(&repo, &["read-tree", "-m", "-u", "HEAD", "refs/remotes/origin/feature"]);
    assert_eq!(halfway(&repo, "main", "feature"), Ok(Some("origin/feature".to_string())), "git makes `feature` of `origin/feature`, and the files are its");
    assert_eq!(halfway(&repo, "main", "origin/feature"), Ok(Some("origin/feature".to_string())), "the name that was told is asked again");
    let second = place.git(&repo, &["rev-parse", "main"]);
    place.git(&repo, &["update-ref", "refs/remotes/mirror/feature", &second]);
    assert_eq!(halfway(&repo, "main", "feature"), Ok(None), "two remotes with the name: there is no telling which was meant");
    assert_eq!(halfway(&repo, "main", "origin/feature"), Ok(Some("origin/feature".to_string())), "the name with its remote is one");
}

#[test]
fn a_failed_switch_is_told_as_halfway_only_when_the_folder_is_halfway() {
    let Some(place) = Place::new("halfway-told") else { return };
    let repo = project(&place, "p");
    let error = Error::Failed { code: Some(1), output: "fatal: cannot update ref 'HEAD'".into() };
    assert_eq!(halfway::told(&repo, Some("main"), "other", error.clone()), error, "the folder is whole: the call is the error it was");
    stopped_halfway(&place, &repo);
    assert_eq!(halfway::told(&repo, Some("main"), "other", error.clone()), Error::Halfway { old: "main".into(), new: "other".into() });
    assert_eq!(halfway::told(&repo, None, "other", error.clone()), error, "no branch that it was on: nothing to say it from");
    assert_eq!(halfway::told(&repo, Some("main"), "main", error.clone()), error, "a switch to the branch it is on moved nothing");
    assert_eq!(halfway::told(&repo, Some("other"), "other", error.clone()), error);
}

#[cfg(unix)]
#[test]
fn a_hook_that_refuses_the_move_of_head_is_told_where_git_asks_for_it() {
    let Some(place) = Place::new("halfway-hook") else { return };
    let repo = project(&place, "p");
    place.hook("reference-transaction", "exit 1");
    let said = switch(&repo, "other");
    let _ = fs::remove_file(place.dir.join("hooks/reference-transaction"));
    if super::unhappy_repos_tests::git_asks_the_hook_for_head() {
        assert_eq!(said, Err(Error::Halfway { old: "main".into(), new: "other".into() }), "the hook said no after the files were written");
        assert_eq!(held(&repo), OTHER, "nothing was put back: the folder is as git left it");
        assert_eq!(halfway::head_branch(&repo), Some("main".to_string()));
        assert_eq!(halfway(&repo, "main", "other"), Ok(Some("other".to_string())));
    } else {
        assert_eq!(said, Ok(()), "this git does not ask the hook for the move of HEAD, and the switch is whole");
        assert_eq!(held(&repo), OTHER);
        assert_eq!(halfway(&repo, "main", "other"), Ok(None));
    }
}

#[test]
fn a_switch_that_git_refused_before_it_began_is_the_error_it_was_and_the_folder_is_not_halfway() {
    let Some(place) = Place::new("halfway-refused") else { return };
    let repo = project(&place, "p");
    fs::write(repo.join("a.txt"), "main\nmine\n").unwrap();
    let said = switch(&repo, "other");
    assert!(matches!(said, Err(Error::Dirty { .. })), "a change of the person's that the other branch would overwrite: {said:?}");
    assert_eq!(halfway(&repo, "main", "other"), Ok(None));
    let said = switch(&repo, "nowhere");
    assert!(matches!(said, Err(Error::Failed { .. })), "a branch that is not there: {said:?}");
    assert_eq!(held(&repo)[0], "a.txt=main\nmine", "the change of the person's is as it was");
}

#[test]
fn the_command_that_is_shown_puts_the_old_files_back_and_keeps_what_the_person_changed() {
    let Some(place) = Place::new("halfway-back") else { return };
    let repo = project(&place, "p");
    fs::write(repo.join("same.txt"), "both\nmine\n").unwrap();
    fs::write(repo.join("mine.txt"), "mine\n").unwrap();
    place.git(&repo, &["add", "mine.txt"]);
    stopped_halfway(&place, &repo);
    let command = way_back("main", "other");
    assert_eq!(command, "git read-tree -m -u other main");
    let words: Vec<&str> = command.strip_prefix("git ").unwrap().split(' ').collect();
    place.git(&repo, &words);
    assert_eq!(halfway(&repo, "main", "other"), Ok(None), "the folder is whole again");
    assert_eq!(held(&repo), ["a.txt=main", "gone.txt=only main has it", "mine.txt=mine", "same.txt=both\nmine"], "the old files are back, the new ones gone, theirs kept");
    assert_eq!(place.git(&repo, &["status", "--porcelain"]), "A  mine.txt\n M same.txt", "git says what it said before the switch: only what the person changed");
}

#[test]
fn the_command_that_is_shown_leaves_a_folder_that_nothing_was_changed_in_as_the_old_branch_has_it() {
    let Some(place) = Place::new("halfway-back-clean") else { return };
    let repo = project(&place, "p");
    stopped_halfway(&place, &repo);
    assert_eq!(held(&repo), OTHER, "the folder holds the other branch's files");
    let command = way_back("main", "other");
    let words: Vec<&str> = command.strip_prefix("git ").unwrap().split(' ').collect();
    place.git(&repo, &words);
    assert_eq!(held(&repo), MAIN, "the files of the old branch, and none of the other's");
    assert_eq!(place.git(&repo, &["status", "--porcelain"]), "", "git's own picture of the folder is the old branch's again");
}

#[cfg(unix)]
#[test]
fn the_command_that_is_shown_refuses_and_changes_nothing_where_the_persons_change_is_in_its_way() {
    let Some(place) = Place::new("halfway-back-refuses") else { return };
    let repo = project(&place, "p");
    stopped_halfway(&place, &repo);
    fs::write(repo.join("a.txt"), "other\nmine since\n").unwrap();
    let command = way_back("main", "other");
    let words: Vec<&str> = command.strip_prefix("git ").unwrap().split(' ').collect();
    let ran = place.raw(&repo, &words);
    assert!(!ran.status.success(), "the file was changed since: {}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(held(&repo)[0], "a.txt=other\nmine since", "nothing was changed");
    assert_eq!(halfway(&repo, "main", "other"), Ok(Some("other".to_string())), "the folder is still halfway, and the note that says so is still right");
}

#[test]
fn the_names_in_the_command_are_quoted_for_a_shell_and_the_words_name_both_branches() {
    assert_eq!(way_back("it's", "a$b"), "git read-tree -m -u 'a$b' 'it'\\''s'");
    assert_eq!(way_back("feature/x", "main"), "git read-tree -m -u main feature/x");
    let words = halfway_words("main", "other");
    assert_eq!(words, "The switch stopped halfway: a hook of yours refused it. Your folder holds the files of other but the branch is still main.");
    assert_eq!(Error::Halfway { old: "main".into(), new: "other".into() }.to_string(), words, "the command line says the same sentence");
    let hostile = halfway_words("a\nb", "c\u{1b}[31md");
    assert!(!hostile.contains('\n') && !hostile.contains('\u{1b}'), "a name is one line of words whatever it holds: {hostile:?}");
}

#[test]
fn the_second_kind_goes_over_the_wire_by_its_name() {
    let error = Error::Halfway { old: "main".into(), new: "other".into() };
    let json = serde_json::to_value(&error).unwrap();
    assert_eq!(json, serde_json::json!({"kind": "halfway", "old": "main", "new": "other"}));
    assert_eq!(serde_json::from_value::<Error>(json).unwrap(), error);
    assert_eq!(error.output(), None, "it has no words of git's to keep");
}

#[test]
fn the_command_line_says_whether_a_switch_is_halfway_and_how_to_put_the_files_back() {
    let Some(place) = Place::new("halfway-cli") else { return };
    let repo = project(&place, "p");
    let run = |words: &[&str]| {
        let root = repo.display().to_string();
        let mut all: Vec<String> = vec!["--root".into(), root];
        all.extend(words.iter().map(|word| word.to_string()));
        super::cli::answer(&all)
    };
    let (code, out, err) = run(&["--json", "halfway", "--old=main", "--new=other"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&out).unwrap(), serde_json::json!({"ok": true, "halfway": null}), "a whole folder says null");
    assert_eq!(run(&["halfway", "--old", "main", "--new", "other"]).1, "the folder is whole\n");
    stopped_halfway(&place, &repo);
    let (_, out, _) = run(&["--json", "halfway", "--old=main", "--new=other"]);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&out).unwrap(), serde_json::json!({"ok": true, "halfway": "other"}));
    let (_, text, _) = run(&["halfway", "--old", "main", "--new", "other"]);
    assert_eq!(text, format!("{}\nTo put the files back: git read-tree -m -u other main\n", halfway_words("main", "other")));
    assert_eq!(run(&["halfway", "--old", "main"]).0, 2, "both branches are to be named");
    assert_eq!(run(&["halfway", "--new", "other"]).0, 2);
    assert!(super::cli::answer(&["--help".to_string()]).1.contains("halfway --old BRANCH --new BRANCH"), "the help names the verb");
}
