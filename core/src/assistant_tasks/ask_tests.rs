//! Questions that the Thread of a task asks and the answers that reach them: a question is shown to the conversation that handed the task out and to no other, an answer reaches the exact request of
//! the Thread that asked or is refused, nothing here ever stands in for a person's yes to a request for access, and a late, closed, foreign or doubled answer changes nothing.

use super::Fault;
use super::answer::{Answered, Raised, Reply as Say};
use super::ask::{MOST_ASKS, MOST_QUESTION, Question};
use super::fakes::{Given, Reply, Rig, Standing};
use super::fixtures::{child, parent};
use super::id::OperationId;
use super::phase::Phase;
use super::record::{AskKind, AskState, Caller, Link};
use super::refusal::Refused;
use super::steer::Actor;

fn say<'a>(id: &'a OperationId, request: &'a str, seq: u32, text: &'a str) -> Say<'a> {
    Say { id, by: Actor::Person, request, seq, text }
}

#[test]
fn a_question_is_written_down_and_shown_to_the_conversation_that_handed_the_task_out() {
    let rig = Rig::new("ask-route");
    let (id, native) = rig.running("press-1");
    let route = rig.asking(&native, "7", AskKind::Question);
    assert_eq!((route.conversation.thread.as_str(), route.task.clone(), route.request.as_str(), route.seq, route.kind), ("parent-1", id.clone(), "7", 1, AskKind::Question));
    assert_eq!(route.text, "Which of the two parsers do you mean?");
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);

    let book = rig.book();
    assert_eq!(book.questions_for(&parent("parent-1")), vec![route]);
    assert!(book.questions_for(&parent("parent-2")).is_empty(), "no other conversation is shown it");
    let own = Caller { host: String::new(), agent: "codex".to_string(), thread: native, binding: None };
    assert!(book.questions_for(&own).is_empty(), "nor is the Thread that asked");
}

#[test]
fn a_duplicate_event_is_one_question_and_an_id_that_is_used_again_is_a_new_one() {
    let rig = Rig::new("ask-again");
    let (id, native) = rig.running("press-1");
    let route = rig.asking(&native, "7", AskKind::Question);
    let ask = Question { request: "7", text: "Which of the two parsers do you mean?", kind: AskKind::Question, until: None };
    assert_eq!(rig.dispatcher("run-b").asked(&child(&native), &ask).unwrap(), Raised::Again(route));
    let replaced = Question { kind: AskKind::Access, ..ask };
    assert!(rig.dispatcher("other").asked(&child(&native), &replaced).is_err());
    let changed = Question { text: "Which other project?", ..ask };
    assert!(rig.dispatcher("other").asked(&child(&native), &changed).is_err());
    assert_eq!(rig.op(&id).asks.len(), 1);

    rig.dispatcher("run-a").answer(&say(&id, "7", 1, "the first one"), &rig.here()).unwrap();
    let newer = rig.asking(&native, "7", AskKind::Question);
    assert_eq!(newer.seq, 2);
    assert_eq!(rig.op(&id).asks.len(), 2);

    let late = rig.dispatcher("run-a").answer(&say(&id, "7", 1, "the second one"), &rig.here()).unwrap_err();
    assert_eq!(late, Refused::Fault(Fault::StaleQuestion), "an answer that carries the number of the older question is late");
    assert_eq!(rig.agents.answers().len(), 1);
}

#[test]
fn an_answer_reaches_the_exact_request_of_the_thread_that_asked_and_no_sibling() {
    let rig = Rig::new("ask-exact");
    let (first, first_thread) = rig.running("press-1");
    let (second, second_thread) = rig.running("press-2");
    rig.asking(&first_thread, "1", AskKind::Question);
    rig.asking(&second_thread, "1", AskKind::Question);

    assert_eq!(rig.dispatcher("run-a").answer(&say(&first, "1", 1, "the first parser"), &rig.here()).unwrap(), Answered::Sent);
    let given = Given { key: first.answer_key(1), native: first_thread.clone(), request: "1".to_string(), text: "the first parser".to_string() };
    assert_eq!(rig.agents.answers(), vec![given]);
    assert_eq!(rig.op(&first).phase, Phase::Running);
    assert!(matches!(&rig.op(&first).asks[0].state, AskState::Answered { by, .. } if by == "person"));

    assert_eq!(rig.op(&second).phase, Phase::NeedsAnswer, "the other task still waits, with the same request id");
    assert!(rig.agents.holds(&second_thread, "1") && !rig.agents.holds(&first_thread, "1"));
    assert_eq!(rig.op(&second).asks[0].state, AskState::Open);
}

#[test]
fn a_reply_that_names_a_request_the_task_did_not_ask_is_refused() {
    let rig = Rig::new("ask-unknown");
    let (asking, native) = rig.running("press-1");
    let (other, _) = rig.running("press-2");
    rig.asking(&native, "5", AskKind::Question);
    let refused = rig.dispatcher("run-a").answer(&say(&asking, "nope", 1, "yes"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::NoQuestion));
    let refused = rig.dispatcher("run-a").answer(&say(&other, "5", 1, "yes"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::NoQuestion), "a request id of another task is not this task's");
    assert!(rig.agents.answers().is_empty());
    assert_eq!(rig.op(&asking).asks[0].state, AskState::Open);
}

#[test]
fn the_conversation_that_handed_the_task_out_may_answer_and_no_other_thread_may() {
    let rig = Rig::new("ask-actors");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    let sibling = parent("parent-2");
    let own = Caller { host: String::new(), agent: "codex".to_string(), thread: native, binding: None };
    for stranger in [&sibling, &own] {
        let reply = Say { id: &id, by: Actor::Parent(stranger), request: "1", seq: 1, text: "the first parser" };
        assert_eq!(rig.dispatcher("run-a").answer(&reply, &rig.here()).unwrap_err(), Refused::ForeignThread);
    }
    assert!(rig.agents.answers().is_empty());
    assert_eq!(rig.op(&id).asks[0].state, AskState::Open);

    let owner = parent("parent-1");
    let reply = Say { id: &id, by: Actor::Parent(&owner), request: "1", seq: 1, text: "the first parser" };
    assert_eq!(rig.dispatcher("run-a").answer(&reply, &rig.here()).unwrap(), Answered::Sent);
    assert!(matches!(&rig.op(&id).asks[0].state, AskState::Answered { by, .. } if by == "assistant"), "the history says who answered");
    let changed = Say { by: Actor::Person, ..reply };
    assert!(rig.dispatcher("next").answer(&changed, &rig.here()).is_err());
    assert_eq!(rig.agents.answers().len(), 1);
}

#[test]
fn a_request_for_access_is_never_answered_through_the_tasks() {
    let rig = Rig::new("ask-access");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "9", AskKind::Access);
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer, "the Thread is blocked until a person approves it");
    assert!(rig.book().questions_for(&parent("parent-1")).is_empty(), "it is not a question for the conversation to answer");
    let approvals = rig.book().approvals_for(&parent("parent-1"));
    assert_eq!((approvals.len(), approvals[0].kind, approvals[0].request.as_str()), (1, AskKind::Access, "9"), "it says where the person is to be sent");
    assert!(rig.book().approvals_for(&parent("parent-2")).is_empty());

    let owner = parent("parent-1");
    for by in [Actor::Person, Actor::Parent(&owner)] {
        let reply = Say { id: &id, by, request: "9", seq: 1, text: "yes, go ahead" };
        assert_eq!(rig.dispatcher("run-a").answer(&reply, &rig.here()).unwrap_err(), Refused::Fault(Fault::AccessAsk));
    }
    rig.authority.refuse("the grant ran out");
    assert_eq!(rig.dispatcher("run-a").answer(&say(&id, "9", 1, "yes"), &rig.here()).unwrap_err(), Refused::Fault(Fault::AccessAsk), "the same words whatever else is true");
    assert!(rig.agents.answers().is_empty() && rig.agents.holds(&native, "9"), "nothing reached the request");
    assert_eq!(rig.op(&id).asks[0].state, AskState::Open);

    // The person approves it in the Thread that asked; the Thread says it is not waiting any more, and the task goes on.
    rig.agents.release(&native, "9");
    rig.dispatcher("run-a").question_closed(&child(&native), "9").unwrap();
    rig.dispatcher("run-a").question_closed(&child(&native), "9").unwrap();
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert!(matches!(task.asks[0].state, AskState::Withdrawn { .. }));
    assert!(rig.book().approvals_for(&parent("parent-1")).is_empty());
}

#[test]
fn the_same_answer_twice_is_given_once_and_another_answer_to_an_answered_question_is_refused() {
    let rig = Rig::new("ask-twice");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    let first = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap();
    let again = rig.dispatcher("run-b").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap();
    assert_eq!((first, again), (Answered::Sent, Answered::Already));
    let other = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the second parser"), &rig.here()).unwrap_err();
    assert_eq!(other, Refused::Fault(Fault::QuestionClosed("it was answered already")));
    assert_eq!(rig.agents.answers().len(), 1);
}

#[test]
fn six_presses_of_one_answer_at_one_moment_give_it_once() {
    let rig = Rig::new("ask-race");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    let answers: Vec<Result<Answered, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(answers.iter().filter(|answer| matches!(answer, Ok(Answered::Sent))).count(), 1, "{answers:?}");
    for answer in &answers {
        assert!(matches!(answer, Ok(_) | Err(Refused::Fault(Fault::Answering { here: true }))), "{answer:?}");
    }
    assert_eq!(rig.agents.answers().len(), 1);
}

#[test]
fn an_answer_that_cannot_be_proven_is_not_given_again_until_a_person_says_what_became_of_it() {
    let rig = Rig::new("ask-unproven");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    rig.agents.script_answer([Reply::LostBefore("the connection broke")]);
    let refused = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::AnswerUnproven(_)), "{refused}");
    assert!(matches!(rig.op(&id).asks[0].state, AskState::Unproven { .. }));
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);

    let again = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(again, Refused::Fault(Fault::AnswerUnproven));
    assert!(rig.agents.answers().is_empty(), "no automatic second try");

    // It did not arrive: the question is open again, and the answer is given under the same key (the first never reached the door).
    rig.dispatcher("run-a").settle_answer(&id, "1", 1, false).unwrap();
    rig.dispatcher("run-a").settle_answer(&id, "1", 1, false).unwrap();
    assert_eq!(rig.op(&id).asks[0].state, AskState::Open);
    assert_eq!(rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap(), Answered::Sent);
    assert_eq!(rig.agents.answers()[0].key, id.answer_key(1));
}

#[test]
fn an_answer_that_arrived_but_was_not_told_is_settled_as_a_person_says() {
    let rig = Rig::new("ask-arrived");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    rig.agents.script_answer([Reply::LostAfter("the connection broke after the answer")]);
    rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(rig.agents.answers().len(), 1, "the request has it");
    rig.dispatcher("run-a").settle_answer(&id, "1", 1, true).unwrap();
    rig.dispatcher("run-a").settle_answer(&id, "1", 1, true).unwrap();
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert!(matches!(task.asks[0].state, AskState::Answered { .. }));
    let wrong = rig.dispatcher("run-a").settle_answer(&id, "1", 1, false).unwrap_err();
    assert!(matches!(wrong, Refused::Fault(Fault::Choice(_))), "{wrong}");
}

#[test]
fn an_answer_that_the_door_refused_leaves_the_question_open_with_a_note() {
    let rig = Rig::new("ask-refused");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    rig.agents.script_answer([Reply::Nothing("the Thread is busy")]);
    let refused = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::NotAnswered("the Thread is busy".to_string()));
    let task = rig.op(&id);
    assert_eq!((task.phase, &task.asks[0].state, task.note.as_deref()), (Phase::NeedsAnswer, &AskState::Open, Some("the Thread is busy")));

    // The Thread was answered in itself in the meantime: it does not wait for the request any more.
    rig.agents.release(&native, "1");
    let refused = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::NotAnswered("the Thread does not wait for that request".to_string()));
    assert!(rig.agents.answers().is_empty());
}

#[test]
fn a_question_that_ran_out_of_time_is_closed_and_a_late_answer_is_refused() {
    let rig = Rig::new("ask-late");
    let (id, native) = rig.running("press-1");
    rig.agents.hold(&native, "1");
    let ask = Question { request: "1", text: "Which of the two parsers do you mean?", kind: AskKind::Question, until: Some(999) };
    assert!(matches!(rig.dispatcher("run-a").asked(&child(&native), &ask).unwrap(), Raised::New(_)));
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);

    let late = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(late, Refused::Fault(Fault::QuestionClosed("it ran out of time")));
    let task = rig.op(&id);
    assert_eq!(task.asks[0].state, AskState::Expired { at: 1_000 });
    assert_eq!(task.phase, Phase::Running, "nothing is waited for any more");
    assert!(rig.agents.answers().is_empty());
}

#[test]
fn the_sweep_closes_only_the_questions_that_are_due() {
    let rig = Rig::new("ask-sweep");
    let (due, due_thread) = rig.running("press-1");
    let (later, later_thread) = rig.running("press-2");
    for (native, until) in [(&due_thread, 1_000), (&later_thread, 1_001)] {
        rig.agents.hold(native, "1");
        let ask = Question { request: "1", text: "Which one?", kind: AskKind::Question, until: Some(until) };
        rig.dispatcher("run-a").asked(&child(native), &ask).unwrap();
    }
    assert_eq!(rig.dispatcher("run-a").expire_questions().unwrap(), vec![due.clone()]);
    assert!(rig.dispatcher("run-a").expire_questions().unwrap().is_empty(), "said once");
    assert_eq!(rig.op(&due).phase, Phase::Running);
    assert_eq!(rig.op(&later).phase, Phase::NeedsAnswer);
    assert_eq!(rig.dispatcher("run-a").answer(&say(&later, "1", 1, "the first parser"), &rig.here()).unwrap(), Answered::Sent, "one in time is answered");
}

#[test]
fn a_question_is_taken_back_when_its_task_is_stopped_or_its_thread_is_gone() {
    let rig = Rig::new("ask-taken-back");
    let (stopped, stopped_thread) = rig.running("press-1");
    let (lost, lost_thread) = rig.running("press-2");
    rig.asking(&stopped_thread, "1", AskKind::Question);
    rig.asking(&lost_thread, "1", AskKind::Access);

    rig.dispatcher("run-a").stop(&stopped, Actor::Person).unwrap();
    rig.agents.set(&lost_thread, Standing::Gone);
    assert_eq!(rig.dispatcher("run-b").restore().unwrap().gone, vec![lost.clone()]);
    for id in [&stopped, &lost] {
        let task = rig.op(id);
        assert_eq!(task.phase, Phase::Interrupted);
        assert!(matches!(task.asks[0].state, AskState::Withdrawn { .. }), "nobody is there to be answered");
    }
    assert!(rig.book().questions_for(&parent("parent-1")).is_empty());
    let refused = rig.dispatcher("run-b").answer(&say(&stopped, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::QuestionClosed("the Thread does not wait for it any more")));
}

#[test]
fn only_the_thread_of_a_task_that_runs_can_ask() {
    let rig = Rig::new("ask-source");
    let (id, native) = rig.running("press-1");
    let ask = Question { request: "1", text: "Which one?", kind: AskKind::Question, until: None };
    assert_eq!(rig.dispatcher("run-a").asked(&child("thread-99"), &ask).unwrap_err(), Refused::NotATasksThread);
    let handed_out_from = Link { host: String::new(), agent: "claude".to_string(), thread: "parent-1".to_string() };
    assert_eq!(rig.dispatcher("run-a").asked(&handed_out_from, &ask).unwrap_err(), Refused::NotATasksThread, "the conversation that handed the task out is not its Thread");

    rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap();
    let refused = rig.dispatcher("run-a").asked(&child(&native), &ask).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Interrupted, .. })), "{refused}");
    assert!(rig.op(&id).asks.is_empty());
}

#[test]
fn a_restart_cuts_short_an_answer_that_was_being_given_and_it_is_left_for_a_person() {
    let rig = Rig::new("ask-restart");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    rig.world.tasks.change(|book, now| book.claim_answer(&id, "run-crashed", "person", "1", 1, "a-digest", now)).unwrap();
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.unanswered, vec![id.clone()]);
    assert!(matches!(rig.op(&id).asks[0].state, AskState::Unproven { .. }));
    assert!(rig.dispatcher("run-b").restore().unwrap().unanswered.is_empty(), "said once");
    let refused = rig.dispatcher("run-b").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::AnswerUnproven));
    rig.dispatcher("run-b").settle_answer(&id, "1", 1, false).unwrap();
    assert_eq!(rig.dispatcher("run-b").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap(), Answered::Sent);
}

#[test]
fn the_questions_a_task_may_have_waiting_are_bounded_and_a_closed_one_makes_room() {
    let rig = Rig::new("ask-bound");
    let (id, native) = rig.running("press-1");
    for n in 1..=MOST_ASKS {
        rig.asking(&native, &format!("r{n}"), AskKind::Question);
    }
    let ask = Question { request: "r-more", text: "One more?", kind: AskKind::Question, until: None };
    let refused = rig.dispatcher("run-a").asked(&child(&native), &ask).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Full { most: MOST_ASKS, .. })), "{refused}");

    rig.dispatcher("run-a").answer(&say(&id, "r1", 1, "the first parser"), &rig.here()).unwrap();
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer, "seven are still waited for");
    rig.agents.hold(&native, "r-more");
    assert!(matches!(rig.dispatcher("run-a").asked(&child(&native), &ask).unwrap(), Raised::New(_)));
    let task = rig.op(&id);
    assert_eq!(task.asks.len(), MOST_ASKS);
    assert!(task.asks.iter().all(|ask| ask.request != "r1"), "the closed one made room");
}

#[test]
fn a_grant_that_was_taken_back_holds_an_answer_before_it_is_marked() {
    let rig = Rig::new("ask-grant");
    let (id, native) = rig.running("press-1");
    rig.asking(&native, "1", AskKind::Question);
    rig.authority.refuse("the grant ran out");
    let refused = rig.dispatcher("run-a").answer(&say(&id, "1", 1, "the first parser"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Grant("the grant ran out".to_string()));
    assert_eq!(rig.op(&id).asks[0].state, AskState::Open);
    assert!(rig.agents.answers().is_empty());
}

#[test]
fn what_an_agent_says_is_kept_as_one_bounded_piece_and_its_request_id_exactly() {
    let rig = Rig::new("ask-clean");
    let (id, native) = rig.running("press-1");
    let long = format!("{}\u{7}{}", "x".repeat(MOST_QUESTION), "y".repeat(500));
    rig.agents.hold(&native, "1");
    let ask = Question { request: "1", text: &long, kind: AskKind::Question, until: None };
    rig.dispatcher("run-a").asked(&child(&native), &ask).unwrap();
    let text = rig.op(&id).asks[0].text.clone();
    assert!(text.len() <= MOST_QUESTION && !text.contains('\u{7}') && text.starts_with("xxx"));

    let odd = Question { request: " 2\n", ..ask };
    let refused = rig.dispatcher("run-a").asked(&child(&native), &odd).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Text(_))), "{refused}");
    assert_eq!(rig.op(&id).asks.len(), 1);
}

#[test]
fn reentry_uses_the_approved_worker_and_does_not_restart_or_resend() {
    use crate::assistants::lifecycle::Edit;
    use crate::assistants::record::Seat;

    let rig = Rig::new("ask-resume-worker");
    let (id, native) = rig.running("invoke-worker");
    let route = rig.asking(&native, "part-a", AskKind::Question);
    let held = rig.op(&id);
    assert_ne!(held.executor.agent, held.caller.agent);
    assert!(held.executor.model.is_some());
    let doors = rig.dispatcher("next");
    assert!(doors.question_folder(&held, &rig.here()).is_ok());

    // Removing an explicit choice must not turn a pending reply into a
    // request for whichever default happens to be selected after restart.
    let set = |model| {
        let works = Seat { agent: held.executor.agent.clone(), model };
        let edit = Edit { works: Some(Some(works)), ..Edit::default() };
        rig.world.people.change(|snapshot, now| snapshot.edit(&rig.world.owner, edit, snapshot.revision(), now)).unwrap();
    };
    set(None);
    let reply = say(&id, &route.request, route.seq, "include the boundary");
    assert!(doors.question_folder(&held, &rig.here()).is_err());
    assert!(doors.answer(&reply, &rig.here()).is_err());
    assert_eq!(rig.op(&id).asks[0].state, AskState::Open);
    assert!(rig.agents.answers().is_empty());

    set(held.executor.model.clone());
    assert_eq!(doors.answer(&reply, &rig.here()).unwrap(), Answered::Sent);
    assert_eq!(rig.dispatcher("again").answer(&reply, &rig.here()).unwrap(), Answered::Already);
    assert_eq!(rig.agents.answers().len(), 1);
    assert_eq!(rig.op(&id).phase, Phase::Running);
    assert_eq!(rig.agents.sessions(), 1);
    assert!(doors.question_folder(&held, &rig.here()).is_err());
}
