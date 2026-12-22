//! A quote of lines that a pane heard a command print, looked for in the picture that the server sends of that pane, where the server counted a name for each start and the window goes on from it (`osc::Taps::naming`,
//! `seed`). The pane and the server stamp the moment that a command began by their own clocks, so the moments say nothing of which run is which when two runs of one command begin near each other: a name that is not the
//! same says it is another run. The name is a count that the two keep apart and that can be out of step, so it only refuses: it never finds a run, and a window that is out of step loses its quote and never finds it at
//! another run. The screens are made by a shell that says where its commands are, as in `picture_clock_tests`; no pane, no window and no server runs.

use super::*;
use crate::osc::{self, Taps};
use crate::testkit::term::Size;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// What a shell says when it clears the screen and the history with it: the rows of the runs go, and the marks that are in them.
const CLEAR: &str = "\x1b[H\x1b[2J\x1b[3J";

/// A screen with a shell that says where its commands begin and end, and the clock that this screen hears it by.
struct Screen {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    clock: u64,
    /// A prompt is drawn and waits for a command: the one that follows a command is not drawn twice.
    prompted: bool,
}

impl Screen {
    fn with(taps: Taps, clock: u64) -> Screen {
        let term = Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(40, 24), Quiet);
        Screen { term, parser: Processor::new(), taps, clock, prompted: false }
    }

    /// The screen that a server holds: its scanner names the runs, and its clock says `clock` where its next command begins.
    fn server(clock: u64) -> Screen {
        Screen::with(Taps::naming(), clock)
    }

    /// The screen of a window that shows the pane of `server`: it was sent a picture of it that ends with the name that the server had got to, and its own clock says `clock`.
    fn window_of(server: &Screen, clock: u64) -> Screen {
        Screen::with(Taps::after_picture_seeded(osc::seed_of(&server.taps.seed())), clock)
    }

    /// The screen of a window that was put the picture of `server` in, as a window puts it in: the rows, and at the end the name that the server had got to. It has not heard the shell say a word.
    fn restored(server: &mut Screen) -> Screen {
        let mut picture = crate::snapshot::snapshot(&mut server.term, None);
        picture.extend(server.taps.seed());
        let mut window = Screen::with(Taps::after_picture_seeded(osc::seed_of(&picture)), 9_000);
        window.parser.advance(&mut window.term, &picture);
        window.prompted = true;
        window
    }

    fn hear(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    fn feed(&mut self, text: &str) {
        self.hear(text.as_bytes());
    }

    fn prompt(&mut self) {
        if !self.prompted {
            self.feed("\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07");
            self.prompted = true;
        }
    }

    /// A whole run: the command, the moment that the shell says its output begins (this screen's clock), what it printed, its end and the prompt that follows. The next run begins a second later.
    fn run(&mut self, command: &str, output: &[&str]) -> u64 {
        self.prompt();
        self.feed(&format!("{command}\r\n"));
        let started = self.clock;
        self.taps.now = Some(started);
        self.feed("\x1b]133;C\x07");
        self.prompted = false;
        for line in output {
            self.feed(&format!("{line}\r\n"));
        }
        self.taps.now = Some(self.clock + 50);
        self.feed("\x1b]133;D;0\x07");
        self.clock += 1_000;
        self.prompt();
        started
    }

    /// The screen is cleared with its history, and the shell draws its prompt again where the next command is typed.
    fn clear(&mut self) {
        self.feed(CLEAR);
        self.prompted = false;
    }

    fn blocks(&self) -> Blocks {
        Blocks::of(&self.term)
    }

    /// The first line of what the run that began at `started` printed, selected whole and quoted.
    fn quote(&mut self, started: u64) -> Capture {
        let (first, _) = self.blocks().started_at(started).and_then(|block| block.output_range).expect("the run printed something that the rows still hold");
        let last = self.term.last_column();
        let mut selection = Selection::new(SelectionType::Lines, Point::new(Line(first.0), Column(0)), Side::Left);
        selection.update(Point::new(Line(first.0), last), Side::Right);
        self.term.selection = Some(selection);
        capture_in(&self.term, &self.blocks(), 5, Some("/work/app".to_string()), 42).expect("a quote")
    }

    /// Where `capture` stands in the rows of this screen, as a pane that a picture came to looks for it.
    fn standing(&self, capture: &Capture, apart: u64) -> Standing {
        standing_by(&self.term, &self.blocks(), &capture.record, &capture.text, apart)
    }
}

#[test]
fn a_run_of_the_same_command_that_began_near_the_moment_of_a_quoted_one_after_a_clear_is_never_taken_for_it() {
    // The window heard the run begin at 1_080 and the server at 1_000: the clocks are 80 ms apart.
    let mut server = Screen::server(1_000);
    let mut pane = Screen::window_of(&server, 1_080);
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let capture = pane.quote(heard);
    assert_eq!(capture.text, "built");
    let run = capture.record.run.as_ref().expect("the quote lies in a run");
    assert!(run.serial.is_some_and(|name| name != excerpt::UNNAMED) && !run.twin, "the quote carries the name that the server gave the run, and the run had no twin");
    // The screen is cleared with its history and the window is cut off; the server goes on, and the same command begins once more 150 ms after the first began by its clock (70 ms from the moment of the quote).
    server.clear();
    server.clock = 1_150;
    let second = server.run("make", &["built", "ok"]);
    let mut window = Screen::restored(&mut server);
    assert_eq!(window.blocks().started_near(heard, HEARD_APART_MS).count(), 1, "the control: one run that the moment of the quote may be of, and it is not the one that was quoted");
    assert_eq!(window.standing(&capture, HEARD_APART_MS), Standing::Gone, "the quote is gone, and the new run is not shown for it");
    assert_eq!(window.standing(&capture, 0), Standing::Gone, "also where the moment is looked for exactly");
    // The run that is there has a quote of its own, which is found, and has the name that the server gave it.
    let own = window.quote(second);
    assert_eq!(own.record.run.as_ref().and_then(|run| run.serial), server.blocks().started_at(second).and_then(|block| block.serial));
    assert!(matches!(window.standing(&own, HEARD_APART_MS), Standing::Here { .. }), "the run that is there is found by its own quote");
}

/// A name finds no run, for it is a count that two scanners keep apart and can be out of step: the same run comes back as far as its moment and its command say, which is the reach of two clocks and not further.
/// A pin of an earlier fix said that a quote with the name of its run was found wherever the clocks put its moment (a minute off); it is mended to this fact, for a name that is only a count is no proof of a run.
#[test]
fn a_quote_is_found_by_its_moment_as_far_as_the_reach_of_two_clocks_and_the_name_of_its_run_does_not_carry_it_further() {
    for skew in [-60_000i64, -5_000, -251, -249, 0, 249, 251, 5_000, 60_000] {
        let mut server = Screen::server(100_000);
        let mut pane = Screen::window_of(&server, 100_000u64.checked_add_signed(skew).expect("a time"));
        let heard = pane.run("make", &["built", "ok"]);
        let held = server.run("make", &["built", "ok"]);
        let capture = pane.quote(heard);
        let named = server.blocks().started_at(held).and_then(|block| block.serial);
        assert!(named.is_some_and(|name| name != excerpt::UNNAMED));
        assert_eq!(capture.record.run.as_ref().and_then(|run| run.serial), named, "skew {skew}: the window counted the name that the server did");
        let window = Screen::restored(&mut server);
        let standing = window.standing(&capture, HEARD_APART_MS);
        if skew.unsigned_abs() >= HEARD_APART_MS {
            assert_eq!(standing, Standing::Gone, "skew {skew}: the run is further than two clocks may be apart, and the name that is the same is no proof");
            continue;
        }
        let Standing::Here { top, bottom } = standing else { panic!("skew {skew}: the quote does not stand in the rows: {standing:?}") };
        let rows = window.term.bounds_to_string(Point::new(Line(top), Column(0)), Point::new(Line(bottom), window.term.last_column()));
        assert_eq!(rows.trim_end(), "built", "skew {skew}: the quoted line, and no other");
    }
}

#[test]
fn a_run_with_another_name_is_not_the_quoted_one_though_it_began_at_the_very_moment_that_the_quote_has() {
    let server = Screen::server(1_000);
    let mut pane = Screen::window_of(&server, 1_000);
    let heard = pane.run("make", &["built", "ok"]);
    let capture = pane.quote(heard);
    // A pane that took the number, with a server's own names, and the same command that began at the same moment by its clock.
    let mut other = Screen::server(1_000);
    other.run("make", &["built", "ok"]);
    let window = Screen::restored(&mut other);
    assert!(window.blocks().started_at(heard).is_some(), "the control: a run began at the moment that the quote has");
    for apart in [0, HEARD_APART_MS] {
        assert_eq!(window.standing(&capture, apart), Standing::Gone, "apart {apart}: a run that has another name is another run");
    }
}

#[test]
fn a_quote_of_a_run_that_nobody_named_is_found_by_its_moments_as_it_was() {
    let mut pane = Screen::with(Taps::default(), 1_040);
    let mut server = Screen::with(Taps::default(), 1_000);
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let capture = pane.quote(heard);
    // A pin of an earlier fix said that no name was kept for such a run (`None`); it is mended to the fact that the quote says the pane saw the run with none (`UNNAMED`), which is what a later picture is held to.
    assert_eq!(capture.record.run.as_ref().map(|run| run.serial), Some(Some(excerpt::UNNAMED)), "no name was given, and the quote says so");
    let window = Screen::restored(&mut server);
    assert!(matches!(window.standing(&capture, HEARD_APART_MS), Standing::Here { .. }), "within the reach of two clocks, as it was");
    assert_eq!(window.standing(&capture, 0), Standing::Gone, "and not by a moment that is not the quote's own, where no picture came after it");
}

/// A quote of a run that had a twin (another run of its command began so near it that two clocks may put them together) is found by its own moment and by none other. The name that is the same does not lift that:
/// where the window's moment is not the server's, nothing but a count says that the one run that is left is the quoted one, and a count is no proof.
#[test]
fn a_quote_of_a_run_that_had_a_twin_is_not_found_by_a_name_that_is_the_same() {
    let mut server = Screen::server(1_000);
    let mut pane = Screen::window_of(&server, 1_040);
    pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    // The screen is cleared where only the server hears it, and the same command begins again a hundred milliseconds after the first, by each clock.
    server.clear();
    pane.clock = 1_140;
    server.clock = 1_100;
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let capture = pane.quote(heard);
    let run = capture.record.run.as_ref().expect("the quote lies in a run");
    assert!(run.twin && run.serial.is_some_and(|name| name != excerpt::UNNAMED), "the run had a twin when it was quoted, and the name that the window counted");
    let window = Screen::restored(&mut server);
    let left: Vec<Option<u64>> = window.blocks().started_near(heard, HEARD_APART_MS).map(|block| block.serial).collect();
    assert_eq!(left, vec![run.serial], "the control: one run is left, within the reach of two clocks, and it has the name of the quote");
    assert_eq!(window.standing(&capture, HEARD_APART_MS), Standing::Gone, "the run that has the same name is not found by it, and no moment in the rows is the quote's");
}

/// A window that is out of step with the server (it counted a start that the server did not, so each name that it gave is the name of the next run to the server) loses its quote: the run that has the name that
/// the window counted is another run, though it is the same command, and the quote is not shown at it. Whether or not the clocks agree, and whether the moment is looked for exactly or within the reach of two clocks.
#[test]
fn a_window_that_counted_a_start_that_the_server_did_not_loses_its_quote_and_never_finds_it_at_the_run_that_has_its_name() {
    for skew in [-40i64, 0, 40] {
        let mut server = Screen::server(1_000);
        let mut pane = Screen::window_of(&server, 1_000u64.checked_add_signed(skew).expect("a time"));
        // A start that only the window heard.
        pane.feed("\x1b]133;C\x07");
        let heard = pane.run("make", &["built", "ok"]);
        server.run("make", &["built", "ok"]);
        let other = server.run("make", &["built", "ok"]);
        let capture = pane.quote(heard);
        assert_eq!(
            capture.record.run.as_ref().and_then(|run| run.serial),
            server.blocks().started_at(other).and_then(|block| block.serial),
            "skew {skew}, the control: the name that the window counted for its run is the name of the server's next run"
        );
        let window = Screen::restored(&mut server);
        for apart in [0, HEARD_APART_MS] {
            assert_eq!(window.standing(&capture, apart), Standing::Gone, "skew {skew}, apart {apart}: not at the run that has the name, nor at the one that began where the quote's moment is");
        }
    }
}

/// Where the quote has a name and the run in the picture has none (a picture of a server of an earlier build), or a record of an earlier build says nothing of a name and the run in the picture has one, the moments
/// decide as they did. A pin of an earlier fix took a pane that names nothing and a server that names its runs for a pair that finds its own run; it is mended to the new fact below (a run that the pane saw
/// without a name is not one that a server named), and this half is kept by the record that has no word for a name, which is what an earlier build wrote.
#[test]
fn a_run_that_has_a_name_and_a_record_that_has_none_are_found_by_their_moments_as_they_were() {
    // A quote that has a name, of a pane that counts its own, and a picture that has none.
    let mut pane = Screen::with(Taps::naming(), 1_040);
    let mut server = Screen::with(Taps::default(), 1_000);
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let named = pane.quote(heard);
    assert!(named.record.run.as_ref().is_some_and(|run| run.serial.is_some_and(|name| name != excerpt::UNNAMED)));
    assert!(matches!(Screen::restored(&mut server).standing(&named, HEARD_APART_MS), Standing::Here { .. }));
    // A record that an earlier build kept says nothing of a name, and the picture has one.
    let mut pane = Screen::with(Taps::default(), 1_040);
    let mut server = Screen::server(1_000);
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let mut older = pane.quote(heard);
    older.record.run.as_mut().expect("the quote lies in a run").serial = None;
    assert!(matches!(Screen::restored(&mut server).standing(&older, HEARD_APART_MS), Standing::Here { .. }));
}

/// What the rows say that a quote stands at, none where it stands nowhere.
fn rows_at(window: &Screen, standing: Standing) -> Option<String> {
    let Standing::Here { top, bottom } = standing else { return None };
    let rows = window.term.bounds_to_string(Point::new(Line(top), Column(0)), Point::new(Line(bottom), window.term.last_column()));
    Some(rows.trim_end().to_string())
}

/// A quote is found at its own run, within the reach of two clocks and at the very moment where the clocks agree, whether or not the pane and its server name their runs: the server names and the window goes on from its
/// names, neither names, and a window that counts names against a server of an earlier build that gives none. Nothing here may refuse a run that is the quoted one.
#[test]
fn a_quote_is_found_at_its_own_run_whether_or_not_the_pane_and_its_server_name_their_runs() {
    let taps = |names: bool| if names { Taps::naming() } else { Taps::default() };
    for (server_names, pane_names) in [(true, true), (false, false), (false, true)] {
        for skew in [0i64, -40, 40, 249] {
            let moment = 1_000u64.checked_add_signed(skew).expect("a time");
            let mut server = Screen::with(taps(server_names), 1_000);
            let mut pane = if server_names { Screen::window_of(&server, moment) } else { Screen::with(taps(pane_names), moment) };
            let heard = pane.run("make", &["built", "ok"]);
            server.run("make", &["built", "ok"]);
            let capture = pane.quote(heard);
            let window = Screen::restored(&mut server);
            let what = format!("the server names: {server_names}, the pane names: {pane_names}, skew {skew}");
            assert_eq!(rows_at(&window, window.standing(&capture, HEARD_APART_MS)).as_deref(), Some("built"), "{what}: within the reach of two clocks");
            if skew == 0 {
                assert_eq!(rows_at(&window, window.standing(&capture, 0)).as_deref(), Some("built"), "{what}: and at the very moment");
            }
        }
    }
}

/// A run that has another name is a second run of the command, though it is not taken for the quoted one: where two runs of it began within the reach of the quote's moment, one that the server named and one that it did
/// not (the pane was handed to a server of another build between them), nothing says which of the two the quote is of, and it is shown at neither. A name refuses a run and never takes one out of the count of runs that
/// a moment may be of.
#[test]
fn a_run_that_has_another_name_is_still_a_second_run_that_the_moment_of_a_quote_may_be_of() {
    let mut server = Screen::server(1_000);
    let mut pane = Screen::window_of(&server, 1_040);
    let heard = pane.run("make", &["built", "ok"]);
    server.run("make", &["built", "ok"]);
    let capture = pane.quote(heard);
    // The screen is cleared with its history, and the command begins again 100 ms after the first began by the clock of the server, and once more 140 ms after that with no name.
    server.clear();
    server.clock = 1_100;
    server.run("make", &["built", "ok"]);
    server.taps = Taps::default();
    server.clock = 1_240;
    server.run("make", &["built", "ok"]);
    let window = Screen::restored(&mut server);
    let near: Vec<Option<u64>> = window.blocks().started_near(heard, HEARD_APART_MS).map(|block| block.serial).collect();
    assert_eq!(near.len(), 2, "the control: two runs of the command began within the reach of the quote's moment");
    assert_eq!(near.iter().filter(|name| name.is_some()).count(), 1, "the control: one of them has a name, and the other has none");
    for apart in [0, HEARD_APART_MS] {
        assert_eq!(window.standing(&capture, apart), Standing::Gone, "apart {apart}: neither of the two is the one that was quoted, for nothing says which it is");
    }
}

/// A pane that is handed to a server that names its runs (the server is replaced by a build that does, and the pane keeps its rows and the marks in them) holds the runs that were there before unnamed, and the server
/// names the ones that begin after. A quote of a run that the pane saw without a name is not shown at a run that the server named: that run began after, and is another, however near its moment is, whichever way the
/// two clocks are apart and whether the moment is looked for exactly or within their reach. The run that is there has a quote of its own, which is found.
#[test]
fn a_quote_of_a_run_that_no_name_was_given_is_gone_at_a_run_that_the_server_named_after_it_began_to_name_its_runs() {
    for skew in [-40i64, 0, 40, 249] {
        let mut server = Screen::with(Taps::default(), 1_000);
        let mut pane = Screen::with(Taps::default(), 1_000u64.checked_add_signed(skew).expect("a time"));
        let heard = pane.run("make", &["built", "ok"]);
        server.run("make", &["built", "ok"]);
        let capture = pane.quote(heard);
        assert_eq!(capture.record.run.as_ref().map(|run| run.serial), Some(Some(excerpt::UNNAMED)), "skew {skew}: the pane saw the run with no name");
        // The server is replaced by a build that names its runs. The screen is cleared with its history, and the command begins again 100 ms after the first began by the clock of the server.
        server.taps = Taps::naming();
        server.clear();
        server.clock = 1_100;
        let second = server.run("make", &["built", "ok"]);
        let mut window = Screen::restored(&mut server);
        assert_eq!(window.blocks().started_near(heard, HEARD_APART_MS).count(), 1, "skew {skew}, the control: one run that the moment of the quote may be of, and it is not the one that was quoted");
        assert!(window.blocks().started_at(second).is_some_and(|block| block.serial.is_some()), "skew {skew}, the control: the server named the run that is there");
        for apart in [0, HEARD_APART_MS] {
            assert_eq!(window.standing(&capture, apart), Standing::Gone, "skew {skew}, apart {apart}: a run that was named after the quote is another run");
        }
        let own = window.quote(second);
        assert!(matches!(window.standing(&own, HEARD_APART_MS), Standing::Here { .. }), "skew {skew}: the run that is there is found by its own quote");
    }
}

/// The same pane with no clear: the quote of a run that no name was given comes back at that run within the reach of two clocks, though the server names the runs that begin after it, and a later run of the same
/// command that it named is not taken for it.
#[test]
fn a_quote_of_a_run_that_no_name_was_given_comes_back_where_the_server_names_the_runs_that_came_after_it() {
    for skew in [-40i64, 0, 40, 249] {
        let mut server = Screen::with(Taps::default(), 1_000);
        let mut pane = Screen::with(Taps::default(), 1_000u64.checked_add_signed(skew).expect("a time"));
        let heard = pane.run("make", &["built", "ok"]);
        server.run("make", &["built", "ok"]);
        let capture = pane.quote(heard);
        server.taps = Taps::naming();
        let later = server.run("make", &["built", "ok"]);
        let window = Screen::restored(&mut server);
        let what = format!("skew {skew}");
        assert!(window.blocks().started_at(later).is_some_and(|block| block.serial.is_some()), "{what}, the control: the server named the later run");
        assert_eq!(rows_at(&window, window.standing(&capture, HEARD_APART_MS)).as_deref(), Some("built"), "{what}: the run that it was taken in, and the line that it was taken at");
        if skew == 0 {
            assert_eq!(rows_at(&window, window.standing(&capture, 0)).as_deref(), Some("built"), "{what}: and at the very moment");
        }
    }
}
