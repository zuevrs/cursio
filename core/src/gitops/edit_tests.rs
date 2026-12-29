//! Changing the title and the description of the pull request of the branch (`pr_edit` and `cursio git pr edit`), against a stand-in `gh` that answers by what it is asked, keeps every call it gets and
//! what came to it on standard input. Nothing here runs the real `gh` or reaches GitHub: `Place::fake_gh` puts the stand-in where `program()` would find one, and the folder is a throwaway repository.

use super::gh;
use super::tests::Place;
use super::*;
use serde_json::Value;
use std::fs;

/// What `gh pr view --json ...` prints for pull request `number` of the branch `cursio/fix-parser`.
fn view_of(number: u64, state: &str, title: &str) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"cursio/fix-parser","isDraft":false,"mergeable":"MERGEABLE","number":{number},"reviewDecision":"","state":"{state}","statusCheckRollup":[],"title":"{title}","url":"https://github.com/o/r/pull/{number}"}}"#
    )
}

/// A stand-in `gh` that answers by the verb: `pr view` prints what the file `view` has, `pr edit` keeps what it was given on standard input (the file `stdin`, made only when the call names `--body-file=-`),
/// says what `edit-err` has and ends as `edit-code` says (and, when it ends well, makes `view-after` what `pr view` prints from then on), and anything else is refused. Every call is kept, as
/// `Place::gh_args` reads them.
fn verbs(place: &Place, view: &str, after: &str, edit_err: &str, edit_code: i32) {
    place.fake_gh();
    let script = [
        "#!/bin/sh",
        "D=\"$(dirname \"$0\")/..\"",
        "{ for a in \"$@\"; do printf '%s\\n' \"$a\"; done; echo ---; } >> \"$D/gh-args\"",
        "case \"$1 $2\" in",
        "  \"pr view\") cat \"$D/view\"; exit 0 ;;",
        "  \"pr edit\")",
        "    case \"$*\" in *--body-file=-*) cat > \"$D/stdin\" ;; esac",
        "    cat \"$D/edit-err\" >&2; code=\"$(cat \"$D/edit-code\")\"",
        "    [ \"$code\" = 0 ] && cp \"$D/view-after\" \"$D/view\"",
        "    exit \"$code\" ;;",
        "esac",
        "echo \"stand-in gh: not supported: $*\" >&2",
        "exit 2",
        "",
    ]
    .join("\n");
    crate::testkit::stage::executable(&place.dir.join("bin/gh"), script);
    let _ = fs::remove_file(place.dir.join("stdin"));
    fs::write(place.dir.join("view"), view).unwrap();
    fs::write(place.dir.join("view-after"), after).unwrap();
    fs::write(place.dir.join("edit-err"), edit_err).unwrap();
    fs::write(place.dir.join("edit-code"), edit_code.to_string()).unwrap();
}

/// The words of each call that the stand-in has had, one string for each call.
fn calls(place: &Place) -> Vec<String> {
    place.gh_args().into_iter().map(|call| call.join(" ")).collect()
}

fn edits(place: &Place) -> Vec<String> {
    calls(place).into_iter().filter(|call| call.starts_with("pr edit")).collect()
}

/// What the stand-in was given on standard input: none where no call named it.
fn sent(place: &Place) -> Option<String> {
    fs::read_to_string(place.dir.join("stdin")).ok()
}

/// Runs `cursio git --root ROOT ...`: `(how it ended, out, err)`.
fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    cli::answer(&all)
}

#[test]
fn a_title_and_a_description_are_changed_with_gh_pr_edit_and_the_pull_request_that_comes_back_is_what_github_says_it_is_now() {
    let Some(place) = Place::new("edit_ok") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old title"), &view_of(12, "OPEN", "New title"), "", 0);
    let now = gh::pr_edit(&repo, 12, Some("  New title  "), Some("the words\nof it\n")).expect("it was changed");
    assert_eq!((now.number, now.title.as_str(), now.state), (12, "New title", PrState::Open));
    let said = calls(&place);
    assert_eq!(said.len(), 3, "GitHub is asked, told, and asked again, and nothing else: {said:?}");
    assert!(said[0].starts_with("pr view --json "), "{said:?}");
    assert_eq!(said[1], "pr edit 12 --title=New title --body-file=-", "the title is trimmed and joined to its flag, and the description is not on the command line");
    assert!(said[2].starts_with("pr view --json "), "what it is now is read from GitHub: {said:?}");
    assert_eq!(sent(&place).as_deref(), Some("the words\nof it\n"), "the description went in whole, on standard input");
}

#[test]
fn a_part_that_is_not_named_stays_as_it_is_and_a_description_that_is_empty_takes_it_away() {
    let Some(place) = Place::new("edit_parts") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "Old"), "", 0);
    gh::pr_edit(&repo, 12, Some("Only the title"), None).expect("the title was changed");
    assert_eq!(edits(&place), ["pr edit 12 --title=Only the title"]);
    assert_eq!(sent(&place), None, "no description was sent, so none was touched");
    place.gh_forget();
    gh::pr_edit(&repo, 12, None, Some("Only the words")).expect("the description was changed");
    assert_eq!(edits(&place), ["pr edit 12 --body-file=-"]);
    assert_eq!(sent(&place).as_deref(), Some("Only the words"));
    place.gh_forget();
    gh::pr_edit(&repo, 12, None, Some("")).expect("the description was taken away");
    assert_eq!(edits(&place), ["pr edit 12 --body-file=-"]);
    assert_eq!(sent(&place).as_deref(), Some(""), "an empty description is what is sent, and it empties the one that was there");
}

#[test]
fn words_that_look_like_options_are_never_taken_for_one() {
    let Some(place) = Place::new("edit_options") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "Old"), "", 0);
    gh::pr_edit(&repo, 12, Some("--web"), Some("--body-file /etc/passwd\n--draft")).expect("it was changed");
    assert_eq!(edits(&place), ["pr edit 12 --title=--web --body-file=-"], "the title is one word with its flag and the description is not on the command line");
    assert_eq!(sent(&place).as_deref(), Some("--body-file /etc/passwd\n--draft"));
}

#[test]
fn only_the_pull_request_of_this_branch_and_only_while_it_is_open_is_changed_and_each_refusal_is_in_words_before_gh_is_told_anything() {
    let Some(place) = Place::new("edit_refused") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "New"), "", 0);
    let other = gh::pr_edit(&repo, 13, Some("New"), None);
    assert_eq!(other, Err(Error::NotChanged { why: "#13 is not the pull request of this branch.".to_string() }));
    for (state, said) in [("MERGED", "It is merged already."), ("CLOSED", "It was closed without being merged.")] {
        verbs(&place, &view_of(12, state, "Old"), &view_of(12, state, "New"), "", 0);
        assert_eq!(gh::pr_edit(&repo, 12, Some("New"), Some("words")), Err(Error::NotChanged { why: said.to_string() }), "{state}");
    }
    // A branch that has no pull request has nothing to change.
    place.fake_gh();
    place.gh_says("", "no pull requests found for branch \"cursio/fix-parser\"", 1);
    assert_eq!(gh::pr_edit(&repo, 12, Some("New"), None), Err(Error::NoSuchItem { number: 12 }));
    assert!(edits(&place).is_empty(), "none of them told GitHub to change anything: {:?}", calls(&place));
    // These are told before GitHub is asked anything at all.
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "New"), "", 0);
    place.gh_forget();
    assert_eq!(gh::pr_edit(&repo, 12, Some("   "), Some("words")), Err(Error::EmptyTitle), "a pull request needs a title, and a body does not make up for it");
    assert!(matches!(gh::pr_edit(&repo, 12, None, None), Err(Error::NotChanged { .. })));
    assert!(calls(&place).is_empty(), "GitHub was not asked: {:?}", calls(&place));
}

#[test]
fn what_gh_refuses_is_told_as_the_kind_of_trouble_it_is_and_the_pull_request_stays_as_it_was() {
    let Some(place) = Place::new("edit_trouble") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "New"), "To get started with GitHub CLI, please run:  gh auth login", 4);
    assert_eq!(gh::pr_edit(&repo, 12, Some("New"), None), Err(Error::GhNotSignedIn));
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "New"), "GraphQL: Something went wrong", 1);
    assert!(matches!(gh::pr_edit(&repo, 12, Some("New"), None), Err(Error::GhFailed { code: Some(1), .. })));
    place.no_gh();
    assert_eq!(gh::pr_edit(&repo, 12, Some("New"), None), Err(Error::GhMissing));
}

#[test]
fn the_command_line_says_which_it_is_and_what_to_change_and_asks_nothing_of_github_when_it_is_asked_wrong() {
    let Some(place) = Place::new("edit_cli") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", "Old"), &view_of(12, "OPEN", "New title"), "", 0);
    let (code, out, err) = git_in(&repo, &["pr", "edit", "12", "--title", "New title", "--body", "Some words"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "updated #12: New title\n", ""));
    assert_eq!(edits(&place), ["pr edit 12 --title=New title --body-file=-"]);
    assert_eq!(sent(&place).as_deref(), Some("Some words"));
    // A description may come from a file, and as data the answer is the pull request as it is now.
    let file = place.dir.join("words.md");
    fs::write(&file, "From a file\n").unwrap();
    place.gh_forget();
    let (code, out, _) = git_in(&repo, &["--json", "pr", "edit", "--body-file", &file.display().to_string(), "12"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, said["ok"].clone(), said["pr"]["number"].clone()), (0, true.into(), 12.into()), "{said}");
    assert_eq!(sent(&place).as_deref(), Some("From a file\n"));
    // A title that begins with a dash is a title.
    let (code, ..) = git_in(&repo, &["pr", "edit", "12", "--title=-x"]);
    assert_eq!(code, 0);
    // Each way of asking wrong is a usage error that never reaches GitHub.
    place.gh_forget();
    for words in [
        &["pr", "edit"][..],
        &["pr", "edit", "12"],
        &["pr", "edit", "--title", "T"],
        &["pr", "edit", "12", "13", "--title", "T"],
        &["pr", "edit", "twelve", "--title", "T"],
        &["pr", "edit", "12", "--body", "a", "--body-file", "b"],
        &["pr", "edit", "https://github.com/o/r/issues/12", "--title", "T"],
        &["pr", "edit", "12", "--force"],
    ] {
        let (code, _, err) = git_in(&repo, words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
    assert!(calls(&place).is_empty(), "no usage error reached GitHub: {:?}", calls(&place));
    let (code, out, _) = git_in(&repo, &["--json", "pr", "edit", "13", "--title", "T"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code != 0, said["error"]["kind"].clone()), (true, "not_changed".into()), "{said}");
}
