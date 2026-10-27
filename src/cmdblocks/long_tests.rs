//! Long output folded to its first and last rows (`OutputLens::Long`): which blocks are offered it, what a fold leaves of the pane, and that
//! nothing a person selects, finds, copies or asks an agent about is cut short by it.
//!
//! Each test begins its commands at a time of its own: what is kept of a block's pane is kept by when the block began, for the whole run.

use super::long_fold::{self, Shown};
use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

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

/// A pane with a shell that says where its commands are, and a clock that is ours.
struct Pane {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Pane {
    fn new(columns: usize, rows: usize) -> Pane {
        let term = Term::new(osc::emulator(20_000, Osc52::OnlyCopy), &Size(columns, rows), Quiet);
        Pane { term, parser: Processor::new(), taps: Taps::default() }
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// A prompt of two lines, with the command typed at it and Return pressed.
    fn prompt(&mut self, command: &str) {
        self.feed(&format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n"));
    }

    /// A command that printed `output`, begun at `from` and over 50 ms later, with `exit`.
    fn run(&mut self, command: &str, output: &str, from: u64, exit: i32) {
        self.prompt(command);
        self.taps.now = Some(from);
        self.feed("\x1b]133;C\x07");
        self.feed(output);
        self.taps.now = Some(from + 50);
        self.feed(&format!("\x1b]133;D;{exit}\x07"));
    }

    /// The numbers 1 to `count`, one to a row, as `seq` prints them.
    fn count(&mut self, count: usize, from: u64, exit: i32) {
        let output: String = (1..=count).map(|n| format!("{n}\r\n")).collect();
        self.run(&format!("seq 1 {count}"), &output, from, exit);
    }

    fn row(&self, line: i32) -> String {
        let grid = self.term.grid();
        (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    /// What every block in the history is offered.
    fn lenses(&self) -> Vec<Option<OutputLens>> {
        ticks(&self.term, self.term.topmost_line(), self.term.bottommost_line()).iter().map(|tick| tick.lens).collect()
    }

    fn started(&self, at: usize) -> u64 {
        Blocks::of(&self.term).list[at].started.expect("the shell said when it began")
    }
}

#[test]
fn a_finished_block_is_offered_the_fold_above_two_screens_and_not_at_two() {
    let mut pane = Pane::new(40, 10);
    pane.count(20, 1_000_001, 0);
    pane.count(21, 1_000_101, 0);
    pane.count(5, 1_000_201, 0);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![None, Some(OutputLens::Long), None], "20 rows are two screens of 10, and 21 are more");
}

#[test]
fn a_block_that_is_running_is_never_offered_the_fold() {
    let mut pane = Pane::new(40, 10);
    pane.prompt("yes | head -n 400");
    pane.taps.now = Some(2_000_001);
    pane.feed("\x1b]133;C\x07");
    pane.feed(&(1..=400).map(|n| format!("{n}\r\n")).collect::<String>());
    let found = ticks(&pane.term, pane.term.topmost_line(), pane.term.bottommost_line());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, Status::Running);
    assert_eq!(found[0].lens, None, "it has not ended: its length is still growing");
    // The same block, once the shell says it is over.
    pane.taps.now = Some(2_000_051);
    pane.feed("\x1b]133;D;0\x07");
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Long)]);
}

#[test]
fn a_long_block_that_has_a_lens_of_its_own_keeps_it() {
    let mut pane = Pane::new(60, 5);
    let json: String = (1..=30).map(|n| format!("{{\"n\":{n}}}\r\n")).collect();
    pane.run("cat events.ndjson", &json, 3_000_001, 0);
    let mut trace = String::from("Traceback (most recent call last):\r\n");
    for n in 1..=30 {
        trace.push_str(&format!("  File \"app.py\", line {n}, in step\r\n    work()\r\n"));
    }
    trace.push_str("ValueError: no\r\n");
    pane.run("python app.py", &trace, 3_000_101, 1);
    pane.count(30, 3_000_201, 0);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Json), Some(OutputLens::Stacktrace), Some(OutputLens::Long)]);
}

#[test]
fn a_block_whose_start_the_shell_did_not_say_has_no_fold_to_be_named_by() {
    let mut pane = Pane::new(40, 10);
    pane.prompt("seq 1 100");
    pane.feed(&(1..=100).map(|n| format!("{n}\r\n")).collect::<String>());
    pane.taps.now = Some(4_000_001);
    pane.feed("\x1b]133;D;0\x07");
    pane.prompt("");
    let found = ticks(&pane.term, pane.term.topmost_line(), pane.term.bottommost_line());
    assert_eq!(found[0].started, None);
    assert_eq!(found[0].lens, None);
}

#[test]
fn a_pane_that_is_resized_later_keeps_the_verdict_it_was_given_as_the_block_ended() {
    let mut pane = Pane::new(40, 10);
    pane.count(25, 5_000_001, 0);
    // What the window does as the shell says the command is over: it notes how tall the pane is.
    note_block_ended(Some(5_000_001), 5_000_051, Some(0), 10);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Long)]);
    pane.term.resize(Size(40, 30));
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Long)], "25 rows are less than two screens of 30, and it was asked for 10");

    // A block that nobody noted is measured against the pane the first time it is looked at, and keeps that.
    let mut other = Pane::new(40, 30);
    other.count(25, 5_000_201, 0);
    other.prompt("");
    assert_eq!(other.lenses(), vec![None]);
    other.term.resize(Size(40, 10));
    assert_eq!(other.lenses(), vec![None], "the pane was 30 rows when it was first looked at");
}

#[test]
fn a_fold_leaves_the_first_and_last_eight_rows_and_one_row_between() {
    let mut pane = Pane::new(40, 24);
    pane.count(3_000, 6_000_001, 0);
    pane.prompt("");
    let started = pane.started(0);
    let screen = long_fold::screen_of(&pane.term, &[started]).expect("the block is folded");

    assert_eq!(screen.hidden.len(), 1);
    assert_eq!(screen.hidden[0].count(), 3_000 - 16);
    // All that there is above the block is its command and its prompt, so the pane has 22 rows, and not the 24 it is tall.
    let shown: Vec<String> = screen
        .rows
        .iter()
        .map(|shown| match shown {
            Shown::Line(line) => pane.row(*line),
            Shown::More(index) => long_fold::more_text(screen.hidden[*index].count()),
        })
        .collect();
    let mut want: Vec<String> = ["~/proj main", "$ seq 1 3000"].map(String::from).to_vec();
    want.extend((1..=8).map(|n| n.to_string()));
    want.push("2984 more lines".to_string());
    want.extend((2_993..=3_000).map(|n| n.to_string()));
    want.extend(["~/proj main", "$", ""].map(String::from));
    assert_eq!(shown, want);
    assert_eq!(screen.more_rows().map(|(row, _)| row).collect::<Vec<_>>(), vec![10]);
}

#[test]
fn a_fold_has_nothing_to_leave_out_of_a_block_that_is_gone_or_a_program_with_its_own_screen() {
    let mut pane = Pane::new(40, 24);
    pane.count(500, 7_000_001, 0);
    pane.prompt("");
    let started = pane.started(0);
    assert!(long_fold::screen_of(&pane.term, &[]).is_none());
    assert!(long_fold::screen_of(&pane.term, &[started + 1]).is_none(), "no block began then");
    assert!(long_fold::screen_of(&pane.term, &[started]).is_some());
    // A program that has the screen to itself, or takes the mouse, is told rows as the pane shows them.
    pane.feed("\x1b[?1000h");
    assert!(long_fold::screen_of(&pane.term, &[started]).is_none(), "the mouse is the program's");
    pane.feed("\x1b[?1000l\x1b[?1049h");
    assert!(long_fold::screen_of(&pane.term, &[started]).is_none(), "the alternate screen has no blocks");
}

#[test]
fn a_block_that_is_folded_is_still_selected_found_copied_and_asked_about_whole() {
    let mut pane = Pane::new(40, 24);
    pane.count(3_000, 8_000_001, 2);
    pane.prompt("");
    let started = pane.started(0);
    let screen = long_fold::screen_of(&pane.term, &[started]).expect("the block is folded");
    let hidden = screen.hidden[0];

    let blocks = Blocks::of(&pane.term);
    let block = &blocks.list[0];
    // The copy of the block.
    let output = block.output_text(&pane.term).unwrap();
    assert_eq!(output.lines().count(), 3_000);
    assert!(output.lines().nth(1_499) == Some("1500") && output.ends_with("3000"));
    // The selection of the block.
    pane.term.selection = block.output_selection(pane.term.last_column());
    let selected = pane.term.selection_to_string().unwrap();
    assert_eq!(selected.lines().count(), 3_000, "every row, also the ones the pane does not show");
    // The find bar's matches.
    let found = crate::search::find_all(&pane.term, "1500", 100);
    assert!(found.matches.iter().any(|hit| hidden.holds(hit.start.line.0)), "1500 is in what the fold leaves out: {found:?}");
    // What an agent is asked about a failed command: its last lines, not the row that says how many are left out.
    let asked = block.diagnostic_for_agent(&pane.term, None).unwrap();
    assert!(asked.contains("2999") && asked.contains("3000"), "{asked}");
    assert!(!asked.contains("more lines"), "{asked}");
    assert!(block.package_error(&pane.term, None).unwrap().contains("3000"));
}
