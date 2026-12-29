//! The desktop host starts listening only when a window subscribes.
use crate::host::MemoryListener;
#[cfg(not(target_os = "macos"))]
use crate::memory::pressure::{Pressure, now};
#[cfg(not(target_os = "macos"))]
use std::time::Duration;
#[cfg(target_os = "macos")]
use crate::memory::pressure::Hearers;

/// Everything in the process that hears the word: it is locked while it is told, so each of them only passes the level on.
#[cfg(target_os = "macos")]
static HEARERS: std::sync::Mutex<Hearers> = std::sync::Mutex::new(Hearers::new());

/// Hears the system's word as it changes: `heard` is called with each new level, on a thread of the system's, and stays for as long as it says `true`. It must only pass the level
/// on (to a channel), because the list of what hears is locked while it runs. False where the system's source could not be made.
#[cfg(target_os = "macos")]
pub(super) fn listen(heard: MemoryListener) -> bool {
    if !source::start() {
        return false;
    }
    HEARERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).add(heard);
    true
}

/// Hears the system's word as it changes: `heard` is called with each new level and stays for as long as it says `true`. Windows says nothing by itself, so a thread of Cursio's asks
/// `now` every few seconds and passes the level on when it is not the one passed last; it ends once `heard` says it is done. Where the system says none, nothing is ever heard and the
/// answer is false.
#[cfg(not(target_os = "macos"))]
pub(super) fn listen(mut heard: MemoryListener) -> bool {
    const ASK_EVERY: Duration = Duration::from_secs(5);
    if !cfg!(windows) {
        return false;
    }
    let asking = std::thread::Builder::new().name("memory-level".into()).spawn(move || {
        let mut told = Pressure::Normal;
        loop {
            std::thread::sleep(ASK_EVERY);
            let level = now();
            if level != told {
                told = level;
                if !heard(level) {
                    break;
                }
            }
        }
    });
    asking.is_ok()
}

/// The libdispatch source that the system's word comes through.
#[cfg(target_os = "macos")]
mod source {
    use super::HEARERS;
    use crate::memory::pressure::notice;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    /// The source, made once for the process: its address, or zero where it could not be made. It is never let go of.
    static SOURCE: OnceLock<usize> = OnceLock::new();

    /// `DISPATCH_MEMORYPRESSURE_NORMAL | _WARN | _CRITICAL`.
    const ALL_LEVELS: usize = 0x01 | 0x02 | 0x04;

    unsafe extern "C" {
        /// The kind of source that memory pressure is: an object of the system, of which only the address is used.
        static _dispatch_source_type_memorypressure: c_void;
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
        fn dispatch_source_create(kind: *const c_void, handle: usize, mask: usize, queue: *mut c_void) -> *mut c_void;
        fn dispatch_source_get_data(source: *mut c_void) -> usize;
        fn dispatch_set_context(object: *mut c_void, context: *mut c_void);
        fn dispatch_source_set_event_handler_f(source: *mut c_void, handler: extern "C" fn(*mut c_void));
        fn dispatch_resume(object: *mut c_void);
    }

    /// Makes the source and starts it, the first time; true where it is there.
    pub(super) fn start() -> bool {
        *SOURCE.get_or_init(make) != 0
    }

    fn make() -> usize {
        // SAFETY: a global queue of default priority is the system's and is never freed. The source is made for the kind of memory pressure with no handle, is given itself as its
        // context (the handler reads its data), and is started once its handler is set. Nothing of it is released, so the address stays good for as long as the process lives.
        unsafe {
            let queue = dispatch_get_global_queue(0, 0);
            let source = dispatch_source_create(&raw const _dispatch_source_type_memorypressure, 0, ALL_LEVELS, queue);
            if source.is_null() {
                return 0;
            }
            dispatch_set_context(source, source);
            dispatch_source_set_event_handler_f(source, told);
            dispatch_resume(source);
            source as usize
        }
    }

    /// The system's word, passed to what hears it.
    extern "C" fn told(source: *mut c_void) {
        // SAFETY: the context of the source is the source, which is never released.
        let flags = unsafe { dispatch_source_get_data(source) };
        let Some(level) = notice(flags) else { return };
        // A panic must not cross into the system's thread: it would end the program.
        let _ = std::panic::catch_unwind(|| HEARERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).tell(level));
    }
}
