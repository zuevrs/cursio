use super::super::assistants_tests::{changed, found_agents, project_folder, scene, with};
use super::super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistant_memory::{scope::Anchor, store::Memory};
use crate::assistants::record::Draft;
use crate::testkit::assistants::{of_project, seat};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn handover_memory_is_private_to_the_recipient_and_dismissal_records_nothing(cx: &mut TestAppContext) {
    let _guard = NoProgramsOnPath::new();
    let ((window_guard, handle, ws, _clock), store) = scene(cx, "review-memory", &[(98761, "source")]);
    let root = project_folder("review-memory");
    found_agents(cx, &ws, &["claude"]);
    let memory = Memory::at(crate::assistant_memory::file::place_in(&root));
    cx.update(|cx| ws.update(cx, |ws, cx| {
        ws.assistants.notes.memory = memory.clone();
        ws.panes[&98761].terminal.clone().update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
    }));
    let mut ids = Vec::new();
    for name in ["Mira", "Kit"] {
        let id = store.create(Draft {
            talks: seat("claude"),
            ..of_project(name, &root.to_string_lossy())
        }).unwrap();
        use crate::assistants::sheet::{Fields, Form, save};
        let original = store.read().get(&id).unwrap().clone();
        let mut fields = Fields::of(&original);
        fields.conversation_rules = format!("Keep {name} safe");
        save(&store, &Form::Edit { id: id.clone(), seen: original.revision }, &fields, "").unwrap();
        let snapshot = store.read();
        let project = &snapshot.get(&id).unwrap().allowed[0].project;
        let anchor = Anchor::check(&snapshot, &id, project).unwrap();
        memory.change(|book, now| book.save(&anchor, &format!("Decision for {name}"), None, now)).unwrap();
        ids.push(id);
    }
    changed(cx, &ws);
    let before = (store.read().revision(), memory.read().revision());
    let request = Handing {
        assistant: ids[0].as_str().to_string(),
        words: "Check".into(),
        selection: String::new(),
        files: Vec::new(),
        repeats: Vec::new(),
        typed: "@Mira".into(),
        at: 0,
        draft: "@Mira Check".into(),
    };
    with(cx, handle, &ws, |ws, window, cx| {
        ws.show_handover(98761, request, window, cx);
        let card = ws.assistants.handing.as_ref().unwrap();
        let (rules, words) = card.memory[0].as_ref().unwrap();
        assert!(rules.contains("Mira"));
        assert!(words.contains("Decision for Mira"));
        assert!(!words.contains("Kit"));
        assert_eq!(card.preview.parcel.message(), "Check");
        ws.leave_handover_card(window, cx);
        assert!(ws.assistants.handing.is_none());
    });
    assert_eq!(before, (store.read().revision(), memory.read().revision()));
    drop(window_guard);
}
