//! Giving memory that is free back to the system.

/// Asks the allocator to return what it holds free. A program that has let
/// go of many megabytes does not look any smaller until it does: the
/// allocator keeps what it was handed, for the next time it is asked.
pub fn give_back() {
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
