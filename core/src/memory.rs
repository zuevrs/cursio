//! Giving memory that is free back to the system, and hearing the system say that it is short of it.

/// What the system says of how short it is of memory, and what is let go of at each level (`pressure.rs`).
pub mod pressure;

/// Asks the allocator to return what it holds free. A program that has let
/// go of many megabytes does not look any smaller until it does: the
/// allocator keeps what it was handed, for the next time it is asked.
pub fn give_back() {
    #[cfg(any(test, test_support))]
    GIVEN_BACK.with(|given| given.set(given.get() + 1));
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means every zone, and a goal of zero means as
        // much as can be had; the call takes nothing else.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: takes only how much to keep at the top of the heap.
        unsafe {
            libc::malloc_trim(0);
        }
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times the thread that runs a test has asked for the allocator's free memory back, for the test to read (`given_back`).
    static GIVEN_BACK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the thread of this test has called `give_back`: a window test reads what its own calls did.
#[cfg(all(any(test, test_support), feature = "gui"))]
pub fn given_back() -> usize {
    GIVEN_BACK.with(std::cell::Cell::get)
}

/// A program that has just let go of a lot (a tab was closed, a Thread was replaced, a pane of the standing server was closed) does not look smaller until the allocator is asked for
/// its free pages (`give_back`): what the pane held was freed a piece at a time, and the pieces stay with the process. Asking each time something goes would be a call for every one
/// of a burst of closes, so it is asked once the going has stopped for `QUIET`, and never later than `AT_MOST` after the first thing that went, however steadily more goes.
#[derive(Debug, Default)]
pub struct GiveBackSoon {
    /// When the first of what went was seen, and when the last was: none while nothing has gone since the allocator was asked.
    went: Option<(std::time::Instant, std::time::Instant)>,
}

impl GiveBackSoon {
    /// How long nothing may go before the allocator is asked.
    pub const QUIET: std::time::Duration = std::time::Duration::from_secs(10);
    /// How long the asking may be put off while things keep going.
    pub const AT_MOST: std::time::Duration = std::time::Duration::from_secs(60);

    /// Something that held memory has gone, as of `now`.
    pub fn something_went(&mut self, now: std::time::Instant) {
        let first = self.went.map_or(now, |(first, _)| first);
        self.went = Some((first, now));
    }

    /// Whether the allocator is to be asked now; true once for each run of goings, and the run is over then.
    pub fn is_due(&mut self, now: std::time::Instant) -> bool {
        let Some((first, last)) = self.went else { return false };
        let due = now.saturating_duration_since(last) >= Self::QUIET || now.saturating_duration_since(first) >= Self::AT_MOST;
        if due {
            self.went = None;
        }
        due
    }
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
