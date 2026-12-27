//! What a person does with an assistant after making it (a form, putting it away, bringing it back, letting go), and what a restart, two windows and a file of an older or a damaged shape do to it.

use super::agent::Part;
use super::binding::{Ended, Identity, MOST_TASKS, Mismatch, TaskRef};
use super::file::{Doc, Found, Loaded, READ_AT_MOST, VERSION};
use super::fixtures::{allowed, empty, personal, place, seat, store_at};
use super::id::{AssistantId, ProjectId};
use super::lifecycle::Edit;
use super::naming::{Context, Mention};
use super::record::{Assistant, Draft, Seat};
use super::snapshot::Snapshot;
use super::{Fault, MOST_ALLOWED, MOST_ASSISTANTS};
use serde_json::json;
use std::path::Path;

fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

/// The agent `agent` on the account whose folder is called `work`, on this Computer.
fn with(agent: &str) -> Identity {
    Identity { host: String::new(), agent: agent.into(), account: "work".into() }
}

/// An assistant that talks with claude and works with codex, and may be used in `/work/a`.
fn developer(all: &mut Snapshot) -> AssistantId {
    all.create(Draft { works: Some(seat("codex")), allowed: vec![allowed("/work/a")], ..personal("Dev") }, 1).unwrap()
}

fn ghost() -> AssistantId {
    AssistantId::fresh(|_| false).unwrap()
}

#[test]
fn a_form_changes_what_it_says_and_nothing_else_of_the_assistant() {
    let mut all = empty();
    let id = developer(&mut all);
    let a = project("/work/a");
    let bound = all.bind(&id, Part::Talks, &a, &with("claude"), 2).unwrap();
    let before = all.get(&id).unwrap().clone();

    let model = Seat { agent: "claude".into(), model: Some("opus".into()) };
    all.edit(&id, Edit { role: Some("  writes release notes ".into()), talks: Some(model.clone()), works: None }, 1, 9).unwrap();
    let now = all.get(&id).unwrap();
    assert_eq!((now.role.as_str(), &now.talks, now.revision, now.changed), ("writes release notes", &model, 2, 9));
    let rest = |one: &Assistant| (one.id.clone(), one.name.clone(), one.scope.clone(), one.host.clone(), one.works.clone(), one.allowed.clone(), one.bindings.clone(), one.made);
    assert_eq!(rest(now), rest(&before));
    assert!(all.binding_for_use(&id, &bound, &with("claude"), &a).is_ok(), "another model is the same agent: its conversation goes on");

    // What the form says is already so: nothing changes, and no revision moves for it.
    let same = Edit { role: Some("writes release notes".into()), talks: Some(model), works: Some(Some(seat("codex"))) };
    all.edit(&id, same, 2, 10).unwrap();
    all.edit(&id, Edit::default(), 2, 11).unwrap();
    let still = all.get(&id).unwrap();
    assert_eq!((still.revision, still.changed), (2, 9));
}

#[test]
fn a_form_made_from_an_old_view_or_for_an_assistant_that_cannot_be_changed_is_refused() {
    let mut all = empty();
    let id = developer(&mut all);
    all.rename(&id, "Developer", 1, 3).unwrap();
    let edit = Edit { role: Some("something else".into()), ..Edit::default() };
    assert_eq!(all.edit(&id, edit.clone(), 1, 4), Err(Fault::Stale { revision: 2 }));
    assert_eq!(all.get(&id).unwrap().role, "reviews diffs", "what a stale form says is not applied");
    let missing = ghost();
    assert_eq!(all.edit(&missing, edit.clone(), 1, 4), Err(Fault::Unknown(missing.clone())));
    all.archive(&id, 2, 5).unwrap();
    assert_eq!(all.edit(&id, edit, 3, 6), Err(Fault::Archived(id.clone())));
}

#[test]
fn a_form_with_a_part_that_cannot_be_kept_changes_nothing() {
    let mut all = empty();
    let id = developer(&mut all);
    let before = all.get(&id).unwrap().clone();
    for edit in [
        Edit { role: Some("fine".into()), talks: Some(seat("  ")), works: None },
        Edit { role: Some("fine".into()), talks: None, works: Some(Some(seat(""))) },
        Edit { role: Some("two\nlines".into()), ..Edit::default() },
    ] {
        assert!(matches!(all.edit(&id, edit, 1, 5), Err(Fault::Text(_))));
        assert_eq!(all.get(&id).unwrap(), &before, "no part of a refused form is applied");
    }
}

#[test]
fn another_agent_for_a_part_ends_the_bindings_of_that_part_and_the_other_part_goes_on() {
    let mut all = empty();
    let id = developer(&mut all);
    let a = project("/work/a");
    let talk = all.bind(&id, Part::Talks, &a, &with("claude"), 2).unwrap();
    let work = all.bind(&id, Part::Works, &a, &with("codex"), 2).unwrap();
    all.attach_conversation(&id, &work, "conv-w").unwrap();
    all.edit(&id, Edit { works: Some(Some(seat("gemini"))), ..Edit::default() }, 1, 7).unwrap();

    assert!(all.binding_for_use(&id, &talk, &with("claude"), &a).is_ok());
    assert_eq!(all.binding_for_use(&id, &work, &with("codex"), &a).unwrap_err(), Fault::Binding(Mismatch::Retired(Ended::AgentChanged)));
    // The new agent starts with nothing of the old agent's conversation, and the old conversation is still known to be the old binding's.
    let fresh = all.bind(&id, Part::Works, &a, &with("gemini"), 8).unwrap();
    assert_ne!(fresh, work);
    let now = all.binding_of(&id, Part::Works, &a).unwrap();
    assert_eq!((now.generation, now.conversation.as_deref(), now.tasks.len()), (2, None, 0));
    let (owner, old) = all.owner_of_conversation("", "codex", "conv-w").unwrap();
    assert_eq!((&owner.id, &old.id, old.retired.map(|retired| retired.why)), (&id, &work, Some(Ended::AgentChanged)));
    assert!(matches!(all.bind(&id, Part::Works, &a, &with("codex"), 9), Err(Fault::Scope(_))), "codex does not do this assistant's work any more");
}

#[test]
fn where_one_agent_does_both_parts_another_for_it_ends_both_and_naming_the_same_agent_for_the_work_ends_nothing() {
    let mut all = empty();
    let id = all.create(Draft { allowed: vec![allowed("/work/a")], ..personal("Solo") }, 1).unwrap();
    let a = project("/work/a");
    let talk = all.bind(&id, Part::Talks, &a, &with("claude"), 2).unwrap();
    let work = all.bind(&id, Part::Works, &a, &with("claude"), 2).unwrap();
    all.edit(&id, Edit { talks: Some(seat("codex")), ..Edit::default() }, 1, 3).unwrap();
    for ended in [&talk, &work] {
        assert_eq!(all.binding_for_use(&id, ended, &with("claude"), &a).unwrap_err(), Fault::Binding(Mismatch::Retired(Ended::AgentChanged)));
    }

    let on_codex = all.bind(&id, Part::Works, &a, &with("codex"), 4).unwrap();
    all.edit(&id, Edit { works: Some(Some(seat("codex"))), ..Edit::default() }, 2, 5).unwrap();
    all.edit(&id, Edit { works: Some(None), ..Edit::default() }, 3, 6).unwrap();
    assert!(all.binding_for_use(&id, &on_codex, &with("codex"), &a).is_ok(), "the agent that does the work is the same in each of these");
    assert_eq!(all.get(&id).unwrap().revision, 4);
}

#[test]
fn an_assistant_that_is_put_away_is_kept_whole_and_taken_out_of_every_use() {
    let mut all = empty();
    let id = developer(&mut all);
    let a = project("/work/a");
    let bound = all.bind(&id, Part::Talks, &a, &with("claude"), 2).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    all.attach_task(&id, &bound, "task-1", None, 3).unwrap();
    let before = all.get(&id).unwrap().clone();
    all.archive(&id, 1, 10).unwrap();

    let kept = all.get(&id).unwrap();
    assert_eq!((kept.archived, kept.revision, kept.changed), (Some(10), 2, 10));
    assert_eq!((&kept.bindings, &kept.name, &kept.allowed, &kept.talks, &kept.works), (&before.bindings, &before.name, &before.allowed, &before.talks, &before.works));
    assert_eq!(all.active().count(), 0);
    let at = Context::default();
    assert_eq!(all.mention("Dev", at), Mention::Nobody);
    assert!(all.suggest("", at).is_empty());
    assert_eq!(all.owner_of_conversation("", "claude", "conv-1").unwrap().0.id, id, "its conversation is still its own");

    let away = Fault::Archived(id.clone());
    assert_eq!(all.edit(&id, Edit::default(), 2, 11), Err(away.clone()));
    assert_eq!(all.archive(&id, 2, 11), Err(away.clone()));
    assert_eq!(all.rename(&id, "Other", 2, 11), Err(away.clone()));
    assert_eq!(all.bind(&id, Part::Talks, &a, &with("claude"), 11), Err(away.clone()));
    assert_eq!(all.attach_task(&id, &bound, "task-2", None, 11), Err(away.clone()));
    assert_eq!(all.binding_for_use(&id, &bound, &with("claude"), &a).unwrap_err(), away);
}

#[test]
fn bringing_an_assistant_back_gives_it_what_it_was_and_nothing_more() {
    let mut all = empty();
    let id = developer(&mut all);
    let a = project("/work/a");
    let bound = all.bind(&id, Part::Talks, &a, &with("claude"), 2).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    let before = all.get(&id).unwrap().bindings.clone();
    all.archive(&id, 1, 10).unwrap();
    all.restore(&id, 2, None, 20).unwrap();

    let back = all.get(&id).unwrap();
    assert_eq!((back.archived, back.revision, back.changed, back.name.as_str()), (None, 3, 20, "Dev"));
    assert_eq!(back.bindings, before, "its ties are as they were");
    assert!(all.binding_for_use(&id, &bound, &with("claude"), &a).is_ok());
    assert!(matches!(all.mention("dev", Context::default()), Mention::One(one) if one.id == id));

    assert!(matches!(all.restore(&id, 3, None, 21), Err(Fault::Scope(_))), "one that is in use is not brought back");
    all.archive(&id, 3, 22).unwrap();
    assert_eq!(all.restore(&id, 3, None, 23), Err(Fault::Stale { revision: 4 }));
    let missing = ghost();
    assert_eq!(all.restore(&missing, 1, None, 23), Err(Fault::Unknown(missing.clone())));
}

#[test]
fn a_name_that_another_took_while_it_was_away_is_not_taken_back() {
    let mut all = empty();
    let first = all.create(personal("Reviewer"), 1).unwrap();
    all.archive(&first, 1, 2).unwrap();
    let second = all.create(personal("reviewer"), 3).unwrap();
    assert_eq!(all.restore(&first, 2, None, 4), Err(Fault::NameTaken { by: second.clone() }));
    let away = all.get(&first).unwrap();
    assert_eq!((away.archived, away.revision), (Some(2), 2), "a refused restore changes nothing");

    all.restore(&first, 2, Some("Reviewer two"), 5).unwrap();
    let back = all.get(&first).unwrap();
    assert_eq!((back.name.as_str(), back.is_active()), ("Reviewer two", true));
    assert!(back.former_names.is_empty(), "a name that is another's is not kept for this one: {:?}", back.former_names);
    assert!(matches!(all.mention("Reviewer", Context::default()), Mention::One(one) if one.id == second));
    assert_eq!(all.restore(&first, 4, Some("Reviewer"), 6), Err(Fault::Scope("the assistant is in use: only one that was put away is brought back")));
}

#[test]
fn a_name_that_another_keeps_among_its_old_ones_is_not_taken_back_either() {
    let mut all = empty();
    let away = all.create(personal("Reviewer"), 1).unwrap();
    all.archive(&away, 1, 2).unwrap();
    let other = all.create(personal("Reviewer"), 3).unwrap();
    all.rename(&other, "Planner", 1, 4).unwrap();
    assert_eq!(all.restore(&away, 2, None, 5), Err(Fault::NameWasUsed { by: other.clone() }));
    all.release_former_name(&other, "reviewer", 6).unwrap();
    all.restore(&away, 2, None, 7).unwrap();
    assert_eq!(all.get(&away).unwrap().name, "Reviewer");
}

#[test]
fn the_old_names_of_an_assistant_that_another_holds_now_are_let_go_when_it_comes_back_and_the_others_are_kept() {
    let mut all = empty();
    let moved = all.create(personal("Old"), 1).unwrap();
    all.rename(&moved, "Reviewer", 1, 2).unwrap();
    all.archive(&moved, 2, 3).unwrap();
    all.create(personal("Old"), 4).unwrap();
    all.restore(&moved, 3, None, 5).unwrap();
    assert!(all.get(&moved).unwrap().former_names.is_empty(), "the name of another is not held for this one");

    let kept = all.create(personal("Alpha"), 6).unwrap();
    all.rename(&kept, "Beta", 1, 7).unwrap();
    all.archive(&kept, 2, 8).unwrap();
    all.restore(&kept, 3, None, 9).unwrap();
    assert_eq!(all.get(&kept).unwrap().former_names, ["Alpha"], "nobody holds this one: it is still kept");
}

#[test]
fn restored_chats_and_required_memory_stay_with_their_owner_and_project_after_reload() {
    use crate::assistant_memory::{file, scope::Anchor, store::Memory};
    use super::opening::{remember, save_session};

    let path = place("restore-projects");
    let store = store_at(&path);
    let data = path.parent().unwrap();
    let roots = [data.join("west"), data.join("east")];
    let id = store.create(personal("Delta")).unwrap();
    let home = store.home_of(&id, &store.read().get(&id).unwrap().name);
    let who = Identity { agent: "claude".into(), ..Identity::default() };
    for root in &roots {
        std::fs::create_dir(root).unwrap();
        let seen = store.read().get(&id).unwrap().revision;
        store.allow_folder(&id, seen, root).unwrap();
    }
    let a = store.clear(&id, "", &roots[0]).unwrap();
    let b = store.clear(&id, "", &roots[1]).unwrap();
    let main = remember(&store, &id, &a, &who, "west-main").unwrap();
    let extra = save_session(&store, &id, &a, &who, "west-extra", Some(&main)).unwrap();
    remember(&store, &id, &b, &who, "east-main").unwrap();
    assert!(save_session(&store, &id, &b, &who, "east-extra", Some(&extra)).is_err());

    let notes = Memory::at(file::place_in(data));
    let before = store.read();
    let at = Anchor::check(&before, &id, &a.project).unwrap();
    let rule = notes.change(|book, now| {
        let key = book.save(&at, "Keep the generated index.", None, now)?;
        book.require(&at, &key, 1, true, now)?;
        Ok(key)
    }).unwrap();
    let original = before.get(&id).unwrap();
    store.rename(&id, "Sable", original.revision).unwrap();
    store.archive(&id, store.read().get(&id).unwrap().revision).unwrap();
    assert!(Anchor::check(&store.read(), &id, &a.project).is_err());
    let peer = store.create(personal("Sable")).unwrap();
    store.allow_folder(&peer, 1, &roots[0]).unwrap();
    let away = store.read().get(&id).unwrap().revision;
    assert!(store.restore(&id, away, None).is_err());
    store.restore(&id, away, Some("Topaz")).unwrap();

    let after = store_at(&path).read();
    let back = after.get(&id).unwrap();
    assert_eq!(after.home_name(&home), Some(back.name.as_str()));
    assert_eq!(back.bindings, original.bindings);
    assert_eq!(super::reopen::draft_owner(&after, "west-extra", &who.agent, &roots[0]), Some((&id, &a.project)));
    assert!(super::reopen::draft_owner(&after, "west-extra", &who.agent, &roots[1]).is_none());
    assert_eq!(back.allowed, original.allowed);
    for tie in &back.bindings {
        assert!(super::reopen::eligible(&after, &id, tie));
        assert!(!super::reopen::eligible(&after, &peer, tie));
    }
    assert_eq!(Anchor::check(&after, &id, &a.project).unwrap(), at);
    let memory = Memory::at(file::place_in(data)).read();
    assert!(memory.of(&id, &a.project).any(|one| one.id == rule && one.required));
    assert!(memory.of(&id, &b.project).next().is_none());
    assert!(memory.of(&peer, &a.project).next().is_none());
}

#[test]
fn restoring_under_a_new_name_does_not_duplicate_a_peers_reserved_alias() {
    let path = place("restore-alias");
    let store = store_at(&path);
    let owner = store.create(personal("Quartz")).unwrap();
    store.rename(&owner, "Cedar", 1).unwrap();
    store.archive(&owner, 2).unwrap();
    let peer = store.create(personal("cedar")).unwrap();
    store.rename(&peer, "Linen", 1).unwrap();
    assert!(matches!(store.restore(&owner, 3, None), Err(Fault::NameWasUsed { .. })));
    assert!(store.restore(&owner, 3, Some("  LINEN ")).is_err());
    assert!(store.restore(&owner, 3, Some("@invalid")).is_err());
    assert!(!store.read().get(&owner).unwrap().is_active());
    store.restore(&owner, 3, Some("Opal")).unwrap();

    let reopened = store_at(&path).read();
    assert_eq!(reopened.get(&owner).unwrap().former_names, ["Quartz"]);
    assert_eq!(reopened.get(&peer).unwrap().former_names, ["cedar"]);
    assert!(matches!(reopened.mention("Cedar", Context::default()), Mention::Renamed(rows)
        if rows.len() == 1 && rows[0].id == peer));
}

#[test]
fn only_an_assistant_that_was_put_away_is_let_go_of_and_what_it_held_goes_with_it() {
    let mut all = empty();
    let keep = all.create(personal("Keeper"), 1).unwrap();
    let id = developer(&mut all);
    let bound = all.bind(&id, Part::Talks, &project("/work/a"), &with("claude"), 2).unwrap();
    all.attach_conversation(&id, &bound, "conv-1").unwrap();
    assert!(matches!(all.let_go(&id, 1), Err(Fault::Scope(_))), "it is put away first");
    all.archive(&id, 1, 3).unwrap();
    assert_eq!(all.let_go(&id, 1), Err(Fault::Stale { revision: 2 }));
    all.let_go(&id, 2).unwrap();

    assert!(all.get(&id).is_none());
    assert!(all.owner_of_conversation("", "claude", "conv-1").is_none());
    assert_eq!(all.all().iter().map(|one| &one.id).collect::<Vec<_>>(), [&keep]);
    assert_eq!(all.let_go(&id, 2), Err(Fault::Unknown(id.clone())));
    let again = developer(&mut all);
    assert_ne!(again, id, "an assistant of the same name and kind is another, with nothing of the one that went");
    assert_eq!(all.binding_of(&again, Part::Talks, &project("/work/a")), None);
}

#[test]
fn there_is_room_for_as_many_assistants_as_are_kept_and_letting_go_makes_room() {
    let mut all = empty();
    let ids: Vec<AssistantId> = (0..MOST_ASSISTANTS).map(|n| all.create(personal(&format!("Assistant {n}")), 1).unwrap()).collect();
    let full = Fault::Full { what: "assistants", most: MOST_ASSISTANTS };
    assert_eq!(all.create(personal("One too many"), 2), Err(full.clone()));
    all.archive(&ids[7], 1, 3).unwrap();
    assert_eq!(all.create(personal("One too many"), 4), Err(full), "one that is put away still takes room");
    all.let_go(&ids[7], 2).unwrap();
    all.create(personal("One too many"), 5).unwrap();
    assert_eq!(all.all().len(), MOST_ASSISTANTS);
}

#[test]
fn as_many_assistants_as_are_kept_with_all_that_each_may_hold_are_a_file_that_is_read_back_whole() {
    let mut all = empty();
    for n in 0..MOST_ASSISTANTS {
        let roots: Vec<_> = (0..MOST_ALLOWED).map(|k| allowed(&format!("/work/some/folder/of/a/person/project-{n}-{k}"))).collect();
        let projects: Vec<ProjectId> = roots.iter().map(|one| one.project.clone()).collect();
        let id = all.create(Draft { allowed: roots, works: Some(seat("codex")), ..personal(&format!("Assistant {n}")) }, 1).unwrap();
        for project in &projects {
            all.bind(&id, Part::Talks, project, &with("claude"), 2).unwrap();
            all.bind(&id, Part::Works, project, &with("codex"), 2).unwrap();
        }
        let at = all.assistants.len() - 1;
        for (i, have) in all.assistants[at].bindings.iter_mut().enumerate() {
            have.conversation = Some(format!("conversation-{n}-{i}-0123456789abcdef"));
            have.tasks = (0..MOST_TASKS).map(|t| TaskRef { id: format!("task-{n}-{i}-{t}"), native: Some(format!("native-{n}-{i}-{t}")), at: 1 }).collect();
        }
    }
    let bytes = serde_json::to_vec_pretty(&all.to_doc(1).unwrap()).unwrap();
    assert!(bytes.len() as u64 <= READ_AT_MOST, "a full set has to be a file that can be written and read back: {} bytes", bytes.len());
    let again = Snapshot::from_loaded(Loaded { doc: serde_json::from_slice::<Doc>(&bytes).unwrap(), found: Found::Read });
    assert_eq!(again.all(), all.all());
    assert!(again.unread().is_empty());
}

#[test]
fn what_is_put_away_and_brought_back_is_kept_through_a_restart_and_a_window_with_an_old_view_does_not_undo_another() {
    let path = place("lifecycle");
    let first = store_at(&path);
    let id = first.create(Draft { allowed: vec![allowed("/work/a")], ..personal("Reviewer") }).unwrap();
    let second = store_at(&path);
    let seen = second.read().get(&id).unwrap().revision;

    first.edit(&id, seen, Edit { role: Some("writes notes".into()), ..Edit::default() }).unwrap();
    assert_eq!(second.edit(&id, seen, Edit { role: Some("something else".into()), ..Edit::default() }), Err(Fault::Stale { revision: 2 }));
    assert_eq!(second.archive(&id, seen), Err(Fault::Stale { revision: 2 }));
    assert_eq!(store_at(&path).read().get(&id).unwrap().role, "writes notes", "what the first window made stays");

    let seen = second.read().get(&id).unwrap().revision;
    second.archive(&id, seen).unwrap();
    // A restart: nothing is held in memory, and what is on the disk is all there is.
    let restarted = store_at(&path);
    let read = restarted.read();
    let away = read.get(&id).unwrap();
    assert_eq!((away.archived, away.is_active(), read.active().count()), (Some(1_000), false, 0));
    restarted.restore(&id, away.revision, None).unwrap();
    let read = store_at(&path).read();
    let back = read.get(&id).unwrap();
    assert_eq!((back.is_active(), back.role.as_str(), back.revision), (true, "writes notes", 4));
    restarted.archive(&id, back.revision).unwrap();
    let seen = store_at(&path).read().get(&id).unwrap().revision;
    restarted.let_go(&id, seen).unwrap();
    assert!(store_at(&path).read().all().is_empty());
}

#[test]
fn restore_retries_after_a_blocked_switch_and_retires_prior_approvals_even_in_one_tick() {
    let path = place("restore-switch");
    let store = store_at(&path);
    let id = store.create(personal("Cedar")).unwrap();
    let peer = store.create(personal("Pine")).unwrap();
    let switches = path.with_file_name("availability");
    let standing = |snapshot: &Snapshot, owner: &AssistantId| crate::assistant_grants::rule::standing_of(snapshot.get(owner).unwrap());
    let original = standing(&store.read(), &id);
    let other = standing(&store.read(), &peer);
    store.archive(&id, 1).unwrap();
    std::fs::write(&switches, b"unrelated").unwrap();
    assert!(store.restore(&id, 2, None).is_err());
    assert_eq!(std::fs::read(&switches).unwrap(), b"unrelated");
    assert!(!store_at(&path).read().get(&id).unwrap().is_active());
    std::fs::remove_file(&switches).unwrap();
    assert!(store.restore(&id, 1, None).is_err());
    assert!(!switches.exists());
    store_at(&path).restore(&id, 2, None).unwrap();
    let restored = store_at(&path).read();
    let next = standing(&restored, &id);
    assert_ne!(original, next);
    assert_eq!(other, standing(&restored, &peer));
    assert!(crate::assistant_availability::paused_in(&switches, id.as_str()));
    assert!(!crate::assistant_availability::paused_in(&switches, peer.as_str()));
    store.archive(&id, 3).unwrap();
    store.restore(&id, 4, Some("Juniper")).unwrap();
    let again = store_at(&path).read();
    assert_ne!(next, standing(&again, &id));
    assert_eq!(again.get(&id).unwrap().name, "Juniper");
}

#[test]
fn nothing_outside_the_assistants_own_folder_is_touched_by_putting_away_bringing_back_or_letting_go() {
    let home = crate::testkit::scratch::fresh("assistants-sessions");
    let sessions = home.join("agent").join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("conv-1.jsonl"), "what was said\n").unwrap();
    std::fs::write(home.join("agent").join("settings.json"), "{}").unwrap();
    let tree = |root: &Path| {
        let mut found: Vec<(String, Vec<u8>)> = Vec::new();
        let mut open = vec![root.to_path_buf()];
        while let Some(folder) = open.pop() {
            for entry in std::fs::read_dir(&folder).unwrap().flatten() {
                match entry.file_type().unwrap().is_dir() {
                    true => open.push(entry.path()),
                    false => found.push((entry.path().to_string_lossy().into_owned(), std::fs::read(entry.path()).unwrap())),
                }
            }
        }
        found.sort();
        found
    };
    let before = tree(&home.join("agent"));

    let store = store_at(&super::file::place_in(&home));
    let id = store.create(Draft { allowed: vec![allowed("/work/a")], ..personal("Reviewer") }).unwrap();
    let bound = store.bind(&id, Part::Talks, &project("/work/a"), &with("claude")).unwrap();
    store.attach_conversation(&id, &bound, "conv-1").unwrap();
    store.archive(&id, 1).unwrap();
    store.restore(&id, 2, None).unwrap();
    store.archive(&id, 3).unwrap();
    store.let_go(&id, 4).unwrap();

    assert_eq!(tree(&home.join("agent")), before, "the agent's own files are as they were");
    let mut names: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["agent", "assistants"], "the only thing that was made is the assistants' own folder");
}

#[test]
fn changes_that_several_windows_make_at_the_same_moment_are_all_kept() {
    let path = place("threads");
    let names: Vec<String> = (0..6).map(|n| format!("Assistant {n}")).collect();
    std::thread::scope(|scope| {
        for name in &names {
            let path = &path;
            scope.spawn(move || {
                store_at(path).create(personal(name)).unwrap();
            });
        }
    });
    let read = store_at(&path).read();
    let mut kept: Vec<&str> = read.all().iter().map(|one| one.name.as_str()).collect();
    kept.sort_unstable();
    assert_eq!(kept, names.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(read.revision(), 6, "one write for each change, one after the other");
}

#[test]
fn of_several_windows_that_change_one_assistant_from_the_same_view_exactly_one_is_made() {
    let path = place("race");
    let id = store_at(&path).create(personal("Reviewer")).unwrap();
    let done: Vec<Result<(), Fault>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..6)
            .map(|n| {
                let (path, id) = (&path, &id);
                scope.spawn(move || store_at(path).edit(id, 1, Edit { role: Some(format!("role {n}")), ..Edit::default() }))
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    assert_eq!(done.iter().filter(|one| one.is_ok()).count(), 1);
    assert!(done.iter().filter_map(|one| one.as_ref().err()).all(|fault| *fault == Fault::Stale { revision: 2 }), "{done:?}");
    let read = store_at(&path).read();
    assert_eq!((read.get(&id).unwrap().revision, read.revision()), (2, 2), "one write for the making, one for the change that won");
}

#[test]
fn a_file_of_an_older_shape_with_rows_that_cannot_be_read_and_the_piece_of_a_cut_write_lose_nothing_when_a_change_is_made() {
    let path = place("older");
    let id = ghost();
    // As an earlier build wrote it: none of the later keys of a row, one key that this build does not know, a row that is no assistant, and a key of the file that is not known.
    let text = json!({
        "version": 1,
        "revision": 4,
        "assistants": [
            { "id": id.as_str(), "name": "Older", "scope": { "kind": "personal" }, "talks": { "agent": "claude" }, "added_later": { "deep": [1, 2] } },
            { "name": "A row with no id" },
        ],
        "added_later": "top",
    });
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text.to_string()).unwrap();
    let piece = path.with_file_name("assistants.json.999999999-1.part");
    std::fs::write(&piece, r#"{"version": 1, "assistants": [{"name": "Rev"#).unwrap();

    let store = store_at(&path);
    let read = store.read();
    assert_eq!((read.all().len(), read.unread().len(), read.revision()), (1, 1, 4));
    let older = read.get(&id).unwrap();
    assert_eq!((older.name.as_str(), older.role.as_str(), older.revision, older.bindings.len(), older.is_active()), ("Older", "", 0, 0, true));
    store.edit(&id, older.revision, Edit { role: Some("reads again".into()), ..Edit::default() }).unwrap();

    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written["revision"], 5);
    assert_eq!(written["added_later"], "top");
    assert_eq!(written["unread"], json!([{ "name": "A row with no id" }]));
    assert_eq!(written["assistants"][0]["added_later"], json!({ "deep": [1, 2] }));
    assert_eq!((written["assistants"][0]["name"].as_str(), written["assistants"][0]["role"].as_str()), (Some("Older"), Some("reads again")));
    assert!(!piece.exists(), "what a writer that was cut off left is taken away");
}

#[test]
fn a_file_of_a_newer_build_is_never_written_over_by_any_change() {
    let path = place("newer");
    let text = format!(r#"{{"version": {}, "assistants": [{{"made_by": "a newer build"}}]}}"#, VERSION + 1);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &text).unwrap();
    let store = store_at(&path);
    let missing = ghost();
    let faults = [
        store.create(personal("New")).unwrap_err(),
        store.edit(&missing, 1, Edit::default()).unwrap_err(),
        store.archive(&missing, 1).unwrap_err(),
        store.restore(&missing, 1, None).unwrap_err(),
        store.let_go(&missing, 1).unwrap_err(),
        store.rename(&missing, "Other", 1).unwrap_err(),
        store.bind(&missing, Part::Talks, &project("/work/a"), &with("claude")).unwrap_err(),
    ];
    for fault in faults {
        assert_eq!(fault, Fault::Newer(u64::from(VERSION) + 1));
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is as the newer build left it");
    assert!(store.read().all().is_empty());
}
