//! A new assistant that begins from another one or from picked messages: what fills the sheet, what is left behind, and that what is saved has an identity of its own. Real folders in a scratch place,
//! stand-in agents: nothing is started, no account is read and no model is asked.

use super::agent::Part;
use super::binding::Identity;
use super::derive::{Said, from_messages, like, of_role};
use super::fixtures::{of_project, place, store_at};
use super::id::AssistantId;
use super::lifecycle::Edit;
use super::record::Scope;
use super::sheet::{Fields, Form, Missing, Reach, save};
use super::store::Store;
use super::{Fault, names};
use std::path::PathBuf;

/// Two Project folders side by side.
fn project_folders(tag: &str) -> (PathBuf, PathBuf) {
    let top = crate::testkit::scratch::fresh(&format!("assistants-derive-{tag}"));
    let (one, two) = (top.join("one"), top.join("two"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root).unwrap();
    }
    (one, two)
}

/// An assistant that has all that must not come over: two agents with their models, a Project that it is allowed in and a conversation that it is tied to.
fn worn(store: &Store, root: &PathBuf) -> AssistantId {
    let fields = Fields {
        name: "Mira".into(),
        role: "reviews diffs".into(),
        agent: "claude".into(),
        model: "big".into(),
        works_agent: "codex".into(),
        works_model: "small".into(),
        folders: vec![root.clone()],
        ..Fields::empty(Reach::Personal, None)
    };
    let id = save(store, &Form::New, &fields, "").unwrap();
    let project = store.read().get(&id).unwrap().allowed[0].project.clone();
    let who = Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let binding = store.bind(&id, Part::Talks, &project, &who).unwrap();
    store.attach_conversation(&id, &binding, "conv-1").unwrap();
    id
}

/// What a person types into the sheet of a new assistant that began as `fields` is.
fn named(fields: Fields, name: &str) -> Fields {
    Fields { name: name.into(), ..fields }
}

#[test]
fn the_copy_keeps_only_its_own_instructions_and_a_change_retires_an_approval() {
    use crate::assistant_grants::rule::standing_of;

    let (one, _) = project_folders("instructions");
    let store = store_at(&place("instructions"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let mut edit = Fields::of(&source);
    edit.conversation_rules = "Leave invoices alone".into();
    save(&store, &Form::Edit { id: id.clone(), seen: source.revision }, &edit, "").unwrap();
    let original = store.read().get(&id).unwrap().clone();
    assert_ne!(standing_of(&source), standing_of(&original));
    assert_ne!(source.revision, original.revision);
    let mut copy = like(&original, None);
    assert!(copy.conversation_rules.is_empty());
    assert!(of_role(&original.role, None).conversation_rules.is_empty());
    copy.name = "Bea".into();
    copy.conversation_rules = "Use grouped totals".into();
    let made = save(&store, &Form::New, &copy, "").unwrap();
    let bea = store.read().get(&made).unwrap().clone();
    assert_eq!(Fields::of(&bea), copy);
    let form = Form::Edit { id: made.clone(), seen: bea.revision };
    copy.role = "reviews estimates".into();
    copy.conversation_rules = "first\nsecond".into();
    assert!(matches!(save(&store, &form, &copy, ""), Err(Fault::Text(_))));
    assert_eq!(store.read().get(&made), Some(&bea));
    copy.conversation_rules.clear();
    save(&store, &form, &copy, "").unwrap();
    assert!(store.read().get(&made).unwrap().conversation_rules.is_empty());
    assert_eq!(store.read().get(&id), Some(&original));
}

#[test]
fn a_sheet_that_begins_from_an_assistant_has_its_role_and_agents_and_no_name_and_no_project() {
    let (one, _) = project_folders("fill");
    let store = store_at(&place("fill"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    assert_eq!(source.allowed.len(), 1, "the source is allowed in a Project, and has a conversation");

    let fields = like(&source, None);
    assert_eq!(
        (fields.role.as_str(), fields.agent.as_str(), fields.model.as_str(), fields.works_agent.as_str(), fields.works_model.as_str()),
        ("reviews diffs", "claude", "big", "codex", "small")
    );
    assert!(fields.name.is_empty(), "a name is one assistant's: the person gives the new one its own");
    assert!(fields.folders.is_empty(), "the Projects that the source is allowed in are access that was given to the source");
    assert_eq!(fields.reach, Reach::Personal);
    assert_eq!(fields.missing(), Some(Missing::Name), "and it cannot be saved as it stands: the person has to say what it is called");
}

#[test]
fn the_only_project_a_new_sheet_names_is_the_folder_the_person_is_in() {
    let (one, two) = project_folders("folder");
    let store = store_at(&place("folder"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let fields = like(&source, Some(two.clone()));
    assert_eq!(fields.folders, vec![two], "the Project of where they stand, as a plain new assistant names it");
    assert!(!fields.folders.contains(&one), "never the Project of the source");
}

#[test]
fn a_folder_that_the_source_is_allowed_in_is_no_start_for_the_copy_however_it_is_named() {
    let (one, two) = project_folders("stand-in");
    let store = store_at(&place("stand-in"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();

    // The person stands in a Project that the source is allowed in. That is access that was given to the source: the sheet of the copy does not begin with it, and the person chooses.
    assert!(like(&source, Some(one.clone())).folders.is_empty(), "never the Project of the source, even where the person is in it");
    // The same folder by another name is the same Project.
    #[cfg(unix)]
    {
        let alias = one.parent().unwrap().join("alias");
        std::os::unix::fs::symlink(&one, &alias).unwrap();
        assert!(like(&source, Some(alias)).folders.is_empty(), "a link to the Project is no other Project");
    }
    // A Project that the source is not allowed in begins the sheet as it does a plain new assistant's, and the rest of the sheet is what it was.
    let there = like(&source, Some(two.clone()));
    assert_eq!(there.folders, vec![two.clone()]);
    assert_eq!((there.role.as_str(), there.agent.as_str(), there.works_agent.as_str()), ("reviews diffs", "claude", "codex"));

    // A Project's own assistant is the same, and still needs a Project that the person chooses.
    let kit = store.create(of_project("Kit", &one.to_string_lossy())).unwrap();
    let kit = store.read().get(&kit).unwrap().clone();
    let fields = like(&kit, Some(one.clone()));
    assert!(fields.folders.is_empty(), "its own Project is not begun with either");
    assert_eq!((fields.reach, named(fields, "Wren").missing()), (Reach::Project, Some(Missing::Project)));
    assert_eq!(like(&kit, Some(two.clone())).folders, vec![two]);
}

#[test]
fn a_projects_assistant_gives_its_kind_but_not_its_project() {
    let (one, two) = project_folders("kind");
    let store = store_at(&place("kind"));
    let id = store.create(of_project("Kit", &one.to_string_lossy())).unwrap();
    let source = store.read().get(&id).unwrap().clone();
    assert!(matches!(source.scope, Scope::Project { .. }));

    let fields = named(Fields { agent: "claude".into(), ..like(&source, None) }, "Wren");
    assert_eq!(fields.reach, Reach::Project);
    assert_eq!(fields.missing(), Some(Missing::Project), "a Project's assistant needs a Project, and the source's is not handed over: the person chooses");
    let fields = Fields { folders: vec![two], ..fields };
    assert_eq!(fields.missing(), None);
}

#[test]
fn what_is_saved_from_such_a_sheet_is_a_new_identity_with_none_of_the_sources_ties() {
    let (one, two) = project_folders("own");
    let store = store_at(&place("own"));
    let id = worn(&store, &one);
    let before = store.read();
    let source = before.get(&id).unwrap().clone();
    assert!(!source.bindings.is_empty() && source.former_names.is_empty());

    let made = save(&store, &Form::New, &named(like(&source, Some(two.clone())), "Wren"), "").unwrap();
    let after = store.read();
    let new = after.get(&made).unwrap();
    assert_ne!(made, id, "an id of its own");
    assert_eq!((new.name.as_str(), new.role.as_str(), new.talks.agent.as_str()), ("Wren", "reviews diffs", "claude"));
    assert!(new.bindings.is_empty(), "no conversation or task of the source is its own");
    assert!(new.former_names.is_empty() && new.other.is_empty() && new.archived.is_none());
    assert_eq!(new.allowed.len(), 1, "allowed where the person said, and nowhere else");
    assert_eq!(new.allowed[0].root, crate::os_fs::canonical(&two).unwrap().to_string_lossy());
    assert_eq!(after.get(&id), before.get(&id), "the source is exactly what it was: nothing of it was moved, shared or changed");
    assert_eq!(after.all().len(), 2);
}

#[test]
fn a_record_with_keys_that_this_build_does_not_know_passes_none_of_them_on() {
    let (one, _) = project_folders("unknown");
    let store = store_at(&place("unknown"));
    let id = worn(&store, &one);
    let clean = store.read().get(&id).unwrap().clone();
    let mut rich = clean.clone();
    for key in ["memory", "grants", "jobs", "schedules", "secrets"] {
        rich.other.insert(key.to_string(), serde_json::json!({ "kept": ["something that belongs to the source"] }));
    }
    assert_eq!(like(&rich, None), like(&clean, None), "what a record carries besides what the sheet asks for is not looked at");
}

#[test]
fn a_change_to_either_assistant_afterwards_never_reaches_the_other() {
    let (one, two) = project_folders("apart");
    let store = store_at(&place("apart"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let made = save(&store, &Form::New, &named(like(&source, Some(two)), "Wren"), "").unwrap();

    let seen = store.read().get(&id).unwrap().revision;
    store.edit(&id, seen, Edit { role: Some("writes the changelog".into()), ..Edit::default() }).unwrap();
    let now = store.read();
    assert_eq!(now.get(&made).unwrap().role, "reviews diffs", "a change to the source leaves the new one as the person saw it");

    let seen = now.get(&made).unwrap().revision;
    store.edit(&made, seen, Edit { role: Some("answers email".into()), ..Edit::default() }).unwrap();
    assert_eq!(store.read().get(&id).unwrap().role, "writes the changelog", "and a change to the new one leaves the source alone");
}

#[test]
fn a_sheet_that_is_left_writes_nothing() {
    let (one, _) = project_folders("left");
    let file = place("left");
    let store = store_at(&file);
    let id = worn(&store, &one);
    let kept = std::fs::read(&file).unwrap();

    let source = store.read().get(&id).unwrap().clone();
    let _filled_and_left = named(like(&source, None), "Wren");
    assert_eq!(std::fs::read(&file).unwrap(), kept, "filling a sheet makes nothing: the file is the bytes it was");
    assert_eq!(store.read().all().len(), 1);
}

#[test]
fn a_source_that_was_changed_or_put_away_meanwhile_does_not_stop_or_change_the_new_one() {
    let (one, two) = project_folders("stale");
    let store = store_at(&place("stale"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let sheet = named(like(&source, Some(two)), "Wren");

    // The source goes away from another window while the sheet is open.
    store.archive(&id, source.revision).unwrap();
    let made = save(&store, &Form::New, &sheet, "").expect("what the person saw and confirmed is what is made");
    let after = store.read();
    assert_eq!(after.get(&made).unwrap().role, "reviews diffs");
    assert!(after.get(&made).unwrap().is_active() && !after.get(&id).unwrap().is_active(), "the new one is in use, the source stays put away");
}

#[test]
fn the_name_of_the_source_is_not_given_a_second_time() {
    let (one, _) = project_folders("taken");
    let store = store_at(&place("taken"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let made = save(&store, &Form::New, &named(like(&source, None), "Mira"), "");
    assert!(matches!(made, Err(Fault::NameTaken { .. })), "{made:?}");
    assert_eq!(store.read().all().len(), 1, "nothing was made");
}

#[test]
fn the_kind_and_the_agent_are_the_persons_to_change_before_it_is_made() {
    let (one, two) = project_folders("choose");
    let store = store_at(&place("choose"));
    let id = store.create(of_project("Kit", &one.to_string_lossy())).unwrap();
    let source = store.read().get(&id).unwrap().clone();
    let fields = Fields { reach: Reach::Personal, agent: "codex".into(), folders: vec![two], ..named(like(&source, None), "Wren") };
    let made = save(&store, &Form::New, &fields, "").unwrap();
    let new = store.read().get(&made).unwrap().clone();
    assert_eq!(new.scope, Scope::Personal);
    assert_eq!(new.talks.agent, "codex");
    assert!(matches!(store.read().get(&id).unwrap().scope, Scope::Project { .. }), "and the source is the Project's own still");
}

#[test]
fn a_sheet_from_a_proposed_role_has_that_role_and_nothing_chosen_for_the_person() {
    let (one, _) = project_folders("role");
    let fields = of_role("triages bug reports", Some(one.clone()));
    assert_eq!((fields.role.as_str(), fields.reach), ("triages bug reports", Reach::Personal));
    assert!(fields.name.is_empty() && fields.agent.is_empty() && fields.model.is_empty() && fields.works_agent.is_empty());
    assert_eq!(fields.folders, vec![one], "only the folder that they are in, as a plain new assistant has");
    assert_eq!(fields.missing(), Some(Missing::Name));
}

fn person(text: &str) -> Said<'_> {
    Said { person: true, text }
}

fn agent(text: &str) -> Said<'_> {
    Said { person: false, text }
}

#[test]
fn the_first_line_of_what_the_person_asked_is_what_is_proposed() {
    let picked = [agent("Sure, I can help with that."), person("Review my diffs for races and missing locks.\nThanks a lot"), person("Also check the tests.")];
    assert_eq!(from_messages(&picked), "Review my diffs for races and missing locks.");
}

#[test]
fn the_same_messages_always_give_the_same_words_and_only_these_messages_count() {
    let picked = [person("Write release notes from merged pull requests")];
    assert_eq!(from_messages(&picked), from_messages(&picked));
    let more = [person("Write release notes from merged pull requests"), person("Review my diffs for races and missing locks")];
    assert_eq!(from_messages(&more), "Write release notes from merged pull requests", "what is not picked is not read, and what is picked later in the run does not move the first");
    assert_eq!(from_messages(&more[1..]), "Review my diffs for races and missing locks");
}

#[test]
fn marks_of_markdown_and_blocks_of_code_are_not_words() {
    let text = "```sh\nrm -rf target\n```\n\n## 1. > - Write release notes\tfrom   merged pull requests\nsecond line";
    assert_eq!(from_messages(&[person(text)]), "Write release notes from merged pull requests");
    assert_eq!(from_messages(&[person("**Bold** words here")]), "**Bold** words here", "a star that is no bullet stays");
}

#[test]
fn the_role_keeps_the_request_after_a_code_example_in_a_return_separated_message() {
    for end in ["\r", "\r\n", "\n"] {
        let words = ["~~~~markdown", "~~~", "code fragment here", "~~~~", "Review user reports"].join(end);
        assert_eq!(from_messages(&[person(&words)]), "Review user reports");
    }
}

#[test]
fn the_role_skips_code_examples_with_shorter_or_mixed_fences_and_quoted_blocks() {
    for example in [
        "-\t```rust\ncode fragment here\n```",
        "1.\t~~~\ncode fragment here\n~~~",
        "~~~~markdown\n~~~\ncode fragment here\n~~~~",
        "~~~markdown\n```\ncode fragment here\n~~~",
        "> ~~~rs\n> code fragment here\n> ~~~",
        "~~~markdown\n~~~more\ncode fragment here\n~~~",
        "~~~markdown\n> ~~~\n- ~~~\ncode fragment here\n~~~",
    ] {
        let words = format!("{example}\nReview user reports");
        assert_eq!(from_messages(&[person(&words)]), "Review user reports", "{example}");
    }
}

#[test]
fn a_line_with_too_few_words_gives_way_to_a_longer_one_and_the_longest_is_taken_when_none_is_long_enough() {
    let picked = [person("ok"), person("Triage bugs"), person("Please triage the bug reports")];
    assert_eq!(from_messages(&picked), "Please triage the bug reports");
    assert_eq!(from_messages(&[person("ok"), person("Triage bugs")]), "Triage bugs");
    assert_eq!(from_messages(&[person("ok"), person("hi")]), "ok", "the earliest of lines that are alike");
}

#[test]
fn where_the_person_said_nothing_among_the_picked_messages_the_others_are_what_there_is() {
    let picked = [agent("I will keep the changelog up to date"), agent("Another thing the agent said")];
    assert_eq!(from_messages(&picked), "I will keep the changelog up to date");
}

#[test]
fn nothing_is_proposed_where_the_messages_have_no_words() {
    assert_eq!(from_messages(&[]), "");
    assert_eq!(from_messages(&[person("   \n\t\n"), person("```\nonly code\n```"), agent("")]), "");
}

#[test]
fn a_line_that_is_too_long_is_cut_at_a_word_and_the_cut_shows() {
    let long = (1..=60).map(|n| format!("word{n}")).collect::<Vec<_>>().join(" ");
    let role = from_messages(&[person(&long)]);
    assert!(role.ends_with('\u{2026}'), "{role}");
    assert!(crate::graphemes::clusters(&role).count() <= names::MOST_WORD, "{role}");
    let kept = role.trim_end_matches('\u{2026}');
    assert!(long.starts_with(kept) && long[kept.len()..].starts_with(' '), "it ends at a whole word: {role}");
    assert_eq!(names::line(&role, "role", true).unwrap(), role, "the sheet takes it as it is");
}

#[test]
fn a_secret_that_stands_in_the_words_is_hidden_and_what_the_sheet_would_refuse_is_not_proposed() {
    // Not a key: the shape of one, with letters that mean nothing.
    let key = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
    let role = from_messages(&[person(&format!("Use {key} to review pull requests"))]);
    assert!(!role.contains(key) && role.contains("review pull requests"), "{role}");
    assert_eq!(from_messages(&[person("Review\u{200b} my diffs for races")]), "", "a character that cannot be seen is a role that the sheet refuses, so none is proposed");
}

#[test]
fn trying_examples_on_a_copy_never_imports_access_or_replaces_its_seats() {
    let (one, _) = project_folders("examples");
    let store = store_at(&place("examples"));
    let id = worn(&store, &one);
    let source = store.read().get(&id).unwrap().clone();
    let mut fields = like(&source, Some(one));
    let before = fields.clone();
    let mut draft = super::derive::examples::Draft::default();
    for index in [Some(0), Some(2), None] {
        draft.choose(index, &mut fields.role, &mut fields.conversation_rules);
        assert!(fields.folders.is_empty());
        assert_eq!(fields.role, source.role);
        assert_eq!(!fields.conversation_rules.is_empty(), index.is_some());
    }
    assert_eq!(fields, before);
    assert_eq!(store.read().all().len(), 1);
}
