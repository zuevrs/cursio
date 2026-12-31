//! The window's root. It holds one workspace for every machine Cursio shows
//! (this Mac, and any others reached over ssh) and puts the one in front into
//! the window. A machine that is still being reached, or could not be, shows
//! a page that says so instead.

use crate::actions::*;
use crate::config::{Config, MachineConfig, State, SummonStyle, WindowState};
use crate::config_edit::{self, Pick};
use crate::farwatch;
use crate::hotkey::{self, Hotkey};
use crate::import_ui::{ImportEvent, ImportView};
use crate::machines::{self, Chip, Known, Machines, MachinesEvent, Status};
use crate::menu;
use crate::rail::{self, Look, Show};
use crate::rail_ui::{Host, RailEvent};
use crate::region::{self, Rect};
use crate::region_ui::{Mode as RegionMode, RegionEvent, RegionView};
use crate::notify::{self, Notifier};
use crate::session::{Held, Session};
use crate::settings_ui::{Reconnect, SettingsEvent, SettingsView};
use crate::widgets::{self, Kind};
use crate::summon::{Command, Frame};
#[cfg(target_os = "macos")]
use crate::summon;
use crate::voice::{Senses, Voice};
use crate::welcome;
use crate::welcome_ui::{WelcomeEvent, WelcomeView};
use crate::workspace::{
    self, BAR_HEIGHT, Extras, Shown, Workspace, WorkspaceEvent, glyph,
};
use crate::{assets, theme};
use futures::StreamExt as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Task, Window, div, px,
};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

mod schedules;
// What happened in the Threads while the person was away: the entry and the card that the palette brings, and what its rows do.
mod while_away;
// What that list does over stand-in Threads: who is in it, in which order, and what a press on a row does and does not do.
#[cfg(all(test, feature = "offscreen"))]
mod while_away_tests;
mod asking;
mod own_words;
// The sheet that says what is wrong with a connection and prepares a draft for an agent that works (`connection_help`).
mod connection_help;
// A spoken conversation with the agent of a Thread, as the window holds it (`call.rs`, the panel is `call_panel`).
mod call;
// What ssh asks while a Computer is reached, answered in a card over the window (`ssh_ask`, b4036).
mod ssh_questions;
mod board_answer;
mod watching;
mod quick;
// Where the words of a dictation go at the window's level: the computer and the pane the talk began in.
mod dictation_target;
// The microphone on the strip over a shared screen asks the Thread's own dictation for a talk, and is lit only while that microphone is open (`strip_voice.rs`).
pub(crate) mod strip_voice;
// A talk that failed and whose sound is held for a second try on this computer: `Retry`, its words, and the sound let go of when its place is gone.
mod dictation_retry;
// The end of the app and the close of its window ask first before they let go of words that a dictation kept for the person to put in (`dictation_leave.rs`).
mod dictation_leave;
// The Quick Terminal: ONE terminal in a panel over any app, from the shell's side (`quick_terminal.rs`, `quick_terminal/host.rs`).
mod quick_terminal;
// The Quick Terminal as the shell holds it: off until it is switched on, the key and the same key, the keyboard leaving, a shell that ends, a drag that is kept.
#[cfg(all(test, feature = "offscreen"))]
mod quick_terminal_tests;
mod point_words;
mod door;
// What the two resets of the Diagnostics page do in the shell: the sizes of the windows, and the answers that were kept (his b6168).
mod resets;
pub(crate) mod launch;
#[cfg(all(test, feature = "offscreen"))]
mod update_cover_tests;
// The first screen follows the lines of the programs that the config names (`[agent_program]`) as the config changes.
#[cfg(all(test, feature = "offscreen"))]
mod welcome_programs_tests;
#[cfg(all(test, feature = "offscreen"))]
mod door_tests;
// The jump key says on the pill when no agent waits for the person.
#[cfg(all(test, feature = "offscreen"))]
mod waiting_nothing_tests;
#[cfg(all(test, feature = "offscreen"))]
mod secure_input_tests;
// The window forgets what it kept of what macOS lets Cursio record where it comes back to the front, since the person may have been in System Settings.
#[cfg(all(test, feature = "offscreen", not(windows)))]
mod leave_front_tests;
#[cfg(all(test, feature = "offscreen"))]
mod banner_buttons_tests;
#[cfg(all(test, feature = "offscreen"))]
mod banner_windows_tests;
// A press that the system reports on a banner, through the handler of the app to the Thread, after the tabs, the person and the Threads have changed.
#[cfg(all(test, feature = "offscreen"))]
mod banner_return_tests;
// The picture on a banner, from the shell's side: whose tile the next banner of a pane wears (b3508).
#[cfg(all(test, feature = "offscreen"))]
mod banner_picture_tests;
#[cfg(all(test, feature = "offscreen"))]
mod limit_reset_tests;
#[cfg(all(test, feature = "offscreen"))]
mod disk_failure_tests;
// An agent that ends a turn, asks or fails while the window is away is told to the system at once (`fix150`, b464).
#[cfg(all(test, feature = "offscreen"))]
mod away_status_tests;
// The number on the Dock icon: the Badge cells of the grid asked of the queue and the tabs (`build105`, `build106`, `fix163`).
mod dock_count;
// The menu on the app's icon, from the shell's side: made again whenever the rail is, given to the system when it changed, and what its lines do (`dock_menu.rs`, b2579).
mod dock_menu;
#[cfg(all(test, feature = "offscreen"))]
mod dock_menu_tests;
// Where the window lives on a PC while nobody looks at it: the icon in the notification area, the keys that work from any program, going away to the tray and coming back (`build300`).
#[cfg(windows)]
mod place;
#[cfg(all(test, feature = "offscreen", windows))]
mod place_tests;
// The dialog of moving in hands the rest of the keys to the person's own agent.
mod keys_agent;
mod tile_keys;
mod rail_drop;
mod rail_reply;
mod rail_words;
// What the shell does with the words typed on a card of the rail, over stand-in Threads.
#[cfg(all(test, feature = "offscreen"))]
mod rail_words_tests;
// The choices of a question that a Thread asks, on the card of the rail: what the card draws of them and what a press on one does.
mod thread_offers;
// What the shell does with a press on such a choice, over stand-in Threads.
#[cfg(all(test, feature = "offscreen"))]
mod thread_offers_tests;
// A reply in the rail from the question to the Thread and back, over stand-in Threads and the card as it is drawn: the draft, the choice, a late error and the way into the Thread.
#[cfg(all(test, feature = "offscreen"))]
mod rail_reply_trip_tests;
// The folder of the looks that a person writes by hand is listened to while the window is open (build101 t3).
mod schemes_heard;
// How the window that is open reads the settings file when an import or the folder of looks says that it may have changed: as the poll reads it, and a file with a mistake in it leaves the settings in use.
mod settings_read;
// The windows that follow the system between two looks of the person's own (`build104` t1).
mod system_look;
#[cfg(all(test, feature = "offscreen"))]
mod system_look_tests;
// What Windows says of transparency, followed while the window is open (`build213`).
mod system_display;
#[cfg(all(test, feature = "offscreen"))]
mod system_display_tests;
// The notification grid asked of the real paths: the banner, the tone and the number on the Dock for each state (`build106`).
#[cfg(all(test, feature = "offscreen"))]
mod grid_paths_tests;
// The tab that a window that stays up puts back when its last tab is closed is the one the New Tab key makes (`fix178`, b694).
#[cfg(all(test, feature = "offscreen"))]
mod last_tab_tests;
// A muted tab: what its Thread asks is told by no banner and no sound and is left out of the number on the Dock (`build129`, t3).
#[cfg(all(test, feature = "offscreen"))]
mod tab_mute_tests;
// The tabs of the computers that are not in front, told to the list of the one that is (`build131_tab_list_computers_and_eye`, b754).
mod far_tabs;
#[cfg(all(test, feature = "offscreen"))]
mod far_tabs_tests;
// A computer that was disconnected is let go of with its tabs, is not opened by anything that runs by itself, and is asked of nothing; its entry stays (`computers_disconnected`, b4147).
#[cfg(all(test, feature = "offscreen"))]
mod disconnect_tests;
// A start that names a Computer happens there (`start_on`, the owner's A979i).
#[cfg(all(test, feature = "offscreen"))]
mod start_on_tests;
// What the settings are told when a computer is closed, and when it is only let go of to be opened again.
#[cfg(all(test, feature = "offscreen"))]
mod computer_closed_tests;
// What a reconnect keeps of the computer that it lets go of: its port forwards and the layout of its tabs, for the same computer and no other.
mod reconnect;
// A reconnect over a stand-in for ssh: the forwards stay visible and are not made twice, the sending that was on its way is ended once, a host that has the name now inherits nothing, and a failure is mended by trying again.
#[cfg(all(test, feature = "offscreen"))]
mod reconnect_keeps_tests;
// What a connection that comes late does: it is for the Computer of its name, it does not take the front, and it opens nothing for a Computer that was closed meanwhile.
#[cfg(all(test, feature = "offscreen"))]
mod late_answers_tests;
// What the settings are told when the two resets of the Diagnostics page are done: whether the window had anything to take back.
#[cfg(all(test, feature = "offscreen"))]
mod resets_told_tests;
// The sheet that edits a colour scheme, and the window as its preview (`build185_rex_theme_editor`).
mod theme_editor;
pub(crate) mod settings_window;
#[cfg(all(test, feature = "offscreen"))]
mod theme_editor_tests;
#[cfg(all(test, feature = "offscreen"))]
mod theme_cancel_scope_tests;
// The card that chooses what stands behind the Threads, tried behind it, and the settings stepping aside for it (A1145).
mod scene;
// What the shell does for changing a plugin with an agent: the copies' scenes in the card, the review a choice of one leads to, and the background that goes back when a copy cannot give its scene.
mod plugin_change;
#[cfg(all(test, feature = "offscreen"))]
mod plugin_change_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scene_tests;
// The key that takes a picture of the window in front, of any app, onto the line of the Thread that has the focus (b2604). Written as `not(all(windows, not(test)))`,
// which is `any(not(windows), test)`: the lint of the clocks takes a file whose `mod` line has the bare word `test` for a test's file, and this one is the program's.
#[cfg(not(all(windows, not(test))))]
mod window_capture_key;
#[cfg(all(test, feature = "offscreen"))]
mod window_capture_key_tests;
#[cfg(all(test, feature = "offscreen", unix))]
mod ssh_questions_tests;
// The remark key of a trial window: what is gathered at the press, the sheet and the keep (`remarks.rs`).
mod remark;
pub(crate) use remark::guide;
#[cfg(all(test, feature = "offscreen", unix))]
mod remark_tests;
use point_words::{picture_added_to, picture_on_the_line};
use watching::{FarJob, Origin, PageStart, Watching};
use crate::design::{Form, Shaped};

/// The frames of a slide of the window: `summon::slide`'s, or the one it ends on where motion is not wanted (Reduce motion, `widgets::moves`), so that
/// the window is placed in one step, as the rest of the window's moves are.
#[cfg(target_os = "macos")]
fn slide_frames(from: Frame, to: Frame, steps: usize) -> Vec<Frame> {
    summon::slide(from, to, if widgets::moves() { steps } else { 1 })
}
/// The frames of the way up: the way down run backwards, so that the window leaves slowly and gains speed, and ends out of sight (`hidden`). Where motion
/// is not wanted that is the one frame out of sight.
#[cfg(target_os = "macos")]
fn leave_frames(here: Frame, hidden: Frame) -> Vec<Frame> {
    let mut frames = slide_frames(hidden, here, 10);
    frames.pop();
    frames.reverse();
    frames.push(hidden);
    frames
}
// What the dropped window does under Reduce motion.
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod reduce_motion_tests;
// A look of the rows of the theme that the settings point at is worn by the window while they do, and put back when they leave.
#[cfg(all(test, feature = "offscreen"))]
mod settings_try_tests;
// The settings as a window of their own (his A1148c): the one window, the keyboard, the frame it keeps, where it opens, and its going with the first window.
#[cfg(all(test, feature = "offscreen"))]
mod settings_window_tests;
// Where that window opens over a first window on a display that has its task bar at the top or at the left: Windows counts a place from the corner of what the bar leaves of it.
#[cfg(test)]
mod settings_window_bars_tests;
// What the actions of the settings window do to the windows: the first window comes forward to show the result and the settings window stays open; from the sheet, the sheet goes.
#[cfg(all(test, feature = "offscreen"))]
mod settings_window_actions_tests;
// The palette's `Import theme file...` given a Thread theme: the settings come forward on Appearance with the sheet that says what the file holds before anything is added.
#[cfg(all(test, feature = "offscreen"))]
mod thread_theme_door_tests;
// A link to a setting that the system handed over opens the settings at the page and the row it names (b3477).
#[cfg(all(test, feature = "offscreen"))]
mod settings_link_tests;
// A link that a command line puts to the window over its door (`cursio ADDRESS`, b2578).
#[cfg(all(test, feature = "offscreen"))]
mod link_door_tests;
// Where Cursio's icon is: the row `Show app icon` and Over Full-Screen Apps together, and the kind of app that the two ask of the system (his A1065a, b3176).
#[cfg(target_os = "macos")]
mod app_icon;
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod app_icon_tests;
// `Send a test` of the Notifications page tells a banner and plays a tone, as the switches say.
#[cfg(all(test, feature = "offscreen"))]
mod test_notification_tests;
// The sound that each state is toned with and the Play button of Settings (b3507).
#[cfg(all(test, feature = "offscreen"))]
mod tone_pick_tests;
// The system's word that it is short of memory, carried to every window (`memory::pressure`, `Workspace::let_go_of_memory`).
mod memory_notice;
#[cfg(all(test, feature = "offscreen"))]
mod memory_notice_tests;
// Secure Keyboard Entry and the Quick Terminal's panel: a panel with the keyboard is covered as the window is.
#[cfg(all(test, feature = "offscreen"))]
mod quick_terminal_secure_tests;
// Quit asks once while a program runs in the Quick Terminal's shell, which the end of the app hangs up on.
#[cfg(all(test, feature = "offscreen"))]
mod quick_terminal_quit_tests;
// Where no server holds the panes, closing the window and quitting ask before they end them.
#[cfg(all(test, feature = "offscreen"))]
mod no_server_close_tests;
// Review comments that no prompt has taken are asked about before the window or the app ends.
#[cfg(all(test, feature = "offscreen"))]
mod review_quit_tests;
// Text that was changed in a file and not saved is asked about before the window or the app ends.
#[cfg(all(test, feature = "offscreen"))]
mod unsaved_text_quit_tests;
// A Quit pressed in a window that has none of its own (the settings, an agent taken out, the Quick Terminal's panel) is the first window's Quit, with its questions.
mod quit_elsewhere;
pub(crate) use quit_elsewhere::route_quit;
#[cfg(all(test, feature = "offscreen"))]
mod quit_elsewhere_tests;
// A yes that was given in a row of the settings is an answer: the window does not ask it again, and it opens the app again only where it has the way.
#[cfg(all(test, feature = "offscreen"))]
mod end_asked_tests;
// How many more looks have a mistake: the count says its verb and its noun in English and in Russian.
#[cfg(all(test, feature = "offscreen"))]
mod schemes_count_tests;
// A settings file with a mistake in it, read again for an import that changed files or for the folder of looks: the settings in use stay, the file is left alone and the mistake is told as the poll tells it.
#[cfg(all(test, feature = "offscreen"))]
mod settings_mistake_tests;
// What the fields of the window's Threads and prompt bars have not written when the window is closed is written before it goes.
#[cfg(all(test, feature = "offscreen"))]
mod draft_close_tests;
// The same for what was typed in the window's Changes panel: the message of a commit.
#[cfg(all(test, feature = "offscreen"))]
mod changes_close_tests;

/// How often the config file is looked at, to take up what was changed in it
/// by hand.
const CONFIG_POLL: Duration = Duration::from_millis(1000);

/// What the config file was when it was last looked at: when it was written,
/// and how long it was.
type Stamp = (SystemTime, u64);

/// How long a config file has to stand as it is before it is read. An editor that cuts a file to nothing and writes it again (vim does
/// not, many others do) shows a file that is empty, and then half of one, for a moment: a look that comes then must not take that for
/// what the person wrote (a mistake at a line that is not there, and the settings in use stay), and the look a second later finds it whole.
const CONFIG_QUIET: Duration = Duration::from_millis(250);

/// Whether the file with this stamp was written so lately that it may still be being written. A time that has not come yet (a clock that
/// was set back, a file that came from another computer) is not a write that is going on.
fn still_being_written(stamp: Option<Stamp>, now: SystemTime) -> bool {
    stamp.is_some_and(|(written, _)| now.duration_since(written).is_ok_and(|age| age < CONFIG_QUIET))
}

/// Whether the file, as `stamp` says it is, is not what was last seen (`seen`) and has stood quiet: the look that finds it so takes it up.
fn is_changed_and_quiet(seen: Option<Stamp>, stamp: Option<Stamp>, now: SystemTime) -> bool {
    stamp != seen && !still_being_written(stamp, now)
}

/// What makes the taskbar button of a window flash, for a window that a person uses: GPUI's own call, which leaves a window that is in front alone.
#[cfg(windows)]
fn flash_the_button(window: &Window) {
    window.request_attention();
}

/// What stands where the button would be flashed in a script: nothing, as a script has no taskbar to speak of (`Shell::flash`).
#[cfg(windows)]
fn leave_alone(_: &Window) {}

/// The handle (`HWND`) that the system knows a window of GPUI by, as the number it is: zero when GPUI cannot say, as a window of a test.
#[cfg(windows)]
fn handle_of(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    }
}

fn config_stamp() -> Option<Stamp> {
    let meta = std::fs::metadata(crate::config::config_path()).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some((meta.modified().ok()?, meta.len()))
}

/// What is set in the file that a running window cannot take up: it is for
/// the next time Cursio opens.
pub(crate) fn for_next_time(old: &Config, new: &Config) -> Vec<&'static str> {
    let mut later = Vec::new();
    if old.terminal.swap_ctrl_cmd != new.terminal.swap_ctrl_cmd {
        later.push(tr!("the swap of Control and Command"));
    }
    // The system's Reduce transparency and Increase contrast are read once, at the start, and the glass and the edges follow them
    // then; `reduce_motion` is applied at once (`apply_config`).
    if old.font.family != new.font.family {
        later.push(tr!("the font"));
    }
    if old.terminal.scrollback != new.terminal.scrollback {
        later.push(tr!("the scrollback"));
    }
    if old.window.width != new.window.width || old.window.height != new.window.height {
        later.push(tr!("the window size"));
    }
    if old.hotkey.over_fullscreen != new.hotkey.over_fullscreen {
        later.push(tr!("showing over full-screen apps"));
    }
    later
}

/// How `Shell::quit_and_end`, the one function that does what `Quit and End All Panes` does, was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndAsked {
    /// By the command itself (its key, the menu, the palette): where the end would stop something the first press asks and the same press again answers (`Shell::asks_before_ending`). The app quits after the end.
    ByCommand,
    /// After the yes to a question that a row of Settings put (`SettingsEvent::QuitAndEnd`, the sheet `Leave`): that yes was the answer, so the window asks nothing more. The app quits after the end.
    Answered,
    /// After the yes of the row `Session server` (`SettingsEvent::EndAndOpenAgain`): `Answered`, and where the window can open Cursio again it does, once the panes ended (`Shell::reopen`).
    AnsweredToOpenAgain,
}

impl EndAsked {
    /// Whether the window puts its own question first.
    fn asks(self) -> bool {
        self == EndAsked::ByCommand
    }

    /// Whether Cursio is opened again once the panes ended and the app quit.
    fn opens_again(self) -> bool {
        self == EndAsked::AnsweredToOpenAgain
    }
}

/// Whether a quit, or the close of a window, ends the programs of its panes where a person is there to be asked: the window holds the panes alone (no server kept them: `Holder::ThisWindow`,
/// `connect_or_inside`) and nobody scripted the run. Where a server holds them they outlive the window and the app, and nothing is asked.
fn ends_the_panes(holder: &crate::session::Holder, scripted: bool) -> bool {
    !scripted && *holder == crate::session::Holder::ThisWindow
}

/// How long the row that was answered has to draw what it says before the panes end: the end waits for the server, up to ten seconds, and draws nothing while it does.
const ROW_DRAWS_FIRST: Duration = Duration::from_millis(100);

/// What the window does to open Cursio again once its panes ended and it quit: it hands the opening to a helper that outlives the app (`mac_install::open_again`, `win_install::reopen::open_again`). A function,
/// so that a test puts its own and nothing ever starts an app.
type Reopen = std::rc::Rc<dyn Fn() -> Result<(), String>>;

/// The way back where this app can open itself again: on a Mac, in an app that can be replaced (`mac_install::here`), and on Windows, in an install that has the small program beside its builds
/// (`win_install::beside::this_install`), which is where an update starts the new build the same way. A build run from `target/` and every other system have none, and then the row `Session server` says
/// that the person opens Cursio.
fn way_back() -> Option<Reopen> {
    if let Some(install) = crate::win_install::beside::this_install() {
        let programs = crate::win_install::reopen::Programs::of(&install);
        return Some(std::rc::Rc::new(move || crate::win_install::reopen::open_again(&programs)));
    }
    let app = crate::mac_install::here().app()?.to_path_buf();
    let programs = crate::mac_install::Programs::system();
    Some(std::rc::Rc::new(move || crate::mac_install::open_again(&programs, &app)))
}

/// How a computer is reached: ssh is asked, and what answers comes back, or why nothing did. A function, so that a test puts its own and nothing ever starts ssh.
type Reach = fn(&MachineConfig, &crate::ssh_ask::Hub) -> std::io::Result<Held>;

/// Reaches a computer over ssh as its entry in the file says: what ssh asks on the way is put to the window that the hub belongs to.
fn reach_by_ssh(spec: &MachineConfig, questions: &crate::ssh_ask::Hub) -> std::io::Result<Held> {
    Session::remote(spec, Some(questions)).map(Held::new)
}

/// What one machine is doing.
enum Slot {
    /// ssh is being asked for a connection.
    Connecting { _task: Task<()> },
    Ready {
        workspace: Entity<Workspace>,
        /// What the shell listens to of this workspace, for as long as the slot is: a computer that is let go of takes them with it.
        _events: Vec<Subscription>,
    },
    /// It could not be reached; this says why.
    Failed(String),
}

struct Machine {
    name: String,
    /// How to reach it; `None` for this Mac.
    spec: Option<MachineConfig>,
    slot: Slot,
}

/// The frame that is being drawn over the screen: its window, and what it
/// covers.
struct RegionPanel {
    handle: gpui_kit::AnyWindowHandle,
    view: Entity<RegionView>,
    /// The screen it covers, and how tall the main screen is.
    screen: Frame,
    main_height: f64,
    /// Cursio's own window had the keyboard when the frame was asked for: it
    /// is to have it back.
    window_had_keyboard: bool,
    /// Whether what is said is listened to once the picture is taken.
    talk: bool,
    _events: Subscription,
}

pub struct Shell {
    config: Config,
    machines: Entity<Machines>,
    /// One for every chip, in the same order; the first is this Mac.
    list: Vec<Machine>,
    active: usize,
    /// The machine that was in front last time: it is brought to the front
    /// once it is connected, unless the user went somewhere else meanwhile.
    restore_front: Option<String>,
    /// The files that are being sent to each computer, which letting go of the computer ends (`close_machine`).
    sendings: crate::transfer::Sendings,
    /// How a computer is reached (`reach_by_ssh`).
    reach: Reach,
    focus: FocusHandle,
    /// The system's number for the window, which the `shot` step hands to the program that takes a screen's picture of it. Windows has no such
    /// program (its `shot` is the offscreen build's own picture), so nothing there reads it and the field is not there (`dead_rules`: what one system reads
    /// stands behind that system's `cfg`, not behind `allow(dead_code)`).
    #[cfg(not(windows))]
    pub window_number: Option<u32>,

    /// A test: nothing outside the window is touched.
    scripted: bool,
    /// The window outlives being closed: it is hidden, and comes back with
    /// the shortcut, the menu bar icon or the Dock icon.
    resident: bool,
    /// Windows: the icon in the notification area and the keys that work from any program, which are what the window comes back with (`place`).
    #[cfg(windows)]
    place: place::Place,
    visible: bool,
    style: SummonStyle,
    shown_at: Instant,
    /// Where the ordinary window was while the other kind is on show.
    #[cfg(target_os = "macos")]
    normal_frame: Option<Frame>,
    /// A slide in progress.
    motion: Option<Task<()>>,
    #[cfg(target_os = "macos")]
    hotkey: Option<Hotkey>,
    /// Why the shortcut is not in use, when it is wanted and could not be had.
    hotkey_problem: Option<String>,
    /// The window comes over full-screen apps, and Cursio has no Dock icon.
    over_fullscreen: bool,
    /// Tells the system what happens while the window is away.
    notifier: Notifier,
    /// Windows: what makes the taskbar button of the window flash (`flash_if_asked`), which is GPUI's own `Window::request_attention`. It is a field
    /// so that a test puts a recorder where the system would be called.
    #[cfg(windows)]
    flash: fn(&Window),
    /// Windows: the number laid over the taskbar button of the window (`os_taskbar`), as the Mac's badge is on the Dock icon. It is made when it is
    /// first wanted, because it wants the handle of the window, and only for a window that a person uses: a script has none (a test puts one in).
    #[cfg(windows)]
    taskbar: Option<crate::os_taskbar::Button<Box<dyn crate::os_taskbar::Overlay>>>,
    /// Dictation: the microphone, the words, and the pill that shows them.
    voice: Voice,
    /// Where the talk that is going on began, so that its words go there when they come and nowhere else (`dictation_target.rs`).
    dictating: Option<dictation_target::Begun>,
    /// The talk that the microphone of the strip over a shared screen began, while its microphone is open (`strip_voice.rs`).
    strip_talk: Option<strip_voice::Going>,
    /// How many times the computer in front changed: a talk that began on one has nothing to do with another.
    computers_moved: u64,
    #[cfg(target_os = "macos")]
    voice_hotkey: Option<Hotkey>,
    voice_problem: Option<String>,
    share_problem: Option<String>,
    talk_key: crate::dictation::TalkKey,
    #[cfg(target_os = "macos")]
    key_watch: Option<Task<()>>,
    #[cfg(target_os = "macos")]
    _share_registration: Option<hotkey::Registration>,
    /// The key that brings the card of the agent that wants the user most.
    #[cfg(target_os = "macos")]
    inbox_hotkey: Option<Hotkey>,
    inbox_problem: Option<String>,
    /// The key that has the user draw a frame round something on the screen.
    region_hotkey: Option<Hotkey>,
    region_problem: Option<String>,
    /// The key that takes a picture of the window in front, and what is kept of the capture from one press to the next (`window_capture_key.rs`).
    #[cfg(any(not(windows), test))]
    capture: window_capture_key::Keeping,
    capture_problem: Option<String>,
    /// The key that goes to the agent that has waited longest, and where it went last.
    #[cfg(target_os = "macos")]
    waiting_hotkey: Option<Hotkey>,
    waiting_problem: Option<String>,
    waiting_jumped: rail::Jumped,
    /// What the menu on the app's icon was given last (`dock_menu`).
    dock: crate::dock_menu::Kept,
    /// Everything that waits for the user, once each, however many places say it (see `asking`).
    asks: crate::waiting::Queue,
    /// The ask that the answer held on the rail was picked for, and the pane it is of: it goes to that ask, or to none.
    rail_asked: Option<(rail::Key, crate::waiting::Id)>,
    /// What the card of the pane showed when the answer held on the rail was pressed, where it was the choices of a question that a Thread asks
    /// (`thread_offers`): the press goes to a question that still shows exactly that, or to none.
    rail_asked_as: Option<(rail::Key, menu::Menu)>,
    /// The number (`rail_answers`) of the answer that a card of the Board picked, while it is held or on its way: how it ends is told to that card
    /// and leaves the rail as it is, for a person who answers on the Board has asked nothing of the rail (`answer_from_board`).
    rail_from_board: Option<u64>,
    /// What the agent of a card of the Board had last said of itself (`Workspace::pane_status_serial`) when the answer held for it was picked: the
    /// answer is typed only while the agent has said nothing since, for one that went on (a new question, with the same offers) asks something else.
    rail_said: Option<(rail::Key, Option<u64>)>,
    /// What the queue said the agent of a computer that is not open asked when an answer was picked for it on the rail's card: a computer that is not open has one name in
    /// the queue for what its agent asks next, and the computer checks the label alone, so the words are what tells the question that was picked for from a next one that offers the same.
    rail_asked_words: Option<(rail::Key, String)>,
    /// How many asks the counts were last told of (those of a muted tab are not counted, `counted_asks`), how many were answered from the
    /// rail, and the last answer that was refused.
    asks_counted: usize,
    /// What the watched computers asked of the user the last time they could be reached (see `sync_asks`).
    asks_kept: Vec<crate::waiting::Item>,
    asks_answered: usize,
    asks_refused: Option<crate::waiting::Refused>,
    /// The frame, while it is up.
    region: Option<RegionPanel>,
    /// The quick-entry bar, when it is up, and what is kept of it from one time to the next (`shell/quick.rs`).
    quick: quick::Quick,
    /// The Quick Terminal: its panel when it is up, the shell that lives in it, and the key that shows it (`shell/quick_terminal.rs`).
    quick_terminal: quick_terminal::QuickTerminal,
    /// The picture that was taken last, and what was last said of the
    /// pointing, for a test to look at.
    region_last: Option<PathBuf>,
    region_note: Option<String>,
    /// How many pictures were asked for, to tell them apart.
    region_count: u32,
    region_task: Option<Task<()>>,
    /// When the picture of a frame began to be taken: the key pressed in the seconds after is left alone.
    region_taking: Option<Instant>,
    /// The shortcuts are let go of while one is recorded in the settings:
    /// what is pressed is then a key to be named, rather than a command.
    shortcuts_paused: bool,
    /// Time is being told to the dictation.
    voice_ticking: bool,
    dictation_input: Option<Task<()>>,
    voice_tasks: Vec<Task<()>>,
    /// A spoken conversation with the agent of a Thread: its engine, its panel, and what is tied to it (`call.rs`). Dictation is the field above and is left as it is.
    talk: call::Talk,
    #[cfg(target_os = "macos")]
    _registration: Option<hotkey::Registration>,
    #[cfg(target_os = "macos")]
    _voice_registration: Option<hotkey::Registration>,
    #[cfg(target_os = "macos")]
    _inbox_registration: Option<hotkey::Registration>,
    #[cfg(target_os = "macos")]
    _region_registration: Option<hotkey::Registration>,
    #[cfg(target_os = "macos")]
    _waiting_registration: Option<hotkey::Registration>,
    /// The key of the capture of the window in front, while the capture is on (`window_capture_key::wanted`).
    #[cfg(target_os = "macos")]
    _capture_registration: Option<hotkey::Registration>,
    /// The keys of the rail's tiles that the system has given (`tile_keys.rs`).
    #[cfg(target_os = "macos")]
    tile_keys: tile_keys::Held,
    #[cfg(target_os = "macos")]
    status: Option<crate::statusbar::StatusItem>,
    /// The rail at the edge of the screen: the agents, and the card of one.
    rail: Host,
    /// The agent whose card is open.
    rail_card: Option<rail::Key>,
    /// Keeps the open card up to date while time passes.
    rail_task: Option<Task<()>>,
    /// Whether a card was open when the rail was last put in order.
    rail_card_open: bool,
    /// An answer picked on the card, held back for a moment for the user to
    /// take it back; at most one is held at a time.
    rail_pending: Option<rail::Pending>,
    rail_pending_task: Option<Task<()>>,
    /// Whether the pointer is on the rail, from the looks that are taken at
    /// it now and then while the rail can shrink to a strip.
    rail_pointer: rail::Pointer,
    rail_watch: Option<Task<()>>,
    /// The rail is being taken along the edge by a hand: the task that
    /// follows the pointer, and whether it has moved at all.
    rail_drag: Option<Task<()>>,
    rail_moving: bool,
    /// A plate that was let go of under the threshold is going back to the edge: the task that moves it (`spring_back_rail`).
    rail_spring: Option<Task<()>>,
    /// The taps that the hand was given for pulling the rail, last sixteen: a script reads them in the rail's report (`feel`).
    rail_taps: Vec<rail::pull::Tap>,
    /// When the last drag ended: the click that comes of the button going up
    /// on the rail is not one.
    rail_dragged: Option<Instant>,
    /// How many answers were picked, to tell them apart.
    rail_answers: u64,
    /// The computers that are watched whether or not they are open: asked now and then, and what they say is on the rail.
    far: Watching,
    /// The card was brought with the inbox key: when it is answered, the next
    /// agent that wants the user is shown, until there is none.
    rail_inbox: bool,
    /// The settings, while they are open: a window of their own (`settings_window.rs`).
    settings_window: Option<settings_window::SettingsWindow>,
    /// Where the settings window stood the last time it was seen (each move and each resize notes it), for the next opening and the file that the next run reads.
    settings_frame: Option<WindowState>,
    /// The sheet of Customize, while it is open over the window: the settings' own view with no pages beside it.
    customize: Option<Entity<SettingsView>>,
    _customize_events: Option<Subscription>,
    /// What a person kept of the settings when they were last put away (`SettingsMemory`: where the page was scrolled to, the words of the search, the folds that were open, the project
    /// that `This project` meant), which the next opening gives to the view it makes. None until the settings have been put away once; a value of the running program only.
    settings_memory: Option<crate::settings_ui::SettingsMemory>,
    /// The welcome, while it is open over the window.
    welcome: Option<Entity<WelcomeView>>,
    _welcome_events: Option<Subscription>,
    /// What the config file was when it was last looked at (by the window
    /// itself, when it wrote it, or by the clock).
    config_seen: Option<Stamp>,
    /// Looks at the config file now and then.
    config_watch: Option<Task<()>>,
    /// Looks at what Windows says of transparency now and then (`system_display`).
    display_watch: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    /// The dialog that brings another terminal's settings along, while it is open over the window (and over the welcome
    /// or the settings that asked for it).
    import: Option<Entity<ImportView>>,
    _import_events: Option<Subscription>,
    /// The sheet that helps with a connection that does not work, while it is open over the window (`shell/connection_help.rs`).
    help: Option<connection_help::HelpOpen>,
    _help_events: Option<Subscription>,
    /// The one ask of Cursio for Secure Keyboard Entry that the system may hold (`secure_input.rs`); the window is a process's only shell.
    secure: crate::secure_input::Keeper,
    /// The folder of the looks that a person writes by hand, listened to (`schemes_heard.rs`).
    schemes_listening: schemes_heard::Listening,
    /// The sheet that edits a colour scheme, while it is open over the window (`theme_editor.rs`).
    theme_editor: Option<theme_editor::OpenEditor>,
    /// The card that chooses what stands behind the Threads, while it is open over the window; the settings step aside while it is (`scene.rs`).
    scene_card: Option<scene::OpenCard>,
    /// A scene of a copy that is not on, picked in the card, while the person is asked whether to turn the copy on: written after their yes to that copy, and never otherwise (`scene.rs`).
    trial_pick: Option<scene::Waiting>,
    /// What ssh asks while a Computer is reached, answered in the window (`ssh_ask.rs`, `shell/ssh_questions.rs`): the questions of every attempt of this window,
    /// the card of the one in front, and the ones whose card was put away (they stay open for ssh and the menu of their Computer brings the card back).
    questions: crate::ssh_ask::Hub,
    ask: Option<Entity<crate::ssh_ask_ui::AskView>>,
    _ask_events: Option<Subscription>,
    put_away: Vec<u64>,
    ask_watch: Option<Task<()>>,
    /// The sheet of the remark key, while it is up and for the moment after it (`remark.rs`): only a trial window has one.
    remark: Option<remark::OpenRemark>,
    /// How Cursio is opened again once the panes ended at the yes of the row `Session server` (`way_back`); none where it cannot be, and then the row says that the person opens it.
    reopen: Option<Reopen>,
}

/// What the end of the welcome starts once the card has gone.
enum Start {
    /// Nothing: the first tab is where the person is.
    Nothing,
    /// A folder, opened as Open Folder opens one: nobody was chosen on the card.
    Folder(std::path::PathBuf),
    /// The first Thread of the agent that was chosen, in the folder that was picked or, with none, where a new Thread opens.
    Thread(welcome::Agent, Option<std::path::PathBuf>),
}

impl Shell {
    pub fn new(
        scheme: &'static theme::Scheme,
        config: Config,
        session: Session,
        state: State,
        scripted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(target_os = "macos")]
        let window_number = crate::macos::window_number(window);
        #[cfg(all(not(target_os = "macos"), not(windows)))]
        let window_number = None;
        // The other windows of the app leave the questions of a quit to this one.
        quit_elsewhere::first_window_is(window, cx);

        // A family that the file does not name is the one this Mac is best at: its text system is asked, once.
        let mut config = config;
        config.font.settle_for(crate::termfont::installed(cx));
        crate::start_log::once("fonts_listed");
        let config_over_fullscreen = config.hotkey.over_fullscreen;
        // What the system is told of a banner hides what is private from the first one on, as the windows do (`apply_config` says it again when the file changes).
        let mut notifier = Notifier::new(!scripted);
        // An ask is named after what the queue calls it, and a banner of an earlier run can be pressed in this one: the numbers of the asks begin where no earlier run got to.
        let asks = crate::waiting::Queue::starting_at(notifier.first_ask_number());
        notifier.set_hidden(config.hide_private);
        // The rail's windows are given their Spaces as they open: they are to know what the file says by then.
        #[cfg(target_os = "macos")]
        crate::macos::set_rail_everywhere(config.rail_everywhere());
        widgets::set_agent_icons(config.agent_icons);
        widgets::set_bot_icons(config.bot_icons);
        // The voice that reads a reply is the one that the file names, from the first reply this window says (`voice::sample::chosen_in`).
        crate::voice::reader::floor::configure(&config.voice);
        crate::mark::set_shell_icons(config.shell_icons);
        crate::mark::set_tab_icon_tint(config.tab_icon_tint);
        crate::mark::stack::set_count(config.tab_icon_count.cards());
        // The scenes that THIS computer's plugins give the ground behind an empty Thread are read before the setting, so that the key of one finds its entry (b2698).
        crate::chat_ui::backdrops::set_scenes(crate::plugin_scenes::here(&config));
        crate::chat_ui::set_thread_background(&config.thread_background);
        crate::chat_ui::set_thread_projects(&config);
        crate::scale::set(config.ui_scale, config.density);
        crate::code_look::set(config.font.code_size);
        crate::design::set_pane_style(config.pane_style);
        crate::design::sheet::set_surface(config.pane_surface);
        crate::limits::set_showing_left(config.limits_left);
        // Which marks a tab may wear is the notification grid's Mark column.
        notify::marks::set(&config);
        // What Tab offers learns the aliases of the user's own zsh, out of the way.
        if config.terminal.tab_menu && !scripted {
            crate::complete::refresh_aliases();
        }
        let (voice, heard) = Voice::new(config.voice.clone(), Senses::system(), scripted);
        let this_mac = machines::this_mac();
        let known: Vec<Known> = config
            .machines
            .iter()
            .map(|machine| Known {
                name: machine.name.clone().into(),
                host: machine.host.clone().into(),
            })
            .collect();
        let machines = cx.new(|_| Machines::new(this_mac.clone(), known));
        let local = cx.new(|cx| {
            Workspace::new(
                scheme,
                config.clone(),
                session,
                state.clone(),
                None,
                machines.clone(),
                window,
                cx,
            )
        });
        let mut rail = Host::new(
            local.read(cx).theme,
            SharedString::from(config.font.family.clone()),
            config.rail.show,
            state.rail_side.unwrap_or(config.rail.side),
            scripted,
            cx,
        );
        rail.at = state.rail_at.map_or(rail::MIDDLE, |at| at.clamp(0.0, 1.0));
        rail.peeks = config.rail.peeks;
        // The order the person chose for the slots is the one they come back to; the first list of the slots is put in it.
        rail::set_sort_mode(rail::SortMode::from_saved(state.rail_sort.as_deref()));
        let subscriptions = vec![
            cx.subscribe_in(&rail.state, window, Self::on_rail),
            // Whatever the agents do shows in the rail.
            cx.observe_in(&local, window, |this, source, window, cx| {
                this.refresh_rail(window, cx);
                this.follow_secure_input(window, cx);
                this.far_tabs_changed(&source, cx);
                // The Updates page of the settings window says how the update from this window stands.
                this.tell_the_update(&source, cx);
                // A number that counts what works, what failed or what finished is counted again as a tab says something new.
                if this.dock_follows_the_tabs() {
                    this.refresh_attention(window, cx);
                }
            }),
            cx.subscribe_in(&machines, window, Self::on_machines),
            cx.observe_in(&machines, window, |this, _, window, cx| {
                this.refresh_attention(window, cx);
                this.refresh_rail(window, cx);
                cx.notify();
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                this.activation_changed(window, cx)
            }),
        ];
        let events = cx.subscribe_in(&local, window, Self::on_workspace);
        // Off, the window was made and not put on the screen (`show_window_on_launch`, `launch.rs`): the shell starts as a window that was sent away has it.
        let opens = launch::opens_the_window(&config, scripted, scripted || welcome::seen());
        let mut shell = Shell {
            config,
            machines,
            list: vec![Machine {
                name: this_mac,
                spec: None,
                slot: Slot::Ready {
                    workspace: local,
                    _events: vec![events],
                },
            }],
            active: 0,
            restore_front: state.machine.clone(),
            sendings: Default::default(),
            reach: reach_by_ssh,
            focus: cx.focus_handle(),
            #[cfg(not(windows))]
            window_number,
            scripted,
            resident: false,
            #[cfg(windows)]
            place: place::Place::default(),
            visible: opens,
            style: SummonStyle::Window,
            shown_at: Instant::now(),
            #[cfg(target_os = "macos")]
            normal_frame: None,
            motion: None,
            #[cfg(target_os = "macos")]
            hotkey: None,
            hotkey_problem: None,
            over_fullscreen: state.fullscreen.unwrap_or(config_over_fullscreen),
            notifier,
            #[cfg(windows)]
            flash: if scripted { leave_alone } else { flash_the_button },
            #[cfg(windows)]
            taskbar: None,
            voice,
            dictating: None,
            strip_talk: None,
            computers_moved: 0,
            #[cfg(target_os = "macos")]
            voice_hotkey: None,
            voice_problem: None,
            share_problem: None,
            talk_key: Default::default(),
            #[cfg(target_os = "macos")]
            key_watch: None,
            #[cfg(target_os = "macos")]
            _share_registration: None,
            #[cfg(target_os = "macos")]
            inbox_hotkey: None,
            inbox_problem: None,
            region_hotkey: None,
            region_problem: None,
            #[cfg(any(not(windows), test))]
            capture: window_capture_key::Keeping::new(scripted),
            capture_problem: None,
            #[cfg(target_os = "macos")]
            waiting_hotkey: None,
            waiting_problem: None,
            waiting_jumped: rail::Jumped::default(),
            dock: crate::dock_menu::Kept::default(),
            asks,
            rail_asked: None,
            rail_asked_as: None,
            rail_from_board: None,
            rail_said: None,
            rail_asked_words: None,
            asks_counted: 0,
            asks_kept: Vec::new(),
            asks_answered: 0,
            asks_refused: None,
            region: None,
            quick: quick::Quick::default(),
            quick_terminal: quick_terminal::QuickTerminal::default(),
            region_last: None,
            region_note: None,
            region_count: 0,
            region_task: None,
            region_taking: None,
            shortcuts_paused: false,
            voice_ticking: false,
            dictation_input: None,
            voice_tasks: Vec::new(),
            talk: call::Talk::default(),
            #[cfg(target_os = "macos")]
            _registration: None,
            #[cfg(target_os = "macos")]
            _voice_registration: None,
            #[cfg(target_os = "macos")]
            _inbox_registration: None,
            #[cfg(target_os = "macos")]
            _region_registration: None,
            #[cfg(target_os = "macos")]
            _waiting_registration: None,
            #[cfg(target_os = "macos")]
            _capture_registration: None,
            #[cfg(target_os = "macos")]
            tile_keys: tile_keys::Held::default(),
            #[cfg(target_os = "macos")]
            status: None,
            rail,
            rail_card: None,
            rail_task: None,
            rail_card_open: false,
            rail_pending: None,
            rail_pending_task: None,
            rail_pointer: rail::Pointer::default(),
            rail_watch: None,
            rail_drag: None,
            rail_moving: false,
            rail_spring: None,
            rail_taps: Vec::new(),
            rail_dragged: None,
            rail_answers: 0,
            far: Watching::new(),
            rail_inbox: false,
            settings_window: None,
            settings_frame: None,
            customize: None,
            _customize_events: None,
            settings_memory: None,
            welcome: None,
            _welcome_events: None,
            config_seen: config_stamp(),
            config_watch: None,
            display_watch: None,
            _subscriptions: subscriptions,
            import: None,
            _import_events: None,
            help: None,
            _help_events: None,
            secure: crate::secure_input::Keeper::new(crate::secure_input::system()),
            schemes_listening: schemes_heard::Listening::default(),
            theme_editor: None,
            scene_card: None,
            trial_pick: None,
            questions: crate::ssh_ask::Hub::new(),
            ask: None,
            _ask_events: None,
            put_away: Vec::new(),
            ask_watch: None,
            remark: None,
            reopen: way_back(),
        };
        shell.style = state.style.unwrap_or(shell.config.hotkey.style);
        // Permission answers may arrive between recordings.
        let mut heard = heard;
        let listener = cx.spawn_in(window, async move |this, cx| {
            while let Some(heard) = heard.next().await {
                let told = this.update_in(cx, |this, window, cx| this.on_heard(heard, window, cx));
                if told.is_err() {
                    break;
                }
            }
        });
        shell.keep_voice_task(listener);
        shell.set_up_summoning(window, cx);
        shell.watch_config(window, cx);
        shell.watch_display(window, cx);
        shell.watch_memory(window, cx);
        shell.watch_schemes(window, cx);
        shell.listen_for_questions(window, cx);
        crate::app::show_secure_keyboard_entry_checked(shell.config.secure_keyboard_entry, cx);
        // The first time, the welcome comes by itself.
        if !scripted {
            shell.show_welcome_once(window, cx);
        }
        // What was open last time is opened again, in the background. A Computer that the settings no longer have is not opened, and that is said
        // once, in a note, with its name (b1623): it was left out without a word. The layout stops naming it with the next save.
        let mut gone: Vec<&str> = Vec::new();
        for name in &state.machines {
            if shell.config.machines.iter().any(|machine| machine.name == *name) {
                shell.open_machine(name, false, window, cx);
            } else {
                gone.push(name);
            }
        }
        if let Some(words) = crate::config::computers_gone_words(&gone) {
            shell.publish_extras(cx);
            shell.local().update(cx, |workspace, cx| workspace.say_here(words, false, cx));
        }
        shell.sync_watches(window, cx);
        shell.refresh_rail(window, cx);
        shell
    }

    /// This Mac's workspace.
    pub fn local(&self) -> Entity<Workspace> {
        match &self.list[0].slot {
            Slot::Ready { workspace, .. } => workspace.clone(),
            _ => unreachable!("this Mac is always ready"),
        }
    }

    /// The workspace in front, once it is connected.
    pub fn workspace(&self) -> Option<Entity<Workspace>> {
        match &self.list.get(self.active)?.slot {
            Slot::Ready { workspace, .. } => Some(workspace.clone()),
            _ => None,
        }
    }

    fn position_of(&self, workspace: &Entity<Workspace>) -> Option<usize> {
        self.list.iter().position(|machine| {
            matches!(&machine.slot, Slot::Ready { workspace: other, .. } if other == workspace)
        })
    }

    // ---- machines ----------------------------------------------------------

    /// Brings a machine to the front, connecting to it first when it is not
    /// open. With `front` false it is only opened.
    ///
    /// A computer that was disconnected (`computers_disconnected`, b4147) is opened only by a person's word: with `front` true its name is taken off the list, the file is saved
    /// and it is connected as any other is; with `front` false, which is every way in that nobody asked for, nothing happens and nothing is written.
    pub fn open_machine(&mut self, name: &str, front: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pick) = self.connect_pick(name)
            && (!front || !self.picks(&[pick], window, cx))
        {
            return;
        }
        if let Some(ix) = self.list.iter().position(|machine| machine.name == name) {
            if front {
                if matches!(self.list[ix].slot, Slot::Failed(_)) {
                    self.retry(ix, window, cx);
                }
                self.select(ix, window, cx);
            }
            return;
        }
        let Some(spec) = self.config.machines.iter().find(|machine| machine.name == name).cloned()
        else {
            return;
        };
        let ix = self.list.len();
        self.machines.update(cx, |machines, cx| {
            machines.push(
                Chip {
                    name: spec.name.clone().into(),
                    host: Some(spec.host.clone().into()),
                    status: Status::Connecting,
                    attention: 0,
                },
                cx,
            );
        });
        let task = self.connect(spec.clone(), window, cx);
        self.list.push(Machine {
            name: spec.name.clone(),
            spec: Some(spec),
            slot: Slot::Connecting { _task: task },
        });
        if front {
            self.select(ix, window, cx);
        } else {
            self.publish_extras(cx);
            cx.notify();
        }
    }

    /// Asks for the connection without holding up the window. The session is made in the background and may be made after the
    /// computer was let go of (which drops this task, not the thread that is still reaching it): `Held` closes it then.
    fn connect(&mut self, spec: MachineConfig, window: &Window, cx: &mut Context<Self>) -> Task<()> {
        let name = spec.name.clone();
        let questions = self.questions.clone();
        let reach = self.reach;
        cx.spawn_in(window, async move |this, cx| {
            let outcome = cx.background_executor().spawn(async move { reach(&spec, &questions) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.connected(&name, outcome, window, cx));
        })
    }

    fn connected(
        &mut self,
        name: &str,
        outcome: std::io::Result<Held>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.list.iter().position(|machine| machine.name == name) else {
            // Closed while it was being reached: what was reached is closed as it is dropped.
            self.tell_reconnect(name, None, Reconnect::Closed, cx);
            return;
        };
        // Where this connection went: what the settings are told it was of, so that a press on another host that has the name now does not take it for its own.
        let went_to = self.list[ix].spec.clone();
        match outcome {
            Ok(session) => {
                let session = session.take();
                let (scheme, font_size) = {
                    let local = self.local();
                    let local = local.read(cx);
                    // The look this window keeps, and not one that is only being tried on it: the new window has no way back from that.
                    (local.scheme_for_a_new_window(), local.font_size())
                };
                let mut state = State::load_for(Some(name));
                state.font_size = Some(font_size);
                let config = self.config.clone();
                let machines = self.machines.clone();
                let machine = name.to_string();
                let workspace = cx.new(|cx| {
                    Workspace::new(scheme, config, session, state, Some(machine), machines, window, cx)
                });
                // Both go with the slot: held by the shell for good, one for each computer that was ever opened would stay, and call
                // back for a computer that is gone.
                let events = vec![
                    cx.subscribe_in(&workspace, window, Self::on_workspace),
                    cx.observe_in(&workspace, window, |this, source, window, cx| {
                        this.refresh_rail(window, cx);
                        this.follow_secure_input(window, cx);
                        this.far_tabs_changed(&source, cx);
                    }),
                ];
                let in_front = self.active == ix;
                workspace.update(cx, |workspace, cx| workspace.set_in_front(in_front, cx));
                self.list[ix].slot = Slot::Ready {
                    workspace: workspace.clone(),
                    _events: events,
                };
                self.machines.update(cx, |machines, cx| {
                    machines.set_by_hand(name, false, cx);
                    machines.set_told(name, None, cx);
                    machines.set_status(name, Status::Ready, cx);
                });
                // Its tabs are known now: the list of the window in front has them under the computer's heading.
                self.publish_far_tabs(Some(ix), cx);
                // A start that named this computer while it was being reached (`start_on`): the computer comes to the front and the tab is made in its window.
                if let Some(start) = self.far.take_start(name) {
                    self.select(ix, window, cx);
                    workspace.update(cx, |workspace, cx| workspace.start_choice(&start.id, start.folder, &start.words, window, cx));
                } else if let Some((pane, anchor)) = self.far.take_reveal(name) {
                    // The Thread may have moved since the banner was sent. Rail presses without an address still name the pane itself.
                    self.select(ix, window, cx);
                    workspace.update(cx, |workspace, cx| workspace.reveal_banner(pane, anchor.as_ref(), window, cx));
                } else if self.restore_front.as_deref() == Some(name) {
                    self.select(ix, window, cx);
                } else if in_front {
                    workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
                }
                self.tell_reconnect(name, went_to.as_ref(), Reconnect::Connected, cx);
            }
            Err(error) => {
                // A choice that waited for this computer is not started in another place: the computer is shown as it is. Nor is a press on one of its agents kept for the next time it is reached.
                self.far.drop_waiting(name);
                let told = crate::remote::told(&error);
                // Whether ssh has to ask a person something (a login, a host key never trusted): the menu of the computer's heading offers the line to type then (b3339).
                let by_hand = crate::remote::needs_of(&told).is_some_and(crate::remote::Needs::asks_by_hand);
                // The heading says why in words and its popover shows what ssh said (`Machines::told_of`): told before the status, so that no frame has a failure with no reason.
                let said = told.clone();
                let why = told.clone();
                self.list[ix].slot = Slot::Failed(told);
                self.machines.update(cx, |machines, cx| {
                    machines.set_by_hand(name, by_hand, cx);
                    machines.set_told(name, Some(said), cx);
                    machines.set_status(name, Status::Failed, cx);
                });
                self.tell_reconnect(name, went_to.as_ref(), Reconnect::Failed(why), cx);
            }
        }
        // The ports that it was asked to forward are made while it is open.
        if matches!(self.list[ix].slot, Slot::Ready { .. }) {
            crate::forward::retry_machine(name);
        }
        self.sync_forwards();
        cx.notify();
    }

    /// The forwards of each computer that is open are made, and those of a computer that the file no longer has are ended. A computer that is in the file and is not open (it is being reached again
    /// after `reconnect_machine`, or could not be) is left as it is: its forwards are connections of their own, and the ones that are up stay up while a person signs in or tries again. Those that were
    /// made for another host or port than the file gives it now are not left, open or not: nothing is made for the new one until it is open, but the old one's ports are not kept for it.
    fn sync_forwards(&self) {
        for machine in self.list.iter().filter(|machine| machine.spec.is_some()) {
            let open = matches!(machine.slot, Slot::Ready { .. });
            match self.config.machines.iter().find(|spec| spec.name == machine.name) {
                Some(spec) if open => crate::forward::sync(spec, &self.config.forwards),
                Some(spec) => crate::forward::retire_previous(spec),
                None => crate::forward::stop_machine(&machine.name),
            }
        }
    }

    /// The connection to a computer that is open is made again, to use what was just put there. What runs there is not
    /// ended: the window lets go of it and takes it up again. What was on its way to it is ended and not sent again, and what the computer kept is kept for the same computer only (`reconnect.rs`):
    /// its port forwards stay as they are and its layout comes back with its Threads; a host that has the name now holds neither.
    fn reconnect_machine(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.list.iter().position(|machine| machine.name == name) else {
            // Nothing is open under that name, so there is nothing to let go of: the row that asked is told, and does not wait for a connection that no one makes.
            self.tell_reconnect(name, None, Reconnect::NotOpen, cx);
            return;
        };
        let was_front = self.active == ix;
        self.let_go_to_reconnect(ix, window, cx);
        self.open_machine(name, was_front, window, cx);
        // A computer that is not in the list again was not opened (it left the file while it was open): no connection will end for the row to wait for.
        if !self.list.iter().any(|machine| machine.name == name) {
            self.tell_reconnect(name, None, Reconnect::Closed, cx);
        }
    }

    /// The settings are told how a `Reconnect now` ended. Their row says nothing of a connection that it did not ask for, so every end of a connection may be told. `of` is where that connection went (the
    /// entry of the list that it was of): the row takes the end for its press only when the press asked that host, so that a computer that had the name before, and was taken off the list and given
    /// to another host while it was held here, ends nothing of the press on the one that has the name now. None where nothing was open under the name, so that there is no host to name.
    fn tell_reconnect(&self, name: &str, of: Option<&MachineConfig>, end: Reconnect, cx: &mut Context<Self>) {
        self.in_settings_window(cx, |settings, _, cx| settings.computer_reconnected(name, of, end, cx));
    }

    /// A computer is called by another name (Settings, Computers, Rename) and the file says so: one that is open is let go of and opened again under the new name (its chip comes back
    /// after the ones that are open), and the layout it kept goes with the name, so that it comes back with its tabs. What runs there carries on, as it does when a computer is reconnected.
    fn machine_renamed(&mut self, from: &str, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.list.iter().position(|machine| machine.name == from);
        let was_front = open.is_some_and(|ix| self.active == ix);
        if let Some(ix) = open {
            self.drop_machine(ix, window, cx);
        }
        if let Err(problem) = crate::config::rename_state_file(from, to) {
            eprintln!("cursio: the layout of {from} could not be kept for {to}: {}", crate::io_words::why(&problem));
        }
        if open.is_some() {
            self.open_machine(to, was_front, window, cx);
        }
    }

    /// Files dropped on a tab of another computer are sent to the folder the tab is in, one after the other, and what
    /// became of them is told once. A file that is there already or is large is not sent from here: a drop is not a yes,
    /// and the settings ask. Letting go of the computer (`close_machine`: its Cancel while it connects, its Close) ends what is on its way to it.
    fn upload_dropped(&mut self, machine: &str, files: &[PathBuf], folder: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.config.machines.iter().find(|spec| spec.name == machine).cloned() else { return };
        let (files, folder) = (files.to_vec(), folder.to_string());
        let cancel = self.sendings.flag(machine);
        self.notifier.announce(tr!("Cursio"), &tr_f!("Sending to {machine}\u{2026}", machine = machine), cx);
        cx.spawn(async move |this, cx| {
            let said = cx
                .background_executor()
                .spawn(async move { crate::transfer::upload_dropped(&crate::remote::over(&spec), &spec.host, &files, &folder, &cancel) })
                .await;
            let _ = this.update(cx, |this, cx| this.notifier.announce(tr!("Cursio"), &said, cx));
        })
        .detach();
    }

    fn retry(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // With the entry that the file has now: a host, a port, a program or a key that was mended since the computer failed is what is tried (`reconnect.rs`).
        let Some(spec) = self.spec_to_try(ix) else {
            return;
        };
        let name = spec.name.clone();
        let task = self.connect(spec, window, cx);
        self.list[ix].slot = Slot::Connecting { _task: task };
        self.machines
            .update(cx, |machines, cx| machines.set_status(&name, Status::Connecting, cx));
        cx.notify();
    }

    /// What takes the computer called `name` off the list of the disconnected (`computers_disconnected`, b4147): the list without it, found as the file finds a computer. None for a computer
    /// that is not on the list, which is every computer that nobody disconnected.
    fn connect_pick(&self, name: &str) -> Option<Pick> {
        machines::presence::is_in(&self.config.computers_disconnected, name)
            .then(|| Pick::ComputersDisconnected(machines::presence::list_after(&self.config.computers_disconnected, name, machines::presence::Verb::Connect)))
    }

    /// Lets go of every computer that the file lists as disconnected, as removing it lets go of it: its window, its chip and its tabs in the list go, and what runs there carries on. Its entry
    /// stays. This Mac is never one of them, and a computer that is not open has nothing to let go of.
    fn let_go_of_the_disconnected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<String> = self
            .list
            .iter()
            .skip(1)
            .filter(|machine| machines::presence::is_in(&self.config.computers_disconnected, &machine.name))
            .map(|machine| machine.name.clone())
            .collect();
        for name in names {
            self.let_go(&name, window, cx);
        }
    }

    /// Lets go of the machine of that name, if it is open.
    pub fn let_go(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.list.iter().position(|machine| machine.name == name) {
            self.close_machine(ix, window, cx);
        }
    }

    /// Lets go of a machine: the window stops showing it, and what runs there
    /// carries on. Files that were being sent to it are not: the one on its way is
    /// ended and the others are not started (`transfer::upload_dropped`). The row of the settings that waits for
    /// a connection to it is told so at once, and does not keep waiting out the minute that it was given.
    pub fn close_machine(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix == 0 {
            return;
        }
        let Some((name, went_to)) = self.list.get(ix).map(|machine| (machine.name.clone(), machine.spec.clone())) else { return };
        // A choice or a press that waited for it to be reached is given up with it, and is not made good when it is opened for another reason.
        self.far.drop_waiting(&name);
        self.drop_machine(ix, window, cx);
        self.tell_reconnect(&name, went_to.as_ref(), Reconnect::Closed, cx);
    }

    /// What `close_machine` does to the window, without telling the settings: for a computer that is opened again at once (`reconnect_machine`, `machine_renamed`), whose end is
    /// told by the connection that comes.
    fn drop_machine(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_machine_keeping(ix, false, window, cx);
    }

    /// `drop_machine`, leaving the port forwards of the computer as they are when `keep_forwards`: a computer that is opened again at once and is still the same one (`reconnect_machine`) has connections
    /// of its own that need nothing of the new session, and ending them would close a port that is being used and make none of the ones that were made on demand again.
    fn drop_machine_keeping(&mut self, ix: usize, keep_forwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        if ix == 0 || ix >= self.list.len() {
            return;
        }
        let machine = self.list.remove(ix);
        if !keep_forwards {
            crate::forward::stop_machine(&machine.name);
        }
        self.sendings.end(&machine.name);
        self.questions.cancel(&machine.name);
        if let Slot::Ready { workspace, .. } = &machine.slot {
            workspace.update(cx, |workspace, cx| workspace.disconnect(cx));
        }
        drop(machine);
        let was_front = self.active == ix;
        self.machines.update(cx, |machines, cx| machines.remove(ix, cx));
        if self.active > ix {
            self.active -= 1;
        }
        if was_front {
            self.select(0, window, cx);
        } else {
            self.publish_extras(cx);
        }
        self.refresh_rail(window, cx);
        cx.notify();
    }

    pub fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.list.len() {
            return;
        }
        // Whatever was to be brought to the front is no longer the question:
        // the user has decided.
        self.restore_front = None;
        let came_home = self.active != 0 && ix == 0;
        if self.active != ix {
            self.computers_moved += 1;
        }
        self.active = ix;
        self.machines.update(cx, |machines, cx| machines.set_active(ix, cx));
        for (at, machine) in self.list.iter().enumerate() {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| workspace.set_in_front(at == ix, cx));
            }
        }
        match &self.list[ix].slot {
            Slot::Ready { workspace, .. } => {
                workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
            }
            _ => window.focus(&self.focus, cx),
        }
        if came_home {
            self.local().update(cx, |ws, cx| ws.read_versions_again(cx));
        }
        self.publish_extras(cx);
        // The window that was in front is a far one now and the one that is in front is not: the list of tabs is told the rows of each again.
        self.publish_far_tabs(None, cx);
        cx.notify();
    }

    /// The next or previous machine, going round.
    pub fn step_machine(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.list.len() as isize;
        if count > 1 {
            let ix = (self.active as isize + delta).rem_euclid(count) as usize;
            self.select(ix, window, cx);
        }
    }

    /// Shows the machines to choose from.
    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.workspace() {
            Some(workspace) => workspace,
            None => {
                self.select(0, window, cx);
                self.local()
            }
        };
        target.update(cx, |workspace, cx| workspace.open_machine_list(window, cx));
    }

    fn extras(&self) -> Extras {
        Extras {
            machines: self.list.iter().skip(1).map(|machine| machine.name.clone()).collect(),
            machine: (self.active != 0).then(|| self.list[self.active].name.clone()),
            // Only a style that was chosen is kept; the config decides the rest.
            style: (self.style != self.config.hotkey.style).then_some(self.style),
            fullscreen: (self.over_fullscreen != self.config.hotkey.over_fullscreen)
                .then_some(self.over_fullscreen),
            rail_side: (self.rail.side != self.config.rail.side).then_some(self.rail.side),
            rail_at: ((self.rail.at - rail::MIDDLE).abs() > 0.001).then_some(self.rail.at),
            rail_sort: rail::sort_mode(),
        }
    }

    /// Hands this Mac's workspace what is to be saved about the window.
    fn publish_extras(&self, cx: &mut Context<Self>) {
        let extras = self.extras();
        self.local()
            .update(cx, |workspace, cx| workspace.set_extras(extras, cx));
    }

    // ---- what the machines and workspaces say --------------------------------

    fn on_machines(
        &mut self,
        _: &Entity<Machines>,
        event: &MachinesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            MachinesEvent::Selected(ix) => self.select(*ix, window, cx),
            MachinesEvent::Closed(ix) => self.close_machine(*ix, window, cx),
            MachinesEvent::Browse => self.browse(window, cx),
            MachinesEvent::Reconnect(ix) => match self.list.get(*ix).map(|machine| &machine.slot) {
                Some(Slot::Ready { workspace, .. }) => workspace.update(cx, |workspace, cx| workspace.reconnect_now(cx)),
                // A computer that could not be reached the first time has no window to nudge: the try is made again, where the person is (the menu of its heading, b3339).
                Some(Slot::Failed(_)) => self.retry(*ix, window, cx),
                _ => {}
            },
            MachinesEvent::OpenTab { machine, tab } => self.open_tab_of(*machine, *tab, window, cx),
            MachinesEvent::SetUp(ix) => self.set_up_machine(*ix, None, window, cx),
            MachinesEvent::Answer(ix) => self.show_question_of(*ix, window, cx),
            MachinesEvent::SetUpForward { ix, local, remote } => self.set_up_machine(*ix, Some((*local, *remote)), window, cx),
        }
    }

    /// The line that logs in to the computer at `ix` by hand is typed into a new Terminal tab of this Mac, which is brought to the front so that it is seen: ssh asks
    /// there what it needs, and the Return is the person's (the same line as the `Set up in a Terminal tab` of the Computers page, `remote::setup_line`). The tab is followed as that
    /// page's is: the end of its command asks the Computer again where the Computers page of Settings is open (`WorkspaceEvent::SetUpEnded`). Begun beside one forward of the Computer that was refused a login
    /// (`forward`: its port here and its port there), the end of the command asks that forward to try now and tells nothing else (`Workspace::open_set_up_tab_for`).
    fn set_up_machine(&mut self, ix: usize, forward: Option<(u16, u16)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(machine) = self.list.get(ix) else { return };
        // The line goes to the host that the file has for the computer now, which is the one that a person who mended it wants to sign in to.
        let Some(line) = self.spec_now(ix).as_ref().and_then(crate::remote::setup_line) else { return };
        let name = machine.name.clone();
        self.select(0, window, cx);
        self.local().update(cx, |workspace, cx| workspace.open_set_up_tab_for(name, line, forward, window, cx));
    }

    fn on_workspace(
        &mut self,
        source: &Entity<Workspace>,
        event: &WorkspaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WorkspaceEvent::Emptied => self.emptied(source, window, cx),
            WorkspaceEvent::Appearance(appearance) => {
                for machine in &self.list {
                    if let Slot::Ready { workspace, .. } = &machine.slot {
                        // Every window of the list is told, the one named as the source too: a window that said it has the side already and is asked for nothing (`sync_appearance`), and the
                        // window of an agent that was taken out says it through the window it came from, which has not the side yet. The windows that hold an agent of a window are no part of
                        // the list: the window they came from tells them, the one that said it too.
                        workspace.update(cx, |workspace, cx| {
                            workspace.sync_appearance(*appearance, window, cx);
                            workspace.sync_appearance_in_agent_windows(*appearance, cx);
                        });
                    }
                }
                self.follow_the_side_picked(cx);
                cx.notify();
            }
            WorkspaceEvent::FontSize(size) => {
                for machine in &self.list {
                    if let Slot::Ready { workspace, .. } = &machine.slot
                        && workspace != source {
                            workspace.update(cx, |workspace, cx| workspace.sync_font_size(*size, cx));
                        }
                }
            }
            WorkspaceEvent::OpenMachine(name) => self.open_machine(name, true, window, cx),
            // One voice for one line (`own_words.rs`): the window to a person who is in it, the system to one who is away.
            WorkspaceEvent::Tell(text) => self.say_own_words(source, text, false, window, cx),
            WorkspaceEvent::TellError(text) => self.say_own_words(source, text, true, window, cx),
            WorkspaceEvent::Inbox => self.open_inbox(window, cx),
            WorkspaceEvent::ScheduleRuns => self.show_schedule_runs(window, cx),
            WorkspaceEvent::WhileAway => self.show_while_away(window, cx),
            WorkspaceEvent::PointAtScreen => self.point_at_screen(window, cx),
            WorkspaceEvent::QuickEntry => self.toggle_quick_entry(window, cx),
            WorkspaceEvent::QuickTerminal => self.quick_terminal_from_the_palette(window, cx),
            // The window of an agent answers its own way back (`agent_window.rs`); the first window has none to ask for.
            WorkspaceEvent::BackHome => {}
            WorkspaceEvent::Settings => self.open_settings(window, cx),
            // The palette's `Scene...`: the card that chooses what stands behind the Threads, tried behind it (`shell/scene.rs`).
            WorkspaceEvent::Scene => self.open_scene_card(window, cx),
            // The microphone's menu of a Thread, or its wave: a conversation with its agent (`call.rs`). The way it is begun in is the way that the next one begins (`call_mode_chosen`).
            WorkspaceEvent::Converse { pane, hands_free } => {
                self.begin_call(source, *pane, *hands_free, window, cx);
                self.call_mode_chosen(*hands_free, window, cx);
            }
            // A way of the strip that the conversation has in its Thread (`call.rs`).
            WorkspaceEvent::Call { pane, event } => self.call_pressed(source, *pane, event, window, cx),
            WorkspaceEvent::Welcome => self.open_welcome(window, cx),
            // The palette's `Import from another terminal...`: the dialog that brings another terminal's settings and colours along, the same one that the Terminal page opens.
            WorkspaceEvent::ImportFromTerminal => self.open_import(None, window, cx),
            // A Thread asked to keep a corrected word (`Workspace::keep_term`): the Thread is told how the write went, and a write that could not be made gives its offer back with the reason.
            WorkspaceEvent::Setting(pick @ Pick::VoiceTerm(edit)) => {
                let written = self.picks_said(std::slice::from_ref(pick), window, cx);
                source.update(cx, |workspace, cx| workspace.term_written(edit, written.as_ref().err().map(String::as_str), cx));
            }
            WorkspaceEvent::RailPick(pick) | WorkspaceEvent::Setting(pick) => self.pick(pick, window, cx),
            WorkspaceEvent::AddComputer => self.show_in_settings(window, cx, |settings, window, cx| settings.show_machines(window, cx)),
            WorkspaceEvent::Tools => self.show_in_settings(window, cx, |settings, window, cx| settings.show_tools(window, cx)),
            WorkspaceEvent::AssistantNotifications => self.show_in_settings(window, cx, |settings, window, cx| settings.show_notifications(window, cx)),
            WorkspaceEvent::BringInAgents => self.show_in_settings(window, cx, |settings, window, cx| settings.show_bring_in(window, cx)),
            WorkspaceEvent::TakeCursioOut => self.show_in_settings(window, cx, |settings, window, cx| settings.show_leave_agents(window, cx)),
            // A line of the palette that is a row of the settings: the row's page, taken to the row, with its group of advanced settings open.
            WorkspaceEvent::SettingRow { page, title, group } => {
                let (page, title, group) = (*page, *title, *group);
                self.show_in_settings(window, cx, |settings, window, cx| settings.show_setting_row(page, title, group, window, cx));
            }
            WorkspaceEvent::ChatAgents => self.show_in_settings(window, cx, |settings, window, cx| settings.show_chat_agents(window, cx)),
            WorkspaceEvent::ComputerDo(machine, what) => self.show_in_settings(window, cx, |settings, window, cx| settings.show_computer(machine, what.clone(), window, cx)),
            WorkspaceEvent::Upload(machine, files, folder) => self.upload_dropped(machine, files, folder, cx),
            // A machine changed the file (it was told to follow a program):
            // they all read it again.
            WorkspaceEvent::ConfigChanged => {
                let config = crate::app::reloaded_config();
                self.config_seen = config_stamp();
                self.apply_config(config, window, cx);
            }
            // The quit of a restart for an update was asked about on the card before the new build was put in place (`Workspace::update_is_leaving`). By now the new app is in its place and its
            // helper is started, so a question here that is refused would leave the card on `Starting the new build` for good.
            WorkspaceEvent::Quit if source.read(cx).update_is_leaving() => self.quit_now(window, cx),
            WorkspaceEvent::Quit => self.quit(window, cx),
            WorkspaceEvent::QuitAndEnd => self.quit_and_end(EndAsked::ByCommand, window, cx),
            WorkspaceEvent::Notify(note) => {
                // What an agent in a pane waits for is told from the queue, once for each ask (see `asking`); what is not a pane's (an
                // agent that runs outside Cursio) and everything else is told as it always was.
                let asked_in_a_pane = note.kind == notify::Kind::Waiting && !crate::workspace::elsewhere::is_elsewhere(note.pane);
                if asked_in_a_pane {
                    self.notifier.bounce_if_needed(note.kind);
                } else {
                    let note = self.told_apart(note, cx);
                    self.dress_banner(&note.machine, note.pane, cx);
                    self.notifier.deliver(note, cx);
                }
                self.flash_if_asked(window);
            }
            // The ends of a Manager's helpers that came together: one banner in the Manager's name, told again as it grows (`Notifier::group`).
            WorkspaceEvent::NotifyHelpers { note, helpers } => {
                let note = self.told_apart(note, cx);
                self.dress_banner(&note.machine, note.pane, cx);
                self.notifier.group(note, helpers, cx);
            }
            // A pane was closed: the banners on show for it are taken back, so that a press on one never comes to nothing.
            WorkspaceEvent::PaneClosed { machine, pane } => {
                self.notifier.forget_pane(machine.as_deref(), *pane, cx);
            }
            WorkspaceEvent::NextWaiting => self.go_to_next_waiting(window, cx),
            WorkspaceEvent::RailOverFullScreen => self.switch_over_fullscreen(window, cx),
            WorkspaceEvent::Schedules(template) => self.show_in_settings(window, cx, |settings, window, cx| settings.show_schedules(*template, window, cx)),
            // A message of a Thread made into the form of a new Automation: the person reads it and says yes in the form, which writes nothing before.
            WorkspaceEvent::ScheduleDraft(sketch) => self.show_in_settings(window, cx, |settings, window, cx| settings.show_schedule_sketch(sketch, window, cx)),
            WorkspaceEvent::Customize(sort, agent) => self.open_customize(*sort, *agent, window, cx),
            WorkspaceEvent::AgentSettings(vendor) => self.open_agent_settings(*vendor, window, cx),
            WorkspaceEvent::TeachAgents => self.show_in_settings(window, cx, |settings, window, cx| settings.show_teach(window, cx)),
            WorkspaceEvent::AgentCatalogue => self.show_in_settings(window, cx, |settings, window, cx| settings.show_agent_catalogue(window, cx)),
            // Only this Mac's plugins are on the page: the rest of the window is told when the chips are drawn again. They are also the only ones that give scenes to the ground behind an
            // empty Thread, whichever Computer a window shows: read again from this Mac's own folder, never from what another Computer's server says (b2698).
            WorkspaceEvent::PluginsChanged => {
                if *source == self.local() {
                    self.show_plugins_in_settings(cx);
                    let scenes = crate::plugin_scenes::here(&self.config);
                    let served: Vec<String> = scenes.iter().map(|scene| scene.key()).collect();
                    crate::chat_ui::backdrops::set_scenes(scenes);
                    self.scenes_changed_in_card(cx);
                    self.settle_trial_pick(&served, window, cx);
                    self.mend_copy_choice(window, cx);
                }
                cx.notify();
            }
            WorkspaceEvent::Subscriptions => {
                let fresh = self.settings_window.is_none();
                self.open_settings(window, cx);
                self.subscriptions_into_settings(cx);
                // The Thread in front names the agent whose card the door lands on, where that agent has a plan part (`agent_page_for_row`); a window that was just made took it as it was made.
                let thread = self.workspace().and_then(|workspace| workspace.read(cx).front_thread(cx));
                self.in_settings_window(cx, |settings, window, cx| {
                    if !fresh {
                        settings.agent_page_thread(thread, cx);
                    }
                    settings.show_subscriptions(window, cx);
                });
            }
            WorkspaceEvent::OpenPlugins => {
                self.open_settings(window, cx);
                self.show_plugins_in_settings(cx);
                self.in_settings_window(cx, |settings, window, cx| settings.show_plugins(window, cx));
            }
            WorkspaceEvent::OpenDiagnostics => self.open_diagnostics(window, cx),
            WorkspaceEvent::ConnectionHelp { pane } => self.open_connection_help(source, *pane, window, cx),
            WorkspaceEvent::OpenPermissions => self.open_permissions(window, cx),
            WorkspaceEvent::BoardAnswer { pane, option, label } => self.answer_from_board(source, *pane, *option, label, window, cx),
            WorkspaceEvent::LimitReset { note, thread, all } => {
                self.notifier.set_buttons(self.config.notifications.banner_buttons);
                let note = self.told_apart(note, cx);
                self.dress_banner(&note.machine, note.pane, cx);
                self.notifier.limit_reset(note, thread, *all, cx);
            }
            // The palette's `Change keybinding...`: the Keyboard page, with the command's row waiting for the keys.
            WorkspaceEvent::ChangeKeybinding(id) => self.show_in_settings(window, cx, |settings, window, cx| settings.show_key_recording(id, window, cx)),
            WorkspaceEvent::Tone(note) => {
                // What an agent in a pane asks for is toned from the queue, once for each ask and with its banner (see `asking`); every
                // other tone of the grid is played as it comes.
                let asked_in_a_pane = note.kind == notify::Kind::Waiting && !crate::workspace::elsewhere::is_elsewhere(note.pane);
                if !asked_in_a_pane && let Some(state) = note.kind.grid_state() {
                    self.play_tone(state, note);
                }
            }
            // A window of a Computer was asked for the look: the app is on this Mac, so this Mac's window makes it.
            WorkspaceEvent::CheckForUpdates => self.check_for_updates(cx),
            // A look began: the About page, when it is open, says that it looks until the answer comes.
            WorkspaceEvent::UpdateLooking => {
                self.in_settings_window(cx, |settings, _, cx| settings.update_looking(cx));
            }
            // The look ended in a sentence: the About page, when it is open, shows it where the press was.
            WorkspaceEvent::UpdateChecked(sentence) => {
                let sentence = sentence.clone();
                self.in_settings_window(cx, |settings, _, cx| settings.update_checked(sentence, cx));
            }
            // The download of a newer Cursio went on, ended or failed: the row of the About page says where it stands.
            WorkspaceEvent::UpdateStanding(standing) => {
                let standing = standing.clone();
                self.in_settings_window(cx, |settings, _, cx| settings.update_standing(standing, cx));
            }
            // An update of an agent that the window follows began or went to another stage: the Agents page, when it is open, says it on the row.
            WorkspaceEvent::AgentUpdates(said) if *source == self.local() => {
                let said = said.clone();
                self.in_settings_window(cx, |settings, _, cx| settings.agent_updates(said, cx));
            }
            // What the window knows of the agents' versions changed with an update: the page says what is true now, and not what the file said when it was opened.
            WorkspaceEvent::AgentVersions(record) if *source == self.local() => {
                let record = record.clone();
                self.in_settings_window(cx, |settings, _, cx| settings.agent_versions(&record, cx));
            }
            WorkspaceEvent::AgentUpdates(_) | WorkspaceEvent::AgentVersions(_) => {}
            // A command ended in a pane: the Agents page of Settings, when it is the page that is open, looks again at what is installed (the line that was run there may have put an agent on the computer).
            WorkspaceEvent::CommandEnded => {
                self.in_settings_window(cx, |settings, _, cx| settings.catalogue_command_ended(cx));
            }
            // The command typed into the tab that sets a Computer up ended (the window tells it only while the file still has the host that the line was typed for): the Computers page, when the settings are
            // open, asks that Computer again, as its `Check` does, and shows the answer. A Computer that is open has what waited for the login tried once (its file connection that was refused, its forwards that gave
            // up): its session is up and is not reconnected, nothing that was sent is sent again, and it is the window of that Computer that is told, at the host that it has.
            WorkspaceEvent::SetUpEnded(name) => {
                let name = name.clone();
                if let Some(Slot::Ready { workspace, .. }) = self.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
                    workspace.update(cx, |workspace, cx| workspace.computer_signed_in(cx));
                }
                self.in_settings_window(cx, |settings, _, cx| settings.computer_set_up_ended(&name, cx));
            }
            WorkspaceEvent::StartOnComputer { computer, id, folder, words } => {
                if let Some(plan) = source.update(cx, |ws, _| ws.take_remote_bot_start(computer, id, folder.as_deref(), words)) {
                    if let Some(ix) = self.list.iter().position(|machine| machine.name == *computer
                        && machine.spec.as_ref().is_some_and(|spec| spec.host == plan.host))
                        && let Slot::Ready { workspace, .. } = &self.list[ix].slot
                    {
                        let workspace = workspace.clone();
                        self.select(ix, window, cx);
                        workspace.update(cx, |ws, cx| ws.start_remote_bot(plan, window, cx));
                    } else {
                        source.update(cx, |ws, cx| ws.notice_error(crate::assistants::remote::RemoteFault::Offline.to_string(), cx));
                    }
                    return;
                }
                self.start_on(computer, PageStart { id: id.clone(), folder: folder.clone(), words: words.clone() }, window, cx)
            }
            // The host held a yes back because the plugin was written again since the card was read. The list that came with the refusal is handed to the page first, so that the card it puts
            // up again is read from what the host says now, whatever order the two came in.
            WorkspaceEvent::PluginNotTurnedOn(plugin) => {
                if *source == self.local() {
                    let plugin = plugin.clone();
                    self.show_plugins_in_settings(cx);
                    self.in_settings_window(cx, |settings, _, cx| settings.plugin_read_again(&plugin, cx));
                }
            }
            // The palette's `Import theme file…` was given a Thread theme: the settings open on Appearance with the sheet that says what the file holds before anything is added, the one that `Import…` of that
            // page shows for the same file (`settings_ui/thread_theme_sheet.rs`).
            WorkspaceEvent::ThreadThemeFile(path) => {
                let path = path.clone();
                self.show_in_settings(window, cx, |settings, window, cx| settings.show_thread_theme(&path, window, cx));
            }
            // The palette's `Import theme file…` was given a theme of VS Code: its colours are in the sheet over the first window, which wears them while it is open, and the report of what was left out is with
            // them, as for the same file in the settings' `Import theme`. The palette is in the first window already, so nothing is brought forward.
            WorkspaceEvent::ReviewLook(reading) => self.open_theme_review((**reading).clone(), window, cx),
        }
    }

    /// The last tab of a machine was closed. The last one of the only machine leaves the window open and empty (t4): it says that no
    /// terminal is open and has one button, and Quit still ends the app.
    fn emptied(&mut self, source: &Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.position_of(source) else {
            return;
        };
        if ix != 0 {
            // Nothing is left to show of that machine.
            self.close_machine(ix, window, cx);
            return;
        }
        if self.resident {
            // The window is always at hand: it goes away, with the tab that a new tab is
            // waiting in it for the next time.
            source.update(cx, |workspace, cx| workspace.open_fresh_tab(window, cx));
            self.hide(window, cx);
        } else if self.list.len() > 1 {
            // Other machines are open: this Mac keeps a tab to come back to, the one that a new tab is.
            source.update(cx, |workspace, cx| workspace.open_fresh_tab(window, cx));
        } else {
            source.update(cx, |workspace, cx| workspace.rest_empty(window, cx));
        }
    }

    // ---- the welcome ---------------------------------------------------------

    /// Opens the welcome over the window (what it shows is looked at now), or
    /// brings it back to the keyboard. Nothing is changed by opening it.
    pub fn open_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.take_keyboard(window, cx));
            return;
        }
        let theme = self.theme_for_the_sheets(cx);
        self.local().update(cx, |workspace, cx| workspace.make_way_for_a_card(window, cx));
        let programs = self.config.agent_program.clone();
        let welcome = cx.new(|cx| WelcomeView::new(theme, programs, window, cx));
        self._welcome_events = Some(cx.subscribe_in(&welcome, window, Self::on_welcome));
        self.welcome = Some(welcome);
        cx.notify();
    }

    /// Opens the welcome if it was never shown here: the first time Cursio is
    /// opened, and no other.
    pub fn show_welcome_once(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !welcome::seen() {
            self.open_welcome(window, cx);
            // Only this card, the first run's, looks in the agents' history for the folders of the page that follows Continue.
            if let Some(card) = self.welcome.clone() {
                card.update(cx, |card, cx| card.look_for_folders(cx));
            }
        }
    }

    /// Opens the first steps again, on a person's word (Settings, General): the same three steps, over the first window, for a Cursio that was set up before. Opening them changes nothing, and
    /// leaving them (Esc, Skip, Back from the first step) leaves every pane and every setup that was finished as it was. A card that is open already is only brought to the keyboard.
    pub fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open_already = self.welcome.is_some();
        self.open_welcome(window, cx);
        if open_already {
            return;
        }
        if let Some(card) = self.welcome.clone() {
            card.update(cx, |card, cx| {
                card.reopen();
                card.look_for_folders(cx);
            });
        }
    }

    fn close_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.welcome.take().is_none() {
            return;
        }
        self._welcome_events = None;
        // It was shown, and read: it comes by itself no more.
        welcome::mark_seen();
        // The keyboard goes back to the pane that had it.
        if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    fn on_welcome(
        &mut self,
        _card: &Entity<WelcomeView>,
        event: &WelcomeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WelcomeEvent::Done => self.close_welcome(window, cx),
            WelcomeEvent::Continued { told, note } => self.welcome_ended(told, *note, Start::Nothing, window, cx),
            WelcomeEvent::Started { folder, agent, told, note } => {
                let start = match agent {
                    Some(agent) => Start::Thread(*agent, Some(folder.clone())),
                    None => Start::Folder(folder.clone()),
                };
                self.welcome_ended(told, *note, start, window, cx)
            }
            WelcomeEvent::Agents => self.open_agents_page(window, cx),
        }
    }

    /// The welcome is over (Continue, or Start or Skip on the page of folders, which name what `start` is). The note at the start of a session is a
    /// setting: it is turned on when an agent that takes it was set up. A write that cannot be made is said in the welcome, which stays
    /// (and opens nothing yet). The Thread of the agent that was chosen, or the folder, is opened as a tab after the card has gone, and the quiet line is said last, so that it is
    /// at the foot of the tab that the person is in.
    fn welcome_ended(&mut self, told: &Option<String>, note: bool, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        if note && !self.config.tell_agents && !self.picks(&[Pick::TellAgents(true)], window, cx) {
            return;
        }
        self.close_welcome(window, cx);
        match start {
            Start::Nothing => {}
            Start::Folder(folder) => self.local().update(cx, |workspace, cx| workspace.start_in_folder(folder, window, cx)),
            Start::Thread(agent, folder) => self.local().update(cx, |workspace, cx| workspace.start_first_thread(agent, folder, window, cx)),
        }
        if let Some(told) = told {
            // Said in the window, at the foot of the first tab, and not as a banner of the system: on a first run that would be
            // one more thing asking for attention, and the first of them may be the system's own question about banners.
            self.local().update(cx, |workspace, cx| workspace.tell_to_read(told.clone(), cx));
        }
    }

    // ---- the import of another terminal's settings ---------------------------

    /// Opens the dialog that brings another terminal's settings along, over what is open (the welcome or the settings
    /// keep their place under it). With a terminal named, its settings are read at once: the click that named it was the
    /// person's word that it may be read.
    pub fn open_import(&mut self, first: Option<crate::import::Source>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| {
                import.take_keyboard(window, cx);
                if let Some(source) = first {
                    import.read_source(source, cx);
                }
            });
            return;
        }
        let theme = self.theme_for_the_sheets(cx);
        let found = crate::import::found();
        let view = cx.new(|cx| ImportView::new(found, theme, window, cx));
        view.update(cx, |view, cx| view.read_keys(crate::import::keys_found(), cx));
        let agents = self.local().read(cx).keys_agents();
        view.update(cx, |view, cx| view.set_agents(agents, cx));
        if let Some(source) = first {
            view.update(cx, |view, cx| view.read_source(source, cx));
        }
        self._import_events = Some(cx.subscribe_in(&view, window, Self::on_import));
        self.import = Some(view);
        cx.notify();
    }

    fn close_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.import.take().is_none() {
            return;
        }
        self._import_events = None;
        // The keyboard goes back to what was under it: the welcome, or the pane that had it (the settings are a window of their own: they keep the keyboard that they had).
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.take_keyboard(window, cx));
        } else if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    fn on_import(&mut self, _: &Entity<ImportView>, event: &ImportEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ImportEvent::Close => self.close_import(window, cx),
            ImportEvent::Changed => self.after_import(window, cx),
            ImportEvent::AskAgent { command, brief } => self.hand_keys_to_agent(command, brief, window, cx),
            ImportEvent::SetUpAgents => self.set_up_agents_from_import(window, cx),
        }
    }

    /// An import was written or taken back: the looks in the folder are read again, and the config as the file says it now
    /// is taken up, as it is when the settings change it. A file with a mistake in it (an edit of a person's that came between an
    /// undo that stopped and the same undo said again) is not taken up: the settings in use stay, the file is left as it is, and
    /// the mistake is told as the poll tells it, once, since this look at the file is the one that the poll skips.
    fn after_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for problem in theme::custom::reload(&crate::import::schemes_dir()) {
            eprintln!("cursio: a look in the folder of looks: {problem}");
        }
        // Marked as seen before it is read: a save that comes between the two is a change that the poll finds.
        self.config_seen = config_stamp();
        match settings_read::settings_file_now(crate::termfont::installed(cx)) {
            Ok(config) => self.apply_config(config, window, cx),
            Err(problem) => self.config_trouble(problem, cx),
        }
    }

    // ---- the settings --------------------------------------------------------

    /// What the settings say: the window of the settings, and the sheet of Customize, which is the same view over the first window. An action that shows something in the first window
    /// leaves the settings window where it is and brings the first window forward (`show_in_main`); the sheet covers that window, so it is put away for the action, as the card was.
    fn on_settings(
        &mut self,
        emitter: &Entity<SettingsView>,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from_sheet = self.customize.as_ref() == Some(emitter);
        let _asking = settings_window::asking(emitter);
        match event {
            SettingsEvent::Close if from_sheet => self.close_customize(window, cx),
            SettingsEvent::Close => {
                self.close_settings_window(window, cx);
            }
            SettingsEvent::OpenFile => {
                if let Err(error) = crate::config::open_settings() {
                    eprintln!("cursio: cannot open the settings: {}", crate::io_words::why(&error));
                }
            }
            SettingsEvent::Pick(pick) => self.pick(pick, window, cx),
            // The row `Thread background` and the row of a plugin's scene: the card that chooses it comes over the first window, and the keyboard goes back to the settings when it is put away (`scene.rs`).
            SettingsEvent::ChooseScene => {
                self.show_in_main(from_sheet, window, cx);
                self.open_scene_card_from_settings(window, cx);
            }
            SettingsEvent::PickForProject { folder, pick } => {
                let _ = self.save_changes(&pick.changes_for(folder), window, cx);
            }
            SettingsEvent::ResetForProject { folder, key } => {
                let row = key.row();
                let reset = config_edit::Change::ResetForProject { folder: folder.clone(), table: row.table, key: row.name };
                let _ = self.save_changes(&[reset], window, cx);
            }
            SettingsEvent::Recording(on) => self.pause_shortcuts(*on, cx),
            SettingsEvent::RailMiddle => self.move_rail(rail::MIDDLE, None, window, cx),
            SettingsEvent::PointAtScreen => {
                self.show_in_main(from_sheet, window, cx);
                self.point_at_screen(window, cx);
            }
            SettingsEvent::AllowVoice => self.allow_voice(window, cx),
            SettingsEvent::CustomizeButtons(place) => {
                self.show_in_main(from_sheet, window, cx);
                if let Some(workspace) = self.workspace() {
                    let place = *place;
                    workspace.update(cx, |workspace, cx| workspace.open_customize_buttons(place, window, cx));
                }
            }
            SettingsEvent::OpenMachine(name) => {
                self.show_in_main(from_sheet, window, cx);
                self.open_machine(name, true, window, cx);
            }
            SettingsEvent::ReconnectMachine(name) => self.reconnect_machine(name, window, cx),
            SettingsEvent::OpenRun(run) => {
                // The panes of a run of an automation of this computer, shown as a tab in the first window, which comes forward.
                self.show_in_main(from_sheet, window, cx);
                self.open_run(&None, *run, window, cx);
            }
            SettingsEvent::StartChat(line) | SettingsEvent::TypeInNewTab(line) => {
                // The tab is in the first window, which comes forward to show it.
                let run = matches!(event, SettingsEvent::StartChat(_));
                self.show_in_main(from_sheet, window, cx);
                let line = line.clone();
                self.local().update(cx, |workspace, cx| workspace.open_tab_with(line, run, window, cx));
            }
            SettingsEvent::SetUpComputer { name, line } => {
                // The tab is in the first window, which comes forward to show it; the end of its command asks the Computer again (`WorkspaceEvent::SetUpEnded`).
                self.show_in_main(from_sheet, window, cx);
                self.select(0, window, cx);
                let (name, line) = (name.clone(), line.clone());
                self.local().update(cx, |workspace, cx| workspace.open_set_up_tab(name, line, window, cx));
            }
            SettingsEvent::SetUpForward { name, line, local, remote } => {
                // The same tab, begun beside one forward of the Computer that was refused a login: the end of its command asks that forward to try now, and nothing else is told.
                self.show_in_main(from_sheet, window, cx);
                self.select(0, window, cx);
                let (name, line, forward) = (name.clone(), line.clone(), (*local, *remote));
                self.local().update(cx, |workspace, cx| workspace.open_set_up_tab_for(name, line, Some(forward), window, cx));
            }
            SettingsEvent::ForgetAllowed(key) => {
                // The Thread in front asks about that kind of call again. The settings stay where they are: nothing comes forward.
                let key = key.clone();
                self.local().update(cx, |workspace, cx| workspace.forget_front_allowed(&key, cx));
            }
            SettingsEvent::OpenAgentSheet(vendor, line) => {
                // The sheet is over the Thread of the agent that is in front, or over a new one that the line starts, in the first window, which comes forward to show it.
                self.show_in_main(from_sheet, window, cx);
                let (vendor, line) = (*vendor, line.clone());
                self.local().update(cx, |workspace, cx| workspace.open_agent_sheet(vendor, line, window, cx));
            }
            SettingsEvent::UpdateAgent(key) => {
                // The same update as the notice's: the line runs in place, in this Mac's window, and the row of the page says how it goes, so nothing comes forward. Where the row says that
                // it needs the person the same button opens a tab (`agent_update_open_in_terminal`) and the first window comes forward to show it.
                // This Mac's window is the one in front when it is the first of the list: only then is the tab seen, and only then may Return be
                // pressed for the person (`agent_update_return`).
                let (key, seen) = (*key, self.active == 0);
                if !self.local().update(cx, |ws, cx| ws.agent_update_available_here(key, cx)) {
                    self.local().update(cx, |workspace, cx| workspace.read_versions_again(cx));
                    return;
                }
                if self.local().read(cx).agent_update_opens_a_tab(key) {
                    self.show_in_main(from_sheet, window, cx);
                }
                self.local().update(cx, |workspace, cx| workspace.agent_update_by_key(key, seen, window, cx));
            }
            SettingsEvent::Show(place) => {
                // The sheet's door to a page of the settings: the settings window opens on it (or comes forward and goes to it), and the sheet, whose door it was, is put away: it
                // used to turn into the settings, which are a window of their own now.
                let place = *place;
                self.close_customize(window, cx);
                self.open_settings(window, cx);
                if matches!(place, crate::settings_ui::Place::Plugins) {
                    self.show_plugins_in_settings(cx);
                }
                self.in_settings_window(cx, |settings, window, cx| {
                    match place {
                        crate::settings_ui::Place::Tools => settings.show_tools(window, cx),
                        crate::settings_ui::Place::Teach => settings.show_teach(window, cx),
                        crate::settings_ui::Place::Plugins => settings.show_plugins(window, cx),
                    }
                    settings.take_keyboard(window, cx);
                });
            }
            // The sheet of Customize is over the first window, which comes forward to show it when a row of the settings window asked for it (a line of the sheet itself moves it, in place).
            SettingsEvent::OpenCustomize => {
                if !from_sheet {
                    window.activate_window();
                }
                self.open_customize(None, None, window, cx);
            }
            SettingsEvent::OpenCustomizeFor(kind, vendor) => {
                if !from_sheet {
                    window.activate_window();
                }
                self.open_customize(Some(*kind), Some(*vendor), window, cx);
            }
            SettingsEvent::OpenPath(path) => {
                // What a row of Customize points at is shown in this Mac's window, as `cursio PATH` shows it, which comes forward.
                self.show_in_main(from_sheet, window, cx);
                self.open_path_handed_over(path, window, cx);
            }
            // The kinds of link that are trusted are this Mac's: its window writes the layout file with the list as it is.
            SettingsEvent::TrustedLinksChanged => self.local().update(cx, |workspace, cx| workspace.links_changed(cx)),
            SettingsEvent::ResetWindowSizes => self.reset_window_sizes(window, cx),
            SettingsEvent::ForgetSavedAnswers => self.forget_saved_answers(cx),
            SettingsEvent::Import => {
                self.show_in_main(from_sheet, window, cx);
                self.open_import(None, window, cx);
            }
            SettingsEvent::OpenSetup => {
                self.show_in_main(from_sheet, window, cx);
                self.open_setup(window, cx);
            }
            SettingsEvent::EditLook { new } => {
                // The first window is the preview, so it comes forward; the settings window stays beside it and the look is seen at once.
                self.show_in_main(from_sheet, window, cx);
                self.open_theme_editor(*new, window, cx);
            }
            // `+ New` over the strip of a mode: a copy of Cursio's own look of that mode, so that a new Light look is not made from the dark look in use.
            SettingsEvent::NewLook(mode) => {
                self.show_in_main(from_sheet, window, cx);
                self.open_theme_editor_from(true, Some(*crate::theme::schemes::default_for(*mode)), window, cx);
            }
            // A theme of VS Code that `Import theme` read: its colours are in the sheet over the first window, which wears them, and the report of what was left out is with them.
            SettingsEvent::ReviewLook(reading) => {
                self.show_in_main(from_sheet, window, cx);
                self.open_theme_review((**reading).clone(), window, cx);
            }
            SettingsEvent::CheckForUpdates => self.check_for_updates(cx),
            // The page of the updates was opened with no answer on it: this Mac's window looks again, by itself and with no note.
            SettingsEvent::LookAgain => self.local().update(cx, |workspace, cx| workspace.look_for_updates_again(cx)),
            // The page of the updates was opened: the versions of the agents are read again where the program that runs is another file than the one they were read from.
            SettingsEvent::ReadVersionsAgain => self.local().update(cx, |workspace, cx| workspace.read_versions_again(cx)),
            // The agents that have an `Update` go one after the other, as the window's own list sends them; the page of the updates says how each goes, so nothing comes forward.
            SettingsEvent::UpdateAll => self.local().update(cx, |workspace, cx| workspace.update_all_agents(cx)),
            SettingsEvent::UpdateFromWindow(act) => {
                // The row of Cursio on the Updates page asks for what a button of the window's card does. Where `Restart` meets a build that speaks another language the card asks before any pane
                // ends, and the card is in the first window, which comes forward to show it; every other press is seen on the page itself.
                let act = *act;
                if act == crate::workspace::update_told::Act::Restart {
                    self.show_in_main(from_sheet, window, cx);
                }
                self.local().update(cx, |workspace, cx| workspace.update_from_settings(act, window, cx));
            }
            // The switch of the days of the Used block: the window in front keeps it with its layout.
            SettingsEvent::UsageMonth(month) => {
                let month = *month;
                if let Some(workspace) = self.workspace() {
                    workspace.update(cx, |workspace, cx| workspace.set_usage_month(month, cx));
                }
            }
            SettingsEvent::Plugin(what) => {
                // A yes in the review of a copy whose scene was picked in the card is what lets that pick be written once the copy is on (`settle_trial_pick`).
                self.note_yes_to_plugin(what);
                // The chat of a new plugin is in the first window, which comes forward to show it.
                if matches!(what, crate::settings_ui::plugins_page::PluginDo::New | crate::settings_ui::plugins_page::PluginDo::Change(_) | crate::settings_ui::plugins_page::PluginDo::Look) {
                    self.show_in_main(from_sheet, window, cx);
                }
                let what = what.clone();
                self.local().update(cx, |workspace, cx| workspace.plugin_do(what, window, cx));
            }
            // The yes of a question that a row of Settings put: what `Quit and End All Panes` does, by the one function that does it, and asked no more (`EndAsked`). Nothing is said in the first window, so it
            // does not come forward; the row says what is happening where the person is looking.
            SettingsEvent::QuitAndEnd => self.end_once_the_row_drew(EndAsked::Answered, window, cx),
            SettingsEvent::EndAndOpenAgain => self.end_once_the_row_drew(EndAsked::AnsweredToOpenAgain, window, cx),
            SettingsEvent::TryLook(choice) => self.try_looks(*choice, window, cx),
            SettingsEvent::TestNotification => self.test_notification(cx),
            // The Play button beside the sound of a state (b3507): the sound is heard at once, whatever the cells of the grid say.
            SettingsEvent::PlayTone(tone) => self.preview_tone(*tone),
            // An Undo of a change that this visit made (`SettingsView::undo_change`): written by the save that every change goes through, so that the settings window is told of it like any other.
            SettingsEvent::Restore(changes) => {
                let _ = self.save_changes(changes, window, cx);
            }
        }
    }

    /// What an action of the settings that shows its result in the first window does first (the table of the twelve in the pack's `zone.md`): the settings window stays where it is and
    /// the first window comes forward; the sheet of Customize covers the first window, so it is put away for the action.
    fn show_in_main(&mut self, from_sheet: bool, window: &mut Window, cx: &mut Context<Self>) {
        if from_sheet {
            self.close_customize(window, cx);
        } else {
            window.activate_window();
        }
    }

    /// The settings are pointed at a look of the theme (`Some`), or away from all of them (`None`): the window of every machine wears it, or goes back to the look it
    /// wore, as the picker of looks does while it is open. The settings and the rail are dressed in it too. Nothing is written, and the windows of agents that were taken out are
    /// not shown it: they wear the look when it is picked (`picks`), and until then stay as they were.
    fn try_looks(&mut self, choice: Option<crate::config::ThemeChoice>, window: &mut Window, cx: &mut Context<Self>) {
        // The settings window stays open beside the sheet that edits a colour scheme, and the window's colours are that sheet's to try (it is the preview): a look that the pointer
        // is on is not worn meanwhile, and the colours of the sheet are not put back from under it when the pointer leaves.
        if self.theme_editor.is_some() {
            return;
        }
        // A look is only tried for as long as the settings (or the sheet of Customize) are there to try it: what a pointer or a key said after they were put away is not worn.
        if choice.is_some() && self.settings_window.is_none() && self.customize.is_none() {
            return;
        }
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| match choice {
                    Some(choice) => workspace.try_choice(choice, window, cx),
                    None => workspace.untry_choice(window, cx),
                });
            }
        }
        let theme = self.local().read(cx).theme;
        self.in_settings_window(cx, |settings, _, cx| settings.set_theme(theme, cx));
        if let Some(sheet) = &self.customize {
            sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
        }
        self.rail.set_theme(theme, cx);
        cx.notify();
    }

    /// Lets go of the shortcuts that work from anywhere, while the settings
    /// record one, and takes them up again after.
    fn pause_shortcuts(&mut self, paused: bool, cx: &mut Context<Self>) {
        if self.shortcuts_paused == paused {
            return;
        }
        self.shortcuts_paused = paused;
        #[cfg(target_os = "macos")]
        if !self.scripted {
            self.register_shortcuts();
            self.refresh_status();
        }
        #[cfg(windows)]
        if !self.scripted {
            self.register_place_keys();
        }
        cx.notify();
    }

    /// A setting was picked: it is written in the file, and takes effect.
    fn pick(&mut self, pick: &Pick, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.picks(std::slice::from_ref(pick), window, cx);
    }

    /// Settings that were picked together: they are written in one go, and take effect at once. What could not be written is said where
    /// it was picked, in the settings and in the welcome. Whether it was written.
    fn picks(&mut self, picks: &[Pick], window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.picks_said(picks, window, cx).is_ok()
    }

    /// `picks`, and why it could not be written, in the words that were said where it was picked: for a pick whose maker waits for the answer (a Thread's offer to keep a corrected word).
    fn picks_said(&mut self, picks: &[Pick], window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let changes: Vec<config_edit::Change> = picks.iter().flat_map(Pick::changes).collect();
        let config = self.write_changes_said(&changes, cx)?;
        // What was picked is what is: whatever the keyboard, or a click on the
        // rail, had made of it before.
        let mut renamed: Vec<(String, String)> = Vec::new();
        for pick in picks {
            match pick {
                // A computer called by another name: it is opened again under the new one once the file is taken up (below).
                Pick::RenameMachine { from, to } => renamed.push((from.clone(), to.clone())),
                Pick::Theme(choice) => {
                    for machine in &self.list {
                        if let Slot::Ready { workspace, .. } = &machine.slot {
                            workspace.update(cx, |workspace, cx| {
                                workspace.choose_theme(*choice, window, cx);
                                workspace.choose_theme_in_agent_windows(*choice, cx);
                            });
                        }
                    }
                }
                Pick::RailShow(show) => {
                    self.rail.undismiss();
                    self.rail.show = *show;
                }
                Pick::RailSide(side) => {
                    self.rail.side = *side;
                    self.rail_card = None;
                }
                // The skill that agents read through their links says what the switch says: the library's file is rewritten (build105, t1).
                Pick::AgentsNameTabs(on) => {
                    if let Err(problem) = crate::library::Library::current().follow_name_tabs(*on) {
                        eprintln!("cursio: {problem}");
                    }
                }
                _ => {}
            }
        }
        self.apply_config(config, window, cx);
        for (from, to) in renamed {
            self.machine_renamed(&from, &to, window, cx);
        }
        Ok(())
    }

    /// Changes that are written in the file and no more: a setting that ONE project says (`This project` of a page), or takes back
    /// (`Reset to general`). They take effect at once, where the folder of the project is. Whether it was written.
    fn save_changes(&mut self, changes: &[config_edit::Change], window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(config) = self.write_changes(changes, cx) else { return false };
        self.apply_config(config, window, cx);
        true
    }

    /// Writes the changes, and reads the file again: what it says now. What could not be written is said where it was picked, in the
    /// settings and in the welcome, and nothing is read.
    fn write_changes(&mut self, changes: &[config_edit::Change], cx: &mut Context<Self>) -> Option<Config> {
        self.write_changes_said(changes, cx).ok()
    }

    /// `write_changes`, and why it could not be written, as it was said where it was picked.
    fn write_changes_said(&mut self, changes: &[config_edit::Change], cx: &mut Context<Self>) -> Result<Config, String> {
        // The view of the settings that asked for this save (a choice of its own, or an Undo) lists what a visit changed: it is told what the file said around a save that went through, and
        // never of one that failed (`SettingsView::saved`). A save that a pane, the palette or a script asks for is nobody's choice in the settings, and is not listed.
        let asked = settings_window::asked();
        let before = asked.as_ref().map(|_| settings_window::file_text());
        if let Err(refusal) = config_edit::save_telling(changes) {
            let problem = refusal.words;
            eprintln!("cursio: {problem}");
            let said = problem.clone();
            let moved = refusal.moved;
            // A Save of the form of an Automation that waited for this write is not lost with it: the form is put back as it was, under the line that says why. One that the write found
            // moved since the form opened on it (what the window knows of the file can be a second old) is brought up to date on the file as the write read it, with what was typed kept.
            self.in_settings_window(cx, |settings, window, cx| {
                settings.fail(said, cx);
                match &moved {
                    Some(moved) => settings.schedule_refused_back(moved, window, cx),
                    None => settings.schedule_unsaved_back(window, cx),
                }
            });
            if let Some(sheet) = &self.customize {
                sheet.update(cx, |sheet, cx| sheet.fail(problem.clone(), cx));
            }
            if let Some(welcome) = &self.welcome {
                welcome.update(cx, |welcome, cx| welcome.fail(problem.clone(), cx));
            }
            return Err(problem);
        }
        if let (Some(view), Some(before)) = (asked, before) {
            let after = settings_window::file_text();
            view.update(cx, |settings, cx| settings.saved(&before, &after, changes, cx));
        }
        let config = crate::app::reloaded_config();
        self.config_seen = config_stamp();
        Ok(config)
    }

    /// The file was changed: what can be taken up while the window is open
    /// is, on every machine, in the rail and in the settings.
    fn apply_config(&mut self, new: Config, window: &mut Window, cx: &mut Context<Self>) {
        let mut new = new;
        new.font.settle_for(crate::termfont::installed(cx));
        if new.voice.key != self.config.voice.key || new.voice.mode != self.config.voice.mode || !new.voice.enabled {
            self.release_talk_key(window, cx);
        }
        let old = std::mem::replace(&mut self.config, new.clone());
        // The check beside Secure Keyboard Entry in the Cursio menu is the key's own.
        crate::app::show_secure_keyboard_entry_checked(new.secure_keyboard_entry, cx);
        // Every mark that is drawn from now on, in any window, follows it.
        widgets::set_agent_icons(new.agent_icons);
        widgets::set_bot_icons(new.bot_icons);
        crate::voice::reader::floor::configure(&new.voice);
        crate::mark::set_shell_icons(new.shell_icons);
        // What the libraries say is kept in the window's log from the level that the file names now (`log_level`, b3638).
        crate::logging::keep(new.log_level);
        crate::mark::set_tab_icon_tint(new.tab_icon_tint);
        crate::mark::stack::set_count(new.tab_icon_count.cards());
        // The plugins that are on were changed in the file, or a plugin's own table (the step of its `parallax`, b2700): their scenes are read again, before the setting (b2698).
        if crate::plugin_scenes::scenes_may_differ(&old, &new) {
            let scenes = crate::plugin_scenes::here(&new);
            let served: Vec<String> = scenes.iter().map(|scene| scene.key()).collect();
            crate::chat_ui::backdrops::set_scenes(scenes);
            // A scene that was picked for a copy that was not on can be given by this very reading of the file, which is the way the turn-on may reach the window before the list of plugins does. What it
            // writes is a reading of the file again, so it waits until this one is through.
            if self.trial_pick.is_some() {
                cx.defer_in(window, move |this, window, cx| this.settle_trial_pick(&served, window, cx));
            }
        }
        crate::chat_ui::set_thread_background(&new.thread_background);
        crate::chat_ui::set_thread_projects(&new);
        // The way that the wave begins the next call in is what the file says now, whoever wrote it (the menu of the wave, the gear of a strip, Settings, a hand): a press that follows the choice
        // begins in it, and not in the way that was kept a few seconds ago.
        if new.voice.call_mode != old.voice.call_mode {
            crate::chat_ui::call_way_chosen(new.voice.call_mode.is_hands_free());
        }
        self.sync_scene_card(cx);
        notify::marks::set(&new);
        // So does every bar of a plan's limits: it says what is used or what is left from the next frame (`limits::showing_left`).
        crate::limits::set_showing_left(new.limits_left);
        // A screen share: the chip of a Thread's model reads the app's word (`privacy::hidden`), and the windows, told below, read the file's (the name of a tab, the line under a Thread).
        cx.set_global(crate::privacy::Hidden(new.hide_private));
        self.notifier.set_hidden(new.hide_private);
        // The family of the words of the window is the library's theme's, one for every window of the app: it is named here (`ui_font`), and the workspaces say it again, which does nothing.
        crate::theme::set_window_font(&new.ui_font, cx);
        // So does the size of the interface, and how roomy its lists are: every length is drawn again as it asks `scale::px`.
        if new.ui_scale != old.ui_scale || new.density != old.density {
            crate::scale::set(new.ui_scale, new.density);
            cx.notify();
        }
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| workspace.apply_config(&new, cx));
            }
        }
        // The sheet that helps with a connection reads again what it showed of the agents and the accounts, which the file may have changed.
        self.refresh_help(cx);
        // The first screen says which agents are here by the programs that the file names for them (`[agent_program]`): the lines that stand now are looked at at once, and nothing they say is run.
        if old.agent_program != new.agent_program
            && let Some(welcome) = self.welcome.clone()
        {
            welcome.update(cx, |welcome, cx| welcome.programs_said(&new.agent_program, cx));
        }
        // The windows that hold an agent taken out of one of these are windows of the app too, and are no part of the list: they take up what the settings say as the list does.
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| workspace.follow_in_agent_windows(&old, &new, cx));
            }
        }
        if new.theme != old.theme {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.choose_theme(new.theme, window, cx));
                }
            }
        } else if new.theme == crate::config::ThemeChoice::Auto && new.theme_pair() != old.theme_pair() {
            // The two looks that `auto` moves between were edited, in the settings or by hand: a window that follows the system puts on
            // the one of the side the system is on.
            self.system_look_changed(window, cx);
        }
        if new.interface_style != old.interface_style {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_interface_style(new.interface_style, window, cx));
                }
            }
        }
        // Colours 16 to 255 of the terminals, made from the look or xterm's (`extended_palette`, and one word for each family of looks, b3499): each window dresses itself again when
        // the word of the family it wears moved.
        let extended = |config: &Config| (config.terminal.extended_palette_for(true), config.terminal.extended_palette_for(false));
        if extended(&new) != extended(&old) {
            let (dark, light) = extended(&new);
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_extended_palettes(dark, light, window, cx));
                }
            }
        }
        // How the Mac matches the window's colours to the screen (`display_p3`, b3498): the layer of the window is told, and nothing is dressed again.
        if new.terminal.display_p3 != old.terminal.display_p3 {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_display_p3(new.terminal.display_p3, window, cx));
                }
            }
        }
        // The contrast of the words of the window (`text_contrast`, b2025): each window dresses itself again, and the settings window follows it below.
        if new.text_contrast != old.text_contrast {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_text_contrast(new.text_contrast, window, cx));
                }
            }
        }
        // Whether the colours of the look are on the surfaces of the window itself (`tint_with_theme`, b3480): each window dresses itself again.
        if new.tint_with_theme != old.tint_with_theme {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_tint_with_theme(new.tint_with_theme, window, cx));
                }
            }
        }
        // The colours that a change is drawn in (`diff_colours`): each window dresses itself again, as for the contrast of the words.
        if new.diff_colours != old.diff_colours {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_diff_colours(new.diff_colours, window, cx));
                }
            }
        }
        // How much of the desktop shows through the Glass (`glass_amount`): each window dresses itself again, as for the contrast of the words.
        if new.glass_amount != old.glass_amount {
            for machine in &self.list {
                if let Slot::Ready { workspace, .. } = &machine.slot {
                    workspace.update(cx, |workspace, cx| workspace.set_glass_amount(new.glass_amount, window, cx));
                }
            }
        }
        // `reduce_motion` is the file's word over the system's: said again at once, in the two steps that are taken when the window is
        // brought up (the system is read, then the file's word is put over it).
        if new.reduce_motion != old.reduce_motion && !self.scripted {
            crate::access::set_motion(new.reduce_motion);
            gpui_kit::base::apply_system_reduce_motion(cx);
            widgets::follow_the_system(cx);
            cx.notify();
        }
        if new.rail.show != old.rail.show {
            self.rail.undismiss();
            self.rail.show = new.rail.show;
        }
        if new.rail.side != old.rail.side {
            self.rail.side = new.rail.side;
            self.rail_card = None;
        }
        if new.rail.peeks != old.rail.peeks {
            self.rail.peeks = new.rail.peeks;
        }
        if new.rail_everywhere() != old.rail_everywhere() {
            self.rail.set_everywhere(new.rail_everywhere());
        }
        // The number on the Dock icon is put on, or taken off, as the switch is turned: not at the next change of the queue.
        if new.dock_badge() != old.dock_badge() || new.dock_badge_counts() != old.dock_badge_counts() || new.notifications != old.notifications {
            self.refresh_attention(window, cx);
        }
        if new.voice != old.voice {
            #[cfg(any(target_os = "macos", windows))]
            if old.voice.speech_service_enabled
                && (!new.voice.speech_service_enabled || old.voice.speech_service_port != new.voice.speech_service_port
                    || old.voice.speech_service_model != new.voice.speech_service_model
                    || old.voice.speech_service_voice != new.voice.speech_service_voice)
            {
                self.revoke_speech_service(window, cx);
            }
            if old.voice.cloud_input != new.voice.cloud_input || old.voice.recognizer != new.voice.recognizer {
                self.revoke_cloud_input();
            }
            let recording = self.voice.has_the_microphone();
            self.voice.reconfigure(new.voice.clone());
            if recording && !self.voice.has_the_microphone() {
                self.voice_moved(None, window, cx);
            }
        }
        if new.machines != old.machines || new.computers_disconnected != old.computers_disconnected {
            let known = new
                .machines
                .iter()
                .map(|machine| Known { name: machine.name.clone().into(), host: machine.host.clone().into() })
                .collect();
            self.machines.update(cx, |machines, cx| machines.set_known(known, cx));
            // A computer that the file now says was disconnected is let go of (`computers_disconnected`, b4147) before what is watched is put in order, so that nothing of it is asked.
            self.let_go_of_the_disconnected(window, cx);
            self.sync_watches(window, cx);
        }
        self.reset_shortcuts(&old, cx);
        self.quick_terminal_follows(&old, window, cx);
        // Show app icon: the Dock icon comes or goes as the file now says, at once, and only when it moves, since a change of kind takes the keyboard away (`app_icon.rs`).
        #[cfg(target_os = "macos")]
        if !self.scripted && app_icon::dock_moved(old.menubar.app_icon(), new.menubar.app_icon(), self.over_fullscreen, self.window_is_shown()) {
            self.put_the_app_kind(cx);
            self.take_the_keyboard_back(window, cx);
        }
        // The artwork of the Dock icon (`app_icon_art`) is put at once, and only when the file moved it.
        #[cfg(target_os = "macos")]
        if !self.scripted && new.app_icon_art != old.app_icon_art {
            crate::dock_icon::choose(new.app_icon_art);
        }
        // The window's own keys are bound again as the file now says them (the Keyboard page, or a hand in the file), and the menu bar and the
        // palette read them anew. Nothing else about the window waits for a restart.
        if new.keys != old.keys {
            crate::app::rebind_keys(cx, &new.keys);
        }
        // What a click on the icon opens is not a shortcut: it is told to the icon whatever else changed.
        self.refresh_status();
        self.publish_extras(cx);
        self.sync_forwards();
        if self.settings_window.is_some() || self.customize.is_some() {
            // The sheet of Customize is over the first window and wears what that wears; the settings window is beside it and wears the look that is kept, with what the file changed in it, while
            // the first window only tries colours on.
            let (theme, beside, choice) = {
                let workspace = self.local().read(cx);
                (workspace.theme, workspace.theme_for_the_settings_window(), workspace.theme_choice())
            };
            let trouble = self.problems();
            // A project that was taken out, or put back, is in the list of the fold `Your projects` or is not.
            let known = self.local().read(cx).known_projects();
            let tell = |settings: &mut SettingsView, theme: crate::theme::Theme, window: &mut Window, cx: &mut Context<SettingsView>| {
                settings.set_theme(theme, cx);
                settings.show(&new, choice, cx);
                settings.set_known_projects(known.clone(), window, cx);
                settings.set_trouble(trouble.clone(), cx);
            };
            self.in_settings_window(cx, |settings, window, cx| tell(settings, beside, window, cx));
            if let Some(sheet) = self.customize.clone() {
                sheet.update(cx, |sheet, cx| tell(sheet, theme, window, cx));
            }
        }
        // The sheets over the first window wear the look that it keeps while the picker only tries one on it (`theme_for_the_sheets`).
        if let Some(welcome) = &self.welcome {
            let theme = self.theme_for_the_sheets(cx);
            welcome.update(cx, |welcome, cx| welcome.set_theme(theme, cx));
        }
        if let Some(import) = &self.import {
            let theme = self.theme_for_the_sheets(cx);
            import.update(cx, |import, cx| import.set_theme(theme, cx));
        }
        if let Some(help) = &self.help {
            let theme = self.theme_for_the_sheets(cx);
            help.view.update(cx, |view, cx| view.set_theme(theme, cx));
        }
        self.sync_theme_editor(cx);
        self.sync_scene_card(cx);
        self.refresh_rail(window, cx);
        self.follow_secure_input(window, cx);
        cx.notify();
    }

    /// The shortcuts and the menu bar icon, put as the file now says, when it
    /// says something else than it did.
    fn reset_shortcuts(&mut self, old: &Config, cx: &mut Context<Self>) {
        let new = &self.config;
        let changed = new.hotkey.enabled != old.hotkey.enabled
            || new.hotkey.key != old.hotkey.key
            || new.hotkey.share_and_talk != old.hotkey.share_and_talk
            || new.voice.enabled != old.voice.enabled
            || new.voice.key != old.voice.key
            || new.rail.key != old.rail.key
            || new.region.enabled != old.region.enabled
            || new.region.key != old.region.key
            || new.capture.enabled != old.capture.enabled
            || new.capture.key != old.capture.key
            || new.next_waiting != old.next_waiting
            || new.quick_entry.key != old.quick_entry.key
            || new.quick_terminal.enabled != old.quick_terminal.enabled
            || new.quick_terminal.key != old.quick_terminal.key
            || (new.rail.show == Show::Never) != (old.rail.show == Show::Never)
            || new.rail.tile_keys != old.rail.tile_keys
            || new.menubar.icon != old.menubar.icon
            || (cfg!(target_os = "macos") && new.menubar.dock != old.menubar.dock);
        if !changed || self.scripted {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            self.register_shortcuts();
            self.status = None;
            // The icon is there where the row wants it, and where the Dock icon is not (`app_icon.rs`).
            if self.presence().menu_bar {
                self.make_status_item();
            }
            self.resident = self._registration.is_some() || self.status.is_some();
            self.refresh_status();
            if let Some(workspace) = self.workspace()
                && let Some(problem) = self.problems().into_iter().next()
            {
                workspace.update(cx, |workspace, cx| workspace.say_here_error(problem, cx));
            }
        }
        #[cfg(windows)]
        self.reset_place(cx);
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = cx;
    }

    // ---- the config file, as it is changed by hand ---------------------------

    /// Looks at the config file now and then: what is changed in it by hand
    /// is taken up at once, as what is changed in the settings is.
    ///
    /// The file is looked at, and read when it has changed, on the executor's threads and not the window's: the folder it is in is under the person's home, and a home on a disk that is slow or gone
    /// holds this loop for as long as the system takes to give up, and no frame and no key.
    fn watch_config(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.config_watch = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(CONFIG_POLL).await;
                let stamp = cx.background_executor().spawn(async { config_stamp() }).await;
                let Ok(busy) = this.update(cx, |this, _| this.config_file_is_busy(stamp)) else { break };
                let stamp = if busy {
                    // Found as it is being written: looked at again once it has stood quiet, so that what a person changed is taken
                    // up no later than a look that found it whole would have (the look after this one is a second on).
                    cx.background_executor().timer(CONFIG_QUIET).await;
                    cx.background_executor().spawn(async { config_stamp() }).await
                } else {
                    stamp
                };
                let Ok(due) = this.update(cx, |this, _| this.config_file_due(stamp)) else { break };
                if !due {
                    continue;
                }
                let text = cx.background_executor().spawn(async { std::fs::read_to_string(crate::config::config_path()) }).await;
                if this.update_in(cx, |this, window, cx| this.config_file_read(text, window, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// Whether the file, as `stamp` says it is, is not what was last seen and was written so lately that it may still be being written.
    fn config_file_is_busy(&self, stamp: Option<Stamp>) -> bool {
        stamp != self.config_seen && still_being_written(stamp, SystemTime::now())
    }

    /// Whether the file is to be read now: it is not what was last seen, it has stood quiet, and it is there. It is marked as seen then.
    fn config_file_due(&mut self, stamp: Option<Stamp>) -> bool {
        // Not yet, when it is being written: the file is not marked as seen, so the look that finds it quiet takes it up (the loop above comes back to
        // it after `CONFIG_QUIET`, and the next poll is a second on).
        if !is_changed_and_quiet(self.config_seen, stamp, SystemTime::now()) {
            return false;
        }
        self.config_seen = stamp;
        // A file that is gone leaves things as they are.
        stamp.is_some()
    }

    /// What the file said when it was read (`config_file_due`): taken up, or a word of what is wrong with it.
    fn config_file_read(&mut self, read: std::io::Result<String>, window: &mut Window, cx: &mut Context<Self>) {
        let fresh = match settings_read::read_settings(read, crate::termfont::installed(cx)) {
            Ok(config) => config,
            Err(problem) => {
                self.config_trouble(problem, cx);
                return;
            }
        };
        if fresh == self.config {
            return;
        }
        let later = for_next_time(&self.config, &fresh);
        // Keys that changed (an agent or a hand wrote them) are told in a line of their own: how many were read and how many were left out.
        let keys_said = (fresh.keys != self.config.keys).then(|| crate::keymap::presets::read_line(&fresh.keys));
        self.apply_config(fresh, window, cx);
        let first = keys_said.unwrap_or_else(|| tr!("config.toml taken up").to_string());
        let said = if later.is_empty() {
            first
        } else {
            tr_n!(later.len(), "{first}; {list} is for the next time", "{first}; {list} are for the next time", first = first, list = later.join(tr!(" and ")))
        };
        if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.say_here(said, false, cx));
        }
    }

    /// Something is wrong with the file that was changed: the user is told, in
    /// the window and, since the editor is probably what is in front, by the
    /// system.
    fn config_trouble(&mut self, problem: String, cx: &mut Context<Self>) {
        eprintln!("cursio: {problem}");
        if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.say_here_error(problem.clone(), cx));
        }
        if self.config.notifications.enabled {
            self.notifier.announce(tr!("Cursio"), &problem, cx);
        }
    }

    // ---- the window ----------------------------------------------------------

    /// Notes where the window is, to open it there next time.
    fn note_window(&mut self, window: &Window, cx: &mut Context<Self>) {
        // The window that drops down is not where the window lives.
        if self.style == SummonStyle::Dropdown {
            return;
        }
        let bounds = window.window_bounds().get_bounds();
        let now = WindowState {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
            // Only a Windows window says that it is maximized: the place above is then the one under it, which is where it goes back to when it is
            // made normal. A Mac keeps no word of it and writes what it did.
            maximized: cfg!(windows) && window.is_maximized(),
        };
        self.local()
            .update(cx, |workspace, cx| workspace.set_window_state(now, cx));
    }

    /// Quit asks first when the Quick Terminal's shell runs a program, which the app's end hangs up on (`quick_terminal_quit_says`): the question is a line in the window in front, said as every such
    /// question is (`Workspace::put_question`), and the same press again, after the time to read it, answers it. True when it asked, and the quit waits.
    fn quit_waits_for_the_panel(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(words) = self.quick_terminal_quit_says(Instant::now(), cx) else {
            return false;
        };
        let front = self.workspace().unwrap_or_else(|| self.local());
        front.update(cx, |workspace, cx| workspace.put_question(words.to_string(), cx));
        true
    }

    /// The end of the app, or the close of the window, puts away the review comments that no prompt has taken. A file keeps them against a crash (`typed_keep.rs`), but putting them away by choice asks
    /// (`Workspace::ask_before_dropping_comments`): the first press says how many go and the end waits, the same press again, after the time to read it, goes on, and every window's files of comments go
    /// with it. The count is of every Computer's window and of the windows that hold an agent taken out of them, and the question is put in the one in front, where it is read. A run that is scripted has
    /// nobody to ask. True when it asked and the end waits.
    fn comments_wait(&mut self, cx: &mut Context<Self>) -> bool {
        if self.scripted {
            return false;
        }
        let waiting: usize = self
            .list
            .iter()
            .filter_map(|machine| match &machine.slot {
                Slot::Ready { workspace, .. } => Some(workspace.read(cx).comments_waiting_everywhere(cx)),
                _ => None,
            })
            .sum();
        if waiting == 0 {
            return false;
        }
        let front = self.workspace().unwrap_or_else(|| self.local());
        let waits = !front.update(cx, |workspace, cx| workspace.ask_before_dropping_comments(waiting, cx));
        if !waits {
            let every: Vec<_> = self
                .list
                .iter()
                .filter_map(|machine| match &machine.slot {
                    Slot::Ready { workspace, .. } => Some(workspace.clone()),
                    _ => None,
                })
                .collect();
            for workspace in every {
                workspace.update(cx, |workspace, cx| workspace.comments_given_up(cx));
            }
        }
        waits
    }

    /// The end of the app, or the close of the window, lets go of text that was changed in a file (`Edit here`) and not saved: the window holds it and nothing else does. A way out that would
    /// drop it asks first (`Workspace::ask_before_dropping_texts`): the first press brings the file with the text into sight, where its Save is, and says how many files go, and the end waits;
    /// the same press again, after the time to read it, goes on. It asks in a run that is scripted too: a script that closes a window over text that it changed and did not save has not saved it
    /// either. The count is of this window's files and of the windows that hold an agent taken out of it. True when it asked and the end waits.
    fn texts_wait(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let local = self.local();
        let waiting = local.read(cx).unsaved_texts_everywhere(cx);
        if waiting == 0 {
            return false;
        }
        let front = self.workspace().unwrap_or_else(|| local.clone());
        // The text is the first window's: it is brought into sight where the person is looking at that window, and not where another computer's is in front.
        let show = (front == local).then_some(window);
        let goes = front.update(cx, |workspace, cx| workspace.ask_before_dropping_texts(waiting, show, cx));
        // The question was put in the window in front, which is another computer's when a person is looking at one: the texts are the first window's, and go with the yes.
        if goes && front != local {
            local.update(cx, |workspace, cx| workspace.texts_given_up(cx));
        }
        !goes
    }

    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quit_asks(window, cx) {
            return;
        }
        self.quit_now(window, cx);
    }

    /// What Quit asks before it ends anything: the text that was changed and not saved, the review comments that no prompt has taken, the message that a spoken conversation has not sent, the words
    /// that a dictation kept for the person to put in, the panes that no server holds, the program of the Quick Terminal's shell. Each is a line in the window in front. True when one was put and the end waits for the same press again.
    fn quit_asks(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.texts_wait(window, cx) || self.comments_wait(cx) || self.call_message_waits(cx) || self.kept_words_wait(cx) {
            return true;
        }
        // Where no server kept the panes they end with the app, and Quit is `Quit and End All Panes` for them: it asks as that command does, in ONE question that names the panel's program too.
        if self.ends_the_panes(cx) { self.asks_before_ending(EndAsked::ByCommand, cx) } else { self.quit_waits_for_the_panel(cx) }
    }

    /// Whether a quit, or the close of this window, ends the programs of its panes where a person is there to be asked (`ends_the_panes`).
    fn ends_the_panes(&self, cx: &gpui_kit::App) -> bool {
        ends_the_panes(&self.local().read(cx).session_holder(), self.scripted)
    }

    /// The end of the app, with no question put: what `quit` does once nothing holds it back, and what the quit of an update does, whose card asked about the panel's program before it moved anything.
    fn quit_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.call_quit(cx);
        self.note_window(window, cx);
        self.note_settings_frame_for_quit(cx);
        self.local().update(cx, |workspace, cx| workspace.save_now(cx));
        // Whoever quits is there to see what was said.
        self.notifier.retract(cx);
        crate::forward::stop_all();
        cx.quit();
    }

    /// `Quit and End All Panes`, the one function that does it: the command's own doors (its key, the menu, the palette) and the yes of a question that a row of Settings put all end here. The command asks
    /// first where the end would stop something (`asks_before_ending`), and a yes that a person has just said to a question of its own is the answer (`EndAsked::Answered`), so one yes ends the panes
    /// and the window asks nothing more.
    fn quit_and_end(&mut self, asked: EndAsked, window: &mut Window, cx: &mut Context<Self>) {
        if (asked.asks() && (self.texts_wait(window, cx) || self.comments_wait(cx) || self.call_message_waits(cx) || self.kept_words_wait(cx))) || self.asks_before_ending(asked, cx) {
            return;
        }
        self.note_window(window, cx);
        self.note_settings_frame_for_quit(cx);
        self.notifier.retract(cx);
        match self.local().update(cx, |workspace, cx| workspace.quit_and_end(cx)) {
            Ok(()) => {
                crate::forward::stop_all();
                if asked.opens_again() {
                    self.open_cursio_again();
                }
            }
            // The server did not end, so the app stays with the panes it still holds: the window says so where it is read, and the row `Server` of About says it and can be pressed again.
            Err(words) => self.end_did_not_happen(words, cx),
        }
    }

    /// Whether the command put its question and the end waits for the press that answers it: the sessions that the end would stop (`Workspace::confirm_quit_and_end`), and the program of the Quick
    /// Terminal's shell (`quit_waits_for_the_panel`). Where both would end it is ONE question that names both and one press that answers it, and where no session would end the panel's program is
    /// asked about alone. An end that was answered puts none: the question that the person said yes to named what it ends.
    fn asks_before_ending(&mut self, asked: EndAsked, cx: &mut Context<Self>) -> bool {
        if !asked.asks() {
            return false;
        }
        let one_question = self.local().read(cx).quit_and_end_asks_with_the_panel(cx);
        let confirmed = self.local().update(cx, |workspace, cx| workspace.confirm_quit_and_end(cx));
        !confirmed || (!one_question && self.quit_waits_for_the_panel(cx))
    }

    /// The yes of a row of Settings: the panes end a moment later, so that the row draws what it says (`Ending the panes...`) first, for the end waits for the server and draws nothing while it does.
    fn end_once_the_row_drew(&mut self, asked: EndAsked, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(ROW_DRAWS_FIRST).await;
            let _ = this.update_in(cx, |this, window, cx| this.quit_and_end(asked, window, cx));
        })
        .detach();
    }

    /// Hands the opening of Cursio to the way back (`reopen`), after the panes ended and the app was told to quit: a helper that outlives the app opens it again. Where there is none the app only quits, and
    /// the question that was answered said so.
    fn open_cursio_again(&self) {
        if let Some(reopen) = &self.reopen {
            // A helper that could not start leaves the app quit all the same; there is no window left to say it to.
            let _ = reopen();
        }
    }

    /// `Quit and End All Panes` did not end the server that holds the panes: the front window says so in a line at its foot, and the About page, where the settings are open, says it under `Server`.
    fn end_did_not_happen(&mut self, words: String, cx: &mut Context<Self>) {
        let line = tr_f!("{words}, so the panes still run", words = words);
        let front = self.workspace().unwrap_or_else(|| self.local());
        let said = line.clone();
        front.update(cx, |workspace, cx| workspace.say_here(said, true, cx));
        self.in_settings_window(cx, |settings, _, cx| settings.end_failed(Some(line), cx));
    }

    /// The window is being closed: what is kept is written down first. A
    /// window that is always at hand is only sent away.
    pub fn closing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Where no server holds the panes of this window they end with it, and a person who closes it is asked as `Quit and End All Panes` asks: the first press says what ends and the window
        // stays, the same press again closes it. A window that is always at hand is only hidden, and nothing ends.
        // Review comments that no prompt has taken go with a window that does not stay at hand: that is asked first, in the same way. So does text that was changed in a file and not saved,
        // which is asked before them, and the message that a spoken conversation has not sent and the words that a dictation kept for the person to put in, which are asked after them (a window that is only put
        // away lets go of none of it).
        if !self.resident && (self.texts_wait(window, cx) || self.comments_wait(cx) || self.call_message_waits(cx) || self.kept_words_wait(cx)) {
            return false;
        }
        if !self.resident && self.ends_the_panes(cx) && self.asks_before_ending(EndAsked::ByCommand, cx) {
            return false;
        }
        // The settings window goes with the window it changes (it is put away with what a person kept in it, as when it is closed): a window that stays at hand is sent away
        // and the settings with it.
        self.put_the_settings_away(window, cx);
        self.note_window(window, cx);
        self.local().update(cx, |workspace, cx| workspace.save_now(cx));
        // What the fields of the Threads and prompt bars and the boxes of the Changes panel have not written yet is not left for a pause that the window does not wait for: it goes with the views, and
        // the end of the app that may follow finds none to ask (`Workspace::keep_drafts`). The panes of a Computer are in the workspace of that Computer.
        let mut every = vec![self.local()];
        every.extend(self.list.iter().filter_map(|machine| match &machine.slot {
            Slot::Ready { workspace, .. } => Some(workspace.clone()),
            _ => None,
        }));
        for workspace in every {
            workspace.update(cx, |workspace, cx| workspace.keep_drafts(cx));
        }
        if self.resident {
            self.hide(window, cx);
            return false;
        }
        // A view can outlive its window. End the scene preview now, after all close prompts, before another window can start its own.
        drop(self.scene_card.take());
        true
    }

    /// Close window (b3536): the window goes with all its tabs, as its red button sends it away. What is kept is written down first (`closing`), and a window that is always at hand is
    /// only hidden, as the button hides it.
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing(window, cx) {
            window.remove_window();
        }
    }

    // ---- being summoned --------------------------------------------------------

    /// Registers the shortcut and puts the icon in the menu bar, as the config
    /// says. A test touches none of it.
    fn set_up_summoning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // An app with no Dock icon is found by the one in the menu bar, whatever `icon` says (`app_icon.rs`); a PC has no Dock and reads `icon` alone.
        let wanted = self.config.hotkey.enabled || self.config.menubar.icon || (cfg!(target_os = "macos") && !self.config.menubar.dock);
        if self.scripted {
            // The logic of being always at hand can be tried without the
            // system's part of it.
            self.resident = wanted && std::env::var("CURSIO_RESIDENT").as_deref() == Ok("1");
            return;
        }
        #[cfg(target_os = "macos")]
        {
            self.register_shortcuts();
            // The Dock's icon is the light one or the dark one, as the Mac is.
            crate::dock_icon::follow_appearance();
            // The artwork that the file asks for goes over it (`app_icon_art`; Automatic is what the line above did).
            crate::dock_icon::choose(self.config.app_icon_art);
            // A window that moves between two looks of its own follows the Mac's light and dark (`theme_light`, `theme_dark`).
            crate::system_look::watch();
            // Finder's Open in Cursio is answered by the app (`services.rs`).
            crate::services::install();
            // Without a Dock icon the menu bar is the only place to find Cursio: the row `Show app icon` or Over Full-Screen Apps took the Dock icon away (`app_icon.rs`).
            let here = self.presence();
            if here.menu_bar {
                self.make_status_item();
            }
            self.resident = self._registration.is_some() || self.status.is_some();
            if !here.dock {
                cx.set_activation_policy(gpui_kit::ActivationPolicy::Accessory);
            }
            if self.over_fullscreen {
                crate::macos::set_spaces(window, true);
            }
            let problems = self.problems();
            if !problems.is_empty() {
                // Nobody looks at the log of a program that was started from
                // the Dock; the menu bar menu says it too.
                if self.config.notifications.enabled {
                    self.notifier.announce(tr!("Cursio"), &problems.join("\n"), cx);
                }
            }
            if self.style == SummonStyle::Dropdown {
                self.normal_frame = crate::macos::frame(window);
                self.drop_down(true, window, cx);
            }
            self.refresh_status();
        }
        // The icon in the notification area and the keys that work from any program (`place.rs`).
        #[cfg(windows)]
        self.set_up_place(cx);
        // A window of Windows is told by the system when it turns light or dark (`system_look.rs` of the shell).
        #[cfg(windows)]
        self.follow_the_system_look(window, cx);
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = (window, cx);
    }

    /// Registers the shortcuts the config asks for with the system, in the
    /// place of those there were: a key that was let go of can be taken by
    /// another, and a new one is had at once.
    #[cfg(target_os = "macos")]
    fn register_shortcuts(&mut self) {
        self.give_back_tile_keys();
        self._registration = None;
        self._voice_registration = None;
        self._share_registration = None;
        self.share_problem = None;
        self._inbox_registration = None;
        self._region_registration = None;
        self._waiting_registration = None;
        self._capture_registration = None;
        self.hotkey = None;
        self.voice_hotkey = None;
        self.inbox_hotkey = None;
        self.region_hotkey = None;
        self.waiting_hotkey = None;
        self.hotkey_problem = None;
        self.voice_problem = None;
        self.inbox_problem = None;
        self.region_problem = None;
        self.waiting_problem = None;
        self.capture_problem = None;
        self.register_quick_entry_key();
        self.register_quick_terminal_key();
        if self.shortcuts_paused {
            self.keep_tile_keys(self.tiles_with_keys());
            return;
        }
        if self.config.hotkey.enabled {
            match hotkey::parse(&self.config.hotkey.key) {
                Ok(hotkey) => match hotkey::register(hotkey::Slot::Window, hotkey, summon::shortcut) {
                    Ok(registration) => {
                        self._registration = Some(registration);
                        self.hotkey = Some(hotkey);
                    }
                    Err(error) => {
                        eprintln!("cursio: the shortcut {} is not available: {error}", hotkey.describe());
                        self.hotkey_problem =
                            Some(tr_f!("{} is not available: {error}", hotkey.describe(), error = error));
                    }
                },
                Err(error) => {
                    eprintln!("cursio: [hotkey] key: {error}");
                    self.hotkey_problem = Some(tr_f!("The shortcut in the settings is not valid: {error}", error = error));
                }
            }
        }
        if self.config.voice.enabled {
            match hotkey::parse(&self.config.voice.key) {
                Ok(key) => match hotkey::register(hotkey::Slot::Voice, key, summon::dictation_key) {
                    Ok(registration) => {
                        self._voice_registration = Some(registration);
                        self.voice_hotkey = Some(key);
                    }
                    Err(error) => {
                        eprintln!("cursio: the dictation shortcut {} is not available: {error}", key.describe());
                        self.voice_problem =
                            Some(tr_f!("Dictation: {} is not available: {error}", key.describe(), error = error));
                    }
                },
                Err(error) => {
                    eprintln!("cursio: [voice] key: {error}");
                    self.voice_problem = Some(tr_f!("Dictation: the shortcut in the settings is not valid: {error}", error = error));
                }
            }
        }
        if self.config.rail.show != Show::Never && !self.config.rail.key.trim().is_empty() {
            match hotkey::parse(&self.config.rail.key) {
                Ok(key) => match hotkey::register(hotkey::Slot::Rail, key, summon::inbox_key) {
                    Ok(registration) => {
                        self._inbox_registration = Some(registration);
                        self.inbox_hotkey = Some(key);
                    }
                    Err(error) => {
                        eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                        self.inbox_problem =
                            Some(tr_f!("Answer the waiting agent: {} is not available: {error}", key.describe(), error = error));
                    }
                },
                Err(error) => {
                    eprintln!("cursio: [rail] key: {error}");
                    self.inbox_problem =
                        Some(tr_f!("Answer the waiting agent: the shortcut in the settings is not valid: {error}", error = error));
                }
            }
        }
        if self.config.region.enabled && !self.config.region.key.trim().is_empty() {
            match hotkey::parse(&self.config.region.key) {
                Ok(key) => match hotkey::register(hotkey::Slot::Region, key, summon::region_key) {
                    Ok(registration) => {
                        self._region_registration = Some(registration);
                        self.region_hotkey = Some(key);
                    }
                    Err(error) => {
                        eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                        self.region_problem =
                            Some(tr_f!("Pointing at the screen: {} is not available: {error}", key.describe(), error = error));
                    }
                },
                Err(error) => {
                    eprintln!("cursio: [region] key: {error}");
                    self.region_problem =
                        Some(tr_f!("Pointing at the screen: the shortcut in the settings is not valid: {error}", error = error));
                }
            }
        }
        // The key that takes a picture of the window in front is asked of the system only while the capture is on, so that a key nobody wants is taken from no program.
        match window_capture_key::wanted(&self.config) {
            Ok(None) => {}
            Ok(Some(key)) => match hotkey::register(hotkey::Slot::Capture, key, summon::capture_window_key) {
                Ok(registration) => self._capture_registration = Some(registration),
                Err(error) => {
                    eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                    self.capture_problem = Some(tr_f!("Capture the window in front: {key} is not available: {error}", key = key.describe(), error = error));
                }
            },
            Err(error) => {
                eprintln!("cursio: [capture] key: {error}");
                self.capture_problem = Some(tr_f!("Capture the window in front: the shortcut in the settings is not valid: {error}", error = error));
            }
        }
        if !self.config.next_waiting.trim().is_empty() {
            match hotkey::parse(&self.config.next_waiting) {
                Ok(key) => match hotkey::register(hotkey::Slot::NextWaiting, key, summon::next_waiting_key) {
                    Ok(registration) => {
                        self._waiting_registration = Some(registration);
                        self.waiting_hotkey = Some(key);
                    }
                    Err(error) => {
                        eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                        self.waiting_problem =
                            Some(tr_f!("Go to the waiting agent: {} is not available: {error}", key.describe(), error = error));
                    }
                },
                Err(error) => {
                    eprintln!("cursio: next_waiting: {error}");
                    self.waiting_problem =
                        Some(tr_f!("Go to the waiting agent: the shortcut in the settings is not valid: {error}", error = error));
                }
            }
        }
        let share = self.config.hotkey.share_and_talk.trim();
        if !share.is_empty() {
            match hotkey::parse(share).and_then(|key| hotkey::register(hotkey::Slot::ShareAndTalk, key, summon::share_and_talk_key)) {
                Ok(registration) => self._share_registration = Some(registration),
                Err(error) => self.share_problem = Some(tr_f!("{name}: {} is not available: {error}", share, name = tr!("Share & Talk"), error = error)),
            }
        }
        // The keys of the tiles come last: a key that a person gave to something else is theirs, and the tile that it was is shown without it.
        self.keep_tile_keys(self.tiles_with_keys());
    }

    /// What is wrong with the shortcuts, for the menu to say.
    fn problems(&self) -> Vec<String> {
        [
            &self.hotkey_problem,
            &self.voice_problem,
            &self.share_problem,
            &self.inbox_problem,
            &self.region_problem,
            &self.capture_problem,
            &self.waiting_problem,
            &self.quick.problem,
            &self.quick_terminal.problem,
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
    }

    #[cfg(target_os = "macos")]
    fn make_status_item(&mut self) {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            let keys = crate::statusbar::Keys {
                window: self.hotkey,
                dictation: self.config.voice.enabled.then_some(self.voice_hotkey),
                inbox: self.inbox_hotkey,
                region: self.config.region.enabled.then_some(self.region_hotkey),
                waiting: self.waiting_hotkey,
                quick: self.quick.hotkey,
            };
            self.status = Some(crate::statusbar::StatusItem::new(keys, &self.problems(), mtm));
        }
    }

    /// Tells the menu bar icon how things stand.
    fn refresh_status(&self) {
        #[cfg(target_os = "macos")]
        if let Some(status) = &self.status {
            status.show_state(
                self.visible,
                self.style == SummonStyle::Dropdown,
                self.over_fullscreen,
                self.rail.enabled(),
                self.hotkey,
            );
            status.show_listening(self.voice.listening(), self.voice_hotkey);
            status.show_click(self.config.menubar_click);
        }
    }

    /// Whether the window goes away on its own when the user turns to
    /// something else.
    fn hides_on_blur(&self) -> bool {
        self.config
            .hotkey
            .hide_on_blur
            .unwrap_or(self.style == SummonStyle::Dropdown)
    }

    /// What the shortcut, the menu bar icon or its menu asks for.
    pub fn command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::Toggle => self.toggle(window, cx),
            Command::Show => self.show(window, cx),
            #[cfg(any(not(windows), test))]
            Command::NewTab => {
                self.show(window, cx);
                let workspace = match self.workspace() {
                    Some(workspace) => workspace,
                    None => {
                        self.select(0, window, cx);
                        self.local()
                    }
                };
                workspace.update(cx, |workspace, cx| workspace.open_new_tab_at_start(window, cx));
            }
            #[cfg(any(not(windows), test))]
            Command::ToggleFullscreen => {
                self.set_over_fullscreen(!self.over_fullscreen, window, cx);
            }
            Command::VoiceDown => self.press_talk_key(window, cx),
            Command::VoiceUp => self.release_talk_key(window, cx),
            Command::ShareAndTalk => {
                if self.shortcuts_paused { return }
                // Snapshot before show() changes the system's foreground app.
                if self.welcome.is_none() && self.config.voice.enabled && !self.call_blocks_draft(cx)
                    && !self.voice.has_the_microphone() && let Some(workspace) = self.workspace()
                    && crate::summon::offer_share(workspace.read(cx), cx)
                {
                    cx.refresh_windows();
                }
                self.show(window, cx);
            }
            // From the menu: a tap, which listens until it is done or told.
            Command::Dictate => {
                if self.call_refuses_dictation(cx) {
                    return;
                }
                self.voice_key(true, window, cx);
                self.voice_key(false, window, cx);
            }
            #[cfg(any(not(windows), test))]
            Command::ToggleDropdown => {
                let style = match self.style {
                    SummonStyle::Window => SummonStyle::Dropdown,
                    SummonStyle::Dropdown => SummonStyle::Window,
                };
                self.set_style(style, window, cx);
            }
            Command::ToggleRail => {
                if self.rail.enabled() {
                    self.rail.show = Show::Never;
                    self.rail_card = None;
                } else {
                    self.rail.undismiss();
                    self.rail.show = match self.config.rail.show {
                        Show::Never => Show::Auto,
                        configured => configured,
                    };
                }
                self.refresh_rail(window, cx);
            }
            Command::Inbox => self.open_inbox(window, cx),
            Command::PointAtScreen => self.point_at_screen(window, cx),
            Command::NextWaiting => self.go_to_next_waiting(window, cx),
            #[cfg(any(not(windows), test))]
            Command::Settings => {
                self.show(window, cx);
                self.open_settings(window, cx);
            }
            // The menu bar's line about the server: the window comes forward at the page that lists the connections.
            #[cfg(any(not(windows), test))]
            Command::ServerStatus => {
                self.show(window, cx);
                self.open_diagnostics(window, cx);
            }
            // The line of the menu bar's list, or of the tray's: pressed while the window may be out of sight, so a question that it puts brings the window with it (`quit_from_elsewhere`).
            Command::Quit => self.quit_from_elsewhere(window, cx),
            Command::QuickEntry => self.toggle_quick_entry(window, cx),
            #[cfg(any(not(windows), test))]
            Command::ToggleQuickTerminal => self.toggle_quick_terminal(window, cx),
            #[cfg(any(not(windows), test))]
            Command::SystemLook => self.system_look_changed(window, cx),
            #[cfg(any(not(windows), test))]
            Command::Tile(number) => self.open_tile(usize::from(number), window, cx),
            #[cfg(any(not(windows), test))]
            Command::CaptureWindow => self.capture_window(window, cx),
            // The two buttons of the strip over a Thread's field that end a dictation (b3286).
            Command::DictateCancel => {
                self.voice.cancel(Instant::now());
                self.voice_moved(None, window, cx);
            }
            Command::DictateSend => {
                let typed = self.voice.send_voice_input(Instant::now());
                self.voice_moved(typed, window, cx);
            }
            // `Retry`, in the strip of a talk that failed and whose sound is held (`dictation_retry.rs`).
            Command::DictateRetry => self.dictation_retry(window, cx),
        }
    }

    /// Shows the window when it is not in front, and sends it away when it is.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_front = if self.scripted {
            self.visible
        } else {
            window.is_window_active()
        };
        if in_front {
            self.hide(window, cx);
        } else {
            self.show(window, cx);
        }
    }

    /// Brings the window to the user, wherever he is, with the keyboard in it.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        let was_visible = self.visible;
        self.visible = true;
        self.shown_at = Instant::now();
        // With `Menu bar only` the Dock icon, and the menu bar of the app with it, comes with the window: before it is brought forward (`app_icon.rs`).
        #[cfg(target_os = "macos")]
        self.app_kind_follows_the_window(was_visible, window, cx);
        // "Reduce motion" can be switched while Cursio is away, and macOS tells no one: it is read each time.
        if !self.scripted {
            gpui_kit::base::apply_system_reduce_motion(cx);
            widgets::follow_the_system(cx);
        }
        // Whoever has the keyboard now is to have it back when the window goes.
        #[cfg(target_os = "macos")]
        if !self.scripted {
            crate::macos::remember_front();
        }
        if !self.scripted {
            self.bring_forward(window, cx);
        }
        match self.workspace() {
            Some(workspace) => workspace.update(cx, |workspace, cx| workspace.focus(window, cx)),
            None => window.focus(&self.focus, cx),
        }
        self.refresh_rail(window, cx);
        self.follow_secure_input(window, cx);
        cx.notify();
    }

    /// The calls that put the window in front of the person, in the style it is in: the app becomes the active one and the window asks for the
    /// front. The window's own `activate_window` is what restores a window that is minimized, on Windows, and what brings one that is behind
    /// others to the front; the app's `activate` is the Mac's word, which Windows ignores. A scripted run never makes these calls (`show`).
    fn bring_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A window that went to the tray is shown first: `activate_window` restores one that is minimized and does nothing for one that is hidden.
        #[cfg(windows)]
        self.bring_back(window);
        match self.style {
            SummonStyle::Window => {
                self.stop_motion();
                #[cfg(target_os = "macos")]
                {
                    crate::macos::set_spaces(window, self.over_fullscreen);
                    self.come_to_the_pointer(window, cx);
                }
                cx.activate(true);
                window.activate_window();
            }
            SummonStyle::Dropdown => self.drop_down(!window.is_window_active(), window, cx),
        }
    }

    /// Sends the window away, and the keyboard back to where it was.
    pub fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        let was_visible = self.visible;
        self.visible = false;
        self.refresh_rail(window, cx);
        self.follow_secure_input(window, cx);
        if self.scripted {
            cx.notify();
            return;
        }
        match self.style {
            SummonStyle::Window => {
                self.stop_motion();
                self.step_back(window, cx);
            }
            SummonStyle::Dropdown => self.slide_away(window, cx),
        }
        // With `Menu bar only` the Dock icon goes with the window, once it is away (`app_icon.rs`).
        #[cfg(target_os = "macos")]
        self.app_kind_follows_the_window(was_visible, window, cx);
        cx.notify();
    }

    /// Takes the window, and the keyboard, away from the user. Hiding the
    /// app would take the rail's windows with it, so when the rail may be
    /// on the screen only the window goes.
    fn step_back(&mut self, window: &Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        if self.rail.show != Show::Never && crate::macos::step_aside(window) {
            return;
        }
        // The app's `hide` is the Mac's word, which Windows ignores: the window itself goes, to the tray or to the taskbar (`place.rs`).
        #[cfg(windows)]
        if self.put_away(window) {
            return;
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = window;
        cx.hide();
    }

    /// Ends the slide that is under way, if there is one.
    fn stop_motion(&mut self) {
        self.motion = None;
        #[cfg(target_os = "macos")]
        crate::macos::sliding(false);
    }

    /// Lets the window drop from the top of the screen the pointer is on.
    /// `from_top` starts it out of sight; otherwise it goes from where it is.
    /// Where motion is not wanted (Reduce motion) it is placed in one step.
    #[cfg(target_os = "macos")]
    fn drop_down(&mut self, from_top: bool, window: &mut Window, cx: &mut Context<Self>) {
        use crate::macos;
        let Some((area, ceiling)) = macos::usable_area_at_pointer() else {
            cx.activate(true);
            return;
        };
        let geometry = summon::dropdown(area, self.config.hotkey.height, ceiling);
        macos::set_spaces(window, self.over_fullscreen);
        // Out of sight is above the screen, where the system would not have
        // a window: it is let there for as long as the motion lasts.
        macos::sliding(true);
        let native = macos::native(window);
        let start = if from_top {
            // Not there yet: nothing of it shows until it is in place.
            macos::set_alpha(window, 0.0);
            geometry.hidden
        } else {
            macos::frame(window).unwrap_or(geometry.shown)
        };
        cx.activate(true);
        window.activate_window();
        let frames = slide_frames(start, geometry.shown, 14);
        self.motion = Some(cx.spawn_in(window, async move |this, cx| {
            // The window is moved from here, and not from inside an update.
            let Some(native) = native else {
                return;
            };
            if from_top {
                macos::place(&native, geometry.hidden, true);
            }
            for frame in frames {
                cx.background_executor().timer(Duration::from_millis(15)).await;
                if this.upgrade().is_none() {
                    return;
                }
                macos::place(&native, frame, true);
                macos::fade(&native, 1.0);
            }
            let _ = this.update(cx, |this, _| this.stop_motion());
        }));
    }

    /// Where there is no menu bar to drop from the window is shown as it is, and it is asked for the front as the style of a window asks (`bring_forward`):
    /// the app's `activate` is the Mac's word, which Windows ignores, so alone it left a window that was behind others, or minimized, where it was.
    #[cfg(not(target_os = "macos"))]
    fn drop_down(&mut self, _: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
    }

    /// Takes the dropped window back up, and then the app out of the way. Where motion is not wanted it leaves in one step.
    #[cfg(target_os = "macos")]
    fn slide_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::macos;
        let Some((area, ceiling)) = macos::usable_area_at_pointer() else {
            cx.hide();
            return;
        };
        let geometry = summon::dropdown(area, self.config.hotkey.height, ceiling);
        let here = macos::frame(window).unwrap_or(geometry.shown);
        let hidden = Frame { y: geometry.hidden.y, ..here };
        macos::sliding(true);
        let native = macos::native(window);
        let frames = leave_frames(here, hidden);
        self.motion = Some(cx.spawn_in(window, async move |this, cx| {
            // The window is moved from here, and not from inside an update.
            let Some(native) = native else {
                return;
            };
            for frame in frames {
                cx.background_executor().timer(Duration::from_millis(15)).await;
                if this.upgrade().is_none() {
                    return;
                }
                macos::place(&native, frame, true);
            }
            // Out of the way first, and only then back to where it rests for
            // the next time it is brought: the other way round, it would show
            // there for a moment.
            if this.update_in(cx, |this, window, cx| this.step_back(window, cx)).is_err() {
                return;
            }
            macos::place(&native, here, false);
            let _ = this.update(cx, |this, _| this.stop_motion());
        }));
    }

    #[cfg(not(target_os = "macos"))]
    fn slide_away(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.hide();
    }

    /// The window changed hands: when it lost the keyboard to another program
    /// and is meant to leave then, it leaves.
    pub fn activation_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::diary::front(notify::window_active(window));
        self.tell_presence(window, cx);
        // The versions of the agents are read again when the window comes back after a minute away: an update or a copy may have changed the programs meanwhile.
        let active = window.is_window_active();
        if !active { self.release_talk_key(window, cx); }
        self.local().update(cx, |workspace, cx| workspace.window_front(active, cx));
        // A spoken conversation is not heard behind the person's back: it stands still while the window is not the one in front.
        self.call_focus(window, cx);
        if window.is_window_active() {
            // What macOS lets Cursio record may have been changed in System Settings while the window was away: the answer of a new program that was kept is not trusted, and a look that is
            // under way is not kept, so that the next list of the screen button, or capture, asks anew. A scripted run kept nothing, so it is the same there.
            #[cfg(not(windows))]
            crate::screen::forget_leave();
            // "Reduce motion" can be switched while Cursio is away, and macOS tells no one: it is read each time.
            if !self.scripted {
                gpui_kit::base::apply_system_reduce_motion(cx);
                widgets::follow_the_system(cx);
                // What the window keeps of the programs on this Mac may have changed while it was away: the next draw that reads it asks again.
                crate::agents::kept_programs::kept_ask_again();
                // So is Windows' "Always show scroll bars": the panes read it at their next frame.
                #[cfg(all(windows, not(feature = "offscreen")))]
                crate::access::set_bars(cx.should_auto_hide_scrollbars());
            }
            // The system may have brought the window back itself, from the
            // Dock or with ⌘-Tab: it is shown then, as far as the rest of
            // this goes.
            if !self.scripted && !self.visible && self.motion.is_none() {
                self.visible = true;
                self.shown_at = Instant::now();
                #[cfg(target_os = "macos")]
                self.app_kind_follows_the_window(false, window, cx);
                self.refresh_status();
            }
            // The user is back: what was said while they were away is out of
            // date.
            self.notifier.retract(cx);
            // A computer whose link was lost while the window was away is called back now, not after the rest of its pause.
            if !self.scripted {
                for machine in &self.list {
                    if let Slot::Ready { workspace, .. } = &machine.slot {
                        workspace.update(cx, |workspace, cx| {
                            workspace.pick_up_lost_link(cx);
                            workspace.pick_up_lost_link_in_agent_windows(cx);
                        });
                    }
                }
            }
        }
        self.refresh_attention(window, cx);
        self.refresh_rail(window, cx);
        self.follow_secure_input(window, cx);
        // The frame over the screen has the keyboard: that is not turning away. Nor is the quick terminal's panel, which takes the keyboard from the window without coming forward:
        // when it goes away it asks this again (`close_quick_terminal`), and the window leaves then if the keyboard went elsewhere.
        if self.scripted
            || !self.visible
            || window.is_window_active()
            || self.region.is_some()
            || self.settings_window.is_some()
            || self.quick_terminal.panel_is_up()
        {
            return;
        }
        // The moments around being summoned are not the user turning away.
        if self.hides_on_blur()
            && self.motion.is_none()
            && self.shown_at.elapsed() > Duration::from_millis(600)
        {
            self.hide(window, cx);
        }
    }

    /// Tells the server of every computer that this window is connected to whether the window is away: not the one the person is working in, or hidden (`Request::Away`). The server tells
    /// the windows attached to it how many others there are and how many of those are away (`workspace::card::session_presence`), so a window that is not looked at says so to the others.
    /// The windows that hold an agent of a computer's window are not asked: each holds a clone of that computer's connection, which keeps the one word that it last said.
    fn tell_presence(&self, window: &Window, cx: &mut Context<Self>) {
        let away = !(self.visible && notify::window_active(window));
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.read(cx).tell_away(away);
            }
        }
    }

    // ---- Secure Keyboard Entry ------------------------------------------------

    /// Asks `secure_input::wanted` again and makes the system's ask what it says. It runs wherever one of the four things it reads may
    /// have changed: the window got or lost the keyboard, was shown or hidden, the file changed a key, or the pane in front, or what it
    /// waits for, is another (the machine's workspace tells it by a notice). The system is called only when the answer changes.
    /// The panel of the Quick Terminal is a window of Cursio's too, and the one a password is most likely typed in while the window is away: it counts as the key window while it has the
    /// keyboard, and the program of its shell is the pane in front then (`quick_terminal_secure`).
    fn follow_secure_input(&mut self, window: &Window, cx: &mut Context<Self>) {
        let window_key = self.visible && notify::window_active(window);
        let window_waits = window_key && self.workspace().is_some_and(|workspace| workspace.read(cx).focused_pane_waits_for_a_password(cx));
        let (panel_key, panel_waits) = self.quick_terminal_secure(cx);
        let (key, waits) = (window_key || panel_key, window_waits || panel_waits);
        let want = crate::secure_input::wanted(self.config.secure_keyboard_entry, self.config.auto_secure_input, waits, key);
        let changed = self.secure.follow(want);
        // The windows of the machines draw the lock from what the system really has. A workspace that opened after the last change is told too:
        // one that already knows the word is not drawn again (`set_secure_input`).
        let on = self.secure.is_on();
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| {
                    workspace.set_secure_input(on, cx);
                    workspace.set_secure_input_in_agent_windows(on, cx);
                });
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Lets go of the ask, whatever the window does next: the app is ending, and the system's count is not left behind.
    pub fn leave_secure_input(&mut self) {
        self.secure.follow(false);
    }

    /// The Help menu's `Release Notes`: the page of the version that runs, opened by this Mac's window (the app is on this Mac).
    pub fn release_notes(&mut self, cx: &mut Context<Self>) {
        self.local().update(cx, |workspace, cx| workspace.open_release_notes(cx));
    }

    /// The Help menu's `Copy Version Info`: the line on the clipboard, by this Mac's window, which says that it was copied.
    pub fn copy_version_info(&mut self, cx: &mut Context<Self>) {
        self.local().update(cx, |workspace, cx| workspace.copy_version_info(cx));
    }

    /// The Help menu's `Copy Recent Events`: the text of what lately happened to the window goes on the clipboard, by the workspace in front, which says that it was copied.
    pub fn copy_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace().unwrap_or_else(|| self.local());
        workspace.update(cx, |workspace, cx| workspace.copy_diagnostics(window, cx));
    }

    /// The Cursio menu's `Check for Updates…`, the palette's command and the About page's `Check now`: the look for a newer Cursio, by this Mac's
    /// window (the app is on this Mac, so is its notice). What it found is said in one sentence (`WorkspaceEvent::UpdateChecked`).
    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.local().update(cx, |workspace, cx| workspace.check_for_updates_now(cx));
    }

    /// The Cursio menu's `Secure Keyboard Entry`: the key is written as a switch of Settings writes it, and taken up at once (`apply_config`
    /// asks the system, draws the lock and moves the check of the menu).
    pub fn toggle_secure_keyboard_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.config.secure_keyboard_entry;
        self.pick(&Pick::SecureKeyboardEntry(on), window, cx);
    }

    // ---- being told things ----------------------------------------------------

    /// Windows: the taskbar button flashes once if the notifier says that the Dock would have bounced (`Notifier::take_attention`: an ask or a failure
    /// while the window is away, no more often than `BOUNCE_COOLDOWN`). It is asked after each thing that was told to the system, and the call is
    /// GPUI's own, `Window::request_attention`, which leaves a window that is in front alone: nothing here flashes it twice. On a Mac the Dock is
    /// bounced by the notifier itself (`macos::request_user_attention_once`), and a script that tells nobody has nothing due.
    #[cfg(windows)]
    fn flash_if_asked(&mut self, window: &Window) {
        if self.notifier.take_attention() {
            (self.flash)(window);
        }
    }

    #[cfg(not(windows))]
    fn flash_if_asked(&mut self, _: &Window) {}

    /// Windows: the number that the Dock icon would carry is laid over the taskbar button of the window. It is `notify::dock_label`, the one function of
    /// the number, of the same count (`dock_number`) and the same setting: none while the window is in front, none with the badge off, `99+` past 99.
    /// The button is touched only when the text changes (`os_taskbar::Button`). The button is made for a window that a person uses; a script has none
    /// (and so touches no taskbar), and a test puts one with a recorder in its place.
    #[cfg(windows)]
    fn show_number_on_the_taskbar(&mut self, window: &Window, cx: &App) {
        if self.taskbar.is_none() && !self.scripted {
            let overlay = crate::os_taskbar::Taskbar::new(handle_of(window));
            self.taskbar = Some(crate::os_taskbar::Button::new(Box::new(overlay) as Box<dyn crate::os_taskbar::Overlay>));
        }
        if self.taskbar.is_none() {
            return;
        }
        let active = window.is_window_active();
        let asking = self.dock_number(active, cx);
        let label = notify::dock_label(self.config.dock_badge(), asking, active);
        if let Some(button) = self.taskbar.as_mut() {
            button.show(label.as_deref());
        }
    }

    /// The Dock icon and the menu bar icon say that something waits for a
    /// look, while the window is away.
    fn refresh_attention(&mut self, window: &Window, cx: &App) {
        #[cfg(windows)]
        self.show_number_on_the_taskbar(window, cx);
        if self.scripted {
            return;
        }
        let waiting = self.machines.read(cx).waiting() + self.far_waiting(cx);
        let away = waiting > 0 && !window.is_window_active();
        #[cfg(target_os = "macos")]
        {
            // The number on the Dock icon is how many agents ask for the user, counted once each (the queue), when the user wants one; with
            // `dock_badge_counts = waiting_and_done` it also counts the tabs whose agent ended unseen (`dock_number`).
            let asking = self.dock_number(window.is_window_active(), cx);
            let label = notify::dock_label(self.config.dock_badge(), asking, window.is_window_active());
            crate::macos::set_badge(label.as_deref());
            if let (Some(status), Some(mtm)) = (&self.status, objc2::MainThreadMarker::new()) {
                status.set_attention(away, mtm);
                // With no Dock icon (over full-screen apps, or the row `Show app icon` says Menu bar only) the menu bar carries the number.
                status.set_count((!self.presence().dock && asking > 0).then_some(asking), mtm);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = away;
    }

    // ---- the rail -------------------------------------------------------------

    /// Every agent, on every machine, the most pressing first.
    fn rail_agents(&self, cx: &App) -> Vec<rail::Agent> {
        let mut agents = Vec::new();
        let mut elsewhere = Vec::new();
        for machine in &self.list {
            // What a computer says over its own session is what it has, unless it is watched and the session is not there:
            // then it is what it was asked (a workspace that is being reconnected shows what was, which is not to be believed).
            if machine.spec.is_some() && self.is_polled(&machine.name, cx) {
                continue;
            }
            if let Slot::Ready { workspace, .. } = &machine.slot {
                agents.extend(workspace.read(cx).rail_agents(cx));
                elsewhere.extend(workspace.read(cx).elsewhere_agents());
            }
        }
        // The computers that are watched and not open: their agents come after those of the ones that are, and an entry
        // for each that cannot be reached comes last. The ones started outside Cursio come after all of the panes'.
        let (asked, away) = self.far_agents(cx);
        agents.extend(asked);
        farwatch::in_order(agents, elsewhere, away)
    }

    /// What the rail shows: the agents, and in among them the entry of each computer whose schedules have runs that the
    /// person has not seen, each before the first that is less pressing than it. (The jump key goes to panes, and an
    /// entry is no pane: it takes `rail_agents`.)
    fn rail_entries(&self, cx: &App) -> Vec<rail::Agent> {
        let mut agents = self.rail_agents(cx);
        for entry in self.schedule_entries(cx) {
            // By order the panes stay where the window has them, and an entry is no pane: it comes after them.
            let at = match rail::sort_mode() {
                rail::SortMode::Priority => {
                    agents.iter().position(|agent| agent.look.urgency() > entry.look.urgency()).unwrap_or(agents.len())
                }
                rail::SortMode::Order => agents.len(),
            };
            agents.insert(at, entry);
        }
        // The list of what happened while away is on the rail only while its card is open, and after everything else.
        agents.extend(self.away_entries(cx));
        agents
    }

    /// The workspace of a machine, once it is connected.
    fn workspace_of(&self, machine: &Option<String>) -> Option<Entity<Workspace>> {
        let ix = match machine {
            None => 0,
            Some(name) => self.list.iter().position(|slot| &slot.name == name)?,
        };
        match &self.list.get(ix)?.slot {
            Slot::Ready { workspace, .. } => Some(workspace.clone()),
            _ => None,
        }
    }

    /// What the card says of the agent that was picked: what it asks, and the
    /// end of its screen.
    fn rail_card_of(&self, agents: &[rail::Agent], cx: &App) -> Option<rail::Card> {
        let key = self.rail_card.as_ref()?;
        let agent = agents.iter().find(|agent| &agent.key == key)?.clone();
        if key.1 == crate::runs_inbox::ENTRY {
            return Some(self.schedule_card(agent, cx));
        }
        if key.1 == crate::while_away::AWAY {
            return Some(self.away_card(agent, cx));
        }
        // The screen of an agent of a computer that is not open is not here: what it asks was read over ssh.
        if self.is_far(key, cx) || agent.is_gone() {
            let menu = (agent.look == Look::Waiting).then(|| self.far_menu_of(key)).flatten();
            let stack = self.stack_of(key);
            // What is held or on its way for someone goes first; an answer that is kept for this agent is told when none is.
            let pending = self.rail_pending.clone().or_else(|| self.kept_note(&agent));
            return Some(rail::Card { agent, menu, tail: Vec::new(), pending, runs: Vec::new(), stack });
        }
        let screen = self
            .workspace_of(&key.0)
            .and_then(|workspace| workspace.read(cx).pane_screen(key.1, cx))
            .unwrap_or_default();
        let asked = self
            .workspace_of(&key.0)
            .and_then(|workspace| workspace.read(cx).pane_screen_marked(key.1, cx))
            .unwrap_or_default();
        let tsp_menu = self
            .workspace_of(&key.0)
            .and_then(|workspace| workspace.read(cx).pane_ask(key.1, cx))
            .and_then(|ask| ask.menu());
        // A question that a Thread asks is told by the Thread (the queue knows it by its road), not read off a screen: no look is waited for, and
        // the program under the Thread may print what it likes. Only what no Thread tells is read from the program's own dialog or its screen.
        let menu = self
            .thread_offers_menu(key, cx)
            .or(tsp_menu)
            .or_else(|| (agent.look == Look::Waiting).then(|| menu::find(&asked)).flatten());
        // A chat shows its conversation, not the screen of the program under it: its card has no screen to show.
        let chat = self.workspace_of(&key.0).is_some_and(|workspace| workspace.read(cx).pane_chats(key.1));
        let tail = if chat { Vec::new() } else { rail::tail_of(&screen, rail::TAIL) };
        let stack = self.stack_of(key);
        Some(rail::Card { agent, menu, tail, pending: self.rail_pending.clone(), runs: Vec::new(), stack })
    }

    /// Puts the rail in order with how things are: who is there, what the
    /// card says, and whether it is to be on the screen at all.
    fn refresh_rail(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.visible
            && self.customize.is_none()
            && self.welcome.is_none()
            && let Some(workspace) = self.workspace()
        {
            workspace.update(cx, |workspace, cx| workspace.see_focused(window, cx));
        }
        let theme = self.local().read(cx).theme;
        self.rail.set_theme(theme, cx);
        // The Rail page of the settings draws the rail where it stands: the edge and how far along it.
        let (side, at) = (self.rail.side, self.rail.at);
        self.in_settings_window(cx, |settings, _, cx| settings.set_rail_place(side, at, cx));
        if let Some(ask) = &self.ask {
            let mono = SharedString::from(self.config.font.family.clone());
            ask.update(cx, |ask, cx| ask.set_look(theme, mono, cx));
        }
        if let Some(open) = &self.remark {
            open.view().update(cx, |view, cx| view.set_look(theme, cx));
        }
        let agents = self.rail_entries(cx);
        // Who is on the rail now: a reply begun for an agent that is not is kept for a while, in case it comes back, and then let go of.
        crate::rail_ui::replies::sweep(&agents);
        self.wake_watching(window, cx);
        self.read_far_menu(&agents, window, cx);
        self.sync_asks(window, cx);
        self.keep_dock_menu(&agents, cx);
        if self.rail_card.as_ref().is_some_and(|key| !agents.iter().any(|agent| &agent.key == key)) {
            // The agent is gone, and so is its card.
            self.rail_card = None;
        }
        if self.rail_card.is_none() && (self.rail_inbox || self.rail.forced()) {
            // What the inbox key brought is over with its card.
            self.rail_inbox = false;
            self.rail.force(false);
        }
        let in_front = self.visible && notify::window_active(window);
        let wanted = self.rail.wanted(&agents, in_front);
        let card = self.rail_card_of(&agents, cx);
        // The keys of the tiles follow the tiles that are drawn.
        #[cfg(target_os = "macos")]
        self.keep_tile_keys(rail::drawn_tiles(&agents));
        self.rail.sync(agents, card, wanted, cx);
        self.keep_card_current(window, cx);
        self.keep_pointer_watched(window, cx);
        self.refresh_status();
        // The card may have taken the keyboard, for a reply to be typed: when
        // it goes, and the window is not there, the keyboard goes back.
        let open = self.rail_card.is_some();
        if self.rail_card_open && !open && !self.visible && !self.scripted {
            #[cfg(target_os = "macos")]
            crate::macos::give_back();
        }
        self.rail_card_open = open;
    }

    /// While the rail is a strip that opens for the pointer, the pointer is
    /// looked for now and then: where it is on the screen is for anyone to
    /// ask, and a window that is not in front is not told when it is on it
    /// or leaves it, by the toolkit, in a way that can be relied on.
    fn keep_pointer_watched(&mut self, window: &Window, cx: &mut Context<Self>) {
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            return;
        }
        if !self.rail.watches_the_pointer() {
            self.rail_watch = None;
            self.rail_pointer.set(false);
            return;
        }
        if self.rail_watch.is_some() {
            return;
        }
        self.rail_watch = Some(cx.spawn_in(window, async move |this, cx| {
            // Where the pointer was at the last look, and for how many looks in a row it was there.
            let mut last: Option<(f64, f64)> = None;
            let mut still = 0u32;
            let mut wait = rail::LOOK_EVERY;
            loop {
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let next = this.update_in(cx, |this, window, cx| {
                    if !this.rail.watches_the_pointer() {
                        this.rail_watch = None;
                        this.rail_pointer.set(false);
                        this.rail.set_hovered(false);
                        return None;
                    }
                    let at = crate::panel::pointer(false);
                    let inside = at.is_some_and(|at| this.rail.pointer_on(at));
                    // Which circle it rests on is told to the bubble beside it, from the same look.
                    let slot = at.and_then(|at| this.rail.slot_under(at, cx));
                    this.rail.pointer_over(slot, cx);
                    let on = this.rail_pointer.seen(inside);
                    if on != this.rail.hovered() {
                        this.rail.set_hovered(on);
                        this.refresh_rail(window, cx);
                    }
                    let moved = match (at, last) {
                        (Some(now), Some(before)) => (now.0 - before.0).abs() > 0.5 || (now.1 - before.1).abs() > 0.5,
                        (now, before) => now != before,
                    };
                    still = if moved { 0 } else { still.saturating_add(1) };
                    last = at;
                    let near = at.is_none_or(|at| this.rail.pointer_near(at));
                    Some(rail::look_again_in(on || this.rail.hovered(), near, still))
                });
                match next {
                    Ok(Some(ms)) => wait = ms,
                    _ => break,
                }
            }
        }));
    }

    /// The button went down on the rail where nothing was to be clicked: the rail is taken, and what the hand does with it is told by the first look that
    /// finds it gone five points (`rail::pull::gesture`). Mostly along the edge, the rail follows the pointer along it and to the other edge until the
    /// button is up. Mostly across it, the plate is pulled away from the edge (`pull_rail`). A press that does not move is a click, and is left to be one.
    fn grab_rail(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.rail_drag.is_some() || (self.scripted && !crate::panel::pretending()) {
            return;
        }
        // A plate that is on its way back is let go of for the hand that takes it again, and begins from the edge.
        self.rail_spring = None;
        self.rail.pull(None, cx);
        let scripted = self.scripted;
        let Some(start) = crate::panel::pointer(scripted) else {
            return;
        };
        let (area, _) = crate::panel::area(scripted);
        let middle = rail::middle_of(area, self.rail.at);
        let side = self.rail.side;
        self.rail_pointer.set(true);
        self.rail.set_hovered(true);
        self.rail_drag = Some(cx.spawn_in(window, async move |this, cx| {
            // What the press turned out to be, and (for a pull) how far the hand had pulled at the last look and where along the edge it was.
            let mut kind: Option<rail::pull::Gesture> = None;
            let (mut travel, mut level) = (0.0, start.1);
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let go = this.update_in(cx, |this, window, cx| {
                    if !crate::panel::button_down(scripted) {
                        // Let go. What the button did on the way up is told
                        // after this: it is not a click if the rail moved.
                        if this.rail_moving {
                            this.rail_moving = false;
                            this.rail.carry(false, cx);
                            this.rail_dragged = Some(Instant::now());
                            if kind == Some(rail::pull::Gesture::Pull) {
                                this.let_go_of_pull(travel, level, window, cx);
                            } else {
                                this.publish_extras(cx);
                            }
                        } else if this.rail.slot_under(start, cx).is_none()
                            && let Some(release) = rail::pull::press(this.rail.pinned())
                        {
                            // A press that did not move, on a quiet place of a pinned plate: the rail is given back to its rest.
                            this.pin_rail(release);
                        }
                        let inside = crate::panel::pointer(scripted).is_some_and(|at| this.rail.pointer_on(at));
                        this.rail_pointer.set(inside);
                        this.rail.set_hovered(inside);
                        this.rail_drag = None;
                        this.refresh_rail(window, cx);
                        return false;
                    }
                    let Some(now) = crate::panel::pointer(scripted) else {
                        return true;
                    };
                    let (across, along) = (now.0 - start.0, now.1 - start.1);
                    if kind.is_none() {
                        kind = rail::pull::gesture(across, along);
                    }
                    let Some(kind) = kind else {
                        return true;
                    };
                    this.rail_moving = true;
                    this.rail.carry(true, cx);
                    // A card that is open would be left behind: it goes with it.
                    this.rail_pointer.set(true);
                    match kind {
                        rail::pull::Gesture::Drag => {
                            let at = rail::at_of(area, middle + along);
                            let side = rail::side_near(area, now.0);
                            this.rail.follow(at, side, cx);
                        }
                        rail::pull::Gesture::Pull => {
                            let before = travel;
                            travel = rail::pull::travel(side, start.0, now.0);
                            level = now.1;
                            if let Some(tap) = rail::pull::crossing(before, travel) {
                                this.feel(tap);
                            }
                            this.rail.pull(Some(rail::pull::Pull { travel, level }), cx);
                        }
                    }
                    true
                });
                if !go.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// What letting go did to the pin (`rail::pull::release`, or `press` for a press on a quiet place): the rail is pinned out or given back to its rest, and the
    /// hand is told.
    fn pin_rail(&mut self, release: rail::pull::Release) {
        let pinned = self.rail.pinned();
        if let Some(tap) = release.tap() {
            self.feel(tap);
        }
        self.rail.set_pinned(release.pinned(pinned));
    }

    /// The hand let go of a pull of `travel` points, level with `level`: past the threshold the rail is pinned out, or given back to its rest if it was
    /// pinned; under it the plate goes back, on a spring where motion is wanted, and the pin is what it was (`rail::pull::release`).
    fn let_go_of_pull(&mut self, travel: f64, level: f64, window: &Window, cx: &mut Context<Self>) {
        let release = rail::pull::release(travel, self.rail.pinned());
        self.pin_rail(release);
        if release == rail::pull::Release::Back && travel > 0.0 && crate::widgets::moves() {
            self.spring_back_rail(travel, level, window, cx);
        } else {
            self.rail.pull(None, cx);
        }
    }

    /// The plate that was let go of under the threshold goes back to the edge on the window's soft spring, a frame at a time while it moves (`rail::pull::back`).
    fn spring_back_rail(&mut self, from: f64, level: f64, window: &Window, cx: &mut Context<Self>) {
        let way = rail::pull::back(from, Instant::now());
        self.rail_spring = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let more = this.update_in(cx, |this, _, cx| {
                    let now = Instant::now();
                    if way.settled(now) {
                        this.rail.pull(None, cx);
                        this.rail_spring = None;
                        return false;
                    }
                    let travel = f64::from(way.drawn(now)[0]);
                    this.rail.pull(Some(rail::pull::Pull { travel, level }), cx);
                    true
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// A soft tap on the trackpad for what the hand has done to the rail, if the setting allows it. It is kept in the record that a script reads: a script
    /// has no hand on a trackpad, and a window that is not the Mac's makes no tap.
    fn feel(&mut self, tap: rail::pull::Tap) {
        if !self.config.rail.haptics {
            return;
        }
        if self.rail_taps.len() >= 16 {
            self.rail_taps.remove(0);
        }
        self.rail_taps.push(tap);
        #[cfg(target_os = "macos")]
        {
            if !self.scripted {
                crate::macos::tap();
            }
        }
    }

    /// Whether a click is what the rail was told or is the end of a drag.
    fn dragged_just_now(&self) -> bool {
        self.rail_moving || self.rail_dragged.is_some_and(|at| at.elapsed() < Duration::from_millis(350))
    }

    /// Puts the rail at a place along the edge, and at an edge (what a test
    /// says, and what the settings do when the place is to be reset).
    pub fn move_rail(&mut self, at: f64, side: Option<rail::Side>, window: &Window, cx: &mut Context<Self>) {
        let side = side.unwrap_or(self.rail.side);
        self.rail.follow(at, side, cx);
        self.publish_extras(cx);
        self.refresh_rail(window, cx);
    }

    /// An open card shows a screen, which changes without anyone saying so:
    /// it is looked at again now and then.
    fn keep_card_current(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.rail_card.is_none() {
            self.rail_task = None;
            return;
        }
        if self.rail_task.is_some() {
            return;
        }
        self.rail_task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let open = this.update_in(cx, |this, window, cx| {
                    this.refresh_rail(window, cx);
                    this.rail_card.is_some()
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// The inbox goes on to the next agent that wants the user, once one is
    /// done with, and ends when there is none. Out of the inbox, nothing
    /// follows.
    fn move_on(&mut self, from: &rail::Key, cx: &App) {
        if !self.rail_inbox {
            return;
        }
        let agents = self.rail_entries(cx);
        // What asks goes first, in the order of the queue; then what failed, as the rail has it.
        self.rail_card = self.first_asking(from).or_else(|| rail::next_urgent(&agents, from));
    }

    /// Answers the question an agent shows with one of its choices, now.
    /// What is asked is read again first: it may have moved on since the card
    /// was drawn, or been answered in the pane, and keys for a question that
    /// is not there would be typed into whatever the agent shows instead. So
    /// when the choice is not the one that was picked (`label` says what it
    /// was), nothing is sent. Whether the question goes on after the answer
    /// (a box that was ticked, the first of several questions) is what comes
    /// back: the card that shows it is to stay then. What `answer_menu` says
    /// of an answer that was not typed (and why) is not told here.
    fn send_answer(&mut self, key: &rail::Key, option: usize, label: Option<&str>, cx: &mut Context<Self>) -> bool {
        matches!(self.answer_menu(key, option, label, cx), board_answer::Typed::Stays)
    }

    /// A choice was picked on the card: it is held for `[rail] undo` seconds,
    /// in which the user can take it back, and then it is sent. An answer
    /// that was held before goes now: one at a time is held.
    fn answer_later(&mut self, key: &rail::Key, option: usize, window: &mut Window, cx: &mut Context<Self>) {
        let far = self.is_far(key, cx);
        let picked = self
            .rail
            .state
            .read(cx)
            .card
            .as_ref()
            .filter(|card| &card.agent.key == key)
            .and_then(|card| {
                let menu = card.menu.as_ref()?;
                // A choice that has no keys (where the cursor is is not known)
                // cannot be made, and is not held out as if it could. What a computer that is not open asks was read
                // there, and which keys it takes is for that computer to say when it is pressed. What a Thread offers is
                // answered by name and has no keys at all.
                let by_name = matches!(menu.kind, menu::Kind::Offered | menu::Kind::OfferedOrWords);
                if !far && !by_name && menu::answer(menu, option).is_empty() {
                    return None;
                }
                Some((menu.options.get(option)?.clone(), card.agent.title().to_string()))
            });
        let Some((label, title)) = picked else {
            return;
        };
        self.hold_answer(key, option, label, title, false, window, cx);
    }

    /// An answer that was picked is held for `[rail] undo` seconds, and then sent (`send_held`), unless it is taken back or another is
    /// picked first. It is what a press on the rail's card comes to (`answer_later`) and what a press on a card of the Board comes to
    /// (`answer_from_board`): the one place that holds an answer, so that the two cannot disagree on how long, on one at a time, or on
    /// which ask it is for. With no hold (`undo = 0`) it is sent at once. `from_board` says that a card of the Board picked it: that card is told
    /// how it ended, and the rail's own card, and the inbox that follows it, are left as they are (`answered`).
    #[allow(clippy::too_many_arguments)]
    fn hold_answer(&mut self, key: &rail::Key, option: usize, label: String, title: String, from_board: bool, window: &mut Window, cx: &mut Context<Self>) {
        let far = self.is_far(key, cx);
        self.send_held(window, cx);
        let hold = self.config.rail.undo;
        self.rail_answers += 1;
        let serial = self.rail_answers;
        self.rail_from_board = from_board.then_some(serial);
        // The ask that this is the answer to is the one that the card was drawn for: a later ask of the same agent is not answered by it, though it be asked in the same words with the same
        // choices, and nor is one that the queue came to hold in the moment before the card was drawn again. A card of the Board is drawn from the queue, and is pressed for the ask that stands.
        let drawn = if from_board { None } else { self.drawn_ask_of(key, cx) };
        self.rail_asked = drawn.or_else(|| self.ask_of(key)).map(|ask| (key.clone(), ask));
        // And, where it is the choices of a Thread's question, the card that was pressed: it goes to that very card or to none.
        self.rail_asked_as = self.drawn_offers(key, cx).map(|menu| (key.clone(), menu));
        // And what the agent had said of itself: a card of the Board is given no number of the ask, so this is what tells its question from the next. The rail's card of an agent of a computer
        // that is not open is drawn from what was read there when the agent had said so much (`FarMenu::count`), which is the count that the press is held to: the poll may have brought
        // another since, and the words of the next question can be the same words. A computer that does not say it leaves the press to the words.
        self.rail_said = if from_board {
            Some((key.clone(), self.status_serial_of(key, cx)))
        } else if far {
            self.far_menu_count(key).map(|count| (key.clone(), Some(count)))
        } else {
            None
        };
        // And, for the rail's card and an agent of a computer that is not open, what the queue said it asked: a press that is held for a moment can meet the agent's next question (`send_held_far`).
        self.rail_asked_words = if far && !from_board { self.asks.of_pane(key).map(|waiting| (key.clone(), waiting.title.clone())) } else { None };
        if hold <= 0.0 {
            if far {
                let held = rail::Pending { key: key.clone(), title, option, label, hold, serial, stage: rail::Stage::Held };
                self.send_held_far(held, window, cx);
            } else {
                let typed = self.answer_menu(key, option, Some(&label), cx);
                self.rail_from_board = None;
                self.answered(key, &typed, from_board, cx);
            }
            return;
        }
        self.rail_pending = Some(rail::Pending { key: key.clone(), title, option, label, hold, serial, stage: rail::Stage::Held });
        self.rail_pending_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(hold)).await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Not taken back, and not replaced by another.
                if this.rail_pending.as_ref().is_some_and(|held| held.serial == serial && held.is_held()) {
                    this.send_held(window, cx);
                    this.refresh_rail(window, cx);
                }
            });
        }));
    }

    /// Sends an answer that was held to an agent of a computer that is not open: over ssh, with the card saying so.
    fn send_held_far(&mut self, held: rail::Pending, window: &Window, cx: &mut Context<Self>) {
        let from_board = self.rail_from_board == Some(held.serial);
        // What the agent had said of itself when a card of the Board was pressed (`rail_said`) goes over ssh with the press: the computer reads what the agent asks as it presses, and the
        // label of an offer cannot tell the question that was picked for from the next one that is asked in the same words, while the count of what the agent has said can. The rail's
        // press has the count that its offers were read at, where its computer says it, and is checked by the label alone where it does not.
        let said = self.rail_said.take().filter(|(said_for, _)| said_for == &held.key).map(|(_, said)| said);
        let pressed_on = self.rail_asked_words.take().filter(|(words_for, _)| words_for == &held.key).map(|(_, words)| words);
        let mut bound = None;
        if from_board {
            let unsent = match said {
                // A press of the Board always has what the agent had said, even when that is nothing (0): not to have it is no press that this made.
                None => Some(tr!("Not sent").to_string()),
                // And the window may have heard of the agent since the press (a link that came back within the hold, in a computer that is open): the card shows what is not asked any more.
                Some(said) => self
                    .workspace_of(&held.key.0)
                    .and_then(|workspace| workspace.read(cx).unchanged_since(held.key.1, said, cx).err())
                    .map(|unsent| unsent.words().to_string()),
            };
            if let Some(words) = unsent {
                self.rail_from_board = None;
                self.rail_asked = self.rail_asked.take().filter(|(asked, _)| asked != &held.key);
                self.told_the_board(&held.key, &board_answer::Typed::Refused(words), cx);
                return;
            }
            bound = Some(said.flatten().unwrap_or(0));
        }
        // A press of the rail's card was picked for the question that the queue had then. Held for a moment, it can meet the agent's next question, which the queue names as it named the first
        // and which the computer, that checks the label alone, takes it for the answer to when it offers the same things: the card says that it asks something else now, and nothing is sent.
        // The words tell the next question from the first when they are other words. When they are the same (a permission for one command is worded as the permission for the next) the count
        // of what the agent has said does, as the poll says it now against what it was when the offers were read: a poll that came in between has moved it.
        if !from_board {
            let other_words = pressed_on.is_some_and(|pressed_on| self.asks.of_pane(&held.key).is_some_and(|waiting| waiting.title != pressed_on));
            let spoken_since = match said.flatten() {
                Some(picked) => self.status_serial_of(&held.key, cx).is_some_and(|now| now != picked),
                None => false,
            };
            if other_words || spoken_since {
                self.rail_asked = self.rail_asked.take().filter(|(asked, _)| asked != &held.key);
                self.rail_pending = Some(rail::Pending { stage: rail::Stage::Failed(tr!("it asks something else now").to_string()), ..held });
                return;
            }
            // And the count goes with the press, as a card of the Board's does: the agent may have gone on since the computer was last asked, which Cursio there checks as the press is made.
            bound = said.flatten();
        }
        // Through the queue first, as an answer typed into a pane here: a second answer to the same ask is not sent, nor is one to an agent whose first answer is still on its way.
        let asked = match self.took_ask(&held.key, held.option, cx) {
            asking::Took::Refused => {
                if from_board {
                    // The card of the Board that pressed it says why nothing goes, in place of the note of what was to be sent; the rail is left alone.
                    self.rail_from_board = None;
                    let words = self.asks_refused.as_ref().map_or_else(|| tr!("Not sent").to_string(), |refused| refused.words());
                    self.told_the_board(&held.key, &board_answer::Typed::Refused(words), cx);
                } else if self.rail_card.as_ref() == Some(&held.key) {
                    self.rail_card = None;
                }
                return;
            }
            asking::Took::Ask(ask) => Some(ask),
            asking::Took::Unknown => None,
        };
        let job = FarJob::Choose { option: held.option, label: held.label.clone(), said: bound };
        // A press of the rail's card that is held to a count goes with an intent where the computer of that very agent says that it carries input out once for one (`farwatch::Row::once`): a number that is new
        // for every press, and the same for the send that is made again if no word of this one comes back (`sent_far`). The Board's press has none: it is never made again of itself.
        let intent = if !from_board && bound.is_some() && self.far_once(&held.key) { Some(self.far.fresh_intent()) } else { None };
        // The card of the rail is put away by an answer that went from it, not by one that went from the Board. What the press was goes with the send: the news of it
        // can come after another press has taken the shell's own slots.
        self.send_far(held, job, !from_board, Origin { board: from_board, ask: asked, said: bound, intent }, window, cx);
    }

    /// Sends the answer that is held, if there is one, without waiting for
    /// the rest of its time.
    fn send_held(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.rail_pending_task = None;
        // One that is on its way to another computer, or that did not get there, is not held: it is not for this to send.
        if self.rail_pending.as_ref().is_some_and(|held| !held.is_held()) {
            return;
        }
        let Some(held) = self.rail_pending.take() else {
            return;
        };
        if self.is_far(&held.key, cx) {
            self.send_held_far(held, window, cx);
            return;
        }
        let typed = self.answer_menu(&held.key, held.option, Some(&held.label), cx);
        let from_board = self.rail_from_board.take_if(|serial| *serial == held.serial).is_some();
        self.answered(&held.key, &typed, from_board, cx);
    }

    /// Takes back the answer that was held: nothing is sent.
    fn take_back(&mut self, cx: &mut Context<Self>) {
        // An answer that is on its way to another computer cannot be taken back: the card goes on saying so until it is
        // there, or says why it is not.
        if self.rail_pending.as_ref().is_some_and(|held| held.stage == rail::Stage::Sending) {
            return;
        }
        // An answer that is kept to be sent when its computer answers again is taken back too: the person says it is not to go.
        if let Some(key) = self.rail_card.clone() {
            self.asks.forget_kept(&key);
        }
        self.drop_held(cx);
    }

    /// The inbox key: the card of the agent that wants the user most, with
    /// the keyboard, ready for the number keys. The same key again puts it
    /// away. Asked for, it brings the rail back if it had been sent away or
    /// turned off, and it is there whether or not Cursio's window is in front.
    fn open_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rail_inbox && self.rail_card.is_some() {
            self.rail_card = None;
            self.refresh_rail(window, cx);
            return;
        }
        let agents = self.rail_entries(cx);
        let Some(first) = agents.first() else {
            return;
        };
        self.open_card(first.key.clone(), window, cx);
    }

    /// The card of an entry, with the keyboard: what the inbox key and the palette's "Show Schedule Runs" bring.
    fn open_card(&mut self, key: rail::Key, window: &mut Window, cx: &mut Context<Self>) {
        self.rail.undismiss();
        if self.rail.show == Show::Never {
            self.rail.show = match self.config.rail.show {
                Show::Never => Show::Auto,
                configured => configured,
            };
        }
        self.rail_card = Some(key);
        self.rail_inbox = true;
        self.rail.force(true);
        self.refresh_rail(window, cx);
        // The card's window is there once the rail has been put in order.
        cx.defer_in(window, |this, _, cx| this.give_the_card_the_keyboard(cx));
    }

    /// The jump key: Cursio comes forward on the tab and pane of the first ask of the queue that is not in the tab in front (the one the
    /// card lists first, on any computer), and says on the pill which it is. The next press goes on to the next one, and round to the
    /// first (`rail::Jumped`); what finished and what failed come after the asks. With none to go to it stays where it is and says so on the pill
    /// (`rail::jump_nowhere_words`: that none waits, or that what waits is in this tab).
    pub fn go_to_next_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let agents = self.rail_agents(cx);
        let queue: Vec<rail::Key> = self.asks.ordered().iter().map(|waiting| waiting.key.clone()).collect();
        // Where the person is looking is not where the key goes; while the window is away nobody is looking anywhere.
        let in_front = self.visible && notify::window_active(window);
        let here = match self.workspace() {
            Some(workspace) if in_front => workspace.read(cx).front_panes(),
            _ => Vec::new(),
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let order = rail::jump_order(&queue, &agents);
        let any_waiting = !order.is_empty();
        let Some(jump) = self.waiting_jumped.press(order, &here, now) else {
            self.voice.notice(rail::jump_nowhere_words(any_waiting).to_string(), Instant::now());
            self.voice_moved(None, window, cx);
            return;
        };
        let words = agents.iter().find(|agent| agent.key == jump.key).map(|agent| rail::jump_words(&jump, agent));
        self.reveal_pane(&jump.key.0, jump.key.1, window, cx);
        self.voice.notice(words.unwrap_or_default(), Instant::now());
        self.voice_moved(None, window, cx);
    }

    /// The keyboard goes to the card, which the keys that answer are for.
    fn give_the_card_the_keyboard(&mut self, cx: &mut Context<Self>) {
        let (Some(handle), Some(view)) = (self.rail.card_handle(), self.rail.card_view()) else {
            return;
        };
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |card, cx| card.take_keyboard(false, window, cx));
        });
    }

    /// What the rail shows, for tests.
    pub fn rail_report(&self, cx: &App) -> String {
        let state = self.rail.state.read(cx);
        let mut out = format!(
            "rail: {}\nenabled: {}\ninbox: {}\nside: {:?}\nat: {:.3}\ntheme: {}\nnotch: {}\nagents: {}\nsort: {}\npinned: {}\ntaps: {}\n",
            if self.rail.visible() { "shown" } else { "away" },
            self.rail.enabled(),
            if self.rail_inbox { "yes" } else { "no" },
            self.rail.side,
            self.rail.at,
            if state.theme.appearance == theme::Appearance::Dark { "dark" } else { "light" },
            if state.tucked { "yes" } else { "no" },
            state.agents.len(),
            rail::sort_mode().word().to_lowercase(),
            if self.rail.pinned() { "yes" } else { "no" },
            if self.rail_taps.is_empty() { "-".to_string() } else { self.rail_taps.iter().map(|tap| tap.word()).collect::<Vec<_>>().join(",") }
        );
        // What peeks out of the rest, and the one dot on the sliver. `notch` above says that the rail is at rest, as the sliver or as the plate that peeks out of it.
        let peek = state.peek.as_ref().and_then(|peek| {
            let agent = state.agents.iter().find(|agent| agent.key == peek.key)?;
            let said = rail::peek::words(peek, agent);
            Some(format!("{} | {}", said.first, said.second))
        });
        out.push_str(&format!(
            "peek: {}\ndot: {}\n",
            peek.as_deref().unwrap_or("-"),
            rail::sliver_dot(&rail::Tally::of(&state.agents)).map_or("-", |look| look.word()),
        ));
        let dash = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".to_string());
        let chips = rail::host_chips(&state.agents);
        for (ix, agent) in state.agents.iter().enumerate() {
            out.push_str(&format!(
                "{}: {} | {} | {} | machine {} | task {} | activity {} | said {}{}{}\n",
                ix + 1,
                agent.title(),
                agent.word(),
                dash(&agent.place),
                agent.machine().unwrap_or("-"),
                dash(&agent.task),
                dash(&agent.activity),
                dash(&agent.message),
                if agent.guessed { " | guessed" } else { "" },
                if agent.seat.is_some() { format!(" | is {}", agent.name) } else { String::new() },
            ));
            if !agent.mark.is_empty() {
                out.push_str(&format!("   mark: {}\n", agent.mark.words()));
            }
            if let Some(chip) = &chips[ix] {
                out.push_str(&format!("   chip: {chip}\n"));
            }
            // The bubble that is up says what this circle is, a line each.
            if let Some(tip) = self.rail.tip_said().filter(|tip| tip.key == agent.key) {
                let words: Vec<&str> = tip.lines.iter().map(|line| line.words.as_str()).collect();
                out.push_str(&format!("   tip: {}\n", words.join(" | ")));
            }
            let head = rail::head_of(&state.agents, &agent.key);
            if head != agent.key {
                out.push_str(&format!("   under: pane {}\n", head.1));
            }
            if let Some(gone) = &agent.gone {
                out.push_str(&format!(
                    "   unreachable: {} | agents {} | waiting {} | why {} | {}\n",
                    gone.seen_words(),
                    gone.agents,
                    gone.waiting,
                    gone.why.as_deref().unwrap_or("-"),
                    if gone.stuck { "stuck" } else { "asked again by itself" },
                ));
            }
            if let Some(outside) = &agent.outside {
                out.push_str(&format!(
                    "   outside: {} | folder {} | resume {} | quiet {}\n",
                    outside.host,
                    dash(&outside.cwd),
                    dash(&outside.resume),
                    outside.quiet_secs.map_or("-".to_string(), crate::elapsed::span),
                ));
            }
            if let Some(silence) = agent.silence {
                out.push_str(&format!(
                    "   silence: {}\n",
                    match silence {
                        rail::Silence::SetUp(which) => format!("set up {}", which.word()),
                        rail::Silence::Restart(which) => format!("restart {}", which.word()),
                    }
                ));
            }
            for sub in &agent.subagents {
                out.push_str(&format!(
                    "   subagent: {} | {} | {}\n",
                    sub.name,
                    if sub.done { "done" } else { "at work" },
                    sub.activity.as_deref().or(sub.task.as_deref()).unwrap_or("-"),
                ));
            }
        }
        out.push_str(&self.asks_report());
        if let Some(card) = &state.card {
            out.push_str(&format!("card: {} (pane {})\n", card.agent.title(), card.agent.key.1));
            if let Some((nth, of)) = card.stack.place {
                out.push_str(&format!("card asks: {nth} of {of}\n"));
            }
            for row in &card.stack.others {
                out.push_str(&format!("stack: {} | {} | {} | pane {}\n", row.kind.word().to_lowercase(), row.who, row.title, row.key.1));
            }
            match &card.menu {
                Some(menu) => {
                    out.push_str(&format!(
                        "menu: {:?} | {} | cursor {:?}\n",
                        menu.kind,
                        menu.question.as_deref().unwrap_or("-"),
                        menu.cursor
                    ));
                    for (ix, option) in menu.options.iter().enumerate() {
                        out.push_str(&format!("  {}. {option}\n", ix + 1));
                    }
                }
                None => out.push_str("menu: none\n"),
            }
            // What the body is made of, and what is in the capsule under it: the card is drawn from these.
            let blocks = rail::blocks_of(card, rail::limits_told(&card.agent));
            let names: Vec<&str> = blocks.iter().map(rail::Block::name).collect();
            out.push_str(&format!("body: {}\n", if names.is_empty() { "-".to_string() } else { names.join(" ") }));
            let tools: Vec<&str> = rail::tools_of(&card.agent).into_iter().map(rail::Tool::name).collect();
            out.push_str(&format!("composer: {}\n", if tools.is_empty() { "buttons".to_string() } else { tools.join(" ") }));
            out.push_str(&format!("card height: {:.0}\n", rail::card_height(card)));
            out.push_str(&format!("tail: {} lines\n", card.tail.len()));
            for line in &card.tail {
                out.push_str(&format!("  | {line}\n"));
            }
            if let Some(held) = &card.pending {
                out.push_str(&format!(
                    "held: {} to {} (choice {}) for {}s{}\n",
                    held.label,
                    held.title,
                    held.option + 1,
                    held.hold,
                    match &held.stage {
                        rail::Stage::Held => String::new(),
                        rail::Stage::Sending => " | sending".to_string(),
                        rail::Stage::Unconfirmed(why) => format!(" | unconfirmed: {why}"),
                        rail::Stage::Failed(why) => format!(" | failed: {why}"),
                        rail::Stage::Kept(why) => format!(" | failed: {why} | kept to be sent again"),
                    }
                ));
                out.push_str(&format!("footer: {}\n", held.words(held.key == card.agent.key)));
            }
            for (ix, row) in card.runs.iter().enumerate() {
                out.push_str(&format!(
                    "run {}: {} | {} | {} | {} | seats {}\n",
                    ix + 1,
                    row.title,
                    row.chip(),
                    row.reason,
                    row.when,
                    row.seats.len()
                ));
            }
        } else {
            out.push_str("card: none\n");
        }
        for (name, frame) in [("pill", self.rail.pill_frame()), ("card", self.rail.card_frame()), ("tip", self.rail.tip_frame())] {
            if let Some(frame) = frame {
                out.push_str(&format!("{name} frame: {:.0} {:.0} {:.0} {:.0}\n", frame.x, frame.y, frame.w, frame.h));
            }
        }
        // The plate's own window as it is now (a pull makes it wider than the pill's box above) and the bell that grows out of it.
        if let Some(plate) = self.rail.plate() {
            let frame = plate.frame;
            out.push_str(&format!("plate frame: {:.0} {:.0} {:.0} {:.0}\n", frame.x, frame.y, frame.w, frame.h));
            if let Some(bell) = plate.parts.and_then(|parts| parts.bell) {
                out.push_str(&format!("bell: reach {:.0} | half {:.0}\n", bell.reach, bell.half));
            }
        }
        if let Some((x, y)) = self.rail_column() {
            out.push_str(&format!("column: {x:.0} {y:.0}\n"));
        }
        out.push_str(&self.watching_report(cx));
        out
    }

    /// Whether the rail is on, for tests.
    pub fn rail_enabled(&self) -> bool {
        self.rail.enabled()
    }

    /// The rail's windows, for tests to look at and press.
    pub fn rail_windows(&self) -> (Option<gpui_kit::AnyWindowHandle>, Option<gpui_kit::AnyWindowHandle>) {
        (self.rail.pill_handle(), self.rail.card_handle())
    }

    /// Where the column of tiles begins in the pill's window (the plate's, which holds the card too when one is open), for tests that press a tile: the window's corner is
    /// the column's only when no card is open.
    pub fn rail_column(&self) -> Option<(f64, f64)> {
        self.rail.column().map(|column| (column.x, column.y))
    }

    /// The window of the bubble beside a circle, when there is one, for tests to look at.
    #[cfg(feature = "offscreen")]
    pub fn rail_tip_window(&self) -> Option<gpui_kit::AnyWindowHandle> {
        self.rail.tip_handle()
    }

    /// The pointer has rested on a circle of the rail, or been off the circles, for as long as it takes (see `rail::Rest`).
    pub fn rail_rested(&mut self, cx: &mut Context<Self>) {
        self.rail.rested(cx);
    }

    /// The numbers the system knows the rail's windows by.
    #[cfg(not(feature = "offscreen"))]
    pub fn rail_numbers(&self) -> (Option<u32>, Option<u32>) {
        (self.rail.pill_number(), self.rail.card_number())
    }

    /// The card's view, for tests to type into.
    pub fn rail_card_view(&self) -> Option<Entity<crate::rail_ui::CardView>> {
        self.rail.card_view()
    }

    /// What a click in the rail would have done, without the click, for
    /// tests of what the shell makes of it.
    pub fn rail_do(&mut self, what: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let card = self.rail_card.clone();
        let event = match what {
            "pick" => text.trim().parse::<usize>().ok().and_then(|n| {
                self.rail.state.read(cx).agents.get(n.checked_sub(1)?).map(|agent| RailEvent::Pick(agent.key.clone()))
            }),
            "close" => Some(RailEvent::Close),
            "reveal" => card.map(RailEvent::Reveal),
            "reply" => card.map(|key| RailEvent::Reply(key, text.to_string())),
            "choose" => card
                .zip(text.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1)))
                .map(|(key, option)| RailEvent::Choose(key, option)),
            "answer" => card
                .zip(text.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1)))
                .map(|(key, option)| RailEvent::Answer(key, option)),
            "undo" => Some(RailEvent::Undo),
            "step" => text.trim().parse::<i32>().ok().map(RailEvent::Step),
            "inbox" => {
                self.open_inbox(window, cx);
                return;
            }
            "next" => {
                self.go_to_next_waiting(window, cx);
                return;
            }
            // The key of a tile: `tile N` is Ctrl-Opt-N.
            "tile" => {
                if let Ok(number) = text.trim().parse::<usize>() {
                    self.open_tile(number, window, cx);
                }
                return;
            }
            // A scripted run holds no key of the system: `keys on` shows the keys of the tiles on their bubbles as if it had them, `keys off` takes them away.
            "keys" => {
                #[cfg(target_os = "macos")]
                self.pretend_tile_keys(text.trim() != "off", window, cx);
                return;
            }
            // Files let go on a tile: `drop N PATH...` drops them on the Nth tile (the words are split at blanks, so no path of it has one).
            "drop" => {
                let mut words = text.split_whitespace();
                let key = words.next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| {
                    let agents = self.rail.state.read(cx).agents.clone();
                    rail::heads(&agents).get(n.checked_sub(1)?).map(|head| head.key.clone())
                });
                let paths: Vec<std::path::PathBuf> = words.map(std::path::PathBuf::from).collect();
                key.map(|key| RailEvent::Drop(key, paths))
            }
            "stop" => card.map(RailEvent::Interrupt),
            "seen" => card.map(RailEvent::Clear),
            "flip" => Some(RailEvent::Flip),
            "grab" => Some(RailEvent::Grab),
            "setup" => card.map(RailEvent::SetUp),
            "dismiss" => Some(RailEvent::Dismiss),
            "continue" => card.map(RailEvent::Continue),
            "forget" => card.map(RailEvent::Forget),
            "retry" => card.map(RailEvent::Retry),
            // A row of the card of the schedules' runs or of what happened while away: `runopen N`, `runread N`, `runsread`.
            "runopen" | "runread" | "runsread" => self.run_event_of(what, text, cx),
            // The card of what happened while away, as the palette brings it.
            "away" => {
                self.show_while_away(window, cx);
                return;
            }
            // The pointer comes onto the rail, or goes off it.
            "hover" => Some(RailEvent::Hover(text.trim() != "off")),
            _ => None,
        };
        match event {
            Some(event) => {
                let state = self.rail.state.clone();
                self.on_rail(&state, &event, window, cx);
            }
            None => eprintln!("cursio: nothing to do for rail {what} {text}"),
        }
    }

    /// What the user did in the rail.
    fn on_rail(
        &mut self,
        _: &Entity<crate::rail_ui::RailState>,
        event: &RailEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The button going up where it was pressed is a click to the toolkit,
        // and not to the user, when the rail was taken along the edge.
        if self.dragged_just_now() && !matches!(event, RailEvent::Grab | RailEvent::Hover(_)) {
            return;
        }
        // The card of the schedules' runs is its own: what its rows and keys ask is done in `shell/schedules.rs`.
        if self.on_run_event(event, window, cx) {
            self.refresh_rail(window, cx);
            return;
        }
        match event {
            // An agent that runs outside Cursio has no pane to show, answer, stop or set up: all that is done with it is to look,
            // go back to its session here, or send it away.
            RailEvent::Reveal(key)
            | RailEvent::Reply(key, _)
            | RailEvent::Choose(key, _)
            | RailEvent::Answer(key, _)
            | RailEvent::Interrupt(key)
            | RailEvent::Clear(key)
            | RailEvent::SetUp(key)
                if crate::workspace::elsewhere::is_elsewhere(key.1) => {}
            // The entry of a computer that cannot be reached is no pane: it can be asked again, and the computer opened.
            RailEvent::Retry(key) => {
                if let Some(name) = &key.0 {
                    self.ask_soon(name, 0, window, cx);
                }
            }
            RailEvent::Reply(key, _)
            | RailEvent::Choose(key, _)
            | RailEvent::Answer(key, _)
            | RailEvent::Interrupt(key)
            | RailEvent::Clear(key)
            | RailEvent::SetUp(key)
                if key.1 == rail::UNREACHABLE => {}
            RailEvent::Continue(key) => {
                if crate::workspace::elsewhere::is_elsewhere(key.1)
                    && let Some(workspace) = self.workspace_of(&key.0)
                {
                    workspace.update(cx, |workspace, cx| workspace.continue_elsewhere(key.1, window, cx));
                    self.rail_card = None;
                    self.show(window, cx);
                }
            }
            RailEvent::Forget(key) => {
                if crate::workspace::elsewhere::is_elsewhere(key.1)
                    && let Some(workspace) = self.workspace_of(&key.0)
                {
                    workspace.update(cx, |workspace, cx| workspace.dismiss_elsewhere(key.1, cx));
                    self.rail_card = None;
                }
            }
            RailEvent::Grab => {
                self.grab_rail(window, cx);
                return;
            }
            RailEvent::Pick(key) => {
                // The circle of the card that is open puts it away.
                self.rail_card = if self.rail_card.as_ref() == Some(key) { None } else { Some(key.clone()) };
            }
            RailEvent::Close => self.rail_card = None,
            RailEvent::OpenAnswer(key, id, words, saved) => {
                if let Some(waiting) = self.asks.of_pane(key)
                    && &waiting.id == id && self.typed_on_card(key, cx) == crate::rail::words::Typed::Answer
                    && let crate::waiting::Route::Acp { pane, ask } = &waiting.route
                    && pane == key
                    && let Some(workspace) = self.workspace_of(&key.0)
                    && workspace.update(cx, |ws, cx| ws.keep_card_answer(key.1, *ask, words, window, cx))
                {
                    if let Some((target, revision)) = saved {
                        crate::rail_ui::replies::with(|drafts| drafts.clear_if(target, *revision));
                    }
                    self.rail_card = None;
                    self.reveal_pane(&key.0, key.1, window, cx);
                }
            }
            RailEvent::Reveal(key) => {
                if self.is_far(key, cx)
                    && let Some(watch) =
                        key.0.as_deref().and_then(|name| self.far.watches.iter_mut().find(|watch| watch.name == name))
                {
                    watch.clear(key.1);
                }
                self.rail_card = None;
                self.reveal_pane(&key.0, key.1, window, cx);
                // What the card offered with it (a reply that was begun there) goes to the Thread that is in front now.
                self.carry_card_reply(key, window, cx);
            }
            // What would be set up is on the other computer, and is not something to do from here.
            RailEvent::SetUp(key) if self.is_far(key, cx) => {}
            RailEvent::Reply(key, text) if self.is_far(key, cx) => {
                // Words that were written beside a question that is not the one asked now are not sent, here as on this computer: the card is drawn again a moment after the poll has changed the queue.
                if self.words_are_for_another_ask(key, text, window, cx) {
                    return;
                }
                // Words at a choice are no answer to it, here as on this computer: the person has them back and is told so.
                let typed = self.typed_on_card(key, cx);
                if !typed.go() {
                    self.give_words_back(key, text, tr!("It asks you to choose: pick one of its answers, or open its Thread").to_string(), window, cx);
                    return;
                }
                // Over ssh, with the card saying so while it is on its way: the card stays until it is there.
                self.reply_far(key, text, typed, window, cx);
            }
            RailEvent::Reply(key, text) => self.rail_reply(key, text, window, cx),
            RailEvent::Choose(key, option) if self.is_far(key, cx) => {
                let card = self.rail.state.read(cx).card.as_ref().filter(|card| &card.agent.key == key).cloned();
                if let Some((card, menu)) = card.and_then(|card| card.menu.clone().map(|menu| (card, menu)))
                    && let Some(label) = menu.options.get(*option)
                {
                    self.rail_answers += 1;
                    let held = rail::Pending {
                        key: key.clone(),
                        title: card.agent.title().to_string(),
                        option: *option,
                        label: label.clone(),
                        hold: 0.0,
                        serial: self.rail_answers,
                        stage: rail::Stage::Held,
                    };
                    self.send_held_far(held, window, cx);
                }
            }
            RailEvent::Choose(key, option) => {
                self.send_answer(key, *option, None, cx);
            }
            RailEvent::Answer(key, option) => self.answer_later(key, *option, window, cx),
            RailEvent::Undo => self.take_back(cx),
            RailEvent::Step(by) => {
                // Along the queue of what waits for the user while the card is of an agent that asks; else, and past its ends, along the rail.
                let agents = self.rail_entries(cx);
                if let Some(to) = self.step_asking(*by).or_else(|| rail::step(&agents, self.rail_card.as_ref(), *by)) {
                    self.rail_card = Some(to);
                }
                // The toggle of the order of the slots (`rail-sort-mode`) says `Step(0)` once it has changed the order: it is saved
                // from here, and a step that changed nothing is not a write (`set_extras` looks first).
                self.publish_extras(cx);
            }
            RailEvent::Interrupt(key) if self.is_far(key, cx) => self.stop_far(key, window, cx),
            RailEvent::Interrupt(key) => {
                if let Some(workspace) = self.workspace_of(&key.0) {
                    workspace.update(cx, |workspace, cx| {
                        workspace.interrupt_pane(key.1, cx);
                    });
                }
            }
            RailEvent::Clear(key) => {
                if self.is_far(key, cx) {
                    // What a computer that is not open said is looked at here and not there: it is hidden until it changes.
                    if let Some(watch) =
                        key.0.as_deref().and_then(|name| self.far.watches.iter_mut().find(|watch| watch.name == name))
                    {
                        watch.clear(key.1);
                    }
                } else if let Some(workspace) = self.workspace_of(&key.0) {
                    workspace.update(cx, |workspace, cx| workspace.clear_status(key.1, cx));
                }
                self.rail_card = None;
                self.move_on(key, cx);
            }
            RailEvent::Flip => {
                self.rail.side = self.rail.side.flipped();
                self.rail_card = None;
                self.publish_extras(cx);
            }
            RailEvent::Dismiss => {
                let urgent = rail::Tally::of(&self.rail_entries(cx)).urgent();
                self.rail_pointer.set(false);
                self.rail.dismiss(urgent);
                self.rail_card = None;
            }
            RailEvent::SetUp(key) => {
                if let Some(workspace) = self.workspace_of(&key.0) {
                    workspace.update(cx, |workspace, cx| workspace.set_up_pane(key.1, cx));
                }
            }
            // The rows of the schedules' card were dealt with before this (`on_run_event`).
            RailEvent::OpenRun(..) | RailEvent::ReadRun(..) | RailEvent::ReadAllRuns(_) => {}
            RailEvent::Hover(on) => {
                // A test says where the pointer is: the looks at it go on from there.
                self.rail_pointer.set(*on);
                self.rail.set_hovered(*on);
            }
            // The bubble beside a circle is kept by the rail's host, which has no need of the rest of this.
            RailEvent::Over(slot, on) => {
                self.rail.circle_hovered(*slot, *on, cx);
                return;
            }
            // Files dragged over a tile: its bubble says what letting go does (the host keeps it).
            RailEvent::Dropping(slot) => {
                // The toolkit brings the app forward when the files are let go: the program the person is in is noted before that, to have the keyboard
                // back when the card goes.
                #[cfg(target_os = "macos")]
                if slot.is_some() && !self.scripted {
                    crate::macos::remember_front();
                }
                self.rail.dropping(*slot, cx);
                return;
            }
            // Files let go on a tile: its card opens with their paths in the reply, unsent.
            RailEvent::Drop(key, paths) => {
                self.rail.dropping(None, cx);
                self.drop_on_tile(key.clone(), paths.clone(), window, cx);
                return;
            }
            RailEvent::Peek(key) => {
                // When a card is already open and no answer is being held, moving along the circles shows each in turn: where the pointer is looked for the card goes to a circle the
                // pointer has rested on (`Host::peek_now`), so a hand on its way along the column opens none of the cards it passes over.
                let may = self.rail_card.is_some() && self.rail_card.as_ref() != Some(key) && self.rail_pending.is_none();
                if self.rail.peek_now(key, may, cx) {
                    self.rail_card = Some(key.clone());
                } else {
                    return;
                }
            }
        }
        self.refresh_rail(window, cx);
    }

    /// The user clicked a notification: the pane it was about comes to the
    /// front.
    pub fn reveal(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((machine, pane)) = notify::untag(tag) else {
            return;
        };
        self.reveal_pane(&machine, pane, window, cx);
    }

    /// Brings a pane to the front of the window, and the window to the user (on Windows, the window of an agent that was taken out where the pane is in one).
    pub fn reveal_pane(&mut self, machine: &Option<String>, pane: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_pane_as(machine, pane, None, window, cx);
    }

    /// `reveal_pane` for a press on a banner that kept what it was about (`anchor`): the pane that holds the banner's Thread comes to the front wherever it is now, and a
    /// banner whose Thread is gone comes to the project's tab, or says that the tab was closed (`Workspace::reveal_banner`).
    pub fn reveal_pane_as(&mut self, machine: &Option<String>, pane: u32, anchor: Option<&notify::address::Anchor>, window: &mut Window, cx: &mut Context<Self>) {
        let ix = match machine {
            None => Some(0),
            Some(name) => self.list.iter().position(|slot| &slot.name == name),
        };
        let Some(ix) = ix else {
            // A computer that is not open (one that is watched, whose agents are on the rail, or whose notification was
            // clicked): it is opened, and the pane is shown when it is there.
            if let Some(name) = machine {
                self.reveal_when_open(name, pane, anchor, window, cx);
            }
            return;
        };
        match &self.list[ix].slot {
            Slot::Ready { workspace, .. } => {
                let workspace = workspace.clone();
                self.select(ix, window, cx);
                // An agent that was taken out into a window of its own is brought forward in that window (`reveal`), and so is the one that holds the Thread or the project that the banner kept,
                // wherever the pane it names is. The first window is not brought forward after it: the call that follows would put it in front of the window that was asked for, and where
                // it went to the tray it would bring it back for a pane that is not in it.
                let out = workspace.read(cx).banner_arrives_in_a_window(pane, anchor, cx);
                // A pane that was closed since the press was made is said so, where the press would come to a window that shows nothing of it (`pane_gone.rs`).
                workspace.update(cx, |workspace, cx| workspace.reveal_banner(pane, anchor, window, cx));
                if !out {
                    self.show(window, cx);
                } else if cfg!(target_os = "macos") && !self.scripted {
                    // The window of the agent says nothing of the app, which a Mac brings up with it as `show` does.
                    cx.activate(true);
                }
            }
            // Still being reached, or not reached: it is the one in front, and the pane is shown once it is connected.
            _ => {
                let name = self.list[ix].name.clone();
                self.reveal_when_open(&name, pane, anchor, window, cx);
            }
        }
    }

    /// The tag of the last notification, for tests.
    pub fn last_note_tag(&self) -> Option<String> {
        self.notifier.last().map(|note| note.tag())
    }

    /// What was said, for tests.
    pub fn report(&self, cx: &App) -> String {
        let mut out = format!("notified: {}\n", self.notifier.count());
        if let Some(note) = self.notifier.last() {
            out.push_str(&format!(
                "last: {} | {} | {} | {}\n",
                note.kind.word(),
                note.machine.as_deref().unwrap_or("-"),
                note.title,
                note.body
            ));
        }
        out.push_str(&format!("attention: {}\n", self.machines.read(cx).waiting() + self.far_waiting(cx)));
        out.push_str(&format!("withdrawn: {}\nasking: {}\n", self.notifier.withdrawn(), self.asks.count()));
        // The tones that were asked for, once there is one (a scripted window plays none: this is what it would have played), and whose.
        if let (count @ 1.., Some(state)) = self.notifier.tones() {
            out.push_str(&format!("toned: {count} (last {})\n", state.word()));
        }
        // The sound that went to the player last, one of the eight (a state's, or the one that a press on Play asked for), and how many times Play was pressed.
        if let (Some(tone), presses) = self.notifier.played() {
            out.push_str(&format!("played: {} ({presses} on Play)\n", tone.word()));
        }
        // What the last banner with buttons offered (an ask's, or a limit's reset), which a script cannot read off the screen of the system.
        if let Some((buttons, allows)) = self.notifier.last_banner_offer() {
            let buttons = if buttons.is_empty() { "-".to_string() } else { buttons.join(", ") };
            out.push_str(&format!("buttons: {buttons}\nallows: {}\n", allows.unwrap_or("-")));
        }
        // What the Dock icon says whenever the window is away (a scripted window touches no Dock icon, so this is what it would say).
        let dock = notify::dock_label(self.config.dock_badge(), self.dock_number(false, cx), false);
        out.push_str(&format!("dock: {}\n", dock.as_deref().unwrap_or("-")));
        out
    }

    /// Moves the window to the screen the pointer is on, when it is on
    /// another: the user summons it where they are. Done between two updates
    /// (see `macos::native`).
    #[cfg(target_os = "macos")]
    fn come_to_the_pointer(&mut self, window: &Window, cx: &mut Context<Self>) {
        use crate::macos;
        let (Some((area, _)), Some(here), Some(native)) =
            (macos::usable_area_at_pointer(), macos::frame(window), macos::native(window))
        else {
            return;
        };
        if let Some(there) = summon::bring_to(area, here) {
            cx.spawn(async move |_, _| macos::place(&native, there, true)).detach();
        }
    }

    /// Comes over full-screen apps, or stops. The system is believed to allow that only to an app without a Dock icon
    /// (nothing of Apple's says so, and nobody here has watched it either way), so the app's kind changes with it.
    pub fn set_over_fullscreen(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if on == self.over_fullscreen {
            return;
        }
        self.over_fullscreen = on;
        self.publish_extras(cx);
        #[cfg(target_os = "macos")]
        if !self.scripted {
            // The kind of app is the row `Show app icon`'s and this switch's together: turned off, it does not bring back a Dock icon that the row has taken away (`app_icon.rs`).
            self.put_the_app_kind(cx);
            crate::macos::set_spaces(window, on);
            self.take_the_keyboard_back(window, cx);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
        self.refresh_status();
        cx.notify();
    }

    /// The palette's "Show the Rail Over Full-Screen Apps": the switch of the menu bar's "Over Full-Screen Apps". What it
    /// costs is said on the pill as it is done, and the same command undoes it: the Dock icon goes only because the
    /// person asked for this, and never as a side effect of anything else.
    fn switch_over_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.over_fullscreen;
        self.set_over_fullscreen(on, window, cx);
        let words = if on {
            tr!("Over full-screen apps: on. The Dock icon is gone; Cursio is in the menu bar")
        } else if cfg!(target_os = "macos") && !self.config.menubar.dock {
            // The row `Show app icon` took the Dock icon away, and this switch does not give it back (`app_icon.rs`).
            tr!("Over full-screen apps: off. Cursio stays in the menu bar")
        } else {
            tr!("Over full-screen apps: off. The Dock icon is back")
        };
        self.voice.notice(words.to_string(), Instant::now());
        self.voice_moved(None, window, cx);
    }

    /// What `cursio rail status` is told: the facts of the rail's windows, as the system has them now. A scripted run has
    /// no window system to ask, and says so.
    pub fn rail_answer(&self, question: &str) -> String {
        crate::railstatus::answer(question, || self.rail_facts())
    }

    fn rail_facts(&self) -> crate::railstatus::Facts {
        if self.scripted {
            return crate::railstatus::Facts::scripted();
        }
        let panels = self.rail.panel_facts();
        #[cfg(target_os = "macos")]
        let (policy, meant) = (crate::macos::policy(), Some(crate::macos::rail_plan()));
        #[cfg(not(target_os = "macos"))]
        let (policy, meant) = (None, None);
        crate::railstatus::Facts {
            scripted: false,
            policy,
            over_fullscreen: self.over_fullscreen,
            everywhere: self.config.rail_everywhere(),
            outside: self.config.rail.outside,
            shown: panels.iter().any(|panel| panel.visible),
            meant,
            panels,
        }
    }

    /// Switches between the ordinary window and the one that drops down.
    pub fn set_style(&mut self, style: SummonStyle, window: &mut Window, cx: &mut Context<Self>) {
        if style == self.style {
            return;
        }
        self.style = style;
        self.publish_extras(cx);
        #[cfg(target_os = "macos")]
        if !self.scripted {
            use crate::macos;
            match style {
                SummonStyle::Dropdown => {
                    self.normal_frame = macos::frame(window);
                    self.drop_down(false, window, cx);
                }
                SummonStyle::Window => {
                    self.stop_motion();
                    if let (Some(frame), Some(native)) = (self.normal_frame.take(), macos::native(window)) {
                        // Between two updates, like every move of the window.
                        cx.spawn(async move |_, _| macos::place(&native, frame, true)).detach();
                    }
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
        self.refresh_status();
        cx.notify();
    }

    // ---- pointing at the screen -----------------------------------------------

    /// The key for pointing at the screen: the screen goes dim for the user to
    /// draw a frame round something, and the picture of what is inside is put
    /// in the pane they are in, with what they say about it after it. The key
    /// again puts the frame away.
    pub fn point_at_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.region.is_some() {
            self.close_region(window, cx);
            // The key puts away a frame that the quick-entry bar asked for too: the bar comes back as it went.
            self.quick_comes_back(crate::quick_entry::Framed::Cancelled, window, cx);
            return;
        }
        self.open_region(false, window, cx);
    }

    /// The frame is put up over the screen: for a pane (the key), or for the quick-entry bar (`for_bar`, which has stepped aside and gets the
    /// picture back as a chip: it is for no pane yet, so no pane is looked for, and what is said is not listened to).
    fn open_region(&mut self, for_bar: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A frame put up before the picture is taken would be in the picture. (A scripted run takes none of a screen, and
        // its scripts frame again at once.)
        if !self.scripted && self.region_taking.is_some_and(|since| since.elapsed() < Duration::from_secs(5)) {
            if for_bar {
                self.region_refused(tr!("The last picture is still being taken: try again in a moment").to_string(), true, window, cx);
            }
            return;
        }
        if !cfg!(target_os = "macos") {
            self.region_refused(tr!("Pointing at the screen is for the Mac").to_string(), for_bar, window, cx);
            return;
        }
        // The picture is a file on this Mac: a pane on another computer cannot read it.
        if !for_bar && self.list.get(self.active).is_some_and(|machine| machine.spec.is_some()) {
            self.region_refused(tr!("That pane is on another computer: it cannot read a picture from this Mac").to_string(), false, window, cx);
            return;
        }
        // The picture is for a pane: there is to be one.
        if !for_bar && self.workspace().is_none() {
            self.region_refused(tr!("No pane to show the picture to").to_string(), false, window, cx);
            return;
        }
        let mode = if region::may_record() { RegionMode::Frame } else { RegionMode::Access };
        let talk = !for_bar && self.config.region.talk && self.voice.ready();
        let theme = self.local().read(cx).theme;
        let dark = theme.appearance == theme::Appearance::Dark;
        let (screen, main_height) = crate::panel::screen(self.scripted);
        let options = crate::panel::options(screen, main_height, true);
        let window_had_keyboard = notify::window_active(window);
        let opened = crate::panel::open(options, &[], dark, cx, |window, cx| {
            cx.new(|cx| RegionView::new(theme, mode, talk, window, cx))
        });
        let (handle, view) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not draw the frame over the screen: {error:#}");
                self.region_refused(tr!("The frame could not be drawn over the screen").to_string(), for_bar, window, cx);
                return;
            }
        };
        // The system keeps a window below the menu bar, where it can; the
        // frame is to cover all of the screen.
        if let Ok(Some(native)) = handle.update(cx, |_, window, _| crate::panel::Native::of(window)) {
            native.show(&crate::panel::Look { frame: screen, shapes: Vec::new(), parts: None });
        }
        let subscription = cx.subscribe_in(&view, window, Self::on_region);
        self.region = Some(RegionPanel { handle, view, screen, main_height, window_had_keyboard, talk, _events: subscription });
        // Cursio's own window is away, and is to stay so. When the app was
        // hidden to send it away, opening a window brings the app back, and
        // the window with it, a moment later.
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
        cx.notify();
    }

    /// A frame that cannot be put up: said on the pill of the dictation, as the key's frame says it, or in the quick-entry bar when the bar
    /// asked for it (`for_bar`): the bar comes back as it went, with the line.
    fn region_refused(&mut self, why: String, for_bar: bool, window: &mut Window, cx: &mut Context<Self>) {
        if for_bar {
            if !self.quick_comes_back(crate::quick_entry::Framed::Failed(why.clone()), window, cx) {
                self.voice.trouble(why, Instant::now());
                self.voice_moved(None, window, cx);
            }
            return;
        }
        self.voice.trouble(why, Instant::now());
        self.voice_moved(None, window, cx);
    }

    /// What was done in the frame.
    fn on_region(&mut self, _: &Entity<RegionView>, event: &RegionEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            RegionEvent::Cancelled => {
                self.close_region(window, cx);
                self.quick_comes_back(crate::quick_entry::Framed::Cancelled, window, cx);
            }
            RegionEvent::Allow => {
                region::ask_to_record(self.scripted);
                self.close_region(window, cx);
                self.quick_comes_back(crate::quick_entry::Framed::Cancelled, window, cx);
            }
            RegionEvent::Framed(rect) => {
                if let Some(panel) = self.close_region(window, cx) {
                    self.take_picture(*rect, &panel, window, cx);
                }
            }
        }
    }

    /// Puts the frame away, and the keyboard back to Cursio's window if that
    /// is where it was; whoever else had it has it again by themselves.
    fn close_region(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<RegionPanel> {
        let panel = self.region.take()?;
        let _ = panel.handle.update(cx, |_, window, _| window.remove_window());
        if panel.window_had_keyboard && !self.scripted {
            window.activate_window();
        }
        cx.notify();
        Some(panel)
    }

    /// The picture of what was framed is taken, a moment after the frame is
    /// gone: it would be in the picture otherwise.
    fn take_picture(&mut self, rect: Rect, panel: &RegionPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.region_count += 1;
        self.region_taking = Some(Instant::now());
        let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let out = region::directory().join(region::picture_name(secs, self.region_count));
        let area = region::on_display(rect, panel.screen, panel.main_height);
        let (stand_in, talk) = (self.scripted, panel.talk);
        let size = region::size_text(rect);
        let delay = Duration::from_millis(if stand_in { 40 } else { 160 });
        self.region_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let shot = out.clone();
            let made = cx
                .background_executor()
                .spawn(async move { region::take(area, &shot, stand_in).map(|()| shot) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.pointed(made, &size, talk, window, cx));
        }));
    }

    /// The picture is taken, or could not be: where it is is typed in the
    /// pane, and what is said about it is listened to.
    fn pointed(&mut self, made: Result<PathBuf, String>, size: &str, talk: bool, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.region_taking = None;
        // The picture of a frame that the quick-entry bar asked for goes back to the bar, as a chip, and nowhere else.
        if self.quick.capture.framing() {
            let ended = match made {
                Ok(path) => {
                    region::prune(&region::directory(), region::KEEP, region::KEEP_BYTES);
                    self.region_note = Some(format!("picture of {size} put on the bar"));
                    self.region_last = Some(path.clone());
                    crate::quick_entry::Framed::Picture(path)
                }
                Err(why) => {
                    let why = region::explain(&why, region::may_record());
                    self.region_note = Some(format!("no picture: {why}"));
                    crate::quick_entry::Framed::Failed(tr_f!("The picture could not be taken: {why}", why = why))
                }
            };
            self.quick_comes_back(ended, window, cx);
            return;
        }
        match made {
            Err(why) => {
                let why = region::explain(&why, region::may_record());
                self.region_note = Some(format!("no picture: {why}"));
                self.voice.trouble(tr_f!("The picture could not be taken: {why}", why = why), now);
                self.voice_moved(None, window, cx);
            }
            Ok(path) => {
                region::prune(&region::directory(), region::KEEP, region::KEEP_BYTES);
                let typed = region::typed(&path);
                // A picture is for an agent: the one the keyboard is in, the only one, or one that is picked.
                // With the voice, what is said comes after it, so it does not wait for a pick.
                let at = self
                    .workspace()
                    .map(|workspace| workspace.update(cx, |workspace, cx| workspace.show_agent(&typed, &path, !talk, window, cx)))
                    .unwrap_or(Shown::Nowhere);
                self.region_last = Some(path);
                match &at {
                    Shown::Nowhere => {
                        self.region_note = Some("no pane to put the picture in".to_string());
                        self.voice.trouble(tr!("There was no pane to show the picture to").to_string(), now);
                        self.voice_moved(None, window, cx);
                        return;
                    }
                    Shown::Pane => {
                        self.region_note = Some(format!("picture of {size} put in the pane"));
                        self.voice.notice(picture_on_the_line(size), now);
                    }
                    Shown::Agent(name) => {
                        self.region_note = Some(format!("picture of {size} put on the line of {name}"));
                        self.voice.notice(picture_added_to(name, size), now);
                    }
                    Shown::Asking => {
                        self.region_note = Some(format!("picture of {size}: the agent is to be picked"));
                        self.voice.notice(tr_f!("Pick the agent for the picture \u{b7} {size}", size = size), now);
                    }
                }
                self.voice_moved(None, window, cx);
                // What the user says about it comes after it.
                if talk && self.voice.ready() {
                    self.command(Command::Dictate, window, cx);
                }
            }
        }
    }

    /// For tests: the frame, as a test window.
    pub fn region_window(&self) -> Option<gpui_kit::AnyWindowHandle> {
        self.region.as_ref().map(|panel| panel.handle)
    }

    pub fn region_view(&self) -> Option<Entity<RegionView>> {
        self.region.as_ref().map(|panel| panel.view.clone())
    }

    /// What there is to say of pointing at the screen, for tests.
    pub fn region_report(&self, cx: &App) -> String {
        let mut out = String::new();
        match &self.region {
            Some(panel) => {
                let view = panel.view.read(cx);
                out.push_str(&format!(
                    "frame: up, {}\n",
                    match view.mode() {
                        RegionMode::Frame => "to be drawn on",
                        RegionMode::Access => "asks for the screen to be allowed",
                    }
                ));
                match view.frame() {
                    Some(rect) => out.push_str(&format!("drawn: {}\n", region::size_text(rect))),
                    None => out.push_str("drawn: nothing\n"),
                }
            }
            None => out.push_str("frame: away\n"),
        }
        out.push_str(&format!("asked of the system: {}\n", region::times_asked()));
        out.push_str(&format!(
            "key: {}\n",
            match (&self.region_hotkey, &self.region_problem) {
                (Some(key), _) => key.describe(),
                (None, Some(problem)) => format!("trouble: {problem}"),
                (None, None) => "off".to_string(),
            }
        ));
        match &self.region_last {
            Some(path) => {
                let bytes = std::fs::metadata(path).map_or(0, |meta| meta.len());
                out.push_str(&format!("picture: {} ({bytes} bytes)\n", path.display()));
            }
            None => out.push_str("picture: none\n"),
        }
        if let Some(note) = &self.region_note {
            out.push_str(&format!("said: {note}\n"));
        }
        out
    }

    // ---- dictation -----------------------------------------------------------

    fn press_talk_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dictation::Owner;
        if self.shortcuts_paused || !self.config.voice.enabled || self.talk_key.active() { return }
        let call = self.call_owns_the_key();
        let release = hotkey::reports_release();
        if call {
            self.call_hotkey(true, window, cx);
        } else {
            let shortcut = crate::dictation::Shortcut::new(&self.config.voice, release);
            shortcut.press(|| self.voice_key(true, window, cx));
        }
        if !release { return }
        self.talk_key.down(if call { Owner::Call } else { Owner::Dictation(self.voice.talks()) });
        #[cfg(target_os = "macos")]
        if !self.scripted && let Some(key) = self.voice_hotkey {
            self.key_watch = Some(cx.spawn_in(window, async move |this, cx| {
                let mut last = SystemTime::now();
                loop {
                    cx.background_executor().timer(Duration::from_millis(32)).await;
                    let reset = !matches!(last.elapsed(), Ok(gap) if gap <= Duration::from_secs(2));
                    last = SystemTime::now();
                    let held = !reset && hotkey::still_held(key);
                    if !matches!(this.update_in(cx, |this, window, cx| {
                        if held && !this.shortcuts_paused && this.voice_hotkey == Some(key) { return true }
                        this.release_talk_key(window, cx);
                        false
                    }), Ok(true)) { break }
                }
            }));
        }
    }

    fn release_talk_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dictation::Owner;
        #[cfg(target_os = "macos")]
        { self.key_watch = None; }
        match self.talk_key.release() {
            Some(Owner::Call) if self.call_owns_the_key() => self.call_hotkey(false, window, cx),
            Some(Owner::Dictation(id)) if self.voice.talks() == id && self.voice.listening() => {
                let typed = self.voice.released(Instant::now());
                self.voice_moved(typed, window, cx);
            }
            _ => {}
        }
    }

    /// The dictation key went down, or came up.
    pub fn voice_key(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        // While a spoken conversation is going on the key is its: what is held is the person's turn to talk, and dictation is not begun beside it.
        if self.call_owns_the_key() {
            self.call_hotkey(down, window, cx);
            return;
        }
        if down && !self.voice.has_the_microphone() && self.call_refuses_dictation(cx) {
            return;
        }
        let now = Instant::now();
        let talks = self.voice.talks();
        let typed = if down { self.voice.pressed(now) } else { self.voice.released(now) };
        // A press that opened the microphone began a talk: where the keyboard is now is where its words are for (`dictation_target.rs`).
        if self.voice.talks() != talks {
            self.dictation_begins(window, cx);
            if let Some((talk, mut input)) = self.voice.take_input() {
                self.dictation_input = Some(cx.spawn_in(window, async move |this, cx| {
                    while let Some(event) = input.next().await {
                        // Check before even a partial can reach the current Thread.
                        let active = this.update_in(cx, |this, window, cx| {
                            if !this.voice.accepts_input(talk) {
                                return false;
                            }
                            this.on_heard(event, window, cx);
                            this.voice.accepts_input(talk)
                        });
                        if !matches!(active, Ok(true)) {
                            break;
                        }
                    }
                }));
            }
        }
        self.voice_moved(typed, window, cx);
    }

    /// The microphone or the recognizer said something.
    fn on_heard(&mut self, heard: crate::speech::Heard, window: &mut Window, cx: &mut Context<Self>) {
        // The answer to the system's question is news to what shows the state of it.
        let answer = matches!(heard, crate::speech::Heard::Access(_));
        // A talk that the quick-entry bar has is not a pane's: no sound of it is held for a second try.
        if matches!(heard, crate::speech::Heard::Failed(_)) && self.quick_has_the_talk() {
            self.voice.forget_sound();
        }
        // The screen control of the Thread where the talk began hears what is said as it is said (`dictation_target.rs`).
        if let crate::speech::Heard::Words(words) = &heard {
            self.dictation_partial(words, cx);
        }
        if let crate::speech::Heard::Level(level) = &heard {
            self.dictation_level(*level, Instant::now());
        }
        let typed = self.voice.heard(heard, Instant::now());
        self.voice_moved(typed, window, cx);
        if answer {
            self.refresh_voice_access(cx);
        }
    }

    /// Asks macOS now for the microphone and speech recognition, as the first
    /// press of the dictation key would.
    fn allow_voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.voice.ask_access(Instant::now());
        self.voice_moved(None, window, cx);
        self.refresh_voice_access(cx);
    }

    /// What is shown of the system's leave is read again.
    fn refresh_voice_access(&mut self, cx: &mut Context<Self>) {
        self.in_settings_window(cx, |settings, _, cx| settings.refresh_access(cx));
    }

    /// Whatever moved dictation on: its words are typed, and it is told the
    /// time for as long as it is going on.
    fn voice_moved(&mut self, typed: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.voice.has_the_microphone() {
            self.talk_key.retire(self.voice.talks());
            self.dictation_input = None;
        }
        if let Some(words) = typed {
            self.type_dictated(&words, window, cx);
        }
        // A sound that is held is held for a place that can say Retry, and it is looked at once more now and not only at the next tick (`dictation_retry.rs`).
        self.dictation_kept_tick(cx);
        self.quick_voice_moved(cx);
        self.push_dictation_bar(cx);
        self.strip_voice_follows();
        self.refresh_status();
        if self.voice.wants_ticks() && !self.voice_ticking {
            self.voice_ticking = true;
            let clock = cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    let more = this.update_in(cx, |this, window, cx| this.voice_tick(window, cx));
                    if !matches!(more, Ok(true)) {
                        break;
                    }
                }
            });
            self.keep_voice_task(clock);
        }
        cx.notify();
    }

    /// Holds a task that dictation started, and lets go of the handles of the tasks of earlier presses of the key that have ended (`voice::unfinished`): the
    /// list kept one for every press for as long as the window lived. The listener, which does not end before the window, keeps its handle.
    fn keep_voice_task(&mut self, task: Task<()>) {
        self.voice_tasks = crate::voice::unfinished(std::mem::take(&mut self.voice_tasks), Task::is_ready);
        self.voice_tasks.push(task);
    }

    fn voice_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(words) = self.voice.tick(Instant::now()) {
            self.type_dictated(&words, window, cx);
        }
        if !self.voice.has_the_microphone() {
            self.talk_key.retire(self.voice.talks());
            self.dictation_input = None;
        }
        // The sound of a failed talk that is held lives for two minutes, and for as long as the place of its words does (`dictation_retry.rs`).
        self.dictation_kept_tick(cx);
        self.quick_voice_moved(cx);
        self.push_dictation_bar(cx);
        self.strip_voice_follows();
        let more = self.voice.wants_ticks();
        if !more {
            self.voice_ticking = false;
        }
        self.refresh_status();
        cx.notify();
        more
    }

    /// Types what was said into the pane the keyboard is in, on the machine in
    /// front, whether the window is there or not.
    fn type_dictated(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The words of a talk come once: where it began is taken now, whoever they are for.
        let began = self.dictating.take();
        // The quick-entry bar asked for the dictation and is up: what is said is typed in its field.
        if self.quick_dictated(words, window, cx) {
            Self::dictation_let_go(began, cx);
            return;
        }
        // The welcome covers the panes: what is said while it is in front is not typed into a pane that nobody can see (where it could
        // also be sent as a command); with the window away, it is typed where the cursor is, as ever.
        if self.visible && self.welcome.is_some() {
            Self::dictation_let_go(began, cx);
            return;
        }
        let Some(workspace) = self.workspace() else {
            Self::dictation_let_go(began, cx);
            return;
        };
        // The screen control of the Thread hears them first: what it takes is no message to the agent and is not typed (`dictation_target.rs`).
        if self.dictation_taken(began.as_ref(), words, cx) {
            Self::dictation_let_go(began, cx);
            return;
        }
        // A send word that ends what was said is not typed, and Return follows in its place (`voice.send_words`).
        let typing = self.voice.typing(words);
        let said = crate::chat_ui::Dictated { words: typing.text, literal: crate::dictation::tidy(words), send: typing.send };
        // They go where the talk began (`dictation_target.rs`); a talk whose beginning is not known goes where the keyboard is, as every talk once did.
        match began {
            Some(began) => self.dictate_where_it_began(began, &said, window, cx),
            None => workspace.update(cx, |workspace, cx| workspace.dictate(&said.words, said.send, window, cx)),
        }
    }

    /// The strip over the field of the Thread that has the keyboard follows the dictation that is going on: its chart, its words, the buttons that end it (b3286). Every
    /// other Thread has none.
    fn push_dictation_bar(&mut self, cx: &mut Context<Self>) {
        let bar = self.voice.bar();
        // The strip stays with the Thread where the talk began, wherever the keyboard goes while it lasts (`dictation_target.rs`).
        let (workspace, seat) = match &self.dictating {
            Some(began) => (began.workspace.upgrade(), began.seat.clone()),
            None => (self.workspace(), None),
        };
        if let Some(workspace) = workspace {
            workspace.update(cx, |workspace, cx| workspace.dictation_bar_at(bar, seat.as_ref(), cx));
        }
        // A talk that is over without words (it was cancelled, nothing was said, it failed) lets go of its place, unless its sound is held for a second try: the place stays as long as that does.
        if !self.voice.has_the_microphone() && !self.voice.holds_failed() {
            self.dictation_over(cx);
        }
    }

    /// For tests: someone said these words, or the recognizer ended.
    pub fn voice_hears(&mut self, heard: crate::speech::Heard, window: &mut Window, cx: &mut Context<Self>) {
        self.on_heard(heard, window, cx);
    }

    // ---- what the test harness needs ----------------------------------------

    /// The machines, and the tabs and panes of the one in front, for tests.
    pub fn describe(&self, cx: &App) -> String {
        let mut out = String::new();
        let machines = self.machines.read(cx);
        if machines.chips.len() > 1 {
            out.push_str(&machines.describe());
        }
        if !machines.known.is_empty() {
            out.push_str(&format!(
                "machines known: {}\n",
                machines.known.iter().map(|known| format!("{} ({})", known.name, known.host)).collect::<Vec<_>>().join(", ")
            ));
        }
        match &self.list[self.active].slot {
            Slot::Ready { workspace, .. } => out.push_str(&workspace.read(cx).describe(cx)),
            Slot::Connecting { .. } => out.push_str("    connecting\n"),
            Slot::Failed(message) => out.push_str(&format!("    failed: {message}\n")),
        }
        if !self.visible {
            out.push_str("window: hidden\n");
        }
        if self.style == SummonStyle::Dropdown {
            out.push_str("window: drops down\n");
        }
        if self.over_fullscreen {
            out.push_str("window: over full-screen apps\n");
        }
        // Where the icons are, once the row `Show app icon` and the line above are put together; nothing while both are there.
        #[cfg(target_os = "macos")]
        if let Some(line) = app_icon::describe(self.presence()) {
            out.push_str(line);
        }
        if let Some(says) = self.voice.describe() {
            out.push_str(&format!("voice: {says}\n"));
        }
        if let Some(line) = self.secure.describe() {
            out.push_str(&line);
        }
        out.push_str(&self.describe_shortcuts());
        if let Some(welcome) = &self.welcome {
            out.push_str(&welcome.read(cx).describe());
        }
        for settings in self.settings_window.iter().map(|open| &open.view).chain(&self.customize) {
            out.push_str(&settings.read(cx).describe(cx));
            let local = self.local();
            let local = local.read(cx);
            out.push_str(&format!("  in use: text {}, {:?}\n", local.font_size(), local.theme.appearance));
        }
        if let Some(import) = &self.import {
            out.push_str(&import.read(cx).describe());
        }
        if let Some(help) = &self.help {
            out.push_str(&help.view.read(cx).describe());
        }
        out.push_str(&self.describe_theme_editor(cx));
        out.push_str(&self.describe_scene_card(cx));
        out.push_str(&self.describe_remark(cx));
        out.push_str(&self.describe_call());
        out
    }

    /// What the config asks of the shortcuts (a test cannot see what the system
    /// was told).
    fn describe_shortcuts(&self) -> String {
        let word = |wanted: bool, key: &str| {
            if !wanted || key.trim().is_empty() {
                "off".to_string()
            } else {
                match hotkey::parse(key) {
                    Ok(key) => key.describe(),
                    Err(error) => format!("not valid ({error})"),
                }
            }
        };
        let mut out = format!(
            "shortcuts: window {}, dictation {}, agents {}{}\n",
            word(self.config.hotkey.enabled, &self.config.hotkey.key),
            word(self.config.voice.enabled, &self.config.voice.key),
            word(self.config.rail.show != Show::Never, &self.config.rail.key),
            if self.shortcuts_paused { " (let go of while a key is recorded)" } else { "" },
        );
        // Said only when it is set, which it is not unless it is asked for.
        if !self.config.next_waiting.trim().is_empty() {
            out.push_str(&format!("shortcut: next waiting {}\n", word(true, &self.config.next_waiting)));
        }
        out
    }

    pub fn machines(&self) -> Entity<Machines> {
        self.machines.clone()
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// ---- drawing -------------------------------------------------------------

impl Shell {
    /// What the window shows for a machine that is not (yet) there.
    fn render_status(&self, ix: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.local().read(cx).theme;
        // The bar of this page starts where the bar of a window starts (`left_room`: clear of a Mac's traffic lights, a margin from the edge on Windows, where the buttons of the window
        // stand over its right end: `caption.rs`).
        let pad_left = workspace::left_room(window.is_fullscreen(), crate::scale::factor());
        let machine = &self.list[ix];
        let failure = match &machine.slot {
            Slot::Failed(message) => Some(message.clone()),
            _ => None,
        };
        let host = machine
            .spec
            .as_ref()
            .map(|spec| spec.host.clone())
            .unwrap_or_default();
        let title = if failure.is_some() {
            tr_f!("Couldn’t reach {}", machine.name)
        } else {
            tr_f!("Connecting to {}", machine.name)
        };
        let mono = SharedString::from(self.config.font.family.clone());

        let bar = div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(BAR_HEIGHT))
            .pl(crate::scale::px(pad_left))
            .pr(px(14.0) + crate::scale::px(crate::caption::room(window)))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(crate::caption::drags_the_window(div().absolute().top_0().left_0().w(crate::scale::px(pad_left - 8.0)).h_full()))
            .child(machines::chips(&self.machines, theme, &crate::sidebar::this_mac_label(&self.config.this_mac_name), cx))
            .child(crate::caption::drags_the_window(div().flex_1().h_full()));

        let heading = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(if failure.is_some() {
                glyph(assets::ALERT, crate::controls::ICON_LARGE, theme.danger).into_any_element()
            } else {
                widgets::breathing(div().size(px(9.0)).flex_none().shaped(Form::Round).bg(theme.working()), ("connecting-dot", ix))
            })
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(title)),
            );

        let mut card = widgets::card_of(theme, crate::design::CARD)
            .w(px(440.0))
            .max_w_full()
            .p(px(crate::design::LG))
            .gap(px(12.0))
            .child(heading)
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(host)),
            );
        if let Some(message) = failure {
            card = card.child(
                div()
                    .max_h(px(150.0))
                    .overflow_hidden()
                    .p(px(10.0))
                    .shaped(Form::Chip)
                    .bg(theme.chip)
                    .font_family(mono)
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(crate::remote::card_words(&message))),
            );
        }
        // ssh asked and the card was put away: the page says that it waits, and has the button that brings the card back.
        let waiting = !matches!(machine.slot, Slot::Failed(_)) && self.questions.is_asking(&machine.name);
        if waiting {
            card = card.child(div().text_size(px(12.5)).text_color(theme.text_dim).child(tr!("ssh is waiting for your answer")));
        }
        let buttons = div().flex().justify_end().gap(px(8.0));
        let buttons = if matches!(machine.slot, Slot::Failed(_)) {
            buttons
                .child(
                    widgets::button("machine-close", tr!("Close"), Kind::Secondary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.close_machine(ix, window, cx),
                    )),
                )
                .child(
                    widgets::button("machine-retry", tr!("Try again"), Kind::Primary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.retry(ix, window, cx),
                    )),
                )
        } else {
            buttons
                .child(
                    widgets::button("machine-cancel", tr!("Cancel"), Kind::Secondary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.close_machine(ix, window, cx),
                    )),
                )
                .children(waiting.then(|| {
                    widgets::button("machine-answer", tr!("Answer"), Kind::Primary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.show_question_of(ix, window, cx),
                    ))
                }))
        };
        card = card.child(buttons);

        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .key_context("Shell")
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| crate::caption::zoom(window))
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| this.close_window(window, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)))
            .on_action(cx.listener(|this, _: &OpenCustomize, window, cx| this.open_customize(None, None, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSecureKeyboardEntry, window, cx| this.toggle_secure_keyboard_entry(window, cx)))
            .on_action(cx.listener(|this, _: &ReleaseNotes, _, cx| this.release_notes(cx)))
            .on_action(cx.listener(|this, _: &CopyVersionInfo, _, cx| this.copy_version_info(cx)))
            .on_action(cx.listener(|this, _: &CopyDiagnostics, window, cx| this.copy_diagnostics(window, cx)))
            .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| this.check_for_updates(cx)))
            .on_action(cx.listener(|this, _: &OpenWelcome, window, cx| this.open_welcome(window, cx)))
            .child(bar)
            .child(
                div()
                    .absolute()
                    .top(px(BAR_HEIGHT))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .pb(px(BAR_HEIGHT / 2.0))
                    .px(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(card),
            )
            .into_any_element()
    }
}

/// A sheet over the whole window (the settings, the first-run screen, the import, the Looks editor). It is the last child of the shell, which is over everything of the window while the
/// window draws its layers in order. Once the window has the person's own pages its own layer (the bar, the list of tabs, the palette, the menus) is drawn deferred, after the whole tree, and
/// stands over a sheet that is only a child: the list was drawn across the settings and took the clicks that were meant for them. There `layer_deferred` is true, and the sheet is drawn
/// after the tree as well, one step over that layer; the sheets keep the order they have in the tree.
fn over_the_window(layer_deferred: bool, sheet: impl IntoElement) -> AnyElement {
    if layer_deferred { gpui_kit::deferred(sheet).with_priority(crate::layers::Layer::Sheet.level()).into_any_element() } else { sheet.into_any_element() }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The root view: one count for each frame that draws the window (`frame_log.rs`).
        crate::frame_log::count(crate::frame_log::FRAMES);
        crate::start_log::once("first_frame");
        self.note_window(window, cx);
        #[cfg(target_os = "macos")]
        self.follow_window_offer(cx);
        let body = match &self.list[self.active].slot {
            Slot::Ready { workspace, .. } => workspace.clone().into_any_element(),
            _ => self.render_status(self.active, window, cx),
        };
        // The notice that a newer Cursio is out waits while a sheet is over the window (build33_update_notices): beside the sheet it
        // would show dimmed and cut in half. The window under is told when this changes, and every sheet notifies the shell as it opens
        // and closes.
        let covered = self.customize.is_some() || self.welcome.is_some() || self.import.is_some() || self.help.is_some() || self.theme_editor.is_some() || self.scene_card.is_some() || self.ask.is_some() || self.remark_is_writing();
        // The cards that a Thread docks over its field are laid after the tree, over everything plain, a sheet of the shell too: while one is over the window they stand in their place, under it.
        crate::chat_ui::sheet_over_cards(crate::chat_ui::SheetOf::Shell, covered);
        if let Slot::Ready { workspace, .. } = &self.list[self.active].slot
            && workspace.read(cx).update_covered() != covered
        {
            let workspace = workspace.clone();
            cx.defer(move |cx| workspace.update(cx, |workspace, cx| workspace.set_update_covered(covered, cx)));
        }
        // Where the window in front has the person's own pages its whole layer is drawn after the tree, so a sheet has to be drawn there too, over it (`over_the_window`).
        let layer_deferred = match &self.list[self.active].slot {
            Slot::Ready { workspace, .. } => workspace.read(cx).native_layered(),
            _ => false,
        };
        let theme = self.local().read(cx).theme;
        let content = div()
            .size_full()
            .relative()
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| crate::caption::zoom(window))
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| this.close_window(window, cx)))
            .on_action(cx.listener(|this, _: &ClosePane, window, cx| {
                if this.ask.is_some() {
                    this.put_the_question_away(window, cx);
                } else if this.remark_is_writing() {
                    this.close_remark(window, cx);
                } else if this.scene_card.is_some() {
                    this.close_scene_card(window, cx);
                } else if this.theme_editor.is_some() {
                    this.close_theme_editor(window, cx);
                } else if this.help.is_some() {
                    this.close_help(window, cx);
                } else if this.import.is_some() {
                    this.close_import(window, cx);
                } else if this.welcome.is_some() {
                    this.close_welcome(window, cx);
                } else if this.customize.is_some() {
                    this.close_customize(window, cx);
                } else if this.workspace().is_some_and(|workspace| workspace.read(cx).is_empty_window()) && this.closing(window, cx) {
                    // Nothing is open and nothing stands over the window: the key that closed the pane and then its tab closes the window, as the red button does
                    // (Rex Beta's `client.close` and Cursor's Cmd-W do). A window that is kept at hand is hidden by `closing` and stays.
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|this, _: &Quit, window, cx| this.quit(window, cx)))
            .on_action(cx.listener(|this, _: &QuitAndEndSessions, window, cx| {
                this.quit_and_end(EndAsked::ByCommand, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextMachine, window, cx| {
                this.step_machine(1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PreviousMachine, window, cx| {
                this.step_machine(-1, window, cx)
            }))
            // The settings and the welcome are asked for while one of them is
            // in front, and from any machine's page: the pane that would
            // answer is not where the keyboard is then.
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)))
            .on_action(cx.listener(|this, _: &OpenDiagnostics, window, cx| this.open_diagnostics(window, cx)))
            .on_action(cx.listener(|this, _: &OpenCustomize, window, cx| this.open_customize(None, None, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSecureKeyboardEntry, window, cx| this.toggle_secure_keyboard_entry(window, cx)))
            .on_action(cx.listener(|this, _: &ReleaseNotes, _, cx| this.release_notes(cx)))
            .on_action(cx.listener(|this, _: &CopyVersionInfo, _, cx| this.copy_version_info(cx)))
            .on_action(cx.listener(|this, _: &CopyDiagnostics, window, cx| this.copy_diagnostics(window, cx)))
            .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| this.check_for_updates(cx)))
            .on_action(cx.listener(|this, _: &OpenWelcome, window, cx| this.open_welcome(window, cx)))
            .on_action(cx.listener(|this, _: &OpenRemark, window, cx| this.open_remark(crate::remarks::is_trial(), window, cx)))
            .child(body)
            // The ground of the window, for the sheet that edits a look (`window_spots`): what lies on it says what it is drawn with, and what says nothing is the ground.
            .children(crate::window_spots::mark(crate::theme::custom::spots::Owner::BACKGROUND))
            // Over everything else, with the keyboard.
            // The sheet of Customize is not drawn while the card that chooses the background is open (it is the Thread behind that the card is for) and is not closed either (`scene.rs`).
            .children(self.customize.clone().filter(|_| self.scene_card.is_none()).map(|sheet| over_the_window(layer_deferred, sheet)))
            .children(self.welcome.clone().map(|sheet| over_the_window(layer_deferred, sheet)))
            .children(self.import.clone().map(|sheet| over_the_window(layer_deferred, sheet)))
            .children(self.help.as_ref().map(|open| over_the_window(layer_deferred, open.view.clone())))
            .children(self.theme_editor.as_ref().map(|open| over_the_window(layer_deferred, open.view.clone())))
            .children(self.scene_card.as_ref().map(|open| over_the_window(layer_deferred, open.view.clone())))
            // The sheet of the remark key is the last of the sheets but what ssh asks.
            .children(self.remark.as_ref().map(|open| over_the_window(layer_deferred, open.view())))
            // What ssh asks is over all of them: it is what a connection waits for.
            .children(self.ask.clone().map(|sheet| over_the_window(layer_deferred, sheet)));
        // A Windows window has no buttons of the system's in its bar: its three buttons go over all of this, at the right end of the bar, and a strip that moves the window stays
        // over a sheet that covers it (a Mac's content is what it was).
        crate::caption::wrap(content, theme, covered, window)
    }
}
