//! What Windows says of its memory, made into the three levels that a Mac says (`pressure.rs`).
//!
//! A Mac names its trouble in one word. Windows gives two things to read instead, both documented calls that any program may make: `GlobalMemoryStatusEx` says how much of the physical
//! memory and of the commit limit (what programs may promise to use, in memory and in the page file) is not spoken for, and a notification that the system makes on request
//! (`CreateMemoryResourceNotification`, of the low-memory kind) says when the available physical memory has run down to the system's own floor, which the documentation puts at a few tens
//! of megabytes. The calls are declared here by hand, as `loadmeter` declares what it takes of the system: no crate for three calls.
//!
//! The level is the worst that either says, and the same three levels get the same answer on both systems (`Pressure::answer`):
//! - `Critical`: the system's own notice is set, or what is left of the physical memory or of the commit limit is under 3 percent of it and under 256 MiB. A program that asks for more is
//!   about to be refused, or the system is writing out what it holds all the time.
//! - `Warn`: what is left of either is under 10 percent of it and under 1 GiB. What a program can build again is better let go of now than after the system has begun to write it out.
//! - `Normal`: otherwise, and where the system cannot be asked.
//!
//! Each floor is the smaller of its percent and its bytes, so that a computer with little memory is judged by its share and one with a great deal by what it has (a tenth of 128 GiB is room).
//!
//! The ladder is a pure function of a `Reading` (`level_of`), so that the table of readings and levels is the same test on every system; only the reading of the real one is Windows'.

use super::Pressure;

/// A mebibyte.
const MIB: u64 = 1 << 20;

/// How little must be left of a kind of memory for it to count as short: under `percent` of the whole, or under `at_most` bytes, whichever is less. A small computer is judged by its
/// share and a large one by its bytes (a tenth of 128 GiB is 12.8 GiB, which is room).
#[derive(Clone, Copy)]
struct Floor {
    percent: u64,
    at_most: u64,
}

/// Under this the first word of trouble is said (`Pressure::Warn`).
const WARN_UNDER: Floor = Floor { percent: 10, at_most: 1024 * MIB };

/// Under this the last word of trouble is said (`Pressure::Critical`).
const CRITICAL_UNDER: Floor = Floor { percent: 3, at_most: 256 * MIB };

/// How much there is of one kind of memory, in bytes, and how much of it is not spoken for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Room {
    total: u64,
    left: u64,
}

impl Room {
    /// Whether what is left is under `floor`. A kind of memory that the system does not give (a total of nothing) is never short, and a left that is more than the total is not either.
    fn is_under(self, floor: Floor) -> bool {
        if self.total == 0 {
            return false;
        }
        let share = self.total / 100 * floor.percent;
        self.left < share.min(floor.at_most)
    }
}

/// What the system says of its memory at one moment, as far as the ladder reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reading {
    /// The physical memory: what is left is what can be given to a program at once, the standby, free and zeroed pages (`ullAvailPhys`).
    physical: Room,
    /// The commit limit: what is left is what this program may still promise to use, and a request past it is refused (`ullAvailPageFile`, of the limit that `ullTotalPageFile` says).
    commit: Room,
    /// The system's own notice that the available physical memory is low.
    low: bool,
}

/// The level that a reading means: the worst that any of its parts says.
fn level_of(reading: Reading) -> Pressure {
    let rooms = [reading.physical, reading.commit];
    if reading.low || rooms.iter().any(|room| room.is_under(CRITICAL_UNDER)) {
        Pressure::Critical
    } else if rooms.iter().any(|room| room.is_under(WARN_UNDER)) {
        Pressure::Warn
    } else {
        Pressure::Normal
    }
}

/// The level the system is at now. None where it cannot be asked: a program that cannot tell lets go of nothing it would not let go of anyway.
#[cfg(windows)]
pub(super) fn level() -> Option<Pressure> {
    system::reading().map(level_of)
}

/// The calls of the system.
#[cfg(windows)]
mod system {
    use super::{Reading, Room};
    use std::ffi::c_void;
    use std::sync::OnceLock;

    /// A `MEMORYSTATUSEX`: the call fills all of it, and the numbers of two kinds of memory are read.
    #[repr(C)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total_physical: u64,
        available_physical: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended: u64,
    }

    /// `LowMemoryResourceNotification`, the first of the two kinds of `MEMORY_RESOURCE_NOTIFICATION_TYPE` (the other says that memory is plentiful).
    const LOW_MEMORY_RESOURCE_NOTIFICATION: i32 = 0;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        fn CreateMemoryResourceNotification(kind: i32) -> *mut c_void;
        fn QueryMemoryResourceNotification(handle: *mut c_void, state: *mut i32) -> i32;
    }

    /// The system's notice that the available memory is low, made once for the process and never let go of, as a handle that is asked every few seconds: zero where the system would not
    /// make it.
    fn low_memory_notice() -> *mut c_void {
        static NOTICE: OnceLock<usize> = OnceLock::new();
        // SAFETY: the call takes a kind and gives back a handle or null; nothing is given to the system to keep.
        *NOTICE.get_or_init(|| unsafe { CreateMemoryResourceNotification(LOW_MEMORY_RESOURCE_NOTIFICATION) } as usize) as *mut c_void
    }

    /// Whether the system says that its available memory is low. None where the notice cannot be had or asked.
    pub(super) fn is_low() -> Option<bool> {
        let notice = low_memory_notice();
        if notice.is_null() {
            return None;
        }
        let mut state = 0;
        // SAFETY: `notice` is a notification that the system made and that this program never closes, and the call writes one `BOOL` into `state`.
        let told = unsafe { QueryMemoryResourceNotification(notice, &mut state) };
        (told != 0).then_some(state != 0)
    }

    /// What the system says of its memory now. None where `GlobalMemoryStatusEx` fails; a notice that cannot be asked is taken as not set.
    pub(super) fn reading() -> Option<Reading> {
        let mut status = MemoryStatus {
            length: size_of::<MemoryStatus>() as u32,
            load: 0,
            total_physical: 0,
            available_physical: 0,
            total_page_file: 0,
            available_page_file: 0,
            total_virtual: 0,
            available_virtual: 0,
            available_extended: 0,
        };
        // SAFETY: `status` is whole and has its length in it, as the call asks.
        if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
            return None;
        }
        Some(Reading {
            physical: Room { total: status.total_physical, left: status.available_physical },
            commit: Room { total: status.total_page_file, left: status.available_page_file },
            low: is_low().unwrap_or(false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reading of a computer with `physical` MiB of memory and a commit limit of `commit` MiB, of which `physical_left` and `commit_left` MiB are not spoken for.
    fn reading(physical: u64, physical_left: u64, commit: u64, commit_left: u64, low: bool) -> Reading {
        Reading {
            physical: Room { total: physical * MIB, left: physical_left * MIB },
            commit: Room { total: commit * MIB, left: commit_left * MIB },
            low,
        }
    }

    #[test]
    fn a_table_of_readings_gives_the_level_of_each() {
        // (what the computer is and has, its reading, the level)
        let table = [
            ("8 GiB with half of it left", reading(8192, 4096, 12288, 9000, false), Pressure::Normal),
            ("8 GiB: a tenth is 819 MiB, so 900 left is room", reading(8192, 900, 12288, 9000, false), Pressure::Normal),
            ("8 GiB with 800 MiB left is short by its share", reading(8192, 800, 12288, 9000, false), Pressure::Warn),
            ("8 GiB: 3 percent is 245 MiB, so 260 left is still only the first word of trouble", reading(8192, 260, 12288, 9000, false), Pressure::Warn),
            ("8 GiB with 240 MiB left is as short as it gets", reading(8192, 240, 12288, 9000, false), Pressure::Critical),
            ("16 GiB: a tenth is 1.6 GiB, but the most that counts is 1 GiB, so 1100 MiB left is room", reading(16384, 1100, 20000, 15000, false), Pressure::Normal),
            ("16 GiB with exactly 1 GiB left is not under it", reading(16384, 1024, 20000, 15000, false), Pressure::Normal),
            ("16 GiB with a mebibyte less than 1 GiB left", reading(16384, 1023, 20000, 15000, false), Pressure::Warn),
            ("16 GiB with 300 MiB left is over the last floor", reading(16384, 300, 20000, 15000, false), Pressure::Warn),
            ("16 GiB with 255 MiB left", reading(16384, 255, 20000, 15000, false), Pressure::Critical),
            ("128 GiB with 12 GiB left, which is under a tenth and is room all the same", reading(131_072, 12_288, 150_000, 100_000, false), Pressure::Normal),
            ("128 GiB with 1000 MiB left", reading(131_072, 1000, 150_000, 100_000, false), Pressure::Warn),
            ("128 GiB with 200 MiB left", reading(131_072, 200, 150_000, 100_000, false), Pressure::Critical),
            ("room everywhere, and the system says its memory is low", reading(16384, 8000, 20000, 15000, true), Pressure::Critical),
            ("memory to spare, and the commit limit has 900 MiB left", reading(16384, 8000, 20000, 900, false), Pressure::Warn),
            ("memory to spare, and the commit limit has 200 MiB left", reading(16384, 8000, 20000, 200, false), Pressure::Critical),
            ("the worse of the two stands: memory is short, the commit limit is nearly gone", reading(16384, 900, 20000, 100, false), Pressure::Critical),
            ("the worse of the two stands: the notice is set and memory is only short", reading(16384, 900, 20000, 15000, true), Pressure::Critical),
        ];
        for (what, reading, level) in table {
            assert_eq!(level_of(reading), level, "{what}: {reading:?}");
        }
    }

    #[test]
    fn what_the_system_does_not_say_is_room() {
        assert_eq!(level_of(Reading::default()), Pressure::Normal, "no number at all: nothing is short, and nothing is divided by nothing");
        assert_eq!(level_of(reading(0, 0, 20000, 15000, false)), Pressure::Normal, "no total for the memory says nothing of what is left of it");
        assert_eq!(level_of(reading(16384, 8000, 0, 0, false)), Pressure::Normal, "no commit limit says nothing of what is left of it");
        assert_eq!(level_of(reading(16384, 20000, 20000, 25000, false)), Pressure::Normal, "a left that is more than the whole is not short");
    }

    #[test]
    fn the_less_is_left_the_higher_the_level_and_never_the_other_way() {
        let mut last = Pressure::Critical;
        let mut seen = Vec::new();
        for left in (0..=16384).step_by(16) {
            let level = level_of(reading(16384, left, 20000, 15000, false));
            assert!(level <= last, "{left} MiB left says {level:?} after a smaller {last:?}: more room never makes the level worse");
            if seen.last() != Some(&level) {
                seen.push(level);
            }
            last = level;
        }
        assert_eq!(seen, [Pressure::Critical, Pressure::Warn, Pressure::Normal], "from no room to all of it the level goes through each word once");
        // The commit limit steps the same way when the memory stays as it is.
        let mut last = Pressure::Critical;
        for left in (0..=20000).step_by(16) {
            let level = level_of(reading(16384, 8000, 20000, left, false));
            assert!(level <= last, "{left} MiB of the commit limit left says {level:?} after a smaller {last:?}");
            last = level;
        }
    }

    #[test]
    fn a_reading_is_answered_by_the_one_table_of_what_is_let_go_of_at_each_level() {
        // From the reading to what a window lets go of: the same `Answer` that a Mac's word of the same level gets, from the one table (`Pressure::answer`).
        let room = level_of(reading(16384, 8000, 20000, 15000, false)).answer();
        assert_eq!(room, Pressure::Normal.answer());
        assert!(!room.lighten_hidden && room.pages_hidden_for.is_none() && room.agents_quiet_for.is_none(), "with room nothing is let go of");
        let short = level_of(reading(16384, 900, 20000, 15000, false)).answer();
        assert_eq!(short, Pressure::Warn.answer());
        assert!(short.lighten_hidden && short.agents_quiet_for.is_none(), "the first word lets go of what is out of view and no agent sleeps for it");
        let shortest = level_of(reading(16384, 100, 20000, 15000, false)).answer();
        assert_eq!(shortest, Pressure::Critical.answer());
        assert!(shortest.lighten_hidden && shortest.agents_quiet_for.is_some(), "the last word puts a Thread that has been quiet to sleep");
    }

    #[cfg(windows)]
    #[test]
    fn the_system_is_asked_how_its_memory_stands() {
        // What the level is depends on the machine that runs the test. What is checked is that the calls are made as the system asks (a wrong layout of the structure would give nothing, or
        // numbers that cannot be) and that the call comes back with one of the three.
        let reading = system::reading().expect("the system says how its memory stands");
        assert!(reading.physical.total > 0 && reading.physical.left <= reading.physical.total, "{reading:?}");
        assert!(reading.commit.total > 0, "{reading:?}");
        assert!(system::is_low().is_some(), "the system makes its notice of low memory and says whether it is set: {reading:?}");
        assert!(matches!(level(), Some(Pressure::Normal | Pressure::Warn | Pressure::Critical)));
    }
}
