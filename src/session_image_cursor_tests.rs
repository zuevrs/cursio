//! Where the cursor is after a picture (b569): a terminal that shows pictures moves the cursor past one, down by the rows that it covers less one
//! and right by the columns, so that the newline and the prompt that follow are under the picture. Cursio kept the cursor where the picture began, and
//! what a program printed next, with the prompt, was behind the picture. The window says how big a cell is (`Sink::set_cell`); with no size
//! the cursor stays, as it did.

use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use futures::channel::mpsc::unbounded;

const CELL: (f32, f32) = (8.0, 16.0);

fn sink(cols: usize, rows: usize) -> Arc<Sink> {
    let (tx, _rx) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols, rows }, proxy.clone())));
    Sink::new(term, proxy)
}

/// A sink of a pane whose window has said the size of a cell.
fn pane(cols: usize, rows: usize) -> Arc<Sink> {
    let sink = sink(cols, rows);
    sink.set_cell(CELL.0, CELL.1);
    sink
}

/// A picture of `width` by `height` pixels, a PNG, as the text that a program puts in the sequence.
fn picture(width: u32, height: u32) -> String {
    let pixels = vec![200u8; (width * height * 4) as usize];
    crate::mcp::base64(&crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap())
}

/// The sequence of Kitty's protocol that transmits a picture and puts it where the cursor is, with the keys that `keys` adds.
fn kitty(keys: &str, width: u32, height: u32) -> Vec<u8> {
    format!("\x1b_Ga=T,f=100,t=d{keys};{}\x1b\\", picture(width, height)).into_bytes()
}

/// The sequence of iTerm2 that shows a picture where the cursor is.
fn iterm(keys: &str, width: u32, height: u32) -> Vec<u8> {
    format!("\x1b]1337;File=inline=1{keys}:{}\x07", picture(width, height)).into_bytes()
}

/// The line and the column of the cursor.
fn cursor(sink: &Sink) -> (i32, usize) {
    let point = sink.term.lock().grid().cursor.point;
    (point.line.0, point.column.0)
}

/// The letter in a cell of the screen.
fn letter(sink: &Sink, line: i32, column: usize) -> char {
    sink.term.lock().grid()[Line(line)][Column(column)].c
}

/// The column of the cursor after a picture that began in column 0 and covers `columns`: past them, except on Windows, where the console host in front of the program does not know them and the
/// cursor stays in the column where the picture began (`ApcParser::past_the_picture`, A875 item 4; `term_images_console_tests` holds it where it can be run without a window).
fn right(columns: usize) -> usize {
    if cfg!(windows) { 0 } else { columns }
}

#[test]
fn a_picture_of_kitty_moves_the_cursor_to_its_last_row_and_past_its_columns_and_the_line_after_it_is_under_it() {
    let sink = pane(40, 20);
    sink.feed(b"one\r\ntwo\r\n");
    assert_eq!(cursor(&sink), (2, 0));
    sink.feed(&kitty(",c=12,r=5", 80, 80));
    assert_eq!(cursor(&sink), (6, right(12)), "five rows from the third line end on the seventh, and the cursor is past the twelve columns");
    sink.feed(b"\r\nafter");
    assert_eq!((letter(&sink, 7, 0), letter(&sink, 7, 4)), ('a', 'r'), "what is printed next is under the picture");
    let images = lock(&sink.images);
    assert_eq!((images.placements()[0].line, images.placements()[0].col), (2, 0), "the picture itself stays where it began");
}

#[test]
fn a_picture_of_kitty_that_asks_the_cursor_to_stay_leaves_it() {
    let sink = pane(40, 20);
    sink.feed(b"one\r\ntwo\r\n");
    sink.feed(&kitty(",c=12,r=5,C=1", 80, 80));
    assert_eq!(cursor(&sink), (2, 0), "a program that puts its pictures by absolute positions says C=1");
}

#[test]
fn a_picture_of_iterm2_moves_the_cursor_as_one_of_kitty_does() {
    let sink = pane(40, 20);
    sink.feed(b"one\r\ntwo\r\n");
    sink.feed(&iterm(";width=12;height=5", 80, 80));
    assert_eq!(cursor(&sink), (6, right(12)));
    sink.feed(b"\r\nafter");
    assert_eq!(letter(&sink, 7, 0), 'a');
}

#[test]
fn a_picture_with_no_size_covers_the_cells_that_the_window_draws_it_over() {
    let sink = pane(40, 20);
    // 80 by 80 points in cells of 8 by 16: ten columns and five rows, as `images_view` lays it out.
    sink.feed(&kitty("", 80, 80));
    assert_eq!(cursor(&sink), (4, right(10)));
    sink.feed(b"\r\n");
    // 100 by 20 points: thirteen columns and two rows.
    sink.feed(&iterm("", 100, 20));
    assert_eq!(cursor(&sink), (6, right(13)));
}

#[test]
fn a_pane_whose_window_has_not_said_the_size_of_a_cell_keeps_the_cursor_where_it_was() {
    let sink = sink(40, 20);
    sink.feed(&kitty("", 80, 80));
    sink.feed(&iterm(";width=12;height=5", 80, 80));
    assert_eq!(cursor(&sink), (0, 0), "with no size of a cell the rows are not known");
    assert_eq!(lock(&sink.images).placements().len(), 2, "and the pictures are put as they were");
}

#[test]
fn a_picture_at_the_foot_of_the_screen_scrolls_it_and_stays_over_the_rows_that_it_covers() {
    let sink = pane(40, 10);
    sink.feed(b"\r\n\r\n\r\n\r\n\r\n\r\n\r\n\r\n");
    assert_eq!(cursor(&sink), (8, 0));
    sink.feed(&kitty(",c=10,r=5", 80, 80));
    assert_eq!(cursor(&sink), (9, right(10)), "the cursor is on the last row of the screen, which has scrolled by three: one row of the four fitted");
    let history = sink.term.lock().grid().history_size();
    assert_eq!(history, 3);
    let images = lock(&sink.images);
    let placement = &images.placements()[0];
    assert_eq!(placement.current_line(history), 5, "the picture goes up with the rows that it covers: five rows to the foot of the screen");
}

#[test]
fn a_picture_that_is_taller_than_the_screen_moves_the_cursor_to_the_foot_and_no_further() {
    let sink = pane(40, 10);
    sink.feed(&kitty(",c=10,r=30", 80, 80));
    assert_eq!(cursor(&sink), (9, right(10)));
    assert_eq!(sink.term.lock().grid().history_size(), 0, "the screen is not scrolled for rows that it has not got");
}

#[test]
fn a_picture_as_wide_as_the_screen_leaves_the_cursor_on_its_last_column() {
    let sink = pane(40, 20);
    sink.feed(&kitty(",c=40,r=2", 80, 80));
    assert_eq!(cursor(&sink), (1, right(39)));
    sink.feed(b"\r\nnext");
    assert_eq!(letter(&sink, 2, 0), 'n');
}

#[test]
fn a_picture_that_comes_in_chunks_stays_where_it_began_when_the_first_chunk_says_c_1() {
    let sink = pane(40, 20);
    let text = picture(80, 80);
    let (first, second) = text.split_at(text.len() / 2);
    sink.feed(format!("\x1b_Ga=T,f=100,t=d,c=12,r=5,C=1,m=1;{first}\x1b\\").as_bytes());
    sink.feed(format!("\x1b_Gm=0;{second}\x1b\\").as_bytes());
    assert_eq!(lock(&sink.images).placements().len(), 1);
    assert_eq!(cursor(&sink), (0, 0), "C=1 of the first chunk is the picture's");
    sink.feed(format!("\x1b_Ga=T,f=100,t=d,c=12,r=5,m=1;{first}\x1b\\").as_bytes());
    sink.feed(format!("\x1b_Gm=0;{second}\x1b\\").as_bytes());
    assert_eq!(cursor(&sink), (4, right(12)), "and the next one, without it, moves the cursor");
}

#[test]
fn a_picture_that_is_only_sent_and_one_that_is_put_by_its_number_later_move_the_cursor_once() {
    let sink = pane(40, 20);
    sink.feed(format!("\x1b_Ga=t,f=100,t=d,i=7;{}\x1b\\", picture(80, 80)).as_bytes());
    assert_eq!(cursor(&sink), (0, 0), "a picture that is only transmitted is not on the screen");
    sink.feed(b"\x1b_Ga=p,i=7,c=12,r=5\x1b\\");
    assert_eq!(cursor(&sink), (4, right(12)));
}

#[test]
fn text_and_other_sequences_around_a_picture_are_not_moved() {
    let sink = pane(40, 20);
    sink.feed(b"\x1b[31mred\x1b[0m\r\n");
    sink.feed(&kitty(",c=4,r=1", 80, 80));
    sink.feed(b" x");
    assert_eq!(cursor(&sink), (1, right(4) + 2), "a picture of one row moves the cursor by its columns only");
    assert_eq!(letter(&sink, 1, right(4) + 1), 'x');
}
