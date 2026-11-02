//! What a storm of changes costs the listening (b454, `pack_perf_watch`): the events that the system hands to the process while a build writes
//! thousands of files a second into `target/`, a git command writes into `.git/objects`, a folder that the project leaves out grows, and a source
//! folder is written (the one that is news). The numbers are the events and paths that reached the callback of `start`, how many of them were
//! news, the wakes that came out of them, and the CPU that the whole PROCESS used for it (the callback's thread and the thread that sorts: the writer is
//! a separate program, so it is not counted). `fseventsd`, which is the other half of the cost, is a process of the system that cannot be read from here.
//!
//! The first test is the measurement and is `#[ignore]`: it is run by hand, alone on a quiet mini, with `CURSIO_FULL_OPT=1`:
//! `cargo test --locked --release --features offscreen watch::storm_tests::the_listening_under_a_storm -- --ignored --nocapture --test-threads 1`.
//! The second says what one event costs the sorting for each kind of path (a call of `relevant`, no system in it). The third is the guard of what
//! the measurement found (the sort thread does no more than a bounded number of nanoseconds for a path of a folder that is left out).

use super::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static EVENTS: AtomicU64 = AtomicU64::new(0);
static PATHS: AtomicU64 = AtomicU64::new(0);
static NEWS: AtomicU64 = AtomicU64::new(0);

/// What the callback of `start` was handed: one event with its paths (called from there under `cfg(test)`).
pub(super) fn count_heard(event: &Event) {
    EVENTS.fetch_add(1, Relaxed);
    PATHS.fetch_add(event.paths.len() as u64, Relaxed);
}

/// What the sorting decided about an event (called from `sort` under `cfg(test)`).
pub(super) fn count_sorted(news: bool) {
    if news {
        NEWS.fetch_add(1, Relaxed);
    }
}

/// The CPU that this process has used, user and system, on all its threads.
fn process_cpu() -> Duration {
    // SAFETY: `usage` is zeroed and `getrusage` fills it in place.
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut usage), 0);
        let of = |time: libc::timeval| Duration::new(time.tv_sec.max(0) as u64, (time.tv_usec.max(0) as u32) * 1000);
        of(usage.ru_utime) + of(usage.ru_stime)
    }
}

/// A build's way of writing: each file is made as `NAME.tmp`, written and renamed, `rate` files a second for `secs` seconds. Its own program, so
/// that what it costs is not counted in the process that listens. It says how many files it made.
const WRITER: &str = r#"
import os, sys, time
folder, rate, secs = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
os.makedirs(folder, exist_ok=True)
began, made, body = time.time(), 0, b"x" * 256
while time.time() - began < secs:
    due = began + made / rate
    left = due - time.time()
    if left > 0:
        time.sleep(left)
    name = os.path.join(folder, "f%d.o" % made)
    with open(name + ".tmp", "wb") as out:
        out.write(body)
    os.rename(name + ".tmp", name)
    made += 1
print(made)
"#;

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-watch-storm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.canonicalize().unwrap_or(dir.clone());
    for folder in [".git/info", ".git/objects/ab", ".git/refs/heads", "src/area", "target/debug/deps", "dist/chunks"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    std::fs::write(root.join(".gitignore"), "*.log\nbuild/\ndist\n").unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    root.canonicalize().unwrap()
}

/// What one stretch of a storm cost: the files the writer made, the events and paths that reached the callback, the events that were news, the wakes,
/// the CPU of this process and the wall time.
struct Storm {
    files: u64,
    events: u64,
    paths: u64,
    news: u64,
    wakes: u64,
    cpu: Duration,
    wall: Duration,
}

/// The listening to `root` while `writer` makes `rate` files a second in `folder` (relative to the root) for `secs`; with no `folder`, only listening.
fn storm(root: &Path, folder: Option<&str>, rate: u32, secs: f64) -> Storm {
    let (watch, mut woken) = start(root).expect("a project is listened to");
    // The listening has begun; what its own start made is let go of before the count begins.
    std::thread::sleep(Duration::from_millis(500));
    while woken.try_next().is_ok_and(|wake| wake.is_some()) {}
    for counter in [&EVENTS, &PATHS, &NEWS] {
        counter.store(0, Relaxed);
    }
    let (cpu_before, began) = (process_cpu(), Instant::now());
    let files = match folder {
        Some(folder) => {
            let out = std::process::Command::new("python3")
                .args(["-c", WRITER])
                .arg(root.join(folder))
                .arg(rate.to_string())
                .arg(secs.to_string())
                .output()
                .expect("python3 runs the writer");
            String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0)
        }
        None => {
            std::thread::sleep(Duration::from_secs_f64(secs));
            0
        }
    };
    // What the system still holds is handed over, and the sorting has it.
    std::thread::sleep(Duration::from_millis(1500));
    let (cpu, wall) = (process_cpu().saturating_sub(cpu_before), began.elapsed());
    let mut wakes = 0;
    while woken.try_next().is_ok_and(|wake| wake.is_some()) {
        wakes += 1;
    }
    let result = Storm { files, events: EVENTS.load(Relaxed), paths: PATHS.load(Relaxed), news: NEWS.load(Relaxed), wakes, cpu, wall };
    drop(watch);
    result
}

#[test]
#[ignore = "a measurement, alone on a quiet mini: cargo test --locked --release --features offscreen watch::storm_tests::the_listening_under_a_storm -- --ignored --nocapture --test-threads 1"]
fn the_listening_under_a_storm() {
    let root = project("storm");
    let rate: u32 = std::env::var("STORM_RATE").ok().and_then(|text| text.parse().ok()).unwrap_or(2_000);
    let secs: f64 = std::env::var("STORM_SECS").ok().and_then(|text| text.parse().ok()).unwrap_or(5.0);
    println!("STORM | folder | files | events | paths | news | wakes | wall s | cpu ms | cpu ms per 1k paths | cpu % of a core");
    for (label, folder) in [
        ("nothing written", None),
        ("target/debug/deps (a build)", Some("target/debug/deps")),
        (".git/objects/ab (git)", Some(".git/objects/ab")),
        ("dist/chunks (left out by .gitignore)", Some("dist/chunks")),
        ("src/area (news)", Some("src/area")),
    ] {
        let result = storm(&root, folder, rate, secs);
        let cpu_ms = result.cpu.as_secs_f64() * 1000.0;
        println!(
            "STORM | {label} | {} | {} | {} | {} | {} | {:.1} | {:.0} | {:.1} | {:.1}",
            result.files,
            result.events,
            result.paths,
            result.news,
            result.wakes,
            result.wall.as_secs_f64(),
            cpu_ms,
            if result.paths == 0 { 0.0 } else { cpu_ms * 1000.0 / result.paths as f64 },
            cpu_ms / (result.wall.as_secs_f64() * 10.0),
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The CPU time of `calls` calls of `f` on this thread, in nanoseconds a call.
fn nanos_a_call(calls: u32, mut f: impl FnMut() -> bool) -> f64 {
    let mut kept = 0u32;
    let began = crate::testkit::mutate::thread_cpu_time();
    for _ in 0..calls {
        kept += u32::from(f());
    }
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
    std::hint::black_box(kept);
    took.as_nanos() as f64 / f64::from(calls)
}

#[test]
#[ignore = "a measurement: cargo test --locked --release --features offscreen watch::storm_tests::what_one_path_costs_the_sorting -- --ignored --nocapture --test-threads 1"]
fn what_one_path_costs_the_sorting() {
    let root = project("per-path");
    let git = git_dir(&root).unwrap();
    let ignore = ignore_of(&root, &common_dir(&git));
    println!("SORT | path | news | ns a call");
    for (label, path) in [
        ("target/debug/deps/f1.o", root.join("target/debug/deps/f1.o")),
        (".git/objects/ab/cdef", git.join("objects/ab/cdef")),
        ("dist/chunks/f1.o (left out by .gitignore)", root.join("dist/chunks/f1.o")),
        ("src/area/f1.o (news)", root.join("src/area/f1.o")),
        ("src/area/deep/er/and/deeper/f1.o (news)", root.join("src/area/deep/er/and/deeper/f1.o")),
    ] {
        let news = relevant(&root, &git, &path, &ignore);
        let ns = nanos_a_call(200_000, || relevant(&root, &git, &path, &ignore));
        println!("SORT | {label} | {news} | {ns:.0}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
