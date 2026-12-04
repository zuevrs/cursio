//! What a pane that is closed leaves in the session server that Windows runs, and what a server that is told to stop leaves of its panes. The server is a child of
//! the test, in a home of its own (`family_tests::Fixture`), and the test asks the system how many handles and threads it holds (`testkit::process_counts`: numbers
//! and no more) from outside, as a person's task manager would: each pane has a console, a job that holds its programs, threads that read and wait, a place in the
//! tables of the server, and every one of them goes when the pane does. A pane that is closed while a program of its own is running in it (`ping`, which a shell
//! starts and waits for) is the case that leaves most to go: the program, and the console it is on.

use super::family_tests::{Fixture, STAND_IN_LIVES};
use super::verbs_tests::{places, within};
use super::*;
use crate::testkit::process_counts::counts_of;
use std::path::Path;

/// How many panes the work opens and closes: a handle or a thread left for each is far more than the few that a server keeps for itself.
const ROUNDS: usize = 8;

/// How many more than before the counts may be once the work is over.
const ROOM: usize = 6;

/// The number of the server that `fixture` started, as the file that names it says.
fn server_number(fixture: &Fixture) -> u32 {
    std::fs::read_to_string(places(fixture.home()).2).expect("the server names itself").trim().parse().expect("the number of the server")
}

/// The panes that the server lists.
fn listed(line: &mut Line) -> Vec<wire::PaneInfo> {
    match line.call(&Request::List) {
        Ok(Reply::Panes(panes)) => panes,
        other => panic!("the server did not list its panes: {other:?}"),
    }
}

/// A pane that no window asked for, whose shell has a program of its own running (`ping`, which waits as long as the stand-in of the family tests lives) once the server says so:
/// the number of the pane and of its shell.
fn pane_that_runs_a_program(line: &mut Line, home: &Path) -> (u32, u32) {
    pane_under(line, home, None)
}

/// The same for a pane that a Manager started (`parent`: the pane of the Manager), a helper.
fn pane_under(line: &mut Line, home: &Path, parent: Option<u32>) -> (u32, u32) {
    let launch = Request::Launch(Launch {
        cwd: Some(home.to_string_lossy().into_owned()),
        name: None,
        input: Some(format!("ping -n {STAND_IN_LIVES} 127.0.0.1 > nul\r")),
        parent_pane: parent,
        idem: None,
        tab: false,
    });
    let reply = line.call(&launch);
    let Ok(Reply::Launched { pane }) = reply else { panic!("the server did not launch a pane: {reply:?}") };
    let shell = within(Duration::from_secs(60), &format!("pane {pane} to run ping"), || {
        listed(line).iter().find(|info| info.id == pane && info.process == "ping").map(|info| info.pid)
    });
    (pane, shell)
}

/// Every program that runs under the shell of a pane that runs one, with the shell: what must be gone when the pane is.
fn programs_of(shell: u32) -> Vec<u32> {
    let mut all = vec![shell];
    all.extend(crate::procinfo::child_tree(shell as crate::os_process::Pid));
    all
}

/// Waits for the programs of `numbers` to be gone.
fn wait_for_them_to_end(numbers: &[u32], what: &str) {
    within(Duration::from_secs(60), what, || numbers.iter().all(|number| !crate::os_process::exists(*number as crate::os_process::Pid)).then_some(()));
}

/// One pane opened, its program found running, and the pane closed, and the programs that were under it gone.
fn open_and_close_one(line: &mut Line, home: &Path) {
    let (pane, shell) = pane_that_runs_a_program(line, home);
    let programs = programs_of(shell);
    assert!(matches!(line.call(&Request::Close { pane }), Ok(Reply::Ok)), "the server did not close pane {pane}");
    within(Duration::from_secs(60), &format!("pane {pane} to be gone from the list"), || listed(line).iter().all(|info| info.id != pane).then_some(()));
    wait_for_them_to_end(&programs, &format!("the programs of the closed pane {pane} to end"));
}

#[test]
fn panes_that_are_opened_and_closed_with_a_program_running_leave_no_handle_and_no_thread_in_the_server() {
    let fixture = Fixture::new("leak-close");
    let server = server_number(&fixture);
    let mut line = Line::over(UnixStream::connect(&fixture.key_file).expect("the server")).expect("the greeting");
    // The first of everything that a server keeps for good is made before the count.
    for _ in 0..2 {
        open_and_close_one(&mut line, fixture.home());
    }
    let (files_before, threads_before) = counts_of(server);
    assert!(files_before > 0 && threads_before > 0, "the system did not say what the server holds: {files_before} handles, {threads_before} threads");

    for _ in 0..ROUNDS {
        open_and_close_one(&mut line, fixture.home());
    }

    let (mut files_after, mut threads_after) = (0, 0);
    for _ in 0..100 * crate::testkit::slack() {
        (files_after, threads_after) = counts_of(server);
        if files_after <= files_before + ROOM && threads_after <= threads_before + ROOM {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(files_after <= files_before + ROOM, "handles of the server: {files_before} before {ROUNDS} panes were opened and closed, {files_after} after");
    assert!(threads_after <= threads_before + ROOM, "threads of the server: {threads_before} before {ROUNDS} panes were opened and closed, {threads_after} after");
}

/// How many helpers a Manager has in the work of the test below.
const HELPERS: usize = 3;

/// How many Managers the work of that test opens and closes: each has its helpers, so it is the panes that count.
const MANAGERS: usize = 5;

/// A Manager with the helpers that it started, each with a program of its own running, and the Manager closed (the server closes what it started with it, the helpers
/// first): every pane is gone from the list and every program of them has ended.
fn manager_and_helpers_opened_and_closed(line: &mut Line, home: &Path) {
    let (manager, shell) = pane_that_runs_a_program(line, home);
    let mut panes = vec![manager];
    let mut programs = programs_of(shell);
    for _ in 0..HELPERS {
        let (helper, shell) = pane_under(line, home, Some(manager));
        panes.push(helper);
        programs.extend(programs_of(shell));
    }
    assert!(matches!(line.call(&Request::Close { pane: manager }), Ok(Reply::Ok)), "the server did not close the Manager {manager}");
    within(Duration::from_secs(60), &format!("the panes {panes:?} to be gone from the list"), || {
        let standing = listed(line);
        panes.iter().all(|pane| standing.iter().all(|info| info.id != *pane)).then_some(())
    });
    wait_for_them_to_end(&programs, &format!("the programs of the closed Manager {manager} and its helpers to end"));
}

#[test]
fn a_manager_that_is_closed_with_the_helpers_that_it_started_leaves_no_handle_and_no_thread_in_the_server() {
    let fixture = Fixture::with_config("leak-manager", |_| "[orchestration]\nenabled = true\nmax_children = 8\n".to_string());
    let server = server_number(&fixture);
    let mut line = Line::over(UnixStream::connect(&fixture.key_file).expect("the server")).expect("the greeting");
    // The first of everything that a server keeps for good is made before the count.
    for _ in 0..2 {
        manager_and_helpers_opened_and_closed(&mut line, fixture.home());
    }
    let (files_before, threads_before) = counts_of(server);
    assert!(files_before > 0 && threads_before > 0, "the system did not say what the server holds: {files_before} handles, {threads_before} threads");

    for _ in 0..MANAGERS {
        manager_and_helpers_opened_and_closed(&mut line, fixture.home());
    }

    let (mut files_after, mut threads_after) = (0, 0);
    for _ in 0..100 * crate::testkit::slack() {
        (files_after, threads_after) = counts_of(server);
        if files_after <= files_before + ROOM && threads_after <= threads_before + ROOM {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(files_after <= files_before + ROOM, "handles of the server: {files_before} before {MANAGERS} Managers with {HELPERS} helpers each were opened and closed, {files_after} after");
    assert!(threads_after <= threads_before + ROOM, "threads of the server: {threads_before} before {MANAGERS} Managers with {HELPERS} helpers each were opened and closed, {threads_after} after");
}

/// A window as the server sees one come and go: it says its greeting, attaches to the pane, is told the screen of the pane, and is gone without a word (no detach, no
/// close of the connection that the server hears of before the end): the line is dropped.
fn a_window_comes_and_goes(socket: &Path, pane: u32) {
    let mut stream = UnixStream::connect(socket).expect("the server");
    stream.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(30)))).expect("a time to wait");
    stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).expect("the greeting");
    stream.write_all(&wire::control(&Request::Attach { pane, cols: 80, rows: 24, cell_w: 8, cell_h: 16 })).expect("the attach");
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle of the line"));
    loop {
        match wire::read_raw(&mut reader).and_then(|raw| raw.into_outgoing()) {
            Ok(wire::Outgoing::Snapshot { pane: shown, .. }) if shown == pane => break,
            Ok(_) => {}
            Err(error) => panic!("the server did not tell the screen of pane {pane}: {error}"),
        }
    }
}

#[test]
fn windows_that_attach_to_a_pane_and_go_away_without_a_word_leave_no_handle_and_no_thread_in_the_server() {
    let fixture = Fixture::new("leak-windows");
    let server = server_number(&fixture);
    let mut line = Line::over(UnixStream::connect(&fixture.key_file).expect("the server")).expect("the greeting");
    let launch = Request::Launch(Launch { cwd: Some(fixture.home().to_string_lossy().into_owned()), name: None, input: None, parent_pane: None, idem: None, tab: false });
    let Ok(Reply::Launched { pane }) = line.call(&launch) else { panic!("the server did not launch a pane") };
    // The first of everything that a server keeps for good is made before the count.
    for _ in 0..2 {
        a_window_comes_and_goes(&fixture.key_file, pane);
    }
    let (files_before, threads_before) = counts_of(server);
    assert!(files_before > 0 && threads_before > 0, "the system did not say what the server holds: {files_before} handles, {threads_before} threads");

    for _ in 0..ROUNDS {
        a_window_comes_and_goes(&fixture.key_file, pane);
    }

    let (mut files_after, mut threads_after) = (0, 0);
    for _ in 0..100 * crate::testkit::slack() {
        (files_after, threads_after) = counts_of(server);
        if files_after <= files_before + ROOM && threads_after <= threads_before + ROOM {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(files_after <= files_before + ROOM, "handles of the server: {files_before} before {ROUNDS} windows came and went, {files_after} after");
    assert!(threads_after <= threads_before + ROOM, "threads of the server: {threads_before} before {ROUNDS} windows came and went, {threads_after} after");
    assert!(matches!(line.call(&Request::Close { pane }), Ok(Reply::Ok)), "the server did not close pane {pane}");
}

#[test]
fn a_server_that_is_told_to_stop_ends_every_program_of_its_panes_with_the_programs_that_they_started() {
    let fixture = Fixture::new("leak-stop");
    let server = server_number(&fixture);
    let (_, key_file, pid_file) = places(fixture.home());
    let mut line = Line::over(UnixStream::connect(&fixture.key_file).expect("the server")).expect("the greeting");
    let mut running = Vec::new();
    for _ in 0..3 {
        let (_, shell) = pane_that_runs_a_program(&mut line, fixture.home());
        running.extend(programs_of(shell));
    }
    assert!(running.len() >= 6, "each pane has its shell and its ping: {running:?}");
    assert!(crate::os_process::exists(server as crate::os_process::Pid), "the server runs");

    let said = fixture.cursio(&["server", "stop"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");

    wait_for_them_to_end(&[server], "the server to end");
    wait_for_them_to_end(&running, "the programs of the panes of the server that was told to stop to end");
    assert!(!key_file.exists() && !pid_file.exists(), "what says that a server is there is taken away");
}
