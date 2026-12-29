//! What programs say to the terminal with escape sequences, and the emulator
//! underneath ignores.
//!
//! Coding agents, and anything else that wants to be looked at, say so with
//! an operating system command: `ESC ] 9 ; text` (iTerm2), `ESC ] 777 ;
//! notify ; title ; body` (rxvt, Konsole, foot) or the kitty protocol,
//! `ESC ] 99 ; keys ; text`. They end with a bell or with `ESC \`.
//!
//! One of the `777` ones is not for the user: with the title
//! `warp://cli-agent` the body is a JSON report of how an agent is (a turn
//! begins, a permission is asked, it is done), which Warp made up and agents
//! speak to any terminal that says it can hear it, with
//! `WARP_CLI_AGENT_PROTOCOL_VERSION` in the environment of what runs in it.
//!
//! One of the `9` ones is not for the user either: ConEmu's `ESC ] 9 ; 4 ; state ; percent` says how far a program has got, and is heard
//! as a progress (`progress.rs`), never as a notification.
//!
//! All of them are picked out of the bytes on the way in. The bytes arrive in
//! pieces cut anywhere, so the scanner remembers where it was.

use crate::pane_tail::Tail;
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::term::{Config, Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Processor, StdSyncHandler};

/// What the emulator is set to, for a terminal that keeps `scrollback` lines: the window's, and the server's, which
/// reads the same bytes and answers what a program asks. Both follow the kitty keyboard protocol (the server
/// answers `CSI ? u`, and the window knows which flags are on, to tell the keys by them).
///
/// `osc52` is what a program may do with the clipboard. The window takes a program's write (when the person is
/// looking at it, and the setting lets it): a program only ever puts something there. The server lets a read
/// through to be answered with an empty clipboard, so a program that asks is not left waiting, and never sees what
/// the person copied.
pub fn emulator(scrollback: usize, osc52: Osc52) -> Config {
    Config {
        scrolling_history: scrollback,
        osc52,
        kitty_keyboard: true,
        semantic_escape_chars: WORD_ENDS.to_string(),
        // The cursor of copy mode (`copy_mode`) is a steady block whatever the shape the program asked of its own: it is another cursor, and the person
        // looks for it while it moves under the keys.
        vi_mode_cursor_style: Some(CursorStyle { shape: CursorShape::Block, blinking: false }),
        ..Config::default()
    }
}

/// How many bytes one cell of the emulator's grid takes. Every row of a history holds a cell for each column of the
/// pane, blank or not, so a row costs this much for each column.
pub const CELL_BYTES: usize = std::mem::size_of::<alacritty_terminal::term::cell::Cell>();

/// The most that the history of ONE terminal may take, in bytes of its cells: a quarter of a gigabyte. A pane has two
/// terminals, the server's and its window's, so it holds this much twice, and a pane that is wide has rows that cost
/// more: 100,000 rows (the largest setting) at the 160 columns of a window of the usual size took 400 MB in the server
/// and 440 MB in the window. A pane up to 111 columns wide keeps all 100,000 rows, and the default of 10,000 rows is
/// kept whole at any width up to 1,118 columns.
pub const HISTORY_BYTES: usize = 256 << 20;

/// How many rows of history a terminal `columns` wide keeps when its person asked for `wanted`: the rows that were
/// asked for, or the rows that `HISTORY_BYTES` holds at that width when they are fewer. The setting is not changed by
/// this: it is what a pane of that width can afford.
pub fn rows_kept(wanted: usize, columns: usize) -> usize {
    rows_within(ceiling(), wanted, columns)
}

/// `rows_kept` for any ceiling of `bytes`.
pub fn rows_within(bytes: usize, wanted: usize, columns: usize) -> usize {
    wanted.min(bytes / (columns.max(1) * CELL_BYTES))
}

/// Sets the history of `term` to what `columns` allow of `wanted` rows, for a terminal that is about to be made
/// `columns` wide (`Term::resize`): before it and not after, so that a history that is too long for the new width is
/// cut at the old rows and not wrapped again first, and one that is allowed more is let grow as the rows wrap. A
/// terminal that is already `columns` wide has it right. On the alternate screen the history that counts is the other
/// grid's, which only a full set of options reaches: it is left for the next resize.
pub fn fit_history<T: EventListener>(term: &mut Term<T>, wanted: usize, columns: usize) {
    use alacritty_terminal::grid::Dimensions as _;

    if term.columns() == columns || term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    let grid = term.grid_mut();
    grid.update_history(rows_kept(wanted, columns));
    // The rows that were cut are freed at once and not kept for the next lines (see `server_light`).
    grid.truncate();
}

/// What `rows_kept` divides: `HISTORY_BYTES`, and in a test whatever that test says for its own thread
/// (`with_ceiling`), so that the places that apply it are tried with a few kilobytes and not with a quarter of a
/// gigabyte.
fn ceiling() -> usize {
    #[cfg(any(test, test_support))]
    {
        if let Some(bytes) = TEST_CEILING.with(std::cell::Cell::get) {
            return bytes;
        }
    }
    HISTORY_BYTES
}

#[cfg(any(test, test_support))]
thread_local! {
    static TEST_CEILING: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Runs `run` with a ceiling of `bytes` for the history of every terminal that this thread makes, resizes or lightens,
/// and puts the ceiling back after it, also when it panics.
#[cfg(any(test, test_support))]
pub fn with_ceiling<R>(bytes: usize, run: impl FnOnce() -> R) -> R {
    struct Back(Option<usize>);
    impl Drop for Back {
        fn drop(&mut self) {
            TEST_CEILING.with(|ceiling| ceiling.set(self.0));
        }
    }
    let _back = Back(TEST_CEILING.with(|ceiling| ceiling.replace(Some(bytes))));
    run()
}

#[cfg(test)]
#[path = "osc_history_tests.rs"]
mod history_tests;

/// What ends a word for a double click: blanks, brackets and braces, quotes, a comma, a semicolon, a pipe, a backtick,
/// and the vertical line of a box. Nothing that is in a path (`/ . - _ ~ + @ %`) or in a URL (`: ? & = # %`) does, so
/// that `~/src/cursio.rs:12:5` and `https://example.com/a?b=c#d` are each taken whole, and a word between quotes is
/// taken without them.
pub const WORD_ENDS: &str = ",;`|\"' ()[]{}<>\t\u{2502}";

/// Whether a colon (`:`) acts as a word boundary given the character immediately after it.
///
/// Rule: a colon stops a word when it is followed by an ASCII digit (`src/view.rs:1503:19` -> `src/view.rs`, `1503`,
/// `19`) or ends the word (`error:` -> `error`, `19:` -> `19`). A colon followed by any other word character (`/` in
/// `https://...`, `:` or a letter in `std::mem::replace`, or a path in `git@github.com:owner/repo`) stays inside the
/// word.
pub fn colon_stops_word(next: Option<char>) -> bool {
    next.is_none_or(|ch| WORD_ENDS.contains(ch) || ch.is_ascii_digit())
}

fn is_word_break(chars: &[char], idx: usize) -> bool {
    let ch = chars[idx];
    WORD_ENDS.contains(ch) || (ch == ':' && colon_stops_word(chars.get(idx + 1).copied()))
}

/// Returns the inclusive `(start, end)` character indices of the double-click word containing `at`.
pub fn word_span(chars: &[char], at: usize) -> (usize, usize) {
    if chars.is_empty() {
        return (0, 0);
    }
    let at = at.min(chars.len() - 1);
    if is_word_break(chars, at) {
        return (at, at);
    }
    let mut start = at;
    while start > 0 && !is_word_break(chars, start - 1) {
        start -= 1;
    }
    let mut end = at;
    while end + 1 < chars.len() && !is_word_break(chars, end + 1) {
        end += 1;
    }
    (start, end)
}

/// Returns the double-click word slice inside `line` at the character covering `within`.
#[cfg(any(test, test_support))]
pub fn word_at<'a>(line: &'a str, within: &str) -> &'a str {
    let byte_pos = line.find(within).unwrap_or_else(|| panic!("{within:?} not found in {line:?}")) + within.len() / 2;
    let indexed: Vec<(usize, char)> = line.char_indices().collect();
    if indexed.is_empty() {
        return "";
    }
    let at = indexed
        .iter()
        .position(|(b, ch)| *b <= byte_pos && byte_pos < *b + ch.len_utf8())
        .unwrap_or(0);
    let chars: Vec<char> = indexed.iter().map(|(_, ch)| *ch).collect();
    let (start, end) = word_span(&chars, at);
    let start_byte = indexed[start].0;
    let end_byte = indexed[end].0 + indexed[end].1.len_utf8();
    &line[start_byte..end_byte]
}

/// Refines a double-click selection at `point` in `term` so colons before digits or at word ends stop the word, while
/// bracket matching falls back to `SelectionType::Semantic`.
pub fn word_in_term<T>(
    term: &Term<T>,
    point: alacritty_terminal::index::Point,
) -> Option<(alacritty_terminal::index::Point, alacritty_terminal::index::Point)> {
    use alacritty_terminal::grid::Dimensions as _;
    use alacritty_terminal::index::{Column, Point};
    use alacritty_terminal::term::cell::Flags;

    if term.bracket_search(point).is_some() {
        return None;
    }
    let start = term.semantic_search_left(point);
    let end = term.semantic_search_right(point);
    let grid = term.grid();
    let cols = grid.columns();
    if cols == 0 || start > end {
        return None;
    }
    let mut cells: Vec<(Point, char, Flags)> = Vec::new();
    let mut cur = start;
    loop {
        let cell = &grid[cur];
        if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            cells.push((cur, cell.c, cell.flags));
        }
        if cur == end {
            break;
        }
        if cur.column.0 + 1 < cols {
            cur.column = Column(cur.column.0 + 1);
        } else {
            cur.line += 1;
            cur.column = Column(0);
        }
    }
    if cells.is_empty() {
        return None;
    }
    let clicked_idx = cells
        .iter()
        .rposition(|(p, _, _)| *p <= point)
        .unwrap_or(0);
    let chars: Vec<char> = cells.iter().map(|(_, ch, _)| *ch).collect();
    let (first_idx, last_idx) = word_span(&chars, clicked_idx);
    let first_point = cells[first_idx].0;
    let (mut last_point, _, last_flags) = cells[last_idx];
    if last_flags.contains(Flags::WIDE_CHAR) && last_point.column.0 + 1 < cols {
        last_point.column = Column(last_point.column.0 + 1);
    }
    Some((first_point, last_point))
}

/// The answer to `CSI > q` (XTVERSION): what the terminal is, and which version. xterm made the question up and kitty,
/// foot and WezTerm answer in the same shape, `name(version)` in a device control string; a program matches on the
/// name to learn what it may use, instead of asking for each thing.
pub fn version_reply() -> String {
    format!("\x1bP>|Cursio({})\x1b\\", env!("CURSIO_VERSION"))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Ask {
    #[default]
    Ground,
    Escape,
    /// After `CSI`.
    Csi,
    /// After `CSI >`.
    Marked,
    /// After `CSI > 0`.
    Zero,
    /// After `CSI ?`, reading the numbers of a private mode or a question (`Private`).
    Private,
    /// In an operating system command.
    Osc,
    /// In one, after an Escape.
    OscEscape,
    /// In an application program command (`ESC _`).
    Apc,
    /// In one, after an Escape.
    ApcEscape,
    /// After `CSI ? numbers $`: a `p` here makes it the question for a mode (`Private::asks`).
    Dollar,
}

mod guard;

/// What the output holds that the emulator underneath does not act on, and where it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tap {
    /// `CSI > q`: what terminal is this?
    Version,
    /// `OSC 133 ; B`: the prompt ends here, and began `up` rows above (the line feeds since `OSC 133 ; A`).
    PromptEnd { up: u16 },
    /// `OSC 133 ; C`: what was typed at the prompt is run, and its output begins here.
    CommandStart,
    /// `OSC 133 ; D ; status`: the command is done, with the status the shell said when it said one.
    CommandEnd { exit: Option<i32> },
    /// `OSC 7`, or `OSC 9 ; 9` as a shell of Windows says it: the shell is in this folder.
    Cwd(String),
    /// `OSC 7770`: an event on the Tern Surface Protocol (`task_start`, `tool_start`, `ask`, etc.).
    Tsp(crate::tsp::Event),
    /// `APC cursio;complete;<payload>` or `OSC 7771;<payload>`: in-band shell completions.
    Completions {
        line: Option<String>,
        candidates: Vec<crate::complete::Candidate>,
    },
    /// `APC G a=q ...`: a program asks whether the terminal draws pictures, and how it may send one (the payload after the `G`).
    GraphicsQuestion(Vec<u8>),
    /// `OSC 7501 ; ? ST`: a program asks whether the terminal takes the Program Status Protocol (`program_status.rs`).
    StatusProbe,
    /// `CSI ? 2031 h` or `l`: a program asks to be told when the colours of the terminal turn from dark to light and back (pi does at its start), or asks it no more.
    SchemeNotices { on: bool },
    /// `CSI ? 996 n`: a program asks whether the colours of the terminal are dark or light now.
    SchemeQuestion,
    /// `CSI ? 2031 $ p`: a program asks whether the mode above is set (the question for a mode, DECRQM), to learn whether the terminal has it at all (opencode asks it at its start, with the questions for other modes).
    SchemeModeQuestion,
}

/// The mode that asks to be told when the colours turn from dark to light (the colour palette update notifications that Contour made up and kitty, foot and Ghostty took).
const SCHEME_MODE: u32 = 2031;
/// The question for the colours as they are now: the answer is `scheme_report`.
const SCHEME_QUESTION: u32 = 996;

/// What the terminal says to a program that asked for the colours as they are (`CSI ? 996 n`) and to one that asked to be told when they change (`CSI ? 2031 h`): `CSI ? 997 ; 1 n` for a dark ground
/// and `CSI ? 997 ; 2 n` for a light one.
pub fn scheme_report(dark: bool) -> String {
    format!("\x1b[?997;{}n", if dark { 1 } else { 2 })
}

/// What the terminal says to a program that asked whether the mode that tells it when the colours turn is set (`CSI ? 2031 $ p`): `CSI ? 2031 ; 1 $ y` where the program set it and `CSI ? 2031 ; 2 $ y` where
/// it did not. The emulator underneath says `CSI ? 2031 ; 0 $ y` of a mode it does not know, which tells a program that the mode is not there.
pub fn scheme_mode_report(set: bool) -> String {
    format!("\x1b[?{SCHEME_MODE};{}$y", if set { 1 } else { 2 })
}

/// How many numbers of one private sequence are kept: a program sets a few modes in one sequence, never dozens.
const PRIVATE_MOST: usize = 8;
/// How many digits a number of one may have: the modes are four or five digits long.
const PRIVATE_LONGEST: u8 = 6;

/// The numbers of a private sequence that is being read (`CSI ? 1000 ; 2031 h`): only so many are kept, and a number that is too long or too many are no mode that is asked about, so the
/// sequence says nothing.
#[derive(Default)]
struct Private {
    numbers: [u32; PRIVATE_MOST],
    count: usize,
    /// The digits of the number being read, and how many there are.
    current: u32,
    digits: u8,
    /// A number was too long or too many came: the sequence is none of the two that are read.
    spoilt: bool,
}

impl Private {
    fn begin(&mut self) {
        *self = Private::default();
    }

    fn digit(&mut self, byte: u8) {
        if self.digits >= PRIVATE_LONGEST {
            self.spoilt = true;
            return;
        }
        self.current = self.current * 10 + u32::from(byte - b'0');
        self.digits += 1;
    }

    /// A `;`, or the end of the sequence: the number that was read is kept, and the next begins. A number that has no digits (`CSI ? ; h`) is no mode.
    fn next(&mut self) {
        if self.digits == 0 {
            self.spoilt = true;
        } else if self.count < PRIVATE_MOST {
            self.numbers[self.count] = self.current;
            self.count += 1;
        } else {
            self.spoilt = true;
        }
        self.current = 0;
        self.digits = 0;
    }

    /// What the sequence that ended with `last` says, once its last number is kept.
    fn says(&mut self, last: u8) -> Option<Tap> {
        self.next();
        if self.spoilt {
            return None;
        }
        let numbers = &self.numbers[..self.count];
        match last {
            b'h' | b'l' if numbers.contains(&SCHEME_MODE) => Some(Tap::SchemeNotices { on: last == b'h' }),
            b'n' if numbers == [SCHEME_QUESTION] => Some(Tap::SchemeQuestion),
            _ => None,
        }
    }

    /// What the sequence says that ended with `$ p` (the question for a mode), once its `$` has kept the last number: the one mode that this scanner keeps and no other, asked alone. The emulator answers the
    /// question for every other mode itself.
    fn asks(&self) -> Option<Tap> {
        (!self.spoilt && self.numbers[..self.count] == [SCHEME_MODE]).then_some(Tap::SchemeModeQuestion)
    }
}

/// How far what the shell said of the command at the last marked prompt has been written into that prompt's mark. Writing
/// it begins with a walk up the history to the mark (`marks::command_started` and `command_ended`), which finds nothing
/// in a history that has no prompt in it, and that walk is made under the terminal's lock: a program that prints a run of
/// `OSC 133 ; D` (the output of a `cat` of a file somebody made) would be a walk for each one, and stop the window. So a
/// start and an end are written once for each prompt, and the rest of a run is let by.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Marking {
    /// A prompt was marked, or none has been by this scanner: a window that is sent the screen has marks that it has not
    /// seen being made. A start or an end may be written.
    #[default]
    Prompted,
    /// The start was written: the end is left.
    Started,
    /// The end was written: nothing is written until the next prompt is marked.
    Done,
}

/// The names of the runs of one pane (`Mark::serial`). The server that holds a pane and a window that shows it each stamp the moment that a command began by their own clock, so one run has two moments a little
/// apart, and nothing in them tells it from another run of the same command that began just after it. A name can tell: both scanners hear the shell say a command is run, and each start that is said takes the name
/// that follows the name of the start before it (`next_name`), whether or not the scanner takes the start for a run of its own, so the two count the same starts as long as the window began from the name that the
/// server had got to when it sent the picture (`Taps::seed`). A scanner that was not given one names no run.
///
/// A name is a count that two scanners keep apart, and not a word that the server said of each run, so it can be out of step (a window that heard a start that the server did not, or the reverse). It is for telling
/// runs apart and never for finding one: a quote is refused at a run that has another name, and is never shown at a run because the name is the same (`terminal::excerpt::block_of`).
#[derive(Clone, Copy, Default)]
struct Names {
    /// Whether this scanner names the runs that it hears: a server's does from the start, and a window's from the seed that comes with its picture, or from the name that its server said first of a pane that the
    /// window asked for (`Taps::named_from`), which is sent no picture until the link breaks. A server of an earlier build sends none.
    on: bool,
    /// The name of the last start, which the next one follows; before any start, the name that the first one follows.
    last: u64,
}

/// The name that follows `name`: a step of a fixed scrambling of the numbers that has no two numbers going to one (the mixing rounds of SplitMix64). Two scanners that began from different names go on through names
/// that are not the same, so a run of one is not taken for a run of the other by the count of runs.
fn next_name(name: u64) -> u64 {
    let mut mixed = name.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// The name that a scanner of a server's pane begins from: no two panes of one server, and no two servers, begin from one, so that a pane that took the number of another, and a server that was started again, name
/// none of their runs as a run that was named before.
fn first_name() -> u64 {
    static PANES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let pane = PANES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    next_name(crate::marks::now() ^ next_name(pane ^ (u64::from(std::process::id()) << 32)))
}

/// The name that a server ended the picture of a pane with (`Taps::seed`), where the picture ends with one: `OSC 7772 ; number BEL` as its last bytes, and nothing else is looked at. A picture is built from the
/// emulator, which holds no command that a program printed, so only the server that made it can have put the name there. None for the picture of a server of an earlier build.
pub fn seed_of(picture: &[u8]) -> Option<u64> {
    const LEAD: &[u8] = b"\x1b]7772;";
    // A number of a `u64` has twenty digits at most.
    let body = picture.strip_suffix(&[BEL])?;
    let tail = &body[body.len().saturating_sub(LEAD.len() + 20)..];
    let at = tail.windows(LEAD.len()).rposition(|window| window == LEAD)?;
    std::str::from_utf8(&tail[at + LEAD.len()..]).ok()?.parse().ok()
}

/// The name that a server said of a new pane's runs as the whole of one frame (`Server::name_for_the_maker`): `OSC 7772 ; number BEL` and nothing before it or after it. A program may print such a command, so the
/// window believes it only as the first thing that it hears of a pane (`Sink::feed`), which the server says before the program can print a word. None for any other bytes.
pub fn seed_alone(frame: &[u8]) -> Option<u64> {
    let digits = frame.strip_prefix(b"\x1b]7772;")?.strip_suffix(&[BEL])?;
    // A number of a `u64` has twenty digits at most.
    if digits.is_empty() || digits.len() > 20 || !digits.iter().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// A command that a shell said it had finished, for whoever wants to be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub exit: Option<i32>,
    /// When the prompt's mark says the command began, in milliseconds since the epoch, when it is still in the rows.
    pub started: Option<u64>,
    pub ended: u64,
}

/// Finds what a program says that the emulator underneath does not act on, in order, with where each ends. The bytes
/// arrive in pieces cut anywhere, so it remembers where it was.
#[derive(Default)]
pub struct Taps {
    state: Ask,
    /// The operating system command that is being read: as much of it as a mark or a folder needs.
    command: Vec<u8>,
    /// The command is longer than that, and is none of those.
    long: bool,
    /// A title or a clipboard write that may still be cancelled, held back from the emulator until it ends (`guard`, b479).
    guard: guard::Guard,
    /// What the emulator was given and has not been given the end of: the sequence that is open and the part of a letter (`pending`).
    tail: Tail,
    /// The first part of a letter that the last read ended in, held back from the emulator until the rest of it comes (`Letter`, b2685).
    letter: Letter,
    /// What the feeding of the emulator holds besides a letter: a painting that a read ended in the middle of, and the lines of a synchronized update (`Held`).
    held: Held,
    /// The line feeds since a prompt began, while one has begun and not ended.
    prompt: Option<u16>,
    /// The prompt that began is the one that asks for the rest of a command (`k=s` or `k=c`), which is not marked.
    continuation: bool,
    /// This is the scanner of a window that was just sent the picture of a pane (`after_picture`) and has heard no prompt begin since: the first end of a prompt that it hears is of one that was open at the picture.
    joined: bool,
    /// How far the command at the last marked prompt has been written into its mark (see `Marking`).
    marking: Marking,
    /// The names that this scanner counts for the starts that it hears (`Names`).
    names: Names,
    /// Whether the marks that were last heard were said on the screen of its own that a program can go to.
    alt: bool,
    /// Whose marks are heard: those of Cursio's own shell scripts (`true`, they say `cursio` in a parameter) or those of
    /// a shell that had its own, whichever came first. A shell that says its marks twice makes each once.
    origin: Option<bool>,
    /// The folder the shell last said it is in.
    pub cwd: Option<String>,
    /// How many commands were said to have begun (`OSC 133 ; C`) since this was last emptied.
    pub started: usize,
    /// The commands that were said to be done since this was last emptied, the oldest first, as many as can be of use.
    pub finished: Vec<Finished>,
    /// The `OSC 7770` Tern Surface Protocol events heard since this was last emptied, with the grid row each occurred at.
    pub tsp_events: Vec<(i32, crate::tsp::Event)>,
    /// In-band shell completion lists (`APC cursio;complete;` or `OSC 7771;`) heard since this was last emptied.
    pub completions: Vec<(Option<String>, Vec<crate::complete::Candidate>)>,
    /// The last time a mark was stamped with, so that no two marks of one terminal get the same one (`stamp`).
    stamped: u64,
    /// What time it is, for a test.
    #[cfg(any(test, test_support))]
    pub now: Option<u64>,
    /// How many probes of the Program Status Protocol are answered: four at once and four a second after, so that a program that asks in a loop
    /// is not given a reply for each (`program_status::Asked`).
    asked: crate::program_status::Asked,
    /// The numbers of the private sequence that is being read (`CSI ? ... h`).
    private: Private,
    /// Whether the program asked to be told when the colours turn dark or light (`CSI ? 2031 h`, until it says `l`): the server tells such a pane when they do.
    pub scheme_notices: bool,
    /// Whether the colours that the programs of this terminal were chosen for are dark, as the owner of this scanner knows it: the server sets it before each read, and a question
    /// for the colours (`CSI ? 996 n`) is answered by it. None where nothing is known, and then the question is left unanswered, as it is by a terminal that has no answer.
    pub ground: Option<bool>,
    /// What time it is for that pace, for a test.
    #[cfg(any(test, test_support))]
    pub clock: Option<std::time::Instant>,
}

/// How much of an operating system or application command is kept: a completion list, TSP event or folder is the longest of what is of use.
const KEPT: usize = 65536;
/// How many finished commands are kept for whoever asks.
const FINISHED_KEPT: usize = 16;
/// How much of an `OSC 7501` command is kept: the probe `7501;?` and no more. A report is read by the scanner of what agents say (`Scanner`), so a
/// report that is thousands of bytes is let by here without being copied.
const PROBE_KEPT: usize = 16;
/// Whether `command` can still be the probe `7501;?` of the Program Status Protocol: it begins with that number and is no longer than the probe is kept.
fn is_the_probe_so_far(command: &[u8]) -> bool {
    command.starts_with(b"7501;") && command.len() <= PROBE_KEPT
}
/// How many Tern Surface events are kept for whoever asks. A window takes them after each read and the server never does, so a program
/// that printed them for ever would fill the server's memory; a read of the server's is 128 KiB, which holds fewer than this, so the
/// window that takes them each time loses none.
const TSP_KEPT: usize = 16_384;

impl Taps {
    /// The scanner of a window that is sent the picture of a pane (`Sink::restore`). A server of an earlier build does not say that a prompt had begun before the picture (`open_prompt`), and the end of
    /// such a prompt, which comes after, would find none that it could mark: the command typed at it would have no mark, and would be taken for part of the run before it. So the first end of one of Cursio's
    /// own prompts that this hears with no beginning before it is marked, with the lines that the prompt had had before the picture not known (`up` 0).
    pub fn after_picture() -> Self {
        Taps { joined: true, ..Taps::default() }
    }

    /// The scanner of a pane that a server holds: it gives each start that the shell says a name (`Names`), writes it into the mark of the run, and ends each picture that it sends of the pane with the last name (`seed`),
    /// so that the window names the starts after it as the server does.
    pub fn naming() -> Self {
        Taps { names: Names { on: true, last: first_name() }, ..Taps::default() }
    }

    /// The scanner of a window that was just sent the picture of a pane (`after_picture`) that ended with the name that the server had got to (`seed_of`): it names the starts that come after as the server does. Without
    /// a name, as from a server of an earlier build, it is `after_picture` and names none.
    pub fn after_picture_seeded(seed: Option<u64>) -> Self {
        Taps { names: seed.map_or_else(Names::default, |last| Names { on: true, last }), ..Taps::after_picture() }
    }

    /// The scanner of a window for a pane that it asked its server for, once the server has said the name that its runs begin from (`seed_alone`, the first thing the window hears of the pane): the same as the
    /// server's own, so it names every start from the first as the server does, and a run that it heard before it was ever sent a picture has the name that the picture will give it. A window that was told none
    /// (a server of an earlier build) keeps `Taps::default` and names none.
    pub fn named_from(seed: u64) -> Self {
        Taps { names: Names { on: true, last: seed }, ..Taps::default() }
    }

    /// What ends the picture that a server sends of a pane: the name of the last start (`OSC 7772`), as one command of its own that the emulator of a window does not act on, and that no read of what a program
    /// prints can put there (`seed_of` reads it only from the end of a picture). Nothing for a scanner that names no run. A window of an earlier build leaves it out as it does any command it does not know, and a
    /// server of an earlier build sends none. It is part of the picture and not of the output after it, so it is never sent apart from the rows that it belongs to and the frames after a picture are as they were.
    pub fn seed(&self) -> Vec<u8> {
        if self.names.on { format!("\x1b]7772;{}\x07", self.names.last).into_bytes() } else { Vec::new() }
    }

    /// The name of the start that the shell has just said: the one after the last, or none where this scanner names no run.
    fn name_run(&mut self) -> Option<u64> {
        if !self.names.on {
            return None;
        }
        self.names.last = next_name(self.names.last);
        Some(self.names.last)
    }

    /// The bytes that begin what the reads so far left unfinished, from the `ESC` of a sequence or a string that has not ended (and the `ESC` that a read ended in, which the guard holds back) or
    /// from the first byte of a letter that has some of its bytes to come; none where they ended whole. A window that is shown the pane is sent them right after the picture of it, so that the
    /// reads that come after the picture end what the terminal was in the middle of (`pane_tail`).
    ///
    /// Where a read cut the painting that a console of Windows makes of its screen and `os_pty::advance` holds it (`repainting`), what the terminal has not had is all of that, from the `ESC` of its
    /// `ESC [ H` on with the rows that are whole in it, and not only the sequence that it ends in: a window that was sent the picture and the end of the painting would draw the rows after the cut
    /// where its cursor is. The first part of a letter that the read ended in comes after the held bytes, and a sequence that is open is inside them, so they and that letter are all of it.
    pub fn pending(&self) -> Vec<u8> {
        let mut bytes = if self.held.repainting.is_empty() {
            self.tail.pending()
        } else {
            [self.held.repainting.as_slice(), &self.letter.held[..self.letter.len]].concat()
        };
        bytes.extend_from_slice(self.guard.held());
        bytes
    }

    /// `pending` for the terminal of a pane that may be inside a synchronized update (`CSI ? 2026 h`): the emulator holds what it is given after that sequence, away from its screen, until the update
    /// ends (`CSI ? 2026 l`) or its time is over, and `pending` does not say it. A window that was sent the picture of the pane, which has not the lines of the update, and then the output that comes
    /// after, which has the end of the update and not its lines, never had them. So inside an update this is the sequence that begins it, every byte that the emulator holds of it (`Held::sync`) and
    /// then what `pending` says of the end of the stream, the first part of a letter and what the guard holds, which come after the held bytes (a sequence that is open is inside them). The window takes
    /// them as the pane did: it holds them undrawn and draws them when the update ends or its time is over, so that its screen is the pane's at every moment between. Nothing is drawn to make the picture whole,
    /// for a program that asked for an update asked that a screen that is half made not be shown. Where the copy of the held bytes is not what the emulator holds (the update began in a read that a console of Windows
    /// held part of, `os_pty::advance`), and outside an update, it is `pending`.
    ///
    /// Where a prompt has begun and its end has not come, they are preceded by the sign that it began (`open_prompt`): the scanner of a window that is sent the picture starts with nothing, and
    /// without it the end of the prompt would find no prompt that it could mark, and the command typed at it would have no mark to be written into.
    pub fn pending_for(&self, parser: &Processor<StdSyncHandler>) -> Vec<u8> {
        let held = &self.held;
        let after = if parser.sync_timeout().sync_timeout().is_none() || !held.repainting.is_empty() || held.sync.len() != parser.sync_bytes_count() {
            self.pending()
        } else {
            [BEGIN_SYNC, held.sync.as_slice(), &self.letter.held[..self.letter.len], self.guard.held()].concat()
        };
        let mut bytes = self.open_prompt(&after);
        bytes.extend_from_slice(&after);
        bytes
    }

    /// The sign that a prompt of the shell has begun (`OSC 133 ; A`) with the lines it has had so far, whose own end (`OSC 133 ; B`) has not come: what a scanner that never heard the beginning needs to
    /// mark the prompt when the end comes. The lines are said as `up=` and are those of before `after`, which is what the scanner is sent next and has line feeds of its own that it counts when it hears
    /// them. A prompt that asks for the rest of a command (`k=s`, `k=c`) is not marked, and is said to be that one, with no lines. Where the marks heard were Cursio's own, so is this one: the scanner takes
    /// the marks of whichever shell it heard first, and the ones that come after must be of the same.
    fn open_prompt(&self, after: &[u8]) -> Vec<u8> {
        let Some(lines) = self.prompt else {
            return Vec::new();
        };
        let own = if self.origin == Some(true) { ";cursio" } else { "" };
        if self.continuation {
            // Not marked, and said so: a window that was told nothing would take the end of it for the end of a prompt that began before the picture (`after_picture`).
            return format!("\x1b]133;A;k=s{own}\x07").into_bytes();
        }
        let mut counting = Taps { prompt: Some(0), ..Taps::default() };
        counting.hear(after);
        let before = lines.saturating_sub(counting.prompt.unwrap_or(0));
        format!("\x1b]133;A{own};up={before}\x07").into_bytes()
    }

    /// What was said in `bytes`, with the offset just after each.
    pub fn hear(&mut self, bytes: &[u8]) -> Vec<(usize, Tap)> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if self.state == Ask::Ground {
                // Nearly everything is text, which says nothing; while a prompt is drawn its line feeds are counted.
                let counting = self.prompt.is_some();
                match bytes[at..].iter().position(|&byte| byte == ESC || (counting && byte == b'\n')) {
                    Some(offset) => {
                        at += offset;
                        if bytes[at] == b'\n' {
                            self.prompt = self.prompt.map(|lines| lines.saturating_add(1));
                        } else {
                            self.state = Ask::Escape;
                        }
                        at += 1;
                    }
                    None => break,
                }
                continue;
            }
            if self.state == Ask::Osc {
                let rest = &bytes[at..];
                let span = rest
                    .iter()
                    .position(|&b| matches!(b, BEL | ESC | CAN | SUB))
                    .unwrap_or(rest.len());
                if span > 0 {
                    if !self.long {
                        if self.command.len() + span <= KEPT {
                            self.command.extend_from_slice(&rest[..span]);
                            if self.command.len() >= 5
                                && !self.command.starts_with(b"7;")
                                && !self.command.starts_with(b"9;9;")
                                && !self.command.starts_with(b"133;")
                                && !self.command.starts_with(b"7770;")
                                && !self.command.starts_with(b"7771;")
                                && !is_the_probe_so_far(&self.command)
                            {
                                self.long = true;
                                self.command.clear();
                            }
                        } else {
                            self.long = true;
                            self.command.clear();
                        }
                    }
                    at += span;
                    continue;
                }
            }
            let byte = bytes[at];
            at += 1;
            // An escape in a command that is not followed by a backslash (or by another escape, or by a cancel) ends the command in the
            // emulator, and the byte after it is read there as the byte after any escape: `ESC [` begins a sequence and `ESC ]` another
            // command. So it is here, and not dropped with the command, or a question that comes right after one (`ESC ] 0 ; x ESC [ > q`)
            // would never be answered.
            let state = match (self.state, byte) {
                (Ask::OscEscape | Ask::ApcEscape, b'\\' | ESC | CAN | SUB) => self.state,
                (Ask::OscEscape | Ask::ApcEscape, _) => Ask::Escape,
                (state, _) => state,
            };
            self.state = match (state, byte) {
                (Ask::Osc, BEL) | (Ask::OscEscape, b'\\') => {
                    self.command_ends(at, &mut found);
                    Ask::Ground
                }
                (Ask::Osc, ESC) => Ask::OscEscape,
                (Ask::Osc | Ask::OscEscape, CAN | SUB) => Ask::Ground,
                (Ask::Osc, _) => {
                    if self.command.len() < KEPT {
                        self.command.push(byte);
                    } else {
                        self.long = true;
                    }
                    Ask::Osc
                }
                (Ask::OscEscape, ESC) => Ask::OscEscape,
                (Ask::Apc, BEL) | (Ask::ApcEscape, b'\\') => {
                    self.apc_ends(at, &mut found);
                    Ask::Ground
                }
                (Ask::Apc, ESC) => Ask::ApcEscape,
                (Ask::Apc | Ask::ApcEscape, CAN | SUB) => Ask::Ground,
                (Ask::Apc, _) => {
                    if self.command.len() < KEPT {
                        self.command.push(byte);
                    } else {
                        self.long = true;
                    }
                    Ask::Apc
                }
                (Ask::ApcEscape, ESC) => Ask::ApcEscape,
                (_, ESC) => Ask::Escape,
                (Ask::Escape, b'[') => Ask::Csi,
                (Ask::Escape, b']') => {
                    self.command.clear();
                    self.long = false;
                    Ask::Osc
                }
                (Ask::Escape, b'_') => {
                    self.command.clear();
                    self.long = false;
                    Ask::Apc
                }
                (Ask::Csi, b'?') => {
                    self.private.begin();
                    Ask::Private
                }
                (Ask::Private, b'0'..=b'9') => {
                    self.private.digit(byte);
                    Ask::Private
                }
                (Ask::Private, b';') => {
                    self.private.next();
                    Ask::Private
                }
                // The end of the sequence: a letter between `@` and `~`. Anything between the numbers and it (a space) or a control is none of the three that are read.
                (Ask::Private, b'@'..=b'~') => {
                    if let Some(tap) = self.private.says(byte) {
                        found.push((at, tap));
                    }
                    Ask::Ground
                }
                // The `$` of the question for a mode: the last number is kept and the letter after it says whether this is that question. Any other letter, or a second `$`, ends it as none.
                (Ask::Private, b'$') => {
                    self.private.next();
                    Ask::Dollar
                }
                (Ask::Dollar, b'p') => {
                    if let Some(tap) = self.private.asks() {
                        found.push((at, tap));
                    }
                    Ask::Ground
                }
                (Ask::Csi, b'>') => Ask::Marked,
                (Ask::Marked, b'0') => Ask::Zero,
                (Ask::Marked | Ask::Zero, b'q') => {
                    found.push((at, Tap::Version));
                    Ask::Ground
                }
                _ => Ask::Ground,
            };
        }
        found
    }

    /// An operating system command ended at `end`.
    fn command_ends(&mut self, end: usize, found: &mut Vec<(usize, Tap)>) {
        if self.long {
            return;
        }
        let command = &self.command[..];
        if let Some(uri) = command.strip_prefix(b"7;") {
            if let Some(path) = file_path(uri) {
                found.push((end, Tap::Cwd(path)));
            }
            return;
        }
        // The same said the way a shell of Windows says it (`cmd` in its `PROMPT`, PowerShell in its `prompt`): `9;9;` and the folder.
        if let Some(folder) = command.strip_prefix(b"9;9;") {
            // `windows_folder` says a folder with `\` for `/`, so that a share (`\\server\share\x`) and a device (`\\.\pipe\x`, `\\?\C:\x`) begin with two of them. On Windows they
            // are no folder of this computer, as they are not in an address (`file_path_for`): what looks to see whether the folder is there would ask the network (b2830).
            if let Some(folder) = crate::marks::windows_folder(folder).filter(|folder| !(cfg!(windows) && folder.starts_with(r"\\"))) {
                found.push((end, Tap::Cwd(folder)));
            }
            return;
        }
        if let Some(rest) = command.strip_prefix(b"7770;") {
            if let Some(event) = std::str::from_utf8(rest).ok().and_then(crate::tsp::parse_osc) {
                found.push((end, Tap::Tsp(event)));
            }
            return;
        }
        if let Some(rest) = command.strip_prefix(b"7771;") {
            if let Some((line, candidates)) = std::str::from_utf8(rest).ok().and_then(crate::complete::parse_apc_completion) {
                found.push((end, Tap::Completions { line, candidates }));
            }
            return;
        }
        if let Some(rest) = command.strip_prefix(b"7501;") {
            // Only the probe is a tap: what a program says of its state is read by the scanner of what agents say, in the server.
            if crate::program_status::is_probe(rest) {
                found.push((end, Tap::StatusProbe));
            }
            return;
        }
        let Some(rest) = command.strip_prefix(b"133;") else {
            return;
        };
        let (kind, rest) = (rest.first().copied(), rest.get(1..).unwrap_or_default());
        // `A` or `B` alone, or with what follows after a semicolon.
        if !rest.is_empty() && rest[0] != b';' {
            return;
        }
        let params = || rest.split(|&byte| byte == b';');
        let ours = params().any(|param| param == b"cursio");
        match kind {
            Some(b'A') => {
                let continuation = rest.windows(3).any(|key| key == b"k=s" || key == b"k=c");
                // The first prompt that is one of its own says whose marks these are; the other's are left out.
                if !continuation && *self.origin.get_or_insert(ours) != ours {
                    return;
                }
                // A prompt that began before the picture a window was sent says how many lines it had had, as `up=` (`open_prompt`): a shell does not say that.
                let had = params().find_map(|param| std::str::from_utf8(param.strip_prefix(b"up=")?).ok()?.parse().ok());
                self.prompt = Some(had.unwrap_or(0));
                self.continuation = continuation;
                self.joined = false;
            }
            Some(b'B') => {
                if self.origin.is_some_and(|origin| origin != ours) {
                    return;
                }
                let joined = std::mem::take(&mut self.joined);
                if let Some(up) = self.prompt.take() {
                    if !self.continuation {
                        found.push((end, Tap::PromptEnd { up }));
                    }
                } else if joined && ours {
                    // The beginning of this prompt came before the picture that the window was sent, from a server that does not say so (Cursio's own shells mark no other kind of prompt than the one that is marked).
                    self.origin.get_or_insert(ours);
                    found.push((end, Tap::PromptEnd { up: 0 }));
                }
            }
            Some(b'C') if self.origin.is_none_or(|origin| origin == ours) => found.push((end, Tap::CommandStart)),
            Some(b'D') if self.origin.is_none_or(|origin| origin == ours) => {
                let exit = params().skip(1).find_map(|param| std::str::from_utf8(param).ok()?.parse().ok());
                found.push((end, Tap::CommandEnd { exit }));
            }
            _ => {}
        }
    }

    /// An application program command (`ESC _ ... BEL/ST`) ended at `end`.
    fn apc_ends(&mut self, end: usize, found: &mut Vec<(usize, Tap)>) {
        if self.long {
            return;
        }
        let command = &self.command[..];
        if let Some(rest) = command
            .strip_prefix(b"cursio;complete;")
            .or_else(|| command.strip_prefix(b"cursio;completions;"))
            && let Some((line, candidates)) = std::str::from_utf8(rest).ok().and_then(crate::complete::parse_apc_completion)
        {
            found.push((end, Tap::Completions { line, candidates }));
        }
        // Only a question is a tap: a picture that is sent is the window's to take, and is not answered here.
        if let Some(question) = command.strip_prefix(b"G")
            && crate::term_images::is_query(question)
        {
            found.push((end, Tap::GraphicsQuestion(question.to_vec())));
        }
    }

    /// What time it is for the pace of the probe's replies.
    fn instant(&self) -> std::time::Instant {
        #[cfg(any(test, test_support))]
        if let Some(at) = self.clock {
            return at;
        }
        std::time::Instant::now()
    }

    /// The time, as marks are stamped with it: milliseconds since the epoch, and each one later than the one before it. The start of a
    /// command is the name that its fold is kept under, and the end of one command and the start of the next are heard within one
    /// millisecond when they come in one read (a paste of several lines does that), which would give two blocks one name.
    fn stamp(&mut self) -> u64 {
        #[cfg(any(test, test_support))]
        if let Some(now) = self.now {
            return now;
        }
        self.stamped = crate::marks::now().max(self.stamped.saturating_add(1));
        self.stamped
    }
}

/// What this Mac calls itself: the name that a scene or a test gave it (`CURSIO_THIS_MAC`, read first and only when it says something), else the
/// name the system gives the machine. The system's name is what the network says: on a Mac with no host name set it is an address today and
/// `name.lan` another day, so a golden picture that draws it fails when the answer changes and can never match on another machine. A scene's and
/// a test's own name for this Mac (`ui-kit/scenes/run.sh` says `Studio`) is the same on every machine. Nothing in a person's run sets it.
pub fn this_mac() -> String {
    named_by_a_scene(std::env::var("CURSIO_THIS_MAC").ok().as_deref()).unwrap_or_else(name_of_the_system)
}

/// What this Mac is called in the person's own settings (System Settings, General, About: `Rustam's MacBook Pro`), for the grey hint of the field that names it. `this_mac` is what the network says
/// and may be an address; this is the name a person would give it first. A name that a scene or a test gave comes first, and a system that gives no name (or is not a Mac) says what `this_mac` does.
/// It asks the system, so it is asked once for a window and not in a loop.
pub fn this_mac_as_named() -> String {
    named_by_a_scene(std::env::var("CURSIO_THIS_MAC").ok().as_deref()).or_else(computer_name).unwrap_or_else(name_of_the_system)
}

/// The name that the person's settings give this Mac, read from the system; none where it says nothing or does not answer in a moment. A test never asks the system.
#[cfg(all(target_os = "macos", not(any(test, test_support))))]
fn computer_name() -> Option<String> {
    let (ok, said, _) = crate::catalogue::output_of_binary_within_up_to(std::path::Path::new("/usr/sbin/scutil"), &["--get", "ComputerName"], std::time::Duration::from_secs(2), 1024)?;
    let name = said.trim();
    (ok && !name.is_empty()).then(|| name.to_string())
}

#[cfg(not(all(target_os = "macos", not(any(test, test_support)))))]
fn computer_name() -> Option<String> {
    None
}

/// The name in `CURSIO_THIS_MAC` when there is one: a value that is empty, or only blanks, is no name, so a variable that is set and says
/// nothing leaves the system's name as it is.
fn named_by_a_scene(said: Option<&str>) -> Option<String> {
    let name = said?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// What the system calls this Mac: its host name, without a `.local`.
#[cfg(unix)]
fn name_of_the_system() -> String {
    let mut buffer = [0u8; 256];
    // SAFETY: the buffer is valid for the length given.
    let status = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) };
    if status != 0 {
        return "this Mac".to_string();
    }
    let end = buffer.iter().position(|byte| *byte == 0).unwrap_or(buffer.len());
    let name = String::from_utf8_lossy(&buffer[..end]).into_owned();
    name.strip_suffix(".local").unwrap_or(&name).to_string()
}

/// What a Windows computer calls itself: the name the system keeps in `COMPUTERNAME`, or the words that the call gives where the name cannot be read.
#[cfg(windows)]
fn name_of_the_system() -> String {
    std::env::var("COMPUTERNAME").ok().filter(|name| !name.is_empty()).unwrap_or_else(|| "this PC".to_string())
}

/// The path in what `OSC 7` or an `OSC 8` `file:` address says (`file://host/path`, with the path in percent-encoding),
/// when the host is this computer (see `is_this_mac`) and the decoded path has no control characters.
pub fn file_path(uri: &[u8]) -> Option<String> {
    file_path_for(uri, &this_mac())
}

/// Whether the host of a file address is this computer: none, `localhost`, or its name, in full or as the first word of it. A shell
/// writes `$HOST`, often the short name, where the system says `name.local` or `name.lan`; an address of another computer (a shell
/// in an ssh session says its own) is not a folder here.
fn is_this_mac(host: &str, this: &str) -> bool {
    let (host, this) = (host.to_ascii_lowercase(), this.to_ascii_lowercase());
    let first = |name: &str| name.split('.').next().unwrap_or_default().to_string();
    host.is_empty() || host == "localhost" || host == this || first(&host) == first(&this)
}

fn file_path_for(uri: &[u8], this: &str) -> Option<String> {
    let rest = uri.get(7..).filter(|_| uri[..7].eq_ignore_ascii_case(b"file://"))?;
    let (host, path) = rest.split_at(rest.iter().position(|&byte| byte == b'/')?);
    if !is_this_mac(std::str::from_utf8(host).ok()?, this) {
        return None;
    }
    let mut out = Vec::with_capacity(path.len());
    let mut at = 0;
    while at < path.len() {
        if path[at] == b'%' {
            let digits = std::str::from_utf8(path.get(at + 1..at + 3)?).ok()?;
            out.push(u8::from_str_radix(digits, 16).ok()?);
            at += 3;
        } else {
            out.push(path[at]);
            at += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    // On Windows a path that begins with two separators is a share (`file:////host/share/a`, with the host of the address left out, which is then this computer's), a device (`//./pipe/a`) or a long
    // path (`//?/C:/a`): another computer's file, and to ask the disk whether it is there is to go to the network with the name of the person. A Unix has no share and reads `//a` as `/a`.
    // On Windows a path that begins with two separators of either kind is the name of another computer's share (`//host/share`, which an address with no host
    // says as `file:////host/share`) or of a device (`//./pipe/x`, `//?/C:/x`): it does not lead where the host that was said to be this computer is, and what
    // looks to see whether the file is there (a pointer resting on a link) would ask the network. A path of Unix may begin with two slashes and is as it was.
    if cfg!(windows) && matches!(decoded.as_bytes(), [b'/' | b'\\', b'/' | b'\\', ..]) {
        return None;
    }
    // On Windows the drive is the first part of the path of an address (`/C:/Users/me`), and the folder is the one that has the drive in front. A shell of Unix
    // there (Git Bash, WSL) says its drives its own way (`/c/Users/me`, `/mnt/c/Users/me`): the folder is the same one.
    let decoded = if cfg!(windows) {
        crate::marks::drive_folder(&decoded).or_else(|| crate::marks::unix_drive_folder(&decoded)).unwrap_or(decoded)
    } else {
        decoded
    };
    (!decoded.is_empty() && !decoded.chars().any(char::is_control)).then_some(decoded)
}

/// Gives the emulator what a program printed, in pieces that end where something the emulator does not act on does, and
/// does what is due at each. A program asks for the version, and then for its device attributes, which the emulator
/// does answer, and reads on until that second answer comes: so the answer to the first (put among the emulator's own
/// replies in `replies`, which are sent in order, if there is anyone to answer) has to come before it. And where a
/// prompt ends, the row the cursor is on is marked (see `marks`), which can only be done where the cursor has come to; the
/// start and the end of a command are written into that mark, and the folder the shell says it is in goes with the next.
pub fn advance<L: EventListener>(
    parser: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    taps: &mut Taps,
    replies: Option<&dyn EventListener>,
    bytes: &[u8],
) {
    let mut from = 0;
    for (end, tap) in taps.hear(bytes) {
        // The emulator answers the question for a mode that it does not know with `not recognised`, which is false of the mode that this scanner keeps (`SCHEME_MODE`) and which a program reads as a terminal
        // that has no such mode. So the question is given to it as a sequence that was cancelled (`CAN` ends it, draws nothing and leaves the emulator where it was before the sequence), and the answer is
        // this scanner's own, in the place of the question, below.
        let asks_mode = matches!(tap, Tap::SchemeModeQuestion);
        let given = if asks_mode { end - 1 } else { end };
        if given > from {
            advance_guarded(parser, term, &mut taps.guard, &mut taps.tail, &mut taps.letter, &mut taps.held, &bytes[from..given]);
        }
        if asks_mode {
            advance_guarded(parser, term, &mut taps.guard, &mut taps.tail, &mut taps.letter, &mut taps.held, &[CAN]);
        }
        from = end;
        match tap {
            Tap::Version => {
                if let Some(replies) = replies {
                    replies.send_event(PtyEvent::PtyWrite(version_reply()));
                }
            }
            // Under a held update the bytes have not been acted on yet, and the cursor is not where the prompt ended.
            Tap::PromptEnd { up } => {
                if parser.sync_bytes_count() == 0 {
                    same_screen(term, taps);
                    crate::marks::tag(term, up, taps.cwd.as_deref());
                    taps.marking = Marking::Prompted;
                }
            }
            Tap::CommandStart => {
                // Every start that is said takes a name, also one that is not taken for a run below (a held update, a start that comes before a prompt): what the two scanners take for a run can differ (a window that
                // began from a picture is not where the server is in the words of a prompt), and what they hear said is the same.
                let name = taps.name_run();
                if parser.sync_bytes_count() == 0 {
                    same_screen(term, taps);
                }
                if parser.sync_bytes_count() == 0 && taps.marking == Marking::Prompted {
                    let stamp = taps.stamp();
                    match name {
                        Some(name) => crate::marks::command_started_as(term, stamp, Some(name)),
                        None => crate::marks::command_started(term, stamp),
                    };
                    taps.marking = Marking::Started;
                    taps.started = taps.started.saturating_add(1);
                }
            }
            Tap::CommandEnd { exit } => {
                if parser.sync_bytes_count() == 0 {
                    same_screen(term, taps);
                    // The program that ran is gone, and one that was killed or crashed never turned off what it asked the keyboard for: left on,
                    // the shell would be told Control-C as `CSI 99 ; 5 u` and type it out. Here, in the order of the bytes, nothing of a program
                    // that starts next has been read yet, and a shell that asks for flags of its own does so after this mark.
                    alacritty_terminal::vte::ansi::Handler::pop_keyboard_modes(term, u16::MAX);
                    let ended = taps.stamp();
                    let started = match taps.marking {
                        Marking::Done => None,
                        _ => crate::marks::command_ended(term, exit, ended).and_then(|mark| mark.started),
                    };
                    taps.marking = Marking::Done;
                    if taps.finished.len() >= FINISHED_KEPT {
                        taps.finished.remove(0);
                    }
                    taps.finished.push(Finished { exit, started, ended });
                }
            }
            Tap::Cwd(path) => taps.cwd = Some(path),
            Tap::Tsp(event) if taps.tsp_events.len() < TSP_KEPT => {
                let history = alacritty_terminal::grid::Dimensions::history_size(term.grid()) as i32;
                let line = history + term.grid().cursor.point.line.0;
                taps.tsp_events.push((line, event));
            }
            Tap::Tsp(_) => {}
            // The server answers, as it does the version; the window hears it too and says nothing.
            Tap::GraphicsQuestion(question) => {
                if let Some(replies) = replies
                    && let Some(reply) = crate::term_images::query_reply(&question)
                {
                    replies.send_event(PtyEvent::PtyWrite(reply));
                }
            }
            // The server answers, as it does the version, and the window that hears it says nothing. A pane is given four answers at once and
            // four a second after: the reply is written into the program's own input, which a program that asks in a loop would fill.
            Tap::StatusProbe => {
                if let Some(replies) = replies
                    && taps.asked.allow(taps.instant())
                {
                    replies.send_event(PtyEvent::PtyWrite(crate::program_status::PROBE_REPLY.to_string()));
                }
            }
            // The mode is kept for whoever tells the colours when they change (the server). A window's own copy keeps it too and tells nobody.
            Tap::SchemeNotices { on } => taps.scheme_notices = on,
            // Answered in order, as the version is: a program asks it before the question for its device attributes and reads on until that answer comes. Paced as the probe above is, for the
            // same reason, and left unanswered where the colours are not known.
            Tap::SchemeQuestion => {
                if let Some(replies) = replies
                    && let Some(dark) = taps.ground
                    && taps.asked.allow(taps.instant())
                {
                    replies.send_event(PtyEvent::PtyWrite(scheme_report(dark)));
                }
            }
            // Answered in order, and paced as the question above is. The mode is Cursio's whether or not the colours are known yet (the server tells them when they come), so it is answered where they are not.
            Tap::SchemeModeQuestion => {
                if let Some(replies) = replies
                    && taps.asked.allow(taps.instant())
                {
                    replies.send_event(PtyEvent::PtyWrite(scheme_mode_report(taps.scheme_notices)));
                }
            }
            Tap::Completions { line, candidates } => {
                crate::complete::record_in_band(
                    taps.cwd.as_deref().map(std::path::Path::new),
                    line.as_deref(),
                    candidates.clone(),
                );
                if taps.completions.len() >= FINISHED_KEPT {
                    taps.completions.remove(0);
                }
                taps.completions.push((line, candidates));
            }
        }
    }
    advance_guarded(parser, term, &mut taps.guard, &mut taps.tail, &mut taps.letter, &mut taps.held, &bytes[from..]);
    // A pane that is scrolled back is not left further back than its history by what the program scrolled under it.
    crate::scrollback_kept::keep(term);
}

/// Feeds `bytes` to the terminal emulator, except a title or a write to the clipboard that the program cancels (`guard`), and tells `tail` what the emulator was given.
fn advance_guarded<L: EventListener>(
    parser: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    guard: &mut guard::Guard,
    tail: &mut Tail,
    letter: &mut Letter,
    held: &mut Held,
    bytes: &[u8],
) {
    guard.pass(bytes, |part| {
        tail.feed(part);
        advance_without_chat(parser, term, letter, held, part);
    });
}

/// The first part of a letter of two to four bytes that a read ended in the middle of: one to three bytes, kept until the rest of the letter comes. A pty gives a program's output in reads that end
/// wherever they end, and the parser of the emulator (`vte` 0.15.0, `Parser::advance_partial_utf8`) keeps such a part itself, but when it finishes the letter it steps over every byte that
/// was valid in what it copied for the purpose and not over the one that finished the letter, so the character after a letter that two reads share was never drawn. The emulator is given
/// no letter in two pieces, so it has no part to keep (`advance_whole_letters`).
#[derive(Default)]
struct Letter {
    held: [u8; 3],
    len: usize,
}

impl Letter {
    /// Holds `part`, the unfinished end of what was read (`unfinished_letter` bytes of it, which are at most three).
    fn keep(&mut self, part: &[u8]) {
        self.len = part.len();
        self.held[..part.len()].copy_from_slice(part);
    }
}

/// What the feeding of the emulator keeps that the emulator does not show: the painting of a console that a read ended in the middle of, and the bytes of a synchronized update.
#[derive(Default)]
struct Held {
    /// The painting of a console of Windows that a read ended in the middle of, from its `ESC [ H` on, held back from the emulator until the next read (`os_pty::advance`). Empty
    /// where nothing is held, and always on a system that has no console to paint.
    repainting: Vec<u8>,
    /// What the emulator was given since a synchronized update began, not counting `CSI ? 2026 h`, and holds undrawn until the update ends or its time is over: the emulator keeps it in a buffer of its
    /// own (`Processor::sync_bytes_count` is how much) that nothing can read, and a window that is shown the pane in the middle of the update needs it (`Taps::pending_for`). It is as long as the
    /// emulator says it holds, or it is short of that and means nothing, which is the case for an update that began before this was told (`note_sync`).
    sync: Vec<u8>,
}

/// How much room the copy of the held bytes of an update keeps when the update is over: what the emulator holds is at most 2 MiB, and an update of that size is rare.
const SYNC_ROOM: usize = 256 * 1024;

/// Keeps `held` as the bytes that the emulator holds of a synchronized update, when it was given `given`: it holds the end of everything that it was given since the update began, so what it held before (`before`
/// bytes) and `given` after them, cut from the front to the length that the emulator says it holds now (`after`), is what it holds. Where `held` is not what the emulator held before, it cannot be told, and is
/// left short of what the emulator holds until the update ends.
fn note_sync(held: &mut Vec<u8>, before: usize, after: usize, given: &[u8]) {
    if after == 0 {
        held.clear();
        if held.capacity() > SYNC_ROOM {
            *held = Vec::new();
        }
        return;
    }
    if held.len() != before {
        held.clear();
    }
    held.extend_from_slice(given);
    if held.len() > after {
        held.drain(..held.len() - after);
    }
}

/// How many bytes at the end of `bytes` are the first part of a letter that the bytes after them would finish: none where the text ends in a whole letter, in a byte that is no part of one, or in a
/// byte that no letter begins with (a lead byte followed by a byte that is no continuation is an error already, and is drawn as one).
pub fn unfinished_letter(bytes: &[u8]) -> usize {
    let tail = &bytes[bytes.len().saturating_sub(3)..];
    let Some(at) = tail.iter().rposition(|&byte| byte >= 0xC2) else { return 0 };
    let want = match tail[at] {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return 0,
    };
    let have = tail.len() - at;
    if have < want && tail[at + 1..].iter().all(|byte| (0x80..0xC0).contains(byte)) { have } else { 0 }
}

/// Feeds `bytes` to the parser, with what a letter that the last read began has held (`letter`) in front of them, and without the first part of a letter that these end in, which is kept for the next
/// read. At most three bytes are kept, so there is nothing here for a program to fill; what the parser is given is what it would be given of the whole stream, in the same order.
fn advance_whole_letters<L: EventListener>(parser: &mut Processor<StdSyncHandler>, term: &mut Term<L>, letter: &mut Letter, held: &mut Held, bytes: &[u8]) {
    if letter.len == 0 {
        let cut = bytes.len() - unfinished_letter(bytes);
        letter.keep(&bytes[cut..]);
        if cut > 0 {
            feed(parser, term, held, &bytes[..cut]);
        }
        return;
    }
    let mut joined = Vec::with_capacity(letter.len + bytes.len());
    joined.extend_from_slice(&letter.held[..letter.len]);
    joined.extend_from_slice(bytes);
    let cut = joined.len() - unfinished_letter(&joined);
    letter.keep(&joined[cut..]);
    if cut > 0 {
        feed(parser, term, held, &joined[..cut]);
    }
}

/// Feeds `bytes` to the terminal emulator while skipping complete `OSC 7700` chat event frames, which the emulator ignores.
fn advance_without_chat<L: EventListener>(
    parser: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    letter: &mut Letter,
    held: &mut Held,
    bytes: &[u8],
) {
    const PREFIX: &[u8] = b"\x1b]7700;";
    let mut from = 0;
    let mut scan = 0;
    while let Some(off) = bytes[scan..].iter().position(|&b| b == ESC) {
        let pos = scan + off;
        if bytes[pos..].starts_with(PREFIX) {
            let after = pos + PREFIX.len();
            if let Some(end_off) = bytes[after..].iter().position(|&b| matches!(b, BEL | ESC | CAN | SUB))
                && bytes[after + end_off] == BEL
            {
                if pos > from {
                    advance_whole_letters(parser, term, letter, held, &bytes[from..pos]);
                }
                from = after + end_off + 1;
                scan = from;
                continue;
            }
        }
        scan = pos + 1;
    }
    if from < bytes.len() {
        advance_whole_letters(parser, term, letter, held, &bytes[from..]);
    }
}

/// Gives the terminal emulator `bytes`. A console of Windows paints its screen again when it is resized, which is met on the way, and what of a painting a read ends in the middle of
/// is held in `held.repainting` for the next (`os_pty::advance`). What the emulator holds of a synchronized update is kept as it was given it (`note_sync`), except where a painting was held back,
/// which is not what the emulator was given.
fn feed<L: EventListener>(parser: &mut Processor<StdSyncHandler>, term: &mut Term<L>, held: &mut Held, bytes: &[u8]) {
    let (before, plain) = (parser.sync_bytes_count(), held.repainting.is_empty());
    #[cfg(any(windows, test))]
    crate::os_pty::advance(parser, term, &mut held.repainting, bytes);
    #[cfg(not(any(windows, test)))]
    parser.advance(term, bytes);
    if plain && held.repainting.is_empty() {
        note_sync(&mut held.sync, before, parser.sync_bytes_count(), bytes);
    } else {
        held.sync.clear();
    }
}

/// A program that goes to a screen of its own (an editor with a terminal in it, which says its marks there) or comes back from it
/// is at other rows: what was written for the marks of the one is not what the other needs, so the next start or end is written.
fn same_screen<L: EventListener>(term: &Term<L>, taps: &mut Taps) {
    let alt = term.mode().contains(TermMode::ALT_SCREEN);
    if alt != taps.alt {
        taps.alt = alt;
        taps.marking = Marking::Prompted;
    }
}

const ESC: u8 = 0x1b;
/// `CSI ? 2026 h`, which begins a synchronized update: the emulator holds what it is given after it until `CSI ? 2026 l` or until its time is over (150 ms), and then draws it at once.
const BEGIN_SYNC: &[u8] = b"\x1b[?2026h";
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// A command longer than this is not a notification.
const LIMIT: usize = 4096;
/// A report of an agent may say what a tool is about to be given, which is
/// as long as a file may be; what is longer is not looked at.
pub const REPORT_LIMIT: usize = 64 * 1024;
/// What is shown of a title, and of the text.
const TITLE_LEN: usize = 80;
const BODY_LEN: usize = 240;
/// The title of a `777` notification that is an agent's report.
const REPORT_TITLE: &str = "warp://cli-agent";

/// What a program asked to be told to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: Option<String>,
    pub body: String,
}

/// What was said in the output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Something for the user to be told.
    Notice(Notice),
    /// An agent's report of how it is: the JSON it was said in.
    Report(String),
    /// What `cursio acp` says of the conversation, for a window that shows it
    /// in its own way: the JSON it was said in (see `chat`).
    Chat(String),
    /// How far a program says it has got (`ESC ] 9 ; 4 ; state ; percent`): a bar for its pane and a percent in the rows, and no message.
    Progress(crate::progress::Progress),
    /// What a program says of its state in the Program Status Protocol (`OSC 7501`), and what ends what it said: a prompt or the end of a command
    /// of the shell, a full reset of the terminal (`program_status::Event`).
    ProgramStatus(crate::program_status::Event),
}

#[derive(Clone, Copy, Default)]
enum State {
    /// Plain output.
    #[default]
    Ground,
    /// After an escape.
    Escape,
    /// Inside an operating system command, collecting it.
    Command,
    /// An escape inside one: the end of it, or the start of something else.
    CommandEscape,
    /// Inside an application program command (`ESC _`), kept only while it begins with `cursio;`.
    Apc,
    ApcEscape,
    /// Inside one that is too long to be of use.
    Skip,
    SkipEscape,
}

pub struct Scanner {
    state: State,
    command: Vec<u8>,
    /// A notification of the kitty protocol, which may come in pieces.
    kitty: Option<(String, String)>,
    /// How long a command may be.
    limit: usize,
}

impl Default for Scanner {
    fn default() -> Scanner {
        Scanner::with_limit(LIMIT)
    }
}

impl Scanner {
    /// A scanner that takes commands up to so long.
    pub fn with_limit(limit: usize) -> Scanner {
        Scanner { state: State::default(), command: Vec::new(), kitty: None, limit }
    }

    /// Whether the scanner stands in plain output with no command half heard: the next byte begins whatever it begins, and no command that is heard
    /// next has a beginning in an earlier piece of the output.
    pub fn is_between_commands(&self) -> bool {
        matches!(self.state, State::Ground)
    }

    /// Looks through output for requests to tell the user something, which
    /// are handed back in order. What agents report is not one.
    #[cfg(any(test, test_support))]
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Notice> {
        self.hear(bytes)
            .into_iter()
            .filter_map(|heard| match heard {
                Heard::Notice(notice) => Some(notice),
                Heard::Report(_) | Heard::Chat(_) | Heard::Progress(_) | Heard::ProgramStatus(_) => None,
            })
            .collect()
    }

    /// Looks through output for everything that was said in it, in order.
    pub fn hear(&mut self, bytes: &[u8]) -> Vec<Heard> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if matches!(self.state, State::Ground) {
                // Nearly everything is text, which holds nothing of interest.
                match bytes[at..].iter().position(|&byte| byte == ESC) {
                    Some(offset) => {
                        at += offset + 1;
                        self.state = State::Escape;
                    }
                    None => break,
                }
                continue;
            }
            if matches!(self.state, State::Command) {
                let rest = &bytes[at..];
                let span = rest
                    .iter()
                    .position(|&b| matches!(b, BEL | ESC | CAN | SUB))
                    .unwrap_or(rest.len());
                if span > 0 {
                    if self.command.len() + span <= self.limit {
                        self.command.extend_from_slice(&rest[..span]);
                    } else {
                        self.command.clear();
                        self.state = State::Skip;
                    }
                    at += span;
                    continue;
                }
            }
            if matches!(self.state, State::Skip) {
                let rest = &bytes[at..];
                let span = rest
                    .iter()
                    .position(|&b| matches!(b, BEL | ESC | CAN | SUB))
                    .unwrap_or(rest.len());
                if span > 0 {
                    at += span;
                    continue;
                }
            }
            let byte = bytes[at];
            at += 1;
            self.step(byte, &mut found);
        }
        found
    }

    fn step(&mut self, byte: u8, found: &mut Vec<Heard>) {
        self.state = match (self.state, byte) {
            (State::Ground, ESC) => State::Escape,
            (State::Ground, _) => State::Ground,

            (State::Escape, b']') => self.begin(),
            (State::Escape, b'_') => self.begin_apc(),
            (State::Escape, b'c') => self.reset(found),
            (State::Escape, ESC) => State::Escape,
            (State::Escape, _) => State::Ground,

            (State::Command, BEL) => self.finish(found, 1),
            (State::Command, ESC) => State::CommandEscape,
            (State::Command, CAN | SUB) => State::Ground,
            (State::Command, _) => {
                if self.command.len() >= self.limit {
                    self.command.clear();
                    State::Skip
                } else {
                    self.command.push(byte);
                    State::Command
                }
            }

            (State::CommandEscape, b'\\') => self.finish(found, 2),
            (State::CommandEscape, b']') => self.begin(),
            (State::CommandEscape, b'_') => self.begin_apc(),
            (State::CommandEscape, b'c') => self.reset(found),
            (State::CommandEscape, ESC) => State::Escape,
            (State::CommandEscape, _) => State::Ground,

            (State::Apc, BEL) => self.finish(found, 1),
            (State::Apc, ESC) => State::ApcEscape,
            (State::Apc, CAN | SUB) => State::Ground,
            (State::Apc, _) => {
                const PREFIX: &[u8] = b"cursio;";
                if (self.command.len() < PREFIX.len() && byte != PREFIX[self.command.len()])
                    || self.command.len() >= self.limit
                {
                    self.command.clear();
                    State::Skip
                } else {
                    self.command.push(byte);
                    State::Apc
                }
            }

            (State::ApcEscape, b'\\') => self.finish(found, 2),
            (State::ApcEscape, b']') => self.begin(),
            (State::ApcEscape, b'_') => self.begin_apc(),
            (State::ApcEscape, b'c') => self.reset(found),
            (State::ApcEscape, ESC) => State::Escape,
            (State::ApcEscape, _) => State::Ground,

            (State::Skip, BEL | CAN | SUB) => State::Ground,
            (State::Skip, ESC) => State::SkipEscape,
            (State::Skip, _) => State::Skip,

            (State::SkipEscape, b'\\') => State::Ground,
            (State::SkipEscape, b']') => self.begin(),
            (State::SkipEscape, b'_') => self.begin_apc(),
            (State::SkipEscape, b'c') => self.reset(found),
            (State::SkipEscape, ESC) => State::Escape,
            (State::SkipEscape, _) => State::Ground,
        };
    }

    fn begin(&mut self) -> State {
        self.command.clear();
        State::Command
    }

    fn begin_apc(&mut self) -> State {
        self.command.clear();
        State::Apc
    }

    /// A full reset of the terminal (`ESC c`): every word a program said of its state is taken back (`program_status`). It ends what it came into,
    /// as the terminal does, so a command that never ended is cleared.
    fn reset(&mut self, found: &mut Vec<Heard>) -> State {
        self.command.clear();
        found.push(Heard::ProgramStatus(crate::program_status::Event::Reset));
        State::Ground
    }

    /// The command ended, with an end of `terminator` bytes (a bell is one, `ESC \` is two): what it said is heard.
    fn finish(&mut self, found: &mut Vec<Heard>, terminator: usize) -> State {
        // The Program Status Protocol counts its sequence in bytes and takes the bytes of an alphabet of its own, so it is read from the bytes as
        // they came, and not from a text in which a stray byte has become three.
        if let Some(body) = self.command.strip_prefix(b"7501;") {
            if let crate::program_status::Parsed::Report(report) = crate::program_status::parse(body, terminator) {
                found.push(Heard::ProgramStatus(crate::program_status::Event::Report(report)));
            }
            self.command.clear();
            return State::Ground;
        }
        let text = String::from_utf8_lossy(&self.command).into_owned();
        self.command.clear();
        if let Some(heard) = self.parse(&text) {
            found.push(heard);
        }
        State::Ground
    }

    fn parse(&mut self, command: &str) -> Option<Heard> {
        let (code, rest) = command.split_once(';')?;
        match code {
            // A progress is asked first: what it is not is a message (`iterm` hands none for what is numbers and semicolons).
            "9" => crate::progress::parse(rest).map(Heard::Progress).or_else(|| iterm(rest).map(Heard::Notice)),
            "777" => match report(rest) {
                Some(Some(body)) => Some(Heard::Report(body.to_string())),
                // It says it is a report and has none: not to be shown either.
                Some(None) => None,
                None => rxvt(rest).map(Heard::Notice),
            },
            "99" => self.kitty(rest).map(Heard::Notice),
            // A prompt, or the end of a command: the program that was running is gone, and what it said it was doing is no longer true.
            "133" => match rest.as_bytes() {
                [b'A'] | [b'A', b';', ..] => Some(Heard::ProgramStatus(crate::program_status::Event::Prompt)),
                [b'D'] | [b'D', b';', ..] => Some(Heard::ProgramStatus(crate::program_status::Event::Exit)),
                _ => None,
            },
            "cursio" => crate::tsp::parse_apc_cursio(command.as_bytes()).map(|_| Heard::Report(rest.trim().to_string())),
            crate::chat::EVENT_CODE => Some(Heard::Chat(rest.to_string())),
            _ => None,
        }
    }

    fn kitty(&mut self, rest: &str) -> Option<Notice> {
        let (keys, payload) = rest.split_once(';')?;
        let mut done = true;
        let mut kind = "title";
        let mut encoded = false;
        for key in keys.split(':') {
            match key.split_once('=') {
                Some(("d", "0")) => done = false,
                Some(("p", value)) => kind = value,
                Some(("e", "1")) => encoded = true,
                _ => {}
            }
        }
        // Text that is not plain, and what is not text, is not shown.
        if encoded || !matches!(kind, "title" | "body") {
            self.kitty = None;
            return None;
        }
        let (title, body) = self.kitty.get_or_insert_with(Default::default);
        let part = if kind == "title" { title } else { body };
        if part.len() < LIMIT {
            part.push_str(payload);
        }
        if !done {
            return None;
        }
        let (title, body) = self.kitty.take()?;
        let (title, body) = (clean(&title, TITLE_LEN), clean(&body, BODY_LEN));
        match (title.is_empty(), body.is_empty()) {
            (true, true) => None,
            (false, true) => Some(Notice {
                title: None,
                body: clean(&title, BODY_LEN),
            }),
            (true, false) => Some(Notice { title: None, body }),
            (false, false) => Some(Notice {
                title: Some(title),
                body,
            }),
        }
    }
}

/// `9;text`. The same number is also what ConEmu uses for its own commands (a progress bar, which `progress::parse` has heard before this
/// is asked, and a working directory), which are not messages.
fn iterm(rest: &str) -> Option<Notice> {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && (digits == rest.len() || rest.as_bytes()[digits] == b';') {
        return None;
    }
    let body = clean(rest, BODY_LEN);
    (!body.is_empty()).then_some(Notice { title: None, body })
}

/// `777;notify;warp://cli-agent;body`: the body, when there is one. `None`
/// when it is not one of these.
fn report(rest: &str) -> Option<Option<&str>> {
    let rest = rest.strip_prefix("notify;")?.strip_prefix(REPORT_TITLE)?;
    match rest.strip_prefix(';') {
        Some(body) => Some((!body.trim().is_empty()).then_some(body)),
        None if rest.is_empty() => Some(None),
        // A longer title that merely begins so.
        None => None,
    }
}

/// `777;notify;title;body`.
fn rxvt(rest: &str) -> Option<Notice> {
    let rest = rest.strip_prefix("notify;")?;
    let (title, body) = match rest.split_once(';') {
        Some((title, body)) => (clean(title, TITLE_LEN), clean(body, BODY_LEN)),
        None => (String::new(), clean(rest, BODY_LEN)),
    };
    match (title.is_empty(), body.is_empty()) {
        (true, true) => None,
        (false, true) => Some(Notice {
            title: None,
            body: title,
        }),
        (true, false) => Some(Notice { title: None, body }),
        (false, false) => Some(Notice {
            title: Some(title),
            body,
        }),
    }
}

/// One line of printable text of a sensible length. The characters that turn a line round (`wire::is_turning`) are left out: a
/// program that only prints must not be able to make a notification read as another one (`open invoice.pdf` that ends in `.exe`).
fn clean(text: &str, limit: usize) -> String {
    let flat: String = text
        .chars()
        .filter(|c| !crate::wire::is_turning(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let mut short = crate::graphemes::head(&flat, limit.saturating_sub(1)).to_string();
    short.push('…');
    short
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod graphics_query_tests;
#[cfg(test)]
mod this_mac_tests;
#[cfg(test)]
mod program_status_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod hostile_fifth_tests;
#[cfg(test)]
mod shares_tests;
#[cfg(test)]
mod scheme_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn scan(bytes: &[u8]) -> Vec<Notice> {
        Scanner::default().feed(bytes)
    }

    fn body(text: &str) -> Notice {
        Notice {
            title: None,
            body: text.to_string(),
        }
    }

    #[test]
    fn a_plain_message_ends_with_a_bell_or_a_string_terminator() {
        assert_eq!(scan(b"\x1b]9;build done\x07"), vec![body("build done")]);
        assert_eq!(scan(b"\x1b]9;build done\x1b\\"), vec![body("build done")]);
    }

    #[test]
    fn text_around_it_is_left_alone() {
        let found = scan(b"hello \x1b[31mred\x1b[0m\r\n\x1b]9;ready\x07more\r\n");
        assert_eq!(found, vec![body("ready")]);
    }

    #[test]
    fn it_is_found_when_the_bytes_come_one_at_a_time() {
        let mut scanner = Scanner::default();
        let mut found = Vec::new();
        for byte in b"x\x1b]777;notify;Claude;Needs approval\x1b\\y\x1b]9;two\x07" {
            found.extend(scanner.feed(&[*byte]));
        }
        assert_eq!(
            found,
            vec![
                Notice {
                    title: Some("Claude".into()),
                    body: "Needs approval".into()
                },
                body("two"),
            ]
        );
    }

    #[test]
    fn rxvt_style_may_leave_out_either_part() {
        assert_eq!(
            scan(b"\x1b]777;notify;Title;Text\x07"),
            vec![Notice {
                title: Some("Title".into()),
                body: "Text".into()
            }]
        );
        assert_eq!(scan(b"\x1b]777;notify;Only\x07"), vec![body("Only")]);
        assert_eq!(scan(b"\x1b]777;notify;;Text\x07"), vec![body("Text")]);
        assert_eq!(scan(b"\x1b]777;notify;;\x07"), vec![]);
        // Other things said with 777 are not notifications.
        assert_eq!(scan(b"\x1b]777;preexec\x07"), vec![]);
    }

    #[test]
    fn conemu_commands_that_share_the_number_are_not_messages() {
        // The progress bar is no message for the user, and it is no longer dropped: it is heard apart, as a progress (`progress.rs`).
        assert_eq!(scan(b"\x1b]9;4;1;50\x07"), vec![]);
        assert_eq!(hear(b"\x1b]9;4;1;50\x07"), vec![Heard::Progress(Progress { state: ProgState::Normal, percent: Some(50) })]);
        assert_eq!(scan(b"\x1b]9;9;/Users/me\x07"), vec![]);
        assert_eq!(hear(b"\x1b]9;9;/Users/me\x07"), vec![]);
        // One that says no state says nothing at all.
        assert_eq!(scan(b"\x1b]9;4\x07"), vec![]);
        assert_eq!(hear(b"\x1b]9;4\x07"), vec![]);
        // Text that merely starts with a number is.
        assert_eq!(scan(b"\x1b]9;3 tests failed\x07"), vec![body("3 tests failed")]);
    }

    use crate::progress::{Progress, State as ProgState};

    fn progress(state: ProgState, percent: Option<u8>) -> Heard {
        Heard::Progress(Progress { state, percent })
    }

    #[test]
    fn a_programs_progress_is_heard_in_each_of_its_states_apart_from_what_is_for_the_user() {
        let table: [(&[u8], ProgState, Option<u8>); 11] = [
            (b"\x1b]9;4;0\x07", ProgState::Remove, None),
            (b"\x1b]9;4;0;0\x07", ProgState::Remove, None),
            (b"\x1b]9;4;1;0\x07", ProgState::Normal, Some(0)),
            (b"\x1b]9;4;1;50\x07", ProgState::Normal, Some(50)),
            (b"\x1b]9;4;1;100\x07", ProgState::Normal, Some(100)),
            (b"\x1b]9;4;2;70\x07", ProgState::Error, Some(70)),
            (b"\x1b]9;4;2\x07", ProgState::Error, None),
            (b"\x1b]9;4;3\x07", ProgState::Indeterminate, None),
            (b"\x1b]9;4;4;10\x07", ProgState::Paused, Some(10)),
            // The other end of a command, and a number past its ends.
            (b"\x1b]9;4;1;7\x1b\\", ProgState::Normal, Some(7)),
            (b"\x1b]9;4;1;250\x07", ProgState::Normal, Some(100)),
        ];
        for (bytes, state, percent) in table {
            let said = String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(hear(bytes), vec![progress(state, percent)], "{said:?}");
            assert_eq!(scan(bytes), vec![], "{said:?} is no message for the user");
        }
        // Next to a notification and a title each is heard, in order, and the notification is still one.
        assert_eq!(
            hear(b"\x1b]9;4;1;10\x07\x1b]0;t\x07\x1b]9;built\x07\x1b]9;4;1;20\x07"),
            vec![progress(ProgState::Normal, Some(10)), Heard::Notice(body("built")), progress(ProgState::Normal, Some(20))]
        );
    }

    #[test]
    fn a_bad_state_or_a_bad_number_in_a_progress_says_nothing_and_is_no_message() {
        for bytes in [
            &b"\x1b]9;4;9;50\x07"[..],
            b"\x1b]9;4;x;50\x07",
            b"\x1b]9;4;1;abc\x07",
            b"\x1b]9;4;1\x07",
            b"\x1b]9;4;1;\x07",
            b"\x1b]9;4;-1;5\x07",
            b"\x1b]9;4;;\x07",
            b"\x1b]9;4;\x07",
        ] {
            let said = String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(hear(bytes), vec![], "{said:?}");
            assert_eq!(scan(bytes), vec![], "{said:?}");
        }
        // Text that merely starts with a four is still a message, as it was.
        assert_eq!(scan(b"\x1b]9;4 tests failed\x07"), vec![body("4 tests failed")]);
    }

    #[test]
    fn a_progress_cut_across_two_reads_is_heard_once_wherever_it_is_cut() {
        let whole: &[u8] = b"\x1b]9;4;1;42\x07";
        for at in 0..=whole.len() {
            let mut scanner = Scanner::with_limit(REPORT_LIMIT);
            let mut heard = scanner.hear(&whole[..at]);
            heard.extend(scanner.hear(&whole[at..]));
            assert_eq!(heard, vec![progress(ProgState::Normal, Some(42))], "cut at {at}");
        }
        let ended: &[u8] = b"\x1b]9;4;3\x1b\\";
        for at in 0..=ended.len() {
            let mut scanner = Scanner::with_limit(REPORT_LIMIT);
            let mut heard = scanner.hear(&ended[..at]);
            heard.extend(scanner.hear(&ended[at..]));
            assert_eq!(heard, vec![progress(ProgState::Indeterminate, None)], "cut at {at}");
        }
    }

    #[test]
    fn other_commands_pass_unnoticed() {
        // Title, colours, hyperlinks, the clipboard, the working directory.
        assert_eq!(scan(b"\x1b]0;a title\x07\x1b]8;;https://x.y\x07\x1b]7;file:///tmp\x07"), vec![]);
        assert_eq!(scan(b"\x1b]52;c;aGk=\x07\x1b]11;?\x07"), vec![]);
    }

    #[test]
    fn what_is_shown_is_one_line_of_sensible_length() {
        assert_eq!(scan(b"\x1b]9;  two\tlines\r\nof   text \x07"), vec![body("two lines of text")]);
        assert_eq!(scan("\x1b]9;готово ✅\x07".as_bytes()), vec![body("готово ✅")]);
        let long = format!("\x1b]9;{}\x07", "a".repeat(1000));
        let found = scan(long.as_bytes());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].body.chars().count(), BODY_LEN);
        assert!(found[0].body.ends_with('…'));
        assert_eq!(scan(b"\x1b]9;\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;   \x07"), vec![]);
    }

    #[test]
    fn a_command_that_never_ends_is_dropped_and_what_follows_is_not_lost() {
        let mut bytes = b"\x1b]9;".to_vec();
        bytes.extend(std::iter::repeat_n(b'x', LIMIT * 3));
        bytes.extend(b"\x07\x1b]9;after\x07");
        assert_eq!(scan(&bytes), vec![body("after")]);
    }

    #[test]
    fn an_aborted_command_gives_nothing() {
        assert_eq!(scan(b"\x1b]9;half\x18text\x07"), vec![]);
        // A new escape inside it starts something else.
        assert_eq!(scan(b"\x1b]9;half\x1b[0mtext\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;half\x1b]9;whole\x07"), vec![body("whole")]);
    }

    #[test]
    fn a_stray_escape_does_not_confuse_it() {
        assert_eq!(scan(b"\x1b\x1b\x1b]9;ok\x07"), vec![body("ok")]);
        assert_eq!(scan(b"\x1b[?25l\x1b]9;ok\x07"), vec![body("ok")]);
        assert_eq!(scan(b"\x1b"), vec![]);
    }

    #[test]
    fn kitty_notifications_come_whole_or_in_pieces() {
        assert_eq!(scan(b"\x1b]99;;Hello\x1b\\"), vec![body("Hello")]);
        assert_eq!(
            scan(b"\x1b]99;i=1:d=0:p=title;Build\x1b\\\x1b]99;i=1:p=body;passed\x1b\\"),
            vec![Notice {
                title: Some("Build".into()),
                body: "passed".into()
            }]
        );
        // Not text, or not plain.
        assert_eq!(scan(b"\x1b]99;i=1:p=close;\x1b\\"), vec![]);
        assert_eq!(scan(b"\x1b]99;e=1;SGVsbG8=\x1b\\"), vec![]);
    }

    fn hear(bytes: &[u8]) -> Vec<Heard> {
        Scanner::with_limit(REPORT_LIMIT).hear(bytes)
    }

    fn said(json: &str, end: &[u8]) -> Vec<u8> {
        let mut bytes = b"\x1b]777;notify;warp://cli-agent;".to_vec();
        bytes.extend(json.as_bytes());
        bytes.extend(end);
        bytes
    }

    #[test]
    fn an_agents_report_is_told_apart_from_a_message_for_the_user() {
        let json = r#"{"v":1,"agent":"omp","event":"stop","response":"a; b"}"#;
        for end in [&b"\x07"[..], &b"\x1b\\"[..]] {
            let bytes = said(json, end);
            // Nobody is to be shown it...
            assert_eq!(scan(&bytes), vec![]);
            // ...and whoever listens for what agents say has it whole, with the
            // semicolon that is in it.
            assert_eq!(hear(&bytes), vec![Heard::Report(json.to_string())]);
        }
        // Text around it, and a message of the usual kind beside it.
        let mut bytes = b"hi\r\n\x1b]9;built\x07".to_vec();
        bytes.extend(said(json, b"\x07"));
        bytes.extend(b"\r\nbye");
        assert_eq!(scan(&bytes), vec![body("built")]);
        assert_eq!(hear(&bytes), vec![Heard::Notice(body("built")), Heard::Report(json.to_string())]);
    }

    #[test]
    fn a_report_comes_in_pieces_like_the_rest() {
        let json = r#"{"event":"prompt_submit","query":"fix it"}"#;
        let bytes = said(json, b"\x07");
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut heard = Vec::new();
        for byte in &bytes {
            heard.extend(scanner.hear(&[*byte]));
        }
        assert_eq!(heard, vec![Heard::Report(json.to_string())]);
    }

    #[test]
    fn what_merely_begins_like_a_report_is_a_message_and_a_report_with_nothing_is_nothing() {
        assert_eq!(
            scan(b"\x1b]777;notify;warp://cli-agent-two;text\x07"),
            vec![Notice { title: Some("warp://cli-agent-two".into()), body: "text".into() }]
        );
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent\x07"), vec![]);
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent;\x07"), vec![]);
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent;  \x07"), vec![]);
        assert_eq!(scan(b"\x1b]777;notify;warp://cli-agent;\x07"), vec![]);
    }

    #[test]
    fn a_long_report_is_for_the_scanner_that_was_told_to_take_it() {
        let json = format!(r#"{{"event":"permission_request","tool_input":{{"command":"{}"}}}}"#, "x".repeat(10_000));
        let bytes = said(&json, b"\x07");
        // One that is made for messages drops it, and goes on.
        let mut notices = Scanner::default();
        let mut more = bytes.clone();
        more.extend(b"\x1b]9;after\x07");
        assert_eq!(notices.hear(&more), vec![Heard::Notice(body("after"))]);
        assert_eq!(hear(&bytes), vec![Heard::Report(json)]);
    }

    #[test]
    fn plenty_of_output_is_scanned_quickly() {
        let line = b"\x1b[38;5;196mhello world, this is output\x1b[0m\r\n";
        let bytes: Vec<u8> = line.iter().cycle().take(8 * 1024 * 1024).copied().collect();
        // What it costs is the work of this thread, which is its CPU clock and not the wall's: a process that is not run for seconds moves the
        // wall clock for nothing.
        let started = crate::testkit::mutate::thread_cpu_time();
        let mut scanner = Scanner::default();
        assert!(scanner.feed(&bytes).is_empty());
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(started);
        // Debug builds are slow; what matters is that it is not absurd.
        assert!(took < std::time::Duration::from_secs(2), "{took:?} of CPU time");
    }

    #[test]
    fn what_a_conversation_says_for_a_window_is_heard_by_the_window_alone() {
        let json = r#"{"t":"said","text":"a; b\n```rust\nfn main() {}\n```","fresh":false}"#;
        // The scanner hands over what follows the code, whole: it does not know the key of the pane, and the window that does
        // decides whether it is a conversation (see `chat::open`).
        let sealed = format!("00112233445566778899aabbccddeeff;{json}");
        let mut bytes = b"before\r\n".to_vec();
        bytes.extend(format!("\x1b]7700;{sealed}\x07").bytes());
        bytes.extend(format!("\x1b]7700;{sealed}\x1b\\").bytes());
        bytes.extend(b"\x1b]9;built\x07after");
        // Nobody is shown it, and the notice beside it is not lost.
        assert_eq!(scan(&bytes), vec![body("built")]);
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        assert_eq!(
            scanner.hear(&bytes),
            vec![Heard::Chat(sealed.clone()), Heard::Chat(sealed.clone()), Heard::Notice(body("built"))]
        );
        // It comes in pieces like the rest.
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut heard = Vec::new();
        for byte in &bytes {
            heard.extend(scanner.hear(&[*byte]));
        }
        assert_eq!(heard.len(), 3, "{heard:?}");
    }

    // ---- what the emulator is set to ----------------------------------------

    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::TermMode;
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

    /// An emulator, set as the window and the server set theirs, that has been given `bytes`, and what it had to say.
    fn run(osc52: Osc52, bytes: &[u8]) -> (Term<Recorder>, Vec<PtyEvent>) {
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, osc52), &Size, events.clone());
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes);
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        (term, said)
    }

    /// What goes back to the program: the replies, and an empty clipboard for a program that asked for it.
    fn back(events: &[PtyEvent]) -> String {
        events
            .iter()
            .filter_map(|event| match event {
                PtyEvent::PtyWrite(text) => Some(text.clone()),
                PtyEvent::ClipboardLoad(_, format) => Some(format("")),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_program_is_told_which_kitty_keyboard_flags_are_on() {
        // Nothing asked for yet; the query is answered all the same, which is how a program learns it may ask.
        assert_eq!(back(&run(Osc52::OnlyCopy, b"\x1b[?u").1), "\x1b[?0u");
        // Pushed, stacked, and taken off again.
        let (term, said) = run(Osc52::OnlyCopy, b"\x1b[>1u\x1b[?u\x1b[>11u\x1b[?u\x1b[<u\x1b[?u\x1b[<u\x1b[?u");
        assert_eq!(back(&said), "\x1b[?1u\x1b[?11u\x1b[?1u\x1b[?0u");
        assert!(!term.mode().intersects(TermMode::KITTY_KEYBOARD_PROTOCOL));
    }

    #[test]
    fn a_program_can_set_the_kitty_flags_instead_of_stacking_them() {
        // All of them are replaced, the ones named are added, the ones named are taken away. The core keeps what was set
        // in the screen's mode, which is what the keys are told by, and does not touch the stack that a query is
        // answered from: so it is the mode that is looked at.
        let after = |bytes: &[u8]| run(Osc52::OnlyCopy, bytes).0.mode().intersection(TermMode::KITTY_KEYBOARD_PROTOCOL);
        assert_eq!(after(b"\x1b[=8;1u"), TermMode::REPORT_ALL_KEYS_AS_ESC);
        assert_eq!(after(b"\x1b[=8;1u\x1b[=1;2u"), TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::DISAMBIGUATE_ESC_CODES);
        assert_eq!(after(b"\x1b[=9;1u\x1b[=8;3u"), TermMode::DISAMBIGUATE_ESC_CODES);
    }

    #[test]
    fn the_main_screen_and_the_alternate_one_keep_their_own_kitty_flags() {
        // A shell asked for one thing, and an editor on the alternate screen for another; leaving the editor puts the
        // shell's back.
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b[>1u\x1b[?1049h\x1b[?u\x1b[>2u\x1b[?u\x1b[?1049l\x1b[?u");
        assert_eq!(back(&said), "\x1b[?0u\x1b[?2u\x1b[?1u");
    }

    fn heard(bytes: &[u8]) -> Vec<(usize, Tap)> {
        Taps::default().hear(bytes)
    }

    #[test]
    fn the_version_question_is_found_whole_or_in_pieces_and_only_that_one() {
        let mut taps = Taps::default();
        assert_eq!(taps.hear(b"ab\x1b[>qcd\x1b[>0q"), vec![(6, Tap::Version), (13, Tap::Version)]);
        // The other questions that look alike are not it.
        assert_eq!(taps.hear(b"\x1b[>1q\x1b[?q\x1b[>c\x1b[ q\x1b>q\x1b[>00q\x1b[0q"), vec![]);
        let mut taps = Taps::default();
        let mut ends = Vec::new();
        for byte in b"x\x1b[>0qy" {
            ends.extend(taps.hear(&[*byte]));
        }
        assert_eq!(ends, vec![(1, Tap::Version)]);
    }

    #[test]
    fn the_end_of_a_prompt_is_found_with_how_many_rows_it_took() {
        // One line: `A`, text, `B`. Two: a line feed between them, as the pty gives it.
        let one = b"\x1b]133;A\x07$ \x1b]133;B\x07";
        assert_eq!(heard(one), vec![(one.len(), Tap::PromptEnd { up: 0 })]);
        let two = b"\x1b]133;A\x07~/proj\r\n$ \x1b]133;B\x07";
        assert_eq!(heard(two), vec![(two.len(), Tap::PromptEnd { up: 1 })]);
        // Either end of a command, with what follows after a semicolon, and in pieces cut anywhere.
        let bytes = b"out\n\x1b]133;D;0\x1b\\\x1b]133;A;cl=m;aid=1\x1b\\a\nb\nc\n\x1b]133;B\x1b\\$ ";
        let mut taps = Taps::default();
        let mut found = Vec::new();
        for byte in bytes {
            found.extend(taps.hear(&[*byte]).into_iter().map(|(_, tap)| tap));
        }
        assert_eq!(found, vec![Tap::CommandEnd { exit: Some(0) }, Tap::PromptEnd { up: 3 }]);
        // The line feeds before the prompt, and after it, are not its rows.
        let found: Vec<Tap> = heard(b"\n\n\x1b]133;A\x07\n\x1b]133;B\x07\n\n").into_iter().map(|(_, tap)| tap).collect();
        assert_eq!(found, vec![Tap::PromptEnd { up: 1 }]);
    }

    #[test]
    fn what_is_not_the_end_of_a_prompt_is_not_found() {
        // The prompt that asks for the rest of a command.
        assert_eq!(heard(b"\x1b]133;A;k=s\x07> \x1b]133;B\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A;k=c\x07> \x1b]133;B\x07"), vec![]);
        // The end of one that did not begin, other commands that begin alike, and commands that were cancelled.
        assert_eq!(heard(b"\x1b]133;B\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A\x07\x1b]1330;B\x07\x1b]133;Bx\x07\x1b]133;Cx\x07\x1b]133;E;0\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A\x07\x1b]133;B\x18\x07"), vec![]);
        // Nor what is only text.
        assert_eq!(heard(b"\x1b]133;A\x07 ]133;B\x07"), vec![]);
        assert_eq!(heard(b"plenty of output \n\n\x1b[31m red \x1b[0m"), vec![]);
    }

    fn taps(bytes: &[u8]) -> Vec<Tap> {
        heard(bytes).into_iter().map(|(_, tap)| tap).collect()
    }

    #[test]
    fn the_start_and_the_end_of_a_command_are_found_with_the_status_the_shell_gave() {
        assert_eq!(taps(b"\x1b]133;C\x07out\n\x1b]133;D;0\x07"), vec![Tap::CommandStart, Tap::CommandEnd { exit: Some(0) }]);
        assert_eq!(taps(b"\x1b]133;D;130\x1b\\"), vec![Tap::CommandEnd { exit: Some(130) }]);
        assert_eq!(taps(b"\x1b]133;D;-1\x07"), vec![Tap::CommandEnd { exit: Some(-1) }]);
        // Said with no status, or with something that is not one, or with what follows it.
        assert_eq!(taps(b"\x1b]133;D\x07"), vec![Tap::CommandEnd { exit: None }]);
        assert_eq!(taps(b"\x1b]133;D;\x07"), vec![Tap::CommandEnd { exit: None }]);
        assert_eq!(taps(b"\x1b]133;D;oops\x07"), vec![Tap::CommandEnd { exit: None }]);
        assert_eq!(taps(b"\x1b]133;D;2;cursio\x07"), vec![Tap::CommandEnd { exit: Some(2) }]);
        assert_eq!(taps(b"\x1b]133;C;cursio\x07"), vec![Tap::CommandStart]);
        // In pieces cut anywhere.
        let mut taps = Taps::default();
        let mut found = Vec::new();
        for byte in b"x\x1b]133;C\x07y\x1b]133;D;7\x1b\\" {
            found.extend(taps.hear(&[*byte]).into_iter().map(|(_, tap)| tap));
        }
        assert_eq!(found, vec![Tap::CommandStart, Tap::CommandEnd { exit: Some(7) }]);
    }

    /// Only a Windows build runs this: the name of the computer is the one in `COMPUTERNAME`, and the words for none where there is not one.
    #[cfg(windows)]
    #[test]
    fn a_windows_computer_is_called_by_its_computer_name_or_by_the_words_for_none() {
        assert!(!this_mac().is_empty());
        assert_eq!(file_path_for(b"file://localhost/a", &this_mac()).as_deref(), Some("/a"));
    }

    #[test]
    fn the_folder_the_shell_is_in_is_found_decoded_and_only_when_it_is_a_file_address() {
        assert_eq!(taps(b"\x1b]7;file://localhost/Users/me/my%20proj\x07"), vec![Tap::Cwd("/Users/me/my proj".into())]);
        assert_eq!(taps(b"\x1b]7;file:///tmp\x1b\\"), vec![Tap::Cwd("/tmp".into())]);
        assert_eq!(taps(format!("\x1b]7;file://{}/%D0%BF\x07", this_mac()).as_bytes()), vec![Tap::Cwd("/п".into())]);
        assert!(taps(b"\x1b]7;https://x.y/z\x07\x1b]7;file://localhost\x07\x1b]7;\x07\x1b]70;file:///a\x07").is_empty());
        // Another machine or a path with control characters is not a folder on this Mac.
        assert!(taps(b"\x1b]7;file://other-host/x\x07").is_empty());
        assert!(taps(b"\x1b]7;file:///a%1bb\x07").is_empty());
        assert!(taps(b"\x1b]7;file:///a%0ab\x07").is_empty());
        // The name of this computer is taken in full or short, whichever the shell writes, in any case.
        assert_eq!(file_path_for(b"file://Mini/x", "mini.local").as_deref(), Some("/x"));
        assert_eq!(file_path_for(b"file://mini.lan/x", "mini").as_deref(), Some("/x"));
        assert_eq!(file_path_for(b"file://localhost/a%20b", "mini").as_deref(), Some("/a b"));
        assert_eq!(file_path_for(b"file:///a%1bb", "mini"), None);
        assert_eq!(file_path_for(b"file://other/x", "mini.local"), None);
        // A folder is long, and a command that is much longer is not looked at, and what follows it is.
        let mut bytes = b"\x1b]7;file:///".to_vec();
        bytes.extend(std::iter::repeat_n(b'a', KEPT * 2));
        bytes.extend(b"\x07\x1b]7;file:///after\x07");
        assert_eq!(taps(&bytes), vec![Tap::Cwd("/after".into())]);
        let mut bytes = b"\x1b]7;file:///".to_vec();
        bytes.extend(std::iter::repeat_n(b'b', 1500));
        bytes.extend(b"\x07");
        assert_eq!(taps(&bytes).len(), 1);
    }

    #[test]
    fn the_folder_that_a_windows_shell_says_with_osc_9_9_is_found_whole_with_or_without_quotes_and_nothing_else_is() {
        // What a `PROMPT` of cmd and a `prompt` function of PowerShell write, and Windows Terminal reads: the folder, in quotes where it has blanks.
        assert_eq!(taps(b"\x1b]9;9;C:\\Users\\me\x07"), vec![Tap::Cwd(r"C:\Users\me".into())]);
        assert_eq!(taps(b"\x1b]9;9;\"C:\\My Folder\\\"\x1b\\"), vec![Tap::Cwd(r"C:\My Folder\".into())]);
        assert_eq!(taps(b"\x1b]9;9;D:/work/\xd0\xbf\x07"), vec![Tap::Cwd("D:\\work\\\u{43f}".into())]);
        // Mended by b2834 d (this line said that a share is found whole): on Windows a share is no folder of this computer, and what looks whether it is there asks the network
        // (b2830, `shares_tests` has each spelling). A Unix has no shares, and a folder of one in the shell's own words is as it was.
        assert_eq!(taps(b"\x1b]9;9;\\\\server\\share\\x\x07"), if cfg!(windows) { vec![] } else { vec![Tap::Cwd(r"\\server\share\x".into())] });
        // Said in pieces cut anywhere, it is found as when it is whole.
        let mut ears = Taps::default();
        let mut found = Vec::new();
        for byte in b"out\x1b]9;9;C:\\a b\x07" {
            found.extend(ears.hear(&[*byte]).into_iter().map(|(_, tap)| tap));
        }
        assert_eq!(found, vec![Tap::Cwd(r"C:\a b".into())]);
        // A folder that is not whole is another place at every prompt, and what only begins like it, a notification or a progress, is not a folder.
        for not in [&b"Users\\me"[..], b"", b"\"\"", b"C:", b"/c/Users/me", b"C:\\a\x01b"] {
            let mut bytes = b"\x1b]9;9;".to_vec();
            bytes.extend(not);
            bytes.push(7);
            assert!(taps(&bytes).is_empty(), "{:?}", String::from_utf8_lossy(not));
        }
        assert!(taps(b"\x1b]9;9 apples\x07\x1b]9;4;1;50\x07\x1b]9;8;C:\\x\x07\x1b]99;9;C:\\x\x07").is_empty());
        // It is no notification either: what a program says that the window shows is not made of it.
        assert_eq!(scan(b"\x1b]9;9;C:\\Users\\me\x07"), vec![]);
    }

    #[test]
    fn a_file_address_with_a_drive_is_the_folder_with_that_drive_on_windows_and_the_path_it_says_on_a_mac() {
        let (drive, rest) = if cfg!(windows) { (r"C:\Users\me\my proj", r"D:\") } else { ("/C:/Users/me/my proj", "/D:") };
        assert_eq!(file_path_for(b"file:///C:/Users/me/my%20proj", "mini").as_deref(), Some(drive));
        assert_eq!(file_path_for(b"file://localhost/D:", "mini").as_deref(), Some(rest));
        assert_eq!(taps(b"\x1b]7;file:///C:/Users/me/my%20proj\x07"), vec![Tap::Cwd(drive.into())]);
        // A path that is no drive is as the address says it, and one with a control character is none, on either.
        assert_eq!(file_path_for(b"file:///tmp/x", "mini").as_deref(), Some("/tmp/x"));
        assert_eq!(file_path_for(b"file:///C:/a%0ab", "mini"), None);
    }

    #[test]
    fn the_folder_that_git_bash_and_wsl_say_is_the_folder_of_windows_on_windows_and_the_path_they_say_on_a_mac() {
        // What the script of bash says (`$PWD` with what is not plain in `%XX`): MSYS has the drives under the root, WSL under `/mnt`.
        let (git, wsl, space) = if cfg!(windows) {
            (r"C:\Users\me\my proj", r"D:\work", r"C:\Users\me\a b")
        } else {
            ("/c/Users/me/my proj", "/mnt/d/work", "/c/Users/me/a b")
        };
        assert_eq!(file_path_for(b"file://DESK/c/Users/me/my%20proj", "desk").as_deref(), Some(git));
        assert_eq!(file_path_for(b"file://desk/mnt/d/work", "desk").as_deref(), Some(wsl));
        assert_eq!(taps(b"\x1b]7;file://localhost/c/Users/me/a%20b\x07"), vec![Tap::Cwd(space.into())]);
        // A path of the distribution itself, one name alone and a path with a control character are as said, or none, on either.
        assert_eq!(file_path_for(b"file://desk/home/me/proj", "desk").as_deref(), Some("/home/me/proj"));
        assert_eq!(file_path_for(b"file://desk/c", "desk").as_deref(), Some("/c"));
        assert_eq!(file_path_for(b"file://desk/c/a%0ab", "desk"), None);
    }

    #[test]
    fn whose_marks_are_heard_is_decided_by_the_first_prompt_and_the_others_are_left_out() {
        // Cursio's shell script first: a shell that says its own after it is not heard.
        let mut ours = Taps::default();
        let found: Vec<Tap> = ours
            .hear(b"\x1b]133;A;cursio\x07\x1b]133;A\x07$ \x1b]133;B\x07\x1b]133;B;cursio\x07\x1b]133;C\x07\x1b]133;C;cursio\x07\x1b]133;D;1\x07\x1b]133;D;0;cursio\x07")
            .into_iter()
            .map(|(_, tap)| tap)
            .collect();
        assert_eq!(found, vec![Tap::PromptEnd { up: 0 }, Tap::CommandStart, Tap::CommandEnd { exit: Some(0) }]);
        // The other way round.
        let mut theirs = Taps::default();
        let found: Vec<Tap> = theirs
            .hear(b"\x1b]133;A\x07\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07\x1b]133;B\x07\x1b]133;C;cursio\x07\x1b]133;C\x07\x1b]133;D;1;cursio\x07\x1b]133;D;0\x07")
            .into_iter()
            .map(|(_, tap)| tap)
            .collect();
        assert_eq!(found, vec![Tap::PromptEnd { up: 0 }, Tap::CommandStart, Tap::CommandEnd { exit: Some(0) }]);
        // Before any prompt there is nobody to prefer: the end of a command that began before this window did is taken.
        assert_eq!(taps(b"\x1b]133;D;3;cursio\x07"), vec![Tap::CommandEnd { exit: Some(3) }]);
        // The prompt for the rest of a command does not decide it.
        let mut taps = Taps::default();
        assert!(taps.hear(b"\x1b]133;A;k=s\x07> \x1b]133;B\x07").is_empty());
        assert_eq!(taps.hear(b"\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07").len(), 1);
    }

    #[test]
    fn a_command_that_ends_is_kept_for_whoever_asks_with_when_it_began() {
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events);
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        taps.now = Some(1_000);
        advance(&mut parser, &mut term, &mut taps, None, b"\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07");
        taps.now = Some(4_000);
        advance(&mut parser, &mut term, &mut taps, None, b"out\r\n\x1b]133;D;2\x07");
        assert_eq!(taps.finished, vec![Finished { exit: Some(2), started: Some(1_000), ended: 4_000 }]);
        // Many of them are not all kept.
        for _ in 0..40 {
            advance(&mut parser, &mut term, &mut taps, None, b"\x1b]133;D;0\x07");
        }
        assert_eq!(taps.finished.len(), FINISHED_KEPT);
    }

    #[test]
    fn commands_heard_in_one_read_are_stamped_one_after_the_other_never_with_the_same_millisecond() {
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events);
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        // A short command and a long one that come in one read, as a paste of two lines is heard: the clock says one millisecond for all
        // four marks, and a block's start is what its fold is kept under.
        let heard = [
            &b"\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07a\r\n\x1b]133;D;0\x07"[..],
            &b"\x1b]133;A\x07$ \x1b]133;B\x07seq\r\n\x1b]133;C\x07b\r\n\x1b]133;D;0\x07"[..],
        ]
        .concat();
        advance(&mut parser, &mut term, &mut taps, None, &heard);
        let [first, second] = &taps.finished[..] else { panic!("two commands ended, not {:?}", taps.finished) };
        let first_began = first.started.expect("the first is in the rows");
        let second_began = second.started.expect("the second is in the rows");
        assert!(first_began < first.ended && first.ended < second_began && second_began < second.ended, "{first:?} {second:?}");
    }

    #[test]
    fn the_version_is_answered_in_xterms_shape_and_before_the_device_attributes_that_follow_it() {
        let reply = version_reply();
        assert!(reply.starts_with("\x1bP>|Cursio(") && reply.ends_with(")\x1b\\"), "{reply:?}");

        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"text\x1b[>q\x1b[c");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("{reply}\x1b[?6c"));

        // The same when the question is cut in two, and the other way round it is the other way round.
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"\x1b[>");
        assert!(events.0.lock().unwrap().is_empty());
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"0q\x1b[c");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("{reply}\x1b[?6c"));
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"\x1b[c\x1b[>q");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("\x1b[?6c{reply}"));

        // Nobody to answer (the window: the server does), and nothing is said.
        advance(&mut parser, &mut term, &mut taps, None, b"\x1b[>q");
        assert!(events.0.lock().unwrap().is_empty());
    }

    #[test]
    fn a_program_can_put_text_on_the_clipboard_and_the_window_is_told() {
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b]52;c;aGk=\x07");
        assert!(said.iter().any(|event| matches!(event, PtyEvent::ClipboardStore(_, text) if text == "hi")), "{said:?}");
    }

    #[test]
    fn a_program_that_asks_for_the_clipboard_is_answered_with_an_empty_one_and_only_by_the_server() {
        // The window's emulator does not let it through at all.
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b]52;c;?\x07");
        assert!(said.is_empty(), "{said:?}");
        // The server's does, and what goes back is empty, whatever is on the clipboard.
        let (_, said) = run(Osc52::CopyPaste, b"\x1b]52;c;?\x07");
        assert_eq!(back(&said), "\x1b]52;c;\x07");
        let (_, said) = run(Osc52::CopyPaste, b"\x1b]52;p;?\x1b\\");
        assert_eq!(back(&said), "\x1b]52;p;\x1b\\");
    }

    #[test]
    fn in_band_completions_are_heard_via_apc_and_osc_7771_and_cached() {
        let _lock = crate::complete::lock_in_band_cache();
        crate::complete::clear_in_band_cache();
        let apc = b"\x1b_cursio;complete;line=git ch\ncheckout\tswitch branches\t\tmain_porcelain_commands\t\ncherry-pick\tapply commits\t\tmain_porcelain_commands\t\n\x1b\\";
        let found = taps(apc);
        assert_eq!(found.len(), 1);
        match &found[0] {
            Tap::Completions { line, candidates } => {
                assert_eq!(line.as_deref(), Some("git ch"));
                assert_eq!(candidates.len(), 2);
                assert_eq!(candidates[0].word, "checkout");
                assert_eq!(candidates[0].note, "switch branches");
            }
            other => panic!("unexpected tap: {other:?}"),
        }

        let osc = b"\x1b]7771;{\"line\":\"cd \",\"candidates\":[{\"word\":\"src/\",\"dir\":true}]}\x07";
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events);
        let (mut parser, mut taps_state) = (Processor::<StdSyncHandler>::new(), Taps::default());
        advance(&mut parser, &mut term, &mut taps_state, None, b"\x1b]7;file://localhost/tmp/cursio-osc-comp\x07");
        advance(&mut parser, &mut term, &mut taps_state, None, osc);
        assert_eq!(taps_state.completions.len(), 1);
        let cached = crate::complete::in_band_candidates(std::path::Path::new("/tmp/cursio-osc-comp"), "cd ")
            .expect("cached from OSC 7771");
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0].word, "src/");
        assert!(cached[0].dir);
        crate::complete::clear_in_band_cache();
    }

    #[test]
    fn tsp_event_line_tracks_scrollback_history_size() {
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events);
        let (mut parser, mut taps_state) = (Processor::<StdSyncHandler>::new(), Taps::default());

        // Scroll the 24-row terminal so `history_size() > 0`.
        for i in 0..30 {
            advance(&mut parser, &mut term, &mut taps_state, None, format!("row {i}\r\n").as_bytes());
        }
        let history = term.history_size() as i32;
        assert!(history > 0);
        let cursor_row = term.grid().cursor.point.line.0;

        advance(
            &mut parser,
            &mut term,
            &mut taps_state,
            None,
            b"\x1b]7770;{\"type\":\"task_start\",\"id\":\"t-scroll\",\"title\":\"Scrolled\"}\x07",
        );
        assert_eq!(taps_state.tsp_events.len(), 1);
        assert_eq!(taps_state.tsp_events[0].0, history + cursor_row);
    }

    #[test]
    fn a_double_click_on_a_path_stops_before_the_line_number() {
        use super::{word_at, word_in_term};
        use alacritty_terminal::index::{Column, Line, Point};

        let cases = [
            ("  src/view.rs:1503:19:  let count = whole as i32;", "view.rs", "src/view.rs"),
            ("  src/view.rs:1503:19:  let count = whole as i32;", "1503", "1503"),
            ("  src/view.rs:1503:19:  let count = whole as i32;", "19", "19"),
            ("  --> ~/src/cursio-dev/lib.rs:12:5", "cursio-dev", "~/src/cursio-dev/lib.rs"),
            ("  --> ~/src/cursio-dev/lib.rs:12:5", "12", "12"),
            ("  --> ~/src/cursio-dev/lib.rs:12:5", "5", "5"),
            ("error: mismatched types in std::mem::replace", "error", "error"),
            ("error: mismatched types in std::mem::replace", "mem", "std::mem::replace"),
            ("see https://example.com/a/b?x=1&y=2#top, then", "example", "https://example.com/a/b?x=1&y=2#top"),
            ("clone git@github.com:owner/repo.git now", "owner", "git@github.com:owner/repo.git"),
            ("say \"quoted word\" and (in parens) [or brackets]", "quoted", "quoted"),
            ("KEY=value;other and a_b-c.d", "value", "KEY=value"),
        ];
        for (line, click_in, expected) in cases {
            assert_eq!(word_at(line, click_in), expected, "line={line:?} click_in={click_in:?}");
        }

        // Also verify `word_in_term` on an emulator grid row.
        let (term, _) = run(Osc52::OnlyCopy, b"  src/view.rs:1503:19:  std::mem::take  https://example.com/path");
        assert_eq!(
            word_in_term(&term, Point::new(Line(0), Column(6))),
            Some((Point::new(Line(0), Column(2)), Point::new(Line(0), Column(12))))
        );
        assert_eq!(
            word_in_term(&term, Point::new(Line(0), Column(15))),
            Some((Point::new(Line(0), Column(14)), Point::new(Line(0), Column(17))))
        );
        assert_eq!(
            word_in_term(&term, Point::new(Line(0), Column(28))),
            Some((Point::new(Line(0), Column(24)), Point::new(Line(0), Column(37))))
        );
    }
}
