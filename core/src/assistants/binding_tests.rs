//! What ties an assistant to a conversation and to tasks: one binding for each part and Project, and nothing of it carried to another account.

use super::agent::Part;
use super::binding::{Binding, Ended, Identity, MOST_BINDINGS, MOST_TASKS, Mismatch, Retired};
use super::fixtures::{allowed, empty, personal, place, seat, store_at};
use super::id::{AssistantId, BindingId, ProjectId};
use super::record::Draft;
use super::snapshot::Snapshot;
use super::Fault;
use crate::vendors::session_actions::Target;
use std::path::Path;

fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

/// Claude on the account whose folder is called `account`, on this Computer.
fn on(account: &str) -> Identity {
    Identity { host: String::new(), agent: "claude".into(), account: account.into() }
}

/// An assistant that may be used in two Projects, `/work/a` and `/work/b`.
fn in_two_projects(all: &mut Snapshot, name: &str) -> AssistantId {
    all.create(Draft { allowed: vec![allowed("/work/a"), allowed("/work/b")], ..personal(name) }, 1).unwrap()
}

#[test]
fn home_survives_visits_and_falls_back_only_in_the_affected_project() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let (a, b) = (project("/work/a"), project("/work/b"));
    let first = all.bind(&id, Part::Talks, &a, &on("work"), 4).unwrap();
    all.attach_conversation(&id, &first, "first").unwrap();
    let other = all.bind(&id, Part::Talks, &b, &on("work"), 4).unwrap();
    all.attach_conversation(&id, &other, "other").unwrap();
    let second = all.sibling(&id, &first, &a, &on("work"), 4).unwrap();
    all.attach_conversation(&id, &second, "second").unwrap();
    let third = all.sibling(&id, &first, &a, &on("work"), 3).unwrap();
    all.attach_conversation(&id, &third, "third").unwrap();
    for _ in 0..4 {
        all.assistants[0].bindings.rotate_left(1);
        let one = all.get(&id).unwrap();
        assert_eq!(one.home_binding(&a, |_| false).unwrap().id, first);
        assert_eq!(one.home_binding(&a, |tie| tie.id == first).unwrap().id, second);
        assert_eq!(one.home_binding(&b, |_| false).unwrap().id, other);
    }
    all.close_binding(&id, &first, 6).unwrap();
    assert_eq!(all.get(&id).unwrap().home_binding(&a, |_| false).unwrap().id, second);
}

fn ghost_binding() -> BindingId {
    BindingId::fresh(|_| false).unwrap()
}

#[test]
fn a_binding_is_made_for_an_allowed_project_with_the_agent_that_was_set_up_for_the_part() {
    let mut all = empty();
    let id = all.create(Draft { works: Some(seat("codex")), allowed: vec![allowed("/work/a")], ..personal("Dev") }, 1).unwrap();
    let a = project("/work/a");
    let talk = all.bind(&id, Part::Talks, &a, &on("work"), 5).unwrap();
    let works_with = Identity { agent: "codex".into(), ..on("work") };
    let work = all.bind(&id, Part::Works, &a, &works_with, 5).unwrap();
    assert_ne!(talk, work);
    let bound = all.binding_of(&id, Part::Talks, &a).unwrap();
    assert_eq!((bound.generation, bound.part, &bound.project, bound.conversation.as_deref(), bound.tasks.len(), bound.made), (1, Part::Talks, &a, None, 0, 5));

    // Each refusal is a way round that does not exist: another agent for a part, a Project that was never allowed, another Computer.
    assert!(matches!(all.bind(&id, Part::Works, &a, &on("work"), 6), Err(Fault::Scope(_))), "claude does not do this assistant's work");
    assert!(matches!(all.bind(&id, Part::Talks, &project("/work/other"), &on("work"), 6), Err(Fault::Scope(_))));
    assert!(matches!(all.bind(&id, Part::Talks, &a, &Identity { host: "build-box".into(), ..on("work") }, 6), Err(Fault::Scope(_))));
    let ghost = AssistantId::fresh(|_| false).unwrap();
    assert_eq!(all.bind(&ghost, Part::Talks, &a, &on("work"), 6), Err(Fault::Unknown(ghost.clone())));
    all.assistants[0].archived = Some(7);
    assert_eq!(all.bind(&id, Part::Talks, &a, &on("work"), 8), Err(Fault::Archived(id.clone())));
}

#[test]
fn the_same_role_in_two_projects_and_two_assistants_in_one_project_each_have_bindings_of_their_own() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let (a, b) = (project("/work/a"), project("/work/b"));
    let in_a = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    let in_b = all.bind(&id, Part::Talks, &b, &on("work"), 2).unwrap();
    assert_ne!(in_a, in_b);
    all.attach_conversation(&id, &in_a, "conv-a").unwrap();
    all.attach_conversation(&id, &in_b, "conv-b").unwrap();
    all.attach_task(&id, &in_a, "task-1", None, 3).unwrap();
    let of_b = all.binding_of(&id, Part::Talks, &b).unwrap();
    assert_eq!((of_b.conversation.as_deref(), of_b.tasks.len()), (Some("conv-b"), 0), "nothing of Project A is in Project B");

    // Another assistant with the very same role, in the same Project, starts with nothing and cannot be given what the first one has.
    let other = all.create(Draft { allowed: vec![allowed("/work/a")], ..personal("Second reviewer") }, 1).unwrap();
    let theirs = all.bind(&other, Part::Talks, &a, &on("work"), 2).unwrap();
    assert_ne!(theirs, in_a);
    assert_eq!(all.binding_of(&other, Part::Talks, &a).unwrap().conversation, None);
    assert!(matches!(all.attach_conversation(&other, &theirs, "conv-a"), Err(Fault::Scope(_))));
    assert!(matches!(all.attach_task(&other, &theirs, "task-1", None, 4), Err(Fault::Scope(_))));
    assert_eq!(all.owner_of_conversation("", "claude", "conv-a").unwrap().0.id, id);
}

#[test]
fn the_same_identity_is_the_same_binding_and_a_new_account_is_a_new_one_that_carries_nothing() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let a = project("/work/a");
    let first = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    all.attach_conversation(&id, &first, "conv-1").unwrap();
    all.attach_task(&id, &first, "task-1", Some("native-1"), 3).unwrap();
    assert_eq!(all.bind(&id, Part::Talks, &a, &on("work"), 9).unwrap(), first, "asked again for the same identity");

    let second = all.bind(&id, Part::Talks, &a, &on("home"), 10).unwrap();
    assert_ne!(second, first);
    let now = all.binding_of(&id, Part::Talks, &a).unwrap();
    assert_eq!((&now.id, now.generation, now.who.account.as_str()), (&second, 2, "home"));
    assert_eq!((now.conversation.as_deref(), now.tasks.len()), (None, 0), "no history and nothing given before comes along");

    // The old one ended and keeps what was its own, so that it is still known to be its own.
    let old = all.get(&id).unwrap().bindings.iter().find(|one| one.id == first).unwrap();
    assert_eq!(old.retired, Some(Retired { at: 10, why: Ended::Replaced }));
    assert_eq!((old.conversation.as_deref(), old.tasks.len()), (Some("conv-1"), 1));
    assert!(matches!(all.attach_conversation(&id, &second, "conv-1"), Err(Fault::Scope(_))), "its conversation is not given to the new account's binding");
    assert!(matches!(all.attach_task(&id, &second, "task-1", None, 11), Err(Fault::Scope(_))));
    assert_eq!(all.attach_task(&id, &first, "task-2", None, 11), Err(Fault::Binding(Mismatch::Retired(Ended::Replaced))));
    let (owner, binding) = all.owner_of_conversation("", "claude", "conv-1").unwrap();
    assert_eq!((&owner.id, &binding.id, binding.is_active()), (&id, &first, false));

    // Back on the first account is a third binding: the old one is not brought back to life.
    let third = all.bind(&id, Part::Talks, &a, &on("work"), 12).unwrap();
    assert!(third != first && third != second);
    let now = all.binding_of(&id, Part::Talks, &a).unwrap();
    assert_eq!((now.generation, now.conversation.as_deref(), now.tasks.len()), (3, None, 0));
}

#[test]
fn a_binding_is_used_only_by_the_identity_it_was_made_for() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let (a, b) = (project("/work/a"), project("/work/b"));
    let bound = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    assert!(all.binding_for_use(&id, &bound, &on("work"), &a).is_ok());
    let refused = |all: &Snapshot, who: &Identity, project: &ProjectId| all.binding_for_use(&id, &bound, who, project).unwrap_err();
    assert_eq!(refused(&all, &on("home"), &a), Fault::Binding(Mismatch::Account));
    assert_eq!(refused(&all, &Identity { agent: "codex".into(), ..on("work") }, &a), Fault::Binding(Mismatch::Agent));
    assert_eq!(refused(&all, &Identity { host: "build-box".into(), ..on("work") }, &a), Fault::Binding(Mismatch::Host));
    assert_eq!(refused(&all, &on("work"), &b), Fault::Binding(Mismatch::Project));
    let missing = ghost_binding();
    assert_eq!(all.binding_for_use(&id, &missing, &on("work"), &a).unwrap_err(), Fault::NoBinding(missing));
    let ghost = AssistantId::fresh(|_| false).unwrap();
    assert_eq!(all.binding_for_use(&ghost, &bound, &on("work"), &a).unwrap_err(), Fault::Unknown(ghost.clone()));
}

#[test]
fn a_conversation_is_one_for_the_life_of_a_binding_and_is_a_name_that_can_be_kept() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let bound = all.bind(&id, Part::Talks, &project("/work/a"), &on("work"), 2).unwrap();
    let long = "x".repeat(201);
    for bad in ["", "   ", "-flag", ".hidden", "has space", "semi;colon", "new\nline", "quo\"te", long.as_str()] {
        assert!(matches!(all.attach_conversation(&id, &bound, bad), Err(Fault::Text(_))), "{bad:?}");
    }
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    assert!(matches!(all.attach_conversation(&id, &bound, "conv-2"), Err(Fault::Scope(_))), "another conversation is another binding");
    let missing = ghost_binding();
    assert_eq!(all.attach_conversation(&id, &missing, "conv-9"), Err(Fault::NoBinding(missing)));
    assert_eq!(all.binding_of(&id, Part::Talks, &project("/work/a")).unwrap().conversation.as_deref(), Some("conv-1"));
}

#[test]
fn the_ids_that_agents_give_are_kept_as_they_are() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let bound = all.bind(&id, Part::Talks, &project("/work/a"), &on("work"), 2).unwrap();
    for (n, text) in ["a1b2c3d4-e5f6-7890-abcd-ef1234567890", "rollout-2025-12-01T10-00-00-abc", "ses_4e2f9a", "job:3@host", "v1.2+3=4"].into_iter().enumerate() {
        all.attach_task(&id, &bound, text, Some(&format!("native.{n}")), 3).unwrap();
    }
    let kept = &all.binding_of(&id, Part::Talks, &project("/work/a")).unwrap().tasks;
    assert_eq!(kept.iter().map(|task| task.id.as_str()).collect::<Vec<_>>(), ["a1b2c3d4-e5f6-7890-abcd-ef1234567890", "rollout-2025-12-01T10-00-00-abc", "ses_4e2f9a", "job:3@host", "v1.2+3=4"]);
    assert_eq!(kept[2].native.as_deref(), Some("native.2"));
    assert!(matches!(all.attach_task(&id, &bound, "not a task", None, 4), Err(Fault::Text(_))));
    assert!(matches!(all.attach_task(&id, &bound, "task-9", Some("not a name"), 4), Err(Fault::Text(_))));
}

#[test]
fn only_the_newest_tasks_are_kept_and_a_task_belongs_to_one_binding() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let (a, b) = (project("/work/a"), project("/work/b"));
    let bound = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    for n in 0..MOST_TASKS + 3 {
        all.attach_task(&id, &bound, &format!("task-{n}"), None, 3).unwrap();
    }
    let kept: Vec<&str> = all.binding_of(&id, Part::Talks, &a).unwrap().tasks.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(kept.len(), MOST_TASKS);
    assert_eq!((kept.first().copied(), kept.last().copied()), (Some("task-3"), Some("task-14")));
    assert!(all.owner_of_task("task-0").is_none(), "one that was let go of is nobody's");
    assert_eq!(all.owner_of_task("task-14").unwrap().1.id, bound);

    let in_b = all.bind(&id, Part::Talks, &b, &on("work"), 4).unwrap();
    assert!(matches!(all.attach_task(&id, &in_b, "task-14", None, 5), Err(Fault::Scope(_))));
    all.attach_task(&id, &bound, "task-14", None, 6).unwrap();
    assert_eq!(all.binding_of(&id, Part::Talks, &a).unwrap().tasks.len(), MOST_TASKS, "the same task again changes nothing");
}

#[test]
fn a_closed_binding_stays_closed_and_cannot_be_used() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let a = project("/work/a");
    let bound = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    all.close_binding(&id, &bound, 5).unwrap();
    all.close_binding(&id, &bound, 9).unwrap();
    let closed = all.get(&id).unwrap().bindings[0].retired;
    assert_eq!(closed, Some(Retired { at: 5, why: Ended::Closed }), "the first end stands");
    assert!(all.binding_of(&id, Part::Talks, &a).is_none());
    assert_eq!(all.binding_for_use(&id, &bound, &on("work"), &a).unwrap_err(), Fault::Binding(Mismatch::Retired(Ended::Closed)));
    // Binding again is a new binding, and its conversation is not the closed one's.
    let again = all.bind(&id, Part::Talks, &a, &on("work"), 10).unwrap();
    assert_ne!(again, bound);
    assert!(matches!(all.attach_conversation(&id, &again, "conv-1"), Err(Fault::Scope(_))));
}

#[test]
fn an_account_that_is_gone_ends_what_was_made_on_it_for_every_assistant_and_only_that() {
    let mut all = empty();
    let (one, two) = (in_two_projects(&mut all, "One"), in_two_projects(&mut all, "Two"));
    let (a, b) = (project("/work/a"), project("/work/b"));
    let on_work = [all.bind(&one, Part::Talks, &a, &on("work"), 2).unwrap(), all.bind(&one, Part::Talks, &b, &on("work"), 2).unwrap(), all.bind(&two, Part::Talks, &a, &on("work"), 2).unwrap()];
    let on_home = all.bind(&two, Part::Talks, &b, &on("home"), 2).unwrap();
    all.assistants[1].archived = Some(3);
    let revisions: Vec<u64> = all.all().iter().map(|one| one.revision).collect();

    assert_eq!(all.end_account("", "claude", "work", 20), 3, "an archived assistant's too");
    assert_eq!(all.end_account("", "claude", "work", 21), 0, "nothing is ended twice");
    assert_eq!(all.end_account("", "codex", "work", 22), 0);
    assert_eq!(all.end_account("build-box", "claude", "work", 22), 0);
    for ended in &on_work {
        let found = all.all().iter().flat_map(|one| one.bindings.iter()).find(|have| &have.id == ended).unwrap();
        assert_eq!(found.retired, Some(Retired { at: 20, why: Ended::AccountGone }));
    }
    assert!(all.all().iter().flat_map(|one| one.bindings.iter()).find(|have| have.id == on_home).unwrap().is_active());
    assert_eq!(all.all().iter().map(|one| one.revision).collect::<Vec<_>>(), revisions, "the assistants themselves were not changed");
}

#[test]
fn a_project_that_is_taken_back_ends_its_bindings_and_a_new_grant_starts_from_nothing() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let (a, b) = (project("/work/a"), project("/work/b"));
    let in_a = all.bind(&id, Part::Talks, &a, &on("work"), 2).unwrap();
    let in_b = all.bind(&id, Part::Talks, &b, &on("work"), 2).unwrap();
    all.attach_conversation(&id, &in_a, "conv-a").unwrap();
    let seen = all.get(&id).unwrap().revision;
    assert_eq!(seen, 1, "binding changes no revision that a form was opened at");

    all.revoke(&id, seen, &a, 9).unwrap();
    assert_eq!(all.binding_for_use(&id, &in_a, &on("work"), &a).unwrap_err(), Fault::Binding(Mismatch::Retired(Ended::ProjectTakenBack)));
    assert!(all.binding_for_use(&id, &in_b, &on("work"), &b).is_ok(), "the other Project is not touched");
    assert!(matches!(all.bind(&id, Part::Talks, &a, &on("work"), 10), Err(Fault::Scope(_))), "no binding for a Project that is not allowed");

    all.grant(&id, 2, allowed("/work/a"), 11).unwrap();
    let again = all.bind(&id, Part::Talks, &a, &on("work"), 12).unwrap();
    assert_ne!(again, in_a);
    let now = all.binding_of(&id, Part::Talks, &a).unwrap();
    assert_eq!((now.generation, now.conversation.as_deref()), (2, None));
}

#[test]
fn a_session_target_and_an_identity_are_one_another_and_a_binding_is_the_target_that_it_names() {
    let seen = Target { host: String::new(), project: "/work/a".into(), agent: "claude".into(), account: "work".into(), session: None, generation: 0 };
    let who = Identity::of(&seen);
    assert_eq!(who, on("work"));
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let bound = all.bind(&id, Part::Talks, &project("/work/a"), &who, 2).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    let binding = all.binding_of(&id, Part::Talks, &project("/work/a")).unwrap();
    let target = binding.target("/work/a", 2);
    assert_eq!((target.host.as_str(), target.project.as_str(), target.agent.as_str(), target.account.as_str()), ("", "/work/a", "claude", "work"));
    assert_eq!((target.session.as_deref(), target.generation), (Some("conv-1"), Target::generation_of(2, Some("conv-1"))));
    // The session of another account is not this binding's, whatever it is called: its identity differs.
    assert_ne!(Identity::of(&Target { account: "home".into(), ..target }), binding.who);
}

#[test]
fn who_a_binding_is_for_is_kept_exactly_and_a_name_that_cannot_be_kept_is_refused() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let a = project("/work/a");
    // A folder's name is whatever the disk says: the same letters in the same form are the same account.
    let decomposed = "e\u{301}cole";
    let bound = all.bind(&id, Part::Talks, &a, &on(decomposed), 2).unwrap();
    assert!(all.binding_for_use(&id, &bound, &on(decomposed), &a).is_ok());
    for bad in ["two\nlines".to_string(), "y".repeat(257)] {
        assert!(matches!(all.bind(&id, Part::Talks, &project("/work/b"), &on(&bad), 3), Err(Fault::Text(_))), "{bad:?}");
    }
}

#[test]
fn an_assistant_that_has_no_room_for_a_binding_lets_go_of_the_oldest_that_ended_and_never_of_one_in_use() {
    let filler = |n: usize, retired: bool| Binding {
        id: ghost_binding(),
        generation: 1,
        part: Part::Works,
        project: project(&format!("/filler/{n}")),
        who: on("x"),
        conversation: None,
        tasks: Vec::new(),
        made: 0,
        retired: retired.then_some(Retired { at: 1, why: Ended::Closed }),
    };
    let mut all = empty();
    let id = in_two_projects(&mut all, "Reviewer");
    let a = project("/work/a");
    all.assistants[0].bindings = (0..MOST_BINDINGS).map(|n| filler(n, false)).collect();
    assert_eq!(all.bind(&id, Part::Talks, &a, &on("work"), 2), Err(Fault::Full { what: "bindings", most: MOST_BINDINGS }));

    let mut ended: Vec<BindingId> = Vec::new();
    for slot in [4, 9, 20] {
        all.assistants[0].bindings[slot] = filler(slot, true);
        ended.push(all.assistants[0].bindings[slot].id.clone());
    }
    let made = all.bind(&id, Part::Talks, &a, &on("work"), 3).unwrap();
    let kept: Vec<&BindingId> = all.get(&id).unwrap().bindings.iter().map(|have| &have.id).collect();
    assert_eq!(kept.len(), MOST_BINDINGS);
    assert!(!kept.contains(&&ended[0]) && kept.contains(&&ended[1]) && kept.contains(&&ended[2]), "the oldest that ended went");
    assert!(kept.contains(&&made));
}

#[test]
fn bindings_are_kept_through_a_restart_and_a_window_with_an_old_view_loses_nothing() {
    let path = place("bindings");
    let first = store_at(&path);
    let id = first.create(Draft { allowed: vec![allowed("/work/a")], ..personal("Reviewer") }).unwrap();
    let a = project("/work/a");
    let bound = first.bind(&id, Part::Talks, &a, &on("work")).unwrap();

    // Another handle on the file: a window that was opened later, or the same one after a restart.
    let second = store_at(&path);
    assert_eq!(second.bind(&id, Part::Talks, &a, &on("work")).unwrap(), bound, "found in the file, not made again");
    second.attach_conversation(&id, &bound, "conv-1").unwrap();
    first.attach_task(&id, &bound, "task-1", Some("native-1")).unwrap();

    let read = store_at(&path).read();
    let kept = read.binding_of(&id, Part::Talks, &a).unwrap();
    assert_eq!((kept.conversation.as_deref(), kept.tasks.len(), kept.generation), (Some("conv-1"), 1, 1));
    assert_eq!(read.owner_of_conversation("", "claude", "conv-1").unwrap().0.id, id);
    assert_eq!(read.owner_of_task("task-1").unwrap().1.id, bound);
    assert_eq!(read.get(&id).unwrap().revision, 1, "what a form was opened at did not move");

    // A new account, after the restart, has nothing of the old one; the old one is still in the file, ended.
    let on_home = second.bind(&id, Part::Talks, &a, &on("home")).unwrap();
    first.close_binding(&id, &on_home).unwrap();
    assert_eq!(first.end_account("", "claude", "work").unwrap(), 0, "the one on that account had ended already");
    let read = store_at(&path).read();
    assert!(read.binding_of(&id, Part::Talks, &a).is_none());
    let old = read.owner_of_conversation("", "claude", "conv-1").unwrap().1;
    assert_eq!((old.id.clone(), old.retired.map(|retired| retired.why)), (bound, Some(Ended::Replaced)));
}

#[test]
fn the_words_of_a_binding_that_cannot_be_used_say_what_to_do() {
    for mismatch in [
        Mismatch::Retired(Ended::Closed),
        Mismatch::Retired(Ended::Replaced),
        Mismatch::Retired(Ended::AccountGone),
        Mismatch::Retired(Ended::ProjectTakenBack),
        Mismatch::Retired(Ended::AgentChanged),
        Mismatch::Project,
        Mismatch::Host,
        Mismatch::Agent,
        Mismatch::Account,
    ] {
        let words = Fault::Binding(mismatch).to_string();
        assert!(words.len() > 10 && !words.contains('{') && !words.contains("Mismatch"), "{words}");
    }
    assert!(!Fault::NoBinding(ghost_binding()).to_string().is_empty());
}

#[test]
fn restored_folders_keep_distinct_bindings_and_reject_stale_grants() {
    let mut all = empty();
    let left = "/work/left/app";
    let right = "/work/right/app";
    let id = all.create(Draft { allowed: vec![allowed(left), allowed(right)], ..personal("Mira") }, 1).unwrap();
    let other = in_two_projects(&mut all, "Robin");
    let who = on("work");
    let a = project(left);
    let b = project(right);
    let bound = all.bind(&id, Part::Talks, &a, &who, 2).unwrap();
    all.attach_conversation(&id, &bound, "left-session").unwrap();
    let second = all.bind(&id, Part::Talks, &b, &who, 3).unwrap();
    assert!(all.binding_for_use(&other, &bound, &who, &a).is_err());
    let one = &mut all.assistants[0];
    assert!(one.opening_folder(None, None).is_none());
    assert_eq!(one.opening_folder(None, Some(Path::new(right))), Some(Path::new(right)));
    one.allowed.reverse();
    let saved = one.allowed.pop().unwrap();
    assert!(one.opening_folder(Some(&a), Some(Path::new(right))).is_none());
    assert!(all.binding_for_use(&id, &bound, &who, &a).is_err());
    all.assistants[0].allowed.push(saved);
    all.assistants[0].host = "remote".into();
    assert!(all.binding_for_use(&id, &bound, &who, &a).is_err());
    all.assistants[0].host.clear();
    all.assistants[0].allowed[1].root = right.into();
    assert!(all.bind(&id, Part::Talks, &a, &who, 4).is_err());
    all.assistants[0].allowed[1].root = left.into();
    for now in 5..8 {
        assert_eq!(all.bind(&id, Part::Talks, &a, &who, now).unwrap(), bound);
        assert_eq!(all.bind(&id, Part::Talks, &b, &who, now).unwrap(), second);
        assert_eq!(all.binding_for_use(&id, &bound, &who, &a).unwrap().conversation.as_deref(), Some("left-session"));
    }
}

#[test]
fn a_missing_root_never_redirects_to_the_surviving_grant() {
    let base = place("binding-restore");
    let left = base.with_extension("left").join("app");
    let right = base.with_extension("right").join("app");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::create_dir_all(&right).unwrap();
    let first = super::boundary::grant("", &left, 1).unwrap();
    let second = super::boundary::grant("", &right, 1).unwrap();
    let mut all = empty();
    let id = all.create(Draft { allowed: vec![first.clone(), second], ..personal("Mira") }, 1).unwrap();
    let one = all.get(&id).unwrap();
    let root = one.opening_folder(Some(&first.project), None).unwrap();
    let moved = root.with_file_name("away");
    std::fs::rename(root, &moved).unwrap();
    assert!(one.opening_clearance(root).is_none());
    std::fs::create_dir(root).unwrap();
    assert!(one.opening_clearance(root).is_none());
    std::fs::remove_dir(root).unwrap();
    std::fs::rename(&moved, root).unwrap();
    assert_eq!(one.opening_clearance(root).unwrap().project, first.project);
}

#[test]
fn private_fallback_requires_the_same_assistant_and_an_existing_grant() {
    let store = store_at(&place("binding-home"));
    let mut all = empty();
    let id = all.create(personal("Mira"), 1).unwrap();
    let other = all.create(personal("Robin"), 1).unwrap();
    let home = store.home_of(&id, "Mira");
    let own = allowed(home.to_str().unwrap());
    assert!(all.get(&id).unwrap().opening_folder(None, None).is_none());
    all.assistants[0].allowed.push(own.clone());
    all.assistants[1].allowed.push(own.clone());
    assert_eq!(all.get(&id).unwrap().opening_folder(None, None), Some(home.as_path()));
    assert!(all.get(&other).unwrap().opening_folder(Some(&own.project), None).is_none());
    assert!(all.bind(&other, Part::Talks, &own.project, &on("work"), 2).is_err());
    all.assistants[0].allowed.push(allowed("/work/Mira"));
    assert_eq!(all.get(&id).unwrap().opening_folder(None, Some(Path::new("/unrelated"))), Some(home.as_path()));
    assert_eq!(all.get(&id).unwrap().opening_folder(Some(&project("/work/Mira")), None), Some(Path::new("/work/Mira")));
}

#[test]
fn an_archived_or_closed_duplicate_never_transfers_ownership_by_row_order() {
    let mut all = empty();
    let a = in_two_projects(&mut all, "Compass");
    let b = in_two_projects(&mut all, "Harbor");
    let root = project("/work/b");
    let first = all.bind(&a, Part::Talks, &root, &on("one"), 2).unwrap();
    let second = all.bind(&b, Part::Talks, &root, &on("two"), 3).unwrap();
    all.attach_conversation(&a, &first, "provider-session").unwrap();
    all.attach_conversation(&b, &second, "unrelated").unwrap();
    let good = all.clone();
    let clash = all.assistants.iter_mut().flat_map(|one| &mut one.bindings).find(|tie| tie.id == second).unwrap();
    clash.conversation = Some("provider-session".into());
    all.archive(&b, all.get(&b).unwrap().revision, 4).unwrap();
    assert!(all.sole_holder_of("provider-session").is_none());
    all.assistants.reverse();
    assert!(all.sole_holder_of("provider-session").is_none());
    all.restore(&b, all.get(&b).unwrap().revision, None, 5).unwrap();
    all.close_binding(&b, &second, 6).unwrap();
    assert!(all.sole_holder_of("provider-session").is_none());
    assert_eq!(good.sole_holder_of("provider-session").unwrap().1.id, first);
}

#[test]
fn removing_home_and_archived_threads_survives_reload_and_late_provider_replies() {
    use super::{opening, reopen};
    let path = place("remove-thread");
    let store = store_at(&path);
    let id = store.create(personal("Mira")).unwrap();
    let root = path.parent().unwrap().join("work");
    std::fs::create_dir_all(&root).unwrap();
    store.allow_folder(&id, 1, &root).unwrap();
    let clear = store.clear(&id, "", &root).unwrap();
    let who = on("");
    let first = opening::remember(&store, &id, &clear, &who, "first").unwrap();
    let second = opening::save_session(&store, &id, &clear, &who, "second", Some(&first)).unwrap();
    let load = || store_at(&path).read().get(&id).unwrap().clone();
    let home = || load().home_binding(&clear.project, |_| false).map(|tie| tie.id.clone());
    let owner = load();
    let picked = &owner.bindings[1];
    store.change(|all, _| all.set_thread_home(&id, owner.revision, picked)).unwrap();
    opening::visited(&store, &id, &first).unwrap();
    assert_eq!(home(), Some(second.clone()));
    let put = |tie: &Binding, remove| store.change(|all, now| all.put_thread_away(&id, owner.revision, tie, remove, now));
    put(picked, true).unwrap();
    assert_eq!(home(), Some(first.clone()));
    let after = store_at(&path).read();
    assert!(after.sole_holder_of("second").is_none());
    assert!(reopen::visit(&store, after.revision(), &id, picked).is_err());
    assert!(opening::save_session(&store, &id, &clear, &who, "second", Some(&first)).is_err());

    let original = &owner.bindings[0];
    put(original, false).unwrap();
    assert!(home().is_none());
    let history = store_at(&path).read();
    let archived = history.owner_of_conversation("", "claude", "first").unwrap().1;
    assert!(reopen::eligible(&history, &id, archived));
    assert!(put(original, true).is_err());
    reopen::visit(&store, history.revision(), &id, archived).unwrap();
    assert_eq!(home(), Some(first));
    put(original, false).unwrap();
    let history = store.read();
    put(history.owner_of_conversation("", "claude", "first").unwrap().1, true).unwrap();
    let after = store_at(&path).read();
    for tie in &after.get(&id).unwrap().bindings {
        assert_eq!(tie.retired.unwrap().why, Ended::Removed);
        assert!(!reopen::eligible(&after, &id, tie));
    }
    assert!(home().is_none());
    assert!(opening::remember(&store, &id, &clear, &who, "fresh").is_ok());
}

#[test]
fn closing_an_unnamed_launch_leaves_no_slot_and_does_not_remove_work() {
    let mut all = empty();
    let id = in_two_projects(&mut all, "Mira");
    let a = project("/work/a");
    let blank = all.bind(&id, Part::Talks, &a, &on(""), 1).unwrap();
    all.close_binding(&id, &blank, 2).unwrap();
    assert!(all.get(&id).unwrap().bindings.is_empty());
    assert!(all.attach_conversation(&id, &blank, "late").is_err());
    let used = all.bind(&id, Part::Talks, &a, &on(""), 3).unwrap();
    all.attach_task(&id, &used, "job", None, 4).unwrap();
    all.close_binding(&id, &used, 5).unwrap();
    assert_eq!(all.owner_of_task("job").unwrap().1.id, used);
}

#[test]
fn a_provider_change_allows_removal_but_not_resume_or_transfer_of_the_previous_thread() {
    use super::{lifecycle::Edit, opening, reopen};
    let path = place("previous-provider-thread");
    let store = store_at(&path);
    let id = store.create(personal("River")).unwrap();
    let root = path.parent().unwrap().join("work");
    std::fs::create_dir_all(&root).unwrap();
    store.allow_folder(&id, 1, &root).unwrap();
    let clear = store.clear(&id, "", &root).unwrap();
    opening::remember(&store, &id, &clear, &on(""), "old-provider").unwrap();
    let before = store.read();
    let old = before.get(&id).unwrap();
    store.edit(&id, old.revision, Edit { talks: Some(seat("codex")), ..Default::default() }).unwrap();
    let after = store.read();
    let one = after.get(&id).unwrap();
    let previous = &one.bindings[0];
    assert!(!after.can_manage_thread(&id, old.revision, &old.bindings[0]));
    assert!(after.can_manage_thread(&id, one.revision, previous));
    assert!(!reopen::eligible(&after, &id, previous));
    assert!(store.change(|all, _| all.set_thread_home(&id, one.revision, previous)).is_err());
    store.change(|all, now| all.put_thread_away(&id, one.revision, previous, true, now)).unwrap();
    assert!(!store_at(&path).read().can_manage_thread(&id, one.revision, previous));
}
