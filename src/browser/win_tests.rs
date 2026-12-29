//! The browser on Windows: where one is looked for and how it is told its pipe and its command line (the order and the words are plain functions, so every
//! system holds them), and, on Windows, the pipe itself and the job that ends the browser with its host, tried with a stand-in for the browser (no real browser
//! is started by a unit test).

use super::*;
use crate::testkit::{spelled_as_unix, whole};

/// Where a Windows has its folders of programs, spelled as a whole path of the system that runs the test.
fn folders() -> Vec<PathBuf> {
    ["/pf", "/pf86", "/local"].iter().map(|folder| PathBuf::from(whole(folder))).collect()
}

/// What a list of places says, as a Unix writes them again, so that a list is read the same on every system.
fn unix(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| spelled_as_unix(&path.to_string_lossy())).collect()
}

#[test]
fn windows_looks_for_chrome_edge_brave_chromium_and_vivaldi_in_that_order_in_each_folder_then_on_the_path_then_in_the_registry() {
    let places = win::Places { folders: folders(), registered: vec![PathBuf::from(whole("/there/chrome.exe"))] };
    let path = std::env::join_paths([whole("/bin/a"), whole("/bin/b")]).expect("a list of two folders");
    let all = candidates_in(None, None, None, Some(&path), false, Some(&places));
    assert_eq!(
        unix(&all),
        [
            // Each program in the three folders (every user, a 32-bit program, the person) before the next program is looked for.
            "/pf/Google/Chrome/Application/chrome.exe",
            "/pf86/Google/Chrome/Application/chrome.exe",
            "/local/Google/Chrome/Application/chrome.exe",
            "/pf/Microsoft/Edge/Application/msedge.exe",
            "/pf86/Microsoft/Edge/Application/msedge.exe",
            "/local/Microsoft/Edge/Application/msedge.exe",
            "/pf/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/pf86/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/local/BraveSoftware/Brave-Browser/Application/brave.exe",
            "/pf/Chromium/Application/chrome.exe",
            "/pf86/Chromium/Application/chrome.exe",
            "/local/Chromium/Application/chrome.exe",
            "/pf/Vivaldi/Application/vivaldi.exe",
            "/pf86/Vivaldi/Application/vivaldi.exe",
            "/local/Vivaldi/Application/vivaldi.exe",
            // Then the names of the PATH, with the ending that a program of Windows has, in the same order.
            "/bin/a/chrome.exe",
            "/bin/b/chrome.exe",
            "/bin/a/msedge.exe",
            "/bin/b/msedge.exe",
            "/bin/a/brave.exe",
            "/bin/b/brave.exe",
            "/bin/a/chromium.exe",
            "/bin/b/chromium.exe",
            "/bin/a/vivaldi.exe",
            "/bin/b/vivaldi.exe",
            // Last, what the registry names.
            "/there/chrome.exe",
        ]
    );
}

#[test]
fn windows_looks_for_no_name_that_another_system_has_and_a_program_of_windows_is_never_named_without_its_ending() {
    let places = win::Places { folders: folders(), registered: Vec::new() };
    let path = std::env::join_paths([whole("/bin/a")]).expect("a list of one folder");
    let all = candidates_in(None, None, Some(Path::new(&whole("/home/me"))), Some(&path), false, Some(&places));
    assert!(!all.is_empty());
    for found in &all {
        let name = found.file_name().and_then(|name| name.to_str()).expect("a name");
        assert!(name.ends_with(".exe"), "{found:?}");
        assert!(!name.contains("google-chrome") && !name.contains("brave-browser") && !name.contains("microsoft-edge"), "{found:?}");
    }
    // Not a Mac's applications, and not what a tool downloaded into a home.
    assert!(all.iter().all(|found| !found.to_string_lossy().contains(".app")), "{all:?}");
}

#[test]
fn a_windows_that_names_no_folder_and_has_no_path_and_no_registry_entry_has_no_place_to_look() {
    assert!(candidates_in(None, None, None, None, false, Some(&win::Places::default())).is_empty());
    // A folder that the PATH names with no drive is no folder from the root: it is left out, as everywhere.
    let path = std::env::join_paths(["bin"]).expect("a list of one folder");
    assert!(candidates_in(None, None, None, Some(&path), false, Some(&win::Places::default())).is_empty());
}

#[test]
fn a_browser_that_was_named_is_the_only_one_on_windows_and_an_empty_name_is_no_name() {
    let places = win::Places { folders: folders(), registered: Vec::new() };
    let named = std::ffi::OsString::from(whole("/mine/msedge.exe"));
    assert_eq!(candidates_in(None, Some(named.clone()), None, None, false, Some(&places)), [PathBuf::from(named)]);
    let none = candidates_in(None, None, None, None, false, Some(&places));
    assert_eq!(none.len(), 5 * 3, "five programs in each of three folders");
    assert_eq!(candidates_in(None, Some(std::ffi::OsString::new()), None, None, false, Some(&places)), none);
}

#[test]
fn a_path_that_the_registry_says_is_taken_out_of_its_quotes_and_a_word_with_nothing_in_it_names_nothing() {
    let path = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
    assert_eq!(win::registered_path(path), Some(PathBuf::from(path)));
    assert_eq!(win::registered_path(&format!("\"{path}\"")), Some(PathBuf::from(path)));
    assert_eq!(win::registered_path(&format!("  \"{path}\"  ")), Some(PathBuf::from(path)));
    for nothing in ["", "   ", "\"\"", "\" \""] {
        assert_eq!(win::registered_path(nothing), None, "{nothing:?}");
    }
}

#[cfg(windows)]
#[test]
fn the_registry_has_no_path_for_a_program_that_it_does_not_know_and_the_folders_are_the_ones_the_variables_name() {
    assert!(win::registered("no-browser-of-anyone-at-all.exe").is_empty());
    let here = win::Places::here();
    // Every Windows names its folder of programs, and each folder is there once.
    let program_files = PathBuf::from(std::env::var_os("ProgramFiles").expect("Windows names its folder of programs"));
    assert_eq!(here.folders.first(), Some(&program_files));
    for (at, folder) in here.folders.iter().enumerate() {
        assert!(!here.folders[..at].contains(folder), "{folder:?} twice");
    }
    for path in &here.registered {
        assert!(!path.as_os_str().is_empty());
    }
}

// ---- the command line of the browser

/// The arguments of a command, as text.
fn words_of(command: &std::process::Command) -> Vec<String> {
    command.get_args().map(|word| word.to_string_lossy().into_owned()).collect()
}

#[test]
fn the_flags_that_hand_a_browser_its_pipe_name_the_two_handles_in_decimal_and_the_one_it_reads_comes_first() {
    assert_eq!(win::pipe_flags(1234, 5678), ["--remote-debugging-pipe".to_string(), "--remote-debugging-io-pipes=1234,5678".to_string()]);
    // A handle is a number of the machine's own size, and the largest says in full.
    assert_eq!(win::pipe_flags(usize::MAX, 0)[1], format!("--remote-debugging-io-pipes={},0", usize::MAX));
}

#[test]
fn a_browser_is_run_headless_unless_it_is_headed_with_its_own_profile_and_the_flags_of_every_system_and_none_of_another_systems() {
    let dir = PathBuf::from(whole("/data/browser/default/profile"));
    let headless = win::command_for(Path::new("browser.exe"), &dir, false);
    let headed = win::command_for(Path::new("browser.exe"), &dir, true);
    assert_eq!(headless.get_program(), "browser.exe");
    let (headless, headed) = (words_of(&headless), words_of(&headed));
    assert!(headless.iter().any(|word| word == "--headless=new"), "a browser that is not headed has no window: {headless:?}");
    assert!(headed.iter().all(|word| !word.starts_with("--headless")), "a headed browser is shown: {headed:?}");
    for words in [&headless, &headed] {
        assert!(words.contains(&format!("--user-data-dir={}", dir.display())), "{words:?}");
        for flag in FLAGS {
            assert!(words.iter().any(|word| word == flag), "{flag} is told to it: {words:?}");
        }
        assert_eq!(words.last().map(String::as_str), Some("about:blank"));
        // The pipe is handed over when the browser is started, and not before: the handles are not made yet.
        assert!(words.iter().all(|word| !word.starts_with("--remote-debugging")), "{words:?}");
        // Nothing for a Mac's keychain, a Linux's password store or the sandbox of a container.
        assert!(words.iter().all(|word| !word.contains("keychain") && !word.contains("password-store") && word != "--no-sandbox"), "{words:?}");
    }
    let only_headless: Vec<&String> = headless.iter().filter(|word| !headed.contains(word)).collect();
    assert_eq!(only_headless, ["--headless=new"], "headed or not, it is told the same but the one flag");
}

// ---- the pipe and the job, on Windows, with a stand-in for the browser
//
// The stand-in is THIS test program, started again with `--exact` and told what to be by its environment (`CURSIO_TEST_STAND_IN`), as the tests of the server
// are: a test has no browser to start, and what is tried here is the pipe that the host talks to a browser on, and the job that ends the browser with the host.
// It is started by the very call that starts a browser (`win::start_with_pipes`), so it is handed its pipe by the very flags (they come after a `--`, where the
// harness takes what it is given for words to match test names), finds its two handles in them, and says back what it is told.

#[cfg(windows)]
mod on_windows {
    use super::*;
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, RawHandle};
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::sync::{Mutex, mpsc};
    use std::time::{Duration, Instant};

    use crate::testkit::scratch::Scratch;
    use crate::testkit::slack_for;

    /// Set in a child that is to be a stand-in: `echo` (a browser that ends when what it is asked is at its end), `stubborn` (one that takes no notice of that and
    /// stays), `sleeper` (only a program that runs) or `host` (the host of a browser, which the last test ends by force).
    const ROLE: &str = "CURSIO_TEST_STAND_IN";
    /// The folder in which the `host` writes the numbers of the programs that it started.
    const HOME: &str = "CURSIO_TEST_STAND_IN_HOME";
    const STAND_IN: &str = "browser_protocol::win_tests::on_windows::a_child_is_the_stand_in_for_a_browser_or_its_host_when_the_test_that_started_it_asks";

    /// The tests of this module one at a time. A program that is started while the ends of a pipe are inheritable has them too, and a test that started one in the
    /// moments of another's would find the end of that pipe later than it should.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// This test program again, to be the stand-in `role`, with nothing to read or write on the standard handles. What is put after the `--` is the flags that
    /// hand it its pipe.
    fn stand_in_command(role: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().expect("this test program"));
        command
            .args(["--exact", STAND_IN, "--nocapture", "--test-threads=1", "--"])
            .env(ROLE, role)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    /// What a child that is this test program says and does when `CURSIO_TEST_STAND_IN` is set. It does nothing in a plain run of the tests.
    #[test]
    fn a_child_is_the_stand_in_for_a_browser_or_its_host_when_the_test_that_started_it_asks() {
        let Some(role) = std::env::var_os(ROLE) else { return };
        match role.to_str() {
            Some("echo") => stand_in(false),
            Some("stubborn") => stand_in(true),
            Some("sleeper") => std::thread::sleep(Duration::from_secs(120)),
            Some("host") => the_host(),
            other => panic!("there is no stand-in called {other:?}"),
        }
    }

    /// The browser: it finds its two handles in the flags, as a browser does, reads what it is asked up to each zero byte and says it back (a message that is `spawn` is
    /// answered with the number of a program that it starts, so that a test sees what the job ends), and ends when what it is asked is at its end, telling it first.
    /// A `stubborn` one then stays, as a browser that did not see the end would.
    fn stand_in(stubborn: bool) {
        let flags: Vec<String> = std::env::args().collect();
        assert!(flags.iter().any(|flag| flag == "--remote-debugging-pipe"), "{flags:?}");
        let pipes = flags.iter().find_map(|flag| flag.strip_prefix("--remote-debugging-io-pipes=")).expect("the flag that names the two handles");
        let (read, write) = pipes.split_once(',').expect("two handles");
        let handle = |number: &str| number.parse::<usize>().expect("a number in decimal") as RawHandle;
        // SAFETY: the two handles are the ones that the flag says this program was started with: open, and nobody's else here; each is taken once.
        let (mut input, mut output) = unsafe { (File::from_raw_handle(handle(read)), File::from_raw_handle(handle(write))) };
        let mut splitter = Splitter::default();
        let mut buffer = [0_u8; 4096];
        let mut said = |bytes: &[u8]| {
            output.write_all(bytes).and_then(|()| output.write_all(&[0])).expect("what is said is written");
        };
        let mut sleepers = Vec::new();
        loop {
            let got = match input.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(got) => got,
            };
            for message in splitter.feed(&buffer[..got]) {
                if message == b"spawn" {
                    let mut sleeper = stand_in_command("sleeper");
                    let sleeper = sleeper.spawn().expect("a sleeper starts");
                    said(sleeper.id().to_string().as_bytes());
                    sleepers.push(sleeper);
                } else {
                    said(&message);
                }
            }
        }
        said(b"the end of what was asked");
        if stubborn {
            std::thread::sleep(Duration::from_secs(120));
        }
    }

    /// The host that the last test ends by force: it starts a stubborn stand-in on its pipe and holds it, as `serve` does, has it start a program, writes the numbers of
    /// the two to `HOME`, and waits to be ended.
    fn the_host() {
        let home = PathBuf::from(std::env::var_os(HOME).expect("the folder of the test"));
        let started = win::start_with_pipes(&mut stand_in_command("stubborn")).expect("the stand-in starts on its pipe");
        let held = win::hold(&started.child);
        assert!(held.is_some(), "the stand-in is held");
        let mut to = started.to;
        let said = listen(started.from);
        to.write_all(b"spawn\0").expect("what is asked is written");
        let sleeper = String::from_utf8(said.next().expect("the number of a program")).expect("text");
        std::fs::write(home.join("numbers"), format!("{} {sleeper}", started.child.id())).expect("the numbers are written");
        // The test ends this program by force, and nothing of it runs after that.
        std::thread::sleep(Duration::from_secs(120));
        drop(held);
    }

    /// A program that a test started: ended, and waited for, when this is dropped, so that a test that fails leaves nothing running.
    struct Reaped(Child);

    impl Drop for Reaped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Programs that a stand-in started: ended when this is dropped, if they still run (what the job is to end, but a test that fails leaves none).
    struct Sleepers(Vec<u32>);

    impl Drop for Sleepers {
        fn drop(&mut self) {
            for pid in &self.0 {
                let _ = crate::os_process::kill_hard(*pid as crate::os_process::Pid);
            }
        }
    }

    /// What a stand-in says, read on a thread of its own (a read of a pipe has no time limit) and given a message at a time, each ended by a zero byte as a browser's
    /// are. `None` is the end of what is said.
    struct Said(mpsc::Receiver<Option<Vec<u8>>>);

    fn listen(mut from: File) -> Said {
        let (tell, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let mut splitter = Splitter::default();
            let mut buffer = [0_u8; 4096];
            loop {
                match from.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(got) => {
                        for message in splitter.feed(&buffer[..got]) {
                            if tell.send(Some(message)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            let _ = tell.send(None);
        });
        Said(heard)
    }

    impl Said {
        /// The next message, or `None` at the end of what is said. A stand-in that says nothing in time fails the test.
        fn next(&self) -> Option<Vec<u8>> {
            self.0.recv_timeout(slack_for(Duration::from_secs(20))).expect("the stand-in said something in time")
        }
    }

    /// How a stand-in ended, waited for for as long as a quiet machine needs and a little more.
    fn ended(child: &mut Child) -> ExitStatus {
        let until = Instant::now() + slack_for(Duration::from_secs(20));
        loop {
            if let Some(status) = child.try_wait().expect("the stand-in can be asked after") {
                return status;
            }
            assert!(Instant::now() < until, "the stand-in did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Asks the stand-in to start a program, and the number of it.
    fn a_program_is_started(to: &mut File, said: &Said) -> u32 {
        to.write_all(b"spawn\0").expect("what is asked is written");
        String::from_utf8(said.next().expect("the number of a program")).expect("text").parse().expect("a number")
    }

    fn runs(pid: u32) -> bool {
        crate::os_process::is_alive(pid as crate::os_process::Pid)
    }

    /// Whether the program is gone within the time that it is given: a program that is ended by the system is gone at once, and a slow machine is allowed more.
    fn goes_away(pid: u32) -> bool {
        let until = Instant::now() + slack_for(Duration::from_secs(20));
        while runs(pid) {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    #[test]
    fn what_is_written_to_the_pipe_comes_back_and_each_side_sees_when_the_other_is_gone_and_the_hosts_own_ends_are_the_hosts_alone() {
        let _alone = one_at_a_time();
        let mut command = stand_in_command("echo");
        let started = win::start_with_pipes(&mut command).expect("the stand-in starts on its pipe");
        let mut child = Reaped(started.child);
        // The flags that were given name the two handles by number, in decimal.
        let words = words_of(&command);
        assert!(words.iter().any(|word| word == "--remote-debugging-pipe"), "{words:?}");
        let pipes = words.iter().find_map(|word| word.strip_prefix("--remote-debugging-io-pipes=")).expect("the flag that names the handles");
        let numbers: Vec<usize> = pipes.split(',').map(|number| number.parse().expect("a number in decimal")).collect();
        assert_eq!(numbers.len(), 2, "{pipes}");
        assert_ne!(numbers[0], numbers[1]);
        // No program is to have the host's own ends: they are not inheritable, and neither of them is a handle that the browser was told of.
        assert!(!win::is_inheritable(&started.to).expect("the flags of a handle"));
        assert!(!win::is_inheritable(&started.from).expect("the flags of a handle"));
        for own in [started.to.as_raw_handle() as usize, started.from.as_raw_handle() as usize] {
            assert!(!numbers.contains(&own), "{own} is the host's, and the stand-in was told {pipes}");
        }
        let mut to = started.to;
        let said = listen(started.from);
        let asked: &[u8] = br#"{"id":1,"method":"Browser.getVersion"}"#;
        to.write_all(asked).expect("what is asked is written");
        to.write_all(&[0]).expect("the end of it is written");
        assert_eq!(said.next().as_deref(), Some(asked));
        // Two messages in a piece and one in two are each whole when they are read.
        to.write_all(b"one\0tw").expect("written");
        to.write_all(b"o\0").expect("written");
        assert_eq!(said.next().as_deref(), Some(&b"one"[..]));
        assert_eq!(said.next().as_deref(), Some(&b"two"[..]));
        // The host lets go of its end: the stand-in reads the end of what it is asked, says so and ends, and then the end of what it says is read here. Had the
        // stand-in been handed the host's end it would hold that pipe open itself and wait for ever; had the host kept the stand-in's ends, what it says would
        // never be at its end.
        drop(to);
        assert_eq!(said.next().as_deref(), Some(&b"the end of what was asked"[..]));
        assert_eq!(said.next(), None, "the end of what the stand-in says is seen when it is gone");
        let status = ended(&mut child.0);
        assert!(status.success(), "{status:?}");
    }

    #[test]
    fn the_conversation_with_a_browser_goes_over_the_pipe_that_the_flags_hand_it_and_ends_with_it() {
        let _alone = one_at_a_time();
        let started = win::start_with_pipes(&mut stand_in_command("echo")).expect("the stand-in starts on its pipe");
        let child = Reaped(started.child);
        let cdp = Cdp::new(started.to, started.from);
        // What the stand-in says back is the request itself, which has an id and no result: what `route` makes of that is a null that was answered.
        for _ in 0..3 {
            let answered = cdp.call_within(None, "Browser.getVersion", json!({}), slack_for(Duration::from_secs(20)));
            assert_eq!(answered, Ok(Value::Null));
        }
        assert!(!cdp.gone());
        // The browser is ended, as one that was closed is: the conversation is over, and the host is told so.
        drop(child);
        let until = Instant::now() + slack_for(Duration::from_secs(20));
        while !cdp.gone() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(cdp.gone(), "the end of the browser is seen by the host");
    }

    #[test]
    fn a_browser_and_what_it_started_before_and_after_it_was_held_are_ended_when_what_holds_them_is_dropped_and_not_before() {
        let _alone = one_at_a_time();
        let started = win::start_with_pipes(&mut stand_in_command("echo")).expect("the stand-in starts on its pipe");
        let child = Reaped(started.child);
        let mut to = started.to;
        let said = listen(started.from);
        // One program was started before the browser was held, and is put in the job by its number; one is started after, and joins the job by itself.
        let before = a_program_is_started(&mut to, &said);
        let held = win::hold(&child.0).expect("the stand-in is held");
        let after = a_program_is_started(&mut to, &said);
        let everyone = [child.0.id(), before, after];
        let _left = Sleepers(vec![before, after]);
        for pid in everyone {
            assert!(runs(pid), "{pid} runs while it is held");
        }
        std::thread::sleep(Duration::from_millis(300));
        for pid in everyone {
            assert!(runs(pid), "{pid} runs for as long as it is held");
        }
        drop(held);
        for pid in everyone {
            assert!(goes_away(pid), "{pid} is ended with the job");
        }
    }

    #[test]
    fn a_browser_and_what_it_started_end_with_the_host_that_held_them_when_the_host_is_ended_by_force() {
        let _alone = one_at_a_time();
        let home = Scratch::new("browser-host-ended");
        std::fs::create_dir_all(home.path()).expect("the folder of the test");
        let mut command = Command::new(std::env::current_exe().expect("this test program"));
        command
            .args(["--exact", STAND_IN, "--nocapture", "--test-threads=1"])
            .env(ROLE, "host")
            .env(HOME, home.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut host = Reaped(command.spawn().expect("the host starts"));
        // The host says what it started when it has: the browser and the program that the browser started.
        let until = Instant::now() + slack_for(Duration::from_secs(30));
        let (browser, started) = loop {
            let numbers = std::fs::read_to_string(home.path().join("numbers")).unwrap_or_default();
            let numbers: Vec<u32> = numbers.split_whitespace().filter_map(|number| number.parse().ok()).collect();
            if let [browser, started] = numbers[..] {
                break (browser, started);
            }
            assert!(Instant::now() < until, "the host said what it started");
            std::thread::sleep(Duration::from_millis(50));
        };
        let _left = Sleepers(vec![browser, started]);
        assert!(runs(browser) && runs(started), "both run while the host does");
        // A browser that took no notice of the end of its pipe (the host is gone, and the pipe with it) would stay; the job is what ends it.
        host.0.kill().expect("the host is ended by force: nothing of it runs after that");
        let _ = host.0.wait();
        assert!(goes_away(browser), "the browser ends with its host");
        assert!(goes_away(started), "what the browser started ends with its host");
    }
}
