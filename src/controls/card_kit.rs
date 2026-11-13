//! The kit of the rich cards (`design39_rich_cards_modes_limits_hover`, the owner's words «почему у нас везде такой скудный дизайн карточек и прочего?»): ONE row, ONE label for
//! a section, ONE hairline, and the block that holds a few facts. The rows of the Thread's mode menus, the card of the updates, the card of a plan's limits and the
//! hover card of a tab are made of these four and nothing else, so that they read as one window.
//!
//! WHY THE CARDS LOOKED THIN, in numbers (measured on the four pictures the owner sent, `numbers.md` of the task): GPUI gives everything a richer card needs (the same
//! shadows, rims, rounded masks, tinted pictures and weights that MonoCode's card is drawn with), and the card's own frame was already the same family as theirs. What was
//! missing was the CONTENT of a row: no picture at the left, one line of words at 12.5 where theirs stand at 13 over a quiet second line at 11.5, rows 30 points high where
//! theirs are 44 to 46, no air between the parts, and no block that holds a window of the plan with its own bar. This file is that content, said once, in the numbers the
//! ladder already has: a row is the page's own row (`scale::Row::Listed`, 44 points, 37 compact) at the least and as tall as its two lines and the room round them
//! make it; the picture is the set's `ICON` (16 points); the room between the parts is `design::SM`; a block is a `R_CONTROL` corner one `HOVER_STEP` over what it stands on,
//! with the edge of a card (`Surface::edged`) and no shadow of its own.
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
pub const NOTE_LINE: f32 = 15.0;
/// The room above and below the words of a row (`design::HALF`): with two lines (18 and 15) it makes the row 45 points, a hair over the least.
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
    /// The room of a picture with nothing in it: the words stand where they would stand beside a picture.
    Blank,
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
            Lead::Blank | Lead::Dot(_) | Lead::Glyph(..) => Some(ICON),
            Lead::Tile(..) | Lead::Mark(_) => Some(TILE),
        }
    }

    /// A picture that is only a small sign (an icon, a dot, its empty room) and not a plate or a mark. A row with such a lead lets its quiet line stand under the
    /// picture, flush with its left edge, as the owner's mode menu does (`b03`); a plate or a mark is a column of its own, and the words stand in one column beside it.
    pub fn is_plain(&self) -> bool {
        matches!(self, Lead::Blank | Lead::Dot(_) | Lead::Glyph(..))
    }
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
    ink: Option<Hsla>,
    note_family: Option<SharedString>,
    note_ink: Option<Hsla>,
    note_dot: Option<Hsla>,
    note_lines: Option<usize>,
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
            ink: None,
            note_family: None,
            note_ink: None,
            note_dot: None,
            note_lines: None,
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

    /// The quiet line in the font that a version or a path is read in, as it is the same size: `2.1.295 → 2.1.322`.
    pub fn note_mono(mut self, note: impl Into<SharedString>, family: impl Into<SharedString>) -> Self {
        self = self.note(note);
        self.note_family = Some(family.into());
        self
    }

    /// The quiet line in this ink, where it says how something stands (the colour of a state) and not what it is.
    pub fn note_ink(mut self, ink: Hsla) -> Self {
        self.note_ink = Some(ink);
        self
    }

    /// A dot of this colour before the quiet line: the word of a state with the dot that says the same.
    pub fn note_dot(mut self, colour: Hsla) -> Self {
        self.note_dot = Some(colour);
        self
    }

    /// The quiet line is cut after this many lines, with an ellipsis (what an agent said last).
    pub fn note_lines(mut self, lines: usize) -> Self {
        self.note_lines = Some(lines);
        self
    }

    /// The ink of the title where it is not the text's own (a row that is the word of a state).
    pub fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The row, drawn in this theme.
    pub fn build(self, theme: &Theme) -> Div {
        let Row { lead, title, note, tail, stem, lead_part, note_max, ink, note_family, note_ink, note_dot, note_lines } = self;
        let two = note.is_some();
        // The quiet line stands under a small sign, flush with its left edge; beside a plate or a mark it stands under the title.
        let flush = two && lead.is_plain();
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
                .text_color(ink.unwrap_or(theme.text))
                .child(title),
        );
        let note = note.map(|note| {
            let text = div()
                .min_w_0()
                .when_some(note_family, |this, family| this.font_family(family))
                .when_some(note_lines, |this, lines| this.line_clamp(lines).text_ellipsis())
                .text_color(note_ink.unwrap_or(theme.text_dim))
                .child(note);
            // A dot before the words sits on the first line of them, whatever the lines that follow.
            let body = match note_dot {
                Some(colour) => div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(design::XS + 1.0))
                    .child(div().flex_none().h(px(NOTE_LINE)).flex().items_center().child(crate::widgets::dot(colour, DOT)))
                    .child(text.flex_1()),
                None => text.w_full(),
            };
            named(
                "note",
                div()
                    .w_full()
                    .min_w_0()
                    .when_some(note_max, |this, most| this.max_w(px(if flush { most } else { most - indent })))
                    .text_size(px(NOTE))
                    .line_height(px(NOTE_LINE))
                    .child(body),
            )
        });
        let first = lead.width().map(|width| {
            // In a row of two lines the lead stands by the title; in a row of one the whole row is centred and it is centred with it.
            let place = div().flex_none().w(px(width)).h(px(TITLE_LINE)).flex().items_center().justify_center().when(two && !flush, |this| this.self_start());
            named(lead_part, place.child(lead_picture(lead, theme)))
        });
        let row = div().w_full().min_h(px(scale::row_height(scale::Row::Listed))).py(px(PAD_Y)).flex().items_center().gap(px(GAP)).text_color(theme.text);
        let row = if flush {
            // The sign and the title on the first line, the quiet line under both.
            let top = div().w_full().flex().items_center().gap(px(GAP)).children(first).child(title);
            row.child(div().flex_1().min_w_0().flex().flex_col().child(top).children(note))
        } else {
            let words = div().flex_1().min_w_0().flex().flex_col().child(title).children(note);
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
        Lead::Nothing | Lead::Blank => div().into_any_element(),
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

/// The label of a section of a card: the quiet words over the rows that belong to it, medium, with the room of a row's left edge above it. It is the one label; a card has
/// no other kind of heading between its rows.
pub fn section(theme: &Theme, label: impl Into<SharedString>) -> Div {
    div()
        .w_full()
        .pt(px(design::SM))
        .pb(px(design::XS))
        .text_size(px(NOTE))
        .line_height(px(NOTE_LINE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .child(label.into())
}

/// The one hairline between two groups of a card: a point of `design::line` on the card's own tone, with a little room above and below.
pub fn hairline(theme: &Theme, on: Tone) -> Div {
    design::divider(theme, on).my(px(design::XS))
}

/// A block of a card that holds a few facts together (a window of a plan's limits with its bar): the `R_CONTROL` corner, the tone it stands on taken one step towards the text,
/// the edge of a box and the room of a card's padding all round. It casts nothing, and draws no border (`look_rules` reads the files of the cards for either). The caller puts
/// its parts in and names it.
pub fn block(theme: &Theme, on: Tone) -> Div {
    let fill = design::hover(theme, on);
    div().w_full().flex().flex_col().gap(px(design::SM)).p(px(design::MD)).rounded(px(design::R_CONTROL)).bg(fill).edged(design::edge_on(theme, fill))
}

/// A word at the right end of a row (a state, a size, a memory): quiet, one line, never wider than it is.
pub fn tail_word(theme: &Theme, word: impl Into<SharedString>) -> Div {
    div().flex_none().text_size(px(NOTE)).line_height(px(NOTE_LINE)).text_color(theme.text_dim).child(word.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lines_and_the_room_round_them_make_the_row_a_hair_over_its_least() {
        let two = TITLE_LINE + NOTE_LINE + 2.0 * PAD_Y;
        assert_eq!(two, 45.0, "the height of a row of two lines in the owner's four pictures: 44 to 46");
        assert!(two >= crate::config::Density::Comfortable.row_height(scale::Row::Listed), "a row of two lines is never under the page's own row");
    }

    #[test]
    fn the_numbers_of_a_row_are_on_the_ladder() {
        assert_eq!(GAP, design::SM);
        assert_eq!(PAD_Y, design::HALF);
        assert_eq!(ICON, 16.0, "the picture is the icon size of the set");
        assert_eq!(TILE, ICON_BUTTON);
        assert!(DOT < 8.0, "a dot under eight points is a round thing that the rule of the capsules allows");
        assert!(TITLE > NOTE && TITLE_LINE > NOTE_LINE);
    }
}
