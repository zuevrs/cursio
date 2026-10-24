use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, mpsc};
use std::time::Duration;

fn attached_pane(id: u32, scrollback: usize, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo {
        id,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback,
        process: "zsh".into(),
        cwd: None,
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// How long the test waits for `set_size` before it gives up on the call. It is not a bound on the speed of the call: one that comes back
/// takes microseconds, and one that waits for the lock never comes back by itself, because the holder lets go only when it is told to, and
/// that is after the call. So a stop of the process, however long, makes no difference to what the test says, unless it lasts this long.
/// (The test was a bound of 50 ms of the wall clock, which a process that was not run for a moment failed, and b127 kept it because a
/// wait for a lock uses no CPU, so the thread's CPU clock reads the same for a call that waited as for one that did not: no clock at all.)
const GIVE_UP: Duration = Duration::from_secs(10);

#[gpui_kit::test]
fn a_pane_whose_size_did_not_change_does_not_lock_its_screen(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(41, 100, cx);
    let first = cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
    assert!(first);
    let term_arc = cx.update(|cx| terminal.read(cx).term.clone());
    assert_eq!(term_arc.lock().columns(), 100);
    assert_eq!(term_arc.lock().screen_lines(), 30);

    // A holder that has the lock of the screen and keeps it until it is told to let go (or until the test is gone and the sender with it).
    let locked = Arc::new(Barrier::new(2));
    let held = Arc::new(AtomicBool::new(false));
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let holder = {
        let (term, locked, held) = (term_arc.clone(), locked.clone(), held.clone());
        std::thread::spawn(move || {
            let _guard = term.lock();
            held.store(true, Ordering::SeqCst);
            locked.wait();
            let _ = release_rx.recv();
            held.store(false, Ordering::SeqCst);
        })
    };
    locked.wait();

    // The call has to be made here, where the terminal's entity lives, so what gives up on it is a watch that lets go of the holder when the
    // call has not come back after `GIVE_UP`, which a call that waits for the lock would then do, late, and which the test says afterwards.
    let (back_tx, back_rx) = mpsc::channel::<()>();
    let gave_up = Arc::new(AtomicBool::new(false));
    let watch = {
        let (gave_up, release) = (gave_up.clone(), release_tx.clone());
        std::thread::spawn(move || {
            if back_rx.recv_timeout(GIVE_UP) == Err(mpsc::RecvTimeoutError::Timeout) {
                gave_up.store(true, Ordering::SeqCst);
                let _ = release.send(());
            }
        })
    };

    let resized = cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
    // Read at once, before anything lets go: only the test (below) and the watch (after `GIVE_UP`) do.
    let was_held = held.load(Ordering::SeqCst);
    let _ = back_tx.send(());
    let _ = release_tx.send(());
    holder.join().unwrap();
    watch.join().unwrap();

    assert!(!gave_up.load(Ordering::SeqCst), "set_size waited for the lock of the screen: it came back only when the test let go of the holder");
    assert!(was_held, "set_size came back after the holder had let go of the lock, so it is not known that it did not wait for it");
    assert!(!resized, "unchanged size must return false");
}

#[gpui_kit::test]
fn the_grid_has_the_size_asked_for_after_a_snapshot_a_lightening_and_a_reattach(cx: &mut TestAppContext) {
    let (session, terminal) = attached_pane(42, 1_000, cx);
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0))));

    // 1. After a snapshot: the server's picture resized the grid to 80x24 while Terminal still cached 100x30.
    cx.update(|cx| {
        terminal.read(cx).term.lock().resize(GridSize { cols: 80, rows: 24 });
        assert!(terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
        let term = terminal.read(cx).term.lock();
        assert_eq!((term.columns(), term.screen_lines()), (100, 30));
    });

    // 2. After a lightening and restore: history is trimmed and restored, and a snapshot at an older size arrives.
    cx.update(|cx| {
        let mut lines = String::new();
        for i in 0..800 {
            lines.push_str(&format!("line {i}\r\n"));
        }
        terminal.read(cx).sink.feed(lines.as_bytes());
        assert!(terminal.update(cx, |t, _| t.lighten()));
        terminal.update(cx, |t, _| t.restore());
        terminal.read(cx).term.lock().resize(GridSize { cols: 72, rows: 20 });
        assert!(terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
        let term = terminal.read(cx).term.lock();
        assert_eq!((term.columns(), term.screen_lines()), (100, 30));
    });

    // 3. After a reattach / reconnect (and after copy_dimensions on a waiting pane, and alternate screen).
    cx.update(|cx| {
        terminal.update(cx, |t, cx| t.handle_events(vec![Incoming::Reconnected], cx));
        terminal.read(cx).term.lock().resize(GridSize { cols: 80, rows: 24 });
        assert!(terminal.update(cx, |t, _| t.set_size(112, 34, 8.0, 16.0)));
        let term = terminal.read(cx).term.lock();
        assert_eq!((term.columns(), term.screen_lines()), (112, 34));
    });

    cx.update(|cx| {
        terminal.read(cx).sink.feed(b"\x1b[?1049h");
        assert!(terminal.update(cx, |t, _| t.set_size(120, 36, 8.0, 16.0)));
        terminal.read(cx).sink.feed(b"\x1b[?1049l");
        let term = terminal.read(cx).term.lock();
        assert_eq!((term.columns(), term.screen_lines()), (120, 36));
    });

    let palette = Theme::new(Appearance::Dark).term;
    let waiting = cx.update(|cx| {
        cx.new(|cx| {
            let mut t = Terminal::spawn(&session, 43, None, None, 100, palette, cx);
            t.hold_launch = true;
            t.copy_dimensions((96, 28, 8.0, 16.0));
            t
        })
    });
    session.unregister(43);
    cx.update(|cx| {
        assert!(waiting.update(cx, |t, _| t.set_size(96, 28, 8.0, 16.0)));
        let term = waiting.read(cx).term.lock();
        assert_eq!((term.columns(), term.screen_lines()), (96, 28));
    });
}
