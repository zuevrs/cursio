//! The window that made a pane is told of it as the pane is seated (`Server::tell_the_maker`), and what is told it is said with the pane's lock let go of. A frame that is sent to a window whose line takes
//! nothing waits for it (`Client::send`: for up to 10 s, and then the window is cut), and a pane that is locked meanwhile holds up its reader (what its program prints), the watch of its programs and
//! every window that asks for the list of panes. `pane.info_reply(&lock(&pane.inner))` as the argument of `client.reply(..)` keeps the guard until the end of the whole statement, which is the
//! end of the wait.
//!
//! The window has a queue of one frame that is full and is never taken from, so the frame that is sent to it waits, and what is looked at is whether the pane can be locked meanwhile.

use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so this is an unusual one.
const PANE: u32 = 5102;

#[test]
fn the_window_that_made_a_pane_is_told_of_it_without_the_pane_locked_while_that_window_takes_nothing() {
    let server = Server::new_test_server();
    let _inputs = server.add_test_pane(PANE, None, "zsh", None);
    let pane = server.pane(PANE).expect("the pane was added");
    // A window whose queue is full and whose line takes nothing. The queue is kept here, for a window whose queue is gone is a gone window, and a frame to it is not waited for.
    let (out, _queue) = mpsc::sync_channel::<Frame>(1);
    out.send(Arc::new(Vec::new())).expect("room for one frame");
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let maker = Arc::new(Client {
        id: 1,
        out,
        stream,
        alive: Arc::new(AtomicBool::new(true)),
        outside: false,
        native: false,
        feeds: AtomicBool::new(true),
        tabs: false,
        lag: Arc::new(Lag::default()),
    });
    let (done, ended) = mpsc::channel();
    let telling = std::thread::spawn({
        let (maker, pane) = (maker.clone(), pane.clone());
        move || {
            Server::tell_the_maker(Some(&maker), &pane);
            let _ = done.send(());
        }
    });
    // Time to be inside the wait: the thread takes the pane's lock in no time, and is in `send` after that.
    std::thread::sleep(Duration::from_millis(300));
    let looked = Instant::now();
    let free = loop {
        if pane.inner.try_lock().is_ok() {
            break true;
        }
        if looked.elapsed() > crate::testkit::slack_for(Duration::from_secs(1)) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // The window is cut, which is what ends the wait, and what is waited for is seen to end.
    maker.disconnect();
    assert!(ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).is_ok(), "a window that is cut is not waited for any more");
    telling.join().expect("the telling ended");
    assert!(free, "the pane is locked while the window that made it is waited for");
}
