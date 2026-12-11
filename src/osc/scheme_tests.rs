//! What a program says of the colours of the terminal (`CSI ? 2031 h`: tell me when they turn dark or light; `CSI ? 996 n`: are they dark or light now; `CSI ? 2031 $ p`: is the mode there, which
//! opencode asks at its start), as the bytes of pi's start say it (`vendors/real_screens/pi-1.7.0_110x34.raw` sets `?2031h`), and what the server answers: `CSI ? 997 ; 1 n` for a dark
//! ground and `CSI ? 997 ; 2 n` for a light one, in order, once the colours are known, and `CSI ? 2031 ; 1 $ y` or `; 2 $ y` for the mode, set or not, whether the colours are known or not.

use super::*;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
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
    // Mended to the new fact: the question for the mode 2031 itself (`$p`) was left out of this line; it is found now, by its own test below, and the questions for the other modes stay the emulator's.
    assert!(found(b"\x1b[?2031n\x1b[?20310h\x1b[?203h\x1b[?2032h").is_empty(), "only the mode 2031 and only set or reset");
}

#[test]
fn the_question_for_the_mode_is_found_only_as_the_one_number_with_a_dollar_and_a_p() {
    assert_eq!(found(b"\x1b[?2031$p"), vec![Tap::SchemeModeQuestion]);
    assert_eq!(found(b"x\x1b[?2031$py"), vec![Tap::SchemeModeQuestion]);
    assert_eq!(
        found(b"\x1b[?2031h\x1b[?2031$p\x1b[?2031l\x1b[?2031$p"),
        vec![Tap::SchemeNotices { on: true }, Tap::SchemeModeQuestion, Tap::SchemeNotices { on: false }, Tap::SchemeModeQuestion],
        "each is told in the place it came"
    );
    // The questions for the other modes are the emulator's to answer, and what looks like this one is not it.
    assert!(found(b"\x1b[?2032$p\x1b[?20310$p\x1b[?203$p\x1b[?996$p\x1b[?1049$p").is_empty(), "only the mode 2031");
    assert!(found(b"\x1b[?2031;1$p\x1b[?1;2031$p\x1b[?;2031$p\x1b[?2031;$p\x1b[?$p").is_empty(), "two numbers, or none, are no such question");
    assert!(found(b"\x1b[2031$p\x1b[>2031$p\x1b[?2031 $p\x1b[?2031$$p\x1b[?2031$q\x1b[?2031$h\x1b[?2031p").is_empty(), "the other forms of the sequence are sequences of their own");
    assert!(found(b"\x1b[?2031$\x18p").is_empty(), "a cancel ends it");
    assert!(found(b"\x1b[?2031$").is_empty(), "no end, no word");
}

#[test]
fn a_sequence_that_comes_in_pieces_is_found_whole_and_one_that_is_cut_short_says_nothing() {
    let mut taps = Taps::default();
    let mut said = Vec::new();
    for byte in b"x\x1b[?2031hy\x1b[?996nz\x1b[?2031$pw" {
        said.extend(taps.hear(&[*byte]));
    }
    // One byte at a time, so each is told at the end of the byte that finished it.
    assert_eq!(said, vec![(1, Tap::SchemeNotices { on: true }), (1, Tap::SchemeQuestion), (1, Tap::SchemeModeQuestion)]);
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
    assert!(found(format!("\x1b[?{digits}$p\x1b[?{many};2031$p").as_bytes()).is_empty(), "nor is the question for a mode of that size");
    // After such a sequence the next is read as it always is.
    let mut taps = Taps::default();
    assert!(taps.hear(format!("\x1b[?{digits}").as_bytes()).is_empty());
    assert_eq!(taps.hear(b"h\x1b[?2031h").into_iter().map(|(_, tap)| tap).collect::<Vec<_>>(), vec![Tap::SchemeNotices { on: true }]);
    assert!(taps.hear(format!("\x1b[?{digits}$").as_bytes()).is_empty());
    assert_eq!(taps.hear(b"p\x1b[?2031$p").into_iter().map(|(_, tap)| tap).collect::<Vec<_>>(), vec![Tap::SchemeModeQuestion], "the question that is too long says nothing and the next is read as it always is");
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

/// The first row of the screen, and what was told to the program, after it printed `pieces` one after the other.
fn seen_after(pieces: &[&[u8]]) -> (String, String) {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut taps = Taps::default();
    for piece in pieces {
        advance(&mut parser, &mut term, &mut taps, Some(&events), piece);
    }
    let grid = term.grid();
    let row: String = (0..80).map(|column| grid[Line(0)][Column(column)].c).collect();
    (row.trim_end().to_string(), events.said())
}

#[test]
fn the_question_for_the_mode_is_answered_set_or_reset_in_its_place_and_never_as_not_recognised() {
    // Not set by the program: reset. Set by it: set. Reset again: reset. The mode is there whether or not the colours are known.
    assert_eq!(told_in(Some(true), &[b"\x1b[?2031$p"]).0, "\x1b[?2031;2$y");
    assert_eq!(told_in(Some(true), &[b"\x1b[?2031h\x1b[?2031$p"]).0, "\x1b[?2031;1$y");
    assert_eq!(told_in(Some(true), &[b"\x1b[?2031h", b"\x1b[?2031l\x1b[?2031$p"]).0, "\x1b[?2031;2$y");
    assert_eq!(told_in(None, &[b"\x1b[?2031$p"]).0, "\x1b[?2031;2$y", "a pane that no window has spoken to yet has the mode as well");
    assert_eq!(told_in(None, &[b"\x1b[?2031h\x1b[?2031$p"]).0, "\x1b[?2031;1$y");
    // In the order of the questions, among the others that the server answers: the version, then the colours.
    assert_eq!(
        told_in(Some(true), &[b"\x1b[>q\x1b[?2031$p\x1b[?996n\x1b[?2031h\x1b[?2031$p"]).0,
        format!("{}\x1b[?2031;2$y\x1b[?997;1n\x1b[?2031;1$y", version_reply())
    );
    // The questions that opencode's start asks one after the other (`vendors/real_screens/opencode-1.19.0_110x34.raw`): this one is answered in its place and the others by the emulator, as they were.
    let alone = |mode: u32| told_in(Some(true), &[format!("\x1b[?{mode}$p").as_bytes()]).0;
    let run = b"\x1b[?2031h\x1b[?1016$p\x1b[?2027$p\x1b[?2031$p\x1b[?1004$p\x1b[?2004$p\x1b[?2026$p";
    assert_eq!(
        told_in(Some(true), &[run]).0,
        format!("{}{}\x1b[?2031;1$y{}{}{}", alone(1016), alone(2027), alone(1004), alone(2004), alone(2026))
    );
    // Cut where it may be cut, and a byte at a time: one answer, and none of the emulator's own.
    let stream = b"\x1b[?2031h\x1b[?2031$p";
    for cut in 0..=stream.len() {
        let (told, taps) = told_in(None, &[&stream[..cut], &stream[cut..]]);
        assert_eq!(told, "\x1b[?2031;1$y", "cut at {cut}");
        assert!(taps.scheme_notices);
    }
    let ones: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(told_in(None, &ones).0, "\x1b[?2031;1$y", "a byte at a time");
}

#[test]
fn the_emulator_is_never_asked_the_question_for_the_mode_and_what_follows_it_is_drawn_as_it_was() {
    // The question is given to the emulator as a sequence that was cancelled: nothing is drawn of it, nothing of what follows is taken for its end, and the screen is the one that the text has without it.
    let stream = b"ab\x1b[?2031$pcd\x1b[1mef";
    let (row, told) = seen_after(&[stream]);
    assert_eq!((row.as_str(), told.as_str()), ("abcdef", "\x1b[?2031;2$y"));
    for cut in 0..=stream.len() {
        assert_eq!(seen_after(&[&stream[..cut], &stream[cut..]]), (row.clone(), told.clone()), "cut at {cut}");
    }
    let ones: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(seen_after(&ones), (row, told), "a byte at a time");
    // A window's own copy has no one to answer, and the emulator under it is not asked either: of the questions for two modes only the one for the other is heard there.
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let mut taps = Taps::default();
    advance(&mut Processor::<StdSyncHandler>::new(), &mut term, &mut taps, None, b"\x1b[?2031h\x1b[?2031$p\x1b[?25$p");
    assert!(taps.scheme_notices, "it hears the mode");
    assert_eq!(events.said(), told_in(None, &[b"\x1b[?25$p"]).0, "the emulator answered the question for the cursor and not the one for the colours");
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
    // The question for the mode is paced the same way, and the emulator adds no answer of its own to it.
    let question = "\x1b[?2031$p".repeat(50);
    let (told, _) = told_in(Some(true), &[question.as_bytes()]);
    let answers = told.matches("\x1b[?2031;2$y").count();
    assert!((1..=8).contains(&answers), "the question for the mode is paced as well: {answers} answers");
    assert_eq!(told.matches("$y").count(), answers, "no other answer: {told:?}");
}

#[test]
fn what_the_terminal_says_of_a_dark_and_a_light_ground_is_the_pair_that_programs_read() {
    assert_eq!(scheme_report(true), "\x1b[?997;1n");
    assert_eq!(scheme_report(false), "\x1b[?997;2n");
}

#[test]
fn what_the_terminal_says_of_the_mode_is_set_or_reset_and_never_the_not_recognised_that_programs_read_as_none() {
    assert_eq!(scheme_mode_report(true), "\x1b[?2031;1$y");
    assert_eq!(scheme_mode_report(false), "\x1b[?2031;2$y");
}
