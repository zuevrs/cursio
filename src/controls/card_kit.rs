//! The kit of the rich cards (`design39_rich_cards_modes_limits_hover`, the owner's words «почему у нас везде такой скудный дизайн карточек и прочего?»): ONE row, ONE hairline,
//! the word at a row's right end, and the block that holds a few facts. The rows of the Thread's mode menus, the card of the updates, the card of a plan's limits and the
//! hover card of a tab are made of these and nothing else, so that they read as one window. The label of a section is the one `design::card::label` already draws; none of the
//! four pictures has a heading between its rows, so the kit makes no second one.
//!
//! WHY THE CARDS LOOKED THIN, in numbers (measured on the four pictures the owner sent, `numbers.md` of the task): GPUI gives everything a richer card needs (the same
//! shadows, rims, tinted pictures and weights that MonoCode's card is drawn with), and the card's own frame was already the same family as theirs. What was missing was the
//! CONTENT of a row: no picture at the left, one line of words at 12.5 where theirs stand at 13 over a quiet second line at 11.5, rows 30 points high where theirs are 44 to
//! 46, no air between the parts, and no block that holds a window of the plan with its own bar. This file is that content, said once, in the numbers the ladder already has:
//! a row that begins with a plate or an agent's mark is the page's own row (`scale::Row::Listed`, 44 points, 37 compact) at the least, and a row that begins with a small sign
//! (an icon or a dot) is as tall as its two lines and the room round them make it (30 with one line, 45 with two); the picture is the set's `ICON` (16 points); the room between
//! the parts is `design::SM`; a block is a `R_CONTROL` corner one `HOVER_STEP` over what it stands on, with the edge of a card (`Surface::edged`) and no shadow of its own.
//!
//! The kit does not draw a card's frame (`design::card::frame` does, so that `look_rules` reads one place for the edge), the buttons (the library's), or any colour of
//! its own: every ink and fill is a token of `Theme`, and the bar of a block is the caller's, in a DOT token (never the accent).

use super::{ICON, ICON_BUTTON};
use crate::design::{self, Surface as _, Tone};
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::workspace::glyph;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div};

/// The first line of a row: its size and its line, medium, in the text's own ink.
pub const TITLE: f32 = 13.0;
pub const TITLE_LINE: f32 = 18.0;
/// The second line of a row, the quiet one: what the thing is, or says. The agent's own words, never reworded.
pub const NOTE: f32 = 11.5;
pub const NOTE_LINE: f32 = 14.0;
/// The room above and below the words of a row (`design::HALF`): with two lines (18 and 14) it makes the row 44 points, which is the page's own row, so a list of rows of
/// which some have a quiet line and some have none is of one height.
pub const PAD_Y: f32 = design::HALF;
/// The room between the first column of a row and its words, and between its words and its trailing slot (`design::SM`).
pub const GAP: f32 = design::SM;
/// The plate that a picture or a mark stands on, where a row has one (the head of a block, a row of what runs): the size of an icon button, the corner `widgets::tile_corner` gives it.
pub const TILE: f32 = ICON_BUTTON;
/// The dot of a row whose kind nothing says.
pub const DOT: f32 = 6.0;

/// What stands in the first column of a row. Every row of one list has the same kind of lead, so that the words of the list stand in one line.
pub enum Lead {
    /// No first column: the words begin at the row's left edge.
    Nothing,
    /// A quiet dot, in this colour: a kind that the card does not name. It stands in the room of a picture.
    Dot(Hsla),
    /// A picture of the set, at the size of an icon, in this ink.
    Glyph(&'static str, Hsla),
    /// A picture of the set on a plate, in this ink: what a row of a list of things that run wears (a process, a service).
    Tile(&'static str, Hsla),
    /// What the caller drew, in the room of a plate: the agent's own mark, never ours.
    Mark(AnyElement),
}

impl Lead {
    /// How wide the first column is, and the gap after it.
    fn width(&self) -> Option<f32> {
        match self {
            Lead::Nothing => None,
            Lead::Dot(_) | Lead::Glyph(..) => Some(ICON),
            Lead::Tile(..) | Lead::Mark(_) => Some(TILE),
        }
    }

    /// A picture that is only a small sign (an icon or a dot) and not a plate or a mark. A row with such a lead lets its quiet line stand under the
    /// picture, flush with its left edge, as the owner's mode menu does (`b03`); a plate or a mark is a column of its own, and the words stand in one column beside it.
    pub fn is_plain(&self) -> bool {
        matches!(self, Lead::Dot(_) | Lead::Glyph(..))
    }

    /// A plate or a mark of the agent: the lead of a row of a list of things, which is the page's own row at the least.
    pub fn is_plate(&self) -> bool {
        matches!(self, Lead::Tile(..) | Lead::Mark(_))
    }
}

/// How tall a row is that has `note_lines` lines under its title (none for a row of one line): the room above and below the words and the lines themselves, and for a row that
/// begins with a plate or a mark (`plate`) at the least the page's own row. A menu that is told its height before it opens (`newroom::menus`) counts its rows with this.
pub fn row_height(note_lines: f32, plate: bool) -> f32 {
    let words = 2.0 * PAD_Y + TITLE_LINE + note_lines * NOTE_LINE;
    if plate { words.max(scale::row_height(scale::Row::Listed)) } else { words }
}

/// A row: the lead, the title, the quiet line under it where there is one, and the trailing slot (a button, a check, a word). It draws no fill and no hover (a menu's item has
/// its own; a list that stands alone gives it the hover of its tone), no padding at the sides (the card's or the menu's), and takes the whole width it is given.
pub struct Row {
    lead: Lead,
    title: SharedString,
    note: Option<SharedString>,
    tail: Option<AnyElement>,
    stem: Option<String>,
    lead_part: &'static str,
    note_max: Option<f32>,
    note_ink: Option<Hsla>,
    note_dot: Option<Hsla>,
    note_sign: Option<AnyElement>,
    note_lines: Option<usize>,
    note_name: Option<String>,
    note_tabular: bool,
    note_beside: bool,
}

impl Row {
    /// A row with a lead and a title.
    pub fn new(lead: Lead, title: impl Into<SharedString>) -> Self {
        Row {
            lead,
            title: title.into(),
            note: None,
            tail: None,
            stem: None,
            lead_part: "lead",
            note_max: None,
            note_ink: None,
            note_dot: None,
            note_sign: None,
            note_lines: None,
            note_name: None,
            note_tabular: false,
            note_beside: false,
        }
    }

    /// The quiet line under the title. An empty one is no line.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let note: SharedString = note.into();
        self.note = (!note.is_empty()).then_some(note);
        self
    }

    /// What stands at the right end, in the middle of the row's height.
    pub fn tail(mut self, tail: impl IntoElement) -> Self {
        self.tail = Some(tail.into_any_element());
        self
    }

    /// The names of the parts for a script: `{stem}-lead` (see `lead_part`), `{stem}-title` and `{stem}-note` (the row's own name is its caller's).
    pub fn parts(mut self, stem: impl Into<String>) -> Self {
        self.stem = Some(stem.into());
        self
    }

    /// The name of the lead's part where it is not `lead` (the mode rows have always called it `dot`, and a script reads that).
    pub fn lead_part(mut self, part: &'static str) -> Self {
        self.lead_part = part;
        self
    }

    /// How wide the whole row may be before its quiet line wraps: a menu is as wide as its longest note takes, up to this. The room of the picture and its gap is taken off by
    /// the row itself where the words stand beside the picture (a quiet line that stands under it has the whole of it).
    pub fn note_max(mut self, width: f32) -> Self {
        self.note_max = Some(width);
        self
    }

    /// The quiet line in this ink, where it says how something stands (the colour of a state) and not what it is.
    pub fn note_ink(mut self, ink: Hsla) -> Self {
        self.note_ink = Some(ink);
        self
    }

    /// The quiet line in tabular figures (`tabular`): versions, sizes and counts, which stand in the face of the window and not in a mono face of their own.
    pub fn note_tabular(mut self) -> Self {
        self.note_tabular = true;
        self
    }

    /// The quiet line stands on the title's line, after it, where both fit one line of the row (`Claude Code  2.1.2 → 2.1.9`), and under the title where they do not: the same line, whole,
    /// never cut to make room, beginning where the title begins. Only a row that begins with a plate or a mark has it: the quiet line of a small sign stands under the sign.
    pub fn note_beside(mut self) -> Self {
        self.note_beside = true;
        self
    }

    /// A dot of this colour before the quiet line: the word of a state with the dot that says the same.
    pub fn note_dot(mut self, colour: Hsla) -> Self {
        self.note_dot = Some(colour);
        self
    }

    /// This sign before the quiet line, in the place of a dot: what the head of a tab's card puts there for a tab at work, the pie of its number or the dots that travel, which is
    /// the dot of the state that moves. It stands where the dot does and takes its own width.
    pub fn note_sign(mut self, sign: impl IntoElement) -> Self {
        self.note_sign = Some(sign.into_any_element());
        self
    }

    /// The quiet line is cut after this many lines, with an ellipsis (what an agent said last).
    pub fn note_lines(mut self, lines: usize) -> Self {
        self.note_lines = Some(lines);
        self
    }

    /// The whole name of the quiet line's part, where a script already knows it by another than `{stem}-note` (the hover card of a tab says how the tab stands as `tab-card-state-N`).
    pub fn note_name(mut self, name: impl Into<String>) -> Self {
        self.note_name = Some(name.into());
        self
    }

    /// The row, drawn in this theme.
    pub fn build(self, theme: &Theme) -> Div {
        let Row { lead, title, note, tail, stem, lead_part, note_max, note_ink, note_dot, note_sign, note_lines, note_name, note_tabular, note_beside } = self;
        let two = note.is_some();
        // The quiet line stands under a small sign, flush with its left edge; beside a plate or a mark it stands under the title.
        let flush = two && lead.is_plain();
        // Or, where the row asks for it, on the title's line after the title (`note_beside`): the two are the items of a row that wraps, and the quiet line goes under the title only where both do not fit.
        let beside = note_beside && two && !flush;
        let indent = lead.width().map_or(0.0, |width| width + GAP);
        let named = |part: &str, element: Div| match &stem {
            Some(stem) => {
                let name = format!("{stem}-{part}");
                crate::probe::named(element, move || name)
            }
            None => element,
        };
        let title = named(
            "title",
            div()
                .min_w_0()
                .when(flush, |this| this.flex_1())
                .truncate()
                .text_size(px(TITLE))
                .line_height(px(TITLE_LINE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(title),
        );
        let note = note.map(|note| {
            let text = div()
                .min_w_0()
                .when(note_tabular, |this| this.font_features(tabular()))
                .when_some(note_lines, |this, lines| this.line_clamp(lines).text_ellipsis())
                .text_color(note_ink.unwrap_or(theme.text_dim))
                .child(note);
            // A dot (or a sign that moves) before the words sits on the first line of them, whatever the lines that follow.
            let leading = note_sign.or_else(|| note_dot.map(|colour| crate::widgets::dot(colour, DOT).into_any_element()));
            let body = match leading {
                Some(leading) => div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(design::XS + 1.0))
                    .child(div().flex_none().h(px(NOTE_LINE)).flex().items_center().child(leading))
                    .child(text.flex_1()),
                None if beside => text,
                None => text.w_full(),
            };
            let note = div()
                .when(!beside, |this| this.w_full())
                .min_w_0()
                .when_some(note_max, |this, most| this.max_w(px(if flush { most } else { most - indent })))
                .text_size(px(NOTE))
                .line_height(px(NOTE_LINE))
                .child(body);
            match note_name {
                Some(name) => crate::probe::named(note, move || name),
                None => named("note", note),
            }
        });
        let plate = lead.is_plate();
        let first = lead.width().map(|width| {
            // In a row of two lines the lead stands by the title; in a row of one the whole row is centred and it is centred with it.
            let place = div().flex_none().w(px(width)).h(px(TITLE_LINE)).flex().items_center().justify_center().when(two && !flush, |this| this.self_start());
            named(lead_part, place.child(lead_picture(lead, theme)))
        });
        // A row that begins with a plate or a mark is the page's own row at the least; one that begins with a small sign is as tall as its lines and the room round them, which is the
        // row of every menu (30 points with one line, 45 with two).
        let row = div().w_full().when(plate, |this| this.min_h(px(scale::row_height(scale::Row::Listed)))).py(px(PAD_Y)).flex().items_center().gap(px(GAP)).text_color(theme.text);
        let row = if flush {
            // The sign and the title on the first line, the quiet line under both.
            let top = div().w_full().flex().items_center().gap(px(GAP)).children(first).child(title);
            row.child(div().flex_1().min_w_0().flex().flex_col().child(top).children(note))
        } else {
            let words = if beside {
                div().flex_1().min_w_0().flex().flex_wrap().items_center().gap_x(px(GAP)).child(title).children(note)
            } else {
                div().flex_1().min_w_0().flex().flex_col().child(title).children(note)
            };
            row.children(first).child(words)
        };
        match tail {
            Some(tail) => row.child(div().flex_none().flex().items_center().child(tail)),
            None => row,
        }
    }
}

/// What a lead draws.
fn lead_picture(lead: Lead, theme: &Theme) -> AnyElement {
    match lead {
        Lead::Nothing => div().into_any_element(),
        Lead::Dot(colour) => crate::widgets::dot(colour, DOT).into_any_element(),
        Lead::Glyph(path, ink) => glyph(path, ICON, ink).into_any_element(),
        Lead::Tile(path, ink) => div()
            .flex_none()
            .size(px(TILE))
            .rounded(px(crate::widgets::tile_corner(TILE)))
            .bg(design::hover(theme, Tone::Floating))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(path, ICON, ink))
            .into_any_element(),
        Lead::Mark(mark) => div().flex_none().size(px(TILE)).flex().items_center().justify_center().child(mark).into_any_element(),
    }
}

/// The one hairline of a card: a point of `design::line` on the card's own tone between one row and the next (the rows carry their own room, so the line takes none), kept `inset`
/// points off each side of the card so that it never runs to an edge: a rule from edge to edge is the look of a table, and a card is not one. There is none under the head, where
/// the room does it, and none after the last row (`between`).
pub fn hairline(theme: &Theme, on: Tone, inset: f32) -> Div {
    // No width of its own: a line with a margin at each side takes what the card leaves it, where `w_full` and a margin would be wider than the card by the margins.
    div().flex_none().h(px(1.0)).mx(px(inset)).bg(design::line(theme, on))
}

/// The rows of a card in order with `rule(place)` between each two of them, `place` being that of the row above: nothing before the first row and nothing after the last.
pub fn between(rows: Vec<AnyElement>, mut rule: impl FnMut(usize) -> AnyElement) -> Vec<AnyElement> {
    let last = rows.len().saturating_sub(1);
    let mut out = Vec::with_capacity(2 * rows.len());
    for (at, row) in rows.into_iter().enumerate() {
        out.push(row);
        if at < last {
            out.push(rule(at));
        }
    }
    out
}

/// A block of a card that holds a few facts together (a window of a plan's limits with its bar): the `R_CONTROL` corner, the tone it stands on taken one step towards the text,
/// the edge of a box and the room of a card's padding all round. It casts nothing, and draws no border (`look_rules` reads the files of the cards for either). The caller puts
/// its parts in and names it.
pub fn block(theme: &Theme, on: Tone) -> Div {
    let fill = design::hover(theme, on);
    div().w_full().flex().flex_col().gap(px(design::SM)).p(px(design::MD)).rounded(px(design::R_CONTROL)).bg(fill).edged(design::edge_on(theme, fill))
}

/// How high the button at the right end of a row is: 24, as in the owner's picture of the updates. The library's button is 28 high with 14 at each side, which is for a page and
/// for a bar; in a row of 44 it took the width of a name away from it ("Claude C...").
pub const ROW_BUTTON: f32 = ICON_BUTTON;

/// The button of a row (`Update`), `ROW_BUTTON` high with 10 points at each side. A row's act is quiet: a ghost (`Kind::Quiet`, nothing round it until it is pointed at, its word in the
/// dim ink so that it does not weigh more than the name beside it) unless it is the one thing that the card is for, which is `Kind::Primary`. A card that has the same act in every row
/// offers it once above the rows (`Update all`) and keeps the rows quiet. What it does and what it is called for a script are the caller's.
pub fn row_button(id: impl Into<gpui_kit::ElementId>, label: impl Into<SharedString>, kind: crate::widgets::Kind, theme: Theme) -> gpui_kit::component::button::Button {
    let button = crate::widgets::button(id, label, kind, theme).h(px(ROW_BUTTON)).px(px(10.0));
    if kind == crate::widgets::Kind::Quiet { button.text_color(theme.text_dim) } else { button }
}

/// The digits as a face draws them when they stand in a column (`tnum`): each takes the one width, so versions one over the other end where they began. A face that has no such digits draws
/// what it always drew.
pub fn tabular() -> gpui_kit::FontFeatures {
    static TABULAR: std::sync::OnceLock<gpui_kit::FontFeatures> = std::sync::OnceLock::new();
    TABULAR.get_or_init(|| gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".to_string(), 1)]))).clone()
}

/// A word at the right end of a row (a state, a size, a memory): quiet, one line, never wider than it is.
pub fn tail_word(theme: &Theme, word: impl Into<SharedString>) -> Div {
    div().flex_none().text_size(px(NOTE)).line_height(px(NOTE_LINE)).text_color(theme.text_dim).child(word.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lines_and_the_room_round_them_make_the_page_s_own_row_so_a_note_never_makes_a_row_taller_than_its_neighbour() {
        let two = TITLE_LINE + NOTE_LINE + 2.0 * PAD_Y;
        assert_eq!(two, 44.0, "the height of a row of two lines in the owner's four pictures: 44 to 46, and the page's own row");
        assert_eq!(two, crate::config::Density::Comfortable.row_height(scale::Row::Listed), "a row of two lines is the page's own row: a row with a note and one without stand level in a list");
    }

    #[test]
    fn a_row_of_a_small_sign_is_as_tall_as_its_lines_and_a_row_of_a_plate_is_never_under_the_pages_row() {
        assert_eq!(row_height(0.0, false), 30.0, "one line and the room round it is the row of every menu");
        assert_eq!(row_height(1.0, false), 44.0);
        assert_eq!(row_height(2.0, false), 58.0);
        let page = crate::config::Density::Comfortable.row_height(scale::Row::Listed);
        assert_eq!(row_height(0.0, true), page, "a plate of 24 points on one line is the page's own row");
        assert_eq!(row_height(1.0, true), page, "and two lines are what they take: the same");
    }

    #[test]
    fn the_numbers_of_a_row_are_on_the_ladder() {
        assert_eq!(GAP, design::SM);
        assert_eq!(PAD_Y, design::HALF);
        assert_eq!(ICON, 16.0, "the picture is the icon size of the set");
        assert_eq!(TILE, ICON_BUTTON);
        const { assert!(DOT < 8.0, "a dot under eight points is a round thing that the rule of the capsules allows") };
        const { assert!(TITLE > NOTE && TITLE_LINE > NOTE_LINE) };
    }

    #[test]
    fn a_hairline_stands_between_two_rows_and_never_before_the_first_or_after_the_last() {
        let rows = |count: usize| (0..count).map(|_| div().into_any_element()).collect::<Vec<_>>();
        for (count, ruled) in [(0usize, 0usize), (1, 0), (2, 1), (5, 4)] {
            let mut asked = Vec::new();
            let drawn = between(rows(count), |at| {
                asked.push(at);
                div().into_any_element()
            });
            assert_eq!(drawn.len(), count + ruled, "{count} rows have {ruled} rules between them, none before the first or after the last");
            assert_eq!(asked, (0..ruled).collect::<Vec<_>>(), "a rule is asked for by the place of the row above it, in order");
        }
    }
}
