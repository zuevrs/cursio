//! A conversation that two helpers both hold a tie to is the Thread of neither (`Snapshot::sole_holder_of`): the window does not choose one of them for the person, so the Thread is told nothing in either
//! helper's name. Both helpers are kept in a file of the test's own, the second one talks with another agent (a second tie of one agent to one conversation is refused when it is made), and no agent runs.

use super::super::assistants_tests::claude_thread;
use super::*;
use crate::assistants::record::Draft;
use crate::testkit::assistants::seat;
use crate::wire::AgentState;

#[gpui_kit::test]
fn a_conversation_that_two_helpers_both_hold_is_the_thread_of_neither_and_is_told_nothing_in_a_name(cx: &mut TestAppContext) {
    let Stage { _holds, ws, store, memory, .. } = stage(cx, "twice", &[(TAB, "one")]);
    let root = project_folder("told-twice");
    let root_text = root.to_string_lossy().to_string();
    let mira = store.create(of_project("Mira", &root_text)).expect("made");
    let kit = store.create(Draft { talks: seat("codex"), ..of_project("Kit", &root_text) }).expect("made");
    let at = Anchor::check(&store.read(), &mira, &ProjectId::of("", &root)).expect("Mira is allowed in the Project");
    memory.change(|book, moment| book.save(&at, "Keep the answers under ten lines", None, moment)).expect("kept");
    tie(&store, &mira, &root, "claude", "conv-twice");
    claude_thread(cx, &ws, TAB, &root, "conv-twice", AgentState::Working);
    changed(cx, &ws);

    let whose = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.assistant_of_pane(TAB, &ws.assistants_seen().snapshot, cx));
    assert_eq!(whose(cx), Some(mira.clone()), "while one helper holds the conversation, the Thread is that one's");
    let told = ws.read_with(cx, |ws, cx| ws.standing_of(TAB, cx)).expect("and its agent is told what that helper is");
    assert!(told.note.contains("Mira") && told.note.contains("ten lines"), "in that helper's name, with what it decided: {}", told.note);

    // Opening a Thread now refuses a second live claim. Recreate an older cross-provider record directly.
    let who = crate::assistants::binding::Identity { host: String::new(), agent: "codex".into(), account: String::new() };
    let cleared = store.read().get(&kit).unwrap().check_use("", &root).unwrap();
    assert!(crate::assistants::opening::remember(&store, &kit, &cleared, &who, "conv-twice").is_err());
    store.change(|snapshot, now| {
        let binding = snapshot.bind(&kit, crate::assistants::agent::Part::Talks, &cleared.project, &who, now)?;
        snapshot.attach_conversation(&kit, &binding, "conv-twice")
    }).unwrap();
    changed(cx, &ws);
    assert_eq!(whose(cx), None, "where a second holds it too, nobody chose between them: it is the Thread of neither");
    assert!(ws.read_with(cx, |ws, cx| ws.standing_of(TAB, cx)).is_none(), "and the agent is told nothing in the name of either, nor what either decided");
}
