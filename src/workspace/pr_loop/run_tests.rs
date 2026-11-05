//! What the window's side of the loop reads and says: the hashes of the logs it reads, the notes that count as asking, and what the view
//! shows (a stop over a wait, the end over a stop).

use super::super::{Tries, Waiting};
use super::*;
use crate::gitops::{Check, Checks, Mergeable};
use serde_json::json;

fn pull(items: Vec<Check>) -> Pr {
    Pr {
        number: 7,
        state: PrState::Open,
        url: "https://github.com/o/r/pull/7".to_string(),
        title: "Mend it".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".to_string(),
        base: "main".to_string(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.to_string(), state, workflow: None, url: None }
}

fn pull_json() -> Value {
    json!({ "number": 7, "url": "https://github.com/o/r/pull/7", "title": "Mend it", "head": "feature", "base": "main" })
}

#[test]
fn the_logs_of_a_report_are_hashed_by_name_and_the_ones_nobody_read_are_marked_so() {
    let value = json!({ "ci": {
        "pull": pull_json(),
        "failed": [
            { "name": "build", "log": "error: boom\n2026-10-26T00:46:07Z done" },
            { "name": "lint", "log": "", "unread": "no log was kept" },
        ],
        "more": ["extra"],
    } });
    let ci = ci_of(&value, Instant::now(), Vec::new()).unwrap();
    assert_eq!(ci.names, vec!["build".to_string(), "extra".to_string(), "lint".to_string()], "sorted, and the ones past the bound are named");
    assert_eq!(ci.logs.iter().find(|(name, _)| name == "build").map(|(_, hash)| *hash), Some(log_hash("error: boom\n2026-10-26T00:46:07Z done")));
    assert_eq!(ci.logs.iter().find(|(name, _)| name == "lint").map(|(_, hash)| *hash), Some(UNREAD));
    assert_eq!(ci.logs.iter().find(|(name, _)| name == "extra").map(|(_, hash)| *hash), Some(UNREAD));
    assert!(ci.text.starts_with("CI is failing on pull request #7"), "{}", ci.text);
}

#[test]
fn a_report_with_nothing_failed_or_no_pull_request_is_nothing_to_send() {
    let none = json!({ "ci": { "pull": pull_json(), "failed": [], "more": [] } });
    assert_eq!(ci_of(&none, Instant::now(), Vec::new()), None);
    assert_eq!(ci_of(&json!({ "ci": null }), Instant::now(), Vec::new()), None);
    assert_eq!(ci_of(&json!({}), Instant::now(), Vec::new()), None);
    assert_eq!(ci_of(&json!({ "ci": "not a report" }), Instant::now(), Vec::new()), None);
}

#[test]
fn an_approval_is_not_a_comment_to_answer_and_the_others_are() {
    let value = json!({ "comments": {
        "pull": pull_json(),
        "decision": null,
        "notes": [
            { "author": "ann", "kind": "inline", "path": "src/a.rs", "line": 12, "text": "wrong name" },
            { "author": "bob", "kind": "approved", "text": "looks good" },
            { "author": "cat", "kind": "comment", "text": "what about the docs?" },
            { "author": "dan", "kind": "changes_requested", "text": "not yet" },
        ],
    } });
    let comments = comments_of(&value, Instant::now()).unwrap();
    assert_eq!(
        comments.hashes,
        vec![
            comment_hash("ann", Some("src/a.rs"), Some(12), "wrong name"),
            comment_hash("cat", None, None, "what about the docs?"),
            comment_hash("dan", None, None, "not yet"),
        ],
        "the approval of bob asks for nothing"
    );
    let text = comments.text.unwrap();
    assert!(text.contains("wrong name") && text.contains("looks good"), "the agent reads all that was written: {text}");
    assert!(text.trim_end().ends_with("Do not push."), "the closing sentence of the hand way is what the loop replaces: {text}");
}

#[test]
fn a_report_of_reviewers_with_nothing_to_answer_has_no_words() {
    let value = json!({ "comments": { "pull": pull_json(), "decision": null, "notes": [] } });
    let comments = comments_of(&value, Instant::now()).unwrap();
    assert!(comments.hashes.is_empty() && comments.text.is_none());
    assert_eq!(comments_of(&json!({ "comments": null }), Instant::now()), None);
}

#[test]
fn approval_is_spelled_as_it_is() {
    // The loop cannot write the name of a note's kind, so it reads how the kind is spelled: this pins it to the kinds that exist.
    let value = json!({ "comments": { "pull": pull_json(), "decision": null, "notes": [
        { "author": "a", "kind": "approved", "text": "ok" },
        { "author": "b", "kind": "changes_requested", "text": "no" },
        { "author": "c", "kind": "reviewed", "text": "hm" },
        { "author": "d", "kind": "comment", "text": "so" },
        { "author": "e", "kind": "inline", "text": "x" },
    ] } });
    let report = field::<gitops::ReviewReport>(&value, "comments").unwrap();
    let spelled: Vec<String> = report.notes.iter().map(|note| format!("{:?}", note.kind)).collect();
    assert_eq!(spelled, ["Approved", "ChangesRequested", "Reviewed", "Comment", "Inline"]);
}

#[test]
fn what_was_read_of_a_run_is_not_what_is_known_of_the_next_run_of_the_same_check() {
    let value = json!({ "ci": { "pull": pull_json(), "failed": [{ "name": "build", "log": "error: boom" }], "more": [] } });
    let first = vec![("build".to_string(), Some("https://ci.example/o/r/runs/301".to_string()))];
    let ci = ci_of(&value, Instant::now(), first.clone()).unwrap();
    assert_eq!(logs_of(Some(&ci), &first), vec![("build".to_string(), log_hash("error: boom"))], "the very run that was read: its log stands");
    // The agent pushed and `build` is red again, in a NEW run: same name, another link. Its log is not the one that was read.
    let next = vec![("build".to_string(), Some("https://ci.example/o/r/runs/302".to_string()))];
    assert_eq!(logs_of(Some(&ci), &next), Vec::new(), "so it is asked for, and nothing is judged by the log of the run before");
    assert_eq!(logs_of(None, &first), Vec::new(), "nothing read, nothing known");
    // A pull request's red checks carry their links, so the two runs above are told apart by the pull request alone.
    let mut run = check("build", CheckState::Failed);
    run.url = Some("https://ci.example/o/r/runs/302".to_string());
    assert_eq!(red_runs(&pull(vec![run, check("lint", CheckState::Passed)])), next);
}

#[test]
fn the_red_checks_and_whether_the_picture_is_settled_come_from_the_states() {
    let pr = pull(vec![check("test", CheckState::Failed), check("build", CheckState::Failed), check("lint", CheckState::Passed)]);
    assert_eq!(red_runs(&pr), vec![("build".to_string(), None), ("test".to_string(), None)], "sorted, each with the link of its run");
    assert!(!settled(&pr));
    for state in [CheckState::Pending, CheckState::Cancelled, CheckState::Unknown] {
        assert!(!settled(&pull(vec![check("a", CheckState::Passed), check("b", state)])), "{state:?}");
    }
    assert!(settled(&pull(vec![check("a", CheckState::Passed), check("b", CheckState::Skipped)])));
    assert!(settled(&pull(Vec::new())), "no checks at all: nothing runs, and what the reviewers wrote is what is left to decide");
    let mut closed = pull(vec![check("a", CheckState::Passed)]);
    closed.state = PrState::Closed;
    assert!(!settled(&closed));
}

#[test]
fn a_merge_that_will_pass_by_itself_is_not_a_refusal() {
    for error in [
        gitops::Error::Offline { output: "no route".to_string() },
        gitops::Error::Timeout { secs: 30 },
        gitops::Error::NotReady { why: "1 check is failing.".to_string() },
        gitops::Error::Busy,
        // gh that could not reach GitHub, GitHub that is down, and its rate limit, with and without a time (fix132 r5, F17).
        gitops::Error::GhUnreachable { why: gitops::Unreachable::Network, output: "Post \"https://api.github.com/graphql\": unexpected EOF".to_string() },
        gitops::Error::GhUnreachable { why: gitops::Unreachable::Server { status: 502 }, output: "HTTP 502: Bad Gateway (https://api.github.com/graphql)".to_string() },
        gitops::Error::GhUnreachable { why: gitops::Unreachable::RateLimit { wait_secs: None }, output: "GraphQL: API rate limit exceeded for user ID 1".to_string() },
        gitops::Error::GhUnreachable { why: gitops::Unreachable::RateLimit { wait_secs: Some(60) }, output: String::new() },
    ] {
        assert!(passes_by_itself(&error), "{error:?}");
    }
    for error in [
        // A certificate that is not accepted does not pass by waiting: it stops the merge, and the line says it in the sentence.
        gitops::Error::GhUnreachable { why: gitops::Unreachable::Certificate, output: "Post \"https://api.github.com/graphql\": x509: certificate has expired".to_string() },
        gitops::Error::GhFailed { code: Some(1), output: "Pull request is not mergeable".to_string() },
        gitops::Error::GhNotSignedIn,
        gitops::Error::GhMissing,
        gitops::Error::NotItsOwn { number: 7 },
        gitops::Error::NoSuchItem { number: 7 },
    ] {
        assert!(!passes_by_itself(&error), "{error:?}");
    }
}

#[test]
fn nothing_shows_where_nothing_was_turned_on() {
    let looking = Looking::default();
    assert_eq!(looking.view(), LoopView { switches: Switches::default(), line: None });
    assert!(!looking.on());
}

#[test]
fn the_view_says_the_step_and_a_kept_stop_shows_over_it_until_the_pull_request_is_done() {
    let mut looking = Looking::default();
    looking.record.turn(Which::Fix, true);
    looking.record.tries.asked_fix(Vec::new());
    looking.step = Some(Step::Wait(Waiting::Checks));
    let view = looking.view();
    assert_eq!(view.switches, Switches { fix: true, merge: false });
    assert_eq!(view.line.unwrap().words, "Looking after it: try 1 of 3, waiting for the checks");
    assert!(looking.on());
    // It stopped: what stopped it is the line, whatever the last step said, and it is off until the person turns it on again.
    looking.record.fix_stop = Some(Reason::Same("build".to_string()));
    assert_eq!(looking.view().line.unwrap().words, "Stopped: the same check failed twice (build)");
    assert!(!looking.on(), "a side that stopped is not looked after");
    assert_eq!(looking.view().switches, Switches { fix: true, merge: false }, "the switch stays as the person left it, and so shows that it stopped");
    // Merged by hand or by the loop: that is what the line says, a stop or not.
    looking.step = Some(Step::Stop(Reason::Merged));
    assert_eq!(looking.view().line.unwrap().words, "Merged");
}

#[test]
fn a_stopped_loop_with_both_switches_off_in_effect_still_says_why() {
    let mut looking = Looking::default();
    looking.record.turn(Which::Merge, true);
    looking.record.merge_stop = Some(Reason::MergeRefused("2 approving reviews are required".to_string()));
    looking.step = Some(Step::Wait(Waiting::Off));
    assert_eq!(looking.view().line.unwrap().words, "Stopped: GitHub did not merge it (2 approving reviews are required)");
    let mut quiet = Looking::default();
    quiet.record.tries = Tries { sent: 2, ..Tries::default() };
    quiet.step = Some(Step::Wait(Waiting::Off));
    assert_eq!(quiet.view().line, None, "off, and nothing stopped it: no line");
}

#[test]
fn a_stop_whose_switch_the_person_turned_off_says_nothing_and_the_other_side_still_does() {
    let mut looking = Looking::default();
    looking.record.turn(Which::Fix, true);
    looking.record.turn(Which::Merge, true);
    looking.record.fix_stop = Some(Reason::Cap);
    looking.record.merge_stop = Some(Reason::MergeRefused("a review is required".to_string()));
    looking.step = Some(Step::Wait(Waiting::Off));
    assert_eq!(looking.view().line.unwrap().words, Reason::Cap.words(), "both are on: the fixing's stop first");
    looking.record.turn(Which::Fix, false);
    assert_eq!(looking.view().line.unwrap().words, "Stopped: GitHub did not merge it (a review is required)", "the fixing is off: the merging's stop is what is left to say");
    looking.record.turn(Which::Merge, false);
    assert_eq!(looking.view().line, None, "both are off: no line, though the stops are still in the record");
    assert!(looking.record.fix_stop.is_some() && looking.record.merge_stop.is_some(), "the record keeps them until a switch is turned on again");
    assert!(!looking.on());
    looking.record.turn(Which::Fix, true);
    assert_eq!(looking.record.fix_stop, None, "turning a side on again takes its stop away");
    assert_eq!(looking.view().line, None, "the merging is still off, so its stop is not said, and the step has nothing to say yet");
}

#[test]
fn the_words_of_a_refusal_lose_what_gh_puts_round_them_and_nothing_else() {
    for (said, words) in [
        ("GraphQL: Pull request is not mergeable (mergePullRequest)", "Pull request is not mergeable"),
        ("X Pull request #24 is not mergeable: the base branch policy prohibits the merge.", "Pull request #24 is not mergeable: the base branch policy prohibits the merge"),
        ("GraphQL: Required status check \u{201c}test\u{201d} is expected. (mergePullRequest)", "Required status check \u{201c}test\u{201d} is expected"),
        ("a review is required", "a review is required"),
        ("Not allowed (see the rules of the repository)", "Not allowed (see the rules of the repository)"),
        ("  X GraphQL: Merge commits are not allowed on this repository. (mergePullRequest)  ", "Merge commits are not allowed on this repository"),
    ] {
        assert_eq!(tidy_refusal(said), words, "{said:?}");
    }
    for (said, words) in [("...", "..."), ("X", "X"), ("", "")] {
        assert_eq!(tidy_refusal(said), words, "{said:?}: when nothing is left of the words, they stay as they were");
    }
}

#[test]
fn the_stop_for_a_certificate_that_is_not_accepted_says_the_sentence_and_a_refusal_of_githubs_rules_says_their_own_line() {
    // fix132 r5, F17: GitHub's rules said nothing where `gh` could not reach GitHub, so the line under the switches is not `gh`'s Go error.
    let certificate = gitops::Error::GhUnreachable {
        why: gitops::Unreachable::Certificate,
        output: "Post \"https://api.github.com/graphql\": tls: failed to verify certificate: x509: certificate has expired or is not yet valid".to_string(),
    };
    let said = refusal_words(&certificate);
    assert!(said.starts_with("could not reach GitHub safely (its certificate was not accepted); check the date and any proxy"), "{said}");
    let refused = gitops::Error::GhFailed { code: Some(1), output: "X Pull request #24 is not mergeable: the base branch policy prohibits the merge.\nmore".to_string() };
    assert_eq!(refusal_words(&refused), "Pull request #24 is not mergeable: the base branch policy prohibits the merge");
}
