//! What is hard to read in a look that was typed (`build185_rex_theme_editor`, e2). The pairs of colours that the contrast table holds every look to
//! (`theme/contrast_tests.rs`: words are read at 4.5 to 1, what is only seen and has to be found at 3 to 1) are asked here of the five colours of the
//! sheet, for the pairs that those five decide: the text and its quieter inks on every ground that words are set on, the colours that say a state
//! (`ok`, `warn`, `danger`: the same for every look of a family, so what they read on follows the background), the accent as words and what is written
//! on a fill of it, the block of the cursor, a selection and the text in it, and the hues of the terminal on the pane. Each is told under the well whose
//! colour a person changes to mend it, in words, and nothing is refused: a look that is hard to read is the person's to make.
//!
//! The recipes are the table's own (the same grounds, the same inks), written again because the table is a test and this is read while a person types.
//! `the_notes_are_the_contrast_tables_own` holds the two to each other over a spread of looks, so that they cannot drift apart.

use super::Well;
use crate::design::{self, Tone};
use crate::theme::{Appearance, FAINT_LEAST, HOVER_STEP, SELECTION_LEAST, Scheme, Theme, contrast, mix, over, to_hsla};
use gpui_kit::Hsla;

/// What words are read at, to 1 (WCAG 1.4.3 AA): the table's own number.
pub(super) const WORDS: f32 = 4.5;

/// What is only seen, and has to be found, to 1 (WCAG 1.4.11): the table's own number.
pub(super) const MARK: f32 = 3.0;

/// How far under its floor a pair may read and still count as reaching it: the table's own slack for a colour that is a hair under after the sum.
pub(super) const TOLERANCE: f32 = 1e-4;

/// The words under the well of the text.
pub const TEXT: &str = tr_const!("Text is hard to read on this background");
/// The words under the well of the background when a colour that says a state cannot be read on it.
pub const STATES: &str = tr_const!("Words that say how things stand are hard to read on this background");
/// The words under the well of the background when the colours of the terminal cannot be seen on it.
pub const HUES: &str = tr_const!("Some colours of the terminal are hard to see on this background");
/// The words under the well of the accent.
pub const ACCENT: &str = tr_const!("Buttons and links in this colour are hard to read");
/// The words under the well of the cursor.
pub const CURSOR: &str = tr_const!("The cursor is hard to see on this background");
/// The words under the well of the selection when it cannot be seen on the pane.
pub const SELECTION_SHAPE: &str = tr_const!("A selection in this colour is hard to see");
/// The words under the well of the selection when the text inside it cannot be read.
pub const SELECTION_TEXT: &str = tr_const!("Text is hard to read inside a selection in this colour");

/// One pair of a look that is under its floor: the well it is told under, the words, and whether the pair is made of words (text on a ground, a state
/// word, the accent as a link, text in a selection) and not of a mark only seen (the cursor, the shape of a selection, a hue of the terminal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worry {
    pub well: Well,
    pub says: &'static str,
    pub text: bool,
}

/// The grounds that words are set on, as the window has them for a look: the pane of the terminal and the surfaces that the window's own words stand on.
/// What is hard to read (`worries`) and what each colour reads at (`contrast::readings`) ask the same ones.
pub(super) struct Grounds {
    pub pane: Hsla,
    /// The paper of the window, solid.
    pub raised: Hsla,
    pub well: Hsla,
    /// The user's box of a Thread (`chat_ui::user_box::ground`): the paper lit one step towards the text in a dark look, the paper itself in a light one.
    pub user_box: Hsla,
    /// Every ground, the pane first, then a card, the sheet, the sidebar, a chip, the field, a well and the user's box.
    pub all: [Hsla; 8],
}

pub(super) fn grounds_of(theme: &Theme) -> Grounds {
    let dark = theme.appearance == Appearance::Dark;
    let solid = |colour: Hsla| Hsla { a: 1.0, ..colour };
    let pane = to_hsla(theme.term.bg);
    let raised = solid(design::fill(theme, Tone::Raised));
    let well = design::fill(theme, Tone::Sunken);
    let user_box = mix(raised, theme.text, if dark { HOVER_STEP } else { 0.0 });
    let all = [pane, over(theme.card, pane), theme.overlay, theme.sidebar, over(theme.chip, pane), theme.field_ground(), well, user_box];
    Grounds { pane, raised, well, user_box, all }
}

/// The first thing that is hard to read or to see under each well of this look, in the order of the sheet: none for a well with nothing under its floor.
pub fn worries(look: &Scheme) -> Vec<Worry> {
    let theme = Theme::from_scheme(look);
    let Grounds { pane, raised, well, user_box, all: grounds } = grounds_of(&theme);
    // A pair is under its floor when the ink, laid over the ground first where it lets some through, reads less than the floor.
    let under = |ink: Hsla, ground: Hsla, floor: f32| contrast(over(ink, ground), ground) + TOLERANCE < floor;
    let any = |inks: &[(Hsla, f32)], on: &[Hsla]| on.iter().any(|ground| inks.iter().any(|(ink, floor)| under(*ink, *ground, *floor)));
    let mut out = Vec::new();
    let mut tell = |well, says, text| out.push(Worry { well, says, text });

    // The background: the colours of the states as words on every ground, then the hues of the terminal on the pane.
    if any(&[(theme.danger, WORDS), (theme.warn, WORDS), (theme.ok, WORDS)], &grounds) {
        tell(Well::Background, tr!(STATES), true);
    } else if [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14].iter().any(|at| under(to_hsla(theme.term.ansi[*at]), pane, MARK)) {
        tell(Well::Background, tr!(HUES), false);
    }
    // The text. The words of the window's chrome are worked out to be readable whatever the text colour is (`Theme::derive` moves them until they are), so
    // the pair that a typed text colour can spoil is the terminal's own: its text on its pane. The contrast table has no row for that one (the built-in looks
    // are tuned by hand); it is held to the same 4.5 to 1 here, and the chrome's three inks are asked too, for a look that is not derived.
    if under(to_hsla(theme.term.fg), pane, WORDS)
        || any(&[(theme.text, WORDS), (theme.text_dim, WORDS), (theme.text_faint, FAINT_LEAST)], &grounds)
    {
        tell(Well::Text, tr!(TEXT), true);
    }
    // The accent as words (a link) on the four grounds it is drawn on, what is written on a fill of it, and the words of a chip of an agent at work.
    let chip = mix(raised, theme.accent, 0.16);
    if any(&[(theme.accent, WORDS)], &grounds[..4])
        || under(theme.on_fill, theme.accent, WORDS)
        || under(theme.accent, chip, WORDS)
    {
        tell(Well::Accent, tr!(ACCENT), true);
    }
    // The block of the cursor, and the letter under it.
    let cursor = to_hsla(theme.term.cursor);
    if under(cursor, pane, MARK) || under(to_hsla(theme.term.cursor_text), cursor, MARK) {
        tell(Well::Cursor, tr!(CURSOR), false);
    }
    // The selection: its shape against the pane, then the text that is read inside it.
    let selected = over(theme.term.selection, pane);
    if under(selected, pane, SELECTION_LEAST) {
        tell(Well::Selection, tr!(SELECTION_SHAPE), false);
    } else if under(to_hsla(theme.term.fg), selected, MARK)
        || [pane, user_box, well].iter().any(|ground| under(theme.text, over(theme.term.selection, *ground), MARK))
    {
        tell(Well::Selection, tr!(SELECTION_TEXT), true);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Draft, TRYING_ID, TRYING_NAME, looks_there_are};
    use super::*;
    use crate::theme::contrast_tests::misses_of;
    use crate::theme::schemes;

    /// The words of what the table says is under its floor, for the pairs that `worries` mirrors, with the same precedence that it has: the colours of the states
    /// are told before the hues of the terminal under the background, and the shape of a selection before the text inside it.
    fn table_says(look: &Scheme) -> Vec<&'static str> {
        const GROUNDS: [&str; 8] = ["the pane", "a card", "the sheet", "the sidebar", "a chip", "the field", "a well", "the user's box"];
        let mut says: Vec<&'static str> = Vec::new();
        for (_, group, what, ..) in misses_of(&[*look]) {
            let on_a_ground = GROUNDS.iter().any(|ground| what.ends_with(&format!(" on {ground}")));
            let kind = match group {
                "words" if what.starts_with("text") => TEXT,
                "state words" if on_a_ground => STATES,
                "accent" if what.contains("the accent as words") || what == "what is written on a fill of the accent" => ACCENT,
                "chips" if what == "accent words on the Board's chip of an agent at work" => ACCENT,
                "terminal" if what.starts_with("the block of the cursor") || what == "the letter under the block of the cursor" => CURSOR,
                "terminal" if what == "the selection on the pane" => SELECTION_SHAPE,
                "terminal" if what == "text in the selection" || what.starts_with("the Thread's text in a selection") => SELECTION_TEXT,
                "terminal" if what.starts_with("ANSI ") && !what.starts_with("ANSI 8") => HUES,
                _ => continue,
            };
            if !says.contains(&kind) {
                says.push(kind);
            }
        }
        // The pair that the sheet adds to the table's (see `worries`): the terminal's text on its pane.
        if contrast(to_hsla(look.term.fg), to_hsla(look.term.bg)) + 1e-4 < WORDS && !says.contains(&TEXT) {
            says.push(TEXT);
        }
        if says.contains(&STATES) {
            says.retain(|kind| *kind != HUES);
        }
        if says.contains(&SELECTION_SHAPE) {
            says.retain(|kind| *kind != SELECTION_TEXT);
        }
        says.sort_unstable();
        says
    }

    fn told(look: &Scheme) -> Vec<&'static str> {
        let mut says: Vec<&'static str> = worries(look).iter().map(|worry| worry.says).collect();
        says.sort_unstable();
        says
    }

    #[test]
    fn a_look_of_the_list_has_nothing_that_is_hard_to_read() {
        for look in schemes::all() {
            assert_eq!(told(look), Vec::<&str>::new(), "{}", look.name);
        }
    }

    #[test]
    fn the_notes_are_the_contrast_tables_own() {
        // A spread of the looks, each with one of its five colours typed as a colour that is no good for it: what the sheet tells is what the table says.
        let bases: Vec<Scheme> = schemes::all().iter().step_by(4).copied().collect();
        assert!(bases.len() >= 6, "the spread is wide enough: {}", bases.len());
        let mut asked = 0;
        let mut told_somewhere = 0;
        for base in &bases {
            for well in Well::ALL {
                for colour in ["#000000", "#ffffff", "#808080", "#777777", "#0f1014", "#f6f6f0"] {
                    let mut draft = Draft::new(base, false, &looks_there_are());
                    draft.set_text(well, colour);
                    let look = draft.look(TRYING_ID, TRYING_NAME);
                    let (table, sheet) = (table_says(&look), told(&look));
                    assert_eq!(sheet, table, "{} with the {} typed as {colour}: the sheet and the table", base.name, well.word());
                    asked += 1;
                    told_somewhere += usize::from(!sheet.is_empty());
                }
            }
        }
        assert!(told_somewhere * 4 >= asked, "the spread has looks that are hard to read, or it proves nothing: {told_somewhere} of {asked}");
    }

    #[test]
    fn each_well_is_told_in_its_own_words_and_the_words_are_one_line_each() {
        let nord = *schemes::find("nord").expect("Nord is built in");
        let said = |typed: &[(Well, &str)], well: Well| {
            let mut draft = Draft::new(&nord, false, &looks_there_are());
            for (typed, colour) in typed {
                draft.set_text(*typed, colour);
            }
            worries(&draft.look(TRYING_ID, TRYING_NAME)).into_iter().find(|worry| worry.well == well).map(|worry| worry.says)
        };
        let background = super::super::hex(nord.term.bg);
        let background = background.as_str();
        assert_eq!(said(&[(Well::Text, background)], Well::Text), Some(TEXT));
        assert_eq!(said(&[(Well::Accent, background)], Well::Accent), Some(ACCENT));
        assert_eq!(said(&[(Well::Cursor, background)], Well::Cursor), Some(CURSOR));
        assert_eq!(said(&[(Well::Background, "#777777")], Well::Background), Some(STATES));
        // The window takes a selection that is too faint towards the text until it can be seen (`legible`), so the shape of a selection is only a worry where
        // the text is no more than the background itself: there is nothing to take it towards.
        assert_eq!(said(&[(Well::Selection, background)], Well::Selection), None, "the window mends a faint selection by itself");
        assert_eq!(said(&[(Well::Text, background), (Well::Selection, background)], Well::Selection), Some(SELECTION_SHAPE));
        for words in [TEXT, STATES, HUES, ACCENT, CURSOR, SELECTION_SHAPE, SELECTION_TEXT] {
            assert!(!words.contains('\n') && !words.ends_with('.') && words.len() <= 70, "{words}");
        }
    }
}
