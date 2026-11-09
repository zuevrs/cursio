//! The raised tile (`build147`, `agent_icons = "tile"`, the owner's ask A565 of 2026-11-05 after a picture of Rex Beta, and MonoCode's `tab_tile.rs`
//! beside it): a card with a gradient ground, a faint sheen over its top, a hairline rim and, when it stands in front, a hand's breadth of lift.
//! This file is what a card is MADE of (the colours, once the program, the theme and the rule of `tab_icon_colour` are known); how the card is drawn
//! is `widgets::tile_card`, and how several stand one behind the other is `mark::stack`.
//!
//! What goes into a card, and where each number comes from (`build147_tab_tile_stacks` measured Rex's picture):
//! - A SHELL is a dark card with a bright prompt, the same in both themes, as Rex draws it (`#3A3A3C` to `#1C1C1E` is MonoCode's; the prompt is the green
//!   measured on Rex's own, (124, 223, 132), and it reads 6.6 : 1 on the card, so it is taken in both themes).
//! - An agent that has a colour on its card (`vendors`, `MarkInk`) is that colour: a solid one is the card's ground from itself down to a deeper shade of
//!   itself, a gradient is its own stops, narrowed from the light end until one ink reads on the whole ground. Nothing is invented: a card whose colour no
//!   ink reads on at `READS` is a neutral card, whatever it looks like.
//! - A mark with no colour of its own (a Mono card, a program, a file, a view) is a NEUTRAL card with one ink, the theme's text (MonoCode's `tile_ink`).
//! - Where the rule of `tab_icon_colour` says the colour does not show, every card is neutral and its ink is the muted one: ONE ink for the whole stack.
//! - A card behind is a shade deeper than the one before it (`DEEPER`, MonoCode's step).
//! - The cards of a stack in the looks that are not the raised tile are `flat_card`s (m1): the look's own plate, flat, with this rim and this step, and nothing else.

use super::{Painted, READS, flat_colour};
use crate::theme::{Appearance, Theme, contrast, mix, over};
use crate::vendors::MarkInk;
use gpui_kit::{Background, Hsla, black, hsla, linear_color_stop, linear_gradient, rgb, white};

/// The top and the bottom of a dark shell's card (MonoCode's `terminal_tile`), and the prompt drawn on it (Rex's own green, measured on the owner's picture).
const SHELL_TOP: u32 = 0x3A3A3C;
const SHELL_BOTTOM: u32 = 0x1C1C1E;
const SHELL_PROMPT: u32 = 0x7CDF84;

/// The dark ink that is drawn on a light ground (what `widgets::on_tint` draws on amber and lime).
const DARK_INK: u32 = 0x14181D;

/// How much lighter than its ground the top of a card is made by the white that lies over it, by the kind of card (MonoCode: 0.16 on a colour, 0.05 on a
/// dark neutral, 0.35 on a light one), and how far down the card that white reaches before it is gone.
const SHEEN_COLOUR: f32 = 0.16;
const SHEEN_DARK: f32 = 0.05;
const SHEEN_LIGHT: f32 = 0.35;
const SHEEN_SHELL: f32 = 0.08;
pub const SHEEN_REACH: f32 = 0.55;

/// How much lighter a card of a solid colour is deeper than its top: the bottom is the colour taken this far towards black.
const DEEPEN: f32 = 0.18;

/// The step in lightness from a card to the one behind it (MonoCode's: each step back is 0.03 deeper, in the HSL lightness that its neutral cards are made in).
pub const DEEPER: f32 = 0.03;

/// The part of the card's height that its picture covers, from the top: the picture is `controls::in_tile` of 0.56 of the card and stands in the middle, so the
/// ground that it must read on runs from 0.22 to 0.78 of the height.
pub const PICTURE_FROM: f32 = 0.22;
pub const PICTURE_TO: f32 = 0.78;

/// What a card is made of besides the ground its picture stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    /// The ground, from the top of the card to its bottom.
    pub top: Hsla,
    pub bottom: Hsla,
    /// How much white lies over the top of the card (0 to 1); it is gone `SHEEN_REACH` of the way down.
    pub sheen: f32,
    /// The hairline round the card, a solid colour: the ink's own pole taken towards the ground, so that it reads against the card and not against what the card
    /// is on (Rex's is white round a dark card and round a coloured one).
    pub rim: Hsla,
    /// What the card in front casts a point below itself (`lifted`: only the card in front casts).
    pub lift: Hsla,
}

impl Card {
    /// The ground as the window paints it.
    pub fn ground(self) -> Background {
        linear_gradient(180.0, linear_color_stop(self.top, 0.0), linear_color_stop(self.bottom, 1.0))
    }

    /// The white that lies over the top of the card: from `sheen` of white to nothing, `SHEEN_REACH` of the way down.
    pub fn glaze(self) -> Background {
        linear_gradient(180.0, linear_color_stop(Hsla { a: self.sheen, ..white() }, 0.0), linear_color_stop(Hsla { a: 0.0, ..white() }, SHEEN_REACH))
    }

    /// The colour of the ground at `at` (0 at the top, 1 at the bottom) with the sheen on it: what a picture at that height is drawn on.
    pub fn under(self, at: f32) -> Hsla {
        let ground = mix(self.top, self.bottom, at.clamp(0.0, 1.0));
        let white_at = (self.sheen * (1.0 - at / SHEEN_REACH)).max(0.0);
        mix(ground, white(), white_at)
    }

    /// How well `ink` reads on the whole height that the picture covers: the least of the ratios at its top, its middle and its bottom (a see-through ink is laid on
    /// the ground first, as it is when it is drawn).
    pub fn reads(self, ink: Hsla) -> f32 {
        [PICTURE_FROM, 0.5, PICTURE_TO].into_iter().map(|at| { let ground = self.under(at); contrast(over(ink, ground), ground) }).fold(f32::MAX, f32::min)
    }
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

/// The hairline of a card: the colour of the ink taken towards the ground. A light ink (on a dark or coloured card) gives Rex's near-white line on the light
/// theme and a softer one on the dark; a dark ink (on a light card) gives a darker line, 0.30 of the way, because on the light schemes a white card is within
/// 1.5 : 1 of the chip it lies on and it is the rim that stands it off (`tile_look_tests` walks every scheme and wants 1.2 : 1).
fn rim_of(top: Hsla, bottom: Hsla, on: Hsla, theme: Theme) -> Hsla {
    let light_ink = crate::theme::luminance(on) > 0.5;
    let towards = match (light_ink, dark(theme)) {
        (true, true) => 0.28,
        (true, false) => 0.90,
        (false, _) => 0.30,
    };
    mix(mix(top, bottom, 0.5), solid(on), towards)
}

/// What the card in front casts: black at 0.10 on the light theme and 0.30 on the dark (MonoCode's).
fn lift_of(theme: Theme) -> Hsla {
    Hsla { a: if dark(theme) { 0.30 } else { 0.10 }, ..black() }
}

fn painted_card(top: Hsla, bottom: Hsla, sheen: f32, on: Hsla, theme: Theme) -> Painted {
    let card = Card { top, bottom, sheen, rim: rim_of(top, bottom, on, theme), lift: lift_of(theme) };
    Painted { plate: mix(top, bottom, 0.5), shaded: false, on, bands: None, card: Some(card) }
}

/// How much of the raised tile's lift a card of the flat stack keeps (m1, A681 «одинаковые»: no sheen, no lift, no gradient): none. The lift stays as this ONE number so that it can be
/// put back with a word, 1.0 being the raised tile's own (`lift_of`: black at 0.30 on the dark theme and 0.10 on the light one, a point lower, the card in front only).
pub const LIFT: f32 = 0.0;

/// The hairline of a flat card: its plate taken 0.28 of the way to the theme's text on the dark themes and 0.30 on the light ones, the two numbers `rim_of` gives a card that is
/// inked in the text, whatever the picture on the flat card is (a card behind has no picture that it could take its colour from).
fn flat_rim(plate: Hsla, theme: Theme) -> Hsla {
    mix(plate, solid(theme.text), if dark(theme) { 0.28 } else { 0.30 })
}

/// The card of a stack in the looks that are not the raised tile (m1, A681 «стопки везде … одинаковые»): the plate the look chose for the mark, flat, a shade deeper for each card in
/// front of it (`DEEPER`), and a hairline rim of its own, so that a card behind shows its edge against the one before it. It has no gradient and no sheen, and casts the lift only as
/// far as `LIFT` says. The picture on it, and the bands of an original that is a gradient, are the look's own.
pub fn flat_card(paint: Painted, depth: usize, theme: Theme) -> Painted {
    let plate = behind(solid(paint.plate), depth);
    let lift = lift_of(theme);
    let card = Card { top: plate, bottom: plate, sheen: 0.0, rim: flat_rim(plate, theme), lift: Hsla { a: lift.a * LIFT, ..lift } };
    Painted { plate, shaded: false, card: Some(card), ..paint }
}

/// The neutral card: MonoCode's lightness, 0.27 to 0.20 on the dark theme and 1.0 to 0.93 on the light, the hue and the saturation of the theme's own card
/// (held to 0.08, so that a scheme with a colour tints it and does not paint it). Its ink is `ink`.
pub fn neutral(theme: Theme, ink: Hsla, depth: usize) -> Painted {
    let (top, bottom) = if dark(theme) { (0.27, 0.20) } else { (1.0, 0.93) };
    let (h, s) = (theme.card.h, theme.card.s.min(0.08));
    let at = |l: f32| behind(hsla(h, s, l, 1.0), depth);
    painted_card(at(top), at(bottom), if dark(theme) { SHEEN_DARK } else { SHEEN_LIGHT }, ink, theme)
}

/// The dark card of a shell, with its prompt: the same in both themes. Its rim is the white line of any dark card (Rex's), not a line of the prompt's green: a
/// green edge round a shell looked like a state, and the prompt is only the picture on it.
pub fn shell(theme: Theme, depth: usize) -> Painted {
    let at = |colour: u32| behind(rgb(colour).into(), depth);
    Painted { on: rgb(SHELL_PROMPT).into(), ..painted_card(at(SHELL_TOP), at(SHELL_BOTTOM), SHEEN_SHELL, white(), theme) }
}

/// The ink that reads best on a ground: white or the dark of `on_tint`, whichever has the greater least ratio over the picture's height, and that ratio.
fn best_ink(top: Hsla, bottom: Hsla) -> (Hsla, f32) {
    let ground = Card { top, bottom, sheen: SHEEN_COLOUR, rim: top, lift: top };
    [white(), rgb(DARK_INK).into()]
        .into_iter()
        .map(|ink| (ink, ground.reads(ink)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((white(), 0.0))
}

/// The ground and the ink of a mark that has a colour of its own, or `None` where no ink reads on it at `READS` (the mark is then a neutral card):
/// a solid colour is itself above and itself taken `DEEPEN` towards black below; a gradient is its own stops, narrowed from the light end to the first pair on
/// which WHITE reads (Codex's lavender goes and its blue stays, with a white mark as its own icon has), and only where white reads on none is it the first
/// pair on which the dark ink does.
pub fn ground_of(ink: MarkInk) -> Option<(Hsla, Hsla, Hsla)> {
    let stop = |number: u32| -> Hsla { rgb(number).into() };
    let pairs: Vec<(Hsla, Hsla)> = match ink {
        MarkInk::Mono => return None,
        MarkInk::Solid(number) => vec![(stop(number), mix(stop(number), black(), DEEPEN))],
        MarkInk::Gradient(stops) => match stops {
            [] => return None,
            [only] => vec![(stop(*only), mix(stop(*only), black(), DEEPEN))],
            _ => (0..stops.len() - 1).map(|from| (stop(stops[from]), stop(stops[stops.len() - 1]))).collect(),
        },
    };
    let white_reads = pairs.iter().find(|(top, bottom)| Card { top: *top, bottom: *bottom, sheen: SHEEN_COLOUR, rim: *top, lift: *top }.reads(white()) >= READS);
    if let Some((top, bottom)) = white_reads {
        return Some((*top, *bottom, white()));
    }
    pairs.into_iter().find_map(|(top, bottom)| {
        let (on, ratio) = best_ink(top, bottom);
        (ratio >= READS).then_some((top, bottom, on))
    })
}

/// A card of a colour, behind `depth` cards.
fn coloured(top: Hsla, bottom: Hsla, on: Hsla, theme: Theme, depth: usize) -> Painted {
    painted_card(behind(top, depth), behind(bottom, depth), SHEEN_COLOUR, on, theme)
}

/// The grey of a shell, which is nobody's colour: a mark handed it has none of its own.
fn colourless(ink: MarkInk) -> bool {
    match ink {
        MarkInk::Mono => true,
        MarkInk::Solid(number) => number == crate::workspace::SHELL_GREY,
        MarkInk::Gradient(_) => flat_colour(ink).is_none(),
    }
}

/// What a mark is drawn as in the tile look. `shell` is the prompt of a shell, `ink` what the mark's card (or a person's choice) says it is inked in,
/// `colour` whether the rule of `tab_icon_colour` lets the colour show, and `depth` how many cards stand in front of this one (0 is the front).
pub fn painted(ink: MarkInk, shell_prompt: bool, theme: Theme, colour: bool, depth: usize) -> Painted {
    if !colour {
        return neutral(theme, theme.text_dim, depth);
    }
    if shell_prompt {
        return shell(theme, depth);
    }
    if colourless(ink) {
        return neutral(theme, theme.text, depth);
    }
    match ground_of(ink) {
        Some((top, bottom, on)) => coloured(top, bottom, on, theme, depth),
        None => neutral(theme, theme.text, depth),
    }
}
