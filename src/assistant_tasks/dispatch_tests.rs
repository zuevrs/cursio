//! Starting a task that was said yes to: what stands in front of a start, what a start is made of, and what it comes to, with stand-ins for every door (`fakes`).

use super::Fault;
use super::dispatch::{Dispatched, Dispatcher, Here};
use super::fakes::{FakeAgents, Reply, Rig};
use super::fixtures::{Case, case, parent};
use super::limits::{Limit, Limits};
use super::phase::{Phase, Reason};
use super::ports::{NoGrants, Unmetered};
use super::record::Access;
use super::refusal::Refused;
use crate::assistants::agent::Part;
use crate::assistants::lifecycle::Edit;
use crate::assistants::record::Seat;
use std::time::Duration;

#[test]
fn nothing_is_started_until_a_grant_covers_the_task() {
    let rig = Rig::new("no-grant");
    let id = rig.proposed("press-1");
    let nobody = NoGrants;
    let asks = Dispatcher { authority: &nobody, ..rig.dispatcher("run-a") };
    let refused = asks.approve(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Grant(_)), "{refused}");
    assert_eq!(rig.op(&id).phase, Phase::Proposed, "a yes that no grant covers is no yes");
    let refused = asks.dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Proposed, .. })), "{refused}");

    // The grant that covered it at the yes may be gone when the start is asked for: nothing is claimed and nothing is started.
    rig.dispatcher("run-a").approve(&id, &rig.here()).unwrap();
    assert_eq!(rig.op(&id).grant.as_deref(), Some("grant-1"));
    rig.authority.refuse("the grant ran out");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Grant("the grant ran out".to_string()));
    let task = rig.op(&id);
    assert_eq!((task.phase, task.attempt), (Phase::Waiting, 0));
    assert!(task.start.is_none());
    assert!(rig.agents.seen().is_empty() && rig.authority.spent().is_empty());
}

#[test]
fn a_dispatcher_that_is_given_no_grants_refuses_every_yes_and_every_start() {
    let rig = Rig::new("sealed");
    let id = rig.waiting("press-1");
    let sealed = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-a");
    let refused = sealed.dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Grant(_)), "{refused}");
    let other = rig.proposed("press-2");
    assert!(matches!(sealed.approve(&other, &rig.here()).unwrap_err(), Refused::Grant(_)));
    assert!(rig.agents.seen().is_empty());
    assert_eq!(rig.op(&id).attempt, 0);
}

#[test]
fn the_grant_is_asked_at_the_yes_and_twice_at_a_start() {
    let rig = Rig::new("checks");
    let id = rig.waiting("press-1");
    assert_eq!(rig.authority.checks(), 1);
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap();
    assert_eq!(rig.authority.checks(), 3, "once when the start is asked for, and again right before the Thread is started");
}

#[test]
fn a_grant_that_is_taken_back_in_the_middle_of_a_start_stops_it_before_the_start() {
    let rig = Rig::new("grant-taken-back");
    let id = rig.waiting("press-1");
    // The yes was the first look, the gate of the start the second, and the last look before the start the third.
    rig.authority.refuse_from(3, "the grant was taken back");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Grant("the grant was taken back".to_string()));
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Waiting);
    assert!(task.start.is_none(), "the try came to nothing for certain, so it is not left marked");
    assert!(task.note.as_deref().is_some_and(|note| note.contains("taken back")));
    assert!(rig.agents.seen().is_empty() && rig.authority.spent().is_empty());
}

#[test]
fn a_task_is_started_through_the_starter_with_its_brief_and_the_key_of_the_try() {
    let rig = Rig::new("start");
    let id = rig.waiting("press-1");
    let got = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap();
    let Dispatched::Started { native, linked } = got else { panic!("it was started now: {got:?}") };
    assert!(linked);

    let seen = rig.agents.seen();
    assert_eq!(seen.len(), 1, "one start, made once, through the starter");
    let ask = &seen[0];
    assert_eq!(ask.key, id.key(1));
    assert_eq!((&ask.id, ask.host.as_str(), ask.account.as_str()), (&id, "", "work"));
    assert_eq!((ask.agent.as_str(), ask.model.as_deref(), ask.access), ("codex", Some("gpt-test"), Access::Read));
    assert_eq!(ask.folder, crate::os_fs::canonical(&rig.world.root).unwrap());
    assert_eq!(ask.name, "Check the parser");
    let carried = crate::handoff::carried_from(&ask.first_message).expect("the first message is the form that a handoff has");
    assert_eq!(carried.from, "Reviewer");
    assert!(ask.first_message.contains("Read src/parser and say whether the error handling is complete."));

    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert_eq!(task.child.as_ref().map(|child| child.native.as_str()), Some(native.as_str()));
    assert!(task.start.is_none() && task.linked);
    assert!(task.packet.text.is_none(), "the brief is in the Thread now, and the task keeps only what it was bound to");
    assert_eq!(rig.authority.spent(), vec![(id.clone(), "grant-1".to_string())]);

    let people = rig.world.read_people();
    let (owner, binding) = people.owner_of_task(id.as_str()).expect("the assistant's own record has the task");
    assert_eq!(owner.id, rig.world.owner);
    assert_eq!(binding.part, Part::Works);
    assert_eq!(binding.tasks[0].native.as_deref(), Some(native.as_str()));
}

#[test]
fn a_delayed_message_belongs_only_to_the_live_attempt_and_its_own_worker() {
    use super::dispatch::awaiting_prompt;
    let rig = Rig::new("deferred-brief");
    rig.agents.script([Reply::Nothing("busy")]);
    let id = rig.waiting("review");
    let digest = rig.op(&id).digest;
    assert!(matches!(rig.dispatcher("first").dispatch(&id, &rig.here()), Err(Refused::NotStarted(_))));
    assert!(!awaiting_prompt(&rig.op(&id), &digest, &id.key(1), "first", None));
    rig.dispatcher("next").dispatch(&id, &rig.here()).unwrap();
    let mut op = rig.op(&id);
    let native = op.child.as_ref().unwrap().native.clone();
    let permits = |task: &super::record::Operation, attempt, child| {
        awaiting_prompt(task, &digest, &id.key(attempt), "next", child)
    };
    assert!(permits(&op, op.attempt, Some(native.as_str())));
    assert!(!permits(&op, op.attempt, None));
    assert!(!permits(&op, op.attempt, Some("other")));
    assert!(!permits(&op, op.attempt - 1, Some(native.as_str())));
    op.round += 1;
    assert!(!permits(&op, op.attempt, Some(native.as_str())));
    op.round = 0;
    op.phase = Phase::Interrupted;
    assert!(!permits(&op, op.attempt, Some(native.as_str())));
}

#[test]
fn a_second_press_on_a_started_task_answers_with_the_same_thread() {
    let rig = Rig::new("second-press");
    let id = rig.waiting("press-1");
    let dispatcher = rig.dispatcher("run-a");
    let Dispatched::Started { native, .. } = dispatcher.dispatch(&id, &rig.here()).unwrap() else { panic!("started") };
    assert_eq!(dispatcher.dispatch(&id, &rig.here()).unwrap(), Dispatched::Already { native: native.clone() });
    // Another run of the program, a restart, asks the same: the Thread is the task's and nothing is started.
    assert_eq!(rig.dispatcher("run-b").dispatch(&id, &rig.here()).unwrap(), Dispatched::Already { native });
    assert_eq!((rig.agents.seen().len(), rig.agents.sessions()), (1, 1));
    assert_eq!(rig.authority.spent().len(), 1, "a grant is used up once");
}

#[test]
fn two_presses_at_one_moment_start_one_thread() {
    let rig = Rig::with("race", FakeAgents::new().slow(Duration::from_millis(80)));
    let id = rig.waiting("press-1");
    let answers: Vec<Result<Dispatched, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| rig.dispatcher("run-a").dispatch(&id, &rig.here()))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let started = answers.iter().filter(|answer| matches!(answer, Ok(Dispatched::Started { .. }))).count();
    assert_eq!(started, 1, "{answers:?}");
    for answer in &answers {
        let fine = matches!(answer, Ok(Dispatched::Started { .. } | Dispatched::Already { .. }) | Err(Refused::Fault(Fault::Starting { here: true })));
        assert!(fine, "a press that did not start it is told that it is started or being started: {answer:?}");
    }
    assert_eq!((rig.agents.seen().len(), rig.agents.sessions()), (1, 1));
    let task = rig.op(&id);
    assert_eq!((task.phase, task.attempt), (Phase::Running, 1));
}

#[test]
fn a_start_that_was_refused_leaves_the_task_waiting_and_the_next_try_has_a_key_of_its_own() {
    let rig = Rig::new("refused");
    rig.agents.script([Reply::Nothing("the agent is not installed")]);
    let id = rig.waiting("press-1");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::NotStarted("the agent is not installed".to_string()));
    let task = rig.op(&id);
    assert_eq!((task.phase, task.attempt), (Phase::Waiting, 1));
    assert!(task.start.is_none());
    assert_eq!(task.note.as_deref(), Some("nothing was started: the agent is not installed"));
    assert!(task.packet.text.is_some(), "the brief is kept for the next try");
    assert_eq!(rig.agents.sessions(), 0);
    assert!(rig.authority.spent().is_empty(), "a grant is not used up by a start that did nothing");

    assert!(matches!(rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));
    let keys: Vec<String> = rig.agents.seen().into_iter().map(|ask| ask.key).collect();
    assert_eq!(keys, vec![id.key(1), id.key(2)]);
    assert!(rig.op(&id).note.is_none());
}

#[test]
fn a_start_without_an_answer_is_never_sent_again() {
    let rig = Rig::new("unproven");
    rig.agents.script([Reply::LostBefore("the connection broke")]);
    let id = rig.waiting("press-1");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Unproven(_)), "{refused}");
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason), (Phase::Uncertain, Some(Reason::StartUnproven)));
    assert!(task.start.is_some(), "the key of the try stays: a look for the Thread is made with it");
    for run in ["run-a", "run-b"] {
        let again = rig.dispatcher(run).dispatch(&id, &rig.here()).unwrap_err();
        assert!(matches!(again, Refused::Fault(Fault::Phase { phase: Phase::Uncertain, .. })), "{again}");
    }
    assert_eq!(rig.agents.seen().len(), 1, "no automatic second launch");
}

#[test]
fn a_start_for_another_computer_is_refused_before_anything_is_claimed() {
    let rig = Rig::new("elsewhere");
    let id = rig.waiting("press-1");
    let other = FakeAgents::on("box");
    let asks = Dispatcher { starter: &other, finder: &other, ..rig.dispatcher("run-a") };
    let refused = asks.dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Elsewhere { approved: String::new(), here: "box".to_string() });
    assert!(refused.to_string().contains("this Computer") && refused.to_string().contains("box"));
    let task = rig.op(&id);
    assert_eq!((task.phase, task.attempt), (Phase::Waiting, 0));
    assert!(other.seen().is_empty());
}

#[test]
fn an_agent_that_is_signed_in_as_another_account_is_not_started() {
    let rig = Rig::new("account");
    let id = rig.waiting("press-1");
    let personal = Here { account: "personal", ..rig.here() };
    let refused = rig.dispatcher("run-a").dispatch(&id, &personal).unwrap_err();
    assert_eq!(refused, Refused::Account { approved: "work".to_string(), now: "personal".to_string() });
    assert_eq!(rig.op(&id).attempt, 0);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_budget_that_is_spent_stops_the_start() {
    let rig = Rig::new("budget");
    let id = rig.waiting("press-1");
    rig.spend.spent("the budget of this folder is spent");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Budget("the budget of this folder is spent".to_string()));
    assert_eq!(rig.op(&id).attempt, 0);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_budget_door_that_is_not_wired_sees_no_budget() {
    let rig = Rig::new("unmetered");
    let id = rig.waiting("press-1");
    rig.spend.spent("the budget of this folder is spent");
    let unmetered = Unmetered;
    let asks = Dispatcher { spend: &unmetered, ..rig.dispatcher("run-a") };
    assert!(matches!(asks.dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));
}

#[test]
fn what_runs_at_once_is_capped_and_the_task_that_is_over_the_cap_is_not_claimed() {
    let rig = Rig::new("caps");
    let (first, second) = (rig.waiting("press-1"), rig.waiting("press-2"));
    let dispatcher = rig.dispatcher_with("run-a", Limits { active: 1, ..Limits::default() });
    assert!(matches!(dispatcher.dispatch(&first, &rig.here()).unwrap(), Dispatched::Started { .. }));
    let refused = dispatcher.dispatch(&second, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::Limit(Limit::Active { most: 1 })));
    let task = rig.op(&second);
    assert_eq!((task.phase, task.attempt), (Phase::Waiting, 0));
    assert!(task.start.is_none());
    assert_eq!(rig.agents.sessions(), 1);
}

#[test]
fn a_change_of_the_agent_or_model_since_the_yes_is_refused() {
    let rig = Rig::new("changed-seat");
    let id = rig.waiting("press-1");
    let works = Seat { agent: "codex".into(), model: Some("gpt-next".into()) };
    let edit = Edit { works: Some(Some(works)), ..Edit::default() };
    rig.world.people.change(|snapshot, now| snapshot.edit(&rig.world.owner, edit, snapshot.revision(), now)).unwrap();
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Changed("the agent or the model that does the work"));
    assert!(refused.to_string().contains("ask for it again"));
    assert_eq!(rig.op(&id).attempt, 0);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn an_assistant_that_is_archived_since_the_yes_starts_nothing() {
    let rig = Rig::new("archived");
    let id = rig.waiting("press-1");
    rig.world.people.archive(&rig.world.owner, rig.world.read_people().revision()).unwrap();
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Assistant(_)), "{refused}");
    assert_eq!(rig.op(&id).attempt, 0);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_thread_that_is_the_parents_own_is_not_taken_for_the_childs() {
    let rig = Rig::new("own-thread");
    // The stand-in names its first Thread `thread-1`: an answer that is the Thread that handed the task out is not a Thread of the task's own.
    let id = rig.waiting_as(&Case { caller: parent("thread-1"), ..case(&rig.world, "press-1") });
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Unproven(_)), "{refused}");
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Uncertain);
    assert!(task.child.is_none() && task.start.is_some());
}

#[test]
fn retry_keeps_the_original_folder_even_if_its_git_pointer_is_copied() {
    use super::fakes::commit_repo;
    use super::fixtures::edits;
    use std::{fs, path::Path};

    let rig = Rig::new("retry-identity");
    assert!(commit_repo(&rig.world.root));
    let id = rig.waiting_as(&edits(&rig.world, "press-1"));
    rig.agents.script([Reply::Nothing("offline")]);
    let start = || rig.dispatcher("run-a").dispatch(&id, &rig.here());
    assert!(matches!(start(), Err(Refused::NotStarted(_))));
    let task = rig.op(&id);
    let place = task.place.as_ref().unwrap();
    let root = Path::new(&place.path);
    let kept = root.with_extension("kept");
    fs::rename(root, &kept).unwrap();
    fs::create_dir(root).unwrap();
    fs::copy(kept.join(".git"), root.join(".git")).unwrap();
    assert!(matches!(start(), Err(Refused::Isolation(_))));
    assert_eq!(rig.agents.seen().len(), 1);
    fs::remove_file(root.join(".git")).unwrap();
    fs::remove_dir(root).unwrap();
    fs::rename(kept, root).unwrap();
    assert!(matches!(start(), Ok(Dispatched::Started { .. })));
    assert_eq!(rig.op(&id).tree, task.tree);
    assert_eq!(rig.agents.seen().len(), 2);
}

#[test]
fn an_edit_result_cannot_return_through_another_tasks_folder() {
    use super::deliver::Ending;
    use super::fakes::commit_repo;
    use super::fixtures::{child, edits};
    use super::phase::Outcome;
    use super::report::End;
    use std::path::Path;

    let rig = Rig::new("return-scope");
    assert!(commit_repo(&rig.world.root));
    let launch = |press| {
        let id = rig.waiting_as(&edits(&rig.world, press));
        rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap();
        rig.op(&id)
    };
    let first = launch("first");
    let other = launch("second");
    let cwd = Path::new(&other.place.as_ref().unwrap().cwd);
    assert!(!super::dispatch::in_scope(&first, cwd, false));
    assert_ne!(first.tree, other.tree);
    let link = child(&first.child.as_ref().unwrap().native);
    let root = Path::new(&first.place.as_ref().unwrap().path);
    let kept = root.with_extension("saved");
    std::fs::rename(root, &kept).unwrap();
    std::fs::create_dir(root).unwrap();
    std::fs::copy(cwd.join(".git"), root.join(".git")).unwrap();
    let end = End { how: Ending::Done, words: "finished" };
    let dispatcher = rig.dispatcher("run-a");
    assert!(dispatcher.finished(&link, &end).unwrap().fresh);
    assert!(!dispatcher.finished(&link, &end).unwrap().fresh);
    assert_eq!(rig.op(&first.id).outcome, Some(Outcome::Blocked));
    assert_eq!(rig.op(&first.id).tree, first.tree);
    assert_eq!(rig.op(&other.id).phase, Phase::Running);
    std::fs::remove_file(root.join(".git")).unwrap();
    std::fs::remove_dir(root).unwrap();
    std::fs::rename(kept, root).unwrap();
    assert!(super::dispatch::in_scope(&first, root, false));
}

#[test]
fn a_delayed_starter_cannot_bind_a_child_to_the_next_attempt() {
    let rig = Rig::new("dispatch-old-reply");
    let id = rig.waiting("first");
    let old = rig.world.tasks.change(|book, now| book.claim(&id, "lost", &Limits::default(), now)).unwrap();
    let before = rig.op(&id);
    let next = rig.dispatcher("next");
    next.restore().unwrap();
    next.reconcile(&id, super::recover::Choice::NotStarted).unwrap();
    rig.world.tasks.change(|book, now| book.claim(&id, "next", &Limits::default(), now)).unwrap();
    let current = rig.op(&id);
    assert!(matches!(next.record(&before, &old.key, "late"), Err(Refused::Fault(Fault::NotClaimed(_)))));
    assert_eq!(rig.op(&id), current);
    assert!(rig.agents.seen().is_empty());
}
