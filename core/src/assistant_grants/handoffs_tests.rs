//! The door of a handoff as a whole, over the real stores of the assistants and of the tasks, with agents that are only lines in a list: what is shown, what a yes is bound to, what starts and what
//! never does.

use super::guard::GuardedStarter;
use super::handoffs::Revoked;
use super::record::State;
use super::refusal::Refused;
use super::rig::{ACCOUNT, HELD, Reply, Rig, Wants, digest, offered, say_yes, thread_of, work};
use crate::assistant_tasks::dispatch::Dispatched;
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::ports::{AnswerRequest, Failed, FollowUpRequest, Starter};
use crate::assistant_tasks::record::Access;
use crate::assistant_tasks::refusal::Refused as Tasks;
use crate::assistants::lifecycle::Edit;

#[test]
fn a_handoff_is_shown_said_yes_to_and_started_once_with_the_brief_that_was_shown() {
    let rig = Rig::new("path");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    assert!(offer.fresh && offer.by_rule.is_none());
    let preview = offer.preview.clone().expect("a preview to show");
    assert_eq!((preview.access(), preview.executor().agent.as_str(), preview.account()), (Access::Read, "codex", ACCOUNT));
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Proposed);
    assert_eq!(rig.agents.threads(), 0, "offering starts nothing");

    assert!(door.start(&offer.operation, &rig.here()).is_err(), "no yes, no start");
    assert_eq!(rig.agents.threads(), 0);

    let given = say_yes(&rig, &door, &offer).unwrap();
    assert!(given.fresh && given.id == offer.grant);
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Waiting);
    assert_eq!(rig.agents.threads(), 0, "a yes starts nothing by itself");

    let native = thread_of(door.start(&offer.operation, &rig.here()));
    let seen = rig.agents.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].agent.as_str(), seen[0].model.as_deref(), seen[0].access), ("codex", Some("gpt-test"), Access::Read));
    assert_eq!(seen[0].folder, rig.world.root);
    assert!(seen[0].first_message.ends_with(preview.brief()), "what the Thread is given is the brief that was shown");
    assert!(!seen[0].first_message.contains("reviews diffs") && !seen[0].first_message.contains("parent-1"), "nothing of the assistant or of the Thread it speaks in rides along");

    // One yes, one task, one Thread.
    let grant = door.grant_of(&offer.operation).unwrap();
    assert_eq!(grant.id, offer.grant);
    assert_eq!(grant.state, State::Started { native: native.clone(), at: 1_000 });
    assert!(grant.shown.is_none(), "what was shown is let go of once the yes was used");
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.grant.as_deref(), task.child.as_ref().map(|child| child.native.as_str())), (Phase::Running, Some(grant.id.as_str()), Some(native.as_str())));

    // A second start is the same start.
    assert!(matches!(door.start(&offer.operation, &rig.here()), Ok(Dispatched::Already { .. })));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn a_yes_to_a_preview_that_was_not_offered_is_refused_and_nothing_starts() {
    let rig = Rig::new("wrong-digest");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    let refused = door.approve(&offer.operation, &"0".repeat(64), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Changed("what you were shown"));
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Proposed);
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Offered);
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    assert!(rig.world.grants.read().log().iter().any(|entry| entry.code.as_deref() == Some("changed")), "what was refused is in the log, by its code");
}

#[test]
fn a_yes_for_a_task_nobody_offered_is_refused() {
    let rig = Rig::new("no-offer");
    let door = rig.door("run-a");
    let other = OperationId::fresh(|_| false).unwrap();
    assert!(matches!(door.approve(&other, &"0".repeat(64), &rig.here()), Err(Refused::NoGrant)));
    assert!(door.start(&other, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn an_assistant_that_was_changed_after_the_preview_is_given_no_yes() {
    let rig = Rig::new("changed");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    let edit = Edit { role: Some("reviews and rewrites diffs".into()), talks: None, works: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, edit).unwrap();
    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::Standing);
    assert_eq!(rig.agents.threads(), 0);

    // Refresh now withdraws the obsolete proposal as well as revoking the grant. A retry needs a new request and a new preview.
    assert!(door.pending().is_empty());
    assert_eq!(work(&rig, &offer.operation).outcome, Some(Outcome::Withdrawn));
    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::NotWaiting(Phase::Ended.words().to_string()));
    let again = offered(&rig, &door, "press-2");
    assert_ne!(again.operation, offer.operation);
    assert_ne!(again.grant, offer.grant);
    say_yes(&rig, &door, &again).unwrap();
    thread_of(door.start(&again.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn a_yes_to_the_preview_of_one_recipient_is_no_yes_to_another_that_took_its_place() {
    let rig = Rig::new("other-recipient");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    let seat = crate::assistants::record::Seat { agent: "claude".into(), model: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, Edit { role: None, talks: None, works: Some(Some(seat)) }).unwrap();
    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::Standing);
    assert_eq!(rig.agents.threads(), 0);
    assert!(door.pending().is_empty(), "what was shown to say yes to is not listed for a yes any more");
    // A changed recipient now ends the proposal too. The old approval cannot reach the replacement.
    assert_eq!(work(&rig, &offer.operation).outcome, Some(Outcome::Withdrawn));
    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::NotWaiting(Phase::Ended.words().to_string()));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0, "nothing was handed to either");
}

#[test]
fn an_assistant_that_lost_the_project_after_the_yes_starts_nothing() {
    let rig = Rig::new("lost-project");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let project = rig.assistant().allowed[0].project.clone();
    rig.world.people.revoke_project(&rig.world.owner, rig.assistant().revision, &project).unwrap();
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Given), "the yes is not used by a start that was refused");
}

#[test]
fn a_project_that_is_taken_back_withdraws_what_waited_for_a_yes_in_it() {
    let rig = Rig::new("withdraw-project");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    assert_eq!(door.pending().len(), 1);
    assert!(door.withdraw_lost().is_empty(), "nothing is lost while the assistant has the project");

    let project = rig.assistant().allowed[0].project.clone();
    rig.world.people.revoke_project(&rig.world.owner, rig.assistant().revision, &project).unwrap();
    assert_eq!(door.withdraw_lost(), vec![offer.operation.clone()]);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: super::record::Why::Project, .. }));
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(door.pending().is_empty(), "no preview waits for a yes now");
    assert!(say_yes(&rig, &door, &offer).is_err(), "a yes to the preview that was shown is no yes");
    assert_eq!(rig.agents.threads(), 0);
    assert!(door.withdraw_lost().is_empty(), "taking it back twice is the same");
}

#[test]
fn an_assistant_that_is_put_away_has_every_request_that_waited_for_it_withdrawn() {
    let rig = Rig::new("withdraw-put-away");
    let door = rig.door("run-a");
    let asked = offered(&rig, &door, "press-1");
    let said = offered(&rig, &door, "press-2");
    say_yes(&rig, &door, &said).unwrap();
    assert_eq!(work(&rig, &said.operation).phase, Phase::Waiting);

    rig.world.people.archive(&rig.world.owner, rig.assistant().revision).unwrap();
    let taken = door.withdraw_lost();
    assert_eq!(taken.len(), 2, "the one that asked for a yes and the one that was said yes to but not started");
    assert!(taken.contains(&asked.operation) && taken.contains(&said.operation));
    for offer in [&asked, &said] {
        assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: super::record::Why::Owner, .. }));
        let task = work(&rig, &offer.operation);
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
        assert!(door.start(&offer.operation, &rig.here()).is_err());
    }
    assert_eq!(rig.agents.threads(), 0, "nothing was handed over");
}

#[test]
fn work_that_runs_and_a_changed_assistant_are_not_withdrawn_for_a_lost_project_alone() {
    let rig = Rig::new("withdraw-left");
    let door = rig.door("run-a");
    let running = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &running).unwrap();
    thread_of(door.start(&running.operation, &rig.here()));
    let waiting = offered(&rig, &door, "press-2");
    let edit = Edit { role: Some("reviews and rewrites diffs".into()), talks: None, works: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, edit).unwrap();
    assert!(door.withdraw_lost().is_empty(), "a changed assistant is still asked about again when its preview is pressed, not withdrawn");
    assert!(matches!(door.grant_of(&waiting.operation).unwrap().state, State::Offered));

    let project = rig.assistant().allowed[0].project.clone();
    rig.world.people.revoke_project(&rig.world.owner, rig.assistant().revision, &project).unwrap();
    assert_eq!(door.withdraw_lost(), vec![waiting.operation.clone()], "only what waited for a yes is taken back");
    assert_eq!(work(&rig, &running.operation).phase, Phase::Running, "work that runs is left to be stopped");
    assert!(matches!(door.grant_of(&running.operation).unwrap().state, State::Started { .. }));
    assert!(rig.agents.stops().is_empty(), "nothing reaches into a Thread");
}

#[test]
fn an_agent_that_cannot_be_held_to_the_task_is_handed_nothing() {
    let rig = Rig::new("not-held");
    rig.held.cannot("this agent has no mode that keeps it to the project");
    let door = rig.door("run-a");
    let refused = Wants::read(&rig, "press-1").offer(&rig, &door).unwrap_err();
    assert!(matches!(refused, Refused::NotHeld(_)), "{refused}");
    assert!(rig.world.tasks.read().all().is_empty(), "no task was even written down");
    assert!(rig.world.grants.read().grants().is_empty());
}

#[test]
fn a_project_revoked_during_the_final_mode_check_cannot_launch() {
    use super::confine::{Confinement, Held};

    struct Withdraw<'a>(&'a Rig);
    impl Confinement for Withdraw<'_> {
        fn hold(&self, agent: &str, access: Access) -> Held {
            let owner = self.0.assistant();
            self.0.world.people.revoke_project(&owner.id, owner.revision, &owner.allowed[0].project).unwrap();
            self.0.held.hold(agent, access)
        }
    }

    for (tag, approved) in [("withdraw-at-approval", false), ("withdraw-at-start", true)] {
        let rig = Rig::new(tag);
        let door = rig.door("initial");
        let offer = offered(&rig, &door, "request");
        if approved {
            say_yes(&rig, &door, &offer).unwrap();
        }
        let withdraw = Withdraw(&rig);
        let guarded = super::handoffs::Handoffs { confinement: &withdraw, ..door };
        if approved {
            assert!(guarded.start(&offer.operation, &rig.here()).is_err());
        } else {
            assert!(say_yes(&rig, &guarded, &offer).is_err());
            assert_eq!(guarded.grant_of(&offer.operation).unwrap().state, State::Offered);
        }
        assert!(rig.assistant().allowed.is_empty());
        assert!(rig.agents.seen().is_empty());
    }
}

#[test]
fn an_agent_that_is_held_otherwise_at_the_start_than_the_preview_said_is_not_started() {
    let rig = Rig::new("held-otherwise");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    rig.held.can("it begins in a mode that changes files without asking");
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::NotStarted(_))), "{refused}");
    assert!(rig.world.grants.read().log().iter().any(|entry| entry.code.as_deref() == Some("changed")), "the guard says what it refused, by its code");
    assert_eq!(rig.agents.threads(), 0);
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Given);
    rig.held.cannot("the mode of the agent is not known");
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);

    // The words that the person saw hold again, and the same yes is good.
    rig.held.can(HELD);
    thread_of(door.start(&offer.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_replaced_by_a_link_after_the_yes_is_not_handed_over() {
    let rig = Rig::new("swap-after");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/lib.rs".to_string()];
    let offer = wants.offer(&rig, &door).unwrap();
    assert_eq!(offer.preview.as_ref().unwrap().files().len(), 1);
    say_yes(&rig, &door, &offer).unwrap();

    let lib = rig.world.root.join("src/lib.rs");
    std::fs::remove_file(&lib).unwrap();
    crate::os_fs::symlink(rig.world.root.join("src/other.rs"), &lib).unwrap();
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::NotStarted(_))), "{refused}");
    assert!(rig.world.grants.read().log().iter().any(|entry| entry.code.as_deref() == Some("swapped")), "the guard says what it refused, by its code");
    assert_eq!(rig.agents.threads(), 0);
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Given);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_replaced_by_a_link_before_the_yes_is_not_said_yes_to() {
    let rig = Rig::new("swap-before");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/lib.rs".to_string()];
    let offer = wants.offer(&rig, &door).unwrap();
    let outside = rig.world.top.join("outside.txt");
    std::fs::write(&outside, "not in the project\n").unwrap();
    let lib = rig.world.root.join("src/lib.rs");
    std::fs::remove_file(&lib).unwrap();
    crate::os_fs::symlink(&outside, &lib).unwrap();
    let refused = say_yes(&rig, &door, &offer).unwrap_err();
    assert!(matches!(&refused, Refused::Target { path, .. } if path == "src/lib.rs"), "{refused}");
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Offered);
}

#[test]
fn a_second_press_is_the_same_handoff_the_same_yes_and_the_same_thread() {
    let rig = Rig::new("twice");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    let again = offered(&rig, &door, "press-1");
    assert!(!again.fresh);
    assert_eq!((&again.operation, &again.grant), (&first.operation, &first.grant));
    assert_eq!(rig.world.grants.read().grants().len(), 1);
    assert_eq!(rig.world.tasks.read().all().len(), 1);

    assert!(say_yes(&rig, &door, &first).unwrap().fresh);
    let twice = say_yes(&rig, &door, &first).unwrap();
    assert!(!twice.fresh && twice.id == first.grant);

    let native = thread_of(door.start(&first.operation, &rig.here()));
    assert!(matches!(door.start(&first.operation, &rig.here()), Ok(Dispatched::Already { native: same }) if same == native));
    assert_eq!(rig.agents.threads(), 1);
    assert_eq!(rig.agents.seen().len(), 1, "the agent was asked once");
}

#[test]
fn another_preview_of_the_same_task_takes_the_yes_to_the_first_away() {
    let rig = Rig::new("superseded");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &first).unwrap();

    // The same task is offered again, and what holds the agent to it is said in other words now.
    rig.held.can("it begins in a mode that asks before it reads anything");
    let second = offered(&rig, &door, "press-1");
    assert_eq!(second.operation, first.operation);
    assert_ne!(second.grant, first.grant);
    assert_ne!(digest(&second), digest(&first));
    assert!(matches!(door.grant_of(&first.operation).unwrap().state, State::Offered), "the live yes is the newest");

    assert!(door.start(&first.operation, &rig.here()).is_err(), "the yes to the first preview does not carry to the second");
    assert_eq!(say_yes(&rig, &door, &first).unwrap_err(), Refused::Changed("what you were shown"));
    say_yes(&rig, &door, &second).unwrap();
    thread_of(door.start(&first.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn a_yes_that_ran_out_starts_nothing_and_is_asked_for_again() {
    let rig = Rig::new("lapsed");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();

    let later = rig.world.grants.clone().with_clock(|| 1_000 + 25 * 60 * 60);
    let late = rig.door_on(&later, "run-a");
    let refused = late.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::Grant(_))), "{refused}");
    assert_eq!(rig.agents.threads(), 0);
    assert!(matches!(late.approve(&offer.operation, &digest(&offer), &rig.here()), Err(Refused::Lapsed)));

    // The same task is offered again with the time of now, and a yes then is good.
    let again = Wants::read(&rig, "press-1").offer(&rig, &late).unwrap();
    assert_ne!(again.grant, offer.grant);
    late.approve(&again.operation, &digest(&again), &rig.here()).unwrap();
    thread_of(late.start(&again.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn taking_a_yes_back_before_the_start_starts_nothing_and_takes_the_task_back() {
    let rig = Rig::new("revoke-waiting");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    assert_eq!(door.revoke(&offer.grant).unwrap(), Revoked { operation: offer.operation.clone(), withdrawn: true });
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert!(matches!(say_yes(&rig, &door, &offer), Err(Refused::NotWaiting(_))));
    assert_eq!(rig.agents.threads(), 0);
    assert!(door.revoke(&offer.grant).unwrap().withdrawn, "taking it back twice is the same");
}

#[test]
fn taking_a_yes_back_after_the_start_leaves_the_thread_to_be_stopped() {
    let rig = Rig::new("revoke-running");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let native = thread_of(door.start(&offer.operation, &rig.here()));
    let taken = door.revoke(&offer.grant).unwrap();
    assert!(!taken.withdrawn, "a task that works is not called taken back");
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Running);
    assert!(rig.agents.stops().is_empty(), "taking a yes back does not reach into a Thread");

    door.stop(&offer.operation).unwrap();
    assert_eq!(rig.agents.stops(), vec![native]);
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Interrupted);
}

#[test]
fn declining_a_preview_takes_the_task_back_and_a_yes_to_it_is_refused() {
    let rig = Rig::new("decline");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    door.decline(&offer.operation).unwrap();
    assert_eq!(door.grant_of(&offer.operation).unwrap().state.code(), "declined");
    assert!(door.pending().is_empty());
    assert!(matches!(say_yes(&rig, &door, &offer), Err(Refused::NotWaiting(_))));
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Ended);
    door.decline(&offer.operation).unwrap();
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn a_preview_that_waits_is_listed_with_what_a_person_needs_to_say_yes_to_it() {
    let rig = Rig::new("pending");
    let door = rig.door("run-a");
    let one = offered(&rig, &door, "press-1");
    let two = offered(&rig, &door, "press-2");
    say_yes(&rig, &door, &one).unwrap();
    let waiting = door.pending();
    assert_eq!(waiting.len(), 1, "a task that was said yes to is not listed for a yes");
    assert_eq!(waiting[0].operation, two.operation);
    let shown = waiting[0].shown.as_ref().expect("what a person is shown");
    assert_eq!(shown.digest(), digest(&two));
    let agent = crate::vendors::by_key("codex").unwrap().spec().display_name;
    assert_eq!((shown.recipient_name(), shown.agent_name(), shown.host(), shown.account()), ("Reviewer", agent, "", ACCOUNT));
}

#[test]
fn a_start_that_may_have_been_made_is_never_made_again_by_itself() {
    let rig = Rig::new("unproven");
    rig.agents.script([Reply::LostAfter("the connection broke")]);
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::Unproven(_))), "{refused}");
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Uncertain { .. }));
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Uncertain);
    assert_eq!(rig.agents.threads(), 1, "the Thread was made and nobody was told");
    for _ in 0..2 {
        assert!(door.start(&offer.operation, &rig.here()).is_err());
    }
    assert_eq!(rig.agents.seen().len(), 1, "nothing was sent again");
}

#[test]
fn a_start_that_was_refused_for_certain_keeps_the_yes_for_another_try() {
    let rig = Rig::new("refused");
    rig.agents.script([Reply::Nothing("the agent is busy")]);
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::NotStarted(_))), "{refused}");
    let grant = door.grant_of(&offer.operation).unwrap();
    assert_eq!((grant.state, grant.tries), (State::Given, 1));
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Waiting);

    thread_of(door.start(&offer.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
    assert_eq!(rig.agents.seen().len(), 2, "the agent was asked twice and made one Thread");
}

#[test]
fn what_a_thread_is_sent_or_answered_after_the_start_is_not_sent_from_here() {
    let rig = Rig::new("after");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let native = thread_of(door.start(&offer.operation, &rig.here()));

    let guarded = GuardedStarter { inner: &rig.agents, tasks: &rig.world.tasks, people: &rig.world.people, grants: &rig.world.grants, confinement: &rig.held, run: "run-a" };
    let follow = FollowUpRequest { id: &offer.operation, key: "follow-1", host: "", account: ACCOUNT, agent: "codex", native: &native, message: "and read the other folder too" };
    let answer = AnswerRequest { id: &offer.operation, key: "answer-1", host: "", account: ACCOUNT, agent: "codex", native: &native, request: "request-1", text: "yes, go ahead" };
    assert!(matches!(guarded.follow_up(&follow), Err(Failed::Nothing(_))));
    assert!(matches!(guarded.answer(&answer), Err(Failed::Nothing(_))));
    assert_eq!(rig.agents.reached(), (0, 0), "no new words reach a Thread that was handed work");
}

#[test]
fn the_file_of_the_yes_and_its_log_keep_no_words_of_the_task_once_it_was_used() {
    let rig = Rig::new("no-payload");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.statement = "Look at the zebra-crossing handling in src/lib.rs".to_string();
    wants.passages = vec![("notes".to_string(), "the pelican-crossing text".to_string())];
    let offer = wants.offer(&rig, &door).unwrap();
    let log = |rig: &Rig| serde_json::to_string(rig.world.grants.read().log()).unwrap();
    assert!(!log(&rig).contains("zebra") && !log(&rig).contains("pelican") && !log(&rig).contains("Reviewer"), "the log holds ids and codes, never words of a task");
    say_yes(&rig, &door, &offer).unwrap();
    thread_of(door.start(&offer.operation, &rig.here()));

    let kept = std::fs::read_to_string(rig.world.grants_file()).unwrap();
    assert!(!kept.contains("zebra") && !kept.contains("pelican"), "what was shown is not kept once the yes was used");
    let tasks = std::fs::read_to_string(crate::assistant_tasks::file::place_in(&rig.world.top.join("tasks"))).unwrap();
    assert!(!tasks.contains("zebra") && !tasks.contains("pelican"), "and the brief is let go of by the task as well");
    assert!(!log(&rig).contains("zebra") && !log(&rig).contains("Reviewer"));
}

#[test]
fn approval_on_another_account_does_not_leave_a_usable_grant_after_restart() {
    let rig = Rig::new("account-before-approval");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    let mut elsewhere = rig.here();
    elsewhere.account = "other";
    assert!(door.approve(&offer.operation, &digest(&offer), &elsewhere).is_err());
    let next = rig.door("run-b");
    next.restore();
    assert_eq!(next.grant_of(&offer.operation).unwrap().state, State::Offered);
    assert!(next.start(&offer.operation, &rig.here()).is_err());
    assert!(rig.agents.seen().is_empty());
    say_yes(&rig, &next, &offer).unwrap();
    thread_of(next.start(&offer.operation, &rig.here()));
    assert!(matches!(next.start(&offer.operation, &rig.here()), Ok(Dispatched::Already { .. })));
    assert_eq!(rig.agents.seen().len(), 1);
}

#[test]
fn a_recovered_edit_covers_only_its_original_thread_and_grant() {
    let rig = Rig::new("edit-recovery");
    if !super::rig::commit_repo(&rig.world.root) {
        return;
    }
    let door = rig.door("run-a");
    let offer = Wants::edit(&rig, "press-1").offer(&rig, &door).unwrap();
    say_yes(&rig, &door, &offer).unwrap();
    let native = thread_of(door.start(&offer.operation, &rig.here()));
    let task = work(&rig, &offer.operation);
    let next = rig.door("run-b");
    next.restore();
    let grant = next.grant_of(&offer.operation).unwrap();
    assert_eq!(task.child.as_ref().unwrap().native, native);
    assert!(grant.covers(&task, grant.made).is_ok());
    let mut redirected = task.clone();
    redirected.child.as_mut().unwrap().native.push_str("-other");
    assert!(grant.covers(&redirected, grant.made).is_err());
    let mut replaced = task.clone();
    replaced.grant = None;
    assert!(grant.child_of(&replaced).is_err());
    assert!(grant.covers(&replaced, grant.made).is_err());

    next.revoke(&grant.id).unwrap();
    let recovered = rig.door("run-c");
    recovered.restore();
    assert!(recovered.grant_of(&offer.operation).unwrap().covers(&task, grant.made).is_err());
    assert_eq!(rig.agents.threads(), 1);
    recovered.stop(&offer.operation).unwrap();
    assert_eq!(rig.agents.stops(), vec![native]);
}
