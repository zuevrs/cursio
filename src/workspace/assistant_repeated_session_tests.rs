use super::*;
use super::super::assistants_tests::{claude_thread, project_folder, scene, tie, with};
use crate::testkit::assistants::of_project;
use gpui_kit::TestAppContext;

impl Workspace {
    pub(in crate::workspace) fn wait_for_test_assistant(&mut self, pane: PaneId, id: AssistantId, folder: &std::path::Path) {
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(&id).expect("the assistant was created");
        let cleared = one.check_use("", folder).expect("allowed");
        let who = Identity { host: String::new(), agent: one.seat_for(Part::Talks).agent.clone(), account: String::new() };
        self.assistants.pending.push(Pending { resume: None, parent: None, pane, id, cleared, who, retry: None });
    }
}

#[gpui_kit::test]
fn a_repeated_session_cannot_lend_another_assistants_memory_or_end_its_conversation(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "repeated-session", &[(9001, "Bo"), (9002, "Ada")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("repeated-session");
    let ada = store.create(of_project("Ada", &root.to_string_lossy())).expect("Ada");
    let bo = store.create(of_project("Bo", &root.to_string_lossy())).expect("Bo");
    let snapshot = store.read();
    let one = snapshot.get(&bo).expect("Bo");
    let who = Identity { host: String::new(), agent: one.seat_for(Part::Talks).agent.clone(), account: String::new() };
    tie(&store, &ada, &root, &who.agent, "sess-1");
    claude_thread(cx, &ws, 9002, &root, "sess-1", AgentState::Working);
    with(cx, handle, &ws, |ws, _, _| {
        ws.wait_for_test_assistant(9001, bo.clone(), &root);
    });
    claude_thread(cx, &ws, 9001, &root, "sess-1", AgentState::Working);
    with(cx, handle, &ws, |ws, _, cx| {
        ws.assistant_thread_told(9001, cx);
        assert!(ws.tie_of_pane(9001, &store.read(), cx).is_none());
        assert_eq!(ws.own_holder_of_session(PaneId::MAX, "sess-1", cx).map(|holder| holder.pane), Some(9002));
        ws.assistant_thread_left(9001, cx);
        assert_eq!(ws.assistant_of_pane(9002, &store.read(), cx), Some(ada.clone()));
    });
    claude_thread(cx, &ws, 9001, &root, "sess-2", AgentState::Working);
    with(cx, handle, &ws, |ws, _, cx| {
        ws.assistant_thread_told(9001, cx);
        assert_eq!(ws.assistant_of_pane(9001, &store.read(), cx), Some(bo));
        assert_eq!(ws.assistant_of_pane(9002, &store.read(), cx), Some(ada));
        assert!(!ws.assistant_waits_for_tie(9001));
    });
}
