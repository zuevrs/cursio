//! What the system says of how short it is of memory, and what a program lets go of when it is.
//!
//! A Mac tells every program that asked, at three levels (`Pressure`): there is room, the system has begun to compress what is idle and to write it out, and it is about to end
//! programs. The word comes through a libdispatch source, the one that the memory pressure graph of Activity Monitor and the `memory_pressure` tool follow (`listen`), and the level
//! can be read at any time (`now`, one system call). Until a program answers, what it holds that it could build again stays, and the system pays for it by compressing the pages of
//! every other program.
//!
//! `Pressure::answer` says what is let go of at each level. The places that do it are `Shell::memory_told`, which hands the level to each window of this Mac, and
//! `server_light::light_after`, which gives a pane of the server less grace when the system is short. Linux has no such word to ask for, so there the level is always `Normal` and
//! nothing is let go of. Windows has two things to read instead, how much memory is left and its own notice that it is low, and `windows_level` makes the same three levels of them
//! when `now` asks; it says nothing by itself, so there `listen` asks `now` every few seconds and passes a change on.

#[cfg(any(feature = "gui", test))]
use std::time::Duration;

/// How long a Browser must have been out of view before the system's first word of trouble takes its pages.
#[cfg(any(all(feature = "gui", any(target_os = "macos", windows)), test))]
const PAGES_HIDDEN_AT_WARN: Duration = Duration::from_secs(2 * 60);

/// The shortest time that a Thread must have been quiet before its agent is let go of, wherever the wait comes from: the system's last word of trouble (`AGENTS_QUIET_AT_CRITICAL`), more idle
/// agents than the window keeps awake, a helper that finished (`workspace::asleep`). One number, so that the shortest wait is the same in all of them.
#[cfg(any(feature = "gui", test))]
pub const SHORTEST_QUIET: Duration = Duration::from_secs(2 * 60);

/// How long a Thread must have been quiet before the system's last word of trouble puts its agent to sleep.
#[cfg(any(all(feature = "gui", any(target_os = "macos", windows)), test))]
const AGENTS_QUIET_AT_CRITICAL: Duration = SHORTEST_QUIET;

/// How many agents may stand awake, idle and out of front before the ones quiet the longest are let go of (`workspace::asleep::crowd`): 6 on a computer with 16 GiB of memory, more with more
/// memory and fewer with less, never under 4 or over 24. It has no row in Settings. Where the system gives no word of its trouble (Linux: the level is always `Normal`) it is
/// what lets idle agents go sooner than their wait; on a Mac and on Windows it works beside the level.
#[cfg(any(feature = "gui", test))]
pub fn awake_limit() -> usize {
    limit_for(total_memory())
}

/// The limit for a computer with this much memory, in bytes (none where it cannot be had: the limit of 16 GiB).
#[cfg(any(feature = "gui", test))]
fn limit_for(total: Option<u64>) -> usize {
    const GIB: u64 = 1 << 30;
    const AT_16_GIB: u64 = 6;
    let Some(bytes) = total.filter(|bytes| *bytes > 0) else { return AT_16_GIB as usize };
    (bytes.saturating_mul(AT_16_GIB) / (16 * GIB)).clamp(4, 24) as usize
}

/// The memory of this computer, in bytes, asked once. A test has none to say, so what a test sees of the limit is the same on every computer. The window asks it too, for how many
/// adapters it may hold ahead (`workspace::warm::most_all`).
#[cfg(all(feature = "gui", not(test)))]
pub(crate) fn total_memory() -> Option<u64> {
    static TOTAL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *TOTAL.get_or_init(physical::bytes)
}

#[cfg(test)]
fn total_memory() -> Option<u64> {
    None
}

/// The `MemTotal` line of Linux's `/proc/meminfo`, in bytes.
#[cfg(any(all(feature = "gui", unix, not(target_os = "macos")), test))]
fn mem_total(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// What the system says of the memory the computer has.
#[cfg(all(feature = "gui", not(test)))]
mod physical {
    /// Bytes of physical memory: `hw.memsize` on a Mac. None where the call fails.
    #[cfg(target_os = "macos")]
    pub(super) fn bytes() -> Option<u64> {
        let mut value: u64 = 0;
        let mut size = size_of::<u64>();
        // SAFETY: the name is a C string, and the call writes at most `size` bytes into `value`, which is that big; nothing is given to the system to keep.
        let said = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut value).cast(), &mut size, std::ptr::null_mut(), 0) };
        (said == 0).then_some(value)
    }

    /// Bytes of physical memory: `MemTotal` of `/proc/meminfo`.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub(super) fn bytes() -> Option<u64> {
        super::mem_total(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }

    /// Bytes of physical memory: `GlobalMemoryStatusEx`, declared here by hand as `loadmeter` declares what it takes of the system.
    #[cfg(windows)]
    pub(super) fn bytes() -> Option<u64> {
        /// A `MEMORYSTATUSEX`: the call fills all of it, and one field of it is read. The fields that nobody reads begin with an underscore, which is how a field says that it is there
        /// for the layout (`dead_rules` lets no new `allow(dead_code)` in). It lists the nine fields one by one, as `loadmeter` and `windows_level` do, because the system call is
        /// declared in all three places and the compiler warns of a declaration whose types differ in shape (`clashing_extern_declarations`), an array of the last six included.
        #[repr(C)]
        struct MemoryStatus {
            _length: u32,
            _load: u32,
            total_physical: u64,
            _available_physical: u64,
            _total_page_file: u64,
            _available_page_file: u64,
            _total_virtual: u64,
            _available_virtual: u64,
            _available_extended: u64,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        }
        let mut status = MemoryStatus {
            _length: size_of::<MemoryStatus>() as u32,
            _load: 0,
            total_physical: 0,
            _available_physical: 0,
            _total_page_file: 0,
            _available_page_file: 0,
            _total_virtual: 0,
            _available_virtual: 0,
            _available_extended: 0,
        };
        // SAFETY: `status` is whole and has its length in it, as the call asks.
        let told = unsafe { GlobalMemoryStatusEx(&mut status) };
        (told != 0).then_some(status.total_physical)
    }
}

/// How short of memory the system says it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pressure {
    /// There is room: what a program holds is its own affair.
    #[default]
    Normal,
    /// The system has begun to compress what is idle and to write it out: what a program can build again from something kept elsewhere should go.
    #[cfg(any(target_os = "macos", windows, test))]
    Warn,
    /// The system is about to end programs: everything that can be built again goes, and what has been quiet for a while is put to sleep.
    #[cfg(any(target_os = "macos", windows, test))]
    Critical,
}

/// What a program lets go of at a level. Each field is something that comes back by itself the next time it is wanted, and how long it must have been out of use before it goes.
#[cfg(any(feature = "gui", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The history of the terminals that are not in view goes now, where with room it goes after a few seconds out of view.
    pub lighten_hidden: bool,
    /// The system's web view of a Browser that is not in front goes once the Browser has been out of view this long; none keeps it.
    pub pages_hidden_for: Option<Duration>,
    /// The agent of a Thread that has been quiet this long goes to sleep, where the person lets Threads sleep at all and the Thread comes back from its session with certainty;
    /// none leaves it to the wait that the person set.
    pub agents_quiet_for: Option<Duration>,
    /// The decoded pictures that a Thread's last frame did not draw go now, where with room they go once its list has been still for a while (`chat_ui::picture_watch`).
    pub far_pictures: bool,
    /// Every decoded picture that no frame has drawn for a moment goes, whoever holds it, but what the Thread that drew last has in view.
    pub idle_pictures: bool,
}

#[cfg(any(feature = "gui", test))]
impl Pressure {
    /// What is let go of at this level: nothing with room, what comes back cheaply at the first word of trouble, and the rest at the last.
    pub fn answer(self) -> Answer {
        match self {
            Pressure::Normal => Answer { lighten_hidden: false, pages_hidden_for: None, agents_quiet_for: None, far_pictures: false, idle_pictures: false },
            #[cfg(any(target_os = "macos", windows, test))]
            Pressure::Warn => Answer { lighten_hidden: true, pages_hidden_for: Some(PAGES_HIDDEN_AT_WARN), agents_quiet_for: None, far_pictures: true, idle_pictures: false },
            #[cfg(any(target_os = "macos", windows, test))]
            Pressure::Critical => {
                Answer { lighten_hidden: true, pages_hidden_for: Some(Duration::ZERO), agents_quiet_for: Some(AGENTS_QUIET_AT_CRITICAL), far_pictures: true, idle_pictures: true }
            }
        }
    }

    /// The level as the system's own tools name it, for the window's log.
    pub fn word(self) -> &'static str {
        match self {
            Pressure::Normal => "normal",
            #[cfg(any(target_os = "macos", windows, test))]
            Pressure::Warn => "warn",
            #[cfg(any(target_os = "macos", windows, test))]
            Pressure::Critical => "critical",
        }
    }
}

/// The level that the system's flags name (`DISPATCH_MEMORYPRESSURE_NORMAL`, `_WARN` and `_CRITICAL`, which are also the numbers of `kern.memorystatus_vm_pressure_level`): the
/// worst of the ones that are set, and none where no flag that is known is.
#[cfg(any(target_os = "macos", test))]
fn of_flags(flags: usize) -> Option<Pressure> {
    const NORMAL: usize = 0x01;
    const WARN: usize = 0x02;
    const CRITICAL: usize = 0x04;
    if flags & CRITICAL != 0 {
        Some(Pressure::Critical)
    } else if flags & WARN != 0 {
        Some(Pressure::Warn)
    } else if flags & NORMAL != 0 {
        Some(Pressure::Normal)
    } else {
        None
    }
}

/// The level that one notice means. A notice that names one level is that level. The system hands over the levels that came while the program was not looking as ONE word, with
/// every flag in it: `now` says where it stands, and where that cannot be had the worst of them stands.
#[cfg(any(all(feature = "gui", target_os = "macos"), test))]
fn of_notice(flags: usize, now: Option<Pressure>) -> Option<Pressure> {
    if flags.count_ones() == 1 { of_flags(flags) } else { now.or_else(|| of_flags(flags)) }
}

/// The level the system is at now. A call that fails says there is room: a program that cannot tell lets go of nothing it would not let go of anyway.
#[cfg(target_os = "macos")]
pub fn now() -> Pressure {
    system::level().unwrap_or_default()
}

/// The level the system is at now, made of what Windows says of its memory (`windows_level`). A call that fails says there is room, as on a Mac.
#[cfg(windows)]
pub fn now() -> Pressure {
    windows_level::level().unwrap_or_default()
}

/// The level the system is at now: this system does not say, so there is always room.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn now() -> Pressure {
    Pressure::Normal
}

/// What hears the system's word, each called with the new level, and kept for as long as it says `true`.
#[cfg(any(all(feature = "gui", target_os = "macos"), test))]
#[derive(Default)]
struct Hearers(Vec<Box<dyn FnMut(Pressure) -> bool + Send>>);

#[cfg(any(all(feature = "gui", target_os = "macos"), test))]
impl Hearers {
    /// Passes the level to each that hears, and forgets the ones that said they are done.
    fn tell(&mut self, level: Pressure) {
        self.0.retain_mut(|hearer| hearer(level));
    }
}

/// Everything in the process that hears the word: it is locked while it is told, so each of them only passes the level on.
#[cfg(all(feature = "gui", target_os = "macos"))]
static HEARERS: std::sync::Mutex<Hearers> = std::sync::Mutex::new(Hearers(Vec::new()));

/// Hears the system's word as it changes: `heard` is called with each new level, on a thread of the system's, and stays for as long as it says `true`. It must only pass the level
/// on (to a channel), because the list of what hears is locked while it runs. False where the system's source could not be made.
#[cfg(all(feature = "gui", target_os = "macos"))]
pub fn listen(heard: impl FnMut(Pressure) -> bool + Send + 'static) -> bool {
    if !system::start() {
        return false;
    }
    HEARERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).0.push(Box::new(heard));
    true
}

/// Hears the system's word as it changes: `heard` is called with each new level and stays for as long as it says `true`. Windows says nothing by itself, so a thread of Cursio's asks
/// `now` every few seconds and passes the level on when it is not the one passed last; it ends once `heard` says it is done. Where the system says none, nothing is ever heard and the
/// answer is false.
#[cfg(all(feature = "gui", not(target_os = "macos")))]
pub fn listen(mut heard: impl FnMut(Pressure) -> bool + Send + 'static) -> bool {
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

#[cfg(target_os = "macos")]
mod system {
    use super::{Pressure, of_flags};
    use std::ffi::c_int;

    /// The level, as `sysctl kern.memorystatus_vm_pressure_level` says it (1, 2 or 4). None where the call fails.
    pub(super) fn level() -> Option<Pressure> {
        let mut value: c_int = 0;
        let mut size = size_of::<c_int>();
        // SAFETY: the name is a C string, and the call writes at most `size` bytes into `value`, which is that big; nothing is given to the system to keep.
        let said = unsafe {
            libc::sysctlbyname(c"kern.memorystatus_vm_pressure_level".as_ptr(), (&raw mut value).cast(), &mut size, std::ptr::null_mut(), 0)
        };
        if said != 0 {
            return None;
        }
        of_flags(usize::try_from(value).ok()?)
    }

    #[cfg(feature = "gui")]
    pub(super) use source::start;

    /// The libdispatch source that the system's word comes through.
    #[cfg(feature = "gui")]
    mod source {
        use super::super::{HEARERS, of_notice};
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
        pub(crate) fn start() -> bool {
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
            let Some(level) = of_notice(flags, super::level()) else { return };
            // A panic must not cross into the system's thread: it would end the program.
            let _ = std::panic::catch_unwind(|| HEARERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).tell(level));
        }
    }
}

/// The level that Windows's own report of its memory makes (`now` asks it there; the table of readings and levels is a test on every system).
#[cfg(any(windows, test))]
#[path = "windows_level.rs"]
mod windows_level;

#[cfg(test)]
#[path = "pressure_tests.rs"]
mod tests;
