//! Validate the source again when a review is reopened for a subset of recipients.
use super::*;

/// Keep the approval tied to its source while a destination Thread starts.
pub(super) struct HandoverReview {
    pub(super) folder: Option<std::path::PathBuf>,
    pub(super) preview: crate::assistants::handover::Preview,
    pub(super) check_source: bool,
    pub(super) memory: Option<(String, super::assistant_told::Reviewed)>,
}

impl Workspace {
    pub(super) fn mention_folder(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<std::path::PathBuf> {
        self.panes.get(&pane)?.terminal.read(cx).cwd.clone()
    }

    pub(super) fn still_approved(&self, source: PaneId, review: &HandoverReview, handing: &crate::chat_ui::Handing,
        removed: &[std::ops::Range<usize>], cx: &gpui_kit::App) -> bool {
        use crate::assistants::handover;
        let preview = &review.preview;
        let id = &preview.cover.id;
        self.mention_folder(source, cx) == review.folder
            && (!review.check_source || self.pending_handover(source, handing, removed, cx))
            && self.handover_now(source, id, cx, |snapshot, folder, facts| {
                handover::confirm(snapshot, preview, "", folder, facts)
            }).is_ok()
    }

    pub(super) fn pending_handover(&self, pane: PaneId, handing: &crate::chat_ui::Handing, removed: &[std::ops::Range<usize>], cx: &gpui_kit::App) -> bool {
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.as_ref()) else { return false };
        let view = chat.read(cx);
        view.handover_source_ready() && crate::assistants::mentions::review::pending(
            &handing.draft, &view.draft(cx), removed, handing.at, &handing.typed,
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
    use gpui_kit::{TestAppContext, test::TestWindowExt};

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
            terminal.cwd = Some(root.clone());
            terminal.status.as_mut().unwrap().agent = Some("claude".into());
            terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello {
                who: "claude".into(), cwd: root.to_string_lossy().into_owned(), ready: true,
                session: Some("mention-source".into()),
            }], cx);
        }));
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.select_tab_at(0, window, cx);
            ws.focus_pane(SOURCE, window, cx);
        });
        cx.run_until_parked();
        let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone().unwrap());
        let frame = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
            cx.run_until_parked();
        };
        let edit = |cx: &mut TestAppContext, text: &str, expected: &str| {
            frame(cx);
            cx.simulate_input(handle, text);
            cx.run_until_parked();
            assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), expected);
            frame(cx);
        };
        let choose = |cx: &mut TestAppContext, id: &str| {
            cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| view.choose_mention_for_test(id, window, cx))).unwrap();
            cx.run_until_parked();
        };
        let target = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| card.preview.cover.id.clone()));
        edit(cx, "draft ", "draft ");
        edit(cx, "@Mi", "draft @Mi");
        choose(cx, project.as_str());
        assert_eq!(target(cx).as_ref(), Some(&project));
        with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mi");
        edit(cx, "r", "draft @Mir");
        choose(cx, own.as_str());
        assert_eq!(target(cx).as_ref(), Some(&own));
        let other = project_folder("mention-route-other");
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(other)));
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mir");
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root)));
        edit(cx, "a", "draft @Mira");
        let stale = chat.read_with(cx, |view, _| view.mention_for_test(project.as_str()));
        store.archive(&project, store.read().get(&project).unwrap().revision).unwrap();
        changed(cx, &ws);
        cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| {
            view.press_mention_for_test(stale, window, cx);
        })).unwrap();
        cx.run_until_parked();
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mira");
        choose(cx, own.as_str());
        assert_eq!(target(cx).as_ref(), Some(&own));
        with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mira");
        cx.update_window(handle, |_, window, cx| chat.update(cx, |view, cx| view.send_written(window, cx))).unwrap();
        cx.run_until_parked();
        assert_eq!(target(cx), Some(own));
        let before = ws.read_with(cx, |ws, _| ws.panes.len());
        // A late reference is not yet in attached(), even while the draft text is unchanged.
        with(cx, handle, &ws, |ws, window, cx| {
            chat.update(cx, |chat, _| chat.start_reference_for_test("pending.md".into()));
            ws.confirm_handover(window, cx);
        });
        assert_eq!(target(cx), None);
        assert_eq!(chat.read_with(cx, |view, cx| view.draft(cx)), "draft @Mira");
        assert_eq!(ws.read_with(cx, |ws, _| ws.panes.len()), before);
    }
}
