//! A window that takes nothing from its line is waited for by every frame that is sent to it (`Client::send`: for up to 10 s, and then the window is cut), and what is told to every window
//! is told with the list of windows copied first: the list is the lock that a window that joins, a window that leaves and every other thing that is told to the windows stand behind, so
//! a list that is held for the length of the wait holds all of them up for as long as one window that is stuck. `for client in lock(&clients).clone() { .. }` copies the list and holds
//! the guard all the same (the guard is a temporary of the `for`, and lives as long as the loop does), where `let windows = lock(&clients).clone(); for client in windows { .. }` does not.
//!
//! The windows are made here: one has a queue of one frame that is full and is never taken from, so a frame that is sent to it waits, and what is looked at is whether the list can
//! be taken meanwhile.

use super::*;
use crate::plugin_host::HostBackend;

/// The number of a pane and of the tab that has it, for tests of the server that no other test has.
const PANE: u32 = 4902;
const TAB: u32 = 4903;

/// A window whose queue is full and whose line takes nothing. The queue is kept by the caller, for a window whose queue is gone is a gone window, and a frame to it is not waited for.
fn stuck_window(server: &Server) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1);
    out.send(Arc::new(Vec::new())).expect("room for one frame");
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client {
        id: 1,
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

/// A place that tells the windows: its name, and what makes it tell them.
type Site = (&'static str, fn(Arc<Server>));

/// The server's end of the plugins, as the plugin host calls it.
fn plugins(server: &Arc<Server>) -> ServerPluginBackend {
    ServerPluginBackend { server: Arc::downgrade(server) }
}

/// Whether the list of windows can be taken while `tell` (on a thread of its own, as a broadcast is) waits for a window that takes nothing. The window is cut at the end, which is what
/// ends the wait, and what is waited for is seen to end.
fn list_is_free_during(server: &Arc<Server>, tell: impl FnOnce() + Send + 'static) -> bool {
    let (stuck, _queue) = stuck_window(server);
    let (done, ended) = mpsc::channel();
    let broadcast = std::thread::spawn(move || {
        tell();
        let _ = done.send(());
    });
    // Time to be inside the wait: the thread takes the list in no time, and is in `send` after that.
    std::thread::sleep(Duration::from_millis(300));
    let looked = Instant::now();
    let free = loop {
        if server.clients.try_lock().is_ok() {
            break true;
        }
        if looked.elapsed() > crate::testkit::slack_for(Duration::from_secs(1)) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    stuck.disconnect();
    assert!(ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).is_ok(), "a window that is cut is not waited for any more");
    broadcast.join().expect("the broadcast ended");
    free
}

#[test]
fn what_is_told_to_every_window_is_told_without_the_list_of_windows_held_while_a_window_that_takes_nothing_is_waited_for() {
    // `banner` is the one that always copied the list into a `Vec` of its own first, and it is here to show that a list that is free is seen as free.
    let sites: [Site; 9] = [
        ("tell_everyone", |server| server.tell_everyone(&Reply::Gone { pane: PANE })),
        ("tell_outside", |server| server.tell_outside()),
        ("show_tab", |server| {
            let _ = server.show_tab(TAB);
        }),
        ("banner", |server| {
            let _ = server.banner("a word", None, None);
        }),
        ("broadcast_plugins", |server| plugins(&server).broadcast_plugins(Vec::new())),
        ("broadcast_toast", |server| plugins(&server).broadcast_toast("p".into(), "info".into(), "t".into(), None)),
        ("compose_insert", |server| plugins(&server).compose_insert("p".into(), PANE, "x".into())),
        ("broadcast_panel", |server| plugins(&server).broadcast_panel("p".into(), "main".into(), crate::tsp::panel::closing())),
        ("close_panel", |server| plugins(&server).close_panel("p".into(), "main".into())),
    ];
    let mut held = Vec::new();
    for (name, tell) in sites {
        let server = Server::new_test_server();
        let _heard = server.add_test_pane(PANE, None, "zsh", None);
        lock(&server.tabs).push(TabGroup { id: TAB, name: None, layout: "h".to_string(), ratio: None, panes: vec![PANE], focus: false });
        let said = server.clone();
        if !list_is_free_during(&server, move || tell(said)) {
            held.push(name);
        }
    }
    assert!(held.is_empty(), "the list of windows is held while a window that takes nothing is waited for, by: {held:?}");
}
