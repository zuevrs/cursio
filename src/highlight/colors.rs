//! Which colour each kind of code is, in a theme: the one part of `highlight` that has a window behind it.
//!
//! The owner dislikes many colours, so the code is coloured as little as will do: four hues (the keywords, the strings, the
//! numbers and named values, the types and the keys), a fifth for the names of what is called (a command's name in a shell, as
//! Cursor sets it), comments that recede, a diff's two colours, signs (`&&`, `|`, `=`) in a quiet tint of the keywords' hue, and
//! everything else in the text's own colour. Where the hues come from: the accent, the green and the amber that the window
//! already uses for "fine" and "careful", the orange that it uses for an agent that waits, and the violet of the scheme's own
//! ANSI palette, so that none of the sixteen schemes is edited for this. Each is then moved along its lightness (and no more)
//! until it can be read on the ground of a code block (`fit`), the way a number of the window's other colours are held to a
//! contrast.

use super::Kind;
#[cfg(test)]
use crate::theme::Appearance;
use crate::theme::{Theme, contrast, luminance, mix, to_hsla};
use gpui_kit::Hsla;
#[cfg(test)]
use gpui_kit::rgb;

/// How much contrast the words of code have against the block's ground, as the web counts it (WCAG's AA for small text).
pub const READABLE: f32 = 4.5;
/// How much a comment has: it is meant to recede, and it is read all the same.
pub const MUTED: f32 = 3.2;

/// How far apart two hues of the palette are at least, in the sum of the differences of red, green and blue (each from 0 to 1): less
/// is two lamps of one colour.
const APART: f32 = 0.2;

/// How far from the four hues that were there first the orange of the names must be: a light scheme reads its amber numbers at 4.5 to 1 as a deep brown,
/// and an orange that is read as well is a deep orange, so the two stand nearer than the hues of the first four (0.15 to 0.25 where they could be 0.33 on
/// a dark one); less than this is a name that is the colour of something else.
const NEAR: f32 = 0.12;

/// How much of the text's colour the signs have in them: the keywords' hue, a step quieter, so that the `=` and the `-` of a block of code do not stand as
/// loud as its `if` and its `fn`.
const SIGN_QUIET: f32 = 0.35;

/// How far apart two colours are: the sum of the differences of their red, green and blue.
fn apart(one: Hsla, other: Hsla) -> f32 {
    let (a, b) = (one.to_rgb(), other.to_rgb());
    (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs()
}

/// The colours of the kinds of code, in a theme and on a ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// What the block is filled with, and what everything that has no colour of its own is written in.
    pub ground: Hsla,
    pub text: Hsla,
    pub keyword: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    /// Types, and what is said about a thing (attributes, keys, variables).
    pub kind: Hsla,
    /// The names of what is called or declared (a command's name in a shell, the `main` of `fn main`).
    pub function: Hsla,
    /// The signs that join and compare (`&&`, `|`, `=`, `->`): the keywords' hue, quieter.
    pub operator: Hsla,
    pub comment: Hsla,
    pub doc: Hsla,
    pub added: Hsla,
    pub removed: Hsla,
}

impl Palette {
    /// The colour of a kind.
    pub fn color(&self, kind: Kind) -> Hsla {
        match kind {
            Kind::Keyword | Kind::Control | Kind::Tag => self.keyword,
            Kind::String | Kind::Escape => self.string,
            Kind::Number | Kind::Constant => self.number,
            Kind::Type | Kind::Attribute | Kind::Property | Kind::Variable => self.kind,
            Kind::Comment => self.comment,
            Kind::DocComment => self.doc,
            Kind::Added => self.added,
            Kind::Removed => self.removed,
            Kind::Function => self.function,
            Kind::Operator => self.operator,
            Kind::Punct | Kind::Plain => self.text,
        }
    }

    /// Whether a kind is drawn in the text's own colour (a run of it needs no style).
    pub fn is_text(&self, kind: Kind) -> bool {
        matches!(kind, Kind::Punct | Kind::Plain)
    }

    /// Every kind that has a colour of its own, as the tests walk them.
    #[cfg(test)]
    pub const KINDS: [Kind; 19] = [
        Kind::Plain,
        Kind::Keyword,
        Kind::Control,
        Kind::String,
        Kind::Escape,
        Kind::Number,
        Kind::Comment,
        Kind::DocComment,
        Kind::Function,
        Kind::Type,
        Kind::Constant,
        Kind::Operator,
        Kind::Punct,
        Kind::Attribute,
        Kind::Property,
        Kind::Variable,
        Kind::Tag,
        Kind::Added,
        Kind::Removed,
    ];
}

/// What a block of code is filled with: a little of the text over the pane that the conversation is read on (which the chat has
/// as one colour per family: the card of a pane lets the window through, so this is what it comes to).
#[cfg(test)]
pub fn ground(theme: &Theme) -> Hsla {
    let pane: Hsla = match theme.appearance {
        Appearance::Dark => rgb(0x23232a).into(),
        Appearance::Light => rgb(0xe0e0e1).into(),
    };
    mix(pane, theme.text, 0.05)
}

/// `ink` with its lightness moved, in steps of a hundredth and as far as it takes (never further), until it is `least` to 1
/// against `ground`: lighter on a dark ground, darker on a light one. Its hue and its saturation are kept. Where no lightness will
/// do (it cannot happen on a ground that is not a mid grey) it ends at black or white.
pub fn fit(ink: Hsla, ground: Hsla, least: f32) -> Hsla {
    let ink = Hsla { a: 1.0, ..ink };
    if contrast(ink, ground) >= least {
        return ink;
    }
    // The extreme to go to: the one that is farther from the ground in light (0.179 is where black and white are equally far).
    let towards = if luminance(ground) > 0.179 { 0.0 } else { 1.0 };
    for step in 1..=100 {
        let l = ink.l + (towards - ink.l) * (step as f32 / 100.0);
        let moved = Hsla { l, ..ink };
        if contrast(moved, ground) >= least {
            return moved;
        }
    }
    Hsla { l: towards, s: 0.0, ..ink }
}

/// The colours of the theme's code, on the ground that `ground` says.
#[cfg(test)]
pub fn palette(theme: &Theme) -> Palette {
    palette_on(theme, ground(theme))
}

/// The colours of the theme's code on a ground of the caller's (the chat knows what its blocks are filled with).
pub fn palette_on(theme: &Theme, ground: Hsla) -> Palette {
    let text = fit(theme.text, ground, READABLE);
    // A touch of the text in each hue keeps four colours from being four lamps.
    let hue = |color: Hsla| fit(mix(color, text, 0.10), ground, READABLE);
    // accent: own-colour — the keyword colour of the syntax colouring is the look's accent
    let (keyword, string, number) = (hue(theme.accent), hue(theme.ok), hue(theme.warn));
    // Types come in the scheme's violet, unless that is a hue taken already (in Rose Pine the accent is the violet): then its cyan,
    // then its blue, and the violet again where none is apart from the three.
    let kind = [5, 4, 6]
        .into_iter()
        .map(|at| hue(to_hsla(theme.term.ansi[at])))
        .find(|candidate| [keyword, string, number].iter().all(|taken| apart(*candidate, *taken) > APART))
        .unwrap_or_else(|| hue(to_hsla(theme.term.ansi[5])));
    // Names are the orange of the window's own "waits" (Cursor's shell card has its command names so). Where a scheme reads that orange too near another hue (an
    // amber that is deep on paper, an accent that is itself orange), the amber-red of "careful" is next, and the red of "failed" the last: each is looked at only if the one before was not enough.
    let taken = [keyword, string, number, kind];
    let function = first_apart([theme.waiting, mix(theme.warn, theme.danger, 0.5), theme.danger].into_iter().map(hue), &taken).unwrap_or(text);
    // The signs are the keywords' hue with some of the text in it.
    let operator = fit(mix(keyword, text, SIGN_QUIET), ground, READABLE);
    Palette {
        ground,
        text,
        keyword,
        string,
        number,
        kind,
        function,
        operator,
        comment: fit(mix(ground, text, 0.50), ground, MUTED),
        doc: fit(mix(ground, text, 0.62), ground, READABLE),
        added: hue(theme.diff_add()),
        removed: hue(theme.diff_del()),
    }
}

/// How much room a colour has among others: the least of its distances (`apart`) from them.
fn room(colour: Hsla, among: &[Hsla]) -> f32 {
    among.iter().map(|other| apart(colour, *other)).fold(f32::MAX, f32::min)
}

/// The first of `candidates` that is more than `NEAR` from every colour of `taken`, and, where none is, the one that has the most room (the first of two that have as
/// much); nothing where there is no candidate. The candidates are looked at one by one and the ones after the first that will do are never made: a hue is worked out by
/// `fit`, which is the dearest thing the palette does.
fn first_apart(candidates: impl IntoIterator<Item = Hsla>, taken: &[Hsla]) -> Option<Hsla> {
    let mut best: Option<(f32, Hsla)> = None;
    for candidate in candidates {
        let room = room(candidate, taken);
        if room > NEAR {
            return Some(candidate);
        }
        if best.is_none_or(|(most, _)| room > most) {
            best = Some((room, candidate));
        }
    }
    best.map(|(_, colour)| colour)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;

    fn solid(hex: u32) -> Hsla {
        rgb(hex).into()
    }

    #[test]
    fn fit_leaves_what_can_be_read_and_moves_the_rest_only_in_lightness() {
        let dark = solid(0x23232a);
        let fine = solid(0xd0d0d0);
        assert_eq!(fit(fine, dark, READABLE), Hsla { a: 1.0, ..fine });
        let dim = solid(0x303040);
        let moved = fit(dim, dark, READABLE);
        assert!(contrast(moved, dark) >= READABLE, "{}", contrast(moved, dark));
        assert!(moved.l > dim.l && (moved.h - dim.h).abs() < 1e-6 && (moved.s - dim.s).abs() < 1e-6);
        // The light ground goes the other way.
        let light = solid(0xe0e0e1);
        let pale = solid(0xe8e0a0);
        let deeper = fit(pale, light, READABLE);
        assert!(contrast(deeper, light) >= READABLE && deeper.l < pale.l);
        // The least that is moved: one step (a hundredth of the way) back towards where it began would not have been enough.
        let step = (0.0 - pale.l) / 100.0;
        let back = Hsla { l: deeper.l - step, ..deeper };
        assert!(contrast(back, light) < READABLE);
    }

    #[test]
    fn fit_ends_at_black_or_white_where_nothing_else_will_do() {
        // A mid grey ground that no colour reaches 21:1 on.
        let mid = solid(0x777777);
        let moved = fit(solid(0x808080), mid, 21.0);
        assert!(moved.l == 0.0 || moved.l == 1.0);
    }

    #[test]
    fn every_kind_can_be_read_in_every_scheme() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let palette = palette(&theme);
            for kind in Palette::KINDS {
                let least = if kind == Kind::Comment { 3.0 } else { READABLE };
                let ratio = contrast(palette.color(kind), palette.ground);
                assert!(ratio >= least, "{}: {kind:?} is {ratio:.2} to 1 on the block's ground, which is under {least}", scheme.id);
            }
        }
    }

    #[test]
    fn the_four_hues_are_four_and_the_comment_recedes() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let palette = palette(&theme);
            let hues = [palette.keyword, palette.string, palette.number, palette.kind];
            for (at, one) in hues.iter().enumerate() {
                for other in &hues[at + 1..] {
                    let apart = apart(*one, *other);
                    assert!(apart > 0.15, "{}: two of the four hues are almost one colour ({apart:.3})", scheme.id);
                }
            }
            assert!(
                contrast(palette.comment, palette.ground) < contrast(palette.text, palette.ground),
                "{}: a comment is not quieter than the text",
                scheme.id
            );
        }
    }

    #[test]
    fn the_ground_is_what_the_chat_fills_its_blocks_with() {
        // The chat's own pane (`chat_ui::pane`): two colours, one for each family, and the block's fill is a twentieth of the text over it.
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let pane = match theme.appearance {
                Appearance::Dark => solid(0x23232a),
                Appearance::Light => solid(0xe0e0e1),
            };
            assert_eq!(ground(&theme), mix(pane, theme.text, 0.05));
        }
    }

    #[test]
    fn the_first_hue_that_has_room_is_taken_and_the_ones_after_it_are_never_made() {
        let (red, near_red, blue) = (solid(0xff0000), solid(0xf80808), solid(0x0000ff));
        // The first is far from what is taken: it is the one. The first is the colour of something taken, and the second is not.
        assert_eq!(first_apart([blue, red], &[red]), Some(blue));
        assert_eq!(first_apart([near_red, blue], &[red]), Some(blue));
        // None has room: the one with the most is taken, and of two that have as much the first.
        let (nearer, near) = (solid(0xf80000), solid(0xf00000));
        assert_eq!(first_apart([nearer, near], &[red]), Some(near));
        assert_eq!(first_apart([near, nearer], &[red]), Some(near), "the one that is nearer to what is taken is left, whichever is first");
        assert_eq!(first_apart([near, near], &[red]), Some(near));
        assert_eq!(first_apart(Vec::new(), &[red]), None, "no candidate, nothing");
        assert_eq!(first_apart([red], &[]), Some(red), "nothing is taken: the first will do");
        // The candidates are made one at a time: the iterator is read as far as it takes.
        let pulled = std::cell::Cell::new(0);
        let lazy = [blue, red, red].into_iter().inspect(|_| pulled.set(pulled.get() + 1));
        assert_eq!(first_apart(lazy, &[red]), Some(blue));
        assert_eq!(pulled.get(), 1, "the second and the third were never taken out of the list");
    }

    #[test]
    fn the_names_of_what_is_called_are_not_the_colour_of_another_hue_in_any_scheme() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let palette = palette(&theme);
            let first_four = [palette.keyword, palette.string, palette.number, palette.kind];
            let room = room(palette.function, &first_four);
            assert!(room > NEAR, "{}: the names are the colour of another hue ({room:.3})", scheme.id);
        }
    }

    #[test]
    fn a_kind_that_is_drawn_in_the_text_has_the_text_and_every_other_has_a_colour_of_its_own_in_every_scheme() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let palette = palette(&theme);
            for kind in Palette::KINDS {
                let colour = palette.color(kind);
                if palette.is_text(kind) {
                    assert_eq!(colour, palette.text, "{}: {kind:?} is drawn in the text and is not the text", scheme.id);
                } else {
                    assert_ne!(colour, palette.text, "{}: {kind:?} has a style of its own and the colour of the text", scheme.id);
                }
            }
        }
    }
}
