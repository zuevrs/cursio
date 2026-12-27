//! The notice that a newer Cursio is out: what the window learns from the check (`update_check.rs`), and what it keeps of it.
//!
//! The check is started once, by the window of this Mac, when the app starts (`start_update_check`, called from `start_listening`). It
//! reads `update.json` out of the way of the window, gives what was found at once, and, when the last answer is a day old or older, asks
//! (out of the way of the window too) as soon as no agent of this window is at work: it looks again after a minute, ten times at the
//! most, and then leaves the asking to the next start. The answer reaches the window through the task's own `update`, the way the answers
//! of the other background work do; nothing here is looked at by `render`.
//!
//! A window of another computer (`machine`) has nothing of it: the app is on this Mac, and so is its notice.
//!
//! What the person is told is a LIST of `Newer` rows, one for each thing that has a newer version out: Cursio's own first (its button
//! opens the page of the latest release), then each agent that is installed and has a newer one, in the order of the Agents page (its button
//! RUNS the agent's own update line right there, with no Terminal and nothing typed: the row says `Updating` and then what the agent is on now, and
//! only an update that needs the person says so and offers `Open in Terminal`, which types the line into a new tab as the button once did; an agent
//! whose card has no verified line is told and has no button). The window keeps what each run says (`agent_update.rs`, `agent_update_run.rs`) and the
//! row shows it. A row is a `Newer` with its `Action`, and the three places below draw the same rows.
//!
//! It is told in three places, one thing each, and never more than one of the card and the list at a time:
//! - the CARD, under the bar at the right, which comes ONCE for a version of each thing (what it was drawn for is kept in `update.json`,
//!   so a restart does not bring it again): one row says its own words (`Claude Code 2.1.9 is out`), several say how many and name them
//!   (`2 updates are out`) with `Review`, which opens the list. `Later` and `Update` put it away; neither takes the mark away.
//! - the MARK, at the right end of the bar, before its buttons: the marks of the things that have a newer version (the agents' own, in the look
//!   the person chose, and Cursio's as the download arrow), up to three, one size and one step apart (4 points of air between the bare pictures), and after them the words `Update (3)` that
//!   say what they are for and how many things there are (the foot of the list, which has less room, has the count alone unless its column is wide enough for the word); its tooltip
//!   lists each one's two versions, under the word where the chip has none, and the words `Update` / `3 updates` are what a screen reader is told. Where there is no room for more
//!   (`dot_alone`, `foot_dot`) the mark is the first thing's own alone, in a button of the bar's size: still a picture that tells what is newer, and a press on it opens the list as the chip's
//!   does. It stays while a newer version is out and the check is on.
//! - the LIST, a popover that the mark opens: a row for each newer thing, with its button, and one line of when it was looked.
//!
//! All three are drawn in the window's own layer, under the sheets that `Shell` draws over the whole window (Customize, the first screen,
//! the import, the Looks editor, the card of a scene and a question), and the card is not drawn while a pane asks the person something: it
//! waits for the question to be answered. While one of those sheets is open the shell says so (`set_update_covered`): the card waits under
//! it, and comes when it is gone, and the list is put away, so that nothing of the notice shows beside a sheet, dimmed and cut in half. The
//! Settings are no such sheet: they are a window of their own, and the notice of this one stands where it was. The mark is the bar's, and stays.

mod press;

use super::*;
use crate::agent_update_run as run;
use crate::controls::card_kit;
use crate::design::{self, Surface as _, Tone, card as anatomy};
use crate::update_check::give::{Cause, Give};
use crate::update_check::{self, Record, Step};
use crate::update_version;
use crate::widgets::TipBeside as _;
use std::ffi::OsString;
use crate::design::{Form, Shaped};

/// How wide the card is, and the list; each is kept inside the window by the room of its right margin.
pub(super) const CARD_WIDTH: f32 = 320.0;
const LIST_WIDTH: f32 = 344.0;
/// What the mark takes of the bar, with the gap that follows it: the narrowest form (`Shown::Dot`, the first thing's mark alone) is a button of the bar's own size; the wide form is `chip_width`.
const MARK_DOT_ROOM: f32 = crate::design::rhythm::CONTROL + controls::SM;
/// The wide form of the mark (build285, his A836 and A837: «сделано прикольнее иконками, а не просто 3 апдейтс», the picture of Zeron's chip): one mark for each thing that has a newer
/// version, every one `MARK_SIZE` across (the picture in each is the 12 that a tile of 20 gives, bare since his A1085e) and a step of `MARK_STEP` from the one before, so that the gap between
/// two pictures is one gap whatever the pictures are (their boxes overlap by 4 of 20, which leaves 4 points of air between the bare pictures: a disc never touches the ray of the next mark, as it
/// did at a step of 13.5, and the edges fall on whole pixels at twice the size too), at most `MOST_MARKS` of them. After them stand words that say what the marks are for and how many
/// (`tail_text`): `Update (3)` in the bar, the count in the foot of the list, which has less room (the word where its column has the room for it, `foot_word`).
pub(super) const MARK_SIZE: f32 = 20.0;
pub(super) const MARK_STEP: f32 = 16.0;
const MOST_MARKS: usize = 3;
/// The sign of an update before the count where the chip has no word to say what the marks are for (`Shown::Count`): the arrow that the Updates page of Settings and the menus give an update
/// (`assets::ARROW_DOWN`), small and a hair from the count. It takes the room of the last mark (`marks_drawn`), so the chip with it is no wider than the chip of the marks and a count was, from the
/// second thing on, and nothing shifts when the pointer comes: the sign and the count are the chip's own and only their ink changes.
const SIGN_SIZE: f32 = controls::ICON_SMALL;
const SIGN_GAP: f32 = 2.0;
/// The size of the words after the marks, in points: the medium weight of a loud word of the bar.
const TAIL_SIZE: f32 = 12.5;
/// What the chip has at each end, so that its words stand as the picture of a button of the bar does (a button is 28 across and its picture 16).
pub(super) const CHIP_PAD: f32 = (crate::design::rhythm::CONTROL - controls::ICON) / 2.0;
/// Which act of the list is its one filled action (his A949e, the block's rule 1 and 4): `Update all` where two agents have a line to run, else the one button that there is, else none
/// (two things to press and no way to say which is THE one: every button of the rows is a quiet word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filled {
    All,
    Lone,
    Nothing,
}

/// The filled act of a list that has `runnable` agents with a line to run and `buttons` buttons in all (Cursio's own row has its button too). While an update goes (`going`) it has none:
/// `Update all` would do nothing, and the one button that is left must not be what the eye goes to.
fn filled_act(runnable: usize, buttons: usize, going: bool) -> Filled {
    if going {
        Filled::Nothing
    } else if runnable >= 2 {
        Filled::All
    } else if buttons == 1 {
        Filled::Lone
    } else {
        Filled::Nothing
    }
}

/// How many buttons the rows of the list have: the button of each row that has one (`labelled`), and the `Open in Terminal` of a row whose update needs the person. The list fills an act only
/// where it has ONE button in all (`filled_act`), and a button that sends the person to a Terminal is a button too: beside it Cursio's own `Update` is not THE one.
fn buttons_of(labelled: impl Iterator<Item = bool>, tails: &[Tail]) -> usize {
    labelled.zip(tails).filter(|(labelled, tail)| *labelled || **tail == Tail::Terminal).count()
}

use press::Tail;

/// What stands where a button stood while what it began goes on: a quiet spinner (a still dot where nothing moves) and `Updating`, in the button's own size and room, so that the row does
/// not move when the button goes and comes back.
fn updating_word(theme: &Theme, id: impl Into<gpui_kit::ElementId>) -> gpui_kit::Div {
    div()
        .flex_none()
        .h(px(card_kit::ROW_BUTTON))
        .px(px(10.0))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(14.0))
        .font_weight(crate::theme::medium())
        .text_color(theme.text_dim)
        .child(widgets::spinner(12.0, theme.text_faint, id))
        .child(tr!("Updating"))
}

/// The names of what the notice draws are known to a script only while they are drawn: each frame of the window says so first (a name
/// that is not drawn now stays where it was in the scripts' list until it is told to go). `update-check` and `about-update` are the
/// settings sheet's, which the shell draws, so the prefix is not `update-`.
pub(super) fn forget_names() {
    probe::forget_named("update-card");
    probe::forget_named("update-list");
    probe::forget_named("side-agent-update");
    probe::forget_exact("side-update-list");
    probe::forget_exact("update-mark");
    probe::forget_named("update-mark-");
    probe::forget_named("whats-new");
}

/// Whether the mark is its narrowest form (`Shown::Dot`: the first thing's mark alone) in a window of this width: under the width at which the strip has the layout button
/// (`sidebar::WINDOW_LEAST`, 480 points). The word pushed the last two buttons of the bar out of a pane of 360 points.
pub(super) fn dot_alone(window_width: f32) -> bool {
    window_width < crate::sidebar::WINDOW_LEAST
}

/// The form the mark has in a window of this width, by the width alone: the first mark alone under `WINDOW_LEAST` (`dot_alone`), the marks with the count from there, and with the word from `WORD_FROM`.
/// A bar whose head has less room than this form needs goes down a form (`Workspace::update_mark_shown`).
pub(super) fn form_by_width(window_width: f32) -> Shown {
    if dot_alone(window_width) {
        Shown::Dot
    } else if window_width < WORD_FROM {
        Shown::Count
    } else {
        Shown::Word
    }
}

/// What the foot keeps for what is not the chip, in points: the margins at both ends, the funnel, the one menu and the plus (a button of the bar's size each), the gap that each of
/// the two last has before it, and `SM` of room between the funnel and the chip, so that the chip never touches it. While the list stands in the layout the mark stands in the foot,
/// between the funnel and the one menu (his A858, the study `research95`).
const FOOT_KEEPS: f32 = 2.0 * super::sidebar::FOOT_SIDE
    + 3.0 * crate::design::rhythm::CONTROL
    + 2.0 * crate::design::rhythm::BETWEEN_BUTTONS
    + controls::SM;

/// Whether the mark is its narrowest form in the foot of a list `column` points wide for `count` newer things (`Shown::Dot`: the first thing's own mark alone, a button of the bar's size, which the
/// funnel, the menu and the plus never lose their room to): only where the chip would leave less than `FOOT_KEEPS` of the column to the rest of the foot (the foot's chip is the marks and the count,
/// three marks at the most, so from the third thing on it grows only by the digits of the count). It was a bare dot, from four things whatever the column was, and the owner asked where the marks
/// had gone (his A960, 2026-11-17 10:58, with five agents behind); the least column still drew a bare dot for three things, or for one beside the Board's count, and he asked again where the icons of
/// the agents' updates had gone (his A1650). The narrowest form keeps the first thing's mark, so no column draws a foot that says nothing of what is newer. While the Board's count stands by the
/// funnel (`board_count`, `sidebar::FUNNEL_COUNT_ROOM`) the foot has that much less for the chip.
pub(super) fn foot_dot(count: usize, column: f32, board_count: bool) -> bool {
    let kept = FOOT_KEEPS + if board_count { super::sidebar::FUNNEL_COUNT_ROOM } else { 0.0 };
    chip_width(count, Shown::Count) > column - kept
}

/// Whether the foot's chip has the word (`Update (3)`, as the bar's has it from `WORD_FROM`) in a list `column` points wide for `count` newer things: only where the filter's open field, which has what is
/// left of the row, still has the room to say its own word (`foot_filter::word_fits`), for the field gives way to the chip and the word is some 55 points more than the count. The usual column (240) has not
/// that room; a list that was drawn wider has it, and the chip says what it is for there as it does in the bar. Where the chip has no word its tooltip begins with it (`mark_tip_rows`).
pub(super) fn foot_word(count: usize, column: f32, board_count: bool) -> bool {
    let buttons = chip_width(count, Shown::Word) + 2.0 * crate::design::rhythm::CONTROL + 2.0 * crate::design::rhythm::BETWEEN_BUTTONS;
    super::foot_filter::word_fits(super::foot_filter::field_room(column, buttons, board_count))
}

/// How the mark is drawn in the foot of a list `column` points wide: the first mark alone where the column has no room for more (`foot_dot`), the marks with the word where it has room for that too (`foot_word`), else
/// the marks and the count.
pub(super) fn foot_shown(count: usize, column: f32, board_count: bool) -> Shown {
    if foot_dot(count, column, board_count) {
        Shown::Dot
    } else if foot_word(count, column, board_count) {
        Shown::Word
    } else {
        Shown::Count
    }
}

/// What the mark takes of the bar for `count` newer things (0 when it is not drawn) in the form it is drawn in, the first mark alone or the chip of marks and words (`chip_width`, a gap after
/// it): the bar keeps what is left (`bar_keeps`). More things are wider, up to the fourth, whose marks stop and whose count goes on telling them all.
pub(super) fn mark_room_of(count: usize, shown: Shown) -> f32 {
    match (count, shown) {
        (0, _) => 0.0,
        (_, Shown::Dot) => MARK_DOT_ROOM,
        (_, _) => chip_width(count, shown) + controls::SM,
    }
}

/// How many marks the chip draws for `count` newer things in the form `shown`: all of them up to `MOST_MARKS`, and one fewer in the form with the count alone, where the sign of an update stands before
/// the count in the room of the last mark (the first thing always keeps its own); the count says how many there are in all. The narrowest form has the first thing's own and nothing else: where no
/// room is left for more, a picture of what is newer is what stays, never none.
pub(super) fn marks_drawn(count: usize, shown: Shown) -> usize {
    match shown {
        Shown::Dot => count.min(1),
        Shown::Count => count.min(MOST_MARKS).saturating_sub(1).max(1).min(count),
        _ => count.min(MOST_MARKS),
    }
}

/// How the mark is drawn, from what there is room for: the marks and the words `Update (3)` (`Word`: a window of `WORD_FROM` points and more, and a foot whose column has the room), the marks and the count
/// alone (`Count`: a narrower window, and the foot of the usual column), or the first thing's mark alone (`Dot`, named for the quiet green dot that this form was: now the same picture as the first
/// mark of the chip, in a button of the bar's own size, the way in to the list where there is no room for more).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Shown {
    Dot,
    Count,
    Word,
}

/// The words after the marks of `count` newer things: `Update (3)` in the form with the word, as the menus of Cursor say `Install Update... (1)` (a word for what it is and the count in parentheses),
/// and `3` in the form with the count alone. A count of one is `Update (1)` too, so that the chip reads the same as it grows. The narrowest form has none (its tooltip does, `mark_tip_rows`).
pub(super) fn tail_text(count: usize, shown: Shown) -> String {
    match shown {
        Shown::Word => tr_f!("Update ({count})", count = count),
        Shown::Count => count.to_string(),
        Shown::Dot => String::new(),
    }
}

/// The room that the words after the marks take, about (`rail::words_width`, counted by the kind of letter, a little over): the window is made before anything is drawn in it, and the bar and the
/// foot keep this much for them. What is drawn is as wide as its words are, and in the form with the count alone the sign of an update before it.
fn tail_room(count: usize, shown: Shown) -> f32 {
    let words = crate::rail::words_width(&tail_text(count, shown), f64::from(TAIL_SIZE)).ceil() as f32;
    if shown == Shown::Count { SIGN_SIZE + SIGN_GAP + words } else { words }
}

/// How wide the mark is for `count` newer things in the form `shown` (0 when nothing is drawn): the narrowest form is a button of the bar's own size (its one mark stands in it, 4 points clear at each end, so it
/// takes no room that the bare dot did not); the other forms are the padding at both ends, the marks (the first whole
/// and each next one `MARK_STEP` further on) and their words, which stand a step (`SM`) from the last mark.
pub(super) fn chip_width(count: usize, shown: Shown) -> f32 {
    if count == 0 {
        return 0.0;
    }
    if shown == Shown::Dot {
        return crate::design::rhythm::CONTROL;
    }
    let drawn = marks_drawn(count, shown);
    CHIP_PAD + MARK_SIZE + (drawn - 1) as f32 * MARK_STEP + controls::SM + tail_room(count, shown) + CHIP_PAD
}

/// From which width of the window the bar's mark has its word (`Update (3)`): the chip with the word is some 50 points wider than the chip with the count alone, which a bar of a narrower window
/// does not have to spare beside the clock, the strip's chip, the search and the menu.
pub(super) const WORD_FROM: f32 = 800.0;

/// What the mark takes of the bar at this window width for `count` newer things: the first mark alone in a narrow window (`dot_alone`), else the marks with the count, or with the word from `WORD_FROM`. The bar asks `mark_room_of`
/// once it knows the form (a head with no room for the word makes it the first mark alone too); this is the form by the window's width alone, which the pins of the mark read.
#[cfg(test)]
pub(super) fn mark_room(count: usize, window_width: f32) -> f32 {
    mark_room_of(count, form_by_width(window_width))
}

/// What the bar's own menu button and the rim at the window's edge keep at the right end of the row, whatever the bar has no room for: the buttons of the bar's right side give way to
/// the head they stand over, but this one, the way to every line that gave way, does not (`bar::bar_draws`).
const MENU_KEEPS: f32 = crate::design::rhythm::CONTROL + INSET;

/// Whether the mark is its first mark alone over a head that cannot spare the room for its word (fix390, A791: the way to put the card of Files away lay under the green dot of `4 updates`).
/// The bar's buttons stand over the head of the card at the window's right edge, which gives them what it can spare beyond its least; `room_with_the_word` is what is left of that
/// for the bar's right side when the mark has its word. Where it is less than the menu button needs, the word would lie over the head's own controls, and the first mark alone, which is a
/// button of the bar's own size, takes its place.
pub(super) fn dot_over_a_head(count: usize, room_with_the_word: f32) -> bool {
    count > 0 && room_with_the_word < MENU_KEEPS
}

/// The word on the mark: `Update` for one thing, `3 updates` for several.
pub(super) fn mark_word(count: usize) -> String {
    if count == 1 { tr!("Update").to_string() } else { tr_n!(count, "{n} update", "{n} updates") }
}

/// What the button of a row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Opens a page in the browser: the downloads of the latest release.
    OpenPage(String),
    /// Brings the new build in beside the one that runs, and later restarts into it (`update_window.rs`): the row of a window on Windows that runs from the folders of `win_install`, or on a Mac from an
    /// app that can be replaced (`mac_install`).
    /// The words and the buttons of the card follow how far that has got, which the window keeps (`Notice::inside`), so this carries nothing that changes. Before a step is begun the sentence under the card
    /// follows the settings' switch for a start by itself (`Newer::detail_when`).
    InWindow,
    /// Runs the agent's own update line (`vendors::update_line`) where the button is, with no Terminal (`agent_update_run.rs`): the row says how it goes, and
    /// an update that needs the person has `Open in Terminal`, which types the line into a new tab. `key` is the card's.
    RunLine { key: &'static str, line: &'static str },
    /// No button: no line can stand for the agent (its card has none: not its own update command and no npm line either), so a newer version of it is told, and the row says in plain
    /// words to update it in its own screen. `key` is the card's.
    Told { key: &'static str },
    /// A newer MAJOR line that the agent's own update line does not reach (`vendors::update_feed::Major`: OpenCode 1 and a 2 that is out): nothing is run. The button is `Open in Terminal`, which
    /// types `line` into a new tab and leaves it, Return never pressed, and the row says what the agent says that `line` does (`words`). `key` is the card's.
    TypeLine { key: &'static str, line: &'static str, words: &'static str },
    /// An update that nothing runs here for this copy: the card has no line for the way it came (`Cause::Way`), or the line was run here and needed the person (`Cause::Tried`). The button is
    /// `Open in Terminal` from the start, which types `line` into a new tab and leaves it, as it does for a jump to a newer major line. `key` is the card's.
    InTerminal { key: &'static str, line: String, cause: Cause },
}

impl Action {
    /// The words on the button; none where the row has no button.
    pub(super) fn label(&self) -> Option<&'static str> {
        match self {
            Action::OpenPage(_) | Action::InWindow | Action::RunLine { .. } => Some(tr!("Update")),
            Action::TypeLine { .. } | Action::InTerminal { .. } => Some(tr!("Open in Terminal")),
            Action::Told { .. } => None,
        }
    }

    /// What a script knows the row by (`update-list-row-KEY`): the row of the app is `app`, an agent's is its card's key.
    fn key(&self) -> &'static str {
        match self {
            Action::OpenPage(_) | Action::InWindow => "app",
            Action::RunLine { key, .. } | Action::Told { key } | Action::TypeLine { key, .. } | Action::InTerminal { key, .. } => key,
        }
    }

    /// The card's key of the agent this row is about; none for the app's row.
    pub(super) fn agent(&self) -> Option<&'static str> {
        match self {
            Action::OpenPage(_) | Action::InWindow => None,
            Action::RunLine { key, .. } | Action::Told { key } | Action::TypeLine { key, .. } | Action::InTerminal { key, .. } => Some(key),
        }
    }
}

/// What a row that has no button says in the button's place, in plain words and on the row's one line (his A1013d): only the row of an agent whose card has no line to update it by
/// has none for that reason, and it says what to do instead, which is the one place where it can be done. An update that is on its way says so in the row's own words
/// (`agent_update_sentence`), and the row of Cursio itself always has its button.
pub(super) fn why_no_button(action: &Action) -> Option<&'static str> {
    match action {
        Action::Told { .. } => Some(tr!("Update in its own screen")),
        Action::OpenPage(_) | Action::InWindow | Action::RunLine { .. } | Action::TypeLine { .. } | Action::InTerminal { .. } => None,
    }
}

/// One thing that has a newer version out: its row in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Newer {
    /// What it is called: `Cursio`.
    pub(super) name: String,
    /// The version that runs.
    pub(super) installed: String,
    /// The newest there is.
    pub(super) newest: String,
    /// What the row's button does.
    pub(super) action: Action,
}

impl Newer {
    /// What the card says first, and the tooltip of the mark: `Cursio 0.1.0-alpha.2 is out`.
    pub(super) fn headline(&self) -> String {
        tr_f!("{} {} is out", self.name, self.newest)
    }

    /// The line under it: what runs, and what the button does (a row with no button says only what runs).
    pub(super) fn detail(&self) -> String {
        // What the button does, one whole text for each way, so that a language words the button and its doing together. The version that runs is not said here: the list and the page
        // of the update say it, and the headline names the new one.
        match &self.action {
            Action::OpenPage(_) => tr!("Update opens the download page.").to_string(),
            Action::InWindow => tr!("Update downloads it. You restart when you choose.").to_string(),
            Action::RunLine { line, .. } => tr_f!("Update runs `{line}`.", line = line),
            Action::TypeLine { line, words, .. } => tr_f!("`{line}` will {words}.", line = line, words = words),
            Action::InTerminal { line, .. } => tr_f!("Open in Terminal types `{line}`.", line = line),
            Action::Told { .. } => tr!("Update it in its own screen.").to_string(),
        }
    }

    /// `detail` for a window that starts a new build on its own (`by_itself`: `Config::install_updates`, on unless the file says `false`, and `Later` not pressed in this launch): the update from the window
    /// then says when that happens (away, with nothing running or waiting: what `update_window::may_go` and `Busy` hold it to), in the place of the sentence for a person who decides. A card that said that nothing restarts until the person says so, where the window does restart at a quiet moment, would say one thing and do another; after `Later` that sentence is
    /// the true one again. Every other row says what `detail` says, whatever the switch is.
    pub(super) fn detail_when(&self, by_itself: bool) -> String {
        match (&self.action, by_itself) {
            (Action::InWindow, true) => tr!("Cursio starts it by itself when you are away and nothing is running or waiting for you.").to_string(),
            _ => self.detail(),
        }
    }

    /// The row's second line in the list: the version that runs, an arrow, and the newest.
    fn versions(&self) -> String {
        format!("{} \u{2192} {}", self.installed, self.newest)
    }

    /// What the row of a jump to a newer major line says in the place of its versions in the list: the versions, and what the agent says that its own line does; and for a copy that the card has no line
    /// for, the versions and why the button is the Terminal's. None for any other row.
    pub(super) fn jump_words(&self) -> Option<String> {
        match &self.action {
            Action::TypeLine { line, words, .. } => Some(tr_f!("{versions} \u{b7} `{line}` will {words}.", versions = self.versions(), line = line, words = words)),
            Action::InTerminal { cause: Cause::Way, .. } => Some(format!("{} \u{b7} {}", self.versions(), tr!(update_check::give::NO_LINE))),
            _ => None,
        }
    }

    /// The line of the chip's tooltip: its name and its two versions, `Claude Code 2.1.0 \u{2192} 2.2.0`. A tooltip line is cut at 40 characters, so a build that is named by its day is
    /// told by the day (`Cursor Agent 2026.11.05 \u{2192} 2026.11.13`: the hash says nothing a person can compare, and two builds of one day are never a newer one).
    pub(super) fn tip_line(&self) -> String {
        format!("{} {} \u{2192} {}", self.name, update_version::short(&self.installed), update_version::short(&self.newest))
    }
}

/// What the card says first, and the tooltip of the mark: one thing says its own words, several say how many are out.
pub(super) fn headline(rows: &[Newer]) -> String {
    match rows {
        [one] => one.headline(),
        _ => tr_n!(rows.len(), "{n} update is out", "{n} updates are out"),
    }
}

/// The line under it: one thing says what runs and what its button does, several say which are out (`Cursio 0.1.0-alpha.2, Claude Code 2.1.9`).
pub(super) fn detail(rows: &[Newer]) -> String {
    match rows {
        [one] => one.detail(),
        _ => rows.iter().map(|row| format!("{} {}", row.name, row.newest)).collect::<Vec<_>>().join(", "),
    }
}

/// `detail` as the card draws it: where several are named, the words of each one (`Claude Code 2.1.9`) are held together by no-break spaces, so
/// that a line of a narrow card breaks after a comma and never between a name and its version.
pub(super) fn detail_drawn(rows: &[Newer]) -> String {
    match rows {
        [_] => detail(rows),
        _ => rows.iter().map(|row| format!("{} {}", row.name, row.newest).replace(' ', "\u{a0}")).collect::<Vec<_>>().join(", "),
    }
}

fn preserve_installs(before: &[update_check::agents::AgentLook], current: &[update_check::agents::AgentLook], asked: &mut [update_check::agents::AgentLook]) {
    for look in asked {
        let Some(now) = current.iter().find(|item| item.key == look.key) else { continue };
        if before.iter().any(|old| old.key == look.key && old.installed != now.installed) {
            look.installed.clone_from(&now.installed);
        }
    }
}

/// A row for each agent that has a newer version out, in the order of the Agents page (`agents::newer`). An agent whose card has a line gets a
/// button that runs it, any other is told in plain words where to update it.
fn agent_rows(record: &Record) -> Vec<Newer> {
    // An unchanged launch still needs attention. Keep the retry visible
    // without putting the unsuccessful line back into Update all.
    let retry = update_check::agents::stuck(record).into_iter().map(|mut offer| {
        if offer.give == Give::Update {
            offer.give = Give::Terminal(Cause::Tried);
        }
        offer
    });
    update_check::agents::newer(record)
        .into_iter()
        .chain(retry)
        .map(|found| {
            let spec = found.vendor.spec();
            // A newer major line that the agent's own update line does not reach is typed for the person and never run (`Action::TypeLine`), and so is the line of a copy that nothing runs for
            // (`Action::InTerminal`): what can be given to the copy is `Newer::give`'s to say, and no row compares versions of its own.
            let action = match (found.major(), found.give, spec.update_line) {
                (Some(major), _, _) => Action::TypeLine { key: spec.key, line: major.line, words: major.words },
                (None, Give::Terminal(cause), Some(_)) => {
                    let typed = update_check::way::typed_for(spec, record.way_of(spec.key).0);
                    Action::InTerminal { key: spec.key, line: typed.unwrap_or_default(), cause }
                }
                (None, _, Some(line)) => Action::RunLine { key: spec.key, line },
                (None, _, None) => Action::Told { key: spec.key },
            };
            Newer { name: spec.display_name.to_string(), installed: found.installed, newest: found.newest, action }
        })
        .collect()
}

/// Whether the card has been shown for this row's newest version: the app's is `shown`, an agent's is its `KEY VERSION` in `agents_shown`.
fn shown_before(record: &Record, row: &Newer) -> bool {
    match row.action.agent() {
        None => row.newest == record.shown,
        Some(key) => record.agents_shown.iter().any(|seen| seen.split_once(' ') == Some((key, row.newest.as_str()))),
    }
}

/// What the window knows of the notice.
pub(super) struct Notice {
    /// The rows of the list, none when nothing is newer (or the check is off): the mark is there while there is one.
    pub(super) rows: Vec<Newer>,
    /// The rows the card that is up speaks of: the ones whose version has not had its card yet, and the ones of a card that is still up
    /// (none: no card). It goes when `Later`, `Update` or `Review` is pressed, or the list is opened, and does not come again for that
    /// version (`Record::shown`, `Record::agents_shown`).
    pub(super) card: Vec<Newer>,
    /// Whether the list that the mark opens is open.
    pub(super) list: bool,
    /// What the list has the keyboard with, made when it is first opened.
    pub(super) focus: Option<FocusHandle>,
    /// When the answer that the rows come from was given (seconds since 1970): the list says how long ago.
    pub(super) looked: Option<u64>,
    /// What `update.json` holds, as this window last read or wrote it.
    pub(super) record: Record,
    /// The repository that is asked for the newest Cursio, once the check has started: none for a window whose build is told none (the agents' half of
    /// the check does not need one).
    pub(super) repo: Option<String>,
    /// Where the record is kept.
    pub(super) path: PathBuf,
    /// The version that runs: the one of this build, and a test's own.
    pub(super) installed: String,
    /// The task that reads, waits and asks.
    pub(super) task: Option<Task<()>>,
    /// Whether a day's pass is still on its way: the card waits for the agents' part of it, so that it is ONE card for what the whole pass
    /// found (Cursio's answer comes first and the agents' come seconds after) and never a card that grows, or a second one after a `Later`.
    /// The mark and the list do not wait.
    pub(super) waiting: bool,
    /// Whether a sheet of the shell (Settings, the Welcome, the import) is over the window: the card and the list wait under it, as a
    /// card beside a sheet would show half hidden and dimmed, and are there again when it is gone.
    pub(super) covered: bool,
    /// The card that says Cursio was updated (`whats_new.rs`), while it is up: none when no card is due or it was put away.
    pub(super) whats_new: Option<super::whats_new::WhatsNew>,
    /// What the window knows of a Cursio that runs from a disk image (`image_launch.rs`), while its card is up: none anywhere else, and none once it was put away.
    pub(super) image: Option<super::image_launch::ImageLaunch>,
    /// The default keys that moved and are to be put to the person, one card at a time, and what the file says was asked (`moved_keys.rs`).
    pub(super) moved_keys: super::moved_keys::State,
    /// The program that asks (`curl`), as `update_check_with` was given it: what `Check for Updates` runs (`update_now.rs`).
    pub(super) program: Option<OsString>,
    /// When the last look that a press of `Check for Updates` asked began (seconds since 1970): a second press within a minute asks nothing.
    pub(super) pressed: Option<u64>,
    /// The sentence that look came to, once it has an answer: a press within the minute says it again.
    pub(super) said: Option<String>,
    /// What the record and the folder say of the download of the newest version (`see_download`, made each time the window takes a record).
    pub(super) standing: update_check::download::Standing,
    /// The download this window has under way or waiting (`update_download.rs`), and the task that waits for the agents to rest and runs it.
    pub(super) fetching: Option<super::update_download::Fetching>,
    pub(super) fetch: Option<Task<()>>,
    /// The check of the program that runs against the release's signed list, while it is under way (`update_official.rs`).
    pub(super) official: Option<Task<()>>,
    /// The updates of agents that the window follows in a Terminal tab (`Open in Terminal`): for each, the tab that the line was typed into and how far it has got
    /// (`agent_update.rs`). The row of such an agent says so instead of its versions.
    pub(super) follows: Vec<super::agent_update::Follow>,
    /// The updates that run in place: for each, how it stands (`agent_update_run.rs`). The row of such an agent says so instead of its versions.
    pub(super) runs: Vec<super::agent_update::Run>,
    /// How a run is made: the person's own shell, or a test's stand-in (`agent_update_run::Way`).
    pub(super) way: crate::agent_update_run::Way,
    /// `Update all` while it goes: the agents in the order of the list, and where it has got to.
    pub(super) batch: Option<crate::agent_update_run::Batch>,
    /// How long `Updated to 2.1.9` is said before the row is made again from the record (`agent_update_run::done_shown`), and a test's own.
    pub(super) done_shown: Duration,
    /// The places that agents are searched in, as `update_check_with` was given them: where an update's end reads the agent's version again. A
    /// window that was given none reads none (a test that gives none starts no program).
    pub(super) dirs: Vec<PathBuf>,
    /// The folders of the builds that this window runs from, when they are ones that can take a build beside it (`win_install::beside::this_install`, which only Windows has): the row
    /// of Cursio then has the button that updates from the window. A window with none has the one that opens the page.
    pub(super) install: Option<crate::win_install::Install>,
    /// The app that this window runs from, when it is one that can be replaced by the new one (`mac_install::running`, which only a Mac has): the row of Cursio then has the button that updates from the window.
    pub(super) mac: Option<PathBuf>,
    pub(super) mac_origin: Option<crate::update_check::lineage::Origin>,
    /// Why a Mac's window cannot replace its own app, in one sentence for the card (a person's window only, `update_window/mac.rs`): the button of such a window opens the page of the release.
    pub(super) mac_why: Option<&'static str>,
    /// The programs that the update of a Mac starts (`hdiutil`, `ditto`, `open`, `sh`): the Mac's own, or a test's stand-ins.
    pub(super) programs: crate::mac_install::Programs,
    /// What the last start of a new build left when it did not come up: the version that was tried and the sentence of the card. It is shown once, on the row of that version (`see_stopped`).
    pub(super) stopped: Option<(String, String)>,
    /// The version that a restart was last begun into, while no window of its build has worked since (`update_tried`): the switch does not start that version by itself again, so that a build that
    /// does not come up is not tried over and over. A press of the card's button is the person's own word and goes on. None for a window that is no person's (a test's, a script's).
    pub(super) tried: Option<String>,
    /// The update from the window that a press of `Update` began, and how far it has got (`update_window.rs`).
    pub(super) inside: Option<super::update_window::Inside>,
    /// The shell of the quick terminal's panel, once the shell has made one: a program that runs in it ends with the restart, so the card asks about it first (`Workspace::set_panel_shell`).
    pub(super) panel: Option<gpui_kit::WeakEntity<crate::terminal::Terminal>>,
    /// Whether the window can be seen, as the window last said it (`update_window.rs`): true until it says that it cannot, which the update that goes by itself (`install_updates`) waits for.
    pub(super) in_sight: bool,
    /// The look at the window's visibility that keeps `in_sight` true to the facts: made with the first frame, and let go of with the window.
    pub(super) sight: Option<gpui_kit::Subscription>,
    /// The wait that `Update when idle` began (`update_window.rs`, b3538): a look every few seconds for the moment that no agent of the window is at work, and the new build is
    /// started then. Held for as long as the wait goes on, so that it is also the flag that says it does; let go of when the build is on its way, the update stopped or the look was turned off.
    pub(super) when_idle: Option<Task<()>>,
    /// What that wait waits for: everything (the palette's `Update when idle`) or the agents alone (`Update when idle` of the card). Read only while `when_idle` is set.
    pub(super) idle_for: super::update_window::Quiet,
    /// Whether `Later` was pressed on a card that spoke of Cursio's own update from the window: the start that the switch makes by itself (`update_auto`) is held back until the next launch of this build.
    /// In memory only, so that the next launch is as it was, and the switch alone decides again. A press of `Update` and `Update when idle` are the person's own words and are not held.
    pub(super) later: bool,
    /// The wait that looks again by itself after a look that got no answer (`update_now.rs`, `update_look_later`): held for as long as it goes on, let go of when a look has its answer or the switch
    /// is turned off.
    pub(super) retry: Option<Task<()>>,
    /// The read of the versions again that is on its way (`update_reread.rs`): one at a time, held for as long as it goes on.
    pub(super) reread: Option<Task<()>>,
    /// A command ended or the person requested another look while the current one was still reading files.
    pub(super) reread_pending: bool,
    pub(super) refresh_offers: bool,
    /// When the window left the front, while it is away: the versions are read again when it comes back after a minute (`update_reread.rs`).
    pub(super) left_at: Option<Instant>,
}

impl Default for Notice {
    fn default() -> Self {
        Notice {
            rows: Vec::new(),
            card: Vec::new(),
            list: false,
            focus: None,
            looked: None,
            record: Record::default(),
            repo: None,
            path: Record::path(),
            installed: env!("CARGO_PKG_VERSION").to_string(),
            task: None,
            waiting: false,
            covered: false,
            whats_new: None,
            image: None,
            moved_keys: Default::default(),
            program: None,
            pressed: None,
            said: None,
            standing: update_check::download::Standing::Nothing,
            fetching: None,
            fetch: None,
            official: None,
            follows: Vec::new(),
            runs: Vec::new(),
            way: crate::agent_update_run::Way::system(),
            batch: None,
            done_shown: crate::agent_update_run::done_shown(),
            dirs: Vec::new(),
            install: None,
            mac: None,
            mac_origin: None,
            mac_why: None,
            programs: crate::mac_install::Programs::system(),
            stopped: None,
            tried: crate::update_tried::read(),
            inside: None,
            panel: None,
            in_sight: true,
            sight: None,
            when_idle: None,
            idle_for: Default::default(),
            later: false,
            retry: None,
            reread: None,
            reread_pending: false,
            refresh_offers: false,
            left_at: None,
        }
    }
}

impl Notice {
    /// Takes what a record says: the rows (Cursio's when its version is newer than the one that runs, then each agent's), and when the
    /// last look was made. What this window showed is its own: a record that comes from an ask keeps it.
    pub(super) fn learn(&mut self, mut record: Record) {
        if !self.record.shown.is_empty() {
            record.shown = std::mem::take(&mut self.record.shown);
        }
        if !self.record.agents_shown.is_empty() {
            record.agents_shown = std::mem::take(&mut self.record.agents_shown);
        }
        // What an update line that changed nothing left is this window's too: a record that was cloned before it was kept and comes back from an ask must not take it back.
        if !self.record.agents_stuck.is_empty() {
            record.agents_stuck = std::mem::take(&mut self.record.agents_stuck);
        }
        // So is what an update line that needed the person left (`Record::by_hand`): the same press would end the same way, so the button stays the Terminal's.
        if !self.record.agents_by_hand.is_empty() {
            record.agents_by_hand = std::mem::take(&mut self.record.agents_by_hand);
        }
        // The words of a line that changed nothing, or that needed the person, are for the newest version that it was tried for: a look that finds a newer one offers the agent afresh, and the words of the
        // older pair go (one that is held while the pair is still the newest stays, as `agent_update_stuck` and `agent_update_by_hand` make the rows again with it).
        self.runs.retain(|run| {
            let tried = |newest: String| match run.state {
                crate::agent_update_run::State::Stayed { .. } => record.is_stuck(run.key, &newest),
                _ => record.is_by_hand(run.key, &newest),
            };
            !run.state.needs_the_person() || update_check::agents::offered(&record, run.key).is_some_and(tried)
        });
        // The version that ran last is told to the file only forward, by this window: a record that was cloned before it was told and comes
        // back from an ask must not take it back, or the card would come again at the next start.
        if !self.record.last_run_version.is_empty() {
            record.last_run_version = self.record.last_run_version.clone();
        }
        // What the check of the program that runs came to is this window's too, and the later of the two is the one that stands: a look that cloned the record before the verdict
        // was made comes back without it.
        if self.record.official_at > record.official_at {
            record.official = self.record.official.clone();
            record.official_for = self.record.official_for.clone();
            record.official_at = self.record.official_at;
        }
        // The last look of either part: a window whose repository is not open has only the agents'.
        self.looked = [record.answered, record.agents_answered].into_iter().filter(|at| *at != 0).max();
        // Cursio's own row is the app's half and needs the repository (its button opens that repository's page); the agents' rows are the agents' half
        // and need none, so a window of a build that is told no repository still has them.
        let mut rows = Vec::new();
        if let (Some(repo), Some(newest)) = (&self.repo, record.newer_than(&self.installed)) {
            // A window that runs from the folders of the builds on Windows, or from an app that it can replace on a Mac, brings the new one in beside itself; any other opens the page of the release.
            let action = if self.installs_itself() { Action::InWindow } else { Action::OpenPage(update_check::latest_url(repo)) };
            rows.push(Newer { name: tr!("Cursio").to_string(), installed: self.installed.clone(), newest: newest.to_string(), action });
        }
        rows.extend(agent_rows(&record));
        // A press, its confirmations and a wait for idle belong to one release.
        // Never carry them across a feed refresh, even if the old version returns.
        if self.record.newer_than(&self.installed) != record.newer_than(&self.installed) {
            self.when_idle = None;
            self.idle_for = super::update_window::Quiet::Everything;
            if !self.inside.as_ref().is_some_and(|inside| inside.phase == super::update_window::Phase::Leaving) {
                self.inside = None;
            }
        }
        self.rows = rows;
        // The card is for the rows that have not had it, and for the ones of a card that is up and not put away: a version that was put
        // away stays away when the next answer is the same.
        let kept = std::mem::take(&mut self.card);
        let waiting = self.waiting;
        self.card = self.rows.iter().filter(|row| kept.contains(row) || (!waiting && !shown_before(&record, row))).cloned().collect();
        self.record = record;
        self.see_download();
        self.see_stopped();
    }

    /// The places that agents are searched in now: the ones the window was given when it began, and the folders of the person's shell as far as it has said them since (`agents::with_shell_dirs`), so
    /// that a copy that only the shell's PATH has is among them when the window reads or starts a program. None for a window that was given none (a test that gives none starts no program).
    pub(super) fn places(&self) -> Vec<PathBuf> {
        if self.dirs.is_empty() { Vec::new() } else { crate::agents::with_shell_dirs(&self.dirs) }
    }

    /// Whether a half of the check is this window's, so that it has a file of its own to keep what it found and showed in: a repository was told (the
    /// app's half) or places for agents were given (the agents' half). A window that asks nothing writes no file, and so never touches the data folder
    /// of whoever runs a test.
    pub(super) fn keeps_file(&self) -> bool {
        self.repo.is_some() || !self.dirs.is_empty()
    }

    /// The rows have had their card (or were answered by the list): kept in the file, so that a restart does not bring it again. A window
    /// that asks nothing has no file to keep it in (`keeps_file`).
    pub(super) fn mark_shown(&mut self, rows: &[Newer]) {
        let fresh: Vec<&Newer> = rows.iter().filter(|row| !shown_before(&self.record, row)).collect();
        let changed = !fresh.is_empty();
        for row in fresh {
            match row.action.agent() {
                None => self.record.shown = row.newest.clone(),
                Some(key) => {
                    // One entry for each agent: the newest version it was drawn for.
                    self.record.agents_shown.retain(|seen| seen.split_once(' ').map(|(has, _)| has) != Some(key));
                    self.record.agents_shown.push(format!("{key} {}", row.newest));
                }
            }
        }
        if changed && self.keeps_file() {
            self.record.save(&self.path);
        }
    }

    /// The check is turned off: nothing found is kept, in memory or in the file, and nothing is drawn.
    fn forget(&mut self) {
        self.task = None;
        self.waiting = false;
        self.rows.clear();
        self.card.clear();
        self.list = false;
        self.looked = None;
        self.record = Record::default();
        self.fetching = None;
        self.fetch = None;
        self.official = None;
        self.inside = None;
        self.when_idle = None;
        self.retry = None;
        self.reread = None;
        self.reread_pending = false;
        self.refresh_offers = false;
        self.follows.clear();
        self.runs.clear();
        self.batch = None;
        self.standing = update_check::download::Standing::Nothing;
        if self.keeps_file() {
            self.record.save(&self.path);
        }
    }
}

/// The mark of one thing that has a newer version, for the chip: an agent's own, in the look the person chose (`agent_icons`: `plain` the quiet tile with the logo in the colour of the text, `colour`
/// the logo in its own colours, as every mark of an agent is drawn), told by its card's key; Cursio's own is the download arrow, a picture as every other mark is (its two letters on a tile were
/// a text among pictures, of another size and another weight). The picture alone, with no plate and no line under it: every other button of the foot is a bare glyph (his A1085e, Rex Beta's foot), so the
/// marks are bare pictures too, at the size a picture has on a tile of `MARK_SIZE` (12), centred in a box of that width that each stands a step on from the one before. They were cards of a stack with a
/// hairline rim each.
fn row_mark(row: &Newer, theme: Theme) -> gpui_kit::Div {
    let title = row.action.agent().unwrap_or(row.name.as_str());
    let face = match crate::mark::auto_logo(title) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Glyph(assets::ARROW_DOWN),
    };
    let place = widgets::Place { lifted: false, ..widgets::Place::square(MARK_SIZE) };
    let paint = widgets::card_painted(place, crate::mark::auto_rgb(title).into(), &face, true, theme);
    widgets::tile_card(place, widgets::Painted { plate: gpui_kit::transparent_black(), shaded: false, card: None, ..paint }, face, None)
}

/// The rows of the chip's tooltip, one for each thing that has a newer version, in the order of the list. Where the chip has no word of its own to say what it is for (the count alone, the one mark) the
/// tooltip begins with it, `Update (3)`: the word is the same in every place, and a person who rests on the marks reads it there.
fn mark_tip_rows(rows: &[Newer], shown: Shown) -> Vec<widgets::TipRow> {
    let title = (shown != Shown::Word).then(|| (SharedString::from(tail_text(rows.len(), Shown::Word)), None));
    title.into_iter().chain(rows.iter().map(|row| (SharedString::from(row.tip_line()), None))).collect()
}

impl Workspace {
    /// Starts the check, when this window is the one of this Mac. The app's half asks for the newest Cursio and needs a repository
    /// (`update_check::release_repo`): none is told to a build that is not a release, and then that half asks nothing. The agents' half needs none, so
    /// it is given the places that agents are searched in in every window that a person runs (`update_check::agents_half_runs`); a test, a script
    /// and a run of pictures that are told no repository are given none, and then nothing runs at all.
    pub(super) fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        // Whether this window can bring a build in beside itself is known before the first row is made (`learn` gives Cursio's row its button by it). A folder of builds that nobody may add to
        // takes none: the row then opens the page of the release, and not a press that downloads the whole zip and is refused at the first folder it makes.
        self.update.install = crate::win_install::beside::this_install().filter(|install| install.takes_a_build());
        self.update.see_mac();
        self.image_launch_look(cx);
        let repo = update_check::release_repo();
        // Asked in a moment at the most: this runs on the thread that draws the window, as the window starts, and a folder or a home that does not answer holds each plain look for half a minute.
        let places = if update_check::agents_half_runs(repo.is_some(), update_check::own_run()) { crate::agents::search_dirs_within() } else { Vec::new() };
        self.update_check_with(repo, crate::agents::on_path_within("curl").into_os_string(), Record::path(), places, cx);
    }

    /// `start_update_check` with the repository, the program, the file and the places that agents are searched in given: a test's stand-in
    /// for `curl`, its own folder and a folder of its own stand-ins for agents (a test that gives none looks at no agent, so that a real
    /// one on this Mac is never run by a test). With no repository the app's half asks nothing and the agents' half looks in the places given; with
    /// neither, nothing is started.
    pub(super) fn update_check_with(
        &mut self,
        repo: Option<String>,
        program: OsString,
        path: PathBuf,
        agent_dirs: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if repo.is_none() && agent_dirs.is_empty() {
            return;
        }
        self.update.repo = repo.clone();
        self.update.dirs = agent_dirs.clone();
        self.update.path = path.clone();
        self.update.program = Some(program.clone());
        if !self.config.check_updates() {
            // Off at the start: asks nothing, and what an earlier start found and downloaded is let go.
            let root = self.update.root();
            cx.background_executor()
                .spawn(async move {
                    if Record::load(&path) != Record::default() {
                        Record::default().save(&path);
                    }
                    update_check::download::clear(&root);
                })
                .detach();
            return;
        }
        // A picture run has no time to wait for: it reads, asks and learns before the first frame.
        if crate::widgets::deterministic_clock() {
            let kept = Record::load(&path);
            self.update_learn(kept.clone(), false, cx);
            self.moved_keys_learn();
            self.whats_new_learn(cx);
            let asked = match &repo {
                Some(repo) => update_check::check_on(self.config.update_channel(), &program, repo, kept, update_check::now()),
                None => kept,
            };
            let asked = update_check::agents::check(&program, &agent_dirs, asked, update_check::now(), std::time::Duration::ZERO);
            self.update_learn(asked, true, cx);
            self.update_download_start(cx);
            return;
        }
        self.update_pass(repo, program, Some(path), cx);
    }

    /// Check now can be the first check in this window if checking was off at launch. The app has its own
    /// answer to the press. Share the daily agent pass, including its limit on failed looks and its waiting
    /// for busy agents. Never replace a pass in flight or reload an earlier record over the window's own.
    pub(super) fn check_due_agents(&mut self, now: u64, cx: &mut Context<Self>) {
        if self.machine.is_some() || !self.config.check_updates() || self.update.dirs.is_empty()
            || self.update.task.as_ref().is_some_and(|task| !task.is_ready())
            || !update_check::agents::due(&self.update.record, now)
        {
            return;
        }
        let Some(program) = self.update.program.clone() else { return };
        self.update.waiting = true;
        self.update_pass(None, program, None, cx);
    }

    /// Only the first pass reads from disk and starts the app's downloads.
    fn update_pass(&mut self, repo: Option<String>, program: OsString, startup: Option<PathBuf>, cx: &mut Context<Self>) {
        self.update.task = Some(cx.spawn(async move |this, cx| {
            let first = startup.is_some();
            if let Some(path) = startup {
                let kept = cx.background_executor().spawn(async move { Record::load(&path) }).await;
                // A pass that is due ends in ONE card: the card waits for it (`Notice::waiting`) and is made when the pass has ended, by what it
                // found, by giving up or by the switch.
                let started = this.update(cx, |this, cx| {
                    let now = update_check::now();
                    this.update.waiting = this.config.check_updates() && ((repo.is_some() && update_check::due(&kept, now)) || update_check::agents::due(&kept, now));
                    this.update_learn(kept, false, cx);
                    this.moved_keys_learn();
                    this.whats_new_learn(cx);
                });
                if started.is_err() {
                    return;
                }
            }
            'pass: {
                let mut waited = 0;
                let (app_due, agents_due) = loop {
                    // The look: is the switch still on, is an ask still due (the app's, the agents', each with a day of its own), is an agent at
                    // work in this window?
                    let Ok((on, app, agents, working)) = this.update(cx, |this, cx| {
                        let (now, record) = (update_check::now(), &this.update.record);
                        // The app's ask is due only where a repository is told: with none, only the agents' look can be.
                        (this.config.check_updates(), repo.is_some() && update_check::due(record, now), update_check::agents::due(record, now), this.any_agent_working(cx))
                    }) else {
                        return;
                    };
                    if !on || !(app || agents) {
                        break 'pass;
                    }
                    match update_check::step(working, waited) {
                        Step::Ask => break (app, agents),
                        Step::Wait => {
                            waited += 1;
                            cx.background_executor().timer(update_check::WAIT).await;
                        }
                        Step::GiveUp => break 'pass,
                    }
                };
                if let (true, Some(repo)) = (app_due, repo.clone()) {
                    let Ok(record) = this.update(cx, |this, _| this.update.record.clone()) else { return };
                    let curl = program.clone();
                    let Ok(channel) = this.update(cx, |this, _| this.config.update_channel()) else { return };
                    let asked = cx.background_executor().spawn(async move { update_check::check_on(channel, &curl, &repo, record, update_check::now()) }).await;
                    let _ = this.update(cx, |this, cx| this.update_learn(asked, true, cx));
                }
                if agents_due {
                    // The agents, one at a time: the places of the agents that are installed, each asked after the agent's own `--version`. An
                    // agent may have started to work while the one before was looked at, so each look waits as the first did, out of the same
                    // ten minutes; a pass that has to give up leaves no trace, and the next start makes it again.
                    // The places as they are now: the shell may have said folders since the window began (`Notice::places`).
                    let Ok((places, before, setup)) = this.update(cx, |this, _| (this.update.places(), this.update.record.agents.clone(), this.config.clone())) else { return };
                    let candidates = cx.background_executor().spawn(async move { super::agent_update::selected_candidates(&places, &setup) }).await;
                    let (mut looks, mut ways, mut files) = (Vec::new(), Vec::new(), Vec::new());
                    for candidate in candidates {
                        if !looks.is_empty() {
                            cx.background_executor().timer(update_check::agents::PAUSE).await;
                        }
                        loop {
                            let Ok((on, working)) = this.update(cx, |this, cx| (this.config.check_updates(), this.any_agent_working(cx))) else {
                                return;
                            };
                            if !on {
                                break 'pass;
                            }
                            match update_check::step(working, waited) {
                                Step::Ask => break,
                                Step::Wait => {
                                    waited += 1;
                                    cx.background_executor().timer(update_check::WAIT).await;
                                }
                                Step::GiveUp => break 'pass,
                            }
                        }
                        let curl = program.clone();
                        let (vendor, found, facts, stamp) = cx
                            .background_executor()
                            .spawn(async move {
                                // The file is stamped before its version is read: a file that changes meanwhile is read again.
                                let stamp = update_check::reread::Stamp::of(&candidate.program);
                                let found = update_check::agents::look(&curl, &candidate);
                                let facts = update_check::agents::facts(&curl, &candidate, &found);
                                (candidate.vendor, found, facts, stamp)
                            })
                            .await;
                        looks.push((vendor, found));
                        ways.push((vendor, facts));
                        files.push((vendor, stamp));
                    }
                    // What was found is put into the record as the window has it now: what the person did while the looks went on (`Later`)
                    // is theirs and stays.
                    let _ = this.update(cx, |this, cx| {
                        // A vendor reply can predate an install in this window. Keep
                        // its feed answer but never roll back the verified local version.
                        let mut record = update_check::agents::learn_with(this.update.record.clone(), &looks, &ways, update_check::now());
                        preserve_installs(&before, &this.update.record.agents, &mut record.agents);
                        this.update_learn(update_check::reread::learn_files(record, &files), true, cx);
                    });
                }
            }
            let _ = this.update(cx, |this, cx| this.update_release(cx));
            if !first {
                return;
            }
            // What the pass found, or what an earlier one found and no file of it is whole yet: fetched now, out of the way of the card.
            let _ = this.update(cx, |this, cx| this.update_download_start(cx));
            // A pass whose ask got no answer (or that was not made because the day's two failed ones were) is not the last word: the window looks again by itself until a look has one.
            let _ = this.update(cx, |this, cx| {
                if this.config.check_updates() && update_check::failed_lately(&this.update.record, update_check::now()) {
                    this.update_look_later(cx);
                }
            });
        }));
    }

    /// The pass that the card waited for is over: the card is made from what is known now (one card for the rows that have not had it).
    fn update_release(&mut self, cx: &mut Context<Self>) {
        if !self.update.waiting {
            return;
        }
        self.update.waiting = false;
        if self.config.check_updates() {
            let record = self.update.record.clone();
            self.update.learn(record);
        }
        cx.notify();
    }

    /// The window learns a record: what was kept (`asked` false) or what an ask came to (`asked` true: the file is written when it changed).
    pub(super) fn update_learn(&mut self, record: Record, asked: bool, cx: &mut Context<Self>) {
        // Turned off while the ask was out: what it found is not shown.
        if !self.config.check_updates() {
            return;
        }
        let changed = asked && record != self.update.record;
        self.update.learn(record);
        self.update_list_ends_with_its_rows(cx);
        // The words of a tab whose line changed nothing are for the version that it could not take, as those of a line that ran here are: a look that finds a newer one offers the agent afresh.
        let kept = &self.update.record;
        self.update.follows.retain(|follow| {
            !matches!(follow.stage, update_check::follow::Stage::Over(update_check::follow::Ending::DidNotTake { .. }))
                || update_check::agents::offered(kept, follow.key).is_some_and(|newest| kept.is_stuck(follow.key, &newest))
        });
        if changed {
            self.update.record.save(&self.update.path);
        }
        // What the Settings window lists of the agents is what the window holds, and a look that came in changes it.
        self.agent_update_told(cx);
        // A kept version is the word of a file as it was: where the program that runs is another file the version is read again, unless the pass that the card waits for is about to read them all.
        if !self.update.waiting {
            self.update_reread(cx);
        }
        cx.notify();
    }

    /// The switch of Settings, About changed. Off: the mark goes at once and what was found is let go. On: start a due agent check.
    pub(super) fn update_switched(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && self.machine.is_none() {
            self.check_due_agents(update_check::now(), cx);
        } else if !on {
            self.update_download_forget(cx);
            self.update.forget();
            cx.notify();
        }
    }

    /// What the notice tells: the rows of the list, none when the switch is off or this is the window of another computer.
    pub(super) fn update_rows(&self) -> &[Newer] {
        if self.machine.is_some() || !self.config.check_updates() { &[] } else { &self.update.rows }
    }

    /// Keep the individual actions outside the filter and the configurable chrome.
    /// The list button stays in reach even when the marks scroll off the edge.
    pub(super) fn sidebar_agent_updates(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let rows = self.update_rows();
        if !rows.iter().any(|row| row.action.agent().is_some()) {
            return None;
        }
        let theme = self.theme;
        let mut strip = div().id("side-agent-updates").flex().flex_1().min_w_0().overflow_x_scroll();
        for row in rows {
            let Some(key) = row.action.agent() else { continue };
            let tail = self.update_tail(row);
            let (icon, ink, action) = match tail {
                Tail::Going => (assets::CALENDAR_CLOCK, theme.text, tr!("Updating")),
                Tail::Waiting => (assets::CALENDAR_CLOCK, theme.text_dim, tr!("Waiting")),
                Tail::Done => (assets::CHECK, theme.ok, tr!("Updated")),
                Tail::Terminal => (assets::TERMINAL, theme.warn, tr!("Open in Terminal")),
                Tail::Button => (assets::ARROW_DOWN, theme.text, row.action.label().unwrap_or(tr!("Updates"))),
            };
            let detail = self.update_versions_line(row);
            let mut label = format!("{action} · {} · {detail}", row.name);
            if let Some(sessions) = self.agent_update_sessions_line(key, cx) {
                label.push_str(" · ");
                label.push_str(&sessions);
            }
            let expected = row.clone();
            let id = SharedString::from(format!("side-agent-update-{key}"));
            let button = div()
                .id(id.clone())
                .role(gpui_kit::Role::Button)
                .aria_label(SharedString::from(label.clone()))
                .flex_none().flex().items_center().justify_center()
                .h(px(crate::design::rhythm::CONTROL)).w(px(38.0)).shaped(Form::Tile).cursor_pointer()
                .child(crate::welcome_ui::agent_tile(theme, &row.name, 18.0, None))
                .child(glyph(icon, 12.0, ink))
                .tooltip(widgets::tip_of(label, None, theme));
            let button = controls::lit_on(button, ElementId::from(id), false, Form::Tile.corner(), Tone::Ground, &theme, window, cx)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.sidebar_agent_press(&expected, tail, window, cx);
                }));
            strip = strip.child(probe::named(button, move || format!("side-agent-update-{key}")));
        }

        let list = controls::icon_button("side-update-list", assets::CHEVRON_UP, theme)
            .tip(tr!("Updates"), None)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_update_list(window, cx)));
        Some(probe::named(
            div().w_full().h(px(crate::design::rhythm::CONTROL)).flex_none().flex().items_center().px(px(6.0))
                .child(strip).child(probe::named(list, || "side-update-list".to_string())),
            || "side-agent-updates".to_string(),
        ).into_any_element())
    }

    fn sidebar_agent_press(&mut self, expected: &Newer, shown: Tail, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = expected.action.agent() else { return };
        let Some(at) = press::resolve(self.update_rows(), expected, shown, |row| self.update_tail(row)) else { return };
        match shown {
            Tail::Terminal if !self.agent_update_waits(key) => self.update_terminal_press(at, window, cx),
            Tail::Button if self.agent_update_button(key) && matches!(expected.action, Action::RunLine { .. }) => {
                self.update_press(at, window, cx);
            }
            _ => {
                self.update_card_done();
                self.open_update_list(window, cx);
            }
        }
    }

    /// How many newer things the mark stands for: the bar has the mark while there is one.
    pub(super) fn update_mark_count(&self) -> usize {
        self.update_rows().len()
    }

    /// How the mark is drawn in this frame's bar: the form that the window's width gives (`form_by_width`), and, where the bar's buttons stand over the head of a card (`merged`), the next form down for as long
    /// as that head cannot spare the room for the form (`dot_over_a_head`), the first mark alone at the end of them. `list` is what the sidebars take of the row, `left` where the bar begins and `caption` what a Windows
    /// window keeps for its own buttons: the same figures that the bar judges its buttons by.
    pub(super) fn update_mark_shown(&self, window_width: f32, list: f32, left: f32, caption: f32, merged: bool) -> Shown {
        let count = self.update_mark_count();
        let wanted = form_by_width(window_width);
        if !merged || wanted == Shown::Dot {
            return wanted;
        }
        let kept = self.heads_take(left) + controls::SM + caption + self.room_the_card_edge_takes();
        [Shown::Word, Shown::Count]
            .into_iter()
            .filter(|shown| *shown <= wanted)
            .find(|shown| !dot_over_a_head(count, window_width - list - (kept + mark_room_of(count, *shown))))
            .unwrap_or(Shown::Dot)
    }

    /// The mark: the chip of the marks of what has a newer version and the words after them (`chip_width`; `shown` says which words), or the first thing's mark alone (a narrow window, a head under it
    /// with no room for the chip, a column of the list with none). It is a button of the bar's own size and kind, lit when pointed at and while its list is open; its tooltip lists each thing with its two versions (`tip_line`),
    /// and a screen reader is told its words (`mark_word`: `Update`, `3 updates`). `in_bar` says it stands in the bar's row, where the chip is a pill of the row's one thickness
    /// (`capsule_height`: the capsules and the chips of the tabs beside it) and lights as a pill, and not as the tile of a control (`rhythm::CONTROL`) that stood among them, 28 high in a row of 30; the one
    /// mark alone and the mark in the foot of the list, among rows, are controls as they were.
    pub(super) fn render_update_mark(&self, shown: Shown, in_bar: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let rows = self.update_rows();
        if rows.is_empty() {
            return None;
        }
        let theme = self.theme;
        let alone = shown == Shown::Dot;
        let pill = in_bar && !alone;
        let (height, form) = if pill { (self.capsule_height(), Form::Press) } else { (crate::design::rhythm::CONTROL, Form::Tile) };
        let open = self.update.list;
        let count = rows.len();
        let tip = widgets::tip_rows_of(mark_tip_rows(rows, shown), None, theme);
        let button = div()
            .id("update-mark")
            .role(gpui_kit::Role::Button)
            .aria_label(SharedString::from(mark_word(count)))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(form)
            .cursor_pointer()
            .when(alone, |this| this.w(px(crate::design::rhythm::CONTROL)))
            .when(!alone, |this| this.px(px(CHIP_PAD)))
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let button = controls::lit_on(button, ElementId::from("update-mark"), open, if pill { form.corner() } else { Form::Control.corner() }, Tone::Ground, &theme, window, cx);
        // The marks are bare pictures (`row_mark`), each in a box of one size that stands a step on from the one before, so their boxes lie over one another and their pictures, 12 points each, are one gap apart.
        // Where there is no room for more (`Shown::Dot`) the first thing's own stands alone, in the middle of the button of the bar's size: the same picture and the same name (`update-mark-KEY`) that it has
        // in the chip, so what a person knows the update by is still there to be told, and a press on it opens the list as the chip's does. It is no bare dot that says nothing of what is newer.
        let drawn = marks_drawn(count, shown);
        let marks = div().relative().flex_none().w(px(MARK_SIZE + (drawn - 1) as f32 * MARK_STEP)).h(px(MARK_SIZE)).children(rows.iter().take(drawn).enumerate().map(|(at, row)| {
            probe::named(row_mark(row, theme).absolute().top_0().left(px(at as f32 * MARK_STEP)), {
                let key = row.action.key();
                move || format!("update-mark-{key}")
            })
        }));
        let button = if alone {
            button.child(marks)
        } else {
            let ink = if open { theme.text } else { theme.text_dim };
            // The words after the marks stand in the room that the bar was told they take (`tail_room`, a little over what they are), in the middle of it, so that the chip is as wide as the bar kept it
            // and the little that is over is shared by both sides. Where the chip has no word (`Shown::Count`) the sign of an update stands before the count, in the same ink, so that the marks and a number
            // read as what they are: the arrow is in the room of its own and never changes it, whatever the pointer does.
            let sign = (shown == Shown::Count).then(|| probe::named(div().flex_none().child(glyph(assets::ARROW_DOWN, SIGN_SIZE, ink)), || "update-mark-sign".to_string()));
            let tail = probe::named(
                div()
                    .flex_none()
                    .w(px(tail_room(count, shown)))
                    .ml(px(controls::SM))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(SIGN_GAP))
                    .whitespace_nowrap()
                    .text_size(px(TAIL_SIZE))
                    .font_weight(crate::theme::medium())
                    .text_color(ink)
                    .children(sign)
                    .child(SharedString::from(tail_text(count, shown))),
                || "update-mark-word".to_string(),
            );
            button.child(marks).child(tail)
        };
        Some(probe::named(
            button.tip_beside(tip).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.toggle_update_list(window, cx);
            })),
            || "update-mark".to_string(),
        )
        .into_any_element())
    }

    /// The mark opens its list, or shuts it. Opening it answers the card, which says the same: the card is put away.
    pub(super) fn toggle_update_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update.list {
            self.close_update_list(window, cx);
            return;
        }
        if self.update_rows().is_empty() {
            return;
        }
        self.update_card_done();
        self.open_update_list(window, cx);
    }

    /// The list is open, with the keyboard: what it shows of an update that is over has been seen by it.
    fn open_update_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update.list = true;
        self.agent_update_listed();
        let focus = self.update.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The list is shut, and the keyboard goes back to the pane that had it.
    pub(super) fn close_update_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.update.list) {
            self.agent_update_unlisted(cx);
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A look that took the last row away while the list was open leaves it nothing to show, and it is over, shut as any shut list is (`agent_update_unlisted`; the next frame gives the keyboard
    /// back, `render_update_overlay`). Left "open" it would draw nothing, and nothing drawn can shut it (the close sign, the press elsewhere and Escape are all on the list): it would keep the
    /// keyboard on itself, hold the card back from the next version for good (`update_card_now`), and open again by itself, lit, when one came.
    pub(super) fn update_list_ends_with_its_rows(&mut self, cx: &mut Context<Self>) {
        if self.update.list && self.update_rows().is_empty() {
            self.update.list = false;
            self.agent_update_unlisted(cx);
        }
    }

    /// The card is over for the versions it spoke of: put away, and kept as shown. The mark stays.
    pub(super) fn update_card_done(&mut self) {
        let card = std::mem::take(&mut self.update.card);
        self.update.mark_shown(&card);
        // A question that was put on the card goes with it: the person is asked again by the next press, and a line that was not read is no answer.
        if let Some(inside) = self.update.inside.as_mut() {
            inside.asked = None;
        }
    }

    /// `Later`: the card goes, the mark stays. On a card that speaks of Cursio's own update from the window it also holds back the start that the switch would make by itself, until the next launch
    /// of this build (`update_goes_by_itself`): `Later` put only the card away before, and the new build was brought in and started at the first quiet moment all the same.
    pub(super) fn update_later(&mut self, cx: &mut Context<Self>) {
        if self.update.card.iter().any(|row| row.action == Action::InWindow) {
            self.update.later = true;
        }
        self.update_card_done();
        cx.notify();
    }

    /// Whether the window brings in and starts a new build of Cursio by itself (`update_auto`): the switch (`Config::install_updates`, on unless the file says `false`) is on, `Later` has not held
    /// it back for this launch, and the version that waits is not one that a restart was begun into and whose build has not worked since (`update_tried`). What `Update when idle` asks is the person's own word and goes on whatever this says.
    pub(super) fn update_goes_by_itself(&self) -> bool {
        self.config.install_updates && !self.update.later && !self.update.tried_holds()
    }

    /// The button of a row: what its action does, and the card and the list are put away (the mark stays until the version that runs is
    /// the newest). An agent's button RUNS its update line where it is pressed (`agent_update_in_place`) and the row says how it goes: the list that was open stays open, and a press
    /// on the card opens it, so that the row is in sight; no tab opens and nothing is typed.
    pub(super) fn update_press(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.update_rows().get(at).cloned() else { return };
        match &row.action {
            Action::OpenPage(url) => crate::links::open(url, cx),
            // The card stays where the update goes on (it says each step), so nothing is put away here.
            Action::InWindow => {
                self.update_inside_press(window, cx);
                return;
            }
            Action::RunLine { key, line } => {
                self.agent_update_in_place(key, line, Some(row.installed.clone()), cx);
                self.update_card_done();
                self.open_update_list(window, cx);
                return;
            }
            // The line of a jump to a newer major line is typed and left, as `Open in Terminal` does it: nothing runs here. A copy that nothing runs for is the same.
            Action::TypeLine { .. } | Action::InTerminal { .. } => {
                self.update_terminal_press(at, window, cx);
                return;
            }
            // A row with no button has nothing to press.
            Action::Told { .. } => return,
        }
        self.update_card_done();
        self.close_update_list(window, cx);
        cx.notify();
    }

    /// `Open in Terminal` on the row at `at`, which says that its update needs the person: the line is typed into a new tab and the tab is followed, as `Update` did before
    /// it ran in place (`agent_update`), and the list is put away.
    pub(super) fn update_terminal_press(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Action::RunLine { key, .. } | Action::TypeLine { key, .. } | Action::InTerminal { key, .. }) = self.update_rows().get(at).map(|row| row.action.clone()) else { return };
        self.agent_update_open_in_terminal(key, true, window, cx);
        self.update_card_done();
        self.close_update_list(window, cx);
        cx.notify();
    }

    /// `Update all` of the list: the agents that have an Update button go one after the other in the order of the list (`agent_update_all`), and the list stays open to say how it goes.
    /// Cursio's own row is not part of it: pressing it opens a page or brings a build in beside this one, which is the person's to say.
    pub(super) fn update_all(&mut self, cx: &mut Context<Self>) {
        self.agent_update_all(cx);
        self.update_card_done();
        cx.notify();
    }

    /// `Update all` of the Updates page of the settings: the same run as the list's, asked for from another window.
    pub fn update_all_agents(&mut self, cx: &mut Context<Self>) {
        self.update_all(cx);
    }

    fn update_batch_rows(&self, cx: &Context<Self>) -> Vec<Newer> {
        self.update_rows().iter().filter(|row| {
            let Action::RunLine { key, .. } = row.action else { return false };
            self.update_tail(row) == Tail::Button && self.agent_update_button(key)
                && !self.agent_update_opens_a_tab(key) && !self.agent_update_elsewhere(key, cx)
        }).cloned().collect()
    }

    fn update_card_target(&self, expected: &Newer, choice: Option<super::update_window::Choice>, cx: &gpui_kit::App) -> Option<usize> {
        if self.update_card_now(cx)?.as_slice() != std::slice::from_ref(expected) {
            return None;
        }
        self.update_target(expected, Tail::Button, choice)
    }

    fn update_target(&self, expected: &Newer, tail: Tail, choice: Option<super::update_window::Choice>) -> Option<usize> {
        press::resolve(self.update_rows(), expected, (tail, choice), |row| (self.update_tail(row), self.update_choice(row)))
    }

    /// What stands at the right end of the row of an agent, as its update stands (`Tail`): the app's row, and the row of an update that nothing runs for, have their button.
    fn update_tail(&self, row: &Newer) -> Tail {
        let Some(key) = row.action.agent() else { return Tail::Button };
        if let Some(follow) = self.update.follows.iter().find(|follow| follow.key == key) {
            if let Some(tail) = press::follow_tail(&follow.stage) {
                return tail;
            }
        }
        match self.update.runs.iter().find(|run| run.key == key).map(|run| &run.state) {
            Some(run::State::Running) => Tail::Going,
            Some(run::State::Done { .. }) => Tail::Done,
            Some(run::State::Failed { .. } | run::State::Stayed { .. } | run::State::NeedsTerminal(_)) => Tail::Terminal,
            _ if self.agent_update_waits(key) => Tail::Waiting,
            // A jump to a newer major line has the Terminal from the start: nothing is run for it. So has a copy that no line of its card reaches, and one whose line changed nothing for this version
            // while the list was open (the row is made again when it is shut).
            _ if (matches!(row.action, Action::TypeLine { .. } | Action::InTerminal { .. }) || self.agent_update_is_stuck(key)) && self.agent_update_button(key) => Tail::Terminal,
            _ => Tail::Button,
        }
    }

    /// What a script is told of the notice (`describe`): no line while nothing is newer (every window of a test and of a picture), else one
    /// line with each row and what is drawn of it: `card up`, `list open`, `card waits` (a card that a question, the overview or a sheet
    /// keeps back) or `mark only`.
    pub(super) fn describe_update(&self, cx: &gpui_kit::App) -> Option<String> {
        let rows = self.update_rows();
        if rows.is_empty() {
            return None;
        }
        let shown = if self.update.list {
            "list open"
        } else if self.update_card_now(cx).is_some() {
            "card up"
        } else if !self.update.card.is_empty() {
            "card waits"
        } else {
            "mark only"
        };
        let word = self.update_download_word();
        let named: Vec<String> = rows
            .iter()
            .map(|row| match (row.action.agent(), self.update_inside_word(row).or(word)) {
                (None, Some(word)) => format!("{} {} -> {} [{word}]", row.name, row.installed, row.newest),
                (Some(key), _) => match self.agent_update_sentence(key) {
                    Some(said) => format!("{} {} -> {} [{said}]", row.name, row.installed, row.newest),
                    None if self.agent_update_waits(key) => format!("{} {} -> {} [{}]", row.name, row.installed, row.newest, tr!("Waiting")),
                    None => format!("{} {} -> {}", row.name, row.installed, row.newest),
                },
                _ => format!("{} {} -> {}", row.name, row.installed, row.newest),
            })
            .collect();
        let mut text = format!("update: {} ({shown})\n", named.join("; "));
        // `Update all` says where it has got to, on a line of its own so that the words that a script reads in the first stay as they were.
        if let Some(batch) = &self.update.batch {
            let (at, of) = batch.place();
            text.push_str(&format!("update all: {at} of {of}\n"));
        }
        Some(text)
    }

    /// The second line of a row in the list: the versions, and on Cursio's own row the one word of its download (`downloaded`); on an
    /// agent's row whose update is followed, or has come to an end, what that says instead (`agent_update_row_says`).
    pub(super) fn update_versions_line(&self, row: &Newer) -> String {
        if let Some(said) = row.action.agent().and_then(|key| self.agent_update_row_says(key)) {
            return said;
        }
        // A jump to a newer major line says what the agent says that its own line does, where nothing of an update says anything else.
        if let Some(jump) = row.jump_words() {
            return jump;
        }
        match (row.action.agent(), self.update_inside_word(row).or_else(|| self.update_download_word())) {
            (None, Some(word)) => format!("{} \u{b7} {word}", row.versions()),
            _ => row.versions(),
        }
    }

    /// What the card says under its first line: what `detail_drawn` says (for the update from the window, what `Newer::detail_when` says of the switch for a start by itself), and where it is about
    /// Cursio alone, the one word of its download as a sentence of its own (`Downloaded.`).
    pub(super) fn update_card_detail(&self, card: &[Newer]) -> String {
        // The update from the window says where it has got to, in a sentence of its own for each step (`update_window.rs`).
        if let [one] = card
            && let Some(said) = self.update_inside_detail(one)
        {
            return said;
        }
        // Before a step is begun the card says what the button does, and where the window starts the new build by itself that says when (`Newer::detail_when`). A card that is up belongs to a window
        // whose look is on and that is this computer's (`update_rows` has nothing for any other), so the switch alone tells whether it does.
        let text = match card {
            // The file came by itself and stands whole: the button has nothing left to download, and the card does not promise it.
            [one] if one.action == Action::InWindow && !self.update_goes_by_itself() && matches!(self.update_standing(), update_check::download::Standing::Whole(_)) => {
                tr!("Update gets it ready. You restart when you choose.").to_string()
            }
            [one] => one.detail_when(self.update_goes_by_itself()),
            _ => detail_drawn(card),
        };
        // How the download of Cursio stands is said in the words that the page of the updates says it in (`Standing::said`): the download that went, came or failed, and why.
        match card {
            [one] if one.action.agent().is_none() => match self.update_standing().said(self.update.download_trust(&one.newest), &one.newest) {
                Some(said) => format!("{text} {said}."),
                None => text,
            },
            _ => text,
        }
    }

    /// Whether a sheet of the shell is over this window (the shell says so as it draws).
    pub fn update_covered(&self) -> bool {
        self.update.covered
    }

    /// A sheet of the shell came or went. Under one the card is not drawn and the list is put away (the keyboard is the sheet's); a card
    /// that was not drawn is not kept as shown, so it comes when the sheet is gone.
    pub fn set_update_covered(&mut self, covered: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.update.covered, covered) != covered {
            if covered {
                self.update.list = false;
            }
            cx.notify();
        }
    }

    /// The card that is up, if it may be drawn now: not over the overview or a sheet of the shell, and not while a pane asks the person
    /// something (it waits, and is drawn when the question is answered).
    fn update_card_now(&self, cx: &gpui_kit::App) -> Option<Vec<Newer>> {
        let card: Vec<Newer> = self.update.card.iter().filter(|row| self.update_rows().contains(row)).cloned().collect();
        if card.is_empty() || self.overview.is_some() || self.update.list || self.update.covered {
            return None;
        }
        let agents = self.agents(cx);
        (!self.board_alerts(&agents, cx).urgent()).then_some(card)
    }

    /// What the notice draws over the window, under the sheets of the shell: the list that the mark opened, or else the card. A click
    /// anywhere else shuts the list, and so does Escape.
    pub(super) fn render_update_overlay(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        self.update_question_refresh(cx);
        // A list that was open when the switch went off is gone; the keyboard it held goes back to the pane.
        if !self.update.list && self.update.focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).max(0.0);
        if self.update.list {
            let rows = self.update_rows().to_vec();
            if rows.is_empty() {
                return None;
            }
            let focus = self.update.focus.clone()?;
            // What stands at the right end of each row as its update stands: the button, or the word of how it goes (`Updating`, `Waiting`, a tick, `Open in Terminal`).
            let tails: Vec<Tail> = rows.iter().map(|row| self.update_tail(row)).collect();
            // What each row's button says, and whether it has one: an agent whose card has no verified line is told and has none. The row of the update from the window has the word of its step.
            let labels: Vec<_> = rows
                .iter()
                .zip(&tails)
                .map(|(row, tail)| {
                    let label = match self.update_choice(row) {
                        Some(choice) => choice.list_label(),
                        None => row.action.label(),
                    };
                    label.filter(|_| *tail == Tail::Button && self.agent_update_button(row.action.key()))
                })
                .collect();
            // `Update all`: from two agents that have an update line to run (Cursio's own row has its button in its row and is not one of them).
            let runnable = self.update_batch_rows(cx);
            // ONE filled action in the whole list (his A949e): `Update all` where two agents are to be updated, else the one button that there is. The buttons of the rows are quiet words: a list that
            // has the same act in every row offers it once above them.
            let going = self.update.batch.is_some() || self.update.runs.iter().any(|run| run.state.is_running());
            let filled = filled_act(runnable.len(), buttons_of(labels.iter().map(Option::is_some), &tails), going);
            let all = (filled == Filled::All).then(|| {
                probe::named(
                    card_kit::row_button("update-list-all", tr!("Update all"), widgets::Kind::Primary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if this.update.list && this.update_batch_rows(cx) == runnable {
                            this.update_all(cx);
                        }
                    })),
                    || "update-list-all".to_string(),
                )
            });
            let close = probe::named(
                controls::icon_button("update-list-close", assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_update_list(window, cx))),
                || "update-list-close".to_string(),
            );
            // The head is the title with the one quiet line of when the look was made under it (it was a line of its own under the rows, in the words the app has for an age; what is asked of whom, and how to
            // turn the look off, is said where that is set, Settings, About), and at the right the filled action where there is one (`Update all`) and the sign that puts the list away. No line runs under it:
            // the room of the rows does that.
            let title = probe::named(
                div().min_w_0().truncate().text_size(px(card_kit::TITLE)).line_height(px(card_kit::TITLE_LINE)).font_weight(crate::theme::medium()).text_color(theme.text).child(tr!("Updates available")),
                || "update-list-title".to_string(),
            );
            // Under the title: where `Update all` has got to while it goes, and else when the look was made.
            let says = match &self.update.batch {
                Some(batch) => {
                    let (at, of) = batch.place();
                    Some(tr_f!("Updating {at} of {of}", at = at, of = of))
                }
                None => self.update.looked.map(|at| tr_f!("Checked {ago}", ago = crate::elapsed::ago(update_check::now().saturating_sub(at)))),
            };
            // While `Update all` goes the line has the quiet spinner before it (a still dot where nothing moves): the head says that it goes once, here, and not again at its right end.
            let going_all = self.update.batch.is_some();
            let looked = says.map(|words| {
                probe::named(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .text_size(px(card_kit::NOTE))
                        .line_height(px(card_kit::NOTE_LINE))
                        .text_color(theme.text_faint)
                        .children(going_all.then(|| widgets::spinner(controls::ICON_SMALL, theme.text_faint, "update-list-all-spin")))
                        .child(div().min_w_0().truncate().child(SharedString::from(words))),
                    || "update-list-looked".to_string(),
                )
            });
            let head = div()
                .w_full()
                .min_h(px(controls::ICON_BUTTON + 2.0 * design::SM))
                .px(px(anatomy::PAD))
                .py(px(card_kit::PAD_Y))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .child(div().flex_1().min_w_0().flex().flex_col().child(title).children(looked))
                .children(all)
                .child(close);
            // The mark that opened it stands in the bar: the list hangs under it along the top and rises from it at the foot (`opens_from.rs`).
            let mut list = self
                .hung_from_the_bar(anatomy::frame(&theme, Tone::Floating).absolute())
                .right(px(INSET))
                .w(px(wide.min(LIST_WIDTH)))
                // What is inside is not "anywhere else".
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(probe::named(head, || "update-list-head".to_string()));
            let mut drawn: Vec<gpui_kit::AnyElement> = Vec::with_capacity(rows.len());
            for (at, row) in rows.iter().enumerate() {
                let key = row.action.key();
                // The act of a row is a quiet word (a ghost, a box only when it is pointed at), unless the row's is the one thing that the list is for. While its update goes, or
                // when it has come to an end, the word of that stands in its place (`Tail`): the row keeps its height and its words stay where they were.
                let expected = row.clone();
                let choice = self.update_choice(row);
                let press: Option<gpui_kit::AnyElement> = match tails[at] {
                    Tail::Button => labels[at].map(|label| {
                        let kind = if filled == Filled::Lone { widgets::Kind::Primary } else { widgets::Kind::Quiet };
                        probe::named(
                            card_kit::row_button(SharedString::from(format!("update-list-update-{key}")), label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                if this.update.list && let Some(index) = this.update_target(&expected, Tail::Button, choice) {
                                    this.update_press(index, window, cx);
                                }
                            })),
                            move || format!("update-list-update-{key}"),
                        )
                        .into_any_element()
                    }),
                    Tail::Going => Some(probe::named(updating_word(&theme, ("update-list-spin", at)), move || format!("update-list-going-{key}")).into_any_element()),
                    Tail::Waiting => Some(probe::named(card_kit::tail_word(&theme, tr!("Waiting")), move || format!("update-list-waiting-{key}")).into_any_element()),
                    Tail::Done => Some(probe::named(div().flex_none().child(glyph(assets::CHECK, controls::ICON, theme.ok)), move || format!("update-list-done-{key}")).into_any_element()),
                    Tail::Terminal => Some(
                        probe::named(
                            card_kit::row_button(SharedString::from(format!("update-list-terminal-{key}")), tr!("Open in Terminal"), widgets::Kind::Quiet, theme).on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    if this.update.list && let Some(index) = this.update_target(&expected, Tail::Terminal, choice) {
                                        this.update_terminal_press(index, window, cx);
                                    }
                                },
                            )),
                            move || format!("update-list-terminal-{key}"),
                        )
                        .into_any_element(),
                    ),
                };
                // An agent's row has its mark, as the Agents page draws it (the tile of its logo, with no dot: nothing is said of how it stands); Cursio's own has the plate of a download.
                let lead = match row.action.agent() {
                    Some(_) => card_kit::Lead::Mark(crate::welcome_ui::agent_tile(theme, &row.name, card_kit::TILE, None).into_any_element()),
                    None => card_kit::Lead::Tile(assets::ARROW_DOWN, theme.text_dim),
                };
                // Mark, name, and under the name what it is behind: `2.1.295 → 2.1.322` as tabular figures in the faint ink, at every width, so that the name carries the weight of the row and is never
                // cut to make room for the versions. The words of an update that is followed (`The version could not be read: it ended with an error`) are all that the person is to read, the reason
                // after the colon too: they stand there instead, in the ink of words, and wrap. Cursio's own row says the one word of its download after its versions.
                let said = row.action.agent().is_some_and(|key| self.agent_update_row_says(key).is_some()) || row.jump_words().is_some();
                let kit = card_kit::Row::new(lead, row.name.clone()).parts(format!("update-list-{key}")).note(self.update_versions_line(row));
                // The versions stand on the name's line where both fit it and under it where they do not (`note_beside`); the sentences of an update that is followed wrap, so they stay under the name.
                // What an update that ran here came to is in the ink of its word: `ok`, `warn` or `danger` (words take these, the dots' tokens are for dots).
                let kit = if said {
                    match row.action.agent().and_then(|agent| self.agent_update_ink(agent, &theme)) {
                        Some(ink) => kit.note_ink(ink),
                        None => kit,
                    }
                } else {
                    kit.note_ink(theme.text_faint).note_tabular().note_beside()
                };
                // No button: the word that says why stands in its place, in the same line (his A1013d), where the row said nothing and left a person to guess.
                let kit = match (press, why_no_button(&row.action)) {
                    // A row that sends the person to a Terminal has its button on the name's line and its reason under both, across the whole width: beside the reason it had a third of the list.
                    (Some(press), _) if tails[at] == Tail::Terminal => kit.title_tail(press),
                    (Some(press), _) => kit.tail(press),
                    (None, Some(why)) => kit.tail(probe::named(card_kit::tail_word(&theme, why), move || format!("update-list-why-{key}"))),
                    (None, None) => kit,
                };
                // Where a pane of the agent runs that was started before the update, one dim line says that it keeps the old version until it restarts.
                let built = kit.build(&theme);
                let built = match row.action.agent().and_then(|agent| self.agent_update_sessions_line(agent, cx)) {
                    Some(line) => div().w_full().flex().flex_col().child(built).child(probe::named(
                        div()
                            .w_full()
                            .pl(px(card_kit::TILE + card_kit::GAP))
                            .pb(px(card_kit::PAD_Y))
                            .mt(px(-card_kit::PAD_Y))
                            .text_size(px(card_kit::NOTE))
                            .line_height(px(card_kit::NOTE_LINE))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(line)),
                        move || format!("update-list-sessions-{key}"),
                    )),
                    None => built,
                };
                drawn.push(probe::named(div().w_full().px(px(anatomy::PAD)).child(built), move || format!("update-list-row-{key}")).into_any_element());
            }
            // A hairline of the quiet rim tone between two rows, inset to the room of the card's words, and none under the head or after the last row.
            list = list.children(card_kit::between(drawn, |at| {
                let key = rows[at].action.key();
                probe::named(card_kit::hairline(&theme, Tone::Floating, anatomy::PAD), move || format!("update-list-rule-{key}")).into_any_element()
            }));
            let close = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_update_list(window, cx));
            let close_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_update_list(window, cx));
            return Some(
                div()
                    .id("update-list-layer")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            this.close_update_list(window, cx);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, close)
                    .on_mouse_down(MouseButton::Right, close_again)
                    .child(controls::mount(probe::named(list, || "update-list".to_string()), "update-list"))
                    .into_any_element(),
            );
        }
        // A Cursio that runs from a disk image says so first: it cannot update itself from there, and what is new or newer waits until it is where it belongs.
        if self.update.image.is_some() {
            return self.render_image_launch(size, window, cx);
        }
        // What is new comes before a newer version: it is about what just happened, and the update card is not drawn (and not kept as shown)
        // while it is up.
        if self.update.whats_new.is_some() {
            return self.render_whats_new(size, window, cx);
        }
        // The question about a default key that moved is about the same thing as what is new: what the version that was just started did. It comes after it, one card at a time (`moved_keys.rs`).
        if !self.update.moved_keys.due.is_empty() {
            return self.render_moved_keys(size, window, cx);
        }
        let card = self.update_card_now(cx)?;
        // The card is drawn for the first time now: what it speaks of is kept as shown once the frame is done.
        if card.iter().any(|row| !shown_before(&self.update.record, row)) {
            let shown = card.clone();
            cx.defer_in(window, move |this, _, _| {
                let visible: Vec<_> = shown.into_iter().filter(|row| this.update_rows().contains(row)).collect();
                this.update.mark_shown(&visible);
            });
        }
        // The card of the update from the window asks as far as that has got (`update_window.rs`): `Update`, nothing while a step goes on, `Restart to update`, or the two buttons that ask
        // about the panes (`Not now` is the first button then, and puts the card away as `Later` does).
        let choice = match card.as_slice() {
            [one] => self.update_choice(one),
            _ => None,
        };
        // `Update when idle`: where the new build is there and the panes can stay, the person may ask for the start to wait until nothing is left that it would cut: no agent at work or asking them something,
        // and none of what only the windows hold (`update_held`: a program that runs in a Terminal of a window that holds its panes itself, text that was changed in a file and not saved, words that a
        // dictation kept), which `Restart to update` would ask about instead. While it waits the card says what for (`update_wait_words`), and `Cancel` takes the place of `Later`, as a card that was put
        // away would leave a wait that nothing shows. With nothing to wait for (`Restart to update` is the same thing then) the button is not offered. The question is asked at every frame that the card is
        // drawn, so it reads only what the window already knows (no look at a program's processes), and the windows' part of it only where no agent holds the start.
        let restart = matches!(choice, Some(super::update_window::Choice::Restart | super::update_window::Choice::Anyway));
        let waiting = restart && self.update.when_idle.is_some();
        let agents = if restart { self.update_agents_busy(cx) } else { super::update_window::Busy::default() };
        let idle_offer = card.first().cloned();
        let idle_button = (restart && !waiting && (!agents.idle() || self.update_held(cx).any())).then(|| {
            probe::named(
                widgets::button("update-card-idle", tr!("Update when idle"), widgets::Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(expected) = &idle_offer && this.update_card_target(expected, choice, cx).is_some() {
                        this.update_restart_when_idle(cx);
                    }
                })),
                || "update-card-idle".to_string(),
            )
        });
        let later = if waiting {
            probe::named(
                widgets::button("update-card-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.update_idle_cancel(cx);
                })),
                || "update-card-cancel".to_string(),
            )
        } else {
            probe::named(
                widgets::button("update-card-later", choice.map_or(tr!("Later"), |choice| choice.put_away()), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.update_later(cx);
                })),
                || "update-card-later".to_string(),
            )
        };
        // One thing has its own button (an agent whose card has no line has none), several have `Review`, which opens the list. It is the one filled action of the card (his A949e): `Later`
        // is a quiet word beside it.
        let second = match card.as_slice() {
            [one] if choice == Some(super::update_window::Choice::EndPanes) => {
                let expected = one.clone();
                let end = widgets::button("update-card-update", tr!("Update and end the panes"), widgets::Kind::Primary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if this.update_card_target(&expected, choice, cx).is_some() {
                            this.update_inside_leave(true, cx);
                        }
                    }));
                Some(probe::named(end, || "update-card-update".to_string()))
            }
            [one] => choice.map_or_else(|| one.action.label(), |choice| choice.label()).map(|label| {
                let expected = one.clone();
                probe::named(
                    widgets::button("update-card-update", label, widgets::Kind::Primary, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if let Some(at) = this.update_card_target(&expected, choice, cx) {
                                this.update_press(at, window, cx);
                            }
                        },
                    )),
                    || "update-card-update".to_string(),
                )
            }),
            _ => Some(probe::named(
                widgets::button("update-card-review", tr!("Review"), widgets::Kind::Primary, theme).on_click(cx.listener(
                    |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.toggle_update_list(window, cx);
                    },
                )),
                || "update-card-review".to_string(),
            )),
        };
        // An update that stopped on the way to the file has a second way: the page of the release, where the file is taken by hand (`Failure::by_hand_helps`). It stands between `Later` and the filled
        // `Update`, so that the one filled action of the card is still the one that tries again.
        let by_hand_button = match card.as_slice() {
            [one] if self.update.inside_of(one).is_some_and(|inside| inside.offers_by_hand()) => Some(probe::named(
                widgets::button("update-card-by-hand", tr!("Open download page"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.update_by_hand(cx);
                })),
                || "update-card-by-hand".to_string(),
            )),
            _ => None,
        };
        // `Not now` and `Update and end the panes` do not fit one row of a card 320 wide (the window test measured 307 points for 288): the first stands over the second, both at the right. Three
        // buttons (`Later`, `Update when idle` and `Restart to update`, or `Later`, `Open download page` and `Update`) are wider still, and stand the same way.
        let stacked = choice == Some(super::update_window::Choice::EndPanes) || idle_button.is_some() || by_hand_button.is_some();
        let buttons: Vec<gpui_kit::AnyElement> = std::iter::once(later.into_any_element())
            .chain(idle_button.map(|button| button.into_any_element()))
            .chain(by_hand_button.map(|button| button.into_any_element()))
            .chain(second.map(|button| button.into_any_element()))
            .collect();
        let foot = if stacked { anatomy::foot_column(buttons) } else { anatomy::foot(buttons) };
        let mut lines = vec![anatomy::sub(theme.text_dim).child(SharedString::from(self.update_card_detail(&card)))];
        if waiting {
            lines.push(anatomy::sub(theme.text_dim).child(SharedString::from(self.update_wait_words(agents, cx))));
        }
        lines.extend(self.update_inside_note(&card).map(|note| anatomy::sub(theme.text_faint).child(SharedString::from(note))));
        Some(controls::mount(
            probe::named(
                self.hung_from_the_bar(anatomy::frame(&theme, Tone::Floating).absolute())
                    .right(px(INSET))
                    .w(px(wide.min(CARD_WIDTH)))
                    .p(px(anatomy::PAD))
                    .gap(px(anatomy::GAP))
                    // A press on the card is not a press on the pane under it.
                    .occlude()
                    .child(anatomy::head(&theme, self.update_card_headline(&card), lines))
                    .child(foot),
                || "update-card".to_string(),
            ),
            "update-card",
        ))
    }

    /// Whether an agent is at work in a pane of this window: a Thread with a turn running, or a terminal whose agent says it works.
    pub(super) fn any_agent_working(&self, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && (terminal.chat().is_some_and(|log| log.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working))
        })
    }
}

/// The list and the card in the one language of a block (his A949e): one filled action, inset hairlines, a row that is one line where its name, versions and button fit one (his A1013d), and the look's age in the head.
#[cfg(all(test, feature = "offscreen"))]
mod language_tests;

/// The list as lines and not a wall (his A1013d, `pack_cards_text_walls_1119`): one line to a row where it fits, why a row has no button, the look's age in the head.
#[cfg(all(test, feature = "offscreen"))]
mod one_line_tests;

/// What the card of the update from the window says before any step is begun: when the window starts the new build by itself where the switch is on, and that nothing restarts until the person says so where it is off.
#[cfg(all(test, feature = "offscreen"))]
mod card_switch_tests;

/// The way in to the updates (the mark in the foot of the list, the bar or the first head, and the list it opens) while a look is out, fails and mends, the list is put away and brought back, the
/// Projects chip is turned and an open list loses its last row.
#[cfg(all(test, feature = "offscreen"))]
mod entry_tests;

#[cfg(test)]
mod room_tests {
    use super::*;

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_sidebar_list_follows_the_last_offer_in_a_narrow_window(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::popover_kit::click;
        use crate::workspace::update_rows_tests::{boxes, drawn, look, open, record};
        use gpui_kit::AppContext as _;
        let (_guard, handle, workspace, _) = open(cx, 720.0, "side-offer", record("", vec![look("claude", "2.1.2", "2.1.9")]), true);
        assert!(drawn(&boxes(cx, handle), "side-agent-update-claude"));
        click(cx, handle, "", "side-update-list");
        assert!(drawn(&boxes(cx, handle), "update-list-row-claude"));
        workspace.update(cx, |ws, cx| ws.update_learn(record("", vec![look("claude", "2.1.9", "2.1.9")]), false, cx));
        let after = boxes(cx, handle);
        assert!(!drawn(&after, "side-agent-update-claude") && !drawn(&after, "update-list"));
    }

    #[test]
    fn an_install_during_a_pass_keeps_its_version_and_the_next_offer() {
        use update_check::agents::AgentLook;
        let look = |installed: &str, newest: &str| AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() };
        let mut asked = [look("2.1.1", "2.1.4")];
        preserve_installs(&[look("2.1.1", "2.1.2")], &[look("2.1.2", "2.1.2")], &mut asked);
        assert_eq!(asked, [look("2.1.2", "2.1.4")]);
        let mut next = [look("2.1.4", "2.1.4")];
        preserve_installs(&asked, &asked, &mut next);
        assert_eq!(next[0].installed, "2.1.4");
    }

    #[test]
    fn duplicate_observations_leave_one_action_and_none_after_install() {
        use update_check::agents::AgentLook;
        let agent = AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() };
        let mut record = Record { agents: vec![agent.clone(), agent], ..Record::default() };
        assert_eq!(agent_rows(&record).len(), 1);
        for agent in &mut record.agents {
            agent.installed.clone_from(&agent.newest);
        }
        assert!(agent_rows(&record).is_empty());
    }

    /// MENDED to the new fact (design62_blocks_cards_look, his A949e): the versions no longer stand beside a short name in a full list (`versions_beside` is gone: they stand under the
    /// name at every width, so a name is never cut for them either, which is what the old pin was for); what is pinned here instead is the other half of the block's rule, that the list
    /// has ONE filled action and says which. The rows are pinned in `update_notice/language_tests.rs`.
    #[test]
    fn the_list_fills_one_act_update_all_for_two_agents_the_one_button_for_one_and_none_for_the_rest() {
        assert_eq!(filled_act(2, 2, false), Filled::All, "two agents to update: the act is once, above the rows");
        assert_eq!(filled_act(3, 4, false), Filled::All, "Cursio's own row has its button in its row and is not one of them");
        assert_eq!(filled_act(1, 1, false), Filled::Lone, "one agent and nothing else: its button is the one thing the list is for");
        assert_eq!(filled_act(0, 1, false), Filled::Lone, "Cursio's own row alone: its button is the one thing the list is for");
        assert_eq!(filled_act(1, 2, false), Filled::Nothing, "an agent and Cursio: two buttons and no `Update all`, so all of them are quiet words");
        assert_eq!(filled_act(0, 0, false), Filled::Nothing, "rows that are told and have nothing to press have no filled act");
    }

    /// A row that asks for the Terminal has a button, so the one that is left beside it is not THE one: at the end of `Update all` with a failure in it Cursio's own `Update` stays a quiet word, and
    /// the line of what failed is what the eye goes to.
    #[test]
    fn a_row_that_asks_for_the_terminal_is_a_button_of_the_list_and_the_lone_button_beside_it_is_not_filled() {
        let tails = [Tail::Button, Tail::Done, Tail::Terminal, Tail::Button];
        assert_eq!(buttons_of([true, false, false, false].into_iter(), &tails), 2, "Cursio's Update and the row that opens the Terminal");
        assert_eq!(filled_act(0, buttons_of([true, false, false, false].into_iter(), &tails), false), Filled::Nothing, "two buttons and no way to say which is the one");
        assert_eq!(buttons_of([true, false].into_iter(), &[Tail::Button, Tail::Done]), 1, "a row that is done has no button");
        assert_eq!(filled_act(0, buttons_of([true, false].into_iter(), &[Tail::Button, Tail::Done]), false), Filled::Lone, "and then the one button is the one");
        assert_eq!(buttons_of([false, false].into_iter(), &[Tail::Going, Tail::Waiting]), 0, "a row that goes or waits has none");
    }

    /// While an update goes the list has no filled act, whatever its rows would offer: `Update all` is not there to press (it would do nothing) and the lone button of Cursio's own row is quiet.
    #[test]
    fn no_act_of_the_list_is_filled_while_an_update_goes() {
        assert_eq!(filled_act(2, 2, true), Filled::Nothing, "Update all is not offered while the rows go");
        assert_eq!(filled_act(3, 4, true), Filled::Nothing, "nor with Cursio's own row beside them");
        assert_eq!(filled_act(1, 1, true), Filled::Nothing, "and the one button that is left is not the one the eye goes to");
        assert_eq!(filled_act(0, 1, true), Filled::Nothing, "Cursio's own button, while an agent updates, is a quiet word");
    }

    /// fix390, A791: the word of the mark gives way to the dot where the room that is left for the bar's right side with the word would not hold the menu's button, which is over the head
    /// of the card by then (the way to put the card of Files away lay under the green dot of `4 updates`).
    #[test]
    fn the_mark_is_the_dot_alone_where_the_word_would_leave_the_menu_button_no_room_over_the_head() {
        assert!(!dot_over_a_head(0, -100.0), "no mark, no dot");
        assert!(dot_over_a_head(1, MENU_KEEPS - 1.0) && dot_over_a_head(4, -30.0));
        assert!(!dot_over_a_head(4, MENU_KEEPS) && !dot_over_a_head(1, 300.0), "where the menu's button has its room the word stays");
        // The dot is narrower than the word of one thing and of several, and says the same for any count.
        assert!(mark_room_of(1, Shown::Dot) < mark_room_of(1, Shown::Word) && mark_room_of(4, Shown::Word) > mark_room_of(1, Shown::Word));
        assert_eq!(mark_room_of(4, Shown::Dot), mark_room_of(1, Shown::Dot));
        assert_eq!(mark_room_of(0, Shown::Word), 0.0);
        // A narrow window is the one mark alone, in the room the dot had, and a wide one has the word.
        assert_eq!(mark_room(2, 360.0), mark_room_of(2, Shown::Dot));
        assert_eq!(mark_room(2, 1440.0), mark_room_of(2, Shown::Word));
    }

    /// What the chip asks of the bar is a mark for each thing, three at the most (one fewer where the count has the sign of an update before it), and the words after them; it asks more for each mark and never
    /// less for a longer count, and nothing for no thing. MENDED to the new fact: the form with the count alone draws one mark fewer (the first thing keeps its own), so "each of the first three things has a
    /// mark of its own" is asked as "a thing asks more room exactly when it has a mark more".
    /// (The sizes themselves are no pin: the chip's pictures say how it looks.)
    #[test]
    fn the_chip_draws_three_marks_at_the_most_and_asks_the_room_of_what_it_draws() {
        assert_eq!((chip_width(0, Shown::Word), chip_width(0, Shown::Count), chip_width(0, Shown::Dot), marks_drawn(0, Shown::Word)), (0.0, 0.0, 0.0, 0));
        assert_eq!((marks_drawn(1, Shown::Word), marks_drawn(3, Shown::Word), marks_drawn(4, Shown::Word), marks_drawn(40, Shown::Word)), (1, 3, 3, 3));
        assert_eq!((marks_drawn(0, Shown::Count), marks_drawn(1, Shown::Count), marks_drawn(2, Shown::Count), marks_drawn(3, Shown::Count), marks_drawn(40, Shown::Count)), (0, 1, 1, 2, 2));
        for shown in [Shown::Word, Shown::Count] {
            let widths: Vec<f32> = (1..=12).map(|count| chip_width(count, shown)).collect();
            let last = (1..=12).find(|count| marks_drawn(*count, shown) == marks_drawn(usize::MAX, shown)).expect("a count that has every mark there is");
            assert!(widths.windows(2).all(|pair| pair[0] <= pair[1]), "{shown:?}: a thing more is never less room: {widths:?}");
            for count in 2..=9 {
                let more_room = widths[count - 1] > widths[count - 2] + 0.01;
                assert_eq!(more_room, marks_drawn(count, shown) > marks_drawn(count - 1, shown), "{shown:?}: the {count}th thing asks more room when it has a mark: {widths:?}");
            }
            // Past the last mark none is drawn, and the count is the only thing that grows: by a digit at the most, from nine to ten.
            assert!(widths[8] - widths[last - 1] < 0.01, "{shown:?}: from the last mark to the ninth thing the chip is as wide as it was: {widths:?}");
            assert!(widths[9] - widths[8] < 10.0, "{shown:?}: a count of two digits takes one digit more: {widths:?}");
        }
        assert!(chip_width(2, Shown::Count) < chip_width(2, Shown::Word), "the count alone asks less of its room than the word and the count");
        assert_eq!(chip_width(2, Shown::Dot), crate::design::rhythm::CONTROL, "the narrowest form is a button of the bar's own size");
        assert_eq!(mark_room_of(3, Shown::Word), chip_width(3, Shown::Word) + controls::SM);
        assert_eq!(mark_room_of(3, Shown::Dot), MARK_DOT_ROOM);
    }

    /// The narrowest form is the first thing's own mark and no bare dot (his A1650: the icons of the agents' updates were gone from a foot at its least): one mark for any number of things that are newer,
    /// in the button of the bar's size, and in every column from the least to the most, with the Board's count by the funnel or without it, the form that the foot picks draws a mark and leaves the
    /// funnel, the menu and the plus the room they keep. No size is pinned here: what is held is that a mark is drawn and that nothing in the foot is pushed out of its column for it.
    #[test]
    fn the_narrowest_form_is_the_first_things_mark_and_the_foot_draws_a_mark_in_every_column_inside_it() {
        assert_eq!((marks_drawn(0, Shown::Dot), marks_drawn(1, Shown::Dot), marks_drawn(3, Shown::Dot), marks_drawn(40, Shown::Dot)), (0, 1, 1, 1));
        for board_count in [false, true] {
            let kept = FOOT_KEEPS + if board_count { crate::workspace::sidebar::FUNNEL_COUNT_ROOM } else { 0.0 };
            for count in 1..=12 {
                for column in (200..=380).step_by(5).map(|column| column as f32) {
                    let shown = foot_shown(count, column, board_count);
                    assert!(marks_drawn(count, shown) >= 1, "{count} newer in a column of {column} (the count by the funnel: {board_count}): the foot draws the mark of the first thing at the least, not {shown:?} with none");
                    assert!(chip_width(count, shown) + kept <= column + 0.01, "{count} newer in a column of {column} (the count by the funnel: {board_count}): the {shown:?} form is inside the column and leaves the rest of the foot its room");
                }
            }
        }
    }

    /// The count alone has the sign of an update before it and, from the second thing on, no room more than it had: the sign has a room of its own in the words' box, and the chip that has it is no wider than the
    /// chip of the marks and the count was (the foot of the usual column has no room to spare, so the sign takes the last mark's). The forms with the word or with no marks have no sign.
    #[test]
    fn the_count_alone_has_the_sign_of_an_update_in_the_room_of_the_last_mark() {
        let count_room = |count: usize| crate::rail::words_width(&count.to_string(), f64::from(TAIL_SIZE)).ceil() as f32;
        for count in [1usize, 2, 3, 4, 8, 9] {
            assert!(tail_room(count, Shown::Count) >= SIGN_SIZE + SIGN_GAP + count_room(count), "{count}: the sign and the count each have room");
        }
        for count in [2usize, 3, 4, 8, 9] {
            let before = CHIP_PAD + MARK_SIZE + (count.min(MOST_MARKS) - 1) as f32 * MARK_STEP + controls::SM + count_room(count) + CHIP_PAD;
            assert!(chip_width(count, Shown::Count) <= before + 0.01, "{count}: no wider than the chip of the marks and the count: {} against {before}", chip_width(count, Shown::Count));
        }
        assert_eq!(tail_room(8, Shown::Word), crate::rail::words_width(&tail_text(8, Shown::Word), f64::from(TAIL_SIZE)).ceil() as f32, "the word has no sign in its room");
    }

    /// The words after the marks: `Update (3)`, for one thing too (the chip reads the same as it grows), or the count alone where the room is short.
    #[test]
    fn the_words_after_the_marks_are_the_word_and_the_count_or_the_count_alone() {
        for count in [1usize, 2, 3, 9, 10, 40] {
            assert_eq!(tail_text(count, Shown::Word), format!("Update ({count})"));
            assert_eq!(tail_text(count, Shown::Count), count.to_string());
            assert_eq!(tail_text(count, Shown::Dot), "");
        }
        assert_ne!(tail_text(1, Shown::Word), mark_word(1), "the screen reader is told `Update` and the chip draws what it counts");
    }

    /// The tip of the chip has a line for each thing, named and with both versions, and a build that is named by its day is told by the day; none is longer than a line of a tip.
    /// MENDED to the new fact (b4956): a chip that has no word of its own begins its tip with the word (`a_chip_with_no_word_begins_its_tip_with_the_word_a_chip_with_the_word_does_not`), so this asks for the tip of the
    /// chip that has the word, whose lines are the things' own and nothing more.
    #[test]
    fn a_line_of_the_tip_is_the_name_and_the_two_versions_and_a_build_of_a_day_is_told_by_the_day() {
        let row = |name: &str, installed: &str, newest: &str, action: Action| Newer { name: name.into(), installed: installed.into(), newest: newest.into(), action };
        let rows = [
            row("Claude Code", "2.1.0", "2.2.0", Action::RunLine { key: "claude", line: "claude update" }),
            row("Cursor Agent", "2026.11.05-86047df", "2026.11.13-eacade1", Action::RunLine { key: "cursor", line: "cursor-agent update" }),
            row("Cursio", "0.1.0-alpha.1", "0.1.0-alpha.2", Action::OpenPage("https://example.test".into())),
        ];
        let lines: Vec<String> = mark_tip_rows(&rows, Shown::Word).iter().map(|(line, _)| line.to_string()).collect();
        assert_eq!(lines, ["Claude Code 2.1.0 \u{2192} 2.2.0", "Cursor Agent 2026.11.05 \u{2192} 2026.11.13", "Cursio 0.1.0-alpha.1 \u{2192} 0.1.0-alpha.2"]);
        assert!(lines.iter().all(|line| line.chars().count() <= widgets::TIP_LINE_CHARS), "{lines:?}");
    }

    /// A chip that has no word of its own (the count alone, the dot) begins its tip with the word that the chip says where it has the room, and the lines under it are the same; a chip with the word adds nothing.
    #[test]
    fn a_chip_with_no_word_begins_its_tip_with_the_word_a_chip_with_the_word_does_not() {
        let row = |name: &str| Newer { name: name.into(), installed: "1.0.0".into(), newest: "1.1.0".into(), action: Action::OpenPage("https://example.test".into()) };
        let rows = [row("One"), row("Two")];
        let words = |shown: Shown| mark_tip_rows(&rows, shown).iter().map(|(line, _)| line.to_string()).collect::<Vec<String>>();
        let with_word = words(Shown::Word);
        assert_eq!(with_word.len(), rows.len(), "{with_word:?}");
        for shown in [Shown::Count, Shown::Dot] {
            let lines = words(shown);
            assert_eq!(lines[0], tail_text(rows.len(), Shown::Word), "{shown:?}: the first line is the word of the chip");
            assert_eq!(lines[1..], with_word[..], "{shown:?}: and the lines under it are the things' own");
        }
    }
}
