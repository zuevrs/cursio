//! What a press on the chip of a quote finds in a pane that let go of most of its history while it was out of sight (`Terminal::lighten`): not that the lines are gone, which only its own rows
//! could say, for the server keeps the rest and the pane asks for it when it is shown. The pane is a `Terminal` of a window's test platform that has no server; its screen is made by a shell
//! that says where its commands are, as in `tests`.

use super::*;
use crate::osc::{self, Taps};
use crate::terminal::LIGHT_LINES;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// The moment the first command's output began, by the clock of the marks.
const STARTED: u64 = 7_000_000;
const PROMPT: &str = "\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07";

/// A pane that keeps `scrollback` rows and has no server to be told about.
fn pane(id: u32, scrollback: usize, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// What a shell with its marks says to the pane as its commands run.
struct Marks {
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Marks {
    fn new() -> Marks {
        Marks { parser: Processor::new(), taps: Taps::default() }
    }

    /// `text` arrives at the pane; `now` is what the clock of the marks says as it does.
    fn say(&mut self, terminal: &Entity<Terminal>, now: Option<u64>, text: &str, cx: &mut TestAppContext) {
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                self.taps.now = now;
                osc::advance(&mut self.parser, &mut *terminal.term.lock(), &mut self.taps, None, text.as_bytes());
                terminal.grid_changed();
            });
        });
    }

    /// A command that printed three lines, which ended well, and the prompt after it.
    fn first_run(&mut self, terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
        self.say(terminal, None, &format!("{PROMPT}seq 1 3\r\n"), cx);
        self.say(terminal, Some(STARTED), "\x1b]133;C\x071\r\n2\r\n3\r\n", cx);
        self.say(terminal, Some(STARTED + 50), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    }

    /// A command that printed a thousand lines, as a long build does, typed at the prompt that `first_run` left waiting.
    fn long_run(&mut self, terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
        let filler: String = (1..=1_000).map(|n| format!("line {n}\r\n")).collect();
        self.say(terminal, None, "make\r\n", cx);
        self.say(terminal, Some(STARTED + 1_000), &format!("\x1b]133;C\x07{filler}"), cx);
        self.say(terminal, Some(STARTED + 2_000), &format!("\x1b]133;D;0\x07{PROMPT}"), cx);
    }

    /// The same long build, before anything else was run: `first_run` comes after it, and its lines are among the newest that the pane has.
    fn earlier_long_run(&mut self, terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
        let filler: String = (1..=1_000).map(|n| format!("line {n}\r\n")).collect();
        self.say(terminal, None, &format!("{PROMPT}make\r\n"), cx);
        self.say(terminal, Some(STARTED - 3_000), &format!("\x1b]133;C\x07{filler}"), cx);
        self.say(terminal, Some(STARTED - 2_000), "\x1b]133;D;0\x07", cx);
    }
}

/// What is selected in the pane now.
fn selected(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| terminal.read(cx).selection_text()).map(|words| words.trim_end().to_string())
}

/// The pane looks at what it was told, as it does with each frame.
fn look(terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx)));
}

/// The server's picture of a pane that it has all of: what a copy that let go of nothing holds, and begins with a reset of the screen.
fn picture_of(whole: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<u8> {
    cx.update(|cx| crate::snapshot::snapshot(&mut *whole.read(cx).term.lock(), None))
}

/// The second line of the first command's output, selected and quoted.
fn quote_of_the_second_line(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Capture {
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let (first, _) = {
                let term = terminal.term.lock();
                Blocks::of(&term).started_at(STARTED).and_then(|block| block.output_range).expect("the run printed what the rows still hold")
            };
            let mut selection = Selection::new(SelectionType::Simple, Point::new(Line(first.0 + 1), Column(0)), Side::Left);
            selection.update(Point::new(Line(first.0 + 1), Column(0)), Side::Right);
            terminal.term.lock().selection = Some(selection);
            terminal.excerpt_of_selection(None).expect("a quote")
        })
    })
}

fn standing(terminal: &Entity<Terminal>, capture: &Capture, cx: &mut TestAppContext) -> Standing {
    cx.update(|cx| terminal.read(cx).excerpt_standing(&capture.record, &capture.text))
}

#[gpui_kit::test]
fn a_pane_that_let_go_of_its_older_lines_does_not_say_that_the_lines_are_gone_and_says_it_again_when_it_has_them_back(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(81, LIGHT_LINES + 1_000, cx);
    let mut marks = Marks::new();
    marks.first_run(&terminal, cx);
    let capture = quote_of_the_second_line(&terminal, cx);
    assert_eq!(capture.text, "2");
    marks.long_run(&terminal, cx);
    assert!(matches!(standing(&terminal, &capture, cx), Standing::Here { top, .. } if top < 0), "a pane that keeps its history has the old line above its screen");
    // The pane waits behind another tab, and lets go of all but the newest of its lines.
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())));
    assert_eq!(standing(&terminal, &capture, cx), Standing::Light, "the line may be among those that the server keeps: it is not told to be gone");
    // The pane is shown again and asks for them (here there is no server to answer): it is whole again, and what it holds is all that it has.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.restore()));
    assert_eq!(standing(&terminal, &capture, cx), Standing::Gone, "a pane that is not light says what its rows say");
}

#[gpui_kit::test]
fn a_pane_that_let_go_of_nothing_that_was_quoted_keeps_saying_that_erased_lines_are_gone(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(82, LIGHT_LINES + 1_000, cx);
    let mut marks = Marks::new();
    marks.first_run(&terminal, cx);
    let capture = quote_of_the_second_line(&terminal, cx);
    // The screen was cleared and its history erased with it, and then the pane waited behind another tab. Its history is short, so nothing was cut: no line may be among those that the server keeps.
    marks.say(&terminal, None, "\x1b[H\x1b[2J\x1b[3J", cx);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())), "a pane that keeps more than the newest lines is let go of");
    assert!(cx.update(|cx| terminal.read(cx).is_light()));
    assert_eq!(standing(&terminal, &capture, cx), Standing::Gone, "the lines were erased, and a pane that is light says so as well");
}

#[gpui_kit::test]
fn a_pane_that_is_shown_again_shows_the_quoted_lines_once_the_picture_of_its_server_has_come_and_not_before_it(cx: &mut TestAppContext) {
    // The pane, and the server's own copy of it, which let go of nothing: both were told the same.
    let (_session, terminal) = pane(83, LIGHT_LINES + 1_000, cx);
    let (_server, whole) = pane(84, LIGHT_LINES + 1_000, cx);
    for copy in [&terminal, &whole] {
        let mut marks = Marks::new();
        marks.earlier_long_run(copy, cx);
        marks.first_run(copy, cx);
    }
    let capture = quote_of_the_second_line(&terminal, cx);
    assert_eq!(capture.text, "2");
    // The pane waits behind another tab, and lets go of all but its newest lines: the quoted line is among them.
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())));
    assert!(matches!(standing(&terminal, &capture, cx), Standing::Here { .. }), "a line among the newest is where it was");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().selection = None));
    // The pane is shown: it asks the server for what it let go of, and the quote is to be shown when that has come.
    let pictures = cx.update(|cx| terminal.read(cx).picture_to_come()).expect("a picture is on its way once the pane is shown");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.restore()));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.show_excerpt_when_settled(capture.record.clone(), capture.text.clone(), Some(pictures), false)));
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx), None, "nothing is selected while the picture is on its way: it begins with a reset, which would take the selection with it");
    // The picture comes, and at the next look the quote is shown, in a pane that has all its lines again.
    let picture = picture_of(&whole, cx);
    cx.update(|cx| terminal.read(cx).first_screen_for_test(&picture));
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx).as_deref(), Some("2"));
    assert!(cx.update(|cx| terminal.read(cx).history()) > LIGHT_LINES, "the lines that were let go of are back");
}

#[gpui_kit::test]
fn a_quote_pressed_while_its_pane_was_out_of_sight_is_shown_by_the_frame_that_draws_it_and_not_before(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(86, 100, cx);
    let mut marks = Marks::new();
    marks.first_run(&terminal, cx);
    let capture = quote_of_the_second_line(&terminal, cx);
    assert_eq!(capture.text, "2");
    let Standing::Here { top, bottom } = standing(&terminal, &capture, cx) else { panic!("the line is in the pane") };
    // Why the lines wait: a pane that is given another width takes its selection away, as the first frame of a pane that was out of sight does when its space is not the size it was made at.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.show_excerpt(STARTED, top, bottom)));
    assert_eq!(selected(&terminal, cx).as_deref(), Some("2"));
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.set_size(100, 30, 8.0, 16.0))), "the pane took the width of its space");
    assert_eq!(selected(&terminal, cx), None, "and what was selected before that frame is gone with the old width");
    // The press that finds the pane out of sight waits for that frame, and what the pane is told before it shows nothing.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.show_excerpt_when_settled(capture.record.clone(), capture.text.clone(), None, true)));
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx), None, "the frame is still to come, and it would take the lines away again");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            assert!(terminal.set_size(120, 30, 8.0, 16.0), "the space of the pane is another width again");
            terminal.laid_out(cx);
        })
    });
    assert_eq!(selected(&terminal, cx).as_deref(), Some("2"), "the frame gave the pane its size, and the lines were shown in it");
    // The frames that follow leave them where they are.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            assert!(!terminal.set_size(120, 30, 8.0, 16.0));
            terminal.laid_out(cx);
        })
    });
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx).as_deref(), Some("2"));
}

#[gpui_kit::test]
fn a_quote_that_waits_for_the_picture_of_its_server_and_for_the_first_frame_is_shown_when_both_have_come(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(87, LIGHT_LINES + 1_000, cx);
    let (_server, whole) = pane(88, LIGHT_LINES + 1_000, cx);
    for copy in [&terminal, &whole] {
        let mut marks = Marks::new();
        marks.earlier_long_run(copy, cx);
        marks.first_run(copy, cx);
    }
    let capture = quote_of_the_second_line(&terminal, cx);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().selection = None));
    // The pane is shown after it was out of sight: it asks the server for what it let go of, and it is yet to be drawn.
    let pictures = cx.update(|cx| terminal.read(cx).picture_to_come()).expect("a picture is on its way once the pane is shown");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.restore()));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.show_excerpt_when_settled(capture.record.clone(), capture.text.clone(), Some(pictures), true)));
    // The frame comes first: it is one of the two things that are waited for, and the picture is the other.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.laid_out(cx)));
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx), None, "the picture is still on its way, and it would take the selection with it");
    let picture = picture_of(&whole, cx);
    cx.update(|cx| terminal.read(cx).first_screen_for_test(&picture));
    look(&terminal, cx);
    assert_eq!(selected(&terminal, cx).as_deref(), Some("2"), "both have come");
}

#[gpui_kit::test]
fn no_picture_is_on_its_way_to_a_pane_that_holds_all_its_lines_or_let_go_of_none(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(85, LIGHT_LINES + 1_000, cx);
    let mut marks = Marks::new();
    marks.first_run(&terminal, cx);
    assert_eq!(cx.update(|cx| terminal.read(cx).picture_to_come()), None, "a pane that holds all of its lines is given none");
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lighten())));
    assert_eq!(cx.update(|cx| terminal.read(cx).picture_to_come()), None, "nor is a pane whose history is short: nothing of it was let go of");
}
