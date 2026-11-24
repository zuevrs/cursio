//! `branch_changes_against` and `cursio git branch-status --against BRANCH`: the files of a branch read against a branch that a person picked in place of the usual base, in
//! throwaway repositories.

use super::tests::Place;
use super::*;
use serde_json::Value;
use std::path::PathBuf;

/// The first commit is on `main`; `develop` is made from it with `d.txt`; `feature` is made from `develop` with `f.txt` and is checked out. Against `main` the branch changed
/// both files, against `develop` one.
fn three_branches(place: &Place) -> PathBuf {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    place.git(&repo, &["switch", "-q", "-c", "develop"]);
    place.write(&repo, "d.txt", "d\n");
    place.save(&repo, "On develop");
    place.git(&repo, &["switch", "-q", "-c", "feature"]);
    place.write(&repo, "f.txt", "f\n");
    place.save(&repo, "On feature");
    repo
}

fn paths(changes: &BranchChanges) -> Vec<String> {
    let mut paths: Vec<String> = changes.files.iter().map(|file| file.path.clone()).collect();
    paths.sort();
    paths
}

#[test]
fn a_branch_is_read_from_where_it_parted_from_the_branch_that_was_picked_and_the_usual_base_is_read_as_it_was() {
    let Some(place) = Place::new("against") else { return };
    let repo = three_branches(&place);
    let usual = branch_changes(&repo).unwrap();
    assert_eq!((usual.base.as_str(), paths(&usual)), ("main", vec!["d.txt".to_string(), "f.txt".to_string()]));
    let picked = branch_changes_against(&repo, "develop").unwrap();
    assert_eq!((picked.base.as_str(), paths(&picked)), ("develop", vec!["f.txt".to_string()]));
    assert_eq!(picked.merge_base, place.git(&repo, &["rev-parse", "develop"]), "the branch grew out of the tip of develop");
    let same = branch_changes_against(&repo, "main").unwrap();
    assert_eq!((same.base, same.merge_base), (usual.base, usual.merge_base), "picking the usual base by its name is reading it as it was");
}

#[test]
fn a_base_that_is_no_branch_or_could_be_read_as_an_option_is_refused_before_git_is_run_with_it() {
    let Some(place) = Place::new("against_bad") else { return };
    let repo = three_branches(&place);
    for bad in ["", "-p", "--output=x", "no-such-branch", "tab\there", "back\\slash", "quote\"d"] {
        assert!(matches!(branch_changes_against(&repo, bad), Err(Error::BadName { .. })), "{bad:?}");
    }
    assert!(!repo.join("x").exists() && !repo.join("--output=x").exists(), "nothing was written by any of this");
}

#[test]
fn the_command_line_reads_the_branch_against_the_one_it_is_given_and_refuses_what_is_no_base() {
    let Some(place) = Place::new("against_cli") else { return };
    let repo = three_branches(&place);
    let run = |words: &[&str]| -> (i32, Value) {
        let mut all = vec!["--root".to_string(), repo.display().to_string(), "--json".to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        let (code, out, _) = cli::answer(&all);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    let (code, usual) = run(&["branch-status"]);
    assert_eq!((code, usual["branch_changes"]["base"].clone()), (0, "main".into()), "{usual}");
    let (code, picked) = run(&["branch-status", "--against", "develop"]);
    assert_eq!((code, picked["branch_changes"]["base"].clone()), (0, "develop".into()), "{picked}");
    assert_eq!(picked["branch_changes"]["files"].as_array().map(Vec::len), Some(1), "{picked}");
    let (code, bad) = run(&["branch-status", "--against", "no-such-branch"]);
    assert_ne!(code, 0, "{bad}");
    assert_eq!(bad["error"]["kind"], "bad_name", "{bad}");
    let (code, _) = run(&["branch-status", "--against"]);
    assert_eq!(code, 2, "a name is what the option is for");
}

#[test]
fn the_diff_of_a_file_of_the_branch_is_read_from_where_it_parted_from_the_branch_that_was_picked_and_the_command_line_does_the_same() {
    let Some(place) = Place::new("against_diff") else { return };
    let repo = three_branches(&place);
    // `d.txt` came with `develop`: against `main` the branch has it, against `develop` it has not changed it.
    let usual = diff_in(&repo, Some("d.txt"), Scope::BranchBase, context::USUAL).unwrap();
    assert!(usual.contains("+d"), "the usual base is read as it was: {usual}");
    assert_eq!(diff_against(&repo, Some("d.txt"), "develop", context::USUAL).unwrap(), "", "since it parted from develop the branch did not change that file");
    assert!(diff_against(&repo, Some("f.txt"), "develop", context::USUAL).unwrap().contains("+f"));
    assert_eq!(diff_against(&repo, Some("d.txt"), "main", context::USUAL).unwrap(), usual, "picking the usual base by its name is reading it as it was");
    for bad in ["", "-p", "--output=x", "no-such-branch"] {
        assert!(matches!(diff_against(&repo, Some("f.txt"), bad, context::USUAL), Err(Error::BadName { .. })), "{bad:?}");
    }
    assert!(!repo.join("x").exists() && !repo.join("--output=x").exists(), "nothing was written by any of this");

    let run = |words: &[&str]| -> (i32, Value) {
        let mut all = vec!["--root".to_string(), repo.display().to_string(), "--json".to_string()];
        all.extend(words.iter().map(|word| word.to_string()));
        let (code, out, _) = cli::answer(&all);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    let (code, said) = run(&["diff", "--against", "develop", "--", "d.txt"]);
    assert_eq!((code, said["diff"].as_str()), (0, Some("")), "{said}");
    let (code, said) = run(&["diff", "--base", "--", "d.txt"]);
    assert!(code == 0 && said["diff"].as_str().is_some_and(|text| text.contains("+d")), "{said}");
    let (code, said) = run(&["diff", "--against=develop", "--context", "5000", "--", "f.txt"]);
    assert!(code == 0 && said["diff"].as_str().is_some_and(|text| text.contains("+f")), "{said}");
    let (code, bad) = run(&["diff", "--against", "no-such-branch", "--", "f.txt"]);
    assert_eq!((code != 0, bad["error"]["kind"].as_str()), (true, Some("bad_name")), "{bad}");
    let (code, bad) = run(&["diff", "--against", "develop", "--staged"]);
    assert_eq!((code, bad["error"]["kind"].as_str()), (2, Some("usage")), "{bad}");
    let (code, _) = run(&["diff", "--against"]);
    assert_eq!(code, 2, "a name is what the option is for");
}