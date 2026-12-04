//! The last line that a failed command printed (`Blocks::last_failed_line`), which the card of a start that did not come up names as its reason.
//! The text of the first test is what OpenCode 2.4.5 printed in the pane of a window of the owner's when a start line that it does not know was
//! typed into it: its usage, a blank row, `ERROR` and one row that says why.

use super::*;
use crate::osc::{self, Taps};
use crate::testkit::term::Size;
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A pane of 40 columns with a shell that says where its commands are.
struct Shell {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Shell {
    fn new() -> Shell {
        let term = Term::new(osc::emulator(2_000, Osc52::OnlyCopy), &Size(40, 12), Quiet);
        Shell { term, parser: Processor::new(), taps: Taps::default() }
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// The prompt, with `command` typed at it and Return pressed, and the program started.
    fn start(&mut self, command: &str) {
        self.feed(&format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n"));
        self.taps.now = Some(1_000);
        self.feed("\x1b]133;C\x07");
    }

    /// A command as the shell says it: typed, printing `output`, ended with `exit`, and the prompt that waits for the next one.
    fn run(&mut self, command: &str, output: &str, exit: i32) {
        self.start(command);
        self.feed(output);
        self.taps.now = Some(1_040);
        self.feed(&format!("\x1b]133;D;{exit}\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07"));
    }

    fn said(&self) -> Option<String> {
        Blocks::of(&self.term).last_failed_line(&self.term)
    }
}

/// What the program of the owner's pane printed for a flag it does not know: the usage, a blank row, and the reason last.
const UNKNOWN_FLAG: &str = "USAGE\r\n  opencode <subcommand> [flags] [<directory>]\r\n\r\nFLAGS\r\n  --session, -s  Session ID to continue\r\n\
    \r\n\x1b[0;1;31mERROR\x1b[0m\r\n  Unrecognized flag: --model in command opencode\r\n";

/// The line that was typed in that pane, which is longer than the pane is wide.
const LONG_START: &str = "opencode --model opencode-go/hy4-flash --session ses_dbae41599ffew5EqYWvOOou1oo";

#[test]
fn what_a_program_that_would_not_start_said_last_is_the_line_the_card_names() {
    let mut shell = Shell::new();
    shell.run(LONG_START, UNKNOWN_FLAG, 1);
    assert_eq!(shell.said().as_deref(), Some("Unrecognized flag: --model in command opencode"));
}

#[test]
fn a_start_line_that_wrapped_is_not_what_a_program_that_printed_nothing_said() {
    let mut shell = Shell::new();
    shell.run(LONG_START, "", 127);
    assert_eq!(shell.said(), None);
    // The prompt that waits is not a command either, and a command that printed only blank rows said nothing.
    shell.run("opencode", "\r\n   \r\n", 1);
    assert_eq!(shell.said(), None);
}

#[test]
fn a_last_line_that_wrapped_is_given_whole_and_without_the_spaces_around_it() {
    let mut shell = Shell::new();
    let said = "Error: the service on port 49374 did not answer within thirty seconds, so nothing was started";
    assert!(said.len() > 40 * 2);
    shell.run("opencode", &format!("\r\n  {said}  \r\n\r\n"), 1);
    assert_eq!(shell.said().as_deref(), Some(said));
}

#[test]
fn only_the_last_rows_of_a_long_output_are_read() {
    let mut shell = Shell::new();
    let long: String = (1..=300).map(|row| format!("row {row}\r\n")).collect();
    shell.run("make", &format!("{long}make: *** no rule to make target\r\n"), 2);
    assert_eq!(shell.said().as_deref(), Some("make: *** no rule to make target"));
}

#[test]
fn a_command_that_went_well_or_still_runs_or_was_never_marked_names_no_reason() {
    let mut shell = Shell::new();
    shell.run("ls", "a.txt\r\nb.txt\r\n", 0);
    assert_eq!(shell.said(), None, "a command that ended well has said nothing that is a reason");

    shell.start("sleep 100");
    shell.feed("still going\r\n");
    assert_eq!(shell.said(), None, "a command that is running has not failed");

    // A shell that marks nothing is a screen of text and no more.
    let mut plain = Shell::new();
    plain.feed("$ opencode --model x\r\nERROR\r\n  Unrecognized flag: --model in command opencode\r\n$ ");
    assert_eq!(plain.said(), None);

    // A program with a screen of its own has no prompts while it is up.
    let mut screen = Shell::new();
    screen.run("opencode", UNKNOWN_FLAG, 1);
    screen.feed("\x1b[?1049hhello");
    assert_eq!(screen.said(), None);
}

#[test]
fn it_is_the_last_command_that_is_asked_and_not_an_older_one_that_failed() {
    let mut shell = Shell::new();
    shell.run(LONG_START, UNKNOWN_FLAG, 1);
    shell.run("true", "", 0);
    assert_eq!(shell.said(), None);
}
