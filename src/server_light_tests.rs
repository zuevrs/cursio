//! The lightening of a pane that nobody has asked anything of for a while (`server_light.rs`). The rule these pin: a window that attaches
//! is given the SAME history it would have had without the lightening, every row in order with its attributes, and the screen as it is;
//! a pane that a window attached to, left or resized less than the grace ago is not lightened (a window that has stayed attached since
//! is not asked about: `server_light_attached_tests.rs` pins what the lightening of such a pane is, and every way in to its rows); a pane
//! that is written to while it is lightened keeps every line that scrolls out.
//! The panes are the server's test panes (no program, no terminal), given a terminal of the size and history a test wants.

use super::light::Cold;
use super::*;
use alacritty_terminal::grid::Grid;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

/// The grace period of these tests. Nothing waits for it: the tests say what time it is.
pub(super) const AFTER: Duration = Duration::from_secs(600);

/// A time at which a pane that was made now has been left alone for the whole grace, and a little more.
pub(super) fn later() -> Instant {
    Instant::now() + AFTER + Duration::from_secs(5)
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }
}

pub(super) fn say(out: &mut Vec<u8>, text: impl AsRef<str>) {
    out.extend_from_slice(text.as_ref().as_bytes());
}

/// `lines` lines of output as a busy terminal has them: plain text, colours of every kind, styles, wide and combining characters, links,
/// lines that wrap, tabs, a background cleared to the end of the line, the line-drawing set, and now and then a scroll region that is set
/// and reset. Prompt marks are left out on purpose: an id of one carries the time it was made at, so two panes fed the same bytes would
/// not hold equal cells (the test of marks compares a pane with itself).
pub(super) fn varied(lines: usize, seed: u64) -> Vec<u8> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = Vec::new();
    for n in 0..lines {
        match rng.below(15) {
            0 => {}
            1 => say(&mut out, format!("\x1b[3{}mcolour {n}\x1b[0m plain tail", rng.below(8))),
            2 => say(&mut out, format!("\x1b[38;5;{}m\x1b[48;5;{}m indexed {n} \x1b[0m", rng.below(256), rng.below(256))),
            3 => say(
                &mut out,
                format!("\x1b[38;2;{};{};{}mtrue \x1b[48;2;{};{};{}mcolour {n}\x1b[0m", rng.below(256), rng.below(256), rng.below(256), rng.below(256), rng.below(256), rng.below(256)),
            ),
            4 => say(&mut out, format!("\x1b[1mbold \x1b[3mitalic \x1b[4munder \x1b[7minverse \x1b[9mstrike \x1b[2mdim \x1b[8mhidden\x1b[0m {n}")),
            5 => say(&mut out, format!("\x1b[4:3m\x1b[58;2;255;0;{}mcurly\x1b[0m \x1b[21mdouble\x1b[0m \x1b[4:4mdotted\x1b[0m {n}", rng.below(256))),
            6 => say(&mut out, format!("\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8} {n} \u{d55c}\u{ad6d}\u{c5b4} \u{1f600}\u{1f680}")),
            7 => say(&mut out, format!("e\u{301} a\u{308}\u{323} {n} o\u{302}")),
            8 => say(&mut out, format!("see \x1b]8;id=l{n};https://example.com/{n}\x1b\\the page\x1b]8;;\x1b\\ now")),
            9 => say(&mut out, format!("{n} {}", "w".repeat(120 + rng.below(250)))),
            10 => say(&mut out, "a\tb\tc\x08\x08x\ty"),
            11 => say(&mut out, format!("text {n}\x1b[4{}m\x1b[K\x1b[0m", rng.below(8))),
            12 => say(&mut out, "\x1b(0lqqqqqqqqk\x1b(B box"),
            13 => say(&mut out, format!("line {n} of the plain kind, with nothing to say about itself but how long it is")),
            _ => say(&mut out, format!("{n}")),
        }
        // A scroll region that starts below the top row keeps what scrolls in it out of the history; one from the top row does not.
        if rng.below(400) == 0 {
            say(&mut out, if rng.below(2) == 0 { "\x1b[4;20r\r\none\r\ntwo\r\nthree\x1b[r" } else { "\x1b[1;22r\r\nfour\r\nfive\x1b[r" });
        }
        say(&mut out, "\r\n");
    }
    out
}

/// What `seq` prints: a number on each of `lines` lines.
pub(super) fn numbers(lines: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for n in 0..lines {
        say(&mut out, format!("{}\r\n", 10_000_000_000_u64 + n as u64));
    }
    out
}

/// A pane of `server` whose terminal has `cols` by `rows` and keeps `scrollback` rows of history. The pane's inputs are kept alive.
pub(super) fn pane_of(server: &Server, id: u32, scrollback: usize, cols: u16, rows: u16) -> (Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let inputs = server.add_test_pane(id, None, "zsh", None);
    let pane = server.pane(id).expect("the pane was added");
    {
        let mut inner = lock(&pane.inner);
        let events = inner.events.clone();
        inner.term = Term::new(osc::emulator(scrollback, Osc52::CopyPaste), &GridSize(cols as usize, rows as usize), events);
        inner.scrollback = scrollback;
        inner.size = Size { cols, rows, cell_w: 8, cell_h: 17 };
    }
    (pane, inputs)
}

/// Gives the pane what its program prints, the way the server does.
pub(super) fn feed(pane: &Pane, bytes: &[u8]) {
    lock(&pane.inner).parse_output(bytes);
}

/// Lightens the pane as the server does when the grace has passed, and says how many rows it let go of.
pub(super) fn lighten(pane: &Pane) -> usize {
    lock(&pane.inner).lighten_if_due(later(), AFTER)
}

/// A window of the test server: what it is sent can be read from the queue.
pub(super) fn window(id: u64) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: false, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) };
    (Arc::new(client), queue)
}

/// What a window was told since it was last asked.
pub(super) fn heard(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    queue
        .try_iter()
        .filter_map(|frame| {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

/// Every cell of the history and the screen of a pane, and where its cursor and its modes are: what a pane is, copied out of it.
pub(super) struct Image {
    columns: usize,
    history: usize,
    rows: Vec<Vec<Cell>>,
    cursor: String,
    saved_cursor: String,
    mode: TermMode,
}

pub(super) fn image_of(term: &Term<Events>) -> Image {
    let grid = term.grid();
    let rows = (-(grid.history_size() as i32)..grid.screen_lines() as i32)
        .map(|line| (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].clone()).collect())
        .collect();
    Image {
        columns: grid.columns(),
        history: grid.history_size(),
        rows,
        cursor: format!("{:?}", grid.cursor),
        saved_cursor: format!("{:?}", grid.saved_cursor),
        mode: *term.mode(),
    }
}

/// What differs between two copies, first of all, or nothing.
pub(super) fn difference(a: &Image, b: &Image) -> Option<String> {
    if (a.columns, a.history) != (b.columns, b.history) {
        return Some(format!("size: {} columns and {} history rows against {} and {}", a.columns, a.history, b.columns, b.history));
    }
    for (at, (x, y)) in a.rows.iter().zip(&b.rows).enumerate() {
        for column in 0..a.columns {
            if x[column] != y[column] {
                let line = at as i64 - a.history as i64;
                return Some(format!("cell at line {line}, column {column}: {:?} against {:?}", x[column], y[column]));
            }
        }
    }
    if a.cursor != b.cursor {
        return Some(format!("cursor: {} against {}", a.cursor, b.cursor));
    }
    if a.saved_cursor != b.saved_cursor {
        return Some("the saved cursor".into());
    }
    (a.mode != b.mode).then(|| format!("modes: {:?} against {:?}", a.mode, b.mode))
}

pub(super) fn same(a: &Pane, b: &Pane, what: &str) {
    let (x, y) = (image_of(&lock(&a.inner).term), image_of(&lock(&b.inner).term));
    if let Some(found) = difference(&x, &y) {
        panic!("{what}: {found}");
    }
}

/// What a window would be sent for the pane: the bytes of the whole screen and history, and the modes.
pub(super) fn snapshot_of(pane: &Pane) -> Vec<u8> {
    let mut inner = lock(&pane.inner);
    let title = inner.title.clone();
    snapshot::snapshot(&mut inner.term, title.as_deref())
}

pub(super) fn cell_bytes(rows: usize, columns: usize) -> usize {
    rows * columns * size_of::<Cell>()
}

#[test]
fn ten_thousand_varied_lines_come_back_cell_for_cell_and_in_a_small_part_of_the_memory() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 20_000, 110, 32);
    feed(&pane, &varied(10_100, 1));
    let before = image_of(&lock(&pane.inner).term);
    let snapshot_before = snapshot_of(&pane);
    assert!(before.history > 10_000, "the history is that of a pane of ten thousand lines ({} rows)", before.history);

    let let_go = lighten(&pane);
    assert_eq!(let_go, before.history - light::KEEP, "all but the newest rows are let go of");
    let (held, packed) = {
        let inner = lock(&pane.inner);
        assert!(inner.is_light());
        (inner.term.history_size(), inner.light.cold.as_ref().map(Cold::bytes).expect("a pack"))
    };
    assert_eq!(held, light::KEEP);
    assert!(packed * 8 < cell_bytes(let_go, 110), "the pack takes {packed} bytes of the {} the rows took", cell_bytes(let_go, 110));

    lock(&pane.inner).wake();
    let after = image_of(&lock(&pane.inner).term);
    if let Some(found) = difference(&before, &after) {
        panic!("what came back is not what went: {found}");
    }
    assert!(snapshot_of(&pane) == snapshot_before, "a window is sent the same bytes");
    assert!(!lock(&pane.inner).is_light());
}

#[test]
fn ten_thousand_and_one_numbered_lines_pack_to_almost_nothing_and_come_back() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(10_001));
    let before = image_of(&lock(&pane.inner).term);
    assert!(before.history > 9_900, "the history is that of the ten thousand lines ({} rows)", before.history);

    let let_go = lighten(&pane);
    assert_eq!(let_go, before.history - light::KEEP);
    let packed = lock(&pane.inner).light.cold.as_ref().map(Cold::bytes).expect("a pack");
    assert!(packed * 50 < cell_bytes(let_go, 110), "the pack takes {packed} bytes of the {} the rows took", cell_bytes(let_go, 110));
    assert_eq!(lock(&pane.inner).light.cold.as_ref().map(Cold::rows), Some(let_go));

    lock(&pane.inner).wake();
    let after = image_of(&lock(&pane.inner).term);
    if let Some(found) = difference(&before, &after) {
        panic!("what came back is not what went: {found}");
    }
}

#[test]
fn rows_of_random_cells_come_back_equal_from_the_pack() {
    let pool = ['a', 'Z', ' ', '~', '\0', '\u{65e5}', '\u{1f600}', '\u{2500}', '\u{e9}', '\t'];
    let colour = |rng: &mut Rng| match rng.below(3) {
        0 => Color::Named([NamedColor::Red, NamedColor::Foreground, NamedColor::Background, NamedColor::BrightBlue, NamedColor::Cursor][rng.below(5)]),
        1 => Color::Spec(Rgb { r: rng.below(256) as u8, g: rng.below(256) as u8, b: rng.below(256) as u8 }),
        _ => Color::Indexed(rng.below(256) as u8),
    };
    for (round, columns) in [2_usize, 3, 17, 80, 110, 211].into_iter().enumerate() {
        let mut rng = Rng(0x1234_5678 + round as u64);
        let (screen, history, taken) = (5, 300, 250);
        let mut grid: Grid<Cell> = Grid::new(screen, columns, history);
        grid.initialize_all();
        for line in -(history as i32)..screen as i32 {
            let used = match rng.below(6) {
                0 => 0,
                1 => columns,
                _ => rng.below(columns + 1),
            };
            for column in 0..used {
                let mut cell = Cell::default();
                if rng.below(5) != 0 {
                    cell.c = pool[rng.below(pool.len())];
                    cell.fg = colour(&mut rng);
                    cell.bg = colour(&mut rng);
                    cell.flags = Flags::from_bits_truncate(rng.next() as u16);
                    match rng.below(12) {
                        0 => cell.push_zerowidth('\u{301}'),
                        1 => cell.set_hyperlink(Some(Hyperlink::new(Some(format!("id{}", rng.below(5))), format!("https://example.com/{}", rng.below(9))))),
                        2 => cell.set_underline_color(Some(colour(&mut rng))),
                        3 => {
                            cell.push_zerowidth('\u{308}');
                            cell.set_hyperlink(Some(Hyperlink::new(Some("both"), "https://example.com/both".to_string())));
                            cell.set_underline_color(Some(colour(&mut rng)));
                        }
                        _ => {}
                    }
                }
                grid[Line(line)][Column(column)] = cell;
            }
        }
        let cold = Cold::pack(&grid, taken);
        assert_eq!(cold.rows(), taken);
        let mut back: Grid<Cell> = Grid::new(screen, columns, taken);
        back.initialize_all();
        cold.unpack(&mut back);
        for at in 0..taken {
            for column in 0..columns {
                let (x, y) = (&grid[Line(at as i32 - history as i32)][Column(column)], &back[Line(at as i32 - taken as i32)][Column(column)]);
                assert_eq!(x, y, "row {at}, column {column} of {columns}");
            }
        }
    }
}

#[test]
fn a_blank_that_is_not_the_default_blank_is_kept_at_the_end_of_a_row() {
    // A row that ends in a background colour (a line cleared with one set) is not the same as a row that ends in nothing.
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 5_000, 40, 10);
    let mut bytes = Vec::new();
    for n in 0..1_500 {
        say(&mut bytes, format!("row {n}\x1b[4{}m\x1b[K\x1b[0m\r\nplain {n}\r\n", n % 8));
    }
    feed(&pane, &bytes);
    let before = image_of(&lock(&pane.inner).term);
    assert!(lighten(&pane) > 1_000);
    lock(&pane.inner).wake();
    let after = image_of(&lock(&pane.inner).term);
    if let Some(found) = difference(&before, &after) {
        panic!("{found}");
    }
}

#[test]
fn prompt_marks_and_links_come_back_on_the_rows_they_were_on() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 8_000, 100, 30);
    let mut bytes = Vec::new();
    for n in 0..1_800 {
        say(&mut bytes, format!("\x1b]133;A\x1b\\me@host % \x1b]133;B\x1b\\ls {n}\r\n\x1b]133;C\x1b\\out \x1b]8;id=k{n};https://example.com/{n}\x1b\\{n}\x1b]8;;\x1b\\\r\n\x1b]133;D;0\x1b\\"));
    }
    feed(&pane, &bytes);
    let before = image_of(&lock(&pane.inner).term);
    let linked = before.rows.iter().flatten().filter(|cell| cell.hyperlink().is_some()).count();
    assert!(linked > 3_000, "the rows carry links and marks ({linked} cells)");
    let snapshot_before = snapshot_of(&pane);
    assert!(lighten(&pane) > 3_000);
    lock(&pane.inner).wake();
    let after = image_of(&lock(&pane.inner).term);
    if let Some(found) = difference(&before, &after) {
        panic!("{found}");
    }
    assert!(snapshot_of(&pane) == snapshot_before);
}

#[test]
fn an_attach_to_a_lightened_pane_is_sent_what_a_pane_that_was_never_lightened_would_send() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(10_100, 2);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 9_000);

    let (client, frames) = window(5);
    server.attach(&client, 2, None);
    let sent = frames.try_recv().expect("the snapshot is the first thing the window is sent");
    let expected = {
        let mut inner = lock(&whole.inner);
        let title = inner.title.clone();
        let bytes = snapshot::snapshot(&mut inner.term, title.as_deref());
        wire::snapshot(2, inner.size.cols, inner.size.rows, &bytes)
    };
    assert!(*sent == expected, "the snapshot of the pane that was lightened is the same bytes ({} against {})", sent.len(), expected.len());
    assert!(!lock(&light.inner).is_light(), "the pane is whole while a window has it");
    same(&whole, &light, "after the attach");
}

#[test]
fn an_attach_that_gives_a_size_brings_the_pane_back_before_the_pane_is_reshaped() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(9_000, 3);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 8_000);

    let (client, frames) = window(5);
    let size = Size { cols: 87, rows: 25, cell_w: 8, cell_h: 17 };
    {
        let mut inner = lock(&whole.inner);
        resize(&whole, &mut inner, size);
    }
    server.attach(&client, 2, Some(size));
    let sent = frames.try_recv().expect("the snapshot");
    let expected = {
        let mut inner = lock(&whole.inner);
        let title = inner.title.clone();
        let bytes = snapshot::snapshot(&mut inner.term, title.as_deref());
        wire::snapshot(2, inner.size.cols, inner.size.rows, &bytes)
    };
    assert!(*sent == expected, "a window that asks for its size is sent the history wrapped at it, all of it");
    same(&whole, &light, "after the attach at another size");
}

#[test]
fn a_pane_that_is_written_to_while_lightened_keeps_every_line_that_scrolls_out() {
    let server = Server::new_test_server();
    // The history is full after the first lines, so the lines that scroll out meanwhile push the oldest ones out as they do today.
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let first = varied(9_000, 4);
    feed(&whole, &first);
    feed(&light, &first);
    assert!(lighten(&light) > 8_000);

    // The first bytes bring the pane back, before they are parsed.
    let more = varied(14_000, 5);
    let (head, tail) = more.split_at(25);
    feed(&whole, head);
    feed(&light, head);
    assert!(!lock(&light.inner).is_light(), "the program printed: the pane is whole again before the bytes are parsed");
    feed(&whole, tail);
    feed(&light, tail);
    same(&whole, &light, "after 14,000 lines written to a pane that was lightened");
    assert_eq!(lock(&light.inner).term.history_size(), 12_000, "the history is full, as it is for a pane that was never lightened");
    assert!(snapshot_of(&whole) == snapshot_of(&light));
}

#[test]
fn a_pane_that_is_written_to_a_line_at_a_time_while_lightened_keeps_every_line() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 3_000, 80, 24);
    let (light, _b) = pane_of(&server, 2, 3_000, 80, 24);
    let first = varied(2_500, 6);
    feed(&whole, &first);
    feed(&light, &first);
    assert!(lighten(&light) > 1_800);
    for n in 0..4_000 {
        let line = format!("later line {n}\r\n");
        feed(&whole, line.as_bytes());
        feed(&light, line.as_bytes());
        // It is lightened again between lines, when it is due: it comes back with the next one.
        if n % 500 == 499 {
            lock(&light.inner).lighten_if_due(later(), AFTER);
        }
    }
    // It may be lightened again by now; whoever looks at it next brings it back.
    lock(&light.inner).wake();
    same(&whole, &light, "after lines written one at a time to a pane that was lightened and lightened again");
}

#[test]
fn a_scroll_region_and_the_screen_are_the_same_after_the_pane_was_lightened() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 9_000, 100, 30);
    let (light, _b) = pane_of(&server, 2, 9_000, 100, 30);
    let mut bytes = varied(5_000, 7);
    // A region of rows 5 to 20 that is left set, with text in it.
    say(&mut bytes, "\x1b[5;20r\x1b[5;1H");
    for n in 0..40 {
        say(&mut bytes, format!("in the region {n}\r\n"));
    }
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 4_000);

    // More lines at the bottom of the region scroll the region and not the history; the region that was set is still there.
    let mut more = Vec::new();
    for n in 0..60 {
        say(&mut more, format!("still in the region {n}\r\n"));
    }
    say(&mut more, "\x1b[r\x1b[30;1H");
    for n in 0..60 {
        say(&mut more, format!("and out of it {n}\r\n"));
    }
    feed(&whole, &more);
    feed(&light, &more);
    same(&whole, &light, "after lines written into the region and out of it");
    assert!(snapshot_of(&whole) == snapshot_of(&light));
}

#[test]
fn a_pane_on_the_alternate_screen_is_not_lightened() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &varied(3_000, 8));
    assert!(lock(&pane.inner).lightable(), "a pane of three thousand lines is worth it");
    feed(&pane, b"\x1b[?1049h\x1b[2J\x1b[1;1Hfull screen program");
    {
        let inner = lock(&pane.inner);
        assert!(inner.term.mode().contains(TermMode::ALT_SCREEN));
        assert!(!inner.lightable(), "the history is on the screen that is switched out, and it is not touched");
    }
    let held = lock(&pane.inner).term.history_size();
    assert_eq!(lighten(&pane), 0);
    assert_eq!(lock(&pane.inner).term.history_size(), held);
}

#[test]
fn a_lightened_pane_that_goes_to_the_alternate_screen_is_whole_before_it_does() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 9_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 9_000, 110, 32);
    let first = varied(4_000, 9);
    feed(&whole, &first);
    feed(&light, &first);
    assert!(lighten(&light) > 3_000);

    let mut screen = Vec::new();
    say(&mut screen, "\x1b[?1049h\x1b[2J\x1b[1;1H\x1b[7m full screen \x1b[0m\r\n");
    for n in 0..30 {
        say(&mut screen, format!("\x1b[{};1H\x1b[3{}m row {n} of the screen of a program \u{65e5}\u{672c}\x1b[0m", 2 + n % 28, n % 8));
    }
    say(&mut screen, "\x1b[5;20r\x1b[20;1H\r\n\r\n\r\nscrolled in its region");
    feed(&whole, &screen);
    feed(&light, &screen);
    same(&whole, &light, "the screen of the program");
    assert!(snapshot_of(&whole) == snapshot_of(&light), "the snapshot has the screen of the program and the history behind it");

    // And back to the screen with the history: all of it is there.
    feed(&whole, b"\x1b[?1049l");
    feed(&light, b"\x1b[?1049l");
    same(&whole, &light, "back on the main screen");
}

#[test]
fn a_resize_brings_the_pane_back_and_wraps_the_whole_history() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(8_000, 10);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 7_000);

    let narrower = Size { cols: 70, rows: 40, cell_w: 8, cell_h: 17 };
    for pane in [&whole, &light] {
        let mut inner = lock(&pane.inner);
        resize(pane, &mut inner, narrower);
    }
    assert!(!lock(&light.inner).is_light());
    same(&whole, &light, "after the resize");

    // A change of the size of a cell is not a change of the grid: the pane stays lightened.
    assert!(lighten(&light) > 5_000);
    {
        let mut inner = lock(&light.inner);
        resize(&light, &mut inner, Size { cell_w: 9, ..narrower });
        assert!(inner.is_light(), "the same grid asks for nothing");
    }
}

#[test]
fn a_read_of_a_few_lines_does_not_bring_the_pane_back_and_a_read_of_more_than_is_held_does() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(8_000, 11);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 7_000);

    for lines in [0, 1, 20, 100, 400] {
        for marked in [false, true] {
            assert_eq!(server.read(2, lines, marked), server.read(1, lines, marked), "a read of {lines} lines (marked: {marked})");
        }
    }
    assert!(lock(&light.inner).is_light(), "what is held answers a read of up to 400 rows");

    for lines in [401, 3_000, 100_000] {
        assert_eq!(server.read(2, lines, false), server.read(1, lines, false), "a read of {lines} lines");
        assert!(!lock(&light.inner).is_light(), "a read of {lines} lines needs the rows that were let go of");
        lock(&light.inner).lighten_if_due(later(), AFTER);
        assert!(lock(&light.inner).is_light(), "it is lightened again for the next");
    }
}

#[test]
fn a_blank_screen_over_a_history_is_read_whole_after_the_pane_was_lightened() {
    // The rows under the last thing printed are not part of a read, so how many rows a read walks depends on the screen.
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 6_000, 90, 20);
    let (light, _b) = pane_of(&server, 2, 6_000, 90, 20);
    let mut bytes = numbers(4_000);
    say(&mut bytes, "\x1b[2J\x1b[H");
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 3_000);
    for lines in [1, 19, 20, 21, 399, 400, 401, 1_000] {
        assert_eq!(server.read(2, lines, false), server.read(1, lines, false), "a read of {lines} lines over a blank screen");
    }
}

#[test]
fn the_scrollback_that_is_kept_for_a_restart_is_made_from_the_whole_history() {
    let server = Server::new_test_server();
    let (whole, _a) = pane_of(&server, 1, 12_000, 110, 32);
    let (light, _b) = pane_of(&server, 2, 12_000, 110, 32);
    let bytes = varied(9_000, 12);
    feed(&whole, &bytes);
    feed(&light, &bytes);
    assert!(lighten(&light) > 8_000);

    let dir = std::env::temp_dir().join(format!("cursio-light-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder of the test's own");
    // As the server does when it ends: whatever the program is doing.
    save_pane_in(&dir, &whole, 8_000, None, true);
    save_pane_in(&dir, &light, 8_000, None, true);
    let (kept_whole, kept_light) = (scrollsave::read(&dir, 1).expect("a file for the whole pane"), scrollsave::read(&dir, 2).expect("a file for the pane"));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(kept_whole.lines, kept_light.lines);
    assert!(kept_whole.lines > 4_000, "the file has the lines of the history and not only the ones that were held ({})", kept_whole.lines);
    assert!(kept_whole.text == kept_light.text, "the same text");
    assert!(!lock(&light.inner).is_light());
}

#[test]
fn a_pane_is_due_only_when_nothing_has_asked_for_it_for_the_whole_grace() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let base = Instant::now();
    let mut inner = lock(&pane.inner);
    inner.light.used = base;
    inner.printed = base;
    assert!(!inner.left_alone(base + AFTER - Duration::from_millis(1), AFTER), "a moment short of the grace");
    assert!(inner.left_alone(base + AFTER, AFTER));
    // The program printed after the window left: the grace is counted from the print.
    inner.printed = base + Duration::from_secs(300);
    assert!(!inner.left_alone(base + AFTER, AFTER));
    assert!(inner.left_alone(base + Duration::from_secs(300) + AFTER, AFTER));
    // A window left after the program printed: counted from the leaving.
    inner.light.used = base + Duration::from_secs(450);
    assert!(!inner.left_alone(base + Duration::from_secs(300) + AFTER, AFTER));
    assert!(inner.left_alone(base + Duration::from_secs(450) + AFTER, AFTER));
}

// Mended by `fix37_server_light_attached`: in r69 this pinned "a pane with a window attached is never lightened" (the test of that name,
// which attached and looked three years on). A window that stays attached asks the server for nothing (it holds a copy of its own of the
// history it shows), so the pane is due like one with no window: when nothing has asked for it for the grace, counted from the window's
// own attach, and not before. The window is still attached afterwards.
#[test]
fn a_pane_with_a_window_attached_is_lightened_when_it_has_been_quiet_for_the_whole_grace_and_not_before() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let (client, _frames) = window(8);
    server.attach(&client, 1, None);
    let mut inner = lock(&pane.inner);
    let attached = inner.light.used;
    assert_eq!(inner.subscribers.len(), 1, "a window is attached");
    assert!(!inner.left_alone(attached + AFTER - Duration::from_millis(1), AFTER), "a moment short of the grace since its attach");
    assert_eq!(inner.lighten_if_due(attached + AFTER - Duration::from_millis(1), AFTER), 0);
    assert!(!inner.is_light());
    assert!(inner.left_alone(attached + AFTER, AFTER));
    assert!(inner.lighten_if_due(attached + AFTER, AFTER) > 2_000);
    assert!(inner.is_light());
    assert_eq!(inner.subscribers.len(), 1, "and the window is attached still");
}

#[test]
fn a_pane_that_a_window_left_less_than_the_grace_ago_is_not_lightened() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let (client, _frames) = window(8);
    // The pane has been left alone for years, and then a window attaches and leaves.
    {
        let mut inner = lock(&pane.inner);
        let long_ago = Instant::now();
        inner.light.used = long_ago;
        inner.printed = long_ago;
    }
    server.attach(&client, 1, None);
    let (left_after, left_before) = {
        let mut inner = lock(&pane.inner);
        let before = Instant::now();
        inner.unsubscribe(client.id);
        (Instant::now(), before)
    };
    let mut inner = lock(&pane.inner);
    assert!(inner.light.used >= left_before && inner.light.used <= left_after, "the leaving is noted");
    assert!(!inner.left_alone(left_before + AFTER - Duration::from_millis(1), AFTER));
    assert_eq!(inner.lighten_if_due(left_before + AFTER - Duration::from_millis(1), AFTER), 0);
    assert!(inner.left_alone(left_after + AFTER, AFTER));
    assert!(inner.lighten_if_due(left_after + AFTER, AFTER) > 2_000);
}

#[test]
fn a_window_that_leaves_by_hanging_up_counts_as_leaving() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let (client, _frames) = window(8);
    let (other, _other_frames) = window(9);
    server.attach(&client, 1, None);
    let earlier = Instant::now();
    lock(&pane.inner).light.used = earlier;
    // A window that never had the pane hangs up: the pane was not looked at, and the time is not moved.
    lock(&pane.inner).unsubscribe(other.id);
    assert_eq!(lock(&pane.inner).light.used, earlier);
    lock(&pane.inner).unsubscribe(client.id);
    assert!(lock(&pane.inner).light.used > earlier);
}

#[test]
fn a_pane_that_was_brought_back_is_left_alone_for_the_whole_grace_again() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    assert!(lighten(&pane) > 2_000);
    let (woken_after, woken_before) = {
        let mut inner = lock(&pane.inner);
        let before = Instant::now();
        inner.wake();
        (Instant::now(), before)
    };
    let inner = lock(&pane.inner);
    assert!(!inner.is_light());
    assert!(inner.light.used >= woken_before && inner.light.used <= woken_after);
    // It was read, say: it is not let go of again at the next look, which would be work for nothing.
    assert!(!inner.left_alone(woken_before + AFTER - Duration::from_millis(1), AFTER));
}

#[test]
fn a_pane_with_too_few_rows_is_not_worth_lightening_and_one_that_is_lightened_is_not_lightened_twice() {
    let server = Server::new_test_server();
    let (small, _a) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&small, &numbers(800));
    let held = lock(&small.inner).term.history_size();
    assert!(held > 700 && held < light::KEEP + light::WORTH, "a pane with {held} rows has less than it takes to be worth it");
    assert!(!lock(&small.inner).lightable());
    assert_eq!(lighten(&small), 0);
    assert_eq!(lock(&small.inner).term.history_size(), held);

    let (big, _b) = pane_of(&server, 2, 9_000, 110, 32);
    feed(&big, &numbers(2_000));
    assert!(lighten(&big) > 1_000);
    assert!(!lock(&big.inner).lightable(), "it is lightened");
    assert_eq!(lighten(&big), 0);
}

#[test]
fn a_pane_that_shows_a_surface_is_not_lightened() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 9_000, 110, 32);
    feed(&pane, &numbers(3_000));
    assert!(lock(&pane.inner).lightable());
    lock(&pane.inner).tsp = Some(Box::new(Tsp::new(Size { cols: 110, rows: 32, cell_w: 8, cell_h: 17 }, true)));
    assert!(!lock(&pane.inner).lightable());
    assert_eq!(lighten(&pane), 0);
}

// Mended by `fix37_server_light_attached`: pane 2 has a window attached and is quiet, and in r69 it was left whole ("1 and 5 are idle" and
// only those were lightened: `[1, 5]` of 2). It is due now, as an idle pane with no window is; pane 7, whose window attached a minute ago,
// is not.
#[test]
fn the_look_over_the_panes_lightens_only_the_ones_that_are_due() {
    let server = Server::new_test_server();
    let mut inputs = Vec::new();
    for id in 1..=7 {
        let (pane, kept) = pane_of(&server, id, 9_000, 110, 32);
        inputs.push(kept);
        feed(&pane, &numbers(if id == 6 { 300 } else { 3_000 }));
    }
    let (client, _frames) = window(3);
    server.attach(&client, 2, None);
    server.attach(&client, 7, None);
    let now = Instant::now() + AFTER + Duration::from_secs(5);
    // Pane 3 printed half a minute ago, pane 4 has a window that left a minute ago, pane 7 has one that attached a minute ago; pane 6 has
    // too few rows; 1 and 5 are idle, and so is 2, which has a window that attached long ago and has stayed.
    lock(&server.pane(3).expect("pane 3").inner).printed = now - Duration::from_secs(30);
    lock(&server.pane(4).expect("pane 4").inner).light.used = now - Duration::from_secs(60);
    lock(&server.pane(7).expect("pane 7").inner).light.used = now - Duration::from_secs(60);
    assert_eq!(server.lighten_idle_panes(now, AFTER), 3);
    let light: Vec<u32> = (1..=7).filter(|&id| lock(&server.pane(id).expect("a pane").inner).is_light()).collect();
    assert_eq!(light, vec![1, 2, 5]);
    // Another look finds nothing more to do.
    assert_eq!(server.lighten_idle_panes(now, AFTER), 0);
}

#[test]
fn thirty_panes_of_ten_thousand_lines_take_a_small_part_of_the_memory_when_lightened() {
    let server = Server::new_test_server();
    let mut keep = Vec::new();
    let mut whole = 0;
    for id in 1..=30 {
        let (pane, inputs) = pane_of(&server, id, 10_000, 110, 32);
        keep.push(inputs);
        feed(&pane, &numbers(10_001));
        whole += cell_bytes(lock(&pane.inner).term.history_size(), 110);
    }
    assert_eq!(server.lighten_idle_panes(later(), AFTER), 30);
    let mut kept = 0;
    for id in 1..=30 {
        let pane = server.pane(id).expect("a pane");
        let inner = lock(&pane.inner);
        kept += cell_bytes(inner.term.history_size(), 110) + inner.light.cold.as_ref().map_or(0, Cold::bytes);
    }
    assert!(kept * 15 < whole, "the history of thirty panes takes {} KB where it took {} KB", kept / 1024, whole / 1024);
}
