//! Whether an assistant may be used now: the folder, the agent and the account that a use is for, read again at each use, on real folders in a scratch place and with stand-in facts of the agents.

use super::Fault;
use super::agent::{Facts, Next, Part, Unconfirmed, Why};
use super::binding::{Ended, Identity, Mismatch};
use super::boundary::{self, Denied};
use super::fixtures::{empty, health, personal, seat, signed_in};
use super::id::{AssistantId, BindingId};
use super::permit::{Ask, Refused};
use super::record::Draft;
use super::snapshot::Snapshot;
use crate::agents_health::Found;
use std::path::{Path, PathBuf};

/// A Project folder, `src` in it, inside a scratch folder of the test's own.
fn project_folder(tag: &str) -> PathBuf {
    let top = crate::testkit::scratch::fresh(&format!("assistants-{tag}"));
    let root = top.join("work").join("app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    root
}

fn real(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap()
}

fn with(agent: &str, account: &str) -> Identity {
    Identity { host: String::new(), agent: agent.into(), account: account.into() }
}

/// An assistant that talks with claude and works with codex, allowed in the Project at `root`.
fn world(root: &Path) -> (Snapshot, AssistantId) {
    let mut all = empty();
    let one = boundary::grant("", root, 2).unwrap();
    let id = all.create(Draft { works: Some(seat("codex")), allowed: vec![one], ..personal("Reviewer") }, 1).unwrap();
    (all, id)
}

fn ask<'a>(id: &'a AssistantId, part: Part, folder: &'a Path, who: &'a Identity, binding: Option<&'a BindingId>, facts: &'a Facts<'a>) -> Ask<'a> {
    Ask { assistant: id, part, folder, who, binding, facts }
}

#[test]
fn a_use_in_the_allowed_folder_with_the_agent_that_was_set_up_is_permitted_and_says_where_it_runs() {
    let root = project_folder("permit-ok");
    let (mut all, id) = world(&root);
    let claude = health("claude", signed_in());
    let facts = Facts { health: Some(&claude), ..Facts::default() };
    let who = with("claude", "work");
    let inside = root.join("src");

    let permit = all.permit(&ask(&id, Part::Talks, &inside, &who, None, &facts)).unwrap();
    assert_eq!((&permit.assistant.id, &permit.cleared.folder, &permit.cleared.root, permit.ready.key, permit.binding), (&id, &real(&inside), &real(&root), "claude", None));
    let project = permit.cleared.project.clone();

    // Where a conversation is gone back to, its binding is part of the answer.
    let bound = all.bind(&id, Part::Talks, &project, &who, 3).unwrap();
    let again = all.permit(&ask(&id, Part::Talks, &inside, &who, Some(&bound), &facts)).unwrap();
    assert_eq!(again.binding.map(|binding| &binding.id), Some(&bound));
}

#[test]
fn each_part_is_asked_about_its_own_agent_and_no_other_agent_takes_the_place_of_the_one_that_was_set_up() {
    let root = project_folder("permit-parts");
    let (all, id) = world(&root);
    let (claude, codex) = (health("claude", signed_in()), health("codex", signed_in()));
    let of_claude = Facts { health: Some(&claude), ..Facts::default() };
    let of_codex = Facts { health: Some(&codex), ..Facts::default() };

    assert_eq!(all.permit(&ask(&id, Part::Works, &root, &with("claude", "work"), None, &of_claude)).unwrap_err(), Refused::OtherAgent { set_up: "codex".into() });
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &with("codex", "work"), None, &of_codex)).unwrap_err(), Refused::OtherAgent { set_up: "claude".into() });
    assert_eq!(all.permit(&ask(&id, Part::Works, &root, &with("codex", "work"), None, &of_codex)).unwrap().ready.key, "codex");
    // What is known of another agent is not used for this one: what is not in hand is not confirmed, and is no refusal.
    let ready = all.permit(&ask(&id, Part::Talks, &root, &with("claude", "work"), None, &of_codex)).unwrap().ready;
    assert!(ready.unconfirmed.contains(&Unconfirmed::Health), "{:?}", ready.unconfirmed);
}

#[test]
fn what_is_wrong_is_said_in_the_order_it_is_asked_and_each_refusal_says_what_to_do() {
    let root = project_folder("permit-order");
    let (mut all, id) = world(&root);
    let claude = health("claude", signed_in());
    let facts = Facts { health: Some(&claude), ..Facts::default() };
    let absent = health("claude", Found::default());
    let not_here = Facts { health: Some(&absent), ..Facts::default() };
    let off = Facts { switched_off: true, ..facts };
    let who = with("claude", "work");
    let above = root.parent().unwrap().to_path_buf();

    assert!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).is_ok());
    let missing = AssistantId::fresh(|_| false).unwrap();
    assert_eq!(all.permit(&ask(&missing, Part::Talks, &root, &who, None, &facts)).unwrap_err(), Refused::Assistant(Fault::Unknown(missing.clone())));
    assert_eq!(all.permit(&ask(&id, Part::Talks, &above, &who, None, &facts)).unwrap_err(), Refused::Place(Denied::NotAllowed));
    let elsewhere = Identity { host: "build-box".into(), ..who.clone() };
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &elsewhere, None, &facts)).unwrap_err(), Refused::Place(Denied::OtherComputer));
    match all.permit(&ask(&id, Part::Talks, &root, &who, None, &not_here)).unwrap_err() {
        Refused::Agent(stop) => assert_eq!((stop.why, stop.next), (Why::NotInstalled, Next::Install)),
        other => panic!("{other:?}"),
    }
    match all.permit(&ask(&id, Part::Talks, &root, &who, None, &off)).unwrap_err() {
        Refused::Agent(stop) => assert_eq!((stop.why, stop.next), (Why::SwitchedOff, Next::TurnOn)),
        other => panic!("{other:?}"),
    }

    // The folder is asked before the agent, and which agent it is before what the agent can do.
    assert_eq!(all.permit(&ask(&id, Part::Talks, &above, &with("codex", "work"), None, &not_here)).unwrap_err(), Refused::Place(Denied::NotAllowed));
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &with("codex", "work"), None, &not_here)).unwrap_err(), Refused::OtherAgent { set_up: "claude".into() });

    all.archive(&id, 1, 5).unwrap();
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).unwrap_err(), Refused::Assistant(Fault::Archived(id.clone())));
}

#[test]
fn a_conversation_is_gone_back_to_only_as_the_account_it_was_made_on_and_only_for_its_part_and_project() {
    let (root, other_root) = (project_folder("permit-binding"), project_folder("permit-binding-two"));
    let (mut all, id) = world(&root);
    all.grant(&id, 1, boundary::grant("", &other_root, 3).unwrap(), 3).unwrap();
    let claude = health("claude", signed_in());
    let facts = Facts { health: Some(&claude), ..Facts::default() };
    let (work, home) = (with("claude", "work"), with("claude", "home"));
    let project = all.permit(&ask(&id, Part::Talks, &root, &work, None, &facts)).unwrap().cleared.project.clone();
    let bound = all.bind(&id, Part::Talks, &project, &work, 4).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();

    assert!(all.permit(&ask(&id, Part::Talks, &root.join("src"), &work, Some(&bound), &facts)).is_ok());
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &home, Some(&bound), &facts)).unwrap_err(), Refused::Binding(Fault::Binding(Mismatch::Account)), "nothing of the conversation of one account is used on another");
    assert_eq!(all.permit(&ask(&id, Part::Talks, &other_root, &work, Some(&bound), &facts)).unwrap_err(), Refused::Binding(Fault::Binding(Mismatch::Project)));
    let stranger = BindingId::fresh(|_| false).unwrap();
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &work, Some(&stranger), &facts)).unwrap_err(), Refused::Binding(Fault::NoBinding(stranger.clone())));

    // A binding is for the part that it was made for, even where the one agent does both.
    let solo = all.create(Draft { allowed: vec![boundary::grant("", &root, 5).unwrap()], ..personal("Solo") }, 5).unwrap();
    let talks = all.bind(&solo, Part::Talks, &project, &work, 6).unwrap();
    assert!(all.permit(&ask(&solo, Part::Talks, &root, &work, Some(&talks), &facts)).is_ok());
    assert!(matches!(all.permit(&ask(&solo, Part::Works, &root, &work, Some(&talks), &facts)), Err(Refused::Binding(Fault::Scope(_)))));

    // An account that is gone ends what was made on it, and the use says so.
    assert_eq!(all.end_account("", "claude", "work", 7), 2);
    let ended = Refused::Binding(Fault::Binding(Mismatch::Retired(Ended::AccountGone)));
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &work, Some(&bound), &facts)).unwrap_err(), ended);
    // The same assistant on the account that is there now is a new binding, and has nothing of the old one.
    let fresh = all.bind(&id, Part::Talks, &project, &home, 8).unwrap();
    let now = all.permit(&ask(&id, Part::Talks, &root, &home, Some(&fresh), &facts)).unwrap().binding.unwrap();
    assert_eq!((now.generation, now.conversation.as_deref(), now.tasks.len()), (2, None, 0));
}

#[test]
fn nothing_that_was_found_at_one_use_is_kept_for_the_next() {
    let root = project_folder("permit-again");
    let (mut all, id) = world(&root);
    let claude = health("claude", signed_in());
    let facts = Facts { health: Some(&claude), ..Facts::default() };
    let off = Facts { switched_off: true, ..facts };
    let who = with("claude", "work");
    let project = all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).unwrap().cleared.project.clone();

    assert!(matches!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &off)), Err(Refused::Agent(_))));
    assert!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).is_ok(), "it was switched on again");

    all.revoke(&id, 1, &project, 5).unwrap();
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).unwrap_err(), Refused::Place(Denied::NotAllowed));
    all.grant(&id, 2, boundary::grant("", &root, 6).unwrap(), 6).unwrap();
    assert!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).is_ok());

    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(all.permit(&ask(&id, Part::Talks, &root, &who, None, &facts)).unwrap_err(), Refused::Place(Denied::FolderMissing));
}

#[test]
fn every_refusal_has_words_that_say_what_is_the_matter() {
    let root = project_folder("permit-words");
    let (all, id) = world(&root);
    let absent = health("claude", Found::default());
    let not_here = Facts { health: Some(&absent), ..Facts::default() };
    let Err(Refused::Agent(stop)) = all.permit(&ask(&id, Part::Talks, &root, &with("claude", "work"), None, &not_here)) else { panic!("it is not installed") };
    for refused in [
        Refused::Assistant(Fault::Unknown(id.clone())),
        Refused::Assistant(Fault::Archived(id.clone())),
        Refused::Place(Denied::NotAllowed),
        Refused::OtherAgent { set_up: "codex".into() },
        Refused::Agent(stop),
        Refused::Binding(Fault::Binding(Mismatch::Account)),
        Refused::Binding(Fault::Scope("the binding is for the other part of this assistant's work")),
    ] {
        let words = refused.to_string();
        assert!(words.len() > 10 && !words.contains('{') && !words.contains("Refused"), "{words}");
    }
}

#[test]
fn replacing_a_folder_at_the_same_path_requires_a_new_binding() {
    let root = project_folder("replacement-binding");
    let (mut all, id) = world(&root);
    let facts = Facts::default();
    let who = with("claude", "");
    let project = all.clear(&id, "", &root).unwrap().project;
    let old = all.bind(&id, Part::Talks, &project, &who, 3).unwrap();
    let resume = ask(&id, Part::Talks, &root, &who, Some(&old), &facts);
    assert!(all.permit(&resume).is_ok());
    std::fs::rename(&root, root.with_file_name("previous")).unwrap();
    std::fs::create_dir(&root).unwrap();
    assert!(matches!(all.permit(&resume), Err(Refused::Place(_))));
    all.grant(&id, 1, boundary::grant("", &root, 4).unwrap(), 4).unwrap();
    assert!(matches!(all.permit(&resume), Err(Refused::Binding(_))));
    let fresh = all.bind(&id, Part::Talks, &project, &who, 5).unwrap();
    assert_ne!(old, fresh);
    assert!(all.permit(&ask(&id, Part::Talks, &root, &who, Some(&fresh), &facts)).is_ok());
}
