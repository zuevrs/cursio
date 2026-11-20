//! What a plugin's panels and places tell the windows is told with the locks that the other doors stand behind let go of first. A frame that is sent to a window that takes nothing from
//! its line waits for it (`Client::send`: for up to 10 s, and then the window is cut), so a lock that is held while it waits holds up everything that needs it for as long as that window is stuck:
//! the list of windows (a window that joins, a window that leaves, everything else that is told to the windows), and the plugins' surfaces (the kept panels and places that a window that
//! joins is told, and the answers to the fences and the opens that a window asked for). `place_set` copied the list of windows as the head of a `for` and so held it for the whole loop
//! (the guard is a temporary of the `for`), and the three of them kept and told under the lock of the surfaces.
//!
//! One window has a queue of one frame that is full and is never taken from, so a frame that is sent to it waits, and what is looked at is whether the locks can be taken meanwhile.

use super::*;
use crate::plugin_host::HostBackend;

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

/// The server's end of the plugins, as the plugin host calls it.
fn plugins(server: &Arc<Server>) -> ServerPluginBackend {
    ServerPluginBackend { server: Arc::downgrade(server) }
}

/// What can be taken while `tell` (on a thread of its own, as the host's effects are) waits for a window that takes nothing: the names of the locks that were not free for a second. The
/// window is cut at the end, which is what ends the wait, and what is waited for is seen to end.
fn held_during(server: &Arc<Server>, tell: impl FnOnce() + Send + 'static) -> Vec<&'static str> {
    let (stuck, _queue) = stuck_window(server);
    let (done, ended) = mpsc::channel();
    let telling = std::thread::spawn(move || {
        tell();
        let _ = done.send(());
    });
    // Time to be inside the wait: the thread takes the locks in no time, and is in `send` after that.
    std::thread::sleep(Duration::from_millis(300));
    let looked = Instant::now();
    let mut held = vec!["the list of windows", "the plugins' surfaces"];
    while !held.is_empty() && looked.elapsed() < crate::testkit::slack_for(Duration::from_secs(1)) {
        if server.clients.try_lock().is_ok() {
            held.retain(|name| *name != "the list of windows");
        }
        if server.plugin_surfaces.try_lock().is_ok() {
            held.retain(|name| *name != "the plugins' surfaces");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    stuck.disconnect();
    assert!(ended.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).is_ok(), "a window that is cut is not waited for any more");
    telling.join().expect("what was told ended");
    held
}

#[test]
fn what_a_plugin_tells_of_its_panels_and_places_is_told_without_the_locks_held_while_a_window_that_takes_nothing_is_waited_for() {
    type Site = (&'static str, fn(Arc<Server>));
    let sites: [Site; 4] = [
        ("broadcast_panel", |server| plugins(&server).broadcast_panel("p".into(), "main".into(), crate::tsp::panel::closing())),
        ("close_panel", |server| plugins(&server).close_panel("p".into(), "main".into())),
        ("place_set", |server| plugins(&server).place_set("p".into(), "pane.chip".into(), Some(crate::plugin_proto::PlaceChip::default()))),
        ("place_set, taken away", |server| plugins(&server).place_set("p".into(), "pane.chip".into(), None)),
    ];
    let mut held = Vec::new();
    for (name, tell) in sites {
        let server = Server::new_test_server();
        let said = server.clone();
        for lock_held in held_during(&server, move || tell(said)) {
            held.push(format!("{name}: {lock_held}"));
        }
    }
    assert!(held.is_empty(), "a lock is held while a window that takes nothing is waited for: {held:?}");
}

/// What the order of the news is for a window that joins: it is told the panels and the places that are kept, and what comes after is told in the order that it was said. The kept ones
/// are updated, and the list of windows copied, under the one lock of the surfaces, which is let go of before the frames are sent.
#[test]
fn a_panel_that_is_told_without_the_lock_is_still_kept_for_the_window_that_joins_after_it() {
    let server = Server::new_test_server();
    let plugins = plugins(&server);
    plugins.broadcast_panel("p".into(), "main".into(), crate::tsp::panel::closing());
    plugins.place_set("p".into(), "pane.chip".into(), Some(crate::plugin_proto::PlaceChip { text: "ok".into(), ..Default::default() }));
    {
        let surfaces = lock(&server.plugin_surfaces);
        assert!(surfaces.kept.contains_key(&("p".to_string(), "main".to_string())), "the panel is kept for the window that joins");
        assert_eq!(surfaces.places.get(&("p".to_string(), "pane.chip".to_string())).map(|chip| chip.text.as_str()), Some("ok"));
    }
    plugins.close_panel("p".into(), "main".into());
    plugins.place_set("p".into(), "pane.chip".into(), None);
    let surfaces = lock(&server.plugin_surfaces);
    assert!(!surfaces.kept.contains_key(&("p".to_string(), "main".to_string())), "a panel that was closed is not kept");
    assert!(surfaces.places.is_empty(), "a place that was taken away is not kept");
}
