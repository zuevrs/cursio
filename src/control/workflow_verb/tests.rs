//! `cursio workflow` as the command line holds it (b2778): what a line asks, what the answer of the server is printed as, the code that a refusal earns, and the JSON held to its shape
//! files. No server is asked: `read` and `printed` are pure, and the server's side is `server_workflow_tests.rs`.

use super::*;
use crate::cli_contract_tests::shapes_tests::conforms;
use crate::testkit::hostile;
use crate::wire::{WorkflowCall, WorkflowPhase, WorkflowRun};
use crate::workflow_run::{Refusal, State, Step};

macro_rules! shape {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../../cli_contract_tests/shapes/", $name, ".json"))).expect($name)
    };
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn asked(line: &str) -> Asked {
    read(&words(line)).unwrap_or_else(|why| panic!("{line}: {why}"))
}

fn refused_with(line: &str) -> String {
    read(&words(line)).expect_err(line)
}

/// A run with everything that a run can have.
fn full_run() -> WorkflowRun {
    let phase = |title: &str, step: Step| WorkflowPhase { title: title.into(), step };
    WorkflowRun {
        id: 3,
        title: "Release 0.2".into(),
        state: State::Running,
        pane: Some(1),
        phases: vec![phase("Plan", Step::Done), phase("Build", Step::Running), phase("Ship", Step::Waiting)],
        calls: vec![
            WorkflowCall { pane: None, name: "planner".into(), agent: Some("claude".into()), phase: Some(0), how: Some(crate::lineage::End::Done), said: Some("plan written".into()) },
            WorkflowCall { pane: Some(5), name: "builder".into(), agent: None, phase: Some(1), how: None, said: None },
        ],
        began: 100,
        ended: None,
        said: None,
    }
}

/// A run that failed, and one with nothing to say.
fn other_runs() -> Vec<WorkflowRun> {
    let failed = WorkflowRun { state: State::Failed, ended: Some(300), said: Some("the build broke".into()), pane: None, ..full_run() };
    let nothing = WorkflowRun { id: 4, title: "Nothing".into(), ..WorkflowRun::default() };
    vec![failed, nothing]
}

fn reply(runs: Vec<WorkflowRun>) -> Reply {
    Reply::Workflow { runs, id: Some(3), now: 460 }
}

// ---- what a line asks -----------------------------------------------------------------------------------------------------------

#[test]
fn start_takes_the_title_and_the_phases_in_the_order_they_were_said_and_the_pane_that_was_named() {
    assert_eq!(
        asked("start Release 0.2 --phase Plan --phase=Build --pane 3"),
        Asked { verb: WorkflowVerb::Start { title: "Release 0.2".into(), phases: vec!["Plan".into(), "Build".into()] }, json: false, pane: Some("3".into()) }
    );
    assert!(asked("start Release --json").json);
    // A title that begins with a dash is said after `--`, as it is for every command of the family.
    let dashed = read(&["start".into(), "--".into(), "-x".into(), "run".into()]).expect("a title");
    assert!(matches!(&dashed.verb, WorkflowVerb::Start { title, .. } if title == "-x run"), "{dashed:?}");
    assert!(refused_with("start").contains("wants a title"));
    assert!(refused_with("start --phase Plan").contains("wants a title"), "phases are not a title");
}

#[test]
fn the_verbs_that_move_a_run_take_some_words_and_an_optional_number() {
    assert_eq!(asked("phase").verb, WorkflowVerb::Phase { id: None, to: None });
    assert_eq!(asked("phase Build").verb, WorkflowVerb::Phase { id: None, to: Some("Build".into()) });
    assert_eq!(asked("phase --id 4 Code review").verb, WorkflowVerb::Phase { id: Some(4), to: Some("Code review".into()) });
    assert_eq!(asked("done").verb, WorkflowVerb::Done { id: None, said: None });
    assert_eq!(asked("done all green, 12 tests --id 2").verb, WorkflowVerb::Done { id: Some(2), said: Some("all green, 12 tests".into()) });
    assert_eq!(asked("fail the build broke").verb, WorkflowVerb::Fail { id: None, said: Some("the build broke".into()) });
}

#[test]
fn a_run_is_named_by_its_number_after_the_verb_or_by_id_and_only_once() {
    assert_eq!(asked("stop").verb, WorkflowVerb::Stop { id: None });
    assert_eq!(asked("stop 3").verb, WorkflowVerb::Stop { id: Some(3) });
    assert_eq!(asked("stop --id 3").verb, WorkflowVerb::Stop { id: Some(3) });
    assert_eq!(asked("resume 2 --pane 7").verb, WorkflowVerb::Resume { id: Some(2) });
    assert_eq!(asked("status 7").verb, WorkflowVerb::Status { id: Some(7) });
    assert_eq!(asked("status --id=7").verb, WorkflowVerb::Status { id: Some(7) });
    assert!(refused_with("stop 3 --id 3").contains("once"));
    assert!(refused_with("stop 1 2").contains("one run"));
    assert!(refused_with("stop soon").contains("not the number of a run"));
    assert!(refused_with("stop 0").contains("not the number of a run"), "numbers begin at 1");
    assert!(refused_with("status --id x").contains("not the number of a run"));
}

#[test]
fn list_takes_nothing_and_the_flags_are_for_the_verbs_that_have_them() {
    assert_eq!(asked("list").verb, WorkflowVerb::List);
    assert_eq!(asked("ls --json").verb, WorkflowVerb::List);
    assert!(refused_with("list now").contains("takes no words"));
    assert!(asked("status --json").json && asked("list --json").json);
    for verb in ["phase", "done", "fail", "stop", "resume"] {
        assert!(refused_with(&format!("{verb} --json")).contains("no --json"), "{verb}");
    }
    assert!(refused_with("phase Build --phase Test").contains("as it starts"));
    assert!(refused_with("status --pane").contains("wants a value"));
}

#[test]
fn a_missing_or_unknown_verb_says_which_there_are() {
    assert!(read(&[]).expect_err("no verb").contains("start, phase, done, fail, stop, resume, status or list"));
    assert!(refused_with("begin Release").starts_with("workflow begin?"));
    for (name, text) in hostile::texts() {
        let said = read(&["start".to_string(), text.clone(), "--phase".to_string(), text]);
        assert!(said.is_ok() || said.is_err(), "{name}");
    }
}

/// The run that a verb is about, as the line named it: the number after the verb or after `--id`.
fn run_of(verb: &WorkflowVerb) -> Option<u64> {
    match verb {
        WorkflowVerb::Phase { id, .. } | WorkflowVerb::Done { id, .. } | WorkflowVerb::Fail { id, .. } => *id,
        WorkflowVerb::Stop { id } | WorkflowVerb::Resume { id } | WorkflowVerb::Status { id } => *id,
        _ => None,
    }
}

/// Every command that `words` tells to type, with the number it names (`cursio workflow stop 7`, `cursio workflow done --id 7`): the line's words after `workflow` and the number.
fn commands_named(words: &str) -> Vec<(Vec<String>, u64)> {
    let tokens: Vec<&str> = words.split_whitespace().collect();
    let mut found = Vec::new();
    for at in 0..tokens.len().saturating_sub(2) {
        // A command in a bracket (`(cursio workflow resume 7 takes it up again ...)`) begins with the bracket on the word.
        if tokens[at].trim_start_matches('(') != "cursio" || tokens[at + 1] != "workflow" {
            continue;
        }
        let bare = |token: &str| token.trim_end_matches([',', ')', '.']).to_string();
        let mut line = vec![bare(tokens[at + 2])];
        let mut number = None;
        for token in &tokens[at + 3..] {
            let token = bare(token);
            if token == "--id" {
                line.push(token);
            } else if let Ok(id) = token.parse::<u64>() {
                line.push(token);
                number = Some(id);
            } else {
                break;
            }
        }
        if let Some(id) = number {
            found.push((line, id));
        }
    }
    found
}

#[test]
fn a_refusal_that_names_a_command_with_a_run_number_names_one_that_reads_as_that_run() {
    // `done 7` is the words `7` of a run that is ended, so that a refusal which said it ended the agent's newest run and wrote `7` as its last words.
    let refusals = [
        Refusal::Busy { id: 7, title: "Release".into() },
        Refusal::NotWorking { id: 7, state: State::Interrupted },
        Refusal::NotWorking { id: 7, state: State::Stopped },
        Refusal::NotWorking { id: 7, state: State::Done },
    ];
    let mut seen = 0;
    for refusal in refusals {
        let words = refusal.words();
        for (line, id) in commands_named(&words) {
            seen += 1;
            let asked = read(&line).unwrap_or_else(|why| panic!("{line:?} in `{words}`: {why}"));
            assert_eq!(run_of(&asked.verb), Some(id), "`cursio workflow {}` in `{words}` is not about run {id}: {:?}", line.join(" "), asked.verb);
        }
    }
    assert!(seen >= 4, "the refusals name the commands that end and take up a run, {seen} found");
}

// ---- what the answer is printed as ----------------------------------------------------------------------------------------------

#[test]
fn start_prints_the_number_of_the_run_and_the_verbs_that_move_it_print_one_line() {
    let verbs = [
        (WorkflowVerb::Start { title: "x".into(), phases: Vec::new() }, "3"),
        (WorkflowVerb::Phase { id: None, to: None }, "workflow 3: phase Build 2/3"),
        (WorkflowVerb::Done { id: None, said: None }, "workflow 3: done"),
        (WorkflowVerb::Fail { id: None, said: None }, "workflow 3: failed"),
        (WorkflowVerb::Stop { id: None }, "workflow 3: stopped"),
        (WorkflowVerb::Resume { id: None }, "workflow 3: running again"),
    ];
    for (verb, line) in verbs {
        assert_eq!(printed(&verb, reply(vec![full_run()]), false), Ok(line.to_string()), "{verb:?}");
    }
    let bare = WorkflowRun { phases: Vec::new(), ..full_run() };
    assert_eq!(printed(&WorkflowVerb::Phase { id: None, to: None }, reply(vec![bare]), false), Ok("workflow 3: no phase is at work".to_string()));
}

#[test]
fn status_and_list_say_where_a_run_stands_in_words_and_in_json() {
    let status = printed(&WorkflowVerb::Status { id: None }, reply(vec![full_run()]), false).expect("words");
    assert!(status.starts_with("workflow 3: Release 0.2\n") && status.contains("phase:    Build 2/3") && status.contains("builder [Build]: working"), "{status}");
    let list = printed(&WorkflowVerb::List, reply(vec![full_run()]), false).expect("words");
    assert!(list.starts_with("3 ") && list.contains("Release 0.2") && list.ends_with("(Build 2/3)"), "{list}");
    assert_eq!(printed(&WorkflowVerb::List, reply(Vec::new()), false), Ok("no workflow runs".to_string()));
    assert_eq!(printed(&WorkflowVerb::List, reply(Vec::new()), true), Ok("[]".to_string()));
}

#[test]
fn a_refusal_is_the_servers_words_and_a_rule_ends_5_while_a_fault_of_the_question_ends_2() {
    let rule = Reply::Error { pane: Some(1), message: "refused: workflow 3 (Release) is still at work for this agent".into() };
    let said = printed(&WorkflowVerb::Start { title: "x".into(), phases: Vec::new() }, rule, false).expect_err("a refusal");
    assert_eq!(crate::control::exit_of(Err(said)), 5);
    let fault = Reply::Error { pane: None, message: "no workflow run 9 (cursio workflow list)".into() };
    let said = printed(&WorkflowVerb::Status { id: Some(9) }, fault, false).expect_err("a fault");
    assert_eq!(crate::control::exit_of(Err(said)), 2);
    assert!(printed(&WorkflowVerb::List, Reply::Ok, false).is_err(), "an answer of another kind is no list");
    assert!(printed(&WorkflowVerb::Status { id: None }, reply(Vec::new()), false).is_err(), "a run that the server did not send is not made up");
}

// ---- the JSON and its shape files -----------------------------------------------------------------------------------------------

fn holds(name: &str, shape: &Value, documents: &[Value]) {
    for document in documents {
        let faults = conforms(shape, document);
        assert!(faults.is_empty(), "cursio {name} --json against shapes/{name}.json: {faults:#?}\nthe document: {document:#}");
    }
}

fn json_of(verb: &WorkflowVerb, runs: Vec<WorkflowRun>) -> Value {
    let text = printed(verb, reply(runs), true).expect("the JSON");
    serde_json::from_str(&text).expect("it is JSON")
}

#[test]
fn the_json_of_start_status_and_list_keeps_its_shape_whatever_the_run_is() {
    let mut runs = other_runs();
    runs.insert(0, full_run());
    let starts: Vec<Value> = runs.iter().map(|run| json_of(&WorkflowVerb::Start { title: "x".into(), phases: Vec::new() }, vec![run.clone()])).collect();
    holds("workflow-start", &shape!("workflow-start"), &starts);
    let statuses: Vec<Value> = runs.iter().map(|run| json_of(&WorkflowVerb::Status { id: None }, vec![run.clone()])).collect();
    holds("workflow-status", &shape!("workflow-status"), &statuses);
    holds("workflow-list", &shape!("workflow-list"), &[json_of(&WorkflowVerb::List, runs.clone()), json_of(&WorkflowVerb::List, Vec::new())]);
    // What the document says is what the server told.
    let full = &statuses[0];
    assert_eq!((full["id"].as_u64(), full["state"].as_str(), full["phase"].as_str(), full["pane"].as_u64()), (Some(3), Some("running"), Some("Build"), Some(1)));
    assert_eq!(full["helpers"][1]["state"], "working");
    assert_eq!(statuses[1]["state"], "failed");
    assert_eq!(statuses[2]["phases"], serde_json::json!([]));
}

// ---- where the command is named -------------------------------------------------------------------------------------------------

#[test]
fn the_command_is_a_pane_verb_with_a_line_of_the_usage_a_bullet_of_the_skill_and_a_row_of_the_completions() {
    assert!(crate::control::run_known("workflow"));
    for sub in ["start", "phase", "done|fail", "stop|resume", "status", "list"] {
        assert!(crate::control::USAGE.contains(&format!("       cursio workflow {sub} ")), "the usage has no line for `workflow {sub}`");
    }
    assert!(crate::control::SKILL_MARKDOWN.contains("`cursio workflow start <title>"), "the skill does not say it");
    assert!(crate::completions::VERBS.iter().any(|verb| verb.name == "workflow"), "the completions have no row for it");
}
