//! Looking for a computer again, and again, and what a computer that is dead or slow does to the others (`night_computer_wire_hostile`, the
//! matrix's parts d and e). The refusals come from a stand-in for ssh that says what ssh says (the REAL `remote::connect_with` reads them),
//! the reconnections are a far end that the test writes or a real `Server` of this build, and what is counted is what the window can see:
//! the links that were told, what a pane was told, how often the far end was started, the threads of the session and, in a process of
//! its own where nothing else runs, the threads and the open files of the whole program after a thousand sessions.

use super::hostile_kit::*;
use super::*;
use crate::remote::Needs;
use crate::testkit::scratch::Scratch;

/// Everything that holds a session's state: the handles, and each thread that works for it.
fn holders(session: &Session) -> usize {
    Arc::strong_count(&session.shared)
}

#[cfg(unix)]
fn ended_within(session: &Session, handles: usize, wait: Duration) -> bool {
    within(wait, || holders(session) <= handles)
}

/// A stand-in that is a good far end on its first start and whenever the file `ok` is in its folder, and says `said` and fails otherwise.
#[cfg(unix)]
fn good_once(name: &str, said: &str) -> StandIn {
    let far = StandIn::new(
        name,
        7,
        vec![info(7)],
        &format!("{TRY}\nif [ \"$n\" = 1 ] || [ -e \"$D/ok\" ]; then {READY_THEN_WELCOME}; fi\ncat \"$D/said.txt\" >&2\nexit 255"),
    );
    far.put("said.txt", format!("{said}\n"));
    far
}

#[test]
fn the_count_of_starts_is_a_number_while_the_script_that_keeps_it_rewrites_it() {
    // The script of a stand-in truncates its file and writes the number a moment later, as `std::fs::write` does: a reader that came between
    // the two saw nothing and counted no start (6 reads in 100 of a file that a shell rewrites without a pause, measured).
    let dir = Scratch::new("count-rewritten");
    let path = dir.create().join("n");
    std::fs::write(&path, "1\n").unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (path, stop) = (path.clone(), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut n = 1;
            while !stop.load(Ordering::Relaxed) {
                n += 1;
                std::fs::write(&path, format!("{n}\n")).unwrap();
            }
        })
    };
    let counts: Vec<usize> = (0..3000).map(|_| count_in(&path)).collect();
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
    assert!(counts.iter().all(|count| *count >= 1), "a read of the count found nothing in {} of {} reads", counts.iter().filter(|count| **count == 0).count(), counts.len());
    assert_eq!(count_in(&dir.path().join("not-there")), 0, "a file that is not there is no start yet");
}

#[cfg(unix)]
#[test]
fn what_ssh_says_to_a_window_that_was_up_is_said_once_when_no_waiting_mends_it_and_the_tries_stop_until_asked() {
    let refusals: Vec<&(&str, &str, Option<Needs>)> = super::hostile_banner_tests::REFUSALS.iter().filter(|(.., needs)| needs.is_some()).collect();
    assert!(refusals.len() >= 5, "the table of refusals lost its rows");
    // One at a time, each with the seconds that it takes to be sure that nothing more is tried: in threads, so that they are not summed.
    std::thread::scope(|scope| {
        for (name, said, needs) in refusals {
            scope.spawn(move || {
                let needs = needs.expect("a refusal that no waiting mends");
                let far = good_once(name, said);
                let session = far.session(Duration::from_secs(10), Pace::FAR).unwrap_or_else(|error| panic!("{name}: {error}"));
                let mut news = session.news();
                let (_sink, mut pane) = pane_of(&session, 7);
                session.sever();
                assert!(within(Duration::from_secs(8), || matches!(session.condition(), Condition::Stuck { .. })), "{name}: {:?}", session.condition());
                let Condition::Stuck { short, said: hint } = session.condition() else { unreachable!() };
                assert_eq!(short, needs.short(), "{name}");
                assert_eq!(hint, needs.hint(&machine().host), "{name}");
                assert!(!hint.contains("os error"), "{name}: {hint}");
                // Nothing more is tried: the far end was started twice (the first conversation, and the one that was refused).
                std::thread::sleep(Duration::from_millis(1500));
                assert_eq!(far.tries(), 2, "{name}: the window went on asking a computer that said no");
                assert_eq!(links(&mut news), vec![Condition::Mending { tries: 1 }, session.condition()], "{name}: said once");
                assert_eq!(told(&mut pane), vec!["reconnecting"], "{name}: the pane is told once");
                // A person says that it is mended: one more try, and the window is back.
                far.put("ok", "");
                session.reconnect_now();
                assert!(within(Duration::from_secs(8), || session.condition() == Condition::Up), "{name}: {:?}", session.condition());
                assert_eq!(far.tries(), 3, "{name}");
                assert_eq!(told(&mut pane), vec!["reconnected"], "{name}");
            });
        }
    });
}

#[cfg(unix)]
#[test]
fn what_ssh_says_that_waiting_may_mend_is_tried_again_with_growing_pauses_and_the_pane_is_told_once() {
    // The second try is after 0.75 s at the least and the third after 1.5 s more (`pause_before`): a call of the window's own thread that
    // waited for a pause would wait for all of it, and a quarter of a second is where it is held (`never_held`).
    never_held(HELD, "while the computer was looked for", || {
        let far = good_once("refused", "ssh: connect to host devbox.example.com port 22: Connection refused");
        let session = far.session(Duration::from_secs(10), Pace::FAR).expect("the first conversation");
        let mut news = session.news();
        let (_sink, mut pane) = pane_of(&session, 7);
        let (_, longest) = {
            session.sever();
            // The 4.5 s are counted from the first try after the cut: a far end that is started late (every program is, on a busy runner)
            // would otherwise spend them before its second start, and the starts counted below would be too few for a pace that held.
            let (started, before) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(8)), || far.tries() >= 2);
            assert!(started, "the first try after the cut never started the far end");
            let (_, during) = watch_calls(&session, Duration::from_millis(4500), || false);
            (false, before.max(during))
        };
        // Tries at once, after about a second and after about two more: the first conversation, and three that were refused, at the most four.
        let tries = far.tries();
        assert!((3..=5).contains(&tries), "{tries} starts of the far end in 4.5 s");
        let seen = links(&mut news);
        assert!(seen.iter().all(|link| matches!(link, Condition::Mending { .. })), "{seen:?}");
        assert!((tries - 1..=tries).contains(&seen.len()), "each try is told as it is made, and not more often: {seen:?}");
        assert_eq!(told(&mut pane), vec!["reconnecting"], "the pane is told that it is being looked for once, not for each try");
        // And it is back when the computer is.
        far.put("ok", "");
        assert!(within(Duration::from_secs(12), || session.condition() == Condition::Up), "{:?}", session.condition());
        assert_eq!(told(&mut pane), vec!["reconnected"]);
        longest
    });
}

#[cfg(unix)]
#[test]
fn a_far_end_that_is_not_ready_when_the_window_lets_go_of_it_is_waited_for_no_longer_than_it_was_given_and_leaves_no_ghost() {
    // The first start is good; the second says nothing for ever. The window lets go of the computer while it waits for the ready line.
    let far = StandIn::new(
        "let-go",
        7,
        vec![info(7)],
        &format!("{TRY}\nif [ \"$n\" = 1 ]; then {READY_THEN_WELCOME}; fi\nexec sleep 60"),
    );
    let session = far.session(Duration::from_secs(2), Pace::FAR).expect("the first conversation");
    let mut pane = pane_of(&session, 7).1;
    let seen = (*session).clone();
    session.sever();
    assert!(within(Duration::from_secs(5), || far.tries() == 2), "the far end was not asked for again");
    session.close();
    // The wait for the ready line has its end at the 2 s that it was given; then the thread of the session ends, and the far end with it.
    assert!(ended_within(&seen, 2, Duration::from_secs(8)), "{} holders after the window let go", holders(&seen));
    let pid = far.pid().expect("the far end began");
    assert!(within(Duration::from_secs(5), || !alive(pid)), "the far end that said nothing is still running");
    assert_eq!(told(&mut pane).last().copied(), Some("lost"));
}

#[test]
fn a_connection_that_is_cut_again_and_again_is_mended_each_time_and_nothing_stays_behind() {
    never_held(HELD, "while the connection was cut and mended twelve times", || {
        let far = scripted(|_, mut write, read| {
            let _ = std::io::Write::write_all(&mut write, &welcome_bytes(7, vec![info(7)]));
            let mut read = read;
            let _ = std::io::copy(&mut read, &mut std::io::sink());
        });
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
        let mut news = session.news();
        let (_sink, mut pane) = pane_of(&session, 7);
        let baseline = holders(&session);
        let mut longest = Duration::ZERO;
        for round in 1..=12 {
            session.sever();
            let (mended, calls) = watch_calls(&session, crate::testkit::slack_for(Duration::from_secs(8)), || far.connects.load(Ordering::SeqCst) > round && session.condition() == Condition::Up);
            longest = longest.max(calls);
            assert!(mended, "round {round}: {:?}", session.condition());
            assert!(within(Duration::from_secs(2), || holders(&session) == baseline), "round {round}: {} holders of {baseline}: a thread of the session was left behind", holders(&session));
        }
        let seen = links(&mut news);
        assert_eq!(seen.len(), 24, "{seen:?}");
        assert!(seen.chunks(2).all(|pair| pair == [Condition::Mending { tries: 1 }, Condition::Up]), "{seen:?}");
        assert_eq!(told(&mut pane), ["reconnecting", "reconnected"].repeat(12));
        longest
    });
}

#[test]
fn a_server_that_hangs_up_as_soon_as_it_has_said_welcome_is_not_called_back_faster_than_four_times_a_second() {
    // It greets and closes, for ever. The window mends at once the first time and then waits a quarter of a second between mends: the
    // pane's veil comes and goes at most four times in a second (the bound that is kept; what the person sees of it is `For him`). A call of
    // the window's own thread that waited for such a pause would wait for all of it, so half of it is where the call is held: it is
    // the shortest wait that these tests hold a call to, and `never_held` makes it three tries.
    never_held(HELD / 2, "while a server that hangs up was called back", || {
        let far = scripted(|_, mut write, _read| {
            let _ = std::io::Write::write_all(&mut write, &welcome_bytes(7, vec![info(7)]));
        });
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
        let (_sink, mut pane) = pane_of(&session, 7);
        let began = Instant::now();
        let (_, longest) = watch_calls(&session, Duration::from_secs(3), || false);
        let connects = far.connects.load(Ordering::SeqCst);
        let seconds = began.elapsed().as_secs_f64();
        assert!((connects as f64) <= seconds * 4.0 + 3.0, "{connects} connections in {seconds:.1} s");
        assert!(connects >= 3, "a server that hangs up was not called back: {connects}");
        let told = told(&mut pane);
        assert!(told.len() <= connects * 2, "{told:?}");
        longest
    });
}

#[cfg(unix)]
#[test]
fn a_computer_that_is_dead_does_not_slow_the_one_that_is_not_and_is_not_asked_in_a_tight_loop() {
    // The dead one waits 0.75 s at the least before its second try and 1.5 s before its third: a call on the live window that waited for
    // what the dead one waits for would wait for all of it, and a quarter of a second is where it is held.
    never_held(HELD, "of the live computer while a dead one was looked for", || {
        let live = RealFar::new(Filter::Straight);
        let window = live.session(Duration::from_secs(5), Duration::from_secs(5)).expect("a real server of this build");
        let dead_far = good_once("dead", "ssh: connect to host devbox.example.com port 22: Connection refused");
        let dead = dead_far.session(Duration::from_secs(10), Pace::FAR).expect("the first conversation");
        dead.sever();
        // The dead one is looked for, with its own pauses, for as long as the other is asked and typed to.
        let before = heard_at(&window);
        window.request(&Request::List);
        let (_, longest) = watch_calls(&window, Duration::from_millis(3500), || false);
        assert!(heard_at(&window) > before, "the live computer was not heard while the dead one was looked for");
        assert_eq!(window.condition(), Condition::Up);
        assert_eq!(live.connects.load(Ordering::SeqCst), 1);
        assert!(matches!(dead.condition(), Condition::Mending { .. }), "{:?}", dead.condition());
        assert!(dead_far.tries() <= 5, "{} starts of a dead computer in 3.5 s", dead_far.tries());
        longest
    });
}

#[test]
fn a_window_that_never_reads_does_not_slow_another_window_on_the_same_computer() {
    never_held(HELD, "of the window that listens while another did not", || {
        let far = RealFar::new(Filter::Straight);
        let other = far.session(Duration::from_secs(5), Duration::from_secs(5)).expect("a real server of this build");
        // A window that asks a great deal and listens to nothing: the server's answers to it fill the line and are not read.
        let (stalled, serving) = UnixStream::pair().expect("a pair");
        let server = far.server().clone();
        std::thread::spawn(move || server.serve(serving));
        let mut writes = stalled.try_clone().expect("a clone");
        std::io::Write::write_all(&mut writes, &wire::control(&Request::Hello { version: wire::VERSION, outside: true, native: false, tabs: true })).expect("hello");
        let asker = std::thread::spawn(move || {
            let list = wire::control(&Request::List);
            for _ in 0..20_000 {
                if std::io::Write::write_all(&mut writes, &list).is_err() {
                    break;
                }
            }
        });
        let before = heard_at(&other);
        other.request(&Request::List);
        let (answered, longest) = watch_calls(&other, crate::testkit::slack_for(Duration::from_secs(5)), || heard_at(&other) > before);
        assert!(answered, "a window that listens was not answered while another did not");
        assert_eq!(other.condition(), Condition::Up);
        // Let go of the stalled one, so that the server's thread for it ends and the asker stops.
        let _ = stalled.shutdown(std::net::Shutdown::Both);
        let _ = asker.join();
        longest
    });
}

/// How many files the program has open and how many threads it runs, from the system's own count.
#[cfg(target_os = "macos")]
fn counts() -> (usize, usize) {
    // SAFETY: plain system calls on the program's own id, with buffers of the size that is said; a count that cannot be had is 0.
    unsafe {
        let pid = libc::getpid();
        let size = std::mem::size_of::<libc::proc_fdinfo>();
        let wanted = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        let room = (wanted.max(0) as usize) / size + 16;
        let mut files: Vec<libc::proc_fdinfo> = vec![std::mem::zeroed(); room];
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, files.as_mut_ptr().cast(), (room * size) as libc::c_int);
        let mut task: libc::proc_taskinfo = std::mem::zeroed();
        let task_size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let had = libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, (&raw mut task).cast(), task_size);
        ((got.max(0) as usize) / size, if had == task_size { task.pti_threadnum.max(0) as usize } else { 0 })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn counts() -> (usize, usize) {
    let files = std::fs::read_dir("/proc/self/fd").map(|dir| dir.count()).unwrap_or(0);
    let threads = std::fs::read_dir("/proc/self/task").map(|dir| dir.count()).unwrap_or(0);
    (files, threads)
}

/// The same on Windows: the handles the program holds (a socket is one, as a file is) from the system's count, and the threads of the program
/// from the snapshot that the system takes of every thread there is.
#[cfg(windows)]
fn counts() -> (usize, usize) {
    use std::ffi::c_void;
    #[repr(C)]
    struct ThreadEntry {
        size: u32,
        usage: u32,
        thread: u32,
        owner: u32,
        base_priority: i32,
        delta_priority: i32,
        flags: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
        fn GetProcessHandleCount(process: *mut c_void, count: *mut u32) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Thread32First(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn Thread32Next(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    const SNAPSHOT_OF_THREADS: u32 = 0x4;
    // SAFETY: plain system calls on the program's own id, with an entry of the size that is said; a count that cannot be had is 0, and the snapshot is closed.
    unsafe {
        let mut handles = 0_u32;
        let files = if GetProcessHandleCount(GetCurrentProcess(), &mut handles) != 0 { handles as usize } else { 0 };
        let me = GetCurrentProcessId();
        let mut threads = 0;
        let snapshot = CreateToolhelp32Snapshot(SNAPSHOT_OF_THREADS, 0);
        if snapshot as usize != usize::MAX {
            let size = size_of::<ThreadEntry>() as u32;
            let mut entry = ThreadEntry { size, usage: 0, thread: 0, owner: 0, base_priority: 0, delta_priority: 0, flags: 0 };
            let mut more = Thread32First(snapshot, &mut entry) != 0;
            while more {
                if entry.owner == me {
                    threads += 1;
                }
                entry.size = size;
                more = Thread32Next(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        (files, threads)
    }
}

/// The work of the test below, in a process of its own (`--ignored --exact`): nothing else runs there, so the counts are the work's.
#[test]
#[ignore = "run by a_thousand_sessions_leave_no_thread_and_no_descriptor, in a process of its own"]
fn a_thousand_sessions_child() {
    let far = scripted(|_, mut write, read| {
        let _ = std::io::Write::write_all(&mut write, &welcome_bytes(7, vec![info(7)]));
        let mut read = read;
        let _ = std::io::copy(&mut read, &mut std::io::sink());
    });
    // One session of each kind first, so that what a process keeps for good (the allocator's threads, the first of everything) is counted
    // before and not after.
    drop(far.session(Duration::from_millis(500), Duration::from_millis(500)));
    std::thread::sleep(Duration::from_millis(300));
    let (files_before, threads_before) = counts();
    for _ in 0..1000 {
        let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
        let (_sink, _pane) = pane_of(&session, 7);
        session.input(7, b"x");
        session.close();
    }
    // And one session that is cut and mended thirty times, which makes a new connection each time.
    let session = far.session(Duration::from_secs(5), Duration::from_secs(5));
    for round in 1..=30 {
        let was = far.connects.load(Ordering::SeqCst);
        session.sever();
        assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) > was && session.condition() == Condition::Up), "round {round}");
    }
    session.close();
    // What the sessions' threads and the far ends' threads still have to do, they do in a moment.
    within(Duration::from_secs(10), || counts().1 <= threads_before + 2);
    let (files_after, threads_after) = counts();
    println!("COUNTS files {files_before} {files_after} threads {threads_before} {threads_after} connects {}", far.connects.load(Ordering::SeqCst));
}

#[test]
fn a_thousand_sessions_leave_no_thread_and_no_descriptor() {
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = std::process::Command::new(program)
        .args(["--exact", &format!("{module}::a_thousand_sessions_child"), "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("COUNTS ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no counts in:\n{said}"));
    let numbers: Vec<usize> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [files_before, files_after, threads_before, threads_after, connects] = numbers[..] else { panic!("{line}") };
    assert!(connects >= 1031, "{line}");
    assert!(files_after <= files_before + 4, "{line}: files were left open");
    assert!(threads_after <= threads_before + 4, "{line}: threads were left running");
}

/// Keeps a line open until the window lets go of it.
fn keep_open(mut read: BufReader<UnixStream>) {
    let _ = std::io::copy(&mut read, &mut std::io::sink());
}

#[test]
fn a_server_of_another_version_found_at_a_mend_is_said_once_and_not_asked_again_until_a_person_asks() {
    // The Cursio on the far computer was put there in another version while the window was away. What that server says to the hello is its own
    // error, in words, and then it closes the line: no waiting mends it, so the chip says it once and nothing more is tried.
    let said = "the session server speaks version 3, this window 2; end it with `cursio --kill-server` there, and start it again";
    let mended = Arc::new(AtomicBool::new(false));
    let far = scripted({
        let mended = mended.clone();
        move |number, mut write, read| {
            if number == 0 || mended.load(Ordering::SeqCst) {
                let _ = std::io::Write::write_all(&mut write, &welcome_bytes(7, vec![info(7)]));
                keep_open(read);
            } else {
                let _ = std::io::Write::write_all(&mut write, &wire::control(&Reply::Error { pane: None, message: said.into() }));
            }
        }
    });
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    let mut news = session.news();
    let (_sink, mut pane) = pane_of(&session, 7);
    session.sever();
    assert!(within(Duration::from_secs(8), || matches!(session.condition(), Condition::Stuck { .. })), "{:?}", session.condition());
    let Condition::Stuck { short, said: hint } = session.condition() else { unreachable!() };
    assert_eq!(short, Needs::Build.short());
    assert_eq!(hint, Needs::Build.hint(&machine().host));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(far.connects.load(Ordering::SeqCst), 2, "the window went on asking a server that speaks another version");
    assert_eq!(links(&mut news), vec![Condition::Mending { tries: 1 }, session.condition()], "said once");
    assert_eq!(told(&mut pane), vec!["reconnecting"], "the pane is told once");
    mended.store(true, Ordering::SeqCst);
    session.reconnect_now();
    assert!(within(Duration::from_secs(8), || session.condition() == Condition::Up), "{:?}", session.condition());
    assert_eq!(far.connects.load(Ordering::SeqCst), 3);
}

#[test]
fn a_pane_that_went_with_an_old_server_is_not_asked_for_again_from_the_new_one_at_a_later_mend() {
    // The far computer's server ended and another came up in its place (the machine was started again): the panes of the old one are gone, and
    // each says so once. Then the line is cut again, as a laptop's is when it sleeps, and the new server is found again. That is the server
    // that the window knows now, and a pane that is lost is no pane of it, whatever number it has there (the new server numbers its own panes
    // from the first, and a pane of it may have the same number): it is not asked for, and not told that it is back.
    let heard: Arc<Mutex<Vec<(usize, Request)>>> = Arc::default();
    let far = scripted({
        let heard = heard.clone();
        move |number, mut write, mut read| {
            let id = if number == 0 { 7 } else { 8 };
            if std::io::Write::write_all(&mut write, &welcome_bytes(id, Vec::new())).is_err() {
                return;
            }
            while let Ok(raw) = wire::read_raw(&mut read) {
                if let Ok(wire::Incoming::Request(request)) = raw.into_incoming() {
                    lock(&heard).push((number, request));
                }
            }
        }
    });
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    let (_sink, mut pane) = pane_of(&session, 3);
    session.sever();
    assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) == 2 && session.condition() == Condition::Up), "{:?}", session.condition());
    assert_eq!(session.server_id(), 8);
    assert_eq!(told(&mut pane), vec!["reconnecting", "lost"]);
    session.sever();
    assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) == 3 && session.condition() == Condition::Up), "{:?}", session.condition());
    // What a window says to a server it knows ends with the question for the panes that are there: when that has come, the far end has heard
    // all of what the mend said.
    assert!(within(Duration::from_secs(5), || lock(&heard).iter().any(|(number, request)| *number == 2 && matches!(request, Request::List))));
    let asked = lock(&heard).iter().any(|(number, request)| *number == 2 && matches!(request, Request::Attach { pane: 3, .. }));
    assert!(!asked, "a pane that was lost was asked for from the server that never had it");
    assert_eq!(told(&mut pane), Vec::<&str>::new(), "a pane that was lost hears nothing of the mends that come after");
}

/// What a far end heard, as a line each, with the number of the connection that said it.
type Heard = Arc<Mutex<Vec<(usize, String)>>>;

fn said_by(heard: &Heard) -> Vec<(usize, String)> {
    lock(heard).clone()
}

/// A far end that welcomes each connection with the server id that `server` gives for its number (a connection after the first only once
/// `late` has passed, so that the window is mending for that long), and keeps every word it hears as a line.
fn listening_far(server: impl Fn(usize) -> u64 + Send + Sync + 'static, late: Duration) -> (Scripted, Heard) {
    let heard: Heard = Arc::default();
    let far = scripted({
        let heard = heard.clone();
        move |number, mut write, mut read| {
            if number > 0 {
                std::thread::sleep(late);
            }
            if std::io::Write::write_all(&mut write, &welcome_bytes(server(number), Vec::new())).is_err() {
                return;
            }
            while let Ok(raw) = wire::read_raw(&mut read) {
                match raw.into_incoming() {
                    Ok(wire::Incoming::Request(request)) => lock(&heard).push((number, format!("{request:?}"))),
                    Ok(wire::Incoming::Input { pane, data }) => lock(&heard).push((number, format!("input {pane} {}", String::from_utf8_lossy(&data)))),
                    Err(_) => {}
                }
            }
        }
    });
    (far, heard)
}

/// Types `mark` into a pane that the window has registered, and waits until the far end has heard it: a window's words go out in the order
/// they were said, so what was said before it has been heard too.
fn flushed(session: &Session, heard: &Heard, number: usize, mark: &str) {
    let (_sink, _pane) = pane_of(session, 99);
    assert!(session.input(99, mark.as_bytes()), "the mark was not sent");
    let line = format!("input 99 {mark}");
    assert!(within(Duration::from_secs(5), || said_by(heard).contains(&(number, line.clone()))), "the far end did not hear {mark:?}: {:?}", said_by(heard));
}

#[test]
fn a_pane_that_went_with_an_old_server_is_not_typed_into_sized_or_ended_at_the_new_one() {
    // The far computer was started again: the server that came up numbers its own panes from the first, so pane 3 there may be another's.
    // The window still shows its old pane 3 (veiled, lost): what a person types into it, the size that it is given when the window changes
    // and the end that is meant for it when its tab is closed are for nobody. A pane that this server has takes all of it as before.
    let (far, heard) = listening_far(|number| if number == 0 { 7 } else { 8 }, Duration::ZERO);
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    let (_sink, mut pane) = pane_of(&session, 3);
    assert!(session.input(3, b"before\n"), "a pane of the server that is there is typed into");
    session.sever();
    assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) == 2 && session.condition() == Condition::Up), "{:?}", session.condition());
    assert_eq!(told(&mut pane), vec!["reconnecting", "lost"]);
    assert!(!session.input(3, b"typed into a pane that is gone\n"), "the keys of a pane that is gone were sent to the new server");
    session.request(&Request::Resize { pane: 3, cols: 100, rows: 40, cell_w: 8, cell_h: 16 });
    session.request(&Request::Close { pane: 3 });
    session.request(&Request::CloseSubtree { pane: 3 });
    session.request(&Request::Detach { pane: 3 });
    // A pane of this server has the number too, later: it is a pane of the new server, and is typed into and sized.
    let (_sink_again, _pane_again) = pane_of(&session, 3);
    assert!(session.input(3, b"after\n"), "a pane that registered under the number is a pane of the new server");
    session.request(&Request::Resize { pane: 3, cols: 90, rows: 30, cell_w: 8, cell_h: 16 });
    flushed(&session, &heard, 1, "mark");
    let said: Vec<String> = said_by(&heard).into_iter().filter(|(number, _)| *number == 1).map(|(_, line)| line).collect();
    let about_three = |line: &str| line.starts_with("input 3 ") || line.contains("pane: 3");
    let legitimate = |line: &str| line == "input 3 after\n" || (line.contains("Resize") && line.contains("cols: 90"));
    let wrong: Vec<&String> = said.iter().filter(|line| about_three(line) && !legitimate(line)).collect();
    assert!(wrong.is_empty(), "words for a pane that went with the old server reached the new one: {wrong:?}");
    assert!(said.iter().any(|line| line == "input 3 after\n") && said.iter().any(|line| line.contains("cols: 90")), "{said:?}");
}

#[test]
fn what_a_person_does_to_a_pane_that_went_with_an_old_server_is_not_done_to_the_pane_that_has_its_number_at_the_new_one() {
    // The head menu of a veiled pane still has Restart shell, and a tab that is lost can still be parked, floated, renamed, marked as a manager
    // (and then briefed: the brief is typed into the pane). At the server that came in the place of the old one the number is another pane's:
    // Restart ends ITS shell, the brief is typed into ITS program, and the rest is done to it too. A pane that registered under the number is
    // the new server's own, and what is said of it is heard.
    let (far, heard) = listening_far(|number| if number == 0 { 7 } else { 8 }, Duration::ZERO);
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    let (_sink, mut pane) = pane_of(&session, 3);
    session.sever();
    assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) == 2 && session.condition() == Condition::Up), "{:?}", session.condition());
    assert_eq!(told(&mut pane), vec!["reconnecting", "lost"]);
    let doings = [
        Request::Restart { pane: 3 },
        Request::Park { pane: 3, on: true },
        Request::Float { pane: 3, on: true },
        Request::Rename { pane: 3, name: Some("renamed".into()) },
        Request::Manager { pane: 3, on: true },
        Request::Adopt { pane: 3, parent: 4 },
        Request::ReplacePane { pane: 3, into: Some(5) },
        Request::Say { pane: 3, text: "the brief".into(), enter: false, from: None, when_idle: true, force: false },
        Request::Keys { pane: 3, keys: vec!["enter".into()], from: None, when_idle: false, force: false },
    ];
    for doing in &doings {
        session.request(doing);
    }
    let (_sink_again, _pane_again) = pane_of(&session, 3);
    for doing in &doings {
        session.request(doing);
    }
    flushed(&session, &heard, 1, "mark");
    let said: Vec<String> = said_by(&heard).into_iter().filter(|(number, _)| *number == 1).map(|(_, line)| line).collect();
    // Once is for the pane that is there, none for the one that is gone: the lines that were heard another number of times are all said at once.
    let wrong: Vec<(String, usize)> = doings
        .iter()
        .map(|doing| format!("{doing:?}"))
        .map(|line| (said.iter().filter(|said| **said == line).count(), line))
        .filter(|(times, _)| *times != 1)
        .map(|(times, line)| (line, times))
        .collect();
    assert!(wrong.is_empty(), "heard another number of times than once: {wrong:?}");
}

#[test]
fn what_waited_for_the_line_about_a_pane_is_said_to_the_server_that_has_the_pane_and_not_to_one_that_has_not() {
    // A tab is closed while the computer is being called back, and its end waits for the line (a program that was ended is ended once the line
    // is there again). The server that is there when it is back is the same one, which has the pane: it hears it. When it is another that came
    // in the place of the old one, the number is another pane's there, and the end that waited is for nobody.
    for same in [true, false] {
        let (far, heard) = listening_far(move |number| if number == 0 || same { 7 } else { 8 }, Duration::from_millis(1500));
        let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
        let (_sink, _pane) = pane_of(&session, 3);
        session.sever();
        assert!(within(Duration::from_secs(5), || matches!(session.condition(), Condition::Mending { .. })), "{:?}", session.condition());
        session.request(&Request::Close { pane: 3 });
        assert!(within(Duration::from_secs(10), || far.connects.load(Ordering::SeqCst) == 2 && session.condition() == Condition::Up), "{:?}", session.condition());
        flushed(&session, &heard, 1, "mark");
        let heard_the_end = said_by(&heard).iter().any(|(number, line)| *number == 1 && line.contains("Close"));
        assert_eq!(heard_the_end, same, "same server: {same}, {:?}", said_by(&heard));
    }
}

#[test]
fn what_a_server_said_of_its_panes_is_not_shown_for_the_panes_of_the_one_that_came_in_its_place() {
    // The server's words of a pane are by its number (`Reply::Info`): that a helper has been quiet, that two share a file, the helpers of a
    // manager that are over. Another server numbers its own panes, and what the old one said is no fact of those. The same server that is
    // found again keeps what it said: nothing says it is not so.
    for same in [true, false] {
        let (far, _heard) = listening_far(move |number| if number == 0 || same { 7 } else { 8 }, Duration::ZERO);
        let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
        session.set_quiet_for_test(3, Some(5));
        session.set_same_file_for_test(3, Some(wire::SameFile { name: "helper".into(), path: "src/lib.rs".into() }));
        session.set_closed_for_test(
            3,
            vec![wire::Closed {
                id: 1,
                name: "writer".into(),
                agent: None,
                how: crate::lineage::End::Done,
                at: 1_000,
                told_at: 1_300,
                said: None,
                folder: None,
                way: None,
                no_way: None,
            }],
        );
        session.sever();
        assert!(within(Duration::from_secs(8), || far.connects.load(Ordering::SeqCst) == 2 && session.condition() == Condition::Up), "{:?}", session.condition());
        let shown = (session.quiet_minutes(3).is_some(), session.same_file(3).is_some(), !session.closed_helpers(3).is_empty());
        assert_eq!(shown, (same, same, same), "same server: {same}");
    }
}
