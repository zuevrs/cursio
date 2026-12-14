//! The shell's side of the Quick Terminal (`quick_terminal` decides, `quick_terminal/host.rs` draws): ONE terminal in a panel that floats over whatever app is in front,
//! shown and put away by a key of its own, by the palette, or by a click elsewhere. The panel takes the keyboard and nothing else: Cursio's window does not come forward, and the
//! app the person was in stays in front.
//!
//! The shell that runs in it is its own: a session of its own inside this process, a login shell in the folder a new tab starts in. It is not a tab of the window, so no list, no
//! overview and no rail knows of it. It lives while the panel is put away, so what is on its screen is there at the next show, and it ends with the panel's last word (`exit`):
//! the next show makes a new one.

use super::*;
use crate::config::QuickEdge;
use crate::quick_entry::{self, Hands};
// The key that is wanted is read only where the key is put with the system (the Mac); `quick_entry::WantedKey` is not there on a PC.
#[cfg(target_os = "macos")]
use crate::quick_entry::WantedKey;
use crate::quick_terminal::host::{QuickEvent, QuickTerminalView};
use crate::quick_terminal::{self, Display, Grip, Press};
use crate::terminal::{Terminal, TerminalEvent};
use crate::view::TerminalView;
// The times of Quit's question are the window's own (a press after `READ_FOR` answers it, after `KEPT_FOR` it asks again), written once in `workspace/confirm.rs`.
use crate::workspace::confirm::{KEPT_FOR, READ_FOR};
use gpui_kit::EventEmitter;
use std::rc::Rc;

/// The shell of the panel, with what keeps it: it lives while the panel is put away.
struct Lives {
    session: Session,
    terminal: Entity<Terminal>,
    _ended: Subscription,
}

/// Tells the shell that the panel got the keyboard or lost it. The panel's own view says only that it lost it (`QuickEvent::KeyboardLeft`, and only after it had it once), and Secure
/// Keyboard Entry follows both: a password typed in the panel is as much to be held as one typed in the window.
struct PanelKeys {
    _watch: Subscription,
}

/// What `PanelKeys` says: the keyboard of the panel is another than it was.
struct PanelKeyChanged;

impl EventEmitter<PanelKeyChanged> for PanelKeys {}

/// The panel, while it is on the screen.
struct Up {
    handle: gpui_kit::AnyWindowHandle,
    view: Entity<QuickTerminalView>,
    /// What listens to the panel getting and losing the keyboard, and what hears it (`Shell::follow_secure_input`). None where the panel's window was gone as it was made.
    _keys: Option<(Entity<PanelKeys>, Subscription)>,
    /// The system's window, to move it (a panel that is open cannot be moved by GPUI) and to leave it out of the screen's sharing.
    native: Option<Rc<crate::panel::Native>>,
    display: Display,
    edge: QuickEdge,
    /// Where it is now, in the system's coordinates.
    at: Frame,
    /// Whether the glass of the system is behind it (the look is Glass).
    glass: bool,
    /// Cursio's own window had the keyboard when the panel was asked for: it is to have it back.
    window_had_keyboard: bool,
    opened: Instant,
    /// The move that a drag asked for and that has not been made yet; a later one takes its place.
    motion: Option<Task<()>>,
    _events: Subscription,
    _look: Subscription,
}

/// What Quit says the first time it is pressed while the panel's shell runs a program: the program ends with the app, as the shell does, and nothing brings it back.
const QUIT_ASKS: &str = tr_const!("The quick terminal is running a program that quitting ends. Quit again to confirm");

/// The one question that Quit asks of the panel's shell: asked by the first press, answered by the same press again once the words could be read and before they are forgotten.
#[derive(Default)]
struct QuitAsk {
    asked: Option<Instant>,
}

impl QuitAsk {
    /// A press of Quit while the shell holds a program. True when it is the answer to the question that stands; any other press asks it (and says no).
    fn press(&mut self, now: Instant) -> bool {
        match self.asked {
            Some(at) if now.saturating_duration_since(at) < KEPT_FOR => {
                if now.saturating_duration_since(at) >= READ_FOR {
                    self.asked = None;
                    true
                } else {
                    false
                }
            }
            _ => {
                self.asked = Some(now);
                false
            }
        }
    }
}

/// What is kept of the panel between one time and the next.
#[derive(Default)]
pub(super) struct QuickTerminal {
    lives: Option<Lives>,
    panel: Option<Up>,
    /// Quit was pressed while the shell held a program, and waits for the second press (`QuitAsk`).
    quit_ask: QuitAsk,
    /// What a drag left for each display, read from its file the first time it is asked for.
    frames: quick_terminal::Kept,
    frames_read: bool,
    frames_changed: bool,
    /// The key that shows it from anywhere, as the system has given it, or what is wrong with it (`register_quick_terminal_key`).
    #[cfg(target_os = "macos")]
    pub(super) hotkey: Option<Hotkey>,
    pub(super) problem: Option<String>,
    #[cfg(target_os = "macos")]
    registration: Option<hotkey::Registration>,
    /// The shell is hung up on when the app ends, as the window's own server is (`app.rs`): said once, the first time there is a shell.
    watching_the_end: bool,
}

impl QuickTerminal {
    /// Whether the panel is on the screen.
    pub(super) fn panel_is_up(&self) -> bool {
        self.panel.is_some()
    }
}

/// How the panel went away: who is asked for the keyboard afterwards depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    /// The key, the palette or Command and W put it away: the keyboard goes back to where it was.
    Asked,
    /// The keyboard went elsewhere by itself (a click on another window, another app): nobody is asked for it.
    Turned,
    /// The shell ended.
    Ended,
}

impl Shell {
    // ---- the key -----------------------------------------------------------------------------------------------------------

    /// The key of the config (`[quick_terminal] key`) is put with the system in the place of the one there was: none while the quick terminal is off, when the key is empty, or
    /// while the shortcuts are let go of because one is recorded. A key that cannot be had is told in the menu and in the settings, as the other shortcuts' are (`problems`).
    #[cfg(target_os = "macos")]
    pub(super) fn register_quick_terminal_key(&mut self) {
        self.quick_terminal.registration = None;
        self.quick_terminal.hotkey = None;
        self.quick_terminal.problem = None;
        if self.shortcuts_paused || !self.config.quick_terminal.enabled {
            return;
        }
        let wanted = quick_terminal::wanted_key(&self.config.quick_terminal);
        if let WantedKey::Key(key) = &wanted {
            match hotkey::register(hotkey::Slot::QuickTerminal, *key, summon::quick_terminal_key) {
                Ok(registration) => {
                    self.quick_terminal.registration = Some(registration);
                    self.quick_terminal.hotkey = Some(*key);
                    return;
                }
                Err(error) => {
                    eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                    self.quick_terminal.problem = quick_terminal::key_problem(&wanted, &error);
                    return;
                }
            }
        }
        if let WantedKey::Invalid(why) = &wanted {
            eprintln!("cursio: [quick_terminal] key: {why}");
            self.quick_terminal.problem = quick_terminal::key_problem(&wanted, "");
        }
    }

    // ---- showing and putting away ------------------------------------------------------------------------------------------

    /// The command: the panel comes up over every app, or goes away when it is up. A press while a window of Cursio is on its way to the screen does nothing, and a press while the panel
    /// is up and has not the keyboard gives it the keyboard.
    pub(super) fn toggle_quick_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.quick_terminal.enabled {
            return;
        }
        let shown = self.quick_terminal.panel.is_some();
        let has_keyboard = self
            .quick_terminal
            .panel
            .as_ref()
            .is_some_and(|panel| panel.handle.update(cx, |_, window, _| notify::window_active(window)).unwrap_or(false));
        match quick_terminal::press(shown, has_keyboard, self.motion.is_some()) {
            Press::Show => self.open_quick_terminal(window, cx),
            Press::Hide => self.close_quick_terminal(Leaving::Asked, window, cx),
            Press::Focus => {
                if let Some(panel) = &self.quick_terminal.panel {
                    let view = panel.view.clone();
                    let _ = panel.handle.update(cx, |_, window, cx| {
                        window.activate_window();
                        let focus = view.read(cx).terminal_view().read(cx).focus.clone();
                        window.focus(&focus, cx);
                    });
                }
            }
            Press::Wait => {}
        }
    }

    /// The palette's `Show Quick Terminal`: it works with no key and while the feature is off, which it turns on (the person asked for it by name). A window of Cursio has the keyboard when
    /// the line runs, so it brings the panel up or to the keyboard and never puts it away: that is the key's.
    pub(super) fn quick_terminal_from_the_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.quick_terminal.enabled {
            self.pick(&Pick::QuickTerminal(true), window, cx);
            if !self.config.quick_terminal.enabled {
                return;
            }
        }
        self.toggle_quick_terminal(window, cx);
    }

    /// The shell of the panel: the one that lives, or a new one. None when there is no way to start one (told in the log).
    fn quick_shell(&mut self, window: &mut Window, theme: &crate::theme::Theme, cx: &mut Context<Self>) -> Option<Entity<Terminal>> {
        if let Some(lives) = &self.quick_terminal.lives {
            return Some(lives.terminal.clone());
        }
        // A server of the panel's own that starts no plugin host with it: the standalone server beside it runs the plugins, and a second host over the same folders would run them twice.
        let session = match Session::connect_private() {
            Ok(session) => session,
            Err(error) => {
                eprintln!("cursio: could not start the quick terminal's shell: {}", crate::io_words::why(&error));
                return None;
            }
        };
        session.set_palette(&theme.term);
        // A window test has no program to run and none to wait for: the session is closed at once, as the window's own tests close theirs, and the terminal starts no shell.
        #[cfg(test)]
        session.close();
        let id = session.new_pane_id();
        let cwd = workspace::start_directory();
        // The program that a new Terminal runs in place of the login shell, where the person set one; one that cannot run is the login shell and a line in the log.
        let home = crate::procinfo::home();
        let program = match crate::terminal_command::prepare(&self.config.terminal_command, home.as_deref().and_then(std::path::Path::to_str), cwd.as_deref(), &crate::agents::search_dirs_within()) {
            Ok(program) => program,
            Err(why) => {
                eprintln!("cursio: the quick terminal starts the login shell: {}", why.words());
                None
            }
        };
        let terminal_settings = self.config.terminal.clone();
        let palette = theme.term;
        let terminal = cx.new(|cx| {
            let mut terminal = Terminal::spawn(&session, id, cwd, None, terminal_settings.scrollback, palette, cx);
            terminal.history_at_once = terminal_settings.history_at_once;
            terminal.shell_integration = terminal_settings.shell_integration;
            terminal.program = program;
            terminal.tab_title = terminal_settings.tab_title;
            terminal.command_blocks = terminal_settings.command_blocks;
            terminal.transient_prompts = terminal_settings.transient_prompts;
            terminal.set_smooth_resize(terminal_settings.smooth_resize);
            terminal
        });
        // The shell's last word ends the panel: `exit` is the person saying that they are done with it.
        let ended = cx.subscribe_in(&terminal, window, |this, _, event: &TerminalEvent, window, cx| match event {
            TerminalEvent::Exited(_) => this.quick_terminal_ended(window, cx),
            // A program of the panel's shell began to read a password, or stopped: Secure Keyboard Entry is asked again, as it is for a pane of the window.
            TerminalEvent::Password => this.follow_secure_input(window, cx),
            _ => {}
        });
        if !self.quick_terminal.watching_the_end {
            self.quick_terminal.watching_the_end = true;
            // A server of the panel's own ends with the process, and the kernel hangs up the terminal at that very moment while a program may be asking it something in its own handler
            // of the hang-up (the window's own server is dealt with the same way, in `app.rs`): the shell is hung up on first, and given the time to go.
            cx.on_app_quit(|this, _| {
                if let Some(lives) = &this.quick_terminal.lives {
                    lives.session.shutdown();
                    std::thread::sleep(Duration::from_millis(300));
                }
                async {}
            })
            .detach();
        }
        // The window's update asks about a program of this shell before it restarts the app, which hangs the shell up (`Workspace::update_ends_a_program`); a shell that is gone is no program.
        let watched = terminal.downgrade();
        self.local().update(cx, |workspace, _| workspace.set_panel_shell(watched));
        self.quick_terminal.lives = Some(Lives { session, terminal: terminal.clone(), _ended: ended });
        Some(terminal)
    }

    /// Whether the shell of the panel runs something besides its prompt: a command, an agent's own screen. Quit hangs the shell up (`quick_shell`), and what runs in it ends with it, where the
    /// panes of the window stay in the session server. A shell at its prompt, one that ended and a panel that has no shell hold nothing.
    fn quick_terminal_runs_a_program(&self, cx: &App) -> bool {
        self.quick_terminal.lives.as_ref().is_some_and(|lives| {
            let terminal = lives.terminal.read(cx);
            terminal.exited.is_none() && !terminal.lost && terminal.running_for().is_some()
        })
    }

    /// What Quit says before it quits, when the panel's shell runs a program: the words of the question for the first press, and none for the press that answers it (or when nothing runs
    /// there, which is no question). The same words ask `Quit` and `Quit and End All Panes`.
    pub(super) fn quick_terminal_quit_says(&mut self, now: Instant, cx: &App) -> Option<&'static str> {
        if !self.quick_terminal_runs_a_program(cx) {
            self.quick_terminal.quit_ask = QuitAsk::default();
            return None;
        }
        if self.quick_terminal.quit_ask.press(now) { None } else { Some(tr!(QUIT_ASKS)) }
    }

    /// The shell ended by itself, or the feature was turned off: the panel goes with it, and the next show makes a new shell.
    fn end_quick_shell(&mut self) {
        if let Some(lives) = self.quick_terminal.lives.take() {
            lives.session.shutdown();
        }
    }

    fn quick_terminal_ended(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_terminal.panel.is_some() {
            self.close_quick_terminal(Leaving::Ended, window, cx);
        }
        self.end_quick_shell();
    }

    /// Where the pointer or the window in front says the panel goes, and its frame there.
    fn quick_terminal_place(&mut self, displays: &[Display]) -> Option<(Display, Frame)> {
        if !self.quick_terminal.frames_read {
            self.quick_terminal.frames_read = true;
            self.quick_terminal.frames = quick_terminal::Kept::read(&quick_terminal::Kept::place());
        }
        let settings = &self.config.quick_terminal;
        let pointer = crate::panel::pointer(self.scripted);
        #[cfg(target_os = "macos")]
        let window = if self.scripted || settings.display != crate::config::QuickDisplay::Window { None } else { crate::macos::front_window_frame() };
        #[cfg(not(target_os = "macos"))]
        let window = None;
        let display = quick_terminal::choose_display(displays, settings.display, pointer, window)?.clone();
        let frame = quick_terminal::place_on(&display, settings, &self.quick_terminal.frames);
        Some((display, frame))
    }

    fn open_quick_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.workspace().unwrap_or_else(|| self.local());
        let (theme, font_size) = {
            let front = front.read(cx);
            (front.theme, front.font_size())
        };
        let displays = quick_terminal::displays(self.scripted);
        let Some((display, frame)) = self.quick_terminal_place(&displays) else {
            return;
        };
        let ceiling = quick_terminal::ceiling(&displays);
        let options = crate::panel::options(frame, ceiling, true);
        let window_had_keyboard = notify::window_active(window);
        // Whoever has the keyboard now is to have it back when the panel goes.
        #[cfg(target_os = "macos")]
        if !self.scripted {
            crate::macos::remember_front();
        }
        let Some(terminal) = self.quick_shell(window, &theme, cx) else {
            return;
        };
        let settings = self.config.quick_terminal.clone();
        let dark = theme.appearance == theme::Appearance::Dark;
        let glass = theme.glass;
        let shapes = if glass { vec![quick_terminal::glass_shape(frame.w, frame.h, settings.edge, f64::from(crate::design::Form::Panel.corner().points()))] } else { Vec::new() };
        let scripted = self.scripted;
        let edge = settings.edge;
        let opened = crate::panel::open_quick(options, &shapes, dark, settings.hide_during_sharing, cx, |window, cx| {
            cx.new(|cx| QuickTerminalView::new(terminal, theme, gpui_kit::px(font_size), edge, scripted, window, cx))
        });
        let (handle, view) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not draw the quick terminal: {error:#}");
                return;
            }
        };
        self.dress_quick_terminal(&view, cx);
        // The system keeps a window where it can; the panel is to be where it was worked out to be.
        let native = handle.update(cx, |_, window, _| crate::panel::Native::of(window)).ok().flatten();
        if let Some(native) = &native {
            native.show(&crate::panel::Look { frame, shapes, parts: None });
        }
        let events = cx.subscribe_in(&view, window, Self::on_quick_terminal);
        // The panel getting the keyboard, and losing it, is asked again of Secure Keyboard Entry: it covers the panel as it covers the window.
        let keys = handle
            .update(cx, |_, panel, cx| cx.new(|cx| PanelKeys { _watch: cx.observe_window_activation(panel, |_, _, cx| cx.emit(PanelKeyChanged)) }))
            .ok()
            .map(|keys| {
                let heard = cx.subscribe_in(&keys, window, |this, _, _: &PanelKeyChanged, window, cx| this.follow_secure_input(window, cx));
                (keys, heard)
            });
        // The look and the size of the text of the window are the panel's too, whenever the window changes them.
        let looks = cx.observe(&front, |this, front, cx| this.quick_terminal_follows_the_window(&front, cx));
        self.quick_terminal.panel = Some(Up {
            handle,
            view,
            _keys: keys,
            native: native.map(Rc::new),
            display,
            edge,
            at: frame,
            glass,
            window_had_keyboard,
            opened: Instant::now(),
            motion: None,
            _events: events,
            _look: looks,
        });
        // Cursio's own window is away, and is to stay so. When the app was hidden to send it away, opening a window brings the app back, and the window with it, a moment later.
        #[cfg(target_os = "macos")]
        if !self.visible && !self.scripted {
            crate::macos::keep_away(window);
            cx.spawn_in(window, async move |this, cx| {
                for _ in 0..3 {
                    cx.background_executor().timer(Duration::from_millis(60)).await;
                    let _ = this.update_in(cx, |this, window, _| {
                        if !this.visible {
                            crate::macos::keep_away(window);
                        }
                    });
                }
            })
            .detach();
        }
        self.follow_secure_input(window, cx);
        cx.notify();
    }

    /// Whether the panel has the keyboard, and whether the program of its shell waits for a password (`Terminal::waits_for_password`): the part of Secure Keyboard Entry that is the panel's
    /// (`Shell::follow_secure_input`). A panel that is away has neither, and a program in a panel that has not the keyboard is not asked about (a password typed elsewhere is never held up).
    pub(super) fn quick_terminal_secure(&self, cx: &mut Context<Self>) -> (bool, bool) {
        let Some(panel) = &self.quick_terminal.panel else {
            return (false, false);
        };
        let key = panel.handle.update(cx, |_, window, _| notify::window_active(window)).unwrap_or(false);
        let waits = key && self.quick_terminal.lives.as_ref().is_some_and(|lives| lives.terminal.read(cx).waits_for_password);
        (key, waits)
    }

    /// Puts the panel away; the shell in it lives on. The keyboard goes back to where it was where `how` asks for it: Cursio's window if it had it, else the program the person was in
    /// (`quick_entry::hands_back` says where, as for the quick-entry bar).
    fn close_quick_terminal(&mut self, how: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.quick_terminal.panel.take() else {
            return;
        };
        // The glass that was made for the panel's window is let go of before the window is, as the rail does it: the system gives a window number that is free to the next window, which must not
        // find the views of this one under it.
        if let Some(native) = &panel.native {
            native.forget();
        }
        let _ = panel.handle.update(cx, |_, window, _| window.remove_window());
        match how {
            Leaving::Asked | Leaving::Ended => match quick_entry::hands_back(panel.window_had_keyboard, self.visible, false, self.scripted) {
                Hands::Window => window.activate_window(),
                // The app came to the front only because of the panel: the program the person was in is given the keyboard again (it does nothing when they have gone elsewhere on their own).
                #[cfg(target_os = "macos")]
                Hands::Front => crate::macos::give_back(),
                _ => {}
            },
            // The keyboard is already where the person put it. The window's own hide-on-blur did not run while the panel had the keyboard: it is asked again now.
            Leaving::Turned => self.activation_changed(window, cx),
        }
        // A panel that is gone holds nothing: the ask of Secure Keyboard Entry that stood for it goes unless the window has the keyboard for it.
        self.follow_secure_input(window, cx);
        cx.notify();
    }

    /// What the panel says: the keyboard left it, it was asked to go, or a side of it is dragged.
    pub(super) fn on_quick_terminal(&mut self, _: &Entity<QuickTerminalView>, event: &QuickEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            QuickEvent::KeyboardLeft => {
                let Some(panel) = &self.quick_terminal.panel else {
                    return;
                };
                if quick_terminal::leaves_with_the_keyboard(self.config.quick_terminal.hide_on_blur, false, panel.opened.elapsed()) {
                    self.close_quick_terminal(Leaving::Turned, window, cx);
                }
            }
            QuickEvent::Hide => self.close_quick_terminal(Leaving::Asked, window, cx),
            QuickEvent::Drag { grip, done } => {
                let pointer = crate::panel::pointer(self.scripted);
                self.drag_quick_terminal_to(*grip, pointer, *done, cx);
            }
        }
    }

    // ---- the size ----------------------------------------------------------------------------------------------------------

    /// A side of the panel was dragged to where the pointer is: the shares it asks for are what the panel is, from now on, on this display against this edge; the panel is laid out
    /// again, and what the drag left is written down when the button comes up (`done`). No pointer, or a side that cannot be dragged, changes nothing.
    pub(super) fn drag_quick_terminal_to(&mut self, grip: Grip, pointer: Option<(f64, f64)>, done: bool, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.quick_terminal.panel else {
            return;
        };
        let settings = &self.config.quick_terminal;
        if let Some(pointer) = pointer {
            let (across, down) = quick_terminal::dragged(panel.edge, grip, panel.display.free, pointer);
            let (now_across, now_down) = quick_terminal::shares_of(&panel.display, settings, &self.quick_terminal.frames);
            let (across, down) = (across.unwrap_or(now_across), down.unwrap_or(now_down));
            if (across, down) != (now_across, now_down) {
                self.quick_terminal.frames.keep(&panel.display, panel.edge, across, down);
                self.quick_terminal.frames_changed = true;
                let frame = quick_terminal::frame_in(panel.display.free, panel.edge, across, down);
                Self::put_quick_terminal(panel, frame, cx);
            }
        }
        if done && self.quick_terminal.frames_changed {
            self.quick_terminal.frames_changed = false;
            if let Err(error) = self.quick_terminal.frames.write(&quick_terminal::Kept::place()) {
                eprintln!("cursio: could not keep the quick terminal's size: {}", crate::io_words::why(&error));
            }
        }
    }

    /// Lays the panel out in `frame`. A window that changes its size cannot be changed in the middle of an update (GPUI takes the new size in from what the system tells it, and
    /// cannot while the app is updating, as `rail_ui` says of its pill), so a task that does nothing else changes it, after the update that asked for it.
    fn put_quick_terminal(panel: &mut Up, frame: Frame, cx: &mut Context<Self>) {
        panel.at = frame;
        let Some(native) = panel.native.clone() else {
            return;
        };
        let shapes = if panel.glass { vec![quick_terminal::glass_shape(frame.w, frame.h, panel.edge, f64::from(crate::design::Form::Panel.corner().points()))] } else { Vec::new() };
        let look = crate::panel::Look { frame, shapes, parts: None };
        panel.motion = Some(cx.spawn(async move |_, _| native.show(&look)));
    }

    // ---- following the settings and the window ---------------------------------------------------------------------------

    /// The file says something else of the quick terminal than it did: what is up follows at once, and what is kept is put in order. The key itself is `reset_shortcuts`'.
    pub(super) fn quick_terminal_follows(&mut self, old: &Config, window: &mut Window, cx: &mut Context<Self>) {
        let (before, now) = (&old.quick_terminal, self.config.quick_terminal.clone());
        if !now.enabled {
            if before.enabled {
                self.close_quick_terminal(Leaving::Turned, window, cx);
                self.end_quick_shell();
            }
            return;
        }
        // The percents or the edge are the person's word again: what a drag left would hide it.
        if (before.edge, before.width, before.height) != (now.edge, now.width, now.height) {
            self.quick_terminal.frames.forget_all();
            self.quick_terminal.frames_changed = false;
            let _ = std::fs::remove_file(quick_terminal::Kept::place());
        }
        let Some(panel) = &mut self.quick_terminal.panel else {
            return;
        };
        if before.hide_during_sharing != now.hide_during_sharing
            && let Some(native) = &panel.native
        {
            native.set_sharing(now.hide_during_sharing);
        }
        if (before.edge, before.width, before.height) != (now.edge, now.width, now.height) {
            panel.edge = now.edge;
            let edge = now.edge;
            panel.view.update(cx, |view, cx| view.set_edge(edge, cx));
            let (across, down) = quick_terminal::shares(now.edge, now.width, now.height);
            let frame = quick_terminal::frame_in(panel.display.free, now.edge, across, down);
            Self::put_quick_terminal(panel, frame, cx);
        }
        let view = panel.view.clone();
        self.dress_quick_terminal(&view, cx);
    }

    /// The look, and the size of the text, of the window in front: the panel's own.
    fn quick_terminal_follows_the_window(&mut self, front: &Entity<workspace::Workspace>, cx: &mut Context<Self>) {
        let Some(panel) = &self.quick_terminal.panel else {
            return;
        };
        let (theme, font_size) = {
            let front = front.read(cx);
            (front.theme, front.font_size())
        };
        let changed = panel.view.update(cx, |view, cx| view.set_theme(theme, cx));
        if changed && let Some(lives) = &self.quick_terminal.lives {
            lives.session.set_palette(&theme.term);
        }
        panel.view.read(cx).terminal_view().clone().update(cx, |view, cx| {
            if view.font_size != gpui_kit::px(font_size) {
                view.set_font_size(gpui_kit::px(font_size), cx);
            }
        });
    }

    /// What the settings say of a terminal, put on the panel's: the font, the cursor, what a selection does, the room round the text. The same words as a pane of the window reads them
    /// (`Workspace::add_pane`), for what a panel has.
    fn dress_quick_terminal(&self, view: &Entity<QuickTerminalView>, cx: &mut Context<Self>) {
        let config = &self.config;
        let family = SharedString::from(config.font.family.clone());
        let look = crate::termfont::Look::of(&config.font, crate::termfont::installed(cx));
        let settings = &config.terminal;
        let (wheel_speed, smooth_scroll, overscroll) = (settings.scroll_speed, settings.smooth_scroll, settings.overscroll);
        let cursor_keys = crate::cursor_kit::Keys::of(settings);
        let ground_keys = crate::ground::Keys::of(settings);
        let selection_keys = crate::selection_look::Keys::of(settings);
        let lenses = crate::config::LensDoors::of(settings);
        let resize_look = crate::resize_look::ResizeLook::of(settings);
        let terminal_view: Entity<TerminalView> = view.read(cx).terminal_view().clone();
        terminal_view.update(cx, |view, _| {
            view.font_family = family;
            view.look = look;
            view.option_as_meta = settings.option_as_meta;
            view.option_key = settings.option();
            view.copy_on_select = settings.copy_on_select;
            view.flash_copies = settings.copy_flash;
            view.force_palette = settings.force_palette;
            view.min_contrast = settings.terminal_min_contrast;
            view.paste_confirm = settings.paste_confirm;
            view.set_scrolling(wheel_speed, smooth_scroll, overscroll);
            view.padding = settings.room_x();
            view.padding_y = settings.room_y();
            view.anchor = settings.grid_anchor;
            view.lenses = lenses;
            view.resize_look = resize_look;
            view.scrollbar = settings.scrollbar;
            view.app_links = settings.app_links;
            view.web_links = settings.web_links;
            view.alt_click_moves_cursor = settings.alt_click_moves_cursor;
            view.remote_echo = settings.remote_echo;
            view.cursor.keys = cursor_keys;
            view.ground.keys = ground_keys;
            view.selection_look = selection_keys;
        });
    }

    // ---- for the scripts ---------------------------------------------------------------------------------------------------

    /// For tests: the panel, as a test window.
    pub fn quick_terminal_window(&self) -> Option<gpui_kit::AnyWindowHandle> {
        self.quick_terminal.panel.as_ref().map(|panel| panel.handle)
    }

    pub fn quick_terminal_view(&self) -> Option<Entity<QuickTerminalView>> {
        self.quick_terminal.panel.as_ref().map(|panel| panel.view.clone())
    }

    /// For tests: the shell of the panel, up or put away.
    pub fn quick_terminal_shell(&self) -> Option<Entity<Terminal>> {
        self.quick_terminal.lives.as_ref().map(|lives| lives.terminal.clone())
    }

    /// For tests: what the person does in the panel, said to the shell as the panel's own view says it (the keyboard left it, Command and W, a side dragged).
    pub fn quick_terminal_hears(&mut self, event: &QuickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.quick_terminal_view() {
            self.on_quick_terminal(&view, event, window, cx);
        }
    }

    /// What there is to say of the panel, a line each.
    pub fn quick_terminal_report(&self, cx: &App) -> String {
        let mut out = String::new();
        let settings = &self.config.quick_terminal;
        match &self.quick_terminal.panel {
            Some(panel) => {
                out.push_str("panel: up\n");
                out.push_str(&format!("frame: {:.0} {:.0} {:.0} {:.0}\n", panel.at.x, panel.at.y, panel.at.w, panel.at.h));
                out.push_str(&format!("display: {}\n", panel.display.key()));
                let (across, down) = quick_terminal::shares_of(&panel.display, settings, &self.quick_terminal.frames);
                out.push_str(&format!("shares: {across} {down}\n"));
            }
            None => out.push_str("panel: away\n"),
        }
        match &self.quick_terminal.lives {
            Some(lives) => {
                let terminal = lives.terminal.read(cx);
                out.push_str(if terminal.ended().is_some() { "shell: alive (ended)\n" } else { "shell: alive\n" });
                let screen = terminal.screen_text();
                let lines: Vec<&str> = screen.lines().map(str::trim_end).filter(|line| !line.is_empty()).collect();
                out.push_str(&format!("screen: {}\n", lines.join(" | ").replace('\n', " ")));
            }
            None => out.push_str("shell: none\n"),
        }
        out.push_str(&format!("on: {}\n", settings.enabled));
        out.push_str(&format!("edge: {}\n", settings.edge.word()));
        out.push_str(&format!("display way: {}\n", settings.display.word()));
        out.push_str(&format!("hide on blur: {}\n", settings.hide_on_blur));
        out.push_str(&format!("out of sharing: {}\n", settings.hide_during_sharing));
        out.push_str(if self.visible { "window: shown\n" } else { "window: away\n" });
        out
    }
}

#[cfg(test)]
mod quit_ask_tests {
    use super::*;

    #[test]
    fn the_first_press_asks_and_the_same_press_after_the_time_to_read_answers() {
        let (mut ask, start) = (QuitAsk::default(), Instant::now());
        assert!(!ask.press(start), "the first press asks and says no");
        assert!(!ask.press(start + Duration::from_millis(100)), "a double press is no answer to a question that nobody has read");
        assert!(ask.press(start + READ_FOR), "the press after the reading time is the answer");
        assert!(!ask.press(start + READ_FOR + Duration::from_millis(1)), "an answered question is closed: the next press asks again");
    }

    #[test]
    fn a_question_that_was_not_answered_is_forgotten_and_the_press_after_it_asks_again() {
        let (mut ask, start) = (QuitAsk::default(), Instant::now());
        assert!(!ask.press(start));
        assert!(!ask.press(start + KEPT_FOR), "it waited as long as it is kept: this press asks");
        assert!(ask.press(start + KEPT_FOR + READ_FOR), "and is answered by the one after the reading time");
    }

    /// Quit's question waits the two times that the window's questions wait (`workspace::confirm`), to the millisecond, so that a number of its own, a little more or a little less, would show here.
    /// The window's questions and the update card's are tried on the same pair in `workspace/confirm.rs`.
    #[test]
    fn the_question_is_answered_from_the_time_to_read_it_until_it_is_forgotten_as_the_windows_questions_are() {
        let ms = Duration::from_millis(1);
        // Whether the press that comes `after` the question was asked answers it.
        let answers = |after: Duration| {
            let (mut ask, start) = (QuitAsk::default(), Instant::now());
            assert!(!ask.press(start), "the first press asks");
            ask.press(start + after)
        };
        assert!(!answers(READ_FOR - ms), "a moment before the time to read it, no");
        assert!(answers(READ_FOR), "at it, yes");
        assert!(answers(KEPT_FOR - ms), "a moment before it is forgotten, still yes");
        assert!(!answers(KEPT_FOR), "at that time it is gone and the press asks again");
    }
}
