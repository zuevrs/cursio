//! Restart the agent of the displayed conversation only on explicit confirmation.
//! A live adapter keeps its original launch flags. Only an ended pane can
//! accept a narrower launch line through the normal assistant resume path.
use super::*;
use super::restart_gate::{Approval, Review, Route, route};
use crate::chat_ui::assistant_command::Target;
use crate::workspace::carry_on::{RestartBlock, assistant_restart_command};

impl RestartBlock {
    fn message(self) -> &'static str {
        match self {
            Self::Changed => tr!("Reopen settings in the Thread you want to restart."),
            Self::Owner => tr!("Reopen this Thread from its assistant and check Project access."),
            Self::Draft => tr!("Reopen this Thread from the assistant to verify its draft and Project."),
            Self::Question => tr!("Answer the pending request in this Thread before restarting."),
            Self::LaunchDenied => tr!("Tools are disabled at launch. Review Tools in this Thread."),
            Self::Model => tr!("Check that the Thread uses the model selected in the assistant’s settings."),
            Self::Resume(reason) => reason,
            Self::Busy => tr!("Finish pending requests and wait for the Thread queue to clear."),
            Self::Login => tr!("Finish signing in to the agent and try again."),
            Self::Loading => tr!("Wait for the agent to finish opening this Thread."),
            Self::Duplicate => tr!("Check for another open copy of this Thread in all windows."),
            Self::History => tr!("Check the saved session’s Project and archive status in Sessions."),
            Self::Access => tr!("Check that the assistant can still use this folder on this Computer."),
            Self::Enable => tr!("Enable the agent in Settings before restarting this Thread."),
            Self::Install => tr!("Install the selected agent on this Computer before restarting."),
            Self::SignIn => tr!("Sign in to the selected agent before restarting this Thread."),
            Self::Repair => tr!("Repair the agent or its adapter in Settings, then try again."),
            Self::Agent => tr!("Check that the assistant’s agent is installed and enabled in Settings."),
            Self::Missing => tr!("The original launch could not be verified. Reopen this Thread from the assistant."),
            Self::Adapter => tr!("The adapter could not be matched. Check the original agent command in Settings."),
            Self::Tools => tr!("Check the assistant’s tool restrictions before retrying."),
            Self::Policy => tr!("Tool permissions could not be read. Reopen the assistant’s settings."),
            Self::NoTools => tr!("This Thread started without tools. Check permissions before starting a new Thread."),
            Self::Ceiling => tr!("Tool access changed. Check Project and assistant permissions before reopening this Thread."),
        }
    }
}

impl Workspace {
    fn restart_review(&self, pane: PaneId, target: &Target, session: &str, cx: &gpui_kit::App) -> Result<Review, RestartBlock> {
        use RestartBlock::*;
        if self.tabs.get(self.active).ok_or(Changed)?.focused != pane || self.machine.is_some() || !crate::sessions::valid_session_id(session) {
            return Err(Changed);
        }
        let held = self.panes.get(&pane).ok_or(Changed)?;
        let terminal = held.terminal.read(cx);
        let chat = held.chat.as_ref().ok_or(Changed)?.read(cx);
        let log = terminal.chat().ok_or(Changed)?;
        let shown = self.space_tie(pane, cx).ok_or(Owner)?;
        if shown.assistant.as_str() != target.assistant || shown.project.as_str() != target.project
            || shown.binding.as_ref().map(|id| id.as_str()) != target.binding.as_deref() || target.binding.is_none()
        {
            return Err(Owner);
        }
        let expected = format!("{}:{}", target.assistant, target.project);
        if terminal.draft_scope() != Some(expected.as_str()) {
            return Err(Draft);
        }
        let people = self.assistants.store.read();
        let person = people.get(&shown.assistant).ok_or(Owner)?;
        if !crate::workspace::assistant_toolbox::worker::model_matches(terminal, person.talks.model.as_deref()) {
            return Err(Model);
        }
        let owner = crate::workspace::assistant_toolbox::bound_owner(&self.assistants.store, terminal,
            Some((&target.assistant, &target.project, target.binding.as_deref()))).ok_or(Owner)?;
        if !held.shows_chat() || !chat.assistant_settings_visible(&owner) || terminal.session() != Some(session)
            || terminal.assistant_worker.is_some()
            || log.session.as_deref() != Some(session) || log.agentless
        {
            return Err(Changed);
        }
        if log.login || log.agent_signing.is_some() {
            return Err(Login);
        }
        if log.waking {
            return Err(Loading);
        }
        if log.asked().is_some() {
            return Err(Question);
        }
        if !terminal.pending_words.is_empty() || !chat.held_words().is_empty()
            || log.early_words.is_some() || log.queue_total != 0 || log.working.is_some()
        {
            return Err(Busy);
        }
        let ended = terminal.lost || log.over;
        // A preview or a launch hint does not prove a load. An adapter
        // returning no rows still reports a successful session/resume.
        if !ended && (!log.ready || terminal.resumed_from().is_some() && !terminal.confirmed_return(session)) {
            return Err(Loading);
        }
        if ended && let Some(reason) = terminal.resume_refusal() {
            return Err(Resume(reason));
        }
        // Permission and duplicate checks use the same return plan as Resume
        // Thread. Inspect the result without running any part of the command.
        let policy = crate::workspace::assistant_toolbox::access::blocked(&owner).map_err(|_| Policy)?;
        let (scope, launch) = self.assistant_return_scope(pane, session, !ended, target, &policy, cx)?;
        let command = assistant_restart_command(terminal, session, !ended).ok_or(Missing)?;
        let saved = crate::agents::saved_tools_scope(command).unwrap_or("none");
        let route = route(ended, ended || log.ready, saved, &scope).ok_or_else(|| {
            if policy.blocks_launch_tools() { LaunchDenied }
            else if !crate::acp::scope_gives_tools(saved) { NoTools }
            else { Ceiling }
        })?;
        Ok(Review { launch, route, revision: people.revision(), scope, policy })
    }

    pub(super) fn review_restart(&mut self, pane: PaneId, target: Target, session: String,
        window: &mut Window, cx: &mut Context<Self>) {
        let review = match self.restart_review(pane, &target, &session, cx) {
            Ok(review) => review,
            Err(reason) => return self.space_says(reason.message().to_owned(), cx),
        };
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        // The return plan has already normalized the saved scope. A read
        // restriction on this parent is independent of the worker's access.
        let no_tools = review.scope == "none";
        let read_only = review.scope.split(',').any(|group| group == crate::config::ChatTools::Read.word());
        let approval = std::rc::Rc::new(Approval::new(review));
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let cancel = here.clone();
            let approval = approval.clone();
            let dismiss = approval.clone();
            let target = target.clone();
            let session = session.clone();
            let menu = if no_tools {
                menu.item(controls::menu_item(move |_, _| {
                    controls::menu_line(tr!("This Thread will resume without tools"), Default::default(), false, theme)
                }).disabled(true))
            } else if read_only {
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
                    let current = match this.restart_review(pane, &target, &session, cx) {
                        Ok(review) => review,
                        Err(reason) => {
                            let _ = approval.confirm(None);
                            return this.space_says(reason.message().to_owned(), cx);
                        }
                    };
                    let Some(route) = approval.confirm(Some(current)) else {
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
