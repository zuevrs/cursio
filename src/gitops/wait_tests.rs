//! `cursio git checks --wait`: how long it waits, when it stops, and what it says and ends with. The `gh` is the test's
//! own (`Place::fake_gh`), and so is the clock: it says that as much time has passed as the wait has slept, and between
//! one ask and the next it changes what `gh` will say, so that no test sleeps.

#[cfg(unix)]
use super::tests::Place;
use super::wait::{Clock, Early, Ended, Waited, timeout_of, wait};
#[cfg(unix)]
use super::wait::tell_time;
use super::*;
use serde_json::json;
#[cfg(unix)]
use serde_json::Value;
use std::cell::{Cell, RefCell};
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::path::PathBuf;
use std::rc::Rc;

/// The time of a test: it is as far on as the wait has slept (or as much as `late` says each sleep took, for a machine
/// that was asleep in between), and after each sleep it tells the test, which changes what `gh` says to the next ask.
struct Told {
    passed: Duration,
    late: Option<Duration>,
    slept: Rc<RefCell<Vec<Duration>>>,
    then: Box<dyn FnMut(usize)>,
}

impl Told {
    fn new(slept: &Rc<RefCell<Vec<Duration>>>, late: Option<Duration>, then: impl FnMut(usize) + 'static) -> Told {
        Told { passed: Duration::ZERO, late, slept: slept.clone(), then: Box::new(then) }
    }
}

impl Clock for Told {
    fn elapsed(&mut self) -> Duration {
        self.passed
    }

    fn sleep(&mut self, how_long: Duration) {
        self.passed += self.late.unwrap_or(how_long);
        self.slept.borrow_mut().push(how_long);
        let count = self.slept.borrow().len();
        (self.then)(count);
    }
}

fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// What the stand-in `gh` says to one ask.
#[cfg(unix)]
enum Says {
    Out(String),
    Fails(&'static str, i32),
}

/// What the stand-in of `Place::fake_gh` says from now on: the files that `Place::gh_says` writes, for a clock that has
/// no `Place` to call it on.
#[cfg(unix)]
fn says(dir: &Path, said: &Says) {
    let (out, err, code) = match said {
        Says::Out(out) => (out.as_str(), "", 0),
        Says::Fails(err, code) => ("", *err, *code),
    };
    fs::write(dir.join("gh-out"), out).unwrap();
    fs::write(dir.join("gh-err"), err).unwrap();
    fs::write(dir.join("gh-code"), code.to_string()).unwrap();
}

/// What `gh pr view --json` prints for pull request #7: how it stands, and its checks, each by its name and how it stands
/// (`pass`, `fail`, or `run` for one that is not done).
#[cfg(unix)]
fn view(state: &str, checks: &[(&str, &str)]) -> Says {
    let rollup: Vec<Value> = checks
        .iter()
        .map(|(name, how)| {
            let (status, conclusion) = match *how {
                "pass" => ("COMPLETED", "SUCCESS"),
                "fail" => ("COMPLETED", "FAILURE"),
                _ => ("IN_PROGRESS", ""),
            };
            json!({"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion, "workflowName": "CI",
                "startedAt": "2026-10-12T10:00:00Z"})
        })
        .collect();
    Says::Out(
        json!({"baseRefName": "main", "headRefName": "feature", "isDraft": false, "mergeable": "MERGEABLE", "number": 7,
            "reviewDecision": "", "state": state, "statusCheckRollup": rollup, "title": "Add it",
            "url": "https://github.com/o/r/pull/7"})
        .to_string(),
    )
}

#[cfg(unix)]
fn no_pull_request() -> Says {
    Says::Fails("no pull requests found for branch \"feature\"", 1)
}

/// How a run ended: the status, what was printed, and what was complained of.
#[cfg(unix)]
type Ran = (i32, String, String);

/// Runs `cursio git --root REPO WORDS` against a `gh` that says `answers[0]` to its first ask, `answers[1]` to its second
/// and so on (the last to every ask after), with a clock that the test tells. Gives how it ended, and how long each sleep
/// was asked for.
#[cfg(unix)]
fn waits(place: &Place, repo: &Path, answers: Vec<Says>, late: Option<Duration>, words: &[&str]) -> (Ran, Vec<Duration>) {
    let dir = place.dir.clone();
    says(&dir, &answers[0]);
    let slept = Rc::new(RefCell::new(Vec::new()));
    let _time = tell_time(Told::new(&slept, late, move |count| says(&dir, &answers[count.min(answers.len() - 1)])));
    let root = repo.display().to_string();
    let mut args = vec!["--root".to_string(), root];
    args.extend(words.iter().map(|word| word.to_string()));
    let ran = super::cli::answer(&args);
    let slept = slept.borrow().clone();
    (ran, slept)
}

/// A project with a `gh` that is the test's own.
#[cfg(unix)]
fn project(name: &str) -> Option<(Place, PathBuf)> {
    let place = Place::new(name)?;
    let repo = place.repo("p");
    place.fake_gh();
    Some((place, repo))
}

#[cfg(unix)]
fn one_json(out: &str) -> Value {
    assert_eq!(out.lines().count(), 1, "one line of JSON: {out:?}");
    serde_json::from_str(out).unwrap()
}

/// The names of what an object says, in the order it says them.
#[cfg(unix)]
fn keys(said: &Value) -> Vec<&str> {
    said.as_object().unwrap().keys().map(String::as_str).collect()
}

#[cfg(unix)]
#[test]
fn a_wait_asks_again_while_a_check_is_pending_and_returns_when_none_is_with_how_long_it_took() {
    let Some((place, repo)) = project("waitpass") else { return };
    let running = [("build", "run"), ("test", "pass")];
    let answers = || vec![view("OPEN", &running), view("OPEN", &running), view("OPEN", &[("build", "pass"), ("test", "pass")])];
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait"]);
    assert_eq!((code, err.as_str()), (0, ""));
    let said = one_json(&out);
    assert_eq!((said["ok"].clone(), said["ended"].clone(), said["waited"].clone()), (true.into(), "passed".into(), 30.into()));
    assert_eq!(said["checks"]["summary"], json!({"state": "passing"}));
    // The shape of `checks --json` is the same, and the two new fields come after it.
    assert_eq!(keys(&said), ["ok", "checks", "waited", "ended"]);
    let asked = place.gh_args();
    assert_eq!(asked.len(), 3, "asked three times, and not a fourth once no check was pending");
    assert!(asked.iter().all(|call| call[..2] == ["pr", "view"]), "{asked:?}");
    assert_eq!(slept, [secs(15), secs(15)], "two spacings, at the pace that the Board keeps for checks that run");
    assert_eq!(slept[0], watcher::interval(true, 0));

    place.gh_forget();
    let ((code, out, err), _) = waits(&place, &repo, answers(), None, &["checks", "--wait"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "the checks have ended after 30 s: all passed\nchecks are passing\n  passed    build\n  passed    test\n");
}

#[cfg(unix)]
#[test]
fn a_check_that_failed_ends_the_wait_at_once_while_another_still_runs_and_the_words_say_which_failed_first_and_what_ran_on() {
    let Some((place, repo)) = project("waitfail") else { return };
    // Mended to the new fact (g4, b286). This pinned that the wait went on until the test that was still running had ended
    // too (three asks, "1 failed (build)" after 30 s). A failure ends it at the ask that sees it, and says what it left.
    let answers = || {
        vec![
            view("OPEN", &[("build", "run"), ("test", "run")]),
            view("OPEN", &[("build", "fail"), ("test", "run")]),
            view("OPEN", &[("build", "fail"), ("test", "pass")]),
        ]
    };
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["checks", "--wait"]);
    assert_eq!((code, err.as_str()), (3, ""), "the status of a failure is what it was");
    assert_eq!(
        out,
        "build failed first after 15 s; 1 check was still running and was not waited for (test)\n1 check failing\n  FAILED    build\n  pending   test\n"
    );
    assert_eq!((place.gh_args().len(), slept.len()), (2, 1), "the test that was still running was not waited for");

    // As JSON: the fields of today as they were and where they were, and the new fact at the END.
    place.gh_forget();
    let ((code, out, _), _) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone(), said["waited"].clone()), (3, "failed".into(), 15.into()));
    assert_eq!(keys(&said), ["ok", "checks", "waited", "ended", "stopped_early"]);
    assert_eq!(said["stopped_early"], json!({"failed_first": "build", "still_running": ["test"]}));
    assert_eq!(said["checks"]["summary"], json!({"state": "failing", "count": 1}));
    assert_eq!(said["checks"]["items"][1]["state"], "pending", "`checks` says what the last ask found: the test was not done");

    // Checks that had all ended when the failure was seen are no early end: the words and the fields are those of today.
    place.gh_forget();
    let answers = vec![view("OPEN", &[("a", "run"), ("c", "run")]), view("OPEN", &[("a", "fail"), ("c", "fail")])];
    let ((code, out, _), _) = waits(&place, &repo, answers, None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone(), said["waited"].clone()), (3, "failed".into(), 15.into()));
    assert_eq!(said["checks"]["summary"], json!({"state": "failing", "count": 2}));
    assert_eq!(keys(&said), ["ok", "checks", "waited", "ended"], "no `stopped_early` where nothing was left running");
    place.gh_forget();
    let answers = vec![view("OPEN", &[("a\u{1b}[31mb", "fail"), ("c", "fail"), ("d", "fail"), ("e", "fail"), ("f", "fail")])];
    let ((_, out, _), _) = waits(&place, &repo, answers, None, &["checks", "--wait"]);
    let lead = out.lines().next().unwrap();
    assert_eq!(lead, "the checks have ended: 5 failed (ab, c, d, and 2 more)", "a stranger's words are made safe, three are named");
}

#[cfg(unix)]
#[test]
fn a_failure_seen_at_the_first_ask_ends_the_wait_with_no_sleep_and_the_words_leave_the_time_out() {
    let Some((place, repo)) = project("waitfirst") else { return };
    let answers = || vec![view("OPEN", &[("build", "fail"), ("test", "run"), ("lint", "run")])];
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["checks", "--wait", "--timeout", "600"]);
    assert_eq!((code, err.as_str(), slept.len(), place.gh_args().len()), (3, "", 0, 1), "one ask, and no second for the two that run");
    assert_eq!(
        out,
        "build failed first; 2 checks were still running and were not waited for (test, lint)\n1 check failing\n  FAILED    build\n  pending   test\n  pending   lint\n"
    );

    place.gh_forget();
    let ((code, out, _), slept) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["waited"].clone(), slept.len()), (3, 0.into(), 0));
    assert_eq!(said["stopped_early"], json!({"failed_first": "build", "still_running": ["test", "lint"]}));
}

#[cfg(unix)]
#[test]
fn several_that_failed_and_several_that_ran_on_are_named_three_at_a_time_in_words_that_are_made_safe() {
    let Some((place, repo)) = project("waitmany") else { return };
    let checks = [
        ("a\u{1b}[31mb", "fail"),
        ("c", "fail"),
        ("d", "fail"),
        ("e", "fail"),
        ("f", "fail"),
        ("p\nx", "run"),
        ("q", "run"),
        ("r", "run"),
        ("s", "run"),
        ("t", "run"),
    ];
    let ((code, out, _), _) = waits(&place, &repo, vec![view("OPEN", &checks)], None, &["checks", "--wait"]);
    assert_eq!(code, 3);
    assert_eq!(
        out.lines().next().unwrap(),
        "ab failed first, and 4 more with it (c, d, e, and 1 more); 5 checks were still running and were not waited for (p x, q, r, and 2 more)",
        "a stranger's words are made safe, and three of each kind are named"
    );
    // The list under the line is made safe too (it was not: `check_line` printed a name as GitHub gave it, and this found the escape).
    assert!(!out.contains('\u{1b}'), "no escape reaches a terminal: {out:?}");
    assert!(out.contains("\n  FAILED    ab\n") && out.contains("\n  pending   p x\n"), "{out:?}");

    // The JSON is for a program: every name, as GitHub gave it, and only the two fields.
    place.gh_forget();
    let ((_, out, _), _) = waits(&place, &repo, vec![view("OPEN", &checks)], None, &["--json", "checks", "--wait"]);
    let early = one_json(&out)["stopped_early"].clone();
    assert_eq!(early["failed_first"], "a\u{1b}[31mb");
    assert_eq!(early["still_running"], json!(["p\nx", "q", "r", "s", "t"]));
    assert_eq!(early.as_object().unwrap().len(), 2, "who failed with the first is `checks`'s to say: {early}");
}

#[cfg(unix)]
#[test]
fn a_failure_of_gh_ends_the_wait_at_once_with_the_words_it_has_today() {
    let Some((place, repo)) = project("waitgh") else { return };
    let running = || view("OPEN", &[("build", "run")]);
    let signed_out = || Says::Fails("To get started with GitHub CLI, please run:  gh auth login", 4);
    let answers = || vec![running(), signed_out(), view("OPEN", &[("build", "pass")])];
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["checks", "--wait"]);
    assert_eq!((code, out.as_str(), err.as_str()), (1, "", "cursio git: gh is not signed in: run gh auth login\n"));
    assert_eq!(place.gh_args().len(), 2, "the second ask failed, and there was no third");
    assert_eq!(slept, [secs(15)], "nothing was waited out after it");

    place.gh_forget();
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait", "--timeout", "600"]);
    let said = one_json(&out);
    assert_eq!((code, err.as_str(), said["ok"].clone(), said["error"]["kind"].clone()), (1, "", false.into(), "gh_not_signed_in".into()));
    assert_eq!(slept.len(), 1);

    // A `gh` that does not answer the first time is told at once too: nothing was running to wait for.
    place.gh_forget();
    let ((code, _, err), slept) = waits(&place, &repo, vec![signed_out()], None, &["checks", "--wait"]);
    assert_eq!((code, err.as_str(), slept.len(), place.gh_args().len()), (1, "cursio git: gh is not signed in: run gh auth login\n", 0, 1));
}

#[cfg(unix)]
#[test]
fn checks_that_are_never_done_end_at_the_time_given_with_the_last_snapshot_and_how_long_it_was() {
    let Some((place, repo)) = project("waittimeout") else { return };
    let answers = || vec![view("OPEN", &[("build", "run"), ("test", "pass")])];
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait", "--timeout", "40"]);
    assert_eq!((code, err.as_str()), (124, ""));
    let said = one_json(&out);
    assert_eq!((said["ok"].clone(), said["ended"].clone(), said["waited"].clone()), (true.into(), "timeout".into(), 40.into()));
    assert_eq!(said["checks"]["summary"], json!({"state": "pending", "count": 1}));
    assert_eq!(slept, [secs(15), secs(15), secs(10)], "the last ask is at the end of the time, not after it");
    assert_eq!(place.gh_args().len(), 4);

    place.gh_forget();
    let ((code, out, _), _) = waits(&place, &repo, answers(), None, &["checks", "--wait", "--timeout", "40"]);
    assert_eq!(code, 124);
    assert_eq!(out, "still pending after 40 s\n1 check pending\n  pending   build\n  passed    test\n");
}

#[cfg(unix)]
#[test]
fn a_branch_with_no_pull_request_is_told_at_once_and_never_waited_for() {
    let Some((place, repo)) = project("waitnone") else { return };
    let ((code, out, err), slept) = waits(&place, &repo, vec![no_pull_request()], None, &["checks", "--wait", "--timeout", "600"]);
    assert_eq!((code, out.as_str(), err.as_str()), (4, "this branch has no pull request\n", ""));
    assert_eq!((place.gh_args().len(), slept.len()), (1, 0));

    place.gh_forget();
    let ((code, out, _), slept) = waits(&place, &repo, vec![no_pull_request()], None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["ok"].clone(), said["ended"].clone(), said["waited"].clone()), (4, true.into(), "none".into(), 0.into()));
    assert_eq!(said["checks"]["summary"], json!({"state": "unknown"}), "as `cursio git checks` says it for a branch with none");
    assert!(slept.is_empty());
}

#[cfg(unix)]
#[test]
fn a_pull_request_that_is_merged_or_closed_ends_the_wait_even_when_its_checks_look_pending() {
    let Some((place, repo)) = project("waitclosed") else { return };
    let running = [("build", "run")];
    let ((code, out, _), slept) = waits(&place, &repo, vec![view("MERGED", &running)], None, &["checks", "--wait"]);
    assert_eq!((code, slept.len()), (4, 0));
    assert_eq!(out, "pull request #7 is merged\n1 check pending\n  pending   build\n");
    place.gh_forget();
    let ((code, out, _), _) = waits(&place, &repo, vec![view("CLOSED", &running)], None, &["checks", "--wait"]);
    assert_eq!((code, out.lines().next().unwrap()), (4, "pull request #7 was closed, not merged"));
    place.gh_forget();
    // It was open at the first ask, and was merged before the second.
    let answers = vec![view("OPEN", &running), view("MERGED", &running)];
    let ((code, out, _), slept) = waits(&place, &repo, answers, None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone(), said["waited"].clone(), slept.len()), (4, "closed".into(), 15.into(), 1));
}

#[cfg(unix)]
#[test]
fn a_pull_request_with_no_checks_or_checks_that_github_does_not_word_is_not_waited_for_nor_called_a_pass() {
    let Some((place, repo)) = project("waitnothing") else { return };
    let ((code, out, _), slept) = waits(&place, &repo, vec![view("OPEN", &[])], None, &["checks", "--wait"]);
    assert_eq!((code, slept.len()), (4, 0));
    assert_eq!(out, "this pull request has no checks (yet): there is nothing to wait for\nno checks\n");
    place.gh_forget();
    // A state that this does not know is no pass.
    let odd = Says::Out(
        json!({"baseRefName": "main", "headRefName": "feature", "number": 7, "state": "OPEN", "title": "Add it",
            "url": "https://github.com/o/r/pull/7",
            "statusCheckRollup": [{"__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "SOMETHING_NEW"}]})
        .to_string(),
    );
    let ((code, out, _), _) = waits(&place, &repo, vec![odd], None, &["--json", "checks", "--wait"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone()), (4, "none".into()));
    assert_eq!(said["checks"]["summary"], json!({"state": "unknown"}));
}

#[cfg(unix)]
#[test]
fn the_time_given_is_one_second_at_the_least_and_half_an_hour_at_the_most() {
    let Some((place, repo)) = project("waitclamp") else { return };
    let answers = || vec![view("OPEN", &[("build", "run")])];
    // 0 is taken for 1: asked at the start and again a second after, where 0 would have ended after the first ask.
    let ((code, out, _), slept) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait", "--timeout", "0"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone(), said["waited"].clone()), (124, "timeout".into(), 1.into()));
    assert_eq!((slept, place.gh_args().len()), (vec![secs(1)], 2));

    // 99999 is taken for 1800: a clock that runs 600 seconds at every sleep reaches it at the fourth ask, where the time
    // asked for would not have been reached.
    place.gh_forget();
    let ((code, out, _), slept) = waits(&place, &repo, answers(), Some(secs(600)), &["--json", "checks", "--wait", "--timeout", "99999"]);
    let said = one_json(&out);
    assert_eq!((code, said["ended"].clone(), said["waited"].clone()), (124, "timeout".into(), 1800.into()));
    assert_eq!((slept.len(), place.gh_args().len()), (3, 4));
}

#[cfg(unix)]
#[test]
fn without_wait_nothing_changes_and_a_timeout_or_a_bad_one_is_refused_before_gh_is_asked() {
    let Some((place, repo)) = project("waitplain") else { return };
    let answers = || vec![view("OPEN", &[("build", "run"), ("test", "pass")])];
    let ((code, out, err), slept) = waits(&place, &repo, answers(), None, &["checks"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "1 check pending\n  pending   build\n  passed    test\n", ""));
    assert_eq!((slept.len(), place.gh_args().len()), (0, 1), "asked once, pending or not");
    place.gh_forget();
    let ((code, out, _), _) = waits(&place, &repo, answers(), None, &["--json", "checks"]);
    let said = one_json(&out);
    assert_eq!((code, keys(&said)), (0, vec!["ok", "checks"]));

    place.gh_forget();
    for (words, why) in [
        (&["checks", "--timeout", "5"][..], "--timeout goes with --wait"),
        (&["checks", "--wait", "--timeout", "soon"], "--timeout wants a number, not soon"),
        (&["checks", "--wait", "--timeout", "-3"], "--timeout wants a number, not -3"),
        (&["checks", "--wait", "--timeout"], "--timeout needs a value"),
        (&["checks", "--wait", "--now"], "not an option of this: --now"),
    ] {
        let ((code, out, err), _) = waits(&place, &repo, answers(), None, words);
        assert_eq!((code, out.as_str()), (2, ""), "{words:?}");
        assert!(err.starts_with(&format!("cursio git: {why}\n")), "{words:?}: {err}");
    }
    let ((code, out, _), _) = waits(&place, &repo, answers(), None, &["--json", "checks", "--wait", "--timeout", "soon"]);
    assert_eq!(code, 2);
    assert_eq!(one_json(&out)["message"], "--timeout wants a number, not soon");
    assert!(place.gh_args().is_empty(), "gh was not asked for any of them");
}

#[test]
fn the_time_is_the_usual_one_when_none_is_said_and_is_read_as_cursio_wait_reads_it() {
    assert_eq!(timeout_of(None), Ok(secs(120)));
    assert_eq!(timeout_of(Some("45")), Ok(secs(45)));
    assert_eq!(timeout_of(Some("45.5")), Ok(Duration::from_millis(45_500)));
    assert_eq!((timeout_of(Some("0")), timeout_of(Some("0.2"))), (Ok(secs(1)), Ok(secs(1))));
    assert_eq!((timeout_of(Some("1800")), timeout_of(Some("1801"))), (Ok(secs(1800)), Ok(secs(1800))));
    // A number that no clock can count is no panic, and is no number of seconds that anyone means.
    assert_eq!((timeout_of(Some("99999")), timeout_of(Some("1e300"))), (Ok(secs(1800)), Ok(secs(1800))));
    for bad in ["", "soon", "-1", "inf", "NaN", "1 2"] {
        assert_eq!(timeout_of(Some(bad)), Err(format!("--timeout wants a number, not {bad}")));
    }
}

/// A wait over asks that a test makes up, without a program: what `wait` does with the time.
fn waited_for(
    timeout: Duration,
    late: Option<Duration>,
    mut found: impl FnMut(usize) -> Result<Option<Pr>, Error>,
) -> (Result<Waited, Error>, Vec<Duration>) {
    let slept = Rc::new(RefCell::new(Vec::new()));
    let mut clock = Told::new(&slept, late, |_| {});
    let asked = Cell::new(0);
    let mut ask = || {
        asked.set(asked.get() + 1);
        found(asked.get())
    };
    let waited = wait(timeout, &mut ask, &mut clock);
    let slept = slept.borrow().clone();
    (waited, slept)
}

fn pr_with(state: PrState, checks: &[(&str, CheckState)]) -> Pr {
    let items = checks
        .iter()
        .map(|(name, state)| Check { name: name.to_string(), state: *state, workflow: None, url: None })
        .collect();
    Pr {
        number: 7,
        state,
        url: "https://github.com/o/r/pull/7".to_string(),
        title: "Add it".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".to_string(),
        base: "main".to_string(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

#[test]
fn the_wait_keeps_the_pace_of_the_board_to_the_end_of_the_time_and_asks_once_more_where_it_ends() {
    let running = || Ok(Some(pr_with(PrState::Open, &[("build", CheckState::Pending)])));
    // The usual two minutes: an ask at the start and one every 15 seconds, the ninth where the time is out.
    let (waited, slept) = waited_for(timeout_of(None).unwrap(), None, |_| running());
    let waited = waited.unwrap();
    assert_eq!((waited.ended, waited.seconds), (Ended::Timeout, 120));
    assert_eq!(slept, vec![secs(15); 8]);
    // A time that is not a whole number of paces ends with a shorter sleep, so that nothing is asked after it.
    let (waited, slept) = waited_for(secs(20), None, |_| running());
    assert_eq!((waited.unwrap().seconds, slept), (20, vec![secs(15), secs(5)]));
    // The most: 1800 seconds are 120 paces.
    let (waited, slept) = waited_for(timeout_of(Some("99999")).unwrap(), None, |_| running());
    assert_eq!((waited.unwrap().seconds, slept.len()), (1800, 120));
    // A sleep that lasts far longer than it was asked to (the machine slept) is followed by one ask, and by the end.
    let (waited, slept) = waited_for(secs(1), Some(secs(600)), |_| running());
    assert_eq!((waited.unwrap().ended, slept.len()), (Ended::Timeout, 1));
    // The seconds are those of the clock, not of the count of asks: the checks ended at the third ask, 40 seconds in.
    let (waited, _) = waited_for(secs(120), Some(secs(20)), |asked| {
        let state = if asked < 3 { CheckState::Pending } else { CheckState::Passed };
        Ok(Some(pr_with(PrState::Open, &[("build", state)])))
    });
    let waited = waited.unwrap();
    assert_eq!((waited.ended, waited.seconds), (Ended::Passed, 40));
    assert_eq!(waited.pr.unwrap().checks.summary, Summary::Passing);
}

#[test]
fn a_failure_of_an_ask_ends_the_wait_with_its_own_error_and_no_sleep_follows() {
    let (waited, slept) = waited_for(secs(120), None, |asked| {
        if asked < 3 { Ok(Some(pr_with(PrState::Open, &[("build", CheckState::Pending)]))) } else { Err(Error::GhMissing) }
    });
    assert!(matches!(waited, Err(Error::GhMissing)), "{waited:?}");
    assert_eq!(slept.len(), 2);
    let (waited, slept) = waited_for(secs(120), None, |_| Err(Error::NoGithubRemote));
    assert!(matches!(waited, Err(Error::NoGithubRemote)), "{waited:?}");
    assert!(slept.is_empty());
}

#[test]
fn the_wait_ends_at_the_first_ask_that_sees_a_failed_or_cancelled_check_whatever_else_is_pending_and_a_closed_pull_request_outranks_it() {
    let at_once = |state: PrState, checks: &[(&str, CheckState)]| {
        let (waited, slept) = waited_for(secs(120), None, |_| Ok(Some(pr_with(state, checks))));
        (waited.unwrap(), slept)
    };
    for bad in [CheckState::Failed, CheckState::Cancelled] {
        let (waited, slept) = at_once(PrState::Open, &[("lint", CheckState::Passed), ("build", bad), ("test", CheckState::Pending)]);
        assert_eq!((waited.ended, waited.seconds, slept.len()), (Ended::Failed, 0, 0), "{bad:?}");
        let early = waited.early().expect("a check was still running");
        assert_eq!((early.failed_first.as_str(), early.failed_with.len(), early.still_running), ("build", 0, vec!["test".to_string()]), "{bad:?}");
    }
    // The ones that failed with the first are told in the order that GitHub lists the checks, and so are the ones that run on.
    let (waited, _) = at_once(
        PrState::Open,
        &[("c", CheckState::Failed), ("a", CheckState::Pending), ("b", CheckState::Cancelled), ("d", CheckState::Pending), ("e", CheckState::Passed)],
    );
    let early = waited.early().unwrap();
    assert_eq!((early.failed_first.as_str(), early.failed_with, early.still_running), ("c", vec!["b".to_string()], vec!["a".to_string(), "d".to_string()]));
    // Nothing pending: the end of all of them, which is no early end to tell.
    let (waited, _) = at_once(PrState::Open, &[("build", CheckState::Failed), ("test", CheckState::Passed), ("lint", CheckState::Skipped)]);
    assert_eq!((waited.ended, waited.early()), (Ended::Failed, None));
    // A pull request that is closed or merged is told as that, whatever its checks say.
    for state in [PrState::Closed, PrState::Merged] {
        let (waited, _) = at_once(state, &[("build", CheckState::Failed), ("test", CheckState::Pending)]);
        assert_eq!((waited.ended, waited.early()), (Ended::Closed, None), "{state:?}");
    }
    // A check that was skipped or that GitHub did not word is no failure: the wait goes on for the one that is pending.
    for odd in [CheckState::Skipped, CheckState::Unknown] {
        let (waited, slept) = waited_for(secs(30), None, |_| Ok(Some(pr_with(PrState::Open, &[("lint", odd), ("test", CheckState::Pending)]))));
        let waited = waited.unwrap();
        assert_eq!((waited.ended, waited.early(), slept.len()), (Ended::Timeout, None, 2), "{odd:?}");
    }
}

#[test]
fn only_a_wait_that_ended_on_a_failure_with_a_pull_request_has_an_early_end_and_the_json_has_two_of_its_fields() {
    // A failure that has no pull request to read it from (it never comes from `wait`) is no early end, and no panic.
    for ended in [Ended::Passed, Ended::Closed, Ended::Nothing, Ended::Timeout, Ended::Failed] {
        assert_eq!(Waited { ended, seconds: 3, pr: None }.early(), None, "{ended:?}");
    }
    let running = pr_with(PrState::Open, &[("build", CheckState::Pending), ("test", CheckState::Passed)]);
    for ended in [Ended::Passed, Ended::Closed, Ended::Nothing, Ended::Timeout] {
        assert_eq!(Waited { ended, seconds: 3, pr: Some(running.clone()) }.early(), None, "{ended:?}: only a failure is early");
    }
    // Who failed with the first one is the words' to say: `checks` of the same answer already says every state.
    let early = Early { failed_first: "a".into(), failed_with: vec!["b".into()], still_running: vec!["c".into()] };
    assert_eq!(serde_json::to_value(early).unwrap(), json!({"failed_first": "a", "still_running": ["c"]}));
}

#[test]
fn how_a_wait_ended_is_a_word_and_a_status_that_do_not_move() {
    for (ended, word, code) in [
        (Ended::Passed, "passed", 0),
        (Ended::Failed, "failed", 3),
        (Ended::Closed, "closed", 4),
        (Ended::Nothing, "none", 4),
        (Ended::Timeout, "timeout", 124),
    ] {
        assert_eq!(serde_json::to_value(ended).unwrap(), word);
        assert_eq!(ended.code(), code, "{word}");
    }
    assert_eq!(crate::control::EXIT_TIMEOUT, 124, "the status of `cursio wait` for the same thing");
}
