//! An agent taken out of the window into a window of its own.
//!
//! The window that has the agent in a tab can give it up: the agent leaves the tab (the tab goes with it when it was the tab's only pane) and shows in a second window
//! of this process, a Thread or a terminal as it was. It MOVES: the agent's program, its session and its connection are the same, one place holds it at a time, and there
//! is never a second view of one session. Closing the second window puts the agent back as a tab of the window it came from.
//!
//! The second window is a `Workspace` of its own on the SAME connection to the session server (`Session` is a handle that clones), so it starts no server and
//! reads no layout. It differs from the first window in what it does not do, each of which is a way the first one touches what a second must leave alone:
//!
//! - it does not write the layout file: `persist` is false for it (`Workspace::build`), which is what both writers of `state.json` ask (`touch` through `save_soon`, and
//!   `save_now` at a quit or a close, each through `layout_to_save`) and what makes it keep no closed tabs. The layout file is the first window's, and it saves the agent that
//!   is out in a window of its own as the tab it was;
//! - it does not restore the panes the server kept (`Workspace::restore` would put every pane of the server in it as a tab), and it does not listen to the server's news
//!   (`Session::news` has one listener, and it is the first window's); it looks for quiet agents itself (`start_looking_for_quiet`);
//! - it has no list of tabs, no project chip, no Sessions panel and no panel beside the pane: it is in Zen mode for good (`Zen::locked`), so the window is the pane and its head;
//! - it opens no `window.sock` (the door of the command line is opened once, in `app::run`) and starts no rail, hotkey or voice, which are the shell's, once for the process;
//! - what only the shell does (the settings, the notices, the inbox, a quit) is asked of the first window, through the workspace the agent came from (`Home`): an event
//!   that the agent's window cannot answer is told again by that workspace, which the shell hears.

#[cfg(test)]
use super::*;
use gpui_kit::{App, Global, WindowId};

/// The windows of this app that hold an agent that was taken out of another one. The process does not go on for them alone: when the window they came from is closed they
/// go with it (`app::run`).
#[derive(Default)]
pub(crate) struct AgentWindows(Vec<WindowId>);

impl Global for AgentWindows {}

/// Starts the list of the windows of agents, empty. Called once, when the app starts.
pub(crate) fn install(cx: &mut App) {
    cx.set_global(AgentWindows::default());
}

/// Whether the window is one that holds an agent taken out of another.
pub(crate) fn is_agent(window: WindowId, cx: &App) -> bool {
    cx.try_global::<AgentWindows>().is_some_and(|open| open.0.contains(&window))
}

// Everything below has no caller outside the tests until the line `Move to window` of a row's menu and of the palette exists.
#[cfg(test)]
pub(in crate::workspace) use held::{Carried, Home, open_agent_window};

#[cfg(test)]
mod held {
    use super::*;
    use gpui_kit::{AnyWindowHandle, Bounds, Pixels, WeakEntity, WindowBounds};

    /// What the window of an agent knows of the window the agent came from.
    pub(in crate::workspace) struct Home {
        /// The workspace of that window: it tells again what the shell is to hear.
        pub(in crate::workspace) workspace: WeakEntity<Workspace>,
        pub(in crate::workspace) window: AnyWindowHandle,
    }

    /// A pane that is carried from one window to the other: the program's own entity, which is the same in both, and what the window it leaves says of it. The views of the pane
    /// (its screen, its Thread) belong to a window and are made again by the window that takes it; a draft and a place in the Thread's list go by the stores that the Thread already
    /// keeps them in (`ChatView::draft_save_now`, `reading_place`).
    pub(in crate::workspace) struct Carried {
        pub(in crate::workspace) id: PaneId,
        pub(in crate::workspace) terminal: Entity<Terminal>,
        chat_shown: bool,
        own_name: Option<String>,
        given_name: Option<String>,
        mark: Mark,
        project: Option<Found>,
        page: bool,
        picture_told: bool,
        /// What the tab it was in was called, and the project it was kept with.
        tab_name: Option<String>,
        kept_with: Option<PathBuf>,
    }

    impl Carried {
        /// A pane that no window has shown yet, over `terminal`.
        pub(in crate::workspace) fn of(id: PaneId, terminal: Entity<Terminal>) -> Carried {
            Carried {
                id,
                terminal,
                chat_shown: true,
                own_name: None,
                given_name: None,
                mark: Mark::default(),
                project: None,
                page: false,
                picture_told: false,
                tab_name: None,
                kept_with: None,
            }
        }
    }

    /// What a window for an agent is made of: the look and the connection of the window the agent comes from, and where the new window goes.
    pub(in crate::workspace) struct Setup {
        pub(in crate::workspace) scheme: &'static Scheme,
        pub(in crate::workspace) config: Config,
        pub(in crate::workspace) session: Session,
        pub(in crate::workspace) machine: Option<String>,
        pub(in crate::workspace) machines: Entity<Machines>,
        pub(in crate::workspace) font_size: f32,
        pub(in crate::workspace) bounds: Bounds<Pixels>,
        pub(in crate::workspace) home: Home,
    }

    /// How far the window of an agent stands from the one it came from, down and to the right, so that it is seen to be a second window.
    const CASCADE: f32 = 28.0;

    /// The view at the root of the window of an agent: the agent's workspace, and what a window does for itself (the system's buttons, the keys of the window), with what only the
    /// first window can do asked of it.
    pub(in crate::workspace) struct AgentWindow {
        workspace: Entity<Workspace>,
        _events: Subscription,
    }

    /// Opens the window of an agent: a second window of this process, dressed as the first is (`app::window_options`), with a workspace of its own that holds `carried` and
    /// nothing else. Where the system will not make a window, nothing is changed and the agent stays where it is.
    pub(in crate::workspace) fn open_agent_window(setup: Setup, carried: Carried, cx: &mut App) -> Option<(AnyWindowHandle, Entity<Workspace>)> {
        let Setup { scheme, config, session, machine, machines, font_size, bounds, home } = setup;
        let options = crate::app::window_options(&config, WindowBounds::Windowed(bounds), None, true, true);
        let look = crate::theme::Theme::from_scheme(scheme);
        let behind = crate::backdrop::chosen(config.interface_style);
        let mut made = None;
        let opened = crate::theme::open_window(options, cx, |window, cx| {
            #[cfg(target_os = "macos")]
            crate::macos::prepare_window(window, scheme.family, look.tint);
            #[cfg(windows)]
            crate::backdrop::wear(window, behind, scheme.family == Appearance::Dark, look.tint);
            let _ = (&look, &behind);
            let workspace = cx.new(|cx| Workspace::for_agent_window(scheme, config, session, machine, machines, font_size, home, window, cx));
            workspace.update(cx, |workspace, cx| {
                workspace.receive_pane(carried, None, window, cx);
            });
            made = Some(workspace.clone());
            cx.new(|cx| AgentWindow::new(workspace, window, cx))
        });
        let (handle, _) = opened.ok()?;
        Some((handle, made?))
    }

    impl Workspace {
        /// The window of an agent: a window's model with nothing in it, that writes no layout, restores nothing and is in Zen for good, ready to be given the agent (`receive_pane`).
        #[allow(clippy::too_many_arguments)]
        fn for_agent_window(
            scheme: &'static Scheme,
            config: Config,
            session: Session,
            machine: Option<String>,
            machines: Entity<Machines>,
            font_size: f32,
            home: Home,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> Self {
            let mut workspace = Self::build(scheme, config, session, &State::default(), false, machine, machines, window, cx);
            // The size of the letters is the first window's now, not the default that `build` starts from.
            workspace.font_size = font_size;
            workspace.zen = Some(zen::Zen::locked());
            workspace.agent = Some(home);
            workspace.start_looking_for_quiet(window, cx);
            workspace
        }

        /// What a window for an agent of this window is made of, given the window that this workspace is in: the new one stands where that one is, a little down and to the right.
        pub(in crate::workspace) fn agent_setup(&self, window: &Window, cx: &Context<Self>) -> Setup {
            let scheme = crate::theme::schemes::find(self.theme.scheme).unwrap_or_else(|| crate::theme::schemes::default_for(self.theme.appearance));
            let here = window.window_bounds().get_bounds();
            let bounds = Bounds::new(gpui_kit::point(here.origin.x + gpui_kit::px(CASCADE), here.origin.y + gpui_kit::px(CASCADE)), here.size);
            Setup {
                scheme,
                config: self.config.clone(),
                session: self.session.clone(),
                machine: self.machine.clone(),
                machines: self.machines.clone(),
                font_size: self.font_size,
                bounds,
                home: Home { workspace: cx.entity().downgrade(), window: window.window_handle() },
            }
        }

        /// Takes a carried pane into this window as a tab of its own, at `at` among the tabs (the end where none is said or the place is gone), and brings it to the front. The
        /// program is the one the pane had: its views are made here, over the same terminal, and the Thread is made as it is for a pane that came from the server (`chat_changed`),
        /// which is where it takes its draft and its place back.
        pub(in crate::workspace) fn receive_pane(&mut self, carried: Carried, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
            let Carried { id, terminal, chat_shown, own_name, given_name, mark, project, page, picture_told, tab_name, kept_with } = carried;
            self.add_pane(id, terminal, window, cx);
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat_shown = chat_shown;
                pane.own_name = own_name;
                pane.given_name = given_name;
                pane.mark = mark;
                pane.project = project;
                pane.page = page;
                pane.picture_told = picture_told;
            }
            self.chat_changed(id, window, cx);
            let tab = self.next_tab;
            self.next_tab += 1;
            let place = at.map_or(self.tabs.len(), |at| at.min(self.tabs.len()));
            self.tabs.insert(place, Tab { id: tab, root: Node::Leaf(id), focused: id, name: tab_name, kept_with, pinned: false, zoomed: None });
            self.active = place;
            self.scroll_to_tab(place);
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
            id
        }
    }

    impl AgentWindow {
        fn new(workspace: Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
            let id = window.window_handle().window_id();
            cx.default_global::<AgentWindows>().0.push(id);
            // Whatever ends the window, it is no longer one that holds an agent.
            cx.on_release(move |_, cx| cx.default_global::<AgentWindows>().0.retain(|open| *open != id)).detach();
            let events = cx.subscribe_in(&workspace, window, |this, _, event: &WorkspaceEvent, window, cx| this.on_event(event, window, cx));
            AgentWindow { workspace, _events: events }
        }

        /// What the workspace of the window says: the last pane was closed and the window has nothing left to show, so it goes; anything else is for the shell, which the window the
        /// agent came from is in touch with.
        fn on_event(&mut self, event: &WorkspaceEvent, window: &mut Window, cx: &mut Context<Self>) {
            match event {
                WorkspaceEvent::Emptied => window.remove_window(),
                other => self.ask_home(other.clone(), cx),
            }
        }

        /// What only the shell does is asked of the window the agent came from: it tells the event again, as its own, and the shell hears it from there. The size of the letters is
        /// the one thing that window must take itself, since the shell hands that news to the other windows and not to the one it came from. A sheet that opens over that window is
        /// brought to the front with it.
        fn ask_home(&mut self, event: WorkspaceEvent, cx: &mut Context<Self>) {
            let Some((home, window)) = self.workspace.read(cx).agent.as_ref().map(|home| (home.workspace.clone(), home.window)) else {
                return;
            };
            let raise = opens_a_sheet(&event);
            let _ = home.update(cx, |home, cx| match event {
                WorkspaceEvent::FontSize(size) => home.apply_font_size(size, cx),
                event => cx.emit(event),
            });
            if raise {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
        }
    }

    /// Whether the event opens something over the window that the shell is in (a page of the settings, the welcome, the inbox, a sheet): the window of an agent is not
    /// that window, so the person is taken to it to see what was asked for.
    fn opens_a_sheet(event: &WorkspaceEvent) -> bool {
        matches!(
            event,
            WorkspaceEvent::Settings
                | WorkspaceEvent::Welcome
                | WorkspaceEvent::Inbox
                | WorkspaceEvent::AddComputer
                | WorkspaceEvent::Tools
                | WorkspaceEvent::ScheduleRuns
                | WorkspaceEvent::ChatAgents
                | WorkspaceEvent::Schedules(_)
                | WorkspaceEvent::TeachAgents
                | WorkspaceEvent::OpenPlugins
                | WorkspaceEvent::Customize(..)
                | WorkspaceEvent::ChangeKeybinding(_)
                | WorkspaceEvent::OptionKey
                | WorkspaceEvent::CursorBlinkInterval
                | WorkspaceEvent::AgentCatalogue
                | WorkspaceEvent::Subscriptions
                | WorkspaceEvent::AgentSettings(_)
                | WorkspaceEvent::CursorStyle
                | WorkspaceEvent::OpenDiagnostics
                | WorkspaceEvent::ImportThemeFile
                | WorkspaceEvent::SettingRow { .. }
        )
    }

    impl Render for AgentWindow {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = self.workspace.read(cx).theme;
            // What the shell's window gives its own: the system's buttons, and the keys of the window. The keys of the panes and of the palette are the workspace's.
            let content = div()
                .size_full()
                .relative()
                .on_action(|_: &Minimize, window, _| window.minimize_window())
                .on_action(|_: &Zoom, window, _| window.zoom_window())
                .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
                .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
                .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.ask_home(WorkspaceEvent::Settings, cx)))
                .on_action(cx.listener(|this, _: &OpenWelcome, _, cx| this.ask_home(WorkspaceEvent::Welcome, cx)))
                .on_action(cx.listener(|this, _: &OpenCustomize, _, cx| this.ask_home(WorkspaceEvent::Customize(None, None), cx)))
                .on_action(cx.listener(|this, _: &OpenDiagnostics, _, cx| this.ask_home(WorkspaceEvent::OpenDiagnostics, cx)))
                .on_action(cx.listener(|this, _: &QuitAndEndSessions, _, cx| this.ask_home(WorkspaceEvent::QuitAndEnd, cx)))
                .child(self.workspace.clone());
            crate::caption::wrap(content, theme, false, window)
        }
    }
}
