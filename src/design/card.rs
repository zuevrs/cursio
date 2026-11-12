//! The anatomy of a card, said once.
//!
//! The colour of a card was always a token (`Tone`, `edge`, `divider`); its measures were not. The hover card of a tab, the family card of a
//! Thread, a card of the Board, the Usage card and the New Task sheet were each some dozens of numbers written in place: two corners for
//! one role, six paddings (4, 9 by 11, 12, 14, 16), the name of a card in five sizes, a line drawn three ways, an edge drawn three ways and
//! four recipes for a button. That is why no two of them looked as if they were of one window. The owner chose the calm way of
//! `design11_cards` for all of them (2026-10-21, way A), and this module is that way, as numbers and as the four parts that every card is
//! made of:
//!
//! - the FRAME (`frame`): one corner, the tone's fill and what the tone casts, and the edge, which is the ring (`Surface::edge`: 7 per cent of the
//!   text, 12 on what floats) and not a border. Nothing else is drawn round a card: `look_rules` reads the files of the cards for a `border_1` and for a shadow
//!   written by hand;
//! - the HEAD (`head`): the name, `HEAD` over `HEAD_LINE` and medium, and under it the lines of `SUB` over `SUB_LINE` that say how the
//!   card stands (`sub`);
//! - the FACTS (`fact`, with `label` and `sub`): a label over its words, both from the one left edge of the card, so there is no column of
//!   labels to be off; and no line between one fact and the next, the room `GAP` says where one ends;
//! - the FOOT (`foot`): the card's own actions at its bottom right, the main one last, and nothing else in that row.
//!
//! The padding of a card is `PAD` all round (a sheet, a card that holds a form, has `SHEET_PAD`); its parts stand `GAP` apart, the rows of
//! a list in it `ROW_GAP` apart and `ROW` high. A card that stands alone, over the window or on a pane, has the corner `CORNER`, and a card
//! that stands in a tray of cards (a lane of the Board) has `CORNER_IN`, so that the corner inside a box is the box's less the room between.
//!
//! The numbers are `const`s, not a table read at run time: `look_rules` follows a name to its number, and a card has no way to ask for
//! another one. The colour of the words is the caller's (the line that says a tab waits for you is the colour of waiting), and so is the
//! padding: `frame` has none, because a card's parts may carry their own (a list that goes to the edge).
//!
//! A file of `workspace/` has a module of its own named `card` (the two panels), which its `use super::*` brings in: it takes this one as
//! `use crate::design::card as anatomy;`.

use super::{MD, R_PANEL, SM, Surface as _, Tone, XS};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{AnyElement, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div};

/// The corner of a card that stands alone, over the window or on a pane: a hover card, a popover, a sheet, the card of a family
/// (`design::R_PANEL`).
pub const CORNER: f32 = R_PANEL;
/// The corner of a card that stands in a tray of cards, a lane of the Board (`design::R_CONTROL`): the tray's own is `CORNER`, and a
/// corner inside a box is the box's less the room between, taken down to the ladder. The cards of the Board have it.
pub const CORNER_IN: f32 = super::R_CONTROL;
/// The padding of a card on all four sides (`design::MD`).
pub const PAD: f32 = MD;
/// The padding of a sheet, the card that comes down over the window and holds a question (`design::LG`): the question of an archive, a merge
/// or a cleanup.
pub const SHEET_PAD: f32 = super::LG;
/// The room between the parts of a card, the head, a list, the facts and the foot (`design::SM`).
pub const GAP: f32 = SM;
/// The room between the rows of a list in a card (`design::XS`).
pub const ROW_GAP: f32 = XS;
/// How tall a row of a list in a card is: the height of a control (`controls::CONTROL`, which this module does not name because the
/// frame is built before the controls; a test says they are one number).
pub const ROW: f32 = 28.0;
/// The name of a card: its size and its line. It is medium and in the text's own ink.
pub const HEAD: f32 = 14.0;
pub const HEAD_LINE: f32 = 20.0;
/// The second size of a card: the line under its name that says how it stands, and the words of a fact.
pub const SUB: f32 = 12.0;
pub const SUB_LINE: f32 = 16.0;

/// A label over the words of a fact: the one size below the second, in the faint ink, so that the words are what is read.
const LABEL: f32 = 11.0;
const LABEL_LINE: f32 = 14.0;
/// The room between a label and its words, and between a name and the lines under it: less than `GAP`, so that each pair reads as one.
const LABEL_GAP: f32 = 1.0;
const LINE_GAP: f32 = 2.0;

/// The frame of a card: its corner, the tone's fill with what the tone casts, and the edge (the ring that takes no room, 7 per cent of the
/// text on a pane and 12 on what floats, so the box that is seen is the box a script reads). A column, because every card is one. No border
/// and no shadow of its own is said after this: a shadow said later would replace both the tone's and the ring.
pub fn frame(theme: &Theme, tone: Tone) -> Div {
    div().flex().flex_col().rounded(px(CORNER)).tone(theme, tone).edge(theme, tone)
}

/// The frame of a sheet, the card that comes down over the window and a scrim (the agent sheet, the picker sheets of omp, the question of an Archive Task): the frame
/// of a card of what floats with the far shadow of a sheet (`SHADOW_SHEET`) in place of the tight one that a card casts, which keeps it apart
/// from the window it covers; the corner and the ring are the card's.
pub fn sheet_frame(theme: &Theme) -> Div {
    div().flex().flex_col().rounded(px(CORNER)).sheet_tone(theme).edge(theme, Tone::Floating)
}

/// The name of a card, on one line that is cut with an ellipsis.
fn title(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(HEAD))
        .line_height(px(HEAD_LINE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text)
        .child(text.into())
}

/// The head of a card: its name, and under it the lines that say how it stands, each made with `sub` (a line that says a tab waits is in
/// the colour of waiting; one that is only a note is quiet).
pub fn head(theme: &Theme, text: impl Into<SharedString>, lines: impl IntoIterator<Item = Div>) -> Div {
    div().flex().flex_col().gap(px(LINE_GAP)).child(title(theme, text)).children(lines)
}

/// A line of the second size in the ink it is given: the line under the name of a card, and the words of a fact. It wraps; a caller that
/// wants it cut says how many lines.
pub fn sub(ink: Hsla) -> Div {
    div().min_w_0().text_size(px(SUB)).line_height(px(SUB_LINE)).text_color(ink)
}

/// The label of a fact, on one line that is cut with an ellipsis.
pub fn label(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().text_size(px(LABEL)).line_height(px(LABEL_LINE)).text_color(theme.text_faint).child(text.into())
}

/// A fact: its label over its words (`label` and `sub`), the one left edge for both. The room between one fact and the next is the
/// parent's `GAP`, which is more than the room inside a fact.
pub fn fact(label: impl IntoElement, words: impl IntoElement) -> Div {
    div().flex().flex_col().gap(px(LABEL_GAP)).child(label).child(words)
}

/// The foot of a card: the card's own actions in one row at its bottom right, in the order they are given, so the main one is last.
pub fn foot(actions: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().items_center().justify_end().gap(px(GAP)).children(actions)
}

/// The foot of a card whose actions do not fit one row at the card's width (`Not now` and `Update and end the panes` came to 307 points in a row in a card that has 288 inside,
/// as the window test of the update card measured): the same actions one over the other at the right, in the order they are given, so the main one is the lowest and at the corner.
pub fn foot_column(actions: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().flex_col().items_end().gap(px(GAP)).children(actions)
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;
