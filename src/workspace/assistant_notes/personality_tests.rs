//! Exercise the Memory entry point with a real, temporary assistant and decision file.
use super::*;
use crate::testkit::assistants::of_project;
use crate::workspace::assistants_tests::{changed, claude_thread, found_agents, project_folder, scene, with};
use crate::workspace::popover_kit::click;
use crate::workspace::profile_tab::NoProgramsOnPath;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn personality_returns_to_the_same_unsaved_decision_after_cancel_and_save(cx: &mut TestAppContext) {
    let _guard = NoProgramsOnPath::new();
    const FIRST: PaneId = 9789;
    const SECOND: PaneId = 9790;
    const OTHER: PaneId = 9791;
    let (opened, store) = scene(cx, "persona-memory", &[(FIRST, "one"), (SECOND, "two"), (OTHER, "three")]);
    let (_window, handle, ws, _clock) = opened;
    let root = project_folder("persona-memory");
    let id = store.create(of_project("Mira", &root.to_string_lossy())).unwrap();
    let other = store.create(of_project("Jay", &root.to_string_lossy())).unwrap();
    found_agents(cx, &ws, &["claude"]);
    let identity = crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: String::new() };
    let mut first_chat = None;
    for (pane, owner, session) in [(FIRST, &id, "profile-one"), (SECOND, &id, "profile-two"), (OTHER, &other, "profile-other")] {
        let cleared = store.read().get(owner).unwrap().check_use("", &root).unwrap();
        let parent = if pane == SECOND { first_chat.as_ref() } else { None };
        let binding = crate::assistants::opening::save_session(&store, owner, &cleared, &identity, session, parent).unwrap();
        if pane == FIRST {
            first_chat = Some(binding);
        }
        claude_thread(cx, &ws, pane, &root, session, crate::wire::AgentState::Done);
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone())));
    }
    changed(cx, &ws);
    let note = |cx: &mut TestAppContext, pane| ws.read_with(cx, |ws, cx| ws.standing_of(pane, cx).unwrap().note);
    let previous = note(cx, FIRST);
    let second_before = note(cx, SECOND);
    let separate = note(cx, OTHER);
    let before = store.read();
    let dir = crate::testkit::scratch::fresh("persona-decisions");
    let memory = Memory::at(crate::assistant_memory::file::place_in(&dir)).with_clock(|| 1_000);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.notes.memory = memory.clone();
        ws.open_assistant_notes(id.clone(), View::Decisions, window, cx);
        let draft = ws.assistants.notes.card.as_ref().unwrap().draft.clone();
        draft.update(cx, |field, cx| field.type_text("ProjectDraft", window, cx));
    });
    cx.run_until_parked();
    for finish in ["persona-cancel", "persona-save"] {
        click(cx, handle, "assistant-notes", "assistant-notes-personality");
        cx.run_until_parked();
        click(cx, handle, "persona-", "persona-rules");
        with(cx, handle, &ws, |ws, window, cx| ws.persona_type("ProfileOnly", window, cx));
        cx.run_until_parked();
        click(cx, handle, "persona-", "persona-review");
        cx.run_until_parked();
        assert_eq!(store.read().get(&id), before.get(&id));
        assert_eq!(note(cx, FIRST), previous);
        assert_eq!(note(cx, SECOND), second_before);
        assert_eq!(note(cx, OTHER), separate);
        click(cx, handle, "persona-", finish);
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| {
            assert!(ws.assistants.persona.is_none());
            let card = ws.assistants.notes.card.as_ref().unwrap();
            assert_eq!(card.id, id);
            assert_eq!(card.project(), Some(&ProjectId::of("", &root)));
            assert_eq!(card.draft.read(cx).text(), "ProjectDraft");
        });
        if finish == "persona-cancel" {
            assert_eq!(store.read().get(&id), before.get(&id));
            assert_eq!(note(cx, FIRST), previous);
            assert_eq!(note(cx, SECOND), second_before);
        }
        assert!(memory.read().all().is_empty());
    }
    assert_eq!(store.read().get(&other), before.get(&other));
    assert_eq!(store.read().get(&id).unwrap().conversation_rules, "ProfileOnly");
    for pane in [FIRST, SECOND] {
        let words = note(cx, pane);
        assert!(words.contains("ProfileOnly"));
        assert!(!words.contains("ProjectDraft"));
    }
    click(cx, handle, "assistant-notes", "assistant-notes-save");
    cx.run_until_parked();
    for pane in [FIRST, SECOND] {
        let words = note(cx, pane);
        assert!(words.contains("ProfileOnly") && words.contains("ProjectDraft"));
    }
    assert_eq!(note(cx, OTHER), separate);
    let book = memory.read();
    assert_eq!(book.all().len(), 1);
    assert_eq!(book.all()[0].text, "ProjectDraft");
}
