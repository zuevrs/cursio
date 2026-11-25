//! The look of a text selection: `[terminal] selection_round`, `selection_fg`, `selection_bg` (build108, t3) and `selection_reverse` (b3361).
//!
//! A selection is drawn as one fill for each run of selected cells on a row, under the text. With `selection_round` the corners of the whole
//! figure are round: a run's top corners are round where no selected cell stands above them, and its bottom corners where none stands below
//! (where one run meets a longer or a shorter one the corner is the inside of the figure's outline, and stays square). With `selection_bg` the
//! fill is a colour of the person's own, and with `selection_fg` the selected text is. With `selection_reverse` the colours are the cells' own,
//! each cell reversed (`cell`): the fill is the colour of its text and the text is the colour it stands on, so a red word is selected in red.
//!
//! A colour that would not read is not used. The fill has to be told from the pane's ground at the floor of the theme's table
//! (`SELECTION_LEAST`, "the selection on the terminal") and the words on it have to read at the floor of its row "text in the selection"
//! (`SELECTION_TEXT_LEAST`): the pane's text where `selection_fg` is not said (or is itself left out), the person's own where it is. The one
//! that is left out says how it read (`LeftOut`), and the Settings page tells it beside the field. What is left out is what it was before:
//! the look's own selection. A look may say the colour of its selected text as well (`TermPalette::selection_text`): it is used where it reads
//! on the fill that is drawn, a `selection_fg` that reads wins over it, and a look that says none leaves the text its own colours.
//! The cells are never changed: this is only what is drawn under them and over them.

use crate::config::TerminalConfig;
use crate::theme::{SELECTION_LEAST, SELECTION_TEXT_LEAST, TermPalette, contrast, over, to_hsla};
use gpui_kit::{Hsla, rgb};

/// The keys of `[terminal]` that are about the selection, as the window hands them to each pane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// `selection_round`.
    pub round: bool,
    /// `selection_bg`: the fill, as the person wrote it.
    pub fill: Option<Hsla>,
    /// `selection_fg`: the colour of the selected text, as the person wrote it.
    pub text: Option<Hsla>,
    /// `selection_reverse`: the cells' own colours, each reversed, for what the person did not give a colour to.
    pub reverse: bool,
}

impl Keys {
    /// What the config says. A file that says nothing says the look's own selection, square, as it has always been.
    pub fn of(config: &TerminalConfig) -> Keys {
        let hsla = |colour: crate::config::ColourSetting| {
            let [red, green, blue] = colour.0;
            Hsla::from(rgb(u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)))
        };
        Keys { round: config.selection_round, fill: config.selection_bg.map(hsla), text: config.selection_fg.map(hsla), reverse: config.selection_reverse }
    }

    /// Whether the selection is drawn as the look has always drawn it (what the tests pin for a file that says nothing).
    #[cfg(test)]
    pub fn is_own(&self) -> bool {
        *self == Keys::default()
    }
}

/// What a colour that was said was read at, and the least it had to be, when it is not used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeftOut {
    /// How it read: the contrast of the two colours that it was held to.
    pub read: f32,
    /// What it had to read at.
    pub least: f32,
    /// What it was read against.
    pub against: Against,
}

/// What a colour that is left out was read against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against {
    /// The fill, on the pane's ground.
    Pane,
    /// The pane's text on the fill: a fill that the words of the pane would be lost on.
    PaneText,
    /// The person's own text on the fill.
    Fill,
}

impl LeftOut {
    /// The sentence that the Settings page says beside the field of the colour: how it read, what it has to be, and what is used instead.
    pub fn words(&self) -> String {
        // The numbers are made first, to one place of the decimals, and the finished pieces are what the sentence is given.
        let (read, least) = (format!("{:.1}", self.read), format!("{:.1}", self.least));
        match self.against {
            Against::Pane => tr_f!("Reads {read} to 1 on the pane; needs {least}. The look's own fill is used", read = read, least = least),
            Against::PaneText => tr_f!("The pane's text reads {read} to 1 on it; needs {least}. The look's own fill is used", read = read, least = least),
            Against::Fill => tr_f!("Reads {read} to 1 on the fill; needs {least}. The look's own text colour is used", read = read, least = least),
        }
    }
}

/// What a pane draws of a selection in one look of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    /// The fill of the selection: the person's where it was said and reads, and the look's own where not.
    pub fill: Hsla,
    /// The colour of the selected text, none where it keeps its own: the person's where it was said and reads, else the look's where it says one and
    /// it reads.
    pub text: Option<Hsla>,
    /// Why `selection_bg` is not used, when it was said and is not.
    pub fill_left_out: Option<LeftOut>,
    /// Why `selection_fg` is not used, when it was said and is not.
    pub text_left_out: Option<LeftOut>,
    /// Whether the fill of a cell is the colour of its own text (`cell`): `selection_reverse` is on and the person gave no `selection_bg`.
    pub reverse_fill: bool,
    /// Whether the text of a selected cell is the colour that the cell stands on: `selection_reverse` is on and the person gave no `selection_fg`.
    pub reverse_text: bool,
}

impl Verdict {
    /// Whether a selected cell is looked at for its own colours (`cell`).
    pub fn reverses(&self) -> bool {
        self.reverse_fill || self.reverse_text
    }
}

/// What a pane with these keys draws in this palette. Nothing said is the palette's own selection and the cells' own text.
pub fn verdict(keys: &Keys, palette: &TermPalette) -> Verdict {
    let own = palette.selection;
    let ground = to_hsla(palette.bg);
    let words = to_hsla(palette.fg);
    let mut said = Verdict {
        fill: own,
        text: None,
        fill_left_out: None,
        text_left_out: None,
        reverse_fill: keys.reverse && keys.fill.is_none(),
        reverse_text: keys.reverse && keys.text.is_none(),
    };
    if let Some(person) = keys.fill {
        let under = over(person, ground);
        let on_pane = contrast(under, ground);
        if on_pane < SELECTION_LEAST {
            said.fill_left_out = Some(LeftOut { read: on_pane, least: SELECTION_LEAST, against: Against::Pane });
        } else {
            // The words that are drawn on it: the person's own where they read, then the look's own for selected text where it says them and they read,
            // and where neither (or none is said) the pane's text.
            let drawn = keys.text.into_iter().chain(palette.selection_text).find(|text| contrast(*text, under) >= SELECTION_TEXT_LEAST).unwrap_or(words);
            let read = contrast(drawn, under);
            if read < SELECTION_TEXT_LEAST {
                said.fill_left_out = Some(LeftOut { read, least: SELECTION_TEXT_LEAST, against: Against::PaneText });
            } else {
                said.fill = person;
            }
        }
    }
    // The look's own letters for a selection, where it says them and they read on the fill that is used; the person's win over them where they read.
    said.text = palette.selection_text.filter(|text| contrast(*text, over(said.fill, ground)) >= SELECTION_TEXT_LEAST);
    if let Some(text) = keys.text {
        let read = contrast(text, over(said.fill, ground));
        if read >= SELECTION_TEXT_LEAST {
            said.text = Some(text);
        } else {
            said.text_left_out = Some(LeftOut { read, least: SELECTION_TEXT_LEAST, against: Against::Fill });
        }
    }
    said
}

/// What one selected cell is drawn with, as its fill and the colour of its text (none keeps the cell's own). `text` is the colour of the cell's text as it is drawn and
/// `stands_on` is the colour behind it, the cell's own or the pane's where it has none. Where the selection is not reversed this is what `verdict` says for every cell.
/// Where it is, the cell is reversed as reverse video draws it: the fill is the colour of its text and the text is the colour it stands on, so that a red word is selected in
/// red and every colour that was in the selection is still in it. A part that the person gave a colour to is theirs and is not reversed. The pair has to read as the
/// person's own colours do, the fill told from the pane's ground (`SELECTION_LEAST`) and the text read on the fill (`SELECTION_TEXT_LEAST`); a cell where it would not (dim
/// text, a ground that is the colour of the text) has the look's own selection, so the selection is never lost on a cell.
pub fn cell(said: &Verdict, palette: &TermPalette, text: Hsla, stands_on: Hsla) -> (Hsla, Option<Hsla>) {
    let looks = (said.fill, said.text);
    if !said.reverses() {
        return looks;
    }
    let ground = to_hsla(palette.bg);
    // A cell that is dim is drawn in less than its colour: the fill and the words are the colour itself.
    let solid = |colour: Hsla| Hsla { a: 1.0, ..colour };
    let fill = if said.reverse_fill { solid(text) } else { said.fill };
    let under = over(fill, ground);
    if contrast(under, ground) < SELECTION_LEAST {
        return looks;
    }
    let words = if said.reverse_text { Some(solid(stands_on)) } else { said.text };
    if contrast(words.unwrap_or_else(|| solid(text)), under) < SELECTION_TEXT_LEAST {
        return looks;
    }
    (fill, words)
}

/// Which of the four corners of a run of selected cells `from..to` are round, as top left, top right, bottom right and bottom left: a top
/// corner where the cell above it is not selected (above the run's first cell for the left, above its last for the right), a bottom corner
/// where the cell below it is not. `above` and `below` are the selected cells of the rows beside; a row that is not there (the pane's edge) has
/// none selected.
pub fn round_corners(above: Option<&[bool]>, below: Option<&[bool]>, from: usize, to: usize) -> [bool; 4] {
    let at = |row: Option<&[bool]>, col: usize| row.is_some_and(|cells| cells.get(col).copied().unwrap_or(false));
    let last = to.saturating_sub(1).max(from);
    [!at(above, from), !at(above, last), !at(below, last), !at(below, from)]
}

#[cfg(test)]
mod language_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme};
    use gpui_kit::rgb;

    fn colour(hex: u32) -> Hsla {
        rgb(hex).into()
    }

    fn palette(appearance: Appearance) -> TermPalette {
        Theme::new(appearance).term
    }

    /// A screen of selected cells from lines of text: `#` is selected.
    fn screen(lines: &[&str]) -> Vec<Vec<bool>> {
        lines.iter().map(|line| line.chars().map(|ch| ch == '#').collect()).collect()
    }

    /// The corners of the one run that the row has, with the rows beside it.
    fn corners(rows: &[Vec<bool>], row: usize, from: usize, to: usize) -> [bool; 4] {
        let above = row.checked_sub(1).map(|at| rows[at].as_slice());
        let below = rows.get(row + 1).map(Vec::as_slice);
        round_corners(above, below, from, to)
    }

    #[test]
    fn a_selection_over_one_line_has_four_round_corners() {
        let rows = screen(&["..######.."]);
        assert_eq!(corners(&rows, 0, 2, 8), [true; 4]);
    }

    #[test]
    fn a_selection_over_three_lines_is_round_at_its_outline_and_square_inside_it() {
        // The first line from the middle to the end, a whole line, and the last from the start to the middle: the classic.
        let rows = screen(&["....######", "##########", "######...."]);
        assert_eq!(corners(&rows, 0, 4, 10), [true, true, false, false], "the first line: round at the top; its bottom lies on the whole line below");
        assert_eq!(corners(&rows, 1, 0, 10), [true, false, true, false], "the whole line: its top left and its bottom right are corners of the outline; the other two are inside it");
        assert_eq!(corners(&rows, 2, 0, 6), [false, false, true, true], "the last line: its top lies on the whole line above; its bottom two are on the outline");
    }

    #[test]
    fn a_block_of_whole_lines_is_round_at_its_four_corners_only() {
        let rows = screen(&["######", "######", "######", "######"]);
        assert_eq!(corners(&rows, 0, 0, 6), [true, true, false, false]);
        assert_eq!(corners(&rows, 1, 0, 6), [false; 4]);
        assert_eq!(corners(&rows, 2, 0, 6), [false; 4]);
        assert_eq!(corners(&rows, 3, 0, 6), [false, false, true, true]);
    }

    #[test]
    fn a_run_at_the_edge_of_the_pane_is_round_there_and_the_one_cell_run_is_round_whole() {
        let rows = screen(&["#"]);
        assert_eq!(corners(&rows, 0, 0, 1), [true; 4], "one cell alone in a one cell screen");
        let rows = screen(&["..#..", "..#.."]);
        assert_eq!(corners(&rows, 0, 2, 3), [true, true, false, false], "a column of one cell wide");
        assert_eq!(corners(&rows, 1, 2, 3), [false, false, true, true]);
    }

    #[test]
    fn two_runs_on_one_row_are_each_looked_at_by_their_own_cells() {
        let rows = screen(&["##..##", "#####."]);
        assert_eq!(corners(&rows, 0, 0, 2), [true, true, false, false], "its bottom meets the long run below");
        assert_eq!(corners(&rows, 0, 4, 6), [true, true, true, false], "the right run: below it only its left cell is selected");
        assert_eq!(corners(&rows, 1, 0, 5), [false, false, true, true], "the long run below: the left run above covers its left and the right run covers its end");
    }

    #[test]
    fn a_wide_character_is_a_run_of_two_cells_and_is_round_whole() {
        // Both cells of a wide character are selected whatever the selection reached (`select_cell`): a run of two.
        let rows = screen(&["...##..."]);
        assert_eq!(corners(&rows, 0, 3, 5), [true; 4]);
        // Over a line above of its own, the corners that it meets are not round.
        let rows = screen(&["..####..", "...##..."]);
        assert_eq!(corners(&rows, 1, 3, 5), [false, false, true, true]);
    }

    #[test]
    fn a_run_that_the_rows_beside_do_not_reach_the_end_of_is_read_without_stepping_past_them() {
        // The rows beside may be shorter than the run (a screen that was resized): the cells they do not have are not selected.
        let rows = screen(&["#", "####", "#"]);
        assert_eq!(corners(&rows, 1, 0, 4), [false, true, true, false], "the first cell has one above and one below; the rest has none");
        assert_eq!(round_corners(Some(&[]), Some(&[]), 0, 4), [true; 4]);
        assert_eq!(round_corners(None, None, 3, 3), [true; 4], "an empty run is not a thing, and is not a fault");
    }

    #[test]
    fn nothing_said_is_the_look_s_own_selection() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let palette = palette(appearance);
            let said = verdict(&Keys::default(), &palette);
            assert_eq!((said.fill, said.text, said.fill_left_out, said.text_left_out), (palette.selection, None, None, None));
        }
        assert!(Keys::default().is_own());
        assert!(!Keys { round: true, ..Keys::default() }.is_own());
    }

    #[test]
    fn a_fill_that_is_told_from_the_pane_and_leaves_its_words_readable_is_used() {
        let dark = palette(Appearance::Dark);
        let blue = colour(0x264f78);
        let said = verdict(&Keys { fill: Some(blue), ..Keys::default() }, &dark);
        assert_eq!((said.fill, said.fill_left_out), (blue, None));
        let light = palette(Appearance::Light);
        let mid = colour(0x7aa2f7);
        let said = verdict(&Keys { fill: Some(mid), ..Keys::default() }, &light);
        assert_eq!((said.fill, said.fill_left_out), (mid, None));
    }

    #[test]
    fn a_fill_of_the_pane_s_own_colour_is_left_out_and_says_how_it_read() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let palette = palette(appearance);
            let ground = to_hsla(palette.bg);
            let said = verdict(&Keys { fill: Some(ground), ..Keys::default() }, &palette);
            assert_eq!(said.fill, palette.selection, "{appearance:?}: the look's own fill is used");
            let left = said.fill_left_out.expect("left out");
            assert_eq!((left.against, left.least), (Against::Pane, SELECTION_LEAST), "{appearance:?}");
            assert!((left.read - 1.0).abs() < 0.01, "{appearance:?}: {}", left.read);
        }
    }

    #[test]
    fn a_fill_that_would_lose_the_panes_text_is_left_out_unless_the_person_gave_text_that_reads() {
        // The colour of the pane's own text, as a fill, is the worst there is: the words are lost on it.
        let dark = palette(Appearance::Dark);
        let words = to_hsla(dark.fg);
        let keys = Keys { fill: Some(words), ..Keys::default() };
        let said = verdict(&keys, &dark);
        assert_eq!(said.fill, dark.selection);
        assert_eq!(said.fill_left_out.map(|left| left.against), Some(Against::PaneText));
        // With a text of the person's own that does read on it, the pair is used.
        let keys = Keys { fill: Some(colour(0xf0f0f0)), text: Some(colour(0x101010)), ..Keys::default() };
        let said = verdict(&keys, &dark);
        assert_eq!((said.fill, said.text), (colour(0xf0f0f0), Some(colour(0x101010))));
        assert_eq!((said.fill_left_out, said.text_left_out), (None, None));
    }

    #[test]
    fn a_text_colour_that_does_not_read_on_the_fill_is_left_out_and_the_cells_keep_their_own() {
        let dark = palette(Appearance::Dark);
        let said = verdict(&Keys { text: Some(to_hsla(dark.bg)), ..Keys::default() }, &dark);
        assert_eq!(said.text, None);
        let left = said.text_left_out.expect("left out");
        assert_eq!((left.against, left.least), (Against::Fill, SELECTION_TEXT_LEAST));
        assert!(left.read < SELECTION_TEXT_LEAST, "{}", left.read);
        // A text that reads on the look's own fill is used with it.
        let said = verdict(&Keys { text: Some(colour(0xffffff)), ..Keys::default() }, &dark);
        assert_eq!((said.text, said.text_left_out), (Some(colour(0xffffff)), None));
    }

    #[test]
    fn a_text_that_reads_on_the_person_s_fill_but_not_on_the_look_s_is_judged_on_the_fill_that_is_used() {
        let light = palette(Appearance::Light);
        let (fill, text) = (colour(0x1f2937), colour(0xffffff));
        let said = verdict(&Keys { fill: Some(fill), text: Some(text), ..Keys::default() }, &light);
        assert_eq!((said.fill, said.text), (fill, Some(text)), "white on a dark slate fill in a light window");
        // The same text with a fill that is left out is read on the look's own, which is pale: white does not read there.
        let said = verdict(&Keys { fill: Some(to_hsla(light.bg)), text: Some(text), ..Keys::default() }, &light);
        assert_eq!((said.fill, said.text), (light.selection, None));
        assert!(said.fill_left_out.is_some() && said.text_left_out.is_some());
    }

    #[test]
    fn the_sentence_beside_a_field_says_how_it_read_and_what_is_used_in_its_place() {
        let pane = LeftOut { read: 1.04, least: 1.5, against: Against::Pane }.words();
        assert!(pane.contains("1.0 to 1 on the pane") && pane.contains("1.5") && pane.contains("look's own fill"), "{pane}");
        let text = LeftOut { read: 2.0, least: 2.5, against: Against::Fill }.words();
        assert!(text.contains("2.0 to 1 on the fill") && text.contains("2.5") && text.contains("own text colour"), "{text}");
        let lost = LeftOut { read: 1.2, least: 2.5, against: Against::PaneText }.words();
        assert!(lost.contains("pane's text reads 1.2 to 1") && lost.contains("own fill"), "{lost}");
    }

    #[test]
    fn the_keys_are_read_from_the_config_and_what_a_file_says_nothing_of_is_the_look_s_own() {
        use crate::config::Config;
        assert!(Keys::of(&Config::default().terminal).is_own());
        assert!(Keys::of(&Config::parse("").unwrap().terminal).is_own());
        let config = Config::parse("[terminal]\nselection_round = true\nselection_bg = \"#264f78\"\nselection_fg = \"ffffff\"\n").unwrap();
        let keys = Keys::of(&config.terminal);
        assert_eq!((keys.round, keys.fill, keys.text), (true, Some(colour(0x264f78)), Some(colour(0xffffff))));
    }

    /// The terminal colours of a look that a file made: a dark ground, pale text and a dark blue selection, then `extra` lines of the file.
    fn made_by_a_file(extra: &str) -> TermPalette {
        let ansi = ["\"#202020\""; 16].join(", ");
        let text = format!(
            "name = \"Selected text\"\nfamily = \"dark\"\nbackground = \"#101820\"\nforeground = \"#d0d8e0\"\ncursor = \"#d0d8e0\"\nselection = \"#304860\"\naccent = \"#4090d0\"\n{extra}ansi = [{ansi}]\n"
        );
        let file = crate::import::SchemeFile::parse("imported-test-selected-text", &text).expect("a file of a look");
        crate::theme::custom::scheme_of(&file).expect("a look of the window").term
    }

    #[test]
    fn a_scheme_that_says_the_colour_of_selected_text_makes_the_selected_letters_take_it() {
        let term = made_by_a_file("selection_text = \"#fff5d0\"\n");
        let said = verdict(&Keys::default(), &term);
        assert_eq!((said.fill, said.text), (term.selection, Some(colour(0xfff5d0))), "the look's own fill and the look's own letters");
        assert_eq!((said.fill_left_out, said.text_left_out), (None, None));
    }

    #[test]
    fn the_persons_selection_fg_wins_over_the_scheme_s_colour_and_where_it_does_not_read_the_scheme_s_is_what_is_left() {
        let term = made_by_a_file("selection_text = \"#fff5d0\"\n");
        let said = verdict(&Keys { text: Some(colour(0xffffff)), ..Keys::default() }, &term);
        assert_eq!((said.text, said.text_left_out), (Some(colour(0xffffff)), None), "what the person says is used where it reads");
        // The colour of the selection itself does not read on it: it is left out, and the letters are what the look says, as they were before the person wrote.
        let said = verdict(&Keys { text: Some(to_hsla(term.bg)), ..Keys::default() }, &term);
        assert_eq!(said.text, Some(colour(0xfff5d0)));
        assert_eq!(said.text_left_out.map(|left| left.against), Some(Against::Fill));
    }

    #[test]
    fn a_scheme_colour_for_selected_text_that_does_not_read_on_the_fill_is_not_used() {
        let term = made_by_a_file("selection_text = \"#304860\"\n");
        let said = verdict(&Keys::default(), &term);
        assert_eq!(said.text, None, "the letters keep their own colours");
        // On a fill of the person's own that it does read on, it is used again.
        let said = verdict(&Keys { fill: Some(colour(0xf0f0f0)), ..Keys::default() }, &term);
        assert_eq!((said.fill, said.text), (colour(0xf0f0f0), Some(colour(0x304860))));
    }

    #[test]
    fn a_scheme_that_says_nothing_of_selected_text_behaves_as_before() {
        let term = made_by_a_file("");
        let said = verdict(&Keys::default(), &term);
        assert_eq!((said.fill, said.text, said.fill_left_out, said.text_left_out), (term.selection, None, None, None));
        for scheme in crate::theme::schemes::all() {
            let said = verdict(&Keys::default(), &scheme.term);
            assert_eq!((said.fill, said.text), (scheme.term.selection, None), "{}: its letters keep their own colours", scheme.id);
        }
    }

    #[test]
    fn a_reversed_selection_fills_a_cell_with_the_colour_of_its_text_and_reads_in_the_colour_it_stands_on() {
        let keys = Keys { reverse: true, ..Keys::default() };
        // The plain cell of every look, its text on its ground, is swapped whole: the fill is the text's colour and the words are the ground's.
        for scheme in crate::theme::schemes::all() {
            let (text, ground) = (to_hsla(scheme.term.fg), to_hsla(scheme.term.bg));
            let said = verdict(&keys, &scheme.term);
            assert!(said.reverse_fill && said.reverse_text && said.reverses(), "{}", scheme.id);
            assert_eq!(cell(&said, &scheme.term, text, ground), (text, Some(ground)), "{}: the text's colour is the fill, the ground is the text", scheme.id);
        }
        // A yellow word on the ground of a dark look is selected in yellow, and a dim one is the colour it is at its full strength.
        let dark = palette(Appearance::Dark);
        let said = verdict(&keys, &dark);
        let yellow = colour(0xf0c83c);
        assert_eq!(cell(&said, &dark, yellow, to_hsla(dark.bg)), (yellow, Some(to_hsla(dark.bg))));
        assert_eq!(cell(&said, &dark, yellow.opacity(0.62), to_hsla(dark.bg)).0, yellow, "a dimmed word is not a dimmed fill");
    }

    #[test]
    fn a_cell_that_reversed_would_not_read_has_the_looks_own_selection_and_is_never_lost() {
        let dark = palette(Appearance::Dark);
        let said = verdict(&Keys { reverse: true, ..Keys::default() }, &dark);
        let looks = (dark.selection, None);
        // Text the colour of the pane: the fill could not be told from it.
        assert_eq!(cell(&said, &dark, to_hsla(dark.bg), to_hsla(dark.bg)), looks, "text that is the pane's colour");
        // Text that stands on a colour like its own: the words could not be read on the fill.
        assert_eq!(cell(&said, &dark, colour(0x808080), colour(0x909090)), looks, "a grey word on a grey ground");
    }

    #[test]
    fn a_colour_the_person_gave_is_kept_for_its_part_and_the_other_part_is_reversed_where_it_reads() {
        let dark = palette(Appearance::Dark);
        let blue = colour(0x264f78);
        let said = verdict(&Keys { reverse: true, fill: Some(blue), ..Keys::default() }, &dark);
        assert_eq!((said.reverse_fill, said.reverse_text, said.fill), (false, true, blue), "the fill is theirs; only the text is reversed");
        // A pale ground reads on the blue and is the text; the ground of the pane is too dark to read on it, so the cell's own text stays.
        assert_eq!(cell(&said, &dark, colour(0x303030), colour(0xf0f0f0)), (blue, Some(colour(0xf0f0f0))));
        assert_eq!(cell(&said, &dark, colour(0xd0d0d0), to_hsla(dark.bg)), (blue, None));
        // Their text colour is kept as well: with both given, nothing is reversed and every cell is as `verdict` says.
        let both = verdict(&Keys { reverse: true, fill: Some(blue), text: Some(colour(0xffffff)), ..Keys::default() }, &dark);
        assert!(!both.reverses());
        assert_eq!(cell(&both, &dark, colour(0x303030), colour(0xf0f0f0)), (both.fill, both.text));
    }

    #[test]
    fn nothing_is_reversed_unless_the_file_says_so_and_the_key_is_read_from_it() {
        use crate::config::Config;
        for scheme in crate::theme::schemes::all() {
            let said = verdict(&Keys::default(), &scheme.term);
            assert!(!said.reverses(), "{}", scheme.id);
            assert_eq!(cell(&said, &scheme.term, to_hsla(scheme.term.fg), to_hsla(scheme.term.bg)), (scheme.term.selection, None), "{}: the look's own", scheme.id);
        }
        assert!(!Keys::of(&Config::default().terminal).reverse && !Keys::of(&Config::parse("").unwrap().terminal).reverse);
        let keys = Keys::of(&Config::parse("[terminal]\nselection_reverse = true\n").unwrap().terminal);
        assert!(keys.reverse && !keys.is_own(), "{keys:?}");
        assert!(Config::parse("[terminal]\nselection_reverse = \"yes\"\n").is_err(), "a word is not a yes");
    }
}
