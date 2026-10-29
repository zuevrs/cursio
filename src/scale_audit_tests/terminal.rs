//! The terminal's rows: what a program that prints a great deal costs the window, and what a person's keys and mouse ask of a long history. The
//! sizes that a person meets are 100 MB of output through the feed and 100,000 rows of scrollback (the setting's own most). The scans of one row
//! of a line of a million letters (`links`) and of the marks (`marks::marks`, one pass over at most 100,000 rows, about 6 ms at opt-level 0) were
//! measured once by the first run of this audit (exponents 0.99 and flat) and are not rows: `links.rs` and `osc.rs` hold their own tests.

use super::input;
use crate::lines::testing::Quiet;
use crate::osc::{self, Taps};
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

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

/// The scrollback that the setting offers at most, and the one the rows hold their history in.
const HISTORY: usize = 100_000;

fn emulator(columns: usize, rows: usize) -> Term<Quiet> {
    Term::new(Config { scrolling_history: HISTORY, ..Config::default() }, &Size(columns, rows), Quiet)
}

/// About `kib` KiB of what a build or a test run prints: coloured lines of 20 to 100 letters, a progress line that is redrawn with a carriage
/// return, and a title now and then. Drawn from a pool of lines that are all different, in an order of the seed's.
fn output(rng: &mut Rng, kib: usize) -> Vec<u8> {
    let pool: Vec<String> = (0..400)
        .map(|number| {
            let colour = [31, 32, 33, 34, 36][number % 5];
            match number % 10 {
                0 => format!("\x1b[1;{colour}merror\x1b[0m: {} \x1b[2m({})\x1b[0m\r\n", input::sentence(rng, number), input::path(rng, number)),
                1 => format!("  {number:>5}%\r{number:>5}%\r  done {number}\r\n"),
                2 => format!("\x1b]0;{} - build\x07{}\r\n", input::words(rng, 3), input::sentence(rng, number)),
                _ => format!("\x1b[{colour}m{}\x1b[0m {}\r\n", input::words(rng, 2), input::sentence(rng, number)),
            }
        })
        .collect();
    let mut bytes = Vec::with_capacity(kib << 10);
    while bytes.len() < kib << 10 {
        bytes.extend_from_slice(pool[rng.below(pool.len())].as_bytes());
    }
    bytes
}

fn fed(bytes: &[u8], columns: usize) -> Term<Quiet> {
    let mut term = emulator(columns, 40);
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    for piece in bytes.chunks(1 << 16) {
        osc::advance(&mut parser, &mut term, &mut taps, None, piece);
    }
    term
}

/// What the window does with what a program printed: the pieces of the feed, as the pty gives them (64 KiB at most), through the scanner of
/// marks and notices and the emulator. Real: 100 MiB.
fn feed_work(kib: usize) -> impl FnOnce() -> Term<Quiet> {
    let bytes = output(&mut Rng::new(31), kib);
    move || fed(&bytes, 100)
}

pub(super) fn feed_output() -> Grown {
    fixed("terminal/feed_output", 256).grow(feed_work)
}

/// A shell's session of `commands` commands, as a shell with the integration says it: the end of the last, the prompt, the command typed, its
/// start, five lines of what it printed.
fn session(rng: &mut Rng, commands: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for number in 0..commands {
        let text = format!(
            "\x1b]133;D;0\x07\x1b]133;A\x07user@host ~/project % \x1b]133;B\x07{}\r\n\x1b]133;C\x07",
            input::words(rng, 3)
        );
        bytes.extend_from_slice(text.as_bytes());
        for line in input::output_lines(rng, 5) {
            bytes.extend_from_slice(format!("{line} {number}\r\n").as_bytes());
        }
    }
    bytes
}

/// The feed of a shell that marks its prompts: each mark is written into the row the cursor is on, and a command's end looks back for its prompt.
/// Real: 16,000 commands, which fill the 100,000 rows of the history.
fn prompts_work(commands: usize) -> impl FnOnce() -> Term<Quiet> {
    let bytes = session(&mut Rng::new(32), commands);
    move || fed(&bytes, 100)
}

pub(super) fn feed_prompts() -> Grown {
    fixed("terminal/feed_prompts", 480).grow(prompts_work)
}

/// `lines` lines of history, one in fifty of them with the word that is looked for.
fn history(lines: usize, columns: usize, seed: u64) -> Term<Quiet> {
    let mut rng = Rng::new(seed);
    let mut term = emulator(columns, 40);
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut text = String::new();
    for line in 0..lines {
        text.push_str(&input::sentence(&mut rng, line));
        if line % 50 == 0 {
            text.push_str(" needle");
        }
        text.push_str("\r\n");
        if text.len() > 1 << 16 {
            parser.advance(&mut term, text.as_bytes());
            text.clear();
        }
    }
    parser.advance(&mut term, text.as_bytes());
    term
}

/// The find bar over the whole scrollback. Real: 100,000 lines.
fn find_work(lines: usize) -> impl FnOnce() -> (crate::search::Found, Term<Quiet>) {
    let term = history(lines, 100, 34);
    move || (crate::search::find_all(&term, "needle", crate::search::LIMIT), term)
}

pub(super) fn find_history() -> Grown {
    fixed("terminal/find_history", 4_000).grow(find_work)
}

/// The window is made narrower: every row of the history is wrapped again. Real: 100,000 lines.
fn reflow_work(lines: usize) -> impl FnOnce() -> Term<Quiet> {
    let mut term = history(lines, 100, 35);
    move || {
        term.resize(Size(60, 40));
        term
    }
}

pub(super) fn resize_reflow() -> Grown {
    fixed("terminal/resize_reflow", 16_000).grow(reflow_work)
}

#[test]
#[ignore = "the sizes of a real terminal; the orchestrator runs it alone on a quiet mini with CURSIO_FULL_OPT=1 (`.par/runs/night_scaling_not_quadratic/real_sizes.md`)"]
fn the_terminal_rows_at_the_sizes_of_a_person() {
    once("terminal/feed_output", 100 << 10, feed_work);
    once("terminal/feed_prompts", 16_000, prompts_work);
    once("terminal/find_history", 100_000, find_work);
    once("terminal/resize_reflow", 100_000, reflow_work);
}
