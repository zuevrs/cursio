//! What a selection in a Terminal comes to as a quote (`capture_in`), and whether the lines are in the pane again (`standing_in`): lines that wrap, wide and coloured text, a command that
//! still prints, a pane that scrolled, a screen that was cleared, another run of the same command, a pane number that another pane has now, and a selection that is not one run's.
//! The screens are made by a shell that says where its commands are, as the real ones do; what the window does with the answers is `workspace::excerpt_window_tests`.

use super::*;
use crate::osc::{self, Taps};
use crate::testkit::term::Size;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A screen with a shell that says where its commands begin and end.
struct Shell {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    clock: u64,
    /// A prompt is drawn and waits for a command: the one that follows a command is not drawn twice.
    prompted: bool,
}

impl Shell {
    fn new(columns: usize, rows: usize, history: usize) -> Shell {
        Shell::at(columns, rows, history, 1_000)
    }

    /// A screen whose clock says `clock` when its first command begins: another terminal does not begin its commands at the same moments.
    fn at(columns: usize, rows: usize, history: usize, clock: u64) -> Shell {
        let term = Term::new(osc::emulator(history, Osc52::OnlyCopy), &Size(columns, rows), Quiet);
        Shell { term, parser: Processor::new(), taps: Taps::default(), clock, prompted: false }
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// A prompt of two rows, where none waits.
    fn prompt(&mut self) {
        if !self.prompted {
            self.feed("\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07");
            self.prompted = true;
        }
    }

    /// The command typed after the prompt, and the shell saying that its output begins: the moment it began, which is what the run is told apart by.
    fn begin(&mut self, command: &str) -> u64 {
        self.prompt();
        self.feed(&format!("{command}\r\n"));
        let started = self.clock;
        self.taps.now = Some(started);
        self.feed("\x1b]133;C\x07");
        self.prompted = false;
        started
    }

    fn print(&mut self, lines: &[&str]) {
        for line in lines {
            self.feed(&format!("{line}\r\n"));
        }
    }

    /// The command ends with `exit`, and the next prompt is drawn.
    fn finish(&mut self, exit: i32) {
        self.taps.now = Some(self.clock + 50);
        self.feed(&format!("\x1b]133;D;{exit}\x07"));
        self.clock += 100;
        self.prompt();
    }

    /// A whole run: the command, what it printed and its end. Where its output began.
    fn run(&mut self, command: &str, output: &[&str], exit: i32) -> u64 {
        let started = self.begin(command);
        self.print(output);
        self.finish(exit);
        started
    }

    fn blocks(&self) -> Blocks {
        Blocks::of(&self.term)
    }

    /// The first and the last row of what the run that began at `started` printed.
    fn output(&self, started: u64) -> (Line, Line) {
        self.blocks().started_at(started).and_then(|block| block.output_range).expect("the run printed something that the rows still hold")
    }

    /// Selects from a column of a row to a column of another, the way a drag does.
    fn select(&mut self, from: (Line, usize), to: (Line, usize)) {
        let mut selection = Selection::new(SelectionType::Simple, Point::new(from.0, Column(from.1)), Side::Left);
        selection.update(Point::new(to.0, Column(to.1)), Side::Right);
        self.term.selection = Some(selection);
    }

    /// Selects whole rows, the way three clicks do.
    fn select_rows(&mut self, first: Line, last: Line) {
        let columns = self.term.columns();
        let mut selection = Selection::new(SelectionType::Lines, Point::new(first, Column(0)), Side::Left);
        selection.update(Point::new(last, Column(columns - 1)), Side::Right);
        self.term.selection = Some(selection);
    }

    fn capture(&self) -> Result<Capture, Refusal> {
        capture_in(&self.term, &self.blocks(), 5, Some("/work/app".to_string()), 42)
    }

    fn standing(&self, capture: &Capture) -> Standing {
        standing_in(&self.term, &self.blocks(), &capture.record, &capture.text)
    }
}

fn run_of_capture(capture: &Capture) -> Run {
    capture.record.run.clone().expect("the selection lay inside one run")
}

#[test]
fn words_selected_inside_one_output_are_quoted_with_the_run_and_their_lines() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 5", &["1", "2", "3", "4", "5"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 2), 0));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "2\n3", "the words are the selection's and no others: not the command, not the prompt, not the lines around");
    let run = run_of_capture(&capture);
    assert_eq!((run.started, run.part, run.first, run.lines), (started, Part::Output, 2, 2));
    assert_eq!((run.command.as_deref(), run.exit), (Some("seq 1 5"), Some(0)));
    assert_eq!((capture.record.pane, capture.record.project.as_deref()), (5, Some("/work/app")));
    assert_eq!(shell.standing(&capture), Standing::Here { top: first.0 + 1, bottom: first.0 + 2 });
}

#[test]
fn the_command_line_is_quoted_by_itself_and_its_lines_are_those_of_the_command() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 5", &["1", "2"], 0);
    let block = shell.blocks().started_at(started).cloned().expect("the block");
    let column = usize::from(block.command_column);
    shell.select((block.command_line, column), (block.command_line, column + 6));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "seq 1 5");
    let run = run_of_capture(&capture);
    assert_eq!((run.part, run.first, run.lines), (Part::Command, 1, 1));
    assert_eq!(shell.standing(&capture), Standing::Here { top: block.command_line.0, bottom: block.command_line.0 });
}

#[test]
fn a_line_that_wraps_is_one_line_and_is_found_again_in_a_wider_pane() {
    let mut shell = Shell::new(10, 24, 100);
    let started = shell.run("echo", &["abcdefghijklmnopqrstuvwxyz", "short", "tail"], 0);
    let (first, _) = shell.output(started);
    // The 26 letters take three rows of ten, so `short` stands at the fourth row and is the second line.
    shell.select((Line(first.0 + 3), 0), (Line(first.0 + 3), 4));
    let short = shell.capture().expect("a quote");
    assert_eq!(short.text, "short");
    assert_eq!((run_of_capture(&short).first, run_of_capture(&short).lines), (2, 1));
    assert_eq!(shell.standing(&short), Standing::Here { top: first.0 + 3, bottom: first.0 + 3 });
    // The wrapped line itself, taken from the middle of its second row to the end of its third, is ONE line, joined as the terminal joins it for a copy.
    shell.select((Line(first.0 + 1), 3), (Line(first.0 + 2), 5));
    let wrapped = shell.capture().expect("a quote");
    assert_eq!(wrapped.text, "nopqrstuvwxyz");
    assert_eq!((run_of_capture(&wrapped).first, run_of_capture(&wrapped).lines), (1, 1));
    assert_eq!(shell.standing(&wrapped), Standing::Here { top: first.0, bottom: first.0 + 2 });
    // A wider pane holds the same lines on other rows: they are found by their count and not by their rows.
    shell.term.resize(Size(30, 24));
    assert!(matches!(shell.standing(&short), Standing::Here { .. }), "the second line is found after the lines were joined");
    match shell.standing(&wrapped) {
        Standing::Here { top, bottom } => assert_eq!(top, bottom, "the line is one row now"),
        other => panic!("the wrapped line is in a wider pane: {other:?}"),
    }
}

#[test]
fn coloured_and_wide_text_is_quoted_as_its_letters_and_wrapped_at_a_wide_letter() {
    // Nine columns: four wide letters take eight of them, and the fifth does not fit and begins the next row.
    let mut shell = Shell::new(9, 24, 100);
    let wide = "\u{65e5}\u{672c}\u{8a9e}\u{65e5}\u{672c}\u{8a9e}\u{65e5}\u{672c}\u{8a9e}";
    let started = shell.run("ls", &["\x1b[31mred\x1b[0m plain \x1b[1;32mgreen\x1b[0m", wide, "e\u{301}clair"], 0);
    let (first, last) = shell.output(started);
    shell.select_rows(first, last);
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, format!("red plain green\n{wide}\ne\u{301}clair"));
    assert!(!capture.text.contains('\u{1b}'), "what a program drew its colours with is not in the words");
    let run = run_of_capture(&capture);
    assert_eq!((run.first, run.lines), (1, 3), "three lines, though there are more rows");
    assert_eq!(shell.standing(&capture), Standing::Here { top: first.0, bottom: last.0 });
}

#[test]
fn a_command_that_still_prints_keeps_the_lines_that_were_quoted() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.begin("tail -f log");
    shell.print(&["one", "two", "three"]);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 2));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "two");
    let run = run_of_capture(&capture);
    assert_eq!((run.first, run.exit), (2, None), "it has not ended and says nothing of how it did");
    let here = Standing::Here { top: first.0 + 1, bottom: first.0 + 1 };
    assert_eq!(shell.standing(&capture), here);
    shell.print(&["four", "five"]);
    assert_eq!(shell.standing(&capture), here, "more output does not move what is above it");
    shell.finish(0);
    assert_eq!(shell.standing(&capture), here, "and neither does the end of the command");
}

#[test]
fn lines_in_the_history_are_found_and_lines_that_the_history_let_go_of_are_gone() {
    let mut shell = Shell::new(40, 10, 12);
    let started = shell.run("seq 1 4", &["1", "2", "3", "4"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 2), 0), (Line(first.0 + 2), 0));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "3");
    shell.run("seq 1 8", &["1", "2", "3", "4", "5", "6", "7", "8"], 0);
    match shell.standing(&capture) {
        Standing::Here { top, bottom } => assert!(top < 0 && top == bottom, "the line scrolled into the history and is found there: {top}"),
        other => panic!("the history still holds the run: {other:?}"),
    }
    let many: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    shell.run("seq 1 30", &many, 0);
    assert_eq!(shell.standing(&capture), Standing::Gone, "twelve rows of history do not reach back to it");
}

#[test]
fn a_screen_that_was_erased_with_its_history_is_gone_and_the_lines_that_took_its_place_are_not_taken_for_it() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 5", &["1", "2", "3", "4", "5"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 0));
    let capture = shell.capture().expect("a quote");
    // A clear that erases the history as well, as the `clear` of a Linux terminal does it: the screen goes up into the history, and then the history is erased with it.
    shell.feed("\x1b[H\x1b[2J\x1b[3J");
    assert_eq!(shell.standing(&capture), Standing::Gone);
    // The same command, on the same rows, with the same words: another run, and the quote is not shown there. A shell draws its prompt again after a clear.
    shell.prompted = false;
    let again = shell.run("seq 1 5", &["1", "2", "3", "4", "5"], 0);
    assert_ne!(again, started);
    assert_eq!(shell.output(again).0, first, "the new run stands where the old one stood");
    assert_eq!(shell.standing(&capture), Standing::Gone);
}

#[test]
fn a_cleared_screen_keeps_its_lines_in_the_history_and_the_quote_is_found_there_and_not_where_the_same_words_are_written_again() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 5", &["1", "2", "3", "4", "5"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 0));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "2");
    // The `clear` of a Mac, and Ctrl-L of a shell: the history is cleared first (it holds nothing yet), and then the screen, whose lines go up into the history and stay there.
    shell.feed("\x1b[3J\x1b[H\x1b[2J");
    let Standing::Here { top, bottom } = shell.standing(&capture) else { panic!("the lines are above the screen: {:?}", shell.standing(&capture)) };
    assert!(top < 0 && top == bottom, "the line went up into the history: {top}");
    let rows = shell.term.bounds_to_string(Point::new(Line(top), Column(0)), Point::new(Line(bottom), shell.term.last_column()));
    assert_eq!(rows.trim_end(), "2", "the rows that are shown are the quoted line and no other");
    // The same command is run again and prints the same lines where the old ones stood on the screen: another run, and the quote still points at the old rows and not at those.
    shell.prompted = false;
    let again = shell.run("seq 1 5", &["1", "2", "3", "4", "5"], 0);
    assert_ne!(again, started);
    assert_eq!(shell.output(again).0, first, "the new run stands where the old one stood on the screen");
    assert_eq!(shell.standing(&capture), Standing::Here { top, bottom });
    // Select the line of the new run that says the same, as a person who looks at the wrong lines does: it is another quote of another run, and the old one is as it was.
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 0));
    let new_run = shell.capture().expect("a quote");
    assert_eq!(new_run.text, "2");
    assert_ne!(new_run.stem(), capture.stem(), "the same words of another run are another chip");
    assert_eq!(shell.standing(&capture), Standing::Here { top, bottom });
}

#[test]
fn lines_that_a_terminal_out_of_sight_let_go_of_are_not_in_its_rows_and_it_knows_that_they_may_come_back() {
    let mut shell = Shell::new(40, 10, 2_000);
    let started = shell.run("seq 1 4", &["1", "2", "3", "4"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 2), 0), (Line(first.0 + 2), 0));
    let capture = shell.capture().expect("a quote");
    let many: Vec<String> = (1..=1_000).map(|n| n.to_string()).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    shell.run("seq 1 1000", &many, 0);
    assert!(matches!(shell.standing(&capture), Standing::Here { .. }), "the history holds it while it is whole");
    crate::terminal::lighten_term(&mut shell.term);
    assert_eq!(shell.standing(&capture), Standing::Gone, "the rows alone say that the run is not there");
    assert!(crate::terminal::history_was_cut(shell.term.history_size()), "and the history is as long as what is kept, so it may have been cut: `Terminal::excerpt_standing` says so");
}

#[test]
fn another_run_of_the_same_command_is_another_quote_that_goes_back_to_its_own_rows() {
    let mut shell = Shell::new(40, 24, 100);
    let one = shell.run("seq 1 3", &["1", "2", "3"], 0);
    let two = shell.run("seq 1 3", &["1", "2", "3"], 1);
    let ((first_one, _), (first_two, _)) = (shell.output(one), shell.output(two));
    shell.select((Line(first_one.0 + 1), 0), (Line(first_one.0 + 1), 0));
    let from_one = shell.capture().expect("a quote");
    shell.select((Line(first_two.0 + 1), 0), (Line(first_two.0 + 1), 0));
    let from_two = shell.capture().expect("a quote");
    assert_eq!(from_one.text, from_two.text);
    assert_ne!(from_one.stem(), from_two.stem(), "two runs are two chips, though they say the same");
    assert_eq!(run_of_capture(&from_two).exit, Some(1));
    assert_eq!(shell.standing(&from_one), Standing::Here { top: first_one.0 + 1, bottom: first_one.0 + 1 });
    assert_eq!(shell.standing(&from_two), Standing::Here { top: first_two.0 + 1, bottom: first_two.0 + 1 });
}

#[test]
fn lines_that_were_drawn_over_have_changed_and_are_not_shown_as_they_were() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("cat notes", &["alpha", "beta", "gamma"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 3));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "beta");
    // A program that draws on the rows (the first row is the first of the screen, which is counted from 1).
    let row = first.0 + 2;
    shell.feed(&format!("\x1b7\x1b[{row};1HBETA\x1b[K\x1b8"));
    assert_eq!(shell.standing(&capture), Standing::Changed);
}

#[test]
fn a_selection_that_is_not_inside_one_run_is_quoted_and_has_no_way_back() {
    let mut shell = Shell::new(40, 24, 100);
    let one = shell.run("seq 1 3", &["1", "2", "3"], 0);
    let two = shell.run("seq 4 6", &["4", "5", "6"], 0);
    let ((first_one, last_one), (first_two, _)) = (shell.output(one), shell.output(two));
    // From the output of one command into the output of the next, the prompt between them in the words.
    shell.select((last_one, 0), (first_two, 0));
    let over_two = shell.capture().expect("a quote");
    assert!(over_two.text.starts_with("3\n") && over_two.text.ends_with('4'), "{:?}", over_two.text);
    assert_eq!(over_two.record.run, None);
    assert_eq!(shell.standing(&over_two), Standing::Unmarked);
    // From the first row of the prompt into the output.
    let block = shell.blocks().started_at(one).cloned().expect("the block");
    shell.select((block.prompt_line, 0), (first_one, 0));
    assert_eq!(shell.capture().expect("a quote").record.run, None);
    // A block of columns.
    let mut block_of_columns = Selection::new(SelectionType::Block, Point::new(first_one, Column(0)), Side::Left);
    block_of_columns.update(Point::new(Line(first_one.0 + 1), Column(0)), Side::Right);
    shell.term.selection = Some(block_of_columns);
    let block_words = shell.capture().expect("a quote");
    assert_eq!(block_words.text, "1\n2");
    assert_eq!(block_words.record.run, None);
    // Blank rows after the last line of the output are no part of the quote, and the quote is still the output's.
    let blanks = shell.run("printf", &["a", "b", "", ""], 0);
    let (first_blank, last_blank) = shell.output(blanks);
    shell.select((first_blank, 0), (Line(last_blank.0 + 1), 3));
    let kept = shell.capture().expect("a quote");
    assert_eq!(kept.text, "a\nb");
    assert_eq!((run_of_capture(&kept).first, run_of_capture(&kept).lines), (1, 2));
}

#[test]
fn a_run_that_the_shell_did_not_mark_as_begun_has_no_way_back() {
    let mut shell = Shell::new(40, 24, 100);
    shell.feed("\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07ls\r\nx\r\ny\r\n\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07");
    let blocks = shell.blocks();
    let (first, _) = blocks.last_with_output().and_then(|block| block.output_range).expect("it printed");
    shell.select((first, 0), (first, 0));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "x");
    assert_eq!(capture.record.run, None, "nothing tells this run from another");
    assert_eq!(shell.standing(&capture), Standing::Unmarked);
}

#[test]
fn a_pane_that_marks_nothing_quotes_what_is_selected_and_has_no_way_back() {
    let mut shell = Shell::new(40, 24, 100);
    shell.feed("hello world\r\nsecond line\r\n");
    shell.select((Line(0), 6), (Line(1), 5));
    let capture = shell.capture().expect("a quote");
    assert_eq!(capture.text, "world\nsecond");
    assert_eq!((capture.record.run.clone(), shell.standing(&capture)), (None, Standing::Unmarked));
}

#[test]
fn nothing_selected_and_blanks_selected_are_no_quote() {
    let mut shell = Shell::new(40, 24, 100);
    shell.run("seq 1 2", &["1", "2"], 0);
    assert_eq!(shell.capture(), Err(Refusal::Nothing));
    shell.select((Line(20), 0), (Line(21), 10));
    assert_eq!(shell.capture(), Err(Refusal::Nothing), "rows that hold nothing");
}

#[test]
fn a_full_screen_program_hides_the_run_and_the_run_comes_back_with_the_screen() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 3", &["1", "2", "3"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 1), 0), (Line(first.0 + 1), 0));
    let capture = shell.capture().expect("a quote");
    shell.feed("\x1b[?1049h");
    assert_eq!(shell.standing(&capture), Standing::Hidden);
    shell.feed("\x1b[?1049l");
    assert_eq!(shell.standing(&capture), Standing::Here { top: first.0 + 1, bottom: first.0 + 1 });
}

#[test]
fn a_pane_number_that_another_pane_has_now_is_not_taken_for_the_pane_that_it_was() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("make", &["built", "ok"], 0);
    let (first, _) = shell.output(started);
    shell.select((first, 0), (first, 4));
    let capture = shell.capture().expect("a quote");
    // The pane was closed, and a new one took its number: its screen has the same command and the same words, begun at another moment.
    let mut other = Shell::at(40, 24, 100, 7_000);
    other.run("make", &["built", "ok"], 0);
    assert_eq!(other.standing(&capture), Standing::Gone);
}

#[test]
fn a_record_that_was_kept_and_read_again_goes_back_to_the_same_lines() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 4", &["1", "2", "3", "4"], 0);
    let (first, _) = shell.output(started);
    shell.select((Line(first.0 + 2), 0), (Line(first.0 + 3), 0));
    let capture = shell.capture().expect("a quote");
    let read = Record::from_json(&capture.record.to_json()).expect("the record that was written");
    assert_eq!(read, capture.record);
    assert_eq!(standing_in(&shell.term, &shell.blocks(), &read, &capture.text), Standing::Here { top: first.0 + 2, bottom: first.0 + 3 });
}

#[test]
fn a_command_that_looks_like_it_holds_a_secret_is_not_kept_in_the_record_and_still_tells_its_run() {
    let mut shell = Shell::new(60, 24, 100);
    let started = shell.run("export GITHUB_TOKEN=abc123 && make", &["built"], 0);
    let (first, _) = shell.output(started);
    shell.select((first, 0), (first, 4));
    let capture = shell.capture().expect("a quote");
    let run = run_of_capture(&capture);
    assert_eq!(run.command, None);
    assert!(!capture.record.to_json().contains("abc123") && !capture.record.to_json().contains("GITHUB"));
    assert_eq!(shell.standing(&capture), Standing::Here { top: first.0, bottom: first.0 }, "the run is still told by what it was");
    assert_eq!(capture.label(), "built", "and the chip is called by the words");
}

#[test]
fn the_lines_of_a_run_are_found_by_count_and_never_past_its_rows() {
    let mut shell = Shell::new(40, 24, 100);
    let started = shell.run("seq 1 3", &["1", "2", "3"], 0);
    let (first, last) = shell.output(started);
    let spans = shell.blocks().started_at(started).and_then(|block| block.output_range).expect("output");
    assert_eq!(rows_of(shell.term.grid(), spans, 0, 3), Some((first, last)));
    assert_eq!(rows_of(shell.term.grid(), spans, 1, 1), Some((Line(first.0 + 1), Line(first.0 + 1))));
    assert_eq!(rows_of(shell.term.grid(), spans, 2, 2), None, "the run has no fourth line");
    assert_eq!(rows_of(shell.term.grid(), spans, 3, 1), None);
    assert_eq!(rows_of(shell.term.grid(), spans, 0, 0), None);
    assert_eq!(rows_of(shell.term.grid(), spans, usize::MAX, 2), None, "a count that would overflow is no place");
}
