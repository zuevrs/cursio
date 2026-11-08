//! What the clock and the CPU are asked in one place, so that the rest of the code does not say `localtime_r` or `clock_gettime` by itself:
//! how far the clock of this computer is from UTC at a moment (`utc_offset`), and the CPU time that a thread has used (`thread_cpu_ms`).
//!
//! On a Unix both are the C library's own calls, written as they were where they stood before. A Windows C runtime has no `tm_gmtoff`
//! in its `tm`, so the offset there is what `localtime_s` says the wall clock reads at the moment, less the moment itself (`wall_less_instant`),
//! and the CPU time of a thread is the kernel's own count of it (`GetThreadTimes`).

use std::time::{SystemTime, UNIX_EPOCH};

/// How many seconds the clock of this computer is ahead of UTC at a moment.
// A `long` is an `i64` where this is built, and the conversion is for the places where it is less.
#[cfg(unix)]
#[allow(clippy::useless_conversion)]
pub fn utc_offset(at: SystemTime) -> i64 {
    // The type of the call is left to it (`as _`): `time_t` is named by the C library, and on musl its name is one that is going to change.
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as _;
    // SAFETY: a plain call of the C library, which writes to memory of ours.
    unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut local).is_null() { 0 } else { i64::from(local.tm_gmtoff) }
    }
}

/// How many seconds the clock of this computer is ahead of UTC at a moment. The C runtime of Windows says what the wall clock reads at the
/// moment, in the zone of the computer and with its summer time, and the difference to the moment is the offset. A moment before 1970 is
/// asked as 1970 itself, as it is on a Unix, and one that the runtime cannot place (past the year 3000) is 0, as a Unix has it when its
/// call fails.
#[cfg(windows)]
pub fn utc_offset(at: SystemTime) -> i64 {
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as i64;
    let asked = secs as libc::time_t;
    // SAFETY: a plain call of the C runtime, which writes to memory of ours.
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_s(&mut local, &asked) != 0 {
            return 0;
        }
        local
    };
    wall_less_instant(
        secs,
        (i64::from(local.tm_year) + 1900, i64::from(local.tm_mon) + 1, i64::from(local.tm_mday)),
        (i64::from(local.tm_hour), i64::from(local.tm_min), i64::from(local.tm_sec)),
    )
}

/// How far a wall clock is ahead of UTC, when at the instant `secs` (seconds since 1970-01-01 00:00 UTC) it reads this date and this time of
/// day: the reading counted in seconds from 1970 as if it were UTC, less the instant.
#[cfg(any(windows, test))]
fn wall_less_instant(secs: i64, (year, month, day): (i64, i64, i64), (hour, minute, second): (i64, i64, i64)) -> i64 {
    crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600 + minute * 60 + second - secs
}

/// The CPU time that this thread has used so far, in milliseconds: what a frame costs when the machine is busy with other work, which
/// the clock on the wall counts as well.
#[cfg(all(unix, feature = "gui"))]
pub fn thread_cpu_ms() -> f64 {
    let mut at = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `at` is a timespec that the call fills in, and nothing else is read or written.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut at) };
    at.tv_sec as f64 * 1000.0 + at.tv_nsec as f64 / 1_000_000.0
}

/// The CPU time that this thread has used so far, in milliseconds: what a frame costs when the machine is busy with other work, which
/// the clock on the wall counts as well. Windows counts it in two parts, the time in the kernel and the time in the program, each as a
/// number of 100 nanoseconds, and the two together are what a Unix calls the CPU time of the thread.
#[cfg(all(windows, feature = "gui"))]
pub fn thread_cpu_ms() -> f64 {
    use std::ffi::c_void;

    /// A `FILETIME`: a count of 100 nanoseconds, in two halves.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadTimes(thread: *mut c_void, created: *mut FileTime, exited: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }

    let (mut created, mut exited, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
    // SAFETY: the handle of the calling thread is a pseudo handle that needs no closing, and the four times are memory of ours that the
    // call fills in.
    let read = unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) };
    if read == 0 {
        return 0.0;
    }
    let ticks = |time: FileTime| ((u64::from(time.high) << 32) | u64::from(time.low)) as f64;
    (ticks(kernel) + ticks(user)) / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_clock_ahead_of_utc_is_the_difference_between_what_it_reads_and_the_moment() {
        // 2023-11-14 22:13:20 UTC read three hours on, in Moscow.
        assert_eq!(wall_less_instant(1_700_000_000, (2023, 11, 15), (1, 13, 20)), 10_800);
        // The epoch itself, read at three in the morning of the same day.
        assert_eq!(wall_less_instant(0, (1970, 1, 1), (3, 0, 0)), 10_800);
    }

    #[test]
    fn a_wall_clock_behind_utc_reads_the_day_before_across_the_turn_of_a_year() {
        // 2025-01-01 00:00:00 UTC read at 16:00 on the last day of 2024, eight hours behind.
        assert_eq!(wall_less_instant(1_735_689_600, (2024, 12, 31), (16, 0, 0)), -28_800);
        // 2023-11-14 22:13:20 UTC read five hours behind, on the same day.
        assert_eq!(wall_less_instant(1_700_000_000, (2023, 11, 14), (17, 13, 20)), -18_000);
    }

    #[test]
    fn a_zone_of_a_half_hour_and_a_leap_day_come_out_whole() {
        // 2000-02-29 00:00:00 UTC read at 05:30 in India.
        assert_eq!(wall_less_instant(951_782_400, (2000, 2, 29), (5, 30, 0)), 19_800);
        // And a clock that agrees with UTC is 0, a minute and a second in.
        assert_eq!(wall_less_instant(951_782_461, (2000, 2, 29), (0, 1, 1)), 0);
    }

    #[test]
    fn the_offset_of_this_computer_is_a_whole_number_of_quarter_hours_and_never_a_day() {
        let offset = utc_offset(SystemTime::now());
        assert_eq!(offset % 900, 0, "{offset}");
        assert!(offset.abs() < 15 * 3600, "{offset}");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn the_cpu_time_of_a_thread_goes_up_while_it_works() {
        let before = thread_cpu_ms();
        // The thread works until its own clock has moved (Windows moves it every 15 milliseconds or so); the deadline only ends a hang.
        let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
        let mut sum = 0_u64;
        loop {
            sum = sum.wrapping_add(std::hint::black_box(1));
            if thread_cpu_ms() > before || std::time::Instant::now() >= until {
                break;
            }
        }
        assert!(sum > 0);
        assert!(thread_cpu_ms() > before, "a thread that worked used some CPU");
    }
}
