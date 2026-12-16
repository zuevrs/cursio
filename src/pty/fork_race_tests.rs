//! What a program that another thread starts holds of a pane that is made at that moment.
//!
//! A pane's two ends are made under a lock (`SPAWN`) which only another pane's start takes. A helper that a thread starts without it (`git`, `ssh`, a probe of an agent) can be forked while the
//! ends are made, and if they are not close-on-exec yet it holds a copy of them for as long as it lives: a copy of the master end keeps a pane's terminal from being hung up when the pane is
//! closed, and a copy of the other end keeps the pane's reader from seeing its end. `openpty` marks them only after the whole of its work; `open_pair` makes them close-on-exec at once.
//!
//! The last test is a measurement and no check: it makes pairs of ends for some seconds, each way in turn, while other threads start helpers, which says something only where nothing else starts programs.
//! It is made on request and in a program of its own (`testkit::measure`), and in an ordinary run of the tests it ends at once, saying `SKIPPED`, and opens nothing; it is not `#[ignore]`d, because the number
//! of tests that are ignored only goes down. It takes about ten seconds (it is ended after two minutes, more on a slow machine) and opens pseudo-terminals, so it is for a machine that has them. Ask for it with:
//!
//! `CURSIO_MEASURE_FORK_RACE=1 cargo test --locked --release --features offscreen pty::fork_race_tests::a_program_started_while_a_pane_is_made_holds_nothing_of_the_pane -- --nocapture`
//!
//! It says `FORK_RACE` for each way, with the pairs made, the helpers started and the helpers that held more than a plain start does. The control, the way that marks the ends after they are made, must show
//! more than one helper in a hundred that held them, and the way that the app uses at most one in a hundred.

use super::*;
use crate::testkit::measure;
use crate::testkit::process_counts::counts_of;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
fn the_two_ends_of_a_pane_are_close_on_exec_and_have_the_size_that_is_asked() {
    let (master, slave) = open_pair(Size { cols: 100, rows: 30, cell_w: 8, cell_h: 16 }).expect("a pair is opened");
    for (end, name) in [(&master, "master"), (&slave, "slave")] {
        // SAFETY: asks for the flags of a descriptor that is open.
        let flags = unsafe { libc::fcntl(end.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0, "the {name} end is close-on-exec");
    }
    // SAFETY: reads the size of a terminal that is open, into a structure of the size that it fills.
    let seen = unsafe {
        let mut seen: libc::winsize = std::mem::zeroed();
        libc::ioctl(slave.as_raw_fd(), libc::TIOCGWINSZ as _, &mut seen);
        seen
    };
    assert_eq!((seen.ws_col, seen.ws_row), (100, 30), "the window of the terminal is the size that was asked");
}

/// How many files a `sleep` holds that is started with its three standard streams on `/dev/null`, from a program that starts nothing else: what a helper holds when nothing leaked into it.
fn held_by_a_plain_start() -> usize {
    let mut child = Command::new("/bin/sleep").arg("5").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("sleep starts");
    let held = counts_of(child.id()).0;
    let _ = child.kill();
    let _ = child.wait();
    held
}

/// The two ends as a pane had them: made as they are by `openpty` and marked close-on-exec after.
fn made_and_marked_after() -> (OwnedFd, OwnedFd) {
    let (mut master, mut slave) = (0, 0);
    // SAFETY: the out-pointers are valid; no name, no terminal modes and no size are asked for.
    let status = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    assert_eq!(status, 0, "a pair is opened");
    // SAFETY: both descriptors were just opened and are owned by nobody else.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    // SAFETY: plain fcntl calls on descriptors that are open.
    unsafe {
        libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(slave.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
    }
    (master, slave)
}

/// Makes pairs of ends for `seconds` while three threads start helpers, and counts the helpers that hold more than a plain start does the moment they have started: how many pairs were made,
/// how many helpers were started and how many of them held more.
fn helpers_started_while_pairs_are_made(seconds: u64, make: &dyn Fn() -> (OwnedFd, OwnedFd)) -> (usize, usize, usize) {
    let baseline = held_by_a_plain_start();
    let stop = Arc::new(AtomicBool::new(false));
    let (started, leaked) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let helpers: Vec<_> = (0..3)
        .map(|_| {
            let (stop, started, leaked) = (stop.clone(), started.clone(), leaked.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let mut child = Command::new("/bin/sleep").arg("5").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("sleep starts");
                    let held = counts_of(child.id()).0;
                    started.fetch_add(1, Ordering::Relaxed);
                    if held > baseline {
                        leaked.fetch_add(1, Ordering::Relaxed);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                }
            })
        })
        .collect();
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut pairs = 0;
    while Instant::now() < until {
        let _starting = SPAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        drop(make());
        pairs += 1;
    }
    stop.store(true, Ordering::Relaxed);
    for helper in helpers {
        helper.join().expect("a helper thread ends well");
    }
    (pairs, started.load(Ordering::Relaxed), leaked.load(Ordering::Relaxed))
}

/// The variable that asks for the measurement of the last test.
const FORK_RACE: &str = "CURSIO_MEASURE_FORK_RACE";

#[test]
fn a_program_started_while_a_pane_is_made_holds_nothing_of_the_pane() {
    if !measure::alone(FORK_RACE, Duration::from_secs(120)) {
        return;
    }
    let size = Size { cols: 80, rows: 24, cell_w: 8, cell_h: 16 };
    let (old_pairs, old_started, old_leaked) = helpers_started_while_pairs_are_made(4, &made_and_marked_after);
    let (pairs, started, leaked) = helpers_started_while_pairs_are_made(4, &|| open_pair(size).expect("a pair is opened"));
    eprintln!("FORK_RACE\tway=openpty_then_mark\tpairs={old_pairs}\thelpers_started={old_started}\thelpers_that_held_more={old_leaked}");
    eprintln!("FORK_RACE\tway=open_pair\tpairs={pairs}\thelpers_started={started}\thelpers_that_held_more={leaked}");
    // The control, which says that the way of looking sees the fault where it is: with the ends marked after the fact a good part of the helpers hold them.
    assert!(old_leaked * 100 > old_started, "the control: helpers hold the ends that are marked after they are made ({old_leaked} of {old_started})");
    assert!(leaked * 100 <= started, "a helper that is started while the ends are made holds none of them ({leaked} of {started})");
}
