//! Opening an assistant: the one Thread it has in a Project, begun the first time and gone back to after that, also after a restart, for three stand-in agents; a conversation that the agent
//! no longer has is said and not made up; and only the agent that talks is asked about.

use super::agent::{Facts, Next, Part, Why};
use super::binding::Identity;
use super::boundary::Denied;
use super::fixtures::{health, personal, place, seat, signed_in, store_at};
use super::id::AssistantId;
use super::opening::{Fresh, Opening, plan, plan_for, remember, start_over};
use super::permit::Refused;
use super::record::Draft;
use super::store::Store;
use std::path::PathBuf;

fn folder(tag: &str) -> PathBuf {
    let one = crate::testkit::scratch::fresh(&format!("assistants-opening-{tag}")).join("one");
    std::fs::create_dir_all(one.join("src")).unwrap();
    one
}

/// An assistant that talks with the agent `key` and may be used in `one`.
fn made(store: &Store, key: &str, one: &std::path::Path) -> AssistantId {
    let id = store.create(Draft { talks: seat(key), ..personal(&format!("Helper {key}")) }).unwrap();
    store.allow_folder(&id, 1, one).unwrap();
    id
}

fn who(key: &str, account: &str) -> Identity {
    Identity { host: String::new(), agent: key.into(), account: account.into() }
}

#[test]
fn the_first_opening_begins_a_conversation_and_after_the_agent_names_it_the_next_goes_back_to_it_also_after_a_restart() {
    for key in ["claude", "codex", "omp"] {
        let one = folder(key);
        let path = place(&format!("opening-{key}"));
        let store = store_at(&path);
        let id = made(&store, key, &one);
        let healthy = health(key, signed_in());
        let facts = Facts { health: Some(&healthy), ..Facts::default() };

        let first = plan(&store.read(), &id, "", &one.join("src"), &facts);
        let Opening::Begin { talks, cleared, why } = first else { panic!("{key}: {first:?}") };
        assert_eq!((talks.agent.as_str(), why), (key, Fresh::First));
        assert_eq!(cleared.folder, crate::os_fs::canonical(one.join("src")).unwrap());

        // The Thread comes up, the agent says its conversation, and the assistant is tied to it.
        let binding = remember(&store, &id, &cleared, &who(key, "work"), "conv-1").unwrap();
        let again = plan_for(&store.read(), &id, "", "work", &one, &facts);
        assert!(matches!(&again, Opening::Resume { conversation, binding: b, .. } if conversation == "conv-1" && *b == binding), "{key}: {again:?}");

        // The app is closed and opened again: nothing is held in memory.
        let restarted = store_at(&path);
        let after = plan_for(&restarted.read(), &id, "", "work", &one, &facts);
        assert!(matches!(&after, Opening::Resume { conversation, .. } if conversation == "conv-1"), "{key}: {after:?}");
        // The same Thread saying its conversation again changes nothing.
        assert_eq!(remember(&restarted, &id, &cleared, &who(key, "work"), "conv-1").unwrap(), binding);
    }
}

#[test]
fn starting_over_ends_only_the_tie_and_the_old_conversation_is_never_given_to_the_new_one() {
    let one = folder("lost");
    let store = store_at(&place("opening-lost"));
    let id = made(&store, "claude", &one);
    let Opening::Begin { cleared, .. } = plan(&store.read(), &id, "", &one, &Facts::default()) else { panic!() };
    let binding = remember(&store, &id, &cleared, &who("claude", ""), "conv-1").unwrap();
    // Asking what opening would do changes nothing.
    assert!(matches!(plan(&store.read(), &id, "", &one, &Facts::default()), Opening::Resume { .. }));
    assert!(store.read().get(&id).unwrap().bindings.iter().all(|have| have.is_active()));

    start_over(&store, &id, &binding).unwrap();
    let read = store.read();
    let old = read.get(&id).unwrap().bindings.iter().find(|have| have.id == binding).unwrap();
    assert_eq!(old.conversation.as_deref(), Some("conv-1"), "the old tie keeps what it was tied to: nothing of the agent's files is touched");
    let Opening::Begin { cleared, .. } = plan(&read, &id, "", &one, &Facts::default()) else { panic!("the next opening begins a new conversation") };
    let next = remember(&store, &id, &cleared, &who("claude", ""), "conv-2").unwrap();
    assert_ne!(next, binding);
    assert!(store.attach_conversation(&id, &next, "conv-1").is_err(), "the conversation that was lost is never given to the new tie");
}

#[test]
fn an_opened_assistant_whose_agent_never_said_its_conversation_begins_anew() {
    let one = folder("unnamed");
    let store = store_at(&place("opening-unnamed"));
    let id = made(&store, "claude", &one);
    let project = store.read().get(&id).unwrap().allowed[0].project.clone();
    store.bind(&id, Part::Talks, &project, &who("claude", "")).unwrap();
    match plan(&store.read(), &id, "", &one, &Facts::default()) {
        Opening::Begin { why, .. } => assert_eq!(why, Fresh::Unnamed),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_the_agent_that_talks_is_asked_about_and_the_one_that_works_is_not_looked_at() {
    let one = folder("works");
    let store = store_at(&place("opening-works"));
    let id = made(&store, "claude", &one);
    let revision = store.read().get(&id).unwrap().revision;
    store.edit(&id, revision, super::lifecycle::Edit { works: Some(Some(seat("codex"))), ..Default::default() }).unwrap();
    // The agent that works is not installed at all; the one that talks is fine.
    let codex = health("codex", crate::agents_health::Found::default());
    let claude = health("claude", signed_in());
    let read = store.read();
    let facts_of = |part: Part| Facts { health: Some(if part == Part::Talks { &claude } else { &codex }), ..Facts::default() };
    assert!(read.get(&id).unwrap().standing(Part::Works, &facts_of(Part::Works)).blocked().is_some());
    let opened = plan(&read, &id, "", &one, &facts_of(Part::Talks));
    let Opening::Begin { talks, .. } = opened else { panic!("{opened:?}") };
    assert_eq!(talks.agent, "claude", "a simple question is the one agent's one answer: the executor is not part of opening");
    // And the other way round: the agent that talks is the one that stops it (what is known of another agent is not used).
    let claude_gone = health("claude", crate::agents_health::Found::default());
    let blocked = plan(&read, &id, "", &one, &Facts { health: Some(&claude_gone), ..Facts::default() });
    let Opening::Stopped(Refused::Agent(stop)) = blocked else { panic!("{blocked:?}") };
    assert!(matches!(stop.why, Why::Faulty { .. } | Why::NotInstalled | Why::SignedOut) || stop.next == Next::PickAgent || stop.next == Next::Install, "{stop:?}");
}

#[test]
fn an_assistant_is_not_opened_where_it_is_not_allowed_or_after_it_was_put_away_or_by_a_card_that_this_build_does_not_have() {
    let one = folder("stopped");
    let elsewhere = folder("stopped-else");
    let store = store_at(&place("opening-stopped"));
    let id = made(&store, "claude", &one);
    assert_eq!(plan(&store.read(), &id, "", &elsewhere, &Facts::default()), Opening::Stopped(Refused::Place(Denied::NotAllowed)));
    let unknown = store.create(Draft { talks: seat("an-agent-of-a-later-build"), ..personal("Later") }).unwrap();
    store.allow_folder(&unknown, 1, &one).unwrap();
    let stopped = plan(&store.read(), &unknown, "", &one, &Facts::default());
    assert!(matches!(&stopped, Opening::Stopped(Refused::Agent(stop)) if matches!(stop.why, Why::UnknownAgent { .. }) && stop.next == Next::PickAgent), "{stopped:?}");
    assert!(stopped.seat().is_none());
    store.archive(&id, store.read().get(&id).unwrap().revision).unwrap();
    assert!(matches!(plan(&store.read(), &id, "", &one, &Facts::default()), Opening::Stopped(Refused::Assistant(_))));
}

#[test]
fn what_was_tied_on_one_account_is_not_used_on_another() {
    let one = folder("account");
    let store = store_at(&place("opening-account"));
    let id = made(&store, "claude", &one);
    let Opening::Begin { cleared, .. } = plan(&store.read(), &id, "", &one, &Facts::default()) else { panic!() };
    let work = remember(&store, &id, &cleared, &who("claude", "work"), "conv-work").unwrap();
    // The person is signed in as another account when the Thread says its conversation: a new tie, with nothing of the old.
    let home = remember(&store, &id, &cleared, &who("claude", "home"), "conv-home").unwrap();
    assert_ne!(work, home);
    let read = store.read();
    assert!(matches!(plan(&read, &id, "", &one, &Facts::default()), Opening::Stopped(Refused::Binding(_))));
    assert!(matches!(plan_for(&read, &id, "", "work", &one, &Facts::default()), Opening::Stopped(Refused::Binding(_))));
    let resumed = plan_for(&read, &id, "", "home", &one, &Facts::default());
    assert!(matches!(&resumed, Opening::Resume { conversation, binding, .. } if conversation == "conv-home" && *binding == home), "{resumed:?}");
}

#[test]
fn returning_to_an_older_project_survives_restart_and_a_failed_save_leaves_no_empty_tie() {
    let a = folder("return-a");
    let b = folder("return-b");
    let path = place("return-project");
    let store = store_at(&path);
    let id = made(&store, "codex", &a);
    store.allow_folder(&id, store.read().get(&id).unwrap().revision, &b).unwrap();
    let healthy = health("codex", signed_in());
    let facts = Facts { health: Some(&healthy), ..Facts::default() };
    let identity = who("codex", "work");
    let Opening::Begin { cleared: first, .. } = plan(&store.read(), &id, "", &a, &facts) else { panic!("first project") };
    let one = remember(&store, &id, &first, &identity, "first").unwrap();
    let Opening::Begin { cleared: second, .. } = plan(&store.read(), &id, "", &b, &facts) else { panic!("second project") };
    assert!(remember(&store, &id, &second, &identity, "first").is_err());
    assert_eq!(store_at(&path).read().get(&id).unwrap().bindings.len(), 1);
    remember(&store, &id, &second, &identity, "second").unwrap();
    let last = || {
        let saved = store_at(&path).read();
        let root = super::opening::last_folder(saved.get(&id).unwrap()).unwrap();
        let Opening::Resume { conversation, .. } = plan_for(&saved, &id, "", "work", root, &facts) else { panic!("resume") };
        conversation
    };
    assert_eq!(last(), "second");
    super::opening::visited(&store, &id, &one).unwrap();
    assert_eq!(last(), "first");
    store.revoke_project(&id, store.read().get(&id).unwrap().revision, &first.project).unwrap();
    assert_eq!(last(), "second");
}

#[test]
fn the_selected_home_chat_survives_rename_restart_and_failed_new_chats() {
    use super::opening::{save_session, visited};
    let path = place("siblings");
    let store = store_at(&path);
    let id = store.create(Draft { talks: seat("claude"), ..personal("Garden") }).unwrap();
    let home = store.home_of(&id, "Garden");
    std::fs::create_dir_all(&home).unwrap();
    store.allow_folder(&id, 1, &home).unwrap();
    let cleared = store.clear(&id, "", &home).unwrap();
    let local = who("claude", "");
    let first = remember(&store, &id, &cleared, &local, "garden-a").unwrap();
    let add = |session| save_session(&store, &id, &cleared, &local, session, Some(&first));
    assert!(add("garden-a").is_err());
    assert!(add(" ").is_err());
    let second = add("garden-b").unwrap();
    assert_eq!(add("garden-b").unwrap(), second);
    assert!(remember(&store, &id, &cleared, &local, "unexpected").is_err());
    assert!(save_session(&store, &id, &cleared, &who("claude", "other"), "garden-c", Some(&first)).is_err());
    store.rename(&id, "Orchard", store.read().get(&id).unwrap().revision).unwrap();
    for selected in [&first, &second] {
        visited(&store, &id, selected).unwrap();
        let read = store_at(&path).read();
        let one = read.get(&id).unwrap();
        assert_eq!(one.bindings.len(), 2);
        let root = super::opening::last_folder(one).unwrap();
        // The saved root resolves aliases such as /var on macOS.
        assert_eq!(root, home.canonicalize().unwrap());
        assert!(matches!(plan(&read, &id, "", root, &Facts::default()), Opening::Resume { binding, .. } if &binding == selected));
    }
    store.revoke_project(&id, store.read().get(&id).unwrap().revision, &cleared.project).unwrap();
    assert!(visited(&store, &id, &second).is_err());
    assert!(add("garden-c").is_err());
    assert!(super::opening::last_folder(store_at(&path).read().get(&id).unwrap()).is_none());
}
