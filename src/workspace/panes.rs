use super::closed_kept::Letting;
use super::*;
use crate::design::card as anatomy;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::design::{Form, Shaped};

/// The name of the lock that says Secure Keyboard Entry is on (`Workspace::secure_lock`).
const SECURE_LOCK: &str = "pane-secure-lock";
/// A pane narrower than this has no room for the lock beside what it shows.
const SECURE_LOCK_LEAST: f32 = 200.0;
/// How far under the pane's head the lock stands.
const SECURE_LOCK_TOP: f32 = 8.0;

/// The lines of scrollback that the pane of a Thread keeps, at the most. What a person reads of a Thread is its rows; the pane's own terminal is the agent's screen that the
/// icon of the head goes to, and ten thousand lines of it are tens of megabytes in the window and as much again in the server that holds the pane (`Terminal::lighten`): about 81 MB
/// less in a window with two agents and a Browser, as it was measured. The side's pane has had this number from the start (`side_maker`).
pub(super) const THREAD_SCROLLBACK: usize = 2_000;

/// The scrollback a new pane is made with: what the settings say, and for a pane that starts a Thread no more than `THREAD_SCROLLBACK`. A setting lower than that is kept as the
/// person set it, and a Terminal is always what the settings say.
pub(super) fn scrollback_for(configured: usize, starts_a_thread: bool) -> usize {
    if starts_a_thread { configured.min(THREAD_SCROLLBACK) } else { configured }
}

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
        let persist = session.persistent();
        // A window whose connection really is over ssh asks its Computer at once which programs it has: what its first start is judged by is then
        // that Computer's and not this Mac's (`programs_there`). A window that has some other connection (a test's) reaches nothing.
        let over_ssh = session.machine_name().is_some();
        let mut workspace = Self::build(scheme, config, session, &state, persist, machine, machines, window, cx);
        // Remote workspaces share the local window and its display subscriptions.
        if workspace.machine.is_none() {
            workspace._subscriptions.extend(layouts::watch_display(window, cx));
        }
        if workspace.machine.is_none() && !over_ssh {
            workspace.keep_decisions_for_hand_offs();
            workspace.keep_triggers_stepped(window, cx);
        }
        workspace.restore(&state, window, cx);
        workspace.start_listening(window, cx);
        workspace.browser_watch(window, cx);
        if over_ssh && workspace.machine.is_some() {
            workspace.card_know_askers(cx);
        }
        // The layout that was just put back is handed to the thread that writes it at once, and not after the first change: the file still holds the mark that this start left in it
        // (`State::read_from`), and a window that is killed before its first save, which took most of a second, left the mark for the next start to count.
        workspace.save_soon(cx);
        workspace
    }

    /// The window's model with nothing put back in it: what `new` makes before it restores the panes the server kept, listens to the server and
    /// watches the browser. A window that holds one agent that came from another (`agent_window.rs`) is made from this alone, since the first
    /// window of the process is the one that adopts the server's panes and hears its news. `persist` is whether the window writes the layout file.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build(
        scheme: &'static Scheme,
        config: Config,
        session: Session,
        state: &State,
        persist: bool,
        machine: Option<String>,
        machines: Entity<Machines>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let default_font_size = config.font.size.clamp(FONT_MIN, FONT_MAX);
        let font_size = if persist {
            state
                .font_size
                .map_or(default_font_size, |size| size.clamp(FONT_MIN, FONT_MAX))
        } else {
            default_font_size
        };
        if persist {
            // The files that were marked as viewed in the Changes list in the runs before, which hold for as long as their change does.
            card::viewed::seed(&state.viewed);
        }
        let appearance_chosen = persist && state.appearance.is_some();
        let look = look::Look::new(scheme, config.interface_style.is_glass()).with_extended_palettes(config.terminal.extended_palette_for(true), config.terminal.extended_palette_for(false)).with_display_p3(config.terminal.display_p3).with_text_contrast(config.text_contrast).with_tint_with_theme(config.tint_with_theme).with_diff_colours(config.diff_colours).with_glass_amount(config.glass_amount);
        let theme = look.dress(scheme);
        // A picture of this window (the offscreen build) is laid over a backdrop that has the glass's tint, while the window is Glass.
        #[cfg(feature = "offscreen")]
        crate::glass_style::note_window(&theme);
        session.set_palette(&theme.term);

        let mut subscriptions = Vec::new();
        // Whatever ends the program, the arrangement is written down first.
        subscriptions.push(cx.on_app_quit({
            move |this: &mut Workspace, cx: &mut Context<Workspace>| {
                this.save_now(cx);
                // What was typed in the last moments is not left for a pause that the end of the app does not wait for (`typed_keep.rs`).
                this.typed_write(cx);
                async {}
            }
        }));
        // The chips in the bar change when the machines do, and a fold of a computer's heading in the list is written with the layout (`computer_folds_changed`).
        subscriptions.push(cx.observe(&machines, |this, _, cx| {
            this.computer_folds_changed(cx);
            cx.notify();
        }));
        // The system says when the window can or cannot be seen and when it has or has not the keyboard: what its Terminals are told of where they stand follows (`window_sight.rs`).
        subscriptions.extend(Self::watch_window_sight(window, cx));
        // Escape lets go of a pane that is being carried (the drag ends, nothing moves), and is not typed into the pane under it. With
        // nothing carried it puts away the card that the head of the pane the keyboard is in has open (`escape_card`), also before the
        // program in the pane is given the key. The window's other Escapes that are asked for before a pane has the key are in the same
        // chain, so that one press puts away one of them and not two: the card, the wait of a switch, the line that waits for an answer, the pair that leaves Zen.
        let carrier = cx.entity().downgrade();
        let mine = window.window_handle();
        subscriptions.push(cx.intercept_keystrokes(move |event, window, cx| {
            // A tray of a stack in the strip that is open has the arrows, Enter and Escape before anything has them, a terminal's keymap and the composer's too (`tab_tray.rs`).
            if window.window_handle() == mine {
                let taken = carrier.update(cx, |this, cx| this.tray_heard(&event.keystroke, window, cx)).unwrap_or(false);
                if taken {
                    cx.stop_propagation();
                    return;
                }
            }
            // A held Escape puts away one thing, as one press does: the repeats of it are nobody's (`key_repeat.rs`).
            if event.keystroke.key != "escape" || crate::key_repeat::repeats(window, &event.keystroke) {
                return;
            }
            let carried = carrier
                .update(cx, |this, cx| {
                    let was = this.put_down_pane();
                    if was {
                        cx.notify();
                    }
                    was
                })
                .unwrap_or(false);
            // A tab that is carried is let go of the same way: the drag ends, nothing moves, and the strip closes its gap.
            let tab = !carried && carrier.update(cx, |this, _| this.carries_tab()).unwrap_or(false);
            let stopped = (carried || tab) && cx.stop_active_drag(window);
            if carried || stopped {
                cx.stop_propagation();
            } else if window.window_handle() == mine && !event.keystroke.modifiers.modified() {
                // The card that a hover opened beside a row of the list goes too; the key is not taken by it.
                let _ = carrier.update(cx, |this, cx| this.beside_escape(cx));
                // Or, while the wait of a switch is shown in the head of that pane, it goes back (`escape_switch`); or the line that waits for an answer is put away, wherever the keyboard
                // is (`notice_escaped`); or it is the second of the two that leave Zen (`zen_escape`).
                let put_away = carrier
                    .update(cx, |this, cx| {
                        this.escape_card(window, cx) || this.escape_switch(window, cx) || this.notice_escaped(window, cx) || this.zen_escape(window, cx)
                    })
                    .unwrap_or(false);
                if put_away {
                    cx.stop_propagation();
                }
            }
        }));

        let candidates = agents::candidates(&config);
        let binaries: Vec<&str> = candidates.iter().flat_map(Agent::programs).collect();
        // The folders of the PATH are asked together for a moment at most, for a share that is gone holds each look in it: the window must be on the screen before it is. What had not
        // answered by then is read as not known yet and comes in when it does (`agents::first_look`).
        // What the lists of agents read when they draw (`catalogue::standing_kept`) is asked in the same look, so that none of them says "not installed" for the moment that nobody has looked.
        let listed = crate::catalogue::programs_asked(&crate::catalogue::merged(&config).entries);
        // The programs that the list of shells of a PC reads where they are (`os_shell::list::kept_program`) are asked in the same look, so that the first list that the palette makes has them.
        let shells = crate::os_shell::list::programs_asked().iter().copied();
        let looked = agents::kept_programs::first_look(&binaries.iter().copied().chain(listed.iter().map(String::as_str)).chain(shells).collect::<Vec<_>>());
        let found: HashSet<String> = binaries.iter().filter(|name| looked.contains(**name)).map(|name| (*name).to_string()).collect();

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
        let this_mac = machine.is_none();
        // Whether the folders of the locks and the colours are there is asked of the disk together, for a moment at most in all (`projects::dirs_within`): a folder
        // on a network share that is gone holds the one that asks for the system's own time-out, and the window stood still before it was on the screen (b1624).
        // A folder that did not answer is kept as there, for a lock or a colour is the person's, and a share that is asleep is no reason to lose it.
        let there = if this_mac {
            // The project the strip was scoped to is asked of the disk in the same batch: one that is gone is every project again (`strip_scope.rs`).
            let named: Vec<PathBuf> = state
                .locked
                .iter()
                .cloned()
                .chain(state.project_colours.keys().map(PathBuf::from))
                .chain(state.strip_scope.iter().cloned())
                .collect();
            projects::dirs_within(&named, projects::FOLDER_WITHIN)
        } else {
            HashMap::new()
        };
        let still_there = |root: &Path| there.get(root).copied().unwrap_or(true);
        // The kinds of link that the person said `Always open this kind` for are this Mac's, and the first window that opens gives them (`links::apps`).
        if this_mac && persist {
            crate::links::apps::restore(&state.trusted_link_schemes);
        }
        Workspace {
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
            next_walk: Default::default(),
            explaining: None,
            layout: Layout::default(),
            surface: std::cell::Cell::new(one_surface::Surface::GROUND),
            drag: None,
            tab_scroll: ScrollHandle::new(),
            folded: state.folded.iter().cloned().collect(),
            past_folded: state.past_folded.iter().cloned().collect(),
            // A lock of a folder that is not there any more (the project was removed or renamed) is not kept; a Computer's folders cannot
            // be looked at from here.
            locked: project_lock::kept(&state.locked, |root| !this_mac || still_there(root)),
            strip_seen: (0.0, 0, false),
            strip_settling: false,
            roster: Default::default(),
            strip_pass: Default::default(),
            strip_expanded: false,
            arrived: None,
            landing: None,
            announcing: Default::default(),
            call_held: None,
            call_unsent: None,
            words_yes: Vec::new(),
            closed: if persist { state.closed_tabs.iter().take(tabs::CLOSED_KEPT).cloned().collect() } else { Vec::new() },
            closing_pinned: Default::default(),
            asked_in: None,
            close_ask: Default::default(),
            closing_project: Default::default(),
            asking: Default::default(),
            leaving: Vec::new(),
            spare: Rc::default(),
            strip_hold: Default::default(),
            stack_tray: std::cell::RefCell::default(),
            strip_rest: Default::default(),
            strip_nests: Vec::new(),
            pane_place: Default::default(),
            strip_folded: Default::default(),
            strip_listed: Default::default(),
            full_screen: Default::default(),
            view_ticked: Default::default(),
            bar_away: Default::default(),
            bar_took: Default::default(),
            chip_width: Rc::default(),
            strip_moves: Rc::default(),
            spring: Default::default(),
            title_holds: Default::default(),
            files: {
                let (sessions, files) = files_panel::docks_saved(state);
                FilesPanel {
                    open: files.open,
                    width: files.width,
                    tree_width: files.tree_width,
                    side_card: Rc::new(Cell::new(state.side_card)),
                    sessions,
                    card: card::Card::saved(state.files_view.as_deref(), state.session_names.clone())
                        .with_list(state.session_all, &state.session_chips)
                        .with_groups(&state.session_groups)
                        .with_rest(&state.session_rest)
                        .with_usage(state.usage_month),
                    ..FilesPanel::default()
                }
            },
            sidebar: sidebar::SidebarState::new(state.sidebar_width, persist && state.sidebar_activity)
                .with_right_width(state.sidebar_width_right)
                .with_past(!(persist && state.list_past_off)),
            projects: Projects {
                recents: Recents::new(&state.projects),
                agents: agent_switch::LastAgents::from_saved(&state.project_agents),
                ..Projects::default()
            },
            facts: Default::default(),
            start_looks: Default::default(),
            files_menu: None,
            files_menu_focus: None,
            pane_menu: None,
            pane_menu_focus: None,
            menu_return_focus: None,
            pick: None,
            pick_focus: cx.focus_handle(),
            recent: None,
            recent_focus: cx.focus_handle(),
            adopting: None,
            ask_hints: 0,
            peek_focus: cx.focus_handle(),
            persist,
            computer_folds: Vec::new(),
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
            unread: Default::default(),
            pane_naming: None,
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
            agent_programs: Default::default(),
            found,
            scanned: false,
            _scan: None,
            _quiet: None,
            _news: None,
            elsewhere: elsewhere::Elsewhere::default(),
            runs: schedules::Runs::default(),
            remote_history: None,
            schedules_open: None,
            browser: browser_view::Browser::new(cx),
            carrying: None,
            drop_look: Default::default(),
            tab_gap: None,
            tear_flag: Default::default(),
            pane_room: Default::default(),
            parked_panes: Vec::new(),
            park: Default::default(),
            float: Default::default(),
            layouts: layouts::Kept::from_saved(state, persist),
            empty_focus: cx.focus_handle(),
            keys: Default::default(),
            _subscriptions: subscriptions,
            plugins: Vec::new(),
            plugin_state: super::plugins::State::default(),
            pending_carry_on: HashMap::new(),
            server_replaced: false,
            tab_pill: pill::Pills::default(),
            going_cards: Default::default(),
            notices: notice::Notices::default(),
            notices_list: Default::default(),
            last_window_title: String::new(),
            update: update_notice::Notice::default(),
            secure_on: false,
            limit_waits: limit_resume::Waits::load(&state.limit_waits, crate::limits::now()),
            muted: Default::default(),
            list: Default::default(),
            idle: asleep_watch::Idle::default(),
            calm_helpers: Default::default(),
            warm: warm_watch::Warm::default(),
            awake: awake::Awake::default(),
            chosen: Default::default(),
            // A colour of a folder that is not there any more is not kept, as a lock is not; a Computer's folders cannot be looked at from here.
            colours: project_colour::Colours::load(&state.project_colours, |root| !this_mac || still_there(root)),
            viewer: None,
            picture_gallery: None,
            nav: nav_history::Nav::default(),
            recent_tabs: Default::default(),
            areas: focus_areas::Areas::default(),
            build: tasks::Build::default(),
            even: Default::default(),
            fades: Default::default(),
            focus_edge: Default::default(),
            pointer: Default::default(),
            foot_menus: Default::default(),
            start_kept: Default::default(),
            sign_ins: Default::default(),
            help_threads: Vec::new(),
            empty_page: None,
            pending_pages: HashSet::new(),
            head_revealed: HashSet::new(),
            heads_still: Default::default(),
            finish_told: HashSet::new(),
            helper_ends: Default::default(),
            set_up_panes: HashMap::new(),
            open_repo: Default::default(),
            auto_clean: Default::default(),
            dispatch: Default::default(),
            model_reads: Default::default(),
            task_runs: Default::default(),
            key_run: key_run::Here::from_state(&state.key_runs_allowed),
            assistants: assistants::Here::new(),
            review: None,
            delegate: delegate::Delegate::new(crate::assistants::store::Store::here()),
            reply: None,
            reply_kept: None,
            isolation: isolation::State::from_state(state.task_worktree_told),
            last_editor: state.last_editor.as_deref().and_then(crate::editor::Editor::from_word),
            strip_scope: strip_scope::restored(state.strip_scope.clone(), persist, this_mac, still_there),
            zen: None,
            agent: None,
            moved: Vec::new(),
            giving: Default::default(),
            added_folders: Vec::new(),
            draft_edits: Vec::new(),
            typed_by_hand: Default::default(),
            inserted_paths: crate::recent_paths::chosen::Chosen::own(),
            seen_notes: Default::default(),
            sight: Default::default(),
        }
    }

    /// Puts the window back as it was: the panes the server kept, in the
    /// arrangement that was saved. When the server is new (the machine was
    /// restarted), the arrangement comes back with fresh shells in the same
    /// folders.
    pub(super) fn restore(&mut self, state: &State, window: &mut Window, cx: &mut Context<Self>) {
        crate::start_log::once_with("restore_begin", state.tabs.len());
        let live: HashMap<u32, PaneInfo> = self
            .session
            .panes()
            .iter()
            .map(|info| (info.id, info.clone()))
            .collect();
        // A server that holds no pane at all is as good as a new one: there is nothing running in it to attach to, and a layout that names panes (a window that was cut short before the
        // server was asked for any of them) has them all made again, the shells as well as the Threads. Only a server that holds some pane has let go of the others on purpose.
        let same_server = self.persist && state.server_id == self.session.server_id() && !live.is_empty();
        // The closed tabs whose programs the server still keeps alive stay as they are; the others are plain records (`closed_kept.rs`).
        self.kept_restored(&live);
        let mut shown: HashSet<u32> = HashSet::new();
        // The sections of the list at the side come back by their names, before the tabs that were in them (`list_sections.rs`).
        if self.persist {
            self.list.restore_names(&state.list_sections);
        }
        // The headings of the computers that were folded come back folded, by the computers' names (`State::computers_folded`): the window of this Mac reads them into the list that every window shares, and
        // a name that no computer has any more is let go there. What the layout has now is noted, so that this is no news for the write that follows.
        if self.persist && self.machine.is_none() {
            let names = state.computers_folded.clone();
            self.machines.update(cx, |machines, cx| machines.restore_folds(&names, cx));
            self.computer_folds = self.machines.read(cx).folded_names();
        }

        // The saved tabs, then the saved cards of the pile, which are made as tabs and then put away. Each is put right first (`config::mend`, b490): a
        // leaf or a float that names a pane the server does not have, or one that an earlier place has, is left out, so that no pane is drawn twice and
        // none of the boxes is a hole; what was changed is counted, and said once at the end.
        let mut mended = crate::config::mend::Mended { file: state.mended.0, ..Default::default() };
        let mut used: HashSet<u32> = HashSet::new();
        // A pane that the layout names with an agent's record and that this server does not hold is one that was never started: a window that was cut short while its panes were still waiting
        // their turn to start (`carry_on::RESUME_STAGGER`) saved the layout with them, and the server never had them. Its Thread or screen is made again from its record, as a new server's
        // would be, and the tab is not let go. A pane without a record that the server lacks is closed, and stays out.
        let remake_agents = self.machine.is_none() && self.config.resume_agents();
        // A plain shell that the window before held back and had not yet asked the server for (`State::unstarted`, `lazy_shells`) is no closed pane either: the server never had it, and its tab is made
        // again as a shell, as a Thread's is from its record. On another computer nothing is held back, and the layout says none.
        let unstarted: HashSet<u32> = if self.machine.is_none() { state.unstarted.iter().copied().collect() } else { HashSet::new() };
        // A pane that took the place of one that the layout still names (a Thread where a shell stood, a restart) was made after the layout was written, and the window went before it wrote
        // it again: the pane stands in the place of the old one, and not as a stray at the end of the row (`PaneInfo::replaced`).
        let replaced_by: HashMap<u32, u32> = if same_server && live.values().any(|info| !info.replaced.is_empty()) {
            let held: HashMap<u32, Vec<u32>> = live.iter().map(|(id, info)| (*id, info.replaced.clone())).collect();
            let tabs: Vec<&TabState> = state.tabs.iter().chain(state.parked.iter()).collect();
            crate::config::mend::replaced_by(&tabs, &held)
        } else {
            HashMap::new()
        };
        // Where each tab that is kept stood in the saved row (a card of the pile stood in none): a tab that is left out moves the ones after it up, so the tab that was in front is found by the place that it had.
        let mut kept_at: Vec<usize> = Vec::new();
        let put_right: Vec<(TabState, bool)> = if self.persist {
            state
                .tabs
                .iter()
                .map(|tab| (tab, false))
                .chain(state.parked.iter().map(|card| (card, true)))
                .enumerate()
                .filter_map(|(at, (tab, parked))| {
                    let (tab, changed) = crate::config::mend::tab(
                        tab,
                        &|pane| !same_server || live.contains_key(&pane) || replaced_by.contains_key(&pane) || (remake_agents && tab.agents.contains_key(&pane)) || unstarted.contains(&pane),
                        &mut used,
                    )?;
                    mended.add(changed);
                    kept_at.push(if parked { usize::MAX } else { at });
                    Some((tab, parked))
                })
                .collect()
        } else {
            Vec::new()
        };
        let saved: Vec<(&TabState, bool)> = put_right.iter().map(|(tab, parked)| (tab, *parked)).collect();
        // The folders that the panes are to begin in, where a new server makes them again, are asked about together, for a moment at most in all
        // (`projects::dirs_within`): a folder that does not answer is taken for gone, and its panes say so (b1624). Asked one by one, a share that is gone
        // held the start of the window for the system's own time-out for each folder of it.
        let remade_here = same_server
            && saved.iter().any(|(tab, _)| {
                (remake_agents && tab.agents.keys().any(|pane| !live.contains_key(pane) && !replaced_by.contains_key(pane))) || tab.panes().iter().any(|pane| unstarted.contains(pane) && !live.contains_key(pane))
            });
        let there: HashMap<PathBuf, bool> = if self.machine.is_none() && (!same_server || remade_here) {
            let mut seen = HashSet::new();
            let folders: Vec<PathBuf> = saved.iter().flat_map(|(tab, _)| tab.folders()).map(PathBuf::from).filter(|dir| seen.insert(dir.clone())).collect();
            projects::dirs_within(&folders, projects::FOLDER_WITHIN)
        } else {
            HashMap::new()
        };
        let mut all_mapped: HashMap<u32, PaneId> = HashMap::new();
        let mut front_tab = None;
        for (put, (tab, parked)) in saved.into_iter().enumerate() {
            // What the user marked the panes with goes to the panes they are now.
            let mut marked: Vec<(PaneId, Mark)> = Vec::new();
            // Which pane each saved one became: a new server has new panes for them.
            let mut mapped: Vec<(u32, PaneId)> = Vec::new();
            let mut resolve = |pane: u32, cwd: Option<&str>| -> Option<PaneId> {
                // The pane that took the place of one that the layout names is the one that is attached for it; what the layout kept of the old one (its agent's record) says what ran there before.
                let taken_by = replaced_by.get(&pane).copied();
                let held = taken_by.unwrap_or(pane);
                let record = tab.agents.get(&pane).filter(|_| taken_by.is_none());
                let on_server = same_server && live.contains_key(&held);
                // The server does not hold this pane, the layout has no record to make it from and does not say that the window held it back: it was closed, and is let go (`remake_agents`, `unstarted`).
                if same_server && !on_server && !(remake_agents && tab.agents.contains_key(&pane)) && !unstarted.contains(&pane) {
                    return None;
                }
                let made = if on_server {
                    // The program carries on where it was: attach to it. One
                    // that has ended quietly while we were away is let go.
                    let info = live.get(&held)?;
                    if info.exited == Some(0) {
                        return None;
                    }
                    shown.insert(held);
                    let made = self.attach_pane(info, window, cx);
                    // The screen of an agent began when the layout says, and not when this window found it, and it holds what its Thread had picked (`carry_on::restore_held`).
                    // A Thread that was saved while it was still being asked for its picks holds them again, and is asked once its agent says it is up.
                    if let Some(saved) = record.filter(|_| self.machine.is_none())
                        && let Some(attached) = self.panes.get(&made)
                    {
                        attached.terminal.update(cx, |terminal, cx| {
                            carry_on::restore_held(terminal, saved);
                            // A Thread whose program still runs goes on with the line that began it, so that the layout saved next still has it.
                            if !crate::procinfo::is_shell(&info.process) {
                                carry_on::keep_line_of(terminal, saved);
                            }
                            // A Thread that nobody spoke in, whose program went while the window was away and left the shell in front, is the Thread that ended, and not a screen with
                            // the program's last lines (`Terminal::ended_before_it_spoke`). One whose program is still in front tells its own conversation.
                            if saved.chat && !saved.spoken && crate::procinfo::is_shell(&info.process) && let Some(command) = saved.command.as_deref() {
                                terminal.ended_before_it_spoke(command, cwd.map(PathBuf::from), cx);
                            }
                            // A Thread that had spoken and is still up asks for its rows as soon as the server tells it is one, and does not wait for its beat to say so.
                            if saved.chat && saved.spoken {
                                terminal.expect_thread_again();
                            }
                        });
                        self.ask_restored_thread(made, saved, window, cx);
                    }
                    // A page that nobody answered is the page again as soon as its Thread is up (`start_tab`).
                    if self.machine.is_none() && record.is_some_and(|saved| saved.page) {
                        self.pending_pages.insert(made);
                    }
                    made
                } else {
                    let saved_agent = tab.agents.get(&pane).cloned();
                    // A page that nobody answered comes back as a page, and never as a shell with a note: nothing was said in its Thread to go back to, so the Thread begins again with
                    // the line it was begun with, and the page is shown over it when it is up (`pending_pages`). Where agents are not carried on (`resume_agents` off) no agent is started at all.
                    let page_again = self.machine.is_none()
                        && self.config.resume_agents()
                        && saved_agent.as_ref().is_some_and(|saved| saved.page && saved.chat && saved.command.is_some());
                    // The last is whether the Thread that comes back was in the middle of a turn that the restart cut: it offers to go on (`chat_ui::continue_where`), and never goes on by itself.
                    // What the agent's rule left out of its line, said in the pane once it is made (`carry_on::left_out_note`).
                    let mut left_out: Option<String> = None;
                    let (input, fallback, keep_pending, cut_turn) = match saved_agent {
                        // A page that had no Thread of an agent under it has nothing to begin again: the shell comes, and the page is made over it below (`bring_back_bare_page`).
                        Some(ref saved) if self.machine.is_none() && saved.is_bare_page() => (None, None, None, false),
                        // A Thread that had no agent in it has no program to begin again, and is no agent that is not installed: the shell comes, and the Thread is made over it below
                        // (`bring_back_agentless_thread`).
                        Some(ref saved) if self.machine.is_none() && saved.is_agentless_thread() => (None, None, None, false),
                        Some(ref saved) if page_again => (saved.command.as_ref().map(|command| format!("{command}\r")), None, None, false),
                        Some(ref saved) if self.machine.is_none() && self.config.resume_agents() => {
                            let rule = self.resume_rule_for(saved);
                            let mut action = carry_on::decide_with_rows_under(
                                saved,
                                rule,
                                |bin| self.binary_available_for_good(bin),
                                |product, session| carry_on::session_exists_for(saved, cwd.map(Path::new), product, session),
                                carry_on::pointer_waits_in_kept_rows,
                            );
                            self.restore_thread_tools(&mut action, saved, cwd.map(Path::new));
                            if matches!(
                                action,
                                carry_on::WhatToDo::Screen { .. } | carry_on::WhatToDo::Chat { .. } | carry_on::WhatToDo::Fresh { .. } | carry_on::WhatToDo::Blank { .. }
                            ) {
                                left_out = carry_on::left_out_note(&carry_on::left_out_of(saved, rule));
                            }
                            match &action {
                                carry_on::WhatToDo::Chat { command, .. } => (Some(format!("{command}\r")), None, Some(saved.clone()), saved.in_turn),
                                carry_on::WhatToDo::Screen { command, .. } | carry_on::WhatToDo::Fresh { command, .. } => {
                                    (Some(format!("{command}\r")), None, Some(saved.clone()), false)
                                }
                                // A Thread that nobody spoke in begins anew, and is kept under no session: the id it held was never filed.
                                carry_on::WhatToDo::Blank { command, .. } => (Some(format!("{command}\r")), None, Some(carry_on::begun_anew_record(saved)), false),
                                _ => {
                                    let unstarted = carry_on::unstarted_of(saved, &action);
                                    // A Thread that stands as its card keeps its record, so that the next layout still says what was here until the person answers the card.
                                    let kept = matches!(unstarted, Some(carry_on::Unstarted::Card { .. })).then(|| saved.clone());
                                    (None, unstarted, kept, false)
                                }
                            }
                        }
                        // A Computer's agents wait here as they do where `resume_agents` is off: the Computer is asked which programs it has before any is judged (`carry_on_there`).
                        Some(saved) => (None, None, Some(saved), false),
                        _ => (None, None, None, false),
                    };
                    // The server starts a pane whose folder is gone where it is itself, so that the pane comes all the same; the pane says it
                    // (b436). A folder on another computer is for its shell to say.
                    let gone_note = cwd
                        .map(Path::new)
                        .filter(|dir| self.machine.is_none() && !there.get(*dir).copied().unwrap_or(false))
                        .map(Self::folder_gone_words);
                    let starts_a_line = input.is_some();
                    let made = self.spawn_pane(cwd.map(PathBuf::from), input, window, cx);
                    let held_agent = tab.agents.get(&pane).filter(|_| self.machine.is_none());
                    // What the pane that ended had on its screen is shown in the one that takes its place.
                    if let Some(taking_over) = self.panes.get(&made) {
                        taking_over.terminal.update(cx, |terminal, cx| {
                            terminal.revive = Some(pane);
                            // The screen that is begun again at its session began, as far as the person's picks go, when the one it takes the place of did.
                            if let Some(saved) = held_agent {
                                carry_on::restore_held(terminal, saved);
                            }
                            if let Some(ref note) = gone_note {
                                terminal.note_quiet_line(note, cx);
                            }
                            // An agent that was not started says so in its pane: a screen with one line, a Thread with its card (`carry_on::unstarted_of`).
                            if let Some(ref unstarted) = fallback {
                                carry_on::leave_in_pane(terminal, unstarted, cwd.unwrap_or_default(), cx);
                            }
                            if cut_turn {
                                terminal.continue_offer = true;
                                terminal.restart_cut = true;
                            }
                        });
                    }
                    if let Some(note) = left_out {
                        self.came_back_without(made, note, held_agent.and_then(|saved| saved.command.clone()), window, cx);
                    }
                    if let Some(saved) = keep_pending {
                        self.pending_carry_on.insert(made, saved);
                    }
                    // A Thread that was saved while it was still being asked for its picks begins again at its session, and is asked for them once its agent is up.
                    if starts_a_line && let Some(saved) = held_agent {
                        self.ask_restored_thread(made, saved, window, cx);
                    }
                    if page_again {
                        self.pending_pages.insert(made);
                    }
                    made
                };
                // A page that was saved with no Thread of an agent under it is the page again over the shell that is there, cold where it was cold.
                if self.machine.is_none()
                    && let Some(saved) = record.filter(|saved| saved.is_bare_page())
                {
                    self.bring_back_bare_page(made, cwd, saved.cold, cx);
                }
                if self.machine.is_none() && record.is_some_and(|saved| saved.is_agentless_thread()) {
                    self.bring_back_agentless_thread(made, cwd, window, cx);
                }
                // A Thread that went on with another agent in its own pane was saved with the note that begins it: the new agent's session is
                // told with the pointer alone, so the pane is given the note back, and its log puts it above the pointer (`ChatLog::seam`).
                if self.machine.is_none()
                    && let Some(seam) = record.and_then(|saved| saved.seam.clone())
                    && let Some(restored) = self.panes.get(&made)
                {
                    restored.terminal.update(cx, |terminal, _| terminal.pending_seam = Some(seam));
                }
                if let Some(mark) = tab.marks.get(&pane).map(|text| Mark::parse(text)).filter(|mark| !mark.is_empty()) {
                    marked.push((made, mark));
                }
                // The word that this pane leads goes with the pane when a new server had to make it again (the one that ran on
                // knows it by itself).
                if !on_server && tab.managers.contains(&pane) {
                    self.session.set_manager(made, true);
                }
                mapped.push((pane, made));
                all_mapped.insert(pane, made);
                Some(made)
            };
            let Some(root) = Node::from_state(&tab.root, &mut resolve) else {
                continue;
            };
            // The floats of the tab are panes like its leaves, made or attached the same way, and then put over it.
            let mut floating: Vec<(PaneId, &crate::config::FloatState)> = tab
                .floats
                .iter()
                .filter(|_| !parked)
                .filter_map(|float| Some((resolve(float.pane, float.cwd.as_deref())?, float)))
                .collect();
            // A layout written by hand, or by a version that let a tab keep more, may name more floats than a tab keeps (`MAX_FLOATS`): the
            // first stay over the tab, and the panes of the others are put in the pile, where nothing is lost and nothing is over the tab.
            for (extra, _) in floating.split_off(floating.len().min(float::MAX_FLOATS)) {
                self.parked_panes.push(extra);
                if !same_server || !live.contains_key(&extra) {
                    self.session.set_parked(extra, true);
                }
            }
            for (id, mark) in marked {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.mark = mark;
                }
            }
        // A pane that this server holds keeps its number; one that was made again (`remake_agents`) has the number it was given now.
        let focused = match mapped.iter().find(|(old, _)| *old == tab.focused) {
            Some((_, now)) => *now,
            None if same_server => tab.focused,
            None => 0,
        };
            let mut floats: Vec<float::Float> = floating
                .iter()
                .map(|(made, saved)| float::from_state(saved, *made, &|old| mapped.iter().find(|(was, _)| *was == old).map(|(_, now)| *now)))
                .collect();
            // The keyboard is never in a pane that is not drawn: the float that has it is drawn, whatever a layout written by hand says (`minimize.rs`).
            for float in floats.iter_mut().filter(|float| float.pane == focused) {
                float.minimized = false;
            }
            let floated = floats.iter().any(|float| float.pane == focused);
        let focused = if root.contains(focused) || floated {
                focused
            } else {
                root.leaves()[0]
            };
            // The pane that filled the tab fills it again, as the pane it is now; the keyboard is in it, as it was (or in a float over it).
            let zoomed = tab.zoomed.and_then(|saved| mapped.iter().find(|(old, _)| *old == saved).map(|(_, now)| *now));
            let zoomed = layout::keep_zoom(zoomed, &root);
            let focused = if floated { focused } else { zoomed.unwrap_or(focused) };
            let id = self.next_tab;
            self.next_tab += 1;
            for float in floats {
                self.float.add(id, float);
            }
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
            if !parked && kept_at.get(put) == Some(&state.active) {
                front_tab = Some(id);
            }
            // What the panel at the right was for this tab comes back with it (`panel_memory`); a card of the pile has no panel.
            if !parked && let Some(saved) = &tab.panel {
                self.files.memory.restore(id, saved);
            }
            // A tab that was muted is muted again, by any pane that the layout names for it (`tab_mute.rs`).
            if !parked {
                let was: Vec<u32> = mapped.iter().map(|(old, _)| *old).collect();
                self.mute_restored(id, &was, &state.muted);
                self.list_restored(id, &was, &state.list_tabs);
                // The panes that were the Browser are the Browser again (`browser_view::pane`).
                self.browsers_restored(&mapped, &state.browsers, window, cx);
            }
            // A card of the pile is no tab: its pane is put in the pile, and a new server is told that it is parked.
            if parked && let Some(card) = self.tabs.pop() {
                for pane in card.root.leaves() {
                    self.parked_panes.push(pane);
                    if !same_server || !live.contains_key(&pane) {
                        self.session.set_parked(pane, true);
                    }
                }
            }
        }
        // The names that a person gave panes are the panes' again, each on the pane that was made or attached for its number (`pane_names.rs`).
        self.restore_pane_names(&state.pane_names, &all_mapped);
        // A server restart can reuse a previous manager's number for another Thread.
        // Transfer each choice by the completed pane map, never by its old number.
        self.files.card.family_open.retain(|(machine, _), _| machine != &self.machine);
        for (old, open) in &state.family_open {
            if let Some(&pane) = all_mapped.get(old).filter(|_| !replaced_by.contains_key(old)) {
                self.files.card.family_open.insert((self.machine.clone(), pane), *open);
            }
        }
        // The pages that the Browser had open wait for its web view, which opens them (`browser_view::native_pane::sleep`).
        self.browser_pages_restored(state.browser_pages.as_ref());
        // The pinned tabs stand first. A layout written by hand, or by a version that had none, may not have them so.
        // The tab that was in front is the one that stood at `state.active` in the saved row. Where that tab is left out (its panes are gone) the place is read in the row that is made, as it always was.
        let front = front_tab.or_else(|| self.tabs.get(state.active.min(self.tabs.len().saturating_sub(1))).map(|tab| tab.id));
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let order = tabs::pinned_first(&flags);
        if order.iter().enumerate().any(|(now, was)| now != *was) {
            let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
            self.tabs = order.iter().filter_map(|ix| old[*ix].take()).collect();
        }
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        // The panes that were made again: all of them for a new server, and for the server that went on only those that it never had (`remake_agents`), which have a number of their own now.
        let remade: Vec<(u32, PaneId)> = all_mapped.iter().filter(|(old, made)| !same_server || *old != *made).map(|(old, made)| (*old, *made)).collect();
        if !same_server || !remade.is_empty() {
            // The words that the Threads of the window before left in their fields are kept under the number their panes had, and this server numbered the panes again: each number's
            // words go to the number its pane has now, all at once, before any Thread is up to look under a number (`build258`, F7's other way: the number of one pane is very often the
            // number that another had, and the Thread that came up first took the other's words).
            ChatView::carry_drafts_of_a_restart(self.machine.as_deref().unwrap_or(""), &remade);
            // A child may live in a split or in another tab: once every tab has made its new panes, rebuild the family links.
            let moved: HashSet<u32> = remade.iter().map(|(old, _)| *old).collect();
            let mut pairs: Vec<(PaneId, PaneId)> = state
                .parents
                .iter()
                .filter(|(old_child, old_parent)| !same_server || moved.contains(*old_child) || moved.contains(*old_parent))
                .filter_map(|(&old_child, &old_parent)| {
                    let child = *all_mapped.get(&old_child)?;
                    let parent = *all_mapped.get(&old_parent)?;
                    (child != parent).then_some((child, parent))
                })
                .collect();
            pairs.sort_unstable();
            for (child, parent) in pairs {
                self.session.restore_parent(child, parent);
                rail::set_parent(&(self.machine.clone(), child), Some((self.machine.clone(), parent)));
            }
            self.apply_carry_on_after_restore(cx);
            if !same_server {
                self.carry_on_there(window, cx);
            }
            // The shells of the tabs that are not in front are started behind the window, not with it (`lazy_shells`).
            self.hold_back_hidden_shells(cx);
        }

        // Panes the server runs that no tab shows: a child that a pane here began joins its parent's tab when there is room
        // (`kids_beside`), and the rest each get a tab of their own.
        // A pane that the server keeps alive for a tab that was closed (`kept_secs`) is no stray: no tab shows it until the tab is reopened.
        let mut strays: Vec<&PaneInfo> = live
            .values()
            .filter(|info| !shown.contains(&info.id) && info.tab.is_none() && info.kept_secs.is_none())
            .collect();
        strays.sort_by_key(|info| info.id);
        for info in strays {
            // A side that was open when the window that asked for it went away: it belongs to no tab and to no Thread now (`chat_ui::side`).
            if info.exited == Some(0) || info.name.as_deref() == Some(crate::chat_ui::side::PANE_NAME) {
                self.session.request(&Request::Close { pane: info.id });
                continue;
            }
            // A pane that the server says is parked (another window parked it, or this layout was lost) stays in the pile.
            if info.parked {
                let pane = self.attach_pane(info, window, cx);
                self.parked_panes.push(pane);
                continue;
            }
            let beside = self.beside_its_parent(info, window);
            let pane = self.attach_pane(info, window, cx);
            if let Some((ix, target, axis)) = beside {
                self.tabs[ix].root.split(target, pane, axis);
                continue;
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
        }

        if self.tabs.is_empty() {
            let dir = start_directory();
            if self.machine.is_none()
                && let Some(dir) = &dir
                && let Some(found) = projects::find_in_time(dir, Some(dir), crate::procinfo::home().as_deref())
            {
                self.projects.recents.touch(&found.root);
            }
            // Nothing was saved to come back to: the window opens on what a new tab is (an empty Thread, or the shell of `new_tab = "terminal"`).
            self.open_first_tab(dir, window, cx);
        } else {
            self.focus_current(window, cx);
            self.scroll_to_tab(self.active);
        }
        if mended.count() > 0 {
            self.say_here(tr!(crate::config::mend::LINE).to_string(), false, cx);
        }
        // The tabs of the last time could not be read at all, and the window that begins with none says why, once: the file is kept beside itself, so it is news and no alarm (no mark),
        // and it stays long enough for its cause to be read.
        if let Some(why) = state.unread.0.as_deref() {
            let line = tr_f!("Cursio could not read your tabs from last time: {why}", why = why);
            match self.tabs.get(self.active).map(|tab| tab.focused) {
                Some(id) => self.say_plain_for(id, line, TROUBLED, cx),
                None => self.notice(line, false, cx),
            }
        }
        // A page that was saved unanswered is the page again where its Thread is up already (a program that carried on shows its conversation at once); the others are shown as
        // their Threads come (`chat_changed`).
        for id in self.pending_pages.iter().copied().collect::<Vec<_>>() {
            if self.panes.get(&id).is_some_and(|pane| pane.chat.is_some()) {
                self.pending_pages.remove(&id);
                self.show_saved_page(id, window, cx);
            }
        }
        crate::start_log::once_with("restore_end", self.panes.len());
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
        self.spawn_pane_with_program(cwd, input, None, window, cx)
    }

    /// The line that a new pane is typed with: `input` with Cursio's tools as the settings say for its folder, and, where it starts a Thread whose agent has an adapter
    /// ready in a holder for this folder, the word that takes it (`warm_take`), as a switch to a Thread does. The holder is asked for BEFORE the tools are put on the line:
    /// `warm_take` works out the line the holder was started for from the line as it is given, and `thread_line` adds the tools to that itself, so the two must meet on
    /// the same line. A holder that is not ready, or was started for other words, is not taken, and any line that starts no Thread is as it was. A line that starts a
    /// Thread is also noted as the Thread opened last, which is what an adapter is held for beside it (`note_thread_opened`).
    pub(super) fn line_for_new_pane(&mut self, input: String, cwd: Option<&Path>) -> String {
        let tools = self.tools_for_line(cwd, &input);
        self.note_thread_opened(&input, cwd, tools);
        // The folders that the person added for this agent's next Thread (`add_folder.rs`) are put on after the holder is asked, as the tools are: it was started for the line without them.
        let line = crate::agents::with_chat_tools(&self.warm_take(input, cwd), tools);
        let line = self.with_added_folders(line);
        // The folders that the Project keeps beside its own, as ids, for a Thread that a person asked for in it (`project_roots.rs`): put on after the holder is asked, as the rest.
        self.with_project_folders(line, cwd)
    }

    /// `spawn_pane`, with the program that the pane runs in place of the login shell (`terminal_command`): only a new Terminal gives one.
    pub(super) fn spawn_pane_with_program(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        program: Option<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let (id, terminal, thread_agent, pressed) = self.make_pane_terminal(cwd, input, program, cx);
        let id = self.add_pane(id, terminal, window, cx);
        if let Some(agent) = thread_agent {
            self.start_clock(id, crate::switch_timeline::Way::NewThread, &agent, pressed, &[], cx);
            // What the code that made the pane has still to say of it (the session it goes back to, what it carries) is said before this runs,
            // and the first frame is drawn after it: the pane is a Thread from the start, not a bare shell until the program speaks.
            cx.defer_in(window, move |this, _, cx| this.thread_at_once(id, cx));
        }
        id
    }

    /// The terminal of a new pane, begun with the line and the folder it is given and not yet a pane of the window: its number, the terminal, the agent that its line starts when
    /// it starts a Thread, and when it was asked for. `spawn_pane_with_program` puts it in the window at once; a Thread that is to take the place of another when it is up
    /// (`thread_attach.rs`) is kept apart until then.
    pub(super) fn make_pane_terminal(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        program: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) -> (PaneId, Entity<Terminal>, Option<String>, switch_timeline::Pressed) {
        let id = self.session.new_pane_id();
        let session = self.session.clone();
        let palette = self.theme.term;
        let history_at_once = self.config.terminal.history_at_once;
        let shell_integration = self.config.terminal.shell_integration;
        // A chat that is started from here is given the tools the settings say for its folder: `panes` where nothing says otherwise (`ToolsSet::default()`), which is `cursio mcp` with
        // every group of the default, 44 tools in 42,105 bytes of list and 4,345 of instructions (`mcp/tests/list_budget.rs` pins both), and none where the person has turned them off;
        // a project may turn them down, never above the general level. The `--tools none` that `cursio acp` has by itself is the command line's alone.
        // A Thread that opens where an adapter of its agent stands ready for this folder takes it (`line_for_new_pane`).
        let input = input.map(|input| self.line_for_new_pane(input, cwd.as_deref()));
        let tsp = crate::tsp::wanted(&self.config.tsp_agents, input.as_deref());
        // A line that starts a Thread is put on the clock of starts (`switch_timeline`); a switch that made the pane says it again at its press.
        let thread_agent = input.as_deref().and_then(Self::thread_agent_of);
        // The program that Cursor Agent is on the computer that runs this window is asked for as a Thread of it starts, so that the words that follow (a fork, the box of what is typed, the flag of a mode) are
        // those of that program (`cursor_kind`).
        if thread_agent.as_deref() == Some(crate::vendors::VendorId::Cursor.spec().key) {
            let _ = self.cursor_kind();
        }
        let scrollback = scrollback_for(self.config.terminal.scrollback, thread_agent.is_some());
        let pressed = switch_timeline::Pressed::now();
        // The folders that the line gives the Thread besides its own, for its head and the tip of its path (`given_folders.rs`).
        let given = input.as_deref().map(crate::given_folders::in_line).unwrap_or_default();
        let project_ids = input.as_deref().map(crate::project_folders::start::ids_in_line).unwrap_or_default();
        let terminal = cx.new(|cx| {
            let mut terminal = Terminal::spawn(&session, id, cwd, input, scrollback, palette, cx);
            terminal.history_at_once = history_at_once;
            terminal.shell_integration = shell_integration;
            terminal.tsp = tsp;
            terminal.program = program;
            terminal.given_folders = given;
            terminal.project_folders = project_ids;
            terminal
        });
        (id, terminal, thread_agent, pressed)
    }

    /// A pane the server was already running.
    pub(super) fn attach_pane(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let session = self.session.clone();
        let palette = self.theme.term;
        let terminal = cx.new(|cx| Terminal::attach(&session, info, palette, cx));
        let id = self.add_pane(info.id, terminal, window, cx);
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.own_name = tabs::non_empty(info.name.as_deref()).map(str::to_string);
        }
        // The pid is a process of the computer that the server is on: a pane of another computer keeps none here, as `cached_pane_procs`, `programs_of`
        // and `pane_running` also refuse it, or what runs in the pane would be looked for under whatever process of this Mac has that number (b979).
        if self.machine.is_none() {
            note_pane_shell_pid(self.hud_key(id), info.pid);
        }
        if let Some(parent) = info.parent.or_else(|| self.session.parent_pane(id)).filter(|&parent| parent != id) {
            self.session.note_parent_pane(id, parent);
            rail::set_parent(&(self.machine.clone(), id), Some((self.machine.clone(), parent)));
        }
        // What an agent said while there was no window to hear it is still
        // news.
        if info.status.is_some()
            && let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
            }
        // A pane that the person marked as unread before the window came up rings again (`unread_marks.rs`).
        self.restore_unread(id);
        id
    }

    pub(super) fn add_pane(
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
        let option_key = self.config.terminal.option();
        let copy_on_select = self.config.terminal.copy_on_select;
        let flash_copies = self.config.terminal.copy_flash;
        let tab_title = self.config.terminal.tab_title;
        let force_palette = self.config.terminal.force_palette;
        let smooth_resize = self.config.terminal.smooth_resize;
        let anchor = self.config.terminal.grid_anchor;
        let min_contrast = self.config.terminal.terminal_min_contrast;
        let raised_contrast = self.session.programs_on_other_ground();
        let paste_confirm = self.config.terminal.paste_confirm;
        let (wheel_speed, smooth_scroll, overscroll) =
            (self.config.terminal.scroll_speed, self.config.terminal.smooth_scroll, self.config.terminal.overscroll);
        let remote_echo = self.config.terminal.remote_echo;
        let cursor_keys = crate::cursor_kit::Keys::of(&self.config.terminal);
        let ground_keys = crate::ground::Keys::of(&self.config.terminal);
        let selection_keys = crate::selection_look::Keys::of(&self.config.terminal);
        let (command_blocks, transient_prompts, notify_commands) = (
            self.config.terminal.command_blocks,
            self.config.terminal.transient_prompts,
            self.config.terminal.notify_commands,
        );
        // A command is let through when it ran as long as the shortest number that any folder asks for; the folder of the pane says the rest.
        let told_after = crate::terminal::told_after_of(self.config.finished_after_anywhere());
        let suggest = self.config.terminal.suggest;
        // The list of what Tab offers is the shell's, asked on this Mac: a pane
        // on another computer has its own Tab, unless that computer tells of its own.
        let tab_menu = self.config.terminal.tab_menu && (self.machine.is_none() || self.far.is_some());
        let far = self.far.clone();
        // A Thread of this pane that ends is judged by the programs of the Computer it runs on, where that Computer has said which it has (`tell_panes_programs_there`).
        let programs_there = self.programs_there().cloned();
        let history = self.history.clone();
        let (padding, padding_y) = (self.config.terminal.room_x(), self.config.terminal.room_y());
        let lenses = crate::config::LensDoors::of(&self.config.terminal);
        let resize_look = crate::resize_look::ResizeLook::of(&self.config.terminal);
        let scrollbar = self.config.terminal.scrollbar;
        let app_links = self.config.terminal.app_links;
        let web_links = self.config.terminal.web_links;
        let alt_click_moves_cursor = self.config.terminal.alt_click_moves_cursor;
        let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, font_size, window, cx));
        let mono = SharedString::from(self.config.font.family.clone());
        let tsp = cx.new(|cx| crate::tsp_view::TspView::new(view.clone(), terminal.clone(), theme, mono, cx));
        view.update(cx, |view, _| {
            view.font_family = family;
            view.look = look;
            view.option_as_meta = option_as_meta;
            view.option_key = option_key;
            view.copy_on_select = copy_on_select;
            view.flash_copies = flash_copies;
            view.force_palette = force_palette;
            view.min_contrast = min_contrast;
            view.raised_contrast = raised_contrast;
            view.paste_confirm = paste_confirm;
            view.set_scrolling(wheel_speed, smooth_scroll, overscroll);
            view.padding = padding;
            view.padding_y = padding_y;
            view.anchor = anchor;
            view.lenses = lenses;
            view.resize_look = resize_look;
            view.scrollbar = scrollbar;
            view.app_links = app_links;
            view.web_links = web_links;
            view.alt_click_moves_cursor = alt_click_moves_cursor;
            view.remote_echo = remote_echo;
            view.cursor.keys = cursor_keys;
            view.ground.keys = ground_keys;
            view.selection_look = selection_keys;
            view.suggest = suggest;
            view.tab_menu = tab_menu;
            view.far = far;
            view.history = Some(history);
        });
        terminal.update(cx, |terminal, cx| {
            terminal.command_blocks = command_blocks;
            terminal.transient_prompts = transient_prompts;
            terminal.notify_commands = notify_commands;
            terminal.told_after = told_after;
            terminal.tab_title = tab_title;
            terminal.set_smooth_resize(smooth_resize);
            terminal.set_programs_there(programs_there.as_ref(), cx);
        });
        let subscriptions = vec![
            cx.subscribe_in(&terminal, window, move |this, _, event: &TerminalEvent, window, cx| {
                // A row of the update notice that follows this pane's tab hears what the pane says (`agent_update.rs`).
                this.agent_update_heard(id, event, cx);
                // What the Thread says of its agent's sign-in (the card, the sign-in at the agent's own screen, the agent speaking) is kept by the window (`sign_in_memory.rs`).
                if matches!(event, TerminalEvent::Chat | TerminalEvent::Status { .. } | TerminalEvent::Asked) {
                    this.look_for_sign_in(id, cx);
                }
                // The tab that holds the person's editor for a draft hears its program end here, and does what that ends (`draft_edit.rs`).
                if this.draft_edit_heard(id, event, window, cx) {
                    return;
                }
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
                    TerminalEvent::Exited(code) => {
                        this.pane_exited(id, *code, window, cx);
                        this.touch(cx);
                    }
                    TerminalEvent::Status { was } => {
                        this.status_changed(id, *was, window, cx);
                        this.assistant_thread_told(id, cx);
                        this.delegate_thread_told(id, window, cx);
                        // An agent that says how it is has been writing to the project: the panels look again.
                        this.nudge_card(id, cx);
                        this.touch(cx);
                    }
                    // Something to show, and the rail and the header are
                    // told that it changed.
                    TerminalEvent::Subagents => cx.notify(),
                    TerminalEvent::TurnEnded => this.assistant_reply(id, cx),
                    TerminalEvent::Chat => {
                        this.assistant_thread_told(id, cx);
                        this.chat_told(id, window, cx);
                        this.delegate_thread_told(id, window, cx);
                        // A turn that ended and changed files is the one the first group of the changes is of.
                        this.turn_noted(id, cx);
                        this.nudge_card(id, cx);
                        this.touch(cx);
                    }
                    TerminalEvent::CommandDone { failed, text } => {
                        let kind = if *failed { Kind::Failed } else { Kind::Finished };
                        // A job that ended where nobody was looking is kept in the list of the notices, so that it is not lost with the banner.
                        this.job_noted(id, text, window, cx);
                        this.attend(id, kind, None, Some(text.clone()), window, cx)
                    }
                    TerminalEvent::Asked => {
                        this.report_attention(cx);
                        cx.notify();
                    }
                    // The pane shows the document the window draws, or its screen again.
                    TerminalEvent::Surface => cx.notify(),
                    // How far the program says it has got is another: the bar of the head and the rows that say it are drawn again.
                    TerminalEvent::Progress => cx.notify(),
                    // The shell watches this window: it asks for Secure Keyboard Entry again when the pane in front is the one.
                    TerminalEvent::Password => cx.notify(),
                    // A command that ended is heard above by the row that follows this tab, and by the shell, which tells the Agents page of Settings to look again at what is
                    // installed (a line that was run in this pane may have put an agent on the computer). The tab that sets a Computer up says once that its command is over, and the
                    // Computer is asked again (`set_up_follow.rs`).
                    TerminalEvent::CommandEnded => {
                        cx.emit(WorkspaceEvent::CommandEnded);
                        this.set_up_ended(id, cx);
                        // A person may have updated an agent in this pane: the versions are read again, so that the mark of an update that was made here goes without the window leaving the front.
                        this.update_reread(cx);
                    }
                    // What the agent said of its tool servers is a notice of the window and no row of the Thread (`notices_list.rs`).
                    TerminalEvent::Aside(aside) => this.aside_told(id, aside.clone(), cx),
                }
            }),
            // A first answer can reach the Thread with no Chat, Status or Asked event for the window.
            cx.observe(&terminal, move |this, _, cx| this.hear_after_sign_in(id, cx)),
            cx.subscribe_in(&view, window, move |this, _, event: &TerminalViewEvent, window, cx| {
                match event {
                    TerminalViewEvent::Focused => this.note_focus(id, cx),
                    TerminalViewEvent::Typed => {
                        crate::diary::edit_reached();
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
                    TerminalViewEvent::NotTyped => this.say(id, tr!(crate::view::NOT_TYPED).to_string(), true, cx),
                    TerminalViewEvent::Said(words) => this.say(id, words.clone(), false, cx),
                    TerminalViewEvent::AskAgent(text) => {
                        this.ask_agent_with(id, text.clone(), window, cx);
                    }
                    TerminalViewEvent::OpenFile { path, line } => this.preview_open_at_line(path, *line, window, cx),
                    // What the pane's card wears round a program's screen is another: the card is drawn again.
                    TerminalViewEvent::Ground => cx.notify(),
                    // A paste with a picture and no words: the window knows what runs here (b858).
                    TerminalViewEvent::PictureOnly => this.paste_picture_into_agent(id, cx),
                    // `Always open this kind` on a pane's card: the layout file keeps the list (`links::apps`).
                    TerminalViewEvent::LinkTrusted => this.touch(cx),
                    // A web link that the setting sends to Cursio's own Browser: a tab of it opens at the address (the tab the window has, when it has one).
                    TerminalViewEvent::OpenWebLink(url) => {
                        this.browser_open_url(url, window, cx);
                        this.touch(cx);
                    }
                    // Escape over a pane that stands back in time (`replay`): it is at Now again.
                    TerminalViewEvent::ReplayNow => this.replay_now(id, cx),
                }
            }),
        ];
        self.panes.insert(
            id,
            Pane {
                view,
                chat: None,
                resume_draft: None,
                chat_shown: true,
                terminal,
                tsp,
                started: Instant::now(),
                attention: false,
                in_front_since: None,
                flash: None,
                note: None,
                sense: Sense::default(),
                sense_read: None,
                hidden_since: None,
                seen: None,
                seen_read: None,
                seen_asks: None,
                mark: Mark::default(),
                project: None,
                _subscriptions: subscriptions,
                switching: None,
                given_up: None,
                own_name: None,
                given_name: None,
                omp_sheet: None,
                page: false,
                cold_page: false,
                bot_split: None,
                picture_told: false,
                browser: None,
                offer_closed: None,
                screen_words: None,
                attaching: None,
            },
        );
        id
    }

    /// The project a folder is in: its repository, or the nearest of the folders that were opened or started in (`projects::find_among`). It is asked for a look on the thread that draws the window or answers a key or a
    /// click (a new tab, the agent that a new Thread takes), so the disk is asked on a thread of its own and waited for a blink, and none of the remembered folders is asked again (`projects::find_among_in_time`). None where
    /// the disk did not answer: the window's own look at its panes finds the project when it does (`follow_projects`).
    pub(super) fn find_project(&self, dir: &Path, home: Option<&Path>) -> Option<Found> {
        projects::find_among_in_time(dir, self.projects.recents.list(), home)
    }

    pub(super) fn open_tab(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_tab_with_program(cwd, input, None, window, cx);
    }

    /// `open_tab`, with the program that its pane runs in place of the login shell (`terminal_command`).
    pub(super) fn open_tab_with_program(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        program: Option<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A tab stands with the tabs of its project, when it has one.
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => self.find_project(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::place_new(&pinned, &others, project.as_ref().map(|found| found.root.as_path()))
        };
        let pane = self.spawn_pane_with_program(cwd, input, program, window, cx);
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
        self.close_peek(window, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// Ends a pane's program and forgets the pane.
    pub(super) fn drop_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        self.drop_pane_as(id, Letting::End, cx);
    }

    /// Forgets a pane, and its program goes the way `letting` says: ended, or kept alive by the server for a tab that was closed (`closed_kept.rs`).
    pub(super) fn drop_pane_as(&mut self, id: PaneId, letting: Letting, cx: &mut Context<Self>) {
        forget_pane_hud(&self.hud_key(id));
        self.isolation_forget(id, cx);
        // A row of the update notice that follows this pane's tab says that the tab was closed (`agent_update.rs`).
        self.agent_update_pane_gone(id, cx);
        // The tab that sets a Computer up was closed before its command ended: that end is no more waited for (`set_up_follow.rs`).
        self.set_up_pane_gone(id);
        // How long the Thread had been quiet is kept for the look that lets idle Threads sleep (`asleep_watch.rs`): a pane that is gone is not looked at again.
        self.idle_pane_gone(id);
        self.draft_edit_pane_gone(id);
        // The press that closed the pane was on its head's buttons, and a head that is gone cannot say that the pointer left them (`heads_still.rs`).
        self.heads_still.forget(id);
        // What the Thread said of its tool servers is kept to put its next words with: a pane that is closed says no more.
        self.notices_list.told.remove(&id);
        // What the pane told goes with it: its notices leave the list, and what is on show for it in the system is taken back (`pane_gone.rs`).
        self.forget_what_pane_told(id, cx);
        // The place that the Tab key stops at in this pane's head is kept by the pane's name (`card_stop_handle`): a pane that is gone needs none, and the focus it was given goes with it.
        self.files.card.stops.borrow_mut().remove(&format!("pane-head-{id}"));
        // The folder made for a Thread that said nothing (`scratch_threads`) is asked before its pane goes, and taken away after: only where its program ends with the pane.
        let scratch = if letting == Letting::End { self.scratch_of_silent_pane(id, cx) } else { None };
        // The window remembers that the agent of this Thread asked to sign in, when it did and has said nothing since: the next new Thread need not meet the card again.
        self.look_for_sign_in(id, cx);
        self.assistants.notes.turns.remove(&id);
        if let Some(pane) = self.panes.remove(&id) {
            if let Some(chat) = &pane.chat {
                chat.read(cx).draft_save_now(cx);
                // The words stay for the Thread's session (a tab that is brought back goes back to it); the number of a pane that is gone is nobody's.
                chat.read(cx).draft_forget_pane_number(cx);
            }
            // The prompt bar of the pane writes its words at a pause in the typing, and the pause goes with the view that is dropped below: the words typed in the last moments are written
            // now, for the pane that is brought back or the next bar in the folder. A bar whose words are written already, or that is not open, writes nothing (`keep_drafts` asks the same
            // of a window that is closed).
            pane.view.update(cx, |view, cx| view.keep_prompt_words(cx));
            match letting {
                Letting::End => pane.terminal.read(cx).close(),
                // The server keeps the program; the pane's own closing word is not sent, and the window lets go of it (`Terminal` says `Detach` as it is dropped).
                Letting::Keep(secs) => {
                    self.session.keep(id, secs);
                }
                Letting::Kept => {}
            }
        }
        // A reply that is written or followed for several Threads is told that this one is gone (`reply_sheet.rs`).
        self.reply_refresh(cx);
        if let Some(folder) = scratch {
            self.tidy_scratch_after(folder, cx);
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
                tr!("This tab has no folder, so nothing was sent: Send file, in the computer’s row of Settings, asks for one.")
                    .to_string(),
            )),
        }
    }

    /// Types words that were dictated into the pane the keyboard is in: into the field of the Thread when the pane shows one (the terminal under a Thread is not what the
    /// person is looking at), and into its terminal otherwise. They are not run unless `send` says Return follows.
    pub fn dictate(&mut self, words: &str, send: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The Browser's pane has no screen to type on: the shell under it is nobody's (`browser_view::pane`).
        let Some(pane) = self.focused_pane().filter(|pane| pane.browser.is_none()) else {
            return;
        };
        // A Thread in front has a field of its own: the words are written there as they would be typed there, with a space after them for what is said next, and a send word sends
        // what is written, as Return does (b3844, b3888).
        if let Some(chat) = pane.shows_chat().then(|| pane.chat.clone()).flatten() {
            let typed = if words.is_empty() || send { words.to_string() } else { format!("{words} ") };
            chat.update(cx, |chat, cx| {
                chat.type_text(&typed, window, cx);
                if send {
                    chat.send_written_after(window, cx);
                }
            });
            return;
        }
        let terminal = pane.terminal.clone();
        Self::type_into_screen(&terminal, words, send, cx);
    }

    /// Types words that were dictated into a program's own screen, as a paste: a space after, so that the next words do not run into these, and Return after them where `send` says so. A send
    /// word said alone leaves no words, and Return is all that goes. Only for the screen that the talk began at (`dictation_target.rs`): this is the one place where dictation presses a key.
    pub(super) fn type_into_screen(terminal: &Entity<Terminal>, words: &str, send: bool, cx: &mut Context<Self>) {
        terminal.update(cx, |terminal, cx| {
            if send {
                if !words.is_empty() {
                    terminal.paste(words);
                }
                terminal.input(&b"\r"[..]);
            } else if !words.is_empty() {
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
        // The Browser's pane has no screen to paste into: the shell under it is nobody's (`browser_view::pane`).
        let Some(pane) = self.focused_pane().filter(|pane| pane.browser.is_none()) else {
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

    /// Whether the program in the pane the keyboard is in waits for a password (its echo is off): what Secure Keyboard Entry follows
    /// when the person left the automatic part on (`secure_input::wanted`).
    pub fn focused_pane_waits_for_a_password(&self, cx: &gpui_kit::App) -> bool {
        self.focused_pane().is_some_and(|pane| pane.terminal.read(cx).waits_for_password)
    }

    /// Moves the keyboard to the focused pane of the current tab.
    pub(super) fn focus_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The keyboard is never in a pane that is not drawn: a float that was put away and is asked for as it is (the rail, a bell, a card of
        // the Board name a pane by its number) comes back first (`float/minimize.rs`).
        self.show_the_focused_float();
        if self.keep_the_keyboard_in_the_fill(window, cx) {
            // The panes are under the panel that fills the window (`files_fill.rs`), where nobody would see the keyboard: it stays with the panel.
        } else if let Some(pane) = self.focused_pane() {
            let focus = pane.focus_handle(cx);
            window.focus(&focus, cx);
        } else if self.is_empty_window() {
            // The window with no tab has no pane to give the keyboard to; it keeps it itself (`rest_empty`), or its keys go dead when
            // the palette or a sheet that was over it goes.
            window.focus(&self.empty_focus, cx);
        }
        if let Some(tab) = self.tabs.get(self.active) {
            self.goto.visit(tab.id);
        }
        // The shells of the tab that is in front now are asked for, if they were held back until they are wanted (`lazy_shells`).
        self.start_shells_in_front(cx);
        // Back and Forward: this is every way to a tab and to a pane, so a place is noted here and nowhere else (`nav_history.rs`).
        self.note_place(false);
        // The pane that has the keyboard goes to the front of the ones that had it (`pane_trail.rs`).
        self.note_trail();
        // What is in front now has its history back at once. A change of focus is no look of the window's own second, so it is not one for the rows of the Threads out of sight.
        self.tune_history_with(false, cx);
    }

    /// Has the terminals of tabs that were in the background for a while let
    /// go of most of their history (a wide terminal's ten thousand lines are
    /// tens of megabytes, and the server holds them as well), and gives it
    /// back to the ones that are in front.
    pub(super) fn tune_history(&mut self, cx: &mut Context<Self>) {
        self.tune_history_with(true, cx);
    }

    /// `tune_history`, where `own_look` says whether this is the window's own look (`look_for_quiet`, once a second) or a change of focus that asks for the same. Both lighten the tabs that
    /// have been out of view and restore the ones in front; only the window's own look is one of the quiet looks that the rows of a Thread out of sight wait for (`chat::filed_rows::QUIET_LOOKS`), or the
    /// Threads that were left a few seconds ago would be filed by as many changes of focus as a person makes in a minute.
    fn tune_history_with(&mut self, own_look: bool, cx: &mut Context<Self>) {
        self.tune_history_looking(light_after(), own_look, cx);
        // The same look finds the panes that have gone since the last one, and owes the allocator's free pages back to the system for them (`memory_notice.rs`).
        let now = Instant::now();
        self.memory_tick(now);
        // And lets go of the person's pages in a Browser that has been out of sight for ten minutes (`native_pane/rest.rs`).
        self.native_rest_look(now, cx);
    }

    /// `tune_history` with the wait set: a tab that has been out of view for `after` is lightened. `Duration::ZERO` lightens every tab that is not in front now, as a system that is short of
    /// memory asks (`let_go_of_memory`).
    pub(super) fn tune_history_after(&mut self, after: Duration, cx: &mut Context<Self>) {
        self.tune_history_looking(after, true, cx);
    }

    fn tune_history_looking(&mut self, after: Duration, own_look: bool, cx: &mut Context<Self>) {
        let shown = self.tabs.get(self.active).map(|tab| self.float.panes(tab)).unwrap_or_default();
        let drawn = self.panes_in_sight();
        let now = Instant::now();
        let sight = self.sight;
        let mut let_go = false;
        let mut wrote_rows = false;
        for (id, pane) in self.panes.iter_mut() {
            // No file and no shared memory is read for a pane that is not in the tab in front: nobody would see the picture
            // (`ImageStore::set_seen`).
            if let Ok(mut images) = pane.terminal.read(cx).images.lock() {
                images.set_seen(shown.contains(id));
            }
            // A Thread in a tab behind the one in front keeps no beat of a second and paces no answer for a screen that nobody has; the one that comes to the front begins them again in
            // the change of focus that brought it there (`ChatView::set_in_front`, which does nothing where the Thread stands as it was told).
            if let Some(chat) = pane.chat.as_ref() {
                let in_front = shown.contains(id);
                chat.update(cx, |chat, cx| chat.set_in_front(in_front, cx));
            }
            // A shell in a tab behind the one in front, or that nobody can look at in its tab (a zoom leaves it out, it is a float that is put away, the Board lies over it), or in a window that cannot be seen, asks the window to
            // draw it again once a second for what it prints, and not for each look at it, since nobody sees its screen; the one that comes to the front asks at once for what it printed since
            // (`Terminal::set_in_front`). A shell in front of a window that can be seen but has not the keyboard takes in what it prints at thirty looks a second at most (`Terminal::set_aside`). A
            // pane that shows a Thread is left as it was: what its program prints is the conversation, which is told at once, and its Thread reads the pane for what it draws (`window_sight.rs`).
            sight.tell(&pane.terminal, drawn.contains(id), pane.chat.is_some(), cx);
            match history_step(shown.contains(id), &mut pane.hidden_since, now, after) {
                HistoryStep::Restore => pane.terminal.update(cx, |terminal, _| terminal.restore()),
                HistoryStep::Wait => pane.view.update(cx, |view, cx| view.end_composition(cx)),
                HistoryStep::Lighten => {
                    pane.view.update(cx, |view, cx| view.end_composition(cx));
                    let_go |= pane.terminal.update(cx, |terminal, _| terminal.lighten());
                }
            }
            // The rows of a Thread that nobody has read for a while go to a file (`chat::Rows`), one Thread's to each look so that a dozen that went quiet together are not written in one
            // frame; at once, and all, where the system is short of memory.
            if own_look && !shown.contains(id) {
                let eager = after.is_zero();
                let filed = pane.terminal.update(cx, |terminal, _| terminal.let_go_of_rows(eager, eager || !wrote_rows));
                wrote_rows |= filed;
                let_go |= filed;
            }
        }
        if let_go {
            crate::memory::give_back();
        }
    }

    /// Notices which pane the keyboard is really in: a click focuses a
    /// terminal on its own, and focus events are not delivered to a window
    /// that is not the active one. A field that a Thread draws besides its
    /// line to write in counts as the pane's own (`Pane::holds_keyboard`).
    pub(super) fn sync_focus(&mut self, window: &Window, cx: &gpui_kit::App) -> bool {
        // Whatever rang is in front of the user now counts as seen once it has been there for a second, but for a pane that was marked as unread while it was in front: it is left alone
        // until it has been left (`settle_seen`, `unread_marks.rs`).
        self.settle_seen(window, cx);
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        // A float that is put away is not drawn: the keyboard is not noticed in it. Two panes of the Browser share its one seat (`BrowserSeat`), so the pane that had the
        // keyboard is asked first: it keeps it while the seat is held, and the pane that is chosen for the page is not taken for the first one that has the seat.
        let mut asked: Vec<PaneId> = self.float.panes(tab).into_iter().filter(|id| !self.float.is_minimized(tab.id, *id)).collect();
        asked.sort_by_key(|id| *id != tab.focused);
        let focused = asked.into_iter().find(|id| {
            self.panes
                .get(id)
                .is_some_and(|pane| pane.holds_keyboard(window, cx))
        });
        let moved = match focused {
            Some(id) if self.tabs[self.active].focused != id => {
                self.tabs[self.active].focused = id;
                true
            }
            _ => false,
        };
        // The marks of the panes that do not ring any more go: the file keeps what rings (`unread_marks.rs`).
        self.follow_unread();
        moved
    }

    pub(super) fn note_focus(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| self.float.holds(tab, id))
            // A float that is put away is no pane to keep the keyboard in (a press on its chip's menu notes nothing).
            && !self.float.is_minimized(tab.id, id)
            && tab.focused != id {
                tab.focused = id;
                self.touch(cx);
                cx.notify();
            }
    }

    pub fn focus_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.recover_assistant_draft(id, window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active)
            && self.float.holds(tab, id) {
                tab.focused = id;
                // A pane that is asked for (from the rail, a disc, a bell) is shown: the zoom on another one is let go of. A float is
                // over the zoomed pane already, so asking for it lets nothing go.
                if tab.zoomed.is_some_and(|zoomed| zoomed != id) && self.float.get(tab.id, id).is_none() {
                    tab.zoomed = None;
                }
            }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// A press that reached the body of a pane and that nothing inside it took: the room round a screen or a Thread (a body keeps its padding
    /// at its sides, a Terminal's `terminal.padding_x`) belongs to no view, so the press there made nobody the pane with the keyboard, and the words typed next
    /// went to the pane beside. A press that a view took (its screen, its field, a button that says `prevent_default`) is its own and is left alone.
    pub(super) fn press_on_body(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if window.default_prevented() {
            return;
        }
        let in_front = self.tabs.get(self.active).is_some_and(|tab| tab.focused == id);
        if in_front && self.panes.get(&id).is_some_and(|pane| pane.focus_handle(cx).is_focused(window)) {
            return;
        }
        self.focus_pane(id, window, cx);
    }

    // ---- what runs in a pane (the services and the programs), and the selection HUD -

    /// What runs in a Terminal pane (a dev server, a build: the rows of `proc_rows`, which Cursio's own helpers are not among), when the pane is
    /// on this computer and wide enough to say it. The head of the pane has it as a word (`2 running`) and its menu as a line. The pane's own
    /// agent is not counted: it is what the pane is, nobody can act on it from the head, and its row stays the card's (`is_the_pane_itself`).
    /// A Thread has NONE (`build157`, item 4 of the pack of the study `research34`): what its agent left running is the tray's list over its field,
    /// which tells it as the agent does and has the Stop of each (`chat_ui::tray`), and a second word in the head said it twice in two sets of words.
    /// The line of its menu, its card and the card of its tab read that same list (`thread_running`, b2647), and a press on a row of the card of the tab
    /// opens the head's card.
    pub(super) fn pane_running(&self, id: PaneId, pane_width: f32, dead: bool, cx: &gpui_kit::App) -> Option<Running> {
        if dead || pane_width < 240.0 || self.machine.is_some() {
            return None;
        }
        let pane = self.panes.get(&id).filter(|pane| !pane.shows_chat())?;
        // What is in front when the pane's tile says it is an agent's: where the agent runs behind another program, that program is the agent's row.
        let agent_in_front = Some(pane).filter(|pane| self.pane_runs_agent(pane, cx)).and_then(|pane| pane.terminal.read(cx).process.clone());
        let rows: Vec<proc_rows::ProcRow> =
            self.settled_rows(id, false, cx).into_iter().filter(|row| row.runs() && !row.is_the_pane_itself(agent_in_front.as_deref())).collect();
        if rows.is_empty() {
            return None;
        }
        // Heavy is what the word counts being heavy: the processes of these rows and not the agent's own, to which a gigabyte is a usual size
        // (his picture 19 had OpenCode alone in amber).
        let counted: Vec<u32> = rows.iter().flat_map(|row| row.members.iter().copied()).collect();
        Some(Running {
            count: rows.len(),
            memory: rows.iter().map(|row| row.memory).sum(),
            heavy: show_proc_chip(&pane_proc_sample(&self.hud_key(id), &counted)),
        })
    }

    /// How many things a Thread says it runs, for the line `Processes · N` of its pane's menu: the number on the chip `Running N` over its field (`ChatView::running_count`,
    /// the commands that its agent left going and the tasks that it runs apart from its turns), so that the chip, the line and the rows of the card of its tab count alike
    /// (b2647). None for a Terminal (`pane_running` is theirs), for a pane that is gone and where nothing runs. The head of a Thread has no word for them (`build157`), and in
    /// a window of 384 points the card of the tab is a strip that is one button: so the menu of the head has the line, and the line opens the same list
    /// (`HeaderMenuDo::Processes`, `show_thread_running`). What the agent keeps for itself (its tool servers, a kernel for its code tool) and what a command of it started
    /// and waited for are not things that it left, so they are none of this count, and a Thread that runs only its agent has nothing to list. A Thread on another
    /// computer has the line as well: the list is what its engine told, and nothing is read from this Mac.
    pub(super) fn thread_running(&self, id: PaneId, dead: bool, cx: &gpui_kit::App) -> Option<usize> {
        if dead {
            return None;
        }
        let pane = self.panes.get(&id).filter(|pane| pane.shows_chat())?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return None;
        }
        let count = pane.chat.as_ref()?.read(cx).running_count(cx);
        (count > 0).then_some(count)
    }

    /// Whether the project of a pane has services to start from it (`Services` in the pane's menu): a shell or a screen on this
    /// computer, as a chat has no prompt to type them at.
    pub(super) fn pane_has_services(&self, id: PaneId, shows_chat: bool, dead: bool, cx: &gpui_kit::App) -> bool {
        if dead || shows_chat || self.machine.is_some() {
            return false;
        }
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        let cwd = pane.terminal.read(cx).cwd.clone();
        let project_root = pane.project.as_ref().map(|project| project.root.clone());
        // A project that has only the commands the person keeps for it has a list as well.
        !cached_pane_services(&self.hud_key(id), cwd.as_deref(), project_root.as_deref(), &self.config.services.list, false).is_empty()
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
        // The lock is known to a script only while it is drawn. Only the pane that has the keyboard says it is gone: the others are no news
        // (a name is one for the window, not for a pane).
        let lock = if dead { None } else { self.secure_lock(rect, focused, shows_chat) };
        if lock.is_none() && focused {
            probe::forget_exact(SECURE_LOCK);
        }
        // The views of the panes are drawn after this: a failed block says "Ask agent" at rest only when there is an agent.
        crate::view::set_agent_around(self.agent_around(cx));
        // A list that is not open is not where it was (see `render_pane_header_hud`): the names of its controls go with it.
        // The one open card is of ONE pane of one computer: a pane of another computer that has the same number is not it (`hud_key`).
        let key = self.hud_key(id);
        let popover = pane_hud_popover().filter(|_| !dead);
        let services_open = popover == Some(PaneHudPopover::Services(key.clone())) && !shows_chat;
        let roster_open = popover == Some(PaneHudPopover::Roster(key.clone())) && !shows_chat;
        let procs_open = popover == Some(PaneHudPopover::Processes(key));
        if !services_open {
            probe::forget_exact(&format!("pane-services-popover-{id}"));
            probe::forget_exact(&format!("pane-services-head-{id}"));
            probe::forget_exact(&format!("pane-services-close-{id}"));
            probe::forget_named(&format!("pane-service-run-{id}-"));
            probe::forget_named(&format!("pane-service-tab-{id}-"));
        }
        if !roster_open {
            super::roster_card::forget_names(id);
        }
        if !procs_open {
            probe::forget_exact(&format!("pane-proc-popover-{id}"));
            probe::forget_exact(&format!("pane-proc-head-{id}"));
            probe::forget_exact(&format!("pane-proc-close-{id}"));
            probe::forget_named(&format!("pane-proc-stop-{id}-"));
            proc_card::forget_names(id);
        }
        if dead {
            return overlays;
        }
        let Some(pane) = self.panes.get(&id) else {
            return overlays;
        };

        // The card of a head's list hangs at the body's top right, under the band that the head covers there and under the bar of the pane's own find where one is up (`hud_spot`).
        if services_open {
            if let Some(pop) = self.render_services_popover(id, pane, cx) {
                overlays.push(hung_under(self.hud_spot(id, rect, SERVICES_CARD_WIDTH, cx), rect.w, pop));
            }
        } else if roster_open {
            let width = super::roster_card::ROSTER_CARD_WIDTH.min(rect.w - 2.0 * design::MD).max(240.0);
            match self.render_roster_popover(id, width, cx) {
                Some(pop) => overlays.push(hung_under(self.hud_spot(id, rect, width, cx), rect.w, pop)),
                // The last helper is gone (closed, or ended with its Manager): a card with no rows has nothing to say.
                None => set_pane_hud_popover(None),
            }
        } else if procs_open {
            let width = proc_card::CARD_WIDTH.min(rect.w - 2.0 * design::MD).max(240.0);
            match self.render_processes_popover(id, width, cx) {
                Some(pop) => overlays.push(hung_under(self.hud_spot(id, rect, width, cx), rect.w, pop)),
                // Nothing runs in the pane any more: a card with no rows has nothing to say. It is put away, and not left open for the next
                // program that runs (as `drop_cached_procs` does for a program that was stopped from it).
                None => {
                    proc_card::clear_asking();
                    set_pane_hud_popover(None);
                }
            }
        }

        // Only how many rows are selected is asked for, with every frame: the text of a selection is built when a button is clicked.
        if !shows_chat
            && let Some(rows) = pane.terminal.read(cx).selection_rows()
            && self.should_show_selection_pill_on_pane(id, focused, cx)
        {
            overlays.push(self.render_selection_action_pill(id, rect, rows, cx));
        }

        overlays.extend(lock);
        overlays
    }

    /// Where the card of a head's list stands in the body of the pane `id`, drawn at `rect` (`layers::hang_under`): at the body's top right, under the band that the head covers there
    /// (`top_room::head_band`: a head that lies over the first rows of its card) and under the bar of the pane's own find where one is up (`hud_holder`), and as tall as what is left of the body,
    /// so that its rows scroll and none falls out of the pane.
    fn hud_spot(&self, id: PaneId, rect: Rect, width: f32, cx: &Context<Self>) -> Rect {
        let head = self.head_in_card(id, rect);
        let released = self.top_room_of(id).released;
        let body_h = if released { rect.h } else { rect.h - head };
        let find_open = self.panes.get(&id).is_some_and(|pane| pane.view.read(cx).find.is_some());
        let holder = hud_holder(rect.w, top_room::head_band(released, head), find_open);
        let room = Rect::new(design::MD, 0.0, (rect.w - 2.0 * design::MD).max(0.0), (body_h - design::XS).max(0.0));
        crate::layers::hang_under(holder, room, width, design::XS)
    }

    /// The shell says whether Secure Keyboard Entry is on now (it is the one that holds the ask of the system). The window is drawn again
    /// only when the word is another than it was.
    pub fn set_secure_input(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.secure_on != on {
            self.secure_on = on;
            cx.notify();
        }
    }

    /// The lock that says Secure Keyboard Entry is on (`pane-secure-lock`), in the pane that has the keyboard. It stands at the pane's right edge, 8 points
    /// under the head, as tall as its glyph and no wider than the room that the pane leaves at that edge (`TerminalConfig::room_x`, which the file can make
    /// less than the glyph is wide), so that it never lies over a letter of the first row: the glyph is drawn in the middle of that room, and its ink is
    /// narrower than the room is at the usual width. A Thread has none (its field is not a terminal's), a pane under 200 points has none (no room), and the
    /// file can leave it out (`secure_input_indication = false`) with secure input as it was.
    fn secure_lock(&self, rect: Rect, focused: bool, shows_chat: bool) -> Option<gpui_kit::AnyElement> {
        if !(self.secure_on && self.config.secure_input_indication && focused) || shows_chat || rect.w < SECURE_LOCK_LEAST {
            return None;
        }
        let theme = self.theme;
        Some(
            probe::named(
                div()
                    .id(SECURE_LOCK)
                    .absolute()
                    .top(px(SECURE_LOCK_TOP))
                    .right_0()
                    .w(px(self.config.terminal.room_x().min(controls::ICON_SMALL)))
                    .h(px(controls::ICON_SMALL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .tooltip(widgets::tip(tr!("Secure Keyboard Entry is on"), None, None, theme))
                    .child(glyph(assets::FILE_LOCK, controls::ICON_SMALL, theme.text_dim)),
                || SECURE_LOCK.to_string(),
            )
            .into_any_element(),
        )
    }

    /// Whether there is an agent in this window that the error of a failed command could be taken to: a pane that is one's (it
    /// said how it is, tells a conversation, or runs a program that is known as one). A failed block has its "Ask agent" at
    /// rest only then; without one it is in the block's list, the same, for when one is started.
    pub(super) fn agent_around(&self, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && (pane.shows_chat()
                    || terminal.chat().is_some()
                    || terminal.status.is_some()
                    || terminal.is_tsp_active()
                    || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
        })
    }

    /// Whether the screen of this pane is an agent's: one that has said how it is (a hook), or whose program is a known agent's (`is_agent`). A shell
    /// is not, and neither is a pane whose program ended or whose computer was lost. ⌘V with a picture only is typed as Ctrl+V where this is true
    /// (`paste_picture_into_agent`); in a shell that key means `quote the next key`. The loop of a pull request asks the stricter
    /// `loop_terminal_agent_in` of a Task's Terminal pane (it is the question the server asks, and a shell in front is never an agent).
    pub(super) fn pane_runs_agent(&self, pane: &Pane, cx: &gpui_kit::App) -> bool {
        let terminal = pane.terminal.read(cx);
        terminal.exited.is_none()
            && !terminal.lost
            && (terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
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
        self.float.panes(tab).into_iter().find(has_selection) == Some(id)
    }

    /// What a project runs, as a list (`pane-services-popover-{id}`): a floating card of rows of one menu pitch (32 points). A click on a row runs it
    /// in this pane (with the Command or Option key, in a tab of its own); the ghost button at the row's end, which is there while
    /// the row is pointed at, runs it in a tab of its own.
    fn render_services_popover(
        &self,
        id: PaneId,
        pane: &Pane,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let cwd = pane.terminal.read(cx).cwd.clone();
        let project_root = pane.project.as_ref().map(|p| p.root.clone());
        let services = cached_pane_services(&self.hud_key(id), cwd.as_deref(), project_root.as_deref(), &self.config.services.list, false);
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
                let key = id * 1000 + ix as u32;
                let group = SharedString::from(format!("pane-service-{key}"));
                let tab_slug = slug.clone();
                let row = probe::named(
                    div()
                        .id(("pane-service-row", key))
                        .group(group.clone())
                        .relative()
                        .w_full()
                        .h(px(controls::MENU_PITCH))
                        .px(px(design::SM))
                        .shaped(Form::Chip)
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .cursor_pointer()
                        .lit_shaped(&theme, Lit::Menu)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                let in_bg_tab = crate::keymap::windows::secondary(&event.modifiers) || event.modifiers.alt;
                                this.launch_pane_service(id, &run_service, in_bg_tab, window, cx);
                            }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(12.5))
                                .text_color(theme.text)
                                .child(SharedString::from(svc.name.clone())),
                        )
                        // The command, when it says more than the name does (`cargo test` says it all).
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(theme.text_faint)
                                .children((svc.command != svc.name).then(|| SharedString::from(svc.command.clone()))),
                        )
                        .child(probe::named(
                            controls::icon_button(("pane-service-tab-btn", key), assets::PLUS, theme)
                                .on(Tone::Floating)
                                .lifted()
                                .tip(tr!("Run in a new tab"), None)
                                .invisible()
                                .group_hover(group, |style| style.visible())
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.launch_pane_service(id, &tab_service, true, window, cx);
                                    }),
                                ),
                            move || format!("pane-service-tab-{id}-{tab_slug}"),
                        )),
                    move || format!("pane-service-run-{id}-{slug}"),
                );
                row.into_any_element()
            })
            .collect();

        let card = hud_card("pane-services-popover", id, SERVICES_CARD_WIDTH, CardHead { title: tr!("Services").into(), line: None, end: None }, rows, &theme, cx);
        Some(probe::named(card, move || format!("pane-services-popover-{id}")).into_any_element())
    }

    /// What runs in a Terminal pane, as a list (`pane-proc-popover-{id}`): a floating card with a row for each program (`proc_rows`), the memory it
    /// holds and a Stop that is a word on the row (`proc_card`). A Thread has no such card: what its agent left running is the list behind the chip at
    /// the foot of its field, and the line of its menu and the rows of its tab's card open that one (`show_thread_running`).
    fn render_processes_popover(&self, id: PaneId, width: f32, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.thread_programs(id, cx).is_some() {
            return None;
        }
        let rows = self.settled_rows(id, false, cx);
        if rows.is_empty() {
            return None;
        }
        self.wake_rows(id, cx);
        let list = self.proc_card_rows(id, rows, cx);
        let theme = self.theme;
        let head = CardHead { title: tr!(crate::words_running::PROCESSES.in_this_pane).into(), line: None, end: None };
        let card = hud_card("pane-proc-popover", id, width, head, list, &theme, cx);
        Some(probe::named(card, move || format!("pane-proc-popover-{id}")).into_any_element())
    }

    /// What can be done with what is selected (`pane-selection-actions`): two ghost buttons on a floating capsule, Ask agent (the one
    /// that puts the selection on the agent's line, in the accent) and Copy.
    fn render_selection_action_pill(
        &self,
        id: PaneId,
        rect: Rect,
        rows: usize,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let find_open = self.panes.get(&id).is_some_and(|pane| pane.view.read(cx).find.is_some());
        // Under the band that a head lying over the body's first rows covers, as the bar of the find is (`FindBar::set_clear`).
        let band = top_room::head_band(self.top_room_of(id).released, self.head_in_card(id, rect));
        let top_y = band + selection_pill_top(rows, rect.h - self.head_in_card(id, rect) - band, find_open);
        let action_btn = |btn_id: (&'static str, PaneId), label: &'static str, probe_name: &'static str, accent: bool| {
            probe::named(
                div()
                    .id(btn_id)
                    .relative()
                    .h(px(controls::ICON_BUTTON))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Row)
                    .text_size(px(12.5))
                    .font_weight(crate::theme::medium())
                    // accent: press — the label of the button that is the way on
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
                .p(px(design::XS))
                .shaped(Form::Control)
                .tone(&theme, Tone::Floating)
                .flex()
                .items_center()
                .gap(px(2.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    action_btn(("pane-sel-send", id), tr!("Ask agent"), "pane-sel-send", true).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.ask_agent_in(id, window, cx);
                        }),
                    ),
                )
                .child(
                    action_btn(("pane-sel-copy", id), tr!("Copy"), "pane-sel-copy", false).on_mouse_down(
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
        let key = self.hud_key(id);
        let next = if pane_hud_popover() == Some(PaneHudPopover::Services(key.clone())) {
            None
        } else {
            if let Some(pane) = self.panes.get(&id) {
                let cwd = pane.terminal.read(cx).cwd.clone();
                let root = pane.project.as_ref().map(|p| p.root.clone());
                let _ = cached_pane_services(&key, cwd.as_deref(), root.as_deref(), &self.config.services.list, true);
            }
            Some(PaneHudPopover::Services(key))
        };
        set_pane_hud_popover(next);
        cx.notify();
    }

    /// Opens the list of what the agent of the Thread in this pane left running, over the Thread's field (`ChatView::show_running`), where the pane shows a Thread. Says
    /// whether the pane is one: a Thread has no card of programs under its header, so the line of its menu and the rows of its tab's card come here instead.
    fn show_thread_running(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else {
            return false;
        };
        chat.update(cx, |chat, cx| chat.show_running(cx));
        true
    }

    pub(super) fn toggle_pane_proc_popover(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.show_thread_running(id, cx) {
            return;
        }
        if pane_hud_popover() == Some(PaneHudPopover::Processes(self.hud_key(id))) {
            proc_card::clear_asking();
            set_pane_hud_popover(None);
            cx.notify();
        } else {
            self.open_pane_proc_popover(id, cx);
        }
    }

    /// A press beside the card of a pane's head, at `at`, puts it away (`close_pane_card`) and says where the press was: the click that it goes on to, if it hits the card's own
    /// chip, is that chip's second press and must not open the card again (`press_put_card_away`).
    pub(super) fn close_pane_card_pressed(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        let key = self.hud_key(id);
        if pane_hud_popover().is_some_and(|open| open.key() == &key) {
            PANE_HUD.with(|hud| hud.borrow_mut().put_away_by = Some((key, at, Instant::now())));
        }
        self.close_pane_card(id, cx);
    }

    /// Puts away the card of a pane's head, whichever of the two is open (its close control, a press beside it, Esc): the question that
    /// an agent's row asked goes with it. Nothing else is touched. The card never held the keyboard, so there is none to give back, and a
    /// press beside the card goes on to what it hit: that is how a click on the terminal still puts the cursor there.
    pub(super) fn close_pane_card(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let key = self.hud_key(id);
        if matches!(
            pane_hud_popover(),
            Some(PaneHudPopover::Services(open) | PaneHudPopover::Processes(open) | PaneHudPopover::Roster(open)) if open == key
        ) {
            proc_card::clear_asking();
            set_pane_hud_popover(None);
            cx.notify();
        }
    }

    /// What Esc does first: it puts away the card that is open on the pane the keyboard is in, so that the program in the pane is not
    /// given the key that was meant for the card. True when there was such a card on the screen, which is when the key is used up. A
    /// card that is not drawn (the pane has ended, or is a Thread and the card is its services) is not one that Esc has to answer to.
    pub(super) fn escape_card(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        // A card that is open on a pane of another computer is not this window's to answer for.
        let Some(open) = pane_hud_popover().filter(|open| open.key().0 == self.machine) else {
            return false;
        };
        let id = open.key().1;
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        let drawn = terminal.exited.is_none()
            && !terminal.lost
            && (!matches!(open, PaneHudPopover::Services(_) | PaneHudPopover::Roster(_)) || !pane.shows_chat());
        if !drawn || !pane.focus_handle(cx).contains_focused(window, cx) {
            return false;
        }
        self.close_pane_card(id, cx);
        true
    }

    /// Opens the card of a Terminal pane's programs, looking at what runs afresh; it stays open when it was. The word in the head, the line of the
    /// menu and a press on a row of the tab's card all come here; in a Thread they open the list at the foot of its field instead.
    pub(super) fn open_pane_proc_popover(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.show_thread_running(id, cx) {
            return;
        }
        proc_card::clear_asking();
        let key = self.hud_key(id);
        if pane_hud_popover() != Some(PaneHudPopover::Processes(key.clone())) {
            let _ = self.cached_pane_procs(id, true);
            set_pane_hud_popover(Some(PaneHudPopover::Processes(key)));
        }
        cx.notify();
    }

    /// What the rows of a pane need to know of it besides its processes (`proc_rows::rows_of`).
    pub(super) fn proc_facts(&self, id: PaneId, cx: &gpui_kit::App) -> proc_rows::PaneFacts {
        let cwd = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone()).map(|cwd| cwd.display().to_string());
        let thread = self.panes.get(&id).is_some_and(Pane::shows_chat);
        // The agent of a Thread, where a card knows the name that it said (`who`): its engine's processes are the agent, not programs that it started.
        let agent = self
            .panes
            .get(&id)
            .filter(|pane| pane.shows_chat())
            .and_then(|pane| pane.terminal.read(cx).chat().and_then(|log| crate::vendors::by_name(&log.who)));
        proc_rows::PaneFacts { cwd, home: crate::procinfo::home().map(|home| home.display().to_string()), thread, agent }
    }

    /// The rows of what runs in a pane, from the sample that the window keeps of it (`cached_pane_procs`).
    pub(super) fn pane_rows(&self, id: PaneId, force: bool, cx: &gpui_kit::App) -> Vec<proc_rows::ProcRow> {
        proc_rows::rows_of(&self.cached_pane_procs(id, force), &self.proc_facts(id, cx))
    }

    /// What the heads of the panes keep (`PANE_HUD`) is kept under the computer this window is of and the pane: the panes of two computers can
    /// have one number.
    pub(super) fn hud_key(&self, id: PaneId) -> rail::Key {
        (self.machine.clone(), id)
    }

    fn cached_pane_procs(&self, id: PaneId, force: bool) -> Vec<crate::project::ProcStat> {
        let key = self.hud_key(id);
        PANE_HUD.with(|hud| {
            let mut hud = hud.borrow_mut();
            let now = Instant::now();
            if let Some(cached) = hud.procs.get(&key)
                && (cached.pinned || !should_sample_procs(Some(cached.at), now, force))
            {
                return cached.list.clone();
            }
            #[cfg(feature = "offscreen")]
            if crate::widgets::deterministic_clock() && !force {
                return Vec::new();
            }
            let mut shell_pid = hud.shell_pids.get(&key).copied().unwrap_or(0);
            // A pane that this window made is not in the snapshot of the panes that were there when it connected: the
            // server says its pid when it seats the pane (`Server::tell_the_maker`; b950: it was said only after a change of the
            // pane's program or folder, so a shell at its prompt had none). Only for a pane on this computer is a pid a process here.
            if shell_pid == 0 && self.machine.is_none() {
                shell_pid = self.session.shell_pid(id).unwrap_or(0);
                if shell_pid > 0 {
                    hud.shell_pids.insert(key.clone(), shell_pid);
                }
            }
            if shell_pid == 0
                && self.machine.is_none()
                && should_sample_procs(hud.last_session_lookup, now, force)
            {
                hud.last_session_lookup = Some(now);
                for info in self.session.panes() {
                    hud.shell_pids.insert(self.hud_key(info.id), info.pid);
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
            let shares = shares_of(hud.procs.get(&key).map(|cached| (&cached.list[..], cached.at, &cached.shares)), &list, now);
            hud.procs.insert(
                key,
                CachedProcs {
                    at: now,
                    list: list.clone(),
                    shares,
                    pinned: false,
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
                Some(program) => tr_f!("{program} is open here: started {} in a new tab", service.name, program = program),
                None => tr_f!("Started {} in background tab", service.name),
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
        // A whole sentence for each: the verb is not a word that another language puts in front of a name as it stands.
        let said = if restart { tr_f!("Restarted {}", service.name) } else { tr_f!("Started {}", service.name) };
        self.say_for(id, said, false, SETTLED, cx);
    }

    fn open_background_service_tab(
        &mut self,
        cwd: Option<PathBuf>,
        service: &crate::project::ProjectService,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = format_service_launch_input(&service.command, false);
        self.open_input_tab(cwd, &service.name, input, window, cx);
    }

    /// A tab behind the one in front, called `name`, whose shell is typed `input` (a line that ends in Enter) in `cwd`, among the tabs of the folder's project. The pane that it made.
    pub(super) fn open_input_tab(
        &mut self,
        cwd: Option<PathBuf>,
        name: &str,
        input: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => self.find_project(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::place_new(&pinned, &others, project.as_ref().map(|found| found.root.as_path()))
        };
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
                name: tabs::clean_name(name),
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
        pane
    }
}

/// Minimum interval between automatic in-process child-process samples for a pane.
pub(crate) const PROC_SAMPLE_EVERY: Duration = Duration::from_secs(10);
/// Minimum interval between automatic project service discoveries for the same directory.
const SERVICES_CACHE_TTL: Duration = Duration::from_secs(10);

/// What runs in a pane, as the head and the menu of the pane say it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Running {
    /// How many rows the pane runs (`proc_rows`): an agent is one, a program is one, and Cursio's helpers are none.
    pub count: usize,
    /// What they hold in memory, in bytes.
    pub memory: u64,
    /// They keep a processor busy or hold a gigabyte (`show_proc_chip`): the word is in the colour of a warning.
    pub heavy: bool,
}

impl Running {
    /// The word of the head (`1 process`, `2 processes`): what runs in a pane is a process, and the table of the words says it
    /// (`words_running`, `build157`; an agent works, a process runs, and the head used to say `running` of the one and the other).
    pub(super) fn words(&self) -> String {
        crate::words_running::PROCESSES.count(self.count)
    }
}

/// The card that is open on a pane's head: of ONE pane of one computer (`rail::Key`: the computer, `None` for this Mac, and the pane). Two computers
/// count their panes each from its own start, so a number alone would open the card of this Mac's pane 7 on a computer's pane 7 as well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PaneHudPopover {
    Services(rail::Key),
    Processes(rail::Key),
    /// The helpers of a Terminal Manager (`roster_card.rs`).
    Roster(rail::Key),
}

impl PaneHudPopover {
    /// The pane that the card is open on, with its computer.
    pub(crate) fn key(&self) -> &rail::Key {
        match self {
            PaneHudPopover::Services(key) | PaneHudPopover::Processes(key) | PaneHudPopover::Roster(key) => key,
        }
    }
}

struct CachedServices {
    dir: PathBuf,
    project_root: Option<PathBuf>,
    /// The commands the person keeps (`[[service]]`) that the list was made with: a config that says other ones makes it again, with no timer.
    own: Vec<crate::config::ServiceConfig>,
    at: Instant,
    list: Vec<crate::project::ProjectService>,
}

struct CachedProcs {
    at: Instant,
    list: Vec<crate::project::ProcStat>,
    /// What each process of the list used of a core (`shares_of`), so that the rows the head counts can be told apart from the rest.
    shares: Shares,
    /// The list was GIVEN (a test's, or the step `procs` of a scripted run: `pin_pane_procs`): it is read as it is, whatever the clock and
    /// whatever the force, and the machine is never looked at for this pane.
    pinned: bool,
}

/// What the window keeps for the heads of its panes is kept BY `rail::Key` (the computer and the pane): one thread holds every computer's window
/// (`Shell`), this is one `thread_local!` for all of them, and a number alone would give a computer's pane what this Mac's pane of that number has.
#[derive(Default)]
struct PaneHudState {
    services: HashMap<rail::Key, CachedServices>,
    procs: HashMap<rail::Key, CachedProcs>,
    shell_pids: HashMap<rail::Key, u32>,
    last_session_lookup: Option<Instant>,
    open_popover: Option<PaneHudPopover>,
    /// The card that a press beside it put away, where the press was and when: the same press goes on to what it hit, and when that is the card's own chip it must not open it again.
    put_away_by: Option<(rail::Key, gpui_kit::Point<gpui_kit::Pixels>, Instant)>,
}

thread_local! {
    static PANE_HUD: std::cell::RefCell<PaneHudState> = std::cell::RefCell::new(PaneHudState::default());
}

fn note_pane_shell_pid(key: rail::Key, pid: u32) {
    if pid > 0 {
        PANE_HUD.with(|hud| {
            hud.borrow_mut().shell_pids.insert(key, pid);
        });
    }
}

pub(super) fn forget_pane_hud(key: &rail::Key) {
    let id = key.1;
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        hud.services.remove(key);
        hud.procs.remove(key);
        hud.shell_pids.remove(key);
        // The card of programs keeps its own rows (`ROSTERS`, `ASKING` in `proc_card.rs`) under the same key (b1003), so this lets go of this pane's only.
        proc_card::forget(key);
        if matches!(
            &hud.open_popover,
            Some(PaneHudPopover::Services(open) | PaneHudPopover::Processes(open) | PaneHudPopover::Roster(open)) if open == key
        ) {
            hud.open_popover = None;
        }
    });
    super::roster_card::forget_names(id);
    probe::forget_exact(&format!("pane-roster-{id}"));
    probe::forget_named(&format!("pane-services-{id}"));
    probe::forget_named(&format!("pane-proc-{id}"));
    probe::forget_exact(&format!("pane-services-head-{id}"));
    probe::forget_exact(&format!("pane-services-close-{id}"));
    probe::forget_exact(&format!("pane-proc-head-{id}"));
    probe::forget_exact(&format!("pane-proc-close-{id}"));
}

/// The panes that the cards of the panes keep something for (`PANE_HUD`), by what they keep: the walk of the window's model looks that
/// none that it ever had is gone from the window and still here.
#[cfg(test)]
#[cfg(unix)]
pub(super) fn hud_panes_kept() -> Vec<(&'static str, Vec<PaneId>)> {
    PANE_HUD.with(|hud| {
        let hud = hud.borrow();
        vec![
            ("pane_hud.services", hud.services.keys().map(|key| key.1).collect()),
            ("pane_hud.procs", hud.procs.keys().map(|key| key.1).collect()),
            ("pane_hud.shell_pids", hud.shell_pids.keys().map(|key| key.1).collect()),
        ]
    })
}

/// The process of the pane's own program (its shell), which what runs in the pane is looked for under; 0 when it is not known.
pub(super) fn pane_shell_pid(key: &rail::Key) -> u32 {
    PANE_HUD.with(|hud| hud.borrow().shell_pids.get(key).copied().unwrap_or(0))
}

/// Takes programs that are gone out of what the window has of a pane's processes, so that the row of a program that was stopped goes at
/// once and not when the processes are looked at again. The card of the pane closes when nothing is left in it.
pub(super) fn drop_cached_procs(key: &rail::Key, pids: &[u32]) {
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        let Some(cached) = hud.procs.get_mut(key) else { return };
        cached.list.retain(|proc| !pids.contains(&proc.pid));
        cached.shares.retain(|pid, _| !pids.contains(pid));
        if cached.list.is_empty() && matches!(&hud.open_popover, Some(PaneHudPopover::Processes(open)) if open == key) {
            hud.open_popover = None;
        }
    });
}

pub(crate) fn pane_hud_popover() -> Option<PaneHudPopover> {
    PANE_HUD.with(|hud| hud.borrow().open_popover.clone())
}

pub(crate) fn set_pane_hud_popover(popover: Option<PaneHudPopover>) {
    PANE_HUD.with(|hud| {
        hud.borrow_mut().open_popover = popover;
    });
}

/// How long a press that put a card away is the one that a click on its chip may belong to: a click is a press and a release, a moment apart.
const PRESS_AWAY_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether the click that began with the press at `at` is the very press that put the card of the pane `key` away. A chip that opens its card asks it once for a click: the card was put away
/// by the press (it is seen first, and not stopped), so the click that follows is the chip's second press and puts nothing back.
pub(super) fn press_put_card_away(key: &rail::Key, at: gpui_kit::Point<gpui_kit::Pixels>) -> bool {
    PANE_HUD.with(|hud| hud.borrow_mut().put_away_by.take().is_some_and(|(held, spot, when)| held == *key && spot == at && when.elapsed() < PRESS_AWAY_FOR))
}

/// What the pane `key` runs is `procs` and nothing the machine says: the list is read as it is, with no look and no new sample, until the
/// pane is forgotten. A test gives it so (`set_pane_procs_for_test`), and so does the step `procs` of a scripted run (b949): under the golden
/// check `cached_pane_procs` never looks at a pane (a look would give a memory word that moves between two draws of one scene), so a scene
/// that draws the card of a pane's programs gives them.
#[cfg(any(test, feature = "offscreen"))]
pub(crate) fn pin_pane_procs(key: rail::Key, procs: Vec<crate::project::ProcStat>) {
    PANE_HUD.with(|hud| {
        hud.borrow_mut().procs.insert(key, CachedProcs { at: Instant::now(), list: procs, shares: Shares::new(), pinned: true });
    });
}

/// The same for a pane of THIS Mac (a test's windows are of this Mac unless one says it is of a computer).
#[cfg(test)]
pub(crate) fn set_pane_procs_for_test(id: PaneId, shell_pid: u32, procs: Vec<crate::project::ProcStat>) {
    set_pane_procs_of_for_test((None, id), shell_pid, procs);
}

/// The same for the pane `key` of any computer.
#[cfg(test)]
pub(crate) fn set_pane_procs_of_for_test(key: rail::Key, shell_pid: u32, procs: Vec<crate::project::ProcStat>) {
    if shell_pid > 0 {
        PANE_HUD.with(|hud| {
            hud.borrow_mut().shell_pids.insert(key.clone(), shell_pid);
        });
    }
    pin_pane_procs(key, procs);
}

fn cached_pane_services(
    key: &rail::Key,
    cwd: Option<&Path>,
    project_root: Option<&Path>,
    own: &[crate::config::ServiceConfig],
    force: bool,
) -> Vec<crate::project::ProjectService> {
    let Some(dir) = cwd.or(project_root) else {
        return Vec::new();
    };
    PANE_HUD.with(|hud| {
        let mut hud = hud.borrow_mut();
        let now = Instant::now();
        if !force
            && let Some(cached) = hud.services.get(key)
            && cached.dir == dir
            && cached.project_root.as_deref() == project_root
            && cached.own == own
            && now.saturating_duration_since(cached.at) < SERVICES_CACHE_TTL
        {
            return cached.list.clone();
        }
        let list = resolve_services_for_dir(cwd, project_root, own);
        hud.services.insert(
            key.clone(),
            CachedServices {
                dir: dir.to_path_buf(),
                project_root: project_root.map(Path::to_path_buf),
                own: own.to_vec(),
                at: now,
                list: list.clone(),
            },
        );
        list
    })
}

/// What a pane's folder can start: the commands the person keeps for it (`[[service]]`) first, then what its files give, for the pane's
/// working directory, merged with the project root's when the pane is inside a subdirectory of the project. A name that is in both lists is the
/// person's, with the person's command.
pub(crate) fn resolve_services_for_dir(
    cwd: Option<&Path>,
    project_root: Option<&Path>,
    own: &[crate::config::ServiceConfig],
) -> Vec<crate::project::ProjectService> {
    let mut found = cwd.map(crate::project::discover_services).unwrap_or_default();
    if let Some(root) = project_root
        && cwd != Some(root)
    {
        for svc in crate::project::discover_services(root) {
            if !found.iter().any(|existing| existing.name == svc.name && existing.source == svc.source) {
                found.push(svc);
            }
        }
    }
    let dirs: Vec<&Path> = cwd.into_iter().chain(project_root).collect();
    let mine = crate::project::own_services(own, &dirs, crate::procinfo::home().as_deref());
    crate::project::merge_services(mine, found)
}

/// Returns whether a pane's process stats should be sampled now: only when
/// forced by user click/popover open or when at least `PROC_SAMPLE_EVERY`
/// (10 seconds) has elapsed since the previous sample.
pub(crate) fn should_sample_procs(last_sampled: Option<Instant>, now: Instant, force: bool) -> bool {
    force || last_sampled.is_none_or(|at| now.saturating_duration_since(at) >= PROC_SAMPLE_EVERY)
}

/// The share of one core, in per cent, that what runs in a pane must have used for its process chip to show: a core that is busy
/// the whole time is 100.
pub(crate) const BUSY_CPU: f32 = 80.0;
/// How long the share is taken over at least (a span shorter than this says nothing: a build that starts is busy for a moment).
pub(crate) const BUSY_FOR: Duration = Duration::from_secs(5);
/// The memory, in all, at which the process chip shows, and is tinted as a warning: a gigabyte.
pub(crate) const BUSY_RSS: u64 = 1024 * 1024 * 1024;

/// How heavy some of what runs under a pane's shell (the processes of the rows the head counts, `sample_over`) was when it was looked at last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ProcSample {
    /// How many of the processes there are.
    pub count: usize,
    /// The memory they hold, in all.
    pub rss_bytes: u64,
    /// What they used of one core, in per cent, over the last `BUSY_FOR` or more: the span between the look and the one before
    /// it, or what that one said when the span was too short, and 0 until there is one.
    pub cpu: f32,
}

/// What each process of a pane used of one core, in per cent, by its process number (`shares_of`).
pub(crate) type Shares = HashMap<u32, f32>;

/// Whether the process chip is in the pane's header: only when what runs there is heavy, a processor kept busy or a gigabyte
/// held. It is also there while its list is open, however light that is (the caller says so), but never on its own at rest.
pub(crate) fn show_proc_chip(sample: &ProcSample) -> bool {
    sample.count > 0 && (sample.cpu >= BUSY_CPU || sample.rss_bytes >= BUSY_RSS)
}

/// The share of one core, in per cent, that these processes used over `span`, given what they were at the last look. A process that
/// was not there then began within the span, and all of its time is the span's; one that is gone has said nothing and counts for none.
pub(crate) fn cpu_share(before: &[crate::project::ProcStat], now: &[crate::project::ProcStat], span: Duration) -> f32 {
    let spent: u64 = now
        .iter()
        .map(|proc| match before.iter().find(|earlier| earlier.pid == proc.pid) {
            Some(earlier) => proc.cpu_ms.saturating_sub(earlier.cpu_ms),
            None => proc.cpu_ms,
        })
        .sum();
    spent as f32 / span.as_millis().max(1) as f32 * 100.0
}

/// What each process of the list `now` used of a core, given the look before it (its list, when it was taken and what it said): over the span
/// between them when that is `BUSY_FOR` or more, else what the look before said of the processes that are still there, and nothing until there
/// is a look before. A process is told apart from the others, so that the agent's own can be left out of what the head says of its programs.
pub(crate) fn shares_of(
    before: Option<(&[crate::project::ProcStat], Instant, &Shares)>,
    now: &[crate::project::ProcStat],
    at: Instant,
) -> Shares {
    let Some((list, since, carried)) = before else { return Shares::new() };
    let span = at.saturating_duration_since(since);
    if span < BUSY_FOR {
        return now.iter().filter_map(|proc| carried.get(&proc.pid).map(|share| (proc.pid, *share))).collect();
    }
    now.iter().map(|proc| (proc.pid, cpu_share(list, std::slice::from_ref(proc), span))).collect()
}

/// How heavy the processes `only` (the processes of the rows that the head counts) are, from the list and the shares of a look.
pub(crate) fn sample_over(list: &[crate::project::ProcStat], shares: &Shares, only: &[u32]) -> ProcSample {
    let mut sample = ProcSample::default();
    for proc in list.iter().filter(|proc| only.contains(&proc.pid)) {
        sample.count += 1;
        sample.rss_bytes += proc.rss_bytes;
        sample.cpu += shares.get(&proc.pid).copied().unwrap_or(0.0);
    }
    sample
}

/// What the pane was last found to be running in the processes `only`, as `sample_over` says (nothing, when it has not been looked at).
pub(crate) fn pane_proc_sample(key: &rail::Key, only: &[u32]) -> ProcSample {
    PANE_HUD.with(|hud| {
        hud.borrow().procs.get(key).map(|cached| sample_over(&cached.list, &cached.shares, only)).unwrap_or_default()
    })
}

/// What the top of a card of a pane's head says of itself.
pub(super) struct CardHead {
    /// What the card is.
    pub title: SharedString,
    /// Under it, quietly, what it is for and what is done with it; none for a card whose rows say it themselves.
    pub line: Option<SharedString>,
    /// A control of the card's own, before the one that puts it away (`Close done` of the roster).
    pub end: Option<gpui_kit::AnyElement>,
}

/// The most that the rows of a card take before they scroll: a little over six rows of the processes' height, so that the next one
/// shows half and the list says that it goes on.
const CARD_ROWS_MAX: f32 = controls::MENU_PITCH * 7.0;

/// How wide the card of the services is; the other cards of a head's lists take the width of their own kind (`render_roster_popover`, `render_processes_popover`).
const SERVICES_CARD_WIDTH: f32 = 268.0;

/// A card of a head's list, laid in `spot` of the body of a pane that is `pane_w` wide (`Workspace::hud_spot`): the box is that place, which no press or pointer stops at (the box has no
/// hit of its own), and the card stands at its top with the height it has, cut to the box's, so that its rows scroll in what the pane has left and none of them falls out of it.
fn hung_under(spot: Rect, pane_w: f32, card: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
    div().absolute().top(px(spot.y)).right(px(pane_w - spot.right())).w(px(spot.w)).h(px(spot.h)).flex().flex_col().child(card).into_any_element()
}

/// The card that a list of the header opens, laid by `hung_under` at the top right of the pane's body, under the head: floating, in the frame of the anatomy of the cards (the
/// tone's shadow and the ring that takes no room). Its head says what
/// the card is and has the one control that puts it away; a press anywhere beside the card does too (and goes on to what it hit),
/// and so does Esc while the keyboard is in the pane (`escape_card`). The `rows` come from the caller, of a menu's pitch, in a list
/// that scrolls when there are more than fit, under a head that stays.
pub(super) fn hud_card(
    kind: &'static str,
    pane: PaneId,
    width: f32,
    head: CardHead,
    rows: Vec<gpui_kit::AnyElement>,
    theme: &Theme,
    cx: &Context<Workspace>,
) -> Stateful<gpui_kit::Div> {
    let theme = *theme;
    let close = probe::named(
        controls::icon_button(("pane-card-close", pane), assets::CLOSE, theme)
            .on(Tone::Floating)
            .tip(tr!("Close"), Some(tr!("Esc")))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.close_pane_card(pane, cx);
                }),
            ),
        move || format!("{}-close-{pane}", kind.trim_end_matches("-popover")),
    );
    let title = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::SM))
        .h(px(controls::HIT))
        .pl(px(design::SM))
        .pr(px(design::SM))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(anatomy::HEAD))
                .line_height(px(anatomy::HEAD_LINE))
                .font_weight(crate::theme::medium())
                .text_color(theme.text)
                .child(head.title),
        )
        .children(head.end)
        .child(close);
    let head_name = format!("{}-head-{pane}", kind.trim_end_matches("-popover"));
    // The head of the anatomy: the name, and under it the dim line of what the card is for.
    let head = probe::named(
        div().flex_none().flex().flex_col().child(title).children(head.line.map(|line| {
            anatomy::sub(theme.text_dim).px(px(design::SM)).pb(px(design::XS)).child(line)
        })),
        move || head_name.clone(),
    );
    // The frame of the anatomy (the corner, the tone's fill and shadow, the ring), with the padding of a card that is only rows: `XS`, and
    // each row carries the rest of the 12 (`design::SM`) of its own.
    anatomy::frame(&theme, Tone::Floating)
        .id((kind, pane))
        .w(px(width))
        // It stands in the box that `hung_under` lays under the head, and is cut to it.
        .max_w_full()
        .max_h_full()
        .p(px(design::XS))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // The press is seen here first and not stopped: the card goes, and the pane or the control that was pressed does what it does.
        .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| this.close_pane_card_pressed(pane, event.position, cx)))
        .child(head)
        .child(
            div()
                .id((ElementId::from((kind, pane)), "rows"))
                .flex()
                .flex_col()
                .max_h(px(CARD_ROWS_MAX))
                .min_h_0()
                .overflow_y_scroll()
                .children(rows),
        )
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
    let name = crate::os_paths::last_part(first.trim_start_matches('-')).to_ascii_lowercase();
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

/// The row that a card of a head's list hangs under at the body's top right (`Workspace::hud_spot`): the band that the head covers there and, where the pane's own bar of the find is up, that bar as well.
/// The bar floats at the top right under the band, where the card hangs, and the card (320 points wide) lay over its field and its switches; the selection's pill steps under it the same way
/// (`selection_pill_top`).
pub(crate) fn hud_holder(width: f32, band: f32, find_open: bool) -> Rect {
    Rect::new(0.0, 0.0, width, if find_open { band + crate::findbar::HEIGHT } else { band })
}

/// Computes the vertical offset for the floating selection action pill inside a pane body: near the top, and under the find bar when the pane has
/// one open (the bar floats at the top right too, and the pill would stand on its buttons).
pub(crate) fn selection_pill_top(selection_lines: usize, body_height: f32, find_open: bool) -> f32 {
    let preferred: f32 = if find_open {
        crate::findbar::HEIGHT + 6.0
    } else if selection_lines <= 2 {
        8.0
    } else {
        10.0
    };
    preferred.min((body_height - 36.0).max(4.0))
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

    #[gpui_kit::test]
    fn split_bot_tile_checks_the_folder_then_binds_a_separate_session(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::wire::AgentState;
        use crate::workspace::assistants_tests::{changed, claude_thread, found_agents, project_folder, scene, tie, with};
        let _no_path = crate::workspace::profile_tab::NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "bot-split-pick", &[(71391, "bot")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("bot-split-pick");
        let outside = project_folder("bot-split-elsewhere");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        tie(&store, &owner, &root, "claude", "original");
        claude_thread(cx, &ws, 71391, &root, "original", AgentState::Done);
        changed(cx, &ws);
        let sibling = with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71391, window, cx);
            ws.start_page_split_here(Axis::Columns, window, cx);
            let page = ws.tabs[0].focused;
            assert_ne!(page, 71391);
            ws.session.unregister(page);
            let entry = ws.assistant_entry("claude").unwrap();
            let held = &ws.panes[&page];
            assert!(held.page && held.cold_page && held.bot_split.is_some());
            let terminal = held.terminal.clone();
            terminal.update(cx, |t, _| t.cwd = Some(outside.clone()));
            ws.page_pick_in(page, &entry.id, crate::agents::Form::Chat, window, cx);
            assert!(ws.panes[&page].page);
            assert!(ws.space_tie(page, cx).is_none());
            terminal.update(cx, |t, _| t.cwd = Some(root.clone()));
            ws.page_pick_in(page, &entry.id, crate::agents::Form::Chat, window, cx);
            let next = ws.tabs[0].focused;
            assert_eq!(ws.tabs.len(), 1);
            assert_eq!(ws.tabs[0].root.leaves(), [71391, next]);
            assert!(!ws.panes[&next].page);
            ws.session.unregister(next);
            assert_eq!(ws.space_tie(next, cx).unwrap().assistant, owner);
            assert!(ws.panes[&next].terminal.read(cx).session().is_none());
            next
        });
        claude_thread(cx, &ws, sibling, &root, "sibling", AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.assistant_thread_told(sibling, cx);
            ws.chat_changed(sibling, window, cx);
        });
        changed(cx, &ws);
        ws.read_with(cx, |ws, cx| {
            let from = ws.space_tie(71391, cx).unwrap();
            let to = ws.space_tie(sibling, cx).unwrap();
            assert_eq!(from.assistant, owner);
            assert_eq!(to.assistant, owner);
            assert_eq!(from.project, to.project);
            assert_ne!(from.binding.unwrap(), to.binding.unwrap());
        });
    }

    #[gpui_kit::test]
    fn split_from_a_terminal_can_choose_a_bot_thread_without_lending_the_shell_access(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::wire::AgentState;
        use crate::workspace::assistants_tests::{changed, claude_thread, found_agents, project_folder, scene, tie, with};
        let _no_path = crate::workspace::profile_tab::NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "bot-terminal-pick", &[(71392, "bot")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("bot-terminal-pick");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        tie(&store, &owner, &root, "claude", "original");
        claude_thread(cx, &ws, 71392, &root, "original", AgentState::Done);
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71392, window, cx);
            let shell = ws.split_with(Axis::Columns, None, window, cx).unwrap();
            ws.session.unregister(shell);
            ws.panes[&shell].terminal.update(cx, |t, _| t.cwd = Some(root.clone()));
            ws.start_page_split_here(Axis::Rows, window, cx);
            let page = ws.tabs[0].focused;
            assert_ne!(page, shell);
            ws.session.unregister(page);
            assert!(ws.panes[&page].page && !ws.panes[&page].cold_page);
            assert!(ws.space_tie(shell, cx).is_none());
            let entry = ws.assistant_entry("claude").unwrap();
            ws.page_pick_in(page, &entry.id, crate::agents::Form::Chat, window, cx);
            let child = ws.tabs[0].focused;
            ws.session.unregister(child);
            assert_eq!(ws.tabs[0].root.leaves(), [71392, shell, child]);
            assert_eq!(ws.space_tie(child, cx).unwrap().assistant, owner);
            assert!(ws.space_tie(shell, cx).is_none());
        });
    }

    #[gpui_kit::test]
    fn split_threads_and_terminals_stay_in_the_bot_tab_without_borrowing_its_session(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::wire::AgentState;
        use crate::workspace::assistants_tests::{boxes, changed, claude_thread, found_agents, project_folder, scene, tie, with};
        let _no_path = crate::workspace::profile_tab::NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "bot-split-thread", &[(71381, "bot"), (71382, "outside")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("bot-split-thread");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        tie(&store, &owner, &root, "claude", "original");
        claude_thread(cx, &ws, 71381, &root, "original", AgentState::Done);
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71381, window, cx);
            ws.select_tab_at(0, window, cx);
        });
        for axis in [Axis::Columns, Axis::Rows] {
            for thread in [true, false] {
                let extra = with(cx, handle, &ws, |ws, window, cx| {
                    if thread {
                        ws.start_page_split_here(axis, window, cx);
                    } else {
                        ws.split_with(axis, None, window, cx).unwrap();
                    }
                    let extra = ws.tabs[0].focused;
                    assert_ne!(extra, 71381);
                    ws.session.unregister(extra);
                    if thread {
                        assert!(ws.panes[&extra].page);
                        ws.page_done(extra, cx);
                    }
                    extra
                });
                if thread {
                    claude_thread(cx, &ws, extra, &root, "independent", AgentState::Done);
                }
                ws.read_with(cx, |ws, cx| {
                    assert_eq!(ws.tabs.len(), 2);
                    assert_eq!(ws.tabs[0].root.leaves(), [71381, extra]);
                    assert_eq!(ws.tabs[0].focused, extra);
                    assert_eq!(ws.space_tie(71381, cx).unwrap().assistant, owner);
                    assert!(ws.space_tie(extra, cx).is_none());
                    assert!(ws.bot_tabs(&ws.assistant_lines(cx), cx).owned.contains(&ws.tabs[0].id));
                });
                let rows = boxes(cx, handle, &ws);
                assert!(!rows.contains_key("side-tab-0"));
                assert!(rows.contains_key("side-tab-1"));
                with(cx, handle, &ws, |ws, window, cx| ws.close_pane_by_id(extra, window, cx));
            }
        }
    }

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
    fn the_processes_of_a_pane_are_looked_at_again_after_ten_seconds_or_when_asked() {
        let t0 = Instant::now();
        assert!(should_sample_procs(None, t0, false));
        assert!(!should_sample_procs(Some(t0), t0 + Duration::from_secs(3), false));
        assert!(!should_sample_procs(Some(t0), t0 + Duration::from_secs(9), false));
        assert!(should_sample_procs(Some(t0), t0 + Duration::from_secs(10), false));
        assert!(should_sample_procs(Some(t0), t0 + Duration::from_secs(1), true));
    }

    fn proc(pid: u32, rss_mb: u64, cpu_ms: u64) -> ProcStat {
        ProcStat { pid, ppid: 1, name: format!("p{pid}"), rss_bytes: rss_mb * 1024 * 1024, cpu_ms, ..ProcStat::default() }
    }

    #[test]
    fn the_process_chip_shows_for_a_busy_processor_or_a_gigabyte_and_for_nothing_lighter() {
        let sample = |count, rss_mb: u64, cpu| ProcSample { count, rss_bytes: rss_mb * 1024 * 1024, cpu };
        // Nothing runs: no chip, whatever the numbers were.
        assert!(!show_proc_chip(&ProcSample::default()));
        assert!(!show_proc_chip(&sample(0, 4096, 400.0)), "nothing runs");
        // Light work is not worth a chip.
        assert!(!show_proc_chip(&sample(1, 40, 3.0)));
        assert!(!show_proc_chip(&sample(3, 900, 79.9)), "just under both limits");
        // A processor kept busy: 80 per cent of a core, and more.
        assert!(show_proc_chip(&sample(1, 40, BUSY_CPU)));
        assert!(show_proc_chip(&sample(2, 40, 250.0)), "two cores at work");
        // A gigabyte held, however idle.
        assert!(show_proc_chip(&sample(1, 1024, 0.0)));
        assert!(!show_proc_chip(&sample(1, 1023, 0.0)));
        assert_eq!(BUSY_RSS, 1024 * 1024 * 1024);
    }

    #[test]
    fn the_share_of_the_processor_is_taken_over_a_span_of_five_seconds_or_more_and_carried_over_a_shorter_one() {
        let t0 = Instant::now();
        let before = vec![proc(10, 50, 1_000), proc(11, 50, 500)];
        let first = shares_of(None, &before, t0);
        assert_eq!(
            sample_over(&before, &first, &[10, 11]),
            ProcSample { count: 2, rss_bytes: 100 * 1024 * 1024, cpu: 0.0 },
            "the first look has no span"
        );

        // Ten seconds later: 8.5 s more for the first, 0.5 s for the second, 9 of 10 s is 90 per cent.
        let later = vec![proc(10, 50, 9_500), proc(11, 60, 1_000)];
        let at = t0 + Duration::from_secs(10);
        let shares = shares_of(Some((&before, t0, &first)), &later, at);
        let busy = sample_over(&later, &shares, &[10, 11]);
        assert!((busy.cpu - 90.0).abs() < 0.01, "{busy:?}");
        assert_eq!(busy.rss_bytes, 110 * 1024 * 1024);
        assert!(show_proc_chip(&busy));
        // Each process has a share of its own (fix212 item 2): what the head counts is the rows it says and not the agent's own, so the
        // one that is busy makes the chip heavy only when it is one of them.
        let (first_alone, second_alone) = (sample_over(&later, &shares, &[10]), sample_over(&later, &shares, &[11]));
        assert!((first_alone.cpu - 85.0).abs() < 0.01 && show_proc_chip(&first_alone), "{first_alone:?}");
        assert!((second_alone.cpu - 5.0).abs() < 0.01 && !show_proc_chip(&second_alone), "{second_alone:?}");
        assert_eq!(sample_over(&later, &shares, &[12]), ProcSample::default(), "a process that is not there has nothing");

        // Asked again at once (a list was opened): the span is too short to say anything, and the look before stands.
        let now = t0 + Duration::from_secs(10) + Duration::from_millis(300);
        let again = shares_of(Some((&later, at, &shares)), &later, now);
        assert_eq!(sample_over(&later, &again, &[10, 11]).cpu, busy.cpu);
        assert_eq!(sample_over(&later, &again, &[10]).cpu, first_alone.cpu, "and says it of each process");
        let short = shares_of(Some((&before, t0, &first)), &later, t0 + BUSY_FOR - Duration::from_millis(1));
        assert_eq!(sample_over(&later, &short, &[10, 11]).cpu, 0.0, "four seconds and a bit are not five");
        assert!(sample_over(&later, &shares_of(Some((&before, t0, &first)), &later, t0 + BUSY_FOR), &[10, 11]).cpu > 0.0);

        // A process that began within the span is all within it; one that is gone counts for none.
        let fresh = vec![proc(12, 10, 6_000)];
        let share = cpu_share(&before, &fresh, Duration::from_secs(10));
        assert!((share - 60.0).abs() < 0.01, "{share}");
        assert_eq!(cpu_share(&before, &[], Duration::from_secs(10)), 0.0);
        // A clock that stood still, or went back, divides by nothing and says nothing.
        assert!(cpu_share(&before, &later, Duration::ZERO).is_finite());
    }

    #[test]
    fn a_pane_that_was_never_looked_at_has_no_heavy_processes() {
        assert_eq!(pane_proc_sample(&(None, 987_654), &[77_001]), ProcSample::default());
        set_pane_procs_for_test(987_655, 77_000, vec![proc(77_001, 1500, 10)]);
        let sample = pane_proc_sample(&(None, 987_655), &[77_001]);
        assert!(show_proc_chip(&sample), "a gigabyte and a half is heavy: {sample:?}");
        assert!(!show_proc_chip(&pane_proc_sample(&(None, 987_655), &[])), "and it is nothing to a head that does not count it (fix212 item 2)");
        forget_pane_hud(&(None, 987_655));
        assert_eq!(pane_proc_sample(&(None, 987_655), &[77_001]), ProcSample::default());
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

        let merged = resolve_services_for_dir(Some(&sub), Some(&root), &[]);
        assert!(merged.iter().any(|s| s == &ProjectService {
            name: "dev".to_string(),
            command: "npm run dev".to_string(),
            source: ServiceSource::PackageJson,
        }));
        assert!(merged.iter().any(|s| s.source == ServiceSource::CargoToml && s.name == "cargo check"));

        let cached = cached_pane_services(&(None, 777), Some(&sub), Some(&root), &[], true);
        assert_eq!(cached, merged);
        forget_pane_hud(&(None, 777));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn his_commands_come_first_in_the_list_of_a_pane_and_the_kept_list_follows_a_change_of_them_with_no_timer() {
        use crate::config::ServiceConfig;
        let root = temp_test_dir("services-own");
        std::fs::write(root.join("package.json"), r#"{"scripts": {"dev": "vite", "build": "vite build"}}"#).unwrap();
        let folder = root.display().to_string();
        let own = vec![
            ServiceConfig { name: "deploy".into(), command: "make deploy ENV=staging".into(), project: folder.clone() },
            ServiceConfig { name: "dev".into(), command: "npm run dev -- --port 4000".into(), project: folder },
        ];
        let said = |list: &[ProjectService]| -> Vec<(String, String, ServiceSource)> {
            list.iter().map(|service| (service.name.clone(), service.command.clone(), service.source)).collect()
        };
        // The pane's folder is the project: his two, then what the files give that he did not name (his `dev` is the one `dev`).
        let list = resolve_services_for_dir(Some(&root), None, &own);
        assert_eq!(
            said(&list),
            [
                ("deploy".to_string(), "make deploy ENV=staging".to_string(), ServiceSource::Config),
                ("dev".to_string(), "npm run dev -- --port 4000".to_string(), ServiceSource::Config),
                ("build".to_string(), "npm run build".to_string(), ServiceSource::PackageJson),
            ]
        );
        // The list that the pane keeps is made again at once when his entries change, inside the time it is kept for: no timer of its own.
        forget_pane_hud(&(None, 778));
        assert_eq!(cached_pane_services(&(None, 778), Some(&root), None, &[], true).len(), 2, "the folder's own, as it was");
        assert_eq!(cached_pane_services(&(None, 778), Some(&root), None, &own, false), list, "his entries were added to the config");
        assert_eq!(cached_pane_services(&(None, 778), Some(&root), None, &[], false).len(), 2, "and taken out again");
        // A project that has only his own has a list, and the folder of another project has none of them.
        let bare = temp_test_dir("services-bare");
        let only = vec![ServiceConfig { name: "deploy".into(), command: "make deploy".into(), project: bare.display().to_string() }];
        assert_eq!(cached_pane_services(&(None, 779), Some(&bare), None, &only, true).len(), 1);
        assert!(cached_pane_services(&(None, 779), Some(&root), None, &only, true).iter().all(|service| service.source != ServiceSource::Config));
        forget_pane_hud(&(None, 778));
        forget_pane_hud(&(None, 779));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn the_nearest_agent_in_a_tab_is_the_closest_pane_and_the_selection_pill_keeps_to_the_pane() {
        let leaves = vec![10, 20, 30, 40];
        let candidates = vec![10, 40];
        assert_eq!(nearest_agent_pane_in_tab(20, &leaves, &candidates), Some(10));
        assert_eq!(nearest_agent_pane_in_tab(30, &leaves, &candidates), Some(40));

        // Tie-breaker prefers the right/next neighbour in split order.
        let leaves_tie = vec![10, 20, 30];
        let both_sides = vec![10, 30];
        assert_eq!(nearest_agent_pane_in_tab(20, &leaves_tie, &both_sides), Some(30));

        assert_eq!(selection_pill_top(1, 300.0, false), 8.0);
        assert_eq!(selection_pill_top(5, 300.0, false), 10.0);
        assert_eq!(selection_pill_top(5, 20.0, false), 4.0);
    }

    #[test]
    fn the_selection_pill_stands_under_the_find_bar_of_its_pane_and_not_on_its_buttons() {
        for rows in [1, 2, 5] {
            assert!(selection_pill_top(rows, 300.0, true) >= crate::findbar::HEIGHT, "{rows} rows: the pill is on the bar");
            assert!(selection_pill_top(rows, 300.0, false) < crate::findbar::HEIGHT, "{rows} rows: with no bar the pill stays at the top");
        }
        // A pane too short for both keeps the pill inside it.
        assert_eq!(selection_pill_top(5, 20.0, true), 4.0);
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
                ..ProcStat::default()
            }],
        );
        set_pane_hud_popover(Some(PaneHudPopover::Processes((None, pane_id))));
        assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes((None, pane_id))));

        forget_pane_hud(&(None, pane_id));
        assert_eq!(pane_hud_popover(), None);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn family_parent_links_survive_state_round_trip_and_restore_on_a_new_server(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::door_tests::{quiet_workspace, tab_of};
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[10, 11], "lead", window, cx);
            tab_of(&mut ws, &[20], "worker", window, cx);
            ws.active = 0;
            ws.session.set_manager(10, true);
            ws.session.set_parent_for_test(11, Some(10));
            ws.session.set_parent_for_test(20, Some(10));
            // A stale link to a closed pane is not saved.
            ws.session.set_parent_for_test(99, Some(10));
            ws.files.card.family_open.insert((None, 10), false);
            ws.files.card.family_open.insert((None, 99), true);
            ws.files.card.family_open.insert((Some("other".into()), 10), true);
            ws
        });

        let saved_json = cx.update(|cx| {
            let ws = workspace.read(cx);
            let state = ws.state(cx);
            assert_eq!(state.parents, HashMap::from([(11, 10), (20, 10)]));
            serde_json::to_string(&state).expect("serialize state")
        });
        let mut decoded: State = serde_json::from_str(&saved_json).expect("deserialize state");
        assert_eq!(decoded.parents, HashMap::from([(11, 10), (20, 10)]));
        assert_eq!(decoded.family_open, [(10, false)].into());

        // Restore on a new server (`server_id` differs): new panes are spawned across both tabs, and the family links
        // in `session` and `rail` are rebuilt for the mapped pane IDs.
        decoded.server_id = 999_999;
        let (new_lead, new_split_kid, new_tab_kid) = handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.tabs.clear();
                    ws.panes.clear();
                    ws.persist = true;
                    ws.restore(&decoded, window, cx);
                    ws.save_task = None;
                    ws.persist = false;
                    let first = ws.tabs[0].root.leaves();
                    let second = ws.tabs[1].root.leaves();
                    (first[0], first[1], second[0])
                })
            })
            .expect("window open");

        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert!(ws.session.is_manager(new_lead));
            assert_eq!(ws.files.card.family_open.get(&(None, new_lead)), Some(&false));
            assert!(!ws.files.card.family_open.contains_key(&(None, new_split_kid)));
            assert_eq!(ws.session.parent_pane(new_split_kid), Some(new_lead));
            assert_eq!(ws.session.parent_pane(new_tab_kid), Some(new_lead));
            assert_eq!(rail::parent_of(&(None, new_split_kid)), Some((None, new_lead)));
            assert_eq!(rail::parent_of(&(None, new_tab_kid)), Some((None, new_lead)));
        });

        // When `same_server` is true (`state.server_id == ws.session.server_id()`), `restore` does not rewrite parent links.
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    let mut same = decoded.clone();
                    same.server_id = ws.session.server_id();
                    same.parents = HashMap::from([(new_split_kid, new_tab_kid)]);
                    ws.persist = true;
                    ws.restore(&same, window, cx);
                    ws.save_task = None;
                    ws.persist = false;
                });
            })
            .expect("window open");

        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert_eq!(ws.session.parent_pane(new_split_kid), Some(new_lead));
        });
    }
}

/// What `tune_history` does with a pane on a tick: restore a pane that belongs to the active tab,
/// keep waiting while a background pane has been hidden for less than `after`, or lighten it once `after` has elapsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HistoryStep {
    Restore,
    Wait,
    Lighten,
}

pub(crate) fn history_step(in_active_tab: bool, hidden_since: &mut Option<Instant>, now: Instant, after: Duration) -> HistoryStep {
    if in_active_tab {
        *hidden_since = None;
        HistoryStep::Restore
    } else {
        let since = *hidden_since.get_or_insert(now);
        if now.duration_since(since) >= after {
            HistoryStep::Lighten
        } else {
            HistoryStep::Wait
        }
    }
}

#[cfg(test)]
#[path = "lighten_tests.rs"]
mod lighten_tests;

#[cfg(test)]
#[path = "rows_filed_window_tests.rs"]
mod rows_filed_window_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "hidden_threads_tests.rs"]
mod hidden_threads_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "hidden_terminals_tests.rs"]
mod hidden_terminals_tests;


