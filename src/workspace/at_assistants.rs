//! Validate the source again when a review is reopened for a subset of recipients.
use super::*;

impl Workspace {
    pub(super) fn mention_folder(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<std::path::PathBuf> {
        self.panes.get(&pane)?.terminal.read(cx).cwd.clone()
    }

    pub(super) fn pending_handover(&self, pane: PaneId, handing: &crate::chat_ui::Handing, removed: &[std::ops::Range<usize>], cx: &gpui_kit::App) -> bool {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.as_ref()) else { return false };
        let view = chat.read(cx);
        crate::assistants::mentions::review::pending(
            &handing.draft, &view.draft(cx), removed, handing.at..handing.at.saturating_add(handing.typed.len()),
        ) && view.attached() == handing.files && view.bar_words().unwrap_or_default() == handing.selection
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use super::super::assistants_tests::{changed, found_agents, pane_says, project_folder, scene, with};
    use super::super::profile_tab::NoProgramsOnPath;
    use crate::assistants::record::Draft;
    use crate::testkit::assistants::{of_project, personal, seat};
    use crate::wire::AgentState;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn native_offer_keeps_the_chosen_id_and_the_source_draft_across_cancel_and_refusal(cx: &mut TestAppContext) {
        const SOURCE: PaneId = 98723;
        let _no_path = NoProgramsOnPath::new();
        let ((_guard, handle, ws, _clock), store) = scene(cx, "mention-route", &[(SOURCE, "one")]);
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("mention-route");
        let project = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).unwrap();
        let own = store.create(Draft { talks: seat("claude"), ..personal("Mira") }).unwrap();
        store.allow_folder(&own, 1, &root).unwrap();
        pane_says(cx, &ws, SOURCE, "mention-source", AgentState::Done);
        let terminal = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| {
            terminal.status.as_mut().unwrap().agent = Some("claude".into());
            terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello {
                who: "claude".into(), cwd: root.to_string_lossy().into_owned(), ready: true,
                session: Some("mention-source".into()),
            }], cx);
        }));
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
        cx.run_until_parked();
        let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone().unwrap());
        let edit = |cx: &mut TestAppContext, text: &str| {
            cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| view.type_text(text, window, cx))).unwrap();
            cx.run_until_parked();
        };
        let choose = |cx: &mut TestAppContext, id: &str| {
            cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| view.choose_mention_for_test(id, window, cx))).unwrap();
            cx.run_until_parked();
        };
        let target = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| card.preview.cover.id.clone()));
        edit(cx, "draft @Mi");
        choose(cx, project.as_str());
        assert_eq!(target(cx).as_ref(), Some(&project));
        with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mi");
        edit(cx, "r");
        choose(cx, own.as_str());
        assert_eq!(target(cx).as_ref(), Some(&own));
        let other = project_folder("mention-route-other");
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(other)));
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mir");
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root)));
        edit(cx, "a");
        store.archive(&project, store.read().get(&project).unwrap().revision).unwrap();
        changed(cx, &ws);
        choose(cx, project.as_str());
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mira");
        choose(cx, own.as_str());
        assert_eq!(target(cx), Some(own));
        with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
    }
}
