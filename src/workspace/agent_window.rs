//! An agent taken out of the window into a window of its own.
//!
//! The window that has the agent in a tab can give it up: the agent leaves the tab (the tab goes with it when it was the tab's only pane) and shows in a second window
//! of this process, a Thread or a terminal as it was. It MOVES: the agent's program, its session and its connection are the same, one place holds it at a time, and there
//! is never a second view of one session. Closing the second window, or `Move back to window` in it, puts the agent back as a tab of the window it came from, at the place its
//! tab stood, with the tabs that the person made in the second window after the others.
//!
//! The second window is a window like the first: the strip along its top drags it (the one that the first window has), its list of tabs, its project chip, its Sessions panel and the
//! panel of files and changes stand where the window is wide enough, and it opens as wide as the window it came from, wider where that one had the panel of files open and the new one
//! would have no room for it (`width_to_hold_the_panels`). Zen is a key there as it is in the first window, never a lock.
//!
//! The second window is a `Workspace` of its own on the SAME connection to the session server (`Session` is a handle that clones), so it starts no server and
//! reads no layout. It differs from the first window in what it does not do, each of which is a way the first one touches what a second must leave alone:
//!
//! - it does not write the layout file: `persist` is false for it (`Workspace::build`), which is what both writers of `state.json` ask (`touch` through `save_soon`, and
//!   `save_now` at a quit or a close, each through `layout_to_save`) and what makes it keep no closed tabs. The layout file is the first window's, and it saves the agent that
//!   is out in a window of its own as the tab it was, and the tabs of that window after the others (`tabs_with_moved`), so that a quit takes them home with the rest;
//! - it does not restore the panes the server kept (`Workspace::restore` would put every pane of the server in it as a tab), and it does not listen to the server's news
//!   (`Session::news` has one listener, and it is the first window's: the news of the agent's pane is told on to this window, `tell_agent_window`); it looks for quiet
//!   agents itself (`start_looking_for_quiet`);
//! - what it takes from the first window to look as that does is the width of the list, the panel of files and its width, the projects and the names of the sessions
//!   (`Setup::chrome`), which `persist` would leave at their defaults;
//! - it has a list of the computers of its own, so that what it says of how many panes ask for a look (`report_attention`) is not written over what the first window said; the
//!   first window counts the agent that is out when it says its own;
//! - it opens no `window.sock` (the door of the command line is opened once, in `app::run`) and starts no rail, hotkey or voice, which are the shell's, once for the process;
//! - what only the shell does (the settings, the notices, the inbox, a quit) is asked of the first window, through the workspace the agent came from (`Home`): an event
//!   that the agent's window cannot answer is told again by that workspace, which the shell hears.
//!
//! What a pane carries from one window to the other is the program's own entity (`Terminal`, the same in both), the names and the mark the pane had, and the name of its tab.
//! The views are made again by the window that takes the agent: the words in the Thread's field and the place it is read at go by the stores that the Thread already keeps them
//! in (`draft_save_now`, `reading_place`), and what waits for an answer is in the program's own log, which the new Thread reads.
//!
//! The lines of the menus take out an agent only (`can_move_to_window`), but the move itself is made for any pane: a tab that is torn out of the bar (`tab_tear.rs`) sends the pane in
//! front of it, a shell, a Thread or a Browser. A shell's program is held by the session server and goes on, not started again; a Browser is the Browser again in the new window, whose
//! page is that window's own (`Carried::browser`, `Seat::browser`).

use super::*;
use crate::app::Room;
use crate::chat_ui::reading_place;
use gpui_kit::{AnyWindowHandle, App, Bounds, Global, Pixels, WeakEntity, WindowBounds, WindowId};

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

/// Whether any window that holds an agent taken out of another is open. Then two windows have a look of their own, that one and the one it came from, and what either only tries on (the picker, the
/// editor of a scheme) is not to go into the one theme of the component library that both draw their menus, fields and warnings with (`Workspace::set_scheme`). The settings window is told apart
/// (`Workspace::library_is_shared_with_another_look`): it is dressed in the look of the first window, and in what the settings point at, but not in what the picker or the editor tries.
pub(crate) fn any_open(cx: &App) -> bool {
    cx.try_global::<AgentWindows>().is_some_and(|open| !open.0.is_empty())
}

/// The window of an agent that was opened last and is still open: the other window that a script's steps may be for (`harness::step_window`), as the settings window is.
pub(crate) fn newest_handle(cx: &App) -> Option<AnyWindowHandle> {
    let open = &cx.try_global::<AgentWindows>()?.0;
    cx.windows().into_iter().filter(|window| open.contains(&window.window_id())).max_by_key(|window| open.iter().position(|id| *id == window.window_id()))
}

/// How many windows the list of the windows of agents holds, whether they are open or not yet let go of: a window leaves the list when its view is released, so a count that stays above the
/// number of windows that are open is a view that something still holds (a test that gives an agent back many times reads it).
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn registered(cx: &App) -> usize {
    cx.try_global::<AgentWindows>().map_or(0, |open| open.0.len())
}

/// The windows of agents that are open, the oldest first, each with the pane it holds: what a script's `windows` step names (`harness/windows_step.rs`).
pub(crate) fn open_ones(cx: &App) -> Vec<(AnyWindowHandle, PaneId)> {
    let Some(open) = cx.try_global::<AgentWindows>() else { return Vec::new() };
    let windows = cx.windows();
    open.0
        .iter()
        .filter_map(|id| windows.iter().find(|window| window.window_id() == *id).copied())
        .filter_map(|handle| {
            let root = handle.downcast::<gpui_kit::base::Root>()?.read(cx).ok()?;
            let view = root.view().clone().downcast::<AgentWindow>().ok()?;
            Some((handle, view.read(cx).pane))
        })
        .collect()
}

/// What the red button of the newest window of an agent does, for a script (`closewindow agent`): the agent goes back to the window it came from, as a tab at the place its tab stood
/// and with the words in its field, and the window goes. Whether there was such a window.
pub(crate) fn give_back_newest(cx: &mut App) -> bool {
    let Some(handle) = newest_handle(cx) else { return false };
    handle
        .update(cx, |root, window, cx| {
            // The window's root is the library's `Root`, which holds the view of the agent (`theme::open_window`).
            let Some(this) = root.downcast::<gpui_kit::base::Root>().ok().and_then(|root| root.read(cx).view().clone().downcast::<AgentWindow>().ok()) else { return false };
            this.update(cx, |this, cx| this.give_back(window, cx));
            window.remove_window();
            true
        })
        .unwrap_or(false)
}

/// Where an agent that was taken out of a window is now, and where its tab stood: what the layout file saves it by, and what brings it back.
pub(in crate::workspace) struct Seat {
    /// The agent's pane.
    pub(in crate::workspace) pane: PaneId,
    /// Where its tab stood among all the tabs of the window with the tabs of the agents that are out counted as well (`place_among_all`), for the way back (`place_among_those_here`) and
    /// for the layout file. Counted among the tabs that were there when it went, it would be a place too early for an agent that went out after another one that stood before it.
    /// Tabs are opened, closed and moved while it is out, and a number that they do not touch drifts from the place it stood at: `sync_seats` works it out again from `behind` before it is used.
    pub(in crate::workspace) at: usize,
    /// The tabs of the window that stood before its place, in their order (the one right before it is the last), and those that stood after it (the one right after it is the first), the way
    /// `sync_seats` last found them: it stands after the nearest of the first that is still here, or before the nearest of the second where none of those is, so that a tab that is closed,
    /// opened or dragged elsewhere while it is out moves its place with the tabs and not away from them.
    behind: Vec<u64>,
    ahead: Vec<u64>,
    /// The window it is in, and the workspace of that window.
    pub(in crate::workspace) window: AnyWindowHandle,
    pub(in crate::workspace) workspace: WeakEntity<Workspace>,
    /// Whether the pane is the Browser: the layout file of the window it came from saves it as the Browser it is, and not as the shell that is under it (`browsers_saved`).
    pub(in crate::workspace) browser: bool,
}

/// What the window of an agent knows of the window the agent came from.
pub(in crate::workspace) struct Home {
    /// The workspace of that window: it tells again what the shell is to hear, and takes the agent back.
    pub(in crate::workspace) workspace: WeakEntity<Workspace>,
    pub(in crate::workspace) window: AnyWindowHandle,
    /// The workspace of the window of the agent itself, once it is made: told from the other windows of agents of the same home, which are looked in for a session that a pane holds, without
    /// reading this one (it is being updated when it asks).
    pub(in crate::workspace) own: Option<gpui_kit::EntityId>,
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
    /// Whether the pane was the Browser: the page is the window's own (`Workspace::browser`), so the window that takes the pane makes it the Browser again over the same terminal.
    browser: bool,
    /// What the tab it was in was called, the project it was kept with, and whether it was pinned.
    tab_name: Option<String>,
    kept_with: Option<PathBuf>,
    pinned: bool,
    /// What the window it leaves had for the card of the pane (`FactsState::kept_of`): what its agent said last and when that window saw it, its steps, the look at git of its
    /// project. None for a pane that no window has had.
    facts: Option<tab_facts::Kept>,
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
            browser: false,
            tab_name: None,
            kept_with: None,
            pinned: false,
            facts: None,
        }
    }

    /// The pane that a window lets go of, with what its tab said of it.
    fn from_pane(id: PaneId, pane: Pane, tab_name: Option<String>, kept_with: Option<PathBuf>, pinned: bool) -> Carried {
        Carried {
            id,
            terminal: pane.terminal,
            chat_shown: pane.chat_shown,
            own_name: pane.own_name,
            given_name: pane.given_name,
            mark: pane.mark,
            project: pane.project,
            page: pane.page,
            picture_told: pane.picture_told,
            browser: pane.browser.is_some(),
            tab_name,
            kept_with,
            pinned,
            facts: None,
        }
    }
}

/// What a window for an agent is made of: the look and the connection of the window the agent comes from, and where the new window goes.
pub(in crate::workspace) struct Setup {
    pub(in crate::workspace) scheme: &'static Scheme,
    pub(in crate::workspace) config: Config,
    pub(in crate::workspace) session: Session,
    pub(in crate::workspace) machine: Option<String>,
    /// The name of this Mac in the list of the computers that the new window has to itself.
    pub(in crate::workspace) this_mac: String,
    pub(in crate::workspace) font_size: f32,
    pub(in crate::workspace) bounds: Bounds<Pixels>,
    /// The screen that `bounds` is on, which the system is told as the first window tells it for its own place (`app::saved_place`): a Mac counts `bounds` from the corner of that
    /// screen and opens the window on the main one where none is named, and Windows checks the place of a new window against the main screen only, unless it is told which screen the
    /// place is on, and puts a window that does not fit there at a default place of the main one.
    pub(in crate::workspace) display: Option<gpui_kit::DisplayId>,
    pub(in crate::workspace) home: Home,
    /// What the first window keeps of how its chrome stands, that the new window begins with (`Workspace::chrome_for_a_window`): it is built as the first window is, with
    /// the width of its list, the panel of files, the projects and the sessions' names.
    pub(in crate::workspace) chrome: State,
}

/// How far the window of an agent stands from the one it came from, down and to the right, so that it is seen to be a second window.
const CASCADE: f32 = 28.0;

/// Where a window of an agent opens, from the window it comes from: as big as that one, a `CASCADE` down and to the right, and one more for each window of an agent that is
/// open already (`others`, not counting the one it comes from), so that a second window never stands exactly over the first, where it would look as if the first were gone.
/// `saved` is what the window would be restored to (`Window::window_bounds`) and `now` what it is (`Window::bounds`). For a window that fills the screen or its display `saved` is the
/// place it goes back to, a small one from the time it was windowed, and not the size it has: a new window of that size would stand small beside a full one, and so would be as
/// narrow as a phone. Such a window is measured as it is now, and the new one is a step less in both directions so that it stays on the screen.
pub(in crate::workspace) fn opening_bounds(saved: WindowBounds, now: Bounds<Pixels>, others: usize) -> Bounds<Pixels> {
    let step = gpui_kit::px(CASCADE * (others + 1) as f32);
    let (here, shrink) = match saved {
        WindowBounds::Windowed(bounds) => (bounds, gpui_kit::px(0.0)),
        WindowBounds::Maximized(_) | WindowBounds::Fullscreen(_) => (now, step),
    };
    Bounds::new(gpui_kit::point(here.origin.x + step, here.origin.y + step), gpui_kit::size(here.size.width - shrink, here.size.height - shrink))
}

/// `bounds` brought onto the display it opens on: moved left and up until it is inside `room` (what the display has but for its menu bar and its Dock), and made smaller only where
/// it is larger than that room. A window that opens wider than the one it came from (for the panel of files that was open there) or a step down and to the right of one that stood
/// at the edge would otherwise open partly off the screen, with the panel at the right of it where nobody can reach it.
pub(in crate::workspace) fn fit_on_display(bounds: Bounds<Pixels>, room: Bounds<Pixels>) -> Bounds<Pixels> {
    let width = bounds.size.width.min(room.size.width);
    let height = bounds.size.height.min(room.size.height);
    let left = bounds.origin.x.min(room.origin.x + room.size.width - width).max(room.origin.x);
    let top = bounds.origin.y.min(room.origin.y + room.size.height - height).max(room.origin.y);
    Bounds::new(gpui_kit::point(left, top), gpui_kit::size(width, height))
}

/// What `agent_setup` asks the system for, worked out in the system's count of places (`Room`), since it is given to the system in that count: `opening_bounds` from the window it comes from, as wide as the panels that are
/// open there need (`panels_need`, given the width the window would have, says how wide that is), and all of it in what the display has for windows (`room`), which a task bar at the top or at the left of the display does not
/// leave to the desktop's count. `saved` (`Window::window_bounds`) is in the system's count already, and `now` (`Window::bounds`) is the desktop's, moved into it before a window that fills its display is measured by it. Where no
/// display is known (`room` is none) the window stays where the step puts it.
pub(in crate::workspace) fn agent_bounds(saved: WindowBounds, now: Bounds<Pixels>, others: usize, panels_need: impl Fn(f32) -> f32, room: Option<Room>) -> Bounds<Pixels> {
    let now = room.map_or(now, |room| room.count(now));
    let here = opening_bounds(saved, now, others);
    // As wide as this window is, and wider where the panel of files is open here and the new window would have no room for it.
    let width = here.size.width.max(gpui_kit::px(panels_need(f32::from(here.size.width))));
    let bounds = Bounds::new(here.origin, gpui_kit::size(width, here.size.height));
    // And all of it on the display it opens on, which that width or the step may have taken it off.
    room.map_or(bounds, |room| fit_on_display(bounds, room.counted()))
}

/// Where the window of a torn-out tab has its top left corner (`tabs::tear::window_corner`), in the system's count of places (`Room`), as it is given to the system in it: the window it comes out of stands at `now`, in the
/// desktop's count (moved into the system's here), the pointer is at `pointer` in that window's own points, the new window is `size` big, and it is all inside what the display has for windows (`room`; none where no display is
/// known: it stays where the pointer puts it).
pub(in crate::workspace) fn tear_corner(now: Bounds<Pixels>, pointer: gpui_kit::Point<Pixels>, size: gpui_kit::Size<Pixels>, room: Option<Room>) -> gpui_kit::Point<Pixels> {
    let now = room.map_or(now, |room| room.count(now));
    let room = room.map(|room| room.counted()).map(|room| (f32::from(room.left()), f32::from(room.top()), f32::from(room.right()), f32::from(room.bottom())));
    let (left, top) = crate::tabs::tear::window_corner(
        (f32::from(now.origin.x), f32::from(now.origin.y)),
        (f32::from(pointer.x), f32::from(pointer.y)),
        (f32::from(size.width), f32::from(size.height)),
        room,
    );
    gpui_kit::point(gpui_kit::px(left), gpui_kit::px(top))
}

/// The view at the root of the window of an agent: the agent's workspace, and what a window does for itself (the system's buttons, the keys of the window), with what only the
/// first window can do asked of it.
pub(in crate::workspace) struct AgentWindow {
    workspace: Entity<Workspace>,
    /// The agent's pane.
    pane: PaneId,
    /// Whether the agent was given back or is gone, so that a window that goes after says nothing more of it.
    settled: bool,
    /// How many panes of this window asked for a look when the window it came from was last told.
    told_attention: usize,
    _events: Subscription,
    _attention: Subscription,
}

/// Opens the window of an agent: a second window of this process, dressed as the first is (`app::window_options`), with a workspace of its own that holds `carried` and
/// nothing else. Where the system will not make a window nothing is changed: the agent is given back, to stay where it was.
pub(in crate::workspace) fn open_agent_window(setup: Setup, carried: Carried, cx: &mut App) -> Result<(AnyWindowHandle, Entity<Workspace>), Box<Carried>> {
    let Setup { scheme, config, session, machine, this_mac, font_size, bounds, display, home, chrome } = setup;
    let options = crate::app::window_options(&config, WindowBounds::Windowed(bounds), display, true, true);
    let look = crate::theme::Theme::from_scheme(scheme);
    let behind = crate::backdrop::chosen(config.interface_style);
    let machines = cx.new(|_| Machines::new(this_mac, Vec::new()));
    let (id, terminal) = (carried.id, carried.terminal.clone());
    let (mut waiting, mut made) = (Some(carried), None);
    let opened = crate::theme::open_window(options, cx, |window, cx| {
        #[cfg(target_os = "macos")]
        crate::macos::prepare_window(window, scheme.family, look.tint);
        #[cfg(windows)]
        crate::backdrop::wear(window, behind, scheme.family == Appearance::Dark, look.tint);
        let _ = (&look, &behind);
        let carried = waiting.take().expect("the window is built once");
        let workspace = cx.new(|cx| Workspace::for_agent_window(scheme, config, session, machine, machines, font_size, home, &chrome, window, cx));
        // A window of the process that only tries colours on (the picker, the settings, the editor of a scheme) painted them on the library that this window draws its menus, fields and warnings with: it
        // goes back to the colours of this window, which are the look that is kept, before this window is drawn, and the window that tries goes on wearing what it tries.
        let saved = workspace.read(cx).theme;
        super::look::library_back_to_saved(&saved, cx);
        workspace.update(cx, |workspace, cx| {
            workspace.receive_pane(carried, None, window, cx);
        });
        made = Some(workspace.clone());
        cx.new(|cx| AgentWindow::new(workspace, id, window, cx))
    });
    match (opened, made) {
        (Ok((handle, _)), Some(workspace)) => Ok((handle, workspace)),
        // The system made no window: what was to go in it is given back, and it is the same program that the person had (its names and its mark are what a window that was
        // built and did not open would have had to lose).
        _ => Err(Box::new(waiting.unwrap_or_else(|| Carried::of(id, terminal)))),
    }
}

impl Workspace {
    /// The window of an agent: a window's model with no tab in it, that writes no layout and restores nothing, ready to be given the agent (`receive_pane`). Its chrome is
    /// the first window's: it begins with the widths and the lists of the layout that `chrome` is.
    #[allow(clippy::too_many_arguments)]
    fn for_agent_window(
        scheme: &'static Scheme,
        config: Config,
        session: Session,
        machine: Option<String>,
        machines: Entity<Machines>,
        font_size: f32,
        home: Home,
        chrome: &State,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut workspace = Self::build(scheme, config, session, chrome, false, machine, machines, window, cx);
        // The size of the letters is the first window's now, not the default that `build` starts from.
        workspace.font_size = font_size;
        // `build` takes these from a layout only where the window writes one (`persist`), and this window writes none: they are put in as the first window has them.
        workspace.sidebar = sidebar::SidebarState::new(chrome.sidebar_width, chrome.sidebar_activity)
            .with_right_width(chrome.sidebar_width_right)
            .with_past(!chrome.list_past_off);
        workspace.screen_first = chrome.screen_first;
        workspace.agent = Some(Home { own: Some(cx.entity_id()), ..home });
        workspace._subscriptions.extend(layouts::watch_display(window, cx));
        workspace.start_looking_for_quiet(window, cx);
        workspace
    }

    /// What the first window keeps of how its chrome stands, as a layout that a new window is built from: the width of the list, the panel of files and changes (open or not, how
    /// wide, the tree's width, the view the card shows), the projects with the agent each was last given, the names of the sessions and how the list of them is grouped, and the
    /// colours of the projects. The tabs, the closed tabs and the panes' own marks are not: the new window has the one agent it is given.
    fn chrome_for_a_window(&self) -> State {
        State {
            files: self.files.open,
            files_width: files_panel::Made::saved(self.files.width).1,
            files_ratio: files_panel::Made::saved(self.files.width).0,
            files_tree_width: self.files.tree_width.filter(|width| (width - TREE_WIDTH).abs() > 0.5),
            files_view: self.files.card.right_saved(),
            projects: self.projects.recents.list().to_vec(),
            project_agents: self.projects.agents.saved(),
            session_names: self.files.card.names.clone(),
            usage_month: self.files.card.usage_saved(),
            session_all: self.files.card.list_saved().0,
            session_chips: self.files.card.list_saved().1,
            session_groups: self.files.card.groups_saved(),
            session_rest: self.files.card.rest_saved(),
            screen_first: self.screen_first,
            sidebar_width: self.sidebar.width.filter(|width| (width - crate::sidebar::WIDTH).abs() > 0.5),
            sidebar_width_right: self.sidebar.width_right.filter(|width| (width - crate::sidebar::WIDTH).abs() > 0.5),
            sidebar_activity: self.sidebar.activity,
            list_past_off: !self.sidebar.past,
            project_colours: self.colours.saved(),
            side_card: self.files.side_card.get(),
            ..State::default()
        }
    }

    /// How wide a window for an agent is at the least, when this window is `here` wide: as wide as this one, and where the panel of files and changes is open here, wide enough for
    /// the list, the ground at the sides, the panes' least and the panel's least (`fit_docks_for`). A window made narrower than that has the panel open and no room for it, which says
    /// `No room for the files in a window this narrow` over a panel the person had. The list's column may differ at the wider width (it is put away below one), so it is asked twice.
    fn width_to_hold_the_panels(&self, here: f32) -> f32 {
        if !self.files.open {
            return here;
        }
        (0..2).fold(here, |width, _| {
            let list = self.list_edges(width).list();
            let margins = self.margins(width);
            let least = self.panes_least(width, width - list, margins);
            width.max(list + margins.across() + margins.between + PANEL_LEAST + least)
        })
    }

    /// What a window for an agent of this window is made of, given the window that this workspace is in: the new one stands where that one is, a little down and to the right.
    pub(in crate::workspace) fn agent_setup(&self, window: &Window, cx: &Context<Self>) -> Setup {
        let scheme = self.scheme_for_a_new_window();
        let out = cx.try_global::<AgentWindows>().map_or(0, |open| open.0.iter().filter(|id| **id != window.window_handle().window_id()).count());
        // The display it opens on, and what that has for windows in the system's count of places (`agent_bounds`). A window whose display is no longer among the ones there are (a monitor was
        // unplugged and the system has not yet said where the window went) is put on the main one, so that the new window is never fitted to a screen that is gone.
        let display = window.display(cx).or_else(|| cx.primary_display());
        let room = display.as_ref().map(|display| Room::of(&**display));
        let bounds = agent_bounds(window.window_bounds(), window.bounds(), out, |here| self.width_to_hold_the_panels(here), room);
        Setup {
            scheme,
            config: self.config.clone(),
            session: self.session.clone(),
            machine: self.machine.clone(),
            this_mac: self.machines.read(cx).chips[0].name.to_string(),
            font_size: self.font_size,
            bounds,
            // The screen is named on every system. A Mac counts the place of a window from the corner of the screen it is told to open on and opens it on the main screen where none is named,
            // so a window of an agent that was taken out of a window on another monitor would open on the main one at a place worked out for that other; Windows checks a place against the
            // main screen only unless it is told which one (`app::saved_place`).
            display: display.map(|display| display.id()),
            home: Home { workspace: cx.entity().downgrade(), window: window.window_handle(), own: None },
            chrome: self.chrome_for_a_window(),
        }
    }

    /// Takes a carried pane into this window as a tab of its own, at `at` among the tabs (the end where none is said or the place is gone), and brings it to the front. The
    /// program is the one the pane had: its views are made here, over the same terminal, and the Thread is made as it is for a pane that came from the server (`chat_changed`),
    /// which is where it takes its draft and its place back.
    pub(in crate::workspace) fn receive_pane(&mut self, carried: Carried, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let Carried { id, terminal, chat_shown, own_name, given_name, mark, project, page, picture_told, browser, tab_name, kept_with, pinned, facts } = carried;
        self.add_pane(id, terminal, window, cx);
        if let Some(kept) = facts {
            self.facts.take_kept(id, kept);
        }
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
        self.tabs.insert(place, Tab { id: tab, root: Node::Leaf(id), focused: id, name: tab_name, kept_with, pinned, zoomed: None });
        self.active = place;
        self.scroll_to_tab(place);
        if browser {
            // The page is this window's own, reached as any window reaches it; a window of a test that shows the Browser does not look for the person's own browser.
            #[cfg(all(test, feature = "offscreen"))]
            self.browser_being_reached();
            self.make_browser(id, window, cx);
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        id
    }

    /// Whether the pane `id` is an agent that this window can take out into a window of its own: one that runs here (a Thread, or an agent on its own screen) and is not the page of a new
    /// tab or a Browser. A plain shell is no agent, an agent that is out in a window already is not in this window's panes, and the window of an agent holds its agent and gives it
    /// back when it is closed: it does not pass it on. This is what the lines `Move to window` and the palette's ask before they are listed.
    pub(in crate::workspace) fn can_move_to_window(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.agent.is_none() && self.panes.get(&id).is_some_and(|pane| !pane.page && pane.browser.is_none()) && self.has_agent(id, cx)
    }

    /// Whether the pane `id` is an agent that this window, a window of an agent taken out of another, can give back to the window it came from, which is still there: the same
    /// panes that `can_move_to_window` lists in the window it began in. This is what the line `Move back to window` and the palette's ask before they are listed.
    pub(in crate::workspace) fn can_move_back_to_window(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.agent.as_ref().is_some_and(|home| home.workspace.upgrade().is_some())
            && self.panes.get(&id).is_some_and(|pane| !pane.page && pane.browser.is_none())
            && self.has_agent(id, cx)
    }

    /// The palette's `Move to window`: the agent in the pane that has the keyboard goes out into a window of its own. Over what is not an agent the window says so, as it does for any
    /// command that has nothing to work on; in the window of an agent, which already is one, the same command is the way back (`move_back_to_window`).
    pub(in crate::workspace) fn move_front_to_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        if self.can_move_back_to_window(id, cx) {
            self.move_back_to_window(cx);
        } else if self.agent.is_none() && self.can_move_to_window(id, cx) {
            self.move_pane_to_window(id, window, cx);
        } else {
            self.say_plain_here(tr!("Only an agent can be taken out into a window of its own").to_string(), cx);
        }
    }

    /// The way back: the window of an agent ends and gives the agent, with what else the window holds, to the window it came from (`AgentWindow::give_back`), where the agent's tab
    /// stands at the place it had. The window that holds this workspace is the one that does it, so the workspace says so and goes on.
    pub(in crate::workspace) fn move_back_to_window(&mut self, cx: &mut Context<Self>) {
        if self.agent.is_some() {
            cx.emit(WorkspaceEvent::BackHome);
        }
    }

    /// Takes the agent in pane `id` out of this window into a window of its own, and says whether it is in one afterwards: an agent that is out already is not taken out again, its
    /// window is brought to the front (one place holds a session). The agent's tab goes with it where it was the tab's only pane, and the tab that comes to the front is the one that
    /// closing it would bring.
    pub(in crate::workspace) fn move_pane_to_window(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.move_pane_to_window_at(id, None, window, cx)
    }

    /// The same, with the window centred on the pointer, which is at `at` in this window's points (a tab that is torn out, `tab_tear.rs`), its bar under the pointer, and all of it in what the display
    /// leaves for windows; where none is said it stands down and to the right of this one.
    pub(in crate::workspace) fn move_pane_to_window_at(&mut self, id: PaneId, at: Option<gpui_kit::Point<Pixels>>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.raise_agent_window(id, cx) {
            return true;
        }
        // The window of an agent holds its agent, and is where the way back is: a second move is this window brought to the front.
        if self.agent.is_some() {
            window.activate_window();
            return self.panes.contains_key(&id);
        }
        // A pane that is not in this window is not moved. Which panes may be is for the callers to say (`can_move_to_window` for the line of a menu, `can_tear` for a tab torn out).
        if !self.panes.contains_key(&id) {
            return false;
        }
        let mut setup = self.agent_setup(window, cx);
        if let Some(pointer) = at {
            // Counted from where this window stands now (one that fills the screen is not at the place that it goes back to), with the size that the new window is made at, inside what the display leaves
            // of itself for windows (not under its task bar): `tear_corner`, in the system's count of places as the rest of the window's bounds are (`Room`).
            let room = window.display(cx).or_else(|| cx.primary_display()).map(|display| Room::of(&*display));
            setup.bounds.origin = tear_corner(window.bounds(), pointer, setup.bounds.size, room);
        }
        // The places of the agents that are out are worked out from the tabs as they stand before this one leaves, which is when the place of the one that goes is told in the same count.
        self.sync_seats();
        let Some((carried, at)) = self.release_pane(id, window, cx) else {
            return false;
        };
        let browser = carried.browser;
        match open_agent_window(setup, carried, cx) {
            Ok((handle, workspace)) => {
                // The tabs that stand before its place now are the ones it stands after, whether its tab went with it or stays with the panes that are left in it.
                let behind = self.tabs.iter().take(at).map(|tab| tab.id).collect();
                let ahead = self.tabs.iter().skip(at).map(|tab| tab.id).collect();
                let at = self.place_among_all(at);
                self.moved.push(Seat { pane: id, at, behind, ahead, window: handle, workspace: workspace.downgrade(), browser });
                // The last tab that leaves is the last tab that closes, to the shell: it decides what a window with none shows.
                if self.tabs.is_empty() {
                    cx.emit(WorkspaceEvent::Emptied);
                }
                self.touch(cx);
                cx.notify();
                true
            }
            Err(carried) => {
                // The system would not make a window: the agent is where it was.
                self.receive_pane(*carried, Some(at), window, cx);
                self.say_here(tr!("Cursio could not open a window for this agent").to_string(), true, cx);
                false
            }
        }
    }

    /// Lets go of the pane `id` without ending its program, and gives what the pane carries with the place its tab had. The tab goes with it where it was the tab's only pane, and
    /// the tab that comes to the front is chosen as when a tab is closed by hand; a pane that stands beside others leaves the others as closing it would, and one that floats
    /// gives the keyboard back to the pane it floated over. It is not the closing of a tab: nothing is put in the list of the tabs that were closed, the program is not asked to
    /// end, and what the pane has on disk (the words in its field, the folder made for a Thread that said nothing) stays.
    pub(in crate::workspace) fn release_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<(Carried, usize)> {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, id))?;
        if !self.panes.contains_key(&id) {
            return None;
        }
        self.keep_thread_for_the_move(id, cx);
        // The window that takes the pane makes its views again over the same terminal, and the pause of a prompt bar of this window does not go along: the words are written now (`keep_prompt_words_of`).
        self.keep_prompt_words_of(id, cx);
        let tab_id = self.tabs[ix].id;
        let (tab_name, kept_with, pinned) = (self.tabs[ix].name.clone(), self.tabs[ix].kept_with.clone(), self.tabs[ix].pinned);
        if let Some(float) = self.float.get(tab_id, id).copied() {
            let tab = &self.tabs[ix];
            let owner = layout::keep_zoom(tab.zoomed, &tab.root).unwrap_or_else(|| self.float.owner(tab, &float));
            self.float.take(tab_id, id);
            if self.tabs[ix].focused == id {
                self.tabs[ix].focused = owner;
            }
        } else {
            self.dock_beside_last(ix, id);
            let order = self.tabs[ix].root.leaves();
            let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
            match root.remove(id) {
                Some(rest) => {
                    let tab = &mut self.tabs[ix];
                    tab.root = rest;
                    tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
                    if tab.focused == id {
                        let remaining = tab.root.leaves();
                        tab.focused = move_pane::focus_after(&order, id, &remaining, self.nav.trail.order()).unwrap_or(remaining[0]);
                    }
                }
                None => {
                    // The only pane of a tab is the tab: it goes, and the tab in front gives way to the tab the person came to it from, as when the tab's x is pressed.
                    let back_to = if ix == self.active { self.tab_to_return_to(ix) } else { None };
                    let removed = self.tabs.remove(ix);
                    self.goto.forget_tab(removed.id);
                    self.forget_gone_chosen();
                    self.float.forget_tab(removed.id);
                    if !self.tabs.is_empty() {
                        if let Some(at) = back_to.and_then(|back| self.tabs.iter().position(|tab| tab.id == back)) {
                            self.go_back_to(at);
                        } else if ix < self.active || self.active >= self.tabs.len() {
                            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                        }
                        self.keep_to_scope(ix);
                    }
                }
            }
        }
        // A pane whose agent sleeps takes the agent with it: the line that brings it back is typed before the pane goes (`wake_before_leaving`).
        self.wake_before_leaving(id, cx);
        let pane = self.panes.remove(&id)?;
        self.idle_pane_gone(id);
        let root = pane.project.as_ref().map(|found| found.worktree().to_path_buf());
        let mut carried = Carried::from_pane(id, pane, tab_name, kept_with, pinned);
        // The card of the pane in the window that takes it is made of what this window knows of it: it opens as this window's did.
        carried.facts = Some(self.facts.kept_of(id, root.as_deref()));
        if !self.tabs.is_empty() {
            self.focus_current(window, cx);
        }
        self.touch(cx);
        cx.notify();
        Some((carried, ix))
    }

    /// What the Thread of pane `id` keeps for the Thread that takes the agent up in another window: the words in its field are written where a Thread looks for them (by its
    /// session and by the number of its pane), and the place it is read at is kept by its session.
    fn keep_thread_for_the_move(&self, id: PaneId, cx: &App) {
        let Some(pane) = self.panes.get(&id) else { return };
        let Some(chat) = pane.chat.as_ref() else { return };
        chat.read(cx).draft_save_now(cx);
        let terminal = pane.terminal.read(cx);
        if let Some(session) = terminal.chat().and_then(|log| log.session.clone()) {
            reading_place::keep_for(&session, chat.read(cx).reading_place(cx), terminal.chat());
        }
    }

    /// The agent that was out in a window of its own comes back as a tab, at the place its tab stood.
    pub(in crate::workspace) fn take_back(&mut self, carried: Carried, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_seats();
        let seat = self.moved.iter().position(|seat| seat.pane == carried.id).map(|ix| self.moved.remove(ix));
        let at = seat.map(|seat| self.place_among_those_here(seat.at));
        self.receive_pane(carried, at, window, cx);
    }

    /// The place among all the tabs (`Seat::at`) of the tab that stands at `here` among the tabs that are in this window: the places of the agents that are out are left out of the count
    /// of the tabs here, so it is the `here`-th place that none of them has.
    fn place_among_all(&self, here: usize) -> usize {
        let mut out: Vec<usize> = self.moved.iter().map(|seat| seat.at).collect();
        out.sort_unstable();
        out.into_iter().fold(here, |place, at| if at <= place { place + 1 } else { place })
    }

    /// The place among the tabs that are in this window of the tab that stood at `place` among all of them (`Seat::at`): the agents that are out and stood before it are not here.
    fn place_among_those_here(&self, place: usize) -> usize {
        place.saturating_sub(self.moved.iter().filter(|seat| seat.at < place).count())
    }

    /// The place of each seat now, as `(among the tabs that are here, among all)`, in the order of `moved`. A seat stands after the nearest tab of those that stood before it that is still
    /// here; where none is, before the nearest of those that stood after it; where none of those is either, at the number of tabs that stood before it (as far as the tabs go). The tabs that
    /// were closed are not counted, the ones that were opened before it push it along, and a tab that was dragged elsewhere takes the seat with it only when it was the nearest. Seats with
    /// the same place here keep the order they had (their old `at`, which only ever says which of two stood before the other).
    fn rebased(&self) -> Vec<(usize, usize)> {
        let here: HashMap<u64, usize> = self.tabs.iter().enumerate().map(|(place, tab)| (tab.id, place)).collect();
        let among_here: Vec<usize> = self
            .moved
            .iter()
            .map(|seat| {
                let after = seat.behind.iter().rev().find_map(|id| here.get(id)).map(|place| place + 1);
                let before = seat.ahead.iter().find_map(|id| here.get(id)).copied();
                after.or(before).unwrap_or_else(|| seat.behind.len().min(self.tabs.len()))
            })
            .collect();
        let mut order: Vec<usize> = (0..self.moved.len()).collect();
        order.sort_by_key(|&seat| (among_here[seat], self.moved[seat].at));
        let mut places = vec![(0, 0); self.moved.len()];
        for (rank, seat) in order.into_iter().enumerate() {
            places[seat] = (among_here[seat], among_here[seat] + rank);
        }
        places
    }

    /// Puts the places of the seats (`rebased`) into them, with the tabs that stand before and after each of them now as the ones it stands between: called before a place is used to bring an agent back,
    /// to take another out or to give up a seat, so that the number is the place that the tabs say.
    fn sync_seats(&mut self) {
        let places = self.rebased();
        let tabs: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        for (seat, (here, at)) in self.moved.iter_mut().zip(places) {
            let here = here.min(tabs.len());
            seat.at = at;
            (seat.behind, seat.ahead) = (tabs[..here].to_vec(), tabs[here..].to_vec());
        }
    }

    /// The agent in pane `id` is not in a window of its own any more, and is nowhere (its program ended): its place in the layout is let go of, and the agents that stood after it stand
    /// one place nearer to the front among all the tabs.
    fn forget_seat(&mut self, id: PaneId, cx: &mut Context<Self>) {
        self.sync_seats();
        if let Some(ix) = self.moved.iter().position(|seat| seat.pane == id) {
            let gone = self.moved.remove(ix).at;
            for seat in self.moved.iter_mut().filter(|seat| seat.at > gone) {
                seat.at -= 1;
            }
        }
        self.touch(cx);
        cx.notify();
    }

    pub(in crate::workspace) fn has_moved_agents(&self) -> bool {
        !self.moved.is_empty()
    }

    /// Every pane of this window as the tabs stand, a float after the tiles of its tab: the order that the window of an agent hands its panes over in (`AgentWindow::give_back`).
    fn panes_in_order(&self) -> Vec<PaneId> {
        self.tabs.iter().flat_map(|tab| self.float.panes(tab)).collect()
    }

    /// A pane of the window that this one was made from is brought to the front there, and that window with it: what `reveal` does for a pane that is not here, in the window of an
    /// agent (`holder_of_session` says where a session is open, and a link of a Thread goes to it). Whether the pane is there. The window it came from is asked after this update, not in
    /// it: the two windows are never both in an update of one of them.
    pub(in crate::workspace) fn reveal_at_home(&self, id: PaneId, cx: &mut Context<Self>) -> bool {
        let Some((home, window)) = self.agent.as_ref().map(|home| (home.workspace.clone(), home.window)) else {
            return false;
        };
        if !home.upgrade().is_some_and(|home| home.read(cx).pane_can_be_shown(id)) {
            return false;
        }
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = home.update(cx, |home, cx| home.reveal(id, window, cx));
                window.activate_window();
            });
        });
        true
    }

    /// The tabs of the layout as they are saved, with each agent that is out in a window of its own put back as the tab it was, at the place its tab stood: the layout file of the
    /// window is where a restart finds them, and the agent that was out comes back with the others. The tabs that the person made in that window are not the agent's: they come after
    /// the others, in the order of the windows. `active` follows its tab where a tab is put in before it.
    pub(in crate::workspace) fn tabs_with_moved(&self, mut tabs: Vec<TabState>, mut active: usize, cx: &gpui_kit::App) -> (Vec<TabState>, usize) {
        let mut seats: Vec<(&Seat, usize)> = self.moved.iter().zip(self.rebased().into_iter().map(|(_, at)| at)).collect();
        seats.sort_by_key(|(_, at)| *at);
        let mut after = Vec::new();
        for (seat, at) in seats {
            let Some(workspace) = seat.workspace.upgrade() else {
                continue;
            };
            let mut there = workspace.read(cx).state(cx).tabs;
            if let Some(ix) = there.iter().position(|tab| node_holds(&tab.root, seat.pane)) {
                let tab = there.remove(ix);
                let had = tabs.len();
                let place = at.min(had);
                tabs.insert(place, tab);
                if had > 0 && place <= active {
                    active += 1;
                }
            }
            after.extend(there);
        }
        tabs.extend(after);
        (tabs, active)
    }

    /// The seat of the window of an agent that holds the pane `id`: the agent's own pane, or one that the person made in that window.
    fn seat_holding(&self, id: PaneId, cx: &gpui_kit::App) -> Option<&Seat> {
        self.moved.iter().find(|seat| seat.pane == id).or_else(|| {
            self.moved.iter().find(|seat| seat.workspace.upgrade().is_some_and(|workspace| workspace.read(cx).panes.contains_key(&id)))
        })
    }

    /// The workspaces of the windows that hold an agent taken out of this one, each once. Their panes are no part of this window's tabs, so what a question about ending counts (the sessions, the
    /// turns, the review comments that no prompt has taken) it counts there too: an agent that works in a window of its own ends with the app as one in a tab does.
    pub(crate) fn agent_window_workspaces(&self) -> Vec<Entity<Workspace>> {
        let mut found: Vec<Entity<Workspace>> = Vec::new();
        for workspace in self.moved.iter().filter_map(|seat| seat.workspace.upgrade()) {
            if !found.contains(&workspace) {
                found.push(workspace);
            }
        }
        found
    }

    /// Whether the pane `id` is open in a window of an agent that was taken out of this one (the agent's own pane, or one that the person made in that window): `reveal` brings that window
    /// to the front and not this one, so what asked for the pane is not to bring this window forward over it (`Shell::reveal_pane`).
    pub(crate) fn is_out_in_a_window(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.seat_holding(id, cx).is_some()
    }

    /// Takes the agent in pane `id` out into a window of its own, for the tests of the shell, and says the window that holds it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn take_out_for_test(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyWindowHandle> {
        self.move_pane_to_window(id, window, cx);
        self.moved.iter().find(|seat| seat.pane == id).map(|seat| seat.window)
    }

    /// Brings the window that holds the pane `id` to the front, with the pane's tab in front of the others of that window (a window that was given more tabs after the agent went out
    /// has the agent's behind another), and says whether there is one.
    pub(in crate::workspace) fn raise_agent_window(&self, id: PaneId, cx: &mut Context<Self>) -> bool {
        self.raise_agent_window_saying(id, None, cx)
    }

    /// `raise_agent_window`, and the window says `words` in that tab once it is in front. The window is asked after this update, not in it: the two windows are never both in an update of
    /// one of them (`reveal_at_home` asks the other way round the same), and the tab is brought in front before the words are said, so they stand in the tab that was asked for.
    pub(in crate::workspace) fn raise_agent_window_saying(&self, id: PaneId, words: Option<String>, cx: &mut Context<Self>) -> bool {
        let Some((window, there)) = self.seat_holding(id, cx).map(|seat| (seat.window, seat.workspace.clone())) else {
            return false;
        };
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = there.update(cx, |there, cx| {
                    if there.pane_can_be_shown(id) {
                        there.reveal(id, window, cx);
                    }
                    if let Some(words) = words {
                        there.say_plain_here(words, cx);
                    }
                });
                window.activate_window();
            });
        });
        true
    }

    /// Draws the windows that hold an agent each again: news that is about no pane (the workflow runs changed) is no one window's, and each of them shows what it says.
    pub(in crate::workspace) fn notify_agent_windows(&self, cx: &mut Context<Self>) {
        for seat in &self.moved {
            let _ = seat.workspace.update(cx, |_, cx| cx.notify());
        }
    }

    /// The settings changed (`old` to `new`): the windows that hold an agent of this window take them up as the windows of the shell do (`Shell::apply_config`). They are no part of the
    /// shell's list, so what the shell does not hand them they never hear: a look or a setting that was changed while an agent was out stood as it was there until the agent came back.
    pub(crate) fn follow_in_agent_windows(&self, old: &Config, new: &Config, cx: &mut Context<Self>) {
        for seat in &self.moved {
            let _ = seat.window.update(cx, |_, window, cx| {
                let _ = seat.workspace.update(cx, |workspace, cx| workspace.follow_config(old, new, window, cx));
            });
        }
    }

    /// The system turned light or dark: the windows that hold an agent of this window put on the look of that side as the shell's windows do (`Shell::system_look_is`), when they are in
    /// `auto`. Whether one of them changed its look.
    pub(crate) fn follow_system_in_agent_windows(&self, system: crate::theme::Appearance, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        for seat in &self.moved {
            let _ = seat.window.update(cx, |_, window, cx| {
                changed |= seat.workspace.update(cx, |workspace, cx| workspace.follow_system(system, window, cx)).unwrap_or(false);
            });
        }
        changed
    }

    /// What the shell tells each window of its list by walking the list, told to the windows that hold an agent of this window too. They are no part of that list, so such a push never reached
    /// them: the look read again, what the system says of transparency, the dots of the queue, the lock of the keyboard, a link to pick up, the memory, the side that was picked (light or dark),
    /// a look that the settings point at and a look that they pick each stood as it was in the window of an agent until the agent came back. `tell` is given each of the windows, with the
    /// workspace that is in it. What the shell tells of the size of the letters is not one of them (`set_font_size` hands it on itself), and neither is what it tells of the window being away
    /// (`Shell::tell_presence`): a window of an agent holds a clone of the connection of the window it came from, and the word that goes by one of them is the one that the server has for both.
    fn tell_agent_windows(&self, cx: &mut Context<Self>, mut tell: impl FnMut(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
        for seat in &self.moved {
            let _ = seat.window.update(cx, |_, window, cx| {
                let _ = seat.workspace.update(cx, |workspace, cx| tell(workspace, window, cx));
            });
        }
    }

    /// The folder of looks was read again (`Shell::schemes_woken`): the windows that hold an agent wear what the list says now.
    pub(crate) fn relook_agent_windows(&self, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, window, cx| workspace.relook(window, cx));
    }

    /// What the system says of transparency or contrast changed (`Shell::display_told`): the windows that hold an agent are dressed again.
    pub(crate) fn dress_agent_windows_again(&self, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, window, cx| workspace.dress_again(window, cx));
    }

    /// The queue of asks was put in order (`Shell::show_standings`): the dots of the tabs in the windows that hold an agent follow it.
    pub(crate) fn set_queue_view_in_agent_windows(&self, all: &std::collections::HashMap<crate::waiting::Key, crate::waiting::Standing>, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, _, cx| workspace.set_queue_view(all, cx));
    }

    /// Secure Keyboard Entry is on or off (`Shell::follow_secure_input`): the windows that hold an agent draw the lock as the others do.
    pub(crate) fn set_secure_input_in_agent_windows(&self, on: bool, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, _, cx| workspace.set_secure_input(on, cx));
    }

    /// A corrected word that a Thread asked to keep was written, or could not be (`Workspace::term_written`): the Threads of the windows that hold an agent are told as the ones here are, since what
    /// they asked for went by this window's shell and the answer comes back by it.
    pub(crate) fn term_written_in_agent_windows(&self, edit: &crate::config::voice_terms::TermEdit, problem: Option<&str>, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, _, cx| workspace.term_written(edit, problem, cx));
    }

    /// The window came to the front: a link that was lost while it was away is picked up for the windows that hold an agent too. How many of them had lost it.
    pub(crate) fn pick_up_lost_link_in_agent_windows(&self, cx: &mut Context<Self>) -> usize {
        let mut lost = 0;
        self.tell_agent_windows(cx, |workspace, _, cx| lost += usize::from(workspace.pick_up_lost_link(cx)));
        lost
    }

    /// The system says it is short of memory (`Shell::memory_told`): the windows that hold an agent let go of what the level lets go of, each in its own window. How many were told.
    pub(crate) fn let_go_of_memory_in_agent_windows(&self, level: crate::memory::pressure::Pressure, cx: &mut Context<Self>) -> usize {
        let mut told = 0;
        self.tell_agent_windows(cx, |workspace, window, cx| {
            workspace.let_go_of_memory(level, window, cx);
            told += 1;
        });
        told
    }

    /// The person picked light or dark in a window (`WorkspaceEvent::Appearance`): the windows that hold an agent of this window take the side as the windows of the shell's list do (`sync_appearance`).
    pub(crate) fn sync_appearance_in_agent_windows(&self, appearance: Appearance, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, window, cx| workspace.sync_appearance(appearance, window, cx));
    }

    /// A look was picked in the settings (`Pick::Theme`, `Shell::picks`): the windows that hold an agent wear it as the windows of the shell's list do (`choose_theme`). The settings that the file
    /// says now reach them too (`follow_in_agent_windows`), but only where the file changed: a pick of what the file already says (Auto, after a window was flipped by hand) is this one's.
    pub(crate) fn choose_theme_in_agent_windows(&self, choice: ThemeChoice, cx: &mut Context<Self>) {
        self.tell_agent_windows(cx, |workspace, window, cx| workspace.choose_theme(choice, window, cx));
    }

    /// What the settings say now, taken up by this window as the shell has its own windows take it: the options of the window (`apply_config`), and the look that is put on again with
    /// the window itself (the scheme, the style, the colours of the terminals, the contrast, the tint, the colours of a change, the glass).
    fn follow_config(&mut self, old: &Config, new: &Config, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_config(new, cx);
        if new.theme != old.theme {
            self.choose_theme(new.theme, window, cx);
        } else if new.theme == crate::config::ThemeChoice::Auto && new.theme_pair() != old.theme_pair() {
            let system = super::theme_pair::system_appearance(cx);
            self.follow_system(system, window, cx);
        }
        if new.interface_style != old.interface_style {
            self.set_interface_style(new.interface_style, window, cx);
        }
        let extended = |config: &Config| (config.terminal.extended_palette_for(true), config.terminal.extended_palette_for(false));
        if extended(new) != extended(old) {
            let (dark, light) = extended(new);
            self.set_extended_palettes(dark, light, window, cx);
        }
        if new.terminal.display_p3 != old.terminal.display_p3 {
            self.set_display_p3(new.terminal.display_p3, window, cx);
        }
        if new.text_contrast != old.text_contrast {
            self.set_text_contrast(new.text_contrast, window, cx);
        }
        if new.tint_with_theme != old.tint_with_theme {
            self.set_tint_with_theme(new.tint_with_theme, window, cx);
        }
        if new.diff_colours != old.diff_colours {
            self.set_diff_colours(new.diff_colours, window, cx);
        }
        if new.glass_amount != old.glass_amount {
            self.set_glass_amount(new.glass_amount, window, cx);
        }
    }

    /// The news of a pane that is in a window of its own is for that window, which has the pane: told there, and no longer this window's. A pane that appears because an agent of
    /// that window started it (a helper) is for that window too. Whether it was.
    pub(in crate::workspace) fn tell_agent_window(&mut self, news: &News, cx: &mut Context<Self>) -> bool {
        let (pane, parent) = match news {
            News::Appeared(info) => (info.id, info.parent),
            News::Named { pane, .. } | News::Manager { pane, .. } | News::TurnHold { pane, .. } | News::PluginCompose { pane, .. } | News::Tape { pane, .. } => (*pane, None),
            News::Gone(pane) | News::Refused(pane) | News::Feed(pane) | News::Parent(pane) | News::Closed(pane) | News::WakeMode(pane) => (*pane, None),
            News::BackFailed { manager, .. } => (*manager, None),
            News::Banner { pane: Some(pane), .. } => (*pane, None),
            _ => return false,
        };
        let Some(seat) = self.seat_holding(pane, cx).or_else(|| parent.and_then(|parent| self.seat_holding(parent, cx))) else {
            return false;
        };
        let (window, workspace, news) = (seat.window, seat.workspace.clone(), news.clone());
        let _ = window.update(cx, |_, window, cx| {
            let _ = workspace.update(cx, |workspace, cx| workspace.on_news(news, window, cx));
        });
        true
    }

    /// The pane of a window of an agent that is in `session` and has not ended, with the name of its tab: a session that a pane holds is not gone back to a second time, wherever the pane
    /// is (`holder_of_session`). Of the panes that one window holds, the first one by its number is told.
    /// `except` is the window that asks, which has checked its own panes already and is being updated: its workspace is not read.
    pub(in crate::workspace) fn moved_holder_of_session(&self, session: &str, except: Option<gpui_kit::EntityId>, cx: &gpui_kit::App) -> Option<crate::chat_states::Holder> {
        self.moved.iter().find_map(|seat| {
            if except == Some(seat.workspace.entity_id()) {
                return None;
            }
            let workspace = seat.workspace.upgrade()?;
            let workspace = workspace.read(cx);
            let (id, ix) = workspace
                .panes
                .iter()
                .filter(|(_, pane)| Self::session_at_work(pane.terminal.read(cx)) == Some(session))
                .filter_map(|(id, _)| Some((*id, workspace.tab_of_pane(*id)?)))
                .min()?;
            Some(crate::chat_states::Holder { pane: id, tab: workspace.tab_label(ix, cx).0 })
        })
    }

    /// The same for the panes of the window this one came from, asked in a window of an agent: the session of a pane of the first window is not gone back to a second time either, and
    /// the window says where it is (`reveal` brings that window to the front). So are the panes of the other windows of agents of that window: an agent that is out in one window is not
    /// started a second time from another.
    pub(in crate::workspace) fn home_holder_of_session(&self, session: &str, cx: &gpui_kit::App) -> Option<crate::chat_states::Holder> {
        let link = self.agent.as_ref()?;
        let home = link.workspace.upgrade()?;
        let home = home.read(cx);
        home.own_holder_of_session(PaneId::MAX, session, cx).or_else(|| home.moved_holder_of_session(session, link.own, cx))
    }

    /// How many panes of the windows of agents ask for a look: the first window counts them with its own, for the chip of the computer and the Dock.
    pub(in crate::workspace) fn moved_attention(&self, cx: &gpui_kit::App) -> usize {
        self.moved.iter().filter_map(|seat| seat.workspace.upgrade()).map(|workspace| workspace.read(cx).attention()).sum()
    }
}

impl AgentWindow {
    fn new(workspace: Entity<Workspace>, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = window.window_handle().window_id();
        cx.default_global::<AgentWindows>().0.push(id);
        // Whatever ends the window, it is no longer one that holds an agent.
        cx.on_release(move |_, cx| cx.default_global::<AgentWindows>().0.retain(|open| *open != id)).detach();
        let events = cx.subscribe_in(&workspace, window, |this, _, event: &WorkspaceEvent, window, cx| this.on_event(event, window, cx));
        let attention = cx.observe(&workspace, |this, workspace, cx| {
            let asking = workspace.read(cx).attention();
            this.tell_attention(asking, cx);
        });
        // The red button: the agent goes back before the window does. The key of the window and the command are asked the same way (`give_back`), after the question that the window asks
        // where it holds review comments that no prompt has taken (`may_go`): the window stays while that is asked.
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            if let Some(this) = this.upgrade() {
                return this.update(cx, |this, cx| {
                    let goes = this.may_go(cx);
                    if goes {
                        this.give_back(window, cx);
                    }
                    goes
                });
            }
            true
        });
        AgentWindow { workspace, pane, settled: false, told_attention: 0, _events: events, _attention: attention }
    }

    /// What the workspace of the window says: the last pane was closed and the window has nothing left to show, so it goes; anything else is for the shell, which the window the
    /// agent came from is in touch with.
    fn on_event(&mut self, event: &WorkspaceEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            WorkspaceEvent::Emptied => {
                // The agent is gone (its program ended or it was closed): the window it came from forgets its place, and there is nothing to give back.
                self.settled = true;
                self.keep_words(cx);
                self.put_the_look_back(window, cx);
                let (id, home) = (self.pane, self.workspace.read(cx).agent.as_ref().map(|home| home.workspace.clone()));
                if let Some(home) = home {
                    let _ = home.update(cx, |home, cx| home.forget_seat(id, cx));
                }
                window.remove_window();
            }
            // `Move back to window`: the window ends as its red button ends it, and the agent is in the tab it came from.
            WorkspaceEvent::BackHome => {
                if self.may_go(cx) {
                    self.give_back(window, cx);
                    window.remove_window();
                }
            }
            other => self.ask_home(other.clone(), cx),
        }
    }

    /// Whether the window may go now. The review comments of this window that no prompt has taken are held by it alone and go with it, so a way out that would drop them asks first
    /// (`Workspace::ask_before_dropping_comments`): the first press says how many go and the window stays, the same press again, after the time to read it, goes on.
    pub(in crate::workspace) fn may_go(&mut self, cx: &mut Context<Self>) -> bool {
        // Text that was changed in a file of this window and not saved goes with it as well, and is asked about first, in the same way (`Workspace::ask_before_dropping_texts`).
        let texts = self.workspace.read(cx).unsaved_texts();
        if texts > 0 && !self.workspace.update(cx, |workspace, cx| workspace.ask_before_dropping_texts(texts, None, cx)) {
            return false;
        }
        let waiting = self.workspace.read(cx).comments_waiting();
        waiting == 0 || self.workspace.update(cx, |workspace, cx| workspace.ask_before_dropping_comments(waiting, cx))
    }

    /// What was typed in the Changes panel of this window and no pause has written yet goes to its files before the window does: the pause is a task of the window's workspace, which is
    /// let go of with the window (`Workspace::typed_write`). The words of the agent's Thread are not asked here, they go with the agent (`give_back`).
    fn keep_words(&mut self, cx: &mut Context<Self>) {
        self.workspace.update(cx, |workspace, cx| workspace.typed_write(cx));
    }

    /// A look that the picker or the editor only tried in this window is put back before the window goes: the library has one theme for every window, and a window that went while it tried colours
    /// on would leave it in them for the windows that stay.
    fn put_the_look_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.update(cx, |workspace, cx| workspace.end_preview(window, cx));
    }

    /// The window is closing: the agent goes back to the window it came from as a tab, at the place its tab stood, with the words in its field and the place it is read at; the
    /// tabs that the person made in this window go with it, after the others. Asked by the red button, by the key of the window and by `Move back to window`; said once.
    fn give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.settled, true) {
            return;
        }
        self.keep_words(cx);
        self.put_the_look_back(window, cx);
        let id = self.pane;
        let Some((home, home_window)) = self.workspace.read(cx).agent.as_ref().map(|home| (home.workspace.clone(), home.window)) else {
            return;
        };
        // What was put away in this window comes out into its tabs first, so that nothing is left behind. A new tab's page that nobody answered is no agent of the person's: it ends
        // here with the Thread that is warm under it, as it does when its tab is closed. The others go as the tabs stand, and the agent last, so that it is the tab that is in front
        // when they are home.
        let panes = self.workspace.update(cx, |workspace, cx| {
            for parked in workspace.parked_panes.clone() {
                workspace.deal_back(parked, window, cx);
            }
            let pages: Vec<PaneId> = workspace.panes.iter().filter(|(_, pane)| pane.page).map(|(pane, _)| *pane).collect();
            for page in pages {
                workspace.drop_pane(page, cx);
            }
            let mut panes = workspace.panes_in_order();
            if let Some(at) = panes.iter().position(|pane| *pane == id) {
                let agent = panes.remove(at);
                panes.push(agent);
            }
            panes
        });
        let carried: Vec<Carried> = panes
            .into_iter()
            .filter_map(|pane| self.workspace.update(cx, |workspace, cx| workspace.release_pane(pane, window, cx)).map(|(carried, _)| carried))
            .collect();
        if carried.is_empty() {
            let _ = home.update(cx, |home, cx| home.forget_seat(id, cx));
            return;
        }
        // Where the window it came from is gone too, the agent is not given to anybody: the server still has the pane, and the layout file has its tab.
        let _ = home_window.update(cx, |_, home_window, cx| {
            let _ = home.update(cx, |home, cx| {
                for one in carried {
                    home.take_back(one, home_window, cx);
                }
                // The window that held no agent (it had ended) has no tab to put back: its place is let go of.
                home.forget_seat(id, cx);
            });
        });
    }

    /// How many panes of this window ask for a look, told to the window it came from, which counts them with its own.
    fn tell_attention(&mut self, asking: usize, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.told_attention, asking) == asking {
            return;
        }
        let Some(home) = self.workspace.read(cx).agent.as_ref().map(|home| home.workspace.clone()) else {
            return;
        };
        let _ = home.update(cx, |home, cx| home.report_attention(cx));
    }

    /// What only the shell does is asked of the window the agent came from: it tells the event again, as its own, and the shell hears it from there. The size of the letters is
    /// the one thing that window must take itself, since the shell hands that news to the other windows and not to the one it came from. A sheet that opens over that window is
    /// brought to the front with it.
    fn ask_home(&mut self, event: WorkspaceEvent, cx: &mut Context<Self>) {
        let Some((home, window)) = self.workspace.read(cx).agent.as_ref().map(|home| (home.workspace.clone(), home.window)) else {
            return;
        };
        let raise = shows_in_the_first_window(&event);
        let _ = home.update(cx, |home, cx| match event {
            WorkspaceEvent::FontSize(size) => home.apply_font_size(size, cx),
            event => cx.emit(event),
        });
        if raise {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    }
}

/// Whether the pane `pane` is a leaf of the saved layout of a tab: the tab that the agent is in, among the tabs of its window as they are saved (`tabs_with_moved`).
fn node_holds(node: &crate::config::NodeState, pane: PaneId) -> bool {
    match node {
        crate::config::NodeState::Leaf { pane: leaf, .. } => *leaf == pane,
        crate::config::NodeState::Split { first, second, .. } => node_holds(first, pane) || node_holds(second, pane),
    }
}

/// Whether the event shows something in the window that the shell is in (a page of the settings, the welcome, the inbox, a sheet, and the question that a quit or an end asks, which stands in
/// that window's pane): the window of an agent is not that window, so the person is taken to it to see what was asked for. Where it stayed behind, the first press would ask where nobody
/// looks, and the press after it would answer a question that nobody read.
fn shows_in_the_first_window(event: &WorkspaceEvent) -> bool {
    matches!(
        event,
        WorkspaceEvent::Quit
            | WorkspaceEvent::QuitAndEnd
            | WorkspaceEvent::Settings
            | WorkspaceEvent::Welcome
            | WorkspaceEvent::Inbox
            | WorkspaceEvent::AddComputer
            | WorkspaceEvent::Tools
            | WorkspaceEvent::AssistantNotifications
            | WorkspaceEvent::BringInAgents
            | WorkspaceEvent::TakeCursioOut
            | WorkspaceEvent::ScheduleRuns
            | WorkspaceEvent::WhileAway
            | WorkspaceEvent::ChatAgents
            | WorkspaceEvent::Schedules(_)
            | WorkspaceEvent::ScheduleDraft(_)
            | WorkspaceEvent::TeachAgents
            | WorkspaceEvent::OpenPlugins
            | WorkspaceEvent::Customize(..)
            | WorkspaceEvent::ChangeKeybinding(_)
            | WorkspaceEvent::AgentCatalogue
            | WorkspaceEvent::Subscriptions
            | WorkspaceEvent::AgentSettings(_)
            | WorkspaceEvent::OpenDiagnostics
            | WorkspaceEvent::ImportFromTerminal
            | WorkspaceEvent::OpenPermissions
            | WorkspaceEvent::SettingRow { .. }
            | WorkspaceEvent::Scene
            | WorkspaceEvent::ThreadThemeFile(_)
            | WorkspaceEvent::ReviewLook(_)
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
            .on_action(|_: &Zoom, window, _| crate::caption::zoom(window))
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| {
                if this.may_go(cx) {
                    this.give_back(window, cx);
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.ask_home(WorkspaceEvent::Settings, cx)))
            .on_action(cx.listener(|this, _: &OpenWelcome, _, cx| this.ask_home(WorkspaceEvent::Welcome, cx)))
            .on_action(cx.listener(|this, _: &OpenCustomize, _, cx| this.ask_home(WorkspaceEvent::Customize(None, None), cx)))
            .on_action(cx.listener(|this, _: &OpenDiagnostics, _, cx| this.ask_home(WorkspaceEvent::OpenDiagnostics, cx)))
            .on_action(cx.listener(|this, _: &QuitAndEndSessions, _, cx| this.ask_home(WorkspaceEvent::QuitAndEnd, cx)))
            .child(self.workspace.clone());
        crate::caption::wrap(content, theme, false, window)
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod drift_tests;
