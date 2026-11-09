//! The raw streams of the real agents, replayed through the app's own emulator (`fix203_real_screens` t8, part b).
//!
//! `real_screens/` holds, for each agent, every byte it wrote in a session (`.raw`), the screen as text at each state (`.txt`) and where the cursor stood
//! (`_index.json`). The text and the index were taken by a capture tool of the test harness, which is not the app. This replays each stream, up to the
//! `raw_bytes` that the index gives for a state, through a bare `alacritty_terminal::Term` set up as the app sets it (`osc::emulator`), reads the screen
//! as the window reads it (`snapshot::live_screen`, the one function behind `Terminal::screen_and_cursor_at_rest`), and compares the text and the cursor
//! with the file and the index. Where they agree, what the table says a reader of the box finds is what the app would hold, not what another emulator
//! drew. No window, no pty and no program runs: the bytes are data.

use super::draft_frame::{Cursor, read_at};
use super::real_screens_tests::{SCREENS, STREAMS, Screen, Stream};
use crate::osc::emulator;
use crate::snapshot::live_screen;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// The size of a capture's terminal.
struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// An emulator that nobody listens to: what a program asks of the terminal (a colour, the clipboard) is not answered, as nothing is attached.
#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _event: Event) {}
}

/// The emulator after the first `bytes` bytes of the stream. A synchronized update that was still open at the end is let out, as the app lets it
/// out after 150 ms.
fn replayed(stream: &Stream, bytes: usize) -> Term<Quiet> {
    let mut term = Term::new(emulator(1_000, Osc52::Disabled), &Size { columns: stream.columns, lines: stream.rows }, Quiet);
    let mut parser = Processor::<StdSyncHandler>::new();
    parser.advance(&mut term, &stream.raw[..bytes]);
    parser.stop_sync(&mut term);
    term
}

/// The states of a stream that have a screen file, with where the stream ended at each, as the index says it.
fn states_of(stream: &'static Stream) -> Vec<(&'static Screen, usize, Cursor, bool)> {
    let index: serde_json::Value = serde_json::from_str(stream.index).expect("the index is JSON");
    SCREENS
        .iter()
        .filter(|screen| screen.agent == stream.agent && screen.columns == stream.columns && screen.rows == stream.rows)
        .map(|screen| {
            let state = &index["states"][screen.state];
            let at = |name: &str| state[name].as_u64().unwrap_or_else(|| panic!("{} {}: the index has no {name}", stream.stem(), screen.state)) as usize;
            let cursor = Cursor { column: at("cursor_x"), row: at("cursor_y") };
            let hidden = state["cursor_hidden"].as_bool().expect("cursor_hidden");
            (screen, at("raw_bytes"), cursor, hidden)
        })
        .collect()
}

/// The rows of a screen as text without the empty rows at its foot, which the files do not keep and the emulator's screen has down to its last row.
fn rows_of(text: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = text.lines().collect();
    while rows.last().is_some_and(|row| row.is_empty()) {
        rows.pop();
    }
    rows
}

/// What differs between two screens, row by row: nothing when they are the same.
fn difference(label: &str, from_file: &str, from_emulator: &str) -> Vec<String> {
    let (file, held) = (rows_of(from_file), rows_of(from_emulator));
    let mut wrong = Vec::new();
    if file.len() != held.len() {
        wrong.push(format!("{label}: the file has {} rows, the emulator {}", file.len(), held.len()));
    }
    for at in 0..file.len().max(held.len()) {
        let (a, b) = (file.get(at).copied().unwrap_or("<none>"), held.get(at).copied().unwrap_or("<none>"));
        if a != b {
            wrong.push(format!("{label}: row {at}: file {a:?}, emulator {b:?}"));
        }
    }
    wrong
}

#[test]
fn every_stream_replayed_through_the_apps_emulator_gives_the_screen_and_the_cursor_of_its_capture() {
    let mut wrong = Vec::new();
    let mut count = 0;
    for stream in STREAMS {
        for (screen, bytes, cursor, hidden) in states_of(stream) {
            count += 1;
            let term = replayed(stream, bytes);
            let (text, found) = live_screen(&term);
            wrong.extend(difference(&screen.label(), screen.text, &text));
            if found != cursor {
                wrong.push(format!("{}: the cursor is at {found:?} in the emulator, the index says {cursor:?}", screen.label()));
            }
            let shown = term.mode().contains(TermMode::SHOW_CURSOR);
            if shown == hidden {
                wrong.push(format!("{}: the emulator says the cursor is {}, the index says hidden is {hidden}", screen.label(), if shown { "shown" } else { "hidden" }));
            }
        }
    }
    assert_eq!(count, SCREENS.len(), "every screen of the table has a state in an index");
    assert!(wrong.is_empty(), "{} differences between the files and the emulator:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_stream_cut_at_a_state_and_replayed_whole_holds_the_screen_of_the_last_state() {
    // The last state of each index is the end of the stream: the replay of the whole stream is that screen.
    for stream in STREAMS {
        let states = states_of(stream);
        let (screen, bytes, _, _) = states.last().expect("a state");
        assert_eq!(*bytes, stream.raw.len(), "{}: the last state is the end of the stream", stream.stem());
        let (text, _) = live_screen(&replayed(stream, stream.raw.len()));
        assert_eq!(difference(&screen.label(), screen.text, &text), Vec::<String>::new());
    }
}

#[test]
fn the_reader_given_the_emulators_screen_and_cursor_finds_what_the_table_says() {
    let mut wrong = Vec::new();
    for stream in STREAMS {
        for (screen, bytes, _, _) in states_of(stream) {
            let Some(frame) = screen.frame() else { continue };
            let (text, cursor) = live_screen(&replayed(stream, bytes));
            let got = read_at(frame, &text, screen.columns, Some(cursor));
            if got.as_deref() != screen.words {
                wrong.push(format!("{}: found {got:?}, the table says {:?}", screen.label(), screen.words));
            }
        }
    }
    assert!(wrong.is_empty(), "{} screens read wrong from the emulator:\n{}", wrong.len(), wrong.join("\n"));
}

// ---- the colour of what an agent adds after the words ------------------------------------------------------------------------------------

/// The cells of one row of the emulator's screen that hold a character, with what the grid says of how each is drawn.
fn styled_row(term: &Term<Quiet>, row: usize) -> Vec<(char, alacritty_terminal::vte::ansi::Color, bool)> {
    let grid = term.grid();
    (0..grid.columns())
        .map(|column| {
            let cell = &grid[Line(row as i32)][Column(column)];
            (cell.c, cell.fg, cell.flags.contains(Flags::DIM))
        })
        .collect()
}

#[test]
fn the_grid_keeps_the_colour_of_the_word_omp_completes_and_it_is_not_the_colour_of_the_words_typed() {
    // omp 18.16.0 completes the word being typed in a dim colour: `half typed against` for `half typed again` (typed_after_answer). The cursor ends the
    // words at column 18, and the grid also says that the rest of the row has another foreground colour than the words: `Cell::fg` gives it with no
    // work, and the `DIM` flag is NOT set (checked below). The reader uses neither: the cursor is its one rule, and a colour is the agent's and its
    // theme's to choose, so the number of it is in no table.
    let stream = STREAMS.iter().find(|stream| stream.key == "omp").expect("the omp stream");
    let (screen, bytes, cursor, _) = states_of(stream).into_iter().find(|(screen, ..)| screen.state == "typed_after_answer").expect("the state");
    let term = replayed(stream, bytes);
    let cells = styled_row(&term, cursor.row);
    let typed: Vec<_> = cells[2..cursor.column].iter().filter(|cell| cell.0 != ' ').collect();
    let after: Vec<_> = cells[cursor.column..].iter().filter(|cell| cell.0 != ' ').collect();
    assert_eq!(typed.iter().map(|cell| cell.0).collect::<String>(), "halftypedagain", "{}: the typed words", screen.label());
    assert_eq!(after.iter().map(|cell| cell.0).collect::<String>(), "st", "{}: what follows the cursor", screen.label());
    assert!(typed.iter().all(|cell| cell.1 == typed[0].1), "{}: the typed words are one colour", screen.label());
    assert!(after.iter().all(|cell| cell.1 == after[0].1), "{}: the completion is one colour", screen.label());
    assert_ne!(typed[0].1, after[0].1, "{}: the completion is drawn in another colour", screen.label());
    // omp marks it by the colour and not by the DIM flag: a reader that took DIM for the sign of a suggestion would see none here.
    assert!(typed.iter().chain(after.iter()).all(|cell| !cell.2), "{}: omp does not set DIM on the completion", screen.label());
}
