//! The gate over the tasks: what takes a task out of a look, each time and at once, and what does not bring it back.

use super::access::{Gated, Hidden, Standing};
use super::fixtures::*;
use crate::task_find::hit::Said;
use crate::task_find::port::Tasks as _;
use crate::assistants::agent::Part;
use crate::assistants::binding::{Ended, Identity, Mismatch};
use crate::assistants::boundary::Denied;

fn gate(world: &World) -> Gated {
    Gated::read(&world.people(), &world.tasks(), &*world.ground)
}

fn who(agent: &str, account: &str) -> Identity {
    Identity { host: String::new(), agent: agent.into(), account: account.into() }
}

#[test]
fn a_task_of_an_assistant_in_use_in_its_project_may_be_looked_at() {
    let mut world = World::new("gate-open");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app));
    let gate = gate(&world);
    assert_eq!(gate.views().len(), 1);
    assert_eq!(gate.views()[0].standing, Standing::Checked);
    assert!(gate.why_hidden(&task).is_none());
}

#[test]
fn an_assistant_that_is_put_away_shows_nothing_and_the_same_one_brought_back_shows_it_again() {
    let mut world = World::new("gate-archive");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Check the parser"));
    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    let gate = gate(&world);
    assert!(gate.views().is_empty());
    assert_eq!(gate.why_hidden(&task), Some(&Hidden::Archived));
    let seen = world.assistant(&mira).revision;
    world.people().restore(&mira, seen, None).unwrap();
    assert_eq!(super::fixtures::tasks_of(&world.find("parser")), vec![task.to_string()]);
}

#[test]
fn an_assistant_that_was_let_go_of_leaves_its_tasks_to_nobody_even_when_its_name_is_taken_again() {
    let mut world = World::new("gate-let-go");
    let app = world.folder("app");
    let old = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&old, &app).title("Check the parser"));
    let seen = world.assistant(&old).revision;
    world.people().archive(&old, seen).unwrap();
    let seen = world.assistant(&old).revision;
    world.people().let_go(&old, seen).unwrap();
    let new = world.personal("Mira", &[&app]);
    assert_ne!(old, new);
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::NoAssistant));
    // The new Mira is a new assistant: what the old one was given is not hers, by name or in any other way.
    let found = world.find("@Mira parser");
    assert!(found.hits.is_empty());
}

#[test]
fn a_project_that_was_taken_back_hides_its_tasks_and_a_new_allowance_does_not_give_them_back() {
    let mut world = World::new("gate-revoke");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    let in_app = world.add(Spec::new(&mira, &app).title("Check the parser").made(1_000));
    let in_lib = world.add(Spec::new(&mira, &lib).title("Check the parser too").made(1_000));
    assert_eq!(world.find("parser").hits.len(), 2);

    let seen = world.assistant(&mira).revision;
    world.people().revoke_project(&mira, seen, &app.project).unwrap();
    let gate_now = gate(&world);
    assert_eq!(gate_now.why_hidden(&in_app), Some(&Hidden::Project));
    assert!(gate_now.why_hidden(&in_lib).is_none());
    assert_eq!(tasks_of(&world.find("parser")), vec![in_lib.to_string()]);

    // Allowed again later: a new decision. What the earlier one covered stays out; what is made under the new one is looked at.
    let seen = world.assistant(&mira).revision;
    world.people_at(2_000).allow_folder(&mira, seen, &app.path).unwrap();
    assert_eq!(gate(&world).why_hidden(&in_app), Some(&Hidden::Superseded));
    let newer = world.add(Spec::new(&mira, &app).title("Check the parser again").made(2_100));
    let found = world.find("parser");
    assert!(tasks_of(&found).contains(&newer.to_string()));
    assert!(!tasks_of(&found).contains(&in_app.to_string()));
}

#[test]
fn a_project_assistant_has_nothing_in_another_project() {
    let mut world = World::new("gate-scope");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let ann = world.of_project("Ann", &app);
    let stray = world.add(Spec::new(&ann, &lib));
    assert_eq!(gate(&world).why_hidden(&stray), Some(&Hidden::Project));
}

#[test]
fn a_folder_that_is_gone_or_is_another_one_hides_its_tasks() {
    let mut world = World::new("gate-folder");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    let in_app = world.add(Spec::new(&mira, &app));
    let in_lib = world.add(Spec::new(&mira, &lib));
    // `app` is taken away. `lib` is moved aside and another folder is made in its place while the first still lies there, so it cannot be given the same number by the system.
    std::fs::remove_dir_all(&app.path).unwrap();
    let aside = lib.path.with_file_name("lib-aside");
    std::fs::rename(&lib.path, &aside).unwrap();
    std::fs::create_dir_all(&lib.path).unwrap();
    let gate = gate(&world);
    assert!(matches!(gate.why_hidden(&in_app), Some(Hidden::Folder(_))));
    assert!(matches!(gate.why_hidden(&in_lib), Some(Hidden::Folder(Denied::ProjectChanged { .. }))));
}

#[test]
fn an_account_that_is_another_now_hides_the_tasks_made_on_the_first_and_none_that_cannot_be_read_is_shown() {
    let mut world = World::new("gate-account");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).agent("codex").account("work"));
    world.ground.sign_in("codex", "private");
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Account { now: Some("private".into()) }));
    assert!(world.find("parser").hits.is_empty());
    // The same account again is the same access again.
    world.ground.sign_in("codex", "work");
    assert_eq!(world.find("parser").hits.len(), 1);
    // What cannot be told is not guessed.
    world.ground.sign_out("codex");
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Account { now: None }));
}

#[test]
fn a_task_that_a_conversation_handed_out_is_shown_only_while_that_conversation_holds() {
    let mut world = World::new("gate-binding");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let binding = world.people().bind(&mira, Part::Talks, &app.project, &who("claude", "work")).unwrap();
    // Codex does the work, so that what moves with the account of Claude's conversation is the conversation and not the agent that works.
    let task = world.add(Spec::new(&mira, &app).agent("codex").binding(&binding));
    assert!(gate(&world).why_hidden(&task).is_none());

    // Losing the local caller account is not proof of the binding's old identity.
    world.ground.sign_out("claude");
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Account { now: None }));
    world.ground.sign_in("claude", "work");
    assert!(gate(&world).why_hidden(&task).is_none());

    // The Thread that handed it out is on another account now.
    world.ground.sign_in("claude", "private");
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Binding(Mismatch::Account)));
    world.ground.sign_in("claude", "work");
    assert!(gate(&world).why_hidden(&task).is_none());

    // The conversation was ended: a new one is another, and carries nothing of this.
    world.people().close_binding(&mira, &binding).unwrap();
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Binding(Mismatch::Retired(Ended::Closed))));
    let again = world.people().bind(&mira, Part::Talks, &app.project, &who("claude", "work")).unwrap();
    assert_ne!(binding, again);
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Binding(Mismatch::Retired(Ended::Closed))));
}

#[test]
fn the_end_of_an_account_takes_its_tasks_out_of_a_look() {
    let mut world = World::new("gate-account-gone");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let binding = world.people().bind(&mira, Part::Talks, &app.project, &who("claude", "work")).unwrap();
    let task = world.add(Spec::new(&mira, &app).binding(&binding));
    assert_eq!(world.find("parser").hits.len(), 1);
    assert_eq!(world.people().end_account("", "claude", "work").unwrap(), 1);
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::Binding(Mismatch::Retired(Ended::AccountGone))));
    assert!(world.find("parser").hits.is_empty());
}

#[test]
fn a_binding_that_the_assistant_does_not_have_hides_the_task() {
    let mut world = World::new("gate-no-binding");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let other = world.personal("Other", &[&app]);
    let theirs = world.people().bind(&other, Part::Talks, &app.project, &who("claude", "work")).unwrap();
    let task = world.add(Spec::new(&mira, &app).binding(&theirs));
    assert_eq!(gate(&world).why_hidden(&task), Some(&Hidden::NoBinding));
}

#[test]
fn a_task_of_another_computer_is_kept_to_its_record_and_that_computer_is_never_asked() {
    let mut world = World::new("gate-far");
    let (far, project) = world.far("Mira", "laptop", "/srv/app");
    let somewhere = world.folder("somewhere");
    let task = world.add(Spec::new(&far, &somewhere).far("laptop", &project, "/srv/app").title("Check the parser").child("remote-1"));
    let gate = gate(&world);
    assert_eq!(gate.views().len(), 1);
    assert_eq!(gate.views()[0].standing, Standing::Elsewhere);
    assert!(gate.why_hidden(&task).is_none());
    assert_eq!(world.ground.asked_far(), 0);
    // An assistant of this Computer has nothing that ran on another.
    let app = world.folder("app");
    let here = world.personal("Here", &[&app]);
    let strayed = world.add(Spec::new(&here, &app).far("laptop", &app.project, &app.root()));
    assert_eq!(super::access::Gated::read(&world.people(), &world.tasks(), &*world.ground).why_hidden(&strayed), Some(&Hidden::Computer));
    assert_eq!(world.ground.asked_far(), 0);
}

#[test]
fn what_may_be_looked_at_has_a_stamp_that_moves_when_it_changes() {
    let mut world = World::new("gate-stamp");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    world.add(Spec::new(&mira, &app));
    world.add(Spec::new(&mira, &lib));
    let library = world.library();
    let before = library.stamp();
    assert_eq!(library.stamp(), before);
    let seen = world.assistant(&mira).revision;
    world.people().revoke_project(&mira, seen, &lib.project).unwrap();
    assert_ne!(library.stamp(), before);
}

#[test]
fn a_task_that_is_not_to_be_looked_at_is_not_judged_into_a_pick() {
    let mut world = World::new("gate-one");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app));
    assert!(Gated::read_one(&world.people(), &world.tasks(), &*world.ground, &task).is_ok());
    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    assert!(matches!(Gated::read_one(&world.people(), &world.tasks(), &*world.ground, &task), Err(None)));
}

#[test]
fn files_that_cannot_be_read_say_so_and_show_no_task() {
    let mut world = World::new("gate-unreadable");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app));
    // A newer build wrote the file: it is left as it is, and nothing of it is looked at.
    std::fs::write(&world.tasks_file, br#"{"version": 9999, "operations": []}"#).unwrap();
    let found = world.find("parser");
    assert!(found.hits.is_empty());
    assert!(matches!(found.said, Said::Unreadable(_)));
}
