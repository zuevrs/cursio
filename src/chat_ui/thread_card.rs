//! The one card of the Thread: what the card of the files that a turn changed, the queue of messages that wait, the plan and the questions
//! (`build315_thread_cards_one_style`, his A914a and A914b: «чтобы все были качественно проработаны в едином стиле», with Cursor's `12 Files Changed`
//! card as the picture) all draw their frame, their head, their rows and their foot from. Before it each of them had a frame, a pitch and a size of
//! words of its own: a changes card of a card's corner over rows of 28 with the words at 14, 11 and 12, a queue of a panel's corner over rows of 28 with the words at 11,
//! a plan of a panel's corner with a head at 11 and rows at 12, an ask card with rows of 32.
//!
//! A card is a column of PARTS, each made here and put in the order it is asked for:
//!
//! - the FRAME (`Seat::frame`): one corner of the ladder, one fill, one edge, the seat's room all round (`Measures::room`), and nothing else. There are three seats, because
//!   there are three places a card stands: `Seat::Thread`, among the rows of the Thread, is the box of the user's own words (`Form::Card`, `card_ground`,
//!   `user_box::edge`); `Seat::Field`, the card that a chip under the field opens (the queue, the plan), is the field's own surface (`design::block_fill`, `design::block_edge`: the panel of
//!   the Glass and the form's pocket in every other look), so a card that
//!   sits on the field is of the field's family in its fill and its edge, and of the Thread's cards in its corner: EVERY card of the Thread is a `Form::Card`, in the rows, at the end
//!   of an answer and over the field alike (ask, failed turn, queue, plan, helpers), so the Thread has one corner; `Seat::Turn`, at the end of an answer, is Cursor's own card of the files
//!   that the turn changed: quieter than the box of the user's words, and measured by its own `Measures` (`TURN_MEASURES`). The seats share everything under the frame.
//! - the HEAD (`Head`): the card's name in the quiet ink at the size of a row, what is counted beside it, and at the right the card's own quiet words
//!   (`action`).
//! - the ROWS (`Row`): a mark, the name (with its folder before it, cut by `graphemes` from the left, never in the name), the figures at the right
//!   edge in the mono font so that they stand in one column, and the ways that show while the pointer or the keyboard is on the row. A row is
//!   `ROW` high, the box of a row of a tool, so the card keeps the pitch of the Thread's own lines.
//! - the FOOT (`Foot`): the row that opens the rest in place (`Show 8 more`, with the glide of `ThreadCard::glide` where motion is wanted and none where
//!   it is not) and the card's own quiet words at the right, the main one last.
//!
//! Every number is the Thread's own (`THREAD_ROW`, `THREAD_META`, `rich::TOOL_BOX`, the S scale and the ladder of `design`; the card of `Seat::Turn` has Cursor's, which
//! `Measures` holds) and every colour comes
//! from the `Theme`: the figures are words, so they are `ok` and `danger` fitted to the card's ground (`legible_on`), never the dots' tokens.
//! `tests/thread_cards.rs` pins how they hang together. The key that does what a row does is a cap (`key_hint`), the one the ask rows draw
//! their letter with, and it is a row's mark (`Row::sign`) where a row has a key.

use super::rich::{TOOL_BOX, TOOL_LINE};
use super::*;
use crate::controls;
use crate::design::{Form, Shaped};

/// The height of a row, of the head and of the foot: the box of a row of a tool (`rich::TOOL_BOX`, 26), so that the lines of a card keep the pitch of the
/// Thread's own and the card is as tall as its lines say.
pub(super) const ROW: f32 = TOOL_BOX;
/// The line that the words of a row stand on: the line of a row of a tool (`rich::TOOL_LINE`, 24), the box less a point above and below.
pub(super) const LINE: f32 = TOOL_LINE;
/// The room all round, between the frame and the parts: with `SIDE` it puts the first mark and the last word of a row `S3` (12) from the edge of the card.
pub(super) const ROOM: f32 = S1;
/// The room inside a row, between its edge and what it holds: the wash of a row that is pointed at is a rounded box that stands `ROOM` in from the frame.
pub(super) const SIDE: f32 = S2;
/// The room between the parts of a row.
pub(super) const GAP: f32 = S2;
/// The room between the figures of a row, between a word and the next of the quiet words at the right, and between a row's ways.
pub(super) const CLOSE: f32 = S1;
/// How wide the mark of a row is: an icon of the window (`controls::ICON`, 16).
pub(super) const SIGN: f32 = controls::ICON;
/// The size of the name of a row and of the title of a head: a row of a tool's (`THREAD_ROW`).
pub(super) const NAME: f32 = THREAD_ROW;
/// The size of the figures of a row and of its ways: the small words of a row of a tool (`THREAD_META`).
pub(super) const FIGURE: f32 = THREAD_META;
/// The move of the rest of a card that opens in place: the drawer's (`widgets::Tempo::DRAWER`), the same that a tool card opens with.
pub(super) const EASE: widgets::Tempo = widgets::Tempo::DRAWER;
/// How many letters of a folder stand before the name of a file, at most (`folder_cut`).
pub(super) const FOLDER_MOST: usize = 24;
/// The least room that the row that shows more is given in the foot, which is what its mark and `Show 99 more` take: where the card's own quiet words would leave it less,
/// they go under it (still at the right) and the row keeps its words whole.
pub(super) const MORE_MIN: f32 = 120.0;

/// Where a card stands, which is what its frame is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seat {
    /// Among the rows of the Thread: the box of what the user said, and the cards that answer it (the plan, a question that was answered, the brief of a helper).
    Thread,
    /// Over the field, the card that a chip under it opens (what waits for the agent, the plan of its work): the field's own surface, in the family of the box it stands over.
    Field,
    /// At the end of an answer: the card of the files that the turn changed, which is Cursor's own (its `Files Changed` card): quieter than
    /// the box of the user's words, which is one of the two things a person reads first. Its measures are Cursor's (`Measures`), its fill is the pane's own tone with a hair of the
    /// text over it, and its rows are 28 high in the quiet ink.
    Turn,
}

/// What a seat's parts are measured by: what the frame leaves round them, how tall a row and the head are, the size of the words and the room between the parts. Every seat but `Turn` has
/// the Thread's own (the consts of this file: the lines of a card keep the pitch of the Thread's lines); `Turn` has Cursor's, which are the ones of a card that is read at a glance
/// under an answer and not looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Measures {
    /// The room between the frame and the parts, at the sides and under them.
    pub room: f32,
    /// The room over the head: none where the head is a row of its own that starts at the frame's top edge.
    pub top: f32,
    /// The room inside a row and inside the head, between the edge and what it holds.
    pub side: f32,
    /// The room between the parts of a row.
    pub gap: f32,
    /// How tall a row is.
    pub row: f32,
    /// The line that the words of a row stand on.
    pub line: f32,
    /// How wide the box of a row's mark is.
    pub sign: f32,
    /// The size of the name of a row and of the title of the head.
    pub name: f32,
    /// The size of the figures and of the ways of a row.
    pub figure: f32,
    /// How tall the head is.
    pub head: f32,
    /// The room between the head and the first row; a negative one is how far the first row starts inside the head's box.
    pub under_head: f32,
    /// The room between the pieces of the figures (`+3`, `-2`).
    pub apart: f32,
    /// The figures are set in the window's own face, in figures of one width, and not in the mono face: a card that is read, not a column of a table.
    pub plain_figures: bool,
    /// The rows are in the quiet ink, and the hover and a state lift one of them: a card where every row is a thing of the same weight.
    pub quiet_rows: bool,
    /// What a row has for ways is drawn over the end of its name while the pointer is on it, and takes no room at rest.
    pub ways_over: bool,
}

/// The measures of the Thread's cards (every seat but `Turn`).
const THREAD_MEASURES: Measures = Measures {
    room: ROOM,
    top: ROOM,
    side: SIDE,
    gap: GAP,
    row: ROW,
    line: LINE,
    sign: SIGN,
    name: NAME,
    figure: FIGURE,
    head: ROW,
    under_head: 0.0,
    apart: CLOSE,
    plain_figures: false,
    quiet_rows: false,
    ways_over: false,
};

/// Cursor's own measures for the card at the end of an answer (`m02655 Root`, `m02643 Header`, `m02657 Rows`, `m02656 Row` of its glass build): a head of 36 that starts at the card's top
/// edge with its words 12 from the side, rows of 28 (4 over and under a line of 20) in a box that is 6 from the sides and the bottom and whose first row starts 2 inside the head's box (his picture 01 measures it 34 from the card's top edge, not 40), 4 between a row's mark and
/// its name, 13 point words, and figures 8 apart in the window's own face.
const TURN_MEASURES: Measures = Measures {
    room: 6.0,
    top: 0.0,
    side: 6.0,
    gap: 4.0,
    row: 28.0,
    line: 20.0,
    sign: 20.0,
    name: THREAD_META,
    figure: THREAD_META,
    head: 36.0,
    under_head: -2.0,
    apart: S2,
    plain_figures: true,
    quiet_rows: true,
    ways_over: true,
};

/// How far the pane's tone is taken towards the text for the fill of the card at the end of an answer in a dark look: 2 per cent, which is Cursor's 25 on a pane of 21 (measured in its
/// window). The box of the user's words is 7 per cent (`Tone::Card`); the files that a turn changed are what that box answers, so they are the quieter of the two.
const TURN_STEP: f32 = 0.02;

impl Seat {
    /// The measures of this seat's parts.
    pub(super) fn measures(self) -> Measures {
        match self {
            Seat::Thread | Seat::Field => THREAD_MEASURES,
            Seat::Turn => TURN_MEASURES,
        }
    }

    /// The corner: every card of the Thread is a `Card`, whichever seat it stands in. `frame` says the same form in each arm of its own `match`, so this is for the pins, which hold the
    /// frame to it.
    #[cfg(test)]
    pub(super) fn corner(self) -> f32 {
        match self {
            Seat::Thread | Seat::Turn | Seat::Field => crate::design::Form::Card.corner().points(),
        }
    }

    /// What the card is filled with: solid, except the card over the field, which is the one recipe of the blocks round the field (`design::block_fill`) and lets the desktop through on the Glass.
    pub(super) fn ground(self, theme: Theme) -> gpui_kit::Hsla {
        match self {
            Seat::Thread => card_ground(theme),
            Seat::Field => design::block_fill(&theme),
            // The pane's own tone with a hair of the text over it in a dark look; in a light one the paper, which is a step off the pane already.
            Seat::Turn if theme.appearance == crate::theme::Appearance::Dark => mix(pane(theme), theme.text, TURN_STEP),
            Seat::Turn => card_ground(theme),
        }
    }

    /// The colour of the one edge, mixed into the card's own fill (`Surface::edged` draws it inside the box, so it takes no room). Every seat has the outline of the Thread
    /// (`Theme::outline_of`, which is `design::edge_on` in a Dark look): the card at the end of an answer and the card over the field had the plain 7 per cent in a Light look too,
    /// `#efefef` round a white card on a sheet of `#f5f5f9`, 1.04 : 1, a line that the eye does not find, while the box of the user's words, the writing field under them and every
    /// block of the Thread (`code_blocks::rim`) had the line that is found (`#dfdfe0`).
    pub(super) fn edge(self, theme: Theme) -> gpui_kit::Hsla {
        match self {
            Seat::Thread => user_box::edge(&theme),
            Seat::Field => design::block_edge(&theme),
            Seat::Turn => theme.outline_of(self.ground(theme)),
        }
    }

    /// What a row of the card is lit with while the pointer is on it: the wash of the window over the card's fill as one solid colour, and on a card that lets the desktop through
    /// (`design::block_hover`) the wash itself, which stays see-through.
    pub(super) fn hover(self, theme: Theme) -> gpui_kit::Hsla {
        match self {
            Seat::Field => design::block_hover(&theme),
            Seat::Thread | Seat::Turn => design::hover_over(&theme, self.ground(theme)),
        }
    }

    /// The frame: a column as wide as its place, its corner, its fill and its edge, with the seat's room all round and what overflows cut at the corner. No
    /// shadow and no border are said after this (`look_rules`): a shadow said later replaces the edge.
    pub(super) fn frame(self, theme: Theme) -> Div {
        let m = self.measures();
        let frame = div().w_full().min_w_0().flex().flex_col().overflow_hidden().p(px(m.room)).pt(px(m.top));
        // Each arm names its form, so that the frame's corner is read at the place that draws it.
        let frame = match self {
            Seat::Thread | Seat::Turn | Seat::Field => frame.shaped(Form::Card),
        };
        frame.bg(self.ground(theme)).edged(self.edge(theme))
    }
}

/// What a press on a part does.
pub(super) type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A folder as it stands before the name of a file: the folder whole when it is short, and else its END, from a part of the path on and with an
/// ellipsis before it, so that what tells two files of one name apart (the last folders) is what stays. The cut is by whole grapheme clusters
/// (`graphemes::tail`), and the name of the file is never cut here: it is not passed in.
#[inline(never)]
pub(super) fn folder_cut(folder: &str, most: usize) -> String {
    if folder.chars().count() <= most {
        return folder.to_string();
    }
    let tail = crate::graphemes::tail(folder, most);
    // The names of a path are parted by a `/`, and on Windows by a `\` as well.
    let parts = crate::os_paths::separators();
    let begins_a_part = folder[..folder.len() - tail.len()].ends_with(parts) || tail.starts_with(parts);
    // A cut that fell inside a part of the path leaves the half of a word: that part is let go and what is left begins at the next one.
    let rest = if begins_a_part { tail } else { tail.split_once(parts).map(|(_, rest)| rest).filter(|rest| !rest.is_empty()).unwrap_or(tail) };
    // The mark that stands for what was cut is a separator of the folder's own text, and no other: a path of `\` has `\` after the ellipsis and a path of `/` has `/` (the folder of a Thread that
    // runs on another system is that system's text, whatever this one parts names with, b2922).
    let both = ['/', '\\'];
    let mark = [rest, folder].iter().find_map(|text| text.chars().find(|letter| both.contains(letter))).unwrap_or('/');
    format!("\u{2026}{mark}{}", rest.trim_start_matches(both))
}

/// The quiet word of a card that does something (`Review`, `Undo all`, `Steer`): no outline, a tone under it while the pointer is on it. The one shape of it,
/// `undo::quiet`, so that no card has a button of its own; `stop` is the name that the Tab key's stop answers to and a script presses it by.
pub(super) fn action(id: (&'static str, usize), stop: impl Into<SharedString>, label: impl Into<SharedString>, ink: gpui_kit::Hsla) -> Button {
    super::undo::quiet(id, label, ink).key_context(controls::stop_context(stop))
}

/// A quiet word that does nothing, in the box that `action` has: what a quiet word became once it was done (`Undone`).
pub(super) fn said(id: (&'static str, usize), words: &'static str, ink: gpui_kit::Hsla) -> gpui_kit::Stateful<Div> {
    div().id(id).h(px(PILL)).px(px(SIDE)).flex().items_center().text_size(px(FIGURE)).text_color(ink).child(words)
}

/// The cap that says which key does what a row does: the letter of an answer, the key of a way. It is `controls::key_cap_over` in the colours it is
/// given, which are the row's own (a letter that is picked is the card's ground on the text); the one cap of the Thread's cards, so a key reads
/// the same on every row that has one, and a row's mark where it has one (`Row::sign`).
pub(super) fn key_hint(text: impl Into<SharedString>, ink: gpui_kit::Hsla, fill: gpui_kit::Hsla) -> Div {
    controls::key_cap_over(text, ink, fill)
}

/// `+3 −2` for the right edge of a row or of a head: the words of `rows::count_pieces`, each fitted to the card's ground as a word is (`figure_ink`). A count of nothing is no piece at all.
/// They are in the mono font, so that the numbers of the rows stand in a column, on a seat that is a table of rows; on the seat of the card at the end of an answer they are in the
/// window's own face in figures of one width (`Measures::plain_figures`), as a sentence is.
#[inline(never)]
pub(super) fn figures(counts: (usize, usize), seat: Seat, theme: Theme, mono: &SharedString) -> Div {
    let m = seat.measures();
    let counted = div().flex_none().flex().gap(px(m.apart)).text_size(px(m.figure)).line_height(px(m.line));
    let counted = if m.plain_figures { counted.font_features(motion::tabular()) } else { counted.font_family(mono.clone()) };
    counted.children(rows::count_pieces(counts, theme).into_iter().map(move |(words, _)| div().text_color(figure_ink(&words, seat, theme)).child(SharedString::from(words))))
}

/// The ink of one piece of the figures: the green of what was added (`+3`) and the red of what was taken away (`-2`, `code_blocks::figure_mark`: Cursor's, as the line of work has them), moved
/// towards the text by as little as makes it read 4.5 to 1 on the card's own ground (`legible_on`). They are words, so they are never the tokens of the dots (`waiting`, `done`).
pub(super) fn figure_ink(words: &str, seat: Seat, theme: Theme) -> gpui_kit::Hsla {
    legible_on(code_blocks::figure_mark(theme, words.starts_with('+')), seat.ground(theme), theme)
}

#[inline(never)]
fn sign_slot(m: Measures, sign: AnyElement) -> AnyElement {
    div().flex_none().w(px(m.sign)).h(px(m.line)).flex().items_center().justify_center().child(sign).into_any_element()
}

/// A row of a card.
pub(super) struct Row {
    id: (&'static str, usize),
    sign: Option<AnyElement>,
    folder: Option<String>,
    name: SharedString,
    quiet: bool,
    wraps: bool,
    medium: bool,
    lit: bool,
    figures: Option<AnyElement>,
    shown: Vec<AnyElement>,
    ways: Vec<AnyElement>,
    kept_by: Option<FocusHandle>,
    press: Option<Press>,
    stop: Option<(FocusHandle, SharedString)>,
    marks: Vec<String>,
    name_mark: Option<String>,
    under: Option<AnyElement>,
    whole: Vec<String>,
    over: Vec<AnyElement>,
    faint: bool,
    path: Option<String>,
}

impl Row {
    /// A row called `id`, which is also what the pointer's wash and the ways are told apart by.
    pub(super) fn new(id: (&'static str, usize)) -> Self {
        Row {
            id,
            sign: None,
            folder: None,
            name: SharedString::default(),
            quiet: false,
            wraps: false,
            medium: false,
            lit: false,
            figures: None,
            shown: Vec::new(),
            ways: Vec::new(),
            kept_by: None,
            press: None,
            stop: None,
            marks: Vec::new(),
            name_mark: None,
            under: None,
            whole: Vec::new(),
            over: Vec::new(),
            faint: false,
            path: None,
        }
    }

    /// The mark before the name: a file's badge, a glyph, a letter's cap (`key_hint`).
    pub(super) fn sign(mut self, sign: impl IntoElement) -> Self {
        self.sign = Some(sign.into_any_element());
        self
    }

    /// The name of the row, one line cut with an ellipsis at its end.
    pub(super) fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    /// The folder that stands before the name, quiet and cut from its left (`folder_cut`); nothing when it is empty.
    pub(super) fn folder(mut self, folder: &str) -> Self {
        self.folder = (!folder.is_empty()).then(|| folder_cut(folder, FOLDER_MOST));
        self
    }

    /// The name in the quiet ink: a row that is words and not a thing (`Show 8 more`, a step that is done).
    pub(super) fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// The name in the third ink, under the quiet one, which the pointer lifts to the quiet one: the row that says what is left unsaid (`Show 8 more`) on a card whose rows are quiet.
    pub(super) fn faint(mut self) -> Self {
        self.faint = true;
        self
    }

    /// What the row is when it is rested on, in a card that stands beside the row where there is room: the whole path of the file (`widgets::TipSide::Right`).
    pub(super) fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// What the row has for ways, drawn over the end of its name, on the row's own wash, while the pointer or the keyboard is on the row. At rest they take no room, and the figures stand
    /// at the row's end. The ways keep their boxes and their places in the Tab order all the time, and say themselves when they show (`code_blocks::come_with`).
    pub(super) fn over(mut self, ways: impl IntoIterator<Item = AnyElement>) -> Self {
        self.over = ways.into_iter().collect();
        self
    }

    /// The name wraps, as many lines as it takes, and the row is as tall as they are: for a row that holds a sentence.
    pub(super) fn wraps(mut self) -> Self {
        self.wraps = true;
        self
    }

    /// The name in the text's ink and medium: the row that is the one at work.
    pub(super) fn medium(mut self) -> Self {
        self.medium = true;
        self
    }

    /// The row is lit as it is when it is pointed at, for as long as `lit` is true: the row whose body is open.
    pub(super) fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// What is counted for the row, at its right edge (`figures`).
    pub(super) fn figures(mut self, figures: impl IntoElement) -> Self {
        self.figures = Some(figures.into_any_element());
        self
    }

    /// What the row says at its right edge when it is at rest, after its figures and its ways: the one next thing it offers (`Steer`), in the card's quiet words. It stands last,
    /// where the quiet words of the head and of the foot end (the row has no right padding of its own then, the words bring theirs), and the ways (which keep their room at rest) come
    /// in before it when the pointer or a key is on the row.
    pub(super) fn shown(mut self, shown: impl IntoIterator<Item = AnyElement>) -> Self {
        self.shown = shown.into_iter().collect();
        self
    }

    /// The ways that the row has besides: they show when the pointer is on it or the keyboard is among them (`kept_by` is a handle that says so), and at
    /// rest the row is its words (and what `shown` says).
    pub(super) fn ways(mut self, ways: impl IntoIterator<Item = AnyElement>, kept_by: FocusHandle) -> Self {
        self.ways = ways.into_iter().collect();
        self.kept_by = Some(kept_by);
        self
    }

    /// What a press on the row does. A row that has one is pointed at with a hand and lit under the pointer.
    pub(super) fn press(mut self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Box::new(press));
        self
    }

    /// The row is a stop of the Tab key called `name` (`controls::key_stop`): Enter and Space press it, and it has the one ring of the keyboard.
    pub(super) fn stop(mut self, handle: FocusHandle, name: impl Into<SharedString>) -> Self {
        self.stop = Some((handle, name.into()));
        self
    }

    /// A name that a script knows the row by (the row can have several: the old names stay beside the new).
    pub(super) fn mark(mut self, name: impl Into<String>) -> Self {
        self.marks.push(name.into());
        self
    }

    /// A name that a script knows the whole of the row by, with what opens under it (the words of what a Stop has come to): where nothing opens under the row it is the row's own name.
    pub(super) fn mark_whole(mut self, name: impl Into<String>) -> Self {
        self.whole.push(name.into());
        self
    }

    /// A name that a script knows the place of the row's words by: the box that holds the name (and the folder before it), which begins where the words of the row begin, so that the
    /// words of one row are read against the words of another (the rows of a card keep their words in one column).
    pub(super) fn name_mark(mut self, name: impl Into<String>) -> Self {
        self.name_mark = Some(name.into());
        self
    }

    /// What opens under the row: the lines of a file's diff.
    pub(super) fn under(mut self, body: impl IntoElement) -> Self {
        self.under = Some(body.into_any_element());
        self
    }

    /// The row, drawn on a card of this seat. `grow` makes it take the room that is left in a row of its parent and not the whole width, and never less than `MORE_MIN`.
    pub(super) fn element(self, seat: Seat, theme: Theme, grow: bool) -> AnyElement {
        let Row { id, sign, folder, name, quiet, wraps, medium, lit, figures, shown, ways, kept_by, press, stop, marks, name_mark, under, whole, over, faint, path } = self;
        let m = seat.measures();
        let wash = seat.hover(theme);
        let group: SharedString = format!("{}-{}-row", id.0, id.1).into();
        // The rows of a card that is quiet are in the quiet ink, the row that says what is left unsaid is a step under it, and the pointer lifts it to the quiet ink.
        let quiet_ink = if quiet || m.quiet_rows { dim(theme) } else { theme.text };
        let ink = if faint { legible_on(theme.text_dim, seat.ground(theme), theme) } else { quiet_ink };
        // A row that does something when it is pressed, and a row that has ways to show, is lit under the pointer: the ways are what the pointer is there for.
        let pressable = press.is_some() || stop.is_some() || !ways.is_empty() || !shown.is_empty() || !over.is_empty();
        let mut row = div()
            .id(id)
            .group(group.clone())
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(m.gap))
            .pl(px(m.side))
            // A row that ends in the card's quiet words has no room of its own at its right: each word brings its own `SIDE`, so the words end `ROOM + SIDE` from the card's edge
            // where those of the head and of the foot end, and not `SIDE` further in (`shown`).
            .when(shown.is_empty(), |this| this.pr(px(m.side)))
            .shaped(Form::Chip)
            .text_size(px(m.name))
            .line_height(px(m.line))
            .text_color(ink)
            .when(grow, |this| this.flex_1().min_w(px(MORE_MIN)))
            .when(!grow, |this| this.w_full())
            .when(wraps, |this| this.min_h(px(m.row)).py(px((m.row - m.line) / 2.0)).items_start())
            .when(!wraps, |this| this.h(px(m.row)))
            // The wash eases in under the pointer; a row that is lit has that very fill already, so for it only the words change.
            .when(pressable && !lit, move |this| crate::controls::fade_fill_inked(this, wash, quiet_ink))
            .when(pressable && lit, move |this| this.hover(move |style| style.text_color(quiet_ink)))
            .when(lit, move |this| this.bg(wash));
        if let Some(press) = press {
            row = row.cursor_pointer().on_click(move |event, window, cx| press(event, window, cx));
        }
        if let Some((handle, stop_name)) = stop {
            row = controls::key_stop(row, &handle, stop_name, &theme);
        }
        // The whole path of the file stands in a card of its own beside the row where there is room for it, and where there is none where every card of the window stands (`Anchor::beside`).
        if let Some(path) = path {
            let anchor = widgets::Anchor::default().beside(widgets::TipSide::Right);
            anchor.hang(row.interactivity(), widgets::tip_of(path, None, theme));
            row = row.child(anchor.mark());
        }
        let name_part = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .when(!wraps, |this| this.overflow_hidden())
            .children(folder.map(|folder| div().flex_none().text_color(dim(theme)).child(SharedString::from(folder))))
            .child(div().min_w_0().when(!wraps, |this| this.truncate()).when(medium, |this| this.font_weight(crate::theme::medium())).child(name));
        let name_part = match name_mark {
            Some(mark) => named(name_part, move || mark),
            None => name_part,
        };
        let shown_part = (!shown.is_empty()).then(|| div().flex_none().flex().items_center().gap(px(CLOSE)).children(shown));
        let ways_part = (!ways.is_empty()).then(|| {
            let ways_id: SharedString = format!("{}-{}-ways", id.0, id.1).into();
            div()
                .id(ways_id)
                .when_some(kept_by, |this, handle| this.track_focus(&handle))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(CLOSE))
                // The ways show under the pointer, with the keyboard among them, and on a row that is lit (the keyboard walks the lines of the queue).
                .opacity(if lit { 1.0 } else { 0.0 })
                .group_hover(group.clone(), |style| style.opacity(1.0))
                .in_focus(|style| style.opacity(1.0))
                .children(ways)
        });
        // A box with no width, at the place where the figures begin: what is in it stands from its right edge towards the name and takes no room of the row's (`over`).
        let over_part = (!over.is_empty()).then(|| div().relative().flex_none().size_0().h(px(m.line)).child(div().absolute().top_0().right_0().h_full().flex().items_center().children(over)));
        row = row
            .children(sign.map(|sign| sign_slot(m, sign)))
            .child(name_part)
            .children(over_part)
            .children(figures)
            .children(ways_part)
            .children(shown_part);
        for mark in marks {
            row = named(row, move || mark);
        }
        match under {
            Some(body) => {
                let mut both = div().w_full().flex().flex_col().child(row).child(body);
                for mark in whole {
                    both = named(both, move || mark);
                }
                both.into_any_element()
            }
            None => {
                for mark in whole {
                    row = named(row, move || mark);
                }
                row.into_any_element()
            }
        }
    }
}

/// What a head says when the pointer rests on it, for a head that is pressed.
pub(super) type Tip = Box<dyn Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static>;

/// The head of a card: its name, and what the card says of how it stands.
pub(super) struct Head {
    id: (&'static str, usize),
    title: SharedString,
    sign: Option<AnyElement>,
    count: Option<AnyElement>,
    before: Vec<AnyElement>,
    chips: Vec<AnyElement>,
    note: Option<SharedString>,
    actions: Vec<AnyElement>,
    press: Option<Press>,
    tip: Option<Tip>,
    stop: Option<(FocusHandle, SharedString)>,
    marks: Vec<String>,
    title_marks: Vec<String>,
    lead_marks: Vec<String>,
    note_marks: Vec<String>,
    title_ink: Option<gpui_kit::Hsla>,
    wraps: bool,
}

impl Head {
    /// A head called `id` that says `title`: the name of the card in the quiet ink, at the size of a row.
    pub(super) fn new(id: (&'static str, usize), title: impl Into<SharedString>) -> Self {
        Head {
            id,
            title: title.into(),
            sign: None,
            count: None,
            before: Vec::new(),
            chips: Vec::new(),
            note: None,
            actions: Vec::new(),
            press: None,
            tip: None,
            stop: None,
            marks: Vec::new(),
            title_marks: Vec::new(),
            lead_marks: Vec::new(),
            note_marks: Vec::new(),
            title_ink: None,
            wraps: false,
        }
    }

    /// The title in this ink and not the quiet one: a head whose title is the sentence that the card is about (what a turn failed with), which is what is read first.
    pub(super) fn title_ink(mut self, ink: gpui_kit::Hsla) -> Self {
        self.title_ink = Some(ink);
        self
    }

    /// The title wraps, as many lines as it takes, and the head is as tall as they are: for a sentence that is longer than the line (a card in a narrow Thread), where the title that
    /// gives way shows only its first line and loses the end of what is said. A head that wraps has no words of its own at its right and no note after the title: they go under it.
    pub(super) fn wraps(mut self) -> Self {
        self.wraps = true;
        self
    }

    /// A mark before the title (the plan's ring).
    pub(super) fn sign(mut self, sign: impl IntoElement) -> Self {
        self.sign = Some(sign.into_any_element());
        self
    }

    /// What is counted, beside the title (`figures`).
    pub(super) fn count(mut self, count: impl IntoElement) -> Self {
        self.count = Some(count.into_any_element());
        self
    }

    /// Something that stands before the title and keeps its place while the title grows (the chart of the dictation, with the words that come after it).
    pub(super) fn before(mut self, piece: impl IntoElement) -> Self {
        self.before.push(piece.into_any_element());
        self
    }

    /// A small state that the head carries after its title (the plan's `blocked`).
    pub(super) fn chip(mut self, chip: impl IntoElement) -> Self {
        self.chips.push(chip.into_any_element());
        self
    }

    /// A quiet line after the title that is cut where the head runs out (what the plan is at now).
    pub(super) fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The card's own quiet words at the right of the head (`action`), the main one last.
    pub(super) fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// The whole head is pressed (a plan opens and shuts by its head): it is pointed at with a hand and lit under the pointer, and says `tip` when it rests.
    pub(super) fn press(mut self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, tip: impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static) -> Self {
        self.press = Some(Box::new(press));
        self.tip = Some(Box::new(tip));
        self
    }

    /// The head is a stop of the Tab key called `name` (`controls::key_stop`), for a head that is pressed: Enter and Space press it, and it has the one ring of the keyboard.
    pub(super) fn stop(mut self, handle: FocusHandle, name: impl Into<SharedString>) -> Self {
        self.stop = Some((handle, name.into()));
        self
    }

    /// A name that a script knows the whole head by.
    pub(super) fn mark(mut self, name: impl Into<String>) -> Self {
        self.marks.push(name.into());
        self
    }

    /// A name for the title alone: the box that gives way, which a script reads the title's width and height from.
    pub(super) fn title_mark(mut self, name: impl Into<String>) -> Self {
        self.title_marks.push(name.into());
        self
    }

    /// A name for what stands at the left of the head, the title and what is counted beside it, which is all of it but the card's own words at the right.
    pub(super) fn lead_mark(mut self, name: impl Into<String>) -> Self {
        self.lead_marks.push(name.into());
        self
    }

    /// A name for the quiet line after the title.
    pub(super) fn note_mark(mut self, name: impl Into<String>) -> Self {
        self.note_marks.push(name.into());
        self
    }

    fn element(self, seat: Seat, theme: Theme) -> AnyElement {
        let Head { id, title, sign, count, before, chips, note, actions, press, tip, stop, marks, title_marks, lead_marks, note_marks, title_ink, wraps } = self;
        let m = seat.measures();
        let wash = seat.hover(theme);
        let mut head = div()
            .id(id)
            .w_full()
            .min_w_0()
            .when(!wraps, |this| this.h(px(m.head)).items_center())
            // A head that wraps is as tall as its lines, and never less than a row: the room above and under one line is what makes a row of it.
            .when(wraps, |this| this.min_h(px(m.head)).py(px((m.head - m.line) / 2.0)).items_start())
            .flex()
            .gap(px(GAP))
            .pl(px(m.side))
            .when(actions.is_empty(), |this| this.pr(px(m.side)))
            .mb(px(m.under_head))
            .shaped(Form::Chip)
            .text_size(px(m.name))
            .line_height(px(m.line))
            .when(press.is_some(), move |this| crate::controls::fade_fill(this.cursor_pointer(), wash));
        if let Some(press) = press {
            head = head.on_click(move |event, window, cx| press(event, window, cx));
        }
        if let Some((handle, stop_name)) = stop {
            head = controls::key_stop(head, &handle, stop_name, &theme);
        }
        if let Some(tip) = tip {
            head = head.tooltip(tip);
        }
        // The title is the one part of the head that gives way: what is counted after it and the card's own words at its right keep their whole width, and where the head is
        // narrower than all of them the title breaks at its space and only its first line is seen (`3 Files`), where a title that kept its width let a button be painted over the
        // end of the numbers. With room it is one line in a box of its own size. The box is made by the first of its two children, the title in one line and not drawn: it
        // gives the box its width and height. The second is the title laid over it, as wide as the box, so that it breaks where the box is narrower, and the box cuts off the
        // line that does not fit.
        let title_ink = title_ink.unwrap_or_else(|| dim(theme));
        let mut title = if wraps {
            div().flex_1().min_w_0().text_color(title_ink).child(title)
        } else {
            div()
                .relative()
                .min_w_0()
                .overflow_hidden()
                .text_color(title_ink)
                .child(div().whitespace_nowrap().invisible().child(title.clone()))
                .child(div().absolute().top_0().left_0().w_full().child(title))
        };
        for mark in title_marks {
            title = named(title, move || mark);
        }
        // What stands at the left is one box: the title that gives way and what is counted beside it, which keeps its whole width; the note, where there is one, takes what
        // is left, and where there is none the box does, so that the card's own words stand at the right edge.
        let mut lead = div()
            .flex_1()
            .min_w_0()
            .flex()
            .when(!wraps, |this| this.items_center())
            .when(wraps, |this| this.items_start())
            .gap(px(GAP))
            .children(before)
            .child(title)
            .children(count.map(|count| div().flex_none().child(count)))
            .children(chips)
            .children(note.map(|note| {
                let mut note = div().flex_1().min_w_0().truncate().text_size(px(m.figure)).text_color(dim(theme)).child(note);
                for mark in note_marks {
                    note = named(note, move || mark);
                }
                note
            }));
        for mark in lead_marks {
            lead = named(lead, move || mark);
        }
        let mut head = head
            .children(sign.map(|sign| sign_slot(m, sign)))
            .child(lead)
            // The quiet words of a button have a room of `S2` of their own at each side, so they end `ROOM + S2` from the card's edge where the frame's room is `ROOM`; a card whose frame
            // leaves more than that has them take the difference back, so that the last word ends 12 points from the edge, where the title begins.
            // A press on one of these words is that word's alone: the head's own press (it opens every diff of the card) is a mouse-down and a let-go on the head, and the mouse-down is held here.
            .when(!actions.is_empty(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(CLOSE))
                        .mr(px(ROOM - m.room))
                        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(actions),
                )
            });
        for mark in marks {
            head = named(head, move || mark);
        }
        head.into_any_element()
    }
}

/// The foot of a card: the card's own quiet words at the left (`lead`), the row that opens the rest, and the card's own words at the right.
pub(super) struct Foot {
    lead: Vec<AnyElement>,
    more: Option<Row>,
    actions: Vec<AnyElement>,
}

impl Foot {
    pub(super) fn new() -> Self {
        Foot { lead: Vec::new(), more: None, actions: Vec::new() }
    }

    /// The card's own quiet words at the left of the foot, before everything else of it (`Copy request ID` of a failure): the card's edge and `SIDE` in, where the head's title begins.
    pub(super) fn lead(mut self, words: impl IntoIterator<Item = AnyElement>) -> Self {
        self.lead.extend(words);
        self
    }

    /// The row that opens the rest of the card in place (`Show 8 more`): a row of its own measures, with `···` for its mark and its words quiet.
    pub(super) fn more(mut self, row: Row) -> Self {
        self.more = Some(row.quiet());
        self
    }

    /// The card's own quiet words, the main one last (`Undo all`, `Keep all`).
    pub(super) fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }

    fn element(self, seat: Seat, theme: Theme) -> AnyElement {
        let Foot { lead, more, actions } = self;
        // The row that shows more takes the room that the quiet words leave it, and the words stand at the right edge on their own (`ml_auto`), as the row's figures do: with
        // no row they are the whole foot. Where the two do not fit on one line the words go under the row, still at the right, and the foot is a row and a half tall.
        div()
            .w_full()
            .min_w_0()
            .min_h(px(seat.measures().row))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(GAP))
            .when(!lead.is_empty(), |this| this.child(div().flex_none().flex().items_center().gap(px(CLOSE)).children(lead)))
            .children(more.map(|row| row.element(seat, theme, true)))
            .when(!actions.is_empty(), |this| this.child(div().flex_none().flex().items_center().gap(px(CLOSE)).ml_auto().children(actions)))
            .into_any_element()
    }
}

/// The card: its seat, and its parts in the order they were asked for.
pub(super) struct ThreadCard {
    seat: Seat,
    theme: Theme,
    parts: Vec<AnyElement>,
    name: Option<String>,
}

impl ThreadCard {
    pub(super) fn new(seat: Seat, theme: Theme) -> Self {
        ThreadCard { seat, theme, parts: Vec::new(), name: None }
    }

    /// The name that a script knows the card by.
    pub(super) fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The head, in the place the card has come to.
    pub(super) fn head(mut self, head: Head) -> Self {
        self.parts.push(head.element(self.seat, self.theme));
        self
    }

    /// The rows, one under the other.
    pub(super) fn rows(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        let (seat, theme) = (self.seat, self.theme);
        self.parts.extend(rows.into_iter().map(|row| row.element(seat, theme, false)));
        self
    }

    /// Rows that come in place when the rest is opened and go the same way when it is shut (`motion::reveal` over `EASE`): the card grows from the row above
    /// them and comes clear as it does. Where motion is not wanted `moving` is `None` and they are as they end up, with no timer started. The caller gives
    /// them while the rest is open or on its way, and none otherwise.
    pub(super) fn glide(mut self, rows: impl IntoIterator<Item = Row>, moving: Option<motion::Moving>, place: (&'static str, usize)) -> Self {
        let (seat, theme) = (self.seat, self.theme);
        let body = div().w_full().flex().flex_col().children(rows.into_iter().map(|row| row.element(seat, theme, false)));
        self.parts.push(motion::reveal(body, place, moving, EASE));
        self
    }

    /// The foot.
    pub(super) fn foot(mut self, foot: Foot) -> Self {
        self.parts.push(foot.element(self.seat, self.theme));
        self
    }

    /// Anything that is the caller's own and stands in the card's column, between its parts (a line that says an undo is at work, the progress of a plan): none, one or
    /// many, in the order they are given.
    pub(super) fn parts<E: IntoElement>(mut self, parts: impl IntoIterator<Item = E>) -> Self {
        self.parts.extend(parts.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// The parts of another card, after this one's own, in this one's frame: two cards that stand at once are one panel (`FootCard::then`).
    pub(super) fn with(mut self, other: ThreadCard) -> Self {
        self.parts.extend(other.parts);
        self
    }

    /// The card as the box it is, for a caller that has more to say of the box itself (a card that clears as a whole says its opacity).
    pub(super) fn frame(self) -> Div {
        let frame = self.seat.frame(self.theme).children(self.parts);
        match self.name {
            Some(name) => named(frame, move || name),
            None => frame,
        }
    }

    pub(super) fn element(self) -> AnyElement {
        self.frame().into_any_element()
    }
}
