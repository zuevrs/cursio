use super::*;
use crate::assistant_memory::{scope::Anchor, store::Memory};
use crate::assistants::record::Draft;
use crate::chat_ui::Handing;
use crate::testkit::assistants::{of_project, seat};
use crate::workspace::assistants_tests::{changed, found_agents, project_folder, scene, with};
use crate::workspace::profile_tab::NoProgramsOnPath;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn edits_reopen_each_single_review_without_consuming_the_other_recipient(cx: &mut TestAppContext) {
    let _guard = NoProgramsOnPath::new();
    let pane = 91372;
    let ((window_guard, handle, ws, _clock), store) = scene(cx, "memory-cycles", &[(pane, "input")]);
    let root = project_folder("memory-cycles");
    found_agents(cx, &ws, &["claude"]);
    let memory = Memory::at(crate::assistant_memory::file::place_in(&root));
    cx.update(|cx| ws.update(cx, |ws, cx| {
        ws.assistants.notes.memory = memory.clone();
        ws.panes[&pane].terminal.clone().update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
    }));
    let mut recipients = Vec::new();
    for name in ["Cedar", "Linden"] {
        let id = store.create(Draft { talks: seat("claude"), ..of_project(name, &root.to_string_lossy()) }).unwrap();
        let snapshot = store.read();
        let one = snapshot.get(&id).unwrap();
        let anchor = Anchor::check(&snapshot, &id, &one.allowed[0].project).unwrap();
        let key = memory.change(|book, now| book.save(&anchor, &format!("{name} ledger"), None, now)).unwrap();
        recipients.push((name, id, key));
    }
    changed(cx, &ws);
    for (name, id, key) in recipients.iter().chain(&recipients) {
        let snapshot = store.read();
        let one = snapshot.get(id).unwrap();
        let project = &one.allowed[0].project;
        let anchor = Anchor::check(&snapshot, id, project).unwrap();
        let of = Of {
            assistant: id.clone(), project: project.clone(), host: String::new(), agent: one.talks.agent.clone(),
            account: String::new(), binding: None,
        };
        let before = memory.read();
        let review = of.review(&snapshot, &before).unwrap();
        assert_eq!(review.words.items.len(), 1);
        assert_eq!(&review.words.items[0].decision, key);
        assert!(!review.sources.is_empty());
        assert!(of.review(&snapshot, &memory.read()).as_ref() == Some(&review));
        let typed = format!("@{name}");
        let request = Handing {
            assistant: id.as_str().to_string(), words: "Inspect".into(), selection: String::new(),
            files: Vec::new(), repeats: Vec::new(), draft: format!("{typed} Inspect"), typed, at: 0,
        };
        with(cx, handle, &ws, |ws, window, cx| {
            ws.show_handover(pane, request, window, cx);
            assert!(ws.assistants.handing.is_some());
            let revision = before.get(key).unwrap().revision;
            memory.change(|book, now| book.edit(&anchor, key, revision, &format!("{name} revision {revision}"), now)).unwrap();
            let after = memory.read();
            assert!(of.review(&snapshot, &after).is_some_and(|current| current != review));
            ws.confirm_handover(window, cx);
            assert!(ws.assistants.handing.as_ref().is_some_and(|card| card.changed));
            ws.leave_handover_card(window, cx);
            assert_eq!(memory.read().revision(), after.revision());
        });
    }
    drop(window_guard);
}
