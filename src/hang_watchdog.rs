//! A sample of the process while the window does not answer (b2026, F48 of the study of the Thread's feel), taken before a person quits it and the stacks that
//! were blocked are gone.
//!
//! The window's own thread beats once a second (`start`: a task that stores the time at which it ran). A window that is stuck cannot look at itself, so a
//! thread of its own looks at the beat once a second, and a beat that is `STALL` old is a stall: the system's `sample` is asked for the stacks of every thread of this
//! process, two seconds of them, and its report is kept in the `hangs` folder of the logs as `ui-hang-DATE-TIME-PID.txt`, which only the person who runs Cursio can
//! read. One report for each stall (a beat that comes again arms the watch), at most one in `COOLDOWN`, and the newest `KEPT` stay. The window's log says that one was
//! taken (`window_log`). A Mac that slept is no stall: the watch sees that its own looks were far apart, and waits for a beat.
//!
//! `Watch` and the keeping of the reports are data in, data out; the thread and the call of `sample` are the parts that touch the machine, and only macOS has `sample`.
//! A scripted run has no watchdog (`app.rs`), and a system without `sample` does not have this file at all.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the window beats and how often the thread looks at the beat.
const PERIOD: Duration = Duration::from_secs(1);

/// How old a beat may be before it is a stall.
const STALL: Duration = Duration::from_secs(5);

/// The least time between two reports.
const COOLDOWN: Duration = Duration::from_secs(60);

/// How many reports stay in the folder: the newest.
const KEPT: usize = 5;

const PREFIX: &str = "ui-hang-";
const SUFFIX: &str = ".txt";

/// What the thread has seen of the beat so far, and when it last asked for a report.
#[derive(Default)]
struct Watch {
    polled: Duration,
    captured: Option<Duration>,
    heartbeat: Option<Duration>,
    /// One report for each stall: a beat that comes again arms the watch.
    reported: bool,
}

impl Watch {
    /// One look at `heartbeat`, the time of the newest beat, at `now` (both counted from the same start): whether a report is to be taken now.
    fn poll(&mut self, now: Duration, heartbeat: Duration) -> bool {
        let paused = now.saturating_sub(self.polled) > PERIOD * 3;
        self.polled = now;
        if self.heartbeat != Some(heartbeat) {
            self.heartbeat = Some(heartbeat);
            self.reported = false;
        }
        if paused {
            // The Mac slept: the window is given the time to beat again.
            self.reported = true;
        }
        if !self.reported && now.saturating_sub(heartbeat) >= STALL && self.captured.is_none_or(|at| now.saturating_sub(at) >= COOLDOWN) {
            self.captured = Some(now);
            self.reported = true;
            return true;
        }
        false
    }
}

/// Whether a name in the folder is a report of this file.
fn is_report(name: &str) -> bool {
    name.starts_with(PREFIX) && name.ends_with(SUFFIX)
}

/// Which of the names in a folder are taken away to make room for a new report: the oldest reports, all but the `KEPT - 1` newest (a name carries its time, so
/// the order of the names is the order of the reports). Whatever else is in the folder is not touched.
fn stale(mut names: Vec<String>) -> Vec<String> {
    names.retain(|name| is_report(name));
    names.sort();
    let go = names.len().saturating_sub(KEPT - 1);
    names.truncate(go);
    names
}

/// The name of a report, from a Unix time (read in UTC) and the number of the process: `ui-hang-20261118-181327-4242.txt`.
fn report_name(unix: i64, pid: u32) -> String {
    let (days, secs) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    let (year, month, day) = crate::zone::civil_from_days(days);
    format!("{PREFIX}{year:04}{month:02}{day:02}-{:02}{:02}{:02}-{pid}{SUFFIX}", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// Takes the report: room is made in the folder, the file is made so that only the person can read it, and `fill` writes it. A report that `fill` could not write is
/// taken away again, so that a folder holds no empty one. Where the report is, or why there is none.
fn capture(directory: &Path, unix: i64, pid: u32, fill: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(directory)?;
    let names: Vec<String> = std::fs::read_dir(directory)?.filter_map(Result::ok).filter_map(|entry| entry.file_name().into_string().ok()).collect();
    for name in stale(names) {
        let _ = std::fs::remove_file(directory.join(name));
    }
    let path = directory.join(report_name(unix, pid));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(&path)?;
    if let Err(error) = fill(&path) {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    // A sampler may have made the file again, with the mode that it likes: whatever it gave, only the person reads the report.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if let Err(error) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
    }
    Ok(path)
}

/// The system's own sampler writes the stacks of every thread of this process, two seconds of them, to `path`.
#[cfg(target_os = "macos")]
fn sample(path: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let status = Command::new("/usr/bin/sample")
        .arg(std::process::id().to_string())
        .args(["2", "10", "-file"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() { Ok(()) } else { Err(std::io::Error::other(["sample ended with", status.to_string().as_str()].join(" "))) }
}

/// Starts the watch: the window beats, and a thread of its own looks. A run that has no `sample` has nothing to take, so it has no watch.
#[cfg(target_os = "macos")]
pub fn start(cx: &mut gpui_kit::App) {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::Instant;
    let directory = crate::config::logs_dir().join("hangs");
    let epoch = Instant::now();
    let beat = Arc::new(AtomicU64::new(0));
    cx.spawn({
        let beat = beat.clone();
        async move |cx| {
            loop {
                cx.background_executor().timer(PERIOD).await;
                // The beat is stored from inside the app's own turn: a window whose app is locked or whose queue is stuck does not beat.
                cx.update(|_| beat.store(epoch.elapsed().as_secs(), Ordering::Relaxed));
            }
        }
    })
    .detach();
    let (stop, stopped) = mpsc::channel::<()>();
    cx.on_app_quit(move |_| {
        let _ = stop.send(());
        async {}
    })
    .detach();
    let thread = std::thread::Builder::new().name("cursio-watchdog".into()).spawn(move || {
        let mut watch = Watch::default();
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(PERIOD) {
            let (now, beat) = (epoch.elapsed(), Duration::from_secs(beat.load(Ordering::Relaxed)));
            if watch.poll(now, beat) {
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
                // The words go to the window's log, which a person reads as a file and not in the window: plain lower case, the reason after a colon.
                match capture(&directory, unix, std::process::id(), sample) {
                    Ok(_) => crate::window_log::note("the window did not answer for 5 seconds and a sample of its threads was kept in the logs folder"),
                    Err(error) => crate::window_log::note(&["the window did not answer for 5 seconds and a sample of its threads could not be kept", &crate::io_words::why(&error)].join(": ")),
                }
            }
        }
    });
    if let Err(error) = thread {
        crate::window_log::note(&["the watch for a window that does not answer could not start", &crate::io_words::why(&error)].join(": "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn seconds(value: u64) -> Duration {
        Duration::from_secs(value)
    }

    #[test]
    fn healthy_beats_take_nothing_and_a_stall_is_sampled_once() {
        let mut watch = Watch::default();
        for time in 1..10 {
            assert!(!watch.poll(seconds(time), seconds(time)), "a beat every second is no stall");
        }
        for time in 10..14 {
            assert!(!watch.poll(seconds(time), seconds(9)), "a beat that is four seconds old is not yet five");
        }
        assert!(watch.poll(seconds(14), seconds(9)), "five seconds without a beat is a stall");
        for time in 15..100 {
            assert!(!watch.poll(seconds(time), seconds(9)), "one report for one stall");
        }
        assert!(!watch.poll(seconds(100), seconds(100)), "a beat that comes again arms the watch");
        for time in 101..105 {
            assert!(!watch.poll(seconds(time), seconds(100)));
        }
        assert!(watch.poll(seconds(105), seconds(100)), "and the next stall is one more report");
    }

    #[test]
    fn a_mac_that_slept_and_stalls_that_come_close_together_do_not_flood_the_folder() {
        let mut watch = Watch::default();
        assert!(!watch.poll(seconds(1), seconds(1)));
        assert!(!watch.poll(seconds(600), seconds(1)), "the looks were ten minutes apart: the Mac slept, and the window is given its beat");
        assert!(!watch.poll(seconds(601), seconds(601)));
        for time in 602..606 {
            assert!(!watch.poll(seconds(time), seconds(601)));
        }
        assert!(watch.poll(seconds(606), seconds(601)));
        assert!(!watch.poll(seconds(607), seconds(607)));
        for time in 608..666 {
            assert!(!watch.poll(seconds(time), seconds(607)), "a second stall inside the minute is not reported");
        }
        assert!(watch.poll(seconds(666), seconds(607)), "at the end of it, it is");
    }

    #[test]
    fn a_report_is_named_by_its_time_so_that_the_order_of_the_names_is_the_order_of_the_reports() {
        assert_eq!(report_name(1_793_841_012, 4242), "ui-hang-20261105-011012-4242.txt");
        assert!(report_name(1_793_841_012, 9) < report_name(1_793_841_013, 1), "the time comes before the process");
        assert!(is_report("ui-hang-20261105-011012-4242.txt"));
        assert!(!is_report("window.log") && !is_report("ui-hang-notes.md") && !is_report("hang-20261105.txt"));
    }

    #[test]
    fn the_oldest_reports_go_to_make_room_and_what_is_not_a_report_is_left_alone() {
        let names: Vec<String> = ["ui-hang-20261103-000000-1.txt", "notes.txt", "ui-hang-20261101-000000-1.txt", "ui-hang-20261106-000000-1.txt", "ui-hang-20261102-000000-1.txt", "ui-hang-20261105-000000-1.txt", "ui-hang-20261104-000000-1.txt"]
            .map(String::from)
            .to_vec();
        assert_eq!(stale(names), ["ui-hang-20261101-000000-1.txt", "ui-hang-20261102-000000-1.txt"], "six reports: the four newest stay, and the new one is the fifth");
        let few: Vec<String> = ["ui-hang-20261101-000000-1.txt", "ui-hang-20261102-000000-1.txt"].map(String::from).to_vec();
        assert!(stale(few).is_empty(), "a folder with room takes nothing away");
    }

    #[test]
    fn a_report_is_made_private_filled_and_the_old_ones_make_room_for_it() {
        let scratch = Scratch::new("hang_watchdog");
        let folder = scratch.create().join("hangs");
        std::fs::create_dir_all(&folder).unwrap();
        for day in 1..=KEPT {
            std::fs::write(folder.join(format!("ui-hang-2026110{day}-000000-1.txt")), "old").unwrap();
        }
        std::fs::write(folder.join("unrelated.txt"), "keep").unwrap();
        let path = capture(&folder, 1_793_841_012, 4242, |path| std::fs::write(path, "stacks")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "stacks");
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "ui-hang-20261105-011012-4242.txt");
        let reports = std::fs::read_dir(&folder).unwrap().filter_map(Result::ok).filter(|entry| is_report(&entry.file_name().to_string_lossy())).count();
        assert_eq!(reports, KEPT, "the oldest went, and the new one is the fifth");
        assert!(!folder.join("ui-hang-20261101-000000-1.txt").exists());
        assert_eq!(std::fs::read_to_string(folder.join("unrelated.txt")).unwrap(), "keep");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "only the person can read it");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_sampler_that_makes_the_file_again_does_not_leave_it_open_to_others() {
        use std::os::unix::fs::PermissionsExt as _;
        let scratch = Scratch::new("hang_watchdog_again");
        let folder = scratch.create().join("hangs");
        let path = capture(&folder, 1_793_841_012, 4242, |path| {
            std::fs::remove_file(path)?;
            std::fs::write(path, "stacks")?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "stacks");
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "the report that the sampler wrote with the mode of a plain file is made private again");
    }

    #[test]
    fn a_report_that_could_not_be_written_is_taken_away_again() {
        let scratch = Scratch::new("hang_watchdog_failed");
        let folder = scratch.create().join("hangs");
        let told = capture(&folder, 1_793_841_012, 7, |_| Err(std::io::Error::other("no sampler")));
        assert!(told.is_err());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "no empty report is left in the folder");
    }
}
