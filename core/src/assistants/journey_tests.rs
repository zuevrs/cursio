//! One person's path through the assistants, from nothing to a restart, on real folders in a scratch place and with stand-in facts of the agents: no agent is started, no account is read and no network is asked.

use super::Fault;
use super::agent::{Facts, Next, Part, Why};
use super::binding::{Ended, Identity, Mismatch};
use super::boundary::{self, Denied};
use super::fixtures::{health, personal, place, signed_in, store_at};
use super::id::{AssistantId, BindingId};
use super::naming::{Context, Mention};
use super::permit::{Ask, Refused};
use super::record::{Draft, Scope};
use super::snapshot::Snapshot;
use super::store::Store;
use std::path::{Path, PathBuf};

/// Two Project folders side by side, `src` in each.
fn two_projects() -> (PathBuf, PathBuf) {
    let top = crate::testkit::scratch::fresh("assistants-journey");
    let (one, two) = (top.join("one"), top.join("two"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    (one, two)
}

/// The assistant of the Project at `root`, named `Reviewer` with the role `reviews diffs` that every assistant of these tests has.
fn project_reviewer(store: &Store, root: &Path) -> AssistantId {
    let one = boundary::grant("", root, 1).unwrap();
    store.create(Draft { scope: Scope::Project { project: one.project.clone() }, allowed: vec![one], ..personal("Reviewer") }).unwrap()
}

/// Whether the use of the assistant `id` in `folder` for the talking, as `who`, may go on; the binding is the one that a conversation is gone back to by.
fn may(read: &Snapshot, id: &AssistantId, folder: &Path, who: &Identity, binding: Option<&BindingId>, facts: &Facts) -> Result<(), Refused> {
    read.permit(&Ask { assistant: id, part: Part::Talks, folder, who, binding, facts }).map(|_| ())
}

#[test]
fn a_person_with_two_projects_and_two_accounts_keeps_their_assistants_through_a_rename_a_restart_and_an_agent_that_is_switched_off() {
    let (one, two) = two_projects();
    let path = place("journey");
    let store = store_at(&path);
    assert!(store.read().all().is_empty() && !path.exists(), "nothing is made for a person who made nothing");

    // Two Projects, an assistant for each, with the very same name and role.
    let (first, second) = (project_reviewer(&store, &one), project_reviewer(&store, &two));
    assert_ne!(first, second);
    let read = store.read();
    let (p1, p2) = (read.get(&first).unwrap().allowed[0].project.clone(), read.get(&second).unwrap().allowed[0].project.clone());
    assert_ne!(p1, p2);
    assert!(matches!(read.mention("Reviewer", Context { project: Some(&p1) }), Mention::One(found) if found.id == first));
    assert!(matches!(read.mention("reviewer", Context { project: Some(&p2) }), Mention::One(found) if found.id == second));
    assert_eq!(read.mention("Reviewer", Context::default()), Mention::Nobody, "a Project's assistant is not reached from where no Project is open");

    // Each is used in its own Project and has the conversation of that Project alone.
    let (claude, codex) = (health("claude", signed_in()), health("codex", signed_in()));
    let on = Facts { health: Some(&claude), ..Facts::default() };
    let work = Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let in_one = store.bind(&first, Part::Talks, &p1, &work).unwrap();
    store.attach_conversation(&first, &in_one, "conv-one").unwrap();
    let in_two = store.bind(&second, Part::Talks, &p2, &work).unwrap();
    store.attach_conversation(&second, &in_two, "conv-two").unwrap();
    let read = store.read();
    assert_eq!(may(&read, &first, &one.join("src"), &work, Some(&in_one), &on), Ok(()));
    assert_eq!(may(&read, &first, &two, &work, None, &on), Err(Refused::Place(Denied::NotAllowed)), "an assistant of one Project is not let into another");
    assert_eq!(may(&read, &second, &two, &work, Some(&in_one), &on), Err(Refused::Binding(Fault::NoBinding(in_one.clone()))), "nor given the other's conversation");

    // The person signs in as another account: what was made on the first is not used on the second, and nothing of it comes along.
    let home = Identity { account: "home".into(), ..work.clone() };
    assert_eq!(may(&read, &first, &one, &home, Some(&in_one), &on), Err(Refused::Binding(Fault::Binding(Mismatch::Account))));
    let on_home = store.bind(&first, Part::Talks, &p1, &home).unwrap();
    let read = store.read();
    let next = read.binding_of(&first, Part::Talks, &p1).unwrap();
    assert_eq!((&next.id, next.generation, next.conversation.as_deref(), next.tasks.len()), (&on_home, 2, None, 0));
    assert_eq!(may(&read, &first, &one, &home, Some(&on_home), &on), Ok(()));
    assert_eq!(may(&read, &first, &one, &work, Some(&in_one), &on), Err(Refused::Binding(Fault::Binding(Mismatch::Retired(Ended::Replaced)))));
    assert_eq!(may(&read, &second, &two, &work, Some(&in_two), &on), Ok(()), "the other Project's assistant is as it was");
    // The first account is gone: what was made on it ends, for every assistant, and what is on the second does not.
    assert_eq!(store.end_account("", "claude", "work").unwrap(), 1);
    let read = store.read();
    assert_eq!(may(&read, &second, &two, &work, Some(&in_two), &on), Err(Refused::Binding(Fault::Binding(Mismatch::Retired(Ended::AccountGone)))));
    assert_eq!(may(&read, &first, &one, &home, Some(&on_home), &on), Ok(()));

    // A rename is the same assistant: its id, its conversations and what it may do stay, and its old name is nobody else's.
    let seen = read.get(&first).unwrap().revision;
    store.rename(&first, "Lead reviewer", seen).unwrap();
    let read = store.read();
    assert_eq!(may(&read, &first, &one, &home, Some(&on_home), &on), Ok(()));
    assert!(matches!(read.mention("Reviewer", Context { project: Some(&p1) }), Mention::Renamed(found) if found.len() == 1 && found[0].id == first));
    let imposter = Draft { scope: Scope::Project { project: p1.clone() }, allowed: read.get(&first).unwrap().allowed.clone(), ..personal("Reviewer") };
    assert_eq!(store.create(imposter.clone()).unwrap_err(), Fault::NameWasUsed { by: first.clone() });
    store.release_former_name(&first, "Reviewer").unwrap();
    let newcomer = store.create(imposter).unwrap();
    let read = store.read();
    assert_ne!(newcomer, first);
    assert_eq!(read.binding_of(&newcomer, Part::Talks, &p1), None, "an assistant that is given an old name has none of the old one's conversations");
    assert_eq!(read.owner_of_conversation("", "claude", "conv-one").unwrap().0.id, first);

    // A restart: nothing is held in memory, and the file says all of it again.
    let restarted = store_at(&path);
    let after = restarted.read();
    assert_eq!(after.all(), read.all());
    let renamed = after.get(&first).unwrap();
    assert_eq!((renamed.name.as_str(), renamed.bindings.len(), renamed.is_active()), ("Lead reviewer", 2, true));
    assert_eq!(may(&after, &first, &one, &home, Some(&on_home), &on), Ok(()));
    assert_eq!(after.owner_of_conversation("", "claude", "conv-two").unwrap().0.id, second);

    // The agent is switched off: the same use is refused with the one thing to do, no other agent takes its place, and asking writes nothing.
    let bytes = std::fs::read(&path).unwrap();
    let off = Facts { health: Some(&claude), switched_off: true, ..Facts::default() };
    match may(&after, &first, &one, &home, Some(&on_home), &off) {
        Err(Refused::Agent(stop)) => assert_eq!((stop.why, stop.next), (Why::SwitchedOff, Next::TurnOn)),
        other => panic!("{other:?}"),
    }
    let of_codex = Facts { health: Some(&codex), ..Facts::default() };
    let with_codex = Identity { agent: "codex".into(), ..home.clone() };
    assert_eq!(may(&after, &first, &one, &with_codex, None, &of_codex), Err(Refused::OtherAgent { set_up: "claude".into() }));
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "no refusal and no permit changes the file");

    // The second Project is put away and brought back: its conversation stays its own, and what ended with the account does not come back with it.
    restarted.archive(&second, after.get(&second).unwrap().revision).unwrap();
    let read = restarted.read();
    assert_eq!(read.owner_of_conversation("", "claude", "conv-two").map(|(one, _)| one.id.clone()), Some(second.clone()));
    assert_eq!(may(&read, &second, &two, &work, None, &on), Err(Refused::Assistant(Fault::Archived(second.clone()))));
    restarted.restore(&second, read.get(&second).unwrap().revision, None).unwrap();
    assert_eq!(may(&restarted.read(), &second, &two, &work, Some(&in_two), &on), Err(Refused::Binding(Fault::Binding(Mismatch::Retired(Ended::AccountGone)))));
    let again = restarted.bind(&second, Part::Talks, &p2, &work).unwrap();
    assert_ne!(again, in_two);
    assert_eq!(may(&restarted.read(), &second, &two, &work, Some(&again), &on), Ok(()));
}

#[test]
fn competing_session_reports_leave_the_selected_chat_usable_after_retry() {
    use super::fixtures::seat;
    use super::opening::{remember, save_session, visited};
    use super::reopen::draft_owner;

    let (root, elsewhere) = two_projects();
    let path = place("competing-reports");
    let store = store_at(&path);
    let make = |name, agent: &str| {
        let id = store.create(Draft { talks: seat(agent), ..personal(name) }).unwrap();
        store.allow_folder(&id, 1, &root).unwrap();
        let cleared = store.clear(&id, "", &root).unwrap();
        (id, cleared, Identity { agent: agent.into(), ..Identity::default() })
    };
    let (a, first, left) = make("Atlas", "claude");
    let (b, second, right) = make("Birch", "codex");
    let main = remember(&store, &a, &first, &left, "atlas-root").unwrap();
    let add = |session| save_session(&store, &a, &first, &left, session, Some(&main));
    let child = add("atlas-child").unwrap();
    let other = remember(&store, &b, &second, &right, "shared-id").unwrap();
    let before = store.read();
    assert!(add("shared-id").is_err());
    let after = store_at(&path).read();
    assert_eq!(after.revision(), before.revision());
    assert_eq!(after.sole_holder_of("shared-id").unwrap().1.id, other);
    assert_eq!(after.binding_of(&a, Part::Talks, &first.project).unwrap().id, child);
    assert!(draft_owner(&after, "shared-id", &left.agent, &root).is_none());
    assert!(draft_owner(&after, "atlas-child", &left.agent, &elsewhere).is_none());

    let installed = health(&left.agent, signed_in());
    let ready = Facts { health: Some(&installed), ..Facts::default() };
    let choose = |snapshot: &Snapshot, host: &str| super::opening::plan(snapshot, &a, host, &root, &ready);
    assert!(matches!(choose(&after, "other-computer"), super::opening::Opening::Stopped(_)));
    assert!(matches!(choose(&after, ""), super::opening::Opening::Resume { binding, .. } if binding == child));

    let mut partial = after.clone();
    partial.unread.push(serde_json::Value::Null);
    assert!(matches!(choose(&partial, ""),
        super::opening::Opening::Stopped(Refused::Assistant(Fault::Unreadable(_)))));
    assert!(draft_owner(&partial, "atlas-child", &left.agent, &root).is_none());
    assert!(partial.sole_holder_of("shared-id").is_none());

    let nested = || save_session(&store, &a, &first, &left, "distinct", Some(&child));
    let leaf = nested().unwrap();
    visited(&store, &a, &main).unwrap();
    assert_eq!(nested().unwrap(), leaf);
    let saved = store_at(&path).read();
    assert_eq!(saved.binding_of(&a, Part::Talks, &first.project).unwrap().id, main);
    assert!(matches!(choose(&saved, ""), super::opening::Opening::Resume { binding, .. } if binding == main));
    assert_eq!(draft_owner(&saved, "distinct", &left.agent, &root), Some((&a, &first.project)));
    assert_eq!(draft_owner(&saved, "shared-id", &right.agent, &root), Some((&b, &second.project)));
}

#[test]
fn removing_a_named_profile_also_retires_closed_chats_before_restore() {
    use super::opening::{remember, removed_profile, save_session};
    let (root, _) = two_projects();
    let path = place("retired-profile");
    let store = store_at(&path);
    let id = project_reviewer(&store, &root);
    let cleared = store.clear(&id, "", &root).unwrap();
    let who = Identity { agent: "claude".into(), account: "team-local".into(), ..Identity::default() };
    let main = remember(&store, &id, &cleared, &who, "primary").unwrap();
    let child = save_session(&store, &id, &cleared, &who, "secondary", Some(&main)).unwrap();
    store.close_binding(&id, &child).unwrap();
    let revision = || store.read().get(&id).unwrap().revision;
    store.archive(&id, revision()).unwrap();
    removed_profile(&store, "codex", &who.account).unwrap();
    assert!(store.read().get(&id).unwrap().bindings.iter().any(|tie| tie.is_active()));
    removed_profile(&store, &who.agent, &who.account).unwrap();
    removed_profile(&store, &who.agent, &who.account).unwrap();
    store.restore(&id, revision(), None).unwrap();
    let snapshot = store_at(&path).read();
    let old = snapshot.get(&id).unwrap();
    assert!(old.bindings.iter().all(|tie| tie.retired.is_some_and(|end| end.why == Ended::AccountGone)));
    assert!(snapshot.sole_holder_of("primary").is_none());
    assert!(snapshot.sole_holder_of("secondary").is_none());
    assert!(remember(&store, &id, &cleared, &who, "primary").is_err());
    let new = remember(&store, &id, &cleared, &who, "next-login").unwrap();
    assert_ne!(new, main);
}
