//! A pane is given a name with the lock of the names (`Server::naming`) let go of before the windows are told. A frame that is sent to a window that takes nothing from its line waits for it
//! (`Client::send`: up to 10 s, and then the window is cut), and `naming` is what every start of a pane and every other name stands behind, so `rename` held them all for as long as a window was stuck.
//! What the windows are told is told one name after the other (`Server::named`) and is the name that the pane has when it is the turn of the telling, so the last word that a window is told of a name is
//! the pane's own.

use super::*;
use crate::wire::Outgoing;

/// A pane's number is the key of stores that every test of the binary shares, so this is an unusual one.
const PANE: u32 = 5201;

/// A window with a queue of `room` frames, that the caller reads and that its line never takes from: with room for no more than one frame that is already in it, it is a window that takes nothing.
fn window(server: &Server, id: u64, room: usize, full: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(room);
    if full {
        out.send(Arc::new(Vec::new())).expect("room for one frame");
    }
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client {
        id,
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

#[test]
fn a_pane_is_renamed_without_the_lock_of_the_names_held_while_a_window_that_takes_nothing_is_waited_for() {
    let server = Server::new_test_server();
    let _pane = server.add_test_pane(PANE, None, "zsh", None);
    let (stuck, _queue) = window(&server, 1, 1, true);
    let (done, ended) = mpsc::channel();
    let renaming = std::thread::spawn({
        let server = server.clone();
        move || {
            let _ = done.send(server.rename(PANE, Some("builder".into())));
        }
    });
    // Time to be inside the wait: the thread sets the name in no time, and is in `send` after that.
    std::thread::sleep(Duration::from_millis(300));
    let looked = Instant::now();
    let mut free = false;
    while !free && looked.elapsed() < crate::testkit::slack_for(Duration::from_secs(1)) {
        free = server.naming.try_lock().is_ok();
        std::thread::sleep(Duration::from_millis(10));
    }
    // The window is cut, which is what ends the wait, and what was waited for is seen to end.
    stuck.disconnect();
    assert_eq!(ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(Ok(())), "a window that is cut is not waited for any more");
    renaming.join().expect("the rename ended");
    assert!(free, "the lock of the names is held while a window that takes nothing is waited for: no pane can be started or named meanwhile");
    assert_eq!(lock(&server.pane(PANE).expect("the pane").inner).name.as_deref(), Some("builder"), "the name is the pane's whatever the window did");
}

#[test]
fn each_name_is_told_as_the_pane_has_it_and_the_last_word_is_its_own() {
    let server = Server::new_test_server();
    let _pane = server.add_test_pane(PANE + 1, None, "zsh", None);
    let (_window, queue) = window(&server, 2, 16, false);
    for name in [Some("first"), Some("second"), None] {
        server.rename(PANE + 1, name.map(str::to_string)).expect("a name that nobody has");
    }
    let told: Vec<Option<String>> = queue
        .try_iter()
        .filter_map(|frame| match wire::read_raw(&mut &frame[..]).and_then(|raw| raw.into_outgoing()) {
            Ok(Outgoing::Reply(Reply::Named { pane, name })) if pane == PANE + 1 => Some(name),
            _ => None,
        })
        .collect();
    assert_eq!(told, vec![Some("first".to_string()), Some("second".to_string()), None], "the names are told in the order that they were given");
}
