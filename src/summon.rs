//! Bringing the window from nowhere and sending it back: what the global
//! shortcut and the menu bar icon ask for, and where the drop-down window
//! goes.

use crate::screen::attended_ui as share;
use futures::channel::mpsc::UnboundedSender;
use std::sync::Mutex;

/// What the shortcut, the menu bar icon and its menu can ask of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Show it, or send it away when it is already in front.
    Toggle,
    /// Show it with a new tab.
    #[cfg(any(not(windows), test))]
    NewTab,
    /// Switch between the ordinary window and the one that drops down.
    #[cfg(any(not(windows), test))]
    ToggleDropdown,
    #[cfg(any(not(windows), test))]
    Settings,
    /// End the program: the row of the icon's menu (the Mac's menu bar, the PC's notification area).
    Quit,
    /// Show it, whatever it was doing: the Dock icon was clicked.
    Show,
    /// Come over full-screen apps, or stop.
    #[cfg(any(not(windows), test))]
    ToggleFullscreen,
    /// The dictation key went down, or came up.
    VoiceDown,
    VoiceUp,
    /// Start dictating, or finish, from the menu.
    Dictate,
    /// The rail of agents at the edge of the screen: on, or off.
    ToggleRail,
    /// The card of the agent that wants the user most, with the keyboard: the
    /// number keys answer it. Again, it goes.
    Inbox,
    /// Draw a frame round something on the screen, for the agent in the pane
    /// to be shown it.
    PointAtScreen,
    /// Go to the pane of the agent that has waited for the user longest; again,
    /// to the next one.
    NextWaiting,
    /// The quick-entry bar over every window: a field that takes the keyboard and nothing else. Again, it goes.
    QuickEntry,
    /// The system turned light or dark (`system_look.rs`): the windows that follow it, in `auto` with a pair of looks of their own, change.
    #[cfg(any(not(windows), test))]
    SystemLook,
    /// The card of the rail's tile with this number (counting from 1, in the order the tiles are drawn), with the keyboard: the key of that tile
    /// (Ctrl-Opt-1 to 9). Again, it goes.
    #[cfg(any(not(windows), test))]
    Tile(u8),
    /// A picture of the window in front, of any app, onto the line of the Thread that has the focus (`window_capture`, the key of `[capture]`).
    #[cfg(any(not(windows), test))]
    CaptureWindow,
    /// `Cancel recording` in the strip over a Thread's field: the talk is given up, and nothing is typed (b3286).
    DictateCancel,
    /// `Send voice input` in the strip over a Thread's field: the talk ends, and its words are typed with Return after them (b3286).
    DictateSend,
    /// The quick terminal over every app: ONE terminal in a panel that takes the keyboard and nothing else (`quick_terminal.rs`). Again, it goes, and its shell lives on.
    #[cfg(any(not(windows), test))]
    ToggleQuickTerminal,
    /// The line of the menu bar's list that says how this Mac's server stands: the window comes forward at the Diagnostics page, where the connections are listed with their details.
    #[cfg(any(not(windows), test))]
    ServerStatus,
    /// `Retry` in the strip over a Thread's field after a dictation failed and its sound was kept: the sound is heard again, on this computer only (`dictation::keep`).
    DictateRetry,
    ShareAndTalk,
}

impl Command {
    /// The number a menu item carries.
    #[cfg(any(not(windows), test))]
    pub fn tag(self) -> isize {
        match self {
            Command::Toggle => 1,
            Command::NewTab => 2,
            Command::ToggleDropdown => 3,
            Command::Settings => 4,
            Command::Quit => 5,
            Command::Show => 6,
            Command::ToggleFullscreen => 7,
            Command::VoiceDown => 8,
            Command::VoiceUp => 9,
            Command::Dictate => 10,
            Command::ToggleRail => 11,
            Command::Inbox => 12,
            Command::PointAtScreen => 13,
            Command::NextWaiting => 14,
            Command::QuickEntry => 15,
            Command::SystemLook => 16,
            // The tiles come after the numbers of the menu's own items, which stop well short of a hundred.
            Command::Tile(number) => TILE_TAGS + isize::from(number),
            Command::CaptureWindow => 17,
            Command::DictateCancel => 18,
            Command::DictateSend => 19,
            Command::ToggleQuickTerminal => 20,
            Command::ServerStatus => 21,
            Command::DictateRetry => 22,
            Command::ShareAndTalk => 23,
        }
    }

    #[cfg(any(not(windows), test))]
    pub fn from_tag(tag: isize) -> Option<Command> {
        Some(match tag {
            1 => Command::Toggle,
            2 => Command::NewTab,
            3 => Command::ToggleDropdown,
            4 => Command::Settings,
            5 => Command::Quit,
            6 => Command::Show,
            7 => Command::ToggleFullscreen,
            8 => Command::VoiceDown,
            9 => Command::VoiceUp,
            10 => Command::Dictate,
            11 => Command::ToggleRail,
            12 => Command::Inbox,
            13 => Command::PointAtScreen,
            14 => Command::NextWaiting,
            15 => Command::QuickEntry,
            16 => Command::SystemLook,
            17 => Command::CaptureWindow,
            18 => Command::DictateCancel,
            19 => Command::DictateSend,
            20 => Command::ToggleQuickTerminal,
            21 => Command::ServerStatus,
            22 => Command::DictateRetry,
            23 => Command::ShareAndTalk,
            tag if (TILE_TAGS + 1..=TILE_TAGS + 9).contains(&tag) => Command::Tile((tag - TILE_TAGS) as u8),
            _ => return None,
        })
    }
}

/// The number before the first tile's: the tag of a tile's command is this and the tile's number.
#[cfg(any(not(windows), test))]
const TILE_TAGS: isize = 100;

static CHANNEL: Mutex<Option<UnboundedSender<Command>>> = Mutex::new(None);

/// Where the commands that come from the system's event loop (a shortcut
/// pressed, a menu item chosen) are sent: to a task that runs them in the app.
pub fn install(sender: UnboundedSender<Command>) {
    *CHANNEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(sender);
}

pub fn send(command: Command) {
    if let Some(sender) = &*CHANNEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
        let _ = sender.unbounded_send(command);
    }
}

/// The shortcut for the window went down, or came up.
pub fn shortcut(down: bool) {
    if down {
        send(Command::Toggle);
    }
}

/// The shortcut for dictation went down, or came up.
pub fn dictation_key(down: bool) {
    send(if down { Command::VoiceDown } else { Command::VoiceUp });
}

pub fn share_and_talk_key(down: bool) {
    if down { send(Command::ShareAndTalk); }
}

/// Select only. The Thread's existing preview checks the recipient again
/// and asks for Share, Share & Talk or Cancel before starting anything.
pub(crate) fn offer_share(workspace: &crate::workspace::Workspace, cx: &gpui_kit::App) -> bool {
    if !share::connected() || !crate::voice::call::is_supported()
        || !share::with(|ui| matches!(ui.step(), share::Step::Idle | share::Step::Ended(_)))
    {
        return false;
    }
    let Some(owner) = workspace.focused_thread_name() else { return false };
    let Some(chat) = workspace.front_panes().into_iter()
        .filter(|(machine, pane)| machine.is_none() && workspace.voice_pane_in_front(*pane))
        .filter_map(|(_, pane)| workspace.voice_chat_to_stop(pane))
        .find(|chat| crate::screen::attended::thread_name(chat.entity_id().as_u64()) == owner)
    else { return false };
    let Some(vendor) = chat.read(cx).attended_agent(cx).and_then(crate::vendors::by_key) else { return false };
    let Some((source, listed)) = foreground() else { return false };
    let scope = share::Scope::Window { id: source.id, app: source.app, title: source.title };
    let agent = vendor.spec().display_name.to_string();
    if !share::with(|ui| preview(ui, &owner, agent, &scope)) { return false }
    share::chosen(&owner, &scope, Some(listed));
    true
}

fn preview(ui: &mut share::Ui, owner: &str, agent: String, scope: &share::Scope) -> bool {
    // Recheck under the same lock as the choice. A repeat cannot replace
    // another preview, stop a live lease or change the selected recipient.
    if scope.is_display() || !matches!(ui.step(), share::Step::Idle | share::Step::Ended(_)) { return false }
    let recipient = share::Recipient { agent, computer: None };
    ui.choose(owner, recipient, scope.clone(), share::Asked::Person).is_ok()
}

#[cfg(not(all(windows, not(test))))]
fn foreground() -> Option<(crate::screen::Window, crate::screen::Program)> {
    let eyes = crate::window_capture::eyes_of_the_run();
    let front = eyes.front()?;
    if front.is_cursio() || !eyes.may_record() { return None }
    let window = crate::window_capture::choices(&*eyes, usize::MAX).into_iter().find(|window| front.owns(window))?;
    let started = eyes.began(window.pid);
    #[cfg(target_os = "macos")]
    if started.is_none() { return None }
    let program = crate::screen::Program { pid: window.pid, started };
    Some((window, program))
}

#[cfg(all(windows, not(test)))]
fn foreground() -> Option<(crate::screen::Window, crate::screen::Program)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowDisplayAffinity, GetWindowTextW, GetWindowThreadProcessId};

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(hwnd: HWND, attribute: u32, value: *mut RECT, size: u32) -> i32;
    }
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    // SAFETY: read the current foreground handle and its caption into a bounded buffer.
    // The chooser supplies a ticket bound to process creation time, never a raw HWND.
    let hwnd = unsafe { GetForegroundWindow() };
    let mut pid = 0;
    if hwnd.is_invalid() || unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) } == 0 || pid == std::process::id() {
        return None;
    }
    // Match the exact frame used for the ticket. A protected or omitted window
    // must not silently select a sibling with the same caption.
    let mut frame = RECT::default();
    let mut affinity = 0;
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 || unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) }.is_err() || affinity != 0
        || unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut frame, size_of::<RECT>() as u32) } != 0
    { return None }
    let scale = f64::from(dpi) / 96.0;
    let mut title = [0u16; 512];
    let length = unsafe { GetWindowTextW(hwnd, &mut title) };
    if length <= 0 { return None }
    let title = String::from_utf16(&title[..length as usize]).ok()?;
    let offered = crate::screen::attended_win::offered(256);
    let mut matches = offered.windows.into_iter().filter(|w| {
        w.pid == pid as i32 && w.title == title.trim()
            && w.x == f64::from(frame.left) / scale && w.y == f64::from(frame.top) / scale
            && w.width == (f64::from(frame.right) - f64::from(frame.left)) / scale
            && w.height == (f64::from(frame.bottom) - f64::from(frame.top)) / scale
    });
    let window = matches.next()?;
    if matches.next().is_some() || unsafe { GetForegroundWindow() } != hwnd { return None }
    let program = crate::screen::Program { pid: window.pid, started: None };
    Some((window, program))
}

/// The shortcut for the inbox went down, or came up.
pub fn inbox_key(down: bool) {
    if down {
        send(Command::Inbox);
    }
}

/// The shortcut for pointing at the screen went down, or came up.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn region_key(down: bool) {
    if down {
        send(Command::PointAtScreen);
    }
}

/// The shortcut for the capture of the window in front went down, or came up.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn capture_window_key(down: bool) {
    if down {
        send(Command::CaptureWindow);
    }
}

/// The shortcut for going to the agent that has waited longest went down, or came up.
pub fn next_waiting_key(down: bool) {
    if down {
        send(Command::NextWaiting);
    }
}

/// The shortcut for the quick-entry bar went down, or came up. A PC has it too (`shell/place.rs`).
pub fn quick_entry_key(down: bool) {
    if down {
        send(Command::QuickEntry);
    }
}

/// The shortcut for the quick terminal went down, or came up.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn quick_terminal_key(down: bool) {
    if down {
        send(Command::ToggleQuickTerminal);
    }
}

/// The key of the rail's `N`th tile went down, or came up. A callback is told nothing of which key it is, so each of the nine is this with its own number.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn tile_key<const N: u8>(down: bool) {
    if down {
        send(Command::Tile(N));
    }
}

/// What the system calls for each of the nine tile keys (`hotkey::Slot::tile`), from the first.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub const TILE_KEYS: [fn(bool); 9] =
    [tile_key::<1>, tile_key::<2>, tile_key::<3>, tile_key::<4>, tile_key::<5>, tile_key::<6>, tile_key::<7>, tile_key::<8>, tile_key::<9>];

/// A rectangle on a screen, in the system's own coordinates for windows: the
/// origin is the bottom left corner of the main screen, and y grows upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Frame {
    #[cfg(any(not(windows), test))]
    pub fn top(&self) -> f64 {
        self.y + self.h
    }
}

/// How far the drop-down window keeps from the edges of the area it drops
/// into.
#[cfg(any(not(windows), test))]
const MARGIN: f64 = 10.0;

/// Where the drop-down window rests, and where it waits out of sight: above
/// the area it drops into, from where it slides.
#[cfg(any(not(windows), test))]
pub struct Dropdown {
    pub shown: Frame,
    pub hidden: Frame,
}

/// The window that drops down from the top of `area` (the part of a screen
/// that is not under the menu bar or the Dock) and takes `fraction` of its
/// height. `ceiling` is where the screen ends at the top: out of sight, the
/// window is above it.
#[cfg(any(not(windows), test))]
pub fn dropdown(area: Frame, fraction: f32, ceiling: f64) -> Dropdown {
    let width = (area.w - 2.0 * MARGIN).max(320.0).min(area.w);
    let tallest = (area.h - 2.0 * MARGIN).max(200.0).min(area.h);
    let height = (area.h * f64::from(fraction)).clamp(240.0_f64.min(tallest), tallest);
    let shown = Frame {
        x: area.x + (area.w - width) / 2.0,
        y: area.top() - MARGIN - height,
        w: width,
        h: height,
    };
    // Entirely above the screen: what the menu bar leaves see-through shows
    // nothing of it.
    let hidden = Frame {
        y: ceiling.max(area.top()),
        ..shown
    };
    Dropdown { shown, hidden }
}

/// Where the window goes when it is summoned and the user is on another
/// screen than the one it is on: onto that screen, in the middle of the part
/// that is free, as big as it was unless the screen is smaller. `None` when
/// the window is already on the screen (its middle is inside `area`).
#[cfg(any(not(windows), test))]
pub fn bring_to(area: Frame, window: Frame) -> Option<Frame> {
    let middle = (window.x + window.w / 2.0, window.y + window.h / 2.0);
    let inside = middle.0 >= area.x
        && middle.0 < area.x + area.w
        && middle.1 >= area.y
        && middle.1 < area.top();
    if inside {
        return None;
    }
    let w = window.w.min((area.w - 2.0 * MARGIN).max(1.0));
    let h = window.h.min((area.h - 2.0 * MARGIN).max(1.0));
    Some(Frame {
        x: area.x + (area.w - w) / 2.0,
        y: area.y + (area.h - h) / 2.0,
        w,
        h,
    })
}

/// The frames of a slide from `from` to `to`, the last one being `to`, easing
/// out so that the window arrives gently.
#[cfg(any(not(windows), test))]
pub fn slide(from: Frame, to: Frame, steps: usize) -> Vec<Frame> {
    let steps = steps.max(1);
    (1..=steps)
        .map(|step| {
            let t = step as f64 / steps as f64;
            let eased = 1.0 - (1.0 - t).powi(3);
            let mix = |a: f64, b: f64| a + (b - a) * eased;
            Frame {
                x: mix(from.x, to.x),
                y: mix(from.y, to.y),
                w: mix(from.w, to.w),
                h: mix(from.h, to.h),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Frame {
        // A 1440x900 screen with a 24-point menu bar and a Dock below.
        Frame { x: 0.0, y: 70.0, w: 1440.0, h: 806.0 }
    }

    /// Where that screen ends at the top.
    const CEILING: f64 = 900.0;

    #[test]
    fn the_window_hangs_from_the_top_of_the_area() {
        let drop = dropdown(area(), 0.5, CEILING);
        assert_eq!(drop.shown.w, 1420.0);
        assert_eq!(drop.shown.x, 10.0);
        assert!((drop.shown.h - 403.0).abs() < 1e-9);
        assert!((drop.shown.top() - (area().top() - 10.0)).abs() < 1e-9);
    }

    #[test]
    fn it_waits_above_the_screen_with_the_same_size() {
        let drop = dropdown(area(), 0.5, CEILING);
        assert_eq!(drop.hidden.y, CEILING);
        // Never lower than the top of the area, whatever the screen says.
        assert_eq!(dropdown(area(), 0.5, 0.0).hidden.y, area().top());
        assert_eq!((drop.hidden.x, drop.hidden.w, drop.hidden.h), (drop.shown.x, drop.shown.w, drop.shown.h));
    }

    #[test]
    fn the_height_is_kept_between_usable_and_the_whole_area() {
        let tiny = dropdown(area(), 0.01, CEILING);
        assert_eq!(tiny.shown.h, 240.0);
        let all = dropdown(area(), 1.0, CEILING);
        assert!((all.shown.h - (area().h - 20.0)).abs() < 1e-9);
        // A small screen cannot take more than it has.
        let small = dropdown(Frame { x: 0.0, y: 0.0, w: 400.0, h: 180.0 }, 0.5, 200.0);
        assert!(small.shown.h <= 180.0 && small.shown.w <= 400.0);
    }

    #[test]
    fn a_screen_to_the_left_of_the_main_one_keeps_its_place() {
        let left = Frame { x: -1920.0, y: 0.0, w: 1920.0, h: 1055.0 };
        let drop = dropdown(left, 0.5, 1080.0);
        assert!(drop.shown.x >= -1920.0 && drop.shown.x + drop.shown.w <= 0.0);
    }

    #[test]
    fn a_slide_ends_where_it_was_going_and_never_turns_back() {
        let drop = dropdown(area(), 0.5, CEILING);
        let frames = slide(drop.hidden, drop.shown, 12);
        assert_eq!(frames.len(), 12);
        assert_eq!(*frames.last().unwrap(), drop.shown);
        assert!(frames.windows(2).all(|pair| pair[1].y <= pair[0].y));
        // It starts fast and slows down.
        let first = drop.hidden.y - frames[0].y;
        let last = frames[10].y - frames[11].y;
        assert!(first > last * 4.0);
    }

    #[test]
    fn a_window_on_the_screen_of_the_user_stays() {
        let window = Frame { x: 200.0, y: 150.0, w: 1000.0, h: 600.0 };
        assert_eq!(bring_to(area(), window), None);
        // Half off the edge still counts while its middle is on the screen.
        let edge = Frame { x: 1000.0, y: 150.0, w: 800.0, h: 600.0 };
        assert_eq!(bring_to(area(), edge), None);
    }

    #[test]
    fn a_window_on_another_screen_comes_to_the_middle_of_this_one() {
        // The other screen is to the right of the main one, and taller.
        let there = Frame { x: 1500.0, y: 100.0, w: 1000.0, h: 600.0 };
        let here = bring_to(area(), there).unwrap();
        assert_eq!((here.w, here.h), (1000.0, 600.0));
        assert_eq!(here.x, area().x + (area().w - 1000.0) / 2.0);
        assert_eq!(here.y, area().y + (area().h - 600.0) / 2.0);
        // Another screen above or to the left (negative coordinates) too.
        let above = Frame { x: 100.0, y: 1000.0, w: 800.0, h: 500.0 };
        assert!(bring_to(area(), above).is_some());
        let left = Frame { x: -1900.0, y: 100.0, w: 800.0, h: 500.0 };
        assert!(bring_to(area(), left).is_some());
        // And back to a screen that is on the left.
        let left_area = Frame { x: -1920.0, y: 0.0, w: 1920.0, h: 1055.0 };
        let back = bring_to(left_area, here).unwrap();
        assert!(back.x >= left_area.x && back.x + back.w <= 0.0);
    }

    #[test]
    fn a_window_too_big_for_the_screen_is_made_to_fit() {
        let small = Frame { x: 0.0, y: 0.0, w: 800.0, h: 500.0 };
        let big = Frame { x: 5000.0, y: 0.0, w: 1180.0, h: 760.0 };
        let fitted = bring_to(small, big).unwrap();
        assert_eq!((fitted.w, fitted.h), (780.0, 480.0));
        assert_eq!((fitted.x, fitted.y), (10.0, 10.0));
    }

    #[test]
    fn share_shortcut_only_previews_the_original_window_once() {
        let mut ui = share::Ui::new();
        let original = share::Scope::Window { id: 21, app: "Editor".into(), title: "Draft".into() };
        let other = share::Scope::Window { id: 22, app: "Editor".into(), title: "Next".into() };
        assert!(preview(&mut ui, "one", "Codex".into(), &original));
        let stamp = ui.control_stamp();
        assert!(!preview(&mut ui, "one", "Codex".into(), &other));
        assert!(!preview(&mut ui, "two", "Codex".into(), &other));
        assert_eq!(stamp, ui.control_stamp());
        assert!(matches!(ui.step(), share::Step::Preview(p) if p.scope == original && p.reach == share::Reach::Look));
        assert!(ui.live().is_none());
        let _ = ui.intend(share::Intent::Cancel);
        assert!(ui.live().is_none());
        assert!(preview(&mut ui, "two", "Codex".into(), &other));
    }

    #[test]
    fn menu_items_carry_the_command_as_a_number() {
        for command in [
            Command::Toggle,
            Command::NewTab,
            Command::ToggleDropdown,
            Command::Settings,
            Command::Quit,
            Command::Show,
            Command::ToggleFullscreen,
            Command::VoiceDown,
            Command::VoiceUp,
            Command::Dictate,
            Command::ToggleRail,
            Command::Inbox,
            Command::PointAtScreen,
            Command::NextWaiting,
            Command::QuickEntry,
            Command::SystemLook,
            Command::Tile(1),
            Command::Tile(9),
            Command::CaptureWindow,
            Command::DictateCancel,
            Command::DictateSend,
            Command::ToggleQuickTerminal,
            Command::ServerStatus,
            Command::DictateRetry,
            Command::ShareAndTalk,
        ] {
            assert_eq!(Command::from_tag(command.tag()), Some(command));
        }
        assert_eq!(Command::from_tag(0), None);
        // 16 was the first number that no command had; the system's look (`build104` t1) took it, and 17 is the first now. Mended to the NEW fact (b2604): the key that takes a picture of the
        // window in front took 17, and 18 is the first now. Mended again (b3286): the two buttons of the strip over a Thread's field that end a dictation took 18 and 19, and 20 is the first now.
        assert_eq!(Command::CaptureWindow.tag(), 17);
        assert_eq!((Command::DictateCancel.tag(), Command::DictateSend.tag()), (18, 19));
        // Mended to the NEW fact (the quick terminal): its key took 20, and 21 was the first number that no command had. Mended again (the line of the menu bar's list that tells how this
        // Mac's server stands): it took 21, and 22 is the first now. Mended again (the strip of a failed dictation whose sound is held): `Retry` took 22, and 23 is the first now.
        assert_eq!((Command::ToggleQuickTerminal.tag(), Command::ServerStatus.tag()), (20, 21));
        assert_eq!(Command::DictateRetry.tag(), 22);
        // The global Share & Talk entry uses 23.
        assert_eq!(Command::ShareAndTalk.tag(), 23);
        assert_eq!(Command::from_tag(24), None);
        // The tiles' keys have their own numbers, 101 to 109, and no tenth.
        assert_eq!((Command::Tile(1).tag(), Command::Tile(9).tag()), (101, 109));
        assert_eq!((Command::from_tag(100), Command::from_tag(110)), (None, None));
    }
}
