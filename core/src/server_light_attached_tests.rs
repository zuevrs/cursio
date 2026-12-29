//! What the lightening of a pane (`server_light.rs`) keeps true when a window is ATTACHED to the pane and stays quiet for the grace
//! (`fix37_server_light_attached`): the pane lets go of its old history as one with no window does, the window is told nothing of it, and
//! every way in to the rows that were let go of brings them back first, so that its answer is the SAME bytes as for a pane that was never
//! lightened; a pane that was brought back is lightened again only after another whole grace. Most tests build two panes fed the same
//! lines: `whole` is never lightened (what a pane would say if the server did not do this), and `light` has a window attached, is quiet for
//! the grace and is lightened. The ways in are the ones the head of `server_light.rs` lists: the attach (of a second window, and of the
//! same one again at a size), a `Read` of more rows than are held, the scrollback save, a resize, and the first byte the program prints
//! (through the reader thread's own function, `read_pane`, over a pair of sockets: no program and no pty).
//! The helpers and the panes are those of `server_light_tests.rs`.

use super::light::Cold;
use super::light_tests::{AFTER, cell_bytes, feed, later, lighten, numbers, pane_of, same, snapshot_of, varied, window};
use super::*;

/// Two panes fed the same lines: the first is never lightened, the second has a window attached to it, was quiet for the grace and is
/// lightened now. The window has read what it was first sent, and the pane's inputs are kept alive.
struct Twins {
    server: Arc<Server>,
    whole: Arc<Pane>,
    light: Arc<Pane>,
    window: Arc<Client>,
    frames: mpsc::Receiver<Frame>,
    _inputs: [mpsc::Receiver<Vec<u8>>; 2],
}

fn twins(lines: usize, seed: u64) -> Twins {
    let server = Server::new_test_server();
    let (whole, a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(lines, seed);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    let (watcher, frames) = window(5);
    server.attach(&watcher, 2, None);
    while frames.try_recv().is_ok() {}
    let let_go = lighten(&light);
    assert!(let_go > lines / 2, "the pane was quiet for the whole grace and let go of its old history with the window attached ({let_go} rows)");
    {
        let inner = lock(&light.inner);
        assert!(inner.is_light());
        assert_eq!(inner.subscribers.len(), 1, "the window is attached still");
    }
    assert!(frames.try_recv().is_err(), "the window is told nothing of the lightening: the wire is what it was");
    Twins { server, whole, light, window: watcher, frames, _inputs: [a, b] }
}

/// The frame a window is sent when it attaches to `pane`, made as if the pane were called `id`: the snapshot of its history and screen.
fn snapshot_frame(pane: &Pane, id: u32) -> Vec<u8> {
    let mut inner = lock(&pane.inner);
    let title = inner.title.clone();
    let bytes = snapshot::snapshot(&mut inner.term, title.as_deref());
    wire::snapshot(id, inner.size.cols, inner.size.rows, &bytes)
}

/// Says that `pane` was brought back by what has just been done to it (begun at `started`), is not due again a moment before another whole
/// grace has passed from the last moment it was asked for, and is due then, so it is lightened again. Leaves it lightened.
fn due_again_only_after_a_whole_grace(pane: &Pane, started: Instant, what: &str) {
    let mut inner = lock(&pane.inner);
    assert!(!inner.is_light(), "{what}: the pane has all its rows again");
    let last = inner.light.used.max(inner.printed);
    assert!(last >= started, "{what}: the pane was noted as asked for when it was");
    assert_eq!(inner.lighten_if_due(last + AFTER - Duration::from_millis(1), AFTER), 0, "{what}: not a moment before another whole grace");
    assert!(!inner.is_light());
    assert!(inner.lighten_if_due(last + AFTER, AFTER) > 0, "{what}: lightened again after another whole grace");
    assert!(inner.is_light());
}

/// What the program prints, through the reader thread's own function: the bytes are written from a thread, as a pair of sockets holds
/// only a few thousand of them, and the function returns when the writing end is closed.
#[cfg(unix)]
fn print(server: &Arc<Server>, pane: &Arc<Pane>, bytes: &[u8]) {
    let (reading, mut writing) = UnixStream::pair().expect("a pair of sockets");
    let bytes = bytes.to_vec();
    let writer = std::thread::spawn(move || writing.write_all(&bytes).expect("what the program prints is written"));
    read_pane(server.clone(), pane.clone(), File::from(std::os::fd::OwnedFd::from(reading)));
    writer.join().expect("the writer thread");
}

/// The bytes of the output frames in a window's queue, in order: what the window was sent of what the program printed.
#[cfg(unix)]
fn heard(frames: &mpsc::Receiver<Frame>) -> Vec<u8> {
    let kind = wire::output(0, b"")[0];
    let mut out = Vec::new();
    while let Ok(frame) = frames.try_recv() {
        // A frame is its kind, its length (4 bytes) and the pane (4 bytes) before the bytes.
        if frame[0] == kind {
            out.extend_from_slice(&frame[9..]);
        }
    }
    out
}

#[test]
fn a_pane_with_a_window_attached_that_was_quiet_for_the_grace_lets_go_of_its_old_history_and_tells_the_window_nothing() {
    let t = twins(9_000, 31);
    let inner = lock(&t.light.inner);
    assert_eq!(inner.term.history_size(), light::KEEP, "the newest rows are kept");
    assert_eq!(inner.light.cold.as_ref().map(Cold::rows), Some(lock(&t.whole.inner).term.history_size() - light::KEEP));
    assert!(t.frames.try_recv().is_err());
}

#[test]
fn a_second_window_that_attaches_is_sent_what_a_pane_that_was_never_lightened_would_send() {
    let t = twins(9_000, 32);
    let (second, second_frames) = window(6);
    let started = Instant::now();
    t.server.attach(&second, 2, None);
    let sent = second_frames.try_recv().expect("the snapshot is the first thing the second window is sent");
    let expected = snapshot_frame(&t.whole, 2);
    assert!(*sent == expected, "the replay for the second window is the same bytes ({} against {})", sent.len(), expected.len());
    assert_eq!(lock(&t.light.inner).subscribers.len(), 2, "both windows are attached");
    assert!(t.frames.try_recv().is_err(), "the window that was there is told nothing of it");
    same(&t.whole, &t.light, "after the second window attached");
    due_again_only_after_a_whole_grace(&t.light, started, "an attach");
}

#[test]
fn the_window_that_attaches_again_at_a_size_is_sent_the_history_wrapped_at_it_all_of_it() {
    // What `Terminal::restore` asks when a tab that the window had let go of the history of is shown: an attach that gives the size.
    let t = twins(9_000, 33);
    let size = Size { cols: 87, rows: 25, cell_w: 8, cell_h: 17 };
    {
        let mut inner = lock(&t.whole.inner);
        resize(&t.whole, &mut inner, size);
    }
    let started = Instant::now();
    t.server.handle(&t.window, Request::Attach { pane: 2, cols: 87, rows: 25, cell_w: 8, cell_h: 17 });
    let sent = t.frames.try_recv().expect("the snapshot");
    let expected = snapshot_frame(&t.whole, 2);
    assert!(*sent == expected, "the history wrapped at the new width, all of it ({} against {})", sent.len(), expected.len());
    assert_eq!(lock(&t.light.inner).subscribers.len(), 1, "a window that attaches again is still one window");
    same(&t.whole, &t.light, "after the attach at another size");
    due_again_only_after_a_whole_grace(&t.light, started, "an attach with a size");
}

#[test]
fn a_read_of_more_rows_than_are_held_is_answered_with_the_text_of_a_pane_that_was_never_lightened() {
    // `cursio read -n`, the MCP tool `pane_read` and a plugin's `PanesRead` all end in this request.
    let t = twins(8_000, 34);
    let ask = |lines: usize, marked: bool| {
        t.server.handle(&t.window, Request::Read { pane: 2, lines, marked });
        let sent = t.frames.try_recv().expect("the answer to a Read");
        let text = t.server.read(1, lines, marked).expect("pane 1");
        (sent, wire::control(&Reply::Text { pane: 2, text }))
    };
    for lines in [0, 1, 20, 100, 400] {
        for marked in [false, true] {
            let (sent, expected) = ask(lines, marked);
            assert!(*sent == expected, "a Read of {lines} lines (marked: {marked})");
        }
    }
    assert!(lock(&t.light.inner).is_light(), "what is held answers a Read of up to 400 rows: the pane stays lightened");
    for lines in [401, 3_000, 100_000] {
        for marked in [false, true] {
            let started = Instant::now();
            let (sent, expected) = ask(lines, marked);
            assert!(*sent == expected, "a Read of {lines} lines (marked: {marked}) needs rows that were let go of");
            due_again_only_after_a_whole_grace(&t.light, started, "a Read of more rows than are held");
        }
    }
}

#[test]
fn the_scrollback_that_is_kept_for_a_restart_is_made_from_the_whole_history_of_a_pane_with_a_window_attached() {
    let t = twins(9_000, 35);
    let dir = std::env::temp_dir().join(format!("cursio-light-attached-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder of the test's own");
    // The saving thread comes every second, and a pane that was saved long ago and has printed nothing since is not woken by it.
    assert!(!lock(&t.light.inner).unsaved);
    save_pane_in(&dir, &t.light, 8_000, Some(QUIET_BEFORE_SAVING), false);
    assert!(lock(&t.light.inner).is_light(), "nothing to save: the pane is left as it is");
    assert!(scrollsave::read(&dir, 2).is_none());
    // As the server does when it ends: whatever the program is doing.
    let started = Instant::now();
    save_pane_in(&dir, &t.whole, 8_000, None, true);
    save_pane_in(&dir, &t.light, 8_000, None, true);
    let (kept_whole, kept_light) = (scrollsave::read(&dir, 1).expect("a file for the whole pane"), scrollsave::read(&dir, 2).expect("a file for the pane"));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(kept_whole.lines, kept_light.lines);
    assert!(kept_whole.lines > 4_000, "the file has the lines of the history and not only the ones that were held ({})", kept_whole.lines);
    assert!(kept_whole.text == kept_light.text, "the same text");
    due_again_only_after_a_whole_grace(&t.light, started, "a save");
}

#[test]
fn a_resize_from_the_window_wraps_the_whole_history_of_a_pane_it_is_attached_to() {
    let t = twins(8_000, 36);
    let narrower = Size { cols: 70, rows: 40, cell_w: 8, cell_h: 17 };
    {
        let mut inner = lock(&t.whole.inner);
        resize(&t.whole, &mut inner, narrower);
    }
    let started = Instant::now();
    t.server.handle(&t.window, Request::Resize { pane: 2, cols: 70, rows: 40, cell_w: 8, cell_h: 17 });
    same(&t.whole, &t.light, "after the resize");
    assert!(snapshot_of(&t.whole) == snapshot_of(&t.light), "the same bytes for the next window");
    due_again_only_after_a_whole_grace(&t.light, started, "a resize");
    // The same grid again asks for nothing: the pane stays lightened, and the grace is not moved.
    let before = lock(&t.light.inner).light.used;
    t.server.handle(&t.window, Request::Resize { pane: 2, cols: 70, rows: 40, cell_w: 9, cell_h: 18 });
    let inner = lock(&t.light.inner);
    assert!(inner.is_light(), "a change of the size of a cell is not a change of the grid");
    assert_eq!(inner.light.used, before);
}

#[test]
fn a_resize_of_a_pane_that_is_whole_counts_as_the_window_being_at_work_in_it() {
    // A window that is resizing a pane has asked something of it, whether or not the pane had let go of its history: the grace is counted
    // from the resize, as it is from an attach, and a window that has only stayed attached moves nothing.
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let (watcher, _frames) = window(5);
    server.attach(&watcher, 1, None);
    std::thread::sleep(Duration::from_millis(2));
    let started = Instant::now();
    server.handle(&watcher, Request::Resize { pane: 1, cols: 100, rows: 30, cell_w: 8, cell_h: 17 });
    due_again_only_after_a_whole_grace(&pane, started, "a resize of a pane that was whole");
}

#[cfg(unix)]
#[test]
fn the_first_byte_that_a_quiet_pane_with_a_window_attached_prints_brings_it_back_and_the_window_is_sent_it_as_ever() {
    let t = twins(9_000, 37);
    let printed = varied(3_000, 38);
    let started = Instant::now();
    print(&t.server, &t.whole, &printed);
    print(&t.server, &t.light, &printed);
    assert!(heard(&t.frames) == printed, "the window is sent the bytes the program printed, all of them and in order");
    same(&t.whole, &t.light, "after 3,000 lines were printed to a lightened pane that a window is attached to");
    assert!(snapshot_of(&t.whole) == snapshot_of(&t.light));
    assert!(lock(&t.light.inner).unsaved, "it is saved to disk when it is quiet again, as any pane");
    due_again_only_after_a_whole_grace(&t.light, started, "output");
}

#[cfg(unix)]
#[test]
fn an_update_of_the_screen_that_never_ended_is_cut_in_a_whole_pane() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let first = varied(5_000, 39);
    feed(&whole, &first);
    feed(&light, &first);
    let (watcher, _frames) = window(5);
    server.attach(&watcher, 2, None);
    // A program began an update of the screen and has printed nothing since; the parser holds what it was given until it ends.
    let begun = b"\x1b[?2026hbegun, and never ended\r\n";
    feed(&whole, begun);
    feed(&light, begun);
    assert!(lighten(&light) > 4_000);
    let (reading, writing) = UnixStream::pair().expect("a pair of sockets");
    let reader = {
        let (server, pane) = (server.clone(), light.clone());
        std::thread::spawn(move || read_pane(server, pane, File::from(std::os::fd::OwnedFd::from(reading))))
    };
    // The reader cuts the update at its deadline, 150 ms on, and must bring the pane back before it writes what it held.
    let waited = Instant::now();
    while lock(&light.inner).is_light() && waited.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!lock(&light.inner).is_light(), "the pane was brought back when the update was cut");
    drop(writing);
    reader.join().expect("the reader thread");
    {
        let mut guard = lock(&whole.inner);
        let inner = &mut *guard;
        inner.parser.stop_sync(&mut inner.term);
    }
    same(&whole, &light, "after the update was cut");
}

#[test]
fn a_pane_on_the_alternate_screen_a_pane_with_a_surface_and_a_small_pane_are_left_as_they_are_with_a_window_attached() {
    let server = Server::new_test_server();
    let (alternate, _a) = pane_of(&server, 1, 9_000, 110, 32);
    let (surface, _b) = pane_of(&server, 2, 9_000, 110, 32);
    let (small, _c) = pane_of(&server, 3, 9_000, 110, 32);
    feed(&alternate, &numbers(3_000));
    feed(&alternate, b"\x1b[?1049h");
    feed(&surface, &numbers(3_000));
    lock(&surface.inner).tsp = Some(Box::new(Tsp::new(Size { cols: 110, rows: 32, cell_w: 8, cell_h: 17 }, true)));
    feed(&small, &numbers(800));
    let (watcher, _frames) = window(3);
    for id in 1..=3 {
        server.attach(&watcher, id, None);
    }
    assert_eq!(server.lighten_idle_panes(later(), AFTER), 0);
    for id in 1..=3 {
        let pane = server.pane(id).expect("a pane");
        assert!(!lock(&pane.inner).is_light(), "pane {id}");
    }
}

#[test]
fn thirty_panes_of_ten_thousand_lines_with_a_window_attached_to_each_take_a_small_part_of_the_memory_when_the_grace_is_over() {
    // The figures of the owner's real use: a window attaches every pane of every saved tab when it opens, and stays.
    let server = Server::new_test_server();
    let (watcher, frames) = window(3);
    let mut keep = Vec::new();
    let mut whole = 0;
    for id in 1..=30 {
        let (pane, inputs) = pane_of(&server, id, 10_000, 110, 32);
        keep.push(inputs);
        feed(&pane, &numbers(10_001));
        whole += cell_bytes(lock(&pane.inner).term.history_size(), 110);
        server.attach(&watcher, id, None);
        while frames.try_recv().is_ok() {}
    }
    assert_eq!(server.lighten_idle_panes(later(), AFTER), 30, "every pane is quiet, and every pane has a window");
    let mut kept = 0;
    for id in 1..=30 {
        let pane = server.pane(id).expect("a pane");
        let inner = lock(&pane.inner);
        assert_eq!(inner.subscribers.len(), 1, "pane {id}: the window is attached still");
        kept += cell_bytes(inner.term.history_size(), 110) + inner.light.cold.as_ref().map_or(0, Cold::bytes);
    }
    assert!(kept * 15 < whole, "the history of thirty panes takes {} KB where it took {} KB", kept / 1024, whole / 1024);
    assert!(frames.try_recv().is_err(), "the window is told nothing");

    // A tab is shown: the window attaches again and is given the history it would have had of a pane that was never lightened.
    let (twin, _kept) = pane_of(&server, 31, 10_000, 110, 32);
    feed(&twin, &numbers(10_001));
    for id in [1, 17, 30] {
        server.attach(&watcher, id, None);
        let sent = frames.try_recv().expect("the snapshot");
        let expected = snapshot_frame(&twin, id);
        assert!(*sent == expected, "pane {id}: the snapshot is the same bytes ({} against {})", sent.len(), expected.len());
        while frames.try_recv().is_ok() {}
    }
}
