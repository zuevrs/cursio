//! Echo at once on a pane of another computer (the setting `remote_echo`).
//!
//! A key typed into a pane on a Computer goes to the host, the host's program prints the letter, and the new picture of the screen comes
//! back. On a link that takes a fifth of a second each way the letter shows up late and typing feels like wading. While the link is slow
//! (`SLOW`, the round trip that `Session::round_trip` measured) a plain letter is therefore shown at once, dim and underlined, where the
//! host is about to print it, and the host's own echo takes its place. It is a guess, so it is made only where the guess is safe, and it
//! is never believed against the screen:
//!
//! - only at a shell prompt that said where it is (OSC 133: the cursor stands on the row the last prompt ended on, at or after where the
//!   command begins, and no command was sent from that prompt), or in a program that has already echoed a letter typed in it since the
//!   line began (`proven`). The first letters typed in a program are sent as they always were and only kept in mind (`Verdict::Watching`);
//!   when the host prints the first of them they are shown with the ones that follow. So what a program does not echo (a `read -s`, a
//!   login, a menu that takes `j` as a command, a program that carries the keys to a third computer) is never drawn, not even for a moment;
//! - never for a key that is not one plain letter: an arrow, Return, Backspace, Tab and any chord show nothing, end what a program was
//!   believed to echo, and nothing is guessed again until the key has had time to take its effect (`pressed`). Return alone leaves the
//!   letters that are already shown where they are, for the host is going to print them before it runs the line. A paste and the text of
//!   an input method are not letters of a key and never come through here;
//! - never while the program reads a password (the server's word `waits_for_password`: its echo is off), and what was shown goes at once;
//! - never past the room the row has: a cell right of the cursor that is not blank (a suggestion of the shell, text that is to be pushed
//!   along) or the last column stops it, and no more than `MOST_AHEAD` letters stand ahead of the host. A letter typed at the end of the row
//!   is not drawn but it is not lost track of either: the host prints it in its turn, below the row where it wraps, so while a person
//!   keeps typing across the end of a row nothing is blocked, and once the host has printed the first of those letters at the start of the
//!   next row (or, where it has not yet, the first one it prints) the rest are drawn there (`wrapped`);
//! - and it never lasts: the letters shown are compared, as the host's cursor moves, with what the host printed. A letter that the host
//!   printed as another, or that it has not printed in twice the round trip (and no less than half a second), takes everything shown with
//!   it, makes the program's proof void, and nothing is shown for `DISTRUST`. The real screen is drawn on the next frame with nothing laid
//!   over it, so a wrong guess is never left on the screen and nothing is drawn twice.
//!
//! The first half of this file decides and remembers. It reads no terminal and no clock of its own (the caller gives the facts and the
//! time), so each rule above is a test of it with a stand-in host that echoes after a delay, echoes something else, never echoes, or
//! reads a password. The second half reads the facts off the emulator's screen (`Snapshot`, `at_prompt`, `command_stamp`).
//! `view::echo` gathers the rest from the pane; `element` draws what `letters` says and shifts the cursor after it.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::{Term, TermMode};
use std::time::{Duration, Instant};

/// A link whose round trip is longer than this is slow enough to show a letter before the host has printed it. On a faster link the
/// echo is back before the eye sees a gap, and nothing is guessed.
pub const SLOW: Duration = Duration::from_millis(80);

/// No more letters than this stand ahead of the host: past it the host is far behind, and what is typed waits for it as it always did.
pub const MOST_AHEAD: usize = 24;

/// A letter is given twice the round trip to come back, and never less than this nor more than `MOST_WAIT`.
const LEAST_WAIT: Duration = Duration::from_millis(500);
const MOST_WAIT: Duration = Duration::from_secs(3);

/// After a letter that the host did not print as it was shown, nothing is shown for this long.
const DISTRUST: Duration = Duration::from_secs(30);

/// How long what was typed is given to be back: twice the round trip, between `LEAST_WAIT` and `MOST_WAIT`.
fn settle_time(trip: Duration) -> Duration {
    (trip * 2).clamp(LEAST_WAIT, MOST_WAIT)
}

/// A place on the host's screen that stays that place while the text scrolls: the line (0 is the top of the live screen), the column,
/// and how many lines of history lay above the screen then (it changes when the screen scrolls, so a row that was pushed up is not
/// mistaken for the same row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub line: i32,
    pub column: usize,
    pub history: usize,
}

/// Why a letter was not shown, for the tests and for a script that asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The setting is off.
    Off,
    /// The link is not known to be slow: a server on this Mac, a round trip not measured lately, or one under `SLOW`.
    NotSlow,
    /// The program reads a password.
    Password,
    /// What was typed is not one letter that a program echoes where the cursor is: a control, a wide or a combining letter.
    NotALetter,
    /// A letter was not as the host printed it a moment ago.
    Distrust,
    /// A key was typed whose effect on the line is not back yet, so where the next letter goes is not known.
    Behind,
    /// The cells where the letter would stand are not blank, or are at the edge of the row.
    NoRoom,
    /// `MOST_AHEAD` letters stand ahead of the host already.
    TooMany,
}

/// What `typed` decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The letter is shown at once.
    Shown,
    /// The program has not echoed a letter typed in it yet: this one is only kept in mind, and is shown if the host prints the first.
    Watching,
    /// The letter is not shown.
    Not(Why),
}

/// What the pane knows when a key is typed.
#[derive(Clone, Debug)]
pub struct Facts<'a> {
    /// The setting `remote_echo`.
    pub on: bool,
    /// The round trip of the link (`Session::round_trip`): none for a server on this Mac and for a measure that is old.
    pub round_trip: Option<Duration>,
    /// The program reads a password: the server says its echo is off.
    pub password: bool,
    /// The program has its own screen (a pager, an editor).
    pub alt_screen: bool,
    /// The cursor is at a shell prompt that said where it is (OSC 133), with no command sent from it.
    pub at_prompt: bool,
    /// What runs in the pane, as the server says it.
    pub program: &'a str,
    /// The stamp of the shell's last `OSC 133;C` (which command it is), where it is not at its prompt: what one command echoed is not
    /// believed of the next one.
    pub command: Option<u64>,
}

/// The host's screen as far as the guess needs it.
#[derive(Clone, Debug)]
pub struct Screen<'a> {
    /// Where the host's cursor is.
    pub cursor: Spot,
    /// The width of the screen.
    pub columns: usize,
    /// The characters of the cursor's row, one for each column, a blank where there is none.
    pub row: &'a [char],
}

/// Which program, on which screen, in which command of the shell: what a proof is of.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Who {
    program: String,
    alt_screen: bool,
    command: Option<u64>,
}

impl Who {
    fn of(facts: &Facts) -> Who {
        Who { program: facts.program.to_string(), alt_screen: facts.alt_screen, command: facts.command }
    }
}

/// A letter that was typed and sent, and that the host has not printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Letter {
    ch: char,
    at: Instant,
}

/// What a pane has of its guesses.
#[derive(Debug, Default)]
pub struct Ahead {
    /// The letters typed and sent that the host has not printed, the oldest first. They stand from `from` on.
    pending: Vec<Letter>,
    from: Spot,
    /// Whether `pending` is drawn: it is where the guess is safe. Letters typed in a program that has not echoed yet are kept and not drawn.
    visible: bool,
    /// What `pending` was typed into.
    who: Option<Who>,
    /// How long the oldest of them is given.
    wait: Duration,
    /// The program that echoed a letter typed in it since the line began: what is typed in it may be shown.
    proven: Option<Who>,
    /// A key that moves things was typed, or a letter that is not tracked was sent: nothing is shown until its effect is back.
    blocked_until: Option<Instant>,
    /// Nothing is shown until then (a letter was not as the host printed it).
    distrust_until: Option<Instant>,
    /// How many of the last letters of `pending` were typed past the end of the row: they are kept and not drawn, for the host prints them where it
    /// wraps, on the next row.
    held: usize,
    /// Where `pending` begins was counted after a wrap and not read off the screen yet: a letter that the host prints as another there is no proof
    /// against the program, only against the count.
    counted: bool,
    /// `pending` was carried over a wrap: letters that are on their way are known only through it, so if it is lost nothing is guessed for a round trip.
    after_wrap: bool,
}

/// Whether a character is one plain letter of the width of one cell that a program echoes as it is: not a control, not a letter that is
/// wide, a mark that joins the one before it, or one that is not drawn.
pub fn simple(ch: char) -> bool {
    if ch.is_control() || ch == '\u{7f}' {
        return false;
    }
    let joins = matches!(ch as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x0610..=0x061A | 0x064B..=0x065F | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x20D0..=0x20FF | 0xFE00..=0xFE0F
        | 0xFE20..=0xFE2F | 0xFEFF | 0xE0100..=0xE01EF);
    if joins {
        return false;
    }
    // A wide letter takes two cells and the host's cursor moves by two: it is left to the host.
    crate::suggest::width(ch) == 1
}

/// Whether the cells from the cursor on are blank for `need` letters, with one more blank after them and not the last column, which is
/// where a shell wraps.
fn has_room(screen: &Screen, need: usize) -> bool {
    let from = screen.cursor.column;
    let end = from + need;
    end + 1 < screen.columns && screen.row.get(from..=end).is_some_and(|cells| cells.iter().all(|cell| *cell == ' ' || *cell == '\0'))
}

/// Whether the end of the row is all that stops `need` letters from standing where the cursor is: the rest of the row is blank, and the letters
/// reach its last column, where a shell wraps. A suggestion of the shell right of the cursor stops them for another reason. A terminal's own wrap
/// leaves the cursor on the last cell over the letter it has just printed there until the next letter comes: that letter is the end of the row, not
/// something in the way.
fn row_end_stops(screen: &Screen, need: usize) -> bool {
    let from = screen.cursor.column;
    let blank = |cell: &char| *cell == ' ' || *cell == '\0';
    let full = from + 1 == screen.columns && screen.row.get(from).is_some_and(|cell| !blank(cell));
    let rest = if full { from + 1 } else { from };
    from + need + 1 >= screen.columns && screen.row.get(rest..).is_some_and(|cells| cells.iter().all(blank))
}

impl Ahead {
    /// A plain letter was typed and sent. What the host has printed since comes first (`settle`), then the guess is made or refused.
    /// A letter that is not shown is sent all the same: this never holds a key back or sends one that was not typed.
    pub fn typed(&mut self, ch: char, facts: &Facts, screen: &Screen, now: Instant) -> Verdict {
        self.settle(screen, now);
        if !facts.on {
            self.sent_untracked(now);
            return Verdict::Not(Why::Off);
        }
        let Some(trip) = facts.round_trip.filter(|trip| *trip > SLOW) else {
            self.sent_untracked(now);
            return Verdict::Not(Why::NotSlow);
        };
        if facts.password {
            self.proven = None;
            self.sent_untracked(now);
            return Verdict::Not(Why::Password);
        }
        if !simple(ch) {
            self.pressed(false, Some(trip), now);
            return Verdict::Not(Why::NotALetter);
        }
        let wait = settle_time(trip);
        if self.distrusts(now) {
            return Verdict::Not(Why::Distrust);
        }
        if self.is_blocked(now) {
            // The letter is on its way and the line is not as the host has it: where the next one goes is not known for a round trip.
            self.block(now, wait);
            return Verdict::Not(Why::Behind);
        }
        let who = Who::of(facts);
        let proven = facts.at_prompt || self.proven.as_ref() == Some(&who);
        if !self.pending.is_empty() && (self.who.as_ref() != Some(&who) || (self.visible != proven && !self.counted)) {
            // What was typed was typed into another program or another state: it is not carried on.
            let after_wrap = self.after_wrap;
            self.forget();
            if after_wrap {
                // Letters that were on their way past the end of the row are not known any more: nothing is guessed until they are back.
                self.block(now, wait);
                return Verdict::Not(Why::Behind);
            }
        }
        if self.pending.len() >= MOST_AHEAD {
            self.block(now, wait);
            return Verdict::Not(Why::TooMany);
        }
        if self.pending.is_empty() {
            self.from = screen.cursor;
            self.who = Some(who);
            self.wait = wait;
            self.visible = false;
        }
        if self.counted {
            // The place was counted after a wrap and the host has not printed a letter there yet: what is typed is kept, and drawn once it has.
            self.pending.push(Letter { ch, at: now });
            return Verdict::Watching;
        }
        if !proven {
            self.pending.push(Letter { ch, at: now });
            return Verdict::Watching;
        }
        if !has_room(screen, self.pending.len() + 1) {
            // What is shown stays until the host prints it, and nothing more is drawn. A letter that goes past the end of the row is still kept: the host
            // prints it in its turn, on the next row where it wraps, so where the following letters go stays known and typing that goes on across the end
            // of the row is not held up (a key that renewed the block at each letter held it up for as long as the typing went on).
            if self.visible && !self.pending.is_empty() && row_end_stops(screen, self.pending.len() + 1) {
                self.pending.push(Letter { ch, at: now });
                self.held += 1;
                return Verdict::Not(Why::NoRoom);
            }
            self.block(now, wait);
            return Verdict::Not(Why::NoRoom);
        }
        self.visible = true;
        self.pending.push(Letter { ch, at: now });
        Verdict::Shown
    }

    /// A key that is not one plain letter was typed (an arrow, Backspace, Tab, a chord, or Return when `enter` is true), with the round
    /// trip of the link: it may change the line in a way that is not known until the host has printed it. What was shown goes (Return
    /// leaves it: the host is going to print the letters before it runs the line), what a program was believed to echo is not believed
    /// any more, and nothing is guessed until the key has had time to take its effect.
    pub fn pressed(&mut self, enter: bool, round_trip: Option<Duration>, now: Instant) {
        self.proven = None;
        if !(enter && self.visible) {
            self.forget();
        }
        if let Some(trip) = round_trip.filter(|trip| *trip > SLOW) {
            self.block(now, settle_time(trip));
        }
    }

    /// The host's screen has changed (or time has passed): the letters it has printed are taken off the guess, one by one. A letter it
    /// printed as another, or has not printed in time, takes the whole guess with it and the program's proof.
    pub fn settle(&mut self, screen: &Screen, now: Instant) {
        if self.pending.is_empty() {
            return;
        }
        if screen.cursor.line != self.from.line || screen.cursor.history != self.from.history || screen.cursor.column < self.from.column {
            // The host did something else (a new prompt, output, a clear): it is not a wrong guess, only no guess any more. Where letters were typed
            // past the end of the row it may only have wrapped, and then the guess goes on below.
            if !self.wrapped(screen, now) {
                self.forget();
                return;
            }
        }
        let advanced = screen.cursor.column - self.from.column;
        let came = advanced.min(self.pending.len());
        for (at, letter) in self.pending.iter().take(came).enumerate() {
            if screen.row.get(self.from.column + at) != Some(&letter.ch) {
                if self.counted {
                    // The place was counted and not read: it is the count that was wrong, and nothing is held against the program.
                    let wait = self.wait;
                    self.forget();
                    self.block(now, wait);
                } else {
                    self.miss(now);
                }
                return;
            }
        }
        if came > 0 {
            self.counted = false;
        }
        let was_kept_in_mind = !self.visible;
        self.pending.drain(..came);
        self.held = self.held.min(self.pending.len());
        self.from.column += came;
        if came > 0 && was_kept_in_mind {
            // The program printed a letter that was typed in it: it echoes, and what was typed since is shown now.
            self.proven = self.who.clone();
            self.visible = !self.pending.is_empty();
            if self.visible && !has_room(screen, self.pending.len()) {
                self.forget();
                return;
            }
        }
        if advanced > came {
            // The host printed more than was typed (letters typed before the setting was on, its own output): the rest is not believed.
            self.forget();
            return;
        }
        if self.pending.is_empty() {
            self.visible = false;
            self.who = None;
            self.held = 0;
            self.counted = false;
            self.after_wrap = false;
            return;
        }
        if self.pending.first().is_some_and(|first| now.saturating_duration_since(first.at) > self.wait) {
            if self.visible {
                self.miss(now);
            } else {
                // A program that does not print what is typed in it: nothing was drawn, nothing is held against it.
                let (wait, counted) = (self.wait, self.counted);
                self.forget();
                if counted {
                    // Its letters were on their way past the end of the row, and where they went is not known now.
                    self.block(now, wait);
                }
            }
        }
    }

    /// The host's cursor is on the next row while letters typed past the end of the row are on their way: it wrapped, and prints what it has not
    /// printed yet from the start of the new row. The letters that went to the old row and those that the host has printed on the new one are taken
    /// off and the rest stand from where its cursor is, in the order they were typed. The letters on the new row are read against those that were
    /// typed; where there are none yet the place is only counted, nothing is drawn, and the first letter the host prints settles it (`counted`).
    /// False where it was not that: the letters on their way are not known any more, so nothing is guessed for a round trip.
    fn wrapped(&mut self, screen: &Screen, now: Instant) -> bool {
        if !self.visible || self.held == 0 {
            return false;
        }
        let (cursor, from) = (screen.cursor, self.from);
        let next_row = (cursor.line == from.line + 1 && cursor.history == from.history) || (cursor.line == from.line && cursor.history == from.history + 1);
        // The letters that the old row had room for, and those of the new row that the host has printed already.
        let old_row = screen.columns.saturating_sub(from.column);
        let printed = cursor.column;
        let left = self.pending.len().checked_sub(old_row + printed);
        let right_place = next_row
            && left.is_some_and(|left| {
                let as_typed = self.pending.iter().skip(old_row).take(printed).enumerate().all(|(at, letter)| screen.row.get(at) == Some(&letter.ch));
                as_typed && (left == 0 || has_room(screen, left))
            });
        if !right_place {
            let wait = self.wait;
            self.block(now, wait);
            return false;
        }
        self.pending.drain(..old_row + printed);
        self.from = cursor;
        self.held = 0;
        self.after_wrap = true;
        if printed > 0 {
            // The host printed the first of the letters typed past the end of the row where the count said it would: it echoes there.
            self.proven = self.who.clone();
        } else {
            self.visible = false;
            self.proven = None;
            self.counted = true;
        }
        true
    }

    /// A key was sent that this pane did not follow (the setting is off, the link is not known to be slow, the program reads a password):
    /// what stood ahead goes, and where the next letter goes is not known until what is on its way has been printed, which a link that is
    /// slow takes at least `LEAST_WAIT` to do.
    pub fn sent_untracked(&mut self, now: Instant) {
        self.forget();
        self.block(now, LEAST_WAIT);
    }

    /// What was shown and what was kept in mind go, and nothing is held against the program: a key that is not a letter was typed, the
    /// link is not slow, or the screen was taken over.
    pub fn forget(&mut self) {
        self.pending.clear();
        self.visible = false;
        self.who = None;
        self.held = 0;
        self.counted = false;
        self.after_wrap = false;
    }

    /// A letter was not as the host printed it: everything shown goes, the program's proof with it, and nothing is shown for a while.
    fn miss(&mut self, now: Instant) {
        self.forget();
        self.proven = None;
        self.distrust_until = Some(now + DISTRUST);
    }

    /// Nothing is guessed for `wait` from `now`, or for as long as it already was.
    fn block(&mut self, now: Instant, wait: Duration) {
        let until = now + wait;
        self.blocked_until = Some(self.blocked_until.map_or(until, |old| old.max(until)));
    }

    fn is_blocked(&self, now: Instant) -> bool {
        self.blocked_until.is_some_and(|until| now < until)
    }

    /// What is on the screen ahead of the host and where it begins, for the pane to draw dim and underlined. None when nothing is.
    pub fn letters(&self) -> Option<(Spot, String)> {
        let drawn = self.pending.len().saturating_sub(self.held);
        (self.visible && drawn > 0).then(|| (self.from, self.pending.iter().take(drawn).map(|letter| letter.ch).collect()))
    }

    /// Whether a letter stands ahead of the host on the screen: the pane asks for frames while one does, so that it is taken back when
    /// its time is over even if the host says nothing.
    pub fn is_ahead(&self) -> bool {
        self.visible && self.pending.len() > self.held
    }

    /// Whether anything is kept of what was typed (shown or not), which the screen has to be read for.
    pub fn is_tracking(&self) -> bool {
        !self.pending.is_empty()
    }

    /// How many letters are kept in mind and not shown, for a script's `describe`: all of them where nothing is drawn, and the ones typed past
    /// the end of the row where the rest are.
    pub fn watched(&self) -> usize {
        if self.visible { self.held } else { self.pending.len() }
    }

    /// Whether the program in `facts` has echoed a letter that was typed in it since the line began.
    #[cfg(test)]
    pub fn trusts(&self, facts: &Facts) -> bool {
        self.proven.as_ref() == Some(&Who::of(facts))
    }

    /// What a script's `describe` says of the pane: the letters that stand ahead, those that are only kept in mind, and a spell of
    /// no guessing. Nothing for a pane that has none of them.
    pub fn describe(&self, now: Instant) -> Option<String> {
        let mut words = Vec::new();
        if let Some((_, text)) = self.letters() {
            words.push(format!("ahead {text:?}"));
        }
        if self.watched() > 0 {
            words.push(format!("watching {}", self.watched()));
        }
        if self.distrusts(now) {
            words.push("distrust".to_string());
        }
        (!words.is_empty()).then(|| words.join(", "))
    }

    /// Whether nothing is shown for a while, because the host did not print a letter as it was shown.
    pub fn distrusts(&self, now: Instant) -> bool {
        self.distrust_until.is_some_and(|until| now < until)
    }
}

// ---- what the emulator's screen says ---------------------------------------------------------------------------------------------------

/// The host's screen as the guess reads it: where its cursor is and what its row holds.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub cursor: Spot,
    pub columns: usize,
    pub row: Vec<char>,
}

impl Snapshot {
    /// The cursor's row of a screen, or nothing when the pane is scrolled back or the program hides the cursor: that is not where a
    /// typed letter goes, and nothing is compared or drawn.
    pub fn of<T: EventListener>(term: &Term<T>) -> Option<Snapshot> {
        let grid = term.grid();
        if grid.display_offset() != 0 || !term.mode().contains(TermMode::SHOW_CURSOR) {
            return None;
        }
        let cursor = grid.cursor.point;
        let columns = grid.columns();
        let row = (0..columns).map(|column| grid[cursor.line][Column(column)].c).collect();
        Some(Snapshot { cursor: Spot { line: cursor.line.0, column: cursor.column.0, history: grid.history_size() }, columns, row })
    }

    pub fn screen(&self) -> Screen<'_> {
        Screen { cursor: self.cursor, columns: self.columns, row: &self.row }
    }
}

/// Whether the cursor stands where a command is typed at a shell prompt that said where it is (`OSC 133`): on the row the last prompt
/// ended on, at or after the column the command begins at, or on a row below it that the same command went on in (it was longer than the
/// row), and no command was sent from that prompt. A shell that says nothing is never at its prompt as far as this goes.
pub fn at_prompt<T: EventListener>(term: &Term<T>) -> bool {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return false;
    }
    let grid = term.grid();
    let cursor = grid.cursor.point;
    let first = crate::lines::line_start(term, cursor.line);
    crate::marks::scan(grid, first, first)
        .first()
        .is_some_and(|mark| !mark.is_executed() && (first != cursor.line || cursor.column.0 >= usize::from(mark.column)))
}

/// The stamp of the last command that the shell said it ran (`OSC 133;C`), which says which command is in front. None when the shell
/// says nothing.
pub fn command_stamp<T: EventListener>(term: &Term<T>) -> Option<u64> {
    crate::marks::marks(term).iter().rev().find_map(|mark| mark.started)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMNS: usize = 80;
    const TRIP: Duration = Duration::from_millis(200);

    /// A host that prints what is typed after a delay, prints something else, or prints nothing: the far end of a slow link, as far as the
    /// guess can see it.
    struct Host {
        row: Vec<char>,
        cursor: usize,
        line: i32,
        history: usize,
        due: Vec<(Instant, char)>,
        reply: Reply,
    }

    #[derive(Clone, Copy)]
    enum Reply {
        Echo,
        Other(char),
        Never,
    }

    impl Host {
        /// A host at a prompt `$ `: the cursor after it, the rest of the row blank.
        fn at_prompt(reply: Reply) -> Host {
            let mut row = vec![' '; COLUMNS];
            row[0] = '$';
            Host { row, cursor: 2, line: 5, history: 0, due: Vec::new(), reply }
        }

        /// What the host prints for a key is back one round trip after the key was typed.
        fn gets(&mut self, ch: char, typed_at: Instant) {
            match self.reply {
                Reply::Echo => self.due.push((typed_at + TRIP, ch)),
                Reply::Other(other) => self.due.push((typed_at + TRIP, other)),
                Reply::Never => {}
            }
        }

        /// Everything that is back by `now` is on the screen.
        fn advance(&mut self, now: Instant) {
            let due = std::mem::take(&mut self.due);
            for (at, ch) in due {
                if at <= now {
                    self.row[self.cursor] = ch;
                    self.cursor += 1;
                } else {
                    self.due.push((at, ch));
                }
            }
        }

        fn screen(&self) -> Screen<'_> {
            Screen { cursor: Spot { line: self.line, column: self.cursor, history: self.history }, columns: COLUMNS, row: &self.row }
        }
    }

    fn facts(at_prompt: bool) -> Facts<'static> {
        Facts { on: true, round_trip: Some(TRIP), password: false, alt_screen: false, at_prompt, program: "zsh", command: None }
    }

    fn at(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    /// Types `ch` at `now`, as the pane does: the host is brought up to `now` first, then the key is typed and sent.
    fn type_at(ahead: &mut Ahead, host: &mut Host, ch: char, facts: &Facts, now: Instant) -> Verdict {
        host.advance(now);
        let verdict = ahead.typed(ch, facts, &host.screen(), now);
        host.gets(ch, now);
        verdict
    }

    fn shown_text(ahead: &Ahead) -> String {
        ahead.letters().map(|(_, text)| text).unwrap_or_default()
    }

    #[test]
    fn a_letter_typed_at_a_prompt_on_a_slow_link_is_shown_where_the_host_will_print_it() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        assert_eq!(type_at(&mut ahead, &mut host, 'l', &facts(true), base), Verdict::Shown);
        let (spot, text) = ahead.letters().expect("a letter stands ahead");
        assert_eq!((spot, text.as_str()), (Spot { line: 5, column: 2, history: 0 }, "l"));
        assert!(ahead.is_ahead());
        // The next one stands after it, though the host's cursor has not moved.
        assert_eq!(type_at(&mut ahead, &mut host, 's', &facts(true), at(base, 30)), Verdict::Shown);
        assert_eq!(shown_text(&ahead), "ls");
        assert_eq!(ahead.letters().unwrap().0.column, 2);
    }

    #[test]
    fn the_hosts_echo_takes_the_place_of_what_was_shown_one_letter_at_a_time_and_nothing_is_held_against_it() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        for (ms, ch) in [(0, 'l'), (40, 's'), (80, ' ')] {
            assert_eq!(type_at(&mut ahead, &mut host, ch, &facts(true), at(base, ms)), Verdict::Shown);
        }
        assert_eq!(shown_text(&ahead), "ls ");
        // The first echo is back at 200 ms, the second at 240, the third at 280.
        host.advance(at(base, 210));
        ahead.settle(&host.screen(), at(base, 210));
        assert_eq!((shown_text(&ahead).as_str(), ahead.letters().unwrap().0.column), ("s ", 3));
        host.advance(at(base, 250));
        ahead.settle(&host.screen(), at(base, 250));
        assert_eq!(shown_text(&ahead), " ");
        host.advance(at(base, 290));
        ahead.settle(&host.screen(), at(base, 290));
        assert!(!ahead.is_ahead() && ahead.letters().is_none() && !ahead.is_tracking());
        assert!(!ahead.distrusts(at(base, 290)), "a guess that came true is nothing to hold against it");
        assert_eq!(type_at(&mut ahead, &mut host, 'x', &facts(true), at(base, 300)), Verdict::Shown);
    }

    #[test]
    fn a_host_that_prints_something_else_takes_back_what_was_shown_and_is_not_believed_for_a_while() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Other('#')));
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), base), Verdict::Shown);
        assert_eq!(type_at(&mut ahead, &mut host, 'b', &facts(true), at(base, 20)), Verdict::Shown);
        host.advance(at(base, 230));
        ahead.settle(&host.screen(), at(base, 230));
        assert!(ahead.letters().is_none(), "the real screen is all that is drawn now");
        assert!(ahead.distrusts(at(base, 230)));
        assert_eq!(type_at(&mut ahead, &mut host, 'c', &facts(true), at(base, 240)), Verdict::Not(Why::Distrust));
        assert_eq!(type_at(&mut ahead, &mut host, 'd', &facts(true), at(base, 29_000)), Verdict::Not(Why::Distrust));
        // Thirty seconds after the wrong letter, the host is believed again.
        let mut calm = Host::at_prompt(Reply::Echo);
        assert_eq!(type_at(&mut ahead, &mut calm, 'e', &facts(true), at(base, 31_000)), Verdict::Shown);
    }

    #[test]
    fn a_host_that_never_prints_is_given_twice_the_round_trip_and_then_the_letters_are_taken_back() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), base), Verdict::Shown);
        host.advance(at(base, 450));
        ahead.settle(&host.screen(), at(base, 450));
        assert!(ahead.is_ahead(), "twice the round trip is 400 ms, and no less than half a second is given");
        ahead.settle(&host.screen(), at(base, 520));
        assert!(!ahead.is_ahead());
        assert!(ahead.distrusts(at(base, 520)));
        assert_eq!(type_at(&mut ahead, &mut host, 'b', &facts(true), at(base, 600)), Verdict::Not(Why::Distrust));
    }

    #[test]
    fn a_password_prompt_shows_nothing_and_takes_back_what_was_shown() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), base), Verdict::Shown);
        let password = Facts { password: true, ..facts(true) };
        assert_eq!(type_at(&mut ahead, &mut host, 'b', &password, at(base, 50)), Verdict::Not(Why::Password));
        assert!(ahead.letters().is_none(), "what was shown goes the moment the program stops echoing");
        // Not even a shell prompt that says where it is can show a letter while the echo is off, however often it is typed.
        for ms in [60, 70, 80] {
            assert_eq!(type_at(&mut ahead, &mut host, 'x', &password, at(base, ms)), Verdict::Not(Why::Password));
        }
        assert!(ahead.letters().is_none() && !ahead.is_tracking());
        // And a program that was believed to echo is not believed once its echo is off.
        let program = Facts { program: "python3", password: true, ..facts(false) };
        assert_eq!(ahead.typed('p', &program, &host.screen(), at(base, 90)), Verdict::Not(Why::Password));
        assert!(!ahead.trusts(&program));
        // The password was typed and sent, and its letters are on their way: the line after it is not guessed at for half a second.
        assert_eq!(type_at(&mut ahead, &mut host, 'l', &facts(true), at(base, 200)), Verdict::Not(Why::Behind));
    }

    #[test]
    fn nothing_is_shown_unless_the_setting_is_on_and_the_link_is_known_to_be_slow() {
        let (base, mut ahead, host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        let key = |ahead: &mut Ahead, facts: &Facts, ms: u64| ahead.typed('a', facts, &host.screen(), at(base, ms));
        assert_eq!(key(&mut ahead, &Facts { on: false, ..facts(true) }, 0), Verdict::Not(Why::Off));
        assert_eq!(key(&mut ahead, &Facts { round_trip: None, ..facts(true) }, 10), Verdict::Not(Why::NotSlow), "a server on this Mac");
        assert_eq!(key(&mut ahead, &Facts { round_trip: Some(SLOW), ..facts(true) }, 20), Verdict::Not(Why::NotSlow), "80 ms is not over 80");
        // A letter that was sent and not followed is on its way: where the next goes is not known for half a second.
        let slow = Facts { round_trip: Some(Duration::from_millis(81)), ..facts(true) };
        assert_eq!(key(&mut ahead, &slow, 30), Verdict::Not(Why::Behind));
        assert_eq!(key(&mut ahead, &slow, 1_000), Verdict::Shown);
        // The link got fast again: what stood ahead goes with the first key that finds it so.
        assert_eq!(key(&mut ahead, &Facts { round_trip: Some(Duration::from_millis(20)), ..facts(true) }, 1_010), Verdict::Not(Why::NotSlow));
        assert!(ahead.letters().is_none());
    }

    #[test]
    fn a_wide_or_combining_letter_is_not_a_letter_of_this_kind_and_is_left_to_the_host() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), base), Verdict::Shown);
        for (ms, odd) in [(10, '\u{4e2d}'), (20, '\u{301}'), (30, '\u{200b}'), (40, '\u{1f600}')] {
            assert_eq!(type_at(&mut ahead, &mut host, odd, &facts(true), at(base, ms)), Verdict::Not(Why::NotALetter), "{odd:?}");
            assert!(ahead.letters().is_none(), "{odd:?} ends what was shown");
            assert!(!ahead.distrusts(at(base, ms)), "an odd letter is not a wrong guess");
        }
    }

    #[test]
    fn a_key_that_is_not_a_letter_ends_what_was_shown_and_nothing_is_guessed_until_it_has_had_its_effect() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), base), Verdict::Shown);
        // Backspace: what was shown goes at once, and the letters typed in the next round trip are not shown (where they go depends on it).
        ahead.pressed(false, Some(TRIP), at(base, 10));
        assert!(ahead.letters().is_none() && !ahead.is_tracking());
        assert_eq!(type_at(&mut ahead, &mut host, 'b', &facts(true), at(base, 20)), Verdict::Not(Why::Behind));
        assert_eq!(type_at(&mut ahead, &mut host, 'c', &facts(true), at(base, 400)), Verdict::Not(Why::Behind), "each letter in flight keeps the block going");
        // 500 ms after the last letter was sent, all of it is back (the host's cursor says so by itself).
        host.advance(at(base, 1_000));
        assert_eq!(type_at(&mut ahead, &mut host, 'd', &facts(true), at(base, 1_000)), Verdict::Shown);
        assert!(!ahead.distrusts(at(base, 1_000)), "a key that is not a letter is nothing to hold against a program");
    }

    #[test]
    fn return_leaves_the_letters_that_stand_ahead_and_the_next_line_waits_for_the_host() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        for (ms, ch) in [(0, 'l'), (30, 's')] {
            assert_eq!(type_at(&mut ahead, &mut host, ch, &facts(true), at(base, ms)), Verdict::Shown);
        }
        ahead.pressed(true, Some(TRIP), at(base, 60));
        assert_eq!(shown_text(&ahead), "ls", "the host prints them before it runs the line");
        // Letters typed after Return are for a line the host has not begun.
        assert_eq!(type_at(&mut ahead, &mut host, 'p', &facts(true), at(base, 100)), Verdict::Not(Why::Behind));
        // The host prints the line and moves on to the next row: nothing is left of the guess, and nothing is held against it.
        host.advance(at(base, 300));
        host.line = 6;
        host.cursor = 2;
        ahead.settle(&host.screen(), at(base, 300));
        assert!(ahead.letters().is_none() && !ahead.distrusts(at(base, 300)));
    }

    #[test]
    fn a_program_shows_nothing_until_it_has_echoed_a_letter_typed_in_it_and_then_shows_what_was_typed_since() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        let program = Facts { program: "python3", ..facts(false) };
        // The first letters go as always and are only kept in mind.
        assert_eq!(type_at(&mut ahead, &mut host, 'p', &program, base), Verdict::Watching);
        assert_eq!(type_at(&mut ahead, &mut host, 'r', &program, at(base, 20)), Verdict::Watching);
        assert!(ahead.letters().is_none() && !ahead.trusts(&program) && ahead.watched() == 2);
        // The echo of the first comes: the program has shown that it echoes a letter that was typed in it, and what is still on its way
        // stands ahead now, with no gap before the next letter.
        host.advance(at(base, 205));
        ahead.settle(&host.screen(), at(base, 205));
        assert!(ahead.trusts(&program));
        assert_eq!((shown_text(&ahead).as_str(), ahead.letters().unwrap().0.column), ("r", 3));
        assert_eq!(type_at(&mut ahead, &mut host, 'i', &program, at(base, 210)), Verdict::Shown);
        assert_eq!(shown_text(&ahead), "ri");
    }

    #[test]
    fn a_program_that_does_not_echo_is_never_drawn_for_a_moment_and_is_not_blamed() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        let program = Facts { program: "ssh", ..facts(false) };
        assert_eq!(type_at(&mut ahead, &mut host, 's', &program, base), Verdict::Watching);
        for ms in [10, 20, 30] {
            assert_eq!(type_at(&mut ahead, &mut host, 'x', &program, at(base, ms)), Verdict::Watching);
            assert!(ahead.letters().is_none() && !ahead.is_ahead());
        }
        // Nothing came back in twice the round trip: they are let go of, and the next letter is watched anew.
        ahead.settle(&host.screen(), at(base, 700));
        assert!(!ahead.is_tracking() && !ahead.distrusts(at(base, 700)));
        assert_eq!(type_at(&mut ahead, &mut host, 'e', &program, at(base, 710)), Verdict::Watching);
        assert!(!ahead.trusts(&program) && ahead.letters().is_none());
    }

    #[test]
    fn what_one_program_echoed_is_not_believed_of_another_of_its_other_screen_or_of_the_next_line() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        let first = Facts { program: "python3", command: Some(1), ..facts(false) };
        type_at(&mut ahead, &mut host, 'a', &first, base);
        host.advance(at(base, 250));
        ahead.settle(&host.screen(), at(base, 250));
        assert!(ahead.trusts(&first));
        let other_program = Facts { program: "node", ..first.clone() };
        let other_screen = Facts { alt_screen: true, ..first.clone() };
        let other_command = Facts { command: Some(2), ..first.clone() };
        for other in [&other_program, &other_screen, &other_command] {
            assert!(!ahead.trusts(other));
            assert_eq!(ahead.typed('b', other, &host.screen(), at(base, 260)), Verdict::Watching);
            ahead.forget();
        }
        // Return ends the line: the next one's first letter is watched again, whatever the program did before.
        ahead.pressed(true, Some(TRIP), at(base, 270));
        assert!(!ahead.trusts(&first));
        assert_eq!(type_at(&mut ahead, &mut host, 'c', &first, at(base, 900)), Verdict::Watching);
    }

    #[test]
    fn a_program_that_printed_a_letter_as_another_loses_its_proof() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        let first = Facts { program: "python3", ..facts(false) };
        type_at(&mut ahead, &mut host, 'a', &first, base);
        host.advance(at(base, 250));
        ahead.settle(&host.screen(), at(base, 250));
        assert_eq!(type_at(&mut ahead, &mut host, 'c', &first, at(base, 300)), Verdict::Shown);
        host.row[host.cursor] = '!';
        host.cursor += 1;
        ahead.settle(&host.screen(), at(base, 320));
        assert!(!ahead.trusts(&first) && ahead.distrusts(at(base, 320)) && ahead.letters().is_none());
    }

    #[test]
    fn nothing_is_shown_where_the_row_has_no_room_for_it() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Echo));
        // A suggestion of the shell stands right of the cursor.
        for (column, ch) in "ls -la".chars().enumerate() {
            host.row[3 + column] = ch;
        }
        assert_eq!(type_at(&mut ahead, &mut host, 'x', &facts(true), base), Verdict::Not(Why::NoRoom));
        // The edge of the row is not a place for a letter either: a shell wraps there.
        let mut edge = Host::at_prompt(Reply::Echo);
        edge.cursor = COLUMNS - 3;
        assert_eq!(type_at(&mut ahead, &mut edge, 'y', &facts(true), at(base, 1_000)), Verdict::Shown);
        // The second would reach the edge: what is shown stays, and nothing is added to it.
        assert_eq!(type_at(&mut ahead, &mut edge, 'z', &facts(true), at(base, 1_005)), Verdict::Not(Why::NoRoom));
        assert_eq!(shown_text(&ahead), "y");
        let mut near = Host::at_prompt(Reply::Echo);
        near.cursor = COLUMNS - 2;
        let mut fresh = Ahead::default();
        assert_eq!(type_at(&mut fresh, &mut near, 'x', &facts(true), base), Verdict::Not(Why::NoRoom));
    }

    #[test]
    fn a_screen_that_moves_on_takes_back_what_was_shown_and_holds_nothing_against_the_program() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        type_at(&mut ahead, &mut host, 'a', &facts(true), base);
        // The host prints a line, and the prompt is on another row.
        host.line = 6;
        ahead.settle(&host.screen(), at(base, 50));
        assert!(ahead.letters().is_none() && !ahead.distrusts(at(base, 50)));
        // The screen scrolled: the same row of the screen is a new row of the text.
        host.line = 5;
        type_at(&mut ahead, &mut host, 'b', &facts(true), at(base, 100));
        host.history = 1;
        ahead.settle(&host.screen(), at(base, 110));
        assert!(ahead.letters().is_none() && !ahead.distrusts(at(base, 110)));
        // The cursor went back to the left (the line was redrawn from its start).
        type_at(&mut ahead, &mut host, 'c', &facts(true), at(base, 120));
        host.cursor = 0;
        ahead.settle(&host.screen(), at(base, 130));
        assert!(ahead.letters().is_none() && !ahead.distrusts(at(base, 130)));
    }

    #[test]
    fn what_the_host_printed_beyond_what_was_typed_is_not_taken_for_its_echo() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        type_at(&mut ahead, &mut host, 'a', &facts(true), base);
        // The host prints two letters, one that was typed and one that was not (typed on another screen, or before the setting was on).
        host.row[2] = 'a';
        host.row[3] = 'z';
        host.cursor = 4;
        ahead.settle(&host.screen(), at(base, 100));
        assert!(ahead.letters().is_none(), "the first came true, the second was never shown: the rest of the guess is not believed");
        assert!(!ahead.distrusts(at(base, 100)));
    }

    #[test]
    fn at_most_so_many_letters_stand_ahead_of_the_host() {
        let (base, mut ahead, mut host) = (Instant::now(), Ahead::default(), Host::at_prompt(Reply::Never));
        for at_ms in 0..MOST_AHEAD as u64 {
            assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), at(base, at_ms)), Verdict::Shown, "{at_ms}");
        }
        assert_eq!(type_at(&mut ahead, &mut host, 'a', &facts(true), at(base, 100)), Verdict::Not(Why::TooMany));
        assert_eq!(shown_text(&ahead).chars().count(), MOST_AHEAD);
    }

    #[test]
    fn a_wide_or_combining_letter_is_not_a_simple_one() {
        for odd in ['\u{4e2d}', '\u{301}', '\u{200d}', '\u{fe0f}', '\u{1f600}', '\n', '\u{7f}', '\u{1b}', '\0'] {
            assert!(!simple(odd), "{odd:?}");
        }
        for plain in ['a', 'Z', '7', ' ', '~', 'é', 'ж', '#'] {
            assert!(simple(plain), "{plain:?}");
        }
    }

    // ---- what the emulator's screen says ----------------------------------------------------------------------------------------------

    mod screen {
        use super::*;
        use crate::osc::{self, Taps};
        use alacritty_terminal::term::Osc52;
        use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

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

        /// A terminal as the window has it, and what feeds it.
        struct Shell {
            term: Term<Quiet>,
            parser: Processor<StdSyncHandler>,
            taps: Taps,
        }

        impl Shell {
            fn new() -> Shell {
                Shell { term: Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(40, 6), Quiet), parser: Processor::new(), taps: Taps::default() }
            }

            fn feed(&mut self, text: &str) {
                osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
            }
        }

        #[test]
        fn the_cursor_is_at_a_prompt_only_where_the_shell_said_so_and_before_a_command_was_sent() {
            let mut shell = Shell::new();
            // A shell that says nothing is never at its prompt.
            shell.feed("$ ");
            assert!(!at_prompt(&shell.term));
            let mut shell = Shell::new();
            shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07");
            assert!(at_prompt(&shell.term), "the cursor is where the command begins");
            shell.feed("ls");
            assert!(at_prompt(&shell.term), "and after it, on the same row");
            shell.feed("\r");
            assert!(!at_prompt(&shell.term), "left of where the command begins is not where a letter goes");
            shell.feed("\x1b]133;C\x07\r\nfile.txt\r\n");
            assert!(!at_prompt(&shell.term), "a command was sent from that prompt, and the cursor is not on its row");
            shell.feed("\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
            assert!(at_prompt(&shell.term), "the next prompt is one again");
        }

        #[test]
        fn the_row_of_the_cursor_and_its_place_are_read_and_a_screen_that_is_not_the_live_one_is_not() {
            let mut shell = Shell::new();
            shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07ab");
            let snapshot = Snapshot::of(&shell.term).expect("the live screen with a cursor");
            assert_eq!(snapshot.cursor, Spot { line: 0, column: 4, history: 0 });
            assert_eq!(snapshot.columns, 40);
            assert_eq!(snapshot.row.iter().take(5).collect::<String>(), "$ ab ");
            // A program that hides its cursor is not typed at.
            shell.feed("\x1b[?25l");
            assert!(Snapshot::of(&shell.term).is_none());
            shell.feed("\x1b[?25h");
            // Nor is a screen that is scrolled back.
            shell.feed(&"line\r\n".repeat(20));
            shell.term.scroll_display(alacritty_terminal::grid::Scroll::Delta(3));
            assert!(Snapshot::of(&shell.term).is_none());
        }

        #[test]
        fn the_stamp_of_the_last_command_says_which_one_is_in_front() {
            let mut shell = Shell::new();
            shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07");
            assert_eq!(command_stamp(&shell.term), None, "nothing was run yet");
            shell.feed("ls\r\x1b]133;C\x07\r\n");
            let first = command_stamp(&shell.term);
            assert!(first.is_some());
            shell.feed("\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07x\r");
            std::thread::sleep(std::time::Duration::from_millis(3));
            shell.feed("\x1b]133;C\x07\r\n");
            assert!(command_stamp(&shell.term) > first, "the next command has a later stamp");
        }

        #[test]
        fn a_screen_of_a_program_with_its_own_screen_is_not_a_prompt() {
            let mut shell = Shell::new();
            shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07");
            assert!(at_prompt(&shell.term));
            shell.feed("\x1b[?1049h");
            assert!(!at_prompt(&shell.term));
        }
    }
}

#[cfg(test)]
mod wrap_tests;
