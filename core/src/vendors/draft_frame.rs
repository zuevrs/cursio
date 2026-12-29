//! The words that a person half typed on an agent's own screen, read from the text of that screen when the pane is switched to its Thread
//! (`build140_switch_text_and_agent_faults` t1, research31b i02).
//!
//! Claude Code and Codex keep what is typed and not yet sent in a box at the foot of their screen. The card of each says how that box stands
//! (`DraftFrame`, the last slice of the card), and `read` takes the words out of the text of the screen ONLY when the whole frame is there: the
//! box shut as the card says, the mark of the agent at its first row, nothing but the agent's own hints under it, and none of the words that say
//! the screen is at something else (a menu, a permission card, a turn that runs). A screen that is not that gives `None`: nothing is filled and
//! nothing is said, never half a guess. The reader only READS. Nothing is ever typed into an agent: the pane is let go of by the switch and the
//! words go to the field of the Thread that takes its place.
//!
//! The text of a screen is hostile input (an agent, or a command that an agent ran, draws what it likes): control characters and characters that
//! change how text reads are taken out, a text that is longer than a person writes is refused, and a box that lies in the middle of the screen,
//! that has other widths above and below, or whose first row is a numbered choice is not the box.
//!
//! The text of a screen cannot say which of the words were typed when the agent adds words of its own after them in a dim colour (omp completes
//! what is typed, and Claude Code may show the next message it expects in an empty box). The cursor can: it stands where the person's words end,
//! and `read_at` cuts the box there (`at_cursor` says when that is done and when the cursor is not believed).
//!
//! What the agents really draw was looked at on 2026-11-05 (checks C103 and C104, `real_screens_tests`): Claude Code 2.1.295 puts a NO-BREAK space
//! (U+00A0) after its `❯`, and Codex 0.166.0 begins its live box with `»` (a message that was already sent, higher up, still begins with `›`) and
//! has a status row under it that none of the old foot words is in. The older looks (Codex's `›` box with `100% context left` under it, Claude Code's
//! bars) are read as well: they are what a Computer over ssh may still run.
//!
//! OpenCode 1.19.0 has no mark and no rule (b4734, read on its six real screens at 110 columns, `real_screens/opencode-1.19.0_110x34_*`): its box is a column of bars (`\u{2503}`) that
//! begins after a margin (two columns in a Thread, eighteen on the start screen), the words after two spaces, a blank bar row above and below them, the row that names the mode and the model
//! inside the bars (`Build \u{b7} glm-5.3-flash router`), and an edge of `\u{2580}` that begins with `\u{2579}` under all that (`Edge::Bar`, `bar_box`). A message that was sent is drawn on the same
//! bars, with a blank bar row above and below its words, so a box is taken only where the row of the mode stands under the words and the first two blank rows after a row of words end it.
//!
//! Seven more agents were read on their real screens of 2026-12-04, at 110 and at 70 columns (`real_screens_tests`), and each shape that the four before did not have is an `Edge` of its own. Droid and Grok draw a rounded
//! box with corners (`Edge::Box`: the words wrap eight columns short of the box, and a row that is full carries the space that the line broke on). Gemini CLI draws no frame and no rule next to its words: a mark and a space,
//! and a foot of two rows under them (`Edge::Footed`; in a pane that has `COLORTERM=truecolor`, which Cursio gives every pane, a band of half blocks over the words and one under them stand where those captures have a blank row, `draft_frame_band_tests`). Devin and Antigravity draw the box between two rules as wide as the screen, which the rules of a turn in the transcript are not (`Edge::Spanning`). Hermes Agent
//! does the same with no indent under the first row, and the terminal wraps a long line wherever it reaches the last column (`Edge::Flush`). pi draws no mark at all, so its box is told by the row of figures under it and
//! by the cursor standing in it (`Edge::Rules` with no mark). A card is `ghost` where the box shows an example sentence that is not the same at each start (Hermes Agent) or where nothing but the cursor says which
//! rows are the box (pi). Every cut of each of these screens and every row left out of it gives nothing or words that were typed (`draft_frame_newer_tests`).
//!
//! omp draws its box in one of eight shapes (`composer.shape`): `band` since omp 19.0.0, which a person who never picked one gets, and `claude`, the one that its
//! card was first read on. Its card reads all eight (`Edge::Composer`, `composer`: each shape is told by what it draws, and the real screens of each, in four states, are
//! `omp_shapes/`).

mod composer;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// How an agent shuts the box that holds the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// A rule above and a rule below, as wide as each other (Claude Code). The rows between may be drawn with a bar at each side.
    Rules,
    /// No rule: the box is the row that has the mark and the rows indented under it, up to the blank row after them (Codex), and the agent's
    /// own rows (its status row and its hint line, `plain` says how they are known) stand under that.
    Plain,
    /// A column of bars (`\u{2503}`) after a margin, the words after two spaces, a blank bar row above them and one below, the row that names the agent's mode and its model inside the
    /// bars under that, and an edge of `\u{2580}` that begins with `\u{2579}` and shuts the box (OpenCode, `bar_box`). The agent has no mark and no rule, so `marks` is empty and `indent`
    /// is 0, and the box is known by this shape alone.
    Bar,
    /// A box drawn with corners and bars after a margin of spaces (Droid, Grok): a top edge `\u{256d}\u{2500}\u{256e}`, rows that begin and end with a bar (`\u{2502} > words \u{2502}`) and a bottom
    /// edge `\u{2570}\u{2500}\u{256f}`, all as wide as each other, with a title allowed inside an edge (Grok's `\u{2500}\u{2500} glm-5.3-flash \u{b7} auto-review \u{2500}\u{256f}`). The words are the rows between, the bar and
    /// the space after it taken off at each side, and the agent's own rows (a mode line above the box, its keys under it) stand outside (`cornered`).
    Box,
    /// No rule under the box: as `Plain`, except that ONE more row of the agent's own stands under the row that one of `foot` names, and says whatever it likes (Gemini CLI's
    /// `workspace (/directory)  sandbox  /model` over the folder, the sandbox and the model, which are different on every machine). The foot is that row of words and the one under it. Where the terminal has
    /// true colour the blank rows round the box are bands of half blocks, `\u{2584}` over the first row and `\u{2580}` under the last, and the lower band takes the place of the blank row before the foot.
    Footed,
    /// `Rules` for an agent that does not indent the rows under the first and leaves a long line to the terminal, which wraps it at the last column in the middle of a word if need be
    /// (Hermes): a row as wide as the box is one line with the row under it, with nothing between, and a row that stops short ends a line that the person ended with Return.
    Flush,
    /// `Rules` for an agent whose two rules reach the last column of the screen and whose transcript has rules of its own of another width (Antigravity draws one of 60 columns over a message that
    /// was sent): the two rules of the box are as wide as the screen, and two that are not (the separator of a turn, a row that was cut in the middle) are not the box's.
    Spanning,
    /// An agent that draws the box in one of several shapes and says which in its settings (omp's eight: `band`, `box`, `claude`, `pi`, `borderless`, `rule`, `field` and `rail`). The
    /// shape is not the card's to say: `composer` tries each against the foot of the screen and takes the one that is there whole, and the rows it gives are the words as they stand
    /// (`Found::words_only`), except for the shape that the card's own `marks` and `indent` describe (omp's `claude`, two rules and a heavy angle), which is read as `Rules` always was.
    Composer,
}

/// What an empty box shows in place of words, which are never the person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placeholder {
    /// One line of the agent's own, shown whole: Codex's `Explain this codebase`.
    Line(&'static str),
    /// Any text that begins and ends with these two: Claude Code's `Try "..."`, whose middle it changes at each start.
    Wraps(&'static str, &'static str),
}

/// How an agent draws the box of what is typed and not sent, and what stands near it, so that a reader can take the words out of the text of the
/// screen and can tell a screen that is not at its box from one that is. A card that has no frame (`None` in its slice) is never read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraftFrame {
    /// How the box is shut.
    pub edge: Edge,
    /// What begins the first row of the words, before one space: the agent's own mark. Empty where the agent has none: a box of bars (`Edge::Bar`) is known by its bars, and a
    /// box between two rules (`Edge::Rules`) by the rules and by what stands under them (pi), and its rows are then the words as they stand, from the first column
    /// (`words_of` takes none for words that begin with a space or with a rule, which the agent draws for something of its own).
    pub marks: &'static [&'static str],
    /// How many columns the rows under the first are indented by: the mark and its space.
    pub indent: usize,
    /// Words (in lower case) that the agent's own lines under the box have, where `edge` is `Plain` or `Footed`: a line under the box that has none of them is
    /// not a foot (unless it is a status row, `status_row`), and the box is not recognised. Where `edge` is `Rules` the rows under the box may be
    /// anything, up to `foot_rows` of them, unless the card names words here: then one of the rows under the lower rule has one of them, or the rules are not the box (Hermes's `\u{2624}`,
    /// pi's `%/`: two rules as wide as the screen with a reply or a list between them are drawn by those agents too).
    pub foot: &'static [&'static str],
    /// Whether the agent draws a STATUS row under its box, where `edge` is `Plain`: Codex 0.166.0's `GPT-6.1-Sol ultra · /work/app` (the model, its
    /// effort, the folder, and after a turn ` · ` and the title of the Thread), which has none of the words of `foot`. Such a row is known by its
    /// shape (`is_status_row`): indented as the rows of the box are, a letter or a digit first, and the parts of it cut apart by ` · `.
    pub status_row: bool,
    /// The most rows that stand under the box.
    pub foot_rows: usize,
    /// Whether the agent draws words of its own after the person's, in a dim colour that the text of the screen does not keep (omp: the rest of a
    /// word it completes, `half typed against` for `half typed again`). The words are then only the ones left of the cursor, so a box is read only
    /// when the cursor is given and stands in the box where `at_cursor` believes it (`read_at`), and a reading without that gives nothing.
    pub ghost: bool,
    /// What the empty box shows in place of words.
    pub placeholders: &'static [Placeholder],
    /// What stands in the box for words that the screen does not show (a long text that was pasted, a picture): where one is there the words
    /// are not whole, and none are taken.
    pub stands_for: &'static [&'static str],
    /// Words (in lower case) that the foot of the screen has when it is at something else: a menu, a permission card, a turn that runs. They add to
    /// what `agent_sense::seen` reads, which is looked at first.
    pub elsewhere: &'static [&'static str],
}

/// Where the cursor of the agent's own screen stood when the screen was read, in cells counted from 0 at the top left of the screen (the screen
/// that the text is of: a row is a line of the text). Whether the agent hides it does not matter: Claude Code hides its cursor and still puts it
/// where the typing is, and Cursor Agent hides it and parks it at the left of a row under the box, which `at_cursor` does not believe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub column: usize,
    pub row: usize,
}

/// How many rows at the foot of the screen are looked at for the words of `DraftFrame::elsewhere`.
const FOOT_LOOK: usize = 24;
/// The most rows that a box has for the reader to take it: a text that is taller than a screen is held by the box in part.
const MOST_ROWS: usize = 40;
/// The most characters that are taken. A person who half typed more than this has a paste, and the screen does not hold it whole.
const MOST_CHARS: usize = 8_000;
/// The fewest glyphs of a rule (the corners of a box are not counted): a narrow pane still has more.
const MIN_RULE: usize = 8;
/// The bars that a box drawn with them has at each side.
const BARS: [char; 3] = ['\u{2502}', '\u{2503}', '\u{2551}'];
/// How far short of the width of the screen a row may stop and still be the end of a line that was wrapped (the agent keeps a margin at the right).
/// Counted on the real screens: Codex 0.166.0 and Claude Code 2.1.295 fill a row to within two or three columns of the box, and Claude Code at 70
/// columns stopped its third row at 63 where its second row reached 68 and the next word, `lima`, would have made 68 too
/// (`real_screens/claude-code-2.1.295_70x30_wrapped.txt`): with two the line was cut in two at that row, with three it is whole.
const WRAP_SLACK: usize = 3;
/// The glyphs of a box of bars (`Edge::Bar`): the bar at the left of each row, the foot that begins the edge under the box, and what the edge goes on in.
const BAR_SIDE: char = '\u{2503}';
const BAR_FOOT: char = '\u{2579}';
const BAR_EDGE: char = '\u{2580}';
/// How many rows of words OpenCode's box holds before its field scrolls inside itself: a third of the height of the window, rounded down (measured on 1.19.6 at 110 columns: 8 rows at 24 rows of
/// window, 11 at 34 and 16 at 50). A box of fewer rows than that is whole. One that stands AT it may have lost the first rows of what was typed, and the screen cannot say which: it is refused, so
/// that a person who typed so much is not given the end of it for the whole.
fn bar_rows_cap(height: usize) -> usize {
    height / 3
}

/// The box that was found: its rows as the screen has them (the bars at the sides taken off) and how wide the agent wraps its words.
struct Found<'a> {
    rows: Vec<&'a str>,
    /// The row of the screen that `rows[0]` is, counted from 0 at the top.
    first_row: usize,
    /// Whether the rows had a bar at each side that was taken off, which moves the columns of the screen from the columns of the rows.
    barred: bool,
    /// The column of the screen where the first character of each of `rows` stood, where the margin, the bar and the two spaces of a box of bars were taken off (`Edge::Bar`);
    /// 0 where the rows are the screen's own.
    left: usize,
    /// The columns that a row may take, the mark counted; 0 where it is not known, and no row is then taken for the end of a wrapped line.
    width: usize,
    /// Whether the rows are the words as they stand, with what the shape put before them and after them already taken off (`Edge::Composer`): `left` is how many columns that was, and the
    /// card's `marks` and `indent` are not asked. False for every other box, whose rows begin with the mark and are indented under it.
    words_only: bool,
}

/// What the box of an agent's own screen holds, as far as the screen shows it (`look`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// The screen is at its box and the box is empty: it shows nothing, or only the agent's own placeholder.
    Nothing,
    /// The screen is at its box and a person's words are in it, as `read_at` gives them.
    Words(String),
    /// The screen is at its box and something is in it that the screen does not show whole (a long paste, a picture, more than a person
    /// writes, characters that cannot be shown): somebody put it there, and what it is cannot be read.
    Occupied,
    /// The screen is not at its box (a menu, a card, a turn that runs, another screen), or the box is not the card's: nothing is known of it.
    Unknown,
}

/// The words in the box of the agent's own screen `screen` (what `Terminal::screen_text` gives, `columns` wide), when `frame` is there whole.
/// Rows that the agent wrapped at the width of the box are one line again; rows that a person began with Return stay rows. Only the tests read a
/// screen with no cursor now (the window always has the cursor, `read_at`), so this is not in the program: a function the program never calls is a
/// fault of the lint, and the tests of the first reader keep the way they were written.
#[cfg(any(test, test_support))]
pub fn read(frame: &DraftFrame, screen: &str, columns: usize) -> Option<String> {
    read_at(frame, screen, columns, None)
}

/// Which finders of omp's composer (`Edge::Composer`) read `screen`, each asked alone: the screen of one shape is read by one (only the tests ask).
#[cfg(any(test, test_support))]
pub fn composer_readers(frame: &DraftFrame, screen: &str, columns: usize) -> Vec<&'static str> {
    let rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
    let used = rows.iter().rposition(|row| !row.is_empty()).map_or(0, |at| at + 1);
    composer::readers(frame, &rows[..used], columns)
}

/// `look_at` with no cursor, as `read` is `read_at` with none: only the tests ask it so (the window always has the cursor).
#[cfg(any(test, test_support))]
pub fn look(frame: &DraftFrame, screen: &str, columns: usize) -> Held {
    look_at(frame, screen, columns, None)
}

/// `read` with the place of the agent's cursor on that screen, when it is known: the words of the row that the cursor is on end at the cursor, and
/// the rows of the box under that row are not words (`at_cursor`). An agent whose card says `ghost` is read only when the cursor is believed.
pub fn read_at(frame: &DraftFrame, screen: &str, columns: usize, cursor: Option<Cursor>) -> Option<String> {
    match look_at(frame, screen, columns, cursor) {
        Held::Words(words) => Some(words),
        _ => None,
    }
}

/// What the box of the agent's own screen `screen` (what `Terminal::screen_text` gives, `columns` wide) holds, when `frame` is there whole, with the
/// place of the agent's cursor where it is known (`read_at`). It tells an empty box from a screen that is not at its box, which `read_at` does not:
/// the loop of a pull request must know whether it can read. An agent whose card says `ghost` is read only when the cursor is believed, and is
/// `Unknown` otherwise.
pub fn look_at(frame: &DraftFrame, screen: &str, columns: usize, cursor: Option<Cursor>) -> Held {
    // A screen that is at work or at a question is not at its box: the reading that the rail goes by is the first word, the card's is the second.
    if crate::agent_sense::seen(screen).is_some() {
        return Held::Unknown;
    }
    let rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
    let Some(mut found) = framed(frame, &rows, columns) else { return Held::Unknown };
    let believed = cursor.is_some_and(|cursor| at_cursor(frame, &mut found, cursor));
    // An agent that adds words of its own is read only where its cursor says which words are the person's.
    if frame.ghost && !believed {
        return Held::Unknown;
    }
    let Some(words) = words_of(frame, &found) else { return Held::Unknown };
    if words.trim().is_empty() {
        return Held::Nothing;
    }
    let words: String = words.chars().filter(|&ch| keeps(ch)).collect();
    let words = words.trim();
    if words.is_empty() || words.chars().count() > MOST_CHARS {
        return Held::Occupied;
    }
    if is_placeholder(frame, words) {
        return Held::Nothing;
    }
    if frame.stands_for.iter().any(|token| words.contains(token)) {
        return Held::Occupied;
    }
    Held::Words(words.to_string())
}

/// What the field says once the words of the screen are added: the field's own stay as they were and the screen's follow on a new line. The words
/// that the field already ends with are not added a second time (the same trip made twice). "Ends with" is meant in whole lines (`ends_with_lines`),
/// never in letters: the end of a word is not the word (`metadata` ends in the letters of `data`, `импорт` in those of `порт`), so words that only
/// end as the field's last line does are still added after it, and none are dropped for looking like the end of another word.
pub fn joined(field: &str, screen: &str) -> String {
    if field.trim().is_empty() {
        return screen.to_string();
    }
    if ends_with_lines(field, screen) {
        return field.to_string();
    }
    let mut text = field.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(screen);
    text
}

/// Whether the last lines of `field` are the lines of `words`, each one whole. The blank lines that end the field are not lines of it, and the spaces
/// that end a line are not words (the text of an agent's screen has none). A line that only ends in the letters of a longer one is another line.
/// No words at all are always there.
fn ends_with_lines(field: &str, words: &str) -> bool {
    let mut lines = field.trim_end().lines().rev();
    words.trim().lines().rev().all(|line| lines.next().is_some_and(|mine| mine.trim_end() == line.trim_end()))
}

/// The marks that the first row of an agent's own box begins with, over every card that has a frame, each once (`❯` is Claude Code's and omp's). Only
/// the glyphs that an agent draws: the plain `>` of Claude Code's older look is left out, because a quoted line, a continuation prompt and any program's
/// own question begin with it too. A reader that has to tell a row of a box from a row of anything else without knowing whose screen it is (a question
/// typed after a mark is the person's words, `menu::find`; the row a diagnostic calls a prompt, `server_prompt`) asks here, so that a mark that an
/// agent changes is changed in its card and nowhere else.
pub fn marks() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    for mark in crate::vendors::all().iter().filter_map(|id| id.spec().draft_frame).flat_map(|frame| frame.marks.iter().copied()) {
        if !mark.is_ascii() && !all.contains(&mark) {
            all.push(mark);
        }
    }
    all
}

/// The row of the screen that holds the mark of an agent's box, as the card of whichever agent draws the box there says (`framed`), with the no-break
/// space of Claude Code turned into a plain one. The words are not looked at: an empty box and a box with words are both an agent that waits for its
/// person. Nothing where the screen is at work or at a question (`agent_sense::seen`, the first word as in `read_at`) or at one of the card's `elsewhere`
/// words, where no card finds its box whole, where the first row of the box has no mark, and where it is a numbered choice of a menu. The rules of the
/// words stand for the row: the text of a screen is hostile, so control characters and the marks that turn the order of the text round are left out.
/// A diagnostic asks this (`server_prompt`: the last row of a real screen of Claude Code or Codex is the agent's own foot, never its prompt); nothing
/// is filled or sent.
pub fn prompt_row(screen: &str, columns: usize) -> Option<String> {
    if crate::agent_sense::seen(screen).is_some() {
        return None;
    }
    let rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
    crate::vendors::all().iter().filter_map(|id| id.spec().draft_frame).find_map(|frame| {
        // A box of bars has no mark, so it has no row that a diagnostic could call a prompt.
        if frame.edge == Edge::Bar {
            return None;
        }
        let found = framed(frame, &rows, columns)?;
        let first = found.rows.first().copied()?;
        // The rows of a shape that is told by what it draws (`Edge::Composer`) are the words with its marks already taken off, so the row of the prompt is the screen's own.
        let row = if found.words_only {
            if is_numbered(first) {
                return None;
            }
            rows[found.first_row]
        } else {
            if is_numbered(after_mark(frame, first)?) {
                return None;
            }
            first
        };
        Some(row.trim().replace('\u{a0}', " ").chars().filter(|&ch| keeps(ch)).collect())
    })
}

/// The box of `frame` on the screen whose rows are `rows`, when it is there whole and the foot of the screen has none of the words that say it is at
/// something else: the one place that `read_at` and `prompt_row` find a box in.
fn framed<'a>(frame: &DraftFrame, rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    // The text of a screen has a line for each row of the pane, the blank ones at its foot too: that is the height of the window, which says how tall a box of bars may grow (`bar_box`).
    let height = rows.len();
    let used = rows.iter().rposition(|row| !row.is_empty())? + 1;
    let rows = &rows[..used];
    let foot = rows[rows.len().saturating_sub(FOOT_LOOK)..].join("\n").to_lowercase();
    if frame.elsewhere.iter().any(|words| foot.contains(words)) {
        return None;
    }
    match frame.edge {
        Edge::Rules | Edge::Flush => ruled(frame, rows, None),
        Edge::Spanning => ruled(frame, rows, Some(columns)),
        Edge::Plain => plain(frame, rows, columns, 0),
        Edge::Footed => plain(frame, rows, columns, 1),
        Edge::Bar => bar_box(frame, rows, height),
        Edge::Box => cornered(frame, rows, columns),
        Edge::Composer => composer::find(frame, rows, columns),
    }
}

/// A box shut between two rules. The bottom rule is among the last rows (the agent's own hint lines stand under it), the top rule is the nearest
/// above it, and the two are as wide as each other, and as wide as the screen where `spanning` gives its columns.
fn ruled<'a>(frame: &DraftFrame, rows: &[&'a str], spanning: Option<usize>) -> Option<Found<'a>> {
    let from = rows.len().saturating_sub(frame.foot_rows + 1);
    let bottom = (from..rows.len()).rev().find(|&at| rule_width(rows[at]).is_some())?;
    // A card that names words for its foot has one of them under the lower rule: two rules with nothing of the agent's own under them are not its box.
    if !frame.foot.is_empty() && !rows[bottom + 1..].iter().any(|row| is_foot_row(frame, row)) {
        return None;
    }
    let top = (bottom.saturating_sub(MOST_ROWS + 1)..bottom).rev().find(|&at| rule_width(rows[at]).is_some())?;
    let width = rule_width(rows[top])?;
    if rule_width(rows[bottom]) != Some(width) || spanning.is_some_and(|columns| width != columns) {
        return None;
    }
    let inside = &rows[top + 1..bottom];
    if inside.is_empty() {
        return None;
    }
    // A box drawn with a bar at each side has all of its rows so, and they are taken off with the space inside each. The rule then has the two
    // corners and a space is kept on each side of the words.
    let barred = inside.iter().filter(|row| row.starts_with(BARS)).count();
    if barred == 0 {
        return Some(Found { rows: inside.to_vec(), first_row: top + 1, barred: false, left: 0, width, words_only: false });
    }
    if barred != inside.len() {
        return None;
    }
    let mut kept = Vec::with_capacity(inside.len());
    for row in inside {
        let after = row.strip_prefix(BARS)?;
        let after = after.strip_prefix(' ').unwrap_or(after);
        kept.push(after.trim_end().strip_suffix(BARS)?.trim_end());
    }
    Some(Found { rows: kept, first_row: top + 1, barred: true, left: 0, width: width.saturating_sub(4), words_only: false })
}

/// A box that no rule shuts: the agent's own rows under it (its status row and its hint line), ONE blank row, and above that the row with the mark and
/// the rows indented under it.
///
/// A row is the agent's own when it has one of the words of `foot` (the older look: `? for shortcuts`, `100% context left`) or, for an agent that has
/// one, when it is a status row (`is_status_row`). Counted from the END of the screen, at most `foot_rows` such rows, then one blank row, then rows
/// that are indented and not blank, up to the NEAREST row above the blank one that begins with a mark: that row is the first of the box, and nothing
/// stands after the box but its own rows. So a row of the transcript cannot be taken for it: a message that was sent (`›` higher up) or a `»` in the
/// middle of a reply has the live box, or other rows, between it and the foot (the live box is always drawn last), and a screen with no foot, with no
/// blank row before the foot, or with a row under the foot that is none of the agent's own gives nothing. Gemini CLI (`Edge::Footed`) draws a band of `\u{2580}` there instead of the blank row when its
/// terminal has true colour, with a band of `\u{2584}` right over the first row of the box: the pair is the box's edge, and a lower band alone is not.
///
/// `tail` is the number of rows at the very end that say whatever the agent likes and are not looked at (`Edge::Footed`: one, the row of values under Gemini CLI's row of
/// names); the foot is counted from the row over them, and an agent that draws a margin of a column at each side wraps its rows two columns short of the screen.
fn plain<'a>(frame: &DraftFrame, rows: &[&'a str], columns: usize, tail: usize) -> Option<Found<'a>> {
    let rows = &rows[..rows.len().checked_sub(tail)?];
    let width = if tail == 0 { columns } else { columns.saturating_sub(2) };
    let mut hints = 0;
    while hints < frame.foot_rows && hints < rows.len() {
        if !is_foot_row(frame, rows[rows.len() - 1 - hints]) {
            break;
        }
        hints += 1;
    }
    if hints == 0 || hints + 2 > rows.len() {
        return None;
    }
    // The row between the box and the agent's own rows: a blank one, or, for `Edge::Footed`, the lower band of half blocks that Gemini CLI draws there when its terminal has true colour.
    let gap = rows.len() - hints - 1;
    let banded = frame.edge == Edge::Footed && is_band(rows[gap], LOWER_BAND);
    if !rows[gap].is_empty() && !banded {
        return None;
    }
    let mut at = gap;
    loop {
        if at == 0 || gap - at > MOST_ROWS {
            return None;
        }
        at -= 1;
        let row = rows[at];
        if after_mark(frame, row).is_some() {
            break;
        }
        // A row between the box's first row and its end is indented under the mark and says something.
        if row.is_empty() || !is_indented(frame, row) {
            return None;
        }
    }
    // A lower band is half of a pair: the box has the upper band right over its first row, and a band with none over the words is something else of the agent's.
    if banded && !(at > 0 && is_band(rows[at - 1], UPPER_BAND)) {
        return None;
    }
    Some(Found { rows: rows[at..gap].to_vec(), first_row: at, barred: false, left: 0, width, words_only: false })
}

/// The half blocks of the bands that Gemini CLI 0.68.0 draws over and under its box when `COLORTERM` says `truecolor`, which Cursio gives every pane (`src/pty.rs`): the box is a field of its own
/// colour, and these rows are its top and bottom edges. Without true colour it draws blank rows there (`real_screens/gemini-0.68.0_110x34_*`).
const UPPER_BAND: char = '\u{2584}';
const LOWER_BAND: char = '\u{2580}';

/// Whether `row` is a band: at least `MIN_RULE` of `glyph` and nothing else (the rows of a screen are cut at their last character).
fn is_band(row: &str, glyph: char) -> bool {
    row.chars().all(|ch| ch == glyph) && row.chars().count() >= MIN_RULE
}

/// A box of bars (`Edge::Bar`), found from the edge that shuts it: that edge is one of the last rows that are not blank (the agent's own hint rows stand under it, at most `foot_rows`
/// of them, and none of them has a bar), and the rows over it that stand on the same bars are the row of the mode, a blank bar row, the words and a blank bar row. A message that was
/// SENT stands on the same bars with a blank row above and below its words, so the first two blank rows after a row of words end the box: nothing is taken where they would be the
/// words of a person. Nothing is taken either where the row of the mode is not the last bar row (a dialog drawn with bars has none), where a row is wider than the edge (something
/// stands beside the box), or where the words are as many rows as the field holds before it scrolls (`bar_rows_cap` of the `height` of the window).
fn bar_box<'a>(frame: &DraftFrame, rows: &[&'a str], height: usize) -> Option<Found<'a>> {
    let cap = bar_rows_cap(height);
    let (edge_at, margin, glyphs) = rows
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, row)| !row.is_empty())
        .take(frame.foot_rows + 1)
        .find_map(|(at, row)| closing_edge(row).map(|(margin, glyphs)| (at, margin, glyphs)))?;
    if rows[edge_at + 1..].iter().any(|row| row.trim_start().starts_with(BAR_SIDE)) {
        return None;
    }
    let reach = margin + 1 + glyphs;
    let mut above: Vec<&'a str> = Vec::new();
    let mut top = edge_at;
    while let Some(at) = top.checked_sub(1) {
        let Some(text) = bar_text(rows[at], margin) else { break };
        if rows[at].width() > reach || above.len() > cap + 3 {
            return None;
        }
        above.push(text);
        top = at;
    }
    above.reverse();
    let [blank_above, words @ .., blank_below, mode] = above.as_slice() else { return None };
    if !blank_above.is_empty() || !blank_below.is_empty() || !is_mode_row(mode) || words.is_empty() || words.len() >= cap {
        return None;
    }
    let (mut spoken, mut run) = (false, 0);
    for text in words {
        if text.is_empty() {
            run += usize::from(spoken);
        } else {
            (spoken, run) = (true, 0);
        }
        if run >= 2 {
            return None;
        }
    }
    Some(Found { rows: words.to_vec(), first_row: top + 1, barred: false, left: margin + 3, width: glyphs.saturating_sub(2), words_only: false })
}

/// The edge that shuts a box of bars: a margin of spaces, `\u{2579}`, and then nothing but `\u{2580}`, at least `MIN_RULE` of them. It says how many columns the margin is and how many
/// glyphs the edge has, which is how far the rows of the box may reach.
fn closing_edge(row: &str) -> Option<(usize, usize)> {
    let margin = row.bytes().take_while(|&byte| byte == b' ').count();
    let glyphs = row[margin..].strip_prefix(BAR_FOOT)?;
    let count = glyphs.chars().count();
    (count >= MIN_RULE && glyphs.chars().all(|ch| ch == BAR_EDGE)).then_some((margin, count))
}

/// What a row of a box of bars says: after `margin` spaces, the bar, and then nothing (a blank row) or two spaces and the text. Nothing for any other row.
fn bar_text(row: &str, margin: usize) -> Option<&str> {
    let (before, rest) = (row.get(..margin)?, row.get(margin..)?);
    if !before.bytes().all(|byte| byte == b' ') {
        return None;
    }
    let after = rest.strip_prefix(BAR_SIDE)?;
    if after.is_empty() { Some("") } else { after.strip_prefix("  ") }
}

/// Whether the text of a bar row is the row of the mode and the model (`Build \u{b7} glm-5.3-flash router`): a letter or a digit first, and ` \u{b7} ` in it.
fn is_mode_row(text: &str) -> bool {
    text.chars().next().is_some_and(char::is_alphanumeric) && text.contains(" \u{b7} ")
}

/// A box drawn with corners (`Edge::Box`), found from its bottom edge: that edge is among the last rows (the agent's own keys stand under it, at most `foot_rows` rows), and the rows over
/// it are rows of the same bars, as wide as the edge, up to the top edge, which has the same margin and the same width. A row that is not one of those ends the search with nothing
/// found, so a box of the transcript that has another margin or width (Grok's banner above its own box) is never taken for the live one, and a box of no rows is none.
fn cornered<'a>(frame: &DraftFrame, rows: &[&'a str], columns: usize) -> Option<Found<'a>> {
    let from = rows.len().saturating_sub(frame.foot_rows + 1);
    let (bottom, margin, width) = (from..rows.len()).rev().find_map(|at| corner_edge(rows[at], false).map(|(margin, width)| (at, margin, width)))?;
    let mut inside: Vec<&'a str> = Vec::new();
    let mut top = bottom;
    loop {
        if top == 0 || bottom - top > MOST_ROWS {
            return None;
        }
        top -= 1;
        if let Some(edge) = corner_edge(rows[top], true) {
            if edge != (margin, width) {
                return None;
            }
            break;
        }
        inside.push(bar_row(rows[top], margin, width)?);
    }
    inside.reverse();
    if inside.is_empty() {
        return None;
    }
    // The words begin after the margin, the bar and a space. Both agents wrap their text eight columns short of the screen, at 110 columns and at 70 (the captures of each at both sizes:
    // Droid's box is as wide as the screen and Grok's two columns less, and the text stops inside the box by four and by none more), so that is what a row may take.
    Some(Found { rows: inside, first_row: top + 1, barred: false, left: margin + 2, width: columns.saturating_sub(8), words_only: false })
}

/// An edge of a box of corners: after a margin of spaces, a corner (`top`: `\u{256d}` or `\u{250c}`; otherwise `\u{2570}` or `\u{2514}`), glyphs of a rule, and the corner at the other end
/// (`\u{256e}`, `\u{2510}`, `\u{256f}` or `\u{2518}`). A title may stand in the glyphs, with a space each side (`\u{2500}\u{2500} glm-5.3-flash \u{b7} auto-review \u{2500}`), as it does in the edge under Grok's box. It
/// says the margin and how many cells the whole edge takes, which is how far the rows of the box reach.
fn corner_edge(row: &str, top: bool) -> Option<(usize, usize)> {
    let is_glyph = |ch: char| matches!(ch, '\u{2500}' | '\u{2501}' | '\u{2550}');
    let margin = row.bytes().take_while(|&byte| byte == b' ').count();
    let (open, close): ([char; 2], [char; 2]) = if top { (['\u{256d}', '\u{250c}'], ['\u{256e}', '\u{2510}']) } else { (['\u{2570}', '\u{2514}'], ['\u{256f}', '\u{2518}']) };
    let body = row[margin..].strip_prefix(open)?.strip_suffix(close)?;
    let lead = body.chars().take_while(|&ch| is_glyph(ch)).count();
    let rest = body.trim_start_matches(is_glyph);
    if rest.is_empty() {
        return (lead >= MIN_RULE).then_some((margin, margin + 2 + lead));
    }
    let rest = rest.strip_prefix(' ')?;
    let closed = rest.trim_end_matches(is_glyph);
    let tail = rest.chars().count() - closed.chars().count();
    let title = closed.strip_suffix(' ')?;
    (lead > 0 && tail > 0 && !title.trim().is_empty()).then(|| (margin, margin + 2 + lead + 1 + title.width() + 1 + tail))
}

/// What a row of a box of corners holds: after `margin` spaces a bar, the text, and a bar at the cell `width`; the space after the first bar is taken off and the spaces before the
/// second. Nothing for any other row.
fn bar_row(row: &str, margin: usize, width: usize) -> Option<&str> {
    if row.width() != width || !row.get(..margin)?.bytes().all(|byte| byte == b' ') {
        return None;
    }
    let inner = row.get(margin..)?.strip_prefix(BARS)?.strip_suffix(BARS)?;
    Some(inner.strip_prefix(' ').unwrap_or(inner).trim_end())
}

/// Whether `row`, one of the last rows of the screen, is one of the agent's own under its box: one of its words (`DraftFrame::foot`, in any case) or
/// the shape of its status row.
fn is_foot_row(frame: &DraftFrame, row: &str) -> bool {
    let lower = row.to_lowercase();
    frame.foot.iter().any(|words| lower.contains(words)) || (frame.status_row && is_status_row(frame, row))
}

/// Whether `row` is a status row as Codex 0.166.0 draws it: indented by exactly the indent of the box, a letter or a digit first (the name of a
/// model, never a symbol: Claude Code's own foot begins with `⏵⏵`), and at least one dot with a space each side to cut it apart. A row that has no
/// such dot (`GPT-6.1-Sol ultra /work/app`) is not one.
fn is_status_row(frame: &DraftFrame, row: &str) -> bool {
    is_indented(frame, row)
        && row.get(frame.indent..).and_then(|rest| rest.chars().next()).is_some_and(char::is_alphanumeric)
        && row.contains(" \u{b7} ")
}

/// What the row has after the mark that begins it (the empty box is the mark alone), and nothing where it does not begin with one. The space between
/// the mark and the words may be a NO-BREAK space: Claude Code 2.1.295 draws `\u{276f}\u{a0}` (`real_screens/claude-code-2.1.295_110x34_typed.txt`).
fn after_mark<'a>(frame: &DraftFrame, row: &'a str) -> Option<&'a str> {
    frame.marks.iter().find_map(|mark| {
        let rest = row.strip_prefix(mark)?;
        if rest.is_empty() { Some("") } else { rest.strip_prefix([' ', '\u{a0}']) }
    })
}

fn is_indented(frame: &DraftFrame, row: &str) -> bool {
    row.chars().take(frame.indent).filter(|&ch| ch == ' ').count() == frame.indent
}

/// The width of a rule, when the row is one: nothing but rule glyphs and the corners of a box, and at least `MIN_RULE` of the glyphs. The top rule of
/// omp's box may carry the title of the session (`titled_rule_width`).
fn rule_width(row: &str) -> Option<usize> {
    let mut glyphs = 0;
    let mut width = 0;
    for ch in row.chars() {
        match ch {
            '\u{2500}' | '\u{2501}' | '\u{2550}' => glyphs += 1,
            '\u{256d}' | '\u{256e}' | '\u{2570}' | '\u{256f}' | '\u{250c}' | '\u{2510}' | '\u{2514}' | '\u{2518}' => {}
            _ => return titled_rule_width(row),
        }
        width += 1;
    }
    (glyphs >= MIN_RULE).then_some(width)
}

/// A rule that has words in it: omp 19.0.0 draws the title of a session near the right end of the top rule of its box once the session has one (the
/// captures of omp 18.16.0 had none). It is a run of at least `MIN_RULE` rule glyphs, a space, the title, a space and one rule glyph or more, and nothing
/// else. The width is counted in the cells the row takes on the screen, as the lower rule's is, because a title may have wide characters.
fn titled_rule_width(row: &str) -> Option<usize> {
    let is_glyph = |ch: char| matches!(ch, '\u{2500}' | '\u{2501}' | '\u{2550}');
    let lead = row.chars().take_while(|&ch| is_glyph(ch)).count();
    if lead < MIN_RULE {
        return None;
    }
    let body = row.trim_start_matches(is_glyph).strip_prefix(' ')?;
    let closed = body.trim_end_matches(is_glyph);
    let tail = body.chars().count() - closed.chars().count();
    let title = closed.strip_suffix(' ')?;
    (tail > 0 && !title.trim().is_empty()).then(|| lead + 1 + title.width() + 1 + tail)
}

/// Cuts the box where the agent's cursor stands, so that words the agent added after the person's (a dim completion, a suggestion of the next message)
/// are not words. The cursor is believed only where it stands in a row of the box, at or to the right of where the words of the row begin (the
/// columns of the mark and its space are `indent`): a cursor left of that, on another row of the screen (Cursor Agent parks its own at the left of
/// the row under its box), outside the screen, or in a box that has bars (the columns of its rows are not the screen's) changes nothing, and the
/// reading of the text stands. Where it is believed, the row it is on ends at its column (whole characters only, by the cells they take), and the
/// rows of the box under it are dropped: a cursor at the very start of the words (an empty box that shows a suggestion) leaves no words, a cursor
/// in the middle of a word leaves the part of the word before it, and a person who moved it up leaves the words above it, never more than the
/// person typed. It says whether the cursor was believed: an agent that has `ghost` is read only when it was.
fn at_cursor(frame: &DraftFrame, found: &mut Found, cursor: Cursor) -> bool {
    let Some(at) = cursor.row.checked_sub(found.first_row).filter(|&at| at < found.rows.len()) else {
        return false;
    };
    // The rows of a box of bars or of corners begin at `left` (the margin, the bar and the space after it are not in them), and the words after the mark and its space; the rows of
    // the other boxes are the screen's own, with `left` 0.
    // Where the rows are only the words (`words_only`), what stood before them is in `left` already.
    let indent = if found.words_only { 0 } else { frame.indent };
    if found.barred || cursor.column < found.left + indent {
        return false;
    }
    found.rows.truncate(at + 1);
    found.rows[at] = cut_at(found.rows[at], cursor.column - found.left);
    true
}

/// The part of `row` that lies left of the cell `column`: whole characters only, counted by the cells each takes on the screen (a wide character
/// that would cross the column is left out, a mark that goes with a letter stays with it).
fn cut_at(row: &str, column: usize) -> &str {
    let mut cells = 0;
    for (at, ch) in row.char_indices() {
        let width = ch.width().unwrap_or(0);
        if cells + width > column {
            return &row[..at];
        }
        cells += width;
    }
    row
}

/// The words of the box: the first row after its mark, the rows under it without their indent, and each row that was only the end of the one
/// before it (the agent wrapped it) joined to that one by a space.
fn words_of(frame: &DraftFrame, found: &Found) -> Option<String> {
    let (first, rest) = found.rows.split_first()?;
    // Rows that are only the words (`Edge::Composer`) have no mark and no indent left to take off.
    let indent = if found.words_only { 0 } else { frame.indent };
    // A box of bars has no mark: its rows are the words as they stand, and what a person types there is no choice of a menu. Nor has pi's box between two rules.
    let first = if found.words_only || frame.edge == Edge::Bar || frame.marks.is_empty() { *first } else { after_mark(frame, first)? };
    // A choice of a menu is a numbered row after a mark (`1. Yes`), never a person's words.
    if frame.edge != Edge::Bar && is_numbered(first) {
        return None;
    }
    // A box of two rules that has no mark has the words from its first column: a row that begins with a space or with a rule is something the agent drew of its own there
    // (a title, a list, a spinner in a rule), and the box is then not read.
    if frame.edge == Edge::Rules && frame.marks.is_empty() && found.rows.iter().any(|row| row.starts_with(' ') || row.starts_with(['\u{2500}', '\u{2501}', '\u{2550}'])) {
        return None;
    }
    let mut lines = vec![first];
    for row in rest {
        if row.is_empty() {
            lines.push("");
            continue;
        }
        if !found.words_only && !is_indented(frame, row) {
            return None;
        }
        lines.push(row.get(indent..)?);
    }
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
        let mut line: &str = line;
        if at > 0 {
            if frame.edge == Edge::Flush {
                // The terminal wrapped a line that reached the last column of the box: the row under it goes on with it, in the middle of a word if the line broke there. A row one
                // column short is a line that broke at a space, which the screen's text no longer has at the end of the row (Hermes at 70 columns): a space joins them.
                let reach = found.rows[at - 1].width();
                if found.width > 0 && !line.is_empty() && reach + 1 >= found.width {
                    if reach < found.width {
                        text.push(' ');
                    }
                } else {
                    text.push('\n');
                }
            } else if frame.edge == Edge::Box && carried_space(lines[at - 1], line, found.width, indent) {
                // Droid begins the row with the space that the break fell on, when a row is full to its last column: that space is the one between the words.
                text.push(' ');
                line = &line[1..];
            } else {
                text.push(if wrapped(lines[at - 1], line, found.width, indent) { ' ' } else { '\n' });
            }
        }
        text.push_str(line);
    }
    Some(text)
}

/// Whether `line` is the rest of `before` that begins with the space where the agent broke it: one space and then a word that would not have fitted on `before`
/// (`wrapped` counts the same way). Two spaces are an indent of the person's own.
fn carried_space(before: &str, line: &str, width: usize, indent: usize) -> bool {
    let Some(rest) = line.strip_prefix(' ').filter(|rest| !rest.starts_with(' ')) else { return false };
    let word = rest.split(' ').next().unwrap_or_default();
    !before.is_empty() && !word.is_empty() && before.width() + 1 + word.width() > width.saturating_sub(indent + WRAP_SLACK)
}

/// Whether `line` is the rest of `before`, which the agent wrapped because the first word of `line` would not have fitted on it.
fn wrapped(before: &str, line: &str, width: usize, indent: usize) -> bool {
    if width == 0 || before.is_empty() || line.is_empty() || line.starts_with(' ') {
        return false;
    }
    let word = line.split(' ').next().unwrap_or_default();
    before.width() + 1 + word.width() > width.saturating_sub(indent + WRAP_SLACK)
}

fn is_numbered(text: &str) -> bool {
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    (1..=2).contains(&digits) && text[digits..].starts_with(". ")
}

/// Whether the words are what the box shows when it is empty. A placeholder that the narrow screen wrapped is read as one line.
fn is_placeholder(frame: &DraftFrame, words: &str) -> bool {
    let one_line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    frame.placeholders.iter().any(|placeholder| match *placeholder {
        Placeholder::Line(line) => one_line == line,
        Placeholder::Wraps(open, close) => {
            one_line.len() >= open.len() + close.len() && one_line.starts_with(open) && one_line.ends_with(close)
        }
    })
}

/// Whether a character of the screen may go into the field: not a control character (a break between lines is the one the reader made), not
/// a mark that turns the order of the text around or hides what it says.
fn keeps(ch: char) -> bool {
    ch == '\n'
        || !(ch.is_control()
            || matches!(ch, '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
}
