//! Physical desktop queries and dispatch through the window's UI Automation provider.

use super::backend::{Backend, Hwnd, Monitor, Process, ProcessFacts, Rect, WindowFacts};
#[cfg(feature = "windows-automation")]
use super::backend::{Snapshot, TreeError};
use crate::os_query::program_of;
use crate::os_token::compared_program;
use std::ffi::c_void;
use std::ptr::null;

/// `GA_ROOT` of `GetAncestor`: the top-level window that holds a window, which is the window itself for one that is top-level.
const GA_ROOT: u32 = 2;

/// `DWMWA_EXTENDED_FRAME_BOUNDS` and `DWMWA_CLOAKED` of `DwmGetWindowAttribute`.
const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
const DWMWA_CLOAKED: u32 = 14;

/// `UOI_NAME` of `GetUserObjectInformationW`, and `DESKTOP_READOBJECTS`, which is all that `OpenInputDesktop` is asked for.
const UOI_NAME: i32 = 2;
const DESKTOP_READOBJECTS: u32 = 0x0001;

/// `MDT_EFFECTIVE_DPI` of `GetDpiForMonitor`: the scale that a person has set for the monitor.
const EFFECTIVE_DPI: i32 = 0;

/// `DPI_AWARENESS_PER_MONITOR_AWARE` of `GetAwarenessFromDpiAwarenessContext`: the program is told the real pixels of every monitor.
const PER_MONITOR_AWARE: i32 = 2;

/// `ERROR_INVALID_PARAMETER`: what `OpenProcess` says of a number that no program has.
const INVALID_PARAMETER: i32 = 87;

/// The most windows that are taken from the system's list, the most monitors, and the most units of text that are read of a class or a title.
const MOST_WINDOWS: usize = 4096;
const MOST_MONITORS: usize = 64;
const MOST_TEXT: usize = 512;

/// The system's own `RECT`: the edges of a rectangle.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Edges {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

fn root_of(window: isize) -> Option<Hwnd> {
    // SAFETY: user32 validates the handle and returns zero on failure.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root == 0 {
        return None;
    }
    let (mut child_pid, mut owner_pid) = (0_u32, 0_u32);
    // SAFETY: user32 validates both HWNDs. PID output slots are writable for the calls.
    unsafe {
        if GetWindowThreadProcessId(window, &mut child_pid) == 0 || GetWindowThreadProcessId(root, &mut owner_pid) == 0
            || child_pid == 0 || child_pid != owner_pid {
            return None;
        }
    }
    Hwnd::try_from(root).ok()
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> isize;
    fn SetForegroundWindow(window: isize) -> i32;
    fn WindowFromPoint(point: Point) -> isize;
    fn EnumWindows(callback: unsafe extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
    fn EnumDisplayMonitors(context: isize, clip: *const Edges, callback: unsafe extern "system" fn(isize, isize, *mut Edges, isize) -> i32, data: isize) -> i32;
    fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    fn GetAncestor(window: isize, flags: u32) -> isize;
    fn GetClassNameW(window: isize, text: *mut u16, most: i32) -> i32;
    fn GetWindowTextW(window: isize, text: *mut u16, most: i32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
    fn IsWindowEnabled(window: isize) -> i32;
    fn GetWindowDisplayAffinity(window: isize, affinity: *mut u32) -> i32;
    fn GetDpiForWindow(window: isize) -> u32;
    fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> isize;
    fn CloseDesktop(desktop: isize) -> i32;
    fn GetUserObjectInformationW(object: isize, index: i32, information: *mut c_void, length: u32, needed: *mut u32) -> i32;
    fn GetThreadDpiAwarenessContext() -> isize;
    fn GetAwarenessFromDpiAwarenessContext(context: isize) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmGetWindowAttribute(window: isize, attribute: u32, value: *mut c_void, size: u32) -> i32;
}

#[link(name = "shcore")]
unsafe extern "system" {
    fn GetDpiForMonitor(monitor: isize, kind: i32, x: *mut u32, y: *mut u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32;
}

/// Only give away our own foreground. A third program in front means the person has moved on.
/// Windows can refuse activation. Every action still has to observe the approved HWND in front.
pub(super) fn hand_back(target: &WindowFacts, until: u64) {
    let Some(front) = System.foreground() else { return };
    let Some(previous) = System.window(front) else { return };
    let Some(now) = System.window(target.hwnd) else { return };
    if !super::backend::may_return(System.own_pid(), &previous, target, &now)
        || !System.input_desktop_is_default() || System.foreground() != Some(front) || System.now() >= until || super::HALTS.waiting() {
        return;
    }
    // SAFETY: this is the same verified top-level HWND. No thread attachment, forced activation or simulated input.
    unsafe { SetForegroundWindow(target.hwnd as isize) };
}

/// The system as the program runs on it.
pub(super) struct System;

impl Backend for System {
    fn wired(&self) -> bool {
        true
    }

    fn now(&self) -> u64 {
        super::door::program_ms()
    }

    /// The desktop that takes the person's input is the ordinary one. A locked screen and the prompt of an elevation are on desktops that this program may not open, and a desktop that
    /// cannot be opened or named is not taken to be the ordinary one.
    fn input_desktop_is_default(&self) -> bool {
        // SAFETY: a plain call that is given numbers and no memory of this program's.
        let desktop = unsafe { OpenInputDesktop(0, 0, DESKTOP_READOBJECTS) };
        if desktop == 0 {
            return false;
        }
        let mut name = [0_u16; 64];
        let mut needed = 0_u32;
        // SAFETY: the desktop was just opened and is open for the call; `name` has the bytes that the call is told it has, and `needed` is one number that it writes.
        let said = unsafe { GetUserObjectInformationW(desktop, UOI_NAME, name.as_mut_ptr().cast(), size_of_val(&name) as u32, &mut needed) };
        // SAFETY: the desktop was just opened, is nobody else's, and is closed once, here.
        unsafe { CloseDesktop(desktop) };
        let length = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
        said != 0 && String::from_utf16_lossy(&name[..length]).eq_ignore_ascii_case("Default")
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }

    /// Whether this program counts in the real pixels of every monitor.
    fn dpi_aware(&self) -> bool {
        // SAFETY: plain calls that give and take numbers only.
        unsafe { GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext()) == PER_MONITOR_AWARE }
    }

    fn monitors(&self) -> Vec<Monitor> {
        let mut found: Vec<(isize, Edges)> = Vec::new();
        // SAFETY: the callback is given the pointer to `found` that is made here, which is alive for as long as the call takes and is used by nothing else; no clip is given.
        let done = unsafe { EnumDisplayMonitors(0, null(), collect_monitor, (&raw mut found) as isize) };
        if done == 0 {
            return Vec::new();
        }
        found
            .iter()
            .map(|(monitor, edges)| {
                // A monitor is named by the system's handle of it and not by its place in the list: when one is unplugged the others keep their handles and lose their places, and a lease for
                // the display that went must not go on over another that has taken its number. A handle that is not a number of this size names no monitor.
                let id = u32::try_from(*monitor).ok().filter(|id| *id != 0)?;
                let (mut x, mut y) = (0_u32, 0_u32);
                // SAFETY: the monitor is a number that the system just gave; `x` and `y` are two numbers that the call writes.
                let said = unsafe { GetDpiForMonitor(*monitor, EFFECTIVE_DPI, &mut x, &mut y) };
                // One missing scale invalidates the entire layout.
                Some(Monitor { id, rect: rect_of(*edges), dpi: if said == 0 && x == y { x } else { 0 } })
            })
            .collect::<Option<Vec<_>>>().unwrap_or_default()
    }

    fn window(&self, hwnd: Hwnd) -> Option<WindowFacts> {
        window_facts(hwnd)
    }

    fn process(&self, pid: u32) -> Process {
        process_facts(pid)
    }

    fn hand_back(&self, target: &WindowFacts, until: u64) {
        hand_back(target, until);
    }

    fn foreground(&self) -> Option<Hwnd> {
        // SAFETY: read-only query with no pointers.
        root_of(unsafe { GetForegroundWindow() })
    }

    fn window_at(&self, x: i32, y: i32) -> Option<Hwnd> {
        // SAFETY: POINT is passed by value in physical screen pixels.
        root_of(unsafe { WindowFromPoint(Point { x, y }) })
    }

    /// Every top-level window of the system's list, which is front to back.
    fn top_levels(&self) -> Vec<Hwnd> {
        let mut found: Vec<isize> = Vec::new();
        // SAFETY: the callback is given the pointer to `found` that is made here, which is alive for as long as the call takes and is used by nothing else.
        if unsafe { EnumWindows(collect_window, (&raw mut found) as isize) } == 0 {
            return Vec::new();
        }
        found.into_iter().map(Hwnd::try_from).collect::<Result<Vec<_>, _>>().unwrap_or_default()
    }

    #[cfg(feature = "windows-automation")]
    fn owned_tree(&mut self, hwnd: Hwnd, pid: u32, thread: u32, depth: usize, count: usize) -> Result<Snapshot, TreeError> {
        if self.window(hwnd).is_none_or(|facts| facts.thread != thread) {
            return Err(TreeError::Gone);
        }
        super::automation::read(hwnd, pid, depth, count)
    }

    #[cfg(feature = "windows-automation")]
    fn checked(&mut self, hwnd: Hwnd, target: &super::backend::Found, what: &super::backend::Do, until: u64, current: impl FnOnce(&Self, &Snapshot) -> bool) -> Result<(), super::backend::DoError> {
        super::automation::dispatch(hwnd, target, what, until, |snapshot| current(self, snapshot))
    }
}

/// One window of the system's list, as the callback of `EnumWindows` keeps it.
unsafe extern "system" fn collect_window(window: isize, data: isize) -> i32 {
    // SAFETY: `data` is the pointer to the list that `top_levels` made for this call, which is alive and used by nothing else until the call returns.
    let found = unsafe { &mut *(data as *mut Vec<isize>) };
    found.push(window);
    i32::from(found.len() < MOST_WINDOWS)
}

/// One monitor, as the callback of `EnumDisplayMonitors` keeps it: its handle and its edges on the virtual screen.
unsafe extern "system" fn collect_monitor(monitor: isize, _context: isize, edges: *mut Edges, data: isize) -> i32 {
    // SAFETY: `data` is the pointer to the list that `monitors` made for this call, which is alive and used by nothing else until the call returns.
    let found = unsafe { &mut *(data as *mut Vec<(isize, Edges)>) };
    if !edges.is_null() && found.len() < MOST_MONITORS {
        // SAFETY: the system gives a rectangle that is its own, and it is read once, here.
        found.push((monitor, unsafe { *edges }));
    }
    1
}

fn rect_of(edges: Edges) -> Rect {
    Rect::new(edges.left, edges.top, edges.right.saturating_sub(edges.left), edges.bottom.saturating_sub(edges.top))
}

/// Text that a call of the system writes as UTF-16 into a buffer of this module's: `read` is given the buffer and the room that it has, and says how many units it wrote.
fn text_of(read: impl FnOnce(*mut u16, i32) -> i32) -> String {
    let mut buffer = [0_u16; MOST_TEXT];
    let written = read(buffer.as_mut_ptr(), MOST_TEXT as i32);
    String::from_utf16_lossy(&buffer[..usize::try_from(written).unwrap_or(0).min(MOST_TEXT)])
}

/// What Windows says of the window with this number, or none for a number that is no window's now.
fn window_facts(hwnd: Hwnd) -> Option<WindowFacts> {
    let window = isize::try_from(hwnd).ok().filter(|window| *window != 0)?;
    let mut pid = 0_u32;
    // SAFETY: `pid` is one number of ours that the call writes; for a number that is no window's the call says 0.
    let thread = unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if thread == 0 || pid == 0 {
        return None;
    }
    // SAFETY: a plain call that is given a number and no memory of ours.
    let root = Hwnd::try_from(unsafe { GetAncestor(window, GA_ROOT) }).unwrap_or(0);
    // SAFETY: each call writes at most the room that `text_of` tells it of, in the buffer that `text_of` made.
    let class = text_of(|text, most| unsafe { GetClassNameW(window, text, most) });
    // SAFETY: as for the class.
    let title = text_of(|text, most| unsafe { GetWindowTextW(window, text, most) });
    // SAFETY: plain calls that are given a number and no memory of ours.
    let (visible, minimized, enabled, dpi) = unsafe { (IsWindowVisible(window) != 0, IsIconic(window) != 0, IsWindowEnabled(window) != 0, GetDpiForWindow(window)) };
    Some(WindowFacts {
        hwnd,
        pid,
        thread,
        class,
        title,
        root,
        visible,
        minimized,
        cloaked: cloaked(window),
        enabled,
        rect: frame_of(window),
        dpi,
        capture_blocked: capture_blocked(window),
    })
}

/// Whether the shell has the window hidden (on another virtual desktop, or taken off the screen): a window that DWM cannot say of is not taken to be shown.
fn cloaked(window: isize) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: `cloaked` is one number of ours, as large as the call is told, and the call writes only it.
    let said = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32) };
    said != 0 || cloaked != 0
}

/// The frame that is seen, in the real pixels of the virtual screen, without the invisible borders: none (an empty rectangle) when DWM does not say.
fn frame_of(window: isize) -> Rect {
    let mut edges = Edges::default();
    // SAFETY: `edges` is a rectangle of ours, as large as the call is told, and the call writes only it.
    let said = unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut edges).cast(), size_of::<Edges>() as u32) };
    if said == 0 { rect_of(edges) } else { Rect::default() }
}

/// Whether the window has asked not to be captured (a password manager, protected video). A window whose affinity cannot be asked is taken to have asked.
fn capture_blocked(window: isize) -> bool {
    let mut affinity = 0_u32;
    // SAFETY: `affinity` is one number of ours, which the call writes.
    let said = unsafe { GetWindowDisplayAffinity(window, &mut affinity) };
    said == 0 || affinity != 0
}

/// The session that a program is in.
fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0_u32;
    // SAFETY: `session` is one number of ours, which the call writes.
    (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}

/// What Windows lets this program know of the program with this number. A number that no program has is `Gone`; a program that cannot be opened for a question, or whose token cannot be read,
/// is `Denied`, and so is one that is another program by the time its token has been read (the program is asked twice, around the token, and the two answers must be the same program).
/// The question that is not asked is whether the program is a protected process: a window that this program may look at has a token that this program may read, which a protected process of
/// another person does not give, and one of this person's own is left for a real desktop to show (it is `protected: false` here).
fn process_facts(pid: u32) -> Process {
    let first = program_of(pid);
    let compared = match compared_program(pid) {
        Ok(compared) => compared,
        Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => return Process::Gone,
        Err(_) => return Process::Denied,
    };
    let Some(program) = first.filter(|first| program_of(pid).as_ref() == Some(first)) else { return Process::Denied };
    let Some(image) = program.file.file_name().map(|name| name.to_string_lossy().into_owned()) else { return Process::Denied };
    let same_session = matches!((session_of(pid), session_of(std::process::id())), (Some(theirs), Some(own)) if theirs == own);
    Process::Alive(ProcessFacts { pid, started: program.began, image, elevated: compared.stronger, protected: false, same_user: compared.same_user, same_session })
}
