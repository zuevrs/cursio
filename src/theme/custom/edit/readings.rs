//! What each colour of the sheet reads at (b2773, the contrast column): a number, to 1, and whether it reaches the floor that its pair is held to. The
//! pairs and the floors are the ones that `worry.rs` asks the colours (and the contrast table before it: words at 4.5 to 1, what is only seen at 3 to 1),
//! made on the same grounds, so a number that is under its floor is a colour that the sheet tells under its row, and the other way round.
//!
//! A colour is in several pairs (the accent is words on four surfaces, on a button and on a chip). The sheet has room for one number beside it, so
//! the number is that of the pair that fails by the most, and, when none fails, that of the pair the colour is chiefly for (the first of its list:
//! the text on the pane, the accent on the pane, the cursor on the pane, the text inside a selection). `Pair` says which it is, for the tip of the number.

use super::Well;
use super::worry::{self, Grounds, MARK, TOLERANCE, WORDS};
use crate::theme::{FAINT_LEAST, SELECTION_LEAST, Scheme, Theme, contrast, mix, over, to_hsla};
use gpui_kit::Hsla;

/// The pair that a number is of: what is read, and what it is read on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pair {
    /// The text of the terminal on its pane.
    TextOnPane,
    /// The window's own inks (its text, its quieter text, its faintest words) on the surfaces they stand on.
    WindowInks,
    /// The accent as words (a link) on a surface of the window.
    AccentOnSurface,
    /// What is written on a button that is filled with the accent.
    OnAccentFill,
    /// The accent as words on the chip of an agent at work.
    AccentOnChip,
    /// The block of the cursor against the pane.
    CursorOnPane,
    /// The letter under the block of the cursor.
    LetterOnCursor,
    /// The shape of a selection against the pane.
    SelectionOnPane,
    /// The text that is read inside a selection.
    TextInSelection,
}

/// What a colour of the sheet reads at, to 1, in the pair of it that reads least well, and the floor that pair is held to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub pair: Pair,
    pub ratio: f32,
    pub floor: f32,
}

impl Reading {
    /// Whether the pair reaches its floor. It is the very test that the words of worry make (`worry::worries`), so that a pair that fails here is told there.
    pub fn passes(self) -> bool {
        self.ratio + TOLERANCE >= self.floor
    }

    /// How much of its floor the pair has: under 1 is a pair that fails, and the lower the worse.
    fn margin(self) -> f32 {
        self.ratio / self.floor
    }

    /// The number as the sheet says it, to a tenth: `7.4 : 1`. A pair that fails is never told at its floor (a ratio of 4.46 is `4.4`, not `4.5`), and one that
    /// passes never under it, so that the figure and the verdict beside it cannot disagree.
    pub fn text(self) -> String {
        let shown = (self.ratio * 10.0).round() / 10.0;
        let shown = if self.passes() { shown.max(self.floor) } else { shown.min(self.floor - 0.1) };
        format!("{shown:.1} : 1")
    }

    /// The floor as the sheet says it: `4.5 : 1`.
    pub fn floor_text(self) -> String {
        format!("{:.1} : 1", self.floor)
    }
}

/// The one reading of a list of pairs: the pair that fails by the most, or the first when none fails. None for an empty list.
fn worst(pairs: &[Reading]) -> Option<Reading> {
    let first = *pairs.first()?;
    pairs.iter().copied().filter(|reading| !reading.passes()).min_by(|a, b| a.margin().total_cmp(&b.margin())).or(Some(first))
}

/// What each well of this look reads at, in the order of `Well::ALL`: none for the background, which is what the others are read on.
pub fn readings(look: &Scheme) -> [Option<Reading>; 5] {
    let theme = Theme::from_scheme(look);
    let Grounds { pane, raised, well, user_box, all } = worry::grounds_of(&theme);
    // Laid over the ground first where the ink lets some through, as the words of worry lay it.
    let read = |pair: Pair, ink: Hsla, ground: Hsla, floor: f32| Reading { pair, ratio: contrast(over(ink, ground), ground), floor };
    let mut out = [None; 5];

    // The text of the terminal on its pane comes first; the window's own inks are held to their floors on every ground, and a look that is not derived can
    // fail there.
    let mut text = vec![read(Pair::TextOnPane, to_hsla(theme.term.fg), pane, WORDS)];
    for ground in all {
        for (ink, floor) in [(theme.text, WORDS), (theme.text_dim, WORDS), (theme.text_faint, FAINT_LEAST)] {
            text.push(read(Pair::WindowInks, ink, ground, floor));
        }
    }
    out[Well::Text.at()] = worst(&text);

    // The accent as words on the four surfaces it is drawn on, what is written on a fill of it, and the words of a chip of an agent at work.
    let chip = mix(raised, theme.accent, 0.16);
    let mut accent: Vec<Reading> = all[..4].iter().map(|ground| read(Pair::AccentOnSurface, theme.accent, *ground, WORDS)).collect();
    accent.push(read(Pair::OnAccentFill, theme.on_fill, theme.accent, WORDS));
    accent.push(read(Pair::AccentOnChip, theme.accent, chip, WORDS));
    out[Well::Accent.at()] = worst(&accent);

    // The block of the cursor, and the letter under it.
    let cursor = to_hsla(theme.term.cursor);
    let block = [read(Pair::CursorOnPane, cursor, pane, MARK), read(Pair::LetterOnCursor, to_hsla(theme.term.cursor_text), cursor, MARK)];
    out[Well::Cursor.at()] = worst(&block);

    // The selection: the text that is read inside it first, then its shape against the pane.
    let selected = over(theme.term.selection, pane);
    let mut selection = vec![read(Pair::TextInSelection, to_hsla(theme.term.fg), selected, MARK), read(Pair::SelectionOnPane, selected, pane, SELECTION_LEAST)];
    for ground in [pane, user_box, well] {
        selection.push(read(Pair::TextInSelection, theme.text, over(theme.term.selection, ground), MARK));
    }
    out[Well::Selection.at()] = worst(&selection);
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Draft, TRYING_ID, TRYING_NAME, hex, looks_there_are};
    use super::*;
    use crate::theme::schemes;

    fn ratio_of(look: &Scheme, well: Well) -> Option<Reading> {
        readings(look)[well.at()]
    }

    #[test]
    fn the_background_has_no_number_and_every_other_well_has_one() {
        for look in schemes::all() {
            let all = readings(look);
            assert_eq!(all[Well::Background.at()], None, "{}: the background is what the others are read on", look.name);
            for well in [Well::Text, Well::Accent, Well::Cursor, Well::Selection] {
                let reading = all[well.at()].unwrap_or_else(|| panic!("{}: {well:?} has a number", look.name));
                assert!((1.0..=21.001).contains(&reading.ratio), "{}: {well:?} {reading:?}", look.name);
                assert!(reading.floor > 1.0, "{}: {well:?} {reading:?}", look.name);
            }
        }
    }

    #[test]
    fn the_number_of_the_text_is_the_contrast_of_its_colour_on_the_pane() {
        let nord = *schemes::find("nord").expect("Nord is built in");
        let text = ratio_of(&nord, Well::Text).expect("a number for the text");
        assert_eq!(text.pair, Pair::TextOnPane, "a look that reads well is read in the pair the text is chiefly for");
        assert!((text.ratio - contrast(to_hsla(nord.term.fg), to_hsla(nord.term.bg))).abs() < 1e-4, "{text:?}");
        assert_eq!(text.floor, WORDS);
        assert!(text.passes());
    }

    #[test]
    fn a_pair_that_fails_is_told_at_its_ratio_under_the_floor_and_a_pair_that_passes_at_or_over_it() {
        let reading = |ratio: f32, floor: f32| Reading { pair: Pair::TextOnPane, ratio, floor };
        for (ratio, floor) in [(4.46, 4.5), (4.499, 4.5), (4.0, 4.5), (1.0, 3.0), (2.96, 3.0), (1.44, 1.5)] {
            let shown = reading(ratio, floor);
            assert!(!shown.passes(), "{ratio} under {floor}");
            let said: f32 = shown.text().trim_end_matches(" : 1").parse().expect("a number first");
            assert!(said < floor, "{ratio} under {floor} is not told as {said}");
        }
        for (ratio, floor) in [(4.5, 4.5), (4.5 - 1e-5, 4.5), (4.54, 4.5), (21.0, 4.5), (3.0, 3.0), (1.5, 1.5)] {
            let shown = reading(ratio, floor);
            assert!(shown.passes(), "{ratio} reaches {floor}");
            let said: f32 = shown.text().trim_end_matches(" : 1").parse().expect("a number first");
            assert!(said >= floor, "{ratio} over {floor} is not told as {said}");
        }
        assert!(reading(7.44, 4.5).text().starts_with("7.4"), "to a tenth: {}", reading(7.44, 4.5).text());
        assert!(reading(7.46, 4.5).text().starts_with("7.5"), "to a tenth: {}", reading(7.46, 4.5).text());
    }

    #[test]
    fn the_pair_that_fails_by_the_most_is_the_one_told() {
        let pair = |pair, ratio, floor| Reading { pair, ratio, floor };
        let a = pair(Pair::AccentOnSurface, 4.0, WORDS);
        let b = pair(Pair::AccentOnChip, 2.0, WORDS);
        let c = pair(Pair::OnAccentFill, 9.0, WORDS);
        assert_eq!(worst(&[c, a, b]), Some(b), "the lowest of the pairs that fail");
        assert_eq!(worst(&[c, pair(Pair::CursorOnPane, 3.0, MARK)]), Some(c), "none fails: the first, which is what the colour is chiefly for");
        assert_eq!(worst(&[]), None);
    }

    /// A spread of the looks, each with one of its colours typed as one that is no good for it, as the sheet's own worries are tried.
    #[test]
    fn a_number_that_fails_is_a_colour_that_the_sheet_tells_and_the_other_way_round() {
        let bases: Vec<Scheme> = schemes::all().iter().step_by(4).copied().collect();
        let mut failed = 0;
        let mut asked = 0;
        for base in &bases {
            for well in [Well::Text, Well::Accent, Well::Cursor, Well::Selection] {
                for colour in ["#000000", "#ffffff", "#808080", "#777777", "#0f1014", "#f6f6f0"] {
                    let mut draft = Draft::new(base, false, &looks_there_are());
                    draft.set_text(well, colour);
                    let look = draft.look(TRYING_ID, TRYING_NAME);
                    let reading = readings(&look)[well.at()].expect("a number");
                    let told = super::super::worry::worries(&look).iter().any(|worry| worry.well == well);
                    assert_eq!(!reading.passes(), told, "{} with the {} typed as {colour}: {reading:?}", base.name, well.word());
                    asked += 1;
                    failed += usize::from(!reading.passes());
                }
            }
        }
        assert!(failed * 8 >= asked && failed < asked, "the spread has pairs that fail and pairs that do not, or it proves nothing: {failed} of {asked}");
    }

    #[test]
    fn the_sheet_has_the_numbers_of_the_colours_as_they_are_worn_and_they_follow_what_is_typed() {
        let nord = *schemes::find("nord").expect("Nord is built in");
        let mut draft = Draft::new(&nord, false, &looks_there_are());
        let began = draft.reading(Well::Text).expect("a number for the text");
        assert!(began.passes());
        // The text in the colour of the pane: nobody could read it, and the number says so.
        draft.set_text(Well::Text, &hex(nord.term.bg));
        let typed = draft.reading(Well::Text).expect("a number for the text");
        assert!(!typed.passes() && typed.ratio < 1.5, "{typed:?}");
        // Half a colour is no colour yet: the number stays what the whole one before it made.
        draft.set_text(Well::Text, "#e0e8");
        assert_eq!(draft.reading(Well::Text), Some(typed));
        draft.revert();
        assert_eq!(draft.reading(Well::Text), Some(began), "revert puts the number back with the colour");
        assert_eq!(draft.reading(Well::Background), None);
    }
}
