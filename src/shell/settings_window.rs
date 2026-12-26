//! The settings as a window of their own (his A1148c, 2026-11-28, «отдельное окно настроек, как у Рекса»: Rex's settings are a window that stays where it is put while the work goes
//! on beside it, and ours was a card laid over the very window it changes, thrown away by any action that showed something in that window).
//!
//! The window is a second window of this process, dressed as the first is (`app::window_options`), and its root is the SAME `SettingsView` that was the card, so the pages, the search,
//! the keys and their tests are the view's. What the shell adds is here: making the window and the view, keeping where the window stood (in memory and in a file of its own, so
//! that it stands there the next time and the next run), raising it, and putting it away with what a person kept in it (`SettingsMemory`). One at a time.
//!
//! The sheet of Customize is not a page of the settings and stays what it was, a sheet over the window it edits (`Shell::customize`); it may be open beside the settings window.
//! What a settings action does to the settings window (every one of them used to put the card away) is the table of the twelve in the pack's `zone.md`: none closes it, each
//! brings the window it acts on forward.

use super::*;
use crate::app::Room;
use crate::config::{self, WindowState};
use crate::settings_ui::{self, SettingsMemory};
use gpui_kit::{AnyWindowHandle, Bounds, Global, Pixels, WindowBounds, WindowId, point, size};

/// The window of the settings while it is open: the window, the view that is its root, and what listens to the view.
pub(super) struct SettingsWindow {
    pub(super) handle: AnyWindowHandle,
    pub(super) view: Entity<SettingsView>,
    _events: Subscription,
    _moves: Subscription,
}

/// Which window is the settings window, for what is not the shell's: the quit rule of `app.rs` (a settings window never keeps Cursio running) and the scripted runs, which draw it
/// and press in it as they do in the first window (`harness.rs`).
#[derive(Default)]
struct Placed(Option<AnyWindowHandle>);

impl Global for Placed {}

/// Whether this window is the settings window.
pub(crate) fn is_settings(window: WindowId, cx: &App) -> bool {
    open_handle(cx).is_some_and(|handle| handle.window_id() == window)
}

/// The text of the settings file as it is now, empty where there is none: what the list of a visit's changes is told around a save (`Shell::write_changes`).
pub(super) fn file_text() -> String {
    crate::os_fs::read_text(&config::config_path()).unwrap_or_default()
}

thread_local! {
    /// The view of the settings whose event the shell is handling, while it does: a save made then is that view's own choice (or its Undo), and the view is told of it (`Shell::write_changes`).
    static ASKING: std::cell::RefCell<Option<Entity<SettingsView>>> = const { std::cell::RefCell::new(None) };
}

/// What `asking` hands back: when it goes, the view that was asking before is the one again.
pub(super) struct Asking(Option<Entity<SettingsView>>);

/// The shell begins to handle an event of this view of the settings.
pub(super) fn asking(view: &Entity<SettingsView>) -> Asking {
    Asking(ASKING.with(|asking| asking.replace(Some(view.clone()))))
}

impl Drop for Asking {
    fn drop(&mut self) {
        ASKING.with(|asking| *asking.borrow_mut() = self.0.take());
    }
}

/// The view whose event is being handled, if one is.
pub(super) fn asked() -> Option<Entity<SettingsView>> {
    ASKING.with(|asking| asking.borrow().clone())
}

/// The settings window, while it is open.
pub(crate) fn open_handle(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<Placed>().and_then(|placed| placed.0)
}

/// The name of the file that keeps where the window stood, in the state folder (`config::data_dir`): a file of its own, because the window's layout (`state.json`) is written by the
/// workspace of the first window and has no place for a second.
pub(crate) const FRAME_FILE: &str = "settings-window.json";

/// Where the window stood the last time it was put away, from the file. None where there is none, or where it cannot be read: the window opens in the middle then.
fn read_frame() -> Option<WindowState> {
    let text = std::fs::read_to_string(config::data_dir().join(FRAME_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keeps where the window stands, for the next run. A file that cannot be written is no reason to say anything: the window still opens where it stood in this run.
fn write_frame(frame: WindowState) {
    let Ok(text) = serde_json::to_string(&frame) else { return };
    let _ = crate::atomic_file::write(&config::data_dir().join(FRAME_FILE), text.as_bytes(), crate::atomic_file::PRIVATE);
}

/// How a window stands now, as the file keeps it.
fn frame_of(window: &Window) -> WindowState {
    let bounds = window.window_bounds().get_bounds();
    WindowState { x: f32::from(bounds.origin.x), y: f32::from(bounds.origin.y), width: f32::from(bounds.size.width), height: f32::from(bounds.size.height), maximized: false }
}

/// Where the window opens when no place of its own is kept: the size the card had, capped to the room the display has for windows, in the middle of the first window, which stands at `first` (`Window::bounds`, in the desktop's
/// count), and all of it in that room. It is worked out in the system's count of places (`Room`), as it is given to the system in it: a task bar at the top or at the left of the display moves the zero of that count, and
/// a window that was worked out in the desktop's would open the bar's thickness down and to the right, with its foot and its buttons past the display. Where no display is known (`room` is none) the first window's own
/// size is the room and nothing moves the window.
pub(super) fn opening_over(first: Bounds<Pixels>, room: Option<Room>) -> Bounds<Pixels> {
    let first = room.map_or(first, |room| room.count(first));
    let room = room.map(|room| room.counted());
    let (room_wide, room_high) = room.map_or((f32::from(first.size.width), f32::from(first.size.height)), |room| (f32::from(room.size.width), f32::from(room.size.height)));
    let (across, down) = settings_ui::opening_size(room_wide, room_high);
    let (mut x, mut y) = (f32::from(first.center().x) - across / 2.0, f32::from(first.center().y) - down / 2.0);
    if let Some(room) = room {
        let (left, top) = (f32::from(room.origin.x), f32::from(room.origin.y));
        x = x.clamp(left, (left + f32::from(room.size.width) - across).max(left));
        y = y.clamp(top, (top + f32::from(room.size.height) - down).max(top));
    }
    Bounds::new(point(px(x), px(y)), size(px(across), px(down)))
}

impl Shell {
    /// The settings window's view, while the window is open, for the tests (a script is given the window and the view together by `settings_target`).
    #[cfg(test)]
    pub fn settings_view(&self) -> Option<Entity<SettingsView>> {
        self.settings_window.as_ref().map(|open| open.view.clone())
    }

    /// Where the settings are for a script's step that types in them: the settings window and its view, else the sheet of Customize and the window it is over (`first`).
    pub fn settings_target(&self, first: AnyWindowHandle) -> Option<(AnyWindowHandle, Entity<SettingsView>)> {
        match &self.settings_window {
            Some(open) => Some((open.handle, open.view.clone())),
            None => self.customize.clone().map(|sheet| (first, sheet)),
        }
    }

    /// The sheet of Customize, while it is open over the window, for tests and scripts.
    pub fn customize_view(&self) -> Option<Entity<SettingsView>> {
        self.customize.clone()
    }

    /// Asks the settings window's view for something, in its own window (what a field of a page is made with is that window's, so the view is never updated with the first window's).
    /// None where the settings window is not open, or is being updated at this moment.
    pub(super) fn in_settings_window<R>(&self, cx: &mut App, then: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>) -> R) -> Option<R> {
        let open = self.settings_window.as_ref()?;
        let view = open.view.clone();
        open.handle.update(cx, |_, window, cx| view.update(cx, |view, cx| then(view, window, cx))).ok()
    }

    /// The Updates page of the settings window is told how the update from this window stands (`workspace/update_told.rs`), whenever the window says that something changed. The page keeps what it was told
    /// and draws only a change, so a window that changes all the time costs it a comparison; nothing is asked while the settings window is not open, which is told it when it opens (`make_settings`).
    pub(super) fn tell_the_update(&self, source: &Entity<Workspace>, cx: &mut Context<Self>) {
        if self.settings_window.is_none() {
            return;
        }
        let told = source.read(cx).update_told();
        self.in_settings_window(cx, |settings, _, cx| settings.update_inside(told, cx));
    }

    /// Opens the settings window (or brings the open one forward) and asks its view for one thing: the page, the row or the key that a door of the window names.
    pub(super) fn show_in_settings(&mut self, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>)) {
        self.open_settings(window, cx);
        self.in_settings_window(cx, then);
    }

    /// Opens the settings window; with it open already it comes forward with the keyboard in it. Its own key, pressed in it, puts it away (the view does that), so a press that
    /// reaches the shell is one made in another window.
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_window.is_some() {
            self.raise_settings_window(cx);
            return;
        }
        self.open_the_settings(None, window, cx);
    }

    /// Opens the settings on the Diagnostics page, with the keyboard in them (Rex Beta's `cmd+shift+,`, `client.diagnostics`). The window that is open is taken to the page, and
    /// asked again it asks again.
    pub fn open_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_in_settings(window, cx, |settings, window, cx| {
            settings.show_diagnostics(window, cx);
            settings.take_keyboard(window, cx);
        });
    }

    /// Opens the settings on the page `macOS permissions`, with the keyboard in them: the line of the first card that says what macOS may ask for opens it, and the card stays where it is.
    /// The other ways into the settings put the card away (`open_the_settings`) and the card is marked as read when it goes, so a line that took one of them would end the first run
    /// by a press on a sentence, with Continue never pressed: this one opens the window itself and leaves the card for Continue.
    pub fn open_permissions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_beside_the_card(window, cx, |settings, window, cx| {
            settings.show_permissions(window, cx);
            settings.take_keyboard(window, cx);
        });
    }

    /// Opens the settings on the Agents page, with every agent that Cursio knows of on it and the keyboard in them: the words `Settings, Agents` of a line of the first card press it. The card
    /// stays where it is, for Continue to end, as it does for `open_permissions`.
    pub fn open_agents_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_beside_the_card(window, cx, |settings, window, cx| {
            settings.show_agent_catalogue(window, cx);
            settings.take_keyboard(window, cx);
        });
    }

    /// Opens the settings window (or brings the open one forward) and asks its view for one thing, and leaves the first card where it is: the other ways into the settings put the card away
    /// (`open_the_settings`).
    fn open_settings_beside_the_card(&mut self, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>)) {
        if self.settings_window.is_some() {
            self.raise_settings_window(cx);
        } else {
            self.open_settings_window(window, cx);
            cx.notify();
        }
        self.in_settings_window(cx, then);
    }

    /// Opens Customize, the sheet of what the agents on this Mac can use (`build172_customize_one_place`): on the pill that is asked for and narrowed to an agent where one is
    /// named. It is the settings' own view with no pages beside it, over the window it edits. With the sheet open and the keyboard in it, the key that opens it puts it away; with
    /// the keyboard elsewhere the key gives it back; a pill or an agent that is asked for is shown at once.
    pub fn open_customize(&mut self, sort: Option<crate::vendors::customize::Kind>, agent: Option<crate::vendors::VendorId>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = &self.customize {
            let asked = sort.is_some() || agent.is_some();
            if sheet.read(cx).has_keyboard(window, cx) && !asked {
                self.close_customize(window, cx);
            } else {
                sheet.update(cx, |sheet, cx| {
                    if asked {
                        sheet.customize_show(sort.map(|sort| sort.slug()), agent.map(|id| id.spec().key), cx);
                    }
                    sheet.take_keyboard(window, cx);
                });
            }
            return;
        }
        self.open_the_settings(Some((sort, agent)), window, cx);
    }

    /// Opens the settings on the page of one agent, Agents with that agent picked: what the four doors of a Thread lead to (`/settings`, the row of the list under the field, the row of
    /// the head's menu and the row of the palette) and the line of the head's menu over an agent's own screen. The page is told which Thread is in front (it says `This Thread uses X`
    /// beside the file's value) and puts the agent first. A window that is open is kept and taken to the agent; the door asked again asks again: it does not close the page.
    pub fn open_agent_settings(&mut self, vendor: crate::vendors::VendorId, window: &mut Window, cx: &mut Context<Self>) {
        let fresh = self.settings_window.is_none();
        self.open_settings(window, cx);
        // What the Thread in front holds is what it began with: taken when the door is pressed. A window that was just made took it as it was made.
        let thread = self.workspace().and_then(|workspace| workspace.read(cx).front_thread(cx));
        let profile = self.workspace().and_then(|workspace| workspace.read(cx).front_profile(cx));
        let allowed = self.workspace().and_then(|workspace| workspace.read(cx).front_allowed(cx));
        self.in_settings_window(cx, |settings, window, cx| {
            if !fresh {
                settings.agent_page_thread(thread, cx);
                settings.agent_page_allowed(allowed, cx);
            }
            settings.show_agent(vendor, window, cx);
            settings.agent_page_profile(profile, cx);
        });
    }

    /// Brings the settings window to the front with the keyboard in it.
    pub(super) fn raise_settings_window(&self, cx: &mut App) {
        self.in_settings_window(cx, |settings, window, cx| {
            window.activate_window();
            settings.take_keyboard(window, cx);
        });
    }

    /// Makes the view of the settings, in the window that is to hold it: the settings with their pages (the window `window`), or (with the pill and the agent it was asked for) the sheet
    /// of Customize over the first window. What the shell knows is read here, once, so the two are made alike.
    pub(super) fn make_settings(
        &self,
        sheet: Option<(Option<crate::vendors::customize::Kind>, Option<crate::vendors::VendorId>)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<SettingsView> {
        let local = self.local();
        // What the question of the row `Session server` names is counted as the question opens, from this Mac's window, and whether Cursio opens again by itself decides what the row says it does.
        let (counted, opens_again) = (local.clone(), self.reopen.is_some());
        let (theme, choice, standing, updates, last_editor, server, running) = {
            let workspace = local.read(cx);
            // The settings window is a window beside the first and is made in the look that is kept, whatever the first only tries on (the picker, the editor of a scheme, a theme under review); the sheet
            // of Customize is over the first window and wears what that wears.
            let theme = if sheet.is_none() { workspace.kept_theme() } else { workspace.theme };
            (theme, workspace.theme_choice(), workspace.update_standing(), workspace.agent_update_said(), workspace.last_editor(), workspace.server_reader(), workspace.panes_running(cx))
        };
        // How the update from this window stands (`workspace/update_told.rs`), for the row of Cursio on the Updates page.
        let inside = local.read(cx).update_told();
        let config = self.config.clone();
        let trouble = self.problems();
        // Where the rail stands, for the picture on the Rail page.
        let (rail_side, rail_at) = (self.rail.side, self.rail.at);
        let (plugins, hosted, progress) = {
            let workspace = local.read(cx);
            (workspace.plugins().to_vec(), workspace.plugins_known(), workspace.plugin_progress().cloned())
        };
        // The project the front tab is in, for the pages with a setting that a project may say for itself (`This project`).
        let front = self.workspace().and_then(|workspace| workspace.read(cx).front_project());
        // The projects the window lists, for the fold `Your projects` of the Projects page: a name and a logo for each.
        let known = local.read(cx).known_projects();
        // The Thread in front, for the page of its agent: its rows say what the Thread uses beside what the agent's file says.
        let thread = self.workspace().and_then(|workspace| workspace.read(cx).front_thread(cx));
        // What that Thread was told to allow for its session, for the same page (`Allowed`).
        let allowed = self.workspace().and_then(|workspace| workspace.read(cx).front_allowed(cx));
        // Where the Subscriptions page reads what the agents used from: the projects of the window in front, here or on its Computer.
        let subscriptions = self.workspace().map(|workspace| workspace.read(cx).spend_source());
        // The Computer that the front tab runs on: what the sheet of Customize shows is this Mac's whichever it is, and says so.
        let computer = (self.active != 0).then(|| self.list[self.active].name.clone());
        // What a person kept of the settings when they were last put away: the sheet of Customize is made again as it was asked for and has none of it.
        let kept = if sheet.is_none() { self.settings_memory.clone() } else { None };
        cx.new(|cx| {
            let mut view = SettingsView::new(&config, theme, choice, window, cx);
            view.set_trouble(trouble, cx);
            view.set_rail_place(rail_side, rail_at, cx);
            view.set_plugins(plugins, hosted, cx);
            view.set_plugin_progress(progress, cx);
            view.set_project(front, cx);
            view.set_known_projects(known, window, cx);
            view.agent_page_thread(thread, cx);
            view.agent_page_allowed(allowed, cx);
            if let Some((source, month)) = subscriptions {
                view.set_subscriptions(source, month, cx);
            }
            view.set_last_editor(last_editor, cx);
            // What holds this Mac's panes: the row `Session server` of the Updates page is there where it is older than the window, or of another build, and offers to end it. And whether that server is turning into
            // this build in place, did, or would not: the row says it, and has no button while the server is on its way. The page reads both again each time it is drawn, for the wait for a server that says nothing runs out.
            view.follow_server(server, cx);
            // How many panes run: where a server outlives the window the same row says that `Quit` leaves them and what `Quit and End All Panes` does (b2275).
            view.set_panes_running(running, cx);
            view.count_what_ends(move |cx| counted.read(cx).at_stake_in_ending(cx));
            view.set_opens_again(opens_again, cx);
            view.update_inside(inside, cx);
            // The place on the page, the words of the search, the folds and `This project` as they were left: after the project in front is known, before the view is drawn.
            if let Some(kept) = &kept {
                view.restore(kept, window, cx);
            }
            if let Some((sort, agent)) = sheet {
                view.show_customize(sort, agent, window, cx);
                view.customize_set_computer(computer, cx);
            }
            // A download that waits or goes is only the window's to say; what the folder says, the page reads itself.
            if matches!(standing, crate::update_check::download::Standing::Waiting | crate::update_check::download::Standing::Going) {
                view.update_standing(standing, cx);
            }
            // What an update of an agent came to, when the window follows one: the row says it as soon as the page is opened (b918).
            if !updates.is_empty() {
                view.agent_updates(updates, cx);
            }
            view
        })
    }

    /// Opens the settings window, or (with the pill and the agent it was asked for) the sheet of Customize over the window.
    fn open_the_settings(&mut self, sheet: Option<(Option<crate::vendors::customize::Kind>, Option<crate::vendors::VendorId>)>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_welcome(window, cx);
        if sheet.is_some() {
            let view = self.make_settings(sheet, window, cx);
            self._customize_events = Some(cx.subscribe_in(&view, window, Self::on_settings));
            self.customize = Some(view);
            cx.notify();
            return;
        }
        self.open_settings_window(window, cx);
        cx.notify();
    }

    /// Makes the window: a second window dressed as the first, in the look of the first, where it stood last (or in the middle of the first), with the view in it. It opens in front
    /// and takes the keyboard. Where the system will not make a window nothing is opened and the log says so.
    fn open_settings_window(&mut self, main: &mut Window, cx: &mut Context<Self>) {
        // In the look that is kept: where the first window only tries colours on, they are not the look of this window, which is made beside it.
        let theme = self.local().read(cx).kept_theme();
        let (bounds, display) = self.settings_bounds(main, cx);
        let config = self.config.clone();
        let mut options = crate::app::window_options(&config, WindowBounds::Windowed(bounds), display, true, true);
        if let Some(titlebar) = options.titlebar.as_mut() {
            titlebar.title = Some(tr!("Settings").into());
            // The window's own buttons stand in the list's card, in the row that the card keeps for them (`settings_ui::LIGHTS_LEFT`, `LIGHTS_MIDDLE`). Those are design points, and the
            // system does not scale the buttons: where they stand is told in real points at the scale that the config names, as the first window's are (`app::window_options`).
            let (left, middle) = (crate::scale::lens_for(settings_ui::LIGHTS_LEFT, config.ui_scale), crate::scale::lens_for(settings_ui::LIGHTS_MIDDLE, config.ui_scale));
            titlebar.traffic_light_position = Some(point(px(left), px(middle - crate::sidebar::reveal::LightsSize::USUAL.height / 2.0)));
        }
        options.window_min_size = Some(size(px(settings_ui::MIN_WIDTH), px(settings_ui::MIN_HEIGHT)));
        let behind = crate::backdrop::chosen(config.interface_style);
        let opened = {
            let shell = &*self;
            crate::theme::open_window(options, cx, |new, cx| {
                #[cfg(target_os = "macos")]
                crate::macos::prepare_window(new, theme.appearance, theme.tint);
                #[cfg(windows)]
                crate::backdrop::wear(new, behind, theme.appearance == crate::theme::Appearance::Dark, theme.tint);
                let _ = (&behind, &theme);
                // Colours that the first window only tried on were painted on the library, which this window draws its menus, fields and warnings with: it goes back to the look that is kept before this
                // window is drawn, and the first window goes on wearing what it tries.
                Workspace::put_library_back_in(&theme, cx);
                shell.make_settings(None, new, cx)
            })
        };
        let (handle, view) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: the settings window could not be opened: {error}");
                return;
            }
        };
        let events = cx.subscribe_in(&view, main, Self::on_settings);
        // The window opens on the page it was left on, which no click went to: on the updates, with no answer there, the window looks again as it does for a click on that page.
        view.update(cx, |view, cx| view.look_again_if_here(cx));
        // The red button asks the view to put the window away, and the view says so to the shell (`SettingsEvent::Close`): the window is never closed from under its own state. The
        // asking is left to the next turn of the executor: this call is the question whether the window may close, and the answer to it is `no, I am doing it myself`, so the window
        // is not taken away from inside it (a platform that is asked again while its window goes is a platform that fails).
        let asked = view.downgrade();
        let shell = cx.entity().downgrade();
        let mut moves = None;
        let _ = handle.update(cx, |_, new, cx| {
            new.on_window_should_close(cx, move |_, cx| {
                let asked = asked.clone();
                cx.spawn(async move |cx| {
                    let _ = asked.update(cx, |view, cx| view.schedule_way_out(false, cx));
                })
                .detach();
                false
            });
            // Where the window stands is noted at each move and each resize, so that a window that goes with the program is kept where it was.
            moves = Some(view.update(cx, |_, own| {
                own.observe_window_bounds(new, move |_, window, cx| {
                    let frame = frame_of(window);
                    let _ = shell.update(cx, |shell, _| shell.settings_frame = Some(frame));
                })
            }));
            new.activate_window();
        });
        let Some(moves) = moves else { return };
        cx.set_global(Placed(Some(handle)));
        self.settings_window = Some(SettingsWindow { handle, view, _events: events, _moves: moves });
        if self.settings_frame.is_none() {
            let _ = handle.update(cx, |_, new, _| self.settings_frame = Some(frame_of(new)));
        }
    }

    /// Where the window opens: where it stood the last time (in this run, or the one before, when a screen that is there still shows it), else the size the card had, capped to the
    /// screen, in the middle of the first window. The place is kept whole in what the menu bar, the Dock or the task bar leaves of its screen, as the first window's is
    /// (`app::place_on_screens`), and the screen comes with it on every system: a Mac counts a place from the corner of the screen it is told to open on and opens the window on the main
    /// screen where none is named, and Windows takes a place for the main screen's unless the screen is named with it.
    pub(super) fn settings_bounds(&self, main: &Window, cx: &App) -> (Bounds<Pixels>, Option<gpui_kit::DisplayId>) {
        let least = (settings_ui::MIN_WIDTH, settings_ui::MIN_HEIGHT);
        let kept = self.settings_frame.or_else(|| (!self.scripted && !cfg!(test)).then(read_frame).flatten());
        if let Some(placed) = kept.and_then(|frame| crate::app::place_on_screens(frame, least, cx)) {
            return placed;
        }
        let screen = main.display(cx).or_else(|| cx.primary_display());
        let room = screen.as_ref().map(|display| Room::of(&**display));
        (opening_over(main.bounds(), room), screen.map(|display| display.id()))
    }

    /// Puts the settings window away with what a person kept in it (`SettingsMemory`) and where it stood, and gives the keyboard back to the pane that had it. False where no window
    /// was open.
    pub(super) fn close_settings_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.put_the_settings_away(window, cx) {
            return false;
        }
        // The first window comes back to the front with the keyboard in the pane that had it.
        window.activate_window();
        if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
        true
    }

    /// The window and what it kept: the memory of the page, the search and the folds (the next opening gives it to the view it makes), the place it stood, and the look that the pointer
    /// was on, to show it, which is not left on the window by the settings going away. False where no window was open. The first window is not touched, so that a window that is itself
    /// closing can ask for this (`closing`).
    pub(super) fn put_the_settings_away(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.settings_window.take() else { return false };
        // What was typed in a text area and not yet kept (the keyboard was still in it) is written when the window has gone: a window that is dropped says nothing of the keyboard leaving.
        let owed = open.view.read(cx).typed_picks(cx);
        // The visit is over: the list of what it changed goes with it, and is no part of what the next opening is given (`SettingsMemory`).
        open.view.update(cx, |view, cx| view.leave_visit(cx));
        if let Some(kept) = SettingsMemory::of(open.view.read(cx), cx) {
            self.settings_memory = Some(kept);
        }
        self.keep_settings_frame(&open, cx);
        cx.set_global(Placed(None));
        let handle = open.handle;
        drop(open);
        let _ = handle.update(cx, |_, settings, _| settings.remove_window());
        self.try_looks(None, window, cx);
        // A shortcut that was being recorded is not any more.
        self.pause_shortcuts(false, cx);
        if !owed.is_empty() {
            let _ = self.picks(&owed, window, cx);
        }
        true
    }

    /// Notes where the settings window stands now and writes it for the next run. A run that is scripted, and a test, leave no file.
    fn keep_settings_frame(&mut self, open: &SettingsWindow, cx: &mut App) {
        if let Ok(frame) = open.handle.update(cx, |_, window, _| frame_of(window)) {
            self.settings_frame = Some(frame);
        }
        if let Some(frame) = self.settings_frame
            && !self.scripted
            && !cfg!(test)
        {
            write_frame(frame);
        }
    }

    /// The settings window goes with the program, but where it stands is kept first (`quit`, `quit_and_end`).
    pub(super) fn note_settings_frame_for_quit(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.settings_window.take() else { return };
        self.keep_settings_frame(&open, cx);
        self.settings_window = Some(open);
    }

    /// The sheet of Customize is put away, and the keyboard goes back to the pane that had it. The sheet keeps nothing.
    pub(super) fn close_customize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.customize.take().is_none() {
            return;
        }
        self._customize_events = None;
        // A look that the pointer was on, to show it, is not left on the window by the sheet going away.
        self.try_looks(None, window, cx);
        self.pause_shortcuts(false, cx);
        if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    /// The window in front says where the Subscriptions page reads what the agents used from, and what its switch of the days was left at, when the settings are open.
    pub(super) fn subscriptions_into_settings(&self, cx: &mut Context<Self>) {
        let Some((source, month)) = self.workspace().map(|workspace| workspace.read(cx).spend_source()) else { return };
        self.in_settings_window(cx, |settings, _, cx| settings.set_subscriptions(source, month, cx));
    }

    /// The plugins of this Mac, as the server last said, are handed to the settings when they are open: the Plugins page shows them.
    pub(super) fn show_plugins_in_settings(&self, cx: &mut Context<Self>) {
        let (plugins, hosted, progress) = {
            let workspace = self.local().read(cx);
            (workspace.plugins().to_vec(), workspace.plugins_known(), workspace.plugin_progress().cloned())
        };
        self.in_settings_window(cx, |settings, _, cx| {
            settings.set_plugins(plugins, hosted, cx);
            settings.set_plugin_progress(progress, cx);
        });
    }
}
