//! The flash of copied text: the cells that were copied light up in the look's accent and fade, so that a copy is seen to have been
//! done where the person is looking (the notice that says `Copied` is the pane's note, `workspace::attention`).
//!
//! The strength of the flash is a function of the time since the copy (`flash_alpha`), the colour it peaks at is made out of the look's
//! accent and its own selection (`peak`), and what a view keeps of it is one start time (`Flash`): a second copy starts it again, it
//! never adds to the first. It is drawn as a fill laid over the plain selection in the layer that paints the selection, under the text
//! (`element.rs`): a ring round a selection of several rows would be the outline of rectangles that are cut by the rows.

use crate::design::motion::Curve;
use crate::theme::{TermPalette, contrast, over, to_hsla};
use gpui_kit::Hsla;
use std::time::{Duration, Instant};

/// How long the flash takes to fade out. `design::motion` has no step of this length: it is Tern's own copy flash (700 ms on its
/// `--out` curve), which is the curve this fades on (`Curve::OUT_QUINT`).
pub const LASTS: Duration = Duration::from_millis(700);

/// The curve of the fade: what leaves quickly and lingers last.
const FADE: Curve = Curve::OUT_QUINT;

/// How much of the flash is left `t` seconds after the copy, from 1 at the copy to 0 at `LASTS` and after. Before the copy (a clock that
/// stepped back) it is the whole of it, and a number that is no time at all is none.
pub fn flash_alpha(t: f32) -> f32 {
    if t.is_nan() {
        return 0.0;
    }
    (1.0 - FADE.at(t / LASTS.as_secs_f32())).clamp(0.0, 1.0)
}

/// The least contrast that text keeps over the cells at the peak of the flash: 2 to 1 (b333). The plain selection is held to more (3 to 1,
/// `element.rs`), and the terminal's own text to 2.5 (`TERMINAL_MIN_CONTRAST`), but they stay; the flash is a few frames, and two thirds of it are
/// gone in 100 ms (`TABLE` below), so nobody reads through it. At 2.5 the two Solarized looks (their selection reads 3.3 to 1 on the text already) and One Dark
/// could lay so little of the accent that the peak stood 1.24, 1.30 and 1.67 to 1 from the selection, where the other looks stand 1.8 to 2.6:
/// a flash that was hardly there. At 2 they stand 1.53 (Solarized Dark, which can still lay only 0.28 of the accent), 1.64 and 2.11; the test
/// below prints the table of the sixteen looks.
const LEGIBLE: f32 = 2.0;

/// The most of the accent that is laid over the plain selection at the peak, and the number of steps it is brought down by to find the
/// most that the text can still be read over.
const STRONGEST: f32 = 0.5;
const STEPS: u32 = 25;

/// What is laid over the plain selection at the start of the flash, `peak` of it (the rest is `flash_alpha`): the look's `accent`, as much
/// of it as the text over it can bear (`LEGIBLE`). Not the selection's own colour: fourteen of the sixteen looks have a selection that is
/// one solid colour, which has no more of itself to add. A look whose text is read over its plain selection at no more than the floor has
/// a flash of nothing, and a look that is near it has one that is hardly seen.
pub fn peak(palette: &TermPalette, accent: Hsla) -> Hsla {
    let (ground, ink) = (to_hsla(palette.bg), to_hsla(palette.fg));
    let plain = over(palette.selection, ground);
    let laid = (1..=STEPS)
        .rev()
        .map(|step| STRONGEST * step as f32 / STEPS as f32)
        .find(|laid| contrast(ink, over(accent.opacity(*laid), plain)) >= LEGIBLE)
        .unwrap_or(0.0);
    accent.opacity(laid)
}

/// When the copy that is flashing was done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flash {
    since: Option<Instant>,
}

impl Flash {
    /// A copy was done at `now`: the flash begins again, whether or not the one before it was over.
    pub fn start(&mut self, now: Instant) {
        self.since = Some(now);
    }

    /// How much of the flash is left at `now`, from 1 to 0.
    pub fn strength(&self, now: Instant) -> f32 {
        self.since.map_or(0.0, |since| flash_alpha(now.saturating_duration_since(since).as_secs_f32()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, schemes};

    /// The table of the fade: seconds after the copy, and how much is left (read off the curve of `--out` of Tern's own page).
    const TABLE: [(f32, f32); 9] = [
        (0.0, 1.0),
        (0.025, 0.7925),
        (0.05, 0.6192),
        (0.1, 0.3721),
        (0.2, 0.1358),
        (0.35, 0.0282),
        (0.5, 0.0037),
        (0.7, 0.0),
        (2.0, 0.0),
    ];

    #[test]
    fn the_flash_fades_along_its_table_and_is_gone_at_seven_tenths_of_a_second() {
        for (t, left) in TABLE {
            let alpha = flash_alpha(t);
            assert!((alpha - left).abs() < 0.01, "{t} s after the copy: {alpha}, the table says {left}");
        }
        let steps: Vec<f32> = (0..=70).map(|n| flash_alpha(n as f32 / 100.0)).collect();
        assert!(steps.windows(2).all(|pair| pair[1] <= pair[0]), "it only fades");
        assert_eq!(flash_alpha(0.7), 0.0, "to the last bit, and not a flash that never quite goes");
    }

    #[test]
    fn a_time_that_is_not_one_is_a_flash_that_is_not_there_or_the_whole_of_it() {
        assert_eq!(flash_alpha(f32::NAN), 0.0);
        assert_eq!(flash_alpha(f32::INFINITY), 0.0);
        assert_eq!(flash_alpha(-1.0), 1.0, "a clock that stepped back is the copy itself");
        assert_eq!(flash_alpha(f32::NEG_INFINITY), 1.0);
    }

    #[test]
    fn a_second_copy_starts_the_flash_again_and_never_adds_to_the_first() {
        let t0 = Instant::now();
        let mut flash = Flash::default();
        assert_eq!(flash.strength(t0), 0.0, "nothing was copied: nothing flashes");
        flash.start(t0);
        assert_eq!(flash.strength(t0), 1.0);
        let later = t0 + Duration::from_millis(400);
        let fading = flash.strength(later);
        assert!(fading < 0.05 && fading > 0.0, "the first is nearly gone: {fading}");
        flash.start(later);
        assert_eq!(flash.strength(later), 1.0, "the second begins whole");
        assert!(flash.strength(later) <= 1.0, "and never more than whole: it does not stack");
        assert_eq!(flash.strength(later + LASTS), 0.0, "and is over a flash's time after the second copy, not the first");
        assert!(flash.strength(t0 + LASTS) > 0.0, "which is later than the first one's end");
    }

    #[test]
    fn a_clock_that_stepped_back_does_not_end_the_flash_or_panic() {
        let t0 = Instant::now() + Duration::from_secs(5);
        let mut flash = Flash::default();
        flash.start(t0);
        assert_eq!(flash.strength(t0 - Duration::from_secs(3)), 1.0);
    }

    /// The least that the peak may add to the plain selection, as the web counts contrast: 1.5 to 1 (it was 1.2 while `LEGIBLE` was 2.5, and the
    /// two Solarized looks stood at 1.24 and 1.30). Where a look's text is soft and its selection is already near what the text can bear
    /// (Solarized Dark), only so much of the accent can be laid and the flash is gentle there; an eye sees the change of hue as well, which
    /// this number does not count.
    const SEEN: f32 = 1.5;

    #[test]
    fn the_peak_is_seen_over_the_selection_and_the_text_is_read_over_it_in_every_look() {
        let mut table = Vec::new();
        let mut faint = Vec::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let palette = theme.term;
            let (ground, ink) = (to_hsla(palette.bg), to_hsla(palette.fg));
            let plain = over(palette.selection, ground);
            let flash = peak(&palette, theme.accent);
            let at_peak = over(flash, plain);
            // What the text reads at over the cells at the peak, and how far those are from the plain selection: what makes the flash a flash.
            let (seen, more) = (contrast(ink, at_peak), contrast(at_peak, plain));
            assert!(seen >= LEGIBLE - 0.01, "{}: text over the flash has a contrast of {seen:.2}", scheme.id);
            assert!((0.0..=STRONGEST).contains(&flash.a), "{}: alpha {}", scheme.id, flash.a);
            table.push(format!("{}: {:.2} of the accent, text {seen:.2}, {more:.2} to 1 from the selection", scheme.id, flash.a));
            if more < SEEN {
                faint.push(scheme.id);
            }
        }
        eprintln!("{}", table.join("\n"));
        assert!(faint.is_empty(), "the flash adds under {SEEN} to 1 to the selection of {faint:?}:\n{}", table.join("\n"));
    }

    #[test]
    fn the_peak_is_the_accent_and_there_is_nothing_to_lay_where_the_text_has_no_room() {
        let theme = Theme::from_scheme(&schemes::all()[0]);
        let flash = peak(&theme.term, theme.accent);
        assert_eq!((flash.h, flash.s, flash.l), (theme.accent.h, theme.accent.s, theme.accent.l), "the look's own accent");
        // Text of a middle grey is read over neither the plain selection nor the accent laid on it (under `LEGIBLE` on every step): there is no
        // flash to see. The grey was 0x70 while the floor was 2.5; at 2 that grey bears one step of the accent, and 0x60 bears none.
        let mut hard = theme.term;
        hard.fg = alacritty_terminal::vte::ansi::Rgb { r: 0x60, g: 0x60, b: 0x60 };
        assert_eq!(peak(&hard, theme.accent).a, 0.0);
    }
}
