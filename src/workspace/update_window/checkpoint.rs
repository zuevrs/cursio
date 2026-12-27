//! Both installers can still roll back here. A quit callback is too late to refuse the handoff.
use super::*;

impl Workspace {
    pub(super) fn save_for_update(&mut self, end_panes: bool, cx: &mut Context<Self>) -> Result<(), String> {
        let why = |error: std::io::Error| match error.kind() {
            std::io::ErrorKind::NotConnected => tr!("Wait for the Thread to reconnect so Cursio can save your messages before restarting").to_string(),
            std::io::ErrorKind::FileTooLarge => tr!("A draft is too large to restore. Keep a copy and shorten it before restarting").to_string(),
            _ => tr_f!("Cursio could not save your work before restarting: {why}", why = crate::io_words::why(&error)),
        };
        if let Some(state) = crate::scrollsave::draft_state_dir() {
            let mut fields = Vec::new();
            self.save_update_fields(&state, &mut fields, cx).map_err(why)?;
            for window in self.agent_window_workspaces() {
                window.update(cx, |ws, cx| ws.save_update_fields(&state, &mut fields, cx)).map_err(why)?;
            }
            crate::restart_drafts::checkpoint(
                &fields,
                |keys, draft| storage::field(&state, keys, draft),
                |key, draft| {
                    if draft.is_empty() {
                        return crate::scrollsave::draft_path(&state, key).try_exists().map(|exists| !exists);
                    }
                    Ok(crate::scrollsave::read_chat_draft_in(&state, &[key.to_owned()]).as_ref() == Some(draft))
                },
            ).map_err(why)?;
        }
        // An incompatible server deliberately gives up the layout after confirmation.
        if !end_panes && self.persist && (!self.tabs.is_empty() || self.has_moved_agents()) {
            State::wait_for_saves();
            // The cache also describes writes handed to the background writer. Require a fresh acknowledgement.
            self.last_saved.clear();
            let (state, text) = self.layout_to_save(cx).ok_or_else(|| why(std::io::ErrorKind::InvalidData.into()))?;
            state.save_for(self.machine.as_deref()).map_err(why)?;
            self.last_saved = text;
        }
        Ok(())
    }

    fn save_update_fields(
        &self,
        state: &Path,
        fields: &mut Vec<(Vec<String>, crate::scrollsave::ChatDraft)>,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| {
                    if let Some(field) = chat.restart_field(cx) {
                        fields.push(field);
                    }
                    chat.save_sends_checked(cx)
                })?;
            }
            if let Some(bar) = &pane.view.read(cx).prompt_bar {
                bar.read(cx).save_for_update(state, cx)?;
            }
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use crate::workspace::agent_window_move_tests::{a_session, give_a_thread, move_it, seat_of, three_tabs};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn restart_checks_the_detached_field_before_the_panes_can_end(cx: &mut TestAppContext) {
        let dir = crate::testkit::scrollsave::use_test_draft_dir("restart-moved");
        let (_guard, handle, first) = three_tabs(cx);
        give_a_thread(cx, handle, &first, 17, a_session("separate-session"));
        assert!(move_it(cx, handle, &first, 2));
        let (second, moved) = seat_of(cx, &first, 2);
        let mut owners = Vec::new();
        for (window, ws, pane, words) in [(handle, &first, 17, "local edit"), (second, &moved, 2, "detached edit")] {
            let chat = cx.update(|cx| ws.read(cx).panes[&pane].chat.clone().unwrap());
            window.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.typed_apart(words, window, cx))).unwrap();
            owners.push((cx.update(|cx| chat.read(cx).draft_keys_all(cx)), words));
        }
        let blocked = crate::scrollsave::draft_path(dir.path(), &owners[1].0[0]);
        std::fs::create_dir_all(&blocked).unwrap();
        assert!(first.update(cx, |ws, cx| ws.save_for_update(true, cx)).is_err());
        std::fs::remove_dir(blocked).unwrap();
        first.update(cx, |ws, cx| ws.save_for_update(true, cx)).unwrap();
        for (keys, words) in owners {
            assert_eq!(crate::scrollsave::read_chat_draft_in(dir.path(), &keys).unwrap().text, words);
        }
    }
}
