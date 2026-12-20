//! What the adapter asks of Windows, and nothing else.
//!
//! The adapter never calls the system itself. Every fact about a window, a program, a monitor or an element of UI Automation comes through [`Backend`], and the
//! only things it can make happen are one pattern call on one element of one window and the frame that shows the person which element is meant. The trait has no
//! method that moves the pointer, sends a key, brings a window to the front or reads the element under the pointer, so nothing in this module can do any of that,
//! and a backend that is wired later has nothing of the kind to implement.
//!
//! Every method has a body that refuses: a backend that forgets one gives the adapter no fact, and no fact never opens a door. The comment of each method names the
//! call of Windows that answers it, so that wiring a real backend is a translation and not a design.

/// A window handle (`HWND`) as a number. It is pointer-sized, and 0 is no window.
pub(super) type Hwnd = u64;

/// A rectangle of physical pixels on the virtual screen. Its origin is the corner of the main monitor, so `x` and `y` are negative for a monitor to the left of it or
/// above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub(super) const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    /// The right edge, as a wider number: a rectangle near the end of the range must not overflow here.
    pub(super) fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.w)
    }

    pub(super) fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.h)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub(super) fn area(&self) -> i64 {
        if self.is_empty() { 0 } else { i64::from(self.w) * i64::from(self.h) }
    }

    /// The part that both share, or none when they do not meet or either is empty.
    pub(super) fn intersect(&self, other: &Rect) -> Option<Rect> {
        if self.is_empty() || other.is_empty() {
            return None;
        }
        let (left, top) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (self.right().min(other.right()), self.bottom().min(other.bottom()));
        if right <= i64::from(left) || bottom <= i64::from(top) {
            return None;
        }
        // What two rectangles share is no wider than the narrower of them, so it fits.
        Some(Rect { x: left, y: top, w: i32::try_from(right - i64::from(left)).ok()?, h: i32::try_from(bottom - i64::from(top)).ok()? })
    }

    /// The point in the middle of it, rounded down.
    pub(super) fn center(&self) -> (i32, i32) {
        let fit = |value: i64| i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX });
        (fit(i64::from(self.x) + i64::from(self.w) / 2), fit(i64::from(self.y) + i64::from(self.h) / 2))
    }

    pub(super) fn holds(&self, x: i32, y: i32) -> bool {
        !self.is_empty()
            && i64::from(x) >= i64::from(self.x)
            && i64::from(x) < self.right()
            && i64::from(y) >= i64::from(self.y)
            && i64::from(y) < self.bottom()
    }
}

/// One monitor of the virtual screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Monitor {
    /// What names this monitor for as long as it is connected, and no other monitor in that time: a lease for a display is for this id, so an id that is a place in a list would go on
    /// to the next monitor when this one is unplugged.
    pub id: u32,
    pub rect: Rect,
    /// Dots per inch (`GetDpiForMonitor`, the effective one): 96 is a scale of 100 percent, 144 is 150.
    pub dpi: u32,
}

/// What Windows says of a top-level window.
#[derive(Clone, Debug, Default)]
pub(super) struct WindowFacts {
    pub hwnd: Hwnd,
    /// `GetWindowThreadProcessId`: the program that owns the window, and the thread that made it.
    pub pid: u32,
    pub thread: u32,
    /// `GetClassNameW`.
    pub class: String,
    /// `GetWindowTextW`. Only the person and the host are shown it; it is never a ground for trust.
    pub title: String,
    /// `GetAncestor(GA_ROOT)`: the window itself for a top-level window.
    pub root: Hwnd,
    /// `IsWindowVisible`, `IsIconic`, and `DwmGetWindowAttribute(DWMWA_CLOAKED)` (a window on another virtual desktop, or one a shell has hidden, is cloaked).
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    /// `IsWindowEnabled`: false while a dialog of the same program holds it.
    pub enabled: bool,
    /// `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)`: the frame that is seen, without the invisible borders that `GetWindowRect` counts.
    pub rect: Rect,
    /// `GetDpiForWindow`.
    pub dpi: u32,
    /// `GetWindowDisplayAffinity` is not none: the window has asked not to be captured (a password manager, protected video).
    pub capture_blocked: bool,
}

/// What Windows says of a program that it let this one open.
#[derive(Clone, Debug, Default)]
pub(super) struct ProcessFacts {
    pub pid: u32,
    /// `GetProcessTimes`, the creation time in 100 ns ticks: the same number with another start is another program.
    pub started: u64,
    /// `QueryFullProcessImageNameW`, the name of the file without its folder.
    pub image: String,
    /// The program has more rights than this one: an administrator token (`TokenElevation`) or a higher integrity level (`TokenIntegrityLevel`).
    pub elevated: bool,
    /// A protected process (`GetProcessInformation` with `ProcessProtectionLevelInfo`).
    pub protected: bool,
    /// The token's user is this user's (`TokenUser`), and the session is this one (`ProcessIdToSessionId`).
    pub same_user: bool,
    pub same_session: bool,
}

/// What is to be known of a program, by its number.
#[derive(Clone, Debug)]
pub(super) enum Process {
    /// No such program now (`OpenProcess` says the number is invalid, or the program has ended: `WaitForSingleObject` on the handle).
    Gone,
    /// It is there and Windows will not tell (`ERROR_ACCESS_DENIED` on a query with the least right).
    Denied,
    Alive(ProcessFacts),
}

/// What an element can be asked to do: which patterns of UI Automation it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Patterns {
    pub invoke: bool,
    pub toggle: bool,
    pub expand: bool,
    pub select: bool,
    /// The value pattern, and whether it is read only.
    pub value: bool,
    pub read_only: bool,
}

/// One element of the tree of UI Automation, as it was read.
#[derive(Clone, Debug, Default)]
pub(super) struct Element {
    /// `UIA_RuntimeIdPropertyId`: what names the element for as long as it lives.
    pub runtime_id: Vec<i32>,
    /// The name of the control type (`UIA_ControlTypePropertyId`): Button, Edit, ...
    pub role: String,
    pub name: String,
    /// `UIA_AutomationIdPropertyId`.
    pub automation_id: String,
    /// `UIA_BoundingRectanglePropertyId`, in physical pixels of the virtual screen.
    pub rect: Option<Rect>,
    pub enabled: bool,
    pub offscreen: bool,
    /// `UIA_IsPasswordPropertyId`. The backend never reads the value of such an element.
    pub password: bool,
    pub focusable: bool,
    /// `UIA_ProcessIdPropertyId`: a window can host content of another program, and that is not the window's own.
    pub pid: u32,
    /// The root window of the element's own native window (`UIA_NativeWindowHandlePropertyId`, then `GetAncestor(GA_ROOT)`): 0 for an element that has none.
    pub window: Hwnd,
    pub patterns: Patterns,
    pub value: Option<String>,
    /// Children that the walk left out because of its own bounds.
    pub cut: usize,
    pub children: Vec<Element>,
}

/// The tree of one window.
#[derive(Clone, Debug, Default)]
pub(super) struct Snapshot {
    pub roots: Vec<Element>,
}

/// Why a tree was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TreeError {
    Gone,
    Denied,
    Failed(String),
}

/// The one thing that is done to an element: a call of a pattern, or setting the focus inside the window. Nothing here is a key or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Do {
    Invoke,
    Toggle,
    Expand,
    Collapse,
    Select,
    Focus,
    SetValue(String),
}

/// Why a call on an element did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DoError {
    /// The window is gone.
    Gone,
    /// The element is no longer where it was, or is no longer what it was.
    Changed,
    Denied,
    Failed(String),
}

pub(super) trait Backend {
    /// Whether a real system stands behind this. Only the stand-in that refuses everything says no.
    fn wired(&self) -> bool;

    /// Milliseconds on a steady clock (`GetTickCount64`).
    fn now(&self) -> u64 {
        0
    }

    /// Whether the desktop that takes the person's input is the ordinary one, and not the lock screen or the secure desktop of an elevation prompt
    /// (`OpenInputDesktop`, and its name from `GetUserObjectInformationW`).
    fn input_desktop_is_default(&self) -> bool {
        false
    }

    /// The program number of Cursio itself.
    fn own_pid(&self) -> u32 {
        0
    }

    /// Whether this program counts in physical pixels on every monitor (`GetThreadDpiAwarenessContext` is per-monitor aware): the rectangles of UI Automation are
    /// only true then.
    fn dpi_aware(&self) -> bool {
        false
    }

    /// The monitors that make up the virtual screen (`EnumDisplayMonitors`, `GetMonitorInfoW`, `GetDpiForMonitor`), each named as `Monitor::id` says.
    fn monitors(&self) -> Vec<Monitor> {
        Vec::new()
    }

    /// What is known of a window, or none when the number is no window now (`IsWindow`).
    fn window(&self, _hwnd: Hwnd) -> Option<WindowFacts> {
        None
    }

    /// What is known of a program.
    fn process(&self, _pid: u32) -> Process {
        Process::Denied
    }

    /// The top-level window that has the keyboard (`GetForegroundWindow`, then `GetAncestor(GA_ROOT)`).
    fn foreground(&self) -> Option<Hwnd> {
        None
    }

    /// The top-level window that is in front at a point of the screen (`WindowFromPoint`, then `GetAncestor(GA_ROOT)`).
    fn window_at(&self, _x: i32, _y: i32) -> Option<Hwnd> {
        None
    }

    /// Every top-level window, front to back (`EnumWindows`, which is in that order). Only what is asked of each is told: nothing is read from inside them.
    fn top_levels(&self) -> Vec<Hwnd> {
        Vec::new()
    }

    /// The elements of ONE window, read from its own handle (`IUIAutomation::ElementFromHandle`, then a walk that stops at the two bounds). Never the element under
    /// the pointer, never the one that has the focus: those belong to whichever window the person is in.
    fn tree(&mut self, _hwnd: Hwnd, _most_depth: usize, _most_elements: usize) -> Result<Snapshot, TreeError> {
        Err(TreeError::Denied)
    }

    /// Does one thing to one element of one window: the element is found again by its runtime id inside that window's own tree, and the call is its pattern
    /// (`IUIAutomationInvokePattern::Invoke`, `TogglePattern::Toggle`, `ExpandCollapsePattern`, `SelectionItemPattern::Select`, `ValuePattern::SetValue`,
    /// `IUIAutomationElement::SetFocus`). It never sends input to the system.
    fn perform(&mut self, _hwnd: Hwnd, _element: &[i32], _what: &Do) -> Result<(), DoError> {
        Err(DoError::Denied)
    }

    /// Shows, or with none takes away, the one frame that tells the person which element is meant.
    fn highlight(&mut self, _rect: Option<Rect>) {}
}
