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

    /// UIA and DWM both use physical pixels. Translate before applying the window scale, including on negative monitors.
    pub(super) fn relative_points(&self, rect: Rect, scale: f64) -> [f64; 4] {
        let tenth = |pixels: f64| (pixels / scale * 10.0).round() / 10.0;
        [
            tenth(f64::from(rect.x) - f64::from(self.x)),
            tenth(f64::from(rect.y) - f64::from(self.y)),
            tenth(f64::from(rect.w)),
            tenth(f64::from(rect.h)),
        ]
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
    pub vertical: Option<Vertical>,
    pub invoke: bool,
    pub toggle: bool,
    /// Having the pattern alone is insufficient. The provider may fail the state read.
    pub expand: bool,
    pub expansion: Option<Expansion>,
    pub select: bool,
    /// The value pattern, and whether it is read only.
    pub value: bool,
    pub read_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expansion {
    Collapsed,
    PartiallyExpanded,
    Expanded,
    LeafNode,
}

impl Expansion {
    pub(super) fn confirms(self, action: &Do) -> bool {
        matches!((self, action), (Self::Expanded, Do::Expand) | (Self::Collapsed, Do::Collapse))
    }

    pub(super) fn next(self) -> Option<Do> {
        match self {
            Self::Collapsed | Self::PartiallyExpanded => Some(Do::Expand),
            Self::Expanded => Some(Do::Collapse),
            Self::LeafNode => None,
        }
    }
}

impl Patterns {
    pub(super) fn expansion(self) -> Option<Expansion> {
        self.expansion.filter(|_| self.expand)
    }
}

/// Keep the exact finite UIA reading private to the observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Vertical(u64);

impl Vertical {
    pub(super) fn read(percent: f64) -> Option<Self> {
        (0.0..=100.0).contains(&percent).then_some(Self(percent.to_bits()))
    }

    pub(super) fn allows(self, lines: i32) -> bool {
        let position = f64::from_bits(self.0);
        match lines {
            -1 => position > 0.0,
            1 => position < 100.0,
            _ => false,
        }
    }

    #[cfg(any(test, test_support))]
    pub(super) fn stepped(self, lines: i32) -> Option<Self> {
        Self::read((f64::from_bits(self.0) + f64::from(lines)).clamp(0.0, 100.0))
    }

    pub(super) fn moved(self, next: Self, lines: i32) -> bool {
        let delta = f64::from_bits(next.0) - f64::from_bits(self.0);
        self.allows(lines) && delta * f64::from(lines) > 0.0
    }
}

/// One element of the tree of UI Automation, as it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    pub focused: bool,
    /// `UIA_ProcessIdPropertyId`: a window can host content of another program, and that is not the window's own.
    pub pid: u32,
    /// The root window of the element's own native window (`UIA_NativeWindowHandlePropertyId`, then `GetAncestor(GA_ROOT)`): 0 for an element that has none.
    pub window: Hwnd,
    /// Exact native child, or zero for a virtual control. Distinct from the approved root.
    pub native: Hwnd,
    pub patterns: Patterns,
    pub value: Option<String>,
    /// Native edit precondition. Never included in the outline or action evidence.
    pub edit_before: Option<String>,
    /// Children that the walk left out because of its own bounds.
    pub cut: usize,
    pub children: Vec<Element>,
}

/// The tree of one window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub roots: Vec<Element>,
}

/// Why a tree was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TreeError {
    Timeout,
    Password,
    Gone,
    Denied,
    Failed(String),
}

/// The one thing that is done to an element: a call of a pattern, or setting the focus inside the window. A key is bound to the focused receiver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Do {
    Invoke,
    Toggle,
    Expand,
    Collapse,
    Select,
    Focus,
    Scroll(i32),
    SetValue(String),
    Key(String),
}

/// Why a call on an element did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DoError {
    Timeout,
    Password,
    /// The window is gone.
    Gone,
    /// The element is no longer where it was, or is no longer what it was.
    Changed,
    Denied,
    Failed(String),
}

/// Stable context of a control, excluding transient focus and values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ancestor {
    native: Hwnd,
    pub runtime_id: Vec<i32>,
    role: String,
    name: String,
    automation_id: String,
    rect: Option<Rect>,
}

impl From<&Element> for Ancestor {
    fn from(item: &Element) -> Self {
        Self {
            native: item.native,
            runtime_id: item.runtime_id.clone(),
            role: item.role.clone(),
            name: item.name.clone(),
            automation_id: item.automation_id.clone(),
            rect: item.rect,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Found {
    pub expansion: Option<Expansion>,
    pub vertical: Option<Vertical>,
    pub native: Hwnd,
    pub ancestors: Vec<Ancestor>,
    pub focused: bool,
    pub runtime_id: Vec<i32>,
    pub edit_before: Option<String>,
    pub owner_pid: u32,
    pub role: String,
    pub name: String,
    pub id: String,
    pub rect: Rect,
}

/// A chord consists of downs and their reverse-order ups. A short
/// submission can stop in either half. Return only the missing releases.
pub(super) fn missing_ups<T>(chord: &[T], sent: usize) -> &[T] {
    let count = sent.min(chord.len().saturating_sub(sent));
    &chord[chord.len() - count..]
}

#[cfg(test)]
#[test]
fn a_partial_chord_never_releases_an_unsent_key() {
    let chord = ["ctrl", "a", "a up", "ctrl up"];
    assert_eq!(missing_ups(&chord, 0), &[] as &[&str]);
    assert_eq!(missing_ups(&chord, 1), ["ctrl up"]);
    assert_eq!(missing_ups(&chord, 2), ["a up", "ctrl up"]);
    assert_eq!(missing_ups(&chord, 3), ["ctrl up"]);
    assert!(missing_ups(&chord, 4).is_empty());
}

/// Foreground can be handed back only from the host, to the very same visible frame.
pub(super) fn may_return(ours: u32, foreground: &WindowFacts, approved: &WindowFacts, now: &WindowFacts) -> bool {
    ours != 0 && foreground.pid == ours && foreground.root == foreground.hwnd && foreground.hwnd != approved.hwnd
        && now.pid != 0 && now.pid != ours && now.thread != 0 && now.hwnd != 0
        && now.hwnd == approved.hwnd && now.root == approved.hwnd && now.pid == approved.pid
        && now.thread == approved.thread && now.class == approved.class && now.title == approved.title
        && now.rect == approved.rect
        && now.dpi == approved.dpi && now.enabled && now.visible && !now.minimized && !now.cloaked && !now.capture_blocked
}

/// Standalone requests measure elapsed time from the highlight. A host lease also
/// has an absolute deadline, so a backwards sample cannot prove it is current.
pub(super) fn approval_start(shown: u64, now: u64, until: u64) -> u64 {
    if until == u64::MAX { shown.min(now) } else { shown }
}

/// A slow provider can finish after the approval, its lease, or both have ended.
pub(super) fn within_approval(shown: u64, now: u64, lifetime: u64, until: u64, cancelled: bool) -> bool {
    !cancelled && now < until && now.checked_sub(shown).is_some_and(|elapsed| elapsed <= lifetime)
}

impl Found {
    pub(super) fn same_control(&self, item: &Element) -> bool {
        self.owner_pid != 0 && self.owner_pid == item.pid && self.native == item.native && !self.runtime_id.is_empty() && item.runtime_id == self.runtime_id && item.rect == Some(self.rect)
            && item.name == self.name && item.role == self.role && item.automation_id == self.id
            && item.enabled && !item.offscreen && !item.password
    }

    pub(super) fn still_matches(&self, item: &Element) -> bool {
        self.same_control(item) && item.patterns.expansion() == self.expansion && item.patterns.vertical == self.vertical
            && item.edit_before == self.edit_before && item.focused == self.focused
    }
}

fn passive_marks(hwnd: Hwnd, window: &WindowFacts) -> bool {
    if window.pid != std::process::id() || window.hwnd != hwnd || window.root != hwnd || !window.capture_blocked
        || !crate::screen::attended_guard::controls::registered_marks(hwnd) { return false }
    #[cfg(all(windows, not(test)))]
    { super::system::passive_marks(hwnd) }
    #[cfg(test)]
    { true }
}

/// A partially read z-order cannot establish that the target is exposed.
pub(super) fn clear_to(owner: Hwnd, parts: &[Rect], stack: impl IntoIterator<Item = Hwnd>, mut facts: impl FnMut(Hwnd) -> Option<WindowFacts>) -> bool {
    for hwnd in stack {
        if hwnd == owner {
            return !parts.is_empty();
        }
        let Some(window) = facts(hwnd) else { return false };
        if window.visible && !window.minimized && !window.cloaked && !passive_marks(hwnd, &window)
            && (window.rect.is_empty() || parts.iter().any(|part| part.intersect(&window.rect).is_some())) {
            return false;
        }
    }
    false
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

    /// Recheck ownership of the foreground before returning it to the approved window.
    fn hand_back(&self, _target: &WindowFacts, _until: u64) {}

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

    /// Keep the approved owner through provider resolution, even if an HWND has already been recycled.
    fn owned_tree(&mut self, hwnd: Hwnd, pid: u32, thread: u32, depth: usize, count: usize) -> Result<Snapshot, TreeError> {
        if self.window(hwnd).is_none_or(|facts| facts.pid != pid || facts.thread != thread || facts.root != hwnd) {
            return Err(TreeError::Gone);
        }
        self.tree(hwnd, depth, count)
    }

    /// Keep the resolved provider object through the final tree, lease and
    /// deadline checks. Never fall back to keyboard or pointer input.
    fn checked(&mut self, _hwnd: Hwnd, _target: &Found, _what: &Do, _until: u64, _current: impl FnOnce(&Self, &Snapshot) -> bool + Send + 'static) -> Result<(), DoError>
    where Self: Sized {
        Err(DoError::Denied)
    }

    /// Shows, or with none takes away, the one frame that tells the person which element is meant.
    fn highlight(&mut self, _rect: Option<Rect>) {}
}

#[cfg(test)]
mod coverage {
    use super::*;

    #[test]
    fn translated_and_rescaled_controls_retain_their_local_points() {
        let window = Rect::new(-1920, -70, 1200, 900);
        let control = Rect::new(-1890, -10, 120, 45);
        let logical = window.relative_points(control, 1.5);
        assert_eq!(logical, Rect::new(420, 160, 800, 600).relative_points(Rect::new(440, 200, 80, 30), 1.0));
        assert_eq!(control.intersect(&window), Some(control));
        assert_ne!(window.relative_points(control, 2.0), logical);
    }

    #[test]
    fn elapsed_time_and_host_deadlines_on_clock_regression() {
        for (until, allowed) in [(u64::MAX, true), (200, false)] {
            let start = approval_start(100, 99, until);
            assert_eq!(within_approval(start, 99, 10, until, false), allowed);
            assert!(!within_approval(start, 99, 10, until, true));
        }
    }

    #[test]
    fn cancellation_and_both_deadlines_apply_at_the_dispatch_boundary() {
        assert!(within_approval(100, 110, 10, 111, false));
        assert!(!within_approval(100, 110, 10, 111, true));
        assert!(!within_approval(100, 110, 10, 110, false));
        assert!(!within_approval(100, 111, 10, 120, false));
        assert!(!within_approval(100, 99, 10, 120, false));
    }

    #[test]
    fn provider_replacement_and_motion_in_physical_pixels_reject_the_same_name() {
        let target = Found { expansion: None, vertical: None, native: 0, ancestors: Vec::new(), focused: false, edit_before: None, owner_pid: 45, runtime_id: vec![1, 23], role: "Button".into(), name: "Run".into(), id: "run".into(), rect: Rect::new(-115, 49, 75, 30) };
        let mut item = Element {
            pid: target.owner_pid, runtime_id: target.runtime_id.clone(), role: target.role.clone(), name: target.name.clone(),
            automation_id: target.id.clone(), rect: Some(target.rect), enabled: true, ..Default::default()
        };
        assert!(target.still_matches(&item));
        item.rect.as_mut().expect("bounding rectangle").x += 1;
        assert!(!target.still_matches(&item));
        item.rect = Some(target.rect);
        item.runtime_id.reverse();
        assert!(!target.still_matches(&item));
        item.runtime_id.reverse();
        item.pid += 1;
        assert!(!target.still_matches(&item));
        item.pid = target.owner_pid;
        item.password = true;
        assert!(!target.still_matches(&item));
    }

    #[test]
    fn focus_returns_only_from_our_own_foreground_to_the_lent_owner() {
        let mut front = WindowFacts { hwnd: 8, root: 8, pid: 31, ..Default::default() };
        let approved = WindowFacts { hwnd: 9, root: 9, pid: 32, thread: 17, enabled: true, visible: true,
            rect: Rect::new(-900, 12, 300, 80), dpi: 144, ..Default::default() };
        assert!(may_return(31, &front, &approved, &approved));
        for change in [
            |window: &mut WindowFacts| window.hwnd += 1,
            |window: &mut WindowFacts| window.pid += 1,
            |window: &mut WindowFacts| window.thread += 1,
            |window: &mut WindowFacts| window.capture_blocked = true,
            |window: &mut WindowFacts| window.title.push_str("別の文書"),
            |window: &mut WindowFacts| window.minimized = true,
            |window: &mut WindowFacts| window.enabled = false,
            |window: &mut WindowFacts| window.dpi += 48,
            |window: &mut WindowFacts| window.rect.x += 1,
        ] {
            let mut changed = approved.clone();
            change(&mut changed);
            assert!(!may_return(31, &front, &approved, &changed));
        }
        front.pid += 10;
        assert!(!may_return(31, &front, &approved, &approved));
    }

    #[test]
    fn only_registered_private_marks_pass_the_exposure_check() {
        use crate::screen::attended_guard::controls::register_marks;
        let hwnd = 0x671711;
        let rect = Rect::new(0, 0, 50, 50);
        let marks = WindowFacts { hwnd, root: hwnd, visible: true, pid: std::process::id(), rect, capture_blocked: true, ..Default::default() };
        let clear = |w: WindowFacts| clear_to(8, &[rect], [w.hwnd, 8], |_| Some(w.clone()));
        register_marks(hwnd, true);
        assert!(clear(marks.clone()));
        assert!(!clear(WindowFacts { pid: 0, ..marks.clone() }));
        assert!(!clear(WindowFacts { capture_blocked: false, ..marks.clone() }));
        assert!(!clear(WindowFacts { hwnd: 9, root: 9, ..marks.clone() }));
        register_marks(hwnd, false);
        assert!(!clear(marks));
    }

    #[test]
    fn narrow_overlay_between_samples_blocks_dispatch() {
        let target = [Rect::new(-900, 12, 300, 80)];
        let overlay = |x| Some(WindowFacts { visible: true, rect: Rect::new(x, 12, 1, 80), ..Default::default() });
        assert!(!clear_to(8, &target, [9, 8], |_| overlay(-899)));
        assert!(clear_to(8, &target, [9, 8], |_| overlay(-600)));
        assert!(clear_to(8, &target, [8, 9], |_| overlay(-899)));
        assert!(!clear_to(8, &target, [9], |_| overlay(-600)));
        assert!(!clear_to(8, &target, [9, 8], |_| None));
    }
}
