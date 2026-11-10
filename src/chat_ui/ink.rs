//! A command's output in the colours that it printed (`build227`, L5): a line that the agent said in colour is drawn by the card of its command with the runs of it in those colours.
//! The sixteen are the palette of the pane's look (`Theme::term`) and the 256 and the true colours are made as omp's own screen makes them (`tsp_view::ansi_256`), so that a
//! build is the same colour in the card as in the pane. What a command paints is held to what a card can read: a colour that does not read on the card is pulled toward the colour
//! of the text until it does, and one that is the card's own is let go, so that a command can neither hide a word of what it printed nor draw one that is not there. Nothing but a
//! colour, the weight, the slant and the underline is taken from it: a background, a reversal and a concealment never reach this far (`escapes::colours`).

use crate::escapes::{Fg, Inked, Style};
use crate::theme::{Theme, contrast, mix, to_hsla};
use gpui_kit::{FontStyle, FontWeight, HighlightStyle, Hsla, UnderlineStyle};
use std::ops::Range;

/// How well a colour has to read on the card: the ratio that large words need.
const READS: f32 = 3.0;

/// A colour that is this near to the card's own (a ratio under it) is the card's own: words in it would not be there.
const BLANK: f32 = 1.1;

/// The colour that a command asked for, in the palette of the Thread's look: none for the colour of the words round it.
fn colour_of(fg: Fg, theme: &Theme) -> Option<Hsla> {
    match fg {
        Fg::Plain => None,
        Fg::Ansi(n) => Some(to_hsla(theme.term.ansi[usize::from(n).min(15)])),
        Fg::Palette(n) => Some(crate::tsp_view::ansi_256(u32::from(n), theme)),
        Fg::Rgb(r, g, b) => Some(crate::tsp_view::rgb_parts(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0)),
    }
}

/// `colour` as it is drawn on `ground`: as it is when it reads there (3 : 1), none when it is the ground's own, and else pulled toward `text` in eighths as far as it takes to
/// read. The text reads on the ground, so the pull ends there at the latest.
pub(super) fn legible(colour: Hsla, ground: Hsla, text: Hsla) -> Option<Hsla> {
    let ratio = contrast(colour, ground);
    if ratio < BLANK {
        return None;
    }
    if ratio >= READS {
        return Some(colour);
    }
    (1..=8).map(|step| mix(colour, text, step as f32 / 8.0)).find(|pulled| contrast(*pulled, ground) >= READS).or(Some(text))
}

/// How one run is drawn: its colour held to the card, bold, in italics, underlined. Dim words keep their colour and stand in the dim of the card where they have none, as omp's own
/// screen sets them.
pub(super) fn style_of(style: &Style, theme: &Theme, ground: Hsla) -> HighlightStyle {
    let colour = colour_of(style.fg, theme).and_then(|colour| legible(colour, ground, theme.text));
    HighlightStyle {
        color: if style.dim { colour.or(Some(theme.text_dim)) } else { colour },
        font_weight: style.bold.then_some(FontWeight::BOLD),
        font_style: style.italic.then_some(FontStyle::Italic),
        underline: style.underline.then_some(UnderlineStyle { thickness: gpui_kit::px(1.0), color: None, wavy: false }),
        ..HighlightStyle::default()
    }
}

/// What is done to the parts of one line, as the text of GPUI is given it. The runs of a line come in order and apart, within its words and on the edges of letters; one that does
/// not (a server that is not this build may tell what it likes) is let go, so that a line is never drawn from numbers that point out of it. A run that comes to no change is none.
pub(super) fn highlights(line: &Inked, theme: &Theme, ground: Hsla) -> Vec<(Range<usize>, HighlightStyle)> {
    let (mut last, mut out) = (0, Vec::new());
    for (start, end, style) in &line.runs {
        if *start < last || start >= end || *end > line.text.len() || !line.text.is_char_boundary(*start) || !line.text.is_char_boundary(*end) {
            continue;
        }
        let drawn = style_of(style, theme, ground);
        if drawn != HighlightStyle::default() {
            out.push((*start..*end, drawn));
            last = *end;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::hsla;

    fn run(start: usize, end: usize, style: Style) -> (usize, usize, Style) {
        (start, end, style)
    }

    /// Every look that there is: the sixteen schemes.
    fn looks() -> Vec<Theme> {
        crate::theme::schemes::all().iter().map(Theme::from_scheme).collect()
    }

    fn red() -> Style {
        Style { fg: Fg::Ansi(1), ..Style::default() }
    }

    #[test]
    fn the_sixteen_are_the_palette_of_the_look_and_the_others_are_omps() {
        for theme in looks() {
            assert_eq!(colour_of(Fg::Plain, &theme), None);
            for n in 0..16u8 {
                assert_eq!(colour_of(Fg::Ansi(n), &theme), Some(to_hsla(theme.term.ansi[usize::from(n)])), "{n}");
            }
            assert_eq!(colour_of(Fg::Palette(196), &theme), Some(crate::tsp_view::ansi_256(196, &theme)));
            assert_eq!(colour_of(Fg::Palette(244), &theme), Some(crate::tsp_view::ansi_256(244, &theme)));
            assert_eq!(colour_of(Fg::Rgb(255, 0, 0), &theme), Some(crate::tsp_view::rgb_parts(1.0, 0.0, 0.0)));
        }
    }

    #[test]
    fn a_colour_that_reads_on_the_card_is_kept_one_that_does_not_is_pulled_toward_the_text_and_the_cards_own_is_let_go() {
        let (ground, text) = (hsla(0.0, 0.0, 0.10, 1.0), hsla(0.0, 0.0, 0.92, 1.0));
        // Red that reads.
        let bright = hsla(0.0, 0.8, 0.65, 1.0);
        assert!(contrast(bright, ground) >= READS);
        assert_eq!(legible(bright, ground, text), Some(bright));
        // A colour a hair from the card's own, and the card's own: none.
        assert_eq!(legible(ground, ground, text), None);
        assert_eq!(legible(hsla(0.0, 0.0, 0.105, 1.0), ground, text), None);
        // A dark blue on the dark card (the classic 4 of a terminal): it is pulled, and it reads after.
        let navy = hsla(0.66, 1.0, 0.30, 1.0);
        assert!(contrast(navy, ground) < READS);
        let pulled = legible(navy, ground, text).expect("a colour that does not read is pulled, not dropped");
        assert!(contrast(pulled, ground) >= READS, "{}", contrast(pulled, ground));
        assert_ne!(pulled, navy);
        // The same dark blue on a light card reads as it is.
        assert_eq!(legible(navy, hsla(0.0, 0.0, 0.97, 1.0), hsla(0.0, 0.0, 0.1, 1.0)), Some(navy));
    }

    #[test]
    fn every_colour_of_the_palette_is_drawn_so_that_it_reads_on_the_card_or_is_the_text() {
        for theme in looks() {
            let ground = crate::chat_ui::well_ground(theme);
            for n in 0..=255u8 {
                let fg = if n < 16 { Fg::Ansi(n) } else { Fg::Palette(n) };
                let drawn = style_of(&Style { fg, ..Style::default() }, &theme, ground);
                if let Some(colour) = drawn.color {
                    assert!(contrast(colour, ground) >= READS - 0.001, "{n}: {}", contrast(colour, ground));
                }
            }
        }
    }

    #[test]
    fn a_run_is_drawn_bold_slanted_underlined_and_dim_as_it_says() {
        let (theme, ground) = (looks().remove(0), hsla(0.0, 0.0, 0.10, 1.0));
        let drawn = style_of(&Style { fg: Fg::Ansi(2), bold: true, italic: true, underline: true, ..Style::default() }, &theme, ground);
        assert_eq!(drawn.font_weight, Some(FontWeight::BOLD));
        assert_eq!(drawn.font_style, Some(FontStyle::Italic));
        assert!(drawn.underline.is_some());
        assert!(drawn.color.is_some());
        let plain = style_of(&Style::default(), &theme, ground);
        assert_eq!(plain, HighlightStyle::default(), "plain words are no change");
        let dim = style_of(&Style { dim: true, ..Style::default() }, &theme, ground);
        assert_eq!(dim.color, Some(theme.text_dim), "dim words with no colour of their own stand in the dim of the card");
        let dim_red = style_of(&Style { dim: true, ..red() }, &theme, ground);
        assert_eq!(dim_red.color, style_of(&red(), &theme, ground).color, "dim words that have a colour keep it");
        assert!(dim_red.color.is_some());
    }

    #[test]
    fn runs_that_are_not_in_order_apart_and_on_the_edges_of_letters_are_let_go() {
        let (theme, ground) = (looks().remove(0), hsla(0.0, 0.0, 0.10, 1.0));
        let line = |runs: Vec<(usize, usize, Style)>| Inked { text: "ab\u{fc}d ef".to_string(), runs };
        let kept = |runs: Vec<(usize, usize, Style)>| highlights(&line(runs), &theme, ground).into_iter().map(|(range, _)| range).collect::<Vec<_>>();
        assert_eq!(kept(vec![run(0, 2, red()), run(5, 7, red())]), vec![0..2, 5..7]);
        // Overlapping, backwards, empty, past the end, inside the two bytes of a letter, and plain: none.
        assert_eq!(kept(vec![run(0, 4, red()), run(3, 6, red())]), vec![0..4], "the second begins inside the first");
        assert_eq!(kept(vec![run(4, 2, red())]), Vec::<Range<usize>>::new());
        assert_eq!(kept(vec![run(2, 2, red())]), Vec::<Range<usize>>::new());
        assert_eq!(kept(vec![run(0, 99, red())]), Vec::<Range<usize>>::new());
        assert_eq!(kept(vec![run(3, 5, red())]), Vec::<Range<usize>>::new(), "byte 3 is the middle of the letter that is bytes 2 and 3");
        assert_eq!(kept(vec![run(0, 2, Style::default())]), Vec::<Range<usize>>::new());
        // A run that is let go does not shut the ones after it out.
        assert_eq!(kept(vec![run(0, 99, red()), run(0, 2, red())]), vec![0..2]);
    }
}
