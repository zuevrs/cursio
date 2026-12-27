//! Restart the agent of the displayed conversation only on explicit confirmation.
//! A live adapter keeps its original launch flags. Only an ended pane can
//! accept a narrower launch line through the normal assistant resume path.
use super::*;
use super::restart_gate::{Approval, Review, Route, route};
use crate::chat_ui::assistant_command::Target;

impl Workspace {
    fn restart_review(&self, pane: PaneId, target: &Target, session: &str, cx: &gpui_kit::App) -> Option<Review> {
        if self.tabs.get(self.active)?.focused != pane || self.machine.is_some() || !crate::sessions::valid_session_id(session) {
            return None;
        }
        let held = self.panes.get(&pane)?;
        let terminal = held.terminal.read(cx);
        let chat = held.chat.as_ref()?.read(cx);
        let log = terminal.chat()?;
        let shown = self.space_tie(pane, cx)?;
        if shown.assistant.as_str() != target.assistant || shown.project.as_str() != target.project
            || shown.binding.as_ref().map(|id| id.as_str()) != target.binding.as_deref() || target.binding.is_none()
        {
            return None;
        }
        let owner = crate::workspace::assistant_toolbox::bound_owner(terminal,
            Some((&target.assistant, &target.project, target.binding.as_deref())))?;
        if !held.shows_chat() || !chat.assistant_settings_visible(&owner) || terminal.session() != Some(session)
            || terminal.assistant_worker.is_some() || !terminal.pending_words.is_empty() || !chat.held_words().is_empty()
            || log.session.as_deref() != Some(session) || log.agentless || log.waking || log.login || log.agent_signing.is_some()
            || log.asked().is_some() || log.early_words.is_some() || log.queue_total != 0 || log.working.is_some()
        {
            return None;
        }
        let ended = terminal.lost || log.over;
        // A preview or a launch hint does not prove a load. An adapter
        // returning no rows still reports a successful session/resume.
        if !ended && terminal.resumed_from().is_some() && !terminal.confirmed_return(session) {
            return None;
        }
        if ended && terminal.resume_refusal().is_some() {
            return None;
        }
        // Permission and duplicate checks use the same return plan as Resume
        // Thread. Inspect the result without running any part of the command.
        let scope = self.assistant_return_scope(pane, session, !ended, cx)?;
        let saved = crate::agents::saved_tools_scope(terminal.chat_command()?).unwrap_or("none");
        let route = route(ended, ended || log.ready, saved, &scope)?;
        let policy = crate::workspace::assistant_toolbox::access::blocked(&owner).ok()?;
        Some(Review { route, revision: self.assistants.store.read().revision(), scope, policy })
    }

    pub(super) fn review_restart(&mut self, pane: PaneId, target: Target, session: String,
        window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = self.restart_review(pane, &target, &session, cx) else {
            let words = if self.panes.get(&pane).is_some_and(|held| held.terminal.read(cx).chat_command()
                .is_some_and(|line| !crate::agents::chat_line_has_tools(line))) {
                tr!("This Thread started without tools. Check permissions before starting a new Thread.")
            } else {
                tr!("Check Thread activity, Project access and tool permissions before retrying.")
            };
            return self.space_says(words.to_owned(), cx);
        };
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        // The return plan has already normalized the saved scope. A read
        // restriction on this parent is independent of the worker's access.
        let read_only = review.scope.split(',').any(|group| group == crate::config::ChatTools::Read.word());
        let approval = std::rc::Rc::new(Approval::new(review));
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let cancel = here.clone();
            let approval = approval.clone();
            let dismiss = approval.clone();
            let target = target.clone();
            let session = session.clone();
            let menu = if read_only {
                menu.item(controls::menu_item(move |_, _| {
                    controls::menu_line(tr!("Read-only Threads cannot delegate"), Default::default(), false, theme)
                }).disabled(true))
            } else {
                menu
            };
            let menu = menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Cancel"), Default::default(), true, theme), || "assistant-restart-cancel".to_owned())
            }).on_click(move |_, window, cx| {
                let _ = dismiss.confirm(None);
                cancel.update(cx, |this, cx| this.close_tab_menu(window, cx)).ok();
            }));
            let here = here.clone();
            menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Restart agent in this Thread"), Default::default(), true, theme),
                    || "assistant-restart-confirm".to_owned())
            }).on_click(move |_, window, cx| {
                here.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    let Some(route) = approval.confirm(this.restart_review(pane, &target, &session, cx)) else {
                        return this.space_says(tr!("Thread changed. Review it again.").to_owned(), cx);
                    };
                    match route {
                        Route::Resume => {
                            this.resume_assistant_here(pane, Some(&session), window, cx);
                        }
                        Route::Reload => {
                            this.space_leave(pane, cx);
                            this.focus_pane(pane, window, cx);
                            if let Some(chat) = this.panes.get(&pane).and_then(|held| held.chat.clone()) {
                                chat.update(cx, |chat, cx| chat.restart_agent(cx));
                            }
                        }
                    }
                }).ok();
            }))
        });
        self.show_tab_menu("assistant-restart", None, at, popup, window, cx);
    }
}
