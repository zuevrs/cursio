//! CPU, memory, and disk meters for this computer and for reached computers.
//!
//! Each reading holds percentages (`0.0..=100.0`) and a Unix timestamp in seconds. CPU is a delta between two cumulative
//! tick counters, so the first reading of a fresh sampler has `cpu: None` ("Waiting for metrics") and subsequent
//! readings carry the delta percentage.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
#[cfg(all(not(test), unix))]
use std::ffi::CString;
#[cfg(all(not(test), unix))]
use std::os::unix::ffi::OsStrExt as _;
#[cfg(any(not(test), windows))]
use std::path::Path;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many readings are kept in memory per computer for its spark bars.
pub const RING_LEN: usize = 10;

/// How old a reading may be (in seconds) before its line says `"Stale reading"`.
pub const STALE_AFTER_SECS: i64 = 12;

/// Percentage of a meter from which its spark bars and value use the warning tone.
pub const WARN_FROM_PERCENT: f32 = 90.0;

/// One snapshot of a computer's load, in percentages (`0.0..=100.0`) and Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<f32>,
    pub memory: f32,
    pub disk: f32,
    pub at: i64,
}

/// Cumulative CPU ticks across all cores: `busy` (user + nice + system + irq + softirq + steal) and `total` (`busy` + idle + iowait).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    pub busy: u64,
    pub total: u64,
}

/// Percentage of CPU busy ticks between `before` and `now`.
/// Returns `None` when counters did not move, went backwards, or either total is zero.
pub fn cpu_percent(before: Ticks, now: Ticks) -> Option<f32> {
    if before.total == 0 || now.total == 0 || now.total <= before.total || now.busy < before.busy {
        return None;
    }
    let delta_total = now.total - before.total;
    let delta_busy = (now.busy - before.busy).min(delta_total);
    Some(((delta_busy as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

/// Percentage of memory used from Linux `/proc/meminfo` text.
/// Uses `1 - MemAvailable / MemTotal` when `MemAvailable` is present, falls back to
/// `MemFree + Buffers + Cached + SReclaimable - Shmem` when `MemAvailable` is absent, and returns `None` on garbage or zero total.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub fn memory_used_percent(meminfo: &str) -> Option<f32> {
    let mut total: Option<u64> = None;
    let mut available: Option<u64> = None;
    let mut free: Option<u64> = None;
    let mut buffers: u64 = 0;
    let mut cached: u64 = 0;
    let mut sreclaimable: u64 = 0;
    let mut shmem: u64 = 0;

    for line in meminfo.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let Some(val) = rest.split_whitespace().next().and_then(|tok| tok.parse::<u64>().ok()) else {
            continue;
        };
        match key.trim() {
            "MemTotal" => total = Some(val),
            "MemAvailable" => available = Some(val),
            "MemFree" => free = Some(val),
            "Buffers" => buffers = val,
            "Cached" => cached = val,
            "SReclaimable" => sreclaimable = val,
            "Shmem" => shmem = val,
            _ => {}
        }
    }

    let total = total.filter(|t| *t > 0)?;
    let avail = match available {
        Some(avail) => avail.min(total),
        None => {
            let free = free?;
            free.saturating_add(buffers)
                .saturating_add(cached)
                .saturating_add(sreclaimable)
                .saturating_sub(shmem)
                .min(total)
        }
    };
    let used = total.saturating_sub(avail);
    Some(((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

/// Percentage of memory used on macOS matching Activity Monitor's "Memory Used" figure:
/// Activity Monitor adds App Memory (`internal_page_count - purgeable_count`, because `internal_page_count` includes
/// purgeable pages that the kernel can reclaim without paging), Wired Memory (`wire_count`, kernel and locked pages
/// that cannot be paged out), and Compressed (`compressor_page_count`, pages occupied by the VM compressor),
/// multiplied by `vm_page_size` and divided by `hw.memsize`.
#[cfg(any(target_os = "macos", test))]
pub fn macos_memory_used_percent(
    internal_pages: u64,
    purgeable_pages: u64,
    wired_pages: u64,
    compressed_pages: u64,
    page_size: u64,
    total_bytes: u64,
) -> Option<f32> {
    if page_size == 0 || total_bytes == 0 {
        return None;
    }
    let app_pages = internal_pages.saturating_sub(purgeable_pages);
    let used_pages = app_pages.saturating_add(wired_pages).saturating_add(compressed_pages);
    let used_bytes = used_pages.saturating_mul(page_size).min(total_bytes);
    Some(((used_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

/// Parses cumulative `Ticks` from the aggregate `cpu ` line of Linux `/proc/stat`.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub fn proc_stat_ticks(stat: &str) -> Option<Ticks> {
    let line = stat
        .lines()
        .find(|line| line.starts_with("cpu ") || line.starts_with("cpu\t"))?;
    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .map(|s| s.parse::<u64>().ok())
        .collect::<Option<Vec<u64>>>()?;
    if nums.len() < 4 {
        return None;
    }
    let user = *nums.first().unwrap_or(&0);
    let nice = *nums.get(1).unwrap_or(&0);
    let system = *nums.get(2).unwrap_or(&0);
    let idle = *nums.get(3).unwrap_or(&0);
    let iowait = *nums.get(4).unwrap_or(&0);
    let irq = *nums.get(5).unwrap_or(&0);
    let softirq = *nums.get(6).unwrap_or(&0);
    let steal = *nums.get(7).unwrap_or(&0);
    let busy = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    let total = busy.saturating_add(idle).saturating_add(iowait);
    if total == 0 {
        return None;
    }
    Some(Ticks { busy, total })
}

/// Percentage of a volume used from its `statvfs` block counts (`1 - f_bavail / f_blocks`), or from the sizes that Windows gives for a volume and for the memory.
#[cfg(any(unix, windows, test))]
pub fn disk_used_percent(blocks: u64, available: u64) -> Option<f32> {
    if blocks == 0 {
        return None;
    }
    let avail = available.min(blocks);
    let used = blocks.saturating_sub(avail);
    Some(((used as f64 / blocks as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

/// The ticks of Windows: the kernel time that `GetSystemTimes` gives holds the idle time too, so what the processors did is user plus kernel less idle, over all that they could
/// have done, user plus kernel. A counter read a moment after the others can show more idle than the rest: never a busy time below nothing.
#[cfg(any(windows, test))]
pub fn windows_ticks(idle: u64, kernel: u64, user: u64) -> Ticks {
    let total = kernel.saturating_add(user);
    Ticks { busy: total.saturating_sub(idle), total }
}

/// Percentage of the volume containing `path` that is used (`statvfs`).
#[cfg(all(not(test), unix))]
pub fn disk_percent(path: &Path) -> Option<f32> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid NUL-terminated path and `vfs` points to writable `statvfs` storage.
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut vfs) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    disk_used_percent(vfs.f_blocks as u64, vfs.f_bavail as u64)
}

/// Percentage of the volume containing `path` that is used (`GetDiskFreeSpaceExW`).
#[cfg(windows)]
pub fn disk_percent(path: &Path) -> Option<f32> {
    windows_counters::disk(path)
}

/// The counters of Windows, the three calls that the other systems make with `host_statistics`, `/proc` and `statvfs`: `GetSystemTimes`, `GlobalMemoryStatusEx` and
/// `GetDiskFreeSpaceExW`, declared here by hand as the rest of the program declares what it takes of the system (no crate for three calls).
#[cfg(windows)]
mod windows_counters {
    use super::{Ticks, disk_used_percent, windows_ticks};
    use std::path::Path;

    /// A `FILETIME`: a count of 100 ns in two halves.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn count(self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    /// A `MEMORYSTATUSEX`.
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

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        fn GetDiskFreeSpaceExW(directory: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }

    /// The counters of all the processors, as `Ticks`.
    pub fn ticks() -> Option<Ticks> {
        let (mut idle, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default());
        // SAFETY: three writable counters of the size that the call writes.
        let told = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        (told != 0).then(|| windows_ticks(idle.count(), kernel.count(), user.count()))
    }

    /// The share of the physical memory that is in use, the available part being what the system can give a program at once (the standby lists too), as Linux's `MemAvailable` is.
    pub fn memory() -> Option<f32> {
        let mut status = MemoryStatus {
            length: std::mem::size_of::<MemoryStatus>() as u32,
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
        let told = unsafe { GlobalMemoryStatusEx(&mut status) };
        if told == 0 {
            return None;
        }
        disk_used_percent(status.total_physical, status.available_physical)
    }

    /// The share of the volume that holds `path` that is used, of what this person may use (a quota is not counted as free space).
    pub fn disk(path: &Path) -> Option<f32> {
        use std::os::windows::ffi::OsStrExt as _;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let (mut available, mut total, mut free) = (0u64, 0u64, 0u64);
        // SAFETY: `wide` ends in a NUL and lives for the call; the three numbers are writable.
        let told = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) };
        if told == 0 {
            return None;
        }
        disk_used_percent(total, available)
    }
}

/// Where a sampler gets raw counters from. Real implementations read the kernel; tests use `FakeSource`.
pub trait Source: Send {
    fn ticks(&mut self) -> Option<Ticks>;
    fn memory(&mut self) -> Option<f32>;
    fn disk(&mut self) -> Option<f32>;
    /// Optional timestamp override (Unix seconds) used by the offscreen/test file seam.
    fn at_override(&mut self, _now: i64) -> Option<i64> {
        None
    }
}

/// Whether this run names a file of made-up load (`CURSIO_FAKE_LOAD_LOCAL_FILE` for this computer, `CURSIO_FAKE_LOAD_FILE` for every place): how a script chooses the load that the
/// meters of Settings and the chip over a Thread's field (`pressure.rs`) read, which a person's Mac cannot be made to have on the hour.
#[cfg(feature = "gui")]
pub fn made_up() -> bool {
    std::env::var_os("CURSIO_FAKE_LOAD_LOCAL_FILE").is_some() || std::env::var_os("CURSIO_FAKE_LOAD_FILE").is_some()
}

/// Stateful sampler that remembers the previous `Ticks` so the second and later samples carry a CPU delta.
pub struct Sampler {
    source: Box<dyn Source>,
    prev: Option<Ticks>,
}

impl Sampler {
    pub fn new(source: Box<dyn Source>) -> Self {
        Self { source, prev: None }
    }

    /// Creates a sampler for this computer. In unit tests, never reads the real machine.
    pub fn here() -> Self {
        #[cfg(any(test, feature = "offscreen"))]
        if let Some(path) = std::env::var_os("CURSIO_FAKE_LOAD_LOCAL_FILE").or_else(|| std::env::var_os("CURSIO_FAKE_LOAD_FILE")) {
            return Self::new(Box::new(FileSource::new(PathBuf::from(path))));
        }
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            return Self::new(Box::new(FakeSource::steady()));
        }
        #[cfg(test)]
        {
            Self::new(Box::new(FakeSource::steady()))
        }
        #[cfg(not(test))]
        {
            Self::new(Box::new(RealSource::new()))
        }
    }

    /// Creates a sampler for `cursio --far`. In unit tests, never reads the real machine.
    pub fn far() -> Self {
        #[cfg(any(test, feature = "offscreen"))]
        if let Some(path) = std::env::var_os("CURSIO_FAKE_LOAD_FILE") {
            return Self::new(Box::new(FileSource::new(PathBuf::from(path))));
        }
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            return Self::new(Box::new(FakeSource::steady()));
        }
        #[cfg(test)]
        {
            Self::new(Box::new(FakeSource::steady()))
        }
        #[cfg(not(test))]
        {
            Self::new(Box::new(RealSource::new()))
        }
    }

    /// Takes one reading at `now` (Unix seconds).
    pub fn sample_at(&mut self, now: i64) -> Option<Reading> {
        let ticks = self.source.ticks()?;
        let memory = self.source.memory()?;
        let disk = self.source.disk()?;
        let at = self.source.at_override(now).unwrap_or(now);
        let cpu = self.prev.and_then(|before| cpu_percent(before, ticks));
        self.prev = Some(ticks);
        Some(Reading { cpu, memory, disk, at })
    }

    /// Takes one reading at the current Unix clock.
    pub fn sample(&mut self) -> Option<Reading> {
        self.sample_at(now_unix())
    }
}

/// The state word shown at the right of a computer's meter line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeterState {
    Live(String),
    Waiting,
    Stale,
    Offline,
    Update,
}

impl MeterState {
    pub fn words(&self) -> String {
        match self {
            MeterState::Live(clock) => format!("Live {clock}"),
            MeterState::Waiting => "Waiting for metrics".to_string(),
            MeterState::Stale => "Stale reading".to_string(),
            MeterState::Offline => "Computer offline".to_string(),
            MeterState::Update => "Update Cursio there for meters".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    Offline,
    Update,
}

/// In-memory ring of the last 10 readings for one computer, plus whether the computer is offline or needs an update.
#[derive(Clone, Debug, Default)]
pub struct Ring {
    readings: VecDeque<Reading>,
    fault: Option<Fault>,
}

impl Ring {
    // The page gets its rings with `or_default` and fills them with `push`; a ring made with `new` is for a scripted picture and for tests.
    #[cfg(any(test, feature = "offscreen"))]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, reading: Reading) {
        self.fault = None;
        if self.readings.len() >= RING_LEN {
            self.readings.pop_front();
        }
        self.readings.push_back(reading);
    }

    pub fn mark_offline(&mut self) {
        self.fault = Some(Fault::Offline);
    }

    pub fn mark_update(&mut self) {
        self.fault = Some(Fault::Update);
    }

    pub fn readings(&self) -> &VecDeque<Reading> {
        &self.readings
    }

    pub fn latest(&self) -> Option<&Reading> {
        self.readings.back()
    }

    /// The state word for this computer at `now` (Unix seconds).
    pub fn state_at(&self, now: i64) -> MeterState {
        match self.fault {
            Some(Fault::Offline) => return MeterState::Offline,
            Some(Fault::Update) => return MeterState::Update,
            None => {}
        }
        let Some(latest) = self.readings.back() else {
            return MeterState::Waiting;
        };
        if latest.cpu.is_none() {
            return MeterState::Waiting;
        }
        if now.saturating_sub(latest.at) > STALE_AFTER_SECS {
            return MeterState::Stale;
        }
        MeterState::Live(clock_hms(latest.at))
    }
}

/// Formats Unix seconds as `HH:MM:SS` in local time (or UTC for small/test timestamps and deterministic golden runs).
pub fn clock_hms(at: i64) -> String {
    let secs = at + clock_offset(at);
    let day = secs.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, (day % 3600) / 60, day % 60)
}

#[cfg(test)]
fn clock_offset(_at: i64) -> i64 {
    0
}

#[cfg(all(not(test), unix))]
fn clock_offset(at: i64) -> i64 {
    #[cfg(feature = "offscreen")]
    if crate::widgets::deterministic_clock() {
        return 0;
    }
    if (0..86_400).contains(&at) {
        return 0;
    }
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    // On musl `libc::time_t` is marked deprecated (its width is going to change); the cast is still the type `localtime_r` takes.
    #[allow(deprecated)]
    let secs = at as libc::time_t;
    // SAFETY: `localtime_r` is thread-safe and writes into `local`.
    if unsafe { libc::localtime_r(&secs, &mut local) }.is_null() {
        0
    } else {
        local.tm_gmtoff as i64
    }
}

/// The local time of Windows is the clock of the computer with its summer time (`os_time::utc_offset`): a reading at `at` is told as that clock tells it. The time
/// of a reading is what another computer said, and a clock of Windows ends long before the numbers do (`SystemTime` panics where it is added to past its end): a
/// time that it cannot hold is told as it is, in UTC.
#[cfg(windows)]
fn windows_clock_offset(at: i64) -> i64 {
    match UNIX_EPOCH.checked_add(std::time::Duration::from_secs(at.max(0) as u64)) {
        Some(time) => crate::os_time::utc_offset(time),
        None => 0,
    }
}

#[cfg(all(not(test), windows))]
fn clock_offset(at: i64) -> i64 {
    #[cfg(feature = "offscreen")]
    if crate::widgets::deterministic_clock() {
        return 0;
    }
    if (0..86_400).contains(&at) {
        return 0;
    }
    windows_clock_offset(at)
}

/// Current Unix timestamp in seconds (fixed to `12:58:47` when `deterministic_clock()` is active).
pub fn now_unix() -> i64 {
    #[cfg(feature = "offscreen")]
    if crate::widgets::deterministic_clock() {
        return 12 * 3600 + 58 * 60 + 47;
    }
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Fake `Source` for unit and window tests; never touches the real machine.
#[cfg(any(test, feature = "offscreen"))]
pub struct FakeSource {
    steps: VecDeque<(Ticks, f32, f32)>,
    current: (Ticks, f32, f32),
}

#[cfg(any(test, feature = "offscreen"))]
impl FakeSource {
    pub fn new(steps: impl IntoIterator<Item = (Ticks, f32, f32)>) -> Self {
        let steps: VecDeque<_> = steps.into_iter().collect();
        let current = steps.front().copied().unwrap_or((Ticks { busy: 100, total: 400 }, 50.0, 60.0));
        Self { steps, current }
    }

    pub fn steady() -> Self {
        let mut steps = VecDeque::new();
        for i in 0..32_u64 {
            steps.push_back((Ticks { busy: 100 + i * 24, total: 400 + i * 100 }, 58.0, 64.0));
        }
        Self::new(steps)
    }
}

#[cfg(any(test, feature = "offscreen"))]
impl Source for FakeSource {
    fn ticks(&mut self) -> Option<Ticks> {
        if let Some(next) = self.steps.pop_front() {
            self.current = next;
        } else {
            self.current.0.busy += 24;
            self.current.0.total += 100;
        }
        Some(self.current.0)
    }

    fn memory(&mut self) -> Option<f32> {
        Some(self.current.1)
    }

    fn disk(&mut self) -> Option<f32> {
        Some(self.current.2)
    }
}

/// Offscreen/test seam that reads `busy total memory disk [age_secs]` from a file rewritten between renders.
#[cfg(any(test, feature = "offscreen"))]
pub struct FileSource {
    path: PathBuf,
    last_age: Option<i64>,
}

#[cfg(any(test, feature = "offscreen"))]
impl FileSource {
    pub fn new(path: PathBuf) -> Self {
        Self { path, last_age: None }
    }

    fn read_line(&mut self) -> Option<(Ticks, f32, f32)> {
        let text = std::fs::read_to_string(&self.path).ok()?;
        let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
        let mut parts = line.split_whitespace();
        let busy: u64 = parts.next()?.parse().ok()?;
        let total: u64 = parts.next()?.parse().ok()?;
        let memory: f32 = parts.next()?.parse().ok()?;
        let disk: f32 = parts.next()?.parse().ok()?;
        self.last_age = parts.next().and_then(|s| s.parse::<i64>().ok());
        Some((Ticks { busy, total }, memory, disk))
    }
}

#[cfg(any(test, feature = "offscreen"))]
impl Source for FileSource {
    fn ticks(&mut self) -> Option<Ticks> {
        self.read_line().map(|(ticks, _, _)| ticks)
    }

    fn memory(&mut self) -> Option<f32> {
        self.read_line().map(|(_, memory, _)| memory)
    }

    fn disk(&mut self) -> Option<f32> {
        self.read_line().map(|(_, _, disk)| disk)
    }

    fn at_override(&mut self, now: i64) -> Option<i64> {
        self.last_age.map(|age| now - age)
    }
}

/// Real kernel source for macOS (`host_statistics`, `host_statistics64`, `sysctl`, `statvfs`), Linux (`/proc`, `statvfs`) and Windows (`GetSystemTimes`, `GlobalMemoryStatusEx`, `GetDiskFreeSpaceExW`).
#[cfg(any(not(test), windows))]
pub struct RealSource {
    home: PathBuf,
}

#[cfg(any(not(test), windows))]
impl RealSource {
    pub fn new() -> Self {
        let home = crate::procinfo::home().unwrap_or_else(|| PathBuf::from("/"));
        Self { home }
    }
}

#[cfg(all(not(test), target_os = "macos"))]
impl Source for RealSource {
    fn ticks(&mut self) -> Option<Ticks> {
        const HOST_CPU_LOAD_INFO: libc::integer_t = 3;
        const HOST_CPU_LOAD_INFO_COUNT: libc::mach_msg_type_number_t = 4;
        #[repr(C)]
        struct HostCpuLoadInfo {
            cpu_ticks: [u32; 4],
        }
        unsafe extern "C" {
            fn mach_host_self() -> libc::mach_port_t;
            fn host_statistics(
                host_priv: libc::mach_port_t,
                flavor: libc::integer_t,
                host_info_out: *mut libc::integer_t,
                host_info_outCnt: *mut libc::mach_msg_type_number_t,
            ) -> libc::kern_return_t;
        }
        let mut info = HostCpuLoadInfo { cpu_ticks: [0; 4] };
        let mut count = HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: `mach_host_self` returns the host port and `info` has room for 4 `integer_t` words.
        let kr = unsafe {
            host_statistics(
                mach_host_self(),
                HOST_CPU_LOAD_INFO,
                (&raw mut info).cast::<libc::integer_t>(),
                &mut count,
            )
        };
        if kr != libc::KERN_SUCCESS {
            return None;
        }
        let user = u64::from(info.cpu_ticks[libc::CPU_STATE_USER as usize]);
        let system = u64::from(info.cpu_ticks[libc::CPU_STATE_SYSTEM as usize]);
        let idle = u64::from(info.cpu_ticks[libc::CPU_STATE_IDLE as usize]);
        let nice = u64::from(info.cpu_ticks[libc::CPU_STATE_NICE as usize]);
        let busy = user + system + nice;
        Some(Ticks { busy, total: busy + idle })
    }

    fn memory(&mut self) -> Option<f32> {
        unsafe extern "C" {
            fn mach_host_self() -> libc::mach_port_t;
            fn host_page_size(host: libc::mach_port_t, out_page_size: *mut libc::vm_size_t) -> libc::kern_return_t;
            fn host_statistics64(
                host_priv: libc::mach_port_t,
                flavor: libc::integer_t,
                host_info64_out: *mut libc::integer_t,
                host_info64_outCnt: *mut libc::mach_msg_type_number_t,
            ) -> libc::kern_return_t;
        }
        let host = unsafe { mach_host_self() };
        let mut page_size: libc::vm_size_t = 0;
        if unsafe { host_page_size(host, &mut page_size) } != libc::KERN_SUCCESS || page_size == 0 {
            return None;
        }
        let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
        let mut count = (std::mem::size_of::<libc::vm_statistics64>() / std::mem::size_of::<libc::integer_t>())
            as libc::mach_msg_type_number_t;
        // SAFETY: `vm` is zero-initialised `vm_statistics64` storage and `count` is its size in `integer_t` units.
        let kr = unsafe {
            host_statistics64(
                host,
                libc::HOST_VM_INFO64,
                (&raw mut vm).cast::<libc::integer_t>(),
                &mut count,
            )
        };
        if kr != libc::KERN_SUCCESS {
            return None;
        }
        let mut memsize: u64 = 0;
        let mut size = std::mem::size_of::<u64>();
        // SAFETY: `hw.memsize` writes an 8-byte unsigned integer into `memsize`.
        if unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&raw mut memsize).cast::<libc::c_void>(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        } != 0
        {
            return None;
        }
        macos_memory_used_percent(
            u64::from(vm.internal_page_count),
            u64::from(vm.purgeable_count),
            u64::from(vm.wire_count),
            u64::from(vm.compressor_page_count),
            page_size as u64,
            memsize,
        )
    }

    fn disk(&mut self) -> Option<f32> {
        disk_percent(&self.home)
    }
}

#[cfg(all(not(test), unix, not(target_os = "macos")))]
impl Source for RealSource {
    fn ticks(&mut self) -> Option<Ticks> {
        let stat = std::fs::read_to_string("/proc/stat").ok()?;
        proc_stat_ticks(&stat)
    }

    fn memory(&mut self) -> Option<f32> {
        let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
        memory_used_percent(&meminfo)
    }

    fn disk(&mut self) -> Option<f32> {
        disk_percent(&self.home)
    }
}

/// Counters of a Windows computer are `GetSystemTimes`, `GlobalMemoryStatusEx` and `GetDiskFreeSpaceExW` (`windows_counters`).
#[cfg(windows)]
impl Source for RealSource {
    fn ticks(&mut self) -> Option<Ticks> {
        windows_counters::ticks()
    }

    fn memory(&mut self) -> Option<f32> {
        windows_counters::memory()
    }

    fn disk(&mut self) -> Option<f32> {
        disk_percent(&self.home)
    }
}

/// What the I/O registry of a Mac says of the GPU, for the GPU card of the Diagnostics page.
pub mod gpu;

#[cfg(test)]
mod far_clock_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_delta_handles_normal_equal_backwards_and_zero_total() {
        assert_eq!(cpu_percent(Ticks { busy: 100, total: 200 }, Ticks { busy: 150, total: 300 }), Some(50.0));
        assert_eq!(cpu_percent(Ticks { busy: 100, total: 200 }, Ticks { busy: 100, total: 200 }), None);
        assert_eq!(cpu_percent(Ticks { busy: 150, total: 300 }, Ticks { busy: 140, total: 350 }), None);
        assert_eq!(cpu_percent(Ticks { busy: 150, total: 300 }, Ticks { busy: 160, total: 290 }), None);
        assert_eq!(cpu_percent(Ticks { busy: 0, total: 0 }, Ticks { busy: 10, total: 20 }), None);
        assert_eq!(cpu_percent(Ticks { busy: 0, total: 0 }, Ticks { busy: 0, total: 0 }), None);
    }

    #[test]
    fn meminfo_parses_with_and_without_available_and_rejects_garbage() {
        let with_avail = "\
MemTotal:       16000000 kB
MemFree:         2000000 kB
MemAvailable:    4000000 kB
Buffers:          500000 kB
Cached:          3500000 kB
";
        assert_eq!(memory_used_percent(with_avail), Some(75.0));

        let without_avail = "\
MemTotal:       1000000 kB
MemFree:         100000 kB
Buffers:          50000 kB
Cached:          200000 kB
SReclaimable:     50000 kB
Shmem:            50000 kB
";
        // Available fallback = 100000 + 50000 + 200000 + 50000 - 50000 = 350000 -> used 65%.
        assert_eq!(memory_used_percent(without_avail), Some(65.0));

        assert_eq!(memory_used_percent("not a meminfo file"), None);
        assert_eq!(memory_used_percent("MemTotal: 0 kB\nMemAvailable: 0 kB\n"), None);
        assert_eq!(memory_used_percent("MemTotal: 1000 kB\n"), None);
    }

    #[test]
    fn macos_memory_used_matches_activity_monitor_formula() {
        // App (500 - 100 = 400) + Wired (200) + Compressed (100) = 700 pages of 1000 -> 70%.
        assert_eq!(macos_memory_used_percent(500, 100, 200, 100, 4096, 1000 * 4096), Some(70.0));
        assert_eq!(macos_memory_used_percent(100, 0, 0, 0, 4096, 0), None);
    }

    #[test]
    fn proc_stat_parses_aggregate_cpu_line() {
        let stat = "cpu  100 20 30 400 50 5 15 10 0 0\ncpu0 50 10 15 200 25 2 8 5 0 0\n";
        // busy = 100 + 20 + 30 + 5 + 15 + 10 = 180; idle = 400 + 50 = 450; total = 630.
        assert_eq!(proc_stat_ticks(stat), Some(Ticks { busy: 180, total: 630 }));
        assert_eq!(proc_stat_ticks("intr 1 2 3"), None);
    }

    #[test]
    fn disk_used_percent_computes_ratio_and_guards_zero() {
        assert_eq!(disk_used_percent(1000, 250), Some(75.0));
        assert_eq!(disk_used_percent(0, 0), None);
    }

    /// The meter of this computer on Windows reads its counters (`GetSystemTimes`, `GlobalMemoryStatusEx`, `GetDiskFreeSpaceExW`). Before `build263b` every reading was none there, and Settings,
    /// Computers said `Waiting for metrics` for good.
    #[cfg(windows)]
    #[test]
    fn this_windows_computer_gives_its_cpu_its_memory_and_its_disk() {
        let mut sampler = Sampler::new(Box::new(RealSource::new()));
        let now = now_unix();
        let first = sampler.sample_at(now).expect("a first reading: the counters of this computer can be read");
        assert!(first.cpu.is_none(), "a first reading has no earlier counters to be compared with");
        std::thread::sleep(std::time::Duration::from_millis(600));
        let second = sampler.sample_at(now + 1).expect("a second reading");
        assert!(second.cpu.is_some_and(|cpu| (0.0..=100.0).contains(&cpu)), "cpu: {:?}", second.cpu);
        assert!(second.memory > 0.0 && second.memory <= 100.0, "memory: {}", second.memory);
        assert!(second.disk > 0.0 && second.disk <= 100.0, "disk: {}", second.disk);
    }

    /// The clock of the meter on Windows is the clock of the computer: in the zone of the computer, not in UTC. (A computer that is in UTC cannot show the difference.)
    #[cfg(windows)]
    #[test]
    fn the_clock_of_the_meter_on_windows_is_the_clock_of_this_computer() {
        let at = 1_752_000_000_i64;
        let said = crate::os_time::utc_offset(UNIX_EPOCH + std::time::Duration::from_secs(at as u64));
        assert_eq!(windows_clock_offset(at), said, "the offset of this computer's zone at that moment");
        assert_eq!(windows_clock_offset(-5), windows_clock_offset(0), "a moment before 1970 is asked as 1970");
    }

    /// The kernel time that Windows counts holds the idle time too, so what the processors did is user plus kernel less idle.
    #[test]
    fn the_ticks_of_windows_are_what_the_processors_did_over_all_they_could_have_done() {
        // Idle 100, kernel 300 (the idle 100 is in it), user 50: 250 of 350.
        assert_eq!(windows_ticks(100, 300, 50), Ticks { busy: 250, total: 350 });
        // Counters that were read a moment apart can show more idle than the rest: never a busy time below nothing.
        assert_eq!(windows_ticks(500, 300, 50), Ticks { busy: 0, total: 350 });
        // 450 of 600 after 250 of 350: 200 of 250 in between.
        assert_eq!(cpu_percent(windows_ticks(100, 300, 50), windows_ticks(150, 500, 100)), Some(80.0));
    }

    #[test]
    fn ring_keeps_last_ten_and_computes_freshness_with_fake_clock() {
        let mut ring = Ring::new();
        assert_eq!(ring.state_at(1000), MeterState::Waiting);

        // First reading has cpu: None -> still Waiting for metrics.
        ring.push(Reading { cpu: None, memory: 55.0, disk: 70.0, at: 1000 });
        assert_eq!(ring.state_at(1002), MeterState::Waiting);

        // Push 12 more readings with cpu: Some; only the last 10 remain.
        for i in 1..=12_i64 {
            ring.push(Reading { cpu: Some(i as f32 * 5.0), memory: 55.0, disk: 70.0, at: 1000 + i * 5 });
        }
        assert_eq!(ring.readings().len(), 10);
        assert_eq!(ring.readings().front().unwrap().cpu, Some(15.0));
        let last_at = ring.latest().unwrap().at;
        assert_eq!(last_at, 1060);

        // Within 12s -> Live; past 12s -> Stale reading.
        assert_eq!(ring.state_at(last_at + 12), MeterState::Live(clock_hms(last_at)));
        assert_eq!(ring.state_at(last_at + 13), MeterState::Stale);

        // Offline and Update override.
        ring.mark_offline();
        assert_eq!(ring.state_at(last_at + 1), MeterState::Offline);
        ring.mark_update();
        assert_eq!(ring.state_at(last_at + 1), MeterState::Update);
    }

    #[test]
    fn sampler_with_fake_source_gives_none_cpu_first_then_delta() {
        let source = FakeSource::new([
            (Ticks { busy: 100, total: 400 }, 50.0, 60.0),
            (Ticks { busy: 125, total: 500 }, 52.0, 61.0),
        ]);
        let mut sampler = Sampler::new(Box::new(source));
        let first = sampler.sample_at(1000).unwrap();
        assert_eq!(first, Reading { cpu: None, memory: 50.0, disk: 60.0, at: 1000 });
        let second = sampler.sample_at(1005).unwrap();
        assert_eq!(second, Reading { cpu: Some(25.0), memory: 52.0, disk: 61.0, at: 1005 });
    }

    /// What any source says that cannot read its kernel (no ticks, no memory, no disk): the sampler gives no reading, and the meter says that it waits.
    #[test]
    fn a_source_that_can_tell_nothing_gives_no_reading_and_the_meter_waits() {
        struct Blind;
        impl Source for Blind {
            fn ticks(&mut self) -> Option<Ticks> {
                None
            }
            fn memory(&mut self) -> Option<f32> {
                None
            }
            fn disk(&mut self) -> Option<f32> {
                None
            }
        }
        let mut sampler = Sampler::new(Box::new(Blind));
        assert_eq!(sampler.sample_at(1000), None);
        assert_eq!(Ring::new().state_at(1000), MeterState::Waiting);
        assert_eq!(disk_used_percent(0, 0), None);
    }
}
