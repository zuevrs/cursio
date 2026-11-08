//! What a pane shows of what its console gives, from a real shell on a real console: the grid after a resize (`ResizePseudoConsole`, and the lines that
//! had scrolled off the top of it), colours of 16, 256 and 24 bits, and Unicode (box drawing, wide characters, an emoji with a variation selector).
//! What the console reads from the shell is fed to a screen as a pane feeds its grid (`screen.rs`), and the assertions are on the cells of it.
//! How it looks in a window is not here: the pictures are owed to a person at the PC.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{cmd_exe, ended_within, environment, numbers, patience, system_program};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

/// A shell that is on a console, and the screen that what it prints makes.
struct Shell {
    process: Process,
    handle: WinPtyHandle,
    screen: Screen,
    sums: u32,
}

impl Shell {
    fn start(program: &str, arguments: &[&str], cwd: &Path, columns: u16, rows: u16) -> Shell {
        let arguments: Vec<String> = arguments.iter().map(|word| word.to_string()).collect();
        let (process, handle) = spawn(program, &arguments, Some(cwd), &environment(), columns, rows).expect("a console and a program on it");
        Shell { process, handle, screen: Screen::new(columns as usize, rows as usize, 5000), sums: 0 }
    }

    /// Reads for as long as the console says something, up to `quiet` milliseconds apart, and gives it to the screen.
    fn read_while_it_says_something(&mut self, quiet: i32) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        while Instant::now() < deadline {
            match self.handle.read_timeout(&mut buffer, quiet) {
                Some(0) | None => break,
                Some(count) => self.screen.feed(&buffer[..count]),
            }
        }
    }

    /// Reads into the screen until `done` is true of it, and a moment more for what was being painted when it became so.
    fn read_until(&mut self, what: &str, done: impl Fn(&Screen) -> bool) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        while !done(&self.screen) {
            assert!(Instant::now() < deadline, "no {what} on the screen in time:\n{}", self.screen.text());
            match self.handle.read_timeout(&mut buffer, 200) {
                Some(0) => {
                    assert!(done(&self.screen), "the console ended with no {what} on the screen:\n{}", self.screen.text());
                    break;
                }
                Some(count) => self.screen.feed(&buffer[..count]),
                None => {}
            }
        }
        self.read_while_it_says_something(250);
    }

    fn type_in(&mut self, line: &str) {
        let mut writer = &self.handle;
        writer.write_all(format!("{line}\r").as_bytes()).expect("the keys reach the console");
    }

    /// A shell that has taken everything typed before it and that has painted all that it was told to: a sum is typed that it answers with a row of its
    /// own, and the screen is read to that row. What the console sent before the answer is on the screen by then, a painting after a resize too.
    fn settle(&mut self, kind: Kind) {
        self.sums += 1;
        let answer = (7000 + self.sums).to_string();
        self.type_in(&kind.sum(self.sums));
        self.read_until(&format!("the row {answer}"), |screen| screen.text().lines().any(|row| row.trim() == answer));
    }

    /// Reads what the console says after its resize: the first of it is the screen painted again, and the painting is over when it has been quiet.
    fn wait_for_painting(&mut self) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        loop {
            assert!(Instant::now() < deadline, "the console did not paint its screen again:\n{}", self.screen.text());
            match self.handle.read_timeout(&mut buffer, 200) {
                Some(0) => panic!("the console ended while it was resized:\n{}", self.screen.text()),
                Some(count) => {
                    self.screen.feed(&buffer[..count]);
                    break;
                }
                None => {}
            }
        }
        self.read_while_it_says_something(400);
    }

    /// The pane is given another size, in the order the server does it: the grid, then the console, which paints the screen again. Nothing is typed
    /// until it has: the console takes the size when it reads the signal, and what a program prints before that is in the rows that it paints and the
    /// grid has not seen it (the echo of a key typed at once came before the painting, whose first row was the second of the grid's: the first was lost).
    fn resize(&mut self, kind: Kind, columns: u16, rows: u16) {
        self.screen.resize(columns as usize, rows as usize);
        self.handle.resize(columns, rows).expect("the console is given its size");
        self.wait_for_painting();
        self.settle(kind);
    }

    fn end(mut self) {
        self.handle.kill();
        let _ = ended_within(&mut self.process, Duration::from_secs(10));
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Cmd,
    PowerShell,
}

fn powershell() -> String {
    system_program("WindowsPowerShell\\v1.0\\powershell.exe")
}

impl Kind {
    fn shell(self, cwd: &Path, columns: u16, rows: u16) -> Shell {
        let mut shell = match self {
            Kind::Cmd => Shell::start(&cmd_exe(), &["/d", "/q", "/k"], cwd, columns, rows),
            Kind::PowerShell => Shell::start(&powershell(), &["-NoLogo", "-NoProfile"], cwd, columns, rows),
        };
        shell.settle(self);
        shell
    }

    /// A line that makes the shell print `7000 + n` as a row of its own.
    fn sum(self, n: u32) -> String {
        match self {
            Kind::Cmd => format!("set /a 7000+{n}"),
            Kind::PowerShell => format!("7000+{n}"),
        }
    }

    /// A line that makes the shell print `line 1` to `line N`, a line to a row.
    fn count(self, lines: u32) -> String {
        match self {
            Kind::Cmd => format!("for /l %i in (1,1,{lines}) do @echo line %i"),
            Kind::PowerShell => format!("1..{lines} | ForEach-Object {{ \"line $_\" }}"),
        }
    }

    /// A line that makes the program say how big its console is: `mode con` says it in a table of the language of the system, with the columns
    /// before the lines; PowerShell is asked, in words that are its own.
    fn size(self) -> &'static str {
        match self {
            Kind::Cmd => "mode con",
            Kind::PowerShell => "\"size {0}x{1}\" -f $Host.UI.RawUI.WindowSize.Width, $Host.UI.RawUI.WindowSize.Height",
        }
    }

    fn told(self, screen: &Screen, columns: u32, rows: u32) -> bool {
        let tail: String = screen.text().lines().rev().take(16).collect::<Vec<_>>().join(" ");
        match self {
            Kind::Cmd => numbers(&tail).windows(2).any(|pair| pair == [columns, rows]),
            Kind::PowerShell => tail.contains(&format!("size {columns}x{rows}")),
        }
    }
}

/// The numbers of the rows that say exactly `line N`, in the order they are in, from the oldest line of the history.
fn numbered(screen: &Screen) -> Vec<u32> {
    screen.text().lines().filter_map(|row| row.trim().strip_prefix("line ").and_then(|number| number.trim().parse().ok())).collect()
}

/// What is wrong with the numbers that were found, for a failure to say.
fn what_is_wrong(found: &[u32], of: u32) -> String {
    let missing: Vec<u32> = (1..=of).filter(|number| !found.contains(number)).collect();
    let twice: Vec<u32> = (1..=of).filter(|number| found.iter().filter(|found| *found == number).count() > 1).collect();
    format!("{} rows with a number; missing {missing:?}; more than once {twice:?}; in order {}", found.len(), found.windows(2).all(|pair| pair[0] < pair[1]))
}

#[test]
fn a_pane_given_more_rows_or_fewer_and_more_again_has_every_line_that_scrolled_off_once_and_in_order_and_its_program_is_told_the_size() {
    let scratch = Scratch::new("display-resize");
    let cwd = scratch.create().to_path_buf();
    for kind in [Kind::Cmd, Kind::PowerShell] {
        let mut shell = kind.shell(&cwd, 80, 24);
        shell.type_in(&kind.count(100));
        shell.settle(kind);
        let all: Vec<u32> = (1..=100).collect();
        assert_eq!(numbered(&shell.screen), all, "{kind:?} before any resize: {}", what_is_wrong(&numbered(&shell.screen), 100));
        assert!(shell.screen.term.history_size() > 0, "{kind:?}: the lines scrolled off the top of 24 rows");
        // The sizes of a window that is pulled larger, larger again, smaller, and larger.
        for (columns, rows) in [(100u16, 30u16), (120, 40), (60, 15), (100, 30)] {
            shell.resize(kind, columns, rows);
            let found = numbered(&shell.screen);
            assert_eq!(found, all, "{kind:?} at {columns}x{rows}: {}\n{}", what_is_wrong(&found, 100), shell.screen.text());
            assert_eq!((shell.screen.term.columns(), shell.screen.term.screen_lines()), (columns as usize, rows as usize));
        }
        shell.type_in(kind.size());
        shell.settle(kind);
        assert!(kind.told(&shell.screen, 100, 30), "{kind:?}: the program says another size than 100x30:\n{}", shell.screen.text());
        shell.end();
    }
}

fn colour_of(screen: &Screen, word: &str) -> (Color, Color, Flags) {
    let (line, column) = screen.find(word).unwrap_or_else(|| panic!("{word} is not on the screen:\n{}", screen.text()));
    let first = screen.cell(line, column);
    let last = screen.cell(line, column + word.len() - 1);
    assert_eq!((first.fg, first.bg, first.flags), (last.fg, last.bg, last.flags), "{word} is of one colour from its first letter to its last");
    // What follows is a blank that the program wrote after its reset. The console does not repeat a colour of the letters for a blank (it shows
    // none), so what is looked at is what a blank shows: the background, and a line under it.
    let after = screen.cell(line, column + word.len());
    assert_eq!(after.bg, Color::Named(NamedColor::Background), "what follows {word} has the background of a reset");
    assert!(!after.flags.contains(Flags::UNDERLINE), "what follows {word} has no line under it");
    (first.fg, first.bg, first.flags & (Flags::BOLD | Flags::UNDERLINE))
}

#[test]
fn colours_of_sixteen_and_two_hundred_and_fifty_six_and_twenty_four_bits_with_bold_and_underline_reach_the_cells_as_they_were_written() {
    let scratch = Scratch::new("display-colour");
    let cwd = scratch.create().to_path_buf();
    // A program that writes escape sequences (PowerShell does it with the byte of the escape that a string of it has no letter for).
    let script = "$e=[string][char]27; [Console]::Out.Write($e+'[31mRED'+$e+'[0m '+$e+'[92mLIGHT'+$e+'[0m '+$e+'[38;5;208mORANGE'+$e+'[0m '\
        +$e+'[38;2;10;20;30mTRUE'+$e+'[0m '+$e+'[44mBLUEBG'+$e+'[0m '+$e+'[48;5;22mGREENBG'+$e+'[0m '+$e+'[48;2;1;2;3mRGBBG'+$e+'[0m '\
        +$e+'[1;4mBOLDUL'+$e+'[0m DONE')";
    let mut shell = Shell::start(&powershell(), &["-NoLogo", "-NoProfile", "-Command", script], &cwd, 100, 30);
    shell.read_until("DONE", |screen| screen.find("DONE").is_some());
    let screen = &shell.screen;
    let (default_fg, default_bg) = (Color::Named(NamedColor::Foreground), Color::Named(NamedColor::Background));
    let none = Flags::empty();
    assert_eq!(colour_of(screen, "RED"), (Color::Named(NamedColor::Red), default_bg, none), "SGR 31");
    assert_eq!(colour_of(screen, "LIGHT"), (Color::Named(NamedColor::BrightGreen), default_bg, none), "SGR 92");
    assert_eq!(colour_of(screen, "ORANGE"), (Color::Indexed(208), default_bg, none), "SGR 38;5;208");
    assert_eq!(colour_of(screen, "TRUE"), (Color::Spec(Rgb { r: 10, g: 20, b: 30 }), default_bg, none), "SGR 38;2;10;20;30");
    assert_eq!(colour_of(screen, "BLUEBG"), (default_fg, Color::Named(NamedColor::Blue), none), "SGR 44");
    assert_eq!(colour_of(screen, "GREENBG"), (default_fg, Color::Indexed(22), none), "SGR 48;5;22");
    assert_eq!(colour_of(screen, "RGBBG"), (default_fg, Color::Spec(Rgb { r: 1, g: 2, b: 3 }), none), "SGR 48;2;1;2;3");
    assert_eq!(colour_of(screen, "BOLDUL"), (default_fg, default_bg, Flags::BOLD | Flags::UNDERLINE), "SGR 1;4");
    shell.end();
}

#[test]
fn box_drawing_wide_characters_an_emoji_with_a_variation_selector_and_a_combining_mark_reach_the_cells_as_the_grid_lays_them_out() {
    let scratch = Scratch::new("display-unicode");
    let cwd = scratch.create().to_path_buf();
    // Written with `Write-Host`, which gives the console UTF-16: `[Console]::Out` encodes with the code page of the console first (866 here, where
    // a Japanese letter is a `?`), which is a thing of the program and not of the console.
    let script = "Write-Host ('' + [char]0x250C + [char]0x2500 + [char]0x2510 + [char]0x2502 + [char]0x2514 + [char]0x2518 + ' ' \
        + [char]0x65E5 + [char]0x672C + [char]0x8A9E + ' ' + [char]::ConvertFromUtf32(0x1F600) + ' ' + [char]0x2764 + [char]0xFE0F + ' ' \
        + [char]0x2764 + ' ' + [char]0x0065 + [char]0x0301 + ' END')";
    let mut shell = Shell::start(&powershell(), &["-NoLogo", "-NoProfile", "-Command", script], &cwd, 100, 30);
    shell.read_until("END", |screen| screen.find("END").is_some());
    let screen = &shell.screen;
    let (line, start) = screen.find("\u{250C}").unwrap_or_else(|| panic!("no box on the screen:\n{}", screen.text()));
    let at = |offset: usize| screen.cell(line, start + offset);
    let rest: String = (0..6).map(|offset| at(offset).c).collect();
    assert_eq!(rest, "\u{250C}\u{2500}\u{2510}\u{2502}\u{2514}\u{2518}", "box drawing takes a cell each");
    assert!((0..6).all(|offset| !at(offset).flags.intersects(Flags::WIDE_CHAR | Flags::WIDE_CHAR_SPACER)));
    // Three letters of two cells each: the letter, then the spacer that the grid puts after it.
    for (offset, letter) in [(7, '\u{65E5}'), (9, '\u{672C}'), (11, '\u{8A9E}')] {
        assert_eq!(at(offset).c, letter, "the letter at {offset}");
        assert!(at(offset).flags.contains(Flags::WIDE_CHAR), "{letter} is wide");
        assert!(at(offset + 1).flags.contains(Flags::WIDE_CHAR_SPACER), "{letter} has its spacer");
    }
    // An emoji of its own is two cells.
    assert_eq!(at(14).c, '\u{1F600}');
    assert!(at(14).flags.contains(Flags::WIDE_CHAR) && at(15).flags.contains(Flags::WIDE_CHAR_SPACER), "the emoji is wide");
    // A heart with the variation selector that asks for the emoji is the heart in one cell and the selector kept with it: how many cells the
    // picture of it takes is for a person to look at, in a window.
    assert_eq!(at(17).c, '\u{2764}');
    assert_eq!(at(17).zerowidth(), Some(&['\u{FE0F}'][..]), "the selector is kept with its heart");
    assert!(!at(17).flags.intersects(Flags::WIDE_CHAR | Flags::WIDE_CHAR_SPACER) && at(18).c == ' ', "a heart and its selector take one cell");
    assert_eq!((at(19).c, at(19).zerowidth()), ('\u{2764}', None), "a heart alone");
    // A letter and the mark that goes over it are one cell.
    assert_eq!(at(21).c, 'e');
    assert_eq!(at(21).zerowidth(), Some(&['\u{301}'][..]), "the mark is kept with its letter");
    assert_eq!(screen.find("END"), Some((line, start + 23)), "what follows is where the widths put it");
    shell.end();
}
