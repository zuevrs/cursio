//! A prompt with its time at the right edge of the row, and a table of box drawing in colours of 24 bits, on a console that is resized: the half of it that
//! is ours. What the shell draws is its own, so a stand-in is the shell here: a PowerShell program that writes three numbered rows, a table, and a prompt
//! whose time is put at the last columns of its row by cursor addressing (`ESC [ n G`), and that writes the prompt again, at the width it is now, when its
//! console has another one, as a shell with a right prompt does when it is told of the new size. The console is made by `win::spawn` and read into the
//! grid of a pane the way the server reads it, a grid is given each size before the console is (`display_tests`, `resize_loss_tests`), and the assertions are
//! on the cells of the screen: the time is the last letters of the prompt's row at every width, the rows and the table are there once and in order, and the
//! colours of the cells are the ones that were written. Nothing is typed, so the line that a key typed at once can lose at the top (`resize_loss_tests`) is
//! not asked for; a row that is lost here is lost by the pane. The history above the screen is not asked about: when the width and the height both become
//! smaller (100x30 to 60x20) the grid wraps the prompt's row into two, which pushes the top row into the history, and the console then paints its screen from
//! the top, so that the first numbered row is also there, once, above the screen: a copy, nothing lost. How it looks in a window is not here: the picture is
//! owed to a person at the PC.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{ended_within, environment, patience, system_program};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::vte::ansi::{Color, Rgb};
use std::path::Path;
use std::time::{Duration, Instant};

/// What the stand-in writes at the right edge, and at the left of the same row.
const TIME: &str = "23:59:59";
const PROMPT: &str = "PS C:\\work>";

/// The stand-in. It has no double quote, so that the command line carries it whole, and it writes with `Write-Host`, which gives the console 16-bit
/// letters (`[Console]::Out` would first encode them with the code page of the console).
const STAND_IN: &str = r#"
$e = [string][char]27
$nl = [string][char]13 + [string][char]10
$time = '23:59:59'
$left = 'PS C:\work> '
$h = [string][char]0x2500
$v = [string][char]0x2502
function Put([string]$text) { Write-Host -NoNewline $text }
function Paint([int]$r, [int]$g, [int]$b, [string]$text) { $e + '[38;2;' + $r + ';' + $g + ';' + $b + 'm' + $text + $e + '[0m' }
function Frame([string]$a, [string]$b, [string]$c) { Paint 255 100 0 ($a + ($h * 9) + $b + ($h * 9) + $c) }
function Cells([string]$one, [string]$two, [int]$r, [int]$g, [int]$b) {
  (Paint 255 100 0 $v) + ' ' + (Paint $r $g $b $one.PadRight(8)) + (Paint 255 100 0 $v) + ' ' + $two.PadRight(8) + (Paint 255 100 0 $v)
}
function Write-Prompt {
  $width = $Host.UI.RawUI.WindowSize.Width
  $from = $width - $time.Length + 1
  Put ($e + '[1G' + $e + '[0J' + $left + $e + '[' + $from + 'G' + (Paint 230 200 40 $time) + $e + '[' + ($left.Length + 1) + 'G')
}
Put ('ROW 1' + $nl + 'ROW 2' + $nl + 'ROW 3' + $nl)
Put ((Frame ([string][char]0x250C) ([string][char]0x252C) ([string][char]0x2510)) + $nl)
Put ((Cells 'name' 'colour' 200 200 200) + $nl)
Put ((Frame ([string][char]0x251C) ([string][char]0x253C) ([string][char]0x2524)) + $nl)
Put ((Cells 'alpha' 'green' 0 200 120) + $nl)
Put ((Cells 'beta' 'blue' 80 120 255) + $nl)
Put ((Frame ([string][char]0x2514) ([string][char]0x2534) ([string][char]0x2518)) + $nl)
Write-Prompt
$seen = $Host.UI.RawUI.WindowSize.Width
while ($true) {
  Start-Sleep -Milliseconds 40
  $now = $Host.UI.RawUI.WindowSize.Width
  if ($now -ne $seen) { $seen = $now; Write-Prompt }
}
"#;

/// The sizes that the pane is given after the one it starts with: wider and taller, narrower and lower, wider than before, and the size it began at.
const SIZES: [(u16, u16); 4] = [(100, 30), (60, 20), (120, 40), (80, 24)];

fn powershell() -> String {
    system_program("WindowsPowerShell\\v1.0\\powershell.exe")
}

/// The stand-in on a console, and the screen that what it prints makes.
struct Pane {
    process: Process,
    handle: WinPtyHandle,
    screen: Screen,
    /// Everything that the console wrote, so that a failure can say whether a sequence reached the grid as one or as letters.
    raw: Vec<u8>,
}

impl Pane {
    fn start(cwd: &Path, columns: u16, rows: u16) -> Pane {
        let arguments: Vec<String> = ["-NoLogo", "-NoProfile", "-Command", STAND_IN].iter().map(|word| word.to_string()).collect();
        let (process, handle) = spawn(&powershell(), &arguments, Some(cwd), &environment(), columns, rows).expect("a console and a program on it");
        Pane { process, handle, screen: Screen::new(columns as usize, rows as usize, 5000), raw: Vec::new() }
    }

    /// The last of what the console wrote, with its escape sequences spelled out.
    fn said(&self) -> String {
        let tail = &self.raw[self.raw.len().saturating_sub(3000)..];
        String::from_utf8_lossy(tail).chars().map(|letter| match letter {
            '\u{1b}' => "<ESC>".to_string(),
            '\r' => "<CR>".to_string(),
            '\n' => "<LF>\n".to_string(),
            other => other.to_string(),
        }).collect()
    }

    /// Reads into the screen for as long as the console goes on saying something, up to `quiet` milliseconds apart.
    fn read_while_it_says_something(&mut self, quiet: i32) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        while Instant::now() < deadline {
            match self.handle.read_timeout(&mut buffer, quiet) {
                Some(0) | None => break,
                Some(count) => {
                    self.raw.extend_from_slice(&buffer[..count]);
                    self.screen.feed(&buffer[..count]);
                }
            }
        }
    }

    /// Reads until `done` is true of the screen, and a moment more for what was being painted when it became so.
    fn read_until(&mut self, what: &str, done: impl Fn(&Screen) -> bool) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        while !done(&self.screen) {
            assert!(Instant::now() < deadline, "no {what} on the screen in time:\n{}\nwhat the console wrote last:\n{}", self.screen.text(), self.said());
            match self.handle.read_timeout(&mut buffer, 200) {
                Some(0) => panic!("the console ended with no {what} on the screen:\n{}\nwhat the console wrote last:\n{}", self.screen.text(), self.said()),
                Some(count) => {
                    self.raw.extend_from_slice(&buffer[..count]);
                    self.screen.feed(&buffer[..count]);
                }
                None => {}
            }
        }
        self.read_while_it_says_something(400);
    }

    /// The pane is given another size in the order the server does it, the grid and then the console, and what is read is what the shell makes of it.
    fn resize(&mut self, columns: u16, rows: u16) {
        self.screen.resize(columns as usize, rows as usize);
        self.handle.resize(columns, rows).expect("the console is given its size");
        self.read_until("time at the right edge of the prompt's row", the_time_is_at_the_right_edge);
    }

    fn end(mut self) {
        self.handle.kill();
        let _ = ended_within(&mut self.process, Duration::from_secs(10));
    }
}

/// The prompt is where the shell left the cursor.
fn prompt_row(screen: &Screen) -> i32 {
    screen.term.grid().cursor.point.line.0
}

/// The row of the prompt begins with its left half, ends with its time, and is as wide as the screen: nothing but blanks is between them.
fn the_time_is_at_the_right_edge(screen: &Screen) -> bool {
    let row = screen.row(prompt_row(screen));
    let letters = row.chars().count();
    row.starts_with(PROMPT) && row.ends_with(TIME) && letters == screen.term.columns() && row[PROMPT.len()..row.len() - TIME.len()].trim().is_empty()
}

/// The rows of the screen itself, from its top to its bottom, with no history.
fn screen_rows(screen: &Screen) -> Vec<String> {
    (0..screen.term.screen_lines() as i32).map(|line| screen.row(line)).collect()
}

/// The rows of the screen that have `word`.
fn rows_with(screen: &Screen, word: &str) -> Vec<String> {
    screen_rows(screen).into_iter().filter(|row| row.contains(word)).collect()
}

/// The colour of the letters at `word`, which are all of one colour.
fn foreground_of(screen: &Screen, word: &str) -> Color {
    let (line, column) = screen.find(word).unwrap_or_else(|| panic!("{word} is not on the screen:\n{}", screen.text()));
    let first = screen.cell(line, column).fg;
    let last = screen.cell(line, column + word.chars().count() - 1).fg;
    assert_eq!(first, last, "{word} is of one colour from its first letter to its last");
    first
}

/// What the screen must be after the shell has written, at the size `columns` by `rows`.
fn assert_the_screen_is_right(pane: &Pane, columns: u16, rows: u16, when: &str) {
    let screen = &pane.screen;
    let seen = format!("{when}:\n{}\nwhat the console wrote last:\n{}", screen.text(), pane.said());
    assert_eq!((screen.term.columns(), screen.term.screen_lines()), (columns as usize, rows as usize), "the size of the grid, {seen}");
    // Nothing that was written is lost at the top or anywhere, and nothing is on the screen twice.
    let numbered: Vec<String> = screen_rows(screen).into_iter().filter(|row| row.trim().starts_with("ROW ")).map(|row| row.trim().to_string()).collect();
    assert_eq!(numbered, ["ROW 1", "ROW 2", "ROW 3"], "the numbered rows above the table, {seen}");
    let table: Vec<String> = screen_rows(screen).into_iter().filter(|row| row.contains(['\u{250C}', '\u{2502}', '\u{251C}', '\u{2514}'])).collect();
    let wanted = [
        "\u{250C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{252C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}",
        "\u{2502} name    \u{2502} colour  \u{2502}",
        "\u{251C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{253C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2524}",
        "\u{2502} alpha   \u{2502} green   \u{2502}",
        "\u{2502} beta    \u{2502} blue    \u{2502}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2534}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}",
    ];
    assert_eq!(table, wanted, "the table, {seen}");
    // The colours of 24 bits are in the cells that were written with them: the frame, a word of the table, the time.
    let rgb = |r, g, b| Color::Spec(Rgb { r, g, b });
    let (line, column) = screen.find("\u{250C}").expect("the table has its corner");
    assert_eq!(screen.cell(line, column).fg, rgb(255, 100, 0), "the colour of the frame, {seen}");
    assert_eq!(foreground_of(screen, "alpha"), rgb(0, 200, 120), "the colour of alpha, {seen}");
    assert_eq!(foreground_of(screen, "beta"), rgb(80, 120, 255), "the colour of beta, {seen}");
    // The prompt: its left half, its time at the right edge and no other time, the cursor where it waits for a key, and the time in its colour.
    assert!(the_time_is_at_the_right_edge(screen), "the time is not the last letters of the row of the prompt, {seen}");
    assert_eq!(rows_with(screen, TIME).len(), 1, "the time is on one row only, {seen}");
    assert_eq!(rows_with(screen, PROMPT).len(), 1, "the left half of the prompt is on one row only, {seen}");
    let line = prompt_row(screen);
    assert_eq!(screen.term.grid().cursor.point.column.0, PROMPT.len() + 1, "the cursor waits after the left half, {seen}");
    assert_eq!(screen.cell(line, columns as usize - TIME.len()).fg, rgb(230, 200, 40), "the colour of the time, {seen}");
}

#[test]
fn a_prompt_with_its_time_at_the_right_edge_and_a_table_in_true_colour_are_as_they_were_written_at_every_width_that_the_pane_is_given() {
    let scratch = Scratch::new("right-prompt");
    let cwd = scratch.create().to_path_buf();
    let mut pane = Pane::start(&cwd, 80, 24);
    pane.read_until("time at the right edge of the prompt's row", the_time_is_at_the_right_edge);
    assert_the_screen_is_right(&pane, 80, 24, "before any resize");
    for (columns, rows) in SIZES {
        pane.resize(columns, rows);
        assert_the_screen_is_right(&pane, columns, rows, &format!("at {columns}x{rows}"));
    }
    pane.end();
}
