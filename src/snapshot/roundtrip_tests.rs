//! What a snapshot keeps of a terminal, tried by putting it into a fresh one: both are then given the same bytes, and they must come to the same screen.

use super::*;
use alacritty_terminal::term::Config;

struct Quiet;
impl EventListener for Quiet {}

struct Size(usize, usize);
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

fn terminal(columns: usize, rows: usize) -> Term<Quiet> {
    let config = Config { scrolling_history: 1000, kitty_keyboard: true, ..Config::default() };
    Term::new(config, &Size(columns, rows), Quiet)
}

fn feed(term: &mut Term<Quiet>, bytes: &[u8]) {
    Processor::<StdSyncHandler>::new().advance(term, bytes);
}

/// What differs between two terminals that are to be the same, or none.
fn differs(a: &Term<Quiet>, b: &Term<Quiet>) -> Option<String> {
    let (ga, gb) = (a.grid(), b.grid());
    if ga.history_size() != gb.history_size() || ga.screen_lines() != gb.screen_lines() || ga.columns() != gb.columns() {
        return Some(format!("size: history {} / {}", ga.history_size(), gb.history_size()));
    }
    for line in -(ga.history_size() as i32)..ga.screen_lines() as i32 {
        for column in 0..ga.columns() {
            let (x, y) = (&ga[Line(line)][Column(column)], &gb[Line(line)][Column(column)]);
            let blank = |cell: &Cell| cell.c == ' ' || cell.c == '\t';
            // That a row wrapped into a row with nothing in it is not drawn again (no cell of the row below says it): the line end that stands for it is the same to the eye.
            let nothing_below = |line: i32| {
                let below = &ga[Line(line + 1)];
                !below[Column(ga.columns() - 1)].flags.contains(Flags::WRAPLINE) && (0..ga.columns()).all(|at| matches!(below[Column(at)].c, ' ' | '\t') && below[Column(at)].bg == PLAIN_BG)
            };
            let mut flags = (x.flags, y.flags);
            if column + 1 == ga.columns() && line + 1 < ga.screen_lines() as i32 && nothing_below(line) {
                flags.0.remove(Flags::WRAPLINE);
                flags.1.remove(Flags::WRAPLINE);
            }
            if blank(x) && blank(y) && x.bg == y.bg && flags.0 == flags.1 {
                continue;
            }
            let at = format!("at {line},{column}");
            if x.c != y.c {
                return Some(format!("char {:?} / {:?} {at}", x.c, y.c));
            }
            if x.fg != y.fg || x.bg != y.bg {
                return Some(format!("colours {:?} {:?} / {:?} {:?} {at}", x.fg, x.bg, y.fg, y.bg));
            }
            if flags.0 != flags.1 {
                return Some(format!("flags {:?} / {:?} {at}", flags.0, flags.1));
            }
            if x.zerowidth().unwrap_or(&[]) != y.zerowidth().unwrap_or(&[]) {
                return Some(format!("marks {:?} / {:?} {at}", x.zerowidth(), y.zerowidth()));
            }
            if x.underline_color() != y.underline_color() {
                return Some(format!("underline colour {:?} / {:?} {at}", x.underline_color(), y.underline_color()));
            }
            if x.hyperlink() != y.hyperlink() {
                return Some(format!("link {at}"));
            }
        }
    }
    if ga.cursor.point != gb.cursor.point {
        return Some(format!("cursor {:?} / {:?}", ga.cursor.point, gb.cursor.point));
    }
    if ga.cursor.input_needs_wrap != gb.cursor.input_needs_wrap {
        return Some(format!("pending wrap {} / {}", ga.cursor.input_needs_wrap, gb.cursor.input_needs_wrap));
    }
    if ga.saved_cursor.point != gb.saved_cursor.point {
        return Some(format!("saved cursor {:?} / {:?}", ga.saved_cursor.point, gb.saved_cursor.point));
    }
    if a.mode() != b.mode() {
        return Some(format!("modes {:?} / {:?}", a.mode(), b.mode()));
    }
    let (ta, tb) = (&ga.cursor.template, &gb.cursor.template);
    if ta.fg != tb.fg || ta.bg != tb.bg || ta.flags != tb.flags || ta.underline_color() != tb.underline_color() {
        return Some(format!("pen {:?} {:?} {:?} / {:?} {:?} {:?}", ta.fg, ta.bg, ta.flags, tb.fg, tb.bg, tb.flags));
    }
    None
}

/// The terminal that `setup` makes and the fresh one that its snapshot makes, after both were given `probe`: what differs, or none.
fn after(columns: usize, rows: usize, setup: &[u8], probe: &[u8]) -> Option<String> {
    let mut a = terminal(columns, rows);
    feed(&mut a, setup);
    let bytes = snapshot(&mut a, None);
    let mut b = terminal(columns, rows);
    feed(&mut b, &bytes);
    if let Some(found) = differs(&a, &b) {
        return Some(format!("before the probe: {found}"));
    }
    feed(&mut a, probe);
    feed(&mut b, probe);
    differs(&a, &b).map(|found| format!("after the probe {probe:?}: {found}"))
}

/// Runs each case through `after` and names the ones that came out different, so that a failure says all of them at once.
fn lost(cases: &[(&str, usize, usize, &str, &str)]) -> Vec<String> {
    cases
        .iter()
        .filter_map(|(name, columns, rows, setup, probe)| after(*columns, *rows, setup.as_bytes(), probe.as_bytes()).map(|found| format!("{name}: {found}")))
        .collect()
}

#[test]
fn every_attribute_and_colour_kind_is_drawn_again_as_it_was() {
    let mut cases: Vec<(String, usize, usize, String, &str)> = Vec::new();
    for sgr in ["1", "2", "3", "4", "4:2", "4:3", "4:4", "4:5", "7", "8", "9", "1;3;4;9"] {
        cases.push((format!("attribute {sgr}"), 20, 4, format!("\x1b[{sgr}mXY\x1b[0m z\r\n\x1b[{sgr}mW"), "Q"));
    }
    for color in ["30", "37", "90", "97", "40", "47", "100", "107", "38;5;0", "38;5;8", "38;5;16", "38;5;231", "38;5;255", "48;5;200", "38;2;1;2;3", "48;2;250;251;252", "39", "49"] {
        cases.push((format!("colour {color}"), 20, 4, format!("\x1b[{color}mXY\x1b[0m z\r\n\x1b[{color}mW"), "Q"));
    }
    for under in ["58:5:1", "58:5:200", "58;5;9", "58:2::1:2:3", "58;2;4;5;6", "58:2:0:7:8:9"] {
        cases.push((format!("underline colour {under}"), 20, 4, format!("\x1b[4;{under}mXY\x1b[0m z"), "Q"));
    }
    cases.push(("every kind at once".to_string(), 20, 4, "\x1b[1;2;3;4:3;7;9;38;2;9;8;7;48;5;99;58:2::1:2:3mAB\x1b[0mC".to_string(), "D"));
    cases.push(("a link on two rows".to_string(), 10, 4, "\x1b]8;id=a;https://e.x\x1b\\one\r\ntwo\x1b]8;;\x1b\\ three".to_string(), "!"));
    cases.push(("a wide letter, an emoji and a family that wrap".to_string(), 10, 4, "abcdefghi\u{65e5}\u{1f642}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}x".to_string(), "Y"));
    cases.push(("blank cells with a background at the end of a row".to_string(), 12, 4, "ab\x1b[44m\x1b[K\x1b[0m\r\nc".to_string(), "!"));
    cases.push(("the alternate screen over a primary one".to_string(), 10, 4, "abc\r\nde\x1b[?1049h\x1b[2J\x1b[Hxyz\x1b[2;3Hq".to_string(), "!"));
    let borrowed: Vec<(&str, usize, usize, &str, &str)> = cases.iter().map(|(name, columns, rows, setup, probe)| (name.as_str(), *columns, *rows, setup.as_str(), *probe)).collect();
    let found = lost(&borrowed);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_cursor_that_waits_to_wrap_is_put_back_waiting() {
    // A row that a program filled to its last column leaves the cursor on that column, and the next letter goes on the next row: not over the last one.
    let found = lost(&[
        ("a full row", 10, 4, "abcdefghij", "X"),
        ("a full row at the bottom of the screen", 10, 4, "\r\n\r\n\r\nabcdefghij", "X"),
        ("a full row in a colour", 10, 4, "\x1b[31mabcdefghij", "X"),
        ("a wide letter that fills the row", 10, 4, "abcdefgh\u{65e5}", "Y"),
        ("a wide letter that fills the row, with a mark on it", 10, 4, "abcdefgh\u{65e5}\u{301}", "Y"),
        ("a combining mark on the last column", 10, 4, "abcdefghie\u{301}", "Z"),
        ("an emoji that fills the row", 10, 4, "abcdefgh\u{1f642}", "Z"),
        ("a full row where a program turned wrapping off", 10, 4, "\x1b[?7labcdefghijkl", "m"),
        ("a full row of hidden text", 10, 4, "\x1b[8msecret\x1b[0mseen", "!"),
        ("a full row of a screen that is 80 wide", 80, 4, &"w".repeat(80), "X"),
    ]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn taking_a_snapshot_leaves_the_wait_to_wrap_of_the_alternate_screen_as_it_was() {
    let mut term = terminal(10, 4);
    feed(&mut term, b"abc\r\n\x1b[?1049h\x1b[2J\x1b[Habcdefghij");
    assert!(term.grid().cursor.input_needs_wrap, "the alternate screen's row is full");
    let bytes = snapshot(&mut term, None);
    assert!(term.grid().cursor.input_needs_wrap, "the screen that a snapshot was taken of still waits to wrap");
    let mut fresh = terminal(10, 4);
    feed(&mut fresh, &bytes);
    assert_eq!(differs(&term, &fresh), None);
}

#[test]
fn a_saved_cursor_comes_back_where_it_was_and_as_it_was_drawn() {
    let found = lost(&[
        // Saved, and not moved since: the place is the cursor's own, and is not the corner.
        ("saved where the cursor is", 10, 4, "ab\x1b7", "X\x1b8Y"),
        ("saved where the cursor is, in a pen", 10, 4, "ab\x1b[1;31m\x1b7", "X\x1b8Y"),
        // Saved in a pen that was changed afterwards.
        ("saved in a pen", 10, 4, "ab\x1b[31m\x1b7\x1b[0mcd\x1b[2;3Hef", "\x1b8X"),
        ("saved in the corner", 10, 4, "\x1b7ab", "\x1b8X"),
    ]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_link_that_a_program_has_opened_and_not_closed_is_open_still() {
    // What a program prints next, until it says that the link is over, is the link: also what it prints after a window came back.
    let found = lost(&[
        ("a link opened on the screen", 20, 4, "\x1b]8;id=k;https://e.x\x1b\\one", "two"),
        ("a link opened where the row is full", 10, 4, "\x1b]8;id=k;https://e.x\x1b\\abcdefghij", "two"),
        ("a link opened after a link was closed", 20, 4, "\x1b]8;;https://a.x\x1b\\one\x1b]8;;\x1b\\ \x1b]8;id=k;https://e.x\x1b\\", "two"),
        // The alternate screen is entered with the pen of the primary one, link and all: what was drawn on it was drawn with a pen of its own.
        ("a link left open on the primary screen and closed on the alternate one", 20, 4, "\x1b]8;id=p;https://p.x\x1b\\one\x1b[?1049h\x1b[2J\x1b]8;;\x1b\\abc", "def"),
    ]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_row_that_wrapped_into_a_row_with_nothing_in_it_leaves_the_rows_under_it_where_they_were() {
    // A line as wide as the screen and a space after it: the space is on the row below, which has nothing in it to draw. The rows under that row stay under it, and the cursor is on the row it was on.
    let found = lost(&[
        ("a full row and a space, on a screen with room", 6, 5, "xxxxxx \r\nB\r\nC", "!"),
        ("the same, with the screen full", 6, 4, "xxxxxx \r\nB\r\nC\r\nD\r\nE", "!"),
        // Nothing is typed after this one: what a letter on the erased row would show is that the row above it is no longer said to go on there, which is nothing to the eye.
        ("the row under a wrapped one erased, at the bottom of a screen that is full", 6, 4, "xxxxxxxxxxxxxxxxxxxxxxxxx\x1b[2K", ""),
        ("two such rows one after the other", 6, 6, "xxxxxx \r\nyyyyyy \r\nB", "!"),
    ]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_row_that_wrapped_into_a_row_with_something_in_it_is_still_one_line_with_it() {
    // What stays as it was: no line end between the two rows of a line, so that what is drawn again wraps where it wrapped.
    let found = lost(&[
        ("a line of two rows", 6, 4, "abcdefgh\r\nB", "!"),
        ("a line that goes on in blanks with a colour", 6, 4, "abcdef\x1b[44m  \x1b[0m\r\nB", "!"),
        ("a line of three rows, the middle one all spaces", 6, 5, "abcdef      gh\r\nB", "!"),
    ]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn taking_a_snapshot_leaves_the_alternate_screen_as_it_was_where_a_program_turned_wrapping_off() {
    // The alternate screen is drawn again in the terminal that the snapshot is taken of, and a row that wrapped is drawn by letting it wrap.
    let mut term = terminal(10, 4);
    feed(&mut term, b"\x1b[?1049hxxxxxxxxxxxxxxxxxxxxxxxxx\r\nend\x1b[?7l");
    let rows = |term: &Term<Quiet>| (0..4).map(|line| row_text_of(term.grid(), line)).collect::<Vec<_>>();
    let before = rows(&term);
    assert_eq!(before, ["xxxxxxxxxx", "xxxxxxxxxx", "xxxxx", "end"]);
    let bytes = snapshot(&mut term, None);
    assert_eq!(rows(&term), before, "the screen that a snapshot was taken of is not what it was");
    assert!(!term.mode().contains(TermMode::LINE_WRAP), "wrapping is off again where the program turned it off");
    let mut fresh = terminal(10, 4);
    feed(&mut fresh, &bytes);
    assert_eq!(differs(&term, &fresh), None);
}

#[test]
fn what_is_kept_of_the_scrollback_has_the_row_with_nothing_in_it_that_a_wrapped_row_went_on_in() {
    let mut term = terminal(6, 5);
    feed(&mut term, b"xxxxxx \r\nB\r\nC");
    let (bytes, rows) = scrollback(&term, 100).unwrap();
    assert_eq!(String::from_utf8(bytes.clone()).unwrap(), "xxxxxx\r\n\r\nB\r\nC");
    assert_eq!(rows, 4);
    let mut fresh = terminal(6, 5);
    feed(&mut fresh, &bytes);
    let rows_of = |term: &Term<Quiet>| (0..5).map(|line| row_text_of(term.grid(), line)).collect::<Vec<_>>();
    assert_eq!(rows_of(&fresh), rows_of(&term));
}
