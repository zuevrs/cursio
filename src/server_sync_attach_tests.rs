//! What a window is shown of a pane whose program is inside a synchronized update (`CSI ? 2026 h`, until `CSI ? 2026 l` or 150 ms): the terminal of the pane holds what the program printed since the update began
//! and has not drawn it, so a window that is sent the picture of the pane (by `attach`, or by `pay_owed` when it fell behind) is sent a screen that lacks those lines, and the output that comes after the picture
//! carries the end of the update and not its lines: the window never has them. What it is sent after the picture is the update from its beginning, held and drawn at its end as the pane does it (`Taps::pending_for`),
//! and the picture is not drawn early: a window that showed the lines of an update that is not over would show the half of a screen that the program asked not to be shown.
//! The panes are the server's test panes (no program, no terminal), as in `server_two_windows_tests.rs`; the window is the real sink of a pane (`Sink`). No agent runs and no pseudo-terminal opens.

use super::light_tests::{feed, pane_of, window};
use super::*;
use crate::session::{Incoming as Told, Proxy, Sink};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

const COLS: usize = 24;
const ROWS: usize = 6;
const HISTORY: usize = 50;

/// The numbers of the panes of these tests: unusual, for the stores that a pane is keyed in are shared by every test of the binary.
const PANES: u32 = 74_100;

const BEGINS: &str = "\x1b[?2026h";
const ENDS: &str = "\x1b[?2026l";

/// What a program prints that draws a screen in one update: lines before it, then the update (a row cleared and written again, a letter of three bytes and one of two, a colour, a title that ends with a bell, the
/// cursor put on another row) and a line after it.
fn stream() -> Vec<u8> {
    ["one\r\ntwo\r\nthree\r\n", BEGINS, "\x1b[2;1H\x1b[2Kheld \u{65e5}\u{672c} \u{e9}\x1b[1;31m red\x1b[0m", "\x1b]2;a title\x07", "\x1b[5;3Hmoved", ENDS, " and after\r\n"]
        .concat()
        .into_bytes()
}

/// Where in the stream the update begins and ends: the offsets just after `CSI ? 2026 h` and just after `CSI ? 2026 l`.
fn update_of(stream: &[u8]) -> (usize, usize) {
    let after = |sequence: &str| stream.windows(sequence.len()).position(|slice| slice == sequence.as_bytes()).expect("the sequence is in the stream") + sequence.len();
    (after(BEGINS), after(ENDS))
}

/// A window of a person: the real sink of a pane and its terminal, and what the server queued for it is taken as the window takes it.
struct Far {
    sink: Arc<Sink>,
    term: Arc<FairMutex<Term<Proxy>>>,
    _told: UnboundedReceiver<Told>,
}

impl Far {
    fn new() -> Far {
        let (tx, told) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Arc::new(FairMutex::new(Term::new(osc::emulator(HISTORY, Osc52::OnlyCopy), &GridSize(COLS, ROWS), proxy.clone())));
        Far { sink: Sink::new(term.clone(), proxy), term, _told: told }
    }

    /// What the window does with each frame of its queue, in order: a picture is put in, output is given to the pane.
    fn take(&self, queue: &mpsc::Receiver<Frame>) {
        for frame in queue.try_iter() {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) {
                Some(wire::Outgoing::Snapshot { cols, rows, data, .. }) => self.sink.restore_for_test(cols, rows, &data),
                Some(wire::Outgoing::Output { data, .. }) => self.sink.feed(&data),
                _ => {}
            }
        }
    }
}

/// A cell as the next bytes can see it: a blank is its background and nothing else (the picture does not keep what a pen left on a blank).
type Seen = (char, Color, Color, u32, Vec<char>);

fn cells_of<T: EventListener>(term: &Term<T>) -> Vec<Vec<Seen>> {
    let grid = term.grid();
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(|line| {
            (0..grid.columns())
                .map(|column| {
                    let cell = &grid[Line(line)][Column(column)];
                    if cell.c == ' ' || cell.c == '\t' {
                        return (' ', Color::Named(NamedColor::Foreground), cell.bg, 0, Vec::new());
                    }
                    (cell.c, cell.fg, cell.bg, u32::from(cell.flags.bits()), cell.zerowidth().map(<[char]>::to_vec).unwrap_or_default())
                })
                .collect()
        })
        .collect()
}

/// The text of every row, from the oldest line of the history to the last row of the screen.
fn text_of<T: EventListener>(term: &Term<T>) -> Vec<String> {
    cells_of(term).iter().map(|row| row.iter().map(|cell| cell.0).collect::<String>().trim_end().to_string()).collect()
}

/// Where the cursor is, how the pen is set and which modes are on.
fn manner_of<T: EventListener>(term: &Term<T>) -> String {
    let grid = term.grid();
    let pen = &grid.cursor.template;
    format!("{:?} {:?} {:?} {:?} {:?}", grid.cursor.point, pen.fg, pen.bg, pen.flags, term.mode())
}

/// What the window shows against what the pane shows: the first thing that differs, or nothing.
fn difference(pane: &Pane, far: &Far) -> Option<String> {
    let inner = lock(&pane.inner);
    let window = far.term.lock();
    if cells_of(&inner.term) != cells_of(&window) {
        return Some(format!("the pane shows {:?} and the window {:?}", text_of(&inner.term), text_of(&window)));
    }
    let (theirs, ours) = (manner_of(&inner.term), manner_of(&window));
    (theirs != ours).then(|| format!("the cursor, the pen and the modes of the pane are {theirs} and the window's {ours}"))
}

/// What the program prints, as the server's thread that reads it does: the pane's terminal takes it and every window that looks is queued it.
fn print_in(pane: &Arc<Pane>, bytes: &[u8]) {
    let mut guard = lock(&pane.inner);
    let inner = &mut *guard;
    inner.parse_output(bytes);
    inner.printed = Instant::now();
    if !inner.subscribers.is_empty() {
        pane.broadcast_output(inner, bytes);
    }
}

#[derive(Clone, Copy, Debug)]
enum How {
    /// The window asks for the pane (`Server::attach`).
    Attach,
    /// The window looked at the pane, fell behind it and is paid the pane as it is (`Server::pay_owed`).
    Owed,
}

/// One pane and one window: the program printed the stream as far as `cut`, the window is shown the pane the way `how` says, and the program prints the rest. What differs between the pane and the window right after
/// the picture and after the rest, or nothing.
fn played(server: &Arc<Server>, number: u32, cut: usize, how: How) -> Vec<String> {
    let stream = stream();
    let (pane, _inputs) = pane_of(server, number, HISTORY, COLS as u16, ROWS as u16);
    let (client, queue) = window(u64::from(number));
    let far = Far::new();
    let attach = Request::Attach { pane: number, cols: 0, rows: 0, cell_w: 8, cell_h: 16 };
    match how {
        How::Attach => {
            feed(&pane, &stream[..cut]);
            assert!(server.handle(&client, attach), "the connection goes on");
        }
        How::Owed => {
            assert!(server.handle(&client, attach), "the connection goes on");
            far.take(&queue);
            print_in(&pane, &stream[..cut]);
            // What the window was queued of that is let go of by its writer thread, as it is for a window that is owed: it is paid a picture of the pane as it is.
            queue.try_iter().for_each(drop);
            client.lag.owe(number);
            assert!(server.pay_owed(&client), "the window was paid the pane");
        }
    }
    far.take(&queue);
    let mut found = Vec::new();
    found.extend(difference(&pane, &far).map(|what| format!("right after the picture: {what}")));
    print_in(&pane, &stream[cut..]);
    far.take(&queue);
    found.extend(difference(&pane, &far).map(|what| format!("after the rest of the stream: {what}")));
    found
}

#[test]
fn a_window_that_is_shown_a_pane_inside_a_synchronized_update_shows_what_the_pane_shows_and_draws_the_update_when_it_ends_with_the_cut_at_any_byte() {
    let server = Server::new_test_server();
    let len = stream().len();
    let mut failures = Vec::new();
    let mut runs = 0;
    for (how, base) in [(How::Attach, 0), (How::Owed, 1_000)] {
        for cut in 0..=len {
            runs += 1;
            for found in played(&server, PANES + base + cut as u32, cut, how) {
                failures.push(format!("{how:?}, the program was cut at byte {cut} of {len}: {found}"));
            }
        }
    }
    assert_eq!(runs, 2 * (len + 1));
    assert!(failures.is_empty(), "{} of {runs} runs ended with a window that shows something else than the pane; the first: {:#?}", failures.len(), failures.iter().take(4).collect::<Vec<_>>());
}

#[test]
fn what_a_window_is_sent_after_the_picture_is_what_it_always_was_outside_an_update_and_inside_one_it_is_the_update_so_far() {
    let server = Server::new_test_server();
    let stream = stream();
    let (begins, ends) = update_of(&stream);
    let mut inside_runs = 0;
    for cut in 0..=stream.len() {
        let (pane, _inputs) = pane_of(&server, PANES + 2_000 + cut as u32, HISTORY, COLS as u16, ROWS as u16);
        feed(&pane, &stream[..cut]);
        let inner = lock(&pane.inner);
        let inside = cut >= begins && cut < ends;
        assert_eq!(inner.parser.sync_timeout().sync_timeout().is_some(), inside, "cut at {cut}: the terminal is in an update exactly between its two sequences");
        let (plain, whole) = (inner.taps.pending(), inner.taps.pending_for(&inner.parser));
        if inside {
            inside_runs += 1;
            let held = inner.parser.sync_bytes_count();
            assert!(whole.starts_with(BEGINS.as_bytes()), "cut at {cut}: the update begins again in the window");
            assert!(whole.len() >= BEGINS.len() + held, "cut at {cut}: all of the {held} bytes that the terminal holds are sent");
            assert!(whole.len() >= plain.len() + BEGINS.len(), "cut at {cut}: more than the old way, which is the control of this test");
        } else {
            assert_eq!(whole, plain, "cut at {cut}: outside an update nothing is different from what it was");
        }
    }
    assert_eq!(inside_runs, ends - begins, "every cut inside the update was met");
}

#[test]
fn an_update_that_never_ends_is_not_drawn_early_by_a_window_that_is_shown_the_pane_and_is_drawn_by_it_when_its_time_is_over() {
    let server = Server::new_test_server();
    let stream = stream();
    let (begins, _) = update_of(&stream);
    let number = PANES + 3_000;
    let (pane, _inputs) = pane_of(&server, number, HISTORY, COLS as u16, ROWS as u16);
    let (client, queue) = window(1);
    let far = Far::new();
    // The program is in the middle of the update and does not end it: the window is shown the pane, and neither draws the lines.
    feed(&pane, &stream[..begins + 20]);
    assert!(server.handle(&client, Request::Attach { pane: number, cols: 0, rows: 0, cell_w: 8, cell_h: 16 }), "the connection goes on");
    far.take(&queue);
    assert_eq!(difference(&pane, &far), None, "the window shows what the pane shows");
    let shown = text_of(&far.term.lock());
    assert!(!shown.iter().any(|row| row.contains("held")), "the lines of an update that is not over are not drawn by the window: {shown:?}");
    // Its time is over: the pane draws what it holds (`end_sync_if_due`), and the window, which holds the same, draws it when its own time is over and not before.
    {
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        inner.parser.stop_sync(&mut inner.term);
    }
    assert!(text_of(&lock(&pane.inner).term).iter().any(|row| row.contains("held")), "the pane drew the update that was due");
    std::thread::sleep(Duration::from_millis(200));
    far.sink.expire_sync();
    assert_eq!(difference(&pane, &far), None, "the window drew the update when its time was over, as the pane did");
}
