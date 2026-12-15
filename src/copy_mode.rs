//! Copy mode of a terminal pane (b3462): a cursor that the keyboard moves over the screen and the history behind it, a selection that grows with the cursor,
//! and the keys that copy it. The pointer is not needed: a person who reads a long output with a hand on the keyboard walks to the place, marks a stretch by
//! character, by line or by block, and copies it.
//!
//! The mode is the terminal library's own vi mode on the pane's screen (`Term::toggle_vi_mode`): the library keeps the cursor and the selection where the
//! text is when new output scrolls the screen or the pane is made smaller, draws no cursor of the program while the mode is on, and knows the motions by word,
//! by line, by paragraph and by page. What this file adds is what the library leaves to its window: the table of keys (`TABLE`: Vim's, as tmux's copy mode and
//! Rex's have them), a count in front of a motion, a letter to look for in the line (`f`, `F`, `t`, `T`, and `;` or `,` to go on), a search of the whole
//! history (`/`, `?`, `n`, `N`, the same search as the find bar's), the end of a selection that is swapped (`o`), the line from the cursor to its end (`Y`), and
//! where the pane is put back when the mode ends.
//!
//! The twelve actions of the mode, as the command table of Rex Beta names them: leave (`Action::Exit`), move (`Move`), select (`Select`), swap ends
//! (`SwapEnds`), yank (`Yank`), copy to line end (`YankToLineEnd`), count (`Count`), find (`Find`), find again (`FindAgain`), search (`Search`) and search again
//! (`SearchAgain`); entering the mode is the pane's own command (`copy-mode`), which is why it is not one of these.
//!
//! The palette lists ten lines for the mode (b4267, `PaletteLine`: the ten that Rex Beta's palette has): each is what a key of the table does and is done by the very same `State::run`, so that a
//! line and its key cannot part, and none has a key of its own. Two of them take what they need from the next key, as the palette cannot hand a line an argument: `PaletteLine::Move` waits for a
//! key that moves the cursor and `PaletteLine::Count` for the digits of a count.
//!
//! This file knows no window. A press arrives as a `Press` (`Press::of` reads GPUI's keystroke), `State::press` does it to the screen it is given and says what the
//! pane is to do next (`Step`), and `State::status` says what the pane's badge is to show. GPUI names a key by the Latin letter of its place even on a Russian
//! keyboard (`always_use_command_layout` of its macOS platform), so the table needs no twin for a layout; what a key TYPES (`Press::text`) is what a search or a
//! find looks for, so a find for a Cyrillic letter finds it.

use crate::lines::{self, Logical};
use crate::search::{self, Options};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vi_mode::ViMotion;

pub mod badge;
#[cfg(test)]
mod tests;

/// The most that a typed count may be: a person who types more means "as far as it goes", and a count of millions would only walk a motion that has stopped.
const MOST: u32 = 9_999;

/// How far a move goes. The names are Rex Beta's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    /// The first, the middle and the last row of what the pane shows (`H`, `M`, `L`).
    ScreenTop,
    ScreenMiddle,
    ScreenBottom,
    LineStart,
    LineEnd,
    LineFirstNonBlank,
    /// A word ends at a blank or a bracket or a quote (the double click's own words: a path or an address is one word).
    WordForward,
    WordBackward,
    WordEnd,
    /// A word ends at a blank alone.
    BigWordForward,
    BigWordBackward,
    BigWordEnd,
    ParagraphForward,
    ParagraphBackward,
    PageUp,
    PageDown,
    HalfPageUp,
    HalfPageDown,
    /// The first row of the oldest line that is kept, and the last row of the screen.
    HistoryTop,
    HistoryBottom,
}

/// How a selection reads the two cells it is stretched between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// From the one cell to the other, row by row.
    Char,
    /// Whole rows.
    Line,
    /// The rectangle with the two cells at its corners.
    Block,
}

/// The way a search or a find goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Forward,
    Backward,
}

impl Way {
    fn flipped(self) -> Way {
        match self {
            Way::Forward => Way::Backward,
            Way::Backward => Way::Forward,
        }
    }
}

/// What a key of the table does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Ends the mode, puts the pane back where it was and lets the selection go (`q`, Control-C).
    Exit,
    /// Escape: lets go of a half-typed count, then of the selection, and only then ends the mode, so that the key that clears the screen of a mistake is the key that
    /// leaves when there is none.
    Cancel,
    Move(Motion),
    /// Begins a selection of this kind at the cursor, or changes the kind of the one there is, or lets it go when it is of this kind already.
    Select(Kind),
    /// The cursor goes to the other end of the selection, and the end it left is the one that stays (`o`).
    SwapEnds,
    /// Copies the selection and ends the mode (`y`, Enter).
    Yank,
    /// Copies from the cursor to the end of its line and ends the mode (`Y`).
    YankToLineEnd,
    /// A digit of the number that the next motion is done that many times for.
    Count(u8),
    /// Waits for a letter and goes to it in the line; `till` stops before it.
    Find { way: Way, till: bool },
    /// The last find again (`;`), or the other way (`,`).
    FindAgain { opposite: bool },
    /// Opens the line that a search is typed in.
    Search { way: Way },
    /// The last search again (`n`), or the other way (`N`).
    SearchAgain { opposite: bool },
    /// The first `g` of `gg`.
    Top,
}

/// A key of the table: the key as `Press::symbol` says it, whether Control is held, and what it does.
#[derive(Clone, Copy, Debug)]
pub struct Bind {
    pub ctrl: bool,
    pub key: &'static str,
    pub action: Action,
}

const fn plain(key: &'static str, action: Action) -> Bind {
    Bind { ctrl: false, key, action }
}

const fn ctrl(key: &'static str, action: Action) -> Bind {
    Bind { ctrl: true, key, action }
}

const FORWARD: Way = Way::Forward;
const BACKWARD: Way = Way::Backward;

/// The keys of the mode. A capital letter is the capital (`G` is Shift and `g`), a sign is the sign the key types, and a key that is a word is the word GPUI says
/// (`enter`, `escape`, `pageup`). The table is fixed: it is Vim's, which a person who reaches for this mode already has in the hands.
pub static TABLE: &[Bind] = &[
    plain("escape", Action::Cancel),
    plain("q", Action::Exit),
    ctrl("c", Action::Exit),
    plain("h", Action::Move(Motion::Left)),
    plain("left", Action::Move(Motion::Left)),
    plain("l", Action::Move(Motion::Right)),
    plain("right", Action::Move(Motion::Right)),
    plain("k", Action::Move(Motion::Up)),
    plain("up", Action::Move(Motion::Up)),
    plain("j", Action::Move(Motion::Down)),
    plain("down", Action::Move(Motion::Down)),
    plain("H", Action::Move(Motion::ScreenTop)),
    plain("M", Action::Move(Motion::ScreenMiddle)),
    plain("L", Action::Move(Motion::ScreenBottom)),
    plain("home", Action::Move(Motion::LineStart)),
    plain("$", Action::Move(Motion::LineEnd)),
    plain("end", Action::Move(Motion::LineEnd)),
    plain("^", Action::Move(Motion::LineFirstNonBlank)),
    plain("w", Action::Move(Motion::WordForward)),
    plain("b", Action::Move(Motion::WordBackward)),
    plain("e", Action::Move(Motion::WordEnd)),
    plain("W", Action::Move(Motion::BigWordForward)),
    plain("B", Action::Move(Motion::BigWordBackward)),
    plain("E", Action::Move(Motion::BigWordEnd)),
    plain("}", Action::Move(Motion::ParagraphForward)),
    plain("{", Action::Move(Motion::ParagraphBackward)),
    ctrl("b", Action::Move(Motion::PageUp)),
    plain("pageup", Action::Move(Motion::PageUp)),
    ctrl("f", Action::Move(Motion::PageDown)),
    plain("pagedown", Action::Move(Motion::PageDown)),
    ctrl("u", Action::Move(Motion::HalfPageUp)),
    ctrl("d", Action::Move(Motion::HalfPageDown)),
    plain("g", Action::Top),
    plain("G", Action::Move(Motion::HistoryBottom)),
    plain("v", Action::Select(Kind::Char)),
    plain("V", Action::Select(Kind::Line)),
    ctrl("v", Action::Select(Kind::Block)),
    plain("o", Action::SwapEnds),
    plain("y", Action::Yank),
    plain("enter", Action::Yank),
    plain("Y", Action::YankToLineEnd),
    plain("0", Action::Count(0)),
    plain("1", Action::Count(1)),
    plain("2", Action::Count(2)),
    plain("3", Action::Count(3)),
    plain("4", Action::Count(4)),
    plain("5", Action::Count(5)),
    plain("6", Action::Count(6)),
    plain("7", Action::Count(7)),
    plain("8", Action::Count(8)),
    plain("9", Action::Count(9)),
    plain("f", Action::Find { way: FORWARD, till: false }),
    plain("F", Action::Find { way: BACKWARD, till: false }),
    plain("t", Action::Find { way: FORWARD, till: true }),
    plain("T", Action::Find { way: BACKWARD, till: true }),
    plain(";", Action::FindAgain { opposite: false }),
    plain(",", Action::FindAgain { opposite: true }),
    plain("/", Action::Search { way: FORWARD }),
    plain("?", Action::Search { way: BACKWARD }),
    plain("n", Action::SearchAgain { opposite: false }),
    plain("N", Action::SearchAgain { opposite: true }),
];

/// A key, as the table reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    /// The key with Shift folded into it: a capital letter, the sign that a key types with Shift, or the name of a key that is a word.
    pub symbol: String,
    pub ctrl: bool,
    /// Alt or Command is held: no key of the table has either, and a search types what Alt makes of a key (`|`, `{`) all the same.
    pub other: bool,
    /// What the key types, when it types text (`None` with Control or Command held, and for a key that is a word).
    pub text: Option<String>,
}

impl Press {
    /// A key as GPUI says it. Shift is folded into the key the way the keymap folds it (`edit::same_key`: `shift-4` is `$`), and a letter with Shift is the capital
    /// whichever way the platform says it (a small letter and Shift, or the capital).
    pub fn of(keystroke: &gpui_kit::Keystroke) -> Press {
        use crate::keymap::{chord::Chord, edit};
        let chord = edit::same_key(&Chord::new(edit::mods_of(keystroke), &keystroke.key));
        let mut symbol = chord.key.clone();
        if chord.mods.shift && symbol.chars().count() == 1 && symbol.chars().all(|c| c.is_ascii_alphabetic()) {
            symbol = symbol.to_ascii_uppercase();
        }
        // The AltGr key of a PC says Control and Alt, and types a character: that is text for a search or a find, and no Control (Control-C would give the line of the search up).
        Press { symbol, ctrl: chord.mods.ctrl && !altgr_types(keystroke), other: chord.mods.alt || chord.mods.cmd, text: keystroke.key_char.clone() }
    }

    /// A key with nothing held, by its symbol (`h`, `G`, `$`, `enter`).
    #[cfg(test)]
    pub fn key(symbol: &str) -> Press {
        Press { symbol: symbol.to_string(), ctrl: false, other: false, text: (symbol.chars().count() == 1).then(|| symbol.to_string()) }
    }

    /// A key with Control held (`u`).
    #[cfg(test)]
    pub fn control(symbol: &str) -> Press {
        Press { symbol: symbol.to_string(), ctrl: true, other: false, text: None }
    }

    /// The one character that the key types, if it types one: what a find looks for and a search is typed of.
    fn letter(&self) -> Option<char> {
        let text = self.text.as_deref().filter(|_| !self.ctrl)?;
        let mut chars = text.chars();
        let first = chars.next()?;
        (chars.next().is_none() && !first.is_control()).then_some(first)
    }
}

/// Whether a press is the AltGr key of a PC keyboard typing a character: Windows says AltGr as Control and Alt held together, and the character that the key makes on the layout
/// (`{` and `@` on a German one, `ł` and `ć` on a Polish one) is the press's `key_char`. A Mac says Control with Option for a chord, so only a PC reads it so.
fn altgr_types(keystroke: &gpui_kit::Keystroke) -> bool {
    let held = &keystroke.modifiers;
    crate::keymap::windows::windows_keys()
        && held.control
        && held.alt
        && !held.platform
        && !held.function
        && keystroke.key_char.as_deref().is_some_and(|typed| typed.chars().any(|ch| !ch.is_control() && !ch.is_whitespace()))
}

fn lookup(press: &Press) -> Option<Action> {
    if press.other {
        return None;
    }
    TABLE.iter().find(|bind| bind.ctrl == press.ctrl && bind.key == press.symbol).map(|bind| bind.action)
}

/// What the pane does after a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The mode goes on.
    Stay,
    /// The mode ends. With `copy` the pane copies the selection first, and leaves the view and the selection where they are, so that what was copied is in sight
    /// (and flashes); without it the mode was given up: `State::finish` puts the pane back and lets the selection go.
    Leave { copy: bool },
}

/// A line of the palette for copy mode (b4267): the ten that Rex Beta's palette lists. Each is what a key of the table does, except the two that wait for the next key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteLine {
    /// Begins the mode: the pane does that, with `State::begin`, and a line that comes to a pane that is in the mode already leaves it as it is.
    Enter,
    /// `q`: ends the mode and puts the pane back.
    Exit,
    /// The next key is a motion (any key of the table that moves the cursor, `gg` too) and is done as it is anywhere; another key gives the line up.
    Move,
    /// `/`: opens the line that a search is typed in.
    Search,
    /// `f`: waits for a letter and goes to it in the line.
    Find,
    /// `;`: the last find again.
    RepeatFind,
    /// `v`: begins a selection by character, or lets the one there is go.
    Select,
    /// `o`: the cursor goes to the other end of the selection.
    SwapEnds,
    /// The next keys are the digits of a count, the first `0` one of them; the first key that is not a digit is a key of the table as it is.
    Count,
    /// `y`: copies the selection and ends the mode.
    Copy,
}

impl PaletteLine {
    /// The action of the key that does what the line does: none for `Enter`, which no key of the mode does, and for the two that wait for the next key.
    pub fn action(self) -> Option<Action> {
        match self {
            PaletteLine::Exit => Some(Action::Exit),
            PaletteLine::Search => Some(Action::Search { way: FORWARD }),
            PaletteLine::Find => Some(Action::Find { way: FORWARD, till: false }),
            PaletteLine::RepeatFind => Some(Action::FindAgain { opposite: false }),
            PaletteLine::Select => Some(Action::Select(Kind::Char)),
            PaletteLine::SwapEnds => Some(Action::SwapEnds),
            PaletteLine::Copy => Some(Action::Yank),
            PaletteLine::Enter | PaletteLine::Move | PaletteLine::Count => None,
        }
    }
}

/// What a search or a find has to say that is not a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// A search that found nothing, with the words it looked for.
    NoMatch(String),
    /// A find that found no such letter in the line.
    NotFound(char),
    /// The search went past the end of the history and began again at the other end.
    Wrapped,
    /// A yank with nothing selected.
    NothingSelected,
    /// A copy to the end of a line that has nothing from the cursor on.
    NothingToCopy,
}

/// What the next key is for, when it is not a key of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Waiting {
    Nothing,
    /// The second `g`.
    Top,
    /// The letter to find.
    Find { way: Way, till: bool },
    /// The words of a search, as far as they are typed.
    Prompt { way: Way, text: String },
    /// The line `Move` asked for a motion (`PaletteLine::Move`).
    Motion,
    /// The line `Count` asked for the digits of a count (`PaletteLine::Count`).
    Digits,
}

/// The last find, for `;` and `,`.
#[derive(Clone, Copy, Debug)]
struct Finding {
    letter: char,
    way: Way,
    till: bool,
}

/// The last search, for `n`, `N` and an empty line.
#[derive(Clone, Debug)]
struct Searched {
    words: String,
    way: Way,
}

/// What a pane's badge says about the mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// The kind of selection there is.
    pub selecting: Option<Kind>,
    /// The line of a search being typed, with the way it goes.
    pub typing: Option<(Way, String)>,
    /// A find that waits for its letter.
    pub finding: Option<(Way, bool)>,
    /// The first `g` of `gg` is typed.
    pub top: bool,
    /// The number typed in front of the next motion.
    pub count: Option<u32>,
    pub note: Option<Note>,
    /// The row the cursor is on, counted from the oldest line that is kept, and how many rows there are.
    pub row: usize,
    pub rows: usize,
}

/// The mode of one pane, from the key that began it to the one that ends it.
#[derive(Clone, Debug)]
pub struct State {
    /// How far back the pane was scrolled when the mode began, which is where it goes when the mode is given up.
    offset: usize,
    count: Option<u32>,
    waiting: Waiting,
    last_find: Option<Finding>,
    last_search: Option<Searched>,
    note: Option<Note>,
}

impl State {
    /// Begins the mode on a screen: the cursor is where the program's own is, or at the top left of what is shown when that is out of sight, and no selection is
    /// there (one that the pointer made would be pulled across the screen by the first move). None when the screen is in the library's vi mode already.
    pub fn begin<T: EventListener>(term: &mut Term<T>) -> Option<State> {
        if term.mode().contains(TermMode::VI) {
            return None;
        }
        let offset = term.grid().display_offset();
        term.selection = None;
        term.toggle_vi_mode();
        Some(State { offset, count: None, waiting: Waiting::Nothing, last_find: None, last_search: None, note: None })
    }

    /// Ends the mode on the screen. A mode that was given up (`copied` false) puts the pane back where it was and lets the selection go; one that copied leaves
    /// both, so that what was copied stays in sight until the person types, which takes the pane to the live screen as it always does.
    pub fn finish<T: EventListener>(self, term: &mut Term<T>, copied: bool) {
        if term.mode().contains(TermMode::VI) {
            term.toggle_vi_mode();
        }
        if copied {
            return;
        }
        term.selection = None;
        let want = self.offset.min(term.grid().history_size());
        let have = term.grid().display_offset();
        if want == 0 {
            term.scroll_display(Scroll::Bottom);
        } else if want != have {
            term.scroll_display(Scroll::Delta(want as i32 - have as i32));
        }
    }

    /// A copy that came to nothing (what was selected was blanks): the mode goes on and says so.
    pub fn nothing_copied(&mut self) {
        self.note = Some(Note::NothingToCopy);
    }

    /// What the badge says.
    pub fn status<T: EventListener>(&self, term: &Term<T>) -> Status {
        let (typing, finding, top) = match &self.waiting {
            Waiting::Prompt { way, text } => (Some((*way, text.clone())), None, false),
            Waiting::Find { way, till } => (None, Some((*way, *till)), false),
            Waiting::Top => (None, None, true),
            Waiting::Nothing | Waiting::Motion | Waiting::Digits => (None, None, false),
        };
        Status {
            selecting: selecting(term),
            typing,
            finding,
            top,
            count: self.count,
            note: self.note.clone(),
            row: (term.vi_mode_cursor.point.line.0 - term.topmost_line().0).max(0) as usize + 1,
            rows: term.total_lines(),
        }
    }

    /// Does a press to the screen.
    pub fn press<T: EventListener>(&mut self, term: &mut Term<T>, press: &Press) -> Step {
        self.note = None;
        keep_in_grid(term);
        match std::mem::replace(&mut self.waiting, Waiting::Nothing) {
            Waiting::Prompt { way, text } => return self.prompt(term, way, text, press),
            Waiting::Find { way, till } => {
                // The key is the letter to look for, whatever it is: one that types nothing (Escape) gives the find up.
                let times = self.count.take().unwrap_or(1);
                if let Some(letter) = press.letter() {
                    self.find(term, Finding { letter, way, till }, false, times);
                }
                return Step::Stay;
            }
            Waiting::Top => {
                self.count = None;
                if !press.ctrl && !press.other && press.symbol == "g" {
                    go(term, Motion::HistoryTop, 1);
                }
                return Step::Stay;
            }
            // `PaletteLine::Move`: a key that moves the cursor is done as it is anywhere (the first `g` of `gg` waits for its second as usual), and any other key gives the line up.
            Waiting::Motion => {
                return match lookup(press) {
                    Some(action @ (Action::Move(_) | Action::Top)) => self.run(term, action),
                    _ => {
                        self.count = None;
                        Step::Stay
                    }
                };
            }
            // `PaletteLine::Count`: the digits are the count, the first `0` one of them; a key that is not a digit ends the line and is a key of the table as it is.
            Waiting::Digits => {
                if let Some(Action::Count(digit)) = lookup(press) {
                    self.count = Some((self.count.unwrap_or(0) * 10 + u32::from(digit)).min(MOST));
                    self.waiting = Waiting::Digits;
                    return Step::Stay;
                }
            }
            Waiting::Nothing => {}
        }
        match lookup(press) {
            Some(action) => self.run(term, action),
            None => {
                // A key that is nothing here is taken all the same: the program does not hear it, and a half-typed count is dropped with it.
                self.count = None;
                Step::Stay
            }
        }
    }

    /// Does a line of the palette to the screen (`PaletteLine`): the action of the key that does what the line does goes through `run`, as that key's press does, so that the two are one. A key that
    /// was waited for (a letter to find, the words of a search) is given up for the line. `Enter` leaves a mode that is on as it is, and `Move` and `Count` wait for their next key.
    pub fn line<T: EventListener>(&mut self, term: &mut Term<T>, line: PaletteLine) -> Step {
        self.note = None;
        keep_in_grid(term);
        self.waiting = Waiting::Nothing;
        match line {
            PaletteLine::Move => self.waiting = Waiting::Motion,
            PaletteLine::Count => self.waiting = Waiting::Digits,
            PaletteLine::Enter => {}
            _ => {
                if let Some(action) = line.action() {
                    return self.run(term, action);
                }
            }
        }
        Step::Stay
    }

    fn run<T: EventListener>(&mut self, term: &mut Term<T>, action: Action) -> Step {
        match action {
            Action::Count(digit) => {
                match self.count {
                    None if digit == 0 => go(term, Motion::LineStart, 1),
                    now => self.count = Some((now.unwrap_or(0) * 10 + u32::from(digit)).min(MOST)),
                }
                return Step::Stay;
            }
            // These wait for their key, and the count waits with them.
            Action::Find { way, till } => {
                self.waiting = Waiting::Find { way, till };
                return Step::Stay;
            }
            Action::Search { way } => {
                self.waiting = Waiting::Prompt { way, text: String::new() };
                return Step::Stay;
            }
            Action::Top => {
                self.waiting = Waiting::Top;
                return Step::Stay;
            }
            _ => {}
        }
        let counted = self.count.is_some();
        let times = self.count.take().unwrap_or(1);
        match action {
            Action::Exit => return Step::Leave { copy: false },
            Action::Cancel => {
                if !counted {
                    if term.selection.is_some() {
                        term.selection = None;
                    } else {
                        return Step::Leave { copy: false };
                    }
                }
            }
            Action::Move(motion) => go(term, motion, times),
            Action::Select(kind) => select(term, kind),
            Action::SwapEnds => swap_ends(term),
            Action::Yank => {
                if term.selection.as_ref().is_some_and(|selection| !selection.is_empty()) {
                    return Step::Leave { copy: true };
                }
                self.note = Some(Note::NothingSelected);
            }
            Action::YankToLineEnd => {
                if select_to_line_end(term) {
                    return Step::Leave { copy: true };
                }
                self.note = Some(Note::NothingToCopy);
            }
            Action::FindAgain { opposite } => {
                if let Some(last) = self.last_find {
                    let way = if opposite { last.way.flipped() } else { last.way };
                    self.find(term, Finding { way, ..last }, true, times);
                }
            }
            Action::SearchAgain { opposite } => {
                if let Some(last) = self.last_search.clone() {
                    let way = if opposite { last.way.flipped() } else { last.way };
                    self.search(term, &last.words, way, times);
                }
            }
            Action::Count(_) | Action::Find { .. } | Action::Search { .. } | Action::Top => {}
        }
        Step::Stay
    }

    /// A key while the line of a search is open: it types, Backspace takes a letter back (and closes the line when there is none), Control-U clears it, Enter runs
    /// the search (an empty line runs the last one again) and Escape or Control-C gives it up.
    fn prompt<T: EventListener>(&mut self, term: &mut Term<T>, way: Way, mut text: String, press: &Press) -> Step {
        let name = press.symbol.as_str();
        if name == "escape" || (press.ctrl && name == "c") {
            self.count = None;
            return Step::Stay;
        }
        if name == "enter" && !press.ctrl {
            let times = self.count.take().unwrap_or(1);
            if text.is_empty() {
                if let Some(last) = self.last_search.clone() {
                    self.search(term, &last.words, way, times);
                }
            } else {
                self.last_search = Some(Searched { words: text.clone(), way });
                self.search(term, &text, way, times);
            }
            return Step::Stay;
        }
        if name == "backspace" {
            if text.pop().is_none() {
                self.count = None;
                return Step::Stay;
            }
        } else if press.ctrl && name == "u" {
            text.clear();
        } else if let Some(letter) = press.letter() {
            text.push(letter);
        }
        self.waiting = Waiting::Prompt { way, text };
        Step::Stay
    }

    fn find<T: EventListener>(&mut self, term: &mut Term<T>, finding: Finding, again: bool, times: u32) {
        if !again {
            self.last_find = Some(finding);
        }
        match find_letter(term, term.vi_mode_cursor.point, finding, again, times) {
            Some(point) => term.vi_goto_point(point),
            None => self.note = Some(Note::NotFound(finding.letter)),
        }
    }

    /// Goes to the start of the match that is `times` matches on from the cursor in `way`, past an end of the history to the other end. A search that has no capital
    /// in it does not tell a capital from a small letter, one that has does.
    fn search<T: EventListener>(&mut self, term: &mut Term<T>, words: &str, way: Way, times: u32) {
        let options = Options { case: words.chars().any(char::is_uppercase), word: false, regex: false };
        let found = search::find_all_with(term, words, options, search::LIMIT);
        let starts: Vec<Point> = found.matches.iter().map(|found| found.start).collect();
        let (Some(first), Some(last)) = (starts.first().copied(), starts.last().copied()) else {
            self.note = Some(Note::NoMatch(words.to_string()));
            return;
        };
        let mut at = term.vi_mode_cursor.point;
        let mut wrapped = false;
        for _ in 0..times.max(1) {
            let next = match way {
                Way::Forward => starts.iter().copied().find(|start| *start > at),
                Way::Backward => starts.iter().rev().copied().find(|start| *start < at),
            };
            at = next.unwrap_or_else(|| {
                wrapped = true;
                if way == Way::Forward { first } else { last }
            });
        }
        term.vi_goto_point(at);
        if wrapped {
            self.note = Some(Note::Wrapped);
        }
    }
}

/// Puts the cursor back inside the screen and the history when they changed under it. The library does that for what it does itself (output that scrolls the
/// screen, a pane made smaller, a history that a program clears, a reset), but not for the history that a pane in a tab nobody looks at lets go of
/// (`Terminal::lighten`), the history that the clear command forgets (`Terminal::clear_screen`), or the other screen that a program opens or leaves: the cell
/// that the library reads at the cursor next would be one that is not there. The pane asks for it under the screen's lock before it draws, and every press asks
/// first. When the cursor had to move, the pane is taken to it.
pub fn keep_in_grid<T: EventListener>(term: &mut Term<T>) {
    if !term.mode().contains(TermMode::VI) {
        return;
    }
    let was = term.vi_mode_cursor.point;
    let line = was.line.0.clamp(term.topmost_line().0, term.bottommost_line().0);
    let column = was.column.0.min(term.last_column().0);
    if line == was.line.0 && column == was.column.0 {
        return;
    }
    let now = Point::new(Line(line), Column(column));
    term.vi_mode_cursor.point = now;
    term.scroll_to_point(now);
}

/// The kind of the selection there is, if there is one.
pub fn selecting<T>(term: &Term<T>) -> Option<Kind> {
    match term.selection.as_ref()?.ty {
        SelectionType::Simple | SelectionType::Semantic => Some(Kind::Char),
        SelectionType::Lines => Some(Kind::Line),
        SelectionType::Block => Some(Kind::Block),
    }
}

/// Does `motion` `times` times, as far as it moves: a motion that does not move the cursor ends the count.
fn go<T: EventListener>(term: &mut Term<T>, motion: Motion, times: u32) {
    for _ in 0..times.max(1) {
        let before = (term.vi_mode_cursor.point, term.grid().display_offset());
        step(term, motion);
        if (term.vi_mode_cursor.point, term.grid().display_offset()) == before {
            break;
        }
    }
}

fn step<T: EventListener>(term: &mut Term<T>, motion: Motion) {
    let screen = term.screen_lines() as i32;
    let vi = match motion {
        Motion::Left => ViMotion::Left,
        Motion::Right => ViMotion::Right,
        Motion::Up => ViMotion::Up,
        Motion::Down => ViMotion::Down,
        Motion::ScreenTop => ViMotion::High,
        Motion::ScreenMiddle => ViMotion::Middle,
        Motion::ScreenBottom => ViMotion::Low,
        Motion::LineStart => ViMotion::First,
        Motion::LineEnd => ViMotion::Last,
        Motion::LineFirstNonBlank => ViMotion::FirstOccupied,
        Motion::WordForward => ViMotion::SemanticRight,
        Motion::WordBackward => ViMotion::SemanticLeft,
        Motion::WordEnd => ViMotion::SemanticRightEnd,
        Motion::BigWordForward => ViMotion::WordRight,
        Motion::BigWordBackward => ViMotion::WordLeft,
        Motion::BigWordEnd => ViMotion::WordRightEnd,
        Motion::ParagraphForward => ViMotion::ParagraphDown,
        Motion::ParagraphBackward => ViMotion::ParagraphUp,
        Motion::PageUp => return scroll_by(term, screen),
        Motion::PageDown => return scroll_by(term, -screen),
        Motion::HalfPageUp => return scroll_by(term, screen / 2),
        Motion::HalfPageDown => return scroll_by(term, -(screen / 2)),
        Motion::HistoryTop => return term.vi_goto_point(Point::new(term.topmost_line(), Column(0))),
        Motion::HistoryBottom => return term.vi_goto_point(Point::new(term.bottommost_line(), Column(0))),
    };
    // On a last row that a program left marked as wrapped (a scrolling region that begins below the screen does it) the library follows the wrap off the bottom
    // of the screen: the motion to the end of a line panics there, and a step to the right ends outside the grid. Either is no move.
    let before = term.vi_mode_cursor.point;
    let moved = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| term.vi_motion(vi)));
    let now = term.vi_mode_cursor.point;
    if moved.is_err() || now.line < term.topmost_line() || now.line > term.bottommost_line() || now.column > term.last_column() {
        term.vi_goto_point(before);
    }
}

/// Scrolls the pane by `lines` (older rows for a positive number) and the cursor with it, so that it stays on the row of the pane it was on, as a page key does in
/// an editor; at an end of the history, where the pane can go no further, the cursor goes the rest of the way alone.
fn scroll_by<T: EventListener>(term: &mut Term<T>, lines: i32) {
    let from = term.vi_mode_cursor.point;
    let before = term.grid().display_offset() as i32;
    term.scroll_display(Scroll::Delta(lines));
    let moved = term.grid().display_offset() as i32 - before;
    let by = if moved == 0 { lines } else { moved };
    let line = Line((from.line.0 - by).clamp(term.topmost_line().0, term.bottommost_line().0));
    term.vi_goto_point(Point::new(line, from.column));
}

/// Begins a selection of `kind` at the cursor, or changes the kind of the one there is (the same two ends, read another way), or lets it go when it is of this kind.
fn select<T: EventListener>(term: &mut Term<T>, kind: Kind) {
    let ty = match kind {
        Kind::Char => SelectionType::Simple,
        Kind::Line => SelectionType::Lines,
        Kind::Block => SelectionType::Block,
    };
    match term.selection.as_ref().map(|selection| selection.ty) {
        Some(now) if now == ty => term.selection = None,
        Some(_) => {
            if let Some(selection) = term.selection.as_mut() {
                selection.ty = ty;
                selection.include_all();
            }
        }
        None => {
            // `include_all` takes the cell under the cursor in, so that the selection is not empty before the first move.
            let mut selection = Selection::new(ty, term.vi_mode_cursor.point, Side::Left);
            selection.include_all();
            term.selection = Some(selection);
        }
    }
}

/// The cursor goes to the end of the selection that it is not at, and the selection is stretched from where the cursor was.
fn swap_ends<T: EventListener>(term: &mut Term<T>) {
    let Some(selection) = term.selection.as_ref() else { return };
    let Some(range) = selection.to_range(term) else { return };
    let ty = selection.ty;
    let cursor = term.vi_mode_cursor.point;
    let other = match ty {
        // The two cells are corners of the rectangle, and the other is the one across from the cursor.
        SelectionType::Block => {
            let line = if cursor.line == range.start.line { range.end.line } else { range.start.line };
            let column = if cursor.column == range.start.column { range.end.column } else { range.start.column };
            Point::new(line, column)
        }
        // Whole rows: the other end is the other row, and the cursor keeps its column.
        SelectionType::Lines => Point::new(if cursor.line == range.end.line { range.start.line } else { range.end.line }, cursor.column),
        SelectionType::Simple | SelectionType::Semantic => {
            if cursor == range.end {
                range.start
            } else {
                range.end
            }
        }
    };
    let mut swapped = Selection::new(ty, cursor, Side::Left);
    swapped.include_all();
    term.selection = Some(swapped);
    // The selection is stretched to the cell the cursor goes to by the move itself.
    term.vi_goto_point(other);
}

/// Selects from the cursor to the last letter of its line (the rows that the line wrapped over are one line). False when there is none from the cursor on.
fn select_to_line_end<T: EventListener>(term: &mut Term<T>) -> bool {
    let at = term.vi_mode_cursor.point;
    let mut line = Logical::default();
    lines::read_line(term, lines::line_start(term, at.line), &mut line);
    let (Some(here), Some(last)) = (line.index_of(at), line.glyphs.iter().rposition(|glyph| !glyph.ch.is_whitespace())) else {
        return false;
    };
    if last < here {
        return false;
    }
    let mut selection = Selection::new(SelectionType::Simple, line.glyphs[here].first, Side::Left);
    selection.update(line.glyphs[last].last, Side::Right);
    selection.include_all();
    term.selection = Some(selection);
    true
}

/// Where a find from `at` ends: the place of the `times`th letter on in the line (the rows that it wrapped over are one line), or the place before it for a find
/// that stops short. A find that is gone on with (`again`) from a place that is already right before its letter goes to the next one, so that `;` does not stand still.
fn find_letter<T: EventListener>(term: &Term<T>, at: Point, finding: Finding, again: bool, times: u32) -> Option<Point> {
    let mut line = Logical::default();
    lines::read_line(term, lines::line_start(term, at.line), &mut line);
    let glyphs = &line.glyphs;
    let step: isize = if finding.way == Way::Forward { 1 } else { -1 };
    let mut from = line.index_of(at)? as isize;
    let next = from + step;
    if finding.till && again && next >= 0 && glyphs.get(next as usize).is_some_and(|glyph| glyph.ch == finding.letter) {
        from = next;
    }
    let mut left = times.max(1);
    let mut index = from + step;
    while index >= 0 && (index as usize) < glyphs.len() {
        if glyphs[index as usize].ch == finding.letter {
            left -= 1;
            if left == 0 {
                let stop = if finding.till { index - step } else { index };
                return glyphs.get(stop as usize).map(|glyph| glyph.first);
            }
        }
        index += step;
    }
    None
}
