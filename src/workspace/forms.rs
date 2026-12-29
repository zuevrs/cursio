use super::*;
use crate::sessions;
use crate::switch_timeline::{Stage, Way};

#[path = "resume_draft.rs"]
mod resume_draft;

pub(super) use resume_draft::ResumeDraft;

impl Workspace {
    fn resume_origin(&self, id: PaneId, cx: &gpui_kit::App) -> Option<resume_draft::Origin> {
        // A remote shell or an unverified assistant claim cannot establish the account.
        if self.machine.is_some() || self.assistant_waits_for_tie(id) {
            return None;
        }
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let owner = self.draft_scope_of(id, cx);
        if terminal.draft_scope() != owner.as_deref()
            || (owner.is_none() && terminal.session().is_some_and(|s| !self.plain_draft_session(s))) {
            return None;
        }
        Some(resume_draft::Origin {
            account: pane.chat.as_ref()?.read(cx).resume_draft_owner(cx)?,
            declared: terminal.chat()?.account_told().map(str::to_owned),
            agent: Self::assistant_provider(terminal)?.to_string(),
            folder: terminal.chat()?.folder()?,
            command: terminal.chat_command()?.to_string(),
            owner,
        })
    }

    fn resume_field(&self, id: PaneId, session: Option<&str>, target: Option<&str>, cx: &gpui_kit::App) -> Option<ResumeDraft> {
        let pane = self.panes.get(&id)?;
        if session.is_some() && pane.terminal.read(cx).session() != session {
            return None;
        }
        let field = pane.chat.as_ref()?.read(cx).field_for_resume(cx)?;
        Some(ResumeDraft::new(self.resume_origin(id, cx)?, target, field))
    }

    fn offer_resume_field(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // A ready log can still be reporting the launch folder. Consume the
        // one-shot field only after the replacement has proved its scope.
        if self.assistant_waits_for_tie(id) { return }
        let Some(pane) = self.panes.get_mut(&id) else { return };
        let Some(chat) = pane.chat.clone() else { return };
        if pane.resume_draft.is_none() || !pane.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.awaiting_declaration && log.session.as_deref().is_some_and(|id| !id.trim().is_empty())) {
            return;
        }
        let terminal = pane.terminal.clone();
        let Some(saved) = pane.resume_draft.take() else { return };
        if let Some(field) = saved.into_field(self.resume_origin(id, cx), terminal.read(cx).session()) {
            chat.update(cx, |chat, cx| chat.restore_resume_field(field, window, cx));
        }
    }

    /// The replacement may not have a view until the first adapter event.
    /// Keep a one-shot value on that pane only. A refusal leaves the old view intact.
    pub(super) fn begin_resume(
        &mut self,
        id: PaneId,
        session: Option<&str>,
        target: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
        begin: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) -> Option<PaneId>,
    ) -> Option<PaneId> {
        let attachment = self.assistant_resume_source(id, session, target, cx);
        let saved = self.resume_field(id, session, target, cx);
        // A failed launch may end before Hello. Only an untouched retry can
        // continue that handoff. Its eventual destination still has to match.
        let retry = self.panes.get_mut(&id).and_then(|pane| {
            if pane.resume_draft.is_some() && pane.chat.as_ref().is_none_or(|view| view.read(cx).can_restore_assistant_draft(cx)) {
                pane.resume_draft.take()
            } else {
                None
            }
        });
        let Some(new) = self.begin_again_keeping_held(id, window, cx, begin) else {
            if let Some(retry) = retry && let Some(pane) = self.panes.get_mut(&id) {
                pane.resume_draft = Some(retry);
            }
            return None;
        };
        self.assistant_resume_into(id, new, attachment, window, cx);
        let saved = saved.or(retry);
        if let Some(saved) = saved && let Some(pane) = self.panes.get_mut(&new) {
            pane.resume_draft = Some(saved);
            self.offer_resume_field(new, window, cx);
        }
        Some(new)
    }

    /// A program in the pane began to tell a conversation, or stopped: the conversation is shown, or the
    /// screen is back.
    pub(super) fn chat_changed(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.chat_changed_with(id, false, window, cx);
    }

    /// `chat_changed` for news that the program tells of its own accord (it began, it is up, it ended, it sleeps), which nobody asked for: the keyboard goes to the pane only where
    /// it is in a pane already or nowhere. A person who is typing in the palette or in the filter of a panel, or walking the Board, is not moved away by an agent that woke up.
    pub(super) fn chat_told(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let put_elsewhere = self.keyboard_put_elsewhere(window, cx);
        self.recover_assistant_draft(id, window, cx);
        self.chat_changed_with(id, put_elsewhere, window, cx);
    }

    /// `chat_changed`, where `keep_the_keyboard` says that the keyboard stays where it is, whatever the pane becomes.
    fn chat_changed_with(&mut self, id: PaneId, keep_the_keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (has, had) = match self.panes.get(&id) {
            Some(pane) => (pane.terminal.read(cx).chat().is_some(), pane.chat.is_some()),
            None => return,
        };
        let here = self.tabs.get(self.active).is_some_and(|tab| tab.focused == id);
        if has && !had {
            let theme = self.theme;
            let mono = SharedString::from(self.config.font.code_mono().to_string());
            let terminal = self.panes[&id].terminal.clone();
            // The agent may be signing in at the terminal of this pane already: a pane that another window gave up or took in is made a Thread here over a program that is in the middle of
            // it, and the screen that the person goes through it on stays the one that is shown, as it does for a Thread that was here when the sign-in began (the branch below).
            let signing_in = terminal.read(cx).signing_in();
            let local = self.machine.is_none();
            // Whose work the pane is, where it is an assistant's, is said before the Thread is made: the Thread reads its saved words as it is made, and the number of a pane is no name for one assistant's
            // words once the new server gives the numbers out again (`Terminal::draft_scope`).
            if let Some(scope) = self.draft_scope_of(id, cx) {
                terminal.update(cx, |terminal, _| terminal.set_draft_scope(Some(scope)));
            } else if local {
                let look = self.assistants_seen();
                let sessions = look.snapshot.all().iter().flat_map(|one| &one.bindings).filter_map(|tie| tie.conversation.clone()).collect();
                terminal.update(cx, |terminal, _| {
                    terminal.reserve_assistant_sessions(sessions);
                    if !crate::assistants::opening::readable(&look.snapshot) {
                        terminal.defer_assistant_scope();
                    }
                });
            }
            let chat = cx.new(|cx| ChatView::new(terminal, theme, mono, local, window, cx));
            // What `@terminal` in this chat reads: the terminal beside it (the window knows the panes; the chat does not).
            let workspace = cx.entity().downgrade();
            // The panes this chat started, for the roster over its field (the window knows who started whom; the chat does not).
            let family = workspace.clone();
            // What those panes did, for the strip over its field when its agent is a manager.
            let feed = workspace.clone();
            let holder = workspace.clone();
            // How long ago the session that this Thread loads was last written to, where the Sessions list knows (`chat_states::cold`).
            let quiet_for = workspace.clone();
            // Whether the head of the pane has a hand-off door for this chat's agent: the row over the field of the empty Thread shows the agent
            // as that door, or as plain words where there is none.
            let door = workspace.clone();
            // Whether a menu of this pane is open: the tip of the agent in that row stays away from the list that the name opened.
            let open = workspace.clone();
            // The agents this Thread can be switched to (`chat_ui::agent_list`): the row `Agent` of the model's menu and the door at the name of the
            // agent both open it, and the window is the one that knows who is ready.
            let agents = workspace.clone();
            // The same agents as the tiles of the new tab's page (`chat_ui::start_page`), in an order that stays when one is chosen.
            let start = workspace.clone();
            // The agent that a Thread stopped at a limit can go on with (`chat_states::continue_with`): the same list, read for one answer.
            let next = workspace.clone();
            // What the chain in the foot of the card says of the pull request of the branch of the folder this pane is in (the window asks GitHub and git for it).
            let branch = workspace.clone();
            // Where that folder stands now: the branch it is on and whether it is a linked worktree, for the chain and for the line that says the folder moved to another branch.
            let place = workspace.clone();
            // The base that was picked for that branch in the branch view, which the changes of the branch that go along with a message are read against.
            let base = workspace.clone();
            // The agents that can be asked to review a turn of this Thread (`chat_ui::reviewer`): the window knows who is ready.
            let reviewers = workspace.clone();
            // What git says of that folder for the line over the field that offers the next step (a commit, a push, a pull request).
            let git = workspace.clone();
            let halfway = workspace.clone();
            // Whether a switch of branch is running in that folder now: the chip that says the branch pulses while it does.
            let switching = workspace.clone();
            // How the words that send a person to the agent's own screen name the way: the button, or its key where the person hid the button.
            let screen_way = workspace.clone();
            // Whether another computer is open beside this Mac: what the row over the field of a Thread in a Small pane says of where it runs.
            let computers = workspace.clone();
            // Whether this pane has a zoom to offer: the card of a Thread that has no room says `Zoom pane` only then (`chat_ui::give_up`).
            let zoom = workspace.clone();
            // Whether a pane is in the window still: the name of the lead over a prompt that it sent opens the pane only while it is.
            let panes = workspace.clone();
            // Whether the work of this Thread can run in a worktree of its own, and which is chosen: the chip in the row over the field of the empty Thread.
            let isolation = workspace.clone();
            // Which hold a plugin that checks turns has on the end of this Thread's turn (`chat_ui::turn_hold`): the row under its last row says it.
            let held = workspace.clone();
            // What the limit line of this Thread may offer, `Resume at 18:40` (`chat_ui::resume_at`): the window knows the holds that would stop it going on alone.
            let resume = workspace.clone();
            // Whether a quiet Thread that holds a lot offers to compact (`offer_compact`, `chat_ui/compact_offer.rs`).
            let compact = workspace.clone();
            // What only the window knows of the session of this Thread for `Fork from here` and `Go back to here` (`chat_ui::branch_ways`): a program to start the agent again, a fork at a message.
            let branching = workspace.clone();
            // What started the run that began this pane, when an Automation did: the one muted line at the head of the strip under the field (`chat_ui::started_by`).
            let started = workspace.clone();
            // Whether the tab list at the side says the plans itself in this frame: then the Thread leaves out its own line under the field (`chat_ui::limits_strip`).
            let list_limits = workspace.clone();
            // The assistants that a message can be handed to from this Thread, for the list of `@` (`chat_ui::hand_over`).
            let assistants_here = workspace.clone();
            let delegation_here = workspace.clone();
            // What was made of the tasks whose results were told in this Thread, for the line under each result (`chat_ui::evidence`).
            let evidence_here = workspace.clone();
            // Whose Thread this is, where it is an assistant's: its name over the Thread and in the words of the empty field (`chat_ui::addressee`).
            let addressed = workspace.clone();
            // What the page of the assistant of this Thread shows, in place of the list until the person goes on into the conversation (`chat_ui::assistant_space`).
            let paged = workspace.clone();
            let searching = workspace.clone();
            // What the assistant of this Thread is told of who it is and of what its person decided for it, with the first message that is said in it (`chat_ui::standing`).
            let standing_here = workspace.clone();
            // How many Threads a restart cut and that are offered to go on: with two or more the strip of each says `Continue all 3` (`chat_ui::continue_where`).
            let cut = workspace.clone();
            // The viewers of plugins that offer to draw a file that a chip names, for the lines of the chip's menu (`chat_ui::viewer_lines`).
            let viewers = workspace.clone();
            // The lines that plugins add for the words of a Thread (`workspace/plugin_actions.rs`), asked for when a menu is drawn and not kept.
            let acting = workspace.clone();
            chat.update(cx, |chat, cx| {
                chat.set_hold_source(std::rc::Rc::new(move |cx: &gpui_kit::App| held.upgrade()?.read(cx).turn_hold_of(id)));
                chat.set_terminal_source(std::rc::Rc::new(move |cx: &gpui_kit::App, lines| workspace.upgrade()?.read(cx).nearest_terminal(id, lines, cx)));
                chat.set_family_source(std::rc::Rc::new(move |cx: &gpui_kit::App| {
                    family.upgrade().map(|workspace| workspace.read(cx).chat_family(id, cx)).unwrap_or_default()
                }));
                chat.set_pane_source(std::rc::Rc::new(move |cx: &gpui_kit::App, pane: u32| panes.upgrade().is_some_and(|workspace| workspace.read(cx).pane_can_be_shown(pane))));
                chat.set_feed_source(std::rc::Rc::new(move |cx: &gpui_kit::App| {
                    feed.upgrade().map(|workspace| workspace.read(cx).manager_feed(id, cx)).unwrap_or_default()
                }));
                chat.set_holder_source(
                    std::rc::Rc::new(move |cx: &gpui_kit::App, session: &str| {
                        holder.upgrade()?.read(cx).holder_of_session(id, session, cx)
                    }),
                    cx,
                );
                chat.set_age_source(std::rc::Rc::new(move |cx: &gpui_kit::App, session: &str| quiet_for.upgrade()?.read(cx).session_age_of(session)), cx);
                chat.set_compact_source(std::rc::Rc::new(move |cx: &gpui_kit::App| compact.upgrade().is_some_and(|workspace| workspace.read(cx).config.offer_compact)));
                chat.set_started_source(std::rc::Rc::new(move |cx: &gpui_kit::App| started.upgrade()?.read(cx).started_by_of(id)));
                chat.set_assistants_source(std::rc::Rc::new(move |typed: &str, cx: &gpui_kit::App| {
                    assistants_here.upgrade().map(|workspace| workspace.read(cx).assistant_mentions(id, typed, cx)).unwrap_or_default()
                }));
                chat.set_addressee_source(std::rc::Rc::new(move |cx: &gpui_kit::App| addressed.upgrade()?.read(cx).addressee_of(id, cx)));
                chat.set_message_search(std::rc::Rc::new(move |words, cx| {
                    let workspace = searching.upgrade()?;
                    workspace.read(cx).space_messages(id, words, cx)
                }));
                chat.set_space_source(std::rc::Rc::new(move |cx: &gpui_kit::App, wanted: bool| paged.upgrade()?.read(cx).space_of(id, wanted, cx)));
                chat.set_standing_source(std::rc::Rc::new(move |cx: &gpui_kit::App, dispatch| {
                    let owner = standing_here.upgrade()?;
                    let workspace = owner.read(cx);
                    let made = if dispatch { workspace.standing_of(id, cx) } else { workspace.standing_preview(id, cx) }?;
                    // Once a message has taken the note, the window marks what it told of the decisions as told (`Workspace::standing_sent`).
                    let sent = made.told.map(|told| {
                        let here = standing_here.clone();
                        let then: std::rc::Rc<dyn Fn(&mut gpui_kit::App)> = std::rc::Rc::new(move |cx: &mut gpui_kit::App| {
                            let cx: &gpui_kit::App = cx;
                            if let Some(workspace) = here.upgrade() {
                                workspace.read(cx).standing_sent(id, &told, cx);
                            }
                        });
                        then
                    });
                    Some(crate::chat_ui::StandingNote { profile: Some(made.profile), words: made.note, sent })
                }));
                let peer_owner = delegation_here.clone();
                chat.set_peer_stop(move |op, window, cx| {
                    let _ = peer_owner.update(cx, |ws, cx| ws.stop_peer(id, op, window, cx));
                });
                chat.set_delegate_source(std::rc::Rc::new(move |cx: &gpui_kit::App| delegation_here.upgrade().map(|workspace| workspace.read(cx).delegation_of(id, cx)).unwrap_or_default()));
                chat.set_evidence_source(std::rc::Rc::new(move |cx: &gpui_kit::App| evidence_here.upgrade().map(|workspace| workspace.read(cx).delegate_evidences(id)).unwrap_or_default()));
                chat.set_branch_ways_source(std::rc::Rc::new(move |cx: &gpui_kit::App| branching.upgrade()?.read(cx).branch_facts(id, cx)));
                chat.set_list_limits_source(std::rc::Rc::new(move |who: &str, cx: &gpui_kit::App| {
                    list_limits.upgrade().map(|workspace| workspace.read(cx).limits_here(who)).unwrap_or_default()
                }));
                chat.set_door_source(std::rc::Rc::new(move |cx: &gpui_kit::App| door.upgrade().is_some_and(|workspace| workspace.read(cx).has_head_door(id, cx))));
                chat.set_menu_source(std::rc::Rc::new(move |cx: &gpui_kit::App| open.upgrade().is_some_and(|workspace| workspace.read(cx).pane_menu_is_open(id))));
                chat.set_agents_source(std::rc::Rc::new(move |cx: &gpui_kit::App| agents.upgrade()?.read(cx).agent_list_for(id, cx)));
                chat.set_start_source(std::rc::Rc::new(move |cx: &gpui_kit::App| start.upgrade()?.read(cx).start_list_for(id, cx)));
                chat.set_next_agent_source(std::rc::Rc::new(move |cx: &gpui_kit::App| next.upgrade()?.read(cx).continue_choice_for(id, cx)));
                chat.set_branch_source(std::rc::Rc::new(move |cx: &gpui_kit::App| branch.upgrade()?.read(cx).branch_chip_of(id)));
                chat.set_where_source(std::rc::Rc::new(move |cx: &gpui_kit::App| place.upgrade()?.read(cx).where_of(id)));
                chat.set_base_source(std::rc::Rc::new(move |cx: &gpui_kit::App| base.upgrade()?.read(cx).branch_base_of(id)));
                chat.set_git_source(std::rc::Rc::new(move |cx: &gpui_kit::App, said: &[String]| {
                    git.upgrade().map(|workspace| workspace.read(cx).git_view_of(id, said)).unwrap_or_default()
                }));
                // A switch of branch that a hook stopped halfway in the folder of this pane: the pill that offers a commit is off while it stands.
                chat.set_halfway_source(std::rc::Rc::new(move |cx: &gpui_kit::App| halfway.upgrade()?.read(cx).halfway_words_of(id)));
                chat.set_switching_source(std::rc::Rc::new(move |cx: &gpui_kit::App| switching.upgrade().is_some_and(|workspace| workspace.read(cx).switching_in(id))));
                chat.set_screen_way_source(std::rc::Rc::new(move |cx: &gpui_kit::App| {
                    screen_way.upgrade().map_or(crate::chat_offer::ScreenWay::Button, |workspace| workspace.read(cx).screen_way_of())
                }));
                chat.set_computers_source(std::rc::Rc::new(move |cx: &gpui_kit::App| computers.upgrade().is_some_and(|workspace| workspace.read(cx).has_other_computer(cx))));
                chat.set_zoom_source(std::rc::Rc::new(move |cx: &gpui_kit::App| zoom.upgrade().is_some_and(|workspace| workspace.read(cx).zoom_state(id) == Some(false))));
                chat.set_cut_source(std::rc::Rc::new(move |cx: &gpui_kit::App| cut.upgrade().map_or(0, |workspace| workspace.read(cx).cut_thread_count(cx))));
                chat.set_isolation_source(std::rc::Rc::new(move |cx: &gpui_kit::App| isolation.upgrade()?.read(cx).isolation_for(id)));
                chat.set_resume_source(std::rc::Rc::new(move |cx: &gpui_kit::App, thread: &str, row: usize, said: crate::chat_ui::Said| {
                    resume.upgrade().map_or(crate::chat_ui::ResumeState::Unavailable, |workspace| workspace.read(cx).resume_state_of(id, thread, row, said, cx))
                }));
                chat.set_side_source(self.side_maker());
                chat.set_side_memory(self.files.side_card.clone());
                chat.set_review_source(std::rc::Rc::new(move |cx: &gpui_kit::App| {
                    reviewers.upgrade().map(|workspace| workspace.read(cx).review_choices_for(id, cx)).unwrap_or_default()
                }));
                chat.set_machine(self.machine.clone(), cx);
                chat.set_this_mac(&self.this_mac_label(), cx);
                chat.set_plugin_actions(super::plugins::composer_actions_of(&self.plugins), cx);
                chat.set_plugin_lines(self.composer_lines(), cx);
                chat.set_viewer_source(std::rc::Rc::new(move |cx: &gpui_kit::App, path: &Path| viewers.upgrade().map(|workspace| workspace.read(cx).viewer_lines_for(path)).unwrap_or_default()));
                chat.set_action_source(std::rc::Rc::new(move |cx: &gpui_kit::App, what: crate::chat_ui::ActWhat| {
                    acting.upgrade().map(|workspace| workspace.read(cx).act_lines_for(what)).unwrap_or_default()
                }));
            });
            // The agent may be asking already, in the very batch that made this Thread: the notice that ends the batch is queued ahead of the view's observer, so its card is looked at here.
            chat.update(cx, |chat, cx| chat.ask_first_look(window, cx));
            let focused = cx.subscribe_in(&chat, window, move |this, source, event: &ChatEvent, window, cx| match event {
                // A queued action can outlive the pane's outgoing view.
                ChatEvent::PickAgent { .. } | ChatEvent::PickAgentModel { .. } | ChatEvent::HandoffPreview { .. }
                    | ChatEvent::FollowItem(_)
                    | ChatEvent::NewChat | ChatEvent::ResumeThread(_) | ChatEvent::ForkThread(_)
                    if this.panes.get(&id).and_then(|pane| pane.chat.as_ref()).map(|chat| chat.entity_id()) != Some(source.entity_id()) => {}

                ChatEvent::Focused => this.note_focus(id, cx),
                // What a conversation that could not go back to its session offers (see `chat_states`).
                ChatEvent::OpenTerminal => this.open_in_terminal(id, window, cx),
                ChatEvent::GetHelp => {
                    this.note_focus(id, cx);
                    cx.emit(WorkspaceEvent::ConnectionHelp { pane: Some(id) });
                }
                ChatEvent::NewChat => {
                    // A Thread of an assistant that begins a conversation anew is tied to the new one, and not to the one it could not go back to.
                    this.new_chat_here(id, window, cx);
                }
                // A conversation whose program ended is started again in this pane's place, going back to its session (see `chat_states::ended`).
                ChatEvent::ResumeThread(session) => this.resume_ended_thread(id, session.clone(), window, cx),
                ChatEvent::ForkThread(session) => this.fork_thread_here(id, session.clone(), window, cx),
                // `Continue all 3` on the strip of a Thread that a restart cut: every such Thread is told its words, one after the other (`continue_all.rs`).
                ChatEvent::ContinueAllCut => this.continue_all_cut(cx),
                // The settings of the Thread's agent, from a door of the Thread: Settings open on that agent's page over this Thread, which is the one in front for it (`Shell::open_agent_settings`).
                ChatEvent::AgentSettings(vendor) => {
                    this.note_focus(id, cx);
                    cx.emit(WorkspaceEvent::AgentSettings(*vendor));
                }
                // `Change for new Threads` in the tools rows of the `+` list: Settings open on the page Tools over this Thread, where the level is set for the Threads that start next.
                ChatEvent::ToolsSettings => {
                    this.note_focus(id, cx);
                    cx.emit(WorkspaceEvent::Tools);
                }
                // `Open macOS permissions` in the list of the screen button, where macOS has not let Cursio record the screen: Settings open on the page of what macOS lets Cursio do, as the palette's row does.
                ChatEvent::OpenPermissions => {
                    this.note_focus(id, cx);
                    cx.emit(WorkspaceEvent::OpenPermissions);
                }
                // The agent's name in the row over the field of the empty Thread opens the door that the name in the head opens, under itself.
                ChatEvent::HandOff(at) => this.open_head_door(id, *at, window, cx),
                // A star in the list of models: written to the config, and told to the other Threads that are open.
                ChatEvent::ModelStars { agent, values } => this.model_stars_changed(agent, values.clone(), cx),
                // A level chosen in the foot of another agent's tab of the first menu: the word that its next Thread starts with, written to the config and told to the Threads.
                ChatEvent::StartWith { agent, word, value } => this.start_word_changed(agent, *word, value.clone(), cx),
                // `/upgrade`: the update that the Agents page's `Update` runs, for the agent of this Thread, said in this Thread.
                ChatEvent::UpdateAgent(key) => this.agent_update_from_thread(id, key, window, cx),
                // Control-G: the words of the field go to the person's own editor, in a tab of its own, and come back when it ends.
                ChatEvent::EditDraft(words) => this.draft_edit_start(id, words.clone(), window, cx),
                // `Zoom pane` on the card of a Thread that has no room in its pane: the pane is given the whole of its tab.
                ChatEvent::ZoomPane => {
                    this.note_focus(id, cx);
                    this.toggle_zoom(id, window, cx);
                }
                // A row of the list of agents: the Thread goes on with that agent in this pane (or, with the alt key, in a new tab).
                ChatEvent::PickAgent { id: agent, alt } => {
                    this.note_focus(id, cx);
                    this.pick_agent(id, agent, *alt, window, cx);
                }
                // A row of another agent's tab in the first menu: the Thread goes on with that agent as a row of the list of agents does, started with the model where the
                // agent's card can start with one, and with its first menu open where none goes along.
                ChatEvent::PickAgentModel { id: agent, model, alt } => {
                    this.note_focus(id, cx);
                    this.pick_agent_with(id, agent, model.as_deref(), true, *alt, window, cx);
                }
                // A tile of the new tab's page, other than the agent that the tab is with already (`chat_ui::start_page`): this tab becomes that agent's Thread, or a Terminal,
                // in the same pane; with the alt key a new tab is made for it and the page stays.
                ChatEvent::PagePick { id: agent, alt } => {
                    this.note_focus(id, cx);
                    this.page_pick(id, agent, *alt, window, cx);
                }
                // The tile of the agent that the tab is with was chosen: the page goes, and the tab is that agent's Thread.
                ChatEvent::PageDone => this.page_done(id, cx),
                // The second action of a tile: the agent opens in the other form, this once.
                ChatEvent::PagePickIn { id: agent, form } => {
                    this.note_focus(id, cx);
                    this.page_pick_in(id, agent, *form, window, cx);
                }
                // The button of the line over the field (`git_bar`): the step of git that the folder of this Thread waits for, by the panel's own door.
                ChatEvent::GitBar(step) => this.git_bar_press(id, *step, window, cx),
                // A typed `/stage` or `/commit`: the folder of this Thread, by the same doors, and a note in the Thread that says what was done.
                ChatEvent::GitAsk(ask) => this.git_slash(id, ask.clone(), cx),
                // The card of what a turn did in git: the hash to the clipboard, the Branch view, the pull request's page.
                ChatEvent::GitCard(act) => this.git_card_pressed(id, act.clone(), window, cx),
                // Links to issues and pull requests in the Thread's answers: those of the project's own remote are read, away from the window.
                ChatEvent::IssueRefs(refs) => this.issue_chips_read(id, refs.clone(), cx),
                ChatEvent::ForkFrom(ix) => {
                    this.note_focus(id, cx);
                    this.fork_pane_from(id, *ix, window, cx);
                }
                ChatEvent::RestartFrom { keep, say, waiting } => {
                    this.note_focus(id, cx);
                    this.restart_pane_from(id, *keep, say.clone(), waiting.clone(), window, cx);
                }
                // The card at the end of a turn that changed files asks for the list of changes, of the project of this pane.
                ChatEvent::Review => {
                    this.note_focus(id, cx);
                    this.card_open(card::View::Changes, window, cx);
                }
                // A localhost preview pill of the words: the page is opened beside this Thread (in a pane, or in a tab when there is no room), by the Browser.
                ChatEvent::OpenBrowser(url) => {
                    this.note_focus(id, cx);
                    this.browser_open_from_chat(id, url.clone(), window, cx);
                }
                // A path on a row of a tool: the file is read in the panel at the right, which opens on its Files tab if it was shut or showed another, and the Thread keeps the room it has.
                ChatEvent::OpenFile(path) => {
                    this.note_focus(id, cx);
                    if this.assistant_reference(id, path, None, window, cx) { return }
                    this.preview_open(path, window, cx);
                }
                // The same, from words that named a line (`src/main.rs:12`): the line is brought into view and picked when the text has been read.
                ChatEvent::OpenFileAt(path, line) => {
                    this.note_focus(id, cx);
                    if this.assistant_reference(id, path, Some(*line), window, cx) { return }
                    this.preview_open_found_line(path, *line, window, cx);
                }
                // A line `Open with TITLE` of a file chip's menu: the file is opened as the tree opens it, and the viewer of that plugin is asked to draw it.
                ChatEvent::OpenFileWith { path, plugin, viewer } => {
                    this.note_focus(id, cx);
                    if this.assistant_reference(id, path, None, window, cx) { return }
                    let provider = crate::plugin_host::file_viewers::Provider { plugin: plugin.clone(), viewer: viewer.clone() };
                    this.plugin_view_file(&provider, path, window, cx);
                }
                ChatEvent::FollowItem(origin) => {
                    // Resolving a pending offer in draft_follow reads the workspace. Leave
                    // this update first, then check both the original view and the receipt.
                    let workspace = cx.entity().downgrade();
                    let view = source.downgrade();
                    let origin = origin.clone();
                    window.defer(cx, move |window, cx| {
                        let (Some(workspace), Some(view)) = (workspace.upgrade(), view.upgrade()) else { return };
                        let here = workspace.read(cx);
                        if !here.tabs.get(here.active).is_some_and(|tab| tab.focused == id)
                            || !here.panes.get(&id).is_some_and(|pane| pane.shows_chat()
                                && pane.chat.as_ref().is_some_and(|chat| chat.entity_id() == view.entity_id()))
                        {
                            return;
                        }
                        if !here.delegate_follow_here(id, &origin, cx) {
                            workspace.update(cx, |here, cx| {
                                here.say_here(tr!("This Thread is unavailable. Reopen it and try again.").to_string(), true, cx);
                            });
                            return;
                        }
                        view.update(cx, |chat, cx| chat.draft_follow(&origin, window, cx));
                    });
                }
                // The roster over the field, of the panes this chat started: go to one, stop one, answer one that asks.
                ChatEvent::FamilyOpen(pane) => {
                    if this.family_route(id, *pane, true, cx) { this.reveal(*pane, window, cx); }
                }
                ChatEvent::FamilyStop(pane) => {
                    // The row of a Thread that was begun for work an assistant handed over is stopped through the task, which says that it was stopped.
                    if !this.delegate_stop(id, *pane, window, cx) {
                        this.interrupt_pane(*pane, cx);
                    }
                }
                // `Stop` on the row of a start that waits for a Computer: it is taken back before it is sent, and let go of where it is held for the person.
                ChatEvent::DispatchCancel(assignment) => this.dispatch_cancel(assignment.clone(), cx),
                // The door of a row: the helper brought beside this Thread, or taken out of its tab.
                ChatEvent::FamilyBeside(pane) => {
                    if this.family_route(id, *pane, true, cx) {
                        this.bring_beside(*pane, window, cx);
                    }
                }
                ChatEvent::FamilyToTab(pane) => {
                    if this.family_route(id, *pane, true, cx) {
                        this.break_pane_out(*pane, window, cx);
                    }
                }
                // `Close done` and `Review` in the head of the roster: the helpers that are done close as each would by hand, and the Board opens over this tab.
                ChatEvent::FamilyCloseDone(panes) => this.close_done_helpers(id, panes, window, cx),
                ChatEvent::FamilyReview => this.review_family(id, window, cx),
                // `Stop` on the row of a workflow run: the record that the server keeps says that the person stopped it (a window's own hand names the run it means). The helpers that the run started
                // are not stopped by it, each has its own row. The server tells every window the runs as they stand then, and the row is drawn again.
                ChatEvent::WorkflowStop(run) => {
                    this.session.request(&crate::wire::Request::Workflow { verb: crate::wire::WorkflowVerb::Stop { id: Some(*run) }, pane: None });
                }
                ChatEvent::FamilyAnswer(pane, words) => {
                    if !this.is_a_task_thread(*pane) {
                        this.reply_to(*pane, words, cx);
                    }
                }
                // An offer of that pane's ask, pressed: the Board's press, so that it is the same one wherever it is made.
                ChatEvent::FamilyChoose(pane, press) => {
                    if this.family_route(id, *pane, true, cx) {
                        this.family_choose(*pane, press, window, cx);
                    }
                }
                // A button that a plugin put in the footer: its command runs for this pane, and nothing is sent for the person.
                ChatEvent::PluginAction { plugin, action } => {
                    this.note_focus(id, cx);
                    this.run_plugin_command_in(plugin, action, Some(id));
                }
                // A session chosen in the window of omp's sessions: a tab in the folder it was in, going back to it, as its row in Sessions does.
                ChatEvent::ResumeOmp(past) => {
                    this.note_focus(id, cx);
                    this.resume_session(past, true, window, cx);
                }
                // The card of a Thread that did not open, and the line of a limit: a new session of the agent in this pane's place, with a
                // summary of the Thread in its field (`carry_summary.rs`).
                ChatEvent::CarryOn(summary) => {
                    this.note_focus(id, cx);
                    this.carry_on_in_place(id, summary.clone(), window, cx);
                }
                // A picture of the Thread, asked to be looked at as large as the window goes: the sheet opens over the window.
                ChatEvent::ViewPicture(picture) => this.open_viewer(picture.clone(), window, cx),
                // `Install in a terminal` on the card of a Thread whose agent is not installed: a new tab with the line typed, and Return left to the
                // person (what the first screen's and the Agents page's buttons do).
                ChatEvent::InstallInTerminal(line) => this.open_tab_with(line.clone(), false, window, cx),
                // `Manage skills...` under the `/` menu: the sheet of Customize opens on that pill, for that agent.
                ChatEvent::Customize(sort, agent) => {
                    this.note_focus(id, cx);
                    cx.emit(WorkspaceEvent::Customize(*sort, *agent));
                }
                // The chip over the field of the empty Thread (`This folder`, `New worktree`, the branch to start from), and what is pressed while a worktree is made.
                ChatEvent::Isolation(choice) => this.isolation_choose(id, choice.clone(), window, cx),
                // The person carried the card of `Ask on the side` or sized it: the memory that every Thread shares has it already, the layout is written soon.
                ChatEvent::SideCard => this.touch(cx),
                // `Implement in a new Thread` under a plan that was decided: a new Thread of this agent in this folder with the plan in its field, unsent.
                ChatEvent::ImplementPlan(draft) => this.implement_plan_in_new_thread(id, draft.clone(), window, cx),
                // The arrow beside it: the same, for the agent that was chosen in the list.
                ChatEvent::ImplementPlanWith { agent, draft } => this.implement_plan_with_agent(id, agent.clone(), draft.clone(), window, cx),
                // `Done anyway` under the hold that a plugin that checks turns put on the end of the turn: the server says the Done it kept.
                ChatEvent::TurnRelease => this.turn_release_pressed(id),
                ChatEvent::AssistantPrompt { at, replays, session, fingerprint } => this.watch_assistant_reply(id, *at, *replays, session, fingerprint, cx),
                // The Run button of a block of shell: a new Terminal tab in this Thread's folder with the block typed into it, each line ended by Return.
                ChatEvent::RunInTerminal(typed) => this.run_block_in_terminal(id, typed.clone(), window, cx),
                // The chip with the folder, or the chip that says where it runs, of the new tab's page or of the row over the field of an empty Thread: its list opens under it
                // (`page_pickers`).
                ChatEvent::FolderMenu(at) => this.open_picker(Some(id), super::page_pickers::Picker::Folder, *at, window, cx),
                ChatEvent::PlaceMenu(at) => this.open_picker(Some(id), super::page_pickers::Picker::Place, *at, window, cx),
                // `Resume at 18:40` on the limit line, and `Cancel` on the line that waits: the Thread goes on by itself at its reset, or does not (`limit_go_on/hand.rs`).
                ChatEvent::ResumeAtReset { thread, row, resets_at } => this.resume_at_reset(id, thread, *row, *resets_at, cx),
                ChatEvent::CancelResume { thread } => this.cancel_resume(thread, cx),
                // `Send later…` on the Send button: the palette asks for the moment, in one line (`send_later.rs`).
                ChatEvent::SendLater => this.ask_later(id, window, cx),
                // The right button on the Thread where no row, card or field took it: the short menu that a Terminal's screen has, with the Thread's lines (Paste, the pane's group, Close).
                ChatEvent::PaneMenu(at) => this.open_pane_menu(id, *at, window, cx),
                // A row of the microphone's menu: the window of the computer asks for a spoken conversation with this Thread's agent, which the shell holds (`voice_call.rs`).
                ChatEvent::Converse { hands_free } => cx.emit(WorkspaceEvent::Converse { pane: id, hands_free: *hands_free }),
                // A way of the strip of a spoken conversation: the window asks the conversation, which it holds.
                ChatEvent::Call(event) => cx.emit(WorkspaceEvent::Call { pane: id, event: event.clone() }),
                // `Switch anyway` on the card that says what a switch ends: the switch that was asked for is made by the same door, which lets this one by. Whatever came of it, the Thread
                // that is still in the pane is told it was answered, so that a leave that came to nothing does not stay for a later switch.
                ChatEvent::SwitchAnyway { id: agent, model, from_tabs } => {
                    this.note_focus(id, cx);
                    this.pick_agent_with(id, agent, model.as_deref(), *from_tabs, false, window, cx);
                    if let Some(chat) = this.panes.get(&id).and_then(|held| held.chat.clone()) {
                        chat.update(cx, |chat, cx| chat.leaving_answered(cx));
                    }
                }
                // The card of what another agent would receive (Shift on a row of the list of agents, a pin or a leave-out on the card, `Switch to ...` on it): shown, made again, or switched by.
                ChatEvent::HandoffPreview { switch, ask } => {
                    this.note_focus(id, cx);
                    this.handoff_preview_ask(id, switch.clone(), *ask, window, cx);
                }
                // The pencil on the thumbnail of a picture that goes along with what is being written: the sheet opens for drawing on it, and the copy that is
                // made goes into the field of this Thread in its place.
                ChatEvent::MarkUp(path) => {
                    if let Some(chat) = this.panes.get(&id).and_then(|held| held.chat.clone()) {
                        this.open_markup(path.clone(), chat, window, cx);
                    }
                }
                // `Comment on a part…` on a picture, or `Comment on an image…` of the plus: the sheet opens for choosing a part, and the part goes into the draft of this Thread.
                ChatEvent::CommentOn(picture) => {
                    if let Some(chat) = this.panes.get(&id).and_then(|held| held.chat.clone()) {
                        this.open_region(picture.clone(), id, chat, window, cx);
                    }
                }
                // The cross of the line of tips under the field of the empty Thread: the setting that turns them off is written, and every Thread is told (`tips.rs`).
                ChatEvent::TipsOff => this.tips_dismissed(cx),
                // `This project` or `All projects` on the offer to keep a word that the person put right by hand in dictated words: the entry is written if the offer still says what is kept.
                ChatEvent::KeepTerm { offer, machine, project } => this.keep_term(id, offer, machine.clone(), project.clone(), cx),
                // The button of the line over the field that says the folder is on another branch than the Thread: the folder goes back to the Thread's branch, with what the person chose
                // for the changes that stand in the way (`git_bar/checkout.rs`).
                ChatEvent::Checkout { branch, way } => this.git_checkout(id, branch.clone(), *way, cx),
                // `/exit` or `/quit` in the Thread: closed as a press on its x closes it (a busy agent and a pinned tab ask first).
                ChatEvent::CloseThread => this.request_close_pane(id, false, window, cx),
                // The chip of a quote of an earlier Thread: that Thread is shown at the passage, or the person is told that it is not there.
                ChatEvent::QuoteSource { agent, session, name, anchor } => this.open_quote_source(id, agent, session, name, anchor.clone(), window, cx),
                // The chip of a quote of a Terminal's words: those lines are shown in that Terminal where it still has the command and the lines, else the Thread says why not (`excerpts.rs`).
                ChatEvent::ExcerptSource(path) => this.open_excerpt_source(id, path, window, cx),
                // The pill of a link that has been picked up again for long: the window tries the link now, as the chip of its computer does.
                ChatEvent::ReconnectNow => this.reconnect_now(cx),
                // An assistant was chosen in the list of `@`: the card that says what would be handed over, and to whom, comes before anything is (`handover_card.rs`).
                ChatEvent::HandOver(handing) => {
                    if this.pending_handover(id, handing, &[], cx) {
                        this.show_handover(id, (**handing).clone(), window, cx);
                    }
                }
                // `Make an assistant...` on the card of a range of messages: the sheet that makes one, with the role that those messages propose and nothing else chosen for the person.
                ChatEvent::AssistantFromMessages { role, picked } => this.open_assistant_sheet_from_messages(role.clone(), *picked, window, cx),
                // A press on the card of work that the assistant of this Thread would hand to another agent: the yes, the no, a part left out, a rule kept (`delegate.rs`).
                ChatEvent::Delegate(act) => this.delegate_event(id, act.clone(), window, cx),
                // `Make an automation…` in the menu of the person's own message: the settings open on the form of a new Automation drafted from it (`automate.rs`); nothing is saved there until the person saves.
                ChatEvent::Automate(words) => this.automate_from_message(id, words, cx),
                // A line that a plugin added to a menu of words, pressed: the line is checked once more and the plugin is asked (`plugin_actions.rs`); what it answers is shown in the Thread before anything is done.
                ChatEvent::PluginAct(ask) => this.plugin_act_asked(id, ask, cx),
                // A press on the line under the result of a task that a helper did: its details were opened, or a file or a command of them was pressed (`workspace/delegate/evidence.rs`).
                ChatEvent::Evidence(act) => this.delegate_evidence_act(id, act.clone(), window, cx),
                // The page of the assistant of this Thread: how it was left, a line of it pressed, or the `...` of its head (`workspace/assistant_space.rs`).
                ChatEvent::AssistantSpace(act) => this.assistant_space_acted(id, act.clone(), window, cx),
                // Two assistants were named in the field of the Thread: one card for both, that says what each would be handed (`handover_card.rs`).
                ChatEvent::HandOverPair(both) => {
                    if both.first().is_some_and(|first| this.pending_handover(id, first, &[], cx)) {
                        this.show_handover_pair(id, both.to_vec(), window, cx);
                    }
                }
            });
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = Some(chat);
                pane.chat_shown = !signing_in;
                pane._subscriptions.push(focused);
                crate::start_log::note("thread_view", id);
            }
            // A pane that a layout was saved with as a page that nobody answered is the page again now that its Thread is up (`start_tab`).
            if self.pending_pages.remove(&id) {
                self.show_saved_page(id, window, cx);
            }
            // A Thread that was opened from a message that the one search found is told which message: it shows it when it has them all.
            let exact = self.goto.take_exact(id);
            if let Some((words, nth)) = self.goto.take_hit(id)
                && let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone())
            {
                chat.update(cx, |chat, cx| match exact {
                    Some((anchor, occurrence)) => chat.show_exact_hit(words, nth, anchor, occurrence, cx),
                    None => chat.show_hit(words, nth, cx),
                });
            }
            // A Thread that a link opened at a message of the person (`open_thread_link`) is told which, and shows it when it has them all.
            if let Some(number) = self.goto.take_message(id)
                && let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone())
            {
                chat.update(cx, |chat, cx| chat.show_message(number, cx));
            }
            // A Thread that the chip of a quote opened (`open_quote_source`) is told which passage, and shows it when it has all its messages.
            if let Some(target) = self.goto.take_decision(id)
                && let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone())
            {
                chat.update(cx, |chat, cx| chat.show_decision(target, cx));
            }
            if let Some((anchor, name)) = self.goto.take_passage(id)
                && let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone())
            {
                chat.update(cx, |chat, cx| chat.show_passage(anchor, name, cx));
            }
            // The keyboard goes where it will be wanted: to say something to the agent, unless a menu that was opened meanwhile has it (the Thread of a new page comes up some seconds
            // after the tab: a menu opened in that time is closed by the next Escape).
            if here {
                self.close_peek(window, cx);
                if !keep_the_keyboard && !self.a_menu_holds_the_keyboard(window, cx) {
                    self.focus_current(window, cx);
                }
            }
        } else if !has && had {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = None;
            }
            if here && !keep_the_keyboard && !self.a_menu_holds_the_keyboard(window, cx) {
                self.focus_current(window, cx);
            }
        } else if has && had {
            // The agent's own sign-in goes on at the terminal of the pane, or is over: the screen is what is shown for it,
            // and the conversation is back after. It is not a choice of the user, so it is not what the next pane shows.
            let signing_in = self.panes[&id].terminal.read(cx).signing_in();
            // What the agent says of itself (it woke, it is up, it ended) is no reason to take the keyboard from a field that the Thread draws beside its line to write in (the bar of the find,
            // the card that asks, the box that edits a message) while the conversation is what stays shown: the person is writing there (b4990).
            let in_a_field = self.panes.get(&id).is_some_and(|pane| {
                pane.chat_shown == !signing_in && pane.chat.as_ref().is_some_and(|chat| chat.read(cx).keyboard_in_a_field(window, cx))
            });
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat_shown = !signing_in;
            }
            if here && !in_a_field && !keep_the_keyboard && !self.a_menu_holds_the_keyboard(window, cx) {
                self.focus_current(window, cx);
            }
        }
        self.offer_resume_field(id, window, cx);
        cx.notify();
    }

    /// What a Thread is given to start the pane of a side with (`chat_ui::side`). The pane is made as the window makes one, but it is not in
    /// `panes`, not in a tab and not in the rail: the card of the side holds it and closes it. It runs the line it is given as it stands, so this
    /// is not `spawn_pane`: the tools that the settings give a new Thread are not to be put into a side's line (`--tools none`). The Thread has no
    /// session of its own to do this with, so the maker holds what this window has, and borrows nothing of it.
    pub(super) fn side_maker(&self) -> crate::chat_ui::side::Maker {
        let (session, palette, scrollback) = (self.session.clone(), self.theme.term, self.config.terminal.scrollback.min(super::panes::THREAD_SCROLLBACK));
        std::rc::Rc::new(move |cx: &mut gpui_kit::App, start: crate::chat_ui::side::Start| {
            let id = session.new_pane_id();
            // The line is typed into the pane's shell as any start of a Thread is, so it ends with the Return that enters it.
            let (cwd, line) = (start.cwd, format!("{}\r", start.line));
            let terminal = cx.new(|cx| {
                let mut terminal = Terminal::spawn(&session, id, cwd, Some(line), scrollback, palette, cx);
                // The line that starts a side is not one for the person's shell history.
                terminal.history_at_once = false;
                terminal
            });
            let marker = session.clone();
            let mark: std::rc::Rc<dyn Fn()> =
                std::rc::Rc::new(move || marker.request(&Request::Rename { pane: id, name: Some(crate::chat_ui::side::PANE_NAME.to_string()) }));
            Some(crate::chat_ui::side::Made { terminal, mark })
        })
    }

    /// The Thread that pane `id` shows, when it may be asked something on the side now or already has a side open: the one question that the
    /// three doors of a side (the palette, the menu of the pane and the key) all ask, so that each shows, hides and refuses for the same
    /// reasons (`ChatView::side_offer`). A Terminal pane has none.
    pub(super) fn side_thread_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Entity<crate::chat_ui::ChatView>> {
        let pane = self.panes.get(&id)?;
        let chat = pane.chat.clone().filter(|_| pane.shows_chat())?;
        let view = chat.read(cx);
        (view.side_is_open() || view.side_offer(cx).is_ok()).then_some(chat)
    }

    /// `Ask on the side` over the Thread in pane `id`: its card opens, or the keyboard goes to the card that is open. Whether anything was
    /// done: nothing is, and nothing is said, where the Thread may not have a side (the doors do not show then).
    pub(super) fn ask_on_the_side_in(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.side_thread_in(id, cx) else { return false };
        chat.update(cx, |chat, cx| chat.ask_on_the_side(window, cx))
    }

    /// The same for the pane that has the keyboard: the key and the palette. The palette lists the command only where it works, so it is the key
    /// that can be pressed where it does not, and it says why in the window's own line (`WorkspaceEvent::Tell`): never in the Thread, which a
    /// side adds nothing to.
    pub(super) fn ask_on_the_side_in_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if self.ask_on_the_side_in(id, window, cx) {
            return;
        }
        let chat = self.panes.get(&id).and_then(|pane| pane.chat.clone().filter(|_| pane.shows_chat()));
        let why = match chat {
            Some(chat) => chat.read(cx).side_refusal(cx),
            None => Some(crate::chat_ui::side::Why::NoThread.words("")),
        };
        // The sentence of the Thread's own line for `/btw` (`ChatView::ask_beside`): the same words at the key and at the typed command, one row of the table for both.
        let why = why.unwrap_or_else(|| tr!("not now").to_string());
        cx.emit(WorkspaceEvent::Tell(tr_f!("Ask on the side: {why}.", why = why)));
    }

    /// What `@terminal` in the chat of pane `from` reads: the name and the last `lines` lines of the terminal that is nearest to it in its
    /// tab (the one before it first, when two are as near). A pane that is a conversation is not a terminal.
    pub(super) fn nearest_terminal(&self, from: PaneId, lines: usize, cx: &gpui_kit::App) -> Option<(String, String)> {
        let leaves = self.tabs.iter().map(|tab| self.float.panes(tab)).find(|leaves| leaves.contains(&from))?;
        let candidates: Vec<PaneId> = leaves
            .iter()
            .copied()
            // The shell under a pane of the Browser has nothing on its screen that anybody wrote: it is not a terminal that `@terminal` can read.
            .filter(|id| *id != from && self.panes.get(id).is_some_and(|pane| pane.browser.is_none() && pane.chat.is_none() && pane.terminal.read(cx).chat().is_none()))
            .collect();
        let near = super::panes::nearest_agent_pane_in_tab(from, &leaves, &candidates)?;
        let terminal = self.panes.get(&near)?.terminal.read(cx);
        Some((terminal.heading(), terminal.tail_text(lines)))
    }

    /// What the agent of a pane can be switched to, when it can: the ones that are in a form of their own and
    /// can go back to a session in the other one (see `sessions::Product`).
    pub(super) fn switch_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Switch> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let chat = terminal.chat();
        let said = terminal.status.as_ref().and_then(|status| status.agent.as_deref());
        let (product, from) = switchable_form(
            terminal.exited.is_some(),
            terminal.lost || terminal.reconnecting,
            chat.map(|chat| chat.who.as_str()),
            terminal.process.as_deref(),
            said,
        )?;
        let working = match chat {
            Some(chat) => chat.working.is_some(),
            // The window's own word for a screen that is starting up again after a restart (`Terminal::mark_resuming`, serial 0) is no turn: the program has said nothing yet,
            // so there is none to break off, and a press of the switch in those seconds goes through and is not asked about.
            None => {
                terminal
                    .status
                    .as_ref()
                    .is_some_and(|status| status.serial != 0 && matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some()
            }
        };
        // Whether OpenCode here is of the 1 or the 2 line decides the words that begin its screen (`vendors::opencode::here`) and is asked of the program, which takes a moment: it is asked as soon
        // as a pane of OpenCode is drawn, in the background, so that it is known when the switch is pressed and not begun by that press (a press that found nothing known types the session's line only).
        if product == sessions::Product::OpenCode {
            let _ = crate::vendors::opencode::Line::known_here();
        }
        Some(Switch {
            product,
            from,
            session: terminal.session().map(str::to_string),
            working,
            cwd: terminal.cwd.clone(),
        })
    }

    /// What a pane says when the folder it stood in is gone and it comes up somewhere else (`restore`, b436; a switch of the form, `build221`): the folder as the project chip names it, and
    /// that the pane started elsewhere. One quiet line.
    pub(super) fn folder_gone_words(dir: &Path) -> String {
        tr_f!("{folder} is not there any more, so this pane started somewhere else", folder = projects::shown(dir, crate::procinfo::home().as_deref()))
    }

    /// Whether a pane of this window other than `id` is the agent's own screen of `product`, in whatever folder: an agent that keeps what a menu picked in ONE file for the whole machine
    /// (OpenCode's `model.json`, Cursor Agent's `cli-config.json`) has it written by any of its screens, so with two of them up the file may be the other's (`Look::alone`). A Thread of
    /// the agent is no such screen (its adapter writes neither file), and a screen in another window of Cursio or in a shell outside it is not seen from here.
    pub(super) fn another_screen_of(&self, id: PaneId, product: sessions::Product, cx: &gpui_kit::App) -> bool {
        self.panes.keys().filter(|other| **other != id).any(|other| self.switch_of(*other, cx).is_some_and(|theirs| theirs.from == Form::Terminal && theirs.product == product))
    }

    /// The line that begins the agent's own screen for a pane of this window (`Product::terminal_with_in`): where the pane runs on this computer the folder is given, so that a level
    /// that the person's own settings force there is left off the line (`fix294_claude_forced_level_respected`); a pane on another computer is given none, as its files are not read here.
    fn terminal_line_for(&self, product: sessions::Product, session: Option<&str>, picks: &[crate::chat::Setting], cwd: Option<&Path>) -> Option<String> {
        let here = if self.machine.is_none() { cwd.map(|cwd| cwd.to_string_lossy().into_owned()) } else { None };
        product.terminal_with_on(session, picks, here.as_deref(), self.program_kind_for(product.spec()))
    }

    /// What the switch at the top of a pane offers: the agent, as the card names it, and the form it goes to. That is the other form of the
    /// agent in the pane; and while a switch is on its way and the form the pane came from can be opened again, that form: the press goes back.
    pub(super) fn switch_offer(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, Form)> {
        // A page of the new tab (`start_page`) has no screen of an agent to go to: nothing has been chosen on it yet.
        if self.panes.get(&id)?.page {
            return None;
        }
        if let Some(flight) = self.flight_of(id, cx) {
            let agent = self.panes.get(&id)?.switching.as_ref()?.agent.clone();
            return flight.way_back.then(|| (agent, flight.opening.other()));
        }
        let Some(switch) = self.switch_of(id, cx) else {
            // A pane that gave up opening the other form is a shell with the program's error: it offers the form it came from (`given_up`).
            let held = self.panes.get(&id)?.given_up.as_ref()?;
            return Some((held.agent.clone(), held.to.other()));
        };
        let to = switch.goes_to(self.machine.is_none())?;
        Some((switch.product.name().to_string(), to))
    }

    /// What the agent of a pane is turned to by the switch at the top of it, when it has one (see `switch_offer`).
    pub(super) fn form_to_switch_to(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Form> {
        self.switch_offer(id, cx).map(|(_, to)| to)
    }

    /// The key of the switch (`switch-form`, `⌃⌘T`; `build133` t5): what the head's button and the palette's line do, for the pane that has the
    /// keyboard, to the form the button says now. A pane whose agent has no other form (a plain shell, an agent with one form, an ended pane) is left as
    /// it is: the key does nothing there, and says nothing.
    pub(super) fn switch_form_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        // A key that is held arrives as one press after another, and none of the repeats is a press of its own: the first one puts the agent in its other form, and a repeat that came
        // while the card was in would have taken it back (and the one after it told that the form was still opening). It is told by its rhythm (`Confirm::key_repeats`).
        if self.switching.key_repeats(Instant::now()) {
            return;
        }
        if let Some(to) = self.form_to_switch_to(id, cx) {
            self.switch_form_with(id, Some(to), false, window, cx);
        }
    }

    /// How a sentence of this pane's Thread sends a person to the agent's own screen: by the head's button where the head draws it, by its key where the
    /// person hid the button (the calm set hides it), and by the palette's line where the key is unbound as well (`chat_offer::ScreenWay`).
    pub(super) fn screen_way_of(&self) -> crate::chat_offer::ScreenWay {
        crate::chat_offer::ScreenWay::when(self.config.pane_buttons().has("pane-switch"), crate::keymap::live::shown("switch-form"))
    }

    /// What is typed in a shell to start or resume a conversation of `product`: the pane's own recorded chat command first, then
    /// the configured `[[agent]]` in `self.config`, and `Product::chat` when neither names one.
    pub(super) fn chat_command_for(
        &self,
        product: sessions::Product,
        recorded: Option<&str>,
        session: Option<&str>,
    ) -> Option<String> {
        let candidates = agents::candidates(&self.config);
        chat_command_for_product(product, recorded, &candidates, session)
    }

    /// A press of the switch of the pane `id`, by the icon, the pane's menu or the palette: what it does is `press_of_switch`'s to say.
    /// `requested` is the form the press was drawn for (the icon and the palette line name the place they go to), and `repeated` is
    /// whether it is the second click of a double click (or a repeat of a held key): that one is never an answer.
    ///
    /// With nothing on its way, it puts the agent of the pane in its other form: its own screen, or a conversation. It goes back to the
    /// session it is in (the agent says which: see `Terminal::session`), so what was said is there, and the agent goes on from it; with no
    /// session known, the files it wrote are looked at for it, and where there is none the other form starts anew. A turn that is going on
    /// is broken off, which the user is asked once: the same ask again, once the question could be read and in a few seconds, does it.
    ///
    /// While the other form is still opening, the press goes back to the form the pane came from (`switch_back`), or, when that cannot
    /// be opened again, says quietly that the form is still on its way. What is at work is asked once in either case, and only what is
    /// at work: the turn that the first press broke off (the person confirmed it) is over, and the form that opens has none yet.
    pub(super) fn switch_form_with(&mut self, id: PaneId, requested: Option<Form>, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        let pressed = switch_timeline::Pressed::now();
        let switch = self.switch_of(id, cx);
        // A pane that gave up opening the other form has no switch of its own, and the press of the one it offers (`switch_offer`) goes back to the form
        // it came from, by what opened it, as a press does while that form is still on its way (`switch_back`).
        if switch.is_none()
            && self.flight_of(id, cx).is_none()
            && let Some(back) = self.panes.get(&id).and_then(|pane| pane.given_up.as_ref()).map(|held| held.to.other())
        {
            if !repeated && requested.is_none_or(|want| want == back) {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.switching = pane.given_up.take();
                }
                self.switching.forget();
                self.switch_back(id, window, cx);
            }
            return;
        }
        let local = self.machine.is_none();
        let available = switch.as_ref().and_then(|switch| switch.goes_to(local));
        let flight = self.flight_of(id, cx);
        let press = press_of_switch(available, flight, requested, repeated);
        match press {
            // A press that is only the second click of a double click, or comes while a form opens, is no ask of the person's and stays quiet; one that has nothing to switch says so.
            Press::Nothing => {
                if let Some(why) = why_it_cannot_switch(switch.as_ref(), available, flight, repeated) {
                    self.say_cannot_switch(id, why, local, cx);
                }
                return;
            }
            Press::StillOpening => return self.say_plain_for(id, tr!(STILL_OPENING).to_string(), SETTLED, cx),
            Press::Switch | Press::GoBack => {}
        }
        if let Some(switch) = switch.as_ref().filter(|switch| switch.working && !self.turn_was_refused(id, switch, cx))
            && !self.switching.press(id, Instant::now(), repeated)
        {
            self.say_plain_for(
                id,
                // The press is named as the icon names it (`Show Terminal`, `Show Thread`), never by the code word of the form.
                tr_f!(
                    "{agent} is at work. {press} again to break it off and go on from where it is.",
                    agent = switch.product.name(),
                    press = switch_button(switch.from == Form::Chat).tip,
                ),
                // The second click that says a turn may be broken off is waited for as long as the question is kept (`switching`).
                confirm::KEPT_FOR,
                cx,
            );
            return;
        }
        self.switching.forget();
        if press == Press::GoBack {
            return self.switch_back(id, window, cx);
        }
        // A press takes the pane for a switch only where `press_of_switch` was given a form to go to, and that comes from the agent in the pane: the agent is there. Should it be gone
        // all the same, the press says so, as one with no agent does above.
        let Some(switch) = switch else {
            return self.say_cannot_switch(id, CannotSwitch::NoAgent, local, cx);
        };
        // A session that nobody said is looked for by what the agent wrote, so that the other form goes back to it and does not
        // begin another conversation without a word.
        let back = self.back_of(id, &switch, cx);
        let session = back.session().map(str::to_string);
        let recorded = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
        // What the person picked in the Thread (the model, how much it thinks) is on the line of the agent's own screen where the agent's card has a flag for it
        // (`Product::terminal_with`, `build176_switch_keeps_the_picks`): the screen that was started with them says them, and a Thread that comes back is asked for them.
        let picks = self.picks_to_carry(id, cx).map(|picks| picks.settings).unwrap_or_default();
        let command = match switch.from.other() {
            Form::Chat => self.chat_command_for(switch.product, recorded.as_deref(), session.as_deref()),
            Form::Terminal => self.terminal_line_for(switch.product, session.as_deref(), &picks, switch.cwd.as_deref()),
        };
        // No line can be made for the other form (the session's id is none that the agent's card can type, or the card has no words for it): the pane stays as it is and says which
        // agent cannot open this conversation in which form. Nothing was done to the agent, and the answer to a turn at work that was given is forgotten above, so the next press asks again.
        let Some(command) = command else {
            return self.say_plain_for(id, no_line_words(switch.product, switch.from.other()), SETTLED, cx);
        };
        // The messages that were sent while the agent was busy wait in ITS queue, which ends with the pane: a turn that was confirmed to be broken off gives them back in the field of
        // the Thread that comes back, as a stop does (`dropped_queue`), where the words that were typed and not sent are. They are written into the draft first, whole, in front of what
        // is in the field, because that draft is the one copy that lives on: where the folder of the drafts cannot be written, or the messages and the words are more than a draft holds,
        // the pane stays as it is, with its queue and its field, and says so. Nothing was done to the agent, and the answer to a turn at work that was given is forgotten above, so the next press asks again.
        let waiting = if switch.from == Form::Chat { self.panes.get(&id).map(|pane| waiting_messages_of(pane.terminal.read(cx))).unwrap_or_default() } else { Vec::new() };
        if !waiting.is_empty()
            && let Err(words) = self.keep_waiting_before_switch(id, session.as_deref(), &waiting, &switch, cx)
        {
            return self.say_plain_for(id, words, SETTLED, cx);
        }
        // What the pane wears now (its name, its tile) is kept for the one that takes its place, and the way back to this form is kept
        // with it, until the other form has drawn (`switch_cover`).
        let way_back = match switch.from {
            Form::Chat => self.chat_command_for(switch.product, recorded.as_deref(), session.as_deref()),
            Form::Terminal => self.terminal_line_for(switch.product, session.as_deref(), &picks, switch.cwd.as_deref()),
        }
        .map(|command| switch_cover::WayBack { command, cwd: switch.cwd.clone(), session: session.clone() });
        // What this press carries of the earlier messages, for the file of starts (`switch_carry`). `used` is whether the form that is left had something to lose: a Thread that was asked
        // something, a screen that sent a line. Where the agent is asked after the press (a screen that no file tells), what it answers has the last word (`lookup_switched_session`).
        let used = match switch.from {
            Form::Chat => self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_some_and(crate::chat_states::something_was_asked),
            Form::Terminal => !self.screen_is_untouched(id, cx),
        };
        let rival = switch.session.is_none() && self.has_rival(id, &switch, cx);
        let carry = switch_carry::at_press(&back, used, rival, local && switch.cwd.is_some());
        let mut held = self.hold_for_switch(id, &switch, way_back, cx);
        // A Thread that has nothing written to go back to begins the agent's screen anew, and the pane says so once that screen is up.
        if back == sessions::Back::New
            && switch.from == Form::Chat
            && let Some(held) = held.as_mut()
        {
            held.then_says = Self::begins_anew_because(switch.product.name(), carry.1);
        }
        // A folder that is gone while the pane stands in it: the form that opens is started where the server is (it starts a pane whose folder is gone where it is itself) and its agent
        // looks for the session in a folder that has none, so the person would see the agent's own error and no word of why. The pane says it once, as a restart does (`restore`, b436).
        // A folder on another computer is for that computer to say.
        if local
            && let Some(dir) = switch.cwd.as_deref().filter(|dir| super::project_follow::folder_asked(dir) == Some(false))
            && let Some(held) = held.as_mut()
        {
            super::cursor_bridge::join_says(&mut held.then_says, Self::folder_gone_words(dir));
        }
        // A Thread that had Cursio's tools goes to a screen that starts without them, and the agent whose screen tells its model so would have the model say it first (`switch_tools`): the
        // pane says it once the screen is up. The agent's own list is read on this computer only, so a screen on another Computer is not told of.
        if switch.from == Form::Chat
            && local
            && let Some(held) = held.as_mut()
            && let Some(words) = super::switch_tools::left_behind(switch.product, recorded.as_deref(), || super::switch_tools::not_on_its_list(switch.product))
        {
            super::cursor_bridge::join_says(&mut held.then_says, words);
        }
        // The Thread that comes back from such a screen has the tools again, and the model of the screen may have told the person, after a line sent there, that they had gone: the pane says that
        // they are back once the Thread is up (`switch_tools::given_back`), asked of the line as it is typed, with the level of tools that the Thread is given.
        if switch.from == Form::Terminal
            && local
            && let Some(held) = held.as_mut()
            && let Some(words) = super::switch_tools::given_back(
                switch.product,
                &crate::agents::with_chat_tools(&command, self.tools_for_line(switch.cwd.as_deref(), &command)),
                !self.screen_sent_nothing(id, cx),
                || super::switch_tools::not_on_its_list(switch.product),
            )
        {
            super::cursor_bridge::join_says(&mut held.then_says, words);
        }
        // A screen on another Computer: what the person picked on it (the model, how much it thinks, the mode) is in the agent's files THERE, and `picks_seen_on_screen` reads this Mac's
        // only, so the Thread has the choices it had. Where something may have been picked (the screen is not one that nobody used) and the card has a reader of the agent's files, the
        // pane says so once, in the quiet line that a switch already has for what comes after it.
        if switch.from == Form::Terminal
            && !local
            && switch.product.spec().session_picks.record.is_some()
            && !self.screen_is_untouched(id, cx)
            && let Some(held) = held.as_mut()
        {
            let machine = self.machine.as_deref().unwrap_or_default();
            let words = tr_f!("{agent} is on {machine}: what you picked on its screen (model, effort, mode) is not read here, so the Thread keeps the choices it had.", agent = switch.product.name(), machine = machine);
            super::cursor_bridge::join_says(&mut held.then_says, words);
        }
        // Where the Thread is being read goes with its session to the agent's own screen, and the Thread that comes back to the session takes it
        // (`chat_ui::reading_place`); a Thread that is read at its end keeps nothing, and lets go of what an earlier trip kept.
        if switch.from == Form::Chat
            && let Some(session) = session.as_deref()
        {
            let place = self.panes.get(&id).and_then(|pane| pane.chat.as_ref()).and_then(|chat| chat.read(cx).reading_place(cx));
            // The number is of THIS list, which has the rows that the record of the session has not (the end of each turn): the place goes with what the message said.
            crate::chat_ui::reading_place::keep_for(session, place, self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()));
            // The last of what was said in it goes with the session too, for the Thread that comes back to take where the agent has no file to
            // read (`thread_at_once`): it shows these rows until the agent's own replay.
            let words = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| super::thread_at_once::words_of(&log.items)));
            super::thread_at_once::keep_words(self.machine.as_deref().unwrap_or(""), session, id, words.unwrap_or_default());
        }
        let decided = Instant::now();
        // The note of a switch of agent is not in the agent's session, so the pane that takes this one's place is given it, and gives it on when
        // the agent goes back to its Thread (`carry_on::seam_of_terminal`).
        let seam = self.panes.get(&id).and_then(|pane| super::carry_on::seam_of_terminal(pane.terminal.read(cx)));
        // The rows above a Thread's session (what the Thread said with the agent before, the note of the switch, the card of the pointer that waits) are in no file of the
        // agent's, so where the other form begins anew (`Back::New`) they would stay with the pane that is let go of and the Thread that comes back would be empty: the pane
        // that takes this one's place holds them.
        let above = if back == sessions::Back::New { self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).held_above()) } else { None };
        // The words half typed in the box of the agent's own screen are read from it before the pane is let go of, and go into the field of the Thread
        // that takes its place (`vendors::draft_frame`): nothing is typed into the agent, and a screen that is not known whole gives none.
        let screen_words = if switch.from == Form::Terminal { self.words_in_agents_box(id, switch.product, cx) } else { None };
        // And the refusal of the account that an agent's own screen may have printed (Gemini CLI's, after a sign-in the browser called good) is read from it too, so that the Thread that comes back says why it asks to sign in again.
        if switch.from == Form::Terminal {
            self.read_refusal_on_screen(id, switch.product, cx);
        }
        // Whether a line was sent on the screen that goes to a Thread, read before the pane is let go of (`screen_is_untouched`). Words that stand in the box of the
        // screen and were not sent are no conversation: the agent writes its file with the first message, so where no session is found nothing was sent that could be
        // lost, and where the card reads the box the words go with the Thread (`switch_states_tests`, cell 2). A screen that sent a line and has words in its box as
        // well keeps its line where no session is found (cell 8, the fourth way).
        let touched = switch.from == Form::Terminal && !self.screen_is_untouched(id, cx);
        // The words that the Thread left with its session (`keep_words`) are the whole of it where no line was sent on the screen that goes back to a Thread: the agent's record is not read for
        // them (Cursor Agent says what it has only when asked), so they are its rows at the first frame, and not old words that the agent is said to be reading from its screen (b2528).
        if switch.from == Form::Terminal
            && let Some(session) = session.as_deref()
            && self.screen_sent_nothing(id, cx)
        {
            super::thread_at_once::words_are_whole(self.machine.as_deref().unwrap_or(""), session, id);
        }
        let new = self.replace_for_switch(id, format!("{command}\r"), switch.cwd.clone(), session.clone(), window, cx);
        if let (Some(new), Some(words)) = (new, screen_words) {
            let session = session.as_deref().filter(|id| self.plain_draft_session(id));
            let folder = switch.cwd.as_deref().unwrap_or_else(|| Path::new(""));
            ChatView::carry_screen_words(self.machine.as_deref().unwrap_or(""), new, session, &words, switch.product.spec().key, folder);
        }
        // The pane that was to be let go of is still there where no pane took its place: its Thread goes on with its own words, and what it kept for the switch is not in the way of them (`keep_waiting_for_switch`).
        if new.is_none()
            && !waiting.is_empty()
            && let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone())
        {
            chat.update(cx, |chat, cx| chat.let_go_of_kept_waiting(cx));
        }
        if let Some(new) = new {
            // The clock of the start (`switch_timeline`): the press, the line chosen, the old pane let go.
            let way = if switch.from == Form::Chat { Way::ToTerminal } else { Way::ToThread };
            let early = [(Stage::Decided, decided), (Stage::OldEnded, Instant::now())];
            self.start_clock(new, way, switch.product.spec().key, pressed, &early, cx);
            Self::note_carry(new, carry.0, carry.1);
            if let (Some(seam), Some(pane)) = (seam, self.panes.get(&new)) {
                pane.terminal.update(cx, |terminal, _| terminal.pending_seam = Some(seam));
            }
            if let (Some(above), Some(pane)) = (above, self.panes.get(&new)) {
                pane.terminal.update(cx, |terminal, _| terminal.holds_above(above));
            }
        }
        if let (Some(new), Some(held)) = (new, held) {
            self.begin_switching(new, held, cx);
        }
        // Not found: the chat begins anew, and it says so (the agent in its own screen starts as it does, and is plainly new). Not for a screen that
        // nobody used: there was no earlier session to find, and the Thread is a plain new one (his picture of 2026-11-07, A619, `fix231`).
        if back == sessions::Back::New
            && switch.from.other() == Form::Chat
            && touched
            && let Some(pane) = new.and_then(|new| self.panes.get(&new))
        {
            pane.terminal.update(cx, |terminal, _| {
                terminal.begins_anew();
                terminal.says_why_anew(carry.1);
            });
        }
    }

    /// Says in the pane `id`, in one quiet line, why a press of its switch has nothing to switch (`why_it_cannot_switch`).
    fn say_cannot_switch(&mut self, id: PaneId, why: CannotSwitch, local: bool, cx: &mut Context<Self>) {
        let words = match why {
            CannotSwitch::NoScreen(product) => no_screen_words(product, local),
            CannotSwitch::NoAgent => {
                let terminal = self.panes.get(&id).map(|pane| pane.terminal.read(cx));
                no_agent_words(
                    terminal.is_some_and(|terminal| terminal.exited.is_some()),
                    terminal.is_some_and(|terminal| terminal.lost || terminal.reconnecting),
                    terminal.and_then(|terminal| terminal.chat()).map(|chat| chat.who.clone()).as_deref(),
                )
            }
        };
        self.say_plain_for(id, words, SETTLED, cx);
    }

    /// The messages that wait in the queue of the Thread in pane `id` (`waiting`), kept in the draft in front of what is in its field before the pane is let go of, whole or not at all
    /// (`ChatView::keep_waiting_for_switch`). Where they cannot be kept the words say why, and the pane, its queue, its field and every file of its drafts are as they were. A pane with no view
    /// of its Thread has no field: the draft that its keys hold is the one that they are put in front of (`ChatView::carry_waiting_messages`).
    fn keep_waiting_before_switch(&mut self, id: PaneId, session: Option<&str>, waiting: &[(String, Vec<String>)], switch: &Switch, cx: &mut Context<Self>) -> Result<(), String> {
        let machine = self.machine.clone().unwrap_or_default();
        let kept = match self.panes.get(&id).and_then(|pane| pane.chat.clone()) {
            Some(chat) => chat.update(cx, |chat, cx| chat.keep_waiting_for_switch(&machine, id, session, waiting, cx)),
            None => {
                let folder = switch.cwd.as_deref().unwrap_or_else(|| Path::new(""));
                let source = Some((switch.product.spec().key, folder));
                ChatView::carry_waiting_of(&machine, id, session.filter(|id| self.plain_draft_session(id)), waiting, source).map(|_| ())
            }
        };
        kept.map_err(|why| not_kept_words(&why))
    }

    /// Whether the screen of pane `id` says, in the words of its agent's card, that the turn its hooks call at work was refused and went no further. An agent's hooks say Working when a turn
    /// begins and may never say that it ended: a refusal on the person's account is printed on the screen and the prompt comes back, and a screen taken for at work asks at the press
    /// before it lets the person go back to the Thread. A screen with a sign of work on it (`Pane::seen`), and one that printed within `REFUSED_QUIET`, is at work all the same: the line
    /// of an earlier refusal may stand above a turn that began after it.
    fn turn_was_refused(&self, id: PaneId, switch: &Switch, cx: &gpui_kit::App) -> bool {
        if switch.from != Form::Terminal || switch.product != sessions::Product::Antigravity {
            return false;
        }
        let Some(pane) = self.panes.get(&id).filter(|pane| pane.seen.is_none()) else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        terminal.silent_for() >= REFUSED_QUIET && crate::vendors::antigravity::refused_on_screen(&terminal.screen_text())
    }

    /// Whether the agent's own screen in pane `id` is one that nobody has used, so that a Thread that finds no earlier session for it has lost nothing
    /// and says nothing of one: no line was sent into the agent since it began (`Terminal::sent_into_program`: a Return; words typed in its box and not sent, a
    /// click and the wheel make no conversation), no other agent started the pane (`cursio agent start --prompt` puts a prompt in that no key of this window
    /// typed), and it knows no session (it was not begun to go back to one, and the agent has not said one by its hooks). Where any of these holds the agent may
    /// have filed a session that its files do not show, and the line stays.
    pub(super) fn screen_is_untouched(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.screen_sent_nothing(id, cx) && self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).session().is_none())
    }

    /// Whether nothing was sent on the agent's own screen in pane `id`: no line was sent into the agent since it began (`Terminal::sent_into_program`) and no other agent started the pane with
    /// a prompt that no key of this window typed. It says nothing of a session the screen was begun to go back to: a Thread that comes back from it has the session's words as they were.
    fn screen_sent_nothing(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.session.parent_pane(id).is_none() && self.panes.get(&id).is_some_and(|pane| !pane.terminal.read(cx).sent_into_program())
    }

    /// The agent of a conversation in its own screen, at the session the conversation is of: the way out of one that could not show it.
    /// The cards and the lines of a Thread offer it for every agent that has two forms; where the agent has no screen here (a dsh with no
    /// `tui` profile) the press says so, quietly, and types nothing: a command that fails at once is not a way out.
    pub(super) fn open_in_terminal(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let local = self.machine.is_none();
        // While a switch is on its way the press is the way back (`press_of_switch`), and that is for the switch to say.
        if self.flight_of(id, cx).is_none()
            && let Some(switch) = self.switch_of(id, cx).filter(|switch| switch.goes_to(local).is_none())
        {
            return self.say_plain_for(id, no_screen_words(switch.product, local), SETTLED, cx);
        }
        self.switch_form_with(id, Some(Form::Terminal), false, window, cx);
    }

    /// A conversation with the same agent, new, in the folder and the place of this one: the way out of one that could not go back
    /// to its session. The session it could not go back to is let go of, and kept by the agent as it was. Where the Thread kept rows with words of the person's in them, the new one
    /// begins from a brief of them (`new_thread_with_brief`).
    fn new_chat_here(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stale) = self.may_begin_after_loss(id, cx) else { return };
        self.new_thread_with_brief(id, window, cx);
        // A refused start leaves the source in place. Its other views must stay too.
        if !self.panes.contains_key(&id) {
            for other in stale {
                self.close_pane_by_id(other, window, cx);
            }
        }
    }

    /// A Thread begun again in the place of the one in the pane `id` (`Try again`, `Resume Thread`, `Continue in a copy`): what waited in the strip
    /// of the old one for an agent that did not come up waits in the new one, and goes when its agent is up (`Terminal::pending_words`, taken by the
    /// new view in `ChatView::adopt_pending_words`). `begin` makes the new pane. A start that gives none leaves the words where they were.
    /// build81_thread_ready_start, `b7`: they were lost on these roads, which make a new pane with a new view.
    pub(super) fn begin_again_keeping_held(
        &mut self,
        id: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
        begin: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) -> Option<PaneId>,
    ) -> Option<PaneId> {
        let chat = self.panes.get(&id).and_then(|pane| pane.chat.clone());
        let waiting = chat.as_ref().map(|chat| chat.update(cx, |chat, _| chat.give_up_held())).unwrap_or_default();
        let new = begin(self, window, cx);
        if waiting.is_empty() {
            return new;
        }
        match new.and_then(|new| self.panes.get(&new)) {
            Some(pane) => pane.terminal.update(cx, |terminal, _| terminal.pending_words = waiting),
            None => {
                if let Some(chat) = chat {
                    chat.update(cx, |chat, cx| chat.take_back_held(waiting, cx));
                }
            }
        }
        new
    }

    /// `new_chat_here`, and the pane that took the place of `id`.
    pub(super) fn new_chat_in_place(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let (command, cwd) = if self.assistant_waits_for_tie(id) {
            let Some((line, folder)) = self.assistant_restart_target(id) else {
                self.say_here(tr!("Wait until the assistant is idle and try again.").to_string(), true, cx);
                return None;
            };
            (line, Some(folder))
        } else {
            let switch = self.switch_of(id, cx)?;
            let recorded = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
            let command = self.chat_command_for(switch.product, recorded.as_deref(), None)?;
            (command, self.begun_again_in(id, cx).or(switch.cwd))
        };
        let new = self.replace_pane(id, format!("{command}\r"), cwd, None, window, cx)?;
        self.assistant_restart_in(id, new);
        Some(new)
    }

    /// `new_chat_in_place` for `Resume Thread` on a Thread whose session was never written: a new Thread in the place, begun by the line that began the Thread that ended (`exact_chat_command`), and by none
    /// that the window picks for the name of its agent. None where that line is not known.
    fn begin_again_in_place(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let switch = self.switch_of(id, cx)?;
        let recorded = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
        let command = exact_chat_command(switch.product, recorded.as_deref())?;
        let cwd = self.begun_again_in(id, cx).or(switch.cwd);
        self.replace_pane(id, format!("{command}\r"), cwd, None, window, cx)
    }

    /// `Resume Thread` in the band of a Thread whose program ended: it goes on from the session that the Thread was in (`carry_on`'s
    /// `resume_thread_here`), unless the agent never wrote that session. A Thread that ended before anything was said in it has none to go
    /// on from, and an agent asked for it would say that it does not know it and stop, which is what the Thread ended of. The agent begins
    /// a new Thread in the place and the Thread says so (`Terminal::begins_anew`), as the switch to a Thread does for a session it cannot find.
    /// Either way it is begun by the line that began the Thread, with its adapter, its words and its tools, and where the window does not have that line it
    /// begins nothing and says so.
    fn resume_ended_thread(&mut self, id: PaneId, session: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_adapter_failure(id, cx);
        // The adapter can own the session even when the vendor has no local file.
        if self.resume_assistant_here(id, session.as_deref(), window, cx) {
            return;
        }
        if !self.ended_with_nothing_written(id, session.as_deref(), cx) {
            return self.resume_thread_here(id, session, window, cx);
        }
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        // The same refusals as a resume: a shell with something else to do, or one that cannot be reached, is not ended for it.
        if let Some(words) = terminal.read(cx).resume_refusal() {
            return terminal.update(cx, |terminal, cx| terminal.note(words, cx));
        }
        // And the same line: the Thread begins again by the one it was begun with. Where the window has none that is this agent's (a Thread that a server began and that this window never typed, or a pane that went
        // on with another agent) it begins nothing and says so, and never by the agent's configured line or its own program: that is another adapter, with other words and other tools (`exact_chat_command`).
        let recorded = terminal.read(cx).chat_command().map(str::to_string);
        if !self.switch_of(id, cx).is_some_and(|switch| exact_chat_command(switch.product, recorded.as_deref()).is_some()) {
            return terminal.update(cx, |terminal, cx| terminal.note(tr!(crate::chat_states::NOT_RESUMED_UNKNOWN), cx));
        }
        if let Some(new) = self.begin_resume(id, session.as_deref(), None, window, cx, |this, window, cx| this.begin_again_in_place(id, window, cx))
            && let Some(pane) = self.panes.get(&new)
        {
            pane.terminal.update(cx, |terminal, _| terminal.begins_anew());
        }
    }

    /// `Try again` on a Thread whose start never came up (it took too long, or its adapter could not be put on this computer): what this computer kept of the failed install
    /// of the agent's adapter and of the note that it began through `npx` is forgotten (`adapters::forget_failure_of_pane`), so that the press starts the install again and says
    /// what happens as it did the first time, and not a start that is held off for half an hour with its note kept quiet. Nothing for any other end, and nothing for a
    /// Thread on another computer, whose adapters are on that one.
    fn forget_adapter_failure(&self, id: PaneId, cx: &gpui_kit::App) {
        if self.machine.is_some() {
            return;
        }
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.read(cx)) else {
            return;
        };
        if !terminal.ended().is_some_and(|ended| ended.why.is_a_start()) {
            return;
        }
        if let Some(command) = terminal.chat_command() {
            crate::adapters::forget_failure_of_pane(&crate::adapters::Where::of_window_within(), command);
        }
    }

    /// Whether the Thread of the pane `id` is over (not one that did not open, which has its own way out) and its session, the one the band
    /// names or else the pane's, is known and was never written by its agent.
    fn ended_with_nothing_written(&self, id: PaneId, session: Option<&str>, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        let over = terminal.ended().is_some() && terminal.chat().is_some_and(|log| !crate::chat_states::did_not_open(log));
        if !over {
            return false;
        }
        let Some(switch) = self.switch_of(id, cx) else {
            return false;
        };
        // The adapter already opened this session. A missing local index
        // after a disconnect cannot establish that the Thread was empty.
        session.or(switch.session.as_deref()).is_some_and(|session| {
            !terminal.confirmed_return(session) && !self.session_written(id, &switch, session, cx)
        })
    }

    /// What a switch goes back to: the session of the pane when its agent has written it, else the newest that the agent wrote in its
    /// folder since it began and that nobody said (`sessions_not_the_screens`: not one that another pane of this window is in, not one that any Thread of it, a side's or a fork's,
    /// was in, and not a file that was made before the screen began), and none at all where another screen of the same agent stands in the
    /// same folder with no session named either (`has_rival`) or where the screen is one that nothing was sent into (`nothing_to_find`: an agent that keeps files). A Thread's session that was never
    /// written (nothing was said in it) is gone back to by no one, and the agent's own screen begins a new one, on a computer far away too, where the Thread is asked what it has said
    /// (`session_written`) because that computer keeps its own files, which are not looked into from here. Where nothing is found the other form begins anew (`Back::New`), and says so
    /// in the line that every new Thread of a switch has (`begins_anew_words`).
    ///
    /// The hooks of an agent name the session of its screen with its first word, not at its start: every card's `SessionStart` is a `Verdict::Clear`, and `hooks::with_session` gives
    /// a session only to a report that says something (`Verdict::Say`). So a screen with no session known is either one that nobody spoke in, which has no file, or one whose hooks
    /// are off or late, and the guess is for that one alone.
    fn back_of(&self, id: PaneId, switch: &Switch, cx: &gpui_kit::App) -> sessions::Back {
        sessions::back_to(
            switch.session.as_deref(),
            |session| self.session_written(id, switch, session, cx),
            || {
                let cwd = switch.cwd.as_deref().filter(|_| self.machine.is_none())?;
                if self.nothing_to_find(id, switch, cx) || self.has_rival(id, switch, cx) {
                    return None;
                }
                let program_began = self.panes.get(&id)?.terminal.read(cx).program_began();
                if switch.product.spec().asked_sessions.is_some()
                    && crate::asked::older_than_pane(&crate::config::data_dir(), switch.product.name(), cwd, program_began)
                {
                    return None;
                }
                // The agent began a moment before the pane noticed it, and a file is written as it begins; a file that was made before the program began is none of its own.
                let since = sessions::Since { written: program_began.checked_sub(SWITCH_FOUND_SLACK)?, made: program_began.checked_sub(sessions::MADE_SLACK) };
                sessions::live_here(switch.product, cwd, since, &self.sessions_not_the_screens(id, cx))
            },
        )
    }

    /// Whether the agent's own screen in pane `id` has no conversation of its own for the files to tell: nothing was sent into it (`screen_is_untouched`), so an agent that
    /// keeps its sessions in files has filed none (it writes its file with the first message), and the newest session in the folder is somebody else's: another tab's, an
    /// earlier conversation of this tab's, one begun outside Cursio. The guess took each of them for the screen's own and showed it in the
    /// Thread. A Thread is never one of these, and neither is a screen of an agent that is asked what it has (Cursor Agent, OpenCode): a session that it lists for the folder
    /// since the screen began is taken as the screen's, as `switching_cursor_and_opencode_terminal_panes_...` pins.
    fn nothing_to_find(&self, id: PaneId, switch: &Switch, cx: &gpui_kit::App) -> bool {
        switch.from == Form::Terminal && switch.product.spec().asked_sessions.is_none() && self.screen_is_untouched(id, cx)
    }

    /// The sessions that the guess of a screen's session leaves out: the ones that another pane of this window is in, and every one that a pane was told of (`sessions::said`): a
    /// Thread's own, a side's and a fork's among them, which the files cannot tell from the screen's, and the earlier sessions of this very tab. What the guess is for is the
    /// session that nobody said.
    fn sessions_not_the_screens(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<String> {
        let mut held: Vec<String> =
            self.panes.iter().filter(|(other, _)| **other != id).filter_map(|(_, pane)| pane.terminal.read(cx).session().map(str::to_string)).collect();
        held.extend(sessions::said_ids());
        held
    }

    /// Whether another pane of this window leaves the files unable to say whose conversation is whose in the folder of pane `id`: a screen of the same agent
    /// in that folder that nobody has named a session for, or a Thread of it that began anew from such a screen (it did not take the conversation its screen
    /// had, and that conversation is still among the files). Two screens of one agent in one folder write their conversations side by side, so the newest is as
    /// likely the other's as the pane's own, and a guess gave each Thread the conversation of the other with no word of it (`switch_states_tests`, cell 8).
    /// Where the hooks named the ids no one asks this.
    fn has_rival(&self, id: PaneId, switch: &Switch, cx: &gpui_kit::App) -> bool {
        let Some(cwd) = switch.cwd.as_deref() else {
            return false;
        };
        self.panes.iter().filter(|(other, _)| **other != id).any(|(other, pane)| {
            let terminal = pane.terminal.read(cx);
            if terminal.cwd.as_deref() != Some(cwd) {
                return false;
            }
            if terminal.began_anew() {
                return terminal.chat().is_none_or(|chat| sessions::Product::named(&chat.who) == Some(switch.product));
            }
            self.switch_of(*other, cx)
                .is_some_and(|theirs| theirs.from == Form::Terminal && theirs.product == switch.product && theirs.session.is_none())
        })
    }

    /// Whether the agent of a Thread has written `session`, so that its own screen can go on from it (`sessions::written_of`). Only the
    /// Thread's way out is asked: a Terminal's session is what the agent said itself, or what it was started to go back to. The files of a
    /// computer far away are not looked into from here, so a Thread there is asked what it knows itself: an agent files its session with the
    /// first message, and a Thread that nothing was said in (and that went back to no session) holds the id of one that does not exist, which
    /// the screen asked for it would answer with its own error and end (`claude --resume ID`, `No conversation found`), leaving the pane a
    /// shell. It begins anew there, as it does on this Mac. Where there is no folder to look in, as before.
    fn session_written(&self, id: PaneId, switch: &Switch, session: &str, cx: &gpui_kit::App) -> bool {
        match switch.cwd.as_deref() {
            Some(cwd) if self.machine.is_none() && switch.from == Form::Chat => sessions::written_here(switch.product, cwd, session),
            _ if self.machine.is_some() && switch.from == Form::Chat => {
                self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat()).is_none_or(super::carry_on::thread_spoken)
            }
            _ => true,
        }
    }

    /// What the pane `new`, which was just switched to the agent's own screen as a new session, says once that screen is up. It is said only
    /// where the screen really does begin anew (a session that was found, by the folder or by its id, is gone back to and nothing is said), and
    /// it says which of the two ways that is: nothing was asked in the Thread, so there is nothing to go back to (the old words said so for
    /// every case, and told a person whose Thread had thirteen lines that it was empty), or something was asked and the agent's files do not
    /// hold the session. It is the word of the other direction (`chat_states::anew_line`) for the other form, in the same plain words.
    /// It is the ONE voice for "the Thread had nothing written" (b707): the bridge of Cursor Agent finds the same fact out by another road (neither
    /// store holds the conversation) and says it in these words too (`cursor_bridge::release_for`), and the two are never said both (`join_says`).
    pub(super) fn begins_anew_words(agent: &str, asked: bool) -> String {
        if asked {
            tr_f!("{agent} could not find the earlier messages, so its screen starts a new one.", agent = agent)
        } else {
            tr_f!("This Thread has no messages yet, so {agent} starts empty.", agent = agent)
        }
    }

    /// What the screen that a Thread was switched to says of why it begins anew, for the reason that the press found (`switch_carry::at_press`): `begins_anew_words` for the two that stand on what
    /// the Thread had (nothing was asked in it, or something was and the agent's files do not hold it) and for what the files cannot tell apart; a sentence of its own where another screen of the
    /// agent stands in the folder, which cannot tell whose messages are whose. None where the earlier messages were found: a beginning is not there to be said.
    pub(super) fn begins_anew_because(agent: &str, why: crate::switch_timeline::Why) -> Option<String> {
        use crate::switch_timeline::Why as Cause;
        match why {
            Cause::Found => None,
            Cause::NothingAsked => Some(Self::begins_anew_words(agent, false)),
            Cause::Rival => Some(tr_f!("{agent} has another screen open in this folder, so it cannot tell which earlier messages were this Thread's, and its screen starts a new one.", agent = agent)),
            Cause::NoAnswerInTime | Cause::AgentSaidNone | Cause::FileMissing | Cause::Other => Some(Self::begins_anew_words(agent, true)),
        }
    }

    /// The agent that was just started in this pane goes back to `session`: the pane knows it from the first moment (see
    /// `Terminal::resumes`), as a pane that was switched does, so that its other form goes back to the same session even when the
    /// agent never says which one it is in.
    pub(super) fn pane_resumes(&mut self, id: PaneId, session: &str, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, _| terminal.resumes(session.to_string()));
        }
    }

    /// Another pane of this window (any tab, Terminal or Thread form) that has `session` open and has not ended (`session_at_work`), and the
    /// name of its tab as the strip calls it. The panes of the windows that hold an agent taken out of this one count (`agent_window.rs`), and so do the panes of the window that
    /// this one was made from, where this is such a window.
    pub(super) fn holder_of_session(&self, for_pane: PaneId, session: &str, cx: &gpui_kit::App) -> Option<crate::chat_states::Holder> {
        let wanted = session.trim();
        if wanted.is_empty() {
            return None;
        }
        self.own_holder_of_session(for_pane, wanted, cx)
            .or_else(|| self.moved_holder_of_session(wanted, None, cx))
            .or_else(|| self.home_holder_of_session(wanted, cx))
    }

    /// The panes of this window alone: another pane than `for_pane` that has `session` open and has not ended, and the name of its tab.
    pub(super) fn own_holder_of_session(&self, for_pane: PaneId, wanted: &str, cx: &gpui_kit::App) -> Option<crate::chat_states::Holder> {
        let titles = self.tab_titles(&self.agents(cx), cx);
        for (ix, tab) in self.tabs.iter().enumerate() {
            for leaf in self.float.panes(tab) {
                if leaf == for_pane || self.assistant_waits_for_tie(leaf) {
                    continue;
                }
                if self.panes.get(&leaf).is_some_and(|pane| Self::session_at_work(pane.terminal.read(cx)) == Some(wanted)) {
                    let name = titles.get(ix).cloned().unwrap_or_else(|| self.tab_label(ix, cx).0);
                    let tab = if name.trim().is_empty() { tr_f!("Tab {n}", n = ix + 1) } else { name };
                    return Some(crate::chat_states::Holder { pane: leaf, tab });
                }
            }
        }
        None
    }

    /// The session that the program in `terminal` is in while it is at work: the one its agent said, or the one the pane was started to go back
    /// to. A pane whose program is over (it exited, or a Thread's program is gone while the shell goes on) is in none: what it was in is an
    /// earlier session again, and nothing holds it (fix216, A596).
    pub(super) fn session_at_work(terminal: &crate::terminal::Terminal) -> Option<&str> {
        if terminal.exited.is_some() || terminal.ended().is_some() {
            return None;
        }
        terminal.session().map(str::trim).filter(|id| !id.is_empty())
    }

    /// The ids of the sessions whose whole talk a pane of this window carries above its own session (`Terminal::carried_sessions`: the Thread was continued there with another
    /// agent). The tab has what was said in them, so the lists of earlier sessions leave them out while it is open, whether or not its program is over (it shows what was said
    /// still), and offer them again when it is closed. An explicit way to one (`holder_of_session`, a link of a Thread) is not asked.
    pub(super) fn sessions_carried<'a>(&'a self, cx: &'a gpui_kit::App) -> Vec<&'a str> {
        self.panes.values().flat_map(|pane| pane.terminal.read(cx).carried_sessions().iter().map(String::as_str)).collect()
    }

    /// A chat as a window starts one, for a scripted run: a new pane whose shell is given `command` (`cursio acp ... -- agent`), in
    /// the place of the pane in front, as the palette starts an agent. A `cursio acp` that is typed by hand into a plain pane is no
    /// chat, on purpose (see `chat::Token`), so a script does not start one that way.
    pub fn start_chat_here(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
            let cwd = self.current_directory(cx);
            // A start that a person asks for, as the palette's is: the Thread is given the folders that its Project keeps (`project_roots.rs`).
            self.beginning_a_thread(|this| this.replace_pane(id, format!("{command}\r"), cwd, None, window, cx));
        }
    }

    /// What a person had half typed in the box of the agent's own screen in pane `id`, when the card of the agent knows that box
    /// (`VendorSpec::draft_frame`) and the screen is at it whole (`vendors::draft_frame::read_at`, with the place of the agent's cursor, which ends
    /// the words where the person's end). None for any other agent, a screen that shows a menu, a card or a turn, a pane that is scrolled back, and a
    /// box with no words of the person's in it.
    fn words_in_agents_box(&self, id: PaneId, product: sessions::Product, cx: &gpui_kit::App) -> Option<String> {
        let frame = product.spec().draft_frame_for(self.program_kind_for(product.spec()))?;
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let (screen, cursor) = terminal.screen_and_cursor_at_rest()?;
        crate::vendors::draft_frame::read_at(frame, &screen, usize::from(terminal.dimensions().0), Some(cursor))
    }

    /// Reads the agent's own screen in pane `id` for the refusal of the account that its card knows (`sign_in_refused`), before the pane is let go of: the agent is kept as one that asked to sign in
    /// and did not get it, and its card (the Thread's and the page of the agent in Settings) says why. Nothing is typed into the agent.
    fn read_refusal_on_screen(&self, id: PaneId, product: sessions::Product, cx: &gpui_kit::App) {
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let card = product.spec();
        if crate::sign_in_refused::look(card.id, &pane.terminal.read(cx).screen_text()) {
            self.refused_at_screen(card.display_name);
        }
    }

    /// `replace_pane` for a pane that is switched to the other form of its agent (and back from it): what is in the field of its Thread goes on
    /// with the pane (`ChatView::carry_draft`). The pane that takes its place has an id of its own, and a Thread that had nothing written to go
    /// back to comes back in a session of its own, so the keys that the draft was kept under would never be met again.
    pub(super) fn replace_for_switch(
        &mut self,
        id: PaneId,
        input: String,
        cwd: Option<PathBuf>,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        // What the person picked in the Thread (the model, how much it thinks) goes on with the pane too: the screen holds it, and the Thread that comes back is
        // asked for it (`fork_carry`; A635, A636). It is read before the pane is let go of, and a pane that is still opening hands over what it held.
        let picks = self.picks_to_carry(id, cx);
        let to_thread = agents::form_of(input.trim()) == Form::Chat;
        // A screen that goes to a Thread says what the person did on it since it began (the agent's own files, read before the pane is let go of), over what the Thread had.
        let picks = if to_thread { self.picks_seen_on_screen(id, picks, session.as_deref(), cwd.as_deref(), cx) } else { picks };
        // A Thread whose agent has an adapter that was started ahead takes it (`warm_watch.rs`): the line says so, and any line that is not the one it was held for is as it was.
        let input = if to_thread { self.warm_take(input, cwd.as_deref()) } else { input };
        let new = self.replace_pane(id, input, cwd, session, window, cx)?;
        let machine = self.machine.as_deref().unwrap_or("");
        // A pane that a restart made again has its words under its own number already: `Workspace::restore` moved them from the number the pane had before (`carry_drafts_of_a_restart`).
        ChatView::carry_draft(machine, id, new);
        // The words that the Thread left for its way back (`thread_at_once::keep_words`) go on with the pane in the same way.
        super::thread_at_once::hand_on(machine, id, new);
        if let Some(picks) = picks {
            self.keep_picks(new, picks, to_thread, window, cx);
        }
        Some(new)
    }

    /// A new pane, with `input` typed into its shell, in the place of this one: the same tab, the same room, the
    /// same neighbours, the same mark, and the keyboard where it was. The old one is ended.
    pub(super) fn replace_pane(
        &mut self,
        id: PaneId,
        input: String,
        cwd: Option<PathBuf>,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, id))?;
        let given_name = self.panes.get(&id).and_then(|pane| pane.given_name.clone());
        let (mark, project, dims, chat_command) = {
            let pane = self.panes.get(&id)?;
            let terminal = pane.terminal.read(cx);
            (pane.mark, pane.project.clone(), terminal.dimensions(), terminal.chat_command().map(str::to_string))
        };
        let old_parent = self.session.parent_pane(id);
        let children: Vec<PaneId> = self
            .panes
            .keys()
            .copied()
            .filter(|&child| child != id && self.session.parent_pane(child) == Some(id))
            .collect();
        let lookup = if session.is_none()
            && self.machine.is_none()
            && crate::agents::form_of(input.trim()) == crate::agents::Form::Chat
            && let Some(switch) = self
                .switch_of(id, cx)
                .filter(|switch| switch.from == Form::Terminal && switch.product.spec().asked_sessions.is_some())
                // What an agent that is asked says it has cannot tell which conversation is this screen's where another screen of it stands in the folder.
                .filter(|switch| !self.has_rival(id, switch, cx))
            && let Some(lookup_cwd) = cwd.clone().or(switch.cwd)
            && let Some(since) = self
                .panes
                .get(&id)
                .and_then(|pane| pane.terminal.read(cx).program_began().checked_sub(SWITCH_FOUND_SLACK))
        {
            Some((switch.product, lookup_cwd, since, self.sessions_not_the_screens(id, cx)))
        } else {
            None
        };
        // Cursor Agent's two forms keep a conversation in two stores: what is needed to take it over is read from the old pane while it is
        // there (`cursor_bridge`), and a pane that goes back to a session is held until the copy is made.
        let bridging = self.bridging_for(id, &input, cwd.as_ref(), cx);
        let bridge_now = bridging.as_ref().zip(session.as_deref()).and_then(|(bridging, session)| bridging.job_for(session));
        // omp keeps a conversation in one file that one program writes at a time: the form that comes waits for the one that goes to be gone (`omp_end_wait`).
        let omp_ending = if lookup.is_none() && bridge_now.is_none() { self.omp_to_wait_for(id, &input, session.as_deref(), cx) } else { Vec::new() };
        // The other form runs in the folder the conversation is filed under, also where the old pane did not know its own.
        let cwd = cwd.or_else(|| bridging.as_ref().and_then(|bridging| bridging.folder().cloned()));
        // The old one goes first: a session is not to be in two agents at once, and its children stay running under the
        // pane that takes its place.
        super::panes::forget_pane_hud(&self.hud_key(id));
        self.idle_pane_gone(id);
        // The Thread that goes may have asked its agent to be signed in: the window remembers it, as it does for a tab that is closed (`sign_in_memory.rs`).
        self.look_for_sign_in(id, cx);
        // The prompt bar of the old pane goes with its view, and the pause that was to write its last words goes with the bar (`keep_prompt_words_of`).
        self.keep_prompt_words_of(id, cx);
        if let Some(old_pane) = self.panes.remove(&id)
            && let Some(chat) = &old_pane.chat
        {
            chat.read(cx).draft_save_now(cx);
        }
        let new = self.spawn_pane(cwd, Some(input), window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.given_name = given_name;
            created.project = project;
            created.terminal.update(cx, |terminal, _| {
                terminal.copy_dimensions(dims);
                terminal.remember_chat_command(chat_command);
                // It goes back to a session that is known, and the pane knows it before the agent says so: the way back
                // to the other form is there from the first moment.
                if let Some(session) = session {
                    terminal.resumes(session);
                }
                if lookup.is_some() || bridge_now.is_some() || !omp_ending.is_empty() {
                    terminal.hold_for_switch_lookup();
                }
                // The held pane says what it is waiting for where the wait is the agent's answer (up to the ceiling), and not the copy of a conversation or the end of a program.
                if lookup.is_some() {
                    terminal.finds_the_conversation();
                }
            });
        }
        self.swap_in_pane(id, new, ix, old_parent, children, window, cx);
        if let Some((product, lookup_cwd, since, held)) = lookup {
            self.lookup_switched_session(new, product, lookup_cwd, since, held, bridging, cx);
        } else if let (Some(bridging), Some(job)) = (bridging, bridge_now) {
            self.bridge_switched_pane(new, bridging, job, cx);
        } else if !omp_ending.is_empty() {
            self.release_when_omp_is_gone(new, omp_ending, cx);
        }
        cx.notify();
        Some(new)
    }

    /// The pane `new`, which is a pane of the window already, takes the place of the pane `id` in the tab at `ix`: the server ends the old one and keeps its children running under the new,
    /// the rail's links follow, the tab's tree and its floats name the new pane, and the keyboard is where it was. `old_parent` and `children` are the links of `id`, read before it went.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn swap_in_pane(
        &mut self,
        id: PaneId,
        new: PaneId,
        ix: usize,
        old_parent: Option<PaneId>,
        children: Vec<PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.session.replace_pane(id, new);
        if let Some(parent) = old_parent {
            rail::set_parent(&(self.machine.clone(), new), Some((self.machine.clone(), parent)));
        }
        for child in children {
            rail::set_parent(&(self.machine.clone(), child), Some((self.machine.clone(), new)));
        }
        rail::set_parent(&(self.machine.clone(), id), None);
        let tab = &mut self.tabs[ix];
        tab.root.replace(id, new);
        self.float.replace(tab.id, id, new);
        if tab.focused == id {
            tab.focused = new;
        }
        self.card_moved(id, new);
        self.isolation_moved(id, new);
        self.hand_off_moved(id, new);
        self.close_peek(window, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        // The layout names the pane that took the place at once, and not after the moment that it waits before it is written: a window that is gone before then (it was killed, or it crashed) would leave
        // the layout of before, which names a pane that the server has ended, so that on the next start the pane that replaced it would come back at the end of the row and the tab in front would be another.
        self.save_soon(cx);
    }

    /// Refreshes `session/list` in the background (up to [`crate::asked::WITHIN_SWITCH`]) when a Terminal pane of an agent
    /// whose sessions live in `VendorSpec::asked_sessions` is switched to a Thread without a known session, and then releases
    /// the held pane either resuming the discovered session or starting a new Thread. Where the pane is Cursor Agent's, the session that
    /// was found is first brought to the store of the form that opens (`cursor_bridge`).
    #[allow(clippy::too_many_arguments)]
    fn lookup_switched_session(
        &mut self,
        id: PaneId,
        product: sessions::Product,
        cwd: PathBuf,
        since: std::time::SystemTime,
        held: Vec<String>,
        bridging: Option<super::cursor_bridge::Bridging>,
        cx: &mut Context<Self>,
    ) {
        let recorded = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).chat_command().map(str::to_string));
        let asker = self
            .chat_command_for(product, recorded.as_deref(), None)
            .and_then(|chat| crate::asked::asker_of(product.name(), &chat));
        let dir = crate::config::data_dir();
        let folder = cwd.clone();
        let kept = bridging.clone();
        // Read here, on the window's own thread: the wait ends when the agent has answered, or has ended, and this is only how long an agent that says nothing is waited for.
        let ceiling = lookup_ceiling();
        cx.spawn(async move |this, cx| {
            let (found, bridged, unanswered) = cx
                .background_executor()
                .spawn(async move {
                    // An agent that ended, would not start or said nothing before the ceiling has said NOTHING of the screen's conversation, which is not the same as saying that it has none
                    // (`asked::keep` makes the answer of an agent that does not list its sessions an empty list, and that is no `Err`): the Thread that begins anew tells which of the two it was.
                    let unanswered = asker.as_ref().is_some_and(|asker| crate::asked::refresh_direct(&dir, &cwd, asker, ceiling).is_err());
                    let found = sessions::live_of(product, None, &dir, &cwd, since, &held);
                    // The session that was found is brought to the store of the form that opens, once the old program has ended.
                    let bridged = found.as_ref().zip(bridging.as_ref()).and_then(|(past, bridging)| bridging.job_for(&past.id)).map(|job| job.run());
                    (found, bridged, unanswered)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // The Thread that the pane goes back to is given the tools of the folder it is in, as a new one is (its agent's own level where the person set one).
                let resume_input = found.as_ref().and_then(|past| {
                    this.chat_command_for(product, recorded.as_deref(), Some(&past.id))
                        .map(|cmd| format!("{}\r", crate::agents::with_chat_tools(&cmd, this.tools_for_line(Some(&folder), &cmd))))
                });
                let session = found.map(|past| past.id);
                // The screen that the pane goes back to is started with what the Thread had picked, as the one that was left is (`Product::terminal_with`).
                let picks = this.picks_to_carry(id, cx).map(|picks| picks.settings).unwrap_or_default();
                let line = session.as_deref().and_then(|session| this.terminal_line_for(product, Some(session), &picks, Some(folder.as_path())));
                let Some(pane) = this.panes.get_mut(&id) else {
                    return;
                };
                if let Some(id) = session.as_deref()
                    && let Some(back) = pane.switching.as_mut().and_then(|switching| switching.back.as_mut())
                    && let Some(command) = line
                {
                    back.command = command;
                    back.session = Some(id.to_string());
                }
                if let Some((outcome, bridging)) = bridged.zip(kept) {
                    this.release_after_bridge(id, &outcome, &bridging, resume_input, session, cx);
                    return;
                }
                // What the agent said is what the file of starts says of the earlier messages (a screen that nothing was sent into is a plain new Thread, and the press said all there is).
                if let Some((carried, why)) = switch_carry::after_lookup(session.is_some(), unanswered, pane.terminal.read(cx).began_anew()) {
                    Self::note_carry(id, carried, why);
                }
                pane.terminal.update(cx, |terminal, cx| {
                    if unanswered && session.is_none() {
                        terminal.lookup_unanswered();
                    } else if session.is_none() {
                        // It answered and named none: the Thread says that, and not that it could not find the messages (`chat_states::anew_because`).
                        terminal.says_why_anew(crate::switch_timeline::Why::AgentSaidNone);
                    }
                    terminal.finish_switch_lookup(resume_input, session, cx);
                });
                cx.notify();
            });
        })
        .detach();
    }
}

/// How long before the pane noticed the agent that its files may have been written: the time that is looked back from.
const SWITCH_FOUND_SLACK: Duration = Duration::from_secs(5);

#[cfg(test)]
thread_local! {
    /// What a test says the ceiling of the lookup is, on its own thread (`lookup_ceiling`): an agent that never answers cannot be waited for twenty seconds in a test.
    static TEST_CEILING: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// How long the lookup of a switch waits at the most for the agent to say which conversation the screen was in: `asked::WITHIN_SWITCH`, the same in the app and in
/// a test. A test that has to see the wait run out says a shorter time of its own (`ceiling_for_test`) and never changes the value of the app.
fn lookup_ceiling() -> Duration {
    #[cfg(test)]
    if let Some(within) = TEST_CEILING.with(std::cell::Cell::get) {
        return within;
    }
    crate::asked::WITHIN_SWITCH
}

/// The ceiling of the lookup is `within` on this test's thread until the guard is dropped. The tests that say it (`switch_lookup_slow_tests`) stand for a Unix, so it is here only where
/// they are: in a test build of another system it would be a function that nothing calls.
#[cfg(all(test, unix))]
fn ceiling_for_test(within: Duration) -> CeilingGuard {
    CeilingGuard(TEST_CEILING.with(|slot| slot.replace(Some(within))))
}

#[cfg(all(test, unix))]
struct CeilingGuard(Option<Duration>);

#[cfg(all(test, unix))]
impl Drop for CeilingGuard {
    fn drop(&mut self) {
        TEST_CEILING.with(|slot| slot.set(self.0.take()));
    }
}

/// The agent that is in front in a pane that tells no conversation, when it is one that has two forms (see
/// `sessions::Product`): the program that runs (`claude`, `omp`, `cursor-agent`, `opencode`: the name it was started by, which
/// is not that of the interpreter that runs it), or else the name that the agent gave itself in what it reported.
fn agent_in_front(process: Option<&str>, said: Option<&str>) -> Option<crate::sessions::Product> {
    use crate::sessions::Product;
    process.and_then(Product::named).or_else(|| said.and_then(Product::named))
}

/// The agent in a pane and the form it is in (`Form::Chat` when `cursio acp` tells a conversation, `Form::Terminal` when the
/// agent runs on its own screen), only when the agent has both forms (`sessions::Product`) and the pane has not exited or lost
/// its connection. A chat-only agent (GitHub Copilot, a custom ACP server: no `Product`) has no terminal form of its own, so `None` is
/// returned and the header shows no switch. An agent that is a `Product` is returned whether or not its screen is there to go to (the
/// hand-off and settings doors read the same agent); the door to the screen is `Switch::goes_to`'s, which takes it away where the agent
/// has none (dsh with no `tui` profile, and any dsh on another computer), by the same `None` that a chat-only agent has.
pub(super) fn switchable_form(
    exited: bool,
    lost_or_reconnecting: bool,
    chat_who: Option<&str>,
    process: Option<&str>,
    said: Option<&str>,
) -> Option<(crate::sessions::Product, Form)> {
    use crate::sessions::Product;
    if exited || lost_or_reconnecting {
        return None;
    }
    match chat_who {
        Some(who) => Some((Product::named(who)?, Form::Chat)),
        None => Some((agent_in_front(process, said)?, Form::Terminal)),
    }
}

/// Whether the pane header (and its overflow menu) should show the switch between the thread and the screen.
pub(super) fn shows_form_switch(switch_to: Option<Form>) -> bool {
    switch_to.is_some()
}

impl Switch {
    /// The form that the switch of the pane goes to, when there is one to go to: the other form, except that the agent's own screen is only
    /// there where the agent has one (`Product::has_screen`; `local` is whether the pane runs on this computer). A dsh Thread with no `tui`
    /// profile has no door to a screen, as an agent that has no screen has none: the pane's head, its menu and the palette all ask this.
    fn goes_to(&self, local: bool) -> Option<Form> {
        form_gone_to(self.from, || self.product.has_screen(local))
    }
}

/// The form the switch goes to from `from`, where `screen` says whether the agent has its own screen where its pane runs: asked only when
/// the screen is where the switch goes, so that a Terminal pane (on its way to the Thread) never looks at the disk.
fn form_gone_to(from: Form, screen: impl FnOnce() -> bool) -> Option<Form> {
    let to = from.other();
    (to != Form::Terminal || screen()).then_some(to)
}

/// The messages that the agent of a Thread holds in its own queue, as the words and the files of each in the order they were sent: the rows of the Thread that wait for their turn
/// (`chat::Item::User` with `queued`). None for a pane that is no Thread.
pub(super) fn waiting_messages_of(terminal: &crate::terminal::Terminal) -> Vec<(String, Vec<String>)> {
    let Some(log) = terminal.chat() else { return Vec::new() };
    log.items
        .iter()
        .filter_map(|item| match item {
            crate::chat::Item::User { text, queued: true, files } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

/// What the pane says when the Terminal of an agent is asked for where it has none (`Product::has_screen`): why, and what there is. The
/// press types nothing.
fn no_screen_words(product: sessions::Product, local: bool) -> String {
    let name = product.name();
    if local {
        tr_f!("{name} has no Terminal here: its {profile} profile is not made.", profile = crate::vendors::dsh::SCREEN_PROFILE, name = name)
    } else {
        tr_f!("Cursio opens only the Thread of {name} on another Computer.", name = name)
    }
}

/// Why a press of the switch that `press_of_switch` took for nothing has nothing to switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CannotSwitch {
    /// No agent that has both a Thread and a Terminal is in the pane (or the pane is over, or its Computer is not answering).
    NoAgent,
    /// The agent is in the pane and has no Terminal where the pane runs (`Product::has_screen`).
    NoScreen(sessions::Product),
}

/// Whether a press that did nothing owes the person a line, and which. It owes none to the second click of a double click or to a press that comes while a form opens (the card is
/// there to be looked at, and `press_of_switch` has what such a press does), and none to a press that was drawn for another form than the one on offer: that press is out of date,
/// and the pane is as it should be.
fn why_it_cannot_switch(switch: Option<&Switch>, available: Option<Form>, flight: Option<Flight>, repeated: bool) -> Option<CannotSwitch> {
    if repeated || flight.is_some() {
        return None;
    }
    match switch {
        None => Some(CannotSwitch::NoAgent),
        Some(switch) if available.is_none() => Some(CannotSwitch::NoScreen(switch.product)),
        Some(_) => None,
    }
}

/// What the pane says when its switch is pressed and no agent is in it that has both a Thread and a Terminal: the agent by its name where the pane's Thread tells one that has no Terminal
/// (a Copilot, any ACP server of the person's own), else why the pane has none. One quiet line, in the words of the window and not of the code.
fn no_agent_words(exited: bool, lost: bool, thread_of: Option<&str>) -> String {
    if exited {
        tr!("This pane's program has ended: there is no Thread or Terminal to show.").to_string()
    } else if lost {
        tr!("This pane's Computer is not answering: there is no Thread or Terminal to show yet.").to_string()
    } else if let Some(agent) = thread_of {
        tr_f!("{agent} has no Terminal of its own to show.", agent = agent)
    } else {
        tr!("No agent in this pane has both a Thread and a Terminal to show.").to_string()
    }
}

/// What the pane says when the other form of its agent cannot be started, because no line can be made for it: the agent by its name, and the form that it cannot show what is in the pane in.
fn no_line_words(product: sessions::Product, to: Form) -> String {
    let agent = product.name();
    match to {
        Form::Chat => tr_f!("{agent} has no way to show this Terminal as a Thread.", agent = agent),
        Form::Terminal => tr_f!("{agent} has no way to show this Thread in its Terminal.", agent = agent),
    }
}

/// What the pane says when the messages that wait in its Thread cannot be kept for a switch of form (`Workspace::keep_waiting_before_switch`): the Thread stays as it is, and the next press asks again.
fn not_kept_words(why: &crate::scrollsave::NotKept) -> String {
    match why {
        crate::scrollsave::NotKept::TooMuch => tr!("The messages that wait and what is written are more than a draft holds, so the Thread stays as it is.").to_string(),
        crate::scrollsave::NotKept::Failed(error) => tr_f!("The messages that wait could not be kept ({why}), so the Thread stays as it is.", why = crate::io_words::why(error)),
    }
}

/// How long the screen of an agent whose hooks say it works must have printed nothing before a refusal printed on it ends that work (`Workspace::turn_was_refused`): a turn goes on printing,
/// and this is more than the pause between two of its lines.
const REFUSED_QUIET: Duration = Duration::from_secs(2);

/// What the pane says, in the voice of its other notes, when the switch is pressed while a form is opening that cannot be turned back.
const STILL_OPENING: &str = tr_const!("Still opening. Give it a moment.");
/// What the switch says of itself while that is so: it is dimmed, and its tip is the short form of the note.
pub(super) const STILL_OPENING_TIP: &str = tr_const!("Still opening");

/// What a press of the switch does. `press_of_switch` is the one place that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    /// Nothing is done: the agent has no other form, the press was drawn for another form than the one on offer, or it is the second click of a
    /// double click, or comes before the card has come in. The first of these is said to the person in one line (`why_it_cannot_switch`); the rest stay quiet.
    Nothing,
    /// The agent is put in its other form (and asked once first, when it is at work).
    Switch,
    /// The form that is opening is let go of, and the form the pane came from is opened again, at its session (and asked once first, when
    /// the form that is opening is itself at work).
    GoBack,
    /// A form is opening and the one it came from cannot be opened again: a quiet note says that it is still on its way.
    StillOpening,
}

/// A switch that is on its way, as a press of the switch sees it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Flight {
    /// The form that is being opened.
    pub(super) opening: Form,
    /// How long ago the press was that began it.
    pub(super) age: Duration,
    /// Whether the form it came from can be opened again (`Switching::back`).
    pub(super) way_back: bool,
    /// Whether the pane ended before the form was up: it is not on its way any more, and the card says so.
    pub(super) ended: bool,
}

impl Flight {
    /// Whether the switch of the pane is dimmed meanwhile: it is where a press cannot go back.
    pub(super) fn dims_the_switch(&self) -> bool {
        !self.way_back
    }

    /// Whether the switch (its tip, its line in the pane's menu) says that the form is still opening: no way back, and the pane is
    /// not over (the card says what happened to it).
    pub(super) fn says_still_opening(&self) -> bool {
        !self.way_back && !self.ended
    }
}

/// What a press of the switch does. `available` is the form the agent in the pane goes to when nothing is on its way, `flight` the
/// switch that is on its way, if one is, `requested` the form the press was drawn for (`None` for one that names none), and `repeated`
/// whether it is the second click of a double click or a repeat of a held key.
///
/// With nothing on its way the agent goes to its other form, when it has one and the press asked for that one. With a switch on its way
/// the press is the person's answer to the card they are looking at, and goes back to the form they came from: unless it is a repeat of
/// the press that began the switch (the second click of a double click, anything inside the time the card takes to come in), or asks for
/// the form that is being opened, which is a press drawn before the switch began. With no way back the press only says that it is still
/// opening: it is never taken for nothing, except where the pane ended, which the card says and a note would contradict.
pub(super) fn press_of_switch(available: Option<Form>, flight: Option<Flight>, requested: Option<Form>, repeated: bool) -> Press {
    let Some(flight) = flight else {
        return match available {
            Some(to) if requested.is_none_or(|want| want == to) => Press::Switch,
            _ => Press::Nothing,
        };
    };
    if repeated || flight.age < switch_cover::COMES_IN || requested == Some(flight.opening) {
        return Press::Nothing;
    }
    match (flight.way_back, flight.ended) {
        (true, _) => Press::GoBack,
        (false, false) => Press::StillOpening,
        (false, true) => Press::Nothing,
    }
}

/// Whose Thread a line starts: the agent that its `--name` says, where that names one that is known (`Product::named`, the name the rail has for it), and else the agent
/// whose program the line runs after its `--` (`vendors::by_binary`: the program itself, or the package that a launcher such as `npx` is told to run). None where the line
/// names nothing that is known.
fn product_of_line(line: &str) -> Option<sessions::Product> {
    let runs = |word: &str| crate::vendors::by_binary(word).and_then(|vendor| sessions::Product::try_from(vendor).ok());
    crate::chat_states::who_of_command(line).and_then(|who| sessions::Product::named(agents::plain(&who))).or_else(|| {
        let tail = agents::acp_command_of(line)?;
        crate::os_exec::program_of(tail).and_then(runs).or_else(|| tail.split_whitespace().skip(1).find(|word| !word.starts_with('-')).and_then(runs))
    })
}

/// What is typed in a shell to start or resume a conversation of `product`: the pane's own recorded chat command first (where it is the line of this agent: a pane that
/// went on with another one still holds the line of the one before, which starts the wrong agent), then the configured `[[agent]]` in `candidates`, and `Product::chat`
/// when neither names one.
pub(super) fn chat_command_for_product(
    product: sessions::Product,
    recorded: Option<&str>,
    candidates: &[Agent],
    session: Option<&str>,
) -> Option<String> {
    if let Some(id) = session {
        product.resume(id)?;
    }
    let configured = || {
        candidates
            .iter()
            .rev()
            .filter(|agent| sessions::Product::named(agents::plain(&agent.name)) == Some(product))
            .find_map(|agent| {
                agents::fresh_chat_command(&agent.command)
                    .or_else(|| agent.twin.as_deref().and_then(agents::fresh_chat_command))
            })
    };
    let base = recorded
        .filter(|line| product_of_line(line) == Some(product))
        .and_then(agents::fresh_chat_command)
        .or_else(configured)
        .or_else(|| product.chat(None))?;
    match session {
        Some(id) => crate::asked::resume_command(&base, id),
        None => Some(base),
    }
}

/// The line that began the Thread of `product` in a pane, as it is begun again (`Resume Thread`): the line that the window has of the pane (`Terminal::chat_command`), where it is this agent's, and
/// no other. `chat_command_for_product` is for the agent and not for its Thread: where the pane has no line, or holds the line of another agent, it falls back on the agent's configured line and on its
/// own program, and a Thread that had another adapter, other words and fewer tools is not begun again by those, for a retry never gives a Thread more than it was given. None says that the line is not
/// known, and the Thread says so (`NOT_RESUMED_UNKNOWN`) and begins nothing.
pub(super) fn exact_chat_command(product: sessions::Product, recorded: Option<&str>) -> Option<String> {
    recorded.filter(|line| product_of_line(line) == Some(product)).and_then(agents::fresh_chat_command)
}

/// The one button of the pane's head that switches between the thread and the screen. It shows the place it GOES TO, as a button does:
/// the speech bubble in a terminal pane, the prompt in its box in a thread pane (both on the same grid: `assets::TERMINAL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SwitchButton {
    /// The form it goes to.
    pub to: Form,
    /// The picture of that place (a path of the assets).
    pub picture: &'static str,
    /// What it says when it is rested on, with the key of the switch beside it (`switch-form`, `⌃⌘T`: `build133` t5 gave it one, and `⌘J` is
    /// "next tab that needs you", which it is not).
    pub tip: &'static str,
    /// What a script calls it before the number of the pane: `pane-chat` goes to the thread, `pane-term` goes to the terminal.
    pub probe: &'static str,
    /// What the button of the other form is called: it is not drawn while this one is, so a script that looks for it finds nothing.
    pub other_probe: &'static str,
}

/// The button of a pane that shows the thread (`shows_chat`) or the screen.
pub(super) fn switch_button(shows_chat: bool) -> SwitchButton {
    if shows_chat {
        SwitchButton { to: Form::Terminal, picture: assets::TERMINAL, tip: tr!("Show Terminal"), probe: "pane-term", other_probe: "pane-chat" }
    } else {
        SwitchButton { to: Form::Chat, picture: assets::CHAT, tip: tr!("Show Thread"), probe: "pane-chat", other_probe: "pane-term" }
    }
}

#[cfg(test)]
#[path = "forms_dsh_tests.rs"]
mod forms_dsh_tests;

// The pane's recorded Thread line is taken only where it is the line of the agent that is asked for.
#[cfg(test)]
#[path = "forms_recorded_line_tests.rs"]
mod forms_recorded_line_tests;

// The way back from the agent's own screen to its Thread is there for every agent that has a Thread, whatever its launcher is.
#[cfg(test)]
#[path = "switch_back_everywhere_tests.rs"]
mod switch_back_everywhere_tests;

// What a press says it carried of the earlier messages, for the file of starts, and why (his A1137e, «я хочу по всем агентам рабочее»).
#[path = "switch_carry.rs"]
mod switch_carry;

// The agent of a screen is asked which messages it has before the press of `Show Thread`, so that the press goes at once (his A1137e, backlog b4250).
#[path = "switch_ahead.rs"]
mod switch_ahead;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_carry_tests.rs"]
mod switch_carry_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_anew_words_tests.rs"]
mod switch_anew_words_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_unwritten_tests.rs"]
mod switch_unwritten_tests;

// The way back from the agent's own screen never takes a file that is not the Thread's: not a side's or a fork's, not the tab's earlier session.
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_guess_tests.rs"]
mod switch_guess_tests;

// The press of `Show Thread` on a screen waits for the agent to say which conversation the screen was in, as long as it takes it up to the ceiling (his A1135b).
// Its stand-in agents are shell scripts, so the file is for a Unix.
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_lookup_slow_tests.rs"]
mod switch_lookup_slow_tests;

// Every agent that is asked for its sessions, from its own screen to the conversation that it names after it is asked (his A1135b).
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_lookup_table_tests.rs"]
mod switch_lookup_table_tests;

// The same lookup case by case for each of them: named at once, none, silent, a rival, no list at all (his A1137e, «я хочу по всем агентам рабочее»).
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_every_card_tests.rs"]
mod switch_every_card_tests;

// The ask ahead of the press: when it is made, when it is not, and what the press finds. Its stand-in agents are shell scripts, so the file is for a Unix.
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_ahead_tests.rs"]
mod switch_ahead_tests;

// A Thread that went on with another agent and was not spoken to since keeps its rows over a trip to the agent's own screen and back.
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_trip_rows_tests.rs"]
mod switch_trip_rows_tests;

// `Resume Thread` of an omp that died in a turn offers `Continue where it stopped` in the Thread that takes its place (`build156`, D5).
#[cfg(all(test, feature = "offscreen"))]
#[path = "continue_where_resume_tests.rs"]
mod continue_where_resume_tests;

// The band of a Thread whose folder is gone says so, and `Resume Thread` starts the agent in that folder and not in the one the shell in front of it stands in (b2246).
#[cfg(all(test, feature = "offscreen"))]
#[path = "folder_gone_card_tests.rs"]
mod folder_gone_card_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_draft_tests.rs"]
mod switch_draft_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_matrix_tests.rs"]
mod switch_matrix_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_words_tests.rs"]
mod switch_words_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_failed_tests.rs"]
mod switch_failed_tests;

// The tab of a first Thread whose adapter could not be put on the computer: the agent's own screen and the way out are there for every cause (`pack_adapter_first_start_offline_1203`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "start_failed_tests.rs"]
mod start_failed_tests;

// A screen that sent no line (nothing typed, or words in its box and no Return) goes to a plain new Thread and says nothing of an earlier session (`fix231`, A619; `fix238`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_fresh_screen_tests.rs"]
mod switch_fresh_screen_tests;

// Every state of the switch that a person reaches, for each of the seven agents, run as one table (`pack_screen_thread_states_a`, A623).
// Its cells start the stand-in agents that are shell scripts, so the file is for a Unix, as the cells of its table are: a Windows has no table to run.
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_states_tests.rs"]
mod switch_states_tests;

// The picks of a Thread (model, effort) go with it to the agent's own screen and back (`build176_switch_keeps_the_picks`, s1; A635, A636).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picks_tests.rs"]
mod switch_picks_tests;
// What the tab says and what the bar holds when a Thread comes back from the agent's own screen.
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_back_tab_chips_tests.rs"]
mod switch_back_tab_chips_tests;
// A Thread that is started again from an earlier message (Send of the edit box, the arrow of a turn) keeps the options its person chose (his A1037f, 2026-11-20).
#[cfg(all(test, feature = "offscreen"))]
#[path = "restart_picks_tests.rs"]
mod restart_picks_tests;
// A Thread of Claude Code or Codex that is taken back to before a message, or forked at an earlier turn, forks the agent's own session at its last answer before the cut.
#[cfg(all(test, feature = "offscreen"))]
#[path = "fork_at_window_tests.rs"]
mod fork_at_window_tests;
// A fork that the agent would not make: its tab says so and asks again for the same fork, and the Thread it was made of offers a summary where the agent has no method for the fork.
#[cfg(all(test, feature = "offscreen"))]
#[path = "fork_refused_window_tests.rs"]
mod fork_refused_window_tests;
// The messages that waited in the queue of a Thread that is started again from an earlier message (the arrow, Send of the edit box) come back in the field of the Thread that takes its place.
#[cfg(all(test, feature = "offscreen"))]
#[path = "restart_waiting_tests.rs"]
mod restart_waiting_tests;

// What a person set on the agent's own screen is what the Thread shows when it comes back.
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picks_found_tests.rs"]
mod switch_picks_found_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picks_files_tests.rs"]
mod switch_picks_files_tests;
// The same for Cursor Agent (the chat's store and the config its menu writes).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picks_cursor_tests.rs"]
mod switch_picks_cursor_tests;
// A mode or a level chosen on the screen before the agent's first message is in no file: the screen's own words say it (Cursor Agent's foot line, OpenCode's prompt box, the rows of Claude Code's and
// Codex's new screens). The agent that is asked what it has is a shell script, so the file, which holds the tests of all four, is for a Unix.
#[cfg(all(test, feature = "offscreen", unix))]
#[path = "switch_picks_footer_tests.rs"]
mod switch_picks_footer_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_rows_tests.rs"]
mod switch_rows_tests;
// A window that comes back over a layout that a start cut short left: the Thread that the server never started, the panes it never had, and the Thread that is still starting (`Workspace::restore`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "unstarted_panes_tests.rs"]
mod unstarted_panes_tests;
// The Thread's last picture while a switch to the agent's own screen is on its way (`build226`, `switch_picture.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picture_tests.rs"]
mod switch_picture_tests;
// The wait of a switch, said in the head of the pane and laid over nothing (`design45`, `switch_wait.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_wait_tests.rs"]
mod switch_wait_tests;
// A file that every copy of an agent shares is no record of one screen (`build221`, question 1).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_picks_shared_tests.rs"]
mod switch_picks_shared_tests;
// What a switch does with the messages that wait for their turn when it breaks the turn off (`build221`, question 2).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_at_work_tests.rs"]
mod switch_at_work_tests;
// A press of the switch while the form it made is still on its way, by the held key as by the icon (`build221`, question 3).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_twice_tests.rs"]
mod switch_twice_tests;
// A folder that is gone, and an agent with no models (`build221`, question 4).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_ways_to_fail_tests.rs"]
mod switch_ways_to_fail_tests;
// A program that stopped at once while the window still had it in front: the card says that the start failed (`terminal_screen_is_up`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_stale_program_tests.rs"]
mod switch_stale_program_tests;
// A window that is closed or a server that starts again in the middle of a switch (`build221`, question 5).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_quit_tests.rs"]
mod switch_quit_tests;
// Thread, screen, Thread, screen, Thread: the last choice wins in every direction (`build221`, question 6).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_three_tests.rs"]
mod switch_three_tests;
// A screen on another computer, whose picks are not read here (`build221`, question 7).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_remote_tests.rs"]
mod switch_remote_tests;
// What a switch knew of how its form began, said by the card of a form that never came up (a failure, or a wait that was given up).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_cover_says_tests.rs"]
mod switch_cover_says_tests;
// The card of a start that failed names what the program said last, where the pane's shell marks its commands.
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_cover_reason_tests.rs"]
mod switch_cover_reason_tests;
// A Thread saved in the middle of the switch from the screen comes back with the picks that were still being asked of it, on both ways of restoring (a new server, and the same one).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_thread_picks_tests.rs"]
mod switch_thread_picks_tests;
// The words of the Threads of a window that was closed come back each in its own Thread, whichever comes up first, when the new server's numbers cross the old ones (`build258`, F7's other way).
#[cfg(all(test, feature = "offscreen"))]
#[path = "restart_drafts_tests.rs"]
mod restart_drafts_tests;
// A window that attaches to a Thread that the server kept running goes on with the line that began it, so that a later start can bring a custom agent's Thread back.
#[cfg(all(test, feature = "offscreen"))]
#[path = "adopted_line_tests.rs"]
mod adopted_line_tests;
// A Thread is begun again by the line that began it, with its custom adapter, its words and its tools, and where the window does not have that line (a server began the Thread) it begins nothing and says so, and never by the agent's configured line or its own program.
#[cfg(all(test, feature = "offscreen"))]
#[path = "resume_line_tests.rs"]
mod resume_line_tests;
// A Thread that comes back from the agent's own screen over a record that is not read shows the words it left as its rows, and not as old words (b2528).
#[cfg(all(test, feature = "offscreen"))]
#[path = "thread_at_once_whole_tests.rs"]
mod thread_at_once_whole_tests;
// The words that a Thread leaves for its way back from the agent's own screen are its own: by computer, session and pane, two Threads in one session and one id on two computers included.
#[cfg(all(test, feature = "offscreen"))]
#[path = "thread_at_once_panes_tests.rs"]
mod thread_at_once_panes_tests;
// A Thread of Droid that comes back from Droid's own screen says that Cursio's tools are back, where a line was sent on that screen (`switch_tools::given_back`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_tools_back_window_tests.rs"]
mod switch_tools_back_window_tests;
// The Thread of an agent that a person typed in a Terminal pane is offered in the same pane as one quiet line with one button (`thread_offer`, b1588).
#[cfg(all(test, feature = "offscreen"))]
#[path = "thread_offer_tests.rs"]
mod thread_offer_tests;

// A press of the switch that cannot switch says why, in one quiet line: no agent in the pane, and no line to start the other form with (his A1132b).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_says_why_tests.rs"]
mod switch_says_why_tests;

// A screen whose turn was refused is not at work: the press goes back and does not ask first (his A1132b).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_refused_screen_tests.rs"]
mod switch_refused_screen_tests;

// The way back from Gemini CLI's own screen once Google refused the account marks the agent as signed out before any card (his A1273).
#[cfg(all(test, feature = "offscreen"))]
#[path = "sign_in_refused_switch_tests.rs"]
mod sign_in_refused_switch_tests;

// Every agent that has a screen goes to it from its Thread and back, in the same session (his A1132b).
#[cfg(all(test, feature = "offscreen"))]
#[path = "switch_back_every_agent_tests.rs"]
mod switch_back_every_agent_tests;
// The words that a Thread leaves for the preview of a pane that comes back carry no mark of the agent that sent a prompt (`thread_at_once::words_of`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "thread_at_once_sender_tests.rs"]
mod thread_at_once_sender_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "offscreen")]
    use crate::testkit::wire::pane_info_for_test;
    use crate::sessions::Product;

    #[test]
    fn the_switch_shows_the_place_it_goes_to_and_a_script_finds_it_by_that_name() {
        // A terminal pane has the speech bubble and goes to the thread; a thread pane has the prompt and goes to the terminal.
        let in_terminal = switch_button(false);
        assert_eq!((in_terminal.to, in_terminal.picture, in_terminal.tip), (Form::Chat, assets::CHAT, "Show Thread"));
        assert_eq!((in_terminal.probe, in_terminal.other_probe), ("pane-chat", "pane-term"));
        let in_thread = switch_button(true);
        assert_eq!((in_thread.to, in_thread.picture, in_thread.tip), (Form::Terminal, assets::TERMINAL, "Show Terminal"));
        assert_eq!((in_thread.probe, in_thread.other_probe), ("pane-term", "pane-chat"));
        // Each is the other's other, and the form it goes to is the one the pane is not in.
        assert_eq!((in_terminal.probe, in_terminal.other_probe), (in_thread.other_probe, in_thread.probe));
        assert_eq!(in_terminal.to.other(), Form::Terminal);
        assert_eq!(in_thread.to.other(), Form::Chat);
        // No key in either tooltip: the key of the switch is not decided, and `⌘J` is another thing's.
        assert!(!in_terminal.tip.contains('\u{2318}') && !in_thread.tip.contains('\u{2318}'));
    }

    #[test]
    fn the_agent_in_front_of_a_pane_is_the_program_that_runs_or_else_the_name_it_gave_itself() {
        // The program in front, as the system names it for what a person typed.
        assert_eq!(agent_in_front(Some("claude"), None), Some(Product::Claude));
        assert_eq!(agent_in_front(Some("cursor-agent"), None), Some(Product::Cursor));
        assert_eq!(agent_in_front(Some("opencode"), None), Some(Product::OpenCode));
        // An interpreter, a shell and the editor are no agent's, unless the agent said who it is.
        assert_eq!(agent_in_front(Some("node"), None), None);
        assert_eq!(agent_in_front(Some("zsh"), None), None);
        assert_eq!(agent_in_front(Some("Cursor"), None), None);
        assert_eq!(agent_in_front(Some("node"), Some("OpenCode")), Some(Product::OpenCode));
        assert_eq!(agent_in_front(Some("node"), Some("Cursor Agent")), Some(Product::Cursor));
        // The program in front is what is believed when both speak.
        assert_eq!(agent_in_front(Some("cursor-agent"), Some("OpenCode")), Some(Product::Cursor));
        assert_eq!(agent_in_front(None, None), None);
        // A conversation says who it is by the name `cursio acp` was given: the chat form of the same two agents.
        assert_eq!(Product::named("Cursor Agent"), Some(Product::Cursor));
        assert_eq!(Product::named("OpenCode"), Some(Product::OpenCode));
    }

    #[test]
    fn what_the_other_form_of_a_cursor_agent_or_opencode_pane_is_typed_goes_back_to_the_session_it_is_in() {
        // The pane is the agent's own screen, in a session its hooks told: the chat goes back to it.
        let id = "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44";
        let product = agent_in_front(Some("cursor-agent"), None).unwrap();
        assert_eq!(
            product.chat(Some(id)).as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "Cursor Agent" --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 -- cursor-agent acp"#)
        );
        // The pane is a chat, whose session the ACP server said: the screen goes back to the same one.
        let product = Product::named("OpenCode").unwrap();
        assert_eq!(product.terminal(Some("ses_abc123")).as_deref(), Some("opencode --session ses_abc123"));
        assert_eq!(product.terminal(None).as_deref(), Some("opencode"), "with no session the other form starts anew");
    }

    #[test]
    fn form_switch_is_shown_only_for_alive_connected_agents_with_both_forms() {
        let to_switch = |exited, lost, chat_who, process, said| {
            switchable_form(exited, lost, chat_who, process, said).map(|(_, from)| from.other())
        };

        // 1. Chat with a terminal form (known Product): offers Terminal (including dsh and Gemini CLI).
        for chat_agent in ["Claude Code", "dsh", "Gemini CLI"] {
            let chat = to_switch(false, false, Some(chat_agent), Some("cursio"), None);
            assert_eq!(chat, Some(Form::Terminal), "{chat_agent}");
            assert!(shows_form_switch(chat), "{chat_agent}");
        }

        // 2. Chat-only agent (GitHub Copilot, custom ACP stand-in): no Terminal form to switch to.
        for chat_only in ["GitHub Copilot", "Fake ACP", "Custom Agent"] {
            let switch_to = to_switch(false, false, Some(chat_only), Some("cursio"), None);
            assert_eq!(switch_to, None, "{chat_only}");
            assert!(!shows_form_switch(switch_to), "{chat_only}");
        }

        // 3. Terminal with a chat form (known Product on its own screen): offers Chat.
        for (proc_name, said_name) in [("claude", None), ("dsh", None), ("gemini", None), ("node", Some("OpenCode"))] {
            let term = to_switch(false, false, None, Some(proc_name), said_name);
            assert_eq!(term, Some(Form::Chat), "{proc_name}");
            assert!(shows_form_switch(term), "{proc_name}");
        }

        // 4. Plain terminal (shell or non-agent program): no form switch.
        let plain_shell = to_switch(false, false, None, Some("zsh"), None);
        assert_eq!(plain_shell, None);
        assert!(!shows_form_switch(plain_shell));

        // 5. A chat that failed to start (process exited): no form switch in the header.
        let failed_chat = to_switch(true, false, Some("Claude Code"), Some("cursio"), None);
        assert_eq!(failed_chat, None);
        assert!(!shows_form_switch(failed_chat));
        let failed_dsh = to_switch(true, false, Some("dsh"), Some("cursio"), None);
        assert_eq!(failed_dsh, None);
        assert!(!shows_form_switch(failed_dsh));

        // 6. A chat on another computer: offers Terminal only when the remote agent has both forms and the link is up.
        for remote_agent in ["Codex", "dsh", "Gemini CLI"] {
            let remote = to_switch(false, false, Some(remote_agent), None, None);
            assert_eq!(remote, Some(Form::Terminal), "{remote_agent}");
            assert!(shows_form_switch(remote), "{remote_agent}");
        }
        let remote_copilot = to_switch(false, false, Some("GitHub Copilot"), None, None);
        assert_eq!(remote_copilot, None);
        assert!(!shows_form_switch(remote_copilot));
        let remote_lost = to_switch(false, true, Some("Codex"), None, None);
        assert_eq!(remote_lost, None);
        assert!(!shows_form_switch(remote_lost));
    }

    #[test]
    fn chat_command_for_product_prefers_recorded_then_configured_agent_before_product_chat() {
        let mut config = Config::default();
        config.agents.push(crate::config::AgentConfig {
            name: "Claude Code".to_string(),
            command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp".to_string(),
        });
        let candidates = agents::candidates(&config);
        assert_eq!(
            chat_command_for_product(Product::Claude, None, &candidates, Some("sess-42")).as_deref(),
            Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-42 -- /tmp/standin-claude-acp")
        );
        assert_eq!(
            chat_command_for_product(
                Product::Claude,
                Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume old -- /tmp/recorded-acp"),
                &candidates,
                Some("sess-42"),
            )
            .as_deref(),
            Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-42 -- /tmp/recorded-acp")
        );
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn reopen_closed_tab_and_switch_form_use_configured_agent_stand_in_instead_of_npx(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut config = Config::default();
            config.agents.push(crate::config::AgentConfig {
                name: "Claude Code".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp".to_string(),
            });
            let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();

            // Tab 0: idle Claude Code Thread with session "sess-reopen", spoken in once (since `fix_thread_start_burst` a Thread that nobody spoke in is
            // not gone back to when its tab is reopened: its session was never filed, so this pin of "back in its session" is for one that has a word in it;
            // `closed_tab_silent_tests` pins the other).
            let info0 = PaneInfo {
                pid: 110,
                process: "cursio".to_string(),
                cwd: Some("/tmp".to_string()),
                ..pane_info_for_test(10)
            };
            let p0 = ws.attach_pane(&info0, window, cx);
            ws.session.unregister(p0);
            ws.panes[&p0].terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello {
                            who: "Claude Code".into(),
                            cwd: "/tmp".into(),
                            ready: true,
                            session: Some("sess-reopen".into()),
                        },
                        crate::chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() },
                    ],
                    cx,
                );
            });
            let t0 = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab {
                id: t0,
                root: Node::Leaf(p0),
                focused: p0,
                name: None,
                kept_with: None,
                pinned: false,
                zoomed: None,
            });

            // Tab 1: Claude Code terminal pane with session "sess-switch"
            let info1 = PaneInfo {
                pid: 111,
                process: "claude".to_string(),
                cwd: Some("/tmp".to_string()),
                ..pane_info_for_test(11)
            };
            let p1 = ws.attach_pane(&info1, window, cx);
            ws.session.unregister(p1);
            ws.panes[&p1].terminal.update(cx, |terminal, _| {
                terminal.resumes("sess-switch".to_string());
            });
            let t1 = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab {
                id: t1,
                root: Node::Leaf(p1),
                focused: p1,
                name: None,
                kept_with: None,
                pinned: false,
                zoomed: None,
            });
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // 1. Close Tab 0 and reopen it: must launch the configured stand-in, not npx. Mended to the NEW fact (`closed_tab_keep_secs`): a closed tab whose programs the server keeps comes back
                // with the same programs and starts nothing (`closed_tab_kept_tests`); this is the tab that has no program alive to take back, which is what the key at 0 makes.
                ws.config.closed_tab_keep_secs = 0;
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 1);
                ws.reopen_closed_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 2);
                let reopened_pane = ws.tabs[ws.active].focused;
                let reopened_cmd = ws.panes[&reopened_pane].terminal.read(cx).initial_command().unwrap_or_default().to_string();
                assert_eq!(
                    reopened_cmd,
                    "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-reopen --tools panes -- /tmp/standin-claude-acp\r"
                );
                assert!(!reopened_cmd.contains("npx"), "{reopened_cmd}");

                // 2. Switch the tab of pane 11 (Terminal) to Thread: must launch the configured stand-in, not npx. Mended to the new fact (`ClosedTab::at`): the tab that was closed came back
                // where it stood, first, so the tab of pane 11 is found by its pane and not by its place in the row.
                let of_pane_11 = ws.tabs.iter().position(|tab| tab.focused == 11).expect("the tab of pane 11 is there");
                ws.switch_form_with(11, None, false, window, cx);
                let switched_pane = ws.tabs[of_pane_11].focused;
                let switched_cmd = ws.panes[&switched_pane].terminal.read(cx).initial_command().unwrap_or_default().to_string();
                assert_eq!(
                    switched_cmd,
                    "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-switch --tools panes -- /tmp/standin-claude-acp\r"
                );
                assert!(!switched_cmd.contains("npx"), "{switched_cmd}");
            });
        });
    }

    #[test]
    fn a_press_of_the_switch_does_what_the_table_says() {
        use Form::{Chat, Terminal};
        use Press::{GoBack, Nothing, StillOpening, Switch};
        let ms = Duration::from_millis;
        let comes_in = switch_cover::COMES_IN;
        let opening = |opening, age, way_back| Some(Flight { opening, age, way_back, ended: false });
        let ended = |opening, age, way_back| Some(Flight { opening, age, way_back, ended: true });

        // Nothing on its way: the agent goes to its other form when the press was drawn for it (or for none in particular).
        // The second click of a double click is no different here: whether it is an answer is the question of an agent at work, which
        // `Confirm` asks.
        for repeated in [false, true] {
            assert_eq!(press_of_switch(Some(Terminal), None, None, repeated), Switch, "the palette in a thread, repeated={repeated}");
            assert_eq!(press_of_switch(Some(Terminal), None, Some(Terminal), repeated), Switch, "the icon in a thread");
            assert_eq!(press_of_switch(Some(Chat), None, None, repeated), Switch, "the palette in a terminal");
            assert_eq!(press_of_switch(Some(Chat), None, Some(Chat), repeated), Switch, "the icon in a terminal");
            assert_eq!(press_of_switch(Some(Terminal), None, Some(Chat), repeated), Nothing, "an icon drawn for the other place");
            assert_eq!(press_of_switch(Some(Chat), None, Some(Terminal), repeated), Nothing);
            for requested in [None, Some(Chat), Some(Terminal)] {
                assert_eq!(press_of_switch(None, None, requested, repeated), Nothing, "an agent with one form, requested={requested:?}");
            }
        }

        // A switch to the Terminal is on its way (the pane came from a thread), the way back is known. The card is coming in: the press is
        // part of the one that began the switch. Once it is in, a press goes back, whatever else the pane says it could be switched to.
        for available in [None, Some(Chat), Some(Terminal)] {
            let says = |age, requested, repeated| press_of_switch(available, opening(Terminal, age, true), requested, repeated);
            assert_eq!(says(ms(0), None, false), Nothing, "at the press itself, available={available:?}");
            assert_eq!(says(comes_in - ms(1), Some(Chat), false), Nothing, "a hair before the card is in");
            assert_eq!(says(comes_in, Some(Chat), false), GoBack, "the card is in: the icon says the thread, and goes there");
            assert_eq!(says(ms(2500), None, false), GoBack, "the palette's line, and the pane's menu, name no form");
            assert_eq!(says(ms(2500), Some(Chat), true), Nothing, "the second click of a double click never bounces back");
            assert_eq!(says(ms(2500), Some(Terminal), false), Nothing, "a press drawn for the form that is being opened is not a way back");
        }
        // And the other way: a thread is on its way (the pane came from the terminal).
        assert_eq!(press_of_switch(None, opening(Chat, ms(900), true), Some(Terminal), false), GoBack);
        assert_eq!(press_of_switch(None, opening(Chat, ms(900), true), Some(Chat), false), Nothing);
        assert_eq!(press_of_switch(None, opening(Chat, ms(900), true), Some(Terminal), true), Nothing);

        // No way back is known: the press is not taken for nothing once the card is in, it says that the form is still opening.
        assert_eq!(press_of_switch(None, opening(Terminal, ms(0), false), None, false), Nothing, "at the press itself");
        assert_eq!(press_of_switch(None, opening(Terminal, comes_in - ms(1), false), Some(Chat), false), Nothing);
        assert_eq!(press_of_switch(None, opening(Terminal, comes_in, false), Some(Chat), false), StillOpening);
        assert_eq!(press_of_switch(None, opening(Chat, ms(4000), false), None, false), StillOpening);
        assert_eq!(press_of_switch(None, opening(Chat, ms(4000), false), Some(Terminal), true), Nothing, "not the second of a double click");
        assert_eq!(press_of_switch(None, opening(Chat, ms(4000), false), Some(Chat), false), Nothing, "not a press for the form that opens");

        // The pane ended before the form was up: the card says so and has the button, so the press goes back where it could (as the button
        // does), and where it could not it says nothing, rather than that the form is still opening.
        assert_eq!(press_of_switch(None, ended(Terminal, ms(900), true), Some(Chat), false), GoBack);
        assert_eq!(press_of_switch(None, ended(Terminal, ms(900), false), Some(Chat), false), Nothing);
        assert_eq!(press_of_switch(None, ended(Chat, ms(9000), false), None, false), Nothing);

        // The switch itself is lit where a press goes back and dimmed where it cannot; it says that the form is still opening only where
        // that is so.
        let flight = |way_back, ended| Flight { opening: Chat, age: ms(500), way_back, ended };
        assert!(!flight(true, false).dims_the_switch() && !flight(true, false).says_still_opening());
        assert!(!flight(true, true).dims_the_switch(), "a pane that ended has the button on its card, and the switch goes back as it does");
        assert!(flight(false, false).dims_the_switch() && flight(false, false).says_still_opening());
        assert!(flight(false, true).dims_the_switch() && !flight(false, true).says_still_opening(), "dimmed, and no word that the card would contradict");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn rapid_form_switches_ignore_in_flight_pane_and_starting_thread_closes_peek(cx: &mut gpui_kit::TestAppContext) {
        use crate::chat;
        use crate::workspace::popover_kit;
        use crate::wire::PaneInfo;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let config = Config::default();
            let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            ws.tabs.clear();
            ws.panes.clear();
            ws.persist = false;

            let info = PaneInfo {
                pid: 200,
                process: "cursio".to_string(),
                cwd: Some("/tmp".to_string()),
                ..pane_info_for_test(20)
            };
            let p0 = ws.attach_pane(&info, window, cx);
            ws.session.unregister(p0);
            ws.panes[&p0].terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        chat::Event::Reset,
                        chat::Event::Hello {
                            who: "Claude Code".to_string(),
                            session: Some("sess-race".to_string()),
                            cwd: "/tmp".to_string(),
                            ready: true,
                        },
                    ],
                    cx,
                );
            });
            let t0 = ws.next_tab;
            ws.next_tab += 1;
            ws.tabs.push(Tab {
                id: t0,
                root: Node::Leaf(p0),
                focused: p0,
                name: None,
                kept_with: None,
                pinned: false,
                zoomed: None,
            });
            ws.active = 0;
            ws.files.tree = Some(files::Tree::new(PathBuf::from("/tmp")));
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // Open a changed-file `peek` (folder path avoids spawning a background diff reader):
                let change = crate::disk::Change {
                    path: "sub/".to_string(),
                    mark: crate::disk::Mark::Modified,
                    from: None,
                };
                ws.card_peek(change.clone(), None, window, cx);
                assert!(ws.files.card.peek.is_some(), "peek should be open before switching form");

                // First form switch (`Thread -> Terminal`) closes the peek, spawns a single replacement pane, and puts it in flight.
                ws.switch_form_with(20, None, false, window, cx);
                assert!(ws.files.card.peek.is_none(), "switching a pane's form must close an open peek");
                let first_switched = ws.tabs[0].focused;
                assert_ne!(first_switched, 20);
                assert!(ws.flight_of(first_switched, cx).is_some(), "replacement pane is switching in flight");
                assert_eq!(ws.form_to_switch_to(first_switched, cx), Some(Form::Chat), "in-flight pane offers the way back: the form it came from");

                // Simulate the process name already changing to `claude` before the screen has drawn:
                ws.panes[&first_switched].terminal.update(cx, |terminal, _| {
                    terminal.process = Some("claude".to_string());
                });
                assert!(ws.flight_of(first_switched, cx).is_some());

                // Rapid subsequent form-switch presses while the card is still coming in, and the second click of a double click at any
                // time, are the press that began the switch again: ignored (same pane id, no second launch, no way back taken).
                ws.panes.get_mut(&first_switched).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").since = Instant::now();
                ws.switch_form_with(first_switched, None, false, window, cx);
                ws.switch_form_with(first_switched, Some(Form::Chat), false, window, cx);
                ws.switch_form_with(first_switched, Some(Form::Chat), true, window, cx);
                assert_eq!(ws.tabs[0].focused, first_switched, "in-flight pane must not be replaced by rapid clicks");

                // Opening a new tab or starting a Thread also closes an open peek.
                ws.card_peek(change, None, window, cx);
                assert!(ws.files.card.peek.is_some());
                ws.open_tab(Some(PathBuf::from("/tmp")), None, window, cx);
                assert!(ws.files.card.peek.is_none(), "opening a tab must close an open peek");
            });
        });
    }

    #[cfg(feature = "offscreen")]
    #[cfg(unix)]
    #[gpui_kit::test]
    fn switching_cursor_and_opencode_terminal_panes_queries_session_list_and_falls_back_to_began_anew_when_empty(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::wire::PaneInfo;
        use crate::workspace::popover_kit;

        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("cursio-switch-pickup-{}-{unique}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("proj");
        let empty_root = dir.join("empty-proj");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&empty_root).unwrap();
        let root = crate::os_fs::canonical(&root).unwrap();
        let empty_root = crate::os_fs::canonical(&empty_root).unwrap();
        let root_str = root.to_str().unwrap().to_string();
        let empty_root_str = empty_root.to_str().unwrap().to_string();

        // Staged by `testkit::stage`, so that a concurrent fork+exec never meets it half written or still open for writing.
        let body = format!(
            "#!/bin/sh\n\
             PREFIX=\"$1\"\n\
             while IFS= read -r line; do\n\
               case \"$line\" in\n\
                 *'\"method\":\"initialize\"'*)\n\
                   printf '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1,\"agentCapabilities\":{{\"loadSession\":true,\"sessionCapabilities\":{{\"list\":{{}},\"resume\":{{}}}}}}}}}}\\n'\n\
                   ;;\n\
                 *'\"method\":\"session/list\"'*)\n\
                   if [ \"$PREFIX\" = \"none\" ]; then\n\
                     printf '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessions\":[]}}}}\\n'\n\
                   else\n\
                     printf '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessions\":[{{\"sessionId\":\"%s-live-sess\",\"cwd\":\"%s\",\"title\":\"Picked up from TUI\",\"updatedAt\":\"2099-01-01T00:00:00Z\"}}]}}}}\\n' \"$PREFIX\" \"{root_str}\"\n\
                   fi\n\
                   ;;\n\
               esac\n\
             done\n"
        );
        let stand_in = crate::testkit::stage::executable(&dir.join("standin-acp.sh"), body);
        let stand_in_str = stand_in.to_str().unwrap().to_string();

        let ( root_for_ws, empty_for_ws, stand_in_for_ws ) = (root_str.clone(), empty_root_str.clone(), stand_in_str.clone());
        let (_guard, handle, workspace) = popover_kit::window(cx, move |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut config = Config::default();
            config.agents.push(crate::config::AgentConfig {
                name: "Cursor Agent".to_string(),
                command: format!("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- {stand_in_for_ws} cursor"),
            });
            config.agents.push(crate::config::AgentConfig {
                name: "OpenCode".to_string(),
                command: format!("\"$CURSIO_BIN\" acp --name \"OpenCode\" -- {stand_in_for_ws} opencode"),
            });
            let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();
            ws.persist = false;

            for (id, pid, process, cwd) in [
                (30u32, 300u32, "cursor-agent", root_for_ws.as_str()),
                (31u32, 301u32, "opencode", root_for_ws.as_str()),
                (32u32, 302u32, "cursor-agent", empty_for_ws.as_str()),
                (33u32, 303u32, "opencode", empty_for_ws.as_str()),
            ] {
                let info = PaneInfo {
                    pid,
                    process: process.to_string(),
                    cwd: Some(cwd.to_string()),
                    ..pane_info_for_test(id)
                };
                let pane_id = ws.attach_pane(&info, window, cx);
                ws.session.unregister(pane_id);
                let tab_id = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab {
                    id: tab_id,
                    root: Node::Leaf(pane_id),
                    focused: pane_id,
                    name: None,
                    kept_with: None,
                    pinned: false,
                    zoomed: None,
                });
            }
            // Pane 32 uses a recorded chat command whose stand-in returns an empty session list. A line was sent into it (A619: the line that a
            // Thread begun anew says is for a screen that was used, and a key is not a message: `fix238`; pane 33 is the same agent's screen of the same
            // folder that sent no line).
            ws.panes[&32].terminal.update(cx, |terminal, _| {
                terminal.remember_chat_command(Some(format!(
                    "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- {stand_in_for_ws} none"
                )));
                terminal.sent_for_test(Duration::ZERO);
            });
            ws.panes[&33].terminal.update(cx, |terminal, _| {
                terminal.remember_chat_command(Some(format!("\"$CURSIO_BIN\" acp --name \"OpenCode\" -- {stand_in_for_ws} none")));
            });
            // The level of the tools is given by hand: a test reads no real config, and a Thread that a switch opens is given the
            // tools as any Thread is (`--tools panes` is the level of a config that says nothing).
            ws.config.chat_tools = Some(crate::config::ChatTools::Panes);
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.switch_form_with(30, None, false, window, cx);
                ws.switch_form_with(31, None, false, window, cx);
                ws.switch_form_with(32, None, false, window, cx);
                ws.switch_form_with(33, None, false, window, cx);
                let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
                for id in ids {
                    ws.session.unregister(id);
                }
            });
        });
        cx.run_until_parked();

        workspace.read_with(cx, |ws, cx| {
            let p_cursor = ws.tabs[0].focused;
            let t_cursor = ws.panes[&p_cursor].terminal.read(cx);
            assert_eq!(t_cursor.session(), Some("cursor-live-sess"));
            assert!(!t_cursor.began_anew(), "Cursor Agent pane found a live session and must not say began_anew");
            assert_eq!(
                t_cursor.initial_command(),
                Some(format!("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" --tools panes --resume cursor-live-sess -- {stand_in_str} cursor\r").as_str())
            );

            let p_opencode = ws.tabs[1].focused;
            let t_opencode = ws.panes[&p_opencode].terminal.read(cx);
            assert_eq!(t_opencode.session(), Some("opencode-live-sess"));
            assert!(!t_opencode.began_anew(), "OpenCode pane found a live session and must not say began_anew");
            assert_eq!(
                t_opencode.initial_command(),
                Some(format!("\"$CURSIO_BIN\" acp --name \"OpenCode\" --tools panes --resume opencode-live-sess -- {stand_in_str} opencode\r").as_str())
            );

            let p_empty = ws.tabs[2].focused;
            let t_empty = ws.panes[&p_empty].terminal.read(cx);
            assert_eq!(t_empty.session(), None);
            assert!(t_empty.began_anew(), "When session/list returns no session for the folder, the Thread of a screen that sent a line begins anew");
            let empty_cmd = t_empty.initial_command().unwrap_or_default();
            assert!(!empty_cmd.contains("--resume"), "{empty_cmd}");

            // The same agent's screen that sent no line: there was no earlier session to find, and the Thread is a plain new one.
            let p_plain = ws.tabs[3].focused;
            let t_plain = ws.panes[&p_plain].terminal.read(cx);
            assert_eq!(t_plain.session(), None);
            assert!(!t_plain.began_anew(), "A screen that sent no line goes to a plain new Thread, with no line about an earlier session");
            let plain_cmd = t_plain.initial_command().unwrap_or_default();
            assert!(!plain_cmd.contains("--resume"), "{plain_cmd}");
        });

        let data_dir = crate::config::data_dir();
        for agent in ["Cursor Agent", "OpenCode"] {
            let _ = std::fs::remove_file(crate::asked::cache_file(&data_dir, None, agent, &root));
            let _ = std::fs::remove_file(crate::asked::cache_file(&data_dir, None, agent, &empty_root));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn switching_a_managers_form_leaves_its_children_running(cx: &mut gpui_kit::TestAppContext) {
        use crate::chat;
        use crate::workspace::popover_kit;
        use crate::wire::PaneInfo;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let mut ws = crate::workspace::door_tests::quiet_workspace(window, cx);
            for (id, pid, process) in [(10u32, 100u32, "cursio"), (11u32, 101u32, "claude"), (12u32, 102u32, "claude")] {
                let info = PaneInfo {
                    pid,
                    process: process.to_string(),
                    cwd: Some("/tmp".to_string()),
                    ..pane_info_for_test(id)
                };
                let pane_id = ws.attach_pane(&info, window, cx);
                ws.session.unregister(pane_id);
            }
            ws.panes[&10].terminal.update(cx, |terminal, cx| {
                terminal.remember_chat_command(Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude\r".into()));
                terminal.resumes("mgr-sess-1".to_string());
                terminal.hears(
                    &[
                        chat::Event::Reset,
                        chat::Event::Hello {
                            who: "Claude Code".to_string(),
                            session: Some("mgr-sess-1".to_string()),
                            cwd: "/tmp".to_string(),
                            ready: true,
                        },
                    ],
                    cx,
                );
            });
            for child in [11, 12] {
                ws.session.set_parent_pane(child, 10);
                crate::rail::set_parent(&(None, child), Some((None, 10)));
            }
            ws.session.set_manager(10, true);
            ws.tabs.push(Tab {
                id: 1,
                name: Some("lead".into()),
                kept_with: None,
                pinned: false,
                root: Node::Leaf(10),
                focused: 10,
                zoomed: None,
            });
            ws.tabs.push(Tab {
                id: 2,
                name: Some("workers".into()),
                kept_with: None,
                pinned: false,
                root: Node::Split {
                    axis: Axis::Columns,
                    ratio: 0.5,
                    placed: false,
                    first: Box::new(Node::Leaf(11)),
                    second: Box::new(Node::Leaf(12)),
                },
                focused: 11,
                zoomed: None,
            });
            ws.active = 0;
            ws
        });

        // Switch the Manager pane from Thread to Terminal, then back to Thread.
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.switch_form_with(10, None, false, window, cx);
            });
        });
        let term_id = workspace.read_with(cx, |ws, _| {
            let new_id = ws.tabs[0].focused;
            assert_ne!(new_id, 10, "the Manager pane was replaced in place");
            assert!(ws.panes.contains_key(&11) && ws.panes.contains_key(&12), "both children are still in the window");
            assert!(ws.session.is_manager(new_id), "the Manager mark moved to the new Terminal pane");
            assert!(!ws.session.is_manager(10), "the old pane no longer holds the Manager mark");
            assert_eq!(ws.session.parent_pane(11), Some(new_id), "child 11 is re-parented to the new Terminal pane");
            assert_eq!(ws.session.parent_pane(12), Some(new_id), "child 12 is re-parented to the new Terminal pane");
            new_id
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes.get_mut(&term_id).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched").since =
                    Instant::now() - Duration::from_secs(1);
                ws.switch_form_with(term_id, Some(Form::Chat), false, window, cx);
            });
        });
        workspace.read_with(cx, |ws, _| {
            let chat_id = ws.tabs[0].focused;
            assert_ne!(chat_id, term_id);
            assert!(ws.panes.contains_key(&11) && ws.panes.contains_key(&12), "both children remain after switching back");
            assert!(ws.session.is_manager(chat_id), "the Manager mark moved back to the Thread pane");
            assert_eq!(ws.session.parent_pane(11), Some(chat_id), "child 11 is re-parented to the Thread pane");
            assert_eq!(ws.session.parent_pane(12), Some(chat_id), "child 12 is re-parented to the Thread pane");
        });
    }
}
