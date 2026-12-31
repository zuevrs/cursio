//! Where the window lives on a PC while nobody looks at it: the icon in the notification area of the taskbar (`tray.rs`), the keys that work from any program (`hotkey.rs`), and the window
//! going away to the tray and coming back. A Mac does the same with the icon in its menu bar, its Dock and its own call for keys (`set_up_summoning`, `register_shortcuts`).
//!
//! The close button (`Shell::closing`) only sends the window away while the icon is up (`resident`), so the programs in the panes go on and the icon is the way back; with the icon
//! turned off (`[menubar] icon = false`, the row `Tray icon` of the settings) the close button ends the window and the program, as it did before there was an icon. A script
//! (`scripted`) puts nothing on the system. What is put on the system is made through two functions that a test replaces, so that the rules here (what is kept, what is told, what the
//! close button does) are tried with no taskbar and no keys of the system.

use super::*;
use crate::summon;
use std::any::Any;

/// Something that holds a place in the system for as long as it is kept: the icon on the taskbar, a key that works from any program. Dropped, it lets go. (A test keeps anything.)
pub(super) type Held = Box<dyn Any>;

/// What a key calls when it is pressed (`true`: the press).
type Pressed = fn(bool);

/// A key that the system has given for a slot, and the keys as the person is told them, for the word that says which keys a slot still has when others are refused for it.
pub(super) struct Key {
    slot: hotkey::Slot,
    /// Dropped, it lets go of the key: nothing else is asked of it.
    _held: Held,
    said: String,
}

/// What the window keeps of its place in the system.
pub(super) struct Place {
    /// Puts the icon on the taskbar (`tray::Tray::start`): why it could not, in words, where it could not.
    pub(super) make_icon: fn() -> Result<Held, String>,
    /// Asks the system for a key that works from any program (`hotkey::register`).
    pub(super) register: fn(hotkey::Slot, Hotkey, Pressed) -> Result<Held, String>,
    /// The icon, while it is up.
    pub(super) icon: Option<Held>,
    /// The keys that the system has given, one for each that works.
    pub(super) keys: Vec<Key>,
    /// Whether the end of the program was told to take the icon off the taskbar.
    watching_the_end: bool,
}

impl Default for Place {
    fn default() -> Self {
        Place { make_icon: real_icon, register: real_key, icon: None, keys: Vec::new(), watching_the_end: false }
    }
}

fn real_icon() -> Result<Held, String> {
    crate::tray::Tray::start(summon::send).map(|tray| Box::new(tray) as Held)
}

fn real_key(slot: hotkey::Slot, key: Hotkey, on_key: Pressed) -> Result<Held, String> {
    hotkey::register(slot, key, on_key).map(|registration| Box::new(registration) as Held)
}

/// `SW_HIDE`, `SW_SHOW`, `SW_MINIMIZE` and `SW_RESTORE` of `ShowWindow`.
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SW_RESTORE: i32 = 9;

#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(hwnd: isize, command: i32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
}

impl Shell {
    /// Puts the icon and the keys as the config says, and has the icon taken off the taskbar at the end of the program, however it ends: Windows leaves the icon of a program that has gone on
    /// the taskbar until the pointer passes over it.
    pub(super) fn set_up_place(&mut self, cx: &mut Context<Self>) {
        if !self.place.watching_the_end {
            self.place.watching_the_end = true;
            cx.on_app_quit(|this, _| {
                this.place.icon = None;
                async {}
            })
            .detach();
        }
        self.register_place_keys();
        self.put_the_icon();
    }

    /// A setting of the icon or of a key changed: what is on the system is put as the config now says, and a key that could not be had is said in the window as well as in the settings.
    pub(super) fn reset_place(&mut self, cx: &mut Context<Self>) {
        self.set_up_place(cx);
        if let Some(workspace) = self.workspace()
            && let Some(problem) = self.problems().into_iter().next()
        {
            workspace.update(cx, |workspace, cx| workspace.say_here_error(problem, cx));
        }
    }

    /// The keys that work from any program, as the config says them, in the place of those there were: a key that is let go of can be taken by another program, so the old key of a slot is
    /// let go of only when the new one is had, and a new key that cannot be had leaves the slot with the old one (b3117). A key that cannot be had is told in words (`problems`, which the
    /// Shortcuts page shows, with the keys that the slot has still), and the others are had all the same.
    pub(super) fn register_place_keys(&mut self) {
        self.hotkey_problem = None;
        self.voice_problem = None;
        self.share_problem = None;
        self.inbox_problem = None;
        self.waiting_problem = None;
        self.quick.problem = None;
        // While the settings record a key, the keys are let go of: what is pressed is a key to be named, and not a command.
        if self.shortcuts_paused {
            self.place.keys.clear();
            hotkey::talk_registered(false);
            return;
        }
        let mut old = std::mem::take(&mut self.place.keys);
        let config = &self.config;
        let wanted: [(bool, hotkey::Slot, &str, Pressed, &str); 6] = [
            (config.hotkey.enabled, hotkey::Slot::Window, &config.hotkey.key, summon::shortcut, tr!("Show Cursio")),
            (config.rail.show != Show::Never && !config.rail.key.trim().is_empty(), hotkey::Slot::Rail, &config.rail.key, summon::inbox_key, tr!("Answer the waiting agent")),
            (!config.next_waiting.trim().is_empty(), hotkey::Slot::NextWaiting, &config.next_waiting, summon::next_waiting_key, tr!("Go to the waiting agent")),
            // The small bar over every window (`quick.rs`), which the key brings and takes away.
            (!config.quick_entry.key.trim().is_empty(), hotkey::Slot::QuickEntry, &config.quick_entry.key, summon::quick_entry_key, tr!("Quick entry")),
            (config.voice.enabled && !config.voice.key.trim().is_empty(), hotkey::Slot::Voice, &config.voice.key, summon::dictation_key, tr!("Dictation")),
            (!config.hotkey.share_and_talk.trim().is_empty(), hotkey::Slot::ShareAndTalk, &config.hotkey.share_and_talk, summon::share_and_talk_key, tr!("Share & Talk")),
        ];
        let mut problems: [Option<String>; 6] = Default::default();
        let mut keys = Vec::new();
        for (at, (on, slot, spec, on_key, name)) in wanted.into_iter().enumerate() {
            if !on {
                continue;
            }
            match hotkey::parse(spec) {
                Ok(key) => match (self.place.register)(slot, key, on_key) {
                    Ok(held) => {
                        // The new key is had: the one of the slot that it replaces is let go of now, and not before.
                        old.retain(|was| was.slot != slot);
                        keys.push(Key { slot, _held: held, said: key.describe() });
                    }
                    Err(error) => {
                        eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                        let base = tr_f!("{name}: {} is not available: {error}", key.describe(), name = name, error = error);
                        // The slot goes on with the key that it had, and the word says which key that is.
                        let problem = match old.iter().position(|was| was.slot == slot) {
                            Some(had) => {
                                let was = old.remove(had);
                                let problem = tr_f!("{said}; {old} still works", said = base, old = was.said.clone());
                                keys.push(was);
                                problem
                            }
                            None => base,
                        };
                        problems[at] = Some(problem);
                    }
                },
                Err(error) => {
                    eprintln!("cursio: the shortcut of {name} in the settings is not valid: {error}");
                    problems[at] = Some(tr_f!("{name}: the shortcut in the settings is not valid: {error}", name = name, error = error));
                }
            }
        }
        let [window, rail, waiting, quick, voice, share] = problems;
        self.voice_problem = voice;
        self.share_problem = share;
        hotkey::talk_registered(!self.scripted && keys.iter().any(|key| key.slot == hotkey::Slot::Voice));
        self.hotkey_problem = window;
        self.inbox_problem = rail;
        self.waiting_problem = waiting;
        self.quick.problem = quick;
        self.place.keys = keys;
    }

    /// The icon on the taskbar, as the config says, and the close button with it: while the icon is up the window is only sent away when it is closed.
    pub(super) fn put_the_icon(&mut self) {
        match (self.config.menubar.icon, self.place.icon.is_some()) {
            (true, false) => match (self.place.make_icon)() {
                Ok(icon) => self.place.icon = Some(icon),
                // With no icon there is no way back for a window that is sent away, so the close button ends the program as it did.
                Err(why) => eprintln!("cursio: no icon in the notification area: {why}"),
            },
            (false, true) => self.place.icon = None,
            _ => {}
        }
        self.resident = self.place.icon.is_some();
    }

    /// The window goes away: into the tray while the icon is up (the icon brings it back), and onto the taskbar as a minimized window where there is none (a window with no icon and no button of
    /// the taskbar could not be found again but by its key). Whether it was put away: a script has no window of the system's.
    pub(super) fn put_away(&self, window: &Window) -> bool {
        let hwnd = if self.scripted { 0 } else { handle_of(window) };
        if hwnd == 0 {
            return false;
        }
        // SAFETY: `ShowWindow` takes the handle of a window of this program and a number; a handle that is no window is refused.
        unsafe { ShowWindow(hwnd, if self.place.icon.is_some() { SW_HIDE } else { SW_MINIMIZE }) };
        true
    }

    /// The window comes back: shown where it was put away, and restored where it was minimized. The call that follows (`activate_window`) puts it in front, which the window's own call
    /// does not do for a window that is not shown.
    pub(super) fn bring_back(&self, window: &Window) {
        let hwnd = if self.scripted { 0 } else { handle_of(window) };
        if hwnd == 0 {
            return;
        }
        // SAFETY: as in `put_away`; the two questions only read.
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOW);
            }
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
    }
}
