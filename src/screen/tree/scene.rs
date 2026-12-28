//! Window server observations shared by the inspector and attended dispatch.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Scene {
    pub id: u32,
    pub pid: i32,
    pub started: u64,
    pub space: u64,
    pub bounds: [f64; 4],
}

impl Scene {
    pub fn clear(rows: &[Window], id: u32, started: u64, space: u64) -> Option<Self> {
        let index = rows.iter().position(|row| row.id == id)?;
        let w = &rows[index];
        let bounds = [w.x, w.y, w.width, w.height];
        if !w.visible() || w.layer != 0 || !bounds.iter().all(|n| n.is_finite()) { return None }
        // The floating strip and guide belong to this process. The
        // adapter still checks the exact control against every layer.
        if rows[..index].iter().any(|other| other.visible() && !other.is_the_systems()
            && !(other.pid == std::process::id() as i32 && other.layer > 0)
            && other.x < w.x + w.width && w.x < other.x + other.width
            && other.y < w.y + w.height && w.y < other.y + other.height)
        {
            return None;
        }
        Some(Self { id, pid: w.pid, started, space, bounds })
    }

    #[cfg(target_os = "macos")]
    pub fn observe(id: u32) -> Option<Self> {
        let rows = crate::screen::windows_on_screen().ok()?;
        let pid = rows.iter().find(|row| row.id == id)?.pid;
        Self::clear(&rows, id, crate::screen::attended_mac::process_started(pid)?, active_space()?)
    }

    pub fn matches(&self, w: &Window) -> bool {
        self.id == w.id && self.pid == w.pid && self.bounds == [w.x, w.y, w.width, w.height]
    }
}

// On-screen membership alone misses a window pinned to every desktop.
// Resolve these optional WindowServer functions at runtime. Unknown Space
// identity cannot authorize reuse of an old reference.
#[cfg(target_os = "macos")]
fn active_space() -> Option<u64> {
    type Connection = unsafe extern "C" fn() -> i32;
    type Space = unsafe extern "C" fn(i32) -> u64;
    static API: std::sync::OnceLock<Option<(Connection, Space)>> = std::sync::OnceLock::new();
    let &(connection, space) = API.get_or_init(|| unsafe {
        let a = libc::dlsym(libc::RTLD_DEFAULT, c"CGSMainConnectionID".as_ptr());
        let b = libc::dlsym(libc::RTLD_DEFAULT, c"CGSGetActiveSpace".as_ptr());
        if a.is_null() || b.is_null() { return None }
        Some((std::mem::transmute::<*mut libc::c_void, Connection>(a), std::mem::transmute::<*mut libc::c_void, Space>(b)))
    }).as_ref()?;
    let id = unsafe { space(connection()) };
    (id != 0).then_some(id)
}

#[cfg(target_os = "macos")]
pub(crate) fn hands() -> [u32; 10] {
    use core_graphics::event::CGEventType::*;
    unsafe extern "C" {
        fn CGEventSourceCounterForEventType(state: i32, kind: u32) -> u32;
    }
    // HID state excludes application-local AX actions. Counters also catch
    // motion that returned to its starting point between observations.
    [MouseMoved, LeftMouseDown, RightMouseDown, OtherMouseDown, LeftMouseDragged, RightMouseDragged,
        OtherMouseDragged, KeyDown, FlagsChanged, ScrollWheel].map(|kind| unsafe {
        CGEventSourceCounterForEventType(1, kind as u32)
    })
}

#[cfg(target_os = "macos")]
thread_local! {
    static DISPATCH: std::cell::Cell<Option<[u32; 10]>> = const { std::cell::Cell::new(None) };
}

#[cfg(target_os = "macos")]
pub(crate) fn during<R>(baseline: [u32; 10], run: impl FnOnce() -> R) -> R {
    struct Reset(Option<[u32; 10]>);
    impl Drop for Reset {
        fn drop(&mut self) { DISPATCH.set(self.0) }
    }
    let _reset = Reset(DISPATCH.replace(Some(baseline)));
    run()
}

#[cfg(target_os = "macos")]
pub(super) fn uninterrupted() -> bool {
    DISPATCH.get().is_none_or(|before| before == hands())
}
