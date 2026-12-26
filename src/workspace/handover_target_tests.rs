use super::*;
use super::super::assistants_tests::{changed, found_agents, pane_says, project_folder, scene, tie, with};
use super::super::profile_tab::NoProgramsOnPath;
use crate::assistants::record::Draft;
use crate::chat::Event;
use crate::testkit::assistants::{of_project, seat};
use crate::wire::AgentState;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn foreground_review_requires_the_original_conversation(cx: &mut TestAppContext) {
    let _guard = NoProgramsOnPath::new();
    let ((window_guard, handle, ws, _clock), store) = scene(cx, "recipient-focus", &[(98531, "source"), (98532, "target")]);
    let root = project_folder("recipient-focus");
    found_agents(cx, &ws, &["claude"]);
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Lumen", &root.to_string_lossy()) }).unwrap();
    tie(&store, &id, &root, "claude", "review-session");
    for (pane, session) in [(98531, None), (98532, Some("review-session".to_string()))] {
        let hello = Event::Hello {
            who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session,
        };
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(root.clone());
            terminal.hears(&[Event::Reset, hello], cx);
        }));
    }
    pane_says(cx, &ws, 98532, "review-session", AgentState::Done);
    changed(cx, &ws);
    crate::testkit::steps::settle(cx, handle);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.select_tab_at(0, window, cx);
        let snapshot = store.read();
        let preview = ws.handover_now(98531, &id, cx, |snapshot, folder, facts| {
            handover::show(snapshot, &id, "", folder, Parcel {
                words: "Check the index".into(), selection: String::new(), files: Vec::new(),
            }, facts)
        }).unwrap();
        let approved = ws.handover_memory(&preview, cx).unwrap();
        ws.select_tab_at(1, window, cx);
        let mut target = ws.tie_of_pane(98532, &snapshot, cx).unwrap();
        assert!(ws.reviewed_memory(&preview, &snapshot, &target).as_ref() == Some(&approved));
        target.binding = None;
        assert!(ws.reviewed_memory(&preview, &snapshot, &target).as_ref() != Some(&approved));
    });
    drop(window_guard);
}
