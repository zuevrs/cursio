//! The blocks of a terminal, found once for each state of its grid (`Found`): given again while nothing was written into the rows, read again when
//! a writer says it wrote, and a panic in a test, where it is made, when a writer wrote and did not say (fix104 g3, b335). Which writers there
//! are, and that each one says, is pinned where they are: `session_found_tests` and `terminal_found_tests`.

use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::sync::Arc;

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

/// A screen with a shell that says where its commands are.
struct Shell {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    clock: u64,
}

impl Shell {
    fn new(rows: usize) -> Shell {
        let term = Term::new(osc::emulator(2_000, Osc52::OnlyCopy), &Size(40, rows), Quiet);
        Shell { term, parser: Processor::new(), taps: Taps::default(), clock: 1_000 }
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// A command that printed `lines` lines, and the prompt that follows it.
    fn command(&mut self, lines: usize) {
        self.feed(&format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq 1 {lines}\r\n"));
        self.taps.now = Some(self.clock);
        self.feed("\x1b]133;C\x07");
        let output: String = (1..=lines).map(|n| format!("{n}\r\n")).collect();
        self.feed(&output);
        self.taps.now = Some(self.clock + 50);
        self.feed("\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
        self.clock += 100;
    }
}

/// How many prompts the shell has said where they are.
fn prompts(blocks: &Blocks) -> usize {
    let mut count = 0;
    let mut at = Line(i32::MIN / 2);
    while let Some(next) = blocks.next_prompt(at) {
        count += 1;
        at = next;
    }
    count
}

#[test]
fn the_blocks_of_one_state_of_the_grid_are_read_once_and_given_again() {
    let mut shell = Shell::new(24);
    shell.command(5);
    let found = Found::default();
    let before = scans();
    let first = found.of(&shell.term);
    let second = found.of(&shell.term);
    let third = found.of(&shell.term);
    assert_eq!(scans() - before, 1, "three asks for one state of the rows are one read of them");
    assert!(Arc::ptr_eq(&first, &second) && Arc::ptr_eq(&second, &third), "the same blocks are given each time");
    assert!(first.last_with_output().is_some(), "and they are the blocks of the rows");
}

#[test]
fn the_blocks_are_read_again_once_a_writer_has_said_it_wrote() {
    // The grid changes between two frames: the blocks of the first are not the blocks of the second.
    let mut shell = Shell::new(24);
    shell.command(5);
    let found = Found::default();
    let old = found.of(&shell.term);
    shell.command(7);
    found.changed();
    let before = scans();
    let new = found.of(&shell.term);
    assert_eq!(scans() - before, 1, "one more read of the rows");
    assert!(!Arc::ptr_eq(&old, &new));
    assert!(*new == Blocks::of(&shell.term), "what is given is what the rows hold now");
    assert!(prompts(&new) > prompts(&old), "the new block is in it: {} prompts where there were {}", prompts(&new), prompts(&old));
    assert_eq!(found.version(), 1, "and the state is the one that the writer made");
    let again = found.of(&shell.term);
    assert!(Arc::ptr_eq(&new, &again), "asked again, they are given again");
}

#[test]
#[should_panic(expected = "did not say `Found::changed`")]
fn a_writer_that_did_not_say_it_wrote_is_a_panic_in_a_test_where_it_was_made() {
    let mut shell = Shell::new(24);
    shell.command(5);
    let found = Found::default();
    found.of(&shell.term);
    shell.command(7);
    found.of(&shell.term);
}

#[test]
#[should_panic(expected = "did not say `Found::changed`")]
fn a_resize_that_did_not_say_it_moved_the_lines_is_caught_too() {
    // A lower pane pushes the top of the screen into the history: the same block is on other lines, the ones that were kept are wrong.
    let mut shell = Shell::new(24);
    shell.command(15);
    let found = Found::default();
    found.of(&shell.term);
    shell.term.resize(Size(40, 10));
    found.of(&shell.term);
}

#[test]
fn a_resize_that_says_it_gives_the_blocks_on_the_lines_they_are_on_now() {
    let mut shell = Shell::new(24);
    shell.command(15);
    let found = Found::default();
    let old = found.of(&shell.term);
    shell.term.resize(Size(40, 10));
    found.changed();
    let new = found.of(&shell.term);
    assert!(*new != *old, "the block is on other lines once the pane is lower");
    assert!(*new == Blocks::of(&shell.term));
}

#[test]
fn a_scrolled_view_is_no_change_of_the_rows() {
    let mut shell = Shell::new(8);
    shell.command(30);
    let found = Found::default();
    let first = found.of(&shell.term);
    shell.term.scroll_display(Scroll::Top);
    shell.term.scroll_display(Scroll::Delta(-3));
    let before = scans();
    let again = found.of(&shell.term);
    assert_eq!(scans(), before, "no read of the rows");
    assert!(Arc::ptr_eq(&first, &again), "the blocks do not depend on where the pane looks");
    assert_eq!(found.version(), 0, "and the state did not move");
}

#[test]
fn a_hit_that_is_checked_is_no_scan() {
    // A test run checks every hit against a read of the rows; that read is the check's and not the frame's, or the count of a frame would be
    // wrong in every test that runs through it.
    let mut shell = Shell::new(24);
    shell.command(5);
    let found = Found::default();
    found.of(&shell.term);
    let before = scans();
    for _ in 0..10 {
        found.of(&shell.term);
    }
    assert_eq!(scans(), before);
}
