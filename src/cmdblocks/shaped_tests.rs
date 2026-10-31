//! The lenses that the command line names (`OutputLens::Tree`, `OutputLens::Listing`) on the rows of a pane: which blocks are offered them, that the same
//! text printed by another command is not, that a long tree keeps the tree and not the fold, and which block the palette's command takes.
//!
//! Each test begins its commands at a time of its own: what is kept of a block's pane is kept by when the block began, for the whole run.

use super::command_lens::pick;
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

    /// A command that printed `output` (its lines end as a program's do), begun at `from` and 50 ms later over, with `exit`.
    fn run(&mut self, command: &str, output: &str, from: u64, exit: i32) {
        self.prompt(command);
        self.taps.now = Some(from);
        self.feed("\x1b]133;C\x07");
        self.feed(&output.replace('\n', "\r\n"));
        self.taps.now = Some(from + 50);
        self.feed(&format!("\x1b]133;D;{exit}\x07"));
    }

    /// What every block in the history is offered.
    fn lenses(&self) -> Vec<Option<OutputLens>> {
        self.ticks().iter().map(|tick| tick.lens).collect()
    }

    fn ticks(&self) -> Vec<Tick> {
        ticks(&self.term, self.term.topmost_line(), self.term.bottommost_line())
    }
}

const TREE: &str = "\
cursio v0.1.0 (/Users/me/cursio)
├── anyhow v1.0.80
└── serde v1.0.200
    └── serde_derive v1.0.200 (proc-macro)
";

const LISTING: &str = "\
total 16
drwxr-xr-x   5 me  staff   160 Oct 30 12:01 src
-rw-r--r--@  1 me  staff  1234 Oct  3  2025 Cargo.toml
";

#[test]
fn a_block_of_a_program_that_prints_a_tree_is_offered_the_tree_and_the_same_text_of_another_command_is_not() {
    let mut pane = Pane::new(60, 24);
    pane.run("cargo tree", TREE, 7_000_001, 0);
    pane.run("cat tree.txt", TREE, 7_000_101, 0);
    pane.run("npm why serde", TREE, 7_000_201, 0);
    pane.run("echo cargo tree", TREE, 7_000_301, 0);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Tree), None, Some(OutputLens::Tree), None]);
}

#[test]
fn a_block_of_a_program_that_lists_files_is_offered_the_table_and_the_short_form_is_not() {
    let mut pane = Pane::new(80, 24);
    pane.run("ls -l", LISTING, 7_010_001, 0);
    pane.run("ls", LISTING, 7_010_101, 0);
    pane.run("eza --git", LISTING, 7_010_201, 0);
    pane.run("lsd -la", LISTING, 7_010_301, 0);
    pane.run("ls -m", "a, b, c\n", 7_010_401, 0);
    pane.prompt("");
    assert_eq!(
        pane.lenses(),
        vec![Some(OutputLens::Listing), None, Some(OutputLens::Listing), Some(OutputLens::Listing), Some(OutputLens::Listing)]
    );
}

#[test]
fn a_block_is_offered_the_lens_of_its_command_whether_or_not_its_text_is_one_it_can_read() {
    // The command line says what it might be, and what it printed is read when the lens is asked for: an error of `cargo tree` has the line in its
    // menu, and a press on it says that it is no tree.
    let mut pane = Pane::new(80, 24);
    pane.run("cargo tree", "error: could not find `Cargo.toml` in `/tmp` or any parent directory\n", 7_020_001, 101);
    pane.run("ls -l", "ls: nope: No such file or directory\n", 7_020_101, 1);
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Tree), Some(OutputLens::Listing)]);
}

#[test]
fn what_the_text_says_wins_over_the_command_and_the_command_wins_over_the_length() {
    let mut pane = Pane::new(60, 5);
    // The program says JSON: the lens that formats it is the one offered.
    pane.run("npm why react --json", "{\"name\":\"react\",\"version\":\"18.2.0\"}\n", 7_030_001, 0);
    // A tree of more than two screens of this pane (ten rows) keeps the tree: a block has one lens.
    let long: String = std::iter::once("root v1.0.0\n".to_string()).chain((0..30).map(|n| format!("├── dep{n} v1.0.0\n"))).collect();
    pane.run("cargo tree", &long, 7_030_101, 0);
    let listing: String = std::iter::once("total 8\n".to_string()).chain((0..30).map(|n| format!("-rw-r--r--  1 me  staff  10 Oct 30 12:01 f{n}\n"))).collect();
    pane.run("ls -l", &listing, 7_030_201, 0);
    // The same length printed by a command with no lens of its own is folded, as it was.
    pane.run("seq 1 30", &(1..=30).map(|n| format!("{n}\n")).collect::<String>(), 7_030_301, 0);
    pane.prompt("");
    assert_eq!(
        pane.lenses(),
        vec![Some(OutputLens::Json), Some(OutputLens::Tree), Some(OutputLens::Listing), Some(OutputLens::Long)],
    );
}

#[test]
fn a_block_that_still_runs_has_no_lens_of_its_command() {
    let mut pane = Pane::new(60, 24);
    pane.prompt("cargo tree");
    pane.taps.now = Some(7_040_001);
    pane.feed("\x1b]133;C\x07");
    pane.feed(&TREE.replace('\n', "\r\n"));
    let found = pane.ticks();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, Status::Running);
    assert_eq!(found[0].lens, None, "it is not over: what it prints is not all there");
    pane.taps.now = Some(7_040_051);
    pane.feed("\x1b]133;D;0\x07");
    pane.prompt("");
    assert_eq!(pane.lenses(), vec![Some(OutputLens::Tree)]);
}

#[test]
fn the_verdict_that_is_kept_of_a_block_is_kept_for_its_command_and_not_for_its_text_and_time_alone() {
    // Two panes whose blocks began and ended at the same moments and printed the same rows: only the command differs, and each is told by its own.
    let make = |command: &str| {
        let mut pane = Pane::new(60, 24);
        pane.run(command, TREE, 7_050_001, 0);
        pane.prompt("");
        pane
    };
    let (tree, other) = (make("cargo tree"), make("cat tree.txt"));
    assert_eq!(tree.lenses(), vec![Some(OutputLens::Tree)]);
    assert_eq!(other.lenses(), vec![None], "the verdict of the first is not the second's");
    assert_eq!(tree.lenses(), vec![Some(OutputLens::Tree)], "and asked again, each keeps its own");
    // The other way round, with the other pair of moments.
    let make = |command: &str| {
        let mut pane = Pane::new(60, 24);
        pane.run(command, LISTING, 7_050_101, 0);
        pane.prompt("");
        pane
    };
    let (other, listing) = (make("cat files.txt"), make("ls -l"));
    assert_eq!(other.lenses(), vec![None]);
    assert_eq!(listing.lenses(), vec![Some(OutputLens::Listing)]);
}

#[test]
fn the_palette_takes_the_block_under_the_pointer_when_it_has_the_lens_and_else_the_last_one_that_has_it() {
    let mut pane = Pane::new(60, 40);
    pane.run("cargo tree", TREE, 7_060_001, 0);
    pane.run("ls -l", LISTING, 7_060_101, 0);
    pane.run("cargo tree -i serde", TREE, 7_060_201, 0);
    pane.run("echo done", "done\n", 7_060_301, 0);
    pane.prompt("");
    let found = pane.ticks();
    assert_eq!(found.len(), 4);
    let started = |tick: Option<&Tick>| tick.and_then(|tick| tick.started);
    assert_eq!(started(pick(&found, OutputLens::Tree, None)), Some(7_060_201), "the last tree");
    assert_eq!(started(pick(&found, OutputLens::Listing, None)), Some(7_060_101));
    assert_eq!(started(pick(&found, OutputLens::Tree, Some(found[0].line))), Some(7_060_001), "the pointer is on the first tree");
    assert_eq!(started(pick(&found, OutputLens::Tree, Some(found[1].line))), Some(7_060_201), "on a block that has none: the last tree");
    assert_eq!(started(pick(&found, OutputLens::Tree, Some(found[3].line))), Some(7_060_201));
    assert_eq!(started(pick(&found[3..], OutputLens::Tree, None)), None, "a pane with no such block has none to take");
    assert_eq!(started(pick(&[], OutputLens::Listing, None)), None);
}

#[test]
fn the_lines_of_the_two_lenses_are_in_the_menu_of_their_blocks_and_say_what_they_do() {
    assert_eq!(OutputLens::Tree.label(false), "Show as Tree");
    assert_eq!(OutputLens::Tree.label(true), "Show as Text");
    assert_eq!(OutputLens::Listing.label(false), "Show as Table");
    assert_eq!(OutputLens::Listing.label(true), "Show as Text");
    let all = [OutputLens::Json, OutputLens::Stacktrace, OutputLens::Long, OutputLens::Tree, OutputLens::Listing];
    let names: std::collections::HashSet<&str> = all.iter().map(|lens| lens.probe_prefix()).collect();
    assert_eq!(names.len(), all.len(), "a script finds each by a name of its own");
    assert_eq!(OutputLens::Tree.probe_prefix(), "block-lens-tree-");
    assert_eq!(OutputLens::Listing.probe_prefix(), "block-lens-table-");
    // A block that has a lens has its line in the More list, as the others do.
    let facts = Facts { status: Status::Done, has_command: true, has_output: true, lens: Some(OutputLens::Tree) };
    assert!(controls_for(facts, true, false).more.contains(&Action::Lens));
}

#[test]
fn asked_for_as_text_the_lenses_say_what_the_window_draws_and_say_so_when_there_is_nothing_to_draw() {
    let tree = apply_lens(TREE, OutputLens::Tree);
    assert_eq!(
        tree,
        "\u{25be} cursio v0.1.0 (/Users/me/cursio)\n    anyhow v1.0.80\n  \u{25be} serde v1.0.200\n      serde_derive v1.0.200 (proc-macro)"
    );
    assert_eq!(apply_lens("nothing\n", OutputLens::Tree), "not a tree I know");
    let table = apply_lens(LISTING, OutputLens::Listing);
    assert!(table.starts_with("NAME") && table.contains("Cargo.toml") && table.contains("src/"), "{table}");
    assert_eq!(apply_lens("nothing\n", OutputLens::Listing), "not a listing I know");
}
