//! The merge of a pull request (`pr_merge`, what `Pr::holds` says, and `cursio git pr merge`), against a stand-in `gh` that answers by what
//! it is asked and keeps every call it gets. Nothing here runs the real `gh` or reaches GitHub: `Place::fake_gh` puts the stand-in where
//! `program()` would find one, and the folder is a throwaway repository.

use super::gh::{self};
use super::gh::Hold;
use super::tests::Place;
use super::*;
use serde_json::Value;
use std::fs;

/// A check run of the pull request, in the shape that `gh pr view --json statusCheckRollup` prints.
fn run_of(name: &str, status: &str, conclusion: &str) -> String {
    format!(
        r#"{{"__typename":"CheckRun","completedAt":"2026-10-21T08:03:00Z","conclusion":"{conclusion}","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{name}","name":"{name}","startedAt":"2026-10-21T08:00:00Z","status":"{status}","workflowName":"CI"}}"#
    )
}

fn green(name: &str) -> String {
    run_of(name, "COMPLETED", "SUCCESS")
}

/// What `gh pr view --json ...` prints for pull request `number` of the branch `cursio/fix-parser`.
fn view_of(number: u64, state: &str, draft: bool, mergeable: &str, review: &str, checks: &[String]) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"cursio/fix-parser","isDraft":{draft},"mergeable":"{mergeable}","number":{number},"reviewDecision":"{review}","state":"{state}","statusCheckRollup":[{}],"title":"Keep going after a parse error","url":"https://github.com/o/r/pull/{number}"}}"#,
        checks.join(",")
    )
}

/// A pull request that nothing holds back: open, not a draft, three checks passed, merges cleanly.
fn ready(number: u64) -> String {
    view_of(number, "OPEN", false, "MERGEABLE", "", &[green("build"), green("test"), green("clippy")])
}

/// A stand-in `gh` that answers by the verb: `pr view` prints what the file `view` has (and ends as `view-code` says, with `view-err`),
/// `pr merge` says what `merge-err` has and ends as `merge-code` says (and makes `view-after`, when there is one, what `pr view` prints
/// from then on: the pull request after it was merged), and anything else is refused. Every call is kept, as `Place::gh_args` reads
/// them. It starts from the place's own stand-in (which is what makes `program()` find it) and replaces it by a rename, as `fake_gh`
/// does (`testkit::stage`), so that no one runs a half-written file.
#[cfg(unix)]
fn verbs(place: &Place, view: &str, merge_err: &str, merge_code: i32) {
    place.fake_gh();
    let script = [
        "#!/bin/sh",
        "D=\"$(dirname \"$0\")/..\"",
        "{ for a in \"$@\"; do printf '%s\\n' \"$a\"; done; echo ---; } >> \"$D/gh-args\"",
        "case \"$1 $2\" in",
        "  \"pr view\") cat \"$D/view\"; cat \"$D/view-err\" >&2 2>/dev/null; exit \"$(cat \"$D/view-code\" 2>/dev/null || echo 0)\" ;;",
        "  \"pr merge\") cat > \"$D/merge-stdin\"; [ -f \"$D/view-after\" ] && cp \"$D/view-after\" \"$D/view\"; cat \"$D/merge-err\" >&2; exit \"$(cat \"$D/merge-code\")\" ;;",
        "esac",
        "echo \"stand-in gh: not supported: $*\" >&2",
        "exit 2",
        "",
    ]
    .join("\n");
    crate::testkit::stage::executable(&place.dir.join("bin/gh"), script);
    says(place, view, merge_err, merge_code);
}

/// The stand-in of a Windows, which has no `sh`: a `.cmd` that does for the two verbs what the script above does, in the words of `cmd`: `pr view` prints `view`, says `view-err` on its error line and ends as `view-code`
/// says (as 0 where there is no such file), and `pr merge` copies its input to `merge-stdin`, makes `view-after` the `view` where there is one, says `merge-err` and ends as `merge-code` says. Each argument is kept on a
/// line of its own and the call ends with `---`, so `Place::gh_args` reads them as it reads those of the script. `cmd` splits a parameter at `,`, `;` and `=`;
/// the program that runs the file puts quotes round each argument that has one of them (a list of fields has commas), and `%~1` takes the quotes away again. The redirection stands first on its line,
/// because `echo 12>>file` reads the `2` as the number of a stream; and the lines end with `\r\n`, because `cmd` can miss the label of a `goto` in a file whose lines end with a bare `\n`.
#[cfg(windows)]
fn verbs(place: &Place, view: &str, merge_err: &str, merge_code: i32) {
    let bin = place.dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = [
        "@echo off",
        "setlocal DisableDelayedExpansion",
        "set \"D=%~dp0..\"",
        "set \"VERB=%~1 %~2\"",
        ":keep",
        "if \"%~1\"==\"\" goto kept",
        ">>\"%D%\\gh-args\" echo %~1",
        "shift",
        "goto keep",
        ":kept",
        ">>\"%D%\\gh-args\" echo ---",
        "if \"%VERB%\"==\"pr view\" goto view",
        "if \"%VERB%\"==\"pr merge\" goto merge",
        ">&2 echo stand-in gh: not supported: %VERB%",
        "exit /b 2",
        ":view",
        "type \"%D%\\view\"",
        "if exist \"%D%\\view-err\" type \"%D%\\view-err\" 1>&2",
        "set \"CODE=0\"",
        "if exist \"%D%\\view-code\" set /p CODE=<\"%D%\\view-code\"",
        "exit /b %CODE%",
        ":merge",
        "more > \"%D%\\merge-stdin\"",
        "if exist \"%D%\\view-after\" copy /y \"%D%\\view-after\" \"%D%\\view\" >nul",
        "type \"%D%\\merge-err\" 1>&2",
        "set /p CODE=<\"%D%\\merge-code\"",
        "exit /b %CODE%",
        "",
    ]
    .join("\r\n");
    let program = bin.join("gh.cmd");
    fs::write(&program, script).unwrap();
    super::tests::set_gh(Some(Some(program)));
    says(place, view, merge_err, merge_code);
}

/// What the verbs of the stand-in say from now on; the pull request is there, and the merge after it is not yet what it says.
fn says(place: &Place, view: &str, merge_err: &str, merge_code: i32) {
    fs::write(place.dir.join("view"), view).unwrap();
    for gone in ["view-err", "view-code", "view-after"] {
        let _ = fs::remove_file(place.dir.join(gone));
    }
    fs::write(place.dir.join("merge-err"), merge_err).unwrap();
    fs::write(place.dir.join("merge-code"), merge_code.to_string()).unwrap();
}

/// The branch has no pull request: `gh` says so, as it does for a branch that was never given one.
fn no_pull_request(place: &Place) {
    fs::write(place.dir.join("view"), "").unwrap();
    fs::write(place.dir.join("view-err"), "no pull requests found for branch \"cursio/fix-parser\"").unwrap();
    fs::write(place.dir.join("view-code"), "1").unwrap();
}

/// What `pr view` prints once the merge has gone through.
fn after_the_merge(place: &Place, view: &str) {
    fs::write(place.dir.join("view-after"), view).unwrap();
}

/// The words of each call that the stand-in has had since the last `gh_forget`, one string for each call.
fn calls(place: &Place) -> Vec<String> {
    place.gh_args().into_iter().map(|call| call.join(" ")).collect()
}

fn merges(place: &Place) -> Vec<String> {
    calls(place).into_iter().filter(|call| call.starts_with("pr merge")).collect()
}

/// Runs `cursio git --root ROOT ...`: `(how it ended, out, err)`.
fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    cli::answer(&all)
}

fn json_in(root: &Path, words: &[&str]) -> (i32, Value) {
    let mut all = words.to_vec();
    all.insert(0, "--json");
    let (code, out, err) = git_in(root, &all);
    assert!(err.is_empty(), "{err}");
    (code, serde_json::from_str(&out).unwrap())
}

#[test]
fn a_pull_request_that_nothing_holds_back_is_merged_as_one_squashed_commit_and_gh_is_given_no_other_word() {
    let Some(place) = Place::new("merge_ok") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready(12), "", 0);
    assert_eq!(pr_merge(&repo, 12, None), Ok(()));
    let said = calls(&place);
    assert_eq!(said.len(), 2, "GitHub is asked again, and then told to merge, and nothing else: {said:?}");
    assert!(said[0].starts_with("pr view --json "), "{said:?}");
    assert_eq!(said[1], "pr merge 12 --squash", "one way of merging, with no other option");
    for never in ["--admin", "--delete-branch", "--auto", "--merge", "--rebase", "--force", "-d"] {
        assert!(said.iter().all(|call| !call.split(' ').any(|word| word == never)), "{never} is never given to gh: {said:?}");
    }
}

#[test]
fn when_github_refuses_the_squash_its_own_words_are_given_back_and_no_other_way_of_merging_is_tried() {
    let Some(place) = Place::new("merge_refused") else { return };
    let repo = place.repo("p");
    let protected = "X Pull request #12 is not mergeable: the base branch policy prohibits the merge.\nTo have the pull request merged after all conditions have been met, use `--auto`.\nTo use administrator privileges to immediately merge the pull request, add the `--admin` flag.";
    verbs(&place, &ready(12), protected, 1);
    let refused = pr_merge(&repo, 12, None).unwrap_err();
    assert!(matches!(refused, Error::GhFailed { code: Some(1), .. }), "{refused:?}");
    assert_eq!(refused.to_string(), "gh said: X Pull request #12 is not mergeable: the base branch policy prohibits the merge.", "its own sentence, one line");
    assert!(refused.output().unwrap().contains("--admin"), "the whole of what it said is kept, for whoever wants it");
    assert_eq!(merges(&place), ["pr merge 12 --squash"], "one try, not a second with --merge, --auto or --admin: {:?}", calls(&place));
    // Not signed in, and a network that is not there: the same, in the words that failures of `gh` have.
    says(&place, &ready(12), "To get started with GitHub CLI, please run:  gh auth login", 4);
    assert_eq!(pr_merge(&repo, 12, None), Err(Error::GhNotSignedIn));
    says(&place, &ready(12), "error connecting to api.github.com", 1);
    // Mended to the NEW fact (fix132 r5, F17): a network that `gh` cannot reach is `GhUnreachable`, in its own sentence, and `Offline` is git's.
    assert!(matches!(pr_merge(&repo, 12, None), Err(Error::GhUnreachable { why: Unreachable::Network, .. })));
    assert_eq!(merges(&place).len(), 3, "each press is one try, and none is tried again by itself: {:?}", calls(&place));
    place.no_gh();
    assert_eq!(pr_merge(&repo, 12, None), Err(Error::GhMissing));
}

#[test]
fn a_pull_request_that_something_holds_back_is_refused_before_gh_is_asked_to_merge_it() {
    let Some(place) = Place::new("merge_held") else { return };
    let repo = place.repo("p");
    let two = [green("build"), green("test")];
    let cases: Vec<(&str, String, &str)> = vec![
        ("a draft", view_of(12, "OPEN", true, "MERGEABLE", "", &two), "It is a draft."),
        ("a failing check", view_of(12, "OPEN", false, "MERGEABLE", "", &[green("build"), run_of("clippy", "COMPLETED", "FAILURE")]), "1 check is failing: clippy."),
        ("a check still running", view_of(12, "OPEN", false, "MERGEABLE", "", &[green("build"), run_of("test", "IN_PROGRESS", "")]), "1 of 2 checks are still running."),
        ("a conflict", view_of(12, "OPEN", false, "CONFLICTING", "", &two), "It conflicts with main."),
        ("changes asked for", view_of(12, "OPEN", false, "MERGEABLE", "CHANGES_REQUESTED", &two), "A reviewer asked for changes."),
        ("a review that is waited for", view_of(12, "OPEN", false, "MERGEABLE", "REVIEW_REQUIRED", &two), "It needs a review first."),
        ("a GitHub that has not worked it out", view_of(12, "OPEN", false, "UNKNOWN", "", &two), "GitHub has not worked out yet whether it merges cleanly."),
        ("a check that says what is not known", view_of(12, "OPEN", false, "MERGEABLE", "", &[green("build"), run_of("odd", "COMPLETED", "SOMETHING_NEW")]), "GitHub did not say how a check stands."),
        ("a merge that was made already", view_of(12, "MERGED", false, "UNKNOWN", "", &two), "It is merged already."),
        ("a pull request that was closed", view_of(12, "CLOSED", false, "UNKNOWN", "", &two), "It was closed without being merged."),
    ];
    for (what, view, sentence) in cases {
        place.gh_forget();
        verbs(&place, &view, "", 0);
        assert_eq!(pr_merge(&repo, 12, None), Err(Error::NotReady { why: sentence.to_string() }), "{what}");
        assert_eq!(calls(&place).len(), 1, "{what}: GitHub was asked what it says and was not asked to merge: {:?}", calls(&place));
        assert!(merges(&place).is_empty(), "{what}");
    }
    // Several at once: the first of them is the one that is said, and they are all there to be read.
    let many = view_of(12, "OPEN", true, "CONFLICTING", "CHANGES_REQUESTED", &[run_of("clippy", "COMPLETED", "FAILURE"), run_of("test", "COMPLETED", "CANCELLED"), green("build")]);
    let pr = gh::parse_pr(&many).unwrap();
    assert_eq!(
        pr.holds(),
        [Hold::Failing { count: 2, names: vec!["clippy".to_string(), "test".to_string()] }, Hold::Conflicts, Hold::ChangesRequested, Hold::Draft],
        "a check that was cancelled holds it back as one that failed does"
    );
    assert_eq!(pr.holds()[0].says("main"), "2 checks are failing: clippy, test.");
    // A long list of failures is cut after three names.
    let names: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|name| name.to_string()).collect();
    assert_eq!(Hold::Failing { count: 5, names }.says("main"), "5 checks are failing: a, b, c, and 2 more.");
    assert_eq!(Hold::Pending { running: 1, total: 1 }.says("main"), "The check is still running.");
    assert_eq!(Hold::Conflicts.says("develop"), "It conflicts with develop.");
}

#[test]
fn a_pull_request_with_no_checks_at_all_is_not_held_back_for_that_and_one_that_is_ready_has_no_holds() {
    assert_eq!(gh::parse_pr(&view_of(12, "OPEN", false, "MERGEABLE", "", &[])).unwrap().holds(), []);
    assert_eq!(gh::parse_pr(&view_of(12, "OPEN", false, "MERGEABLE", "APPROVED", &[green("build")])).unwrap().holds(), []);
    // A check that was left out does not hold it back either.
    let skipped = view_of(12, "OPEN", false, "MERGEABLE", "", &[green("build"), run_of("deploy", "COMPLETED", "SKIPPED")]);
    assert_eq!(gh::parse_pr(&skipped).unwrap().holds(), []);
}

#[test]
fn only_the_pull_request_of_the_branch_is_merged_a_number_that_is_another_one_is_refused_and_so_is_a_branch_with_none() {
    let Some(place) = Place::new("merge_own") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready(12), "", 0);
    assert_eq!(pr_merge(&repo, 13, None), Err(Error::NotItsOwn { number: 13 }));
    assert_eq!(calls(&place).len(), 1, "GitHub was asked which pull request the branch has, and nothing was merged: {:?}", calls(&place));
    assert!(merges(&place).is_empty());
    assert_eq!(Error::NotItsOwn { number: 13 }.to_string(), "#13 is not the pull request of this branch, and only that one is merged from here");
    // The branch has none: there is nothing of its own to merge.
    place.gh_forget();
    no_pull_request(&place);
    assert_eq!(pr_merge(&repo, 12, None), Err(Error::NoSuchItem { number: 12 }));
    assert!(merges(&place).is_empty(), "{:?}", calls(&place));
}

#[test]
fn a_merge_from_the_command_line_is_not_made_without_a_yes_and_is_not_even_looked_at() {
    let Some(place) = Place::new("merge_cli_yes") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready(12), "", 0);
    let (code, out, err) = git_in(&repo, &["pr", "merge", "12"]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", "cursio git: that cannot be taken back, and was not confirmed\n"));
    assert!(calls(&place).is_empty(), "gh was not run at all: {:?}", calls(&place));
    let (code, said) = json_in(&repo, &["pr", "merge", "12"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("not_confirmed")));
    // The number is needed, and is a number of a pull request.
    for words in [vec!["pr", "merge", "--yes"], vec!["pr", "merge", "twelve", "--yes"], vec!["pr", "merge", "1", "2", "--yes"], vec!["pr", "merge", "--wat", "12"]] {
        let (code, _, err) = git_in(&repo, &words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
    assert!(calls(&place).is_empty(), "{:?}", calls(&place));
    assert!(cli::answer(&["--help".to_string()]).1.contains("pr merge NUMBER --yes"));
}

#[test]
fn a_merge_from_the_command_line_says_what_github_says_after_it_and_refuses_what_pr_merge_refuses() {
    let Some(place) = Place::new("merge_cli_go") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready(12), "", 0);
    // The stand-in says open before the merge and merged after it: the second `pr view` is what the card reads again.
    after_the_merge(&place, &view_of(12, "MERGED", false, "UNKNOWN", "", &[green("build")]));
    let (code, out, err) = git_in(&repo, &["pr", "merge", "12", "--yes"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(out, "merged #12 into main as one commit (squash)\n");
    assert_eq!(calls(&place).iter().filter(|call| call.starts_with("pr view")).count(), 2, "asked, then asked again after: {:?}", calls(&place));
    assert_eq!(merges(&place), ["pr merge 12 --squash"]);
    // A merge that went through where the read after it says it is still open (a merge queue) is told as it is.
    says(&place, &ready(12), "", 0);
    let (code, out, _) = git_in(&repo, &["pr", "merge", "12", "--yes"]);
    assert_eq!(code, 0);
    assert!(out.contains("asked GitHub to merge #12") && out.contains("does not say merged yet"), "{out}");
    // The data for a program: the number, and what GitHub says of it now.
    after_the_merge(&place, &view_of(12, "MERGED", false, "UNKNOWN", "", &[green("build")]));
    let (code, said) = json_in(&repo, &["pr", "merge", "12", "--yes"]);
    assert_eq!((code, said["ok"].clone(), said["merged"]["number"].clone(), said["merged"]["pr"]["state"].clone()), (0, Value::Bool(true), 12.into(), "merged".into()));
    // Not the branch's own, and not ready: refused, with the exit status of a failure and nothing merged.
    place.gh_forget();
    says(&place, &ready(12), "", 0);
    let (code, said) = json_in(&repo, &["pr", "merge", "13", "--yes"]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("not_its_own")));
    says(&place, &view_of(12, "OPEN", false, "MERGEABLE", "", &[run_of("clippy", "COMPLETED", "FAILURE")]), "", 0);
    let (code, _, err) = git_in(&repo, &["pr", "merge", "12", "--yes"]);
    assert_eq!((code, err.as_str()), (1, "cursio git: it is not ready to merge: 1 check is failing: clippy.\n"));
    assert!(merges(&place).is_empty(), "{:?}", calls(&place));
}

#[test]
fn a_test_that_names_no_gh_is_never_given_the_real_one_to_merge_with() {
    // This test's thread names no stand-in, so `program()` would look down the path of whoever runs the tests and find their `gh`. A merge is
    // refused as if there were none: on a Mac that is signed in, any other answer would be the real `gh` run, and a real pull request merged.
    assert!(super::tests::gh().is_none(), "no gh is named here");
    assert_eq!(pr_merge(&std::env::temp_dir(), 12, None), Err(Error::GhMissing));
}

/// b497, fix161 t8: the stand-in `gh` of a test is named for ITS thread, so a thread that the test did not name one for (a background thread of
/// the window, started by the code under test) used to look down the path of whoever runs the tests and run their real `gh`. The folder here
/// stands for the place where the machine's own `gh` is (the places of a thread, which a test may name): a `gh` in it that would write a
/// marker when it is run is found, and is refused, on a thread that the test started and on the test's own. A call is refused before anything
/// is started, which the marker not being there says.
#[test]
fn a_thread_that_names_no_gh_is_refused_the_gh_that_the_machine_has_and_none_is_run() {
    let folder = crate::testkit::scratch::fresh("gh-refused-in-a-test");
    let marker = folder.join("it-was-run");
    #[cfg(unix)]
    crate::testkit::stage::executable(&folder.join("gh"), format!("#!/bin/sh\ntouch '{}'\nexit 0\n", marker.display()));
    // A Windows finds a program by the endings of `PATHEXT` (`os_exec::program_names`), so the `gh` of the machine in this folder is a `.cmd` that writes the marker as the script does.
    #[cfg(windows)]
    fs::write(folder.join("gh.cmd"), format!("@echo off\r\n>\"{}\" echo run\r\nexit /b 0\r\n", marker.display())).unwrap();
    let root = folder.join("project");
    fs::create_dir_all(&root).unwrap();
    let places = vec![folder.display().to_string()];
    let ask = |root: std::path::PathBuf, places: Vec<String>| {
        // What the thread of a test says of where the tools of the machine are, and nothing of which `gh` to run.
        super::tests::set_places(Some(places));
        assert!(super::tests::gh().is_none(), "no gh is named on this thread");
        let (program, ran) = (gh::program(), gh::gh(&root, &["--version"], None, Duration::from_secs(5)).map(|ran| ran.code));
        super::tests::set_places(None);
        (program, ran)
    };
    let (own_program, own_ran) = ask(root.clone(), places.clone());
    let (other_program, other_ran) = std::thread::spawn(move || ask(root, places)).join().expect("the thread that names no gh did not panic");
    for (whose, program, ran) in [("the test's own thread", own_program, own_ran), ("a thread that the test started", other_program, other_ran)] {
        let Err(Error::GhFailed { code: None, output }) = program else { panic!("{whose}: the gh that the machine has was given to a thread that named none: {program:?}") };
        // The refusal says its reason in words; it used to name a numbered rule of the workshop, which a stranger cannot read (fix296 took the number out).
        assert!(output.contains("a test is never given the real gh"), "{whose}: the refusal says why: {output}");
        assert!(matches!(&ran, Err(Error::GhFailed { code: None, output }) if output.contains("a test is never given the real gh")), "{whose}: a call is refused the same way: {ran:?}");
    }
    assert!(!marker.exists(), "the gh of the machine was run by a test");
}

// ---- the commit that was looked at (b857) ------------------------------------------------------------------------------------------------

/// The commit that the stand-in says the pull request is at, and the name of one that a push made after it.
const SEEN: &str = "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d";
const PUSHED: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c";

/// What `ready` prints, with the commit that the branch is at (`headRefOid`) in it.
fn ready_at(number: u64, oid: &str) -> String {
    ready(number).replacen("\"headRefName\"", &format!("\"headRefOid\":\"{oid}\",\"headRefName\""), 1)
}

/// b857: a merge that is given the commit the person was shown asks GitHub to match that commit (`--match-head-commit`), with the whole of
/// its name even where only the start was given; one that is given none is the merge it always was.
#[test]
fn a_merge_that_is_given_the_commit_that_was_looked_at_asks_github_for_that_commit_and_no_other() {
    let Some(place) = Place::new("merge_head_ok") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready_at(12, SEEN), "", 0);
    assert_eq!(pr_merge(&repo, 12, Some(SEEN)), Ok(()));
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
    assert!(calls(&place)[0].contains("headRefOid"), "the commit is asked for with the rest: {:?}", calls(&place));
    // The start of a commit's name is enough to know it by, in any case, and GitHub is given the whole of it.
    place.gh_forget();
    assert_eq!(pr_merge(&repo, 12, Some(&SEEN[..9].to_uppercase())), Ok(()));
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
    // None says what it always did: whatever commit the pull request is at, and not a word more.
    place.gh_forget();
    assert_eq!(pr_merge(&repo, 12, None), Ok(()));
    assert_eq!(merges(&place), ["pr merge 12 --squash"], "{:?}", calls(&place));
}

#[test]
fn a_pull_request_that_has_a_newer_commit_than_the_one_looked_at_is_refused_and_gh_is_never_told_to_merge_it() {
    let Some(place) = Place::new("merge_head_moved") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready_at(12, PUSHED), "", 0);
    let refused = pr_merge(&repo, 12, Some(SEEN)).unwrap_err();
    assert_eq!(refused, Error::HeadMoved);
    assert_eq!(refused.to_string(), "A new commit landed after you looked. Look again, then merge.");
    assert!(merges(&place).is_empty(), "nothing is merged under what was looked at: {:?}", calls(&place));
    // The newer commit's checks may not have passed: the person is told what they need first, that the pull request moved.
    says(&place, &view_of(12, "OPEN", false, "MERGEABLE", "", &[run_of("build", "IN_PROGRESS", "")]).replacen("\"headRefName\"", &format!("\"headRefOid\":\"{PUSHED}\",\"headRefName\""), 1), "", 0);
    assert_eq!(pr_merge(&repo, 12, Some(SEEN)), Err(Error::HeadMoved));
    // What is no commit's name can match none, and is not handed to gh as a word of its own.
    let too_long = "a".repeat(65);
    for odd in ["", "--admin", "main", "12345", "zzzzzzz", too_long.as_str()] {
        assert_eq!(pr_merge(&repo, 12, Some(odd)), Err(Error::HeadMoved), "{odd:?}");
    }
    assert!(merges(&place).is_empty(), "{:?}", calls(&place));
}

#[test]
fn a_push_between_the_look_and_the_merge_is_refused_by_github_and_told_in_the_same_words() {
    let Some(place) = Place::new("merge_head_race") else { return };
    let repo = place.repo("p");
    // GitHub still says the commit that was looked at when it is asked, and refuses the merge a moment later: a push came between.
    verbs(&place, &ready_at(12, SEEN), "X Pull request #12 is not mergeable: Head branch was modified. Review and try the merge again.", 1);
    assert_eq!(pr_merge(&repo, 12, Some(SEEN)), Err(Error::HeadMoved));
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
    // The same words, when no commit was asked for, are what GitHub said and are given back as they were.
    let other = pr_merge(&repo, 12, None).unwrap_err();
    assert!(matches!(other, Error::GhFailed { code: Some(1), .. }), "{other:?}");
}

#[test]
fn a_reading_that_has_no_commit_in_it_is_merged_on_the_commit_the_person_was_shown_and_github_matches_it() {
    let Some(place) = Place::new("merge_head_none") else { return };
    let repo = place.repo("p");
    // A `gh` that prints no `headRefOid`: there is nothing here to compare, and GitHub is the one that matches.
    verbs(&place, &ready(12), "", 0);
    assert_eq!(pr_merge(&repo, 12, Some(SEEN)), Ok(()));
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
}

#[test]
fn what_gh_prints_of_the_commit_is_kept_in_the_pull_request_and_a_reading_without_one_is_read_as_before() {
    let pr = gh::parse_pr(&ready_at(12, SEEN)).unwrap();
    assert_eq!(pr.head_sha, SEEN);
    let none = gh::parse_pr(&ready(12)).unwrap();
    assert_eq!(none.head_sha, "");
    // A reading kept by a Cursio that did not know the field is read with none, and one with none writes no empty word.
    let written = serde_json::to_value(&none).unwrap();
    assert!(written.get("head_sha").is_none(), "{written}");
    let back: Pr = serde_json::from_value(written).unwrap();
    assert_eq!(back, none);
    assert_eq!(serde_json::to_value(&pr).unwrap()["head_sha"], SEEN);
}

#[test]
fn the_command_line_takes_the_commit_that_was_looked_at_and_refuses_what_is_not_one_before_anything_is_asked() {
    let Some(place) = Place::new("merge_cli_head") else { return };
    let repo = place.repo("p");
    verbs(&place, &ready_at(12, SEEN), "", 0);
    let (code, out, err) = git_in(&repo, &["pr", "merge", "12", "--yes", "--head", SEEN]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
    // `--head=SHA` is the same, wherever it stands on the line.
    place.gh_forget();
    let equals = format!("--head={SEEN}");
    let (code, _, err) = git_in(&repo, &["pr", "merge", &equals, "12", "--yes"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(merges(&place), [format!("pr merge 12 --squash --match-head-commit {SEEN}")], "{:?}", calls(&place));
    // A pull request that moved since: refused, in words, with the exit status of a failure and the kind a program can read.
    says(&place, &ready_at(12, PUSHED), "", 0);
    place.gh_forget();
    let (code, _, err) = git_in(&repo, &["pr", "merge", "12", "--yes", "--head", SEEN]);
    assert_eq!((code, err.as_str()), (1, "cursio git: A new commit landed after you looked. Look again, then merge.\n"));
    let (code, said) = json_in(&repo, &["pr", "merge", "12", "--yes", "--head", SEEN]);
    assert_eq!((code, said["error"]["kind"].as_str()), (1, Some("head_moved")));
    assert!(merges(&place).is_empty(), "{:?}", calls(&place));
    // What is not a commit's name is a mistake in the line (2), and gh is not run at all; so is a `--head` that has no value.
    place.gh_forget();
    for words in [vec!["pr", "merge", "12", "--yes", "--head", "main"], vec!["pr", "merge", "12", "--yes", "--head", "--admin"], vec!["pr", "merge", "12", "--yes", "--head"]] {
        let (code, _, err) = git_in(&repo, &words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
    assert!(calls(&place).is_empty(), "{:?}", calls(&place));
    assert!(cli::answer(&["--help".to_string()]).1.contains("pr merge NUMBER --yes [--head SHA]"));
}

// ---- the agent's line left out of the message (`merge_drop_agent_line`, pack_wv_set_links item 9) ---------------------------------------------

/// The pull request and, with it, the commits that `gh pr view --json commits` prints: the stand-in prints the one file for every `pr view`.
fn view_with_commits(body: &str) -> String {
    let commits = format!(r#""commits":[{{"messageBody":{body:?},"messageHeadline":"Fix the parser","oid":"{SEEN}"}}],"#);
    ready_at(12, SEEN).replacen('{', &format!("{{{commits}"), 1)
}

/// What the stand-in was given on its standard input by the last `pr merge`. The stand-in of a Windows copies it with `more`, which ends the last line, so that line end is not part of what it was given.
fn merge_input(place: &Place) -> String {
    let given = fs::read_to_string(place.dir.join("merge-stdin")).unwrap_or_default();
    if cfg!(windows) { given.trim_end_matches(['\r', '\n']).to_string() } else { given }
}

/// A merge that is asked to leave the agent's line out gives `gh` the message on its input (`--body-file -`) and asks it first what the commits are; a merge that is not asked, or that has no such line
/// to leave out, is the merge it always was, with no message of ours.
#[test]
fn a_merge_that_leaves_the_agents_line_out_gives_gh_the_message_on_its_input_and_one_with_nothing_to_leave_out_is_the_merge_it_always_was() {
    let Some(place) = Place::new("merge_agent_line") else { return };
    let repo = place.repo("p");
    let leave_out = gh::MergeAs { drop_agent_line: true };
    let always = format!("pr merge 12 --squash --match-head-commit {SEEN}");
    verbs(&place, &view_with_commits("It stopped at the first error.\n\nCo-Authored-By: Claude <noreply@anthropic.com>"), "", 0);
    // The key is off: the merge it always was, and gh is not asked what the commits are.
    assert_eq!(gh::pr_merge_with(&repo, 12, Some(SEEN), gh::MergeAs::default()), Ok(()));
    assert_eq!(merges(&place), std::slice::from_ref(&always), "{:?}", calls(&place));
    assert!(calls(&place).iter().all(|call| !call.ends_with("--json commits")), "{:?}", calls(&place));
    assert_eq!(merge_input(&place), "", "no message of ours");
    // The key is on and a commit has the line: gh is asked what the commits are and is given the message without it.
    place.gh_forget();
    assert_eq!(gh::pr_merge_with(&repo, 12, Some(SEEN), leave_out), Ok(()));
    assert_eq!(merges(&place), [format!("{always} --body-file -")], "{:?}", calls(&place));
    assert!(calls(&place).iter().any(|call| call == "pr view 12 --json commits"), "{:?}", calls(&place));
    assert_eq!(merge_input(&place), "It stopped at the first error.");
    // The key is on and no commit has the line of an agent: the merge it always was.
    place.gh_forget();
    says(&place, &view_with_commits("Co-Authored-By: Ada <ada@example.com>"), "", 0);
    assert_eq!(gh::pr_merge_with(&repo, 12, Some(SEEN), leave_out), Ok(()));
    assert_eq!(merges(&place), [always], "{:?}", calls(&place));
    assert_eq!(merge_input(&place), "", "no message of ours where there is nothing to leave out");
    // What holds a pull request back is still refused before the commits are asked for.
    place.gh_forget();
    says(&place, &view_with_commits("Co-Authored-By: Claude <noreply@anthropic.com>").replace("MERGEABLE", "CONFLICTING"), "", 0);
    assert!(matches!(gh::pr_merge_with(&repo, 12, Some(SEEN), leave_out), Err(Error::NotReady { .. })));
    assert!(merges(&place).is_empty() && calls(&place).iter().all(|call| !call.ends_with("--json commits")), "{:?}", calls(&place));
}
