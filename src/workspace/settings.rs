use super::*;
use crate::theme::SchemeIn;

impl Workspace {
    // ---- what is kept for next time -----------------------------------------

    /// Notes that the arrangement changed; it is written out a moment later,
    /// once, however many changes there were.
    pub(super) fn touch(&mut self, cx: &mut Context<Self>) {
        self.keep_panes_even();
        self.tell_floats(3, cx);
        self.forget_gone_muted();
        self.forget_gone_list();
        self.stamp_tabs();
        if !self.persist || self.save_task.is_some() {
            return;
        }
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |this, cx| {
                this.save_task = None;
                // A write that failed since the last one is told before this one is handed over, which takes its failure away.
                this.tell_unsaved_layout(cx);
                this.save_soon(cx);
                this.look_again_at_the_save(cx);
            });
        }));
    }

    /// Says, once, that the layout could not be written (`State::save_failure_to_tell`): the tabs are not being kept, and the next start will not
    /// have them. A disk that is full or shut says nothing else to a person who is in the window.
    pub(super) fn tell_unsaved_layout(&mut self, cx: &mut Context<Self>) {
        if !self.persist {
            return;
        }
        if let Some(why) = State::save_failure_to_tell(self.machine.as_deref()) {
            self.say_here_error(unsaved_layout_words(&why), cx);
        }
    }

    /// The thread writes the layout after the window has gone on, so a failure is there a moment after the hand-over: it is asked for again
    /// then, and not only when the next change comes.
    fn look_again_at_the_save(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let _ = this.update(cx, |this, cx| this.tell_unsaved_layout(cx));
        })
        .detach();
    }

    /// A kind of link that opens another program was trusted or forgotten (`links::apps`): the layout file is written with the list as it is.
    pub fn links_changed(&mut self, cx: &mut Context<Self>) {
        self.touch(cx);
    }

    // ---- what a folder says of the settings ---------------------------------

    /// The settings that hold in a folder: the project's own where its table says one, and the general ones everywhere else
    /// (`Config::for_folder`). A pane on another computer, and a pane with no folder, have the general ones: a folder over there is not a
    /// folder of this Mac, whatever it is called.
    pub(super) fn settings_in(&self, folder: Option<&Path>) -> crate::config::project::View {
        match folder {
            Some(folder) if self.machine.is_none() => self.config.for_folder(folder),
            _ => self.config.general_view(),
        }
    }

    /// The project that the front tab is in, for the pages of the settings that have a setting a project may say for itself: its root and its
    /// name. None on another computer (a project's table is of a folder on this Mac) and where the folder of the pane is in no project.
    pub(crate) fn front_project(&self) -> Option<(std::path::PathBuf, String)> {
        if self.machine.is_some() {
            return None;
        }
        let found = self.focused_pane()?.project.as_ref()?;
        Some((found.root.clone(), self.config.project_label(&found.root)))
    }

    pub(crate) fn front_profile(&self, cx: &gpui_kit::App) -> Option<(crate::vendors::VendorId, String)> {
        if self.machine.is_some() {
            return None;
        }
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        let terminal = pane.terminal.read(cx);
        let log = terminal.chat()?;
        let name = log.account_told()?;
        if log.awaiting_declaration || !crate::vendors::session_actions::Said::full_account_name(name) {
            return None;
        }
        Some((crate::vendors::by_name(&log.who)?, name.to_owned()))
    }

    /// The Thread that the front tab shows, with the agent it is of and the chips it holds (what it began with), for the page of that agent in Settings: its rows say what the Thread uses
    /// beside what the agent's file says. None where the pane shows no Thread, and on another computer.
    pub(crate) fn front_thread(&self, cx: &gpui_kit::App) -> Option<(crate::vendors::VendorId, Vec<crate::chat::Setting>)> {
        if self.machine.is_some() {
            return None;
        }
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        let terminal = pane.terminal.read(cx);
        let log = terminal.chat()?;
        Some((crate::vendors::by_name(&log.who)?, log.settings.clone()))
    }

    /// What the Thread in front was told to allow for the rest of its session (`Always allow`), with the agent it is of: the page of that agent lists it. None where the pane shows no Thread, and
    /// on another computer.
    pub(crate) fn front_allowed(&self, cx: &gpui_kit::App) -> Option<(crate::vendors::VendorId, Vec<(String, String)>)> {
        if self.machine.is_some() {
            return None;
        }
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        let vendor = crate::vendors::by_name(&pane.terminal.read(cx).chat()?.who)?;
        Some((vendor, pane.chat.as_ref()?.read(cx).allowed_for_session()))
    }

    /// One kind of call that the Thread in front was told to allow is asked about again (the page of its agent lists them, and each can be forgotten).
    pub(crate) fn forget_front_allowed(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(chat) = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return };
        chat.update(cx, |chat, cx| chat.forget_allowed(key, cx));
    }

    /// The id that the Thread of the front tab keeps its own choice of a scene by (`chat_ui::backdrops::thread_scene`): the session its agent told, where the id is one that can be kept. None where the
    /// pane shows no Thread, or the agent has not told the session yet.
    pub(crate) fn front_thread_id(&self, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        pane.terminal.read(cx).chat()?.session.clone().filter(|id| crate::chat_ui::backdrops::thread_scene::valid(id))
    }

    /// The level of Cursio's tools that a Thread started by `line` in `folder` is given: the level that the person set for the agent that the line starts (on the page of that agent),
    /// else the level that holds in the folder. The rule of the folder still caps the first one and the master switch turns every level off (`View::tools_for`). A line that starts
    /// no Thread has the level of the folder, as it always had.
    pub(crate) fn tools_for_line(&self, folder: Option<&Path>, line: &str) -> crate::config::ChatTools {
        self.settings_in(folder).tools_for(&self.config, crate::config::card_of_line(line))
    }

    /// The same as `settings_in`, for the folder that a pane is in now.
    pub(crate) fn settings_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> crate::config::project::View {
        let folder = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone());
        self.settings_in(folder.as_deref())
    }

    /// A tab as it is saved, and as a closed tab keeps how it stood (`ClosedTab::kept`): the tree of its panes with the folder of each, the zoom, the marks, the floats, the panel.
    pub(super) fn tab_saved(&self, tab: &Tab, cx: &gpui_kit::App) -> TabState {
        let cwd_of = |id: PaneId| -> Option<String> {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned())
        };
        TabState {
            root: tab.root.to_state(&cwd_of),
            focused: tab.focused,
            name: tab.name.clone(),
            kept_with: tab.kept_with.as_ref().map(|root| root.to_string_lossy().into_owned()),
            pinned: tab.pinned,
            zoomed: self.zoom_to_save(tab),
            marks: self
                .float
                .panes(tab)
                .into_iter()
                .filter_map(|id| Some((id, self.panes.get(&id)?.mark.text()?)))
                .collect(),
            managers: self.float.panes(tab).into_iter().filter(|id| self.session.is_manager(*id)).collect(),
            agents: self.tab_saved_agents(tab, cx),
            floats: self.float.of(tab.id).iter().map(|float| float::to_state(float, cwd_of(float.pane))).collect(),
            panel: self.panel_saved_for(tab.id),
        }
    }

    pub(super) fn state(&self, cx: &gpui_kit::App) -> State {
        // A tab as it is saved: a parked pane is saved as the tab of one pane that it stands for.
        let tab_state = |tab: &Tab| self.tab_saved(tab, cx);
        let (list_sections, list_tabs) = self.list_saved();
        // An agent that is out in a window of its own is saved as the tab it was (`agent_window.rs`).
        // While two panes are compared, the tabs are saved as the end of it would leave them (`compare_panes.rs`).
        let (kept_tabs, kept_active) = self.tabs_saved(cx);
        let (tabs, active) = self.tabs_with_moved(kept_tabs, kept_active, cx);
        State {
            version: 0,
            restoring: 0,
            server_id: self.session.server_id(),
            active,
            tabs,
            appearance: self.appearance_chosen.then(|| self.kept_scheme().to_string()),
            font_size: ((self.font_size - self.default_font_size).abs() > f32::EPSILON)
                .then_some(self.font_size),
            window: self.window_state,
            machines: self.extras.machines.clone(),
            machine: self.extras.machine.clone(),
            style: self.extras.style,
            fullscreen: self.extras.fullscreen,
            rail_side: self.extras.rail_side,
            rail_at: self.extras.rail_at,
            rail_sort: self.extras.rail_sort.saved().map(str::to_string),
            files: self.files.open,
            files_width: files_panel::Made::saved(self.files.width).1,
            files_ratio: files_panel::Made::saved(self.files.width).0,
            files_tree_width: self.files.tree_width.filter(|width| (width - TREE_WIDTH).abs() > 0.5),
            files_view: self.files.card.right_saved(),
            projects: self.projects.recents.list().to_vec(),
            project_agents: self.projects.agents.saved(),
            goto_recent: self.goto.recent.list().to_vec(),
            session_names: self.files.card.names.clone(),
            usage_month: self.files.card.usage_saved(),
            session_all: self.files.card.list_saved().0,
            session_chips: self.files.card.list_saved().1,
            session_groups: self.files.card.groups_saved(),
            session_rest: self.files.card.rest_saved(),
            // The headings of the computers that are folded, by name: this Mac's window keeps them, as it keeps the Sessions' groups (`State::computers_folded`).
            computers_folded: if self.machine.is_none() { self.machines.read(cx).folded_names() } else { Vec::new() },
            screen_first: self.screen_first,
            sidebar_width: self.sidebar.width.filter(|width| (width - crate::sidebar::WIDTH).abs() > 0.5),
            sidebar_width_right: self.sidebar.width_right.filter(|width| (width - crate::sidebar::WIDTH).abs() > 0.5),
            sidebar_activity: self.sidebar.activity,
            // The sessions are rows of the list and a card for the moment it was asked for: none of it is kept (`docks_saved` reads the old key and lets it go).
            sessions: false,
            list_past_off: !self.sidebar.past,
            sessions_width: None,
            folded: {
                let mut open: Vec<PathBuf> = self
                    .folded
                    .iter()
                    .filter(|root| (0..self.tabs.len()).any(|ix| self.tab_root_at(ix).as_ref() == Some(*root)))
                    .cloned()
                    .collect();
                open.sort();
                open
            },
            strip_scope: self.strip_scope.clone(),
            closed_tabs: self.closed.clone(),
            sidebar_split: None,
            sessions_folded: false,
            earlier_open: false,
            family_open: self.files.card.family_open.iter()
                .filter_map(|((machine, pane), open)| {
                    (machine == &self.machine && self.panes.contains_key(pane)).then_some((*pane, *open))
                }).collect(),
            parents: self
                .panes
                .keys()
                .filter_map(|&id| {
                    self.session
                        .parent_pane(id)
                        .filter(|parent| *parent != id && self.panes.contains_key(parent))
                        .map(|parent| (id, parent))
                })
                .collect(),
            parked: self
                .parked_panes
                .iter()
                .map(|id| tab_state(&Tab { id: 0, root: Node::Leaf(*id), focused: *id, name: None, kept_with: None, pinned: false, zoomed: None }))
                .collect(),
            locked: self.locked_saved(),
            past_folded: self.history_fold_saved(),
            viewed: card::viewed::saved(),
            limit_waits: self.limit_waits.saved(),
            project_colours: self.colours.saved(),
            muted: self.muted_saved(),
            list_tabs,
            list_sections,
            browsers: self.browsers_saved(),
            browser_pages: self.browser_pages_saved(),
            unstarted: self.unstarted_saved(cx),
            key_runs_allowed: self.key_run.saved(),
            // The kinds of link that are trusted are this Mac's: a Computer's layout file does not carry them.
            trusted_link_schemes: if self.machine.is_none() { crate::links::apps::trusted() } else { Vec::new() },
            last_editor: self.last_editor.map(|editor| editor.word().to_string()),
            task_worktree_told: self.isolation.told(),
            side_card: self.files.side_card.get(),
            pane_names: self.pane_names_saved(),
            layouts: self.layouts_saved(),
            // The keys of a newer layout are put in by the save, from what was read of the file (`State::save_to_in`): a window has none.
            unknown: Default::default(),
            mended: Default::default(),
            unread: Default::default(),
        }
    }

    /// Notes where the window is; a change is saved with the rest.
    pub fn set_window_state(&mut self, now: WindowState, cx: &mut Context<Self>) {
        if self.window_state != Some(now) {
            self.window_state = Some(now);
            self.touch(cx);
        }
    }

    /// What the window keeps about itself changed.
    pub fn set_extras(&mut self, extras: Extras, cx: &mut Context<Self>) {
        if self.extras != extras {
            self.extras = extras;
            self.touch(cx);
        }
    }

    /// Writes the layout out, and waits for the disk: for the end of the program, the update and the end of the talk with a machine, which go
    /// on to what must find the file written. A layout that `save_soon` handed over before is written first, or it would take the place of this.
    pub fn save_now(&mut self, cx: &gpui_kit::App) {
        State::wait_for_saves();
        let Some((state, text)) = self.layout_to_save(cx) else {
            return;
        };
        if state.save_for(self.machine.as_deref()).is_ok() {
            self.last_saved = text;
        }
    }

    /// Hands the layout to the thread that writes the layout file, and goes on (`State::save_later`, b1626). A save waits for the disk and for
    /// the rename that a virus scanner may hold up, and that was most of a second on the thread that draws the window.
    pub(super) fn save_soon(&mut self, cx: &gpui_kit::App) {
        let Some((state, text)) = self.layout_to_save(cx) else {
            return;
        };
        state.save_later(self.machine.as_deref());
        // The tests of the window read the file where a save leaves it, and not where a thread comes to it.
        if cfg!(test) {
            State::wait_for_saves();
        }
        self.last_saved = text;
    }

    /// The layout and what it says as text, where that is not what was written last. None where the window keeps no layout, has no tab, or has
    /// nothing new to write.
    pub(super) fn layout_to_save(&mut self, cx: &gpui_kit::App) -> Option<(State, String)> {
        if !self.persist || (self.tabs.is_empty() && !self.has_moved_agents()) {
            return None;
        }
        // A project that was removed or renamed since the lock was set has no lock to write down.
        self.drop_gone_locks();
        self.drop_gone_colours();
        // So has a scope of the strip: it is every project again.
        self.drop_gone_scope();
        let state = self.state(cx);
        self.note_begun(&state, cx);
        let text = serde_json::to_string(&state).ok()?;
        // A write that did not go through is not what was written last: the layout is written again, as it was when the save was the window's own.
        if State::last_save_failed(self.machine.as_deref()) {
            self.last_saved.clear();
        }
        (text != self.last_saved).then_some((state, text))
    }

    /// Keeps what the panes of this window hold as the sessions that Cursio began (`sessions::begun`), and says where the Projects are to the readers that have no window to ask
    /// (`sessions::scope::publish`). Both ride on the layout that is saved, which every change to a pane passes; a session that is held is written down once.
    fn note_begun(&self, state: &State, cx: &gpui_kit::App) {
        if self.machine.is_some() || !self.persist {
            return;
        }
        for tab in &state.tabs {
            for (pane, agent) in &tab.agents {
                let (Some(product), Some(id)) = (agent.product, agent.session.as_deref()) else { continue };
                let cwd = self.panes.get(pane).and_then(|pane| pane.terminal.read(cx).cwd.clone());
                crate::sessions::begun::note(product, id, cwd.as_deref());
            }
        }
        crate::sessions::scope::publish(self.scope_projects(cx));
    }

    // ---- appearance ------------------------------------------------------

    /// The user zoomed: the other machines follow.
    pub(super) fn apply_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.set_font_size(size, cx);
        cx.emit(WorkspaceEvent::FontSize(self.font_size));
    }

    fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let size = size.clamp(FONT_MIN, FONT_MAX);
        if (size - self.font_size).abs() < f32::EPSILON {
            return;
        }
        self.font_size = size;
        self.touch(cx);
        let letters = gpui_kit::px(self.font_size);
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| view.set_font_size(letters, cx));
        }
        // The windows that hold an agent taken out of this one wear the size too: the shell hands the news of a zoom to the other windows of its list, and these are none of them.
        for seat in &self.moved {
            let _ = seat.workspace.update(cx, |workspace, cx| workspace.sync_font_size(size, cx));
        }
        cx.notify();
    }

    /// Another machine was zoomed; this one follows.
    pub fn sync_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.set_font_size(size, cx);
    }

    /// A scheme, light or dark, or what the system says, as it is chosen in the settings.
    pub fn choose_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        let system = super::theme_pair::system_appearance(cx);
        let scheme = choice.scheme_in(system, self.config.theme_pair());
        self.appearance_chosen = choice != ThemeChoice::Auto;
        // By what the look is now and not by its id (`keep_scheme`).
        self.wear_kept_look(scheme, window, cx);
        self.look.remember(scheme);
        self.touch(cx);
    }

    /// What the theme is: the scheme when one was chosen (with the keyboard, in the picker, or in the settings), and
    /// what the config says otherwise.
    pub fn theme_choice(&self) -> ThemeChoice {
        if self.appearance_chosen { ThemeChoice::from_word(self.kept_scheme()) } else { self.config.theme }
    }

    /// The palette command `Use colour file icons`: the other of the two choices, saved like the choice of Settings, Appearance (`calm` takes
    /// the key out of the file, as that choice does).
    pub(super) fn toggle_file_icons(&mut self, cx: &mut Context<Self>) {
        let to = match self.config.file_icons {
            crate::config::FileIcons::Calm => crate::config::FileIcons::Colour,
            crate::config::FileIcons::Colour => crate::config::FileIcons::Calm,
        };
        cx.emit(WorkspaceEvent::Setting(Pick::FileIcons(to)));
    }

    /// The views that draw the rows of a Thread, which the settings of the Thread are pushed into (the loops of `apply_config`): the Thread of each pane, and with it the view of the side card
    /// that is open beside it, which the card makes for itself and which is in no pane (b2958). One list, so that a setting that is given to the Thread is given to its side too.
    pub(super) fn thread_views(&self, cx: &gpui_kit::App) -> Vec<Entity<ChatView>> {
        let mut views = Vec::new();
        for chat in self.panes.values().filter_map(|pane| pane.chat.as_ref()) {
            views.push(chat.clone());
            views.extend(chat.read(cx).side_rows_view(cx));
        }
        views
    }

    /// The config was changed: what can be taken up while the window is open
    /// is. (The keys that are registered with the system, and what is read
    /// once when Cursio opens, are for the next time.)
    pub fn apply_config(&mut self, new: &Config, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.config, new.clone());
        // The popover of the bar that is open lists the Automations as the file now has them: a yes on a card of an agent's ask writes the file under it.
        if new.schedules != old.schedules
            && let Some(open) = &self.schedules_open
        {
            let (list, refused) = (new.schedules.list.clone(), new.schedules.problems.len());
            open.view().update(cx, |view, cx| view.set_schedules(list, refused, cx));
        }
        if new.projects_removed() != old.projects_removed() {
            // The lists of projects are made when they are asked for and leave out what was taken out (`listed_projects`); a strip that was scoped to a project that was taken out is every project again.
            if self.strip_scope.as_deref().is_some_and(|root| new.project_removed(root)) {
                self.strip_scope = None;
                self.touch(cx);
            }
            cx.notify();
        }
        // The lock of Secure Keyboard Entry is drawn from this key as the frame is made: a change of it is drawn at once.
        if new.secure_input_indication != old.secure_input_indication {
            cx.notify();
        }
        if new.rail.outside != old.rail.outside {
            // The agents that run outside Cursio come onto the rail and into the count, or leave them, at once (`elsewhere.rs`).
            self.outside_switched(cx);
        }
        if new.tabs != old.tabs {
            self.tabs_layout_changed(new.tabs);
        }
        if new.sidebar_swipe != old.sidebar_swipe {
            // A gesture under way is let go, and a list that was put away comes back when the gesture is turned off.
            self.sidebar_swipe_changed(new.sidebar_swipe, cx);
        }
        if new.trackpad_gestures != old.trackpad_gestures {
            // The gestures are heard, or are not: a gesture under way is let go, and a list that a swipe put away comes back when they are turned off.
            self.trackpad_gestures_changed(cx);
        }
        if new.tabs_hide != old.tabs_hide {
            // The list leaves the layout, or comes back to it: what the old way had (a list put away by a swipe, a drawer, a menu) is let go.
            self.tabs_hide_changed(new.tabs_hide, cx);
        }
        if new.chrome_shows() != old.chrome_shows() {
            // The top row is drawn at rest, or comes with the pointer, or waits for a hand: what the old way had (a pill that was up, the clock that ends it, a strip that was brought) is let go.
            self.chrome_changed(cx);
            self.strip_way_changed(cx);
        }
        if new.strip_at != old.strip_at || new.tabs != old.tabs {
            // The strip goes to the other edge, or the tabs go to the list: what the old place had (a strip that was up, the clock that ends it) is let go.
            self.strip_at_changed(cx);
        }
        if new.tabs_side != old.tabs_side {
            // The list goes to the other edge: the drawer, the swipe and the menu of the old edge are let go, and the width that the new edge kept is the list's.
            self.tabs_side_changed(new.tabs_side, cx);
        }
        if new.list_buttons != old.list_buttons {
            // The head and the foot of the list are drawn in the other order from the next frame (`sidebar.rs` reads it from the config).
            cx.notify();
        }
        if new.agent_icons != old.agent_icons || new.bot_icons != old.bot_icons {
            // The marks are drawn again, as the shell has set (it does so before it tells the windows).
            cx.notify();
        }
        if new.plugins.enabled != old.plugins.enabled
            || new.plugins.disabled != old.plugins.disabled
            || crate::plugin_message::choice::chosen(new) != crate::plugin_message::choice::chosen(&old)
        {
            // The plugins that are code run in this window: what this computer turned on is started, and what it turned off is stopped (b2711). The one that was chosen to draw the messages of Threads is
            // worked out where the plugins run, so a change of the choice goes there too.
            self.luau_follow();
        }
        if new.this_mac_name != old.this_mac_name {
            // The heading of this Mac in the list of tabs is its name (`this_mac_label`): it is drawn again, and the Threads that say where they run
            // say it in the same word.
            let label = crate::sidebar::this_mac_label(&new.this_mac_name);
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_this_mac(&label, cx));
            }
            cx.notify();
        }
        if new.hide_private != old.hide_private {
            // The name of a tab and the line under a Thread say the mask, or what they said, from the next frame (`privacy`); the chip of a Thread's model reads the app's word, which the shell set.
            cx.notify();
        }
        if new.ui_font != old.ui_font {
            // The words of every window of the app are drawn in the family that the library's theme names; it does nothing where the shell has said it already. The panes and the code name their own.
            crate::theme::set_window_font(&new.ui_font, cx);
            cx.notify();
        }
        if new.limits_left != old.limits_left {
            // The bars of a plan are drawn again from the next frame: what is left, or what is used (`limits::showing_left`).
            crate::limits::set_showing_left(new.limits_left);
            cx.notify();
        }
        if new.pane_style != old.pane_style {
            // The head of every pane, in every window, is drawn at the height and padding of the style from the next frame (`design::pane_head`).
            crate::design::set_pane_style(new.pane_style);
            cx.notify();
        }
        if new.pane_head != old.pane_head {
            // The heads are drawn as the setting says from the next frame (`pane_head_shows.rs`); what a hand brought back under the old word is put back.
            self.head_revealed.clear();
            cx.notify();
        }
        if new.pane_surface != old.pane_surface || new.sheet_lines != old.sheet_lines || new.sheet_line_tone != old.sheet_line_tone {
            // The panes of every tab stand as cards with a gutter between them, or on one sheet cut by lines (how far they run, what tone they are), from the next frame (`design::sheet`).
            crate::design::sheet::set_surface(new.pane_surface);
            cx.notify();
        }
        if new.activity_idle != old.activity_idle {
            // The list of what goes on keeps the tabs of programs, or lets them go (`idle_tabs.rs`); what was seen is forgotten with it.
            if !new.activity_idle {
                self.sidebar.idle.clear();
            }
            cx.notify();
        }
        if new.activity_each_process != old.activity_each_process {
            // The tabs that have several busy panes are listed with a line for each, or as one row (`each_rows.rs`).
            cx.notify();
        }
        if new.tab_icon_colour != old.tab_icon_colour {
            // The icons of the tabs show their colour as the rule says (`mark::colour_shows`).
            cx.notify();
        }
        if new.tab_icon_tint != old.tab_icon_tint {
            // The pictures on the tab icons are drawn in the colour the tint says, or in their own, from the next frame (`widgets::card_painted`; the shell has set it).
            cx.notify();
        }
        if new.tab_icon_count != old.tab_icon_count {
            // Every tab draws as many cards as the count says, from the next frame (`mark::stack::count`; the shell has set it), and the chip of a pinned tab is as wide as its stack.
            cx.notify();
        }
        if new.tabs_fill != old.tabs_fill {
            // The tabs of the strip stretch to share its room, or are as wide as their names need (`tabs::fill_width`).
            cx.notify();
        }
        if new.tab_numbers != old.tab_numbers {
            // Turned off, a hold that is on is let go of, and what it showed goes; turned on, the next press of Cmd starts one.
            self.sidebar.numbers.clear();
            cx.notify();
        }
        if new.tab_bounce != old.tab_bounce {
            // Turned off, a hop that is in the air ends at once; turned on, the next turn that ends in a tab behind begins one.
            self.sidebar.bounces.clear();
            cx.notify();
        }
        if new.tab_status != old.tab_status {
            // The tabs are drawn with the mark of how their agent stands, or with none, from the next frame (`notify::marks::keep_on_tab`; the shell has set it).
                cx.notify();
            }
        if new.tab_words() != old.tab_words() {
            // Turned off, a line that a tab says goes at once and the name is back; turned on, the next agent that starts to wait in a tab behind says its line (`tab_announce.rs`).
            self.announcing.clear();
            cx.notify();
        }
        if new.thread_background != old.thread_background {
            // An empty Thread has the field behind its room, or has not, from the next frame (`chat_ui::glyph_field`; the shell has set it).
            cx.notify();
        }
        if new.shell_icons != old.shell_icons {
            // The panes that have no agent are drawn as their program, or as one quiet prompt (`mark::head_tile`; the shell has set it).
            cx.notify();
        }
        if new.file_icons != old.file_icons {
            // The icons of the Files tree and the rows of the Changes list are drawn from this key as the frame is made (`file_icon_colour`).
            cx.notify();
        }
        if new.show_ignored_files != old.show_ignored_files {
            // The Files panel lists what git leaves out, or stops: its open folders are read again with the choice (`show_ignored_changed`).
            self.show_ignored_changed(cx);
        }
        if (new.font.size - old.font.size).abs() > f32::EPSILON {
            self.default_font_size = new.font.size.clamp(FONT_MIN, FONT_MAX);
            self.set_font_size(self.default_font_size, cx);
        }
        if new.font.family != old.font.family
            || new.font.line_height != old.font.line_height
            || new.font.ligatures != old.font.ligatures
            || new.font.weight != old.font.weight
            || new.font.style != old.font.style
            || new.font.force_styles != old.font.force_styles
            || new.font.fallback != old.font.fallback
            || new.font.cell_width != old.font.cell_width
            || new.font.thicken != old.font.thicken
            || new.font.thin != old.font.thin
            || new.font.stroke_weight != old.font.stroke_weight
            || new.font.bold_italic != old.font.bold_italic
        {
            // Every pane is drawn again in what the settings say now, with no restart.
            let family = SharedString::from(new.font.family.clone());
            let look = crate::termfont::Look::of(&new.font, crate::termfont::installed(cx));
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.font_family = family.clone();
                    view.look = look.clone();
                    cx.notify();
                });
            }
        }
        if new.terminal.option_as_meta != old.terminal.option_as_meta
            || new.terminal.option() != old.terminal.option()
            || new.terminal.copy_on_select != old.terminal.copy_on_select
            || new.terminal.copy_flash != old.terminal.copy_flash
            || new.terminal.force_palette != old.terminal.force_palette
            || new.terminal.terminal_min_contrast != old.terminal.terminal_min_contrast
            || new.terminal.paste_confirm != old.terminal.paste_confirm
            || new.terminal.scroll_speed != old.terminal.scroll_speed
            || new.terminal.smooth_scroll != old.terminal.smooth_scroll
            || new.terminal.overscroll != old.terminal.overscroll
            || new.terminal.remote_echo != old.terminal.remote_echo
        {
            let (option_as_meta, copy_on_select, min_contrast, paste_confirm) = (
                new.terminal.option_as_meta,
                new.terminal.copy_on_select,
                new.terminal.terminal_min_contrast,
                new.terminal.paste_confirm,
            );
            let (wheel_speed, smooth_scroll, overscroll) = (new.terminal.scroll_speed, new.terminal.smooth_scroll, new.terminal.overscroll);
            let remote_echo = new.terminal.remote_echo;
            let option_key = new.terminal.option();
            let flash_copies = new.terminal.copy_flash;
            let force_palette = new.terminal.force_palette;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.option_as_meta = option_as_meta;
                    view.option_key = option_key;
                    view.flash_copies = flash_copies;
                    view.force_palette = force_palette;
                    view.copy_on_select = copy_on_select;
                    view.min_contrast = min_contrast;
                    view.paste_confirm = paste_confirm;
                    view.set_scrolling(wheel_speed, smooth_scroll, overscroll);
                    view.set_remote_echo(remote_echo, cx);
                    cx.notify();
                });
            }
        }
        if new.terminal.tab_title != old.terminal.tab_title {
            // The tabs and the heads of the panes are named as the settings say now, with no restart. The workspace is drawn again by the
            // notify below, and names every tab from `Terminal::heading` as it draws.
            let tab_title = new.terminal.tab_title;
            for pane in self.panes.values() {
                pane.terminal.update(cx, |terminal, cx| {
                    terminal.tab_title = tab_title;
                    cx.notify();
                });
            }
            cx.notify();
        }
        if new.terminal.smooth_resize != old.terminal.smooth_resize {
            // Whether a program is told each size that a drag passes, or only the one that stood still (b3500): from the next frame, with no restart. Each pane is drawn again, so that a size
            // that was held back when the setting went off is told at once.
            let smooth = new.terminal.smooth_resize;
            for pane in self.panes.values() {
                pane.terminal.update(cx, |terminal, _| terminal.set_smooth_resize(smooth));
                pane.view.update(cx, |_, cx| cx.notify());
            }
        }
        if new.terminal.grid_anchor != old.terminal.grid_anchor {
            // Where the text stands in a pane that is not a whole number of rows tall: the next frame draws the rows from there (b3505).
            let anchor = new.terminal.grid_anchor;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| view.set_anchor(anchor, cx));
            }
        }
        if (new.terminal.room_x(), new.terminal.room_y()) != (old.terminal.room_x(), old.terminal.room_y()) {
            // The room round the text is laid out by the window at the next frame; the strip of a block lives in what there is of it.
            let (padding, padding_y) = (new.terminal.room_x(), new.terminal.room_y());
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.set_padding(padding, cx);
                    view.set_padding_y(padding_y, cx);
                });
            }
            cx.notify();
        }
        if new.terminal.scrollbar != old.terminal.scrollbar {
            // The bar over the history of every pane is drawn as the settings say now, with no restart.
            let scrollbar = new.terminal.scrollbar;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| view.set_scrollbar(scrollbar, cx));
            }
        }
        if new.terminal.app_links != old.terminal.app_links {
            // A link to another program is answered as the settings say now, with no restart.
            let app_links = new.terminal.app_links;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.app_links = app_links;
                    cx.notify();
                });
            }
        }
        if new.terminal.web_links != old.terminal.web_links {
            // A web link goes where the settings say now, with no restart.
            let web_links = new.terminal.web_links;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, _| view.web_links = web_links);
            }
            // The words of a Thread hold links too: they ask the same question (b2674).
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, _| chat.set_web_links(web_links));
            }
        }
        if new.terminal.alt_click_moves_cursor != old.terminal.alt_click_moves_cursor {
            // An Option-click at a prompt moves the cursor of the line, or does not, from the next click on, with no restart (b3631).
            let alt_click = new.terminal.alt_click_moves_cursor;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, _| view.alt_click_moves_cursor = alt_click);
            }
        }
        if crate::config::LensDoors::of(&new.terminal) != crate::config::LensDoors::of(&old.terminal) {
            // The More list of every block is made again with the doors that the settings say now, with no restart.
            let doors = crate::config::LensDoors::of(&new.terminal);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| view.set_lenses(doors, cx));
            }
        }
        if crate::resize_look::ResizeLook::of(&new.terminal) != crate::resize_look::ResizeLook::of(&old.terminal) {
            // What a pane does while its size is dragged follows the settings at once: a pane that was holding a width or a last line lets go of it.
            let look = crate::resize_look::ResizeLook::of(&new.terminal);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| view.set_resize_look(look, cx));
            }
        }
        if crate::cursor_kit::Keys::of(&new.terminal) != crate::cursor_kit::Keys::of(&old.terminal) {
            // The cursor of every pane is drawn in what the settings say now, with no restart.
            let keys = crate::cursor_kit::Keys::of(&new.terminal);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.cursor.keys = keys;
                    cx.notify();
                });
            }
        }
        if crate::ground::Keys::of(&new.terminal) != crate::ground::Keys::of(&old.terminal) {
            // What the pane wears round a program's screen follows the settings at once: a pane that is no longer to match its program has its own
            // colour back in this frame, and one that is to match reads its program's screen at the next.
            let keys = crate::ground::Keys::of(&new.terminal);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.ground.set_keys(keys);
                    cx.notify();
                });
            }
            cx.notify();
        }
        if crate::selection_look::Keys::of(&new.terminal) != crate::selection_look::Keys::of(&old.terminal) {
            // A selection that is on the screen takes the new corners and colours in its next frame.
            let keys = crate::selection_look::Keys::of(&new.terminal);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.selection_look = keys;
                    cx.notify();
                });
            }
        }
        if new.project_roots != old.project_roots {
            // What is looked for in is what the config says now.
            self.projects.scanning = None;
            self.projects.scanned_at = None;
            self.scan_projects(cx);
        }
        if new.show_thoughts() != old.show_thoughts() {
            // Every open Thread has rows for its thoughts, or has none, as the switch says, with no restart.
            let shown = new.show_thoughts();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_thoughts_shown(shown, cx));
            }
        }
        if new.check_updates() != old.check_updates() {
            // Off: the mark and what was found go at once. On: the next start or manual check asks.
            self.update_switched(new.check_updates(), cx);
        }
        if new.update_channel() != old.update_channel() {
            // The look found on the other channel is let go; the next look asks this one.
            self.update_channel_switched(cx);
        }
        if new.downloads() != old.downloads() && new.check_updates() {
            // On: what is wanted starts now. Off: a download that waits is let go of, one that is under way ends.
            self.update_download_switched(new.downloads(), cx);
        }
        if new.install_updates && !old.install_updates {
            // On: an update that is whole, or ready, goes on at once where the window cannot be seen (`update_window.rs`). Turning the switch on is the person's own word, so a `Later` that held the start
            // back for this launch is let go of.
            self.update.later = false;
            self.update_auto(cx);
        }
        if new.search_threads_mb() != old.search_threads_mb() {
            // Off: nothing of what was said in the Threads is kept, here or on the disk. On, or another size: the next search reads again.
            if new.search_threads() {
                self.goto.words_stale();
            } else {
                self.forget_thread_words();
            }
            self.refresh_palette(cx);
        }
        if new.thread_calls() != old.thread_calls() {
            // Every open Thread sets the work of a turn as the choice says (a run of calls as one closed line, or a row for each), with no restart.
            let calls = new.thread_calls();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_calls(calls, cx));
            }
        }
        if new.task_budget() != old.task_budget() {
            // Every open Thread in a Task takes up what the Task may cost, and a Thread that is over the new number is stopped and asks, with no restart (`chat_ui/budget_guard.rs`).
            let dollars = new.task_budget();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_task_budget(dollars, cx));
            }
        }
        if new.hide_calls() != old.hide_calls() {
            // Every open Thread has rows for its calls, or has none of some, as the choice says, with no restart.
            let hide = new.hide_calls();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_hide_calls(hide, cx));
            }
        }
        if new.thread_width() != old.thread_width() || new.wrap_code() != old.wrap_code() {
            // Every open Thread lays its rows out by the new width and wrap, with no restart.
            let (width, wrap) = (new.thread_width(), new.wrap_code());
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_column_look(width, wrap, cx));
            }
        }
        if new.font.code_mono() != old.font.code_mono() || (new.font.code_size - old.font.code_size).abs() > f32::EPSILON {
            // The code of every open Thread is set in the family and at the size that the settings say, with no restart. The diffs and the previewed files of the side read
            // the config as the frame is made (`code_size`), so this window is drawn again.
            let mono = SharedString::from(new.font.code_mono().to_string());
            let percent = new.font.code_size;
            crate::code_look::set(percent);
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_code_look(mono.clone(), percent, cx));
            }
            cx.notify();
        }
        if new.thread_text() != old.thread_text() {
            // Every open Thread sets the agent's words a step smaller or larger and measures its rows again, with no restart.
            let step = new.thread_text();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_thread_text(step, cx));
            }
        }
        if new.send_with() != old.send_with() || new.send_while_working() != old.send_while_working() {
            // Every open Thread says its keys as the rows say and a press does as they say, with no restart.
            let (with, at_work) = (new.send_with(), new.send_while_working());
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_send_keys(with, at_work, cx));
            }
        }
        if new.queue_send_now() != old.queue_send_now() {
            // Every open Thread does with Send now on a message that waits as the row says, and its button says it, with no restart.
            let way = new.queue_send_now();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_queue_send(way, cx));
            }
        }
        if new.draw_visuals != old.draw_visuals {
            // A block of a visual in an open Thread turns into the page that it draws, or back into the code it was written as, with no restart.
            let on = new.draw_visuals;
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_draws_visuals(on, cx));
            }
        }
        if new.suggest_next() != old.suggest_next() {
            // The empty field of an open Thread offers the prediction of the next message, or does not, as the switch says, with no restart.
            let on = new.suggest_next();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_suggest_next(on, cx));
            }
        }
        if (new.sticky_prompt(), new.sticky_todos()) != (old.sticky_prompt(), old.sticky_todos()) {
            // The two cards at the top of an open Thread are drawn or left out as the switches say, with no restart.
            let (prompt, todos) = (new.sticky_prompt(), new.sticky_todos());
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_sticky_cards(prompt, todos, cx));
            }
        }
        if new.computer_card() != old.computer_card() {
            // The card of the windows that the agent looks at comes or goes in every open Thread with the switch, with no restart.
            let on = new.computer_card();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_computer_card(on, cx));
            }
        }
        if new.spell_check() != old.spell_check() {
            // The lines under the words that the system's dictionary calls wrong come or go in the field of every open Thread with the switch, with no restart.
            let on = new.spell_check();
            for chat in self.thread_views(cx) {
                chat.update(cx, |chat, cx| chat.set_spell_check(on, cx));
            }
        }
        if new.show_tips != old.show_tips {
            // The line of tips under the field of an empty Thread comes or goes in every open Thread with the switch, with no restart.
            self.tips_told(new.show_tips, cx);
        }
        if new.model_stars != old.model_stars {
            // A file that was edited by hand (or by another Cursio) is what the lists of models star from the next time they open.
            self.model_stars_pushed(cx);
        }
        if new.model_hidden != old.model_hidden {
            // What the settings leave out of the lists of models is what every Thread leaves out from now on, with no restart.
            self.model_hidden_pushed(cx);
        }
        if new.agent_start != old.agent_start {
            // What a new Thread of each agent starts with (the page of the agent in Settings, or the foot of another agent's tab) is what the menu of an open Thread says, with no restart.
            self.start_words_pushed(cx);
        }
        if new.terminal.suggest != old.terminal.suggest {
            let suggest = new.terminal.suggest;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.suggest = suggest;
                    cx.notify();
                });
            }
        }
        if new.terminal.command_blocks != old.terminal.command_blocks
            || new.terminal.transient_prompts != old.terminal.transient_prompts
            || new.terminal.notify_commands != old.terminal.notify_commands
            || new.finished_after_anywhere() != old.finished_after_anywhere()
        {
            let (command_blocks, transient_prompts, notify_commands) = (
                new.terminal.command_blocks,
                new.terminal.transient_prompts,
                new.terminal.notify_commands,
            );
            let told_after = crate::terminal::told_after_of(new.finished_after_anywhere());
            for pane in self.panes.values() {
                pane.terminal.update(cx, |terminal, cx| {
                    terminal.command_blocks = command_blocks;
                    terminal.transient_prompts = transient_prompts;
                    terminal.notify_commands = notify_commands;
                    terminal.told_after = told_after;
                    cx.notify();
                });
            }
        }
        if new.clipboard_osc52 != old.clipboard_osc52 {
            crate::terminal::clipboard_setting_is_now(new.clipboard_osc52);
        }
        if new.terminal.tab_menu != old.terminal.tab_menu {
            let tab_menu = new.terminal.tab_menu && (self.machine.is_none() || self.far.is_some());
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.tab_menu = tab_menu;
                    cx.notify();
                });
            }
        }
        if new.terminal.history_file != old.terminal.history_file || new.machines != old.machines {
            self.history.set_place(history_place(new, self.machine.as_deref()));
        }
        // A machine that was reached another way in the config is asked over a connection of its own again; one that was only watched, or not, keeps the one that it has.
        if new.machines != old.machines
            && let Some(name) = self.machine.clone()
        {
            let was = old.machines.iter().find(|known| known.name == name);
            let is = new.machines.iter().find(|known| known.name == name);
            if Self::far_is_stale(was, is) {
                // The connection that was made for the old way in is let go of, so that what still holds it (a question that was on its way) is not dialled at the host that the name left.
                self.channels_let_go();
                self.far = far_of(new, Some(&name));
                self.files.following = None;
                self.files.finding = None;
                self.files.reading_far = None;
                self.files.trouble = None;
                self.files.tree = None;
                // What the old host said of the changes is not believed of the one that has the name now: they are asked again at once, as when the person asks for the files again (`files_again`).
                self.files.card.ship.stale = true;
                self.files.card.ship.failed_at = None;
                let far = self.far.clone();
                let tab_menu = new.terminal.tab_menu && far.is_some();
                for pane in self.panes.values() {
                    pane.view.update(cx, |view, _| {
                        view.far = far.clone();
                        view.tab_menu = tab_menu;
                    });
                }
            }
        }
        if new.agents != old.agents
            || new.agent_programs != old.agent_programs
            || new.acp_agents != old.acp_agents
            || new.builtin_agents != old.builtin_agents
        {
            self.candidates = agents::candidates(new);
        }
        cx.notify();
    }

    /// The user picked light or dark: the other machines follow.
    pub(super) fn apply_theme(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        self.appearance_chosen = true;
        self.set_theme(appearance, window, cx);
        cx.emit(WorkspaceEvent::Appearance(appearance));
    }

    /// Another machine's was picked; this one follows. The side that counts is the one of the look this window KEEPS: while the picker, the settings or the sheet that edits a look only tries
    /// colours on it, what is worn can be of the other side, and the side that was picked elsewhere is the person's word for the look that Escape or Close would put back. A window whose
    /// tried colours happen to be of the side that was picked would otherwise leave that word unheard and go back, when the trying ends, to the side that was just left.
    pub fn sync_appearance(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        if self.look.kept_family(self.theme.appearance) != appearance {
            self.appearance_chosen = true;
            self.set_theme(appearance, window, cx);
        }
    }

    /// The person picks light or dark in this window as the key that switches them does (`apply_theme`): for the tests of the shell, which cannot reach it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn pick_side_for_test(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_theme(appearance, window, cx);
    }

    /// The family is changed, and with it the scheme: the one the family was last in.
    fn set_theme(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        let scheme = self.look.scheme_of(appearance);
        self.look.settle();
        self.set_scheme(scheme, window, cx);
        self.touch(cx);
    }

    // ---- what the window around it asks of it ------------------------------

    /// Gives the keyboard to the pane that had it.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
    }

    /// Whether this is the machine the window is showing.
    pub fn set_in_front(&mut self, in_front: bool, cx: &mut Context<Self>) {
        if self.in_front != in_front {
            self.in_front = in_front;
            cx.notify();
        }
    }

    /// The tab that a window puts back when its last tab is closed and it stays up (`Shell::emptied`: it is always at hand, or other computers are
    /// open), in the start folder: the very tab that the New Tab key makes (`open_first_tab`), so an empty Thread with the agent that a new Thread
    /// takes, and the Terminal, running `terminal_command`, where `new_tab = "terminal"` says so. It was a plain shell whatever `new_tab` said (b694):
    /// a person who closed the last tab and came back with the key found a prompt where every other New Tab gives a Thread.
    pub fn open_fresh_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_first_tab(start_directory(), window, cx);
    }

    /// The menu bar's New Tab, with the window brought forward: a tab of the kind that `new_tab` says (a Thread, unless it says `terminal`),
    /// in the start folder. Its Terminal is the tab that a window puts back (`open_fresh_tab`), which runs `terminal_command` as New Terminal does.
    #[cfg(any(not(windows), test))]
    pub fn open_new_tab_at_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.config.new_tab() {
            crate::config::NewTabOpens::Thread => {
                self.beginning_a_thread(|this| this.open_page_tab_in(start_directory(), window, cx));
            }
            crate::config::NewTabOpens::Terminal => self.open_fresh_tab(window, cx),
        }
    }

    /// Opens the palette at the machines.
    pub fn open_machine_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_none() {
            self.toggle_palette(window, cx);
        }
        if let Some(palette) = self.palette.clone() {
            palette.update(cx, |palette, cx| palette.type_text("machine", window, cx));
        }
    }

    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// How large the lines of a diff and of a previewed file are drawn: a point under the size of the panes, held to 10.5 to 14, and then the share that the person asked for
    /// (`font.code_size`; 100 per cent, which is 1, is what they always were).
    pub(super) fn code_size(&self) -> f32 {
        (self.font_size - 1.0).clamp(10.5, 14.0) * self.config.font.code_share()
    }

    /// How many panes here ask to be looked at, and agents that run outside Cursio.
    pub fn attention(&self) -> usize {
        self.panes.values().filter(|pane| pane.attention).count() + self.elsewhere_waiting()
    }

    /// Lets the chip of this machine know how many panes here ask to be
    /// looked at.
    pub(super) fn report_attention(&mut self, cx: &mut Context<Self>) {
        // The agents that are out in windows of their own are asked for a look here as in the tabs (`agent_window.rs`).
        let attention = self.attention() + self.moved_attention(cx);
        if attention == self.reported_attention {
            return;
        }
        self.reported_attention = attention;
        let name = match &self.machine {
            Some(name) => SharedString::from(name.clone()),
            None => self.machines.read(cx).chips[0].name.clone(),
        };
        self.machines
            .update(cx, |machines, cx| machines.set_attention(&name, attention, cx));
    }

    /// Ends the conversation with this machine's server; what runs there
    /// carries on.
    pub fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.session.close();
        self.channels_let_go();
    }
}

// The level of Cursio's tools for one agent, at the doors that start a Thread (`tools_for_line`). Declared here: a file of its own keeps the tests of this file apart from them.
#[cfg(all(test, feature = "offscreen"))]
#[path = "agent_tools_door_tests.rs"]
mod agent_tools_door_tests;

// What the settings give every open Thread reaches the view of an open side card too (b2958).
#[cfg(all(test, feature = "offscreen"))]
#[path = "side_settings_window_tests.rs"]
mod side_settings_window_tests;

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::super::door_tests::{quiet_workspace, tab_of};
    use super::super::popover_kit::window;
    use super::*;
    use gpui_kit::TestAppContext;

    /// The pane that shows the Thread.
    const THREAD: PaneId = 91;

    /// Whether the Thread of the pane offers the grey prediction of the next message (`ChatView::set_suggest_next`).
    fn suggests_next(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
        cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("the pane has a Thread").read(cx).suggests_next())
    }

    #[gpui_kit::test]
    fn the_switch_for_the_next_message_reaches_a_thread_that_is_open_and_no_other_setting_touches_it(cx: &mut TestAppContext) {
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[THREAD], "thread", window, cx);
            ws
        });
        // What a program that began a conversation would have told: the pane shows a Thread (its own session, so that no other test reads it).
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
            let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("suggest-switch-test-{THREAD}")) };
            terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
        });
        cx.run_until_parked();
        assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
        assert!(suggests_next(cx, &workspace), "a Thread offers the prediction unless the file says it does not");
        let start = cx.update(|cx| workspace.read(cx).config.clone());
        // The switch is turned off in the settings: the Thread that is open takes it up, with no restart.
        let off = Config { suggest_next: Some(false), ..start.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&off, cx)));
        assert!(!suggests_next(cx, &workspace), "the open Thread took the switch");
        // Another setting that is saved says nothing of the prediction: the Thread stays as the switch left it.
        let other = Config { show_thoughts: Some(false), ..off.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&other, cx)));
        assert!(!suggests_next(cx, &workspace), "a save of another switch did not put the prediction back");
        // The file says it is on, in as many words, or says nothing: the same.
        let on = Config { suggest_next: Some(true), ..other.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&on, cx)));
        assert!(suggests_next(cx, &workspace), "the open Thread took the switch back");
        let unsaid = Config { suggest_next: None, ..off.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&unsaid, cx)));
        assert!(suggests_next(cx, &workspace), "a file that says nothing is the same as on");
    }

    /// Whether the card of the message and the drawer of the to-dos stick to the top of the Thread of the pane (`ChatView::set_sticky_cards`).
    fn sticks(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (bool, bool) {
        cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("the pane has a Thread").read(cx).sticks())
    }

    #[gpui_kit::test]
    fn the_switches_for_the_cards_at_the_top_reach_a_thread_that_is_open_and_no_other_setting_touches_them(cx: &mut TestAppContext) {
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[THREAD], "thread", window, cx);
            ws
        });
        // What a program that began a conversation would have told: the pane shows a Thread (its own session, so that no other test reads it).
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
            let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("sticky-cards-test-{THREAD}")) };
            terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
        });
        cx.run_until_parked();
        assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
        assert_eq!(sticks(cx, &workspace), (true, true), "a Thread has both cards unless the file says it does not");
        let start = cx.update(|cx| workspace.read(cx).config.clone());
        // The first switch is turned off in the settings: the Thread that is open takes it up, with no restart, and the other card is as it was.
        let no_message = Config { sticky_prompt: Some(false), ..start.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&no_message, cx)));
        assert_eq!(sticks(cx, &workspace), (false, true), "the open Thread took the first switch and left the other as it was");
        let no_todos = Config { sticky_todos: Some(false), ..no_message.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&no_todos, cx)));
        assert_eq!(sticks(cx, &workspace), (false, false), "and then the second");
        // Another setting that is saved says nothing of the cards: the Thread stays as the switches left it.
        let other = Config { show_thoughts: Some(false), ..no_todos.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&other, cx)));
        assert_eq!(sticks(cx, &workspace), (false, false), "a save of another switch did not put the cards back");
        // The file says they are on, in as many words, or says nothing: the same.
        let on = Config { sticky_prompt: Some(true), sticky_todos: Some(true), ..other.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&on, cx)));
        assert_eq!(sticks(cx, &workspace), (true, true), "the open Thread took both back");
        let unsaid = Config { sticky_prompt: None, sticky_todos: None, ..no_todos.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&unsaid, cx)));
        assert_eq!(sticks(cx, &workspace), (true, true), "a file that says nothing is the same as on");
    }

    /// Whether the Thread of the pane draws the card of the windows that the agent looks at (`ChatView::set_computer_card`).
    fn shows_computer_card(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
        cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("the pane has a Thread").read(cx).shows_computer_card())
    }

    #[gpui_kit::test]
    fn the_switch_for_the_card_of_the_windows_reaches_a_thread_that_is_open_and_no_other_setting_touches_it(cx: &mut TestAppContext) {
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[THREAD], "thread", window, cx);
            ws
        });
        // What a program that began a conversation would have told: the pane shows a Thread (its own session, so that no other test reads it).
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
            let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("computer-card-switch-test-{THREAD}")) };
            terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
        });
        cx.run_until_parked();
        assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
        assert!(shows_computer_card(cx, &workspace), "a Thread has the card unless the file says it does not");
        let start = cx.update(|cx| workspace.read(cx).config.clone());
        // The switch is turned off in the settings: the Thread that is open takes it up, with no restart.
        let off = Config { computer_card: Some(false), ..start.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&off, cx)));
        assert!(!shows_computer_card(cx, &workspace), "the open Thread took the switch");
        // Another setting that is saved says nothing of the card: the Thread stays as the switch left it.
        let other = Config { show_thoughts: Some(false), ..off.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&other, cx)));
        assert!(!shows_computer_card(cx, &workspace), "a save of another switch did not put the card back");
        // The file says it is on, in as many words, or says nothing: the same.
        let on = Config { computer_card: Some(true), ..other.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&on, cx)));
        assert!(shows_computer_card(cx, &workspace), "the open Thread took the switch back");
        let unsaid = Config { computer_card: None, ..off.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&unsaid, cx)));
        assert!(shows_computer_card(cx, &workspace), "a file that says nothing is the same as on");
    }

    /// Whether the field of the Thread of the pane has the spell check (`ChatView::set_spell_check`).
    fn shows_spell_check(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
        cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("the pane has a Thread").read(cx).shows_spell_check())
    }

    #[gpui_kit::test]
    fn the_switch_for_the_spell_check_reaches_a_thread_that_is_open_and_no_other_setting_touches_it(cx: &mut TestAppContext) {
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[THREAD], "thread", window, cx);
            ws
        });
        // What a program that began a conversation would have told: the pane shows a Thread (its own session, so that no other test reads it).
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
            let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("spell-check-switch-test-{THREAD}")) };
            terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
        });
        cx.run_until_parked();
        assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
        assert!(!shows_spell_check(cx, &workspace), "a Thread has no spell check unless the file says it has");
        let start = cx.update(|cx| workspace.read(cx).config.clone());
        // The switch is turned on in the settings: the Thread that is open takes it up, with no restart.
        let on = Config { spell_check: Some(true), ..start.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&on, cx)));
        assert!(shows_spell_check(cx, &workspace), "the open Thread took the switch");
        // Another setting that is saved says nothing of the check: the Thread stays as the switch left it.
        let other = Config { show_thoughts: Some(false), ..on.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&other, cx)));
        assert!(shows_spell_check(cx, &workspace), "a save of another switch did not take the check away");
        // The file says it is off, in as many words, or says nothing: the same.
        let off = Config { spell_check: Some(false), ..other.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&off, cx)));
        assert!(!shows_spell_check(cx, &workspace), "the open Thread took the switch back");
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&on, cx)));
        let unsaid = Config { spell_check: None, ..off.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&unsaid, cx)));
        assert!(!shows_spell_check(cx, &workspace), "a file that says nothing is the same as off");
    }

    /// The step of the size of the agent's words in the Thread of the pane (`ChatView::set_thread_text`).
    fn text_step(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> crate::config::ThreadText {
        cx.update(|cx| workspace.read(cx).panes[&THREAD].chat.as_ref().expect("the pane has a Thread").read(cx).text_step())
    }

    #[gpui_kit::test]
    fn the_step_of_the_text_reaches_a_thread_that_is_open_and_no_other_setting_touches_it(cx: &mut TestAppContext) {
        use crate::config::ThreadText;
        let (_guard, _handle, workspace) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[THREAD], "thread", window, cx);
            ws
        });
        // What a program that began a conversation would have told: the pane shows a Thread (its own session, so that no other test reads it).
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
            let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("thread-text-test-{THREAD}")) };
            terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
        });
        cx.run_until_parked();
        assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
        assert_eq!(text_step(cx, &workspace), ThreadText::Normal, "a Thread has the size it always had unless the file says another");
        let start = cx.update(|cx| workspace.read(cx).config.clone());
        let large = Config { thread_text: Some(ThreadText::Large), ..start.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&large, cx)));
        assert_eq!(text_step(cx, &workspace), ThreadText::Large, "the open Thread took the step");
        // Another setting that is saved says nothing of the size: the Thread stays as the row left it.
        let other = Config { show_thoughts: Some(false), ..large.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&other, cx)));
        assert_eq!(text_step(cx, &workspace), ThreadText::Large, "a save of another switch did not put the size back");
        let small = Config { thread_text: Some(ThreadText::Small), ..other.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&small, cx)));
        assert_eq!(text_step(cx, &workspace), ThreadText::Small);
        let unsaid = Config { thread_text: None, ..small.clone() };
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&unsaid, cx)));
        assert_eq!(text_step(cx, &workspace), ThreadText::Normal, "a file that says nothing is Normal");
    }
}

/// What the window says when the layout could not be written: what failed and why, and what it costs.
pub(super) fn unsaved_layout_words(why: &str) -> String {
    tr_f!("Cursio could not save your tabs: {why}. They will not be there at the next start", why = why)
}

#[cfg(test)]
mod unsaved_layout_tests {
    use super::*;

    #[test]
    fn the_words_for_a_layout_that_could_not_be_written_say_why_and_what_it_costs() {
        assert_eq!(
            unsaved_layout_words("the disk is full"),
            "Cursio could not save your tabs: the disk is full. They will not be there at the next start"
        );
    }
}
