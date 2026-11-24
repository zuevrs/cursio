//! The card of a stack (m1, A681 of 2026-11-09: «стопки везде должны быть … одинаковые»): when a tab has several panes, each pane is one card of a stack, and a card is the same
//! thing in both looks of `agent_icons`: the plate that the look chose for the mark, flat, a shade deeper for each card in front of it, with a hairline rim. It has no gradient, no
//! sheen and no lift. How a card is drawn is `widgets::tile_card`; how several stand one behind the other is `mark::stack`; a mark that stands for one pane has none of this.
//!
//! The numbers and where they come from:
//! - A card behind is a shade deeper than the one before it (`DEEPER`, MonoCode's step).
//! - The rim is the plate taken 0.28 of the way to the theme's text on the dark themes and 0.30 on the light ones: on the light schemes a quiet plate is within 1.5 : 1 of the chip it
//!   lies on and it is the rim that stands it off (`mark::stack_tests` walks every scheme and wants 1.2 : 1).
//! - The lift that the first raised card of the strip cast (black at 0.30 on the dark theme and 0.10 on the light one, a point lower, the front card only) stays as ONE number, `LIFT`,
//!   which is 0, so that it can be put back with a word if the flat stack looks weak.

use super::Painted;
use crate::theme::{Appearance, Theme};
use gpui_kit::{Hsla, black};

/// The step in lightness from a card to the one behind it (MonoCode's: each step back is 0.03 deeper, in the HSL lightness of the plate).
pub const DEEPER: f32 = 0.03;

/// How much of the lift of `lift_of` a card of the stack keeps: none (A681: no lift, no gradient, no sheen). 1.0 would give the front card its old shadow back.
pub const LIFT: f32 = 0.0;

/// What a card of a stack is made of besides its plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    /// The hairline round the card, a solid colour: the card's plate taken towards the text, so that it reads against the card and not against what the card is on.
    pub rim: Hsla,
    /// What the card in front casts a point below itself (`lifted`: only the card in front casts); nothing while `LIFT` is 0.
    pub lift: Hsla,
}

fn dark(theme: Theme) -> bool {
    theme.appearance == Appearance::Dark
}

fn solid(colour: Hsla) -> Hsla {
    Hsla { a: 1.0, ..colour }
}

/// A colour `depth` steps behind the front: the same colour `DEEPER` less light for each step.
fn behind(colour: Hsla, depth: usize) -> Hsla {
    Hsla { l: (colour.l - DEEPER * depth as f32).max(0.0), ..colour }
}

/// What the card in front would cast with `LIFT` at 1.0: black at 0.10 on the light theme and 0.30 on the dark (MonoCode's).
fn lift_of(theme: Theme) -> Hsla {
    Hsla { a: if dark(theme) { 0.30 } else { 0.10 }, ..black() }
}

/// The hairline of a card: the edge of the design on its plate (`design::edge_on`, 7 per cent of the text mixed into the plate), whatever the picture on the card is (a card behind has no
/// picture that it could take its colour from). It was the plate taken 0.28 of the way to the text on the dark themes and 0.30 on the light ones, a line of 69 to 113 of 255 round every mark of
/// the foot of the list and of every tab (his A1085c: «белые полосы … везде»); a card behind still shows its edge against the one before it by the shade of its plate (`DEEPER`).
fn rim_of(plate: Hsla, theme: Theme) -> Hsla {
    crate::design::edge_on(&theme, plate)
}

/// The card of a stack for a mark that the look painted as `paint`: the same plate, flat, a shade deeper for each card in front of it (`depth`, 0 is the front), and a hairline rim of
/// its own, so that a card behind shows its edge against the one before it. The picture on it, and the bands of an original that is a gradient, are the look's own.
pub fn flat_card(paint: Painted, depth: usize, theme: Theme) -> Painted {
    let plate = behind(solid(paint.plate), depth);
    let lift = lift_of(theme);
    let card = Card { rim: rim_of(plate, theme), lift: Hsla { a: lift.a * LIFT, ..lift } };
    Painted { plate, shaded: false, card: Some(card), ..paint }
}
