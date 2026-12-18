//! The parts of the server's turn into another build (`server_swap`) that need no second program put over a running one: the order of versions, the look at the new program before anything is touched, the gate that
//! holds the requests, the file that is handed over and what is refused of it, and the refusals that a server gives when it is asked at a time that it cannot. What needs a real program over a real server with real
//! programs in its panes is `server_swap_real_tests.rs`.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::io::BufReader;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::mpsc;

/// A program of `mode` that says `body`, in a folder of the test's own.
fn program(dir: &Scratch, name: &str, body: &str, mode: u32) -> PathBuf {
    dir.create();
    let path = dir.path().join(name);
    {
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(body.as_bytes()).unwrap();
        file.sync_all().unwrap();
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

/// A program that answers `--resume-formats` as a build of that layout, wire and version does.
fn says(format: u32, wire: u32, version: &str) -> String {
    format!("#!/bin/sh\necho '{{\"format\":{format},\"wire\":{wire},\"version\":\"{version}\",\"build\":\"x\"}}'\n")
}

#[test]
fn a_version_is_older_by_its_numbers_and_then_by_its_pre_release() {
    for (theirs, ours, older) in [
        ("0.1.0-alpha.9", "0.1.0-alpha.10", true),
        ("0.1.0-alpha.10", "0.1.0-alpha.9", false),
        ("0.1.0-alpha.10", "0.1.0-alpha.10", false),
        ("0.1.0-alpha.10", "0.1.0", true),
        ("0.1.0", "0.1.0-alpha.10", false),
        ("0.0.9", "0.1.0-alpha.1", true),
        ("0.2.0-alpha.1", "0.1.9", false),
        ("0.1.1", "0.1.0", false),
        ("0.1.0", "0.1.1", true),
        ("1.0.0", "0.9.9", false),
    ] {
        assert_eq!(turn::older(theirs, ours), older, "{theirs} against {ours}");
    }
    // What cannot be read is a developer's own build, and is not told off as old.
    assert!(!turn::older("some build", "0.1.0"));
    assert!(!turn::older("0.1.0", "some build"));
    assert!(!turn::older("", ""));
}

#[test]
fn what_this_build_says_it_reads_is_what_the_look_at_a_program_wants() {
    let line = formats_line();
    let said: serde_json::Value = serde_json::from_str(&line).expect("one line of JSON");
    assert_eq!(said["format"], FORMAT);
    assert_eq!(said["wire"], wire::VERSION);
    assert_eq!(said["state_version"], crate::config::STATE_VERSION);
    assert_eq!(said["version"], env!("CARGO_PKG_VERSION"));
    assert!(said["build"].is_string(), "{line}");
    assert!(!line.contains('\n'), "one line");
    // A program that says exactly this is one that a server of this build turns into.
    let dir = Scratch::new("swap-same");
    let same = program(&dir, "same", &format!("#!/bin/sh\necho '{line}'\n"), 0o755);
    assert_eq!(turn::check_program(&same.to_string_lossy()), Ok(same.clone()));
}

#[test]
fn a_program_is_looked_at_before_the_server_puts_it_over_itself() {
    let dir = Scratch::new("swap-look");
    let this = env!("CARGO_PKG_VERSION");
    let good = says(FORMAT, wire::VERSION, this);
    let table: Vec<(String, PathBuf, &str)> = vec![
        ("a path that is not whole".into(), PathBuf::from("bin/cursio"), "not whole"),
        ("a program that is not there".into(), dir.path().join("nothing"), "cannot be looked at"),
        ("a file that cannot be run".into(), program(&dir, "plain", &good, 0o644), "not a program"),
        ("a folder".into(), dir.path().to_path_buf(), "not a program"),
        ("a program the group can write".into(), program(&dir, "group", &good, 0o775), "written by other accounts"),
        ("a program every account can write".into(), program(&dir, "world", &good, 0o757), "written by other accounts"),
        ("another layout of the file".into(), program(&dir, "layout", &says(FORMAT + 1, wire::VERSION, this), 0o755), "layout"),
        ("another language of the wire".into(), program(&dir, "wire", &says(FORMAT, wire::VERSION + 1, this), 0o755), "speaks version"),
        ("an older build".into(), program(&dir, "older", &says(FORMAT, wire::VERSION, "0.0.1"), 0o755), "older than this server"),
        ("a program that does not know the question".into(), program(&dir, "fails", "#!/bin/sh\nexit 3\n", 0o755), "does not know how to take over"),
        ("a program that answers in other words".into(), program(&dir, "words", "#!/bin/sh\necho hello\n", 0o755), "not understood"),
        ("a program that answers nothing".into(), program(&dir, "silent", "#!/bin/sh\nexit 0\n", 0o755), "not understood"),
    ];
    for (what, path, said) in table {
        let refused = turn::check_program(&path.to_string_lossy()).expect_err(&what);
        assert!(refused.contains(said), "{what}: {refused}");
    }
    // A newer one, and one of the same version, are the ones that are put over a server.
    let newer = program(&dir, "newer", &says(FORMAT, wire::VERSION, "99.0.0"), 0o755);
    assert_eq!(turn::check_program(&newer.to_string_lossy()), Ok(newer));
    let same = program(&dir, "this", &good, 0o700);
    assert_eq!(turn::check_program(&same.to_string_lossy()), Ok(same));
}

#[test]
fn a_gate_that_is_shut_waits_for_those_inside_and_gives_up_after_its_time() {
    let swap = Arc::new(Swap::default());
    let inside = swap.enter();
    let started = Instant::now();
    assert!(swap.shut(Duration::from_millis(80)).is_none(), "one is inside for longer than the wait");
    assert!(started.elapsed() >= Duration::from_millis(80));
    // It gave up, so the gate is open again: another thread goes in.
    let other = swap.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _in = other.enter();
        tx.send(()).unwrap();
    });
    rx.recv_timeout(slack_for(Duration::from_secs(2))).expect("the gate is open again");
    drop(inside);
    assert!(swap.shut(Duration::from_millis(200)).is_some(), "nobody is inside any more");
}

#[test]
fn a_request_waits_at_a_shut_gate_until_it_is_opened() {
    let swap = Arc::new(Swap::default());
    let shut = swap.shut(Duration::from_millis(50));
    assert!(shut.is_some());
    let there = swap.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _in = there.enter();
        tx.send(()).unwrap();
    });
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "it waits while the gate is shut");
    drop(shut);
    rx.recv_timeout(slack_for(Duration::from_secs(2))).expect("it goes in once the gate is open");
}

#[test]
fn a_gate_that_a_turn_shut_is_open_again_when_the_turn_panics() {
    let swap = Arc::new(Swap::default());
    let turn = {
        let swap = swap.clone();
        std::thread::spawn(move || {
            let _shut = swap.shut(Duration::from_millis(50)).expect("nobody is inside");
            panic!("the turn failed in the middle");
        })
    };
    assert!(turn.join().is_err(), "the turn panicked");
    // A request goes in at once: the gate was not left shut behind the turn that died.
    let there = swap.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _in = there.enter();
        tx.send(()).unwrap();
    });
    rx.recv_timeout(slack_for(Duration::from_secs(2))).expect("the gate is open again");
}

#[test]
fn a_turn_that_panics_is_no_longer_going_on() {
    let swap = Swap::default();
    swap.running.store(true, Ordering::Release);
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _going = Going { swap: &swap };
        panic!("the turn failed in the middle");
    }));
    assert!(ended.is_err());
    assert!(!swap.running.load(Ordering::Acquire), "a window that asks later is given a turn of its own");
}

#[test]
fn a_thread_that_is_inside_passes_again_while_the_gate_is_being_shut() {
    let swap = Arc::new(Swap::default());
    let (ready_tx, ready_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (again_tx, again_rx) = mpsc::channel();
    let inner = swap.clone();
    std::thread::spawn(move || {
        let first = inner.enter();
        ready_tx.send(()).unwrap();
        go_rx.recv().unwrap();
        // A request that starts a pane goes in at the gate again, with the gate being shut behind it: it would wait for itself.
        let second = inner.enter();
        again_tx.send(()).unwrap();
        drop(second);
        drop(first);
    });
    ready_rx.recv_timeout(slack_for(Duration::from_secs(2))).unwrap();
    let shutting = {
        let swap = swap.clone();
        std::thread::spawn(move || swap.shut(Duration::from_secs(10)).is_some())
    };
    let until = Instant::now() + slack_for(Duration::from_secs(2));
    while !lock(&swap.gate).shut {
        assert!(Instant::now() < until, "the gate was never shut");
        std::thread::sleep(Duration::from_millis(2));
    }
    go_tx.send(()).unwrap();
    again_rx.recv_timeout(slack_for(Duration::from_secs(2))).expect("the thread that was inside went in again");
    assert!(shutting.join().unwrap(), "the gate shut once the thread came out");
}

#[test]
fn every_request_waits_at_the_gate_but_the_ask_for_the_turn_and_the_word_that_is_told() {
    assert!(!gated(&Request::UpgradeNews));
    assert!(!gated(&Request::Upgrade { binary: "/x".into() }));
    assert!(gated(&Request::List));
    assert!(gated(&Request::Shutdown));
    assert!(gated(&Request::Close { pane: 1 }));
}

fn pane_state(id: u32, screen_len: usize) -> state::PaneState {
    state::PaneState {
        id,
        pid: 1000 + id,
        master_fd: 10 + id as i32,
        parent: None,
        manager: false,
        wake_mode: 0,
        parked: false,
        floating: false,
        kept_ms: None,
        replaced: Vec::new(),
        started_as_agent: false,
        chat: None,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        scrollback: 10_000,
        title: Some("a title".into()),
        process: "sh".into(),
        cwd: Some("/tmp".into()),
        plugin_cwd: None,
        exited: None,
        status: None,
        ports: Vec::new(),
        trail: Vec::new(),
        name: None,
        ran: None,
        chat_over: false,
        mode: None,
        closed: Vec::new(),
        own_state: None,
        last_status_source: None,
        password: false,
        tsp: false,
        unstarted: 0,
        typed_by_agent: None,
        last_status_ago: None,
        last_human_key_ago: None,
        turn_ago: 0,
        printed_ago: 0,
        start_typed_ago: None,
        shell_in_front_ago: None,
        shell_idle_ago: None,
        screen_len: screen_len as u64,
    }
}

fn state_with(panes: Vec<state::PaneState>) -> state::State {
    state::State {
        format: FORMAT,
        from_build: "an older build".into(),
        server_id: 77,
        pid: 4242,
        listener_fd: 5,
        turn_fd: Some(6),
        launched: 9,
        next_tab: 4,
        statuses: 3,
        last_focused: 2,
        palette: vec![[1, 2, 3]],
        tabs: Vec::new(),
        panes,
        idem: Vec::new(),
        held_inputs: Vec::new(),
        parent_reports: Vec::new(),
        unwaited_wakes: vec![(1, 2)],
    }
}

#[test]
fn the_file_that_is_handed_over_reads_back_as_it_was_written() {
    let screens = vec![b"\x1b[Hone".to_vec(), Vec::new(), vec![0xff; 5000]];
    let state = state_with(screens.iter().enumerate().map(|(at, screen)| pane_state(at as u32 + 1, screen.len())).collect());
    let bytes = state::encode(&state, &screens);
    let (back, taken) = state::decode(&bytes).expect("a file that was just written reads");
    assert_eq!((back.server_id, back.pid, back.listener_fd, back.turn_fd), (77, 4242, 5, Some(6)));
    assert_eq!((back.launched, back.next_tab, back.statuses, back.last_focused), (9, 4, 3, 2));
    assert_eq!(back.palette, vec![[1, 2, 3]]);
    assert_eq!(back.unwaited_wakes, vec![(1, 2)]);
    assert_eq!(back.panes.iter().map(|pane| (pane.id, pane.pid, pane.master_fd, pane.cols, pane.rows)).collect::<Vec<_>>(), vec![(1, 1001, 11, 80, 24), (2, 1002, 12, 80, 24), (3, 1003, 13, 80, 24)]);
    assert_eq!(taken, screens.iter().map(Vec::as_slice).collect::<Vec<_>>(), "each screen goes with its own pane, whatever bytes it holds");
}

#[test]
fn a_file_of_another_layout_is_refused_as_that_and_never_read_as_damaged() {
    let mut state = state_with(Vec::new());
    state.format = FORMAT + 1;
    let bytes = state::encode(&state, &[]);
    assert!(matches!(state::decode(&bytes), Err(state::Unreadable::Format(number)) if number == FORMAT + 1));
    // A layout of the future is not even described the way this one is: it is still told by its number, the first thing that is read.
    let mut future = b"cursio server handover\n".to_vec();
    let json = br#"{"format":99,"something":{"else":true}}"#;
    future.extend_from_slice(&(json.len() as u64).to_le_bytes());
    future.extend_from_slice(json);
    assert!(matches!(state::decode(&future), Err(state::Unreadable::Format(99))));
    // And one that says no layout is the layout of no build.
    let mut none = b"cursio server handover\n".to_vec();
    let json = br#"{"server_id":1}"#;
    none.extend_from_slice(&(json.len() as u64).to_le_bytes());
    none.extend_from_slice(json);
    assert!(matches!(state::decode(&none), Err(state::Unreadable::Format(0))));
    assert!(state::Unreadable::Format(2).to_string().contains("layout 2"));
}

#[test]
fn a_file_that_is_cut_short_or_is_not_one_is_refused() {
    let screens = vec![vec![7_u8; 300]];
    let state = state_with(vec![pane_state(1, 300)]);
    let bytes = state::encode(&state, &screens);
    assert!(state::decode(&bytes).is_ok());
    for (what, cut) in [("a screen cut short", bytes.len() - 1), ("no screen at all", bytes.len() - 300), ("a description cut short", 40), ("a length cut short", 25), ("only the line", 23), ("nothing", 0)] {
        assert!(matches!(state::decode(&bytes[..cut]), Err(state::Unreadable::Damaged(_))), "{what}");
    }
    assert!(matches!(state::decode(b"this is some other file, long enough to be read as one"), Err(state::Unreadable::Damaged(_))));
    // What follows the last screen is not a pane's, and is let be: only what a pane says it holds is taken.
    let mut longer = bytes.clone();
    longer.extend_from_slice(b"more");
    assert!(state::decode(&longer).is_ok());
    // A length that cannot be true is damage, not an allocation.
    let mut huge = b"cursio server handover\n".to_vec();
    huge.extend_from_slice(&u64::MAX.to_le_bytes());
    assert!(matches!(state::decode(&huge), Err(state::Unreadable::Damaged(_))));
}

#[test]
fn the_file_is_the_persons_alone_and_is_taken_away_when_it_is_read() {
    let dir = Scratch::new("swap-file");
    dir.create();
    let path = dir.path().join(state::FILE);
    let bytes = state::encode(&state_with(Vec::new()), &[]);
    crate::atomic_file::write(&path, &bytes, crate::atomic_file::PRIVATE).expect("the file is written");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "it holds the keys of the Threads' panes");
    assert_eq!(state::take_file(&path).expect("it is read"), bytes);
    assert!(!path.exists(), "and taken away at once, so that no second server reads it");
    assert!(state::take_file(&path).is_err(), "a second read finds nothing");
}

#[test]
fn a_file_that_a_failed_turn_left_is_forgotten_by_a_server_that_starts_new() {
    let dir = Scratch::new("swap-leftover");
    dir.create();
    let path = dir.path().join(state::FILE);
    std::fs::write(&path, b"left over").unwrap();
    forget_leftover(dir.path());
    assert!(!path.exists());
    // Nothing there is nothing to forget, and no fault.
    forget_leftover(dir.path());
}

/// A window of a server that is inside this process, greeted: its two ends.
fn window_of(server: &Arc<Server>) -> (std::os::unix::net::UnixStream, BufReader<std::os::unix::net::UnixStream>) {
    let (window, serving) = std::os::unix::net::UnixStream::pair().unwrap();
    let server = server.clone();
    std::thread::spawn(move || server.serve(serving));
    let mut out = window.try_clone().unwrap();
    out.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).unwrap();
    let mut reader = BufReader::new(window.try_clone().unwrap());
    window.set_read_timeout(Some(slack_for(Duration::from_secs(5)))).unwrap();
    match wire::read_raw(&mut reader).unwrap().into_outgoing().unwrap() {
        wire::Outgoing::Reply(Reply::Welcome { reads, .. }) => assert!(reads.iter().any(|word| word == wire::READS_UPGRADE), "a server of this build says that it turns: {reads:?}"),
        _ => panic!("the welcome came first"),
    }
    (out, reader)
}

/// What the server says of a turn on this line until it has said nothing for `quiet`.
fn swap_news(window: &std::os::unix::net::UnixStream, reader: &mut BufReader<std::os::unix::net::UnixStream>, quiet: Duration) -> Vec<SwapNews> {
    window.set_read_timeout(Some(quiet)).unwrap();
    let mut told = Vec::new();
    while let Ok(raw) = wire::read_raw(reader) {
        if let Ok(wire::Outgoing::Reply(Reply::Swap(news))) = raw.into_outgoing() {
            told.push(news);
        }
    }
    told
}

#[test]
fn a_server_that_goes_with_its_window_says_that_it_does_not_turn_and_nothing_else() {
    let server = Server::new(false);
    let (mut out, mut reader) = window_of(&server);
    out.write_all(&wire::control(&Request::UpgradeNews)).unwrap();
    out.write_all(&wire::control(&Request::Upgrade { binary: "/nowhere/cursio".into() })).unwrap();
    let told = swap_news(&out, &mut reader, Duration::from_millis(400));
    assert_eq!(told.len(), 1, "told once, though the window asked to be told and asked: {told:?}");
    match &told[0] {
        SwapNews::Off(why) => assert!(why.contains("goes with its window"), "{why}"),
        other => panic!("{other:?}"),
    }
    // The server is as it was: it answers.
    out.write_all(&wire::control(&Request::List)).unwrap();
    out.set_read_timeout(Some(slack_for(Duration::from_secs(5)))).unwrap();
    loop {
        match wire::read_raw(&mut reader).unwrap().into_outgoing().unwrap() {
            wire::Outgoing::Reply(Reply::Panes(panes)) => {
                assert!(panes.is_empty());
                break;
            }
            _ => continue,
        }
    }
}

#[test]
fn a_standalone_server_with_no_socket_to_hand_over_says_so_and_goes_on() {
    let server = Server::new(true);
    let (mut out, mut reader) = window_of(&server);
    out.write_all(&wire::control(&Request::Upgrade { binary: "/nowhere/cursio".into() })).unwrap();
    let told = swap_news(&out, &mut reader, Duration::from_millis(400));
    assert_eq!(told.len(), 1, "{told:?}");
    match &told[0] {
        SwapNews::Off(why) => assert!(why.contains("no address"), "{why}"),
        other => panic!("{other:?}"),
    }
    // Asked again, it says it again: the turn that did not happen is not one that is still going on.
    out.write_all(&wire::control(&Request::Upgrade { binary: "/nowhere/cursio".into() })).unwrap();
    assert_eq!(swap_news(&out, &mut reader, Duration::from_millis(400)).len(), 1);
}
