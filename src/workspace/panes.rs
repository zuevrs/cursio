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
        // The overview opens as the grid or the Board, whichever it was left as; a run that does not keep anything starts at the grid.
        overview::seed_mode(state.overview.as_deref().filter(|_| persist));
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
            rail_sort: crate::rail::SortMode::from_saved(state.rail_sort.as_deref()),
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
            gallery: false,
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
            checkpoints_open: None,
            schedules_open: None,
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
        note_pane_shell_pid(id, info.pid);
        if let Some(parent) = self.session.parent_pane(id) {
            rail::set_parent(&(self.machine.clone(), id), Some((self.machine.clone(), parent)));
        }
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
        forget_pane_hud(id);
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

    // ---- pane header services launcher, process monitor, and selection HUD -

    /// Renders the compact `Services ⌄` pill (`pane-services-{id}`) and active
    /// child-process chip (`pane-proc-{id}`) in the pane header bar.
    pub(super) fn render_pane_header_hud(
        &self,
        id: PaneId,
        pane_width: f32,
        shows_chat: bool,
        dead: bool,
        cx: &Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        if dead || pane_width < 220.0 {
            return Vec::new();
        }
        let Some(pane) = self.panes.get(&id) else {
            return Vec::new();
        };
        let theme = self.theme;
        let mut items: Vec<gpui_kit::AnyElement> = Vec::new();

        // Process monitor chip (`pane-proc-{id}`) when child processes are active.
        if self.machine.is_none() && pane_width >= 240.0 {
            let procs = self.cached_pane_procs(id, false);
            if let Some((label, total_rss, _)) = summarize_pane_procs(&procs) {
                let open = pane_hud_popover() == Some(PaneHudPopover::Processes(id));
                let high_mem = total_rss >= 1024 * 1024 * 1024;
                let dot_color = if high_mem { theme.warn } else { theme.accent };
                let text_color = if open {
                    theme.text
                } else if high_mem {
                    theme.warn
                } else {
                    theme.text_dim
                };
                let chip = probe::named(
                    div()
                        .id(("pane-proc-chip", id))
                        .relative()
                        .flex_none()
                        .h(px(20.0))
                        .px(px(6.5))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .gap(px(4.5))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if open {
                            theme.accent.opacity(0.45)
                        } else {
                            theme.card_border.opacity(0.75)
                        })
                        .bg(if open {
                            theme.pill_active
                        } else {
                            theme.pill_hover.opacity(0.55)
                        })
                        .hover(move |s| s.bg(theme.pill_hover).text_color(theme.text))
                        .text_size(px(11.0))
                        .text_color(text_color)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.toggle_pane_proc_popover(id, cx);
                            }),
                        )
                        .child(
                            div()
                                .w(px(5.5))
                                .h(px(5.5))
                                .rounded(px(3.0))
                                .bg(dot_color),
                        )
                        .child(SharedString::from(label)),
                    move || format!("pane-proc-{id}"),
                );
                items.push(chip.into_any_element());
            }
        }

        // Dev-services launcher pill (`pane-services-{id}`) on shell/terminal panes.
        if !shows_chat && self.machine.is_none() {
            let cwd = pane.terminal.read(cx).cwd.clone();
            let project_root = pane.project.as_ref().map(|p| p.root.clone());
            let services = cached_pane_services(id, cwd.as_deref(), project_root.as_deref(), false);
            if !services.is_empty() {
                let open = pane_hud_popover() == Some(PaneHudPopover::Services(id));
                let pill = probe::named(
                    div()
                        .id(("pane-services-pill", id))
                        .relative()
                        .flex_none()
                        .h(px(20.0))
                        .px(px(7.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .gap(px(3.5))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if open {
                            theme.accent.opacity(0.45)
                        } else {
                            theme.card_border.opacity(0.75)
                        })
                        .bg(if open {
                            theme.pill_active
                        } else {
                            theme.pill_hover.opacity(0.55)
                        })
                        .hover(move |s| s.bg(theme.pill_hover).text_color(theme.text))
                        .text_size(px(11.0))
                        .text_color(if open { theme.text } else { theme.text_dim })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.toggle_pane_services_popover(id, cx);
                            }),
                        )
                        .child("Services \u{2304}"),
                    move || format!("pane-services-{id}"),
                );
                items.push(pill.into_any_element());
            }
        }

        items
    }

    /// Renders floating HUD overlays inside a pane's body: the open Services
    /// or Process Monitor popover, and the terminal selection floating action
    /// pill (`pane-selection-actions`).
    pub(super) fn render_pane_hud_overlays(
        &self,
        id: PaneId,
        rect: Rect,
        focused: bool,
        shows_chat: bool,
        dead: bool,
        cx: &Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let mut overlays: Vec<gpui_kit::AnyElement> = Vec::new();
        if dead {
            return overlays;
        }
        let Some(pane) = self.panes.get(&id) else {
            return overlays;
        };

        match pane_hud_popover() {
            Some(PaneHudPopover::Services(open_id)) if open_id == id && !shows_chat => {
                if let Some(pop) = self.render_services_popover(id, pane, cx) {
                    overlays.push(pop);
                }
            }
            Some(PaneHudPopover::Processes(open_id)) if open_id == id => {
                if let Some(pop) = self.render_processes_popover(id, cx) {
                    overlays.push(pop);
                }
            }
            _ => {}
        }

        // Only how many rows are selected is asked for, with every frame: the text of a selection is built when a button is clicked.
        if !shows_chat
            && let Some(rows) = pane.terminal.read(cx).selection_rows()
            && self.should_show_selection_pill_on_pane(id, focused, cx)
        {
            overlays.push(self.render_selection_action_pill(id, rect, rows, cx));
        }

        overlays
    }

    fn should_show_selection_pill_on_pane(&self, id: PaneId, focused: bool, cx: &gpui_kit::App) -> bool {
        if focused {
            return true;
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        let has_selection = |leaf: &PaneId| {
            self.panes.get(leaf).filter(|p| !p.shows_chat()).is_some_and(|p| p.terminal.read(cx).selection_rows().is_some())
        };
        if has_selection(&tab.focused) {
            return false;
        }
        tab.root.leaves().into_iter().find(has_selection) == Some(id)
    }

    fn render_services_popover(
        &self,
        id: PaneId,
        pane: &Pane,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let cwd = pane.terminal.read(cx).cwd.clone();
        let project_root = pane.project.as_ref().map(|p| p.root.clone());
        let services = cached_pane_services(id, cwd.as_deref(), project_root.as_deref(), false);
        if services.is_empty() {
            return None;
        }
        let theme = self.theme;
        let rows: Vec<gpui_kit::AnyElement> = services
            .into_iter()
            .enumerate()
            .map(|(ix, svc)| {
                let slug = probe::slug(&svc.name, || format!("svc-{ix}"));
                let run_service = svc.clone();
                let tab_service = svc.clone();
                let badge = svc.source.label();
                let row = probe::named(
                    div()
                        .id(("pane-service-row", id * 1000 + ix as u32))
                        .relative()
                        .w_full()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.pill_hover))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                let in_bg_tab = event.modifiers.platform || event.modifiers.alt;
                                this.launch_pane_service(id, &run_service, in_bg_tab, window, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(theme.text)
                                                .child(SharedString::from(svc.name.clone())),
                                        )
                                        .child(
                                            div()
                                                .px(px(4.5))
                                                .py(px(1.0))
                                                .rounded(px(3.5))
                                                .bg(theme.pill_active)
                                                .text_size(px(9.5))
                                                .text_color(theme.text_faint)
                                                .child(badge),
                                        ),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(10.5))
                                        .text_color(theme.text_dim)
                                        .child(SharedString::from(svc.command.clone())),
                                ),
                        )
                        .child(
                            probe::named(
                                div()
                                    .id(("pane-service-tab-btn", id * 1000 + ix as u32))
                                    .relative()
                                    .flex_none()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(theme.card_border)
                                    .bg(theme.card)
                                    .hover(move |s| s.bg(theme.pill_active).text_color(theme.text))
                                    .text_size(px(10.0))
                                    .text_color(theme.text_dim)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.launch_pane_service(id, &tab_service, true, window, cx);
                                        }),
                                    )
                                    .child("Tab"),
                                {
                                    let slug = slug.clone();
                                    move || format!("pane-service-tab-{id}-{slug}")
                                },
                            ),
                        ),
                    move || format!("pane-service-run-{id}-{slug}"),
                );
                row.into_any_element()
            })
            .collect();

        Some(
            probe::named(
                div()
                    .id(("pane-services-popover", id))
                    .absolute()
                    .top(px(4.0))
                    .right(px(10.0))
                    .w(px(268.0))
                    .max_h(px(260.0))
                    .overflow_y_scroll()
                    .p(px(6.0))
                    .rounded(px(8.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(theme.overlay_border)
                    .shadow(soft_shadow(theme.card_shadow, 18.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(3.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("PROJECT SERVICES")
                            .child("Click \u{b7} Tab"),
                    )
                    .children(rows),
                move || format!("pane-services-popover-{id}"),
            )
            .into_any_element(),
        )
    }

    fn render_processes_popover(&self, id: PaneId, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let procs = self.cached_pane_procs(id, false);
        if procs.is_empty() {
            return None;
        }
        let theme = self.theme;
        let rows: Vec<gpui_kit::AnyElement> = procs
            .into_iter()
            .map(|proc_stat| {
                let target_pid = proc_stat.pid;
                let proc_name = proc_stat.name.clone();
                let rss = proc_stat.rss_human();
                let row = div()
                    .id(("pane-proc-row", id * 10_000 + (target_pid % 10_000)))
                    .w_full()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .hover(move |s| s.bg(theme.pill_hover))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.0))
                                    .text_color(theme.text)
                                    .child(SharedString::from(proc_stat.name)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(format!("PID {target_pid}"))),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_dim)
                                    .child(SharedString::from(rss)),
                            )
                            .child(
                                probe::named(
                                    div()
                                        .id(("pane-proc-stop", id * 10_000 + (target_pid % 10_000)))
                                        .relative()
                                        .px(px(6.5))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .cursor_pointer()
                                        .border_1()
                                        .border_color(theme.danger.opacity(0.4))
                                        .bg(theme.danger.opacity(0.12))
                                        .hover(move |s| s.bg(theme.danger.opacity(0.24)))
                                        .text_size(px(10.5))
                                        .text_color(theme.danger)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.stop_pane_child_process(id, target_pid, &proc_name, cx);
                                            }),
                                        )
                                        .child("Stop"),
                                    move || format!("pane-proc-stop-{id}-{target_pid}"),
                                ),
                            ),
                    );
                row.into_any_element()
            })
            .collect();

        Some(
            probe::named(
                div()
                    .id(("pane-proc-popover", id))
                    .absolute()
                    .top(px(4.0))
                    .right(px(10.0))
                    .w(px(264.0))
                    .max_h(px(240.0))
                    .overflow_y_scroll()
                    .p(px(6.0))
                    .rounded(px(8.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(theme.overlay_border)
                    .shadow(soft_shadow(theme.card_shadow, 18.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(3.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("ACTIVE PROCESSES")
                            .child("RSS \u{b7} Stop"),
                    )
                    .children(rows),
                move || format!("pane-proc-popover-{id}"),
            )
            .into_any_element(),
        )
    }

    fn render_selection_action_pill(
        &self,
        id: PaneId,
        rect: Rect,
        rows: usize,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let top_y = selection_pill_top(rows, rect.h - HEADER_HEIGHT);
        let action_btn = |btn_id: (&'static str, PaneId), label: &'static str, probe_name: &'static str, accent: bool| {
            probe::named(
                div()
                    .id(btn_id)
                    .relative()
                    .px(px(8.0))
                    .py(px(3.5))
                    .rounded(px(5.0))
                    .cursor_pointer()
                    .bg(if accent {
                        theme.accent.opacity(0.16)
                    } else {
                        gpui_kit:: Hsla::transparent_black()
                    })
                    .hover(move |s| {
                        s.bg(if accent {
                            theme.accent.opacity(0.28)
                        } else {
                            theme.pill_hover
                        })
                    })
                    .text_size(px(11.5))
                    .text_color(if accent { theme.accent } else { theme.text })
                    .child(label),
                move || probe_name.to_string(),
            )
        };

        probe::named(
            div()
                .id(("pane-selection-actions", id))
                .absolute()
                .top(px(top_y))
                .right(px(14.0))
                .px(px(4.0))
                .py(px(3.0))
                .rounded(px(7.0))
                .bg(theme.overlay)
                .border_1()
                .border_color(theme.overlay_border)
                .shadow(soft_shadow(theme.card_shadow, 14.0))
                .flex()
                .items_center()
                .gap(px(3.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    action_btn(("pane-sel-send", id), "Send to Agent", "pane-sel-send", true).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.send_terminal_selection(id, false, window, cx);
                        }),
                    ),
                )
                .child(
                    action_btn(("pane-sel-fix", id), "Fix Error", "pane-sel-fix", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.send_terminal_selection(id, true, window, cx);
                        }),
                    ),
                )
                .child(
                    action_btn(("pane-sel-copy", id), "Copy", "pane-sel-copy", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if let Some(pane) = this.panes.get(&id) {
                                pane.view.update(cx, |view, cx| {
                                    view.copy_selection(cx);
                                });
                            }
                        }),
                    ),
                ),
            || "pane-selection-actions".to_string(),
        )
        .into_any_element()
    }

    pub(super) fn toggle_pane_services_popover(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let next = if pane_hud_popover() == Some(PaneHudPopover::Services(id)) {
            None
        } else {
            if let Some(pane) = self.panes.get(&id) {
                let cwd = pane.terminal.read(cx).cwd.clone();
                let root = pane.project.as_ref().map(|p| p.root.clone());
                let _ = cached_pane_services(id, cwd.as_deref(), root.as_deref(), true);
            }
            Some(PaneHudPopover::Services(id))
        };
        set_pane_hud_popover(next);
        cx.notify();
    }

    pub(super) fn toggle_pane_proc_popover(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let next = if pane_hud_popover() == Some(PaneHudPopover::Processes(id)) {
            None
        } else {
            let _ = self.cached_pane_procs(id, true);
            Some(PaneHudPopover::Processes(id))
        };
        set_pane_hud_popover(next);
        cx.notify();
    }

    fn cached_pane_procs(&self, id: PaneId, force: bool) -> Vec<crate::project::ProcStat> {
        PANE_HUD.with(|hud| {
            let mut hud = hud.borrow_mut();
            let now = Instant::now();
            if let Some(cached) = hud.procs.get(&id)
                && (cached.pinned_for_test || !should_sample_procs(Some(cached.at), now, force))
            {
                return cached.list.clone();
            }
            #[cfg(feature = "offscreen")]
            if crate::widgets::deterministic_clock() && !force {
                return Vec::new();
            }
            let mut shell_pid = hud.shell_pids.get(&id).copied().unwrap_or(0);
            // A pane that this window made is not in the snapshot of the panes that were there when it connected: the
            // server says its pid when the window first looks at it. Only for a pane on this computer is a pid a process here.
            if shell_pid == 0 && self.machine.is_none() {
                shell_pid = self.session.shell_pid(id).unwrap_or(0);
                if shell_pid > 0 {
                    hud.shell_pids.insert(id, shell_pid);
                }
            }
            if shell_pid == 0
                && self.machine.is_none()
                && should_sample_procs(hud.last_session_lookup, now, force)
            {
                hud.last_session_lookup = Some(now);
                for info in self.session.panes() {
                    hud.shell_pids.insert(info.id, info.pid);
                    if info.id == id {
                        shell_pid = info.pid;
                    }
                }
            }
            let list = if shell_pid > 0 {
                crate::project::pane_process_stats(shell_pid)
            } else {
                Vec::new()
            };
            hud.procs.insert(
                id,
                CachedProcs {
                    shell_pid,
                    at: now,
                    list: list.clone(),
                    pinned_for_test: false,
                },
            );
            list
        })
    }

    pub(super) fn launch_pane_service(
        &mut self,
        id: PaneId,
        service: &crate::project::ProjectService,
        in_background_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        set_pane_hud_popover(None);
        let cwd = self
            .panes
            .get(&id)
            .and_then(|p| p.terminal.read(cx).cwd.clone().or_else(|| p.project.as_ref().map(|proj| proj.root.clone())))
            .or_else(|| self.current_directory(cx));

        let proc_name = self
            .panes
            .get(&id)
            .and_then(|p| p.terminal.read(cx).process.clone());
        let agent_pane = proc_name.as_deref().is_some_and(|proc| self.is_agent(proc))
            || self.panes.get(&id).is_none_or(|p| p.shows_chat());
        let children = !self.cached_pane_procs(id, false).is_empty();
        let launch = service_launch(proc_name.as_deref(), children, agent_pane, in_background_tab);
        if launch == ServiceLaunch::Tab {
            self.open_background_service_tab(cwd, service, window, cx);
            // A program that would have taken the command as its own input is named: the tab is not a thing the person asked for.
            let said = match proc_name.as_deref().filter(|proc| !agent_pane && !in_background_tab && takes_the_line(proc)) {
                Some(program) => format!("{program} is open here: started {} in a new tab", service.name),
                None => format!("Started {} in background tab", service.name),
            };
            self.say_for(id, said, false, SETTLED, cx);
            return;
        }

        let restart = launch == ServiceLaunch::Restart;
        let payload = format_service_launch_input(&service.command, restart).into_bytes();
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, _| {
                terminal.input(payload);
            });
        }
        self.focus_pane(id, window, cx);
        let action = if restart { "Restarted" } else { "Started" };
        self.say_for(id, format!("{action} {}", service.name), false, SETTLED, cx);
    }

    fn open_background_service_tab(
        &mut self,
        cwd: Option<PathBuf>,
        service: &crate::project::ProjectService,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => projects::find(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::place_new(&pinned, &others, project.as_ref().map(|found| found.root.as_path()))
        };
        let input = format_service_launch_input(&service.command, false);
        let pane = self.spawn_pane(cwd, Some(input), window, cx);
        if let Some(created) = self.panes.get_mut(&pane) {
            created.project = project;
        }
        let tab_id = self.next_tab;
        self.next_tab += 1;
        let prev_active = self.active;
        self.tabs.insert(
            at,
            Tab {
                id: tab_id,
                root: Node::Leaf(pane),
                focused: pane,
                name: tabs::clean_name(&service.name),
                kept_with: None,
                pinned: false,
                zoomed: None,
            },
        );
        if !self.tabs.is_empty() {
            self.active = if at <= prev_active {
                (prev_active + 1).min(self.tabs.len() - 1)
            } else {
                prev_active
            };
        }
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn stop_pane_child_process(
        &mut self,
        id: PaneId,
        target_pid: u32,
        proc_name: &str,
        cx: &mut Context<Self>,
    ) {
        let shell_pid = PANE_HUD.with(|hud| hud.borrow().shell_pids.get(&id).copied().unwrap_or(0));
        let outcome = if shell_pid > 0 {
            crate::project::stop_child_process(shell_pid, target_pid)
        } else {
            Err("Pane shell PID is unknown".to_string())
        };
        PANE_HUD.with(|hud| {
            let mut hud = hud.borrow_mut();
            if let Some(cached) = hud.procs.get_mut(&id) {
                cached.list.retain(|p| p.pid != target_pid);
                if cached.list.is_empty() && hud.open_popover == Some(PaneHudPopover::Processes(id)) {
                    hud.open_popover = None;
                }
            }
        });
        match outcome {
            Ok(()) => self.say_for(id, format!("Stopped {proc_name} (PID {target_pid})"), false, SETTLED, cx),
            Err(err) => self.say_for(id, err, true, SETTLED, cx),
        }
        cx.notify();
    }

    /// Delivers the selected terminal text in `from_pane` to the nearest active
    /// agent or chat pane in the current tab (or falls back to workspace-wide
    /// agent / chat delivery).
    pub(super) fn send_terminal_selection(
        &mut self,
        from_pane: PaneId,
        fix_error: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(selected) = self
            .panes
            .get(&from_pane)
            .and_then(|pane| pane.terminal.read(cx).selection_text())
        else {
            self.say_here(ask::NOTHING_SELECTED.to_string(), true, cx);
            return false;
        };
        let Some(prompt) = build_selection_prompt(&selected, fix_error) else {
            self.say_here(ask::NOTHING_SELECTED.to_string(), true, cx);
            return false;
        };

        let tab_leaves = self
            .tabs
            .get(self.active)
            .map(|tab| tab.root.leaves())
            .unwrap_or_default();
        let mut candidates: Vec<PaneId> = self.agents(cx).into_iter().map(|a| a.key.1).collect();
        for (&pid, pane) in &self.panes {
            if pane.chat.is_some() && !candidates.contains(&pid) {
                candidates.push(pid);
            }
        }
        if let Some(target) = nearest_agent_pane_in_tab(from_pane, &tab_leaves, &candidates)
            && (!prompt.contains('\n') || self.keeps_pastes(target, cx))
        {
            self.reveal(target, window, cx);
            let text = if prompt.ends_with('\n') {
                prompt
            } else {
                format!("{prompt} ")
            };
            if let Some(chat) = self.panes.get(&target).filter(|p| p.shows_chat()).and_then(|p| p.chat.clone()) {
                chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
            } else if let Some(found) = self.panes.get(&target) {
                found.terminal.update(cx, |terminal, _| terminal.paste(&text));
            }
            self.say_for(target, Send::Ask(String::new()).said().to_string(), false, SETTLED, cx);
            return true;
        }

        if fix_error {
            self.fix_in_chat(from_pane, prompt, window, cx);
            true
        } else if self.send_to_agent(Send::Ask(prompt.clone()), window, cx) {
            true
        } else {
            self.fix_in_chat(from_pane, prompt, window, cx);
            true
        }
    }
}

/// Minimum interval between automatic in-process child-process samples for a pane.
pub(crate) const PROC_SAMPLE_EVERY: Duration = Duration::from_secs(10);
/// Minimum interval between automatic project service discoveries for the same directory.
const SERVICES_CACHE_TTL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaneHudPopover {
    Services(PaneId),
    Processes(PaneId),
}

struct CachedServices {
    dir: PathBuf,
    project_root: Option<PathBuf>,
    at: Instant,
    list: Vec<crate::project::ProjectService>,
}

struct CachedProcs {
    #[allow(dead_code)]
    shell_pid: u32,
    at: Instant,
    list: Vec<crate::project::ProcStat>,
    pinned_for_test: bool,
}

#[derive(Default)]
struct PaneHudState {
    services: HashMap<PaneId, CachedServices>,
    procs: HashMap<PaneId, CachedProcs>,
    shell_pids: HashMap<PaneId, u32>,
    last_session_lookup: Option<Instant>,
    open_popover: Option<PaneHudPopover>,
}

thread_local! {
    static PANE_HUD: std::cell::RefCell<PaneHudState> = std::cell::RefCell::new(PaneHudState::default());
}

fn note_pane_shell_pid(id: PaneId, pid: u32) {
    if pid > 0 {
        PANE_HUD.with(|hud| {
            hud.borrow_mut().shell_pids.insert(id, pid);
        });
    }
}

fn forget_pane_hud(id: PaneId) {
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        hud.services.remove(&id);
        hud.procs.remove(&id);
        hud.shell_pids.remove(&id);
        if matches!(
            hud.open_popover,
            Some(PaneHudPopover::Services(open_id) | PaneHudPopover::Processes(open_id)) if open_id == id
        ) {
            hud.open_popover = None;
        }
    });
    probe::forget_named(&format!("pane-services-{id}"));
    probe::forget_named(&format!("pane-proc-{id}"));
}

pub(crate) fn pane_hud_popover() -> Option<PaneHudPopover> {
    PANE_HUD.with(|hud| hud.borrow().open_popover)
}

pub(crate) fn set_pane_hud_popover(popover: Option<PaneHudPopover>) {
    PANE_HUD.with(|hud| {
        hud.borrow_mut().open_popover = popover;
    });
}

#[cfg(test)]
pub(crate) fn set_pane_procs_for_test(id: PaneId, shell_pid: u32, procs: Vec<crate::project::ProcStat>) {
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        if shell_pid > 0 {
            hud.shell_pids.insert(id, shell_pid);
        }
        hud.procs.insert(
            id,
            CachedProcs {
                shell_pid,
                at: Instant::now(),
                list: procs,
                pinned_for_test: true,
            },
        );
    });
}

fn cached_pane_services(
    id: PaneId,
    cwd: Option<&Path>,
    project_root: Option<&Path>,
    force: bool,
) -> Vec<crate::project::ProjectService> {
    let Some(dir) = cwd.or(project_root) else {
        return Vec::new();
    };
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        let now = Instant::now();
        if !force
            && let Some(cached) = hud.services.get(&id)
            && cached.dir == dir
            && cached.project_root.as_deref() == project_root
            && now.saturating_duration_since(cached.at) < SERVICES_CACHE_TTL
        {
            return cached.list.clone();
        }
        let list = resolve_services_for_dir(cwd, project_root);
        hud.services.insert(
            id,
            CachedServices {
                dir: dir.to_path_buf(),
                project_root: project_root.map(Path::to_path_buf),
                at: now,
                list: list.clone(),
            },
        );
        list
    })
}

/// Discovers services for a pane's working directory, merging project-root
/// services when the pane is inside a subdirectory of the project.
pub(crate) fn resolve_services_for_dir(
    cwd: Option<&Path>,
    project_root: Option<&Path>,
) -> Vec<crate::project::ProjectService> {
    let mut out = cwd.map(crate::project::discover_services).unwrap_or_default();
    if let Some(root) = project_root
        && cwd != Some(root)
    {
        for svc in crate::project::discover_services(root) {
            if !out.iter().any(|existing| existing.name == svc.name && existing.source == svc.source) {
                out.push(svc);
            }
        }
    }
    out
}

/// Returns whether a pane's process stats should be sampled now: only when
/// forced by user click/popover open or when at least `PROC_SAMPLE_EVERY`
/// (10 seconds) has elapsed since the previous sample.
pub(crate) fn should_sample_procs(last_sampled: Option<Instant>, now: Instant, force: bool) -> bool {
    force || last_sampled.is_none_or(|at| now.saturating_duration_since(at) >= PROC_SAMPLE_EVERY)
}

/// Summarises active child processes for the pane header chip: returns
/// `(chip_label, total_rss_bytes, lead_process_name)`.
pub(crate) fn summarize_pane_procs(procs: &[crate::project::ProcStat]) -> Option<(String, u64, String)> {
    let lead = procs.last()?;
    let total_rss: u64 = procs.iter().map(|p| p.rss_bytes).sum();
    let extra = procs.len().saturating_sub(1);
    let name_part = if extra > 0 {
        format!("{}+{}", lead.name, extra)
    } else {
        lead.name.clone()
    };
    let label = format!("{name_part} \u{b7} {}", crate::project::format_rss(total_rss));
    Some((label, total_rss, lead.name.clone()))
}

/// What launching a service from the pill of a pane does there (`service_launch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ServiceLaunch {
    /// The shell is at its prompt: the command is typed there.
    Type,
    /// Something is running in the pane that a service may well be: Ctrl-C ends it, and the command follows.
    Restart,
    /// The command goes to a tab of its own, in the background. The pane is an agent's or a chat, or its program would take the
    /// line as its own input (an editor, a pager, a remote shell) and be changed by it.
    Tab,
}

/// Programs that read what is typed as their own input, whatever it is: Ctrl-C and a command line typed into them are not
/// a restart but keys in an editor (which would change the text), words to a database, or a password for sudo. Compared with
/// the name as `procinfo::friendly_name` gives it, lower case.
const TAKES_THE_LINE: &[&str] = &[
    "vim", "vi", "nvim", "view", "vimdiff", "nano", "pico", "emacs", "emacsclient", "micro", "hx", "helix", "kak", "joe", "ed", "ne",
    "less", "more", "most", "man", "info", "pg",
    "ssh", "mosh", "telnet", "sftp", "ftp", "nc", "ncat", "sudo", "su", "doas", "passwd", "login",
    "tmux", "screen", "zellij", "byobu", "dtach", "abduco",
    "psql", "mysql", "mariadb", "sqlite3", "redis-cli", "mongosh", "mongo", "irb", "pry", "iex", "ghci", "ipython", "bpython",
    "ptpython", "pdb", "ipdb", "gdb", "lldb", "julia", "lua", "luajit", "sbcl", "racket", "guile",
    "top", "htop", "btop", "glances", "nvtop", "watch", "fzf", "lazygit", "tig", "gitui", "k9s", "lazydocker", "ranger", "nnn", "mc",
    "yazi", "lf", "vifm", "ncdu", "mutt", "neomutt", "weechat", "irssi", "newsboat", "cmus",
];

/// Whether the program in the foreground of a pane (`Terminal::process`) is one that takes what is typed as its input.
fn takes_the_line(program: &str) -> bool {
    let first = program.split_whitespace().next().unwrap_or("");
    let name = first.trim_start_matches('-').rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    TAKES_THE_LINE.contains(&name.as_str())
}

/// What launching a service in a pane does. `foreground` is the program in front in it, `children` whether the shell has
/// processes of its own (a job running behind the prompt), `agent_pane` whether the pane is an agent's or shows a chat, and
/// `wants_tab` whether the person asked for a tab (a click with the secondary key). Typing into the pane is what a shell at its
/// prompt takes, and a restart is what a program that runs a service takes; what else is in front is not typed into.
pub(crate) fn service_launch(foreground: Option<&str>, children: bool, agent_pane: bool, wants_tab: bool) -> ServiceLaunch {
    if wants_tab || agent_pane {
        return ServiceLaunch::Tab;
    }
    match foreground {
        Some(program) if takes_the_line(program) => ServiceLaunch::Tab,
        Some(program) if !is_shell(program) => ServiceLaunch::Restart,
        _ if children => ServiceLaunch::Restart,
        _ => ServiceLaunch::Type,
    }
}

/// Builds the terminal input bytes to start or restart a project service.
pub(crate) fn format_service_launch_input(command: &str, restart_running: bool) -> String {
    let trimmed = command.trim();
    if restart_running {
        format!("\x03{trimmed}\r")
    } else {
        format!("{trimmed}\r")
    }
}

/// Computes the vertical offset for the floating selection action pill inside a pane body.
pub(crate) fn selection_pill_top(selection_lines: usize, body_height: f32) -> f32 {
    let preferred: f32 = if selection_lines <= 2 { 8.0 } else { 10.0 };
    preferred.min((body_height - 36.0).max(4.0))
}

/// Formats a terminal selection into a snippet for `"Send to Agent"` or a
/// fenced error-fix request for `"Fix Error"`.
pub(crate) fn build_selection_prompt(selected: &str, fix_error: bool) -> Option<String> {
    let formatted = ask::for_agent(selected)?;
    if fix_error {
        if formatted.starts_with("```") {
            Some(format!("Fix this terminal error:\n{formatted}"))
        } else {
            Some(format!("Fix this terminal error:\n```\n{formatted}\n```\n"))
        }
    } else {
        Some(formatted)
    }
}

/// Finds the nearest active agent or chat pane in the same tab as `from_pane`.
pub(crate) fn nearest_agent_pane_in_tab(
    from_pane: PaneId,
    tab_leaves: &[PaneId],
    candidate_panes: &[PaneId],
) -> Option<PaneId> {
    if tab_leaves.is_empty() || candidate_panes.is_empty() {
        return None;
    }
    let from_ix = tab_leaves.iter().position(|&id| id == from_pane);
    tab_leaves
        .iter()
        .enumerate()
        .filter(|&(_, &leaf)| leaf != from_pane && candidate_panes.contains(&leaf))
        .min_by_key(|&(ix, _)| match from_ix {
            Some(origin) => (origin.abs_diff(ix), usize::from(ix < origin), ix),
            None => (0, 0, ix),
        })
        .map(|(_, &leaf)| leaf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{ProcStat, ProjectService, ServiceSource};

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cursio-panes-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn panes_summarize_procs_and_rate_limit_guard_respect_ten_second_floor() {
        assert_eq!(summarize_pane_procs(&[]), None);

        let single = vec![ProcStat {
            pid: 4100,
            ppid: 4000,
            name: "node".to_string(),
            rss_bytes: 120 * 1024 * 1024,
            cpu_ms: 15,
        }];
        let (label, total, lead) = summarize_pane_procs(&single).expect("summary");
        assert_eq!(label, "node \u{b7} 120 MB");
        assert_eq!(total, 120 * 1024 * 1024);
        assert_eq!(lead, "node");

        let multi = vec![
            ProcStat {
                pid: 4100,
                ppid: 4000,
                name: "npm".to_string(),
                rss_bytes: 40 * 1024 * 1024,
                cpu_ms: 10,
            },
            ProcStat {
                pid: 4101,
                ppid: 4100,
                name: "vite".to_string(),
                rss_bytes: 160 * 1024 * 1024,
                cpu_ms: 85,
            },
        ];
        let (label2, total2, lead2) = summarize_pane_procs(&multi).expect("multi summary");
        assert_eq!(label2, "vite+1 \u{b7} 200 MB");
        assert_eq!(total2, 200 * 1024 * 1024);
        assert_eq!(lead2, "vite");

        let t0 = Instant::now();
        assert!(should_sample_procs(None, t0, false));
        assert!(!should_sample_procs(Some(t0), t0 + Duration::from_secs(3), false));
        assert!(!should_sample_procs(Some(t0), t0 + Duration::from_secs(9), false));
        assert!(should_sample_procs(Some(t0), t0 + Duration::from_secs(10), false));
        assert!(should_sample_procs(Some(t0), t0 + Duration::from_secs(1), true));
    }

    #[test]
    fn a_service_is_typed_into_a_shell_restarted_over_a_server_and_never_typed_into_an_editor_or_a_remote_shell() {
        use ServiceLaunch::{Restart, Tab, Type};
        // A shell at its prompt takes the command; one with a job behind its prompt is restarted over.
        assert_eq!(service_launch(Some("zsh"), false, false, false), Type);
        assert_eq!(service_launch(Some("-zsh"), false, false, false), Type, "a login shell has a dash before its name");
        assert_eq!(service_launch(None, false, false, false), Type, "what is in front is not known yet");
        assert_eq!(service_launch(Some("bash"), true, false, false), Restart);
        // What runs a service in front of the shell is stopped, and the command goes after it.
        for server in ["node", "vite", "cargo", "npm", "python3", "next-server", "http.server", "docker"] {
            assert_eq!(service_launch(Some(server), false, false, false), Restart, "{server}");
        }
        // A program that takes the line as its own input is not typed into: Ctrl-C and `npm run dev` would be keys in an editor, words
        // to a database, a password for sudo, or a command on another computer.
        for takes in ["vim", "nvim", "/usr/bin/vim", "Vim", "less", "man", "ssh", "mosh", "sudo", "tmux", "psql", "sqlite3", "htop", "gdb", "-su"] {
            assert_eq!(service_launch(Some(takes), false, false, false), Tab, "{takes}");
            assert_eq!(service_launch(Some(takes), true, false, false), Tab, "{takes}: its children do not make it a shell");
        }
        // The program is the first word of what is in front: `vim notes.md` is `vim`.
        assert_eq!(service_launch(Some("vim notes.md"), false, false, false), Tab);
        // An agent's pane, a chat, and a tab that was asked for are tabs, whatever is in front.
        assert_eq!(service_launch(Some("zsh"), false, true, false), Tab);
        assert_eq!(service_launch(Some("zsh"), false, false, true), Tab);
        // Words that only begin like one are not it.
        assert_eq!(service_launch(Some("viteserver"), false, false, false), Restart);
        assert_eq!(service_launch(Some("lessc"), false, false, false), Restart);
    }

    #[test]
    fn panes_service_launch_input_and_dir_resolution_merge_project_root() {
        assert_eq!(format_service_launch_input("pnpm run dev", false), "pnpm run dev\r");
        assert_eq!(format_service_launch_input("pnpm run dev", true), "\x03pnpm run dev\r");

        let root = temp_test_dir("services-merge");
        let sub = root.join("packages/web");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"workspace-app\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            sub.join("package.json"),
            r#"{"scripts": {"dev": "vite"}}"#,
        )
        .unwrap();

        let merged = resolve_services_for_dir(Some(&sub), Some(&root));
        assert!(merged.iter().any(|s| s == &ProjectService {
            name: "dev".to_string(),
            command: "npm run dev".to_string(),
            source: ServiceSource::PackageJson,
        }));
        assert!(merged.iter().any(|s| s.source == ServiceSource::CargoToml && s.name == "cargo check"));

        let cached = cached_pane_services(777, Some(&sub), Some(&root), true);
        assert_eq!(cached, merged);
        forget_pane_hud(777);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn panes_selection_prompt_and_nearest_agent_in_tab_select_closest_pane() {
        let send_prompt = build_selection_prompt("error[E0308]: mismatched types", false).expect("send prompt");
        assert!(send_prompt.contains("error[E0308]: mismatched types"));
        assert!(!send_prompt.starts_with("Fix this terminal error:"));

        let fix_prompt = build_selection_prompt("error[E0308]: mismatched types", true).expect("fix prompt");
        assert!(fix_prompt.starts_with("Fix this terminal error:\n```"));
        assert!(fix_prompt.contains("error[E0308]: mismatched types"));
        assert_eq!(build_selection_prompt("   \n  ", false), None);

        let leaves = vec![10, 20, 30, 40];
        let candidates = vec![10, 40];
        assert_eq!(nearest_agent_pane_in_tab(20, &leaves, &candidates), Some(10));
        assert_eq!(nearest_agent_pane_in_tab(30, &leaves, &candidates), Some(40));

        // Tie-breaker prefers the right/next neighbour in split order.
        let leaves_tie = vec![10, 20, 30];
        let both_sides = vec![10, 30];
        assert_eq!(nearest_agent_pane_in_tab(20, &leaves_tie, &both_sides), Some(30));

        assert_eq!(selection_pill_top(1, 300.0), 8.0);
        assert_eq!(selection_pill_top(5, 300.0), 10.0);
        assert_eq!(selection_pill_top(5, 20.0), 4.0);
    }

    #[test]
    fn panes_hud_state_tracks_popovers_and_cleans_up_on_drop() {
        let pane_id = 888;
        set_pane_procs_for_test(
            pane_id,
            55000,
            vec![ProcStat {
                pid: 55001,
                ppid: 55000,
                name: "cargo".to_string(),
                rss_bytes: 256 * 1024 * 1024,
                cpu_ms: 200,
            }],
        );
        set_pane_hud_popover(Some(PaneHudPopover::Processes(pane_id)));
        assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes(pane_id)));

        forget_pane_hud(pane_id);
        assert_eq!(pane_hud_popover(), None);
    }
}

