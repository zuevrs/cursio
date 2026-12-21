use super::*;

/// How long after the last key of an answer a pane is looked at again for a next question (`asks_again`): long enough for the
/// program to have drawn what follows the answer, short enough that a rail with nothing left to answer is not held open for it.
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(600);

/// What a pane runs on, as its own Thread says it: the model and its level (`family::how_words`). A pane that is a Terminal has no Thread and
/// says nothing. Every panel that has a row for an agent says it from here (`agent_row`), so the rail's card, the Board, the card of a tab and
/// the family card read the same words.
pub(in crate::workspace) fn how_of(terminal: &Terminal) -> Option<String> {
    terminal.chat().and_then(|log| crate::family::how_words(&crate::chat_options::footer(&log.who, &log.settings)))
}

/// How far the plan of the turn that goes on has come, as (steps done, steps in all): what the chip over a Thread's field says (`Plan 3/7`), and
/// the Board's card after it. A pane that is a Terminal has no Thread and no plan to count, and a Thread with none at work (or one that is all done)
/// says none, as the chip does.
pub(in crate::workspace) fn plan_of(terminal: &Terminal) -> Option<(usize, usize)> {
    terminal.chat().and_then(|log| log.progress()).map(|progress| (progress.done, progress.of))
}

impl Workspace {
    // ---- the rail ----------------------------------------------------------

    /// The tile a pane has in its tab: the colour and the picture of the agent (or the program) that runs in it. Every row of an agent's panel
    /// wears it at its start (`agent_row`), so that the same agent is the same mark in the card of a tab, the family card and the Board.
    pub(in crate::workspace) fn pane_tile(&self, id: PaneId, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<(widgets::Tint, widgets::Face)> {
        let pane = self.panes.get(&id)?;
        let badge = self.badges(&[id], agents).pop()?;
        let tile = mark::head_tile(Some(&badge), pane.terminal.read(cx).process.as_deref());
        Some((tile.tint, tile.face))
    }

    /// The agents here: every pane that runs one, and every pane that has an
    /// agent say how it is, in the order of the tabs. A frame that is being
    /// built reads the panes for it once (`roster_frame`); anything else reads
    /// them at each ask.
    pub fn agents(&self, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        #[cfg(test)]
        super::roster_frame::count_ask(self.roster.is_open());
        if let Some(roster) = self.roster.kept() {
            return roster;
        }
        let roster = self.read_agents(cx);
        self.roster.keep(&roster);
        roster
    }

    /// The agents as the panes say them now.
    fn read_agents(&self, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        #[cfg(test)]
        super::roster_frame::count_read(self.roster.is_open());
        let mut agents = Vec::new();
        // The panes of the tabs in the order of the tabs, then the parked ones: a parked pane is as much an agent as any (and names its tab as none).
        let walk: Vec<(PaneId, Option<&Tab>)> = self
            .tabs
            .iter()
            .flat_map(|tab| self.float.panes(tab).into_iter().map(move |id| (id, Some(tab))))
            .chain(self.parked_panes.iter().map(|id| (*id, None)))
            .collect();
        for (id, tab) in walk {
            {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let terminal = pane.terminal.read(cx);
                if terminal.exited.is_some() || terminal.lost {
                    continue;
                }
                let process = terminal.process.as_deref();
                // Why the pane waits for the person, where that is known (`reason.rs`): kept for every pane and not only an agent's, since the
                // tab of a shell that waits for a password says so too (`badges_as`). Asked at every look, so a program that stops asking
                // at once has no reason the next time.
                rail::set_reason(
                    &(self.machine.clone(), id),
                    crate::reason::pick(
                        terminal.waits_for_password,
                        terminal.chat().and_then(|chat| chat.asked().map(|ask| ask.what)),
                        terminal.ask.is_some(),
                        terminal.status.as_ref().and_then(|status| status.doing.as_ref()).and_then(|doing| doing.now.as_ref()),
                    ),
                );
                // The page of a new tab is nobody's until the person answers it, though the agent that stands warm under it is a pane that runs
                // one: the strip names no agent for it (`badges_as`), and the rail, the bar and the lists made from this one do not either.
                if pane.page {
                    continue;
                }
                // A pane that tells a conversation is an agent's, whatever
                // program it is that tells it, and whether or not it has
                // said how it is just now: what it said is let go of when its
                // user types, and its next word comes after.
                let chatting = terminal.chat().is_some() || pane.shows_chat();
                let tsp_active = terminal.is_tsp_active();
                let known = chatting || tsp_active || process.is_some_and(|process| self.is_agent(process));
                if terminal.status.is_none() && !known {
                    continue;
                }
                // The agent a Thread is with names the pane, whatever else is said of it: a word that came from hooks can be another agent's (a program
                // that reads another agent's hook settings tells its work as that one), and it must not outrank the Thread's own agent, or the pane would
                // wear one agent's name, mark and colour over another's Thread (his A1062c). Without a Thread, an agent that says what it is called is
                // that, whatever program it is that talks to it.
                let status_agent = terminal.status.as_ref().and_then(|status| tabs::non_empty(status.agent.as_deref()));
                let told_by = terminal.chat().and_then(|chat| tabs::non_empty(Some(chat.who.as_str())));
                let prog = process
                    .and_then(|process| tabs::non_empty(Some(process)))
                    .filter(|process| !is_shell(process))
                    .map(|process| self.program_name(process));
                let name = tabs::first_non_empty(
                    [told_by, status_agent, prog.as_deref(), tsp_active.then_some("omp")],
                    tr!("Agent"),
                );
                // An agent that says nothing is read from its screen: the line
                // that says how to stop it is work, a question is a question.
                // One that went quiet after working is taken to want its user.
                let chat_ended = terminal.chat().is_some_and(|chat| chat.over);
                let chat_working = terminal
                    .chat()
                    .is_some_and(|chat| !chat.over && chat.working.is_some() && chat.asked().is_none() && !chat.login);
                let (look, guessed) = match (&terminal.status, pane.seen) {
                    _ if terminal.ask.is_some() => (rail::Look::Waiting, false),
                    _ if chat_working => (rail::Look::Working, false),
                    (Some(status), _)
                        if chat_ended && matches!(status.state, AgentState::Waiting | AgentState::Working) =>
                    {
                        (rail::Look::Idle, false)
                    }
                    // One whose hooks do not say when it asks, and is at work by
                    // them, is asking when its screen says so.
                    (Some(status), Some(Seen::Asking)) if status.state == AgentState::Working => {
                        (rail::Look::Waiting, true)
                    }
                    (Some(status), _) => (rail::Look::of(status.state), false),
                    // One that tells a conversation says how it is, and it
                    // says nothing when there is nothing: that is not a quiet
                    // to read as wanting its user.
                    (None, _) if chatting => (rail::Look::Idle, false),
                    (None, _) if terminal.tsp().is_running() => (rail::Look::Working, false),
                    (None, Some(Seen::Asking)) => (rail::Look::Waiting, true),
                    (None, Some(Seen::Working)) => (rail::Look::Working, true),
                    // A pane that rings because the person marked it is not one that went quiet after working: it is read as one that said nothing, and the badge gives it the quiet dot (`unread_marks.rs`).
                    (None, None) if pane.attention && !self.unread_by_hand(id) => (rail::Look::Waiting, true),
                    (None, None) => (rail::Look::Idle, false),
                };
                let silence = self.silence_of(process, terminal.status.is_some() || tsp_active, pane.seen.is_some());
                let status = terminal.status.as_ref();
                let key = (self.machine.clone(), id);
                // Which pane began this one, as far as the session knows: asked at every look, since the server says it when the pane
                // first asks or ends, which is after the pane was taken up.
                rail::set_parent(&key, self.session.parent_pane(id).map(|parent| (self.machine.clone(), parent)));
                let cost_usd = terminal
                    .chat()
                    .and_then(|chat| chat.usage.as_ref())
                    .and_then(|usage| usage.cost.as_ref())
                    .and_then(rail::dollars_of);
                rail::set_cost_usd(&key, cost_usd);
                // Which Thread the pane is in, as its agent knows it: a reply written in the card is kept for that Thread and not only for the pane (`rail::draft`).
                rail::set_thread(&key, terminal.session());
                // A Thread that was at the stop of its limit when this window took the pane up (Cursio was started again) has stood there for a time that nothing here knows: its rows say the time that the table of
                // waits kept for that very Thread, and none counted from now (`limit_found`). Asked of a failure only; the rest of the panes have none.
                rail::set_limit_found(&key, (look == rail::Look::Error).then(|| self.limit_found_of(terminal, crate::limits::now())).flatten());
                // Asked of the rows in a way that does not read back the rows of a Thread that lies in a file (`Rows::last_said`): this is asked at every look at the rail.
                let last_reply = terminal
                    .chat()
                    .and_then(|chat| chat.items.last_said().map(|text| rail::last_reply_snippet(&text).join("\n")))
                    .or_else(|| status.and_then(|s| s.activity.clone().or_else(|| s.message.clone())))
                    .or_else(|| terminal.tsp().current_activity().map(str::to_string));
                rail::set_last_reply(&key, last_reply);
                // What it does, in typed words: a conversation is read from its last turn, an agent in a terminal says it by its hooks
                // and the server made `doing` of what they said (an older server says none).
                let doing = match terminal.chat() {
                    Some(chat) => Some(chat.doing()),
                    None => status.and_then(|status| status.doing.clone()),
                };
                #[cfg(feature = "offscreen")]
                let quiet = if crate::widgets::deterministic_clock() { 0 } else { terminal.status_quiet().as_secs() };
                #[cfg(not(feature = "offscreen"))]
                let quiet = terminal.status_quiet().as_secs();
                rail::set_doing(&key, doing.map(|doing| (doing, quiet)));
                // How far the program in the pane says it has got, where it says a number: the row says it after how the agent stands.
                rail::set_progress(&key, terminal.progress().and_then(|(shown, _)| shown.number()));
                // Whether the pane sleeps (`tab_rest.rs`): the tile wears a crescent and the head of the card says it. Asked at every look, so a pane that is up has none the next time.
                rail::set_sleep(&key, self.pane_sleep(id, cx));
                agents.push(rail::Agent {
                    key,
                    name,
                    seat: None,
                    place: self.own_name(id)
                        .or_else(|| tabs::non_empty(tab.and_then(|tab| tab.name.as_deref())))
                        .map(str::to_string)
                        // A pane in a project is where its project is: the folder deep inside it tells less than the project does (the owner's A613).
                        .or_else(|| pane.project.as_ref().map(|found| self.config.project_label(&found.root)))
                        .or_else(|| self.folder_word_of(terminal).filter(|folder| !folder.trim().is_empty()))
                        // The row says where it is: parked, with the name or the folder it has.
                        .map(|place| if tab.is_none() { tr_f!("Parked \u{b7} {place}", place = place) } else { place })
                        .or_else(|| tab.is_none().then(|| tr!("Parked").to_string())),
                    look,
                    message: status
                        .and_then(|status| tabs::non_empty(status.message.as_deref()).map(str::to_string))
                        .or_else(|| terminal.ask.as_ref().and_then(|ask| tabs::non_empty(Some(ask.question.as_str())).map(str::to_string)))
                        // A pane that says nothing and waits at a question on its own screen (an agent's first run in a folder it has not met) says that question, as it was read when the screen was looked at.
                        .or_else(|| (status.is_none() && look == rail::Look::Waiting && pane.seen == Some(Seen::Asking)).then(|| pane.seen_asks.clone()).flatten()),
                    task: terminal
                        .chat()
                        .and_then(|chat| chat.goal.as_ref())
                        .map(crate::chat::Goal::rail_words)
                        .and_then(|words| tabs::non_empty(Some(words.as_str())).map(str::to_string))
                        .or_else(|| status.and_then(|status| tabs::non_empty(status.task.as_deref()).map(str::to_string)))
                        .or_else(|| terminal.tsp().current_task().and_then(|task| tabs::non_empty(Some(task)).map(str::to_string))),
                    activity: status
                        .and_then(|status| tabs::non_empty(status.activity.as_deref()).map(str::to_string))
                        .or_else(|| terminal.tsp().current_activity().and_then(|act| tabs::non_empty(Some(act)).map(str::to_string))),
                    for_secs: terminal
                        .status_age()
                        .or_else(|| terminal.running_for())
                        .map_or(0, |age| {
                            #[cfg(feature = "offscreen")]
                            if crate::widgets::deterministic_clock() {
                                return 2;
                            }
                            age.as_secs()
                        }),
                    guessed,
                    silence,
                    subagents: status.map(|status| status.subagents.clone()).unwrap_or_default(),
                    mark: pane.mark,
                    outside: None,
                    gone: None,
                    how: how_of(terminal),
                    plan: plan_of(terminal),
                });
            }
        }
        let live: std::collections::HashSet<u32> = self
            .panes
            .iter()
            .filter(|(_, p)| p.terminal.read(cx).exited.is_none())
            .map(|(&id, _)| id)
            .collect();
        rail::retain_machine_slots(self.machine.as_deref(), &live);
        agents
    }

    /// What this workspace tells the rail: a failure that the person has already looked at (`!pane.attention`) is over for
    /// the rail too, just as it is for the tab strip (`badges_as`), so a seen tab with no red dot does not keep a dot on the rail's sliver.
    /// A live `Waiting` ask stays until answered or cancelled.
    pub fn rail_agents(&self, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        let mut agents = self.agents(cx);
        for agent in &mut agents {
            if agent.look == rail::Look::Error
                && self.panes.get(&agent.key.1).is_some_and(|pane| !pane.attention)
            {
                agent.look = rail::Look::Idle;
            }
        }
        agents
    }

    /// The window is in front of the person now: whatever was waiting to be seen in the focused pane of the active tab has been seen.
    pub fn see_focused(&mut self, window: &Window, cx: &mut Context<Self>) {
        if crate::notify::window_active(window)
            && self.in_front
            && let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused)
            // A pane that was marked as unread while it was in front is left alone until it has been left (`unread_marks.rs`).
            && self.unread.looks_at(id)
            && let Some(pane) = self.panes.get_mut(&id)
            && pane.attention
        {
            pane.attention = false;
            self.report_attention(cx);
        }
    }

    /// The panes of the tab in front, as the rail names them: where the person is looking, and so where the jump key does not go.
    pub fn front_panes(&self) -> Vec<rail::Key> {
        match self.tabs.get(self.active) {
            Some(tab) => self.float.panes(tab).into_iter().map(|id| (self.machine.clone(), id)).collect(),
            None => Vec::new(),
        }
    }

    /// What a pane's screen says now, for the rail's card.
    pub fn pane_screen(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        Some(self.panes.get(&id)?.terminal.read(cx).screen_text())
    }

    /// The same, with the buttons on it marked: what a question is read from.
    pub fn pane_screen_marked(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        Some(self.panes.get(&id)?.terminal.read(cx).screen_text_marked())
    }

    /// Whether a pane shows its conversation and not its screen. What its screen says is then what nobody looks at (the
    /// banner and the prompt of the program that talks to the agent for the chat), so the rail's card does not show it.
    pub fn pane_chats(&self, id: PaneId) -> bool {
        self.panes.get(&id).is_some_and(Pane::shows_chat)
    }

    // ---- marks -------------------------------------------------------------

    /// Opens the menu to mark a pane with, near where it was asked for. The
    /// keyboard goes to it, to be given back to the pane when it is closed.
    pub(super) fn open_mark_menu(&mut self, pane: PaneId, at: f32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.panes.contains_key(&pane) {
            return;
        }
        // A name that is being typed in the strip is kept first: one at a time.
        self.finish_rename(true, false, window, cx);
        let Some((tab_id, given)) = self.tabs.iter().find(|tab| self.float.holds(tab, pane)).map(|tab| (tab.id, tab.name.clone().unwrap_or_default()))
        else {
            return;
        };
        let theme = self.theme;
        let name = cx.new(|cx| {
            let mut field = Field::new(tabs::tab_name_hint(!given.is_empty()), theme, 12.5, window, cx);
            field.preset(&given, window, cx);
            field
        });
        // What is typed is the tab's name, as it is typed; an empty field gives the tab its title back.
        let changes = cx.subscribe(&name, move |this, field, _: &FieldEvent, cx| {
            let typed = tabs::clean_name(field.read(cx).text());
            if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.id == tab_id)
                && tab.name != typed
            {
                tab.name = typed;
                this.touch(cx);
                cx.notify();
            }
        });
        // The keyboard is in the name, selected so that typing replaces it; Esc and Enter close the menu from there.
        name.update(cx, |field, cx| field.select_all(window, cx));
        let focus = name.read(cx).focus.clone();
        self.mark_menu = Some(MarkMenu { pane, at, name, _name_changes: changes });
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn close_mark_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mark_menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the user marked a pane with changed: it is kept, and shown.
    pub(super) fn set_mark(&mut self, id: PaneId, mark: Mark, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&id)
            && pane.mark != mark
        {
            pane.mark = mark;
            self.touch(cx);
            cx.notify();
        }
    }

    /// What the agent in a pane does and how it stands, in the words every place says it with (`activity::View`), for a place that
    /// has the pane and not the rail's agent: the header of a pane, a notification. `state` is how that place takes it to stand.
    pub(super) fn pane_says<R>(
        &self,
        id: PaneId,
        state: Option<AgentState>,
        cx: &gpui_kit::App,
        say: impl FnOnce(&crate::activity::View) -> R,
    ) -> R {
        let terminal = self.panes.get(&id).map(|pane| pane.terminal.read(cx));
        let status = terminal.and_then(|terminal| terminal.status.as_ref());
        let chat = terminal.and_then(|terminal| terminal.chat()).map(|chat| chat.doing());
        let view = crate::activity::View {
            state,
            doing: chat.as_ref().or(status.and_then(|status| status.doing.as_ref())),
            message: status.and_then(|status| status.message.as_deref()),
            quiet: terminal.map_or(std::time::Duration::ZERO, |terminal| terminal.status_quiet()),
        };
        say(&view)
    }

    /// What a tab tells of its panes: a disc for each, the program's logo or
    /// letters for an agent, the prompt for a shell that is none.
    pub(super) fn badges(&self, leaves: &[PaneId], agents: &[rail::Agent]) -> Vec<Badge> {
        self.badges_as(leaves, agents, true)
    }

    /// Why the pane `id` waits for the person, as the last look at the panes found out (`agents`, `reason.rs`): none for a pane that waits for nobody
    /// and for one whose reason the window does not know.
    pub(super) fn reason_of_pane(&self, id: PaneId) -> Option<crate::reason::Reason> {
        rail::reason_of(&(self.machine.clone(), id))
    }

    /// `badges`, and with `held` false what a pane that is switched says of itself, not the tile it keeps (`switch_cover`).
    pub(super) fn badges_as(&self, leaves: &[PaneId], agents: &[rail::Agent], held: bool) -> Vec<Badge> {
        leaves
            .iter()
            .filter_map(|id| {
                let pane = self.panes.get(id)?;
                // A pane that is switched between the conversation and the agent's own screen wears the tile it had until the other form
                // has drawn: for that while it is a shell, which is nothing that was asked for (`switch_cover`).
                if let Some(held) = pane.held().filter(|_| held) {
                    return Some(held.badge(*id));
                }
                // A page of the new tab (`start_page`) is nobody's yet, though its agent is warm under it: a plus on the quiet grey that a shell has, and no agent's look.
                if pane.page {
                    return Some(Badge {
                        pane: *id,
                        face: widgets::Face::Glyph(pane.mark.glyph_path().unwrap_or(assets::PLUS)),
                        tint: widgets::Tint { rgb: pane.mark.tint_rgb().unwrap_or(SHELL_GREY), chosen: !pane.mark.is_empty() },
                        look: rail::Look::Idle,
                        unseen: false,
                        limit: false,
                        said: self.page_name(*id).to_string(),
                    });
                }
                // A pane of the Browser kind (`browser_view::pane`) is the globe on the quiet grey of a shell, unless the person marked it (`Mark agent...`): then their picture and colour
                // stand there. The shell under it is nobody's, so nothing of how it stands is told, and the pane asks for no one: the address in its head is what does.
                if pane.browser.is_some() {
                    let globe = mark::browser_tile_of(pane.mark);
                    // A Browser pane that the person marked as unread rings as a quiet dot, as an agent does that finished while nobody was there (`unread_marks.rs`); nothing else rings it.
                    let marked = self.unread_by_hand(*id);
                    let look = if marked { rail::Look::Done } else { rail::Look::Idle };
                    return Some(Badge { pane: *id, face: globe.face, tint: globe.tint, look, unseen: marked, limit: false, said: browser_view::BROWSER_NAME.to_string() });
                }
                match agents.iter().find(|agent| agent.key == (self.machine.clone(), *id)) {
                    Some(agent) => {
                        // What the queue of asks says of the pane has the last word on whether the tab needs the user.
                        let standing = self.queue_view.get(id);
                        let queued = rail::look_by_queue(agent.look, standing);
                        let asked = match standing {
                            Some(crate::waiting::Standing::Asks(title)) => Some(title.as_str()),
                            _ => None,
                        };
                        // A failure that was seen is over, as far as a tab goes.
                        let look = match queued {
                            rail::Look::Error if !pane.attention => rail::Look::Idle,
                            look => look,
                        };
                        // An agent that was looked at and that the person marked as unread rings as one that finished while nobody was there: `Idle` has no dot (`unread_marks.rs`).
                        let look = if look == rail::Look::Idle && self.unread_by_hand(*id) { rail::Look::Done } else { look };
                        Some(Badge {
                            pane: *id,
                            face: match pane.mark.glyph_path() {
                                Some(path) => widgets::Face::Glyph(path),
                                // Where discs lie over one another there is room for one letter.
                                None => own_face(Some(agent), leaves.len() > 1),
                            },
                            tint: agent.tint(),
                            look,
                            unseen: pane.attention,
                            limit: rail::stopped_at_limit(queued, agent.message.as_deref()),
                            said: {
                                // What it asks, or what failed, is what the tab has to say; an ask that only the queue knows is said in its own words.
                                let told = if queued == rail::Look::Waiting && agent.look != rail::Look::Waiting { asked } else { agent.message.as_deref() };
                                // A pane that sleeps says so, and not what an agent that is up and finished says (`Agent::rests`), unless what it finished is still unseen: that is said instead.
                                let sentence = match mark::Sleep::unless_unseen(agent.rests(), mark::Status::of(look, pane.attention)) {
                                    Some(sleep) => sleep.word().to_string(),
                                    None => agent.say_with(queued, told, |view| view.sentence()),
                                };
                                let why = rail::reason_of(&agent.key).filter(|_| queued == rail::Look::Waiting);
                                format!("{} \u{b7} {}", agent.title(), crate::reason::told_waiting(&sentence, why, 80))
                            },
                        })
                    }
                    // A pane that has no agent in it: a shell, in a grey that is nobody's colour
                    // until it is marked. What wants the user is a ring, as with an agent; and a program that waits for a
                    // password asks for the person as an agent does, and says what for (`reason.rs`).
                    None => {
                        let password = self.reason_of_pane(*id) == Some(crate::reason::Reason::Password);
                        // What the person marked as unread is a quiet dot, as an agent's that finished while nobody was there; a bell that rang is a shell that wants them (`unread_marks.rs`).
                        let marked = pane.attention && self.unread_by_hand(*id);
                        Some(Badge {
                            pane: *id,
                            face: widgets::Face::Glyph(pane.mark.glyph_path().unwrap_or(assets::PROMPT)),
                            tint: widgets::Tint { rgb: pane.mark.tint_rgb().unwrap_or(SHELL_GREY), chosen: !pane.mark.is_empty() },
                            look: if password {
                                rail::Look::Waiting
                            } else if marked {
                                rail::Look::Done
                            } else if pane.attention {
                                rail::Look::Waiting
                            } else {
                                rail::Look::Idle
                            },
                            unseen: pane.attention,
                            limit: false,
                            said: if password {
                                tr_f!("Shell \u{b7} {}", crate::reason::told(rail::Look::Waiting.word(), Some(crate::reason::Reason::Password), 80))
                            } else if pane.attention && !marked {
                                tr!("Shell \u{b7} needs you").to_string()
                            } else {
                                tr!("Shell").to_string()
                            },
                        })
                    }
                }
            })
            .collect()
    }

    /// Why the agent in a pane says nothing of how it is, when that is for the
    /// user to put right. What Cursio sets up is in the folders of the computer
    /// the agent runs on: this Mac's, or what Cursio there says of its own.
    pub(super) fn silence_of(&self, process: Option<&str>, speaks: bool, seen: bool) -> Option<rail::Silence> {
        if speaks {
            return None;
        }
        let agent = crate::welcome::Agent::of_program(process?)?;
        let (_, standing) = self.standings.get(&agent)?;
        rail::silence_of(agent, standing, seen)
    }

    /// Looks at what the agents that say nothing show on their screens, and at
    /// how their folders stand with Cursio, so that the rail has something to
    /// say of them. Whether anything changed is the answer.
    pub(super) fn look_at_silent_agents(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        let mut kinds: Vec<crate::welcome::Agent> = Vec::new();
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let (terminal, silent, blind, process, kept) = {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let terminal = pane.terminal.read(cx);
                let silent = terminal.status.is_none()
                    && terminal.exited.is_none()
                    && !terminal.lost
                    && terminal.process.as_deref().is_some_and(|process| self.is_agent(process));
                // An agent that says it is at work, and has no word for when it asks
                // (Cursor's hooks have none): its screen is read for that.
                let blind = terminal.exited.is_none()
                    && !terminal.lost
                    && terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working)
                    && terminal
                        .process
                        .as_deref()
                        .and_then(crate::welcome::Agent::of_program)
                        .is_some_and(|agent| !agent.tells_when_it_asks());
                (pane.terminal.clone(), silent, blind, terminal.process.clone(), pane.seen_read.map(|at| (at, pane.seen, pane.seen_asks.clone())))
            };
            // A screen that has printed nothing since it was read shows what it showed: the same thing is seen in it, and its text is not made again before `SCREEN_REREAD`.
            let (seen, asks, read_at) = if !(silent || blind) {
                (None, None, None)
            } else if let Some((at, seen, asks)) = kept.filter(|(at, ..)| at.elapsed() < SCREEN_REREAD && !terminal.read(cx).printed_since(*at)) {
                (seen, asks, Some(at))
            } else {
                let terminal = terminal.read(cx);
                let seen = agent_sense::seen(&terminal.screen_text());
                // What an agent that says nothing asks is read of the screen that asks, and only of that one (the rare screen, with its marks made for it): one that says how it is has its own words.
                let asks = if silent && seen == Some(Seen::Asking) { agent_sense::question(&terminal.screen_text_marked()) } else { None };
                (seen, asks, Some(Instant::now()))
            };
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.seen_read = read_at;
                // The next page of a first run asks something else, though the pane asks all the while.
                if pane.seen_asks != asks {
                    pane.seen_asks = asks;
                    changed = true;
                }
                if pane.seen != seen {
                    // It began to ask: a thing for the user to be told of, as when an
                    // agent says so itself.
                    if blind && seen == Some(Seen::Asking) {
                        self.asked.push(id);
                    }
                    pane.seen = seen;
                    changed = true;
                }
            }
            if silent
                && let Some(agent) = process.as_deref().and_then(crate::welcome::Agent::of_program)
                && !kinds.contains(&agent)
            {
                kinds.push(agent);
            }
        }
        // Another computer's folders are not looked at from here: Cursio there says how they stand.
        if self.machine.is_some() {
            self.look_over_there(kinds, cx);
            return changed;
        }
        for agent in kinds {
            let stale = self.standings.get(&agent).is_none_or(|(at, _)| at.elapsed() >= STANDING_EVERY);
            if !stale {
                continue;
            }
            let now = crate::welcome::standing_running(agent);
            if self.standings.get(&agent).is_none_or(|(_, before)| *before != now) {
                changed = true;
            }
            self.standings.insert(agent, (Instant::now(), now));
        }
        changed
    }

    /// How the agents that say nothing stand with Cursio on the computer this
    /// is of: asked of Cursio there (`cursio hooks look`, which changes
    /// nothing), as often as a thing over ssh may be, and not while it is being
    /// asked. The agents that are running are said to be there, so that their
    /// programs need not be found on the path of a shell that is not theirs.
    /// An older Cursio there cannot say, and then nothing is offered.
    fn look_over_there(&mut self, kinds: Vec<crate::welcome::Agent>, cx: &mut Context<Self>) {
        if kinds.is_empty() || self.looking_there.is_some() {
            return;
        }
        let stale = kinds
            .iter()
            .any(|agent| self.standings.get(agent).is_none_or(|(at, _)| at.elapsed() >= STANDING_THERE_EVERY));
        if !stale {
            return;
        }
        let Some(machine) = self
            .machine
            .as_deref()
            .and_then(|name| self.config.machines.iter().find(|known| known.name == name))
            .cloned()
        else {
            return;
        };
        let mut args = vec!["hooks".to_string(), "look".to_string()];
        args.extend(kinds.iter().map(|agent| agent.word().to_string()));
        self.looking_there = Some(cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { crate::remote::exec(&machine, &args, false) }).await;
            let _ = this.update(cx, |this, cx| {
                this.looking_there = None;
                let now = Instant::now();
                let entries = match told {
                    Ok(done) if done.code == 0 => crate::welcome::parse_lines(&done.stdout),
                    _ => Vec::new(),
                };
                if entries.is_empty() {
                    // It could not say (an older Cursio, or no answer): nothing is offered for what is not known, and it is asked again later.
                    for agent in kinds {
                        let cannot = crate::welcome::Standing::Trouble(tr!("it could not be asked").to_string());
                        this.standings.insert(agent, (now, cannot));
                    }
                } else {
                    for entry in entries {
                        this.standings.insert(entry.agent, (now, entry.standing));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// The user asked for the agent in a pane to be set up, so that it says
    /// how it is. What was done, or what went wrong, is said in the pane.
    pub fn set_up_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let agent = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .as_deref()
            .and_then(crate::welcome::Agent::of_program);
        let Some(agent) = agent else {
            return;
        };
        if let Some(name) = self.machine.clone() {
            self.set_up_over_there(id, agent, name, cx);
            return;
        }
        let (_, problem) = crate::welcome::set_up(agent);
        // How it stands is looked at again at once.
        self.standings.remove(&agent);
        self.look_at_silent_agents(cx);
        match problem {
            Some(problem) => self.say_error(id, problem, cx),
            None => {
                let text = tr_f!("Set up. {} says how it is from its next start", agent.title());
                self.say_for(id, text, false, SETTLED, cx);
            }
        }
        cx.notify();
    }

    /// The same for an agent on another computer: Cursio there puts its hooks
    /// into the agent's settings there (`cursio hooks install`), and what it
    /// says of that is said in the pane. Only a click gets here.
    fn set_up_over_there(&mut self, id: PaneId, agent: crate::welcome::Agent, name: String, cx: &mut Context<Self>) {
        let Some(machine) = self.config.machines.iter().find(|known| known.name == name).cloned() else {
            let text = tr_f!("{name} is not among the computers of the settings any more", name = name);
            self.say_for(id, text, true, TROUBLED, cx);
            return;
        };
        let args = vec!["hooks".to_string(), "install".to_string(), agent.word().to_string()];
        cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { crate::remote::exec(&machine, &args, false) }).await;
            let _ = this.update(cx, |this, cx| {
                // How it stands is looked at again at once.
                this.standings.remove(&agent);
                match told {
                    Ok(done) if done.code == 0 => {
                        let text = tr_f!("Set up on {name}. {} says how it is from its next start", agent.title(), name = name);
                        this.say_for(id, text, false, SETTLED, cx);
                    }
                    Ok(done) => {
                        let said = [done.stderr.as_str(), done.stdout.as_str()]
                            .into_iter()
                            .flat_map(str::lines)
                            .map(str::trim)
                            .find(|line| !line.is_empty())
                            .unwrap_or(tr!("it did not say why"))
                            .to_string();
                        this.say_error(id, said, cx);
                    }
                    Err(why) => this.say_error(id, why.to_string(), cx),
                }
                this.look_at_silent_agents(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Answers an agent with words. They are typed in as a paste, and sent a
    /// moment later: a program that is shown a paste and a Return together
    /// takes the Return for a part of the paste. When the pane has an active
    /// `OSC 7770` TSP ask, sends `tsp::Command::Answer { id, value }` directly.
    pub fn reply_to(&mut self, id: PaneId, text: &str, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if terminal.read(cx).ask.as_ref().is_some_and(|ask| ask.id.is_some()) {
            terminal.update(cx, |terminal, cx| {
                terminal.reply_tsp_ask(&text, cx);
                terminal.acknowledge(cx);
            });
            return;
        }
        if terminal.read(cx).chat().is_none()
            && let Some(menu) = self.pane_screen_marked(id, cx).and_then(|screen| crate::menu::find(&screen))
            && let Some(option) = menu_choice_of(&menu, &text)
        {
            let keys = crate::menu::answer(&menu, option);
            if !keys.is_empty() {
                self.press_in(id, keys, cx);
                return;
            }
        }
        self.type_reply(id, &text, cx);
    }

    /// Types `text` into the program of the pane as a paste, and sends it a moment later: it is words for the program and nothing else, never read for the option of a menu on its screen
    /// (`reply_to` does that first, for the words that may be one; a card that knows that its words are an answer in words, `rail::words`, comes here).
    pub fn type_reply(&mut self, id: PaneId, text: &str, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
        }
        self.report_attention(cx);
        terminal.update(cx, |terminal, cx| {
            terminal.paste(text);
            // A thread's own answer event clears its waiting state when the ask is really settled; a terminal has none.
            if terminal.chat().is_none() {
                terminal.acknowledge(cx);
            }
        });
        let terminal = terminal.downgrade();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REPLY_DELAY).await;
            let _ = terminal.update(cx, |terminal, _| terminal.input(&b"\r"[..]));
            cx.background_executor().timer(ASKS_AGAIN_AFTER).await;
            let _ = this.update(cx, |ws, cx| ws.asks_again(id, cx));
        })
        .detach();
    }

    /// A moment after an answer was typed or pressed into a pane that has no word of its own on how it is (no conversation, no
    /// hooks, no TSP ask): a dialog that stands on its screen now is the next question of the same ask (omp's second page when the
    /// first one was answered), and it wants the person as the first one did. The answer cleared the pane's flag so that a rail with
    /// nothing left to answer tucks (`press_in`, `reply_to`); this puts the flag back only when something is still asked.
    fn asks_again(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let terminal = pane.terminal.read(cx);
        if pane.attention || pane.shows_chat() || terminal.chat().is_some() || terminal.status.is_some() || terminal.ask.is_some() {
            return;
        }
        if self.pane_screen_marked(id, cx).is_none_or(|screen| crate::menu::find(&screen).is_none()) {
            return;
        }
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = true;
        }
        self.report_attention(cx);
        cx.notify();
    }

    /// Stops / cancels the active agent turn in a pane: on a TSP-active terminal pane, writes `tsp::Command::Cancel`
    /// (`OSC 7770 ; cmd ; {"type":"cancel"} ST`) first before falling back to `SIGINT` (`\x03`).
    /// A Terminal agent is pressed Escape as many times, each a gap after the one before, as its card says (`InterruptKind::stop`): ONE
    /// for every agent but OpenCode, which only arms on the first Escape and stops on a second 0.4 s later.
    pub fn interrupt_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let (tsp_active, is_thread) = {
            let term = terminal.read(cx);
            (term.is_tsp_active(), term.chat().is_some())
        };
        let kind = crate::control::interrupt_kind(tsp_active, is_thread);
        match kind {
            crate::control::InterruptKind::Tsp => {
                terminal.update(cx, |terminal, cx| {
                    terminal.stop(cx);
                    terminal.acknowledge(cx);
                });
            }
            crate::control::InterruptKind::Thread => {
                let input = crate::chat::Input::Cancel;
                #[cfg(all(test, feature = "offscreen"))]
                INTERRUPTED_BYTES.with(|cell| cell.borrow_mut().push((id, crate::chat::input_command(&input).into_bytes())));
                terminal.read(cx).send_chat(&input);
            }
            crate::control::InterruptKind::Terminal => {
                let stop = {
                    let term = terminal.read(cx);
                    kind.stop(term.process.as_deref(), term.status.as_ref().and_then(|status| status.agent.as_deref()))
                };
                self.press_keys_spaced(id, vec![Press::Escape; usize::from(stop.presses())], stop.gap(), true, cx);
            }
        }
    }

    /// The keys that answer the dialog a pane's agent shows with its offer `option`, made from what the pane shows NOW: its own ask when
    /// it speaks TSP, else the dialog on its screen. `label` is what the offer said when it was picked (the rail's card and the Board's
    /// card both draw it): when the offer that stands at `option` is another word now, nothing is made, since keys for a question that
    /// is not there would be typed into whatever the agent shows instead. The shell types what comes back (`Shell::answer_menu`).
    pub fn answer_keys(&self, id: PaneId, option: usize, label: Option<&str>, cx: &gpui_kit::App) -> Result<AnswerKeys, Unsent> {
        let tsp_ask = self.pane_ask(id, cx);
        let screen = self.pane_screen_marked(id, cx).unwrap_or_default();
        let menu = tsp_ask.as_ref().and_then(crate::tsp::Ask::menu).or_else(|| crate::menu::find(&screen)).ok_or(Unsent::NoDialog)?;
        if label.is_some_and(|label| menu.options.get(option).map(String::as_str) != Some(label)) {
            return Err(Unsent::Moved);
        }
        let keys = match &tsp_ask {
            Some(ask) => ask.answer(option),
            None => crate::menu::answer(&menu, option),
        };
        if keys.is_empty() {
            return Err(Unsent::NoKeys);
        }
        Ok(AnswerKeys { keys, stays_open: crate::menu::leaves_it_open(&menu, option) })
    }

    /// The number of the last thing that the agent of a pane said of itself (its status; the server counts every one it takes): it changes whenever the
    /// agent says anything, so an answer that was picked while it was one number is not for an agent that says another. None for a pane that says nothing.
    pub fn pane_status_serial(&self, id: PaneId, cx: &gpui_kit::App) -> Option<u64> {
        self.panes.get(&id)?.terminal.read(cx).status.as_ref().map(|status| status.serial)
    }

    /// Whether the agent of a pane has said nothing since `said` was its status number (`pane_status_serial`). When it has, the dialog it shows is the next
    /// question, or the same one after it was answered where it stands, and the offers that were drawn are not what the press was picked for even when
    /// the dialog has the very same ones: nothing is made of it.
    pub fn unchanged_since(&self, id: PaneId, said: Option<u64>, cx: &gpui_kit::App) -> Result<(), Unsent> {
        if self.pane_status_serial(id, cx) == said { Ok(()) } else { Err(Unsent::Moved) }
    }

    /// Presses keys in a pane one after another, as a person would: a menu
    /// that is read one key at a time would take them all at once for one.
    /// The answer settles what the pane asked: it is no longer news (the rail may tuck), unless its screen asks again a moment later.
    pub fn press_in(&mut self, id: PaneId, keys: Vec<Press>, cx: &mut Context<Self>) {
        self.press_keys(id, keys, true, cx);
    }

    /// The same for a step that leaves the dialog open (a box ticked, the next page of an ask): the pane still asks, so what flags it as
    /// wanting the person stays, and nothing is looked at again after the keys.
    pub fn press_in_going_on(&mut self, id: PaneId, keys: Vec<Press>, cx: &mut Context<Self>) {
        self.press_keys(id, keys, false, cx);
    }

    fn press_keys(&mut self, id: PaneId, keys: Vec<Press>, settles: bool, cx: &mut Context<Self>) {
        self.press_keys_spaced(id, keys, KEY_DELAY, settles, cx);
    }

    /// `press_keys` with the keys after the first a `gap` apart: the 70 ms of a person's keys for an answer, and the gap of the agent's own
    /// card for a Stop that takes more than one press (`interrupt_pane`). Each key is a write of its own, so that a program reads the
    /// presses as presses; Escape twice in one write would be one Alt+Esc.
    fn press_keys_spaced(&mut self, id: PaneId, keys: Vec<Press>, gap: Duration, settles: bool, cx: &mut Context<Self>) {
        let Some(entity) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let mut iter = keys.into_iter();
        let Some(first) = iter.next() else {
            return;
        };
        if settles {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = false;
            }
            self.report_attention(cx);
        }
        entity.update(cx, |terminal, cx| {
            let application = terminal.mode().contains(alacritty_terminal::term::TermMode::APP_CURSOR);
            let bytes = first.bytes(application);
            #[cfg(all(test, feature = "offscreen"))]
            INTERRUPTED_BYTES.with(|cell| cell.borrow_mut().push((id, bytes.to_vec())));
            let is_tsp_cmd = bytes.starts_with(b"\x1b]7770;");
            terminal.input(bytes);
            if is_tsp_cmd {
                terminal.clear_tsp_ask(cx);
            }
            terminal.acknowledge(cx);
        });
        let rest: Vec<Press> = iter.collect();
        if rest.is_empty() && !settles {
            return;
        }
        let terminal = entity.downgrade();
        cx.spawn(async move |this, cx| {
            for key in rest {
                cx.background_executor().timer(gap).await;
                let sent = terminal.update(cx, |terminal, cx| {
                    let application = terminal.mode().contains(alacritty_terminal::term::TermMode::APP_CURSOR);
                    let bytes = key.bytes(application);
                    #[cfg(all(test, feature = "offscreen"))]
                    LATER_BYTES.with(|cell| cell.borrow_mut().push((id, bytes.to_vec())));
                    terminal.input(bytes);
                    terminal.acknowledge(cx);
                });
                if sent.is_err() {
                    return;
                }
            }
            if settles {
                // The answer is given: a dialog that stands on the screen a moment later is the next question of the same ask.
                cx.background_executor().timer(ASKS_AGAIN_AFTER).await;
                let _ = this.update(cx, |ws, cx| ws.asks_again(id, cx));
            }
        })
        .detach();
    }

    /// The user has seen what an agent said: it is no longer news.
    pub fn clear_status(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
            pane.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
        }
        self.report_attention(cx);
        cx.notify();
    }

    // ---- the queue ---------------------------------------------------------

    /// What every agent here waits for the user for, as the queue takes it (`waiting::Queue`): what the chat of the pane asks, what
    /// omp's own dialog asks, and what the agent said of itself. Each is told as it is; the queue makes one ask of what is the same.
    pub fn waiting_items(&self, cx: &gpui_kit::App) -> Vec<crate::waiting::Item> {
        self.agents(cx).iter().flat_map(|agent| self.waiting_items_of(agent, cx)).collect()
    }

    /// What one agent waits for the user for, richest first (the chat's ask, omp's dialog, what the agent said of itself): the part of
    /// `waiting_items` that a card of the Board asks for its own agent, so that a card does not read every agent of the window.
    pub fn waiting_items_of(&self, agent: &rail::Agent, cx: &gpui_kit::App) -> Vec<crate::waiting::Item> {
        use crate::deed_voice::Call;
        use crate::waiting::{self, Item, Kind, Route, Source};
        fn dressed(mut item: Item, agent: &rail::Agent) -> Item {
            item.agent = agent.name.clone();
            item.place = agent.place.clone();
            item.waited = Duration::from_secs(agent.for_secs);
            item
        }
        let mut items = Vec::new();
        let Some(pane) = self.panes.get(&agent.key.1) else {
            return items;
        };
        let terminal = pane.terminal.read(cx);
        let key = agent.key.clone();
        let chat = terminal.chat();
        if let Some(ask) = chat.and_then(|chat| chat.asked()) {
            let mut paragraphs = ask.title.split("\n\n").map(str::trim).filter(|part| !part.is_empty());
            let title = paragraphs.next().unwrap_or_default().to_string();
            // A permission for a call of one agent to another is asked as the deed it is, in the words of every other place that says it (`deed_voice`).
            let call = chat.filter(|_| ask.what == crate::chat::AskKind::Permission).and_then(|chat| Call::of_ask(&chat.items, ask));
            let title = call.map_or(title, |call| call.asks());
            let mut item = Item::new(
                key.clone(),
                Source::Acp,
                Kind::of_chat(ask.what, &title),
                title,
                Route::Acp { pane: key.clone(), ask: ask.id },
            );
            // The questions of a set have one id between them: each is a new ask for the queue, as an answer to the one before it
            // is not an answer to the next.
            item.ident = match ask.shape.step {
                Some((at, _)) => format!("{}.{at}", ask.id),
                None => ask.id.to_string(),
            };
            item.body = paragraphs.map(str::to_string).collect();
            item.options = waiting::choices(&ask.offers);
            // Words alone are no answer to a choice of several: the card of the Thread sends the ticks with them, and what the rail sent as the words would be the empty list over
            // whatever the person ticked there.
            item.free_text = ask.shape.free.is_some() && !ask.shape.multi;
            items.push(dressed(item, agent));
        }
        if let Some(ask) = terminal.ask.as_ref() {
            let menu = ask.menu();
            let title = menu
                .as_ref()
                .and_then(|menu| menu.question.clone())
                .filter(|question| !question.is_empty())
                .unwrap_or_else(|| tr!("Question").to_string());
            let mut item = Item::new(key.clone(), Source::Tsp, Kind::Question, title, Route::Tsp { pane: key.clone() });
            item.ident = ask.id.clone().unwrap_or_default();
            let labels: Vec<String> = match menu {
                Some(menu) => menu.options,
                None => ask.options.iter().map(|option| option.label.clone()).collect(),
            };
            item.options = waiting::choices(&labels);
            item.free_text = ask.is_free_text();
            items.push(dressed(item, agent));
        }
        if agent.look == rail::Look::Waiting {
            // What an agent in a Terminal asks leave for is as its hooks told it, and a call of one agent to another is a permission for the deed it is whatever words it was said in.
            let deed = rail::doing_of(&key).and_then(|(doing, _)| match doing.now {
                Some(crate::activity::Now::Approval(what)) => Call::of_what(&what),
                _ => None,
            });
            let item = match deed {
                Some(call) => Item::new(key.clone(), Source::Status, Kind::Permission, call.asks(), Route::Keys { pane: key.clone() }),
                None => {
                    let words = agent.message.clone().unwrap_or_else(|| rail::Look::Waiting.word().to_string());
                    Item::new(key.clone(), Source::Status, Kind::of_words(&words), words, Route::Keys { pane: key.clone() })
                }
            };
            items.push(dressed(item, agent));
        }
        items
    }

    /// omp's Ask dialog in a pane that speaks the Tern Surface Protocol (`terminal.ask`).
    pub fn pane_ask(&self, pane_id: PaneId, cx: &gpui_kit::App) -> Option<crate::tsp::Ask> {
        self.panes.get(&pane_id)?.terminal.read(cx).ask.clone()
    }

    /// What the queue of asks says of each pane, put here by the shell whenever the queue is put in order: the dots of the tabs follow it
    /// (`badges`). Only what is of this computer is kept, and the window is drawn again only when it changed.
    pub fn set_queue_view(&mut self, all: &HashMap<crate::waiting::Key, crate::waiting::Standing>, cx: &mut Context<Self>) {
        let mine: HashMap<PaneId, crate::waiting::Standing> =
            all.iter().filter(|(key, _)| key.0 == self.machine).map(|(key, standing)| (key.1, standing.clone())).collect();
        if mine != self.queue_view {
            self.queue_view = mine;
            cx.notify();
        }
    }

    /// An ask of the chat of a pane was answered on the rail: the chat says so where its buttons were.
    pub fn note_answered_from(&mut self, id: PaneId, ask: u64, from: &str, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, cx| terminal.note_answered_from(ask, from, cx));
        }
    }
}

/// The keys of an answer to a dialog, and whether the dialog is still there after them (a box ticked, the first of several questions).
pub struct AnswerKeys {
    pub keys: Vec<Press>,
    pub stays_open: bool,
}

/// Why the keys of an answer were not made: what the pane shows is not what the answer was picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsent {
    /// No dialog is on the screen any more: it was answered in the pane, or the agent went on.
    NoDialog,
    /// The offer at that place says other words now: the dialog is another one, or its offers moved.
    Moved,
    /// The offer has no keys (where the cursor is is not known): it cannot be made from here.
    NoKeys,
}

impl Unsent {
    /// What a card says of it, in a line of its own.
    pub fn words(self) -> &'static str {
        match self {
            Unsent::NoDialog => tr!("Not sent: its question is not on the screen any more"),
            Unsent::Moved => tr!("Not sent: its question has changed"),
            Unsent::NoKeys => tr!("Not sent: that choice cannot be pressed from here"),
        }
    }
}

/// Matches an answer from the parent's subagent bar to a 0-based option index of a terminal's menu:
/// a 1-based option number, an exact case-insensitive option label, or `y`/`yes` vs `n`/`no` for a yes/no prompt.
fn menu_choice_of(menu: &crate::menu::Menu, text: &str) -> Option<usize> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(num) = trimmed.parse::<usize>()
        && (1..=menu.options.len()).contains(&num)
    {
        return Some(num - 1);
    }
    let lower = trimmed.to_lowercase();
    if let Some(at) = menu.options.iter().position(|opt| opt.trim().to_lowercase() == lower) {
        return Some(at);
    }
    if menu.kind == crate::menu::Kind::YesNo {
        match lower.as_str() {
            "y" | "yes" => return (!menu.options.is_empty()).then_some(0),
            "n" | "no" => return (menu.options.len() > 1).then_some(1),
            _ => {}
        }
    }
    None
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    static INTERRUPTED_BYTES: std::cell::RefCell<Vec<(PaneId, Vec<u8>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn take_interrupted_bytes() -> Vec<(PaneId, Vec<u8>)> {
    INTERRUPTED_BYTES.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

// The keys of `press_keys_spaced` after the first, written when their gap has passed (the first is in `INTERRUPTED_BYTES`, as it always was).
#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    static LATER_BYTES: std::cell::RefCell<Vec<(PaneId, Vec<u8>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn take_later_bytes() -> Vec<(PaneId, Vec<u8>)> {
    LATER_BYTES.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "rail_stop_presses_tests.rs"]
mod stop_presses_tests;

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::super::door_tests::{quiet_workspace, tab_of};
    use super::super::popover_kit::window;
    use super::*;
    use crate::wire::{AgentState, PaneStatus};
    use gpui_kit::TestAppContext;

    fn status_of(state: AgentState, label: &str) -> PaneStatus {
        PaneStatus {
            state,
            message: Some(label.to_string()),
            serial: 1,
            task: Some("Check the rail".to_string()),
            activity: None,
            agent: Some("Claude Code".to_string()),
            subagents: Vec::new(),
            session: None,
            doing: None,
        }
    }

    #[gpui_kit::test]
    fn a_seen_failure_or_completion_leaves_the_rail_quiet_while_an_unseen_failure_and_a_live_ask_stay_urgent(cx: &mut TestAppContext) {
        crate::notify::pretend_active(Some(true));
        let (_guard, handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[1], "dsh", window, cx);
            tab_of(&mut ws, &[2], "Codex", window, cx);
            for (id, prog) in [(1, "claude"), (2, "codex")] {
                ws.panes[&id].terminal.update(cx, |term, _| term.process = Some(prog.to_string()));
            }
            ws.active = 1;
            ws
        });

        // Pane 1 (`dsh`) fails in the background while the person is on tab 1 (`Codex`).
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes.get_mut(&1).unwrap().attention = true;
                ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(status_of(AgentState::Error, "Error")));
                let rail_before = ws.rail_agents(cx);
                let tally_before = rail::Tally::of(&rail_before);
                assert_eq!(tally_before.failed, 1, "an unseen background failure keeps its red badge on the rail");
                assert_eq!(rail::sliver_dot(&tally_before), Some(rail::Look::Error), "and it is the dot on the sliver, which the rail does not open for");

                // Looking at the failed tab clears its unseen attention, matching the tab strip (`badges_as`).
                ws.active = 0;
                ws.see_focused(window, cx);
                let badge = &ws.badges(&[1], &ws.agents(cx))[0];
                assert_eq!(badge.look, rail::Look::Idle, "the tab strip drops the red dot once seen");
                let rail_after = ws.rail_agents(cx);
                let dsh = rail_after.iter().find(|agent| agent.key.1 == 1).expect("dsh agent");
                assert_eq!(dsh.look, rail::Look::Idle, "the rail drops the seen failure too");
                let tally_after = rail::Tally::of(&rail_after);
                assert_eq!(tally_after.urgent(), 0);
                assert_eq!(rail::sliver_dot(&tally_after), None, "and the sliver is bare");

                // A live `Waiting` ask stays urgent even when the pane is focused, until answered.
                ws.panes.get_mut(&1).unwrap().attention = true;
                ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(status_of(AgentState::Waiting, "Run `cargo test`?")));
                ws.see_focused(window, cx);
                let waiting_tally = rail::Tally::of(&ws.rail_agents(cx));
                assert_eq!(waiting_tally.waiting, 1, "a live ask stays on the rail while the person looks at the tab");
                assert_eq!(rail::sliver_dot(&waiting_tally), Some(rail::Look::Waiting), "and it is the dot on the sliver");

                // Answering from the rail clears both `terminal.status` and `pane.attention`, so `(None, None) if pane.attention` does not re-trigger.
                ws.panes.get_mut(&1).unwrap().attention = true;
                ws.press_in(1, vec![crate::menu::Press::Enter], cx);
                let answered_tally = rail::Tally::of(&ws.rail_agents(cx));
                assert_eq!(answered_tally.urgent(), 0, "answering clears pane.attention as well as terminal.status");
            });
        })
        .unwrap();
        crate::notify::pretend_active(None);
    }

    /// What an agent draws when it asks leave to run a command, and what it draws in its place for the next question of the ask.
    const FIRST_QUESTION: &str = "\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";
    const NEXT_QUESTION: &str = "\x1b[2J\x1b[H\r\n Edit file\r\n\r\n   src/lib.rs\r\n\r\n Make this edit?\r\n \u{276f} 1. Apply\r\n   2. Skip\r\n";

    /// Writes `text` on the screen of the pane, as the program in it would.
    fn draw(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>, pane: PaneId, text: &str) {
        use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                let mut term = terminal.term.lock();
                Processor::<StdSyncHandler>::new().advance(&mut *term, text.as_bytes());
            })
        });
    }

    #[gpui_kit::test]
    fn a_dialog_that_stands_on_the_screen_after_an_answer_is_the_next_question_and_puts_the_pane_back_on_the_rail(cx: &mut TestAppContext) {
        // The person is not looking at this window: the flag of a pane that is in front of a person is cleared by every draw (`sync_focus`).
        crate::notify::pretend_active(Some(false));
        let (_guard, handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[1], "omp", window, cx);
            ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("omp".to_string()));
            ws
        });
        let urgent = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, cx| rail::Tally::of(&ws.rail_agents(cx)).urgent());
        let press = |cx: &mut TestAppContext, going_on: bool| {
            cx.update_window(handle, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let keys = vec![crate::menu::Press::Enter];
                    if going_on { ws.press_in_going_on(1, keys, cx) } else { ws.press_in(1, keys, cx) }
                });
            })
            .unwrap();
        };
        // The task that looks again starts its timer when it is first polled, so it is let run before the clock moves.
        let settle = |cx: &mut TestAppContext| {
            cx.run_until_parked();
            cx.executor().advance_clock(ASKS_AGAIN_AFTER * 2);
            cx.run_until_parked();
        };

        // The first question is on the screen, and the pane wants the person.
        draw(cx, &workspace, 1, FIRST_QUESTION);
        workspace.update(cx, |ws, _| ws.panes.get_mut(&1).unwrap().attention = true);
        assert_eq!(urgent(cx), 1, "a question on the screen waits for the person");

        // A step that leaves the dialog open (a box ticked) settles nothing: the pane still asks, and no look is taken afterwards.
        press(cx, true);
        assert_eq!(urgent(cx), 1, "a step that leaves the dialog open does not clear the flag");
        settle(cx);
        assert_eq!(urgent(cx), 1, "and the flag is the same a moment after it");

        // The answer settles it at once, and the program draws its next question: a moment later the pane is asked for again.
        press(cx, false);
        assert_eq!(urgent(cx), 0, "the answer clears the flag, so that a rail with nothing to answer tucks");
        draw(cx, &workspace, 1, NEXT_QUESTION);
        settle(cx);
        assert_eq!(urgent(cx), 1, "a dialog that stands on the screen after the answer is the next question of the ask");

        // The answer to that one ends the ask: nothing is on the screen a moment later, and nothing waits.
        press(cx, false);
        draw(cx, &workspace, 1, "\x1b[2J\x1b[H\r\n Thanks, the edit is made.\r\n");
        settle(cx);
        assert_eq!(urgent(cx), 0, "no dialog on the screen: the rail has nothing to wait for");
        crate::notify::pretend_active(None);
    }

    #[gpui_kit::test]
    fn a_thread_that_starts_a_new_turn_or_ends_sheds_a_stale_hook_state(cx: &mut TestAppContext) {
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[1], "dsh", window, cx);
            ws.panes[&1].terminal.update(cx, |term, cx| {
                term.process = Some("claude".to_string());
                term.status = Some(status_of(AgentState::Error, "Error"));
                term.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Claude".into(), cwd: "/tmp/project".into(), ready: true, session: None },
                        crate::chat::Event::Started,
                        crate::chat::Event::Working { doing: Some("Thinking".into()), secs: 1 },
                    ],
                    cx,
                );
            });
            ws
        });

        cx.update(|cx| {
            let ws = workspace.read(cx);
            let look = ws.agents(cx).into_iter().find(|a| a.key.1 == 1).unwrap().look;
            assert_eq!(look, rail::Look::Working, "a Thread actively working on a turn is Working even if a hook status still says Error");
        });

        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&1].terminal.update(cx, |term, cx| {
                    term.status = Some(status_of(AgentState::Waiting, "Allow tool?"));
                    term.hears(&[crate::chat::Event::Over], cx);
                });
            });
            let ws = workspace.read(cx);
            let look = ws.agents(cx).into_iter().find(|a| a.key.1 == 1).unwrap().look;
            assert_eq!(look, rail::Look::Idle, "a Thread that has ended does not stay stuck in Waiting from a stale hook status");
        });
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "rail_currency_tests.rs"]
mod rail_currency_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "rail_place_tests.rs"]
mod rail_place_tests;



