//! What a window is owed when its line cannot keep up with a pane that prints, and when a window that is behind is cut (b480, fix151). The
//! windows here have a queue that nobody empties, which is what a line that takes nothing looks like from the server's side; the whole of it, a
//! writer thread and a slow line and a window that is shown the pane as it is, is in `session_slow_busy_pane_tests.rs`. The panes are the
//! server's test panes (no program, no terminal), and nothing starts a real agent.

use super::light_tests::window;
use super::*;

/// A window whose queue nobody empties and whose line nobody reads, and what is owed to it is judged after `patience`.
fn stuck_window(patience: Duration) -> (Arc<Client>, mpsc::Receiver<Frame>, UnixStream) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client {
        id: 1,
        out,
        stream,
        alive: Arc::new(AtomicBool::new(true)),
        outside: false,
        native: false,
        feeds: AtomicBool::new(false),
        tabs: false,
        lag: Arc::new(Lag::new(patience)),
    };
    (Arc::new(client), queue, far_end)
}

/// What a read of a pane's program is as a frame.
fn read(pane: u32) -> Frame {
    Arc::new(wire::output(pane, b"printed\r\n"))
}

/// Puts the window's queue in the state of a window that cannot keep up: full.
fn fill(window: &Client) {
    while window.out.try_send(Arc::new(vec![1, 2, 3])).is_ok() {}
}

#[test]
fn the_output_of_a_pane_says_which_pane_it_is_of_and_no_other_frame_does() {
    assert_eq!(wire::output_pane(&wire::output(7, b"hello")), Some(7));
    assert_eq!(wire::output_pane(&wire::output(0x0102_0304, b"")), Some(0x0102_0304));
    assert_eq!(wire::output_pane(&wire::snapshot(7, 80, 24, b"picture")), None, "a picture is not output");
    assert_eq!(wire::output_pane(&wire::control(&Reply::Ok)), None, "nor is a word");
    assert_eq!(wire::output_pane(&[]), None, "the frame that wakes the writer has no bytes");
    assert_eq!(wire::output_pane(&wire::output(7, b"x")[..8]), None, "a head that is cut short");
}

#[test]
fn only_the_output_of_a_pane_that_is_owed_is_let_go_of() {
    let lag = Lag::default();
    let (seven, eight) = (wire::output(7, b"a"), wire::output(8, b"b"));
    assert!(!lag.stale(&seven), "nothing is owed");
    lag.owe(7);
    assert!(lag.stale(&seven), "the pane that is owed");
    assert!(!lag.stale(&eight), "another pane is shown as it always was");
    assert!(!lag.stale(&wire::snapshot(7, 80, 24, b"picture")), "a picture is never let go of");
    assert!(!lag.stale(&wire::control(&Reply::Ok)), "nor is a word");
    assert!(lag.owes(7) && !lag.owes(8));
    lag.forgive(7);
    assert!(!lag.stale(&seven), "what was paid is not owed");
    assert!(!lag.owing());
}

#[test]
fn a_window_whose_queue_is_full_is_owed_the_pane_and_the_pane_does_not_wait_for_it() {
    let (window, _queue, _far_end) = stuck_window(Duration::from_secs(60));
    for _ in 0..1024 {
        assert!(window.output(7, read(7), true), "the queue has room");
    }
    let began = Instant::now();
    for _ in 0..200 {
        assert!(window.output(7, read(7), true), "a window that is behind is kept");
    }
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the pane waited for a window that has no room: {:?}", began.elapsed());
    assert!(window.lag.owes(7), "the window is owed the pane");
    assert!(!window.lag.owes(8), "and no other");
    assert!(window.alive.load(Ordering::Acquire), "and is not cut");
}

#[test]
fn a_window_whose_line_takes_nothing_is_cut_when_the_patience_is_out_and_one_whose_line_moves_is_kept() {
    let (still, _still_queue, _far_one) = stuck_window(Duration::from_millis(200));
    let (slow, _slow_queue, _far_two) = stuck_window(Duration::from_millis(200));
    for window in [&still, &slow] {
        for _ in 0..1024 {
            window.output(7, read(7), true);
        }
        assert!(window.output(7, read(7), true), "it is owed the pane, and not cut at once");
    }
    // A second of the pane printing: the line of one takes a piece every 40 ms, the line of the other takes nothing.
    let end = Instant::now() + crate::testkit::slack_for(Duration::from_millis(1000));
    let mut cut = false;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(40));
        slow.lag.moved();
        assert!(slow.output(7, read(7), true), "a line that moves is not cut, however full its queue");
        cut |= !still.output(7, read(7), true);
    }
    assert!(cut, "a window whose line took nothing for a second was not cut");
    assert!(!still.alive.load(Ordering::Acquire));
    assert!(slow.alive.load(Ordering::Acquire));
}

#[test]
fn a_line_that_moved_long_ago_is_not_a_line_that_stood_still_while_a_debt_grew() {
    let (window, _queue, _far_end) = stuck_window(Duration::from_millis(300));
    window.lag.moved();
    std::thread::sleep(Duration::from_millis(400));
    // The queue is full now, for the first time: the debt begins here, and the window is given the patience from here.
    fill(&window);
    assert!(window.output(7, read(7), true), "a debt that has just begun is not a window that is gone");
    assert!(window.alive.load(Ordering::Acquire));
}

#[test]
fn the_output_of_a_pane_that_runs_a_thread_is_waited_for_and_that_of_a_terminal_is_not() {
    let server = Server::new_test_server();
    let _thread_inputs = server.add_test_pane(4410, None, "cursio", Some("a thread's pane"));
    let _terminal_inputs = server.add_test_pane(4411, None, "zsh", None);
    let (window, heard) = window(1);
    for pane in [4410, 4411] {
        assert!(server.handle(&window, Request::Attach { pane, cols: 0, rows: 0, cell_w: 8, cell_h: 16 }), "the connection goes on");
    }
    fill(&window);
    // A terminal's pane goes on at once, and the window is owed it.
    let began = Instant::now();
    server.print_test_pane(4411, "printed\r\n");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the pane waited: {:?}", began.elapsed());
    assert!(window.lag.owes(4411), "the window is owed the terminal's pane");
    // A Thread's pane carries the Thread's events, which no picture of a screen holds: it waits for room, as it always did.
    let printing = {
        let server = server.clone();
        std::thread::Builder::new().name("the thread's pane prints".into()).spawn(move || server.print_test_pane(4410, "printed\r\n")).expect("a thread")
    };
    std::thread::sleep(Duration::from_millis(300));
    assert!(!printing.is_finished(), "the pane of a Thread went on with no room in the window's queue");
    assert!(!window.lag.owes(4410), "the window is not owed the Thread's pane: it cannot be paid with a picture");
    // Room is made, and the pane goes on.
    assert!(heard.try_iter().count() > 1000, "the queue held what was put in it");
    printing.join().expect("the pane printed once the window had room");
    assert!(!window.lag.owes(4410));
}
