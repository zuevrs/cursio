//! The way back of the row `Session server` on Windows (`reopen::open_again`): once the window that asked to end all panes and restart has ended, a helper opens Cursio again. What would be started is seen on every
//! system through a spawner that the test puts in place of the real one. On Windows the helper is run for real as well: the real PowerShell, a window that is a program of the test's own, and a stand-in for the small
//! program that opens Cursio, which only writes a line in a log. Nothing here opens a Cursio.

use super::reopen::{Programs, open_again, reopen};
use super::{Install, STUB};
use crate::testkit::scratch::fresh;
use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a helper would have been started as, read from the command that was given to the spawner.
#[derive(Debug)]
struct Started {
    program: PathBuf,
    args: Vec<String>,
    env: Vec<(String, String)>,
    folder: Option<PathBuf>,
}

fn seen(command: &Command) -> Started {
    let text = |word: &std::ffi::OsStr| word.to_string_lossy().into_owned();
    let mut env: Vec<(String, String)> =
        command.get_envs().filter_map(|(name, value)| Some((text(name), text(value?)))).filter(|(name, _)| name.starts_with("CURSIO_REOPEN_")).collect();
    env.sort();
    Started { program: command.get_program().into(), args: command.get_args().map(text).collect(), env, folder: command.get_current_dir().map(Path::to_path_buf) }
}

/// A folder with a space and a quote in its name, and a file in it that stands for the small program beside the builds.
fn stand_in(name: &str, file: &str) -> (PathBuf, PathBuf) {
    let folder = fresh(name).join("Cursio's Programs");
    std::fs::create_dir_all(&folder).unwrap();
    let open = folder.join(file);
    std::fs::write(&open, b"a small program").unwrap();
    (folder, open)
}

#[test]
fn the_helper_is_powershell_with_no_profile_and_what_it_works_on_is_in_its_environment_and_never_in_its_text() {
    let (folder, open) = stand_in("win-reopen-shape", STUB);
    let programs = Programs { powershell: folder.join("powershell.exe"), open: open.clone() };
    let started = RefCell::new(Vec::new());
    reopen(&programs, 4242, 120, &|command| {
        started.borrow_mut().push(seen(command));
        Ok(())
    })
    .expect("the helper starts");
    let started = started.into_inner();
    assert_eq!(started.len(), 1, "one helper is started, once: {started:?}");
    let one = &started[0];
    assert_eq!(one.program, programs.powershell, "PowerShell is started by the whole path that it was given");
    assert_eq!(&one.args[..3], ["-NoProfile", "-NonInteractive", "-Command"], "no profile and nothing to ask");
    assert_eq!(one.args.len(), 4, "the text of the helper is the one argument after `-Command`: {:?}", one.args);
    let text = &one.args[3];
    assert!(!text.contains('"'), "a text with a double quote is read in another way by each way of quoting: {text}");
    for given in [open.display().to_string(), folder.display().to_string(), "4242".to_string()] {
        assert!(!text.contains(&given), "{given} is given in the environment and is not spliced into the text: {text}");
    }
    let wanted = [("CURSIO_REOPEN_OPEN", open.display().to_string()), ("CURSIO_REOPEN_PID", "4242".to_string()), ("CURSIO_REOPEN_WAIT", "120".to_string())];
    assert_eq!(one.env, wanted.map(|(name, value)| (name.to_string(), value)), "what the helper waits for, how long, and what it opens");
    assert_eq!(one.folder.as_deref(), Some(folder.as_path()), "it opens Cursio from the folder where the small program stands, as the update starts it");
}

#[test]
fn the_programs_of_a_pc_are_the_system_powershell_and_the_small_program_beside_the_builds() {
    let root = fresh("win-reopen-programs").join("Programs").join("Cursio");
    let programs = Programs::of(&Install::at(&root));
    assert_eq!(programs.open, root.join(STUB));
    // This test runs on every system, and the system folder of a PC is no absolute path on a Mac or a Linux (`C:\Windows` there is a name like any other): what is held to there is that a folder stands before the name.
    let whole = if cfg!(windows) { programs.powershell.is_absolute() } else { programs.powershell.components().count() > 1 };
    assert!(whole, "PowerShell is named by a whole path, never by a name that the PATH answers: {:?}", programs.powershell);
    assert_eq!(programs.powershell.file_name(), Some(std::ffi::OsStr::new("powershell.exe")));
}

#[test]
fn a_small_program_that_is_gone_is_said_in_the_words_of_the_update_and_nothing_is_started() {
    let root = fresh("win-reopen-gone").join("Programs").join("Cursio");
    std::fs::create_dir_all(&root).unwrap();
    let install = Install::at(&root);
    let programs = Programs::of(&install);
    let starts = Cell::new(0);
    let words = reopen(&programs, 1, 120, &|_| {
        starts.set(starts.get() + 1);
        Ok(())
    })
    .expect_err("there is nothing to open");
    // The words are those that the update gives for the same file (`beside::start`), whatever they are.
    assert_eq!(super::beside::start(&install), Err(words));
    assert_eq!(starts.get(), 0, "no helper was started for a program that is not there");
}

#[test]
fn the_function_that_the_window_calls_says_the_same_where_the_small_program_is_gone_before_it_starts_anything() {
    let root = fresh("win-reopen-window-gone").join("Programs").join("Cursio");
    std::fs::create_dir_all(&root).unwrap();
    let install = Install::at(&root);
    // The place of PowerShell is no file either, so a helper that was started after all would be words of another kind.
    let programs = Programs { powershell: root.join("powershell.exe"), open: install.stub() };
    let words = open_again(&programs).expect_err("there is nothing to open");
    assert_eq!(super::beside::start(&install), Err(words));
}

#[test]
fn a_helper_that_cannot_start_says_why_and_leaves_the_window_to_quit() {
    let (folder, open) = stand_in("win-reopen-no-powershell", STUB);
    let programs = Programs { powershell: folder.join("powershell.exe"), open };
    let words = reopen(&programs, 1, 120, &|_| Err(io::Error::from(io::ErrorKind::NotFound))).expect_err("no PowerShell to run the helper");
    // The words of a program that was not started (`io_words::not_started`), the name of PowerShell in them.
    assert_eq!(words, crate::io_words::not_started("PowerShell", &io::Error::from(io::ErrorKind::NotFound)));
}

#[cfg(windows)]
mod real {
    //! The helper, run for real by the real PowerShell: the window is a program that runs until the test ends it, and the small program that opens Cursio is a script that writes one line in a log.

    use super::*;
    use std::ffi::OsString;
    use std::process::{Child, Stdio};
    use std::time::{Duration, Instant};

    /// A process that the test ends in the end, whatever else happens to it: the window, or a helper that is waited for.
    struct Held(Child);

    impl Drop for Held {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    struct World {
        base: PathBuf,
        open: PathBuf,
        log: PathBuf,
    }

    /// The small program that opens Cursio, as a script of the system runs it: a line in the log is what opening is. It stands in a place with a space and a quote in it, and has a space in its own name.
    fn world_at(base: &Path) -> World {
        let folder = base.join("Cursio's Programs");
        std::fs::create_dir_all(&folder).unwrap();
        let (open, log) = (folder.join("opens cursio.cmd"), base.join("log.txt"));
        std::fs::write(&open, format!("@echo off\r\necho opened>> \"{}\"\r\n", log.display())).unwrap();
        World { base: base.to_path_buf(), open, log }
    }

    fn world(name: &str) -> World {
        world_at(&fresh(name))
    }

    impl World {
        fn programs(&self) -> Programs {
            Programs { open: self.open.clone(), ..Programs::of(&Install::at(&self.base)) }
        }

        fn lines(&self) -> Vec<String> {
            std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
        }

        /// Waits for the log to have `count` lines, as long as a slow PC needs (PowerShell is slow to start where something scans it), and gives them.
        fn wait_for_lines(&self, count: usize) -> Vec<String> {
            let until = Instant::now() + Duration::from_secs(90);
            while self.lines().len() < count && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(25));
            }
            self.lines()
        }
    }

    /// A program of the system's own folder, which the test does not look for on the PATH.
    fn of_the_system(name: &str) -> PathBuf {
        std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join(name)
    }

    /// A window that is there until it is ended: a program that does nothing for a minute.
    fn a_window() -> Held {
        let program = of_the_system("ping.exe");
        Held(Command::new(program).args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a program that runs"))
    }

    /// The number of a process that has ended, as a window that has quit leaves it.
    fn ended() -> u32 {
        let mut child = Command::new(crate::os_shell::cmd_program()).args(["/c", "exit"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a program that ends");
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    /// `reopen` for the real PowerShell, with the helper that it started kept so that the test can wait for it to end.
    fn reopened(programs: &Programs, pid: u32, wait: u32) -> Held {
        let kept = RefCell::new(None);
        reopen(programs, pid, wait, &|command| {
            *kept.borrow_mut() = Some(Held(command.spawn()?));
            Ok(())
        })
        .expect("the helper starts");
        kept.into_inner().expect("the helper was started")
    }

    /// Waits for the helper to end by itself, as long as a slow PC needs. True where it did.
    fn ends(helper: &mut Held) -> bool {
        let until = Instant::now() + Duration::from_secs(90);
        while Instant::now() < until {
            if helper.0.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    }

    #[test]
    fn cursio_is_opened_again_once_the_window_has_ended_and_not_before() {
        let world = world("win-reopen-waits");
        let mut window = a_window();
        let mut helper = reopened(&world.programs(), window.0.id(), 120);
        // The window is still there: the helper waits, so that a second Cursio never starts beside the first.
        std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(2500)));
        assert_eq!(world.lines(), Vec::<String>::new(), "Cursio was opened while the window still ran");
        window.0.kill().unwrap();
        window.0.wait().unwrap();
        assert_eq!(world.wait_for_lines(1), ["opened"], "Cursio is opened once the window has ended");
        assert!(ends(&mut helper), "the helper ends once it has opened Cursio");
        assert_eq!(world.lines().len(), 1, "and it opens it once");
    }

    #[test]
    fn a_window_that_has_ended_already_opens_cursio_at_once_whatever_the_places_are_called() {
        let world = world("win-reopen-ended");
        let mut helper = reopened(&world.programs(), ended(), 120);
        assert_eq!(world.wait_for_lines(1), ["opened"], "a window that is gone is not waited for, and a place with a space and a quote in it is what it is");
        assert!(ends(&mut helper), "the helper ends once it has opened Cursio");
        assert_eq!(world.lines().len(), 1);
    }

    #[test]
    fn a_window_that_does_not_end_is_given_up_on_and_nothing_is_opened() {
        let world = world("win-reopen-gives-up");
        let window = a_window();
        let mut helper = reopened(&world.programs(), window.0.id(), 2);
        assert!(ends(&mut helper), "the helper gives up by itself, and does not wait for ever");
        assert_eq!(world.lines(), Vec::<String>::new(), "a window that has not ended is not ended by Cursio opening beside it");
    }

    /// The window that the next test runs: it starts the helper by the very function that the app calls, and ends a moment after, as the app quits.
    const AS_THE_WINDOW: &str = "CURSIO_REOPEN_TEST_WINDOW";

    #[test]
    fn the_helper_outlives_the_window_that_started_it() {
        if let Some(base) = std::env::var_os(AS_THE_WINDOW) {
            // This is the window: the helper waits for this process, which ends a few seconds after it started it.
            let world = world_at(Path::new(&base));
            super::super::reopen::open_again(&world.programs()).expect("the helper starts");
            std::thread::sleep(Duration::from_secs(3));
            return;
        }
        let world = world("win-reopen-outlives");
        let this_test = "win_install::reopen_tests::real::the_helper_outlives_the_window_that_started_it";
        let mut window = Held(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", this_test, "--test-threads=1"])
                .env(AS_THE_WINDOW, OsString::from(&world.base))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("the test program starts itself"),
        );
        assert!(ends(&mut window), "the window ends by itself");
        assert_eq!(world.wait_for_lines(1), ["opened"], "the helper was there after the window that started it had gone, and opened Cursio");
    }
}
