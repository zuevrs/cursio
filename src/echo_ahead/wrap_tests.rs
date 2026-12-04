//! Typing that goes on across the end of a row in a pane of a Computer. The letters typed at the end of the row are not drawn, but they are not lost
//! track of either, so the guess comes back on the next row while the typing goes on; a pause of half a second used to be the only way back, because each
//! key typed while the guess was blocked renewed the block. The host is a stand-in that prints every letter a round trip after it was typed and wraps at
//! the last column in one of the ways a terminal does; nothing here reads a clock or a terminal.

use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

const COLUMNS: usize = 120;
const TRIP: Duration = Duration::from_millis(200);
const PROMPT_LINE: i32 = 5;
/// A person who types fast: 20 keys a second, for 30 seconds.
const KEY_EVERY: u64 = 50;
const KEYS: u64 = 600;

#[derive(Clone, Copy, Debug)]
enum Wrap {
    /// The cursor is on the next row as soon as the last cell is printed (a shell that forces the wrap itself).
    AtOnce,
    /// The cursor stays on the last cell until the next letter is printed, which is a terminal's own wrap.
    OnTheNextLetter,
    /// The host starts the new row with a mark of its own (a continuation prompt `> `) and the letters stand after it.
    WithMark,
}

struct Host {
    row: Vec<char>,
    cursor: usize,
    line: i32,
    owes_wrap: bool,
    wrap: Wrap,
    due: Vec<(Instant, char)>,
}

impl Host {
    /// A host at a prompt `$ `: the cursor after it, the rest of the row blank.
    fn at_prompt(wrap: Wrap) -> Host {
        let mut row = vec![' '; COLUMNS];
        row[0] = '$';
        Host { row, cursor: 2, line: PROMPT_LINE, owes_wrap: false, wrap, due: Vec::new() }
    }

    /// What the host prints for a key is back one round trip after the key was typed.
    fn gets(&mut self, ch: char, typed_at: Instant) {
        self.due.push((typed_at + TRIP, ch));
    }

    /// Everything that is back by `now` is on the screen.
    fn advance(&mut self, now: Instant) {
        for (at, ch) in std::mem::take(&mut self.due) {
            if at <= now {
                self.print(ch);
            } else {
                self.due.push((at, ch));
            }
        }
    }

    fn print(&mut self, ch: char) {
        if self.owes_wrap {
            self.next_row();
        }
        self.row[self.cursor] = ch;
        if self.cursor + 1 < COLUMNS {
            self.cursor += 1;
        } else if matches!(self.wrap, Wrap::OnTheNextLetter) {
            self.owes_wrap = true;
        } else {
            self.next_row();
        }
    }

    fn next_row(&mut self) {
        self.line += 1;
        self.row = vec![' '; COLUMNS];
        self.cursor = 0;
        self.owes_wrap = false;
        if matches!(self.wrap, Wrap::WithMark) {
            self.row[0] = '>';
            self.cursor = 2;
        }
    }

    fn screen(&self) -> Screen<'_> {
        Screen { cursor: Spot { line: self.line, column: self.cursor, history: 0 }, columns: COLUMNS, row: &self.row }
    }
}

/// What the pane tells of the cursor's place: at the prompt, `command` is none; elsewhere it is the stamp of the last command.
fn facts(at_prompt: bool) -> Facts<'static> {
    Facts { on: true, round_trip: Some(TRIP), password: false, alt_screen: false, at_prompt, program: "zsh", command: if at_prompt { None } else { Some(7) } }
}

/// Whether what stands ahead is what the host is about to print, from where its cursor is: the letters it has not printed yet, in the order they
/// were typed. A guess that draws anything else on the screen is a fault whatever it does after.
fn stands_where_the_host_prints(ahead: &Ahead, host: &Host) -> bool {
    let Some((spot, text)) = ahead.letters() else { return true };
    let next = host.due.iter().map(|(_, ch)| *ch).take(text.chars().count());
    spot.line == host.line && spot.column == host.cursor && next.eq(text.chars())
}

/// What typing `KEYS` letters, one every `KEY_EVERY` ms, came to: how many keys of the last five seconds were shown ahead of the host, how many keys
/// those were, the first key at which the guess was held against the host, and how many times it drew letters where the host would not print them.
fn type_across(wrap: Wrap) -> (usize, usize, Option<u64>, usize) {
    let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(wrap));
    let (mut shown, mut keys, mut distrusted, mut wrong) = (0, 0, None, 0);
    let last_five_seconds = KEYS - 5_000 / KEY_EVERY;
    for key in 0..KEYS {
        let now = base + Duration::from_millis(key * KEY_EVERY);
        host.advance(now);
        // A host that wraps without a mark is one long line of the prompt's command; one that marks the new row is a row of its own.
        let at_prompt = !matches!(wrap, Wrap::WithMark) || host.line == PROMPT_LINE;
        let ch = (b'a' + (key % 26) as u8) as char;
        let verdict = ahead.typed(ch, &facts(at_prompt), &host.screen(), now);
        host.gets(ch, now);
        if !stands_where_the_host_prints(&ahead, &host) {
            wrong += 1;
        }
        if ahead.distrusts(now) && distrusted.is_none() {
            distrusted = Some(key);
        }
        if key >= last_five_seconds {
            keys += 1;
            shown += usize::from(verdict == Verdict::Shown);
        }
    }
    (shown, keys, distrusted, wrong)
}

#[test]
fn typing_that_goes_on_across_the_end_of_a_row_is_shown_ahead_again_on_the_next_row_without_a_pause() {
    for wrap in [Wrap::AtOnce, Wrap::OnTheNextLetter] {
        let (shown, keys, distrusted, wrong) = type_across(wrap);
        assert_eq!(distrusted, None, "{wrap:?}: the host printed every letter as it was shown, so nothing is held against it");
        assert_eq!(wrong, 0, "{wrap:?}: every letter that was drawn stood where the host printed it");
        // Four rows have gone by when the last five seconds begin: a guess that comes back only at a pause of half a second shows none of them.
        assert!(shown * 100 >= keys * 40, "{wrap:?}: {shown} of the {keys} keys of the last five seconds were shown ahead of the host");
    }
}

#[test]
fn a_host_that_begins_the_new_row_with_a_mark_of_its_own_is_not_guessed_after_but_is_never_blamed() {
    let (_, _, distrusted, wrong) = type_across(Wrap::WithMark);
    assert_eq!(distrusted, None, "the letters were counted into the wrong cells and the count was dropped, not the program's word");
    assert_eq!(wrong, 0);
}

/// A terminal as the window has it for a shell that says where its prompt is (`OSC 133`), and what feeds it.
struct Shell {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

struct Quiet;
impl EventListener for Quiet {}

struct Size(usize, usize);
impl alacritty_terminal::grid::Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

impl Shell {
    fn new(columns: usize, rows: usize) -> Shell {
        Shell { term: Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(columns, rows), Quiet), parser: Processor::new(), taps: Taps::default() }
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }
}

#[test]
fn a_command_that_goes_on_in_the_row_below_is_still_typed_at_the_prompt() {
    let mut shell = Shell::new(20, 6);
    shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(at_prompt(&shell.term));
    // Longer than the row: the terminal wraps it and the cursor is on the next row, in the same command.
    shell.feed("abcdefghijklmnopqrstuvwxyz");
    assert!(shell.term.grid().cursor.point.line.0 > 0, "the command went on in the row below");
    assert!(at_prompt(&shell.term), "that row is where the rest of the command is typed");
    // Sent: the next row is not a prompt, and a new row without a mark is none either.
    shell.feed("\x1b]133;C\x07\r\nfile.txt\r\n");
    assert!(!at_prompt(&shell.term));
}
