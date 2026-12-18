//! Streams made up like the ones a pane on Windows is given, and played back with no console and no window: what ConPTY and the shells on it print (the console's own opening, the banner of a
//! Russian Windows, prompts in a folder with a blank and Cyrillic letters in its name, colours, long lines that wrap, a lone `CR` and a lone `LF`, links that a program marks), once as one read, then
//! cut in two at every byte, then in reads of every small size, then in reads cut at random. A pipe gives what it holds when it is read, and that ends wherever it ends; what the pane shows
//! must not depend on it. The oracle is the WHOLE state that a terminal keeps of a stream (every cell with its colours, flags, marks and link, the cursor, the modes, what the scanner kept of the
//! folder and the commands, and what the emulator told) and not its text alone, so that a link that is lost, a wrap that is not marked or a colour that is dropped at a cut is a difference.
//! What the pane should show is asserted as well, so that "the same wherever it is cut" is never "the same and wrong". Nothing here is a capture of a person's session, and the folders are names
//! that no machine has. The emulator is fed as the window and the server both feed it (`osc::advance`).

use crate::marks;
use crate::osc::{self, Taps};
use crate::testkit::mutate::{self, Rng};
use crate::testkit::term::Size;
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, StdSyncHandler};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

const SEED: u64 = 0x5774_1217;

/// The folder of a person's project on a Russian Windows, with a blank and Cyrillic letters in it, and one below it that has a blank too.
pub(crate) const FOLDER: &str = "C:\\Users\\Иван Петров\\Мои проекты";
pub(crate) const FOLDER_BELOW: &str = "C:\\Users\\Иван Петров\\Мои проекты\\api server";

/// What the emulator says to whoever listens: the window, or the server.
#[derive(Clone, Default)]
pub(crate) struct Said(Arc<Mutex<Vec<PtyEvent>>>);

impl EventListener for Said {
    fn send_event(&self, event: PtyEvent) {
        self.0.lock().unwrap().push(event);
    }
}

/// A pane as the window and the server both keep one: the emulator, the parser that feeds it and the scanner of what the emulator does not act on (marks, the folder), all given the bytes
/// through `osc::advance`.
pub(crate) struct Pane {
    pub(crate) term: Term<Said>,
    pub(crate) parser: Processor<StdSyncHandler>,
    pub(crate) taps: Taps,
    pub(crate) said: Said,
}

impl Pane {
    pub(crate) fn new(columns: usize, lines: usize, scrollback: usize) -> Pane {
        let said = Said::default();
        let term = Term::new(osc::emulator(scrollback, Osc52::CopyPaste), &Size(columns, lines), said.clone());
        let mut taps = Taps::default();
        // The same time on every run: a mark carries it.
        taps.now = Some(1_000);
        Pane { term, parser: Processor::new(), taps, said }
    }

    /// One read of the pipe.
    pub(crate) fn read(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, Some(&self.said), bytes);
    }

    /// A row as the pane shows it (`line` is a line of the grid: 0 is the first row of the live screen, and the history above it is negative).
    pub(crate) fn row(&self, line: i32) -> String {
        crate::snapshot::row_text_of(self.term.grid(), line)
    }

    /// Every row from the oldest the history has to the last of the screen.
    pub(crate) fn text(&self) -> String {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).map(|line| self.row(line)).collect::<Vec<_>>().join("\n")
    }

    /// Where the first letter of `needle` is in each row that holds it, oldest first: the line of the grid and the column (a row of narrow letters, where a letter is a cell).
    pub(crate) fn finds(&self, needle: &str) -> Vec<(i32, usize)> {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0)
            .filter_map(|line| {
                let row = self.row(line);
                row.find(needle).map(|byte| (line, row[..byte].chars().count()))
            })
            .collect()
    }

    /// The first of `finds`; the pane has it.
    pub(crate) fn find(&self, needle: &str) -> (i32, usize) {
        *self.finds(needle).first().unwrap_or_else(|| panic!("{needle:?} is on no row of\n{}", self.text()))
    }

    /// What the emulator told that a window or a server acts on.
    fn told(&self) -> Vec<String> {
        let events = self.said.0.lock().unwrap();
        events
            .iter()
            .filter(|event| matches!(event, PtyEvent::Title(_) | PtyEvent::ResetTitle | PtyEvent::PtyWrite(_) | PtyEvent::ClipboardStore(..) | PtyEvent::Bell))
            .map(|event| format!("{event:?}"))
            .collect()
    }

    /// The links on the rows: for each row, each run of cells that carry one link, as the row's line, the letters of the run and the address. A run that goes on in the next row is two.
    pub(crate) fn link_runs(&self) -> Vec<(i32, String, String)> {
        let grid = self.term.grid();
        let spacers = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        let mut runs = Vec::new();
        for line in grid.topmost_line().0..=grid.bottommost_line().0 {
            // The name and the address of the link that the run is of, and the letters of the run so far.
            let mut open: Option<(String, String, String)> = None;
            for column in 0..grid.columns() {
                let cell = &grid[Line(line)][Column(column)];
                let link = cell.hyperlink().map(|link| (link.id().to_string(), link.uri().to_string()));
                let goes_on = matches!((&open, &link), (Some((id, uri, _)), Some((next_id, next_uri))) if id == next_id && uri == next_uri);
                if !goes_on && let Some((_, uri, text)) = open.take() {
                    runs.push((line, text, uri));
                }
                let Some((id, uri)) = link else { continue };
                let (_, _, text) = open.get_or_insert((id, uri, String::new()));
                if !cell.flags.intersects(spacers) {
                    text.push(cell.c);
                    if let Some(marks) = cell.zerowidth() {
                        text.extend(marks.iter());
                    }
                }
            }
            if let Some((_, uri, text)) = open {
                runs.push((line, text, uri));
            }
        }
        runs
    }

    /// Everything that a stream left in the pane, as text to compare: each row of the history and the screen as runs of cells that look alike (the colours, the flags, the link, which are
    /// written where a cell is not plain), the cursor, the modes, the folder and the commands that the scanner kept, the marks, and what the emulator told.
    pub(crate) fn picture(&self) -> String {
        let grid = self.term.grid();
        let mut links: Vec<(String, String)> = Vec::new();
        let mut out = String::new();
        for line in grid.topmost_line().0..=grid.bottommost_line().0 {
            let mut runs: Vec<(String, String)> = Vec::new();
            for column in 0..grid.columns() {
                let cell = &grid[Line(line)][Column(column)];
                let look = look_of(cell, &mut links);
                let mut shown = String::new();
                shown.push(cell.c);
                if let Some(marks) = cell.zerowidth() {
                    shown.extend(marks.iter());
                }
                match runs.last_mut() {
                    Some((last, text)) if *last == look => text.push_str(&shown),
                    _ => runs.push((look, shown)),
                }
            }
            if let Some((look, text)) = runs.last_mut()
                && look.is_empty()
            {
                text.truncate(text.trim_end_matches(' ').len());
            }
            runs.retain(|(look, text)| !(look.is_empty() && text.is_empty()));
            let row: String = runs.iter().map(|(look, text)| if look.is_empty() { text.clone() } else { format!("‹{look}|{text}›") }).collect();
            let _ = writeln!(out, "{line:>5} {row}");
        }
        let cursor = grid.cursor.point;
        let _ = writeln!(out, "cursor {},{} wrap_next={} history={} offset={}", cursor.line.0, cursor.column.0, grid.cursor.input_needs_wrap, grid.history_size(), grid.display_offset());
        let _ = writeln!(out, "template {}", look_of(&grid.cursor.template, &mut links));
        let _ = writeln!(out, "mode {:?}", self.term.mode());
        let _ = writeln!(out, "folder {:?} started {} finished {:?}", self.taps.cwd, self.taps.started, self.taps.finished);
        let _ = writeln!(out, "marks {:?}", marks::marks(&self.term));
        let _ = writeln!(out, "told {:?}", self.told());
        out
    }
}

/// What a cell looks like when it is not plain: its colours, its flags, its underline colour and its link (as the number of the link in the order they are met, so that two runs of the stream
/// agree on it, with its address and the name it was given when it was given one).
fn look_of(cell: &Cell, links: &mut Vec<(String, String)>) -> String {
    let mut look = String::new();
    if cell.fg != Color::Named(NamedColor::Foreground) {
        let _ = write!(look, "fg={:?} ", cell.fg);
    }
    if cell.bg != Color::Named(NamedColor::Background) {
        let _ = write!(look, "bg={:?} ", cell.bg);
    }
    if !cell.flags.is_empty() {
        let _ = write!(look, "{:?} ", cell.flags);
    }
    if let Some(color) = cell.underline_color() {
        let _ = write!(look, "ul={color:?} ");
    }
    if let Some(link) = cell.hyperlink() {
        let key = (link.id().to_string(), link.uri().to_string());
        let number = match links.iter().position(|known| *known == key) {
            Some(number) => number,
            None => {
                links.push(key);
                links.len() - 1
            }
        };
        let _ = write!(look, "link#{number}={} ", link.uri());
        if !link.id().ends_with("_alacritty") {
            let _ = write!(look, "id={} ", link.id());
        }
    }
    look
}

/// A stream that a pane was given, as a pipe would have given it, and what it makes of a pane of its size.
pub(crate) struct Recording {
    pub(crate) name: &'static str,
    pub(crate) columns: usize,
    pub(crate) lines: usize,
    pub(crate) scrollback: usize,
    pub(crate) bytes: Vec<u8>,
}

impl Recording {
    /// The pane that is given the stream in these reads.
    pub(crate) fn replay(&self, reads: &[&[u8]]) -> Pane {
        let mut pane = Pane::new(self.columns, self.lines, self.scrollback);
        for read in reads {
            pane.read(read);
        }
        pane
    }
}

/// What a console of Windows and a Russian `cmd` print: the opening of ConPTY (it asks where the cursor is, hides it, clears, homes it and says its title), the banner, a prompt in a folder with a
/// blank and Cyrillic letters in its name, a listing of it in the words of the system, and the prompt again.
pub(crate) fn cmd_session() -> Recording {
    let text = concat!(
        "\x1b[?9001h\x1b[?1004h\x1b[6n\x1b[?25l\x1b[2J\x1b[m\x1b[H\x1b]0;C:\\WINDOWS\\system32\\cmd.exe\x07\x1b[?25h",
        "Microsoft Windows [Version 10.0.26200.1]\r\n",
        "(c) Корпорация Майкрософт (Microsoft Corporation). Все права защищены.\r\n",
        "\r\n",
        "C:\\Users\\Иван Петров>dir\r\n",
        " Том в устройстве C имеет метку Система\r\n",
        " Серийный номер тома: 1A2B-3C4D\r\n",
        "\r\n",
        " Содержимое папки C:\\Users\\Иван Петров\r\n",
        "\r\n",
        "17.12.2026  18:03    <DIR>          .\r\n",
        "17.12.2026  18:03    <DIR>          ..\r\n",
        "17.12.2026  18:05    <DIR>          Документы\r\n",
        "17.12.2026  18:07                12 заметки на завтра.txt\r\n",
        "               1 файлов             12 байт\r\n",
        "               3 папок  100 000 000 000 байт свободно\r\n",
        "\r\n",
        "C:\\Users\\Иван Петров>",
    );
    Recording { name: "cmd", columns: 80, lines: 24, scrollback: 200, bytes: text.as_bytes().to_vec() }
}

/// The rows that `cmd_session` makes.
pub(crate) const CMD_ROWS: [&str; 7] = [
    "Microsoft Windows [Version 10.0.26200.1]",
    "(c) Корпорация Майкрософт (Microsoft Corporation). Все права защищены.",
    "C:\\Users\\Иван Петров>dir",
    " Том в устройстве C имеет метку Система",
    " Содержимое папки C:\\Users\\Иван Петров",
    "17.12.2026  18:07                12 заметки на завтра.txt",
    "C:\\Users\\Иван Петров>",
];

/// A prompt of PowerShell with the marks of a shell with integration (the folder, the beginning and the end of the prompt) and its colours.
pub(crate) fn prompt(folder: &str) -> String {
    format!("\x1b]9;9;\"{folder}\"\x07\x1b]133;A\x07\x1b[32mPS \x1b[36m{folder}\x1b[m> \x1b]133;B\x07")
}

/// What PowerShell prints behind ConPTY: a prompt in a folder with a blank and Cyrillic in its name, a command whose output is in Russian and ends with a failure, the prompt again, a `cd` into a
/// folder that has a blank in its name, and the prompt there.
pub(crate) fn powershell_session() -> Recording {
    let mut text = String::new();
    text.push_str("\x1b[?25l\x1b[2J\x1b[m\x1b[H\x1b]0;Windows PowerShell\x07\x1b[?25h\x1b[6n");
    text.push_str(&prompt(FOLDER));
    text.push_str("git status\r\n\x1b]133;C\x07");
    text.push_str("On branch main\r\nИзменения, которые не в индексе:\r\n        \x1b[31mизменено:   src\\main.rs\x1b[m\r\n");
    text.push_str("\x1b]133;D;1\x07");
    text.push_str(&prompt(FOLDER));
    text.push_str("cd \"api server\"\r\n\x1b]133;C\x07\x1b]133;D;0\x07");
    text.push_str(&prompt(FOLDER_BELOW));
    Recording { name: "powershell", columns: 100, lines: 14, scrollback: 100, bytes: text.into_bytes() }
}

/// What a program prints of lines that are longer than the pane, of line ends of every kind, of letters that are wide or are made of two parts, at the edge of the pane.
pub(crate) fn wrapped_session() -> Recording {
    let mut text = String::new();
    text.push_str("echo long\r\n");
    text.push_str(&LONG.repeat(3));
    text.push_str("\r\n");
    text.push_str("line without a CR\nnext after a lone LF\r\n");
    text.push_str("progress  10%\rprogress  55%\rprogress 100%\x1b[K\r\n");
    text.push_str("overwrite me\rdone\x1b[K\r\n");
    text.push_str(&"x".repeat(59));
    text.push_str("日本語\r\n");
    text.push_str("😀 and e\u{301} and и\u{306}\r\n");
    text.push_str("tail\r\n");
    Recording { name: "wrapped", columns: 60, lines: 8, scrollback: 50, bytes: text.into_bytes() }
}

/// A line of 55 letters that is said three times in `wrapped_session`.
const LONG: &str = "Съешь ещё этих мягких французских булок, да выпей чаю. ";

/// What a program prints of colours and of moving about: true colour, 256 colours, the forms with colons, the line-drawing set, a column, an erase, a save and a restore of the cursor, and the
/// questions that a console asks (where the cursor is, what the terminal is).
pub(crate) fn colours_session() -> Recording {
    let text = concat!(
        "\x1b[38;2;197;15;31mred\x1b[39m \x1b[48;5;21mblue\x1b[49m \x1b[1;4;7mstrong\x1b[0m\r\n",
        "\x1b[38:2::1:2:3mcolon\x1b[m \x1b[4:3mcurly\x1b[24m \x1b[58;2;255;0;0mred-underline\x1b[59m\r\n",
        "\x1b(0lqqqqk\x1b(B\r\n",
        "\x1b[10Gat ten\r\n",
        "abcdef\x1b[3D\x1b[KXY\r\n",
        "pos\x1b7\x1b[10;1Hjump\x1b8 back\r\n",
        "\x1b[6n\x1b[c\x1b[>c\x1b[5n",
    );
    Recording { name: "colours", columns: 80, lines: 10, scrollback: 20, bytes: text.as_bytes().to_vec() }
}

pub(crate) const LINK_A: &str = "https://example.com/a?b=1";
pub(crate) const LINK_B: &str = "https://пример.рф/страница";
pub(crate) const LINK_C: &str = "file:///C:/Users/%D0%98%D0%B2%D0%B0%D0%BD%20%D0%9F/notes%20today.txt";
pub(crate) const LINK_D: &str = "https://example.com/long";
pub(crate) const LINK_E: &str = "https://example.com/open";
/// The words of the link that goes over two rows of `links_session`.
pub(crate) const LABEL: &str = "a long visible label that wraps over more than one row of this narrow screen";

/// What a program prints of links (`OSC 8`): ended by a bell and by a string terminator, with a name and with none, in Cyrillic, to a file, over two rows, one that a line end does not end, and an
/// address that is only written.
pub(crate) fn links_session() -> Recording {
    let text = format!(
        "see \x1b]8;;{LINK_A}\x07link one\x1b]8;;\x07 and \x1b]8;id=x1;{LINK_B}\x1b\\Кириллица\x1b]8;;\x1b\\ then\r\n\
         \x1b]8;;{LINK_C}\x1b\\notes today.txt\x1b]8;;\x1b\\\r\n\
         \x1b]8;;{LINK_D}\x1b\\{LABEL}\x1b]8;;\x1b\\ after\r\n\
         plain https://written.example/out.html text\r\n\
         \x1b]8;;{LINK_E}\x1b\\open until newline\r\nstill inside\x1b]8;;\x1b\\ outside\r\n"
    );
    Recording { name: "links", columns: 60, lines: 10, scrollback: 20, bytes: text.into_bytes() }
}

pub(crate) fn recordings() -> Vec<Recording> {
    vec![cmd_session(), powershell_session(), wrapped_session(), colours_session(), links_session()]
}

/// Says where two pictures differ, which is a line of them.
fn same(want: &str, got: &str, how: &str) {
    if want == got {
        return;
    }
    let at = want.lines().zip(got.lines()).position(|(a, b)| a != b).unwrap_or(want.lines().count().min(got.lines().count()));
    panic!("{how}: the pane differs at line {at} of its picture\n whole: {:?}\n  cut: {:?}", want.lines().nth(at), got.lines().nth(at));
}

fn lengths(reads: &[&[u8]]) -> Vec<usize> {
    reads.iter().map(|read| read.len()).collect()
}

#[test]
fn each_session_shows_what_it_means_to_show() {
    for recording in recordings() {
        let pane = recording.replay(&[&recording.bytes]);
        let text = pane.text();
        let rows: Vec<&str> = text.lines().collect();
        let name = recording.name;
        let has = |row: &str| assert!(rows.contains(&row), "{name}: the row {row:?} is not among {rows:?}");
        match name {
            "cmd" => {
                for row in CMD_ROWS {
                    has(row);
                }
                assert!(pane.told().iter().any(|told| told.contains("cmd.exe")), "{name}: the title of the console was not told: {:?}", pane.told());
            }
            "powershell" => {
                has(&format!("PS {FOLDER}> git status"));
                has("Изменения, которые не в индексе:");
                has("        изменено:   src\\main.rs");
                has(&format!("PS {FOLDER}> cd \"api server\""));
                has(&format!("PS {FOLDER_BELOW}>"));
                assert_eq!(pane.taps.cwd.as_deref(), Some(FOLDER_BELOW), "the folder that the shell said last");
                let marks = marks::marks(&pane.term);
                let folders: Vec<Option<&str>> = marks.iter().map(|mark| mark.cwd.as_deref()).collect();
                assert_eq!(folders, [Some(FOLDER), Some(FOLDER), Some(FOLDER_BELOW)], "each prompt is marked with the folder it was in");
                let exits: Vec<Option<i32>> = pane.taps.finished.iter().map(|done| done.exit).collect();
                assert_eq!(exits, [Some(1), Some(0)]);
            }
            "wrapped" => {
                let chars: Vec<char> = LONG.repeat(3).chars().collect();
                has("echo long");
                for part in chars.chunks(60) {
                    has(part.iter().collect::<String>().trim_end());
                }
                // A line feed alone leaves the column where it was: the 17 letters of the line before it.
                has("line without a CR");
                has(&format!("{}next after a lone LF", " ".repeat(17)));
                has("progress 100%");
                has("done");
                has(&"x".repeat(59));
                has("日本語");
                has("😀 and e\u{301} and и\u{306}");
                has("tail");
            }
            "colours" => {
                has("red blue strong");
                has("colon curly red-underline");
                has("┌────┐");
                has(&format!("{}at ten", " ".repeat(9)));
                has("abcXY");
                has("pos back");
                has("jump");
                // What the console asked is answered, the place of the cursor first.
                let told = pane.told();
                assert!(told.len() >= 3 && told[0].contains('R'), "{told:?}");
            }
            "links" => {
                let label: Vec<char> = LABEL.chars().collect();
                let (first, second) = (label[..60].iter().collect::<String>(), label[60..].iter().collect::<String>());
                let runs = pane.link_runs();
                let want = vec![
                    (0, "link one".to_string(), LINK_A.to_string()),
                    (0, "Кириллица".to_string(), LINK_B.to_string()),
                    (1, "notes today.txt".to_string(), LINK_C.to_string()),
                    (2, first, LINK_D.to_string()),
                    (3, second, LINK_D.to_string()),
                    (5, "open until newline".to_string(), LINK_E.to_string()),
                    (6, "still inside".to_string(), LINK_E.to_string()),
                ];
                assert_eq!(runs, want);
                assert!(pane.term.grid().cursor.template.hyperlink().is_none(), "the last link was closed, and the next letter is not in it");
            }
            other => panic!("a session that is not asserted: {other}"),
        }
    }
}

#[test]
fn a_recorded_session_is_one_screen_wherever_the_reads_end() {
    for recording in recordings() {
        let bytes = &recording.bytes[..];
        let want = recording.replay(&[bytes]).picture();
        let name = recording.name;
        for at in 0..=bytes.len() {
            same(&want, &recording.replay(&[&bytes[..at], &bytes[at..]]).picture(), &format!("{name}: two reads, the first of {at} bytes"));
        }
        for size in [1, 2, 3, 4, 5, 7, 13, 64, 500] {
            let reads: Vec<&[u8]> = bytes.chunks(size).collect();
            same(&want, &recording.replay(&reads).picture(), &format!("{name}: reads of {size} bytes"));
        }
        let mut rng = Rng::new(SEED ^ bytes.len() as u64);
        for round in 0..100 {
            let reads = mutate::pieces(&mut rng, bytes);
            same(&want, &recording.replay(&reads).picture(), &format!("{name}: random reads, round {round}, of {:?} bytes", lengths(&reads)));
        }
    }
}

#[test]
fn cyrillic_is_drawn_whole_wherever_two_reads_end() {
    // A letter of two bytes is cut, and the one after it and the one after that: every cut in two and every pair of cuts. Words with blanks, capitals, the letter that 866 and 1251 keep in another place, a
    // letter made of two parts, and a name of a file.
    for phrase in ["Привет, мир!", "Ёжик в тумане", "ПРИВЕТ МИР 123", "й и\u{306} йод", "Файл.txt: не удается"] {
        let bytes = phrase.as_bytes();
        let read = |reads: &[&[u8]]| {
            let mut pane = Pane::new(40, 4, 10);
            for read in reads {
                pane.read(read);
            }
            pane
        };
        let whole = read(&[bytes]);
        assert_eq!(whole.row(0), phrase, "the whole of it is drawn");
        let want = whole.picture();
        for first in 0..=bytes.len() {
            same(&want, &read(&[&bytes[..first], &bytes[first..]]).picture(), &format!("{phrase:?} cut at {first}"));
            for second in first..=bytes.len() {
                same(&want, &read(&[&bytes[..first], &bytes[first..second], &bytes[second..]]).picture(), &format!("{phrase:?} cut at {first} and {second}"));
            }
        }
    }
}

#[test]
fn a_line_end_of_every_kind_makes_the_same_rows_wherever_the_reads_end() {
    // What a program prints at the end of a line, and what it makes: a console says `CR LF`; a program of Unix says `LF` and leaves the column where it was; `CR` alone goes back and writes over.
    let table: [(&str, &[&str]); 8] = [
        ("ab\r\ncd", &["ab", "cd"]),
        ("ab\ncd", &["ab", "  cd"]),
        ("ab\rcd", &["cd"]),
        ("abc\r\r\ndef", &["abc", "def"]),
        ("ab\n\rcd", &["ab", "cd"]),
        ("one\r\n\r\n\r\nfour", &["one", "", "", "four"]),
        ("progress  10%\rprogress  55%\rprogress 100%\x1b[K\r\nnext", &["progress 100%", "next"]),
        ("привет\r\nмир\n\rещё\r", &["привет", "мир", "ещё"]),
    ];
    for (stream, rows) in table {
        let bytes = stream.as_bytes();
        let read = |reads: &[&[u8]]| {
            let mut pane = Pane::new(30, 6, 10);
            for read in reads {
                pane.read(read);
            }
            pane
        };
        let whole = read(&[bytes]);
        for (line, row) in rows.iter().enumerate() {
            assert_eq!(&whole.row(line as i32), row, "{stream:?}: row {line}");
        }
        let want = whole.picture();
        for at in 0..=bytes.len() {
            same(&want, &read(&[&bytes[..at], &bytes[at..]]).picture(), &format!("{stream:?} cut at {at}"));
        }
        let singly: Vec<&[u8]> = bytes.chunks(1).collect();
        same(&want, &read(&singly).picture(), &format!("{stream:?} a byte at a time"));
    }
}

#[test]
fn rows_of_one_long_line_say_that_they_wrap_and_the_line_after_it_does_not() {
    let recording = wrapped_session();
    let bytes = &recording.bytes[..];
    for reads in [vec![bytes], bytes.chunks(1).collect(), bytes.chunks(7).collect()] {
        let pane = recording.replay(&reads);
        let grid = pane.term.grid();
        let last = grid.columns() - 1;
        // The rows of the history and of the screen, from the first that the echo is in.
        let lines = grid.topmost_line().0..=grid.bottommost_line().0;
        let echo = lines.clone().find(|&line| pane.row(line) == "echo long").expect("the echo is still in the rows");
        let flag = |line: i32, wanted: Flags| grid[Line(line)][Column(last)].flags.contains(wanted);
        assert!(flag(echo + 1, Flags::WRAPLINE) && flag(echo + 2, Flags::WRAPLINE), "the first two rows of the line wrap into the next");
        assert!(!flag(echo + 3, Flags::WRAPLINE), "the row that the line ends in does not");
        assert!(!flag(echo, Flags::WRAPLINE) && !flag(echo + 4, Flags::WRAPLINE), "the rows before and after the line are lines of their own");
        // A wide letter that does not fit in the last cell of a row goes to the next, and the cell it leaves is marked, so that the line is read without it.
        let wide = lines.clone().find(|&line| pane.row(line) == "日本語").expect("the wide letters are still in the rows");
        assert!(flag(wide - 1, Flags::LEADING_WIDE_CHAR_SPACER | Flags::WRAPLINE), "the row before the wide letters wraps, with its last cell left blank on purpose");
        assert_eq!(pane.row(wide - 1), "x".repeat(59));
    }
}

#[test]
fn a_link_that_the_program_marks_covers_the_same_cells_wherever_its_sequences_are_cut() {
    // The sequence of a link is `ESC ] 8 ; params ; address` and its end, a bell or `ESC \`: a read may end between any two of its bytes, and the link is opened where it ends. Every cut in two, and every
    // pair of cuts within a few bytes of each other (the letters of the address are of two bytes, and the end is two).
    let recording = links_session();
    let bytes = &recording.bytes[..];
    let want = recording.replay(&[bytes]).link_runs();
    assert_eq!(want.len(), 7, "{want:?}");
    for at in 0..=bytes.len() {
        assert_eq!(recording.replay(&[&bytes[..at], &bytes[at..]]).link_runs(), want, "cut at {at}");
        for second in at..=(at + 5).min(bytes.len()) {
            assert_eq!(recording.replay(&[&bytes[..at], &bytes[at..second], &bytes[second..]]).link_runs(), want, "cut at {at} and {second}");
        }
    }
}

#[test]
fn what_runs_out_of_the_history_takes_its_links_and_its_marks_with_it() {
    // A pane of six rows that keeps twenty above them, given two hundred prompts in two folders of a person (one after the other), each with its link: when the oldest go, each row that is left has
    // the link and the mark that were its own, and none of the rows has one that was a row's that went.
    let mut pane = Pane::new(60, 6, 20);
    let folders = [FOLDER, FOLDER_BELOW];
    for number in 0..200 {
        let folder = folders[number % 2];
        let mut text = prompt(folder);
        text.push_str(&format!("run {number:04}\r\n\x1b]133;C\x07\x1b]8;;https://example.invalid/{number}\x1b\\output {number:04}\x1b]8;;\x1b\\\r\n\x1b]133;D;0\x07"));
        pane.read(text.as_bytes());
    }
    let grid = pane.term.grid();
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    assert_eq!((top.0, bottom.0), (-20, 5), "the history is what it was allowed");
    let mut seen_rows = 0;
    // A mark of a prompt is a link of a made-up kind on the first cell of its row (`marks`), and is not one of the links of the output.
    for (line, text, uri) in pane.link_runs().into_iter().filter(|(_, _, uri)| !uri.starts_with("cursio-mark:")) {
        let number: usize = text.trim_start_matches("output ").parse().unwrap_or_else(|_| panic!("a link on {line} that is on no output: {text:?}"));
        assert_eq!(uri, format!("https://example.invalid/{number}"), "row {line} holds the output {number:04} and the address of another");
        assert_eq!(pane.row(line), format!("output {number:04}"), "the link is on the row of its own letters");
        seen_rows += 1;
    }
    assert!(seen_rows >= 10, "{seen_rows} rows with their links are left");
    let found = marks::marks(&pane.term);
    assert!(!found.is_empty());
    for mark in &found {
        assert!(top <= mark.line && mark.line <= bottom, "a mark on {:?} when the rows are {top:?} to {bottom:?}", mark.line);
        // The row of the mark is the row of the prompt that it was made for, and its folder is the one that prompt was in.
        let row = pane.row(mark.line.0);
        let number: usize = row.rsplit("run ").next().and_then(|digits| digits.trim().parse().ok()).unwrap_or_else(|| panic!("a mark on a row that is no prompt: {row:?}"));
        assert_eq!(mark.cwd.as_deref(), Some(folders[number % 2]), "the mark on {row:?} says the folder of another prompt");
    }
}
