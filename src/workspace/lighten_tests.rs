use super::*;
use crate::layout::{Axis, Node};
use crate::marks;
use crate::session::GridSize;
use crate::snapshot::snapshot;
use crate::terminal::{LIGHT_LINES, lighten_term, prepare_restore_term, restore_term_snapshot};
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

fn term_fixture(scrollback: usize) -> Term<VoidListener> {
    Term::new(crate::osc::emulator(scrollback, Osc52::OnlyCopy), &GridSize { cols: 40, rows: 10 }, VoidListener)
}

fn feed_lines(term: &mut Term<VoidListener>, from: usize, to: usize) {
    let mut text = String::new();
    for n in from..to {
        text.push_str(&format!("line {n:04}\r\n"));
    }
    Processor::<StdSyncHandler>::new().advance(term, text.as_bytes());
}

fn row_text(term: &Term<VoidListener>, line: Line) -> String {
    let grid = term.grid();
    (0..grid.columns())
        .map(|col| grid[line][Column(col)].c)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn all_nonempty_lines(term: &Term<VoidListener>) -> Vec<String> {
    let grid = term.grid();
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(|line| row_text(term, Line(line)))
        .filter(|text| !text.is_empty())
        .collect()
}

fn visible_viewport_lines(term: &Term<VoidListener>) -> Vec<String> {
    let grid = term.grid();
    let offset = grid.display_offset() as i32;
    (0..grid.screen_lines() as i32)
        .map(|row| row_text(term, Line(row - offset)))
        .collect()
}

#[test]
fn a_tab_you_left_is_lightened_after_five_seconds() {
    assert_eq!(LIGHT_AFTER, Duration::from_secs(5));

    let t0 = Instant::now();
    let mut hidden_since = None;
    let mut client = term_fixture(10_000);
    let mut server = term_fixture(10_000);
    feed_lines(&mut client, 0, 2_000);
    feed_lines(&mut server, 0, 2_000);
    let full_history = client.history_size();
    assert!(full_history > 1_900);

    // Leave the tab at t=0 and come back within 5 seconds (at t=4.9s):
    // the pane was never lightened and switching back does not ask the server for a snapshot.
    assert_eq!(history_step(false, &mut hidden_since, t0, LIGHT_AFTER), HistoryStep::Wait);
    assert_eq!(
        history_step(false, &mut hidden_since, t0 + Duration::from_millis(4_900), LIGHT_AFTER),
        HistoryStep::Wait
    );
    assert_eq!(client.history_size(), full_history);
    assert_eq!(
        history_step(true, &mut hidden_since, t0 + Duration::from_millis(4_950), LIGHT_AFTER),
        HistoryStep::Restore
    );
    assert_eq!(hidden_since, None);

    // Leave the tab again at t=10s and stay away for 5 seconds (t=15s):
    // it is lightened to LIGHT_LINES, and switching back restores the full history from the server.
    let left_at = t0 + Duration::from_secs(10);
    assert_eq!(history_step(false, &mut hidden_since, left_at, LIGHT_AFTER), HistoryStep::Wait);
    assert_eq!(
        history_step(false, &mut hidden_since, left_at + LIGHT_AFTER, LIGHT_AFTER),
        HistoryStep::Lighten
    );
    let saved_offset = lighten_term(&mut client);
    assert_eq!(client.history_size(), LIGHT_LINES);

    assert_eq!(
        history_step(true, &mut hidden_since, left_at + Duration::from_secs(6), LIGHT_AFTER),
        HistoryStep::Restore
    );
    assert!(prepare_restore_term(&mut client, 10_000));
    let snap = snapshot(&mut server, None);
    restore_term_snapshot(&mut client, &snap, &[], saved_offset);
    assert_eq!(client.history_size(), full_history);
}

#[test]
fn a_pane_in_view_is_never_lightened() {
    // Active tab has four split panes (1 focused, 2..=4 unfocused but visible right now);
    // background tab has pane 5.
    let active_root = Node::Split {
        axis: Axis::Columns,
        ratio: 0.5,
        placed: false,
        first: Box::new(Node::Split {
            axis: Axis::Rows,
            ratio: 0.5,
            placed: false,
            first: Box::new(Node::Leaf(1)),
            second: Box::new(Node::Leaf(2)),
        }),
        second: Box::new(Node::Split {
            axis: Axis::Rows,
            ratio: 0.5,
            placed: false,
            first: Box::new(Node::Leaf(3)),
            second: Box::new(Node::Leaf(4)),
        }),
    };
    let shown = active_root.leaves();
    assert_eq!(shown, vec![1, 2, 3, 4]);

    let t0 = Instant::now();
    let mut panes: Vec<(u32, Option<Instant>, Term<VoidListener>)> = (1..=5)
        .map(|id| {
            let mut term = term_fixture(10_000);
            feed_lines(&mut term, 0, 2_000);
            (id, None, term)
        })
        .collect();
    let full_history = panes[0].2.history_size();

    for elapsed in [Duration::ZERO, Duration::from_secs(5), Duration::from_secs(45), Duration::from_secs(120)] {
        let now = t0 + elapsed;
        for (id, hidden_since, term) in &mut panes {
            let step = history_step(shown.contains(id), hidden_since, now, LIGHT_AFTER);
            if *id <= 4 {
                assert_eq!(step, HistoryStep::Restore, "split pane {id} in active tab must never be lightened");
                assert_eq!(*hidden_since, None);
                assert_eq!(term.history_size(), full_history);
            } else if elapsed >= LIGHT_AFTER {
                assert_eq!(step, HistoryStep::Lighten);
                lighten_term(term);
                assert_eq!(term.history_size(), LIGHT_LINES);
            } else {
                assert_eq!(step, HistoryStep::Wait);
                assert_eq!(term.history_size(), full_history);
            }
        }
    }
}

#[test]
fn the_pane_holds_the_same_lines_after_lighten_and_restore() {
    for initial_scroll in [0usize, 120, 650] {
        let mut server = term_fixture(10_000);
        let mut client = term_fixture(10_000);

        feed_lines(&mut server, 0, 1_999);
        feed_lines(&mut client, 0, 1_999);
        // Print the final line and prompt, then tag the prompt row (as OSC 133;B does after the prompt text)
        // so prompt marks and cursor position are exercised.
        Processor::<StdSyncHandler>::new().advance(&mut server, b"line 1999\r\nprompt> ");
        Processor::<StdSyncHandler>::new().advance(&mut client, b"line 1999\r\nprompt> ");
        marks::tag(&mut server, 0, Some("/tmp/proj"));
        marks::tag(&mut client, 0, Some("/tmp/proj"));

        if initial_scroll > 0 {
            client.scroll_display(Scroll::Delta(initial_scroll as i32));
        }
        assert_eq!(client.grid().display_offset(), initial_scroll);

        let expected_lines = all_nonempty_lines(&client);
        let expected_viewport = visible_viewport_lines(&client);
        let expected_bottom = {
            let mut copy = term_fixture(10_000);
            let snap = snapshot(&mut server, None);
            Processor::<StdSyncHandler>::new().advance(&mut copy, &snap);
            visible_viewport_lines(&copy)
        };
        let expected_cursor = client.grid().cursor.point;
        let expected_marks = marks::marks(&client);
        assert_eq!(expected_marks.len(), 1);

        let saved_offset = lighten_term(&mut client);
        assert_eq!(saved_offset, initial_scroll);
        assert_eq!(client.history_size(), LIGHT_LINES);

        // On the tab-switch frame (`prepare_restore_term`), before the server's snapshot arrives,
        // the pane never clears its screen or its last 400 lines of history.
        assert!(prepare_restore_term(&mut client, 10_000));
        assert_eq!(client.history_size(), LIGHT_LINES);
        if initial_scroll == 0 {
            assert_eq!(visible_viewport_lines(&client), expected_bottom);
        } else if initial_scroll <= LIGHT_LINES {
            assert_eq!(visible_viewport_lines(&client), expected_viewport);
        }

        // Now the server's snapshot answers: all 2,000 lines, cursor, scroll position, and prompt mark are back.
        let snap = snapshot(&mut server, None);
        restore_term_snapshot(&mut client, &snap, &[], saved_offset);

        assert_eq!(all_nonempty_lines(&client), expected_lines);
        assert_eq!(client.grid().cursor.point, expected_cursor);
        assert_eq!(client.grid().display_offset(), initial_scroll);
        assert_eq!(visible_viewport_lines(&client), expected_viewport);
        assert_eq!(marks::marks(&client), expected_marks);
    }
}

#[test]
fn a_line_that_came_in_while_the_pane_was_light_is_not_lost() {
    let mut server = term_fixture(10_000);
    let mut client = term_fixture(10_000);
    feed_lines(&mut server, 0, 2_000);
    feed_lines(&mut client, 0, 2_000);

    let saved_offset = lighten_term(&mut client);
    assert_eq!(client.history_size(), LIGHT_LINES);

    // Output keeps arriving in the background while the pane is light.
    feed_lines(&mut server, 2_000, 2_025);
    feed_lines(&mut client, 2_000, 2_025);
    assert_eq!(client.history_size(), LIGHT_LINES);
    let bottom_while_light = visible_viewport_lines(&client);
    assert!(bottom_while_light.iter().any(|line| line == "line 2024"), "{bottom_while_light:?}");

    // Server takes its snapshot at line 2024, and lines 2025..2030 arrive between the snapshot and the switch.
    let snap = snapshot(&mut server, None);
    let mut in_flight = String::new();
    for n in 2_025..2_030 {
        in_flight.push_str(&format!("line {n:04}\r\n"));
    }
    Processor::<StdSyncHandler>::new().advance(&mut server, in_flight.as_bytes());

    assert!(prepare_restore_term(&mut client, 10_000));
    restore_term_snapshot(&mut client, &snap, in_flight.as_bytes(), saved_offset);

    let restored = all_nonempty_lines(&client);
    assert_eq!(restored.len(), 2_030);
    assert_eq!(restored.first().map(String::as_str), Some("line 0000"));
    assert_eq!(restored.get(2_024).map(String::as_str), Some("line 2024"));
    assert_eq!(restored.last().map(String::as_str), Some("line 2029"));
    assert_eq!(restored, all_nonempty_lines(&server));
}

#[test]
fn prepare_restore_and_apply_restored_offset_share_the_400_line_boundary_and_leave_no_stale_offset() {
    use crate::terminal::{apply_restored_offset, history_was_cut, remember_light_offset, take_light_offset};
    use alacritty_terminal::sync::FairMutex;

    // The panes here are this Mac's (`None`): a saved place is kept by the Computer that holds the pane as well as by its number (`terminal::LightKey`).
    assert!(!history_was_cut(LIGHT_LINES - 1));
    assert!(history_was_cut(LIGHT_LINES));
    assert!(history_was_cut(LIGHT_LINES + 1));

    // 1. At 399 lines of history (< LIGHT_LINES), nothing was trimmed: `prepare_restore_term` is false, the scroll offset stays on
    // the grid without a server snapshot, and `apply_restored_offset` clears any saved offset so it cannot fire later when history
    // grows past 400 lines.
    let pane_short = 900_001;
    let mut short = term_fixture(10_000);
    // 10-row viewport (9 lines + cursor line) + 399 history lines = 408 lines printed.
    feed_lines(&mut short, 0, LIGHT_LINES - 1 + 9);
    assert_eq!(short.history_size(), LIGHT_LINES - 1);
    short.scroll_display(Scroll::Delta(75));
    let offset_399 = lighten_term(&mut short);
    assert_eq!(offset_399, 75);
    remember_light_offset(None, pane_short, offset_399);
    assert!(!prepare_restore_term(&mut short, 10_000));
    let short_mutex = FairMutex::new(short);
    apply_restored_offset(None, pane_short, &short_mutex);
    assert_eq!(take_light_offset(None, pane_short), None, "no stale offset may remain after restoring a <400-line pane");
    {
        let mut guard = short_mutex.lock();
        guard.scroll_display(Scroll::Bottom);
        feed_lines(&mut guard, 500, 700);
        assert!(guard.history_size() > LIGHT_LINES);
    }
    apply_restored_offset(None, pane_short, &short_mutex);
    assert_eq!(
        short_mutex.lock().grid().display_offset(),
        0,
        "growing past 400 lines later must not jump the viewport to an old lightened offset"
    );

    // 2. At exactly 400 lines (`== LIGHT_LINES`) and 401 lines (`> LIGHT_LINES`), both `prepare_restore_term` and
    // `apply_restored_offset` treat the history as cut, restoring the saved scroll offset after the server snapshot resets
    // `display_offset` to 0.
    for (pane_id, history_lines) in [(900_002, LIGHT_LINES), (900_003, LIGHT_LINES + 1)] {
        let mut server = term_fixture(10_000);
        let mut client = term_fixture(10_000);
        let total_lines = history_lines + 9;
        feed_lines(&mut server, 0, total_lines);
        feed_lines(&mut client, 0, total_lines);
        assert_eq!(client.history_size(), history_lines);

        client.scroll_display(Scroll::Delta(120));
        let saved = lighten_term(&mut client);
        assert_eq!(saved, 120);
        assert_eq!(client.history_size(), LIGHT_LINES);
        remember_light_offset(None, pane_id, saved);

        assert!(prepare_restore_term(&mut client, 10_000), "history_lines={history_lines} must request restore");
        let snap = snapshot(&mut server, None);
        let client_mutex = FairMutex::new(client);
        // A flush before the snapshot arrives (while `display_offset` is still 120) must not consume the saved offset.
        apply_restored_offset(None, pane_id, &client_mutex);
        Processor::<StdSyncHandler>::new().advance(&mut *client_mutex.lock(), &snap);
        assert_eq!(client_mutex.lock().grid().display_offset(), 0, "snapshot resets display_offset before apply_restored_offset");
        apply_restored_offset(None, pane_id, &client_mutex);
        assert_eq!(
            client_mutex.lock().grid().display_offset(),
            120,
            "history_lines={history_lines} must restore its scroll offset"
        );
        assert_eq!(take_light_offset(None, pane_id), None);
    }
}
