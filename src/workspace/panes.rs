use super::*;

impl Workspace {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scheme: &'static Scheme,
        config: Config,
        session: Session,
        state: State,
        machine: Option<String>,
        machines: Entity<Machines>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let default_font_size = config.font.size.clamp(FONT_MIN, FONT_MAX);
        let font_size = if session.persistent() {
            state
                .font_size
                .map_or(default_font_size, |size| size.clamp(FONT_MIN, FONT_MAX))
        } else {
            default_font_size
        };
        let persist = session.persistent();
        let appearance_chosen = persist && state.appearance.is_some();
        let look = look::Look::new(scheme, config.glass);
        let theme = look.dress(scheme);
        session.set_palette(&theme.term);

        let mut subscriptions = Vec::new();
        // Whatever ends the program, the arrangement is written down first.
        subscriptions.push(cx.on_app_quit({
            move |this: &mut Workspace, cx: &mut Context<Workspace>| {
                this.save_now(cx);
                async {}
            }
        }));
        // The chips in the bar change when the machines do.
        subscriptions.push(cx.observe(&machines, |_, _, cx| cx.notify()));
        // Escape lets go of a pane that is being carried (the drag ends, nothing moves), and is not typed into the pane under it.
        let carrier = cx.entity().downgrade();
        subscriptions.push(cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let carried = carrier.update(cx, |this, cx| this.carrying.take().inspect(|_| cx.notify()).is_some()).unwrap_or(false);
            if carried {
                cx.stop_active_drag(window);
                cx.stop_propagation();
            }
        }));

        let candidates = agents::candidates(&config);
        let binaries: Vec<&str> = candidates.iter().flat_map(Agent::programs).collect();
        let found = agents::installed(&binaries, &agents::search_dirs());

        let extras = Extras {
            machines: state.machines.clone(),
            machine: state.machine.clone(),
            style: state.style,
            fullscreen: state.fullscreen,
            rail_side: state.rail_side,
            rail_at: state.rail_at,
        };
        let history = history::Cache::new(history_place(&config, machine.as_deref()));
        let far = far_of(&config, machine.as_deref());
        let mut workspace = Workspace {
            theme,
            tabs: Vec::new(),
            active: 0,
            panes: HashMap::new(),
            next_tab: 1,
            session,
            config,
            default_font_size,
            font_size,
            machine,
            machines,
            far,
            history,
            in_front: true,
            extras,
            reported_attention: 0,
            layout: Layout::default(),
            drag: None,
            tmux: Default::default(),
            tab_scroll: ScrollHandle::new(),
            folded: state.folded.iter().cloned().collect(),
            strip_seen: (0.0, 0, false),
            strip_settling: false,
            strip_expanded: false,
            arrived: None,
            closed: if persist { state.closed_tabs.iter().take(tabs::CLOSED_KEPT).cloned().collect() } else { Vec::new() },
            closing_pinned: Default::default(),
            closing_project: Default::default(),
            leaving: Vec::new(),
            spare: Rc::default(),
            files: {
                let (sessions, files) = files_panel::docks_saved(&state);
                FilesPanel {
                    open: files.open,
                    width: files.width,
                    sessions,
                    card: card::Card::saved(state.files_view.as_deref(), state.session_names.clone())
                        .with_list(state.session_all, &state.session_chips),
                    ..FilesPanel::default()
                }
            },
            sidebar: sidebar::SidebarState::new(state.sidebar_width, persist && state.sidebar_activity),
            projects: Projects { recents: Recents::new(&state.projects), ..Projects::default() },
            facts: Default::default(),
            files_menu: None,
            files_menu_focus: None,
            pane_menu: None,
            pane_menu_focus: None,
            pick: None,
            pick_focus: cx.focus_handle(),
            ask_hints: 0,
            peek_focus: cx.focus_handle(),
            persist,
            screen_first: persist && state.screen_first,
            switching: Default::default(),
            appearance_chosen,
            look,
            save_task: None,
            last_saved: String::new(),
            window_state: state.window,
            renaming: None,
            flashes: 0,
            notes: 0,
            not_agents: HashSet::new(),
            mark_menu: None,
            mark_focus: cx.focus_handle(),
            standings: HashMap::new(),
            looking_there: None,
            asked: Vec::new(),
            queue_view: HashMap::new(),
            last_find: String::new(),
            overview: None,
            palette: None,
            palette_events: None,
            goto: goto::Goto::new(&state.goto_recent),
            task: None,
            candidates,
            found,
            scanned: false,
            _scan: None,
            _quiet: None,
            _news: None,
            elsewhere: elsewhere::Elsewhere::default(),
            runs: schedules::Runs::default(),
            remote_history: None,
            browser: browser_view::Browser::new(cx),
            carrying: None,
            _subscriptions: subscriptions,
        };
        workspace.restore(&state, window, cx);
        workspace.start_listening(window, cx);
        workspace.browser_watch(window, cx);
        workspace
    }

    /// Puts the window back as it was: the panes the server kept, in the
    /// arrangement that was saved. When the server is new (the machine was
    /// restarted), the arrangement comes back with fresh shells in the same
    /// folders.
    fn restore(&mut self, state: &State, window: &mut Window, cx: &mut Context<Self>) {
        let live: HashMap<u32, PaneInfo> = self
            .session
            .panes()
            .iter()
            .map(|info| (info.id, info.clone()))
            .collect();
        let same_server = self.persist && state.server_id == self.session.server_id();
        let mut shown: HashSet<u32> = HashSet::new();

        let saved: &[TabState] = if self.persist { &state.tabs } else { &[] };
        for tab in saved {
            // What the user marked the panes with goes to the panes they are now.
            let mut marked: Vec<(PaneId, Mark)> = Vec::new();
            // Which pane each saved one became: a new server has new panes for them.
            let mut mapped: Vec<(u32, PaneId)> = Vec::new();
            let mut resolve = |pane: u32, cwd: Option<&str>| -> Option<PaneId> {
                // The panes of an attached tmux are made again from what the session says (`TmuxSync`), as a group of tabs.
                if crate::tmuxcc::tmux_pane(pane).is_some() {
                    return None;
                }
                let made = if same_server {
                    // The program carries on where it was: attach to it. One
                    // that has ended quietly while we were away is let go.
                    let info = live.get(&pane)?;
                    if info.exited == Some(0) {
                        return None;
                    }
                    shown.insert(pane);
                    self.attach_pane(info, window, cx)
                } else {
                    let made = self.spawn_pane(cwd.map(PathBuf::from), None, window, cx);
                    // What the pane that ended had on its screen is shown in the one that takes its place.
                    if let Some(taking_over) = self.panes.get(&made) {
                        taking_over.terminal.update(cx, |terminal, _| terminal.revive = Some(pane));
                    }
                    made
                };
                if let Some(mark) = tab.marks.get(&pane).map(|text| Mark::parse(text)).filter(|mark| !mark.is_empty()) {
                    marked.push((made, mark));
                }
                mapped.push((pane, made));
                Some(made)
            };
            let Some(root) = Node::from_state(&tab.root, &mut resolve) else {
                continue;
            };
            for (id, mark) in marked {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.mark = mark;
                }
            }
            let focused = if same_server { tab.focused } else { 0 };
            let focused = if root.contains(focused) {
                focused
            } else {
                root.leaves()[0]
            };
            // The pane that filled the tab fills it again, as the pane it is now; the keyboard is in it, as it was.
            let zoomed = tab.zoomed.and_then(|saved| mapped.iter().find(|(old, _)| *old == saved).map(|(_, now)| *now));
            let zoomed = layout::keep_zoom(zoomed, &root);
            let focused = zoomed.unwrap_or(focused);
            let id = self.next_tab;
            self.next_tab += 1;
            self.tabs.push(Tab {
                id,
                root,
                focused,
                // A file that was written by hand may have a name that is not one: it is read as a typed one is.
                name: tab.name.as_deref().and_then(tabs::clean_name),
                kept_with: tab.kept_with.as_ref().map(PathBuf::from),
                pinned: tab.pinned,
                zoomed,
            });
        }
        // The pinned tabs stand first. A layout written by hand, or by a version that had none, may not have them so.
        let front = self.tabs.get(state.active.min(self.tabs.len().saturating_sub(1))).map(|tab| tab.id);
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let order = tabs::pinned_first(&flags);
        if order.iter().enumerate().any(|(now, was)| now != *was) {
            let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
            self.tabs = order.iter().filter_map(|ix| old[*ix].take()).collect();
        }
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);

        // Panes the server runs that no tab shows: each gets one.
        let mut strays: Vec<&PaneInfo> = live
            .values()
            .filter(|info| !shown.contains(&info.id) && crate::tmuxcc::tmux_pane(info.id).is_none())
            .collect();
        strays.sort_by_key(|info| info.id);
        for info in strays {
            if info.exited == Some(0) {
                self.session.request(&Request::Close { pane: info.id });
                continue;
            }
            let pane = self.attach_pane(info, window, cx);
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
        }

        if self.tabs.is_empty() {
            self.open_tab(start_directory(), None, window, cx);
        } else {
            self.focus_current(window, cx);
            self.scroll_to_tab(self.active);
        }
        // A server that still follows a session of tmux tells again what it is (only one that has one is asked: an older
        // server would hang up on a request it does not know).
        if live.keys().any(|id| crate::tmuxcc::tmux_pane(*id).is_some()) {
            self.session.request(&Request::TmuxSync);
        }
        self.touch(cx);
    }

    // ---- panes and tabs --------------------------------------------------

    pub(super) fn spawn_pane(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let id = self.session.new_pane_id();
        let session = self.session.clone();
        let palette = self.theme.term;
        let scrollback = self.config.terminal.scrollback;
        let history_at_once = self.config.terminal.history_at_once;
        let shell_integration = self.config.terminal.shell_integration;
        // A chat that is started from here is given the tools the settings say (none, unless they are switched on).
        let input = input.map(|input| crate::agents::with_chat_tools(&input, self.config.chat_tools));
        let tsp = crate::tsp::wanted(&self.config.tsp_agents, input.as_deref());
        let terminal = cx.new(|cx| {
            let mut terminal = Terminal::spawn(&session, id, cwd, input, scrollback, palette, cx);
            terminal.history_at_once = history_at_once;
            terminal.shell_integration = shell_integration;
            terminal.tsp = tsp;
            terminal
        });
        self.add_pane(id, terminal, window, cx)
    }

    /// A pane the server was already running.
    pub(super) fn attach_pane(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let session = self.session.clone();
        let palette = self.theme.term;
        let terminal = cx.new(|cx| Terminal::attach(&session, info, palette, cx));
        let id = self.add_pane(info.id, terminal, window, cx);
        // What an agent said while there was no window to hear it is still
        // news.
        if info.status.is_some()
            && let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
            }
        id
    }

    fn add_pane(
        &mut self,
        id: PaneId,
        terminal: Entity<Terminal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let theme = self.theme;
        let font_size = gpui_kit::px(self.font_size);
        let family = SharedString::from(self.config.font.family.clone());
        let look = crate::termfont::Look::of(&self.config.font, crate::termfont::installed(cx));
        let option_as_meta = self.config.terminal.option_as_meta;
        let copy_on_select = self.config.terminal.copy_on_select;
        let (command_blocks, transient_prompts, notify_commands) = (
            self.config.terminal.command_blocks,
            self.config.terminal.transient_prompts,
            self.config.terminal.notify_commands,
        );
        let suggest = self.config.terminal.suggest;
        // The list of what Tab offers is the shell's, asked on this Mac: a pane
        // on another computer has its own Tab, unless that computer tells of its own.
        let tab_menu = self.config.terminal.tab_menu && (self.machine.is_none() || self.far.is_some());
        let far = self.far.clone();
        let history = self.history.clone();
        let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, font_size, window, cx));
        view.update(cx, |view, _| {
            view.font_family = family;
            view.look = look;
            view.option_as_meta = option_as_meta;
            view.copy_on_select = copy_on_select;
            view.suggest = suggest;
            view.tab_menu = tab_menu;
            view.far = far;
            view.history = Some(history);
        });
        terminal.update(cx, |terminal, _| {
            terminal.command_blocks = command_blocks;
            terminal.transient_prompts = transient_prompts;
            terminal.notify_commands = notify_commands;
        });
        let subscriptions = vec![
            cx.subscribe_in(&terminal, window, move |this, _, event: &TerminalEvent, window, cx| {
                match event {
                    TerminalEvent::Title => {
                        // What runs in it, or the folder it is in, is
                        // different: the project may be.
                        this.projects.at = None;
                        // The folder is part of what is saved.
                        this.touch(cx);
                        cx.notify();
                    }
                    TerminalEvent::Bell => this.bell(id, window, cx),
                    TerminalEvent::Notice(notice) => this.attend(
                        id,
                        Kind::Message,
                        notice.title.clone(),
                        Some(notice.body.clone()),
                        window,
                        cx,
                    ),
                    TerminalEvent::Finished { program, took } => {
                        this.finished(id, program, *took, window, cx)
                    }
                    TerminalEvent::Exited(code) => this.pane_exited(id, *code, window, cx),
                    TerminalEvent::Status { was } => {
                        this.status_changed(id, *was, window, cx);
                        // An agent that says how it is has been writing to the project: the panels look again.
                        this.nudge_card(id, cx);
                    }
                    // Something to show, and the rail and the header are
                    // told that it changed.
                    TerminalEvent::Subagents => cx.notify(),
                    TerminalEvent::Chat => {
                        this.chat_changed(id, window, cx);
                        this.nudge_card(id, cx);
                    }
                    TerminalEvent::CommandDone { failed, text } => {
                        let kind = if *failed { Kind::Failed } else { Kind::Finished };
                        this.attend(id, kind, None, Some(text.clone()), window, cx)
                    }
                    TerminalEvent::Asked => {
                        this.report_attention(cx);
                        cx.notify();
                    }
                }
            }),
            cx.subscribe_in(&view, window, move |this, _, event: &TerminalViewEvent, window, cx| {
                match event {
                    TerminalViewEvent::Focused => this.note_focus(id, cx),
                    TerminalViewEvent::Typed => {
                        if let Some(pane) = this.panes.get(&id) {
                            pane.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
                        }
                    }
                    TerminalViewEvent::FindClosed(query) => {
                        if !query.is_empty() {
                            this.last_find = query.clone();
                        }
                    }
                    TerminalViewEvent::Copied(chars) => this.note_copy(id, *chars, cx),
                    TerminalViewEvent::Menu(at) => this.open_pane_menu(id, *at, window, cx),
                    TerminalViewEvent::Dropped(files) => this.upload_dropped(id, files, cx),
                    TerminalViewEvent::NotTyped => this.say(id, crate::view::NOT_TYPED.to_string(), true, cx),
                    TerminalViewEvent::FixInChat(prompt) => this.fix_in_chat(id, prompt.clone(), window, cx),
                }
            }),
        ];
        self.panes.insert(
            id,
            Pane {
                view,
                chat: None,
                chat_shown: true,
                terminal,
                started: Instant::now(),
                attention: false,
                flash: None,
                note: None,
                sense: Sense::default(),
                hidden_since: None,
                seen: None,
                mark: Mark::default(),
                project: None,
                _subscriptions: subscriptions,
            },
        );
        id
    }

    pub(super) fn open_tab(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A tab stands with the tabs of its project, when it has one.
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => projects::find(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::place_new(&pinned, &others, project.as_ref().map(|found| found.root.as_path()))
        };
        let pane = self.spawn_pane(cwd, input, window, cx);
        // Known from the start, not when the folders are next looked at: its colour is there at once.
        if let Some(created) = self.panes.get_mut(&pane) {
            created.project = project;
        }
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.insert(
            at,
            Tab {
                id,
                root: Node::Leaf(pane),
                focused: pane,
                name: None,
                kept_with: None,
                pinned: false,
                zoomed: None,
            },
        );
        self.active = at;
        self.arrived = Some(id);
        self.scroll_to_tab(self.active);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// Ends a pane's program and forgets the pane.
    pub(super) fn drop_pane(&mut self, id: PaneId, cx: &gpui_kit::App) {
        if let Some(pane) = self.panes.remove(&id) {
            pane.terminal.read(cx).close();
        }
    }

    /// The directory a new pane should start in: where the focused one is.
    pub(super) fn current_directory(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let tab = self.tabs.get(self.active)?;
        self.panes
            .get(&tab.focused)?
            .terminal
            .read(cx)
            .cwd
            .clone()
            .or_else(start_directory)
    }

    /// Files dropped from the Finder on a pane of another computer go to the folder that pane is in. The window sends
    /// them (and says what became of them); here it is only known where they are for.
    fn upload_dropped(&mut self, id: PaneId, files: &[PathBuf], cx: &mut Context<Self>) {
        let folder = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone());
        match (self.machine.clone(), folder) {
            (Some(machine), Some(folder)) => {
                cx.emit(WorkspaceEvent::Upload(machine, files.to_vec(), folder.to_string_lossy().into_owned()))
            }
            _ => cx.emit(WorkspaceEvent::Tell(
                "This tab does not say which folder it is in, so the files were not sent: Send file, in the computer's row of the settings, asks for one."
                    .to_string(),
            )),
        }
    }

    /// Types words that were dictated into the pane the keyboard is in. They
    /// are not run unless `send` says Return follows.
    pub fn dictate(&mut self, words: &str, send: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, cx| {
            // A space after, so that the next words do not run into these.
            if send {
                terminal.paste(words);
                terminal.input(&b"\r"[..]);
            } else {
                terminal.paste(&format!("{words} "));
            }
            // Dictating is answering whatever the program asked.
            terminal.acknowledge(cx);
        });
    }

    /// Types text into the pane the keyboard is in, as a paste would, with a
    /// space after it for what follows. It is not an answer to what the
    /// program asked, and does not say it is. Whether there was a pane to type
    /// into is told.
    pub fn paste_into_focused(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.focused_pane() else {
            return false;
        };
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, _| terminal.paste(&format!("{text} ")));
        true
    }

    /// Puts text into the focused pane: into the chat composer when the pane shows a chat, and into the terminal
    /// otherwise.
    pub(super) fn paste_into_focused_or_chat(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) {
            let text = if text.ends_with('\n') { text.to_string() } else { format!("{text} ") };
            chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
            return true;
        }
        self.paste_into_focused(text, cx)
    }

    pub(super) fn focused_pane(&self) -> Option<&Pane> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(&tab.focused)
    }

    /// Moves the keyboard to the focused pane of the current tab.
    pub(super) fn focus_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.focused_pane() {
            let focus = pane.focus_handle(cx);
            window.focus(&focus, cx);
        }
        if let Some(tab) = self.tabs.get(self.active) {
            self.goto.visit(tab.id);
        }
        // What is in front now has its history back at once.
        self.tune_history(cx);
    }

    /// Has the terminals of tabs that were in the background for a while let
    /// go of most of their history (a wide terminal's ten thousand lines are
    /// tens of megabytes, and the server holds them as well), and gives it
    /// back to the ones that are in front.
    pub(super) fn tune_history(&mut self, cx: &mut Context<Self>) {
        let shown = self.tabs.get(self.active).map(|tab| tab.root.leaves()).unwrap_or_default();
        let after = light_after();
        let now = Instant::now();
        let mut let_go = false;
        for (id, pane) in self.panes.iter_mut() {
            if shown.contains(id) {
                pane.hidden_since = None;
                pane.terminal.update(cx, |terminal, _| terminal.restore());
            } else {
                // What an input method was composing in a pane that went out of sight is over.
                pane.view.update(cx, |view, cx| view.end_composition(cx));
                let since = *pane.hidden_since.get_or_insert(now);
                if now.duration_since(since) >= after {
                    let_go |= pane.terminal.update(cx, |terminal, _| terminal.lighten());
                }
            }
        }
        if let_go {
            crate::memory::give_back();
        }
    }

    /// Notices which pane the keyboard is really in: a click focuses a
    /// terminal on its own, and focus events are not delivered to a window
    /// that is not the active one.
    pub(super) fn sync_focus(&mut self, window: &Window, cx: &gpui_kit::App) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        // Whatever rang is in front of the user now.
        if notify::window_active(window) && self.in_front
            && let Some(pane) = self.panes.get_mut(&tab.focused) {
                pane.attention = false;
            }
        let focused = tab.root.leaves().into_iter().find(|id| {
            self.panes
                .get(id)
                .is_some_and(|pane| pane.focus_handle(cx).is_focused(window))
        });
        match focused {
            Some(id) if self.tabs[self.active].focused != id => {
                self.tabs[self.active].focused = id;
                true
            }
            _ => false,
        }
    }

    pub(super) fn note_focus(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.root.contains(id))
            && tab.focused != id {
                tab.focused = id;
                self.touch(cx);
                cx.notify();
            }
    }

    pub fn focus_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.root.contains(id) {
                tab.focused = id;
                // A pane that is asked for (from the rail, a disc, a bell) is shown: the zoom on another one is let go of.
                if tab.zoomed.is_some_and(|zoomed| zoomed != id) {
                    tab.zoomed = None;
                }
            }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }
}
