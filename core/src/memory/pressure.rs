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

use std::time::Duration;

/// How long a Browser must have been out of view before the system's first word of trouble takes its pages.
#[cfg(any(target_os = "macos", windows, any(test, test_support)))]
const PAGES_HIDDEN_AT_WARN: Duration = Duration::from_secs(2 * 60);

/// The shortest time that a Thread must have been quiet before its agent is let go of, wherever the wait comes from: the system's last word of trouble (`AGENTS_QUIET_AT_CRITICAL`), more idle
/// agents than the window keeps awake, a helper that finished (`workspace::asleep`). One number, so that the shortest wait is the same in all of them.
pub const SHORTEST_QUIET: Duration = Duration::from_secs(2 * 60);

/// How long a Thread must have been quiet before the system's last word of trouble puts its agent to sleep.
#[cfg(any(target_os = "macos", windows, any(test, test_support)))]
const AGENTS_QUIET_AT_CRITICAL: Duration = SHORTEST_QUIET;

/// How many agents may stand awake, idle and out of front before the ones quiet the longest are let go of (`workspace::asleep::crowd`): 6 on a computer with 16 GiB of memory, more with more
/// memory and fewer with less, never under 4 or over 24. It has no row in Settings. Where the system gives no word of its trouble (Linux: the level is always `Normal`) it is
/// what lets idle agents go sooner than their wait; on a Mac and on Windows it works beside the level.
pub fn awake_limit() -> usize {
    limit_for(total_memory())
}

/// The limit for a computer with this much memory, in bytes (none where it cannot be had: the limit of 16 GiB).
fn limit_for(total: Option<u64>) -> usize {
    const GIB: u64 = 1 << 30;
    const AT_16_GIB: u64 = 6;
    let Some(bytes) = total.filter(|bytes| *bytes > 0) else { return AT_16_GIB as usize };
    (bytes.saturating_mul(AT_16_GIB) / (16 * GIB)).clamp(4, 24) as usize
}

/// The memory of this computer, in bytes, asked once. A test has none to say, so what a test sees of the limit is the same on every computer. The window asks it too, for how many
/// adapters it may hold ahead (`workspace::warm::most_all`).
#[cfg(not(any(test, test_support)))]
pub fn total_memory() -> Option<u64> {
    static TOTAL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *TOTAL.get_or_init(physical::bytes)
}

#[cfg(any(test, test_support))]
fn total_memory() -> Option<u64> {
    None
}

/// The `MemTotal` line of Linux's `/proc/meminfo`, in bytes.
#[cfg(any(all(unix, not(target_os = "macos")), any(test, test_support)))]
fn mem_total(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// What the system says of the memory the computer has.
#[cfg(not(test))]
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
    #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
    Warn,
    /// The system is about to end programs: everything that can be built again goes, and what has been quiet for a while is put to sleep.
    #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
    Critical,
}

/// What a program lets go of at a level. Each field is something that comes back by itself the next time it is wanted, and how long it must have been out of use before it goes.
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

impl Pressure {
    /// What is let go of at this level: nothing with room, what comes back cheaply at the first word of trouble, and the rest at the last.
    pub fn answer(self) -> Answer {
        match self {
            Pressure::Normal => Answer { lighten_hidden: false, pages_hidden_for: None, agents_quiet_for: None, far_pictures: false, idle_pictures: false },
            #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
            Pressure::Warn => Answer { lighten_hidden: true, pages_hidden_for: Some(PAGES_HIDDEN_AT_WARN), agents_quiet_for: None, far_pictures: true, idle_pictures: false },
            #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
            Pressure::Critical => {
                Answer { lighten_hidden: true, pages_hidden_for: Some(Duration::ZERO), agents_quiet_for: Some(AGENTS_QUIET_AT_CRITICAL), far_pictures: true, idle_pictures: true }
            }
        }
    }

    /// The level as the system's own tools name it, for the window's log.
    pub fn word(self) -> &'static str {
        match self {
            Pressure::Normal => "normal",
            #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
            Pressure::Warn => "warn",
            #[cfg(any(target_os = "macos", windows, any(test, test_support)))]
            Pressure::Critical => "critical",
        }
    }
}

/// The level that the system's flags name (`DISPATCH_MEMORYPRESSURE_NORMAL`, `_WARN` and `_CRITICAL`, which are also the numbers of `kern.memorystatus_vm_pressure_level`): the
/// worst of the ones that are set, and none where no flag that is known is.
#[cfg(any(target_os = "macos", any(test, test_support)))]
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
#[cfg(any(target_os = "macos", any(test, test_support)))]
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
#[cfg(any(target_os = "macos", any(test, test_support)))]
#[derive(Default)]
pub struct Hearers(Vec<crate::host::MemoryListener>);

#[cfg(any(target_os = "macos", any(test, test_support)))]
impl Hearers {
    #[cfg(target_os = "macos")]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    #[cfg(target_os = "macos")]
    pub fn add(&mut self, heard: crate::host::MemoryListener) {
        self.0.push(heard);
    }

    /// Passes the level to each that hears, and forgets the ones that said they are done.
    pub fn tell(&mut self, level: Pressure) {
        self.0.retain_mut(|hearer| hearer(level));
    }
}

/// The server reads the current level directly. Only the desktop host starts a source of changes.
pub fn listen(heard: impl FnMut(Pressure) -> bool + Send + 'static) -> bool {
    crate::host::listen_memory(Box::new(heard))
}

#[cfg(target_os = "macos")]
pub fn notice(flags: usize) -> Option<Pressure> {
    of_notice(flags, system::level())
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
}

/// The level that Windows's own report of its memory makes (`now` asks it there; the table of readings and levels is a test on every system).
#[cfg(any(windows, test))]
#[path = "windows_level.rs"]
mod windows_level;

#[cfg(test)]
#[path = "pressure_tests.rs"]
mod tests;
