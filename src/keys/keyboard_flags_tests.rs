//! The kitty keyboard flags of a program that was killed or crashed, which it never turned off: at the next prompt the shell must be told its
//! keys as it reads them, and not Control-C as `CSI 99 ; 5 u`, which a shell types out as `9;5u`. The end of a command that the shell says
//! (`OSC 133 ; D`) is where the program is known to be gone; it comes in the order of the bytes, to the window and to the server alike (both
//! run `advance`), so a program started at once after it, or a shell that asks for its own flags after it, is not caught by it.

use crate::keys::{self, Event};
use crate::osc::{Taps, advance, emulator};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::Keystroke;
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

/// What the emulator says back to the program.
#[derive(Clone, Default)]
struct Replies(Arc<Mutex<Vec<String>>>);
impl EventListener for Replies {
    fn send_event(&self, event: PtyEvent) {
        if let PtyEvent::PtyWrite(text) = event {
            self.0.lock().unwrap().push(text);
        }
    }
}

/// A pane as the window and the server keep one: the emulator set as theirs, the parser and the scanner of marks, given bytes as they come.
struct Pane {
    term: Term<Replies>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    replies: Replies,
}

impl Pane {
    fn new() -> Pane {
        let replies = Replies::default();
        let term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, replies.clone());
        Pane { term, parser: Processor::new(), taps: Taps::default(), replies }
    }

    fn say(&mut self, text: &str) {
        advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// The same, a byte at a time, as a slow pty cuts it.
    fn say_in_pieces(&mut self, text: &str) {
        for byte in text.bytes() {
            advance(&mut self.parser, &mut self.term, &mut self.taps, None, &[byte]);
        }
    }

    /// The flags that the screen is in, which are what the keys are told by.
    fn flags(&self) -> TermMode {
        *self.term.mode() & TermMode::KITTY_KEYBOARD_PROTOCOL
    }

    /// What a program is answered when it asks which flags are on (`CSI ? u`): the top of its stack.
    fn asked(&mut self) -> String {
        self.say("\x1b[?u");
        self.replies.0.lock().unwrap().drain(..).collect()
    }

    /// What Control-C is told to whatever reads the pane, as a window tells it.
    fn control_c(&self) -> Vec<u8> {
        let keystroke = Keystroke::parse("ctrl-c").expect("a key");
        keys::encode_event(&keystroke, *self.term.mode(), true, Event::Press).expect("a key that is told")
    }
}

/// What Cursio's shell script says as a command is typed and run: the prompt, the command, and where its output begins.
const RUNNING: &str = "\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07agent\r\n\x1b]133;C;cursio\x07";

/// What it says when the command ended with this status, and the prompt that comes after.
fn ended(status: i32) -> String {
    format!("\x1b]133;D;{status};cursio\x07\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07")
}

#[test]
fn a_program_that_died_with_its_keyboard_flags_on_leaves_the_shell_its_own_keys() {
    let mut pane = Pane::new();
    pane.say(RUNNING);
    // The program asked for the protocol twice, as a library under it may, and was killed: nothing turned either off.
    pane.say("\x1b[>1u\x1b[>5u");
    assert_eq!(pane.asked(), "\x1b[?5u");
    assert_eq!(pane.control_c(), b"\x1b[99;5u", "while it runs, its keys are told as it asked");
    pane.say("working\r\n");
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALTERNATE_KEYS);
    // The shell says the command is over, with the status of a kill, and draws its prompt.
    pane.say(&ended(137));
    assert_eq!(pane.flags(), TermMode::empty());
    assert_eq!(pane.asked(), "\x1b[?0u", "the stack is empty too, not only the screen's mode");
    assert_eq!(pane.control_c(), vec![3], "the shell reads a Control-C, and does not type `9;5u`");
}

#[test]
fn flags_that_a_program_set_in_place_are_let_go_as_well() {
    // `CSI = flags ; 1 u` sets the flags of the screen without a place on the stack of the program's requests.
    let mut pane = Pane::new();
    pane.say(RUNNING);
    pane.say("\x1b[=1;1u");
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES);
    pane.say(&ended(1));
    assert_eq!(pane.flags(), TermMode::empty());
    assert_eq!(pane.control_c(), vec![3]);
}

#[test]
fn a_program_that_is_still_at_work_keeps_the_flags_it_asked_for() {
    let mut pane = Pane::new();
    pane.say(RUNNING);
    pane.say("\x1b[>1u");
    // Output, a title, text that reads like the end of a command, and a mark of the start of one: none of them is the end of this one.
    pane.say("building...\r\n\x1b]0;agent\x07 133;D;0 \r\n\x1b]133;C;cursio\x07");
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES);
    assert_eq!(pane.asked(), "\x1b[?1u");
    assert_eq!(pane.control_c(), b"\x1b[99;5u");
}

#[test]
fn a_program_that_turned_its_flags_off_itself_is_not_disturbed_by_the_end_of_its_command() {
    let mut pane = Pane::new();
    pane.say(RUNNING);
    pane.say("\x1b[>1u\x1b[>5u\x1b[<2u");
    assert_eq!(pane.flags(), TermMode::empty());
    pane.say(&ended(0));
    assert_eq!(pane.flags(), TermMode::empty());
    assert_eq!(pane.asked(), "\x1b[?0u");
    // And a command that never asked for any is as it was.
    let mut quiet = Pane::new();
    quiet.say(RUNNING);
    quiet.say("hello\r\n");
    quiet.say(&ended(0));
    assert_eq!(quiet.flags(), TermMode::empty());
}

#[test]
fn what_the_shell_asks_for_after_the_end_of_a_command_is_kept_and_what_comes_after_is_the_programs() {
    let mut pane = Pane::new();
    pane.say(RUNNING);
    pane.say("\x1b[>1u");
    pane.say(&ended(0));
    // A shell that reads its keys in the kitty protocol asks at its prompt, after the mark.
    pane.say("\x1b[>5u");
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALTERNATE_KEYS);
    assert_eq!(pane.asked(), "\x1b[?5u");
    // The next program starts at once, in the bytes after the mark of the one before: what it asks for is its own.
    let mut next = Pane::new();
    next.say(RUNNING);
    next.say("\x1b[>1u");
    next.say(&format!("{}{RUNNING}\x1b[>11u", ended(1)));
    assert_eq!(next.asked(), "\x1b[?11u");
    assert!(next.flags().contains(TermMode::REPORT_ALL_KEYS_AS_ESC));
}

#[test]
fn the_end_of_a_command_that_comes_in_pieces_is_still_the_end() {
    let mut pane = Pane::new();
    pane.say_in_pieces(RUNNING);
    pane.say_in_pieces("\x1b[>1u");
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES);
    pane.say_in_pieces(&ended(130));
    assert_eq!(pane.flags(), TermMode::empty());
    assert_eq!(pane.control_c(), vec![3]);
}

#[test]
fn a_program_that_died_on_the_alternate_screen_leaves_no_flags_on_it_either() {
    let mut pane = Pane::new();
    pane.say(RUNNING);
    // A full-screen program asks for the protocol on its own screen and is killed there: it never left, and the shell draws on that screen.
    pane.say("\x1b[?1049h\x1b[>1u");
    assert!(pane.term.mode().contains(TermMode::ALT_SCREEN));
    assert_eq!(pane.flags(), TermMode::DISAMBIGUATE_ESC_CODES);
    pane.say(&ended(137));
    assert_eq!(pane.flags(), TermMode::empty());
    assert_eq!(pane.asked(), "\x1b[?0u");
}
