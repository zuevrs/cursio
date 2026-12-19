//! The way back of the row `Session server` (`relaunch::open_again`): once the window that asked to end all panes and restart has ended, a detached `sh` opens the app again; and the way to an app that runs
//! already (`relaunch::bring_forward`), which the same helper brings to the front by a plain `open`. The helper is the real `/bin/sh` running the real script; `open` is a stand-in that the test writes and that
//! only logs. Nothing here opens an app, and the window that ends is a process of the test's own.

#![cfg(unix)]

use super::Programs;
use super::kit::sq;
use super::relaunch::{reopen, reopen_running};
use crate::testkit::scratch::fresh;
use crate::testkit::stage::executable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct World {
    base: PathBuf,
    app: PathBuf,
    log: PathBuf,
}

/// An app with a space and a quote in its place, and a log for the stand-in that opens it.
fn world(name: &str) -> World {
    let base = fresh(name);
    let app = base.join("Mac's Apps").join("Cursio's.app");
    std::fs::create_dir_all(&app).unwrap();
    World { log: base.join("log.txt"), base, app }
}

impl World {
    fn programs(&self) -> Programs {
        let log = sq(&self.log);
        Programs {
            hdiutil: self.base.join("no-hdiutil"),
            ditto: self.base.join("no-ditto"),
            open: executable(&self.base.join("open"), format!("#!/bin/sh\necho \"open $*\" >> {log}\n")),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_millis(1),
        }
    }

    fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// Waits for the log to have `count` lines, as long as a slow Mac needs, and gives them.
    fn wait_for_lines(&self, count: usize) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(60);
        while self.lines().len() < count && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.lines()
    }
}

/// The number of a process that has ended, as a window that has quit leaves it.
fn ended() -> u32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn().expect("a program that ends");
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn the_app_is_opened_again_once_the_window_has_ended_and_not_before() {
    let world = world("mac-reopen-waits");
    let mut window = std::process::Command::new("/bin/sleep").arg("60").spawn().expect("a program that runs");
    reopen(&world.programs(), window.id(), &world.app).expect("the helper starts");
    // The window is still there: the helper waits, so that a second Cursio never starts beside the first.
    std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(700)));
    assert_eq!(world.lines(), Vec::<String>::new(), "the app was opened while the window still ran");
    window.kill().unwrap();
    window.wait().unwrap();
    assert_eq!(world.wait_for_lines(1), [format!("open -n {}", world.app.display())], "the app is opened by `open -n`, once");
}

#[test]
fn a_window_that_has_ended_already_opens_the_app_at_once_and_a_place_with_a_quote_is_what_it_is() {
    let world = world("mac-reopen-quote");
    reopen(&world.programs(), ended(), &world.app).expect("the helper starts");
    assert_eq!(world.wait_for_lines(1), [format!("open -n {}", world.app.display())]);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(600));
    while Instant::now() < until {
        assert_eq!(world.lines().len(), 1, "the app is opened once, however long the helper is left");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_helper_that_cannot_start_says_why_and_opens_nothing() {
    let world = world("mac-reopen-no-sh");
    let programs = Programs { sh: Path::new("/no/such/sh").to_path_buf(), ..world.programs() };
    let why = reopen(&programs, ended(), &world.app).expect_err("no `sh` to run the helper");
    assert!(!why.is_empty());
    assert_eq!(world.lines(), Vec::<String>::new());
}

#[test]
fn an_app_that_runs_already_is_brought_forward_by_a_plain_open_once_the_window_has_ended_and_no_second_copy_is_started() {
    let world = world("mac-reopen-forward");
    let mut window = std::process::Command::new("/bin/sleep").arg("60").spawn().expect("a program that runs");
    reopen_running(&world.programs(), window.id(), &world.app).expect("the helper starts");
    // The window is still there: the app that is brought forward must not be mistaken for the one that is ending.
    std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(700)));
    assert_eq!(world.lines(), Vec::<String>::new(), "the app was opened while the window still ran");
    window.kill().unwrap();
    window.wait().unwrap();
    assert_eq!(world.wait_for_lines(1), [format!("open {}", world.app.display())], "a plain `open`: `open -n` would start a second copy beside the one that runs");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(600));
    while Instant::now() < until {
        assert_eq!(world.lines().len(), 1, "once, however long the helper is left");
        std::thread::sleep(Duration::from_millis(100));
    }
}
