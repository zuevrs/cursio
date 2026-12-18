//! The sheet that makes and changes assistants: what it needs, what it makes, what a change ends, and that a step that is refused writes nothing. Real folders in a scratch place, stand-in
//! agents: nothing is started and no account is read.

use super::Fault;
use super::agent::Part;
use super::binding::{Ended, Identity};
use super::boundary::Denied;
use super::fixtures::{place, store_at};
use super::lines::agent_name;
use super::record::Scope;
use super::sheet::{Consequence, Fields, Form, Missing, Reach, consequences, save};
use super::store::Store;
use std::path::PathBuf;

/// Two Project folders side by side.
fn two_projects(tag: &str) -> (PathBuf, PathBuf) {
    let top = crate::testkit::scratch::fresh(&format!("assistants-sheet-{tag}"));
    let (one, two) = (top.join("one"), top.join("two"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root).unwrap();
    }
    (one, two)
}

fn named(reach: Reach, name: &str, agent: &str, folders: &[&PathBuf]) -> Fields {
    Fields { name: name.into(), agent: agent.into(), role: "reviews diffs".into(), folders: folders.iter().map(|folder| (*folder).clone()).collect(), ..Fields::empty(reach, None) }
}

fn store(tag: &str) -> Store {
    store_at(&place(tag))
}

#[test]
fn a_sheet_says_what_is_missing_in_the_order_it_is_filled_and_nothing_is_made_without_being_asked() {
    let mut fields = Fields::empty(Reach::Project, None);
    assert_eq!(fields.missing(), Some(Missing::Name));
    fields.name = "  ".into();
    assert_eq!(fields.missing(), Some(Missing::Name), "blank words are no name");
    fields.name = "Mira".into();
    assert_eq!(fields.missing(), Some(Missing::Agent));
    fields.agent = "claude".into();
    assert_eq!(fields.missing(), Some(Missing::Project), "a Project's own assistant needs its Project");
    fields.folders = vec![PathBuf::from("/somewhere")];
    assert_eq!(fields.missing(), None);
    let personal = Fields { reach: Reach::Personal, folders: Vec::new(), ..fields };
    assert_eq!(personal.missing(), None, "a personal one may be made before any Project is allowed to it");

    let path = place("nothing-made");
    assert!(store_at(&path).read().all().is_empty() && !path.exists(), "a store that nobody wrote to lists nothing and leaves no file");
}

#[test]
fn a_personal_assistant_is_made_allowed_nowhere_with_no_conversation_and_no_task() {
    let (one, _) = two_projects("personal");
    let store = store("personal");
    let id = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[]), "").unwrap();
    let read = store.read();
    let made = read.get(&id).unwrap();
    assert_eq!((made.name.as_str(), made.role.as_str(), &made.scope, made.talks.agent.as_str()), ("Mira", "reviews diffs", &Scope::Personal, "claude"));
    assert!(made.allowed.is_empty() && made.works.is_none() && made.bindings.is_empty(), "no Project, no executor, no conversation, no task is made with it");
    assert_eq!(made.revision, 1);
    assert!(read.usable_in("", &one).is_empty(), "being the person's own is no leave to go into a folder");

    let named_one = named(Reach::Personal, "Rhea", "codex", &[&one]);
    let id = save(&store, &Form::New, &named_one, "").unwrap();
    assert_eq!(store.read().get(&id).unwrap().allowed.len(), 1);
    assert_eq!(store.read().usable_in("", &one).len(), 1);
}

#[test]
fn a_projects_assistant_has_that_project_and_none_other() {
    let (one, two) = two_projects("project");
    let store = store("project");
    let id = save(&store, &Form::New, &named(Reach::Project, "Mira", "claude", &[&one]), "").unwrap();
    let read = store.read();
    let made = read.get(&id).unwrap();
    assert!(matches!(&made.scope, Scope::Project { project } if *project == made.allowed[0].project));
    assert_eq!(made.allowed.len(), 1);
    assert!(read.clear(&id, "", &two).is_err(), "it is not let into another Project");

    let both = save(&store, &Form::New, &named(Reach::Project, "Other", "claude", &[&one, &two]), "");
    assert!(matches!(both, Err(Fault::Scope(_))), "{both:?}");
    let none = save(&store, &Form::New, &named(Reach::Project, "Third", "claude", &[]), "");
    assert!(matches!(none, Err(Fault::Scope(_))), "{none:?}");
    assert_eq!(store.read().all().len(), 1, "what was refused was not made");
}

#[test]
fn the_agent_that_does_the_work_is_kept_only_where_it_is_another() {
    let store = store("works");
    let mut fields = named(Reach::Personal, "Mira", "claude", &[]);
    let same = save(&store, &Form::New, &Fields { works_agent: "claude".into(), ..fields.clone() }, "").unwrap();
    assert_eq!(store.read().get(&same).unwrap().works, None, "the same agent with the same model is the one agent");
    fields.name = "Rhea".into();
    fields.works_agent = "codex".into();
    fields.works_model = "a-model".into();
    let id = save(&store, &Form::New, &fields, "").unwrap();
    let works = store.read().get(&id).unwrap().works.clone().unwrap();
    assert_eq!((works.agent.as_str(), works.model.as_deref()), ("codex", Some("a-model")));
}

#[test]
fn a_model_for_the_work_with_the_same_agent_is_kept_as_that_agent_with_that_model() {
    let store = store("works-same");
    let mut fields = named(Reach::Personal, "Mira", "claude", &[]);
    fields.model = "big".into();
    fields.works_model = "small".into();
    let id = save(&store, &Form::New, &fields, "").unwrap();
    let works = store.read().get(&id).unwrap().works.clone().expect("the work has a model of its own");
    assert_eq!((works.agent.as_str(), works.model.as_deref()), ("claude", Some("small")), "the model typed for the work is the talking agent's");
    // The model that it talks with, said for the work too, is the one agent; and no model for the work with no agent for it is no seat at all.
    fields.name = "Rhea".into();
    fields.works_model = "big".into();
    let same = save(&store, &Form::New, &fields, "").unwrap();
    assert_eq!(store.read().get(&same).unwrap().works, None);
    fields.name = "Ada".into();
    fields.works_model = String::new();
    let none = save(&store, &Form::New, &fields, "").unwrap();
    assert_eq!(store.read().get(&none).unwrap().works, None);
}

#[test]
fn a_name_is_free_in_a_scope_once_and_the_same_word_in_the_other_scope_is_another_name() {
    let (one, _) = two_projects("names");
    let store = store("names");
    save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[]), "").unwrap();
    for typed in ["Mira", "mira", " MIRA  "] {
        let again = save(&store, &Form::New, &named(Reach::Personal, typed, "claude", &[]), "");
        assert!(matches!(again, Err(Fault::NameTaken { .. })), "{typed}: {again:?}");
    }
    save(&store, &Form::New, &named(Reach::Project, "Mira", "claude", &[&one]), "").unwrap();
    assert_eq!(store.read().all().len(), 2);
}

#[test]
fn a_folder_that_is_gone_refuses_the_whole_sheet_and_writes_nothing() {
    let (one, _) = two_projects("gone");
    let store = store("gone");
    let missing = one.join("not-there");
    let made = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[&missing]), "");
    assert_eq!(made, Err(Fault::Place(Denied::FolderMissing)));
    assert!(store.read().all().is_empty());
}

#[test]
fn an_edit_changes_the_name_the_role_the_agent_and_the_projects_in_one_write_and_ends_what_was_tied_to_the_old_agent() {
    let (one, two) = two_projects("edit");
    let store = store("edit");
    let id = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[&one]), "").unwrap();
    let read = store.read();
    let project = read.get(&id).unwrap().allowed[0].project.clone();
    let who = Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let binding = store.bind(&id, Part::Talks, &project, &who).unwrap();
    store.attach_conversation(&id, &binding, "conv-1").unwrap();

    let seen = store.read().get(&id).unwrap().revision;
    let fields = Fields { name: "Mia".into(), role: "writes tests".into(), agent: "codex".into(), model: "a-model".into(), folders: vec![two.clone()], ..named(Reach::Personal, "Mia", "codex", &[]) };
    assert_eq!(save(&store, &Form::Edit { id: id.clone(), seen }, &fields, "").unwrap(), id);
    let after = store.read();
    let changed = after.get(&id).unwrap();
    assert_eq!((changed.name.as_str(), changed.role.as_str(), changed.talks.agent.as_str(), changed.talks.model.as_deref()), ("Mia", "writes tests", "codex", Some("a-model")));
    assert_eq!(changed.former_names, vec!["Mira".to_string()], "the old name is kept for it");
    assert_eq!(changed.allowed.len(), 1);
    assert_eq!(changed.allowed[0].root, crate::os_fs::canonical(&two).unwrap().to_string_lossy());
    assert!(after.usable_in("", &one).is_empty() && after.usable_in("", &two).len() == 1);
    let old = changed.bindings.iter().find(|have| have.id == binding).unwrap();
    assert!(old.retired.is_some_and(|retired| retired.why == Ended::ProjectTakenBack || retired.why == Ended::AgentChanged), "{old:?}");
    assert_eq!(old.conversation.as_deref(), Some("conv-1"), "the conversation is still known to be its own: nothing of it was removed");
    assert!(changed.revision > seen);
}

#[test]
fn a_sheet_that_sat_open_is_refused_when_the_assistant_was_changed_meanwhile() {
    let store = store("stale");
    let id = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[]), "").unwrap();
    let seen = store.read().get(&id).unwrap().revision;
    store.rename(&id, "Mia", seen).unwrap();
    let late = save(&store, &Form::Edit { id: id.clone(), seen }, &named(Reach::Personal, "Mira", "codex", &[]), "");
    assert!(matches!(late, Err(Fault::Stale { .. })), "{late:?}");
    let after = store.read();
    assert_eq!((after.get(&id).unwrap().name.as_str(), after.get(&id).unwrap().talks.agent.as_str()), ("Mia", "claude"));
}

#[test]
fn a_step_that_is_refused_leaves_the_steps_before_it_unwritten() {
    let (one, _) = two_projects("refused");
    let path = place("refused");
    let store = store_at(&path);
    save(&store, &Form::New, &named(Reach::Personal, "Taken", "claude", &[]), "").unwrap();
    let id = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[]), "").unwrap();
    let seen = store.read().get(&id).unwrap().revision;
    let bytes = std::fs::read(&path).unwrap();

    // A role and an agent that would be fine, and a name that is taken: nothing of it is made.
    let fields = Fields { role: "other".into(), ..named(Reach::Personal, "Taken", "codex", &[]) };
    assert!(matches!(save(&store, &Form::Edit { id: id.clone(), seen }, &fields, ""), Err(Fault::NameTaken { .. })));
    // And a folder that is gone.
    let fields = named(Reach::Personal, "Mia", "codex", &[&one.join("gone")]);
    assert_eq!(save(&store, &Form::Edit { id: id.clone(), seen }, &fields, ""), Err(Fault::Place(Denied::FolderMissing)));
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "a refusal writes nothing");
    let after = store.read();
    let kept = after.get(&id).unwrap();
    assert_eq!((kept.name.as_str(), kept.role.as_str(), kept.talks.agent.as_str(), kept.revision), ("Mira", "reviews diffs", "claude", seen));
}

#[test]
fn whose_an_assistant_is_does_not_change_and_an_archived_one_is_not_edited() {
    let (one, _) = two_projects("whose");
    let store = store("whose");
    let id = save(&store, &Form::New, &named(Reach::Project, "Mira", "claude", &[&one]), "").unwrap();
    let seen = store.read().get(&id).unwrap().revision;
    let to_personal = save(&store, &Form::Edit { id: id.clone(), seen }, &named(Reach::Personal, "Mira", "claude", &[&one]), "");
    assert!(matches!(to_personal, Err(Fault::Scope(_))), "{to_personal:?}");

    store.archive(&id, seen).unwrap();
    let seen = store.read().get(&id).unwrap().revision;
    let late = save(&store, &Form::Edit { id: id.clone(), seen }, &named(Reach::Project, "Mira", "codex", &[&one]), "");
    assert_eq!(late, Err(Fault::Archived(id.clone())));
}

#[test]
fn the_sheet_says_what_a_change_ends_before_it_is_saved() {
    let (one, two) = two_projects("says");
    let store = store("says");
    let id = save(&store, &Form::New, &named(Reach::Personal, "Mira", "claude", &[&one]), "").unwrap();
    let read = store.read();
    let project = read.get(&id).unwrap().allowed[0].project.clone();
    let who = Identity { host: String::new(), agent: "claude".into(), account: String::new() };
    let binding = store.bind(&id, Part::Talks, &project, &who).unwrap();
    store.attach_conversation(&id, &binding, "conv-1").unwrap();
    let read = store.read();
    let form = Form::Edit { id: id.clone(), seen: read.get(&id).unwrap().revision };

    let same = Fields::of(read.get(&id).unwrap());
    assert_eq!(consequences(&read, &form, &same), Vec::new(), "a sheet that says what is so already changes nothing");
    assert_eq!(consequences(&read, &Form::New, &same), Vec::new());

    let changed = Fields { name: "Mia".into(), agent: "codex".into(), folders: vec![two.clone()], ..same };
    let said = consequences(&read, &form, &changed);
    assert!(said.contains(&Consequence::Renamed { was: "Mira".into() }), "{said:?}");
    assert!(said.contains(&Consequence::NewAgent { part: Part::Talks, was: agent_name("claude"), now: agent_name("codex"), conversations: 1 }), "{said:?}");
    assert!(said.iter().any(|one| matches!(one, Consequence::TakenBack { conversations: 1, .. })), "{said:?}");
    assert!(said.iter().any(|one| matches!(one, Consequence::Allowed { .. })), "{said:?}");
    assert!(!said.iter().any(|one| matches!(one, Consequence::NewAgent { part: Part::Works, .. })), "the work is said only where it has an agent of its own: {said:?}");
}
