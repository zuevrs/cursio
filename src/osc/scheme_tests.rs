//! What a program says of the colours of the terminal (`CSI ? 2031 h`: tell me when they turn dark or light; `CSI ? 996 n`: are they dark or light now), as the bytes of pi's start say it
//! (`vendors/real_screens/pi-1.7.0_110x34.raw` sets `?2031h`), and what the server answers: `CSI ? 997 ; 1 n` for a dark ground and `CSI ? 997 ; 2 n` for a light one, in order, once the
//! colours are known.

use super::*;
use alacritty_terminal::grid::Dimensions;
use std::sync::{Arc, Mutex};

struct Size;
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        24
    }
    fn screen_lines(&self) -> usize {
        24
    }
    fn columns(&self) -> usize {
        80
    }
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);
impl EventListener for Recorder {
    fn send_event(&self, event: PtyEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Recorder {
    /// What went back to the program since this was last asked.
    fn said(&self) -> String {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .filter_map(|event| match event {
                PtyEvent::PtyWrite(text) => Some(text),
                _ => None,
            })
            .collect()
    }
}

/// What the scanner finds in `bytes`, read in one piece.
fn found(bytes: &[u8]) -> Vec<Tap> {
    Taps::default().hear(bytes).into_iter().map(|(_, tap)| tap).collect()
}

/// What the server tells a program that printed `pieces` one after the other, with the colours that the terminal has (`ground`), and the scanner after them.
fn told_in(ground: Option<bool>, pieces: &[&[u8]]) -> (String, Taps) {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut taps = Taps { ground, ..Taps::default() };
    for piece in pieces {
        advance(&mut parser, &mut term, &mut taps, Some(&events), piece);
    }
    (events.said(), taps)
}

#[test]
fn the_mode_that_asks_to_be_told_when_the_colours_turn_is_found_set_and_reset_alone_or_in_a_list() {
    assert_eq!(found(b"\x1b[?2031h"), vec![Tap::SchemeNotices { on: true }]);
    assert_eq!(found(b"\x1b[?2031l"), vec![Tap::SchemeNotices { on: false }]);
    assert_eq!(found(b"a\x1b[?1000;2031;1006hb"), vec![Tap::SchemeNotices { on: true }], "a program may set several modes in one sequence");
    assert_eq!(found(b"\x1b[?25;2031l"), vec![Tap::SchemeNotices { on: false }]);
    // The very bytes that pi's start has round it: the question for the keyboard before and the update of the screen after.
    assert_eq!(found(b"\x1b[?25l\x1b[?u\x1b[?25l\x1b[?2031h\x1b[>4;2m\x1b[?2026h"), vec![Tap::SchemeNotices { on: true }]);
}

#[test]
fn the_question_for_the_colours_is_found_only_as_the_one_number() {
    assert_eq!(found(b"\x1b[?996n"), vec![Tap::SchemeQuestion]);
    assert_eq!(found(b"x\x1b[?996ny"), vec![Tap::SchemeQuestion]);
    // The questions and the modes that look like it are not it.
    assert!(found(b"\x1b[?996;1n").is_empty(), "two numbers are no such question");
    assert!(found(b"\x1b[?1996n\x1b[?99n\x1b[?9960n\x1b[?996h\x1b[?996l\x1b[?996$p").is_empty());
    assert!(found(b"\x1b[996n\x1b[6n\x1b[?6n\x1b[>996n").is_empty(), "a question without the question mark, or with another mark, is a question of its own");
    assert!(found(b"\x1b[?2031n\x1b[?2031$p\x1b[?20310h\x1b[?203h\x1b[?2032h").is_empty(), "only the mode 2031 and only set or reset");
}

#[test]
fn a_sequence_that_comes_in_pieces_is_found_whole_and_one_that_is_cut_short_says_nothing() {
    let mut taps = Taps::default();
    let mut said = Vec::new();
    for byte in b"x\x1b[?2031hy\x1b[?996nz" {
        said.extend(taps.hear(&[*byte]));
    }
    // One byte at a time, so each is told at the end of the byte that finished it.
    assert_eq!(said, vec![(1, Tap::SchemeNotices { on: true }), (1, Tap::SchemeQuestion)]);
    // Cancelled, or broken off by another escape, it says nothing and the next one is read as it always is.
    assert!(found(b"\x1b[?2031\x18h").is_empty(), "a cancel ends it");
    assert_eq!(found(b"\x1b[?20\x1b[?2031h"), vec![Tap::SchemeNotices { on: true }], "an escape begins another");
    assert!(found(b"\x1b[?2031").is_empty(), "no end, no word");
    assert!(found(b"\x1b[?2031 h").is_empty(), "a space is an intermediate of another sequence");
}

#[test]
fn a_program_that_makes_the_sequence_as_long_as_it_can_is_read_in_bounds_and_says_nothing() {
    let digits = "9".repeat(10_000);
    assert!(found(format!("\x1b[?{digits}h\x1b[?{digits}n").as_bytes()).is_empty());
    let many = (0..2_000).map(|number| number.to_string()).collect::<Vec<_>>().join(";");
    assert!(found(format!("\x1b[?{many};2031h").as_bytes()).is_empty(), "more numbers than a sequence of modes has are not read");
    assert!(found(b"\x1b[?;;;;h\x1b[?;2031h\x1b[?2031;h").is_empty(), "a number with no digits is no mode");
    // After such a sequence the next is read as it always is.
    let mut taps = Taps::default();
    assert!(taps.hear(format!("\x1b[?{digits}").as_bytes()).is_empty());
    assert_eq!(taps.hear(b"h\x1b[?2031h").into_iter().map(|(_, tap)| tap).collect::<Vec<_>>(), vec![Tap::SchemeNotices { on: true }]);
}

#[test]
fn a_program_that_sets_the_mode_is_kept_as_one_until_it_resets_it() {
    let (told, taps) = told_in(Some(true), &[b"\x1b[?2031h"]);
    assert!(taps.scheme_notices, "the server tells the colours to a pane that asked");
    assert_eq!(told, "", "setting the mode is not a question: nothing is said until the colours change");
    let (_, taps) = told_in(Some(true), &[b"\x1b[?2031h", b"hello\x1b[?2031l"]);
    assert!(!taps.scheme_notices, "reset, it is not told any more");
    let (_, taps) = told_in(None, &[b"\x1b[?25l"]);
    assert!(!taps.scheme_notices, "a pane that never asked is never told");
}

#[test]
fn the_question_is_answered_with_the_colours_in_the_order_it_was_asked_and_never_with_colours_that_are_not_known() {
    assert_eq!(told_in(Some(true), &[b"\x1b[?996n"]).0, "\x1b[?997;1n");
    assert_eq!(told_in(Some(false), &[b"\x1b[?996n"]).0, "\x1b[?997;2n");
    assert_eq!(told_in(None, &[b"\x1b[?996n"]).0, "", "colours that nobody gave are not made up");
    // In a read cut in two, and before the question for the device's attributes that a program puts after it to know that nothing more comes.
    assert_eq!(told_in(Some(true), &[b"\x1b[?99", b"6n\x1b[c"]).0, format!("\x1b[?997;1n{}", told_in(Some(true), &[b"\x1b[c"]).0));
    // A window's own copy answers nothing.
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, Recorder::default());
    let mut taps = Taps { ground: Some(true), ..Taps::default() };
    advance(&mut Processor::<StdSyncHandler>::new(), &mut term, &mut taps, None, b"\x1b[?996n\x1b[?2031h");
    assert!(taps.scheme_notices, "but it hears the mode");
}

#[test]
fn a_program_that_asks_in_a_loop_is_not_answered_in_a_loop() {
    let question = "\x1b[?996n".repeat(50);
    let (told, _) = told_in(Some(true), &[question.as_bytes()]);
    let answers = told.matches("\x1b[?997;1n").count();
    assert!((1..=8).contains(&answers), "paced as the probe of the status protocol is: {answers} answers");
}

#[test]
fn what_the_terminal_says_of_a_dark_and_a_light_ground_is_the_pair_that_programs_read() {
    assert_eq!(scheme_report(true), "\x1b[?997;1n");
    assert_eq!(scheme_report(false), "\x1b[?997;2n");
}
