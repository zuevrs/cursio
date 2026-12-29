//! Window identity and the native control attributes bound to a look.
use super::{AxNode, Display, Identity, Mac, RealMac, Window};

/// A review and a capture both outlive the window enumeration that started them.
/// Keep the on-screen window and the entire desktop, including secondary scales.
#[derive(PartialEq)]
pub(super) struct Surface {
    pub(super) identity: Identity,
    window: Window,
    displays: Vec<Display>,
}

pub(super) fn layout(mut screens: Vec<Display>) -> Option<Vec<Display>> {
    if !valid_layout(&screens) { return None }
    screens.sort_by_key(|screen| screen.id);
    Some(screens)
}

fn valid_layout(screens: &[Display]) -> bool {
    for (index, screen) in screens.iter().enumerate() {
        if screen.id == 0 || !screen.is_sound() || !(screen.x + screen.width).is_finite()
            || !(screen.y + screen.height).is_finite()
            || screens[..index].iter().any(|other| other.id == screen.id
                || (other.x < screen.x + screen.width && screen.x < other.x + other.width
                    && other.y < screen.y + screen.height && screen.y < other.y + other.height)) {
            return false;
        }
    }
    !screens.is_empty()
}

impl Surface {
    pub(super) fn read(id: u32) -> Option<Self> {
        let windows = RealMac.windows().ok()?;
        let (identity, window) = super::the_window(&RealMac, &windows, id).ok()?;
        let displays = layout(RealMac.displays().ok()?)?;
        if !displays.iter().any(|d| window.x < d.x + d.width && d.x < window.x + window.width
            && window.y < d.y + d.height && d.y < window.y + window.height) {
            return None;
        }
        Some(Self { identity, window: window.clone(), displays })
    }

    pub(super) fn size(&self) -> (f64, f64) {
        (self.window.width, self.window.height)
    }

    pub(super) fn current(&self) -> bool {
        Self::read(self.identity.window).as_ref() == Some(self)
    }
}

/// The outline flattens whitespace and clips long names. Keep the two
/// native attributes distinct even when their displayed labels coincide.
pub(super) fn name(node: &AxNode) -> (&str, &str) {
    (&node.title, &node.description)
}

/// Pressable controls expose state through AXValue. Ordinary fields have
/// a separate binding even when the field has no press action.
pub(super) fn control_value(node: &AxNode) -> Option<&str> {
    if !node.can_press || node.is_secure() || matches!(node.role.trim(), "AXTextField" | "AXTextArea" | "AXComboBox") {
        return None;
    }
    node.value.as_deref()
}

pub(super) fn unique<T>(windows: &[T], id: u32, number: impl Fn(&T) -> u32) -> Option<&T> {
    let mut matching = windows.iter().filter(|window| number(window) == id);
    let first = matching.next()?;
    (id != 0 && matching.next().is_none()).then_some(first)
}

pub(super) fn matches_ax(id: u32, number: Option<i64>, expected: [f64; 4], observed: Option<[f64; 4]>) -> bool {
    id != 0 && number == Some(i64::from(id)) && expected[2] > 0.0 && expected[3] > 0.0
        && observed.is_some_and(|bounds| {
            bounds[2] > 0.0 && bounds[3] > 0.0 && bounds.into_iter().zip(expected).all(|(a, b)| (a - b).abs() <= 2.0)
        })
}

/// The sampled interior is closed at its first point. Window server
/// rectangles exclude their right and bottom edges.
pub(super) fn covers_interior([x, y, w, h]: [f64; 4], [left, top, width, height]: [f64; 4]) -> bool {
    left <= x + w * 0.75 && left + width > x + w * 0.25
        && top <= y + h * 0.75 && top + height > y + h * 0.25
}

/// Check the same closed interior as the cover guard. At each screen end
/// inside it, join the remaining vertical spans in desktop points.
pub(super) fn on_displays((x, y, w, h): (f64, f64, f64, f64), screens: &[Display]) -> bool {
    if w < 1.0 || h < 1.0 || !valid_layout(screens) {
        return false;
    }
    let (left, right) = (x + w * 0.25, x + w * 0.75);
    let (top, bottom) = (y + h * 0.25, y + h * 0.75);
    if ![left, right, top, bottom].into_iter().all(f64::is_finite) {
        return false;
    }
    let mut rows: Vec<_> = screens.iter().collect();
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    let edges = screens.iter().map(|screen| screen.x + screen.width)
        .filter(|&edge| left < edge && edge <= right);
    // Coverage can decrease only where a display ends.
    for column in std::iter::once(left).chain(edges) {
        let mut reach = top;
        for screen in &rows {
            if screen.y > reach {
                break;
            }
            if screen.holds(column, reach) {
                reach = screen.y + screen.height;
            }
        }
        if reach <= bottom {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjoining_screens_can_share_a_control_but_interior_gaps_block_it() {
        let mut screens = [
            Display { id: 8, x: -300., y: -200., width: 300., height: 400., scale: 2. },
            Display { id: 3, x: 0., y: -200., width: 300., height: 200., scale: 1. },
            Display { id: 6, x: 0., y: 0., width: 300., height: 200., scale: 1.5 },
        ];
        let frame = (-110., -40., 160., 100.);
        assert!(on_displays(frame, &screens));
        screens[1].height -= 0.5;
        assert!(!on_displays(frame, &screens));
        screens[1].height += 0.5;
        screens.reverse();
        assert!(on_displays(frame, &screens));
        screens[2].width -= 1.;
        assert!(!on_displays(frame, &screens));
        assert!(!on_displays((f64::NAN, 1., 2., 3.), &screens));
    }

    #[test]
    fn only_a_nonsecret_action_contributes_its_value() {
        let mut node = AxNode { role: "AXSwitch".into(), can_press: true, value: Some("1".into()), ..AxNode::default() };
        assert_eq!(control_value(&node), node.value.as_deref());
        node.subrole = Some(" AXSecureTextField ".into());
        assert_eq!(control_value(&node), None);
        node.subrole = None;
        node.can_press = false;
        assert_eq!(control_value(&node), None);
        node.can_press = true;
        node.role = "AXTextField".into();
        assert_eq!(control_value(&node), None);
    }

    #[test]
    fn narrow_cover_between_samples_and_touching_edges() {
        let button = [-100., 10., 80., 28.];
        assert!(covers_interior(button, [-73., 19., 4., 5.]));
        assert!(!covers_interior(button, [-90., 10., 10., 28.]));
        assert!(!covers_interior(button, [-80., 32., 40., 4.]));
    }

    #[test]
    fn only_a_unique_nonzero_number_selects_a_row() {
        let rows = [(0, 1), (12, 1), (12, 2), (112, 3)];
        let select = |id| unique(&rows, id, |row| row.0);
        assert_eq!(select(112), Some(&rows[3]));
        for id in [0, 12, 2] {
            assert_eq!(select(id), None);
        }
    }

    #[test]
    fn incomplete_or_invalid_geometry_cannot_authorize_an_action() {
        let bounds = [20., 40., 500., 600.];
        assert!(!matches_ax(42, Some(42), bounds, None));
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            let frame = [20., 40., invalid, 600.];
            assert!(!matches_ax(42, Some(42), frame, Some(frame)));
        }
    }

    #[test]
    fn moving_needs_new_bounds_and_bounds_never_identify_a_replacement() {
        let old = [0., 0., 400., 400.];
        let now = [-800., 40., 800., 800.];
        assert!(!matches_ax(42, Some(42), old, None));
        assert!(!matches_ax(42, Some(42), old, Some(now)));
        assert!(matches_ax(42, Some(42), now, Some(now)));
        for number in [None, Some(142), Some(-1)] {
            assert!(!matches_ax(42, number, now, Some(now)));
        }
    }
}

/// Ask only the selected app for its web hierarchy, once per process launch.
/// Electron often accepts the write without exposing the attribute for reads.
pub(super) fn wake_web(pid: i32) {
    use core_foundation::{base::{CFType, CFTypeRef, TCFType}, boolean::CFBoolean, string::{CFString, CFStringRef}};
    use std::{os::unix::ffi::OsStrExt, path::Path, sync::Mutex};
    static LAST: Mutex<Option<(i32, u64)>> = Mutex::new(None);
    let Some(start) = super::process_started(pid) else { return };
    let launch = (pid, start);
    if LAST.lock().is_ok_and(|last| *last == Some(launch)) { return; }
    let mut buffer = [0u8; 4096];
    // SAFETY: proc_pidpath writes at most the length of the supplied buffer.
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    if length <= 0 { return; }
    let path = Path::new(std::ffi::OsStr::from_bytes(&buffer[..length as usize]));
    let Some(contents) = path.parent().and_then(Path::parent) else { return };
    let flag = if contents.join("Frameworks/Electron Framework.framework").is_dir() {
        "AXManualAccessibility"
    } else if path.file_name().and_then(|n| n.to_str()).is_some_and(chromium) {
        "AXEnhancedUserInterface"
    } else {
        if let Ok(mut last) = LAST.lock() { *last = Some(launch); }
        return;
    };
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
        fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
        fn AXUIElementSetAttributeValue(element: CFTypeRef, attribute: CFStringRef, value: CFTypeRef) -> i32;
    }
    let attribute = CFString::from_static_string(flag);
    let enabled = CFBoolean::true_value();
    // SAFETY: the create result is owned until the end of the scope. Both CF arguments
    // outlive the synchronous write. Never clear a flag another accessibility client uses.
    unsafe {
        let ptr = AXUIElementCreateApplication(pid);
        if ptr.is_null() { return; }
        let app = CFType::wrap_under_create_rule(ptr);
        if super::process_started(pid) != Some(start) { return; }
        AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 0.25);
        AXUIElementSetAttributeValue(app.as_CFTypeRef(), attribute.as_concrete_TypeRef(), enabled.as_CFTypeRef());
    }
    if let Ok(mut last) = LAST.lock() { *last = Some(launch); }
}

fn chromium(executable: &str) -> bool {
    ["Google Chrome", "Chromium", "Microsoft Edge", "Brave Browser", "Arc", "Vivaldi", "Opera"]
        .iter().any(|name| executable == *name || executable.strip_prefix(*name)
            .is_some_and(|channel| matches!(channel, " Beta" | " Dev" | " Canary" | " Nightly")))
}

#[cfg(any(test, test_support))]
#[test]
fn web_accessibility_recognizes_channels_but_not_helpers() {
    assert!(chromium("Google Chrome Canary"));
    assert!(chromium("Chromium"));
    assert!(!chromium("Google Chrome Helper"));
    assert!(!chromium("Finder"));
}
