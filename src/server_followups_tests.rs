//! The edges of the server that were found by reading it whole, each a place where it waited for ever or failed with no word. A connection that says no greeting held a thread of the server for
//! as long as it stayed; a pane whose threads could not all be made was left listed with none to read it, and the keys that could not be pressed were never answered; a lock that every new pane
//! and tab needs was held while a window that takes nothing was waited for; what the plugin host was asked for a window that is gone was kept for ever. Only
//! `a_pane_whose_threads_cannot_all_be_made_is_taken_back_and_the_start_says_so` starts a real shell (`start_carrying`): the other panes here are the test panes of the server, which have no terminal.

use super::*;
use super::light_tests::heard;

/// A pane number for the tests of this file that no other test has (a pane's number is the key of stores that every test of the binary shares).
const SHELL: u32 = 4811;
const GHOST: u32 = 4812;
const PARENT: u32 = 4813;

/// Waits for a state of the server: the time only ends a hang.
fn until(ready: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < deadline {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    ready()
}

/// Reads what the server sends until a reply that `wanted` takes; false where the line ends or takes too long first.
fn heard_reply(from: &mut UnixStream, wanted: impl Fn(&Reply) -> bool) -> bool {
    loop {
        match wire::read_raw(from).and_then(|raw| raw.into_outgoing()) {
            Ok(wire::Outgoing::Reply(reply)) if wanted(&reply) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
}

fn greeting() -> Vec<u8> {
    wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })
}

// ---- the greeting -------------------------------------------------------------------------------------------------------------------------------------------------

/// A program that connects and says nothing (one that was pointed at the wrong socket, a scan, a window that hung before its first word): the thread that reads its greeting waits for it, and
/// with no end to the wait it holds that thread for as long as the program stays connected. It has a time to greet in, and is told in a word that it is closed.
#[test]
fn a_connection_that_says_no_greeting_is_closed_with_a_word_and_does_not_hold_the_thread_for_ever() {
    let server = Server::new_test_server();
    let (theirs, mut ours) = UnixStream::pair().expect("a pair of ends");
    // The bound on the read is set BEFORE the server's end can be gone: macOS refuses an option on a socket whose peer has closed (`EINVAL`, os error 22), where Linux and Windows take it.
    // It is what lets a server that said nothing be no hang of the test.
    ours.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(2)))).expect("a timeout for the read");
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve_within(theirs, crate::testkit::slack_for(Duration::from_millis(300))))
    };
    // The peer says nothing: the thread of the server that reads its greeting gives up by itself.
    let gave_up = until(|| serving.is_finished());
    // What the peer was told.
    let word = wire::read_raw(&mut ours).and_then(|raw| raw.into_outgoing());
    // Letting go of the far end is what ends a server that went on waiting, so that a failure of this test leaves no thread behind.
    drop(ours);
    assert!(gave_up, "the thread that reads the greeting of a connection that says none ends by itself");
    let message = match word {
        Ok(wire::Outgoing::Reply(Reply::Error { pane: None, message })) => message,
        _ => panic!("a connection that is closed for its silence is told so in a word"),
    };
    assert!(message.contains("greeting"), "{message}");
    serving.join().expect("the server's thread ended");
}

/// The time to greet in is for the greeting and for nothing after it: a window that greets and is then quiet for longer than that is still the window's.
#[test]
fn a_window_that_greets_and_is_then_quiet_for_longer_than_the_time_to_greet_in_is_not_cut_off() {
    let server = Server::new_test_server();
    let (theirs, mut ours) = UnixStream::pair().expect("a pair of ends");
    let greet_in = crate::testkit::slack_for(Duration::from_millis(200));
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve_within(theirs, greet_in))
    };
    ours.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(5)))).expect("a timeout for the read");
    ours.write_all(&greeting()).expect("the greeting is sent");
    assert!(heard_reply(&mut ours, |reply| matches!(reply, Reply::Welcome { .. })), "the greeting is answered");
    std::thread::sleep(greet_in * 3);
    ours.write_all(&wire::control(&Request::List)).expect("a question is sent");
    assert!(heard_reply(&mut ours, |reply| matches!(reply, Reply::Panes(_))), "a question after a long quiet is answered");
    drop(ours);
    assert!(until(|| serving.is_finished()), "the server's thread ends with the window");
    serving.join().expect("the server's thread ended");
}

// ---- a pane that cannot be given its threads ----------------------------------------------------------------------------------------------------------------------

/// The start of a pane that a window asked for, in a folder that every computer has, with no program of its own to run.
fn spawn_of(pane: u32) -> Spawn {
    Spawn {
        pane,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        cwd: Some(std::env::temp_dir().display().to_string()),
        input: None,
        scrollback: 100,
        history_at_once: true,
        shell_integration: false,
        tsp: false,
        revive: None,
        parent_pane: None,
        program: None,
    }
}

/// A pane is listed as soon as it is seated, and its threads are made after that: the thread that reads what it prints, the one that writes what is typed into it and the one that waits for its
/// program. Where one of them cannot be made the start said so and left the pane where it was, listed, with the others of its threads running and no one to tell the window that it is dead.
/// A REAL shell: this test starts one (`start_carrying`) and ends it again.
#[test]
fn a_pane_whose_threads_cannot_all_be_made_is_taken_back_and_the_start_says_so() {
    let server = Server::new_test_server();
    let (window, queue) = light_tests::window(1);
    lock(&server.clients).push(window.clone());
    let refusal = threads::refuse(&format!("pane {GHOST} writes"));
    let started = server.start(Some(&window), &spawn_of(GHOST), None);
    drop(refusal);
    let ghost = server.pane(GHOST).is_some();
    let told = heard(&queue);
    // The shell that was started does not outlive the test, whatever the start did with it.
    server.close_one(GHOST);
    let said = started.expect_err("a pane that cannot be given its writer is not started");
    assert!(!ghost, "a pane that was not started is not listed");
    assert!(said.contains("taken back") && said.contains("the system has no thread to give"), "{said}");
    assert!(told.iter().any(|reply| matches!(reply, Reply::Gone { pane } if *pane == GHOST)), "the window that was told of the pane is told that it is gone");
}

/// The keys of one call are pressed one after the other by a thread of their own, and the answer is given when the last is pressed: where that thread cannot be made the call was never answered,
/// and the one who asked waited for what would not come.
#[test]
fn keys_that_cannot_be_pressed_for_want_of_a_thread_are_answered_with_the_reason() {
    let server = Server::new_test_server();
    let _typed = server.add_test_shell(SHELL);
    let pane = server.pane(SHELL).expect("the shell");
    let (answer, answered) = mpsc::channel();
    let refusal = threads::refuse(&format!("pane {SHELL} keys"));
    Server::press_on(pane, vec!["a".to_string(), "b".to_string()], move |result| {
        let _ = answer.send(result);
    });
    drop(refusal);
    match answered.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))) {
        Ok(Err(said)) => assert!(said.contains("keys could not be pressed") && said.contains("the system has no thread to give"), "{said}"),
        Ok(Ok(())) => panic!("the keys were not pressed and the call was told that they were"),
        Err(_) => panic!("the keys were not pressed and the call was never answered"),
    }
}

/// The same for the Return that follows a paste: the paste is in, and the Return is written at once where its thread cannot be made. The one who asked is told that it is out.
#[test]
fn a_return_that_cannot_be_given_a_thread_is_written_at_once_and_the_call_is_answered() {
    let server = Server::new_test_server();
    let typed = server.add_test_shell(SHELL + 100);
    let pane = server.pane(SHELL + 100).expect("the shell");
    let (answer, answered) = mpsc::channel();
    let refusal = threads::refuse(&format!("pane {} return", SHELL + 100));
    server.say_on(&pane, false, "ls", true, move |result| {
        let _ = answer.send(result);
    });
    drop(refusal);
    match answered.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))) {
        Ok(result) => assert_eq!(result, Ok(()), "the paste and the Return are both out"),
        Err(_) => panic!("the Return was written and the call was never answered"),
    }
    let written: Vec<u8> = typed.try_iter().flatten().collect();
    assert!(written.ends_with(b"ls\r") || written.ends_with(b"ls\x1b[201~\r"), "the Return follows the paste: {written:?}");
}

// ---- the lock of the names -----------------------------------------------------------------------------------------------------------------------------------

/// A window whose queue is full and whose line takes nothing. The queue is kept by the caller, for a window whose queue is gone is a gone window, and a frame to it is not waited for.
fn stuck_window(server: &Server) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1);
    out.send(Arc::new(Vec::new())).expect("room for one frame");
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client {
        id: 2,
        out,
        stream,
        alive: Arc::new(AtomicBool::new(true)),
        outside: true,
        native: false,
        feeds: AtomicBool::new(true),
        tabs: true,
        lag: Arc::new(Lag::default()),
    });
    lock(&server.clients).push(client.clone());
    (client, queue)
}

/// Runs `open` on a thread of its own, with a window that hears and, after it in the list, a window that takes nothing, and says whether the lock of the names (`naming`, which every start of a
/// pane and every tab asks for) could be taken while the window that takes nothing was being waited for. The first window having the news is how it is known that the thread is at the second.
fn names_are_free_while_a_window_is_waited_for(server: &Arc<Server>, open: impl FnOnce(&Arc<Server>) + Send + 'static) -> bool {
    let (hearing, heard_by_it) = light_tests::window(1);
    lock(&server.clients).push(hearing);
    let (stuck, _queue) = stuck_window(server);
    let opening = {
        let server = server.clone();
        std::thread::spawn(move || open(&server))
    };
    let news_came = until(|| heard_by_it.try_iter().next().is_some());
    let looked = Instant::now();
    let free = loop {
        if server.naming.try_lock().is_ok() {
            break true;
        }
        if looked.elapsed() > crate::testkit::slack_for(Duration::from_secs(1)) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // The window is cut, which is what ends the wait, and the wait is seen to end.
    stuck.disconnect();
    opening.join().expect("the thread that opens the tab ended");
    assert!(news_came, "the window that hears is told of the tab");
    free
}

fn a_tab_of(panes: usize, parent: Option<u32>) -> wire::TabSpec {
    let launch = Launch { cwd: None, name: None, input: None, parent_pane: parent, idem: None, tab: false };
    wire::TabSpec { name: None, layout: None, panes: vec![launch; panes], focus: false, idem: None, ratio: None }
}

/// A tab that is opened is told to every window after it is made, and the lock of the names is for making it: a window that takes nothing is waited for for up to ten seconds, and a lock that
/// is held for that long holds up every other start of a pane or a tab for as long as one window that is stuck. (The panes of the stand-in are the server's test panes: no terminal.)
#[test]
fn a_tab_that_is_opened_is_told_to_the_windows_with_the_lock_of_the_names_let_go_of() {
    let server = Server::new_test_server();
    let free = names_are_free_while_a_window_is_waited_for(&server, |server| {
        let said = server.open_tab_with(a_tab_of(1, None), &config::Config::default(), |spawn, _name| {
            let _typed = server.add_test_pane(spawn.pane, None, "zsh", None);
            Ok(())
        });
        assert!(said.is_ok(), "the tab is opened");
    });
    assert!(free, "the lock of the names is held while a tab that was opened is told to a window that takes nothing");
}

/// A tab that is refused is told to the windows as a refusal (the row of the Manager says why), and that tells them under the same lock.
#[test]
fn a_tab_that_is_refused_is_told_to_the_windows_with_the_lock_of_the_names_let_go_of() {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(PARENT, None, "claude", None);
    let mut config = config::Config::default();
    config.orchestration = config::OrchestrationConfig { enabled: true, max_depth: 1, max_children: 4, max_tab_panes: 1, ..Default::default() };
    let free = names_are_free_while_a_window_is_waited_for(&server, move |server| {
        let said = server.open_tab_with(a_tab_of(2, Some(PARENT)), &config, |_, _| Ok(()));
        assert!(said.is_err(), "a tab of two panes is more than this setting lets one have");
    });
    assert!(free, "the lock of the names is held while a refusal is told to a window that takes nothing");
}

/// A tab that is taken back, because the start of its second pane failed, tells the windows that its first pane is gone (b4539), and tells them under the same lock as every other tab.
#[test]
fn a_tab_that_is_taken_back_is_told_to_the_windows_with_the_lock_of_the_names_let_go_of() {
    let server = Server::new_test_server();
    let free = names_are_free_while_a_window_is_waited_for(&server, |server| {
        let mut asked = 0;
        let said = server.open_tab_with(a_tab_of(2, None), &config::Config::default(), |spawn, _name| {
            asked += 1;
            if asked == 2 {
                return Err("pane could not be started: there is no room for another".to_string());
            }
            let _typed = server.add_test_pane(spawn.pane, None, "zsh", None);
            Ok(())
        });
        assert!(said.is_err(), "the second pane of the tab was not started");
    });
    assert!(free, "the lock of the names is held while the panes of a tab that was taken back are told to a window that takes nothing");
}

/// A pane that is started for something that has no window (`cursio spawn`, an automation) is told to the windows once it is made, under the same lock as a tab is made under.
#[test]
fn a_pane_that_is_launched_is_told_to_the_windows_with_the_lock_of_the_names_let_go_of() {
    let server = Server::new_test_server();
    let free = names_are_free_while_a_window_is_waited_for(&server, |server| {
        let launch = Launch { cwd: None, name: None, input: None, parent_pane: None, idem: None, tab: false };
        let started = server.launch_with(launch, |spawn, _name| {
            let _typed = server.add_test_pane(spawn.pane, None, "zsh", None);
            Ok(())
        });
        assert!(started.is_ok(), "the pane is started");
    });
    assert!(free, "the lock of the names is held while a pane that was launched is told to a window that takes nothing");
}

// ---- what is kept for a window that is gone -----------------------------------------------------------------------------------------------------------------

/// A plugin's fence or an open that waits for the plugin host is answered to the window that asked, by a number of the server's own. A window that goes before the answer comes (a host that never
/// answers, a plugin that ended) left its entry, and the hold on its end with it, in the server for as long as the server lives.
#[test]
fn what_the_plugin_host_was_asked_for_a_window_that_leaves_is_forgotten_and_what_it_was_asked_for_another_is_not() {
    let server = Server::new_test_server();
    let (theirs, mut ours) = UnixStream::pair().expect("a pair of ends");
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve(theirs))
    };
    ours.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(5)))).expect("a timeout for the read");
    ours.write_all(&greeting()).expect("the greeting is sent");
    assert!(heard_reply(&mut ours, |reply| matches!(reply, Reply::Welcome { .. })), "the greeting is answered");
    assert!(until(|| !lock(&server.clients).is_empty()), "the window is in the list of windows");
    let window = lock(&server.clients).first().cloned().expect("the window");
    let (other, _queue) = light_tests::window(9_000);
    {
        let mut surfaces = lock(&server.plugin_surfaces);
        surfaces.fences.insert(1, (window.clone(), 10));
        surfaces.opens.insert(2, (window.clone(), "demo".into(), "opener".into(), "a/b".into()));
        surfaces.fences.insert(3, (other.clone(), 11));
        surfaces.opens.insert(4, (other.clone(), "demo".into(), "opener".into(), "c/d".into()));
    }
    // The window leaves.
    drop(ours);
    assert!(until(|| serving.is_finished()), "the server's thread ends with the window");
    serving.join().expect("the server's thread ended");
    let surfaces = lock(&server.plugin_surfaces);
    assert!(!surfaces.fences.contains_key(&1) && !surfaces.opens.contains_key(&2), "what was asked for a window that is gone is kept: {} fences, {} opens", surfaces.fences.len(), surfaces.opens.len());
    assert!(surfaces.fences.contains_key(&3) && surfaces.opens.contains_key(&4), "what was asked for a window that is still there stays");
}
