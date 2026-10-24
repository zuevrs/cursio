use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, mpsc};
use std::time::{Duration, Instant};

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

#[gpui_kit::test]
fn a_pane_whose_size_did_not_change_does_not_lock_its_screen(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(41, 100, cx);
    let first = cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
    assert!(first);
    let term_arc = cx.update(|cx| terminal.read(cx).term.clone());
    assert_eq!(term_arc.lock().columns(), 100);
    assert_eq!(term_arc.lock().screen_lines(), 30);

    let locked = Arc::new(Barrier::new(2));
    let locked_bg = locked.clone();
    let held = Arc::new(AtomicBool::new(false));
    let held_bg = held.clone();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let term_bg = term_arc.clone();

    let holder = std::thread::spawn(move || {
        let _guard = term_bg.lock();
        held_bg.store(true, Ordering::SeqCst);
        locked_bg.wait();
        let _ = release_rx.recv_timeout(Duration::from_millis(200));
        held_bg.store(false, Ordering::SeqCst);
    });

    locked.wait();
    let started = Instant::now();
    let resized = cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0)));
    let elapsed = started.elapsed();
    let was_held = held.load(Ordering::SeqCst);
    let _ = release_tx.send(());
    holder.join().unwrap();

    assert!(!resized, "unchanged size must return false");
    assert!(was_held, "set_size waited for self.term.lock() instead of returning immediately");
    // The wall clock, and kept as it was: a call that waits for the lock uses no CPU, so the thread's CPU clock would read the same for a
    // `set_size` that waited as for one that did not. (What this test went red for at a stop of the process for 3 s was the greeting of
    // `attached_pane`'s session, which has 20 s now: `session::greeting_wait`.)
    assert!(elapsed < Duration::from_millis(50), "set_size took {elapsed:?} while lock was held");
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
