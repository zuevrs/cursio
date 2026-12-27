use super::*;

/// The programs that the candidates run as, with the candidates they were worked out from (`Workspace::is_agent`).
#[derive(Default)]
pub(super) struct AgentPrograms {
    made_from: Vec<Agent>,
    programs: HashSet<String>,
}

/// What a banner about a pane says of what happened: the words that were given, or the one word for how an agent stands (`activity::say`). A bell is a pane that wants
/// the person, and says it as an ask does (the rail's `Shell · needs you`), in that word and not in one of its own. Where the pane is is the banner's first line
/// (`banner_lead`), and who speaks goes before these words (`notify::address::said`).
fn body_of(kind: Kind, text: Option<String>) -> String {
    match (kind, text) {
        (Kind::Bell, _) | (Kind::Waiting, None) => crate::activity::say(AgentState::Waiting, None),
        (Kind::Failed, None) => crate::activity::say(AgentState::Error, None),
        (Kind::Working, None) => crate::activity::say(AgentState::Working, None),
        (_, text) => text.unwrap_or_default(),
    }
}

impl Workspace {
    pub(crate) fn assistant_allows_notice(&self, id: PaneId, kind: Kind, cx: &gpui_kit::App) -> bool {
        if self.machine.is_some() {
            return true;
        }
        let windows = self.agent_window_workspaces();
        let holder = if self.panes.contains_key(&id) {
            self
        } else {
            let Some(owner) = windows.iter().map(|w| w.read(cx)).find(|w| w.panes.contains_key(&id)) else { return false };
            owner
        };
        if holder.is_a_task_thread(id) {
            return holder.task_notice_allowed(id, kind, cx);
        }
        if holder.assistant_waits_for_tie(id) { return false }
        if let Some(pane) = holder.panes.get(&id)
            && let Some(session) = pane.terminal.read(cx).session()
            && holder.assistants_seen().snapshot.all().iter().any(|one|
                one.bindings.iter().any(|binding| binding.conversation.as_deref() == Some(session))) {
            return holder.banner_recipient(id, cx).is_some_and(|to| crate::notify::assistant_allowed(&to.assistant, kind));
        }
        let seen = holder.assistants_seen();
        holder.assistant_of_pane(id, &seen.snapshot, cx).is_none_or(|bot| crate::notify::assistant_allowed(bot.as_str(), kind))
    }

    pub(super) fn bell(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.attend(id, Kind::Bell, None, None, window, cx);
        let in_view = self
            .tabs
            .get(self.active)
            .is_some_and(|tab| self.float.holds(tab, id));
        if in_view && self.config.terminal.visual_bell {
            self.flash(id, cx);
        }
        cx.notify();
    }

    // ---- telling the user ----------------------------------------------------

    /// Whether the user is looking at this pane right now.
    pub(super) fn watched(&self, id: PaneId, window: &Window) -> bool {
        notify::window_active(window)
            && self.in_front
            && self
                .tabs
                .get(self.active)
                .is_some_and(|tab| tab.focused == id)
    }

    /// The person is looking at the pane that has the keyboard, in the tab in front, in a window that is in front: a finish of it that was told to the system has been seen, and the
    /// next one is news again (`finish_told`). Asked at every frame, where the dot of that pane is put out as well (`sync_focus`).
    pub(super) fn finish_seen(&mut self, window: &Window) {
        // The window is in front: what was told of the Manager's helpers while it was away has been seen, and the next end begins a new notice (`helper_notice.rs`).
        if notify::window_active(window) {
            self.helper_ends.clear();
        }
        if self.finish_told.is_empty() {
            return;
        }
        // A pane that has gone keeps no place.
        self.finish_told.retain(|id| self.panes.contains_key(id));
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused)
            && self.watched(id, window)
        {
            self.finish_told.remove(&id);
        }
    }

    /// Whether `process` is the program of one of the agents that could be offered. Every pane asks it at every look, and working it out is a parse of the command
    /// lines of every candidate, so the answer is kept for as long as the candidates are the ones it was worked out from.
    pub(super) fn is_agent(&self, process: &str) -> bool {
        let mut known = self.agent_programs.borrow_mut();
        if known.made_from != self.candidates {
            known.programs = self.candidates.iter().flat_map(|agent| agent.binaries()).map(str::to_string).collect();
            known.made_from = self.candidates.clone();
        }
        known.programs.contains(process)
    }

    /// What a program is called when something is said about it: an agent
    /// by its name, anything else as it was started.
    pub(super) fn program_name(&self, program: &str) -> String {
        self.candidates
            .iter()
            .find(|agent| agent.binaries().contains(&program))
            .map_or_else(|| program.to_string(), |agent| agents::plain(&agent.name).to_string())
    }

    // ---- agents that are not known by name -----------------------------------

    /// The program in front of a pane, when it could be an agent that Cursio
    /// does not know by name: not a shell, not an agent that is followed
    /// already, and a name that can be written in the config.
    pub(super) fn unknown_program(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return None;
        }
        let program = terminal.process.as_deref()?;
        (!is_shell(program) && !self.is_agent(program) && agent_sense::teachable(program))
            .then(|| program.to_string())
    }

    /// Looks at what the programs in the panes show, to tell an agent that is
    /// not known by name. It only ever suggests.
    fn look_for_unknown_agents(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let program = self.unknown_program(id, cx).filter(|program| {
                !agent_sense::never(program) && !self.not_agents.contains(program)
            });
            let Some(pane) = self.panes.get_mut(&id) else {
                continue;
            };
            let terminal = pane.terminal.clone();
            // An agent that says what it is needs no guessing at, and a
            // command that is over in a moment is not one.
            let program = program.filter(|_| {
                let terminal = terminal.read(cx);
                terminal.status.is_none() && terminal.running_for().is_some_and(|ran| ran >= SENSE_AFTER)
            });
            // A screen that has printed nothing since it was read is the screen that was read: what that look made of it is taken again, and the text is not made.
            let unchanged = pane.sense_read.is_some_and(|at| at.elapsed() < SCREEN_REREAD && !terminal.read(cx).printed_since(at));
            if program.is_some() && !unchanged {
                pane.sense_read = Some(Instant::now());
            }
            changed |= pane.sense.look_as(program.as_deref(), unchanged, || terminal.read(cx).screen_text());
        }
        if changed {
            cx.notify();
        }
    }

    /// The program of a pane that looks like an agent Cursio could follow,
    /// when the user has not said no.
    pub(super) fn suggestion(&self, id: PaneId) -> Option<String> {
        let program = self.panes.get(&id)?.sense.seems()?;
        (!self.not_agents.contains(program) && !self.is_agent(program)).then(|| program.to_string())
    }

    /// The user said that a program is an agent: it is written in the config,
    /// where the agents to follow are, and followed from then on.
    pub(super) fn teach(&mut self, program: &str, id: PaneId, cx: &mut Context<Self>) {
        let name = agents::title_of(program);
        match config_edit::save(&[Change::AddProgram(program.to_string())]) {
            Ok(_) => {
                cx.emit(WorkspaceEvent::ConfigChanged);
                self.say(id, tr_f!("Tracking {name}", name = name), false, cx);
            }
            Err(error) => {
                eprintln!("cursio: {error}");
                self.say(id, tr!("The settings file was not saved").to_string(), true, cx);
            }
        }
    }

    /// The user said that a program is no agent, whatever it looks like.
    pub(super) fn not_an_agent(&mut self, program: &str, cx: &mut Context<Self>) {
        self.not_agents.insert(program.to_string());
        cx.notify();
    }

    /// What a pane is called when something is said about it: the name of
    /// its tab, else the agent it runs, else what the tab would say.
    pub(super) fn pane_name(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        // The name that a person gave the pane is the first word for it (`pane_names.rs`).
        if let Some(name) = self.given_name(id) {
            return name.to_string();
        }
        if let Some(name) = self.own_name(id) {
            return name.to_string();
        }
        if let Some(name) = self
            .tabs
            .iter()
            .find(|tab| self.float.holds(tab, id))
            .and_then(|tab| tab.name.clone())
        {
            return name;
        }
        let Some(pane) = self.panes.get(&id) else {
            return tr!("Terminal").to_string();
        };
        // The Browser is called by its page (`browser_view::pane`); the shell under it has no name to be told by.
        if pane.browser.is_some() {
            return self.browser_name();
        }
        let terminal = pane.terminal.read(cx);
        // A Thread is called by its agent, as the rail and the banner of an ask call it: the program that carries it is Cursio's own, and the name of
        // its file is no word that a person knows the agent by.
        if let Some(who) = terminal.chat().and_then(|chat| crate::tabs::non_empty(Some(chat.who.as_str()))) {
            return who.to_string();
        }
        match terminal.process.as_deref() {
            Some(process) if !is_shell(process) => self.program_name(process),
            _ => self.heading_of(terminal),
        }
    }

    /// What the picture of a banner about the pane `id` is drawn from (`notify::picture`, b3508): the tile that the rail gives the pane (`pane_tile`), in the look of this window. Only the tile of a program that has a logo is a
    /// picture worth putting on a banner: a shell's prompt, a page's globe, a glyph that a person picked and the two letters of a program with no logo say nothing that the title does not, so those give none and their banner is told as it was.
    pub fn banner_look(&self, id: PaneId, cx: &gpui_kit::App) -> Option<crate::notify::picture::Look> {
        let (tint, face) = self.pane_tile(id, &self.agents(cx), cx)?;
        matches!(face, widgets::Face::Logo(_)).then_some(crate::notify::picture::Look { face, tint, theme: self.theme })
    }

    /// The words of a notification about a pane: it begins with where the pane is, its project and its tab (`banner_lead`), and says under that who speaks, what a program
    /// said first (`words`: its title, or the program that ended) and what happened. A program's own words are no agent's, so no agent is named for them. What the
    /// pane held is kept with the note, for the press on its banner to find again (`banner_anchor`).
    pub(super) fn note(
        &self,
        id: PaneId,
        kind: Kind,
        words: Option<String>,
        text: Option<String>,
        cx: &gpui_kit::App,
    ) -> Note {
        let anchor = self.banner_anchor(id, cx);
        if anchor.as_ref().is_some_and(|place| place.recipient.is_some()) || self.is_a_task_thread(id) {
            return Note {
                machine: self.machine.clone(),
                pane: id,
                kind,
                title: tr!("Cursio").to_string(),
                body: crate::notify::assistant_body(kind),
                anchor,
            };
        }
        let agent = if let Some(name) = self.assistant_tab_name(id, cx) {
            Some(name)
        } else if matches!(kind, Kind::Message | Kind::Told) { None } else { self.banner_agent(id, cx) };
        Note {
            machine: self.machine.clone(),
            pane: id,
            kind,
            title: self.banner_lead(id, cx),
            body: notify::address::said(agent.as_deref(), words.as_deref(), &body_of(kind, text)),
            anchor,
        }
    }

    /// The first half of `attend`: a pane that nobody watches is marked for a look, and a tab behind whose agent ended its turn or asked hops once,
    /// if the person asked for that (`tab_bounce`), and says what the agent asks, if the person asked for that too (`tab_words`). Whether the pane is watched is given back.
    fn mark_for_a_look(&mut self, id: PaneId, kind: Kind, window: &Window, cx: &mut Context<Self>) -> bool {
        let watched = self.watched(id, window);
        if !watched {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
            }
            self.report_attention(cx);
        }
        self.bounce_tab(id, kind, window, cx);
        self.announce_on_tab(id, kind, window, cx);
        watched
    }

    /// Whether another pane of the family that `id` is of asks or has failed now. The Board counts such a family as one call and lets a pane that only
    /// ended travel with it (`overview::lay_out`), so the end of that pane is marked and is not told to the system: the ask or the failure is, once.
    /// A family is the panes under one head, found all the way up as the Board finds it; a family that goes round has no head and is alone.
    fn family_speaks(&self, id: PaneId, cx: &Context<Self>) -> bool {
        let top_of = |from: PaneId| {
            let mut at = from;
            for _ in 0..=self.panes.len() {
                match self.session.parent_pane(at).filter(|parent| *parent != at && self.panes.contains_key(parent)) {
                    Some(parent) => at = parent,
                    None => return at,
                }
            }
            from
        };
        let top = top_of(id);
        self.panes.iter().any(|(&other, pane)| {
            other != id
                && top_of(other) == top
                && matches!(pane.terminal.read(cx).status.as_ref().map(|status| status.state), Some(AgentState::Waiting | AgentState::Error))
        })
    }

    /// Something happened in a pane that wants a look. If nobody is watching
    /// it, it is marked; if the window is away, the system is told as well.
    pub(super) fn attend(
        &mut self,
        id: PaneId,
        kind: Kind,
        words: Option<String>,
        text: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let watched = self.mark_for_a_look(id, kind, window, cx);
        // What is said of a pane is what its folder says: a project may keep its panes quiet, or have them speak up.
        let settings = self.settings_of_pane(id, cx).notifications;
        let (wanted, toned) = self.told_by_grid(kind, &settings);
        // An ask or a failure is news in its own right: it tells every time, and a finish after it is told again.
        if matches!(kind, Kind::Waiting | Kind::Failed) {
            self.finish_told.remove(&id);
        }
        // A finish that comes while an earlier one of the pane was told and has not been looked at tells the system nothing more: the first banner is still there to be
        // answered, and an agent that starts turns of its own (a loop, a schedule) would ring at every one of them. The dot and the count were marked above and stay.
        let repeat = matches!(kind, Kind::Finished) && self.finish_told.contains(&id);
        // A muted tab keeps its dot, above, and tells the system nothing: no banner and no sound (`tab_mute.rs`).
        if (wanted || toned) && !notify::window_active(window) && !watched && !self.pane_muted(id) && !repeat
            && !(kind == Kind::Waiting && self.is_a_task_thread(id))
            && self.assistant_allows_notice(id, kind, cx) {
            let note = self.note(id, kind, words, text, cx);
            // The ends of a Manager's helpers that come together are ONE notice in the Manager's name (`helper_notice.rs`), told as one banner that grows and with the sound of its first
            // end only. A helper that is alone in its burst, an ask, a failure and every pane that has no Manager here are told as they always were.
            if let Some((group, helpers)) = self.helpers_together(id, kind, cx) {
                if wanted {
                    cx.emit(WorkspaceEvent::NotifyHelpers { note: group, helpers });
                }
            } else {
                if wanted {
                    cx.emit(WorkspaceEvent::Notify(note.clone()));
                }
                if toned {
                    cx.emit(WorkspaceEvent::Tone(note));
                }
            }
            if matches!(kind, Kind::Finished) {
                self.finish_told.insert(id);
            }
        }
        cx.notify();
    }

    /// A program asked for a banner (`cursio notify`, which the server counted and cut: `notify_verb`). The window that HAS the pane says it as
    /// it says what a program asked for itself, `attend`'s way: a dot on the tab while the pane is not looked at, and the system's banner when the
    /// window is away, with the project and the tab over the words (the title the caller gave is the first of them) and a click that goes to
    /// the tab. A window that does not have the pane has nothing to do, so with two windows the one that owns it shows it. A banner of no pane
    /// belongs to no tab: it is said by the system whether or not the window is in front, since nothing in the window would show it (a script
    /// outside Cursio asked, and its person is told), under the same switches (`notifications.enabled` and `programs`).
    pub(super) fn banner_told(&mut self, pane: Option<u32>, title: Option<String>, text: String, noted: bool, window: &Window, cx: &mut Context<Self>) {
        match pane {
            Some(id) if self.panes.contains_key(&id) => {
                // What became of an Automation that the agent of the pane asked for is also a line of its Thread, which stays after the banner is gone (`Reply::Banner::noted`).
                if noted {
                    self.thread_line(id, &text, cx);
                }
                self.attend(id, Kind::Told, title, Some(text), window, cx);
            }
            Some(_) => {}
            None => {
                if self.config.notifications.enabled && self.config.notifications.programs {
                    let title = crate::notify_verb::banner_title(None, title.as_deref());
                    cx.emit(WorkspaceEvent::Notify(Note { machine: self.machine.clone(), pane: 0, kind: Kind::Told, title, body: text, anchor: None }));
                }
            }
        }
    }

    /// Puts `text` in the Thread of the pane as a plain note that stays; a pane that shows no Thread (a program of its own) has it as the note that every pane has, for a moment.
    fn thread_line(&mut self, id: PaneId, text: &str, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        if terminal.read(cx).chat().is_some() {
            terminal.update(cx, |terminal, cx| terminal.note_plainly(text, cx));
        } else {
            self.say_plain_for(id, text.to_string(), SETTLED, cx);
        }
    }

    /// Whether a banner is wanted for something of this `kind`, and whether a tone is, by what the folder of the pane says (`settings`).
    /// What asks, what failed, what finished and what began to work each have a Banner cell and a Sound cell in the notification grid
    /// (`config::grid`); the bell, a program's own words and a limit that has reset keep the switches they always had, and no tone.
    pub(super) fn told_by_grid(&self, kind: Kind, settings: &crate::config::NotificationConfig) -> (bool, bool) {
        use crate::config::grid;
        match kind.grid_state() {
            Some(state) => (
                grid::fires_in(state, grid::Way::Banner, settings, self.config.dock()),
                grid::tone_in(state, settings, &self.config.notifications),
            ),
            None => {
                let switch = match kind {
                    Kind::Bell => settings.bell,
                    Kind::Message | Kind::Told => settings.programs,
                    // Told by `limit_resume`, which asks for its own switch; it never comes through here.
                    _ => settings.limit_reset,
                };
                (settings.enabled && switch, false)
            }
        }
    }

    /// An agent in a pane began to work. Nothing is wanted of the person, so the pane is not marked as one that wants a look: there is a
    /// banner or a tone for it only where the Working row of the grid says so, and only while the window is away and the pane is not
    /// being watched, as for everything else.
    fn work_began(&mut self, id: PaneId, window: &Window, cx: &mut Context<Self>) {
        if notify::window_active(window) || self.watched(id, window) || self.pane_muted(id) || !self.assistant_allows_notice(id, Kind::Working, cx) {
            return;
        }
        let settings = self.settings_of_pane(id, cx).notifications;
        let (wanted, toned) = self.told_by_grid(Kind::Working, &settings);
        if !wanted && !toned {
            return;
        }
        let text = self.pane_says(id, Some(AgentState::Working), cx, |view| view.sentence());
        let note = self.note(id, Kind::Working, None, Some(text), cx);
        if wanted {
            cx.emit(WorkspaceEvent::Notify(note.clone()));
        }
        if toned {
            cx.emit(WorkspaceEvent::Tone(note));
        }
    }

    /// An agent in a pane said how it is (see `hooks`). Waiting, done and
    /// failing want a look; going on with the work does not.
    pub(super) fn status_changed(
        &mut self,
        id: PaneId,
        was: Option<AgentState>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(status) = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).status.clone())
        else {
            cx.notify();
            return;
        };
        self.note_diary_agent(id, status.state, cx);
        if was != Some(status.state) {
            crate::diag_live::events::record(crate::diag_live::events::Kind::Agent, &format!("{}: {}", self.pane_name(id, cx), status.state.word()));
        }
        // An agent that stops for the person, or on an error, brings its session back from a snooze (`session_sleep`); one that goes on working, or finishes, does not.
        if was != Some(status.state) {
            self.snooze_pane_news(id, status.state, cx);
        }
        // What the notification says is what every place says of the agent (`activity`): what it asks, how its turn ended, what failed.
        match notify::agent_kind(status.state) {
            Some(Kind::Waiting) => {
                let text = self.pane_says(id, Some(AgentState::Waiting), cx, |view| view.sentence());
                self.attend(id, Kind::Waiting, None, Some(text), window, cx);
            }
            Some(Kind::Finished) => {
                // A family that has a pane that asks or failed is told once, by that pane (`family_speaks`): this end is marked and goes with it.
                if self.family_speaks(id, cx) {
                    self.mark_for_a_look(id, Kind::Finished, window, cx);
                } else {
                    let text = self.pane_says(id, Some(AgentState::Done), cx, |view| view.card().text());
                    self.attend(id, Kind::Finished, None, Some(text), window, cx);
                }
            }
            Some(Kind::Failed) => {
                let text = self.pane_says(id, Some(AgentState::Error), cx, |view| view.sentence());
                self.attend(id, Kind::Failed, None, Some(text), window, cx);
            }
            None => {
                // Answered, or on to the next thing: nothing is wanted now. A finish whose dot was already out when the work began was dealt with (a look, or the rail's clear) and is not
                // unread any more; one whose dot is still there stays unread through the work that follows, so that the next finish is not told again (`finish_told`).
                if let Some(pane) = self.panes.get_mut(&id) {
                    if !pane.attention && was != Some(AgentState::Working) {
                        self.finish_told.remove(&id);
                    }
                    pane.attention = false;
                }
                self.report_attention(cx);
                // The grid's Working row: that work began is told only where a person turned that on, and wants nothing of them.
                if status.state == AgentState::Working && was != Some(AgentState::Working) {
                    self.work_began(id, window, cx);
                }
            }
            Some(Kind::Bell | Kind::Message | Kind::Reset | Kind::Told | Kind::Working) => {}
        }
        cx.notify();
    }

    /// The program that was in the foreground ended.
    pub(super) fn finished(
        &mut self,
        id: PaneId,
        program: &str,
        took: Duration,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // An agent that the window itself asked to end, to let it sleep (`asleep_watch`), did not finish: it says nothing of going, and its tab is no mark of what ended.
        if self.is_going_to_sleep(id) {
            return;
        }
        // The list of what goes on keeps the tab of a program that ended, until it is seen (`idle_tabs.rs`, `activity_idle`).
        self.idle_finished(id, window, cx);
        let settings = self.settings_of_pane(id, cx).notifications;
        if settings.finished_after == 0 || took < Duration::from_secs(settings.finished_after) {
            return;
        }
        // With the banners off a command that ended still has its tone, where a person turned the tone of Done on.
        let (_, toned) = self.told_by_grid(Kind::Finished, &settings);
        if !settings.enabled && !toned {
            return;
        }
        let text = tr_f!("Finished after {}", notify::how_long(took));
        let title = self.program_name(program);
        self.attend(id, Kind::Finished, Some(title), Some(text), window, cx);
    }

    /// Starts looking, now and then, for agents that have gone quiet.
    pub(super) fn start_listening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_looking_for_quiet(window, cx);
        let mut news = self.session.news();
        self._news = Some(cx.spawn_in(window, async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(news) = news.next().await {
                if this
                    .update_in(cx, |this, window, cx| this.on_news(news, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
        // The server is told whether this window is away, which is how it comes to tell this window who else is attached (b3716): after the news is taken, so that the first word is heard.
        self.session.tell_away(!notify::window_active(window));
        self.start_asking_for_runs(window, cx);
        self.plugins_ask();
        self.plugin_prompts_declare();
        // This window shows the workflow runs on the card of the agents (`cursio workflow`); a server that does not know them is not told, and the session says it again on every connection.
        self.session.request(&crate::wire::Request::Workflow { verb: crate::wire::WorkflowVerb::Watch, pane: None });
        // This window carries out the arranging of panes that a command line asks for (`cursio pane split`, `cursio tab rename`); a server that does not read it is not told, and the session says it again on every connection.
        self.session.request(&crate::wire::Request::Arranges);
        // And that it knows the verbs that came after the first seven (`cursio pane park`, `cursio tab pin` ...): a server that has the word offers them only to a window that said it, so one that stayed open through an update is told to restart.
        self.session.request(&crate::wire::Request::ArrangesMore);
        self.luau_listen(window, cx);
        self.start_update_check(cx);
        self.start_shortcut_change(cx);
        self.start_clean_merged(cx);
        self.start_dispatch_watch(cx);
        self.start_reading_models(cx);
        self.link_command_at_first_run(cx);
    }

    /// Looks, now and then, for agents that have gone quiet: the part of listening that a window with one agent in it (`agent_window.rs`) does for itself, while the
    /// first window of the process hears the server's news for both.
    pub(super) fn start_looking_for_quiet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // How often to look is set by the shortest wait that is asked anywhere: a project may ask for less than the general number.
        let idle = self.config.agent_idle_anywhere();
        let every = Duration::from_millis(if idle == 0 { 1000 } else { (idle * 500).clamp(250, 1000) });
        self._quiet = Some(cx.spawn_in(window, async move |this, cx| {
            // A window can stay open for days. Share the existing wakeup and
            // the manual check's daily deadline, backoff and single task.
            let mut last_check = Instant::now();
            loop {
                cx.background_executor().timer(every).await;
                let looked = this.update_in(cx, |this, window, cx| {
                    if last_check.elapsed() >= Duration::from_secs(300) {
                        last_check = Instant::now();
                        this.check_due_agents(crate::update_check::now(), cx);
                    }
                    this.look_for_quiet(window, cx);
                });
                if looked.is_err() {
                    break;
                }
            }
        }));
    }

    /// Something happened to the panes that this window did not do: the
    /// command line started one, named one, or closed one.
    pub(super) fn on_news(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        // The news of a pane that is in a window of its own is that window's (`agent_window.rs`).
        if self.tell_agent_window(&news, cx) {
            return;
        }
        match news {
            News::Appeared(info) => self.appeared(&info, window, cx),
            News::Named { pane, name } => {
                let by_program = self.panes.get(&pane).and_then(|entry| entry.own_name.clone());
                if let Some(entry) = self.panes.get_mut(&pane) {
                    entry.own_name = tabs::non_empty(name.as_deref()).map(str::to_string);
                }
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|tab| matches!(tab.root, Node::Leaf(only) if only == pane))
                {
                    // A program's word (`cursio name`) never takes the place of a name that a person typed (`build105`, t1).
                    tab.name = tab_naming::after_program_named(tab.name.as_deref(), by_program.as_deref(), name.as_deref());
                }
                self.touch(cx);
                cx.notify();
            }
            News::Gone(pane) => {
                // A closed tab's program that the server kept has ended: no record offers it as alive any more (`closed_kept`).
                self.kept_gone(pane);
                self.close_unasked(&[pane], window, cx, |this, window, cx| this.close_pane_by_id(pane, window, cx));
            }
            News::Elsewhere(rows) => self.on_elsewhere(rows, window, cx),
            News::Runs(runs) => self.on_runs(runs, cx),
            // The note is on the rows of the pane that asked: they are drawn again. A pane that this window asked to put under a manager,
            // and that the caps refused, is said where the person is looking.
            News::Refused(parent) => {
                self.adoption_refused(parent, cx);
                cx.notify();
            }
            // The badge and the rows that are for a manager come and go with the mark, and the layout keeps it: it is saved.
            News::Manager { .. } => {
                self.touch(cx);
                cx.notify();
            }
            // A line came into the feed of a manager: the Sessions row and the strip over its chat are drawn again.
            News::Feed(_) => cx.notify(),
            // The helpers of a manager that are over changed: the block under its card on the Board is drawn again.
            News::Closed(_) => cx.notify(),
            // The helper's way of waking its Manager is said on its row: drawn again.
            News::WakeMode(_) => cx.notify(),
            // The server did not bring a helper back: its words stand on the row that asked.
            News::BackFailed { manager, id, message } => self.board_bring_back_refused(manager, id, &message, cx),
            // Who started a pane is what the family is drawn from (the roster, the rows under a manager, the Board): drawn again. A pane
            // that this window asked to put under a manager is said to be, where the person is looking.
            News::Parent(pane) => {
                self.parent_heard(pane, window, cx);
                cx.notify();
            }
            News::Plugins(list) => self.set_plugins(list, cx),
            News::PluginToast { plugin, level, title, sub, action } => self.plugin_toast(&plugin, &level, &title, sub.as_deref(), action, window, cx),
            News::PluginProblem(message) => self.plugin_problem(&message, window, cx),
            News::PluginSurface { plugin, panel, news } => self.plugin_surface_news(&plugin, &panel, news, window, cx),
            News::PluginFence { id, doc, error } => self.plugin_fence_answer(id, doc, error, cx),
            News::PluginProgress { what, text, done, error } => self.on_plugin_progress(what, text, done, error, cx),
            News::PluginOpened { plugin, opener, path, doc, error } => self.plugin_opened(plugins::OpenAnswer { plugin, opener, path, doc, error }, window, cx),
            News::PluginCompose { plugin, pane, text } => self.plugin_compose(&plugin, pane, &text, window, cx),
            News::TurnHold { pane, hold } => self.turn_hold_told(pane, hold, cx),
            News::PluginPlace { plugin, place, chip } => self.plugin_place(plugin, place, chip, cx),
            // Who else is attached to the server: one quiet line at the foot of the Sessions list (b3716).
            News::Attached { others, away, away_for } => self.attached_told(others, away, away_for, cx),
            // The programs of the server chose their colours for the ground of another window: the terminals here hold their text to a higher floor, and one line says why (b4939).
            News::ProgramsFor { dark, other_ground } => self.programs_for_told(dark, other_ground, cx),
            News::PluginPrompt { prompt, plugin, spec } => self.plugin_prompt_told(prompt, plugin, spec, window, cx),
            News::PluginPromptClosed(prompt) => self.plugin_prompt_closed(prompt, window, cx),
            // The runs that agents keep changed: the card of the agents of each Thread is drawn again, in this window and in the windows that hold an agent each.
            News::Workflow => {
                cx.notify();
                self.notify_agent_windows(cx);
            }
            // The server answered the bar under a pane that goes back through its tape (`replay_bar.rs`).
            News::Tape { pane, reach_ms, bursts, moment, said } => self.replay_told(pane, crate::replay::Told { reach_ms, bursts, moment, said }, cx),
            News::TabOpened { name, panes, layout, ratio, focus, .. } => {
                self.adopt_tab(name, &panes, layout.as_deref(), ratio, focus, window, cx);
            }
            News::TabShown { panes, .. } => self.tab_shown(&panes, window, cx),
            News::Banner { pane, title, text, noted } => self.banner_told(pane, title, text, noted, window, cx),
            // A command line asked for panes to be arranged (`workspace/arrange.rs`).
            News::Arrange { ticket, what, new } => self.arrange_asked(ticket, what, new.as_deref(), window, cx),
            News::Link(link) => {
                // The chip of this computer says how the conversation with it stands, and so do its panes.
                if let Some(name) = &self.machine {
                    let status = crate::machines::status_of(&link);
                    self.machines.update(cx, |machines, cx| machines.set_status(name, status, cx));
                }
                // A Computer that is reached again may answer with another server than the one it had (it restarted): the panes that went with the old one are made again (`carry_on_lost`).
                if link == crate::session::Condition::Up {
                    self.carry_on_lost_soon(window, cx);
                    self.channels_after_link();
                }
                // That the link came back, which the Threads at work on this Computer hear once, is counted by the session when it says so (`returns`, `session::tell`): this news is heard later, after a
                // turn may have begun that the return never found.
                cx.notify();
            }
            // The computer has not answered for a few seconds, or has: its chip offers `Retry now` while it does not, and the head of
            // each of its panes says it quietly (`pane_view::link_chip`).
            News::Quiet(quiet) => {
                if let Some(name) = &self.machine {
                    self.machines.update(cx, |machines, cx| machines.set_quiet(name, quiet, cx));
                }
                cx.notify();
            }
        }
    }

    /// Tries to reach this computer again now, without waiting for the pause to be over.
    pub fn reconnect_now(&mut self, cx: &mut Context<Self>) {
        self.session.reconnect_now();
        // The banner's button is a press of a new try as much as the chip's is: the chip says it is being made, as it does for its own (`Machines::reconnect`).
        if let Some(name) = &self.machine {
            self.machines.update(cx, |machines, cx| machines.show_a_retry_of(name, cx));
        }
        cx.notify();
    }

    /// The window came to the front: a link that was lost while it was away is picked up at once (`Session::pick_up_if_lost`). Whether it was lost.
    pub fn pick_up_lost_link(&mut self, cx: &mut Context<Self>) -> bool {
        let lost = self.session.pick_up_if_lost();
        if lost {
            cx.notify();
        }
        lost
    }

    /// A pane that was started from outside gets a tab of its own, behind
    /// the one in front: whoever started it did not ask for the window.
    /// A pane that a pane of this window began is the exception while its tab has room (`kids_beside`): it joins that tab beside its
    /// parent, takes no focus and is not announced, as there is no tab to tell of.
    pub(super) fn adopt(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.contains_key(&info.id) {
            return;
        }
        if info.exited == Some(0) {
            self.session.request(&Request::Close { pane: info.id });
            return;
        }
        // A shell that the server started anew in the place of a pane that this window holds (`restart`) stands where that pane stood.
        if let Some(old) = info.restarted_from
            && self.take_restart(info, old, window, cx)
        {
            return;
        }
        let beside = self.beside_its_parent(info, window);
        let pane = self.attach_pane(info, window, cx);
        if let Some((ix, target, axis)) = beside {
            self.tabs[ix].root.split(target, pane, axis);
            self.touch(cx);
            cx.notify();
            return;
        }
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.push(Tab {
            id,
            root: Node::Leaf(pane),
            focused: pane,
            name: info.name.clone(),
            kept_with: None,
            pinned: false,
            zoomed: None,
        });
        self.touch(cx);
        // Whoever started it did not ask for the window: the person is told, with a way to it.
        let ix = self.tabs.len() - 1;
        let who = self.tab_started_by(ix, cx);
        self.announce(ix, who, cx);
        cx.notify();
    }

    /// A tab of one or more panes that was started from outside (`cursio tab new`, MCP `tab_open`)
    /// is built with its preset layout and added as one tab behind the one in front; `focus` is that it asked to be brought forward.
    /// With the helpers in tabs of their own (`helpers_open`, the default) a row of panes that cannot all keep their least room in one tab
    /// (`kids_beside::keeps_its_least`) is a tab for each pane instead, in one note: eight panes in a window of 1024 points are eight tabs,
    /// listed under the pane that began them, and not a tab of panes too small to work in.
    #[allow(clippy::too_many_arguments)]
    fn adopt_tab(
        &mut self,
        name: Option<String>,
        infos: &[PaneInfo],
        layout: Option<&str>,
        ratio: Option<f32>,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut panes = Vec::with_capacity(infos.len());
        let mut own_names = Vec::with_capacity(infos.len());
        for info in infos {
            if self.panes.contains_key(&info.id) {
                continue;
            }
            if info.exited == Some(0) {
                self.session.request(&Request::Close { pane: info.id });
                continue;
            }
            panes.push(self.attach_pane(info, window, cx));
            own_names.push(info.name.clone());
        }
        let kind = layout.unwrap_or("top");
        let Some(root) = layout::preset_panes(kind, &panes, ratio) else {
            return;
        };
        if panes.len() > 1
            && self.config.orchestration.helpers_open == crate::config::HelpersOpen::Tab
            && !kids_beside::keeps_its_least(&root, self.panes_area(window))
        {
            // Each pane is called what it was started with, else what the call named the tab (a name that more than one tab has is told from the others by the list).
            for (at, (pane, own)) in panes.iter().zip(own_names).enumerate() {
                let wanted = own.or_else(|| name.clone());
                let id = self.next_tab;
                self.next_tab += 1;
                self.tabs.push(Tab {
                    id,
                    root: Node::Leaf(*pane),
                    focused: *pane,
                    name: wanted.as_deref().and_then(tabs::clean_name).or(wanted),
                    kept_with: None,
                    pinned: false,
                    zoomed: None,
                });
                self.touch(cx);
                // Only the first can be brought forward, and only when it was asked to be: the others are one note with it.
                self.arrived(self.tabs.len() - 1, focus && at == 0, window, cx);
            }
            cx.notify();
            return;
        }
        let focused = panes[0];
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.push(Tab {
            id,
            root,
            focused,
            name: name.as_deref().and_then(tabs::clean_name).or(name),
            kept_with: None,
            pinned: false,
            zoomed: None,
        });
        self.touch(cx);
        // Behind the one in front, unless it was asked to be brought forward and the person allows that: then it is said instead.
        self.arrived(self.tabs.len() - 1, focus, window, cx);
        cx.notify();
    }

    /// An agent that worked for a while and has stopped printing is done, or
    /// waiting for an answer.
    fn look_for_quiet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.look_for_quiet_elsewhere(cx);
        // A screen that took a line and went quiet is asked which messages it has, so that the press of `Show Thread` finds them (`switch_ahead`).
        self.ask_ahead_of_the_press(cx);
        self.idle_tick(window, cx);
        self.keep_awake(cx);
        // The window looks at itself as well as hearing the system: a word that was not said leaves its panes where they were for a second at most (`window_sight.rs`).
        self.look_at_window(window);
        self.tune_history(cx);
        self.let_idle_threads_sleep(window, cx);
        self.look_after_warm_adapters(window, cx);
        self.look_for_unknown_agents(cx);
        if self.look_at_silent_agents(cx) {
            cx.notify();
        }
        self.look_at_limits(window, cx);
        // The messages that wait for a moment that the person chose are looked at, each by its Thread (`send_later.rs`).
        self.look_at_later(crate::limits::now(), cx);
        // A finish that nobody looked at for a day counts as seen, and a pane the person has had in front for a second is looked at: the window may be quiet for longer than that
        // (`needs_order`).
        if self.let_go_of_old_finishes(cx) | self.settle_seen(window, cx) {
            self.report_attention(cx);
            cx.notify();
        }
        for id in std::mem::take(&mut self.asked) {
            if self.panes.contains_key(&id) {
                self.attend(id, Kind::Waiting, None, None, window, cx);
            }
        }
        // An agent that said it was at work, and went silent, was stopped.
        let at_work: Vec<Entity<Terminal>> = self
            .panes
            .values()
            .filter(|pane| pane.terminal.read(cx).status.is_some())
            .map(|pane| pane.terminal.clone())
            .collect();
        for terminal in at_work {
            terminal.update(cx, |terminal, cx| terminal.forget_stale(STALE_WORK, cx));
        }
        // Each is asked in its own folder: whether it is told at all, and how long it is quiet before it is, are what its project says.
        let agents: Vec<(PaneId, Entity<Terminal>, Duration, Duration)> = self
            .panes
            .iter()
            .filter_map(|(id, pane)| {
                let terminal = pane.terminal.read(cx);
                // An agent that says how it is needs no guessing at.
                if terminal.status.is_some() || !terminal.process.as_deref().is_some_and(|process| self.is_agent(process)) {
                    return None;
                }
                let settings = self.settings_in(terminal.cwd.as_deref()).notifications;
                if !settings.enabled || settings.agent_idle == 0 {
                    return None;
                }
                let quiet = Duration::from_secs(settings.agent_idle);
                Some((*id, pane.terminal.clone(), quiet, quiet.min(Duration::from_secs(3))))
            })
            .collect();
        for (id, terminal, quiet, work) in agents {
            if terminal.update(cx, |terminal, _| terminal.went_quiet(quiet, work)) {
                self.attend(id, Kind::Waiting, None, None, window, cx);
            }
        }
        // The tab of a finished helper that has stood calm for as long as the person asked goes last: what the looks above find is settled by now.
        self.close_calm_helpers(window, cx);
    }

    /// What a pane wants of the user, if anything, as the key to the next pane takes it (`needs_order`): how it stands in the one order of agents (`activity::Stand`: what waits
    /// comes first, then what failed, then whatever else finished or rang and has not been looked at), for how long it has stood so, and how many tabs it is after the one in front
    /// (`steps`). A finish that nobody looked at for a day wants none.
    fn wants(&self, id: PaneId, steps: usize, cx: &gpui_kit::App) -> Option<needs_order::Want> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let state = terminal.status.as_ref().map(|status| status.state);
        let stand = crate::activity::Stand::of(state, pane.attention);
        needs_order::Want::of(stand, terminal.status_age().unwrap_or_default(), steps)
    }

    /// Goes to the next pane that wants a look: the most pressing first, of two alike the one that has waited longest, and of two that have waited alike the nearest after the tab in
    /// front: the one place where the order of agents (`activity::rank`) gives way to where the person is, since a key that goes round has a front and a list has none. The pane it
    /// goes to keeps its ring until the person has had it in front for a second (`settle_seen`), so that a key pressed again at once goes on to the next and leaves this one to be looked at.
    /// Pressed again and again, of what is as pressing it goes to each pane before it goes to one twice (`next_walk`).
    pub fn next_attention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        let wants = self.wanting(cx);
        let chosen = self.next_walk.goes_to(front, &wants, Instant::now());
        if let Some(id) = chosen {
            let rang = self.panes.get(&id).is_some_and(|pane| pane.attention);
            self.reveal(id, window, cx);
            if rang && let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
                pane.in_front_since = None;
                self.report_attention(cx);
            }
        }
    }

    /// Every pane that wants a look and what it wants, in the order that the key meets them: the tabs after the one in front, round to it, which comes last, and then the parked panes. The pane
    /// in front, which the person is looking at, is among them where it wants one: it is never the answer, and the walk of the key reads it to know what is still asked. Nothing in a window with no tab.
    fn wanting(&self, cx: &gpui_kit::App) -> Vec<(PaneId, needs_order::Want)> {
        let count = self.tabs.len();
        let mut found = Vec::new();
        if count == 0 {
            return found;
        }
        for step in 1..=count {
            let ix = (self.active + step) % count;
            for id in self.float.panes(&self.tabs[ix]) {
                if let Some(want) = self.wants(id, step, cx) {
                    found.push((id, want));
                }
            }
        }
        // The parked panes come after every tab: a card that asks is as pressing as a pane that does, and is dealt into the tab in front.
        for id in self.parked_panes.iter().copied() {
            if let Some(want) = self.wants(id, count + 1, cx) {
                found.push((id, want));
            }
        }
        found
    }

    /// The pane that `next_attention` goes to when it has no memory of where it went (its first press), or None where no pane wants a look (and in a window with no tab): the palette lists the row
    /// only where there is one. The pane in front, which the user is looking at, is not what is wanted; another pane of its tab may be.
    pub(super) fn next_wanted(&self, cx: &gpui_kit::App) -> Option<PaneId> {
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        self.wanting(cx).into_iter().filter(|(id, _)| Some(*id) != front).min_by_key(|(_, want)| want.order()).map(|(id, _)| id)
    }

    /// What the person looks at counts as seen once the pane has been in front, in a window that is in front, for as long as `needs_order::seen_after` says: a pane that is only passed
    /// through keeps its ring. The pane in front has its time noted, and every other pane loses what it had. Whether a ring went out is given back.
    pub(super) fn settle_seen(&mut self, window: &Window, cx: &gpui_kit::App) -> bool {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return false;
        };
        // A pane that was marked as unread while it was in front is left alone until it has been left (`unread_marks.rs`).
        let in_sight = self.unread.looks_at(front) && notify::window_active(window) && self.in_front;
        let after = needs_order::seen_after();
        let mut went = false;
        for (id, pane) in self.panes.iter_mut() {
            if !in_sight || *id != front {
                pane.in_front_since = None;
                continue;
            }
            let since = *pane.in_front_since.get_or_insert_with(Instant::now);
            if pane.attention && needs_order::seen_by(since.elapsed(), after) {
                pane.attention = false;
                went = true;
            }
        }
        if went && !self.notices_list.task_routes.is_empty() {
            let tasks = self.notice_tasks();
            for route in self.notices_list.task_routes.values() {
                if let Some(task) = tasks.get(&route.id)
                    && task.round == route.round && self.task_destination(task, cx).is_some_and(|(pane, _)| pane == front) {
                    route.acknowledge();
                }
            }
        }
        went
    }

    /// A finish that nobody looked at for a day counts as seen: the pane's ring goes out, as if the person had looked (`needs_order::gone_by`). A ring that the person put on by hand
    /// (`Mark as unread`) and a pane with no finish to date stay. Whether a ring went out is given back.
    pub(super) fn let_go_of_old_finishes(&mut self, cx: &gpui_kit::App) -> bool {
        let old: Vec<PaneId> = self
            .panes
            .iter()
            .filter(|(id, pane)| {
                pane.attention && !self.unread_by_hand(**id) && {
                    let terminal = pane.terminal.read(cx);
                    matches!(terminal.status.as_ref().map(|status| status.state), Some(AgentState::Done)) && terminal.status_age().is_some_and(needs_order::gone_by)
                }
            })
            .map(|(id, _)| *id)
            .collect();
        for id in &old {
            if let Some(pane) = self.panes.get_mut(id) {
                pane.attention = false;
            }
        }
        !old.is_empty()
    }

    /// Whether `reveal` has a pane to bring in front: it is in a tab of this window (or in a float of it), or parked and dealt back by the asking. What a name
    /// that opens a pane asks before it is a button (`ChatView::pane_is_there`).
    pub(super) fn pane_can_be_shown(&self, id: PaneId) -> bool {
        self.tabs.iter().any(|tab| self.float.holds(tab, id)) || self.is_parked(id)
    }

    /// Brings a pane in front of the user, as when its notification is
    /// clicked.
    pub fn reveal(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else {
            // An agent in a window of its own is brought in front by bringing its window, and a pane of the window that a window of an agent was made from by bringing that one
            // (`agent_window.rs`); a parked pane that is asked for is dealt into the tab in front: that is how it is brought in front of the user.
            return self.raise_agent_window(id, cx) || self.reveal_at_home(id, cx) || (self.is_parked(id) && self.deal_back(id, window, cx));
        };
        self.active = ix;
        self.tabs[ix].focused = id;
        self.scroll_to_tab(ix);
        self.drag = None;
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
        }
        self.finish_told.remove(&id);
        self.report_attention(cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        true
    }

    /// Brings a pane in front to be answered: what the Answer of a card of the Board does. It is `reveal`, and
    /// the keyboard goes to the card that asks in the thread, so that Enter or Tab works at once (`hand_keyboard_to_card`). A thread that
    /// is opened any other way keeps the keyboard in its field.
    pub(super) fn reveal_to_answer(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.reveal(id, window, cx) {
            return false;
        }
        self.hand_keyboard_to_card(id, window, cx);
        true
    }

    /// The keyboard goes to the card that asks in the thread of pane `id`, when that is what the pane shows and something asks in it.
    pub(super) fn hand_keyboard_to_card(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else {
            return false;
        };
        chat.update(cx, |chat, cx| chat.ask_answer_here(window, cx))
    }

    /// The keyboard goes back to where a sheet over the window took it from: to the pane that had it and, in that pane's Thread, to the card that asks where the keyboard was in the card
    /// and the question still waits (its keys and the ring on its buttons are as the person left them). Where the card has gone, or the keyboard was somewhere else, it is where
    /// `focus` puts it, in the field of the pane: a card that goes with the keyboard in it leaves it there too (`ask_sync`).
    pub(crate) fn give_the_keyboard_back(&mut self, place: Option<gpui_kit::FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        let Some(place) = place else { return };
        let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return };
        if chat.read(cx).card_keeps_the_place(&place, window, cx) {
            window.focus(&place, cx);
        }
    }

    /// Lights the pane up for a moment, so that a bell is not missed by
    /// someone with the sound off. A pane that is still flashing from the
    /// last bell is left to finish: a program ringing in a loop must not
    /// strobe.
    pub fn flash(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        if pane.flash.is_some() {
            return;
        }
        self.flashes += 1;
        let flash = self.flashes;
        pane.flash = Some(flash);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = this.panes.get_mut(&id)
                    && pane.flash == Some(flash) {
                        pane.flash = None;
                        cx.notify();
                    }
            });
        })
        .detach();
    }

    /// Says, for a moment, that something was copied: with a copy that
    /// happens on its own, a person would not know otherwise.
    pub(super) fn note_copy(&mut self, id: PaneId, chars: usize, cx: &mut Context<Self>) {
        let mut said = if chars > 1 { tr_n!(chars, "Copied {n} character", "Copied {n} characters") } else { tr!("Copied").to_string() };
        // Something worth copying is often something to ask about: the first
        // few times, with an agent to ask, the note says how.
        if chars >= ASK_HINT_FROM
            && self.ask_hints < ASK_HINTS
            && let Some(asked) = match self.who(cx).0 {
                Who::Here(name) | Who::One(name) => Some(name),
                Who::Many => Some(tr!("an agent").to_string()),
                Who::Nobody => None,
            }
        {
            self.ask_hints += 1;
            // The key that asks is the Mac's as it was said, and a PC's where the window binds another there (a PC with none leaves the key out).
            if let Some(keys) = crate::keymap::live::keys_or("ask-agent", "\u{21e7}\u{2318}A") {
                said = tr_f!("{said} \u{b7} {keys} asks {asked}", said = said, keys = keys, asked = asked);
            }
            self.say_for(id, said, false, SETTLED, cx);
            return;
        }
        self.say(id, said, false, cx);
    }

    /// Says something about a pane, in the window's column of notices, for a moment (longer when it says that something could not be done: `note_lasts`).
    pub(super) fn say(&mut self, id: PaneId, text: String, bad: bool, cx: &mut Context<Self>) {
        self.say_for(id, text, bad, notice::note_lasts(bad), cx);
    }

    /// Says something about the whole window, as a note of the pane that
    /// has the keyboard: that the settings were taken up, or what is wrong
    /// with them. A window with no tab has no such pane, and says it on the line
    /// at its foot (`notice`).
    pub fn say_here(&mut self, text: String, bad: bool, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            // A window with no tab has no pane to speak for: its own line at the foot says it (b341).
            self.notice(text, bad, cx);
            return;
        };
        self.say_for(id, text, bad, if bad { TROUBLED } else { SETTLED }, cx);
    }

    /// `say_here` for what failed and why: it stays until the person puts it away (a click on it), where a refusal goes after seven seconds.
    pub fn say_here_error(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            self.notice_error(text, cx);
            return;
        };
        self.say_error(id, text, cx);
    }

    pub(super) fn say_for(&mut self, id: PaneId, text: String, bad: bool, lasts: Duration, cx: &mut Context<Self>) {
        self.say_note(id, text, bad, lasts, false, cx);
    }

    /// `say_for` for words that only tell: what is going on, what the person asked to stop, that there was nothing to do. It has no mark, which a tick would give as a success and a triangle as a fault.
    pub(super) fn say_plain_for(&mut self, id: PaneId, text: String, lasts: Duration, cx: &mut Context<Self>) {
        self.say_note(id, text, false, lasts, false, cx);
        if let Some(note) = self.panes.get_mut(&id).and_then(|pane| pane.note.as_mut()) {
            note.plain = true;
        }
    }

    /// `say_plain_for` in the pane in front, the way `say_here` speaks: a window with no tab has the line at its foot, which has no mark for words that are not a fault.
    pub(super) fn say_plain_here(&mut self, text: String, cx: &mut Context<Self>) {
        self.say_plain_here_for(text, SETTLED, cx);
    }

    /// `say_plain_here` for words that stay for `lasts`.
    fn say_plain_here_for(&mut self, text: String, lasts: Duration, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            self.notice(text, false, cx);
            return;
        };
        self.say_plain_for(id, text, lasts, cx);
    }

    /// The one voice of the questions that the same press answers (`confirm.rs`: closing a tab, a pane or the others, a project's tabs, the quit, a shell's restart, taking a pin off). The words are a question and no
    /// result, so they have no mark of success, and they stay as long as the question is kept (`confirm::KEPT_FOR`): the press that answers it is taken for that long, and a note that went after
    /// `SETTLED` left a question open that nobody could read. They are said in the pane in front of the window that was pressed, which is the window of this workspace.
    pub fn put_question(&mut self, words: String, cx: &mut Context<Self>) {
        self.say_plain_here_for(words, confirm::KEPT_FOR, cx);
        self.asked_in = self.tabs.get(self.active).map(|tab| tab.focused).and_then(|id| Some((id, self.panes.get(&id)?.note.as_ref()?.id)));
    }

    /// A question that the same press answers is closed (answered, or void because what it asked about changed): the press that asks next asks anew (`Confirm::forget`), and its words go with it,
    /// where they still stand, so that no pane keeps saying `again to confirm` for a thing that was done.
    pub(super) fn question_over(&mut self, cx: &mut Context<Self>) {
        self.closing_pinned.forget();
        self.question_words_away(cx);
    }

    /// The words of the last question (`put_question`) are taken away, where they are still the pane's note: a note that came after them is not theirs.
    pub(super) fn question_words_away(&mut self, cx: &mut Context<Self>) {
        let Some((id, which)) = self.asked_in.take() else { return };
        let Some(pane) = self.panes.get_mut(&id) else { return };
        if pane.note.as_ref().is_some_and(|note| note.id == which) {
            pane.note = None;
            cx.notify();
        }
    }

    /// What failed in a pane, and why: the note stays until the person puts it away, which a note of a few seconds never allowed (a failure that was gone before it was read).
    /// A pane has one note, and the next word said there takes its place, so the error is in the list of notices as well (`notice_of_the_foot`), as an error at the foot is: it is never lost to a
    /// "Copied" that came after it.
    pub(super) fn say_error(&mut self, id: PaneId, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, true, cx);
        self.put_note(id, text, true, None, false, cx);
    }

    /// `say_error` for what failed in the Thread's own bar (a push that git refused): it stands over the field, clear of the field's buttons.
    pub(super) fn say_error_above_field(&mut self, id: PaneId, text: String, cx: &mut Context<Self>) {
        self.notice_of_the_foot(&text, true, cx);
        self.put_note(id, text, true, None, true, cx);
    }

    /// `say_for`, and where the note stands: over the Thread's field when `above_field` (see `PaneNote`), at the foot of the window when not.
    pub(super) fn say_note(&mut self, id: PaneId, text: String, bad: bool, lasts: Duration, above_field: bool, cx: &mut Context<Self>) {
        self.put_note(id, text, bad, Some(lasts), above_field, cx);
    }

    /// The note of a pane: it goes after `lasts`, or stays until it is put away (none). A note that the pointer is on when its time is up is kept (`note_ended`).
    fn put_note(&mut self, id: PaneId, text: String, bad: bool, lasts: Option<Duration>, above_field: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        self.notes += 1;
        let which = self.notes;
        pane.note = Some(PaneNote {
            id: which,
            text,
            bad,
            lasts: lasts.unwrap_or(TROUBLED),
            above_field,
            error: lasts.is_none(),
            plain: false,
            hold: Default::default(),
        });
        cx.notify();
        let Some(wait) = lasts else { return };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.note_ended(id, which, cx));
        })
        .detach();
    }

    /// The time of the note `which` of the pane `id` is up: it goes, unless the pointer is on it, which keeps it until the pointer leaves. An error has no time.
    pub(super) fn note_ended(&mut self, id: PaneId, which: u64, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else { return };
        let Some(note) = pane.note.as_mut().filter(|note| note.id == which && !note.error) else { return };
        if note.hold.pinned() {
            note.hold.due = true;
            return;
        }
        pane.note = None;
        cx.notify();
    }

    /// The pointer came onto the note of a pane or left it: a note that goes by itself stays while the pointer is on it, and where its time ran out under the pointer it goes `AFTER_POINTER`
    /// after the pointer is gone. An error is not held: it does not go.
    pub(super) fn note_pointed(&mut self, id: PaneId, on: bool, cx: &mut Context<Self>) {
        let Some(note) = self.panes.get_mut(&id).and_then(|pane| pane.note.as_mut()).filter(|note| !note.error && note.id != u64::MAX) else { return };
        if note.hold.on == on {
            return;
        }
        note.hold.on = on;
        let (which, due) = (note.id, note.hold.due);
        if !on && due && !note.hold.read {
            note.hold.due = false;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(super::pill::AFTER_POINTER).await;
                let _ = this.update(cx, |this, cx| this.note_ended(id, which, cx));
            })
            .detach();
        }
        cx.notify();
    }

    /// The words that open the message of the note of a pane, or close it again, were pressed: a note that goes by itself stays while it is open, and where its time ran out meanwhile goes `AFTER_POINTER`
    /// after it is closed.
    pub(super) fn note_opened(&mut self, id: PaneId, open: bool, cx: &mut Context<Self>) {
        let Some(note) = self.panes.get_mut(&id).and_then(|pane| pane.note.as_mut()).filter(|note| note.id != u64::MAX) else { return };
        if note.hold.read == open {
            return;
        }
        note.hold.read = open;
        let (which, due) = (note.id, note.hold.due);
        if !open && due && !note.hold.on && !note.error {
            note.hold.due = false;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(super::pill::AFTER_POINTER).await;
                let _ = this.update(cx, |this, cx| this.note_ended(id, which, cx));
            })
            .detach();
        }
        cx.notify();
    }

    /// A click on the note of a pane puts it away.
    pub(super) fn note_away(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.panes.get_mut(&id).and_then(|pane| pane.note.take()).is_some() {
            cx.notify();
        }
    }

    /// The panes of the tab in front that have a note to show, in the order that the tab lays them out: a zoomed pane hides the others, and a pane of a tab that is not in front is not seen, so
    /// its note is drawn when it is. The mark of a banner (`u64::MAX`) is no note.
    pub(super) fn panes_with_notes(&self) -> Vec<PaneId> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let seen = match tab.zoomed {
            Some(zoomed) => vec![zoomed],
            None => tab.root.leaves(),
        };
        seen.into_iter().filter(|id| self.panes.get(id).and_then(|pane| pane.note.as_ref()).is_some_and(|note| note.id != u64::MAX)).collect()
    }

    pub(super) fn pane_exited(&mut self, id: PaneId, code: i32, window: &mut Window, cx: &mut Context<Self>) {
        self.note_diary_ended(id, code, cx);
        // A shell that dies at once has something to say; leave it on screen.
        let young = self
            .panes
            .get(&id)
            .is_some_and(|pane| pane.started.elapsed() < Duration::from_secs(2));
        if code != 0 && young {
            cx.notify();
            return;
        }
        self.close_unasked(&[id], window, cx, |this, window, cx| this.close_pane_by_id(id, window, cx));
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use crate::testkit::wire::pane_info_for_test;
    use crate::workspace::popover_kit;

    fn test_pane_info(id: PaneId) -> PaneInfo {
        PaneInfo { pid: id + 100, cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
    }

    #[gpui_kit::test]
    fn hearing_that_a_pane_is_gone_closes_it_and_renaming_updates_its_single_pane_tab(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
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

            for id in [1, 2] {
                let attached = ws.attach_pane(&test_pane_info(id), window, cx);
                ws.session.unregister(attached);
                let tab_id = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab {
                    id: tab_id,
                    root: Node::Leaf(attached),
                    focused: attached,
                    name: None,
                    kept_with: None,
                    pinned: false,
                    zoomed: None,
                });
            }
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.on_news(News::Named { pane: 1, name: Some("server".to_string()) }, window, cx);
                assert_eq!(ws.tabs[0].name.as_deref(), Some("server"));

                // A pane started from outside is adopted as a new tab behind the active tab.
                ws.on_news(News::Appeared(Box::new(test_pane_info(3))), window, cx);
                ws.session.unregister(3);
                assert_eq!(ws.tabs.len(), 3);
                assert_eq!(ws.tabs[2].root.leaves(), vec![3]);
                assert_eq!(ws.active, 0);

                ws.on_news(News::Gone(1), window, cx);
                assert_eq!(ws.tabs.len(), 2);
                assert_eq!(ws.tabs[0].root.leaves(), vec![2]);
                assert!(!ws.panes.contains_key(&1));
            });
        });
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod names_window_tests;

#[cfg(test)]
mod banner_body_tests;

#[cfg(all(test, feature = "offscreen"))]
mod idle_cost_tests;
