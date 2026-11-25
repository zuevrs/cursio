//! Taking the pull request of the branch out of draft and putting it back (`pr_ready` and `cursio git pr ready`), against a stand-in `gh` that
//! answers by what it is asked and keeps every call it gets. Nothing here runs the real `gh` or reaches GitHub: `Place::fake_gh` puts the
//! stand-in where `program()` would find one, and the folder is a throwaway repository.

use super::gh;
use super::*;
use super::tests::Place;
use serde_json::Value;
use std::fs;

/// What `gh pr view --json ...` prints for pull request `number` of the branch `cursio/fix-parser`.
fn view_of(number: u64, state: &str, draft: bool) -> String {
    format!(
        r#"{{"baseRefName":"main","headRefName":"cursio/fix-parser","isDraft":{draft},"mergeable":"MERGEABLE","number":{number},"reviewDecision":"","state":"{state}","statusCheckRollup":[],"title":"Keep going after a parse error","url":"https://github.com/o/r/pull/{number}"}}"#
    )
}

/// A stand-in `gh` that answers by the verb: `pr view` prints what the file `view` has, `pr ready` says what `ready-err` has and ends as
/// `ready-code` says (and, when it ends well, makes `view-after` what `pr view` prints from then on), and anything else is refused. Every call
/// is kept, as `Place::gh_args` reads them. It starts from the place's own stand-in (which is what makes `program()` find it) and replaces it
/// by a rename, as `fake_gh` does, so that no one runs a half-written file.
#[cfg(unix)]
fn verbs(place: &Place, view: &str, after: &str, ready_err: &str, ready_code: i32) {
    place.fake_gh();
    let script = [
        "#!/bin/sh",
        "D=\"$(dirname \"$0\")/..\"",
        "{ for a in \"$@\"; do printf '%s\\n' \"$a\"; done; echo ---; } >> \"$D/gh-args\"",
        "case \"$1 $2\" in",
        "  \"pr view\") cat \"$D/view\"; exit 0 ;;",
        "  \"pr ready\") cat \"$D/ready-err\" >&2; code=\"$(cat \"$D/ready-code\")\"; [ \"$code\" = 0 ] && cp \"$D/view-after\" \"$D/view\"; exit \"$code\" ;;",
        "esac",
        "echo \"stand-in gh: not supported: $*\" >&2",
        "exit 2",
        "",
    ]
    .join("\n");
    crate::testkit::stage::executable(&place.dir.join("bin/gh"), script);
    fs::write(place.dir.join("view"), view).unwrap();
    fs::write(place.dir.join("view-after"), after).unwrap();
    fs::write(place.dir.join("ready-err"), ready_err).unwrap();
    fs::write(place.dir.join("ready-code"), ready_code.to_string()).unwrap();
}

/// The stand-in of a Windows, which has no `sh` and whose batch files read `=` and `,` as the end of a word: a small program of the test's own that does what the script above
/// does, with the arguments as they were given.
#[cfg(windows)]
const VERBS_SOURCE: &str = r#"
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let dir = std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().to_path_buf();
    let mut kept = String::new();
    for arg in &args {
        kept.push_str(arg);
        kept.push('\n');
    }
    kept.push_str("---\n");
    std::fs::OpenOptions::new().create(true).append(true).open(dir.join("gh-args")).unwrap().write_all(kept.as_bytes()).unwrap();
    let verb = format!("{} {}", args.first().cloned().unwrap_or_default(), args.get(1).cloned().unwrap_or_default());
    match verb.as_str() {
        "pr view" => {
            let _ = std::io::stdout().write_all(&std::fs::read(dir.join("view")).unwrap_or_default());
        }
        "pr ready" => {
            let _ = std::io::stderr().write_all(&std::fs::read(dir.join("ready-err")).unwrap_or_default());
            let code: i32 = std::fs::read_to_string(dir.join("ready-code")).unwrap_or_default().trim().parse().unwrap_or(1);
            if code == 0 {
                let _ = std::fs::copy(dir.join("view-after"), dir.join("view"));
            }
            std::process::exit(code);
        }
        _ => {
            eprintln!("stand-in gh: not supported: {}", args.join(" "));
            std::process::exit(2);
        }
    }
}
"#;

/// `verbs` for a Windows: the program above in the place of the script, found by `program()` as the script is.
#[cfg(windows)]
fn verbs(place: &Place, view: &str, after: &str, ready_err: &str, ready_code: i32) {
    let path = crate::testkit::stage_windows::built(&place.dir.join("bin"), "gh.exe", "gitops-ready-gh", VERBS_SOURCE).expect("a compiler to build the stand-in gh with");
    super::tests::set_gh(Some(Some(path)));
    fs::write(place.dir.join("view"), view).unwrap();
    fs::write(place.dir.join("view-after"), after).unwrap();
    fs::write(place.dir.join("ready-err"), ready_err).unwrap();
    fs::write(place.dir.join("ready-code"), ready_code.to_string()).unwrap();
}

/// The words of each call that the stand-in has had, one string for each call.
fn calls(place: &Place) -> Vec<String> {
    place.gh_args().into_iter().map(|call| call.join(" ")).collect()
}

fn readies(place: &Place) -> Vec<String> {
    calls(place).into_iter().filter(|call| call.starts_with("pr ready")).collect()
}

/// Runs `cursio git --root ROOT ...`: `(how it ended, out, err)`.
fn git_in(root: &Path, words: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--root".to_string(), root.display().to_string()];
    all.extend(words.iter().map(|word| word.to_string()));
    cli::answer(&all)
}

#[test]
fn a_draft_is_taken_out_of_draft_with_gh_pr_ready_and_the_pull_request_that_comes_back_is_what_github_says_it_is_now() {
    let Some(place) = Place::new("ready_ok") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", false), "", 0);
    let now = gh::pr_ready(&repo, 12, false).expect("it was taken out of draft");
    assert_eq!((now.number, now.draft, now.state), (12, false, PrState::Open));
    let said = calls(&place);
    assert_eq!(said.len(), 3, "GitHub is asked, told, and asked again, and nothing else: {said:?}");
    assert!(said[0].starts_with("pr view --json "), "{said:?}");
    assert_eq!(said[1], "pr ready 12", "no other option: nobody is asked for a review and no branch moves");
    assert!(said[2].starts_with("pr view --json "), "what it is now is read from GitHub: {said:?}");
}

#[test]
fn a_pull_request_that_is_ready_goes_back_to_draft_with_the_undo_of_gh_pr_ready() {
    let Some(place) = Place::new("ready_undo") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", false), &view_of(12, "OPEN", true), "", 0);
    let now = gh::pr_ready(&repo, 12, true).expect("it was put back in draft");
    assert!(now.draft);
    assert_eq!(readies(&place), ["pr ready 12 --undo"]);
}

#[test]
fn a_pull_request_that_is_in_the_state_asked_for_is_given_back_as_it_is_and_gh_is_not_told_to_change_it() {
    let Some(place) = Place::new("ready_same") else { return };
    let repo = place.repo("p");
    // Somebody took it out of draft on the web a moment ago: the second press finds it so, and that is no error.
    verbs(&place, &view_of(12, "OPEN", false), &view_of(12, "OPEN", false), "", 0);
    let now = gh::pr_ready(&repo, 12, false).expect("it is ready already");
    assert!(!now.draft);
    assert!(readies(&place).is_empty(), "nothing is told to GitHub: {:?}", calls(&place));
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", true), "", 0);
    place.gh_forget();
    assert!(gh::pr_ready(&repo, 12, true).expect("it is a draft already").draft);
    assert!(readies(&place).is_empty(), "{:?}", calls(&place));
}

#[test]
fn only_the_pull_request_of_this_branch_and_only_while_it_is_open_is_changed_and_each_refusal_is_in_words_before_gh_is_told_anything() {
    let Some(place) = Place::new("ready_refused") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", false), "", 0);
    let other = gh::pr_ready(&repo, 13, false);
    assert_eq!(other, Err(Error::NotChanged { why: "#13 is not the pull request of this branch.".to_string() }));
    assert!(other.unwrap_err().to_string().starts_with("the pull request was not changed: "));
    for (state, said) in [("MERGED", "It is merged already."), ("CLOSED", "It was closed without being merged.")] {
        verbs(&place, &view_of(12, state, false), &view_of(12, state, false), "", 0);
        for undo in [false, true] {
            assert_eq!(gh::pr_ready(&repo, 12, undo), Err(Error::NotChanged { why: said.to_string() }), "{state}, undo {undo}");
        }
    }
    // A branch that has no pull request has nothing to change.
    place.fake_gh();
    place.gh_says("", "no pull requests found for branch \"cursio/fix-parser\"", 1);
    assert_eq!(gh::pr_ready(&repo, 12, false), Err(Error::NoSuchItem { number: 12 }));
    assert!(readies(&place).is_empty(), "none of them told GitHub to change anything: {:?}", calls(&place));
}

#[test]
fn what_gh_refuses_is_told_as_the_kind_of_trouble_it_is_and_the_pull_request_stays_as_it_was() {
    let Some(place) = Place::new("ready_trouble") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", false), "To get started with GitHub CLI, please run:  gh auth login", 4);
    assert_eq!(gh::pr_ready(&repo, 12, false), Err(Error::GhNotSignedIn));
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", false), "GraphQL: Pull request is in clean status", 1);
    assert!(matches!(gh::pr_ready(&repo, 12, false), Err(Error::GhFailed { code: Some(1), .. })));
    place.no_gh();
    assert_eq!(gh::pr_ready(&repo, 12, false), Err(Error::GhMissing));
}

#[test]
fn the_command_line_says_which_it_is_and_takes_a_number_and_nothing_else() {
    let Some(place) = Place::new("ready_cli") else { return };
    let repo = place.repo("p");
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", false), "", 0);
    let (code, out, err) = git_in(&repo, &["pr", "ready", "12"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "#12 is ready for review\n", ""));
    assert_eq!(readies(&place), ["pr ready 12"]);
    // As data, the pull request as it is now, in the shape that `pr view` has it.
    verbs(&place, &view_of(12, "OPEN", false), &view_of(12, "OPEN", true), "", 0);
    let (code, out, _) = git_in(&repo, &["--json", "pr", "ready", "--undo", "12"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, said["ok"].clone(), said["pr"]["draft"].clone(), said["pr"]["number"].clone()), (0, true.into(), true.into(), 12.into()), "{said}");
    // What GitHub says it is now is what is told, also where that is not what was asked for.
    verbs(&place, &view_of(12, "OPEN", true), &view_of(12, "OPEN", true), "", 0);
    assert_eq!(git_in(&repo, &["pr", "ready", "12"]).1, "#12 is a draft\n");
    // Each way of asking wrong is a usage error that never reaches GitHub.
    place.gh_forget();
    for words in [&["pr", "ready"][..], &["pr", "ready", "12", "13"], &["pr", "ready", "--undo"], &["pr", "ready", "twelve"], &["pr", "ready", "--force", "12"]] {
        let (code, _, err) = git_in(&repo, words);
        assert_eq!(code, 2, "{words:?}: {err}");
    }
    assert!(calls(&place).is_empty(), "no usage error reached GitHub: {:?}", calls(&place));
    let (_, said) = {
        let (code, out, _) = git_in(&repo, &["--json", "pr", "ready", "13"]);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    assert_eq!(said["error"]["kind"], "not_changed", "{said}");
}
