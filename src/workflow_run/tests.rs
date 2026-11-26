//! `workflow_run`: the rules of a run (who may move it, one at a time, what a restart does), the file that it is kept in, and how the helpers of an agent are found for it. Nothing
//! here reads a clock, a socket or a pane: each time is a number that the test gives, and the lineage is a list that the test makes.

use super::*;
use crate::lineage::{End, Lineage, Who};
use crate::testkit::{hostile, scratch};

const T0: u64 = 1_000_000;

/// An agent in pane `pane` whose session is known.
fn lead(pane: u32, session: &str) -> Lead {
    Lead { pane, agent: Some("claude".into()), session: Some(session.into()), folder: Some("/work".into()) }
}

/// An agent that has not said its session yet.
fn bare(pane: u32) -> Lead {
    Lead { pane, ..Lead::default() }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

fn started(runs: &mut Runs, by: &Lead, title: &str, phases: &[&str]) -> u64 {
    runs.start(by, title, &names(phases), T0).expect("a run starts")
}

/// A helper of `lead` in pane `pane`, begun at `now`: the number of its entry.
fn kin_under(lineage: &mut Lineage, pane: u32, lead: &Lead, name: &str, now: u64) -> u64 {
    let session = format!("helper-{pane}");
    lineage.begin(pane, lead.clone(), Who { name, agent: Some("claude"), session: Some(&session), folder: Some("/work"), thread: false }, now)
}

fn steps(runs: &Runs, id: u64) -> Vec<Step> {
    runs.get(id).expect("the run").phases.iter().map(|phase| phase.step).collect()
}

// ---- starting -------------------------------------------------------------------------------------------------------------------

#[test]
fn a_run_starts_at_work_with_its_first_phase_and_a_number_that_is_not_used_again() {
    let mut runs = Runs::default();
    let a = lead(1, "mgr-1");
    let first = started(&mut runs, &a, "Release 0.2", &["Plan", "Build", "Review"]);
    let run = runs.get(first).expect("the run");
    assert_eq!((run.state, run.title.as_str(), run.lead.session.as_deref(), run.began, run.since, run.here), (State::Running, "Release 0.2", Some("mgr-1"), T0, T0, true));
    assert_eq!(steps(&runs, first), [Step::Running, Step::Waiting, Step::Waiting]);
    assert_eq!(run.phases[0].began, Some(T0));
    runs.finish(None, Some(&a), Close::Done, None, T0 + 5).expect("it ends");
    let second = started(&mut runs, &a, "Next", &[]);
    assert_eq!((first, second), (1, 2), "a number is never used again, also when the run before it is over");
    assert!(runs.get(second).expect("the run").phases.is_empty(), "a run with no phases is a run");
}

#[test]
fn a_run_with_no_name_or_with_too_many_phases_is_refused_and_leaves_nothing() {
    let mut runs = Runs::default();
    let a = lead(1, "mgr-1");
    assert_eq!(runs.start(&a, "  \t\n ", &[], T0), Err(Refusal::NoTitle));
    let many: Vec<String> = (0..=MOST_PHASES).map(|at| format!("phase {at}")).collect();
    assert_eq!(runs.start(&a, "x", &many, T0), Err(Refusal::TooManyPhases));
    assert!(runs.runs().is_empty(), "a refusal changes nothing");
    // The same phase said twice, in another case or with other blanks, is one phase; a phase of no letters is none.
    let id = runs.start(&a, "x", &names(&["Build", "build", "  BUILD ", "Test", " "]), T0).expect("a run");
    assert_eq!(runs.get(id).expect("the run").phases.iter().map(|phase| phase.title.as_str()).collect::<Vec<_>>(), ["Build", "Test"]);
}

#[test]
fn what_an_agent_says_is_made_plain_cut_whole_and_has_its_secrets_taken_out() {
    let mut runs = Runs::default();
    let a = lead(1, "mgr-1");
    let id = runs.start(&a, "deploy with Authorization: Bearer abcdef0123456789\u{7}\nnow", &names(&["fix\tthe\nbuild"]), T0).expect("a run");
    let run = runs.get(id).expect("the run");
    assert!(!run.title.contains("abcdef0123456789") && !run.title.contains('\n') && !run.title.contains('\u{7}'), "{:?}", run.title);
    assert_eq!(run.phases[0].title, "fix the build", "a tab and a line break are one blank");
    for (name, text) in hostile::texts() {
        let mut runs = Runs::default();
        let Ok(id) = runs.start(&a, &text, std::slice::from_ref(&text), T0) else { continue };
        let run = runs.get(id).expect("the run");
        assert!(run.title.chars().count() <= MOST_TITLE && !run.title.chars().any(char::is_control), "{name}: {:?}", run.title);
        assert!(run.phases.iter().all(|phase| phase.title.chars().count() <= MOST_PHASE && !phase.title.chars().any(char::is_control)), "{name}");
        let said = runs.finish(Some(id), Some(&a), Close::Failed, Some(text.as_str()), T0 + 1);
        assert!(said.is_ok(), "{name}");
        assert!(runs.get(id).expect("the run").said.as_deref().is_none_or(|said| said.chars().count() <= lineage::MOST_SAID), "{name}");
    }
}

#[test]
fn an_agent_has_one_run_at_work_and_another_agent_has_its_own() {
    let mut runs = Runs::default();
    let (a, b) = (lead(1, "mgr-1"), lead(2, "mgr-2"));
    let first = started(&mut runs, &a, "One", &[]);
    assert_eq!(runs.start(&a, "Two", &[], T0 + 1), Err(Refusal::Busy { id: first, title: "One".into() }));
    let other = started(&mut runs, &b, "Other", &[]);
    assert_eq!(other, first + 1, "an agent that works nothing starts its own beside the first");
    runs.finish(None, Some(&a), Close::Done, None, T0 + 2).expect("it ends");
    assert!(runs.start(&a, "Two", &[], T0 + 3).is_ok(), "once the first is over the agent starts another");
}

// ---- the phases -----------------------------------------------------------------------------------------------------------------

#[test]
fn a_phase_goes_to_the_next_that_waits_or_to_a_name_and_a_new_name_is_added() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan", "Build", "Review"]);
    assert_eq!(runs.phase(None, Some(&a), None, T0 + 10), Ok(id));
    assert_eq!(steps(&runs, id), [Step::Done, Step::Running, Step::Waiting]);
    let plan = &runs.get(id).expect("the run").phases[0];
    assert_eq!((plan.began, plan.ended), (Some(T0), Some(T0 + 10)));
    // A name that the run has goes to it, back too; another name is a new phase at the end.
    runs.phase(None, Some(&a), Some("  plan "), T0 + 20).expect("back to the first");
    assert_eq!(steps(&runs, id), [Step::Running, Step::Done, Step::Waiting]);
    runs.phase(None, Some(&a), Some("Ship"), T0 + 30).expect("a new phase");
    let last = runs.get(id).expect("the run").phases.last().map(|phase| (phase.title.clone(), phase.step));
    assert_eq!(last, Some(("Ship".to_string(), Step::Running)));
    // After the last there is nothing that waits: the agent names a phase or ends the run.
    assert_eq!(runs.phase(None, Some(&a), None, T0 + 40), Err(Refusal::NoNext(id)));
}

#[test]
fn a_run_has_at_most_so_many_phases_and_a_run_that_is_not_at_work_has_no_phase_to_move() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let full: Vec<String> = (0..MOST_PHASES).map(|at| format!("p{at}")).collect();
    let id = runs.start(&a, "Wide", &full, T0).expect("a run");
    assert_eq!(runs.phase(None, Some(&a), Some("one more"), T0 + 1), Err(Refusal::TooManyPhases));
    assert_eq!(runs.get(id).expect("the run").phases.len(), MOST_PHASES);
    runs.finish(None, Some(&a), Close::Stopped, None, T0 + 2).expect("it stops");
    assert_eq!(runs.phase(None, Some(&a), None, T0 + 3), Err(Refusal::NotWorking { id, state: State::Stopped }));
}

// ---- the end --------------------------------------------------------------------------------------------------------------------

#[test]
fn a_run_ends_done_failed_or_stopped_once_and_the_words_it_ends_with_are_kept_plain() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan", "Build"]);
    runs.phase(None, Some(&a), None, T0 + 10).expect("on");
    runs.finish(None, Some(&a), Close::Done, Some("shipped\nall of it"), T0 + 20).expect("done");
    let run = runs.get(id).expect("the run");
    assert_eq!((run.state, run.ended, run.said.as_deref()), (State::Done, Some(T0 + 20), Some("shipped all of it")));
    assert_eq!(steps(&runs, id), [Step::Done, Step::Done], "the phase at work is done with a run that is done");
    assert_eq!(runs.finish(None, Some(&a), Close::Failed, None, T0 + 30), Err(Refusal::NotWorking { id, state: State::Done }), "an end is final");

    let again = started(&mut runs, &a, "Second", &["Only"]);
    runs.finish(None, Some(&a), Close::Failed, Some("the build failed"), T0 + 40).expect("failed");
    assert_eq!(steps(&runs, again), [Step::Running], "a phase that was at work when the run failed is where it stopped");
    assert_eq!(runs.get(again).expect("the run").phases[0].ended, Some(T0 + 40));
    assert_eq!(runs.get(again).expect("the run").state, State::Failed);
}

#[test]
fn a_person_with_no_pane_may_end_any_run_by_its_number_and_an_agent_only_its_own() {
    let (mut runs, a, b) = (Runs::default(), lead(1, "mgr-1"), lead(2, "mgr-2"));
    let id = started(&mut runs, &a, "Release", &[]);
    assert_eq!(runs.finish(Some(id), Some(&b), Close::Stopped, None, T0 + 1), Err(Refusal::NotYours(id)));
    assert_eq!(runs.finish(None, None, Close::Stopped, None, T0 + 1), Err(Refusal::NoRun), "a person says which run");
    assert_eq!(runs.finish(Some(99), None, Close::Stopped, None, T0 + 1), Err(Refusal::NoSuch(99)));
    assert_eq!(runs.finish(Some(id), None, Close::Stopped, None, T0 + 2), Ok(id));
    assert_eq!(runs.get(id).expect("the run").state, State::Stopped);
}

#[test]
fn an_agent_that_names_no_run_is_taken_to_mean_its_newest_that_fits_and_is_told_what_is_wrong_with_it() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    assert_eq!(runs.phase(None, Some(&a), None, T0), Err(Refusal::NoRun), "an agent that never started a run has none");
    let first = started(&mut runs, &a, "First", &["A", "B"]);
    runs.finish(None, Some(&a), Close::Done, None, T0 + 1).expect("done");
    // Its newest is over: the word says so and does not say that there is none.
    assert_eq!(runs.phase(None, Some(&a), None, T0 + 2), Err(Refusal::NotWorking { id: first, state: State::Done }));
    let second = started(&mut runs, &a, "Second", &["A", "B"]);
    assert_eq!(runs.phase(None, Some(&a), None, T0 + 3), Ok(second), "the one that works is the one");
}

// ---- taking a run up again ------------------------------------------------------------------------------------------------------

#[test]
fn what_a_restart_interrupted_is_taken_up_again_in_the_phase_it_was_in_by_the_agent_with_the_same_session() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan", "Build", "Review"]);
    runs.phase(None, Some(&a), None, T0 + 10).expect("on");
    assert_eq!(runs.start_over(T0 + 100), 1, "one run was interrupted");
    let run = runs.get(id).expect("the run");
    assert_eq!((run.state, run.here), (State::Interrupted, false));
    assert_eq!(steps(&runs, id), [Step::Done, Step::Running, Step::Waiting], "the phase that was at work stays the one");
    // The agent is in another pane now: it is found by its session, not by the number.
    let back = lead(7, "mgr-1");
    assert_eq!(runs.phase(None, Some(&back), None, T0 + 110), Err(Refusal::NotWorking { id, state: State::Interrupted }), "it takes the run up first");
    assert_eq!(runs.resume(None, &back, T0 + 120), Ok(id));
    let run = runs.get(id).expect("the run");
    assert_eq!((run.state, run.here, run.since, run.lead.pane, run.ended), (State::Running, true, T0 + 120, 7, None));
    assert_eq!(steps(&runs, id), [Step::Done, Step::Running, Step::Waiting]);
    assert!(runs.phase(None, Some(&back), None, T0 + 130).is_ok(), "and moves it on");
}

#[test]
fn an_agent_with_another_session_does_not_take_a_run_by_the_pane_number_that_a_restart_made_stale() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &[]);
    runs.start_over(T0 + 100);
    let stranger = lead(1, "mgr-other");
    assert_eq!(runs.resume(None, &stranger, T0 + 110), Err(Refusal::NoRun), "the same pane number is no proof of the same agent");
    assert_eq!(runs.finish(Some(id), Some(&stranger), Close::Stopped, None, T0 + 110), Err(Refusal::NotYours(id)));
    // One that is told the number may take over what a restart interrupted: the agent that worked it is gone, which is what interrupted it.
    assert_eq!(runs.resume(Some(id), &stranger, T0 + 120), Ok(id));
    assert_eq!(runs.get(id).expect("the run").lead.session.as_deref(), Some("mgr-other"));
    // But a run that is at work is that agent's own, whatever number is said.
    assert_eq!(runs.resume(Some(id), &lead(3, "mgr-third"), T0 + 130), Err(Refusal::NotYours(id)));
}

#[test]
fn a_run_that_was_stopped_or_failed_may_be_taken_up_again_by_its_own_agent_only_and_a_run_that_is_done_not_at_all() {
    let (mut runs, a, b) = (Runs::default(), lead(1, "mgr-1"), lead(2, "mgr-2"));
    let stopped = started(&mut runs, &a, "Stopped", &["A", "B"]);
    runs.finish(None, Some(&a), Close::Stopped, None, T0 + 1).expect("stopped");
    assert_eq!(runs.resume(Some(stopped), &b, T0 + 2), Err(Refusal::NotYours(stopped)), "a run that was stopped is its agent's alone");
    assert_eq!(runs.resume(None, &a, T0 + 3), Ok(stopped));
    assert_eq!(steps(&runs, stopped), [Step::Running, Step::Waiting]);
    runs.finish(None, Some(&a), Close::Done, None, T0 + 4).expect("done");
    assert_eq!(runs.resume(None, &a, T0 + 5), Err(Refusal::NotResumable { id: stopped, state: State::Done }));
    // A run that failed is taken up again too, and what it ended with is not what it is any more.
    let failed = started(&mut runs, &a, "Failed", &["A", "B"]);
    runs.phase(None, Some(&a), None, T0 + 6).expect("on");
    runs.finish(None, Some(&a), Close::Failed, Some("it broke"), T0 + 7).expect("failed");
    assert_eq!(runs.resume(None, &a, T0 + 8), Ok(failed));
    let run = runs.get(failed).expect("the run");
    assert_eq!((run.state, run.said.clone(), run.ended), (State::Running, None, None), "what it ended with is not what it is");
}

#[test]
fn an_agent_that_works_a_run_does_not_take_up_a_second_and_one_with_no_pane_takes_up_none() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let old = started(&mut runs, &a, "Old", &[]);
    runs.start_over(T0 + 10);
    let now = lead(4, "mgr-1");
    let fresh = started(&mut runs, &now, "Fresh", &[]);
    assert_eq!(runs.resume(Some(old), &now, T0 + 20), Err(Refusal::Busy { id: fresh, title: "Fresh".into() }));
    assert_eq!(runs.apply(&WorkflowVerb::Start { title: "x".into(), phases: Vec::new() }, None, T0), Err(Refusal::NoLead));
    assert_eq!(runs.apply(&WorkflowVerb::Resume { id: Some(old) }, None, T0), Err(Refusal::NoLead));
}

// ---- the file ------------------------------------------------------------------------------------------------------------------

#[test]
fn what_is_kept_comes_back_interrupted_with_its_open_helpers_lost() {
    let dir = scratch::fresh("workflow-keep");
    let path = dir.join(FILE);
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan", "Build"]);
    runs.phase(None, Some(&a), None, T0 + 10).expect("on");
    let mut lineage = Lineage::default();
    let kin = kin_under(&mut lineage, 5, &a, "builder", T0 + 11);
    assert!(runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 12));
    runs.save(&path).expect("it is written");

    let (back, read) = Runs::load(&path, T0 + 500);
    assert_eq!(read, lineage::Read::Whole);
    let run = back.get(id).expect("the run");
    assert_eq!((run.state, run.here, run.title.as_str()), (State::Interrupted, false, "Release"));
    assert_eq!(run.calls.len(), 1);
    assert_eq!((run.calls[0].kin, run.calls[0].ended), (kin, Some(Ended { how: End::Lost, at: T0 + 500 })));
    assert_eq!(steps(&back, id), [Step::Done, Step::Running]);
    // The next run is numbered after the ones that the file had, also when they are all gone from it.
    let mut back = back;
    assert_eq!(back.start(&lead(9, "mgr-new"), "Next", &[], T0 + 600), Ok(id + 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_missing_empty_damaged_or_newer_is_read_as_no_runs_and_what_is_not_ours_is_kept_beside() {
    let dir = scratch::fresh("workflow-files");
    let path = dir.join(FILE);
    assert_eq!(Runs::load(&path, T0).1, lineage::Read::Missing);
    std::fs::write(&path, b"  \n").expect("a file of blanks");
    assert_eq!(Runs::load(&path, T0).1, lineage::Read::Missing, "a file of blanks says nothing");
    let beside = dir.join(format!("{FILE}.bad"));
    assert!(!beside.exists());

    std::fs::write(&path, b"{\"version\":1,\"runs\":[{\"id\":").expect("a file cut in the middle");
    let (runs, read) = Runs::load(&path, T0);
    assert_eq!((runs.runs().len(), read), (0, lineage::Read::Damaged));
    assert!(beside.exists(), "what could not be read is kept, for the next write must not take it away");
    std::fs::remove_file(&beside).expect("cleared");

    std::fs::write(&path, br#"{"version":99,"next":5,"runs":[]}"#).expect("a newer file");
    let (runs, read) = Runs::load(&path, T0);
    assert_eq!((runs.runs().len(), read), (0, lineage::Read::Newer(99)));
    assert!(beside.exists());

    std::fs::write(&path, br#"{"runs":[]}"#).expect("a file with no version");
    assert_eq!(Runs::load(&path, T0).1, lineage::Read::Damaged, "a file that does not say its shape is not trusted");
    std::fs::create_dir_all(dir.join("folder")).expect("a folder");
    assert_eq!(Runs::load(&dir.join("folder"), T0).1, lineage::Read::Damaged, "a folder where the file should be");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_a_person_edited_is_made_as_safe_as_what_is_said_at_the_command_line() {
    let dir = scratch::fresh("workflow-edited");
    let path = dir.join(FILE);
    let long = "я".repeat(5000);
    let phases: Vec<serde_json::Value> = (0..40).map(|at| serde_json::json!({ "title": format!("p{at}\n{long}"), "step": "waiting" })).collect();
    let calls: Vec<serde_json::Value> = (0..100).map(|at| serde_json::json!({ "kin": at, "name": long, "began": 5, "phase": 99 })).collect();
    let file = serde_json::json!({
        "version": 1,
        "next": 0,
        "runs": [{ "id": 7, "title": format!("a\u{7}b\n{long}"), "lead": { "pane": 1, "session": "../../etc", "folder": "a\u{0}b" }, "state": "running", "phases": phases, "calls": calls, "began": 5, "said": long }],
    });
    std::fs::write(&path, file.to_string()).expect("the file");
    let (runs, read) = Runs::load(&path, T0);
    assert_eq!(read, lineage::Read::Whole);
    let run = runs.get(7).expect("the run");
    assert!(run.title.chars().count() <= MOST_TITLE && !run.title.chars().any(char::is_control), "{:?}", run.title);
    assert_eq!((run.phases.len(), run.calls.len()), (MOST_PHASES, MOST_CALLS));
    assert!(run.phases.iter().all(|phase| phase.title.chars().count() <= MOST_PHASE && !phase.title.contains('\n')));
    assert!(run.calls.iter().all(|call| call.name.chars().count() <= lineage::MOST_NAME && call.phase.is_none()), "a phase that is not one of the run's is no phase");
    assert_eq!((run.lead.session.clone(), run.lead.folder.clone()), (None, None), "a session that cannot be typed and a folder with a NUL are not kept");
    assert!(run.said.as_deref().is_some_and(|said| said.chars().count() <= lineage::MOST_SAID));
    let mut runs = runs;
    assert_eq!(runs.start(&lead(2, "mgr-2"), "After", &[], T0 + 1), Ok(8), "the next number is after the highest that the file has, whatever `next` says");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- how many are kept ----------------------------------------------------------------------------------------------------------

#[test]
fn the_oldest_that_are_over_go_first_and_a_run_that_works_is_never_dropped_for_its_age() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let open = started(&mut runs, &a, "Long", &[]);
    for at in 0..(MOST_RUNS + 10) as u64 {
        let by = lead(10 + at as u32, &format!("other-{at}"));
        let id = runs.start(&by, "x", &[], T0 + at).expect("a run");
        runs.finish(Some(id), Some(&by), Close::Done, None, T0 + at).expect("done");
    }
    assert_eq!(runs.runs().len(), MOST_RUNS);
    assert!(runs.get(open).is_some(), "the run that works is kept before any that is over");
    let ids: Vec<u64> = runs.runs().iter().map(|run| run.id).collect();
    assert!(ids.contains(&(MOST_RUNS as u64 + 10 + 1)), "the newest are the ones that stay: {ids:?}");
    assert!(!ids.contains(&2), "and the oldest of those that are over are the ones that go: {ids:?}");
    runs.prune(T0 + KEPT_FOR + 1000);
    assert_eq!(runs.runs().iter().map(|run| run.id).collect::<Vec<_>>(), [open], "a run that is over and old goes; one that works stays");
}

#[test]
fn a_run_that_waits_to_be_taken_up_again_is_kept_for_thirty_days_and_then_let_go() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &[]);
    runs.start_over(T0 + 10);
    runs.prune(T0 + 10 + KEPT_FOR - 1);
    assert!(runs.get(id).is_some());
    runs.prune(T0 + 10 + KEPT_FOR + 1);
    assert!(runs.get(id).is_none(), "nobody came back to it in a month");
}

// ---- the helpers ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_helpers_that_begin_while_a_run_works_are_its_calls_each_in_the_phase_that_was_at_work() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan", "Build"]);
    let mut lineage = Lineage::default();
    let lives = |_: &Run| Some(a.clone());
    let planner = kin_under(&mut lineage, 5, &a, "planner", T0 + 5);
    assert!(runs.sync(&lineage, &lives, T0 + 6));
    runs.phase(None, Some(&a), None, T0 + 10).expect("on");
    let builder = kin_under(&mut lineage, 6, &a, "builder", T0 + 12);
    assert!(runs.sync(&lineage, &lives, T0 + 13));
    let calls: Vec<(u64, Option<usize>)> = runs.get(id).expect("the run").calls.iter().map(|call| (call.kin, call.phase)).collect();
    assert_eq!(calls, [(planner, Some(0)), (builder, Some(1))]);
    assert!(!runs.sync(&lineage, &lives, T0 + 14), "nothing new: nothing to write");
}

#[test]
fn helpers_of_another_agent_from_before_the_run_or_after_it_are_not_its_calls() {
    let (mut runs, a, b) = (Runs::default(), lead(1, "mgr-1"), lead(2, "mgr-2"));
    let mut lineage = Lineage::default();
    kin_under(&mut lineage, 4, &a, "before", T0 - 5);
    let id = started(&mut runs, &a, "Release", &[]);
    kin_under(&mut lineage, 5, &b, "somebody else's", T0 + 1);
    let mine = kin_under(&mut lineage, 6, &a, "mine", T0 + 2);
    let lives = |run: &Run| Some(if run.lead.session.as_deref() == Some("mgr-1") { a.clone() } else { b.clone() });
    runs.sync(&lineage, &lives, T0 + 3);
    assert_eq!(runs.get(id).expect("the run").calls.iter().map(|call| call.kin).collect::<Vec<_>>(), [mine]);
    runs.finish(None, Some(&a), Close::Done, None, T0 + 4).expect("done");
    kin_under(&mut lineage, 7, &a, "after", T0 + 5);
    runs.sync(&lineage, &lives, T0 + 6);
    assert_eq!(runs.get(id).expect("the run").calls.len(), 1, "a run that is over takes no more");
}

#[test]
fn a_run_taken_up_again_is_given_only_the_helpers_that_begin_after_it() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &["Plan"]);
    let mut lineage = Lineage::default();
    let first = kin_under(&mut lineage, 5, &a, "first", T0 + 1);
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 2);
    runs.start_over(T0 + 100);
    let back = lead(9, "mgr-1");
    runs.resume(None, &back, T0 + 110).expect("up again");
    let second = kin_under(&mut lineage, 10, &back, "second", T0 + 120);
    runs.sync(&lineage, &|_: &Run| Some(back.clone()), T0 + 121);
    let calls: Vec<(u64, Option<End>)> = runs.get(id).expect("the run").calls.iter().map(|call| (call.kin, call.ended.map(|ended| ended.how))).collect();
    assert_eq!(calls, [(first, Some(End::Lost)), (second, None)], "the first was lost with the restart, and is not given again");
}

#[test]
fn how_a_helper_ended_is_read_from_the_lineage_once_and_never_taken_back() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &[]);
    let mut lineage = Lineage::default();
    kin_under(&mut lineage, 5, &a, "builder", T0 + 1);
    let lives = |_: &Run| Some(a.clone());
    runs.sync(&lineage, &lives, T0 + 2);
    assert!(runs.get(id).expect("the run").calls[0].ended.is_none());
    lineage.said(5, "all green");
    assert!(lineage.end(5, false, Some(0), T0 + 20));
    assert!(runs.sync(&lineage, &lives, T0 + 21));
    let call = runs.get(id).expect("the run").calls[0].clone();
    assert_eq!(call.ended, lineage.kin()[0].ended);
    assert!(call.ended.is_some_and(|ended| ended.at == T0 + 20));
    assert_eq!(call.said.as_deref(), Some("all green"));
    assert!(!runs.sync(&lineage, &lives, T0 + 22));
    // An entry that the lineage lost while the helper was open leaves it lost, and a later look does not change what was recorded.
    let mut gone = Runs::default();
    let again = started(&mut gone, &a, "Again", &[]);
    let mut open = Lineage::default();
    kin_under(&mut open, 5, &a, "builder", T0 + 31);
    gone.sync(&open, &lives, T0 + 32);
    assert_eq!(gone.get(again).expect("the run").calls.len(), 1);
    assert!(gone.get(again).expect("the run").calls[0].ended.is_none());
    assert!(gone.sync(&Lineage::default(), &lives, T0 + 40));
    assert_eq!(gone.get(again).expect("the run").calls[0].ended, Some(Ended { how: End::Lost, at: T0 + 40 }));
    gone.sync(&open, &lives, T0 + 41);
    assert_eq!(gone.get(again).expect("the run").calls[0].ended, Some(Ended { how: End::Lost, at: T0 + 40 }), "lost stays lost");
}

#[test]
fn no_more_helpers_are_kept_than_a_run_has_room_for() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Swarm", &[]);
    let mut lineage = Lineage::default();
    for pane in 0..(MOST_CALLS as u32 + 20) {
        kin_under(&mut lineage, 100 + pane, &a, &format!("h{pane}"), T0 + 1 + u64::from(pane));
    }
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 500);
    let calls = &runs.get(id).expect("the run").calls;
    assert_eq!(calls.len(), MOST_CALLS);
    assert_eq!(calls[0].name, "h0", "the first helpers are the ones kept");
}

// ---- where the agent is ---------------------------------------------------------------------------------------------------------

#[test]
fn a_run_whose_agent_is_in_no_pane_is_interrupted_after_a_few_seconds_with_its_open_helpers_lost() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release", &[]);
    let mut lineage = Lineage::default();
    kin_under(&mut lineage, 5, &a, "builder", T0 + 1);
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 2);
    let nowhere = |_: &Run| None;
    assert!(!runs.sync(&lineage, &nowhere, T0 + 30), "a pane that is being replaced is not a reason: the run waits a few seconds");
    assert_eq!(runs.get(id).expect("the run").state, State::Running);
    // The agent is back in a pane for a moment: the wait starts over.
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 32);
    assert!(!runs.sync(&lineage, &nowhere, T0 + 34));
    assert!(runs.sync(&lineage, &nowhere, T0 + 34 + GONE_FOR));
    let run = runs.get(id).expect("the run");
    assert_eq!((run.state, run.here), (State::Interrupted, false));
    assert_eq!(run.calls[0].ended, Some(Ended { how: End::Lost, at: T0 + 34 + GONE_FOR }));
    assert!(!runs.sync(&lineage, &nowhere, T0 + 100), "once is enough");
}

#[test]
fn what_a_pane_comes_to_say_of_its_agent_is_learned_and_what_was_said_is_not_taken_back() {
    let mut runs = Runs::default();
    let id = started(&mut runs, &bare(1), "Release", &[]);
    assert_eq!(runs.get(id).expect("the run").lead.session, None, "the agent had said no session when it started the run");
    let lineage = Lineage::default();
    let said = Lead { pane: 3, agent: Some("claude".into()), session: Some("mgr-1".into()), folder: Some("/work".into()) };
    assert!(runs.sync(&lineage, &|_: &Run| Some(said.clone()), T0 + 1));
    let run = runs.get(id).expect("the run");
    assert_eq!((run.lead.session.as_deref(), run.lead.pane), (Some("mgr-1"), 3), "the session is learned, and the pane that the agent is in now is followed");
    let other = Lead { pane: 3, session: Some("mgr-2".into()), ..said.clone() };
    runs.sync(&lineage, &|_: &Run| Some(other.clone()), T0 + 2);
    assert_eq!(runs.get(id).expect("the run").lead.session.as_deref(), Some("mgr-1"), "a session that was learned is not changed by what a pane says later");
}

#[test]
fn a_helper_is_the_runs_by_the_pane_while_the_agent_has_no_session_and_the_run_is_of_this_server() {
    let (mut runs, bare_lead) = (Runs::default(), bare(1));
    let id = started(&mut runs, &bare_lead, "Release", &[]);
    let mut lineage = Lineage::default();
    let mine = kin_under(&mut lineage, 5, &bare_lead, "mine", T0 + 1);
    kin_under(&mut lineage, 6, &bare(2), "other pane", T0 + 1);
    runs.sync(&lineage, &|_: &Run| Some(bare_lead.clone()), T0 + 2);
    assert_eq!(runs.get(id).expect("the run").calls.iter().map(|call| call.kin).collect::<Vec<_>>(), [mine]);
}

// ---- what a command does ---------------------------------------------------------------------------------------------------------

#[test]
fn apply_does_what_the_verb_says_and_tells_which_run_and_whether_anything_changed() {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let start = WorkflowVerb::Start { title: "Release".into(), phases: names(&["Plan", "Build"]) };
    let applied = runs.apply(&start, Some(&a), T0).expect("a run");
    assert_eq!(applied, Applied { id: Some(1), changed: true });
    for (verb, changed) in [
        (WorkflowVerb::Status { id: None }, false),
        (WorkflowVerb::Status { id: Some(1) }, false),
        (WorkflowVerb::Phase { id: None, to: None }, true),
        (WorkflowVerb::Done { id: None, said: Some("fine".into()) }, true),
    ] {
        let applied = runs.apply(&verb, Some(&a), T0 + 1).unwrap_or_else(|refusal| panic!("{verb:?}: {refusal:?}"));
        assert_eq!(applied, Applied { id: Some(1), changed }, "{verb:?}");
    }
    assert_eq!(runs.apply(&WorkflowVerb::List, None, T0 + 2), Ok(Applied { id: None, changed: false }));
    assert_eq!(runs.apply(&WorkflowVerb::Watch, None, T0 + 2), Ok(Applied { id: None, changed: false }));
    assert_eq!(runs.apply(&WorkflowVerb::Status { id: Some(9) }, None, T0 + 2), Err(Refusal::NoSuch(9)));
    assert_eq!(runs.apply(&WorkflowVerb::Status { id: None }, None, T0 + 2), Ok(Applied { id: Some(1), changed: false }), "a person is told the newest of all");
    assert_eq!(runs.apply(&WorkflowVerb::Status { id: None }, Some(&lead(2, "mgr-2")), T0 + 2), Err(Refusal::NoRun), "an agent is told of its own");
    let mut none = Runs::default();
    assert_eq!(none.apply(&WorkflowVerb::Status { id: None }, None, T0), Err(Refusal::NoRun));
}

#[test]
fn a_list_is_the_newest_first_the_agents_own_and_the_runs_that_wait_for_one_to_take_them_up() {
    let (mut runs, a, b) = (Runs::default(), lead(1, "mgr-1"), lead(2, "mgr-2"));
    let mine = started(&mut runs, &a, "Mine", &[]);
    runs.finish(None, Some(&a), Close::Done, None, T0 + 1).expect("done");
    let others = started(&mut runs, &b, "Theirs", &[]);
    let waiting = started(&mut runs, &lead(3, "mgr-3"), "Waits", &[]);
    runs.start_over(T0 + 50);
    fn ids(runs: &Runs, by: Option<&Lead>) -> Vec<u64> {
        runs.listed(by, 20).iter().map(|run| run.id).collect()
    }
    assert_eq!(ids(&runs, None), [waiting, others, mine], "a person is told all of them, the newest first");
    assert_eq!(ids(&runs, Some(&a)), [waiting, others, mine], "an agent whose run is over still sees it, and the runs that were interrupted: it may take one up");
    runs.finish(Some(others), None, Close::Stopped, None, T0 + 60).expect("stopped by the person");
    assert_eq!(ids(&runs, Some(&a)), [waiting, mine], "a run that is stopped is its agent's alone");
    assert_eq!(runs.listed(None, 1).len(), 1, "no more than asked");
}

// ---- what is said of a run --------------------------------------------------------------------------------------------------------

fn told_run() -> WorkflowRun {
    let (mut runs, a) = (Runs::default(), lead(1, "mgr-1"));
    let id = started(&mut runs, &a, "Release 0.2", &["Plan", "Build", "Review"]);
    runs.phase(None, Some(&a), None, T0 + 60).expect("on");
    let mut lineage = Lineage::default();
    kin_under(&mut lineage, 5, &a, "planner", T0 + 10);
    kin_under(&mut lineage, 6, &a, "builder", T0 + 70);
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 71);
    lineage.said(5, "plan written");
    lineage.end(5, false, Some(0), T0 + 65);
    runs.sync(&lineage, &|_: &Run| Some(a.clone()), T0 + 72);
    runs.get(id).expect("the run").told(Some(1), |call| (call.ended.is_none()).then_some(6))
}

#[test]
fn a_run_is_told_with_its_phases_and_helpers_and_the_pane_of_each_that_still_works() {
    let told = told_run();
    assert_eq!((told.id, told.title.as_str(), told.state, told.pane), (1, "Release 0.2", State::Running, Some(1)));
    assert_eq!(told.phases.iter().map(|phase| (phase.title.as_str(), phase.step)).collect::<Vec<_>>(), [("Plan", Step::Done), ("Build", Step::Running), ("Review", Step::Waiting)]);
    assert_eq!(told.calls.len(), 2);
    assert_eq!((told.calls[0].name.as_str(), told.calls[0].pane, told.calls[0].phase, told.calls[0].said.as_deref()), ("planner", None, Some(0), Some("plan written")));
    assert!(told.calls[0].how.is_some());
    assert_eq!((told.calls[1].name.as_str(), told.calls[1].pane, told.calls[1].phase, told.calls[1].how), ("builder", Some(6), Some(1), None));
    assert_eq!(phase_note(&told).as_deref(), Some("Build 2/3"));
    assert_eq!(call_word(&told.calls[1]), "working");
}

#[test]
fn the_words_of_the_command_line_say_the_number_the_state_and_how_far_it_is() {
    let told = told_run();
    assert_eq!(list_text(&[]), "no workflow runs");
    let list = list_text(std::slice::from_ref(&told));
    assert!(list.starts_with("1 ") && list.contains("running") && list.contains("Release 0.2") && list.ends_with("(Build 2/3)"), "{list}");
    let status = status_text(&told, T0 + 125);
    for wanted in ["workflow 1: Release 0.2", "running for 2m", "phase:    Build 2/3", "Plan (done), Build (running), Review (waiting)", "helpers:  2 (1 at work, 1 done, 0 failed or gone)", "planner [Plan]:", "plan written", "builder [Build]: working"] {
        assert!(status.contains(wanted), "{wanted:?} is not in\n{status}");
    }
    let mut over = told.clone();
    over.state = State::Failed;
    over.ended = Some(T0 + 200);
    over.said = Some("the build broke".into());
    let status = status_text(&over, T0 + 300);
    assert!(status.contains("failed after") && status.contains("said:     the build broke"), "{status}");
}

#[test]
fn the_json_of_a_run_has_every_key_whatever_the_run_is() {
    let keys = |run: &WorkflowRun| -> Vec<String> {
        let mut keys: Vec<String> = run_json(run).as_object().expect("an object").keys().cloned().collect();
        keys.sort();
        keys
    };
    let full = told_run();
    let empty = WorkflowRun { id: 3, title: "Nothing".into(), ..WorkflowRun::default() };
    assert_eq!(keys(&full), keys(&empty), "a run with nothing to say has the same keys, null where it has nothing");
    assert_eq!(keys(&full), ["began", "ended", "helpers", "id", "pane", "phase", "phases", "said", "state", "title"]);
    let json = run_json(&full);
    assert_eq!((json["state"].as_str(), json["phase"].as_str(), json["pane"].as_u64()), (Some("running"), Some("Build"), Some(1)));
    assert_eq!(json["helpers"][1]["phase"], "Build");
    assert_eq!(json["helpers"][0]["state"], "done");
    let mut helper_keys: Vec<&String> = json["helpers"][0].as_object().expect("an object").keys().collect();
    helper_keys.sort();
    assert_eq!(helper_keys, ["agent", "name", "pane", "phase", "said", "state"]);
    assert_eq!(run_json(&empty)["phase"], serde_json::Value::Null);
    assert_eq!(run_json(&empty)["ended"], serde_json::Value::Null);
}

#[test]
fn every_refusal_says_in_words_what_to_do_and_a_rule_begins_refused() {
    let all = [
        Refusal::NoTitle,
        Refusal::TooManyPhases,
        Refusal::Busy { id: 3, title: "Release".into() },
        Refusal::NoSuch(3),
        Refusal::NoRun,
        Refusal::NotYours(3),
        Refusal::NotWorking { id: 3, state: State::Interrupted },
        Refusal::NotWorking { id: 3, state: State::Stopped },
        Refusal::NotWorking { id: 3, state: State::Done },
        Refusal::NotResumable { id: 3, state: State::Done },
        Refusal::NoNext(3),
        Refusal::NoLead,
    ];
    for refusal in &all {
        let words = refusal.words();
        assert!(words.contains("workflow"), "{refusal:?}: {words}");
        // The `...` that ends a usage line (`[--phase NAME]...`: the part may be said again) is no full stop.
        assert!(!words.trim_end_matches("...").ends_with('.') && !words.contains('\n'), "{refusal:?}: {words}");
    }
    // A rule is what an agent must not retry around (exit 5); a fault of the question is the agent's own mistake (exit 2).
    let rules: Vec<bool> = all.iter().map(|refusal| refusal.words().starts_with("refused:")).collect();
    assert_eq!(rules, [false, true, true, false, false, true, true, true, true, true, false, false]);
}

#[test]
fn the_words_of_a_state_and_a_step_are_the_ones_the_json_and_the_file_say() {
    for (state, word) in [(State::Running, "running"), (State::Done, "done"), (State::Failed, "failed"), (State::Stopped, "stopped"), (State::Interrupted, "interrupted")] {
        assert_eq!(state.word(), word);
        assert_eq!(serde_json::to_string(&state).expect("json"), format!("\"{word}\""));
    }
    for (step, word) in [(Step::Waiting, "waiting"), (Step::Running, "running"), (Step::Done, "done")] {
        assert_eq!(step.word(), word);
        assert_eq!(serde_json::to_string(&step).expect("json"), format!("\"{word}\""));
    }
    assert_eq!(
        [State::Running, State::Done, State::Failed, State::Stopped, State::Interrupted].map(|state| (state.is_open(), state.is_over(), state.can_resume())),
        [(true, false, false), (false, true, false), (false, true, true), (false, true, true), (true, false, true)],
    );
}
