//! The editor of a look (build185, e1): what the sheet of `Edit this scheme` and `New scheme` holds, as plain values with no window.
//!
//! A look is five colours that a person can say, the sixteen colours of a terminal, and one name. The terminal's background, its text, its cursor, the
//! colour of a selection and the accent are the wells of the sheet; everything else is worked out from them by the rules that every look has had since
//! the first (`Theme::from_scheme`: the surfaces of the window from the background, the ink from the text, the hues of the terminal moved to read on the
//! ground). The sixteen colours of the terminal stay what the look the sheet began with has until one of them is changed (b3355), as the file of a look
//! written by hand has them when it says nothing of them. So a look that was typed in the sheet is the same value as the look of a file that says those
//! colours (`by_hand::made_of`), which is what lets the sheet show the window in it before anything is written.
//!
//! The text of each well is kept as it was typed: a colour that is not whole yet (`#1a2`) is told in words under its well and the
//! colour that was whole before it is the one the window keeps wearing. The window itself is the preview, and while it is, it carries
//! `TRYING_ID`: a word that no file can have, so that nothing that is chosen, saved or looked up by id can mistake the colours that are
//! only being tried for a look of the list.

use super::by_hand::{ANSI, Hand, accent_of, made_of};
use super::Scheme;
use crate::graphemes;
use crate::import;
use crate::theme::{Appearance, over, to_hsla, to_rgb};
use alacritty_terminal::vte::ansi::Rgb;

mod readings;
mod worry;
pub use readings::{Pair, Reading};
pub use worry::Worry;

/// The id that the window's theme carries while the sheet is trying colours on. It is not an id that a file of looks could be called
/// (`import::hand_id_ok` wants lower-case letters, digits and dashes), and no look of the list has it.
pub const TRYING_ID: &str = "(editing)";

/// What the window's theme is called while the sheet is trying colours on.
pub const TRYING_NAME: &str = "Editing";

/// What the one line over `Save` says when words are hard to read somewhere in the colours as they stand.
pub const HARD_TO_READ: &str = tr_const!("Some text is hard to read");

/// The most letters a name may have: the reader of a file cuts a longer one, and the sheet says so before it is cut.
pub const MOST_LETTERS: usize = 60;

/// One of the colours a person says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Well {
    /// What the terminal's panes are painted with, and what the window's own surfaces are worked out from.
    Background,
    /// What the terminal's text is painted with.
    Text,
    /// What can be pressed, and what a link is written in.
    Accent,
    /// The block that stands where the next letter goes.
    Cursor,
    /// What is painted behind the text that was selected.
    Selection,
}

impl Well {
    /// The five, in the order the sheet lists them.
    pub const ALL: [Well; 5] = [Well::Background, Well::Text, Well::Accent, Well::Cursor, Well::Selection];

    fn at(self) -> usize {
        match self {
            Well::Background => 0,
            Well::Text => 1,
            Well::Accent => 2,
            Well::Cursor => 3,
            Well::Selection => 4,
        }
    }

    /// What the row of the sheet calls it.
    pub fn label(self) -> &'static str {
        match self {
            Well::Background => tr!("Background"),
            Well::Text => tr!("Text"),
            Well::Accent => tr!("Accent"),
            Well::Cursor => tr!("Cursor"),
            Well::Selection => tr!("Selection"),
        }
    }

    /// The word the probe names of the sheet carry for it.
    pub fn word(self) -> &'static str {
        match self {
            Well::Background => "background",
            Well::Text => "text",
            Well::Accent => "accent",
            Well::Cursor => "cursor",
            Well::Selection => "selection",
        }
    }
}

/// How many colours the sheet holds: the five of the wells and the sixteen of the terminal.
const SLOTS: usize = 5 + 16;

/// One colour of the sheet: a well, or one of the sixteen colours of the terminal, numbered as the terminal numbers them (0 to 7 are the standard ones, black to
/// white, and 8 to 15 the bright ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Well(Well),
    Ansi(usize),
}

impl Slot {
    /// The sixteen colours of the terminal, in the order of their numbers.
    pub fn ansi() -> impl Iterator<Item = Slot> {
        (0..16).map(Slot::Ansi)
    }

    /// Every colour of the sheet: the five wells and then the sixteen of the terminal.
    pub fn all() -> impl Iterator<Item = Slot> {
        Well::ALL.into_iter().map(Slot::Well).chain(Slot::ansi())
    }

    fn at(self) -> usize {
        match self {
            Slot::Well(well) => well.at(),
            Slot::Ansi(at) => 5 + at,
        }
    }

    /// What the colour is called in the middle of a sentence, in lower case: the name of a well, and for a colour of the terminal the word of its file with a space
    /// for the underscore (`red`, `bright red`). The words that the sheet writes over its swatches are the window's own (`theme_editor_ui.rs`).
    pub fn name(self) -> String {
        match self {
            Slot::Well(well) => well.label().to_lowercase(),
            Slot::Ansi(at) => ANSI[at].replace('_', " "),
        }
    }

    /// The word that a script and the probe names call it by: the word of a well, and for a colour of the terminal the one that a file of a look has for it
    /// (`red`, `bright_red`).
    pub fn word(self) -> &'static str {
        match self {
            Slot::Well(well) => well.word(),
            Slot::Ansi(at) => ANSI[at],
        }
    }

    /// The colour that this word names (`word` is its other way), or none.
    pub fn of_word(word: &str) -> Option<Slot> {
        Slot::all().find(|slot| slot.word() == word)
    }
}

/// The colours of a look as the sheet holds them: the five of the wells, and the sixteen of the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    colours: [Rgb; SLOTS],
}

impl Tokens {
    /// The colours a look has now: the ones the sheet opens with. A selection is the colour it comes to on the pane: Cursio's own two let the pane
    /// through theirs, and the file of a look has no way to say that, only a colour.
    pub fn of(look: &Scheme) -> Tokens {
        let selection = to_rgb(over(look.term.selection, to_hsla(look.term.bg)));
        let mut colours = [look.term.bg; SLOTS];
        colours[..5].copy_from_slice(&[look.term.bg, look.term.fg, accent_of(look), look.term.cursor, selection]);
        colours[5..].copy_from_slice(&look.term.ansi);
        Tokens { colours }
    }

    pub fn get(&self, well: Well) -> Rgb {
        self.colours[well.at()]
    }

    /// The colour of a well or of the terminal.
    pub fn slot(&self, slot: Slot) -> Rgb {
        self.colours[slot.at()]
    }

    fn put(&mut self, slot: Slot, colour: Rgb) {
        self.colours[slot.at()] = colour;
    }

    /// What each colour says, as the field of it is written.
    fn texts(&self) -> [String; SLOTS] {
        std::array::from_fn(|at| hex(self.colours[at]))
    }
}

/// A colour as the file of a look writes it and the field of the sheet shows it: `#rrggbb`, lower case.
pub fn hex(colour: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", colour.r, colour.g, colour.b)
}

/// What a field of the sheet says, read as a colour: six hexadecimal digits, with or without the `#`, in either case, and blanks round it
/// left alone. Three digits are not read: a colour that the sheet is given as `#1a2` on the way to `#1a2b3c` would flash the window
/// in a colour nobody typed.
pub fn read_hex(text: &str) -> Option<Rgb> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(Rgb { r: (value >> 16) as u8, g: (value >> 8) as u8, b: value as u8 })
}

/// What is said under the well whose text is not a colour (yet). The same words whether the field is empty or half written.
pub const NOT_A_COLOUR: &str = tr_const!("Write it as #rrggbb, six digits");

/// What a name says about itself: its letters, as the picker will show them. Control characters are not letters, nor are the marks that turn a line round
/// (`wire::is_turning`: a paste brings them, and the name is drawn in the picker and the palette), and the blanks at its ends and the second of two in a row are not either.
pub fn clean_name(text: &str) -> String {
    let kept: String = text.chars().filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Two names are one name when they read the same: the case, the blanks and the way a letter is written (one character, or a letter and the mark put on it) are not what tells one from another, as in every other
/// place that holds a person's words up one against the other (`fold::lower`).
pub fn same_name(a: &str, b: &str) -> bool {
    crate::fold::lower(&clean_name(a)) == crate::fold::lower(&clean_name(b))
}

/// A name for a look that starts from this one and is the person's own: `My Nord`, and `My Nord 2` when that is taken.
pub fn first_name_over(of: &str, taken: &[(String, String)]) -> String {
    let mut name = tr_f!("My {of}", of = of);
    let mut number = 1;
    while taken.iter().any(|(_, name_taken)| same_name(name_taken, &name)) {
        number += 1;
        name = tr_f!("My {of} {number}", of = of, number = number);
    }
    name
}

/// What the sheet holds while it is open: the look it began with, what was typed, and the name.
#[derive(Clone, Debug)]
pub struct Draft {
    /// The look the sheet began with: the sixteen colours of the terminal and the family come from it until the background says another.
    base: Scheme,
    /// The id of the look that is being changed where it stands (a look of the person's own), none for a look that is new.
    in_place: Option<&'static str>,
    /// What the name was when the sheet opened.
    began_name: String,
    name: String,
    /// What the colours were when the sheet opened.
    began: Tokens,
    /// The colours as the last whole texts say them: what the window wears while a text is not whole.
    good: Tokens,
    /// What each field says now: the five wells, then the sixteen colours of the terminal (`Slot::at`).
    texts: [String; SLOTS],
    /// What is hard to read or to see in the colours as they stand (`worry.rs`), made again each time they change.
    worried: Vec<Worry>,
    /// What each well reads at in the colours as they stand (`readings.rs`), in the order of `Well::ALL`, made again with `worried`.
    read: [Option<Reading>; 5],
}

impl Draft {
    /// The sheet over `base`. `in_place` says that the look is changed where it stands (it must be one the person's own); otherwise it is a
    /// new look that starts from `base`, with a name of its own that no look has (`taken` is `(id, name)` of every look there is).
    pub fn new(base: &Scheme, in_place: bool, taken: &[(String, String)]) -> Draft {
        let began = Tokens::of(base);
        let name = if in_place { base.name.to_string() } else { first_name_over(base.name, taken) };
        let mut draft = Draft {
            base: *base,
            in_place: in_place.then_some(base.id),
            began_name: name.clone(),
            name,
            began,
            good: began,
            texts: began.texts(),
            worried: Vec::new(),
            read: [None; 5],
        };
        draft.judge();
        draft
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the look is changed where it stands (a look of the person's own), and not copied into a new one.
    pub fn is_in_place(&self) -> bool {
        self.in_place.is_some()
    }

    /// The id of the look that is changed where it stands, when it is: the name of its file, which a new name does not change, so that `theme = "..."`
    /// still says it.
    pub fn in_place_id(&self) -> Option<&'static str> {
        self.in_place
    }

    pub fn set_name(&mut self, text: &str) {
        self.name = text.to_string();
    }

    /// What the field of this well says.
    pub fn text(&self, well: Well) -> &str {
        self.slot_text(Slot::Well(well))
    }

    /// What the field of this colour says, a well or one of the sixteen of the terminal.
    pub fn slot_text(&self, slot: Slot) -> &str {
        &self.texts[slot.at()]
    }

    /// The field of this well says this now. A text that is a colour becomes the colour of the well; one that is not leaves the colour as
    /// it was, and the sheet tells why under the well (`trouble`).
    pub fn set_text(&mut self, well: Well, text: &str) {
        self.set_slot_text(Slot::Well(well), text);
    }

    /// The field of this colour says this now, as `set_text` has it for a well.
    pub fn set_slot_text(&mut self, slot: Slot, text: &str) {
        self.texts[slot.at()] = text.to_string();
        if let Some(colour) = read_hex(text) {
            let before = self.good;
            self.good.put(slot, colour);
            if self.good != before {
                self.judge();
            }
        }
    }

    /// This colour is this one now, as if it had been typed: the field says it as a field writes a colour. What a picker and a swap of two colours make.
    pub fn put_colour(&mut self, slot: Slot, colour: Rgb) {
        self.set_slot_text(slot, &hex(colour));
    }

    /// The two colours of the terminal change places. A text that is not whole is left behind: what changes places are the colours as they stand.
    pub fn swap_ansi(&mut self, a: usize, b: usize) {
        let (first, second) = (self.good.slot(Slot::Ansi(a)), self.good.slot(Slot::Ansi(b)));
        self.put_colour(Slot::Ansi(a), second);
        self.put_colour(Slot::Ansi(b), first);
    }

    /// What is said under the well when its text is not a colour.
    pub fn trouble(&self, well: Well) -> Option<&'static str> {
        self.slot_trouble(Slot::Well(well))
    }

    /// What is said under this colour when its text is not a colour (yet). The same words for a well and for a colour of the terminal.
    pub fn slot_trouble(&self, slot: Slot) -> Option<&'static str> {
        read_hex(self.slot_text(slot)).is_none().then_some(tr!(NOT_A_COLOUR))
    }

    /// The colours as they stand: the whole ones that were typed, and for a colour whose text is not whole the one it had before.
    pub fn tokens(&self) -> Tokens {
        self.good
    }

    /// The colour of a well or of the terminal as it stands.
    pub fn slot_colour(&self, slot: Slot) -> Rgb {
        self.good.slot(slot)
    }

    /// Whether anything is different from when the sheet opened: a colour or the name.
    pub fn changed(&self) -> bool {
        self.good != self.began || clean_name(&self.name) != clean_name(&self.began_name)
    }

    /// Everything is put back as it was when the sheet opened: the fields of the colours and the name.
    pub fn revert(&mut self) {
        self.good = self.began;
        self.texts = self.began.texts();
        self.name = self.began_name.clone();
        self.judge();
    }

    /// The look that these colours make, with the sixteen colours of the terminal as they stand (the look the sheet began with has them until one is changed),
    /// and the family that the background says. This is what the file of a look that says these colours would be read as.
    pub fn look(&self, id: &'static str, name: &'static str) -> Scheme {
        let said = |colour: Rgb| Some([colour.r, colour.g, colour.b]);
        let tokens = self.good;
        let hand = Hand {
            background: said(tokens.get(Well::Background)),
            foreground: said(tokens.get(Well::Text)),
            accent: said(tokens.get(Well::Accent)),
            cursor: said(tokens.get(Well::Cursor)),
            selection: said(tokens.get(Well::Selection)),
            ansi: std::array::from_fn(|at| said(tokens.slot(Slot::Ansi(at)))),
            ..Hand::default()
        };
        let mut look = made_of(id, name, &hand, &self.base);
        // Said as a colour, so a selection that lets the pane through (Cursio's own two) is the colour it comes to on the pane, as `Tokens::of` has it. One that
        // is not touched, on a background that is not touched, stays the look's own: the colour it comes to is that only to the nearest of 256, a look that is
        // made to sit at the table's floor (1.5 to 1) comes to a hair under it, and nobody is to be told that of a colour that they did not change.
        let untouched = tokens.get(Well::Selection) == self.began.get(Well::Selection) && tokens.get(Well::Background) == self.began.get(Well::Background);
        look.term.selection =
            if untouched { self.base.term.selection } else { to_hsla(to_rgb(over(look.term.selection, to_hsla(look.term.bg)))) };
        look
    }

    /// Whether the colours as they stand make a light or a dark look: the family that the background says, as `look` has it. The sheet tells it beside the
    /// background, and it follows the field as the colour is typed.
    pub fn family(&self) -> Appearance {
        self.look(TRYING_ID, TRYING_NAME).family
    }

    /// What the window wears while the sheet is open: the look the sheet began with while nothing is different from it (so that the window
    /// does not change by being asked for the sheet), and the colours typed after that, under `TRYING_ID`.
    pub fn preview(&self) -> Scheme {
        if self.good == self.began { self.base } else { self.look(TRYING_ID, TRYING_NAME) }
    }

    /// What is hard to read or to see under this well in the colours as they stand, in words, or none. It is told and never refused: the colours are the
    /// person's, and the window already wears them.
    pub fn worry(&self, well: Well) -> Option<&'static str> {
        self.worried.iter().find(|worry| worry.well == well).map(|worry| worry.says)
    }

    /// Whether WORDS are hard to read somewhere in the colours as they stand: what the one line over `Save` says. A mark that is only seen (the cursor, the
    /// shape of a selection) is told under its well and is no part of it.
    pub fn hard_to_read(&self) -> bool {
        self.worried.iter().any(|worry| worry.text)
    }

    /// What the colour of this well reads at, in the pair of it that reads least well (`readings.rs`), or none for the background, which is what the others are
    /// read on. It is of the colours as they stand, so a text that is not a colour yet leaves the number the whole one before it made.
    pub fn reading(&self, well: Well) -> Option<Reading> {
        self.read[well.at()]
    }

    /// What the colours as the window wears them would be told of, and what each reads at: the look the sheet began with while nothing is different from it, as
    /// `preview` has it.
    fn judge(&mut self) {
        let seen = self.preview();
        self.worried = worry::worries(&seen);
        self.read = readings::readings(&seen);
    }

    /// Why the name cannot be kept, in a sentence, or none. `others` is `(id, name)` of every look there is; the look that is changed where
    /// it stands is not one of the others.
    pub fn name_trouble(&self, others: &[(String, String)]) -> Option<String> {
        let name = clean_name(&self.name);
        if name.is_empty() {
            return Some(tr!("Give the scheme a name").to_string());
        }
        if graphemes::head(&name, MOST_LETTERS).len() < name.len() {
            return Some(tr_f!("A name has at most {MOST_LETTERS} letters", MOST_LETTERS = MOST_LETTERS));
        }
        let own = self.in_place;
        others
            .iter()
            .find(|(id, other)| Some(id.as_str()) != own && same_name(other, &name))
            .map(|(_, other)| tr_f!("There is already a scheme called {other}", other = other))
    }
}

/// Every look there is, as `(id, name)`: what a name is asked against.
pub fn looks_there_are() -> Vec<(String, String)> {
    super::all().iter().map(|look| (look.id.to_string(), look.name.to_string())).collect()
}

/// Whether a look can be changed where it stands: it is a file of the person's own in the folder of looks (`schemes/ID.toml`). The built-in ones have
/// no file to change, and the ones that came from another terminal are written by the import (`imported-`) and are not made over by hand.
pub fn editable(id: &str) -> bool {
    !id.starts_with(import::ID_PREFIX) && super::find(id).is_some()
}

#[cfg(test)]
mod tests {
    use super::super::{OwnList, by_hand};
    use super::*;
    use crate::theme::{Chrome, Theme, schemes};

    fn nord() -> Scheme {
        *schemes::find("nord").expect("Nord is built in")
    }

    fn rgb(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    #[test]
    fn a_colour_is_read_with_or_without_the_hash_in_either_case_and_three_digits_are_not_read() {
        assert_eq!(read_hex("#1a2b3c"), Some(rgb(0x1a, 0x2b, 0x3c)));
        assert_eq!(read_hex("1A2B3C"), Some(rgb(0x1a, 0x2b, 0x3c)));
        assert_eq!(read_hex("  #1a2b3c  "), Some(rgb(0x1a, 0x2b, 0x3c)));
        assert_eq!(hex(rgb(0, 10, 255)), "#000aff");
        let long = format!("#{}", "a".repeat(10_000));
        for not in ["", "#", "#1a2", "1a2", "#1a2b3", "#1a2b3c4", "#12345g", "red", "#1a2b3c;", "# 1a2b3c", "##1a2b3c", "#ab\u{e9}cd", "\u{ff10}\u{ff11}\u{ff12}\u{ff13}\u{ff14}\u{ff15}", long.as_str()]
        {
            assert_eq!(read_hex(not), None, "{not:?}");
        }
    }

    #[test]
    fn the_five_colours_of_a_look_are_the_ones_it_has_as_the_pane_shows_them() {
        let look = nord();
        let tokens = Tokens::of(&look);
        assert_eq!(tokens.get(Well::Background), look.term.bg);
        assert_eq!(tokens.get(Well::Text), look.term.fg);
        assert_eq!(tokens.get(Well::Cursor), look.term.cursor);
        match look.chrome {
            Chrome::Derived { accent } => assert_eq!(tokens.get(Well::Accent), accent),
            Chrome::Hand => panic!("Nord is a derived look"),
        }
        // Cursio's own looks let the pane show through their selection, and are written by hand: the well says the colour a selection comes to on the
        // pane and the accent of the window.
        let dark = *schemes::find(schemes::CURSIO_DARK).expect("Cursio Dark");
        assert!(dark.term.selection.a < 1.0, "the premise: Cursio Dark's selection is see-through");
        let tokens = Tokens::of(&dark);
        assert_eq!(tokens.get(Well::Selection), to_rgb(over(dark.term.selection, to_hsla(dark.term.bg))));
        assert_eq!(tokens.get(Well::Accent), to_rgb(Theme::from_scheme(&dark).accent));
    }

    #[test]
    fn a_new_look_is_named_over_the_one_it_starts_from_and_a_number_when_that_is_taken() {
        let taken = vec![("nord".to_string(), "Nord".to_string())];
        assert_eq!(first_name_over("Nord", &taken), "My Nord");
        let taken = vec![("a".to_string(), "My Nord".to_string()), ("b".to_string(), "my  nord 2".to_string())];
        assert_eq!(first_name_over("Nord", &taken), "My Nord 3");
        assert!(same_name(" My  NORD ", "my nord"));
        assert!(!same_name("My Nord", "My-Nord"));
        assert_eq!(clean_name("  a\u{7}b \t c\n"), "ab c");
    }

    #[test]
    fn a_name_has_none_of_the_marks_that_turn_a_line_round_and_is_the_same_name_without_them() {
        // A name that was pasted may carry a mark of U+202A to U+202E or of U+2066 to U+2069: it shows nothing, it sets the rest of the picker's line the other way, and two looks that
        // read the same were two looks, since the check of a taken name did not see the mark.
        assert_eq!(clean_name("No\u{202e}rd \u{2066}Light\u{2069}"), "Nord Light");
        assert!(same_name("Nord", "No\u{202e}rd"), "a look is not named as another is, with a mark that shows nothing between its letters");
    }

    #[test]
    fn what_is_typed_that_is_a_colour_is_kept_and_what_is_not_yet_keeps_the_colour_it_had_and_says_why() {
        let mut draft = Draft::new(&nord(), false, &looks_there_are());
        assert!(!draft.changed());
        draft.set_text(Well::Background, "#102030");
        assert_eq!(draft.tokens().get(Well::Background), rgb(0x10, 0x20, 0x30));
        assert!(draft.changed());
        draft.set_text(Well::Background, "#10203");
        assert_eq!(draft.tokens().get(Well::Background), rgb(0x10, 0x20, 0x30), "half a colour keeps the whole one before it");
        assert_eq!(draft.trouble(Well::Background), Some(NOT_A_COLOUR));
        assert_eq!(draft.text(Well::Background), "#10203", "and the field keeps what was typed");
        draft.set_text(Well::Background, "#102031");
        assert_eq!(draft.trouble(Well::Background), None);
        assert_eq!(draft.trouble(Well::Text), None, "the other wells are untouched");
    }

    #[test]
    fn the_preview_is_the_look_itself_while_nothing_is_different_and_the_typed_colours_after() {
        let base = nord();
        let mut draft = Draft::new(&base, false, &looks_there_are());
        assert_eq!(draft.preview(), base, "asking for the sheet changes nothing in the window");
        draft.set_text(Well::Accent, "#ff0000");
        let seen = draft.preview();
        assert_eq!(seen.id, TRYING_ID);
        assert_eq!(seen.term.bg, base.term.bg, "what was not typed is the look's");
        assert_eq!(accent_of(&seen), rgb(255, 0, 0));
        draft.set_text(Well::Accent, &hex(Tokens::of(&base).get(Well::Accent)));
        assert_eq!(draft.preview(), base, "typing the colour that was there is no difference");
    }

    #[test]
    fn revert_puts_back_the_name_and_every_colour() {
        let mut draft = Draft::new(&nord(), false, &looks_there_are());
        let began_name = draft.name().to_string();
        draft.set_name("Something else");
        draft.set_text(Well::Cursor, "#ffffff");
        draft.set_text(Well::Selection, "#12");
        assert!(draft.changed());
        draft.revert();
        assert!(!draft.changed());
        assert_eq!(draft.name(), began_name);
        assert_eq!(draft.text(Well::Selection), hex(Tokens::of(&nord()).get(Well::Selection)), "a half-typed text goes too");
        assert_eq!(draft.trouble(Well::Selection), None);
    }

    #[test]
    fn a_name_that_a_look_has_is_refused_in_words_and_the_look_that_is_changed_may_keep_its_own() {
        let others = looks_there_are();
        let mut draft = Draft::new(&nord(), false, &others);
        assert_eq!(draft.name_trouble(&others), None, "the name it starts with is free");
        draft.set_name("  nORD ");
        assert_eq!(draft.name_trouble(&others).as_deref(), Some("There is already a scheme called Nord"));
        draft.set_name("  ");
        assert_eq!(draft.name_trouble(&others).as_deref(), Some("Give the scheme a name"));
        draft.set_name(&"x".repeat(MOST_LETTERS + 1));
        assert_eq!(draft.name_trouble(&others).as_deref(), Some("A name has at most 60 letters"));
        draft.set_name(&"x".repeat(MOST_LETTERS));
        assert_eq!(draft.name_trouble(&others), None);
        // A look that is changed where it stands is not another look than itself.
        let mut in_place = Draft::new(&nord(), true, &others);
        assert_eq!(in_place.name(), "Nord");
        assert_eq!(in_place.name_trouble(&others), None);
        in_place.set_name("Cursio Light");
        assert!(in_place.name_trouble(&others).is_some(), "but it may not take another look's name");
    }

    #[test]
    fn the_look_that_was_typed_is_the_look_of_a_file_that_says_the_same_five_colours() {
        let base = nord();
        let mut draft = Draft::new(&base, false, &looks_there_are());
        for (well, text) in [
            (Well::Background, "#101820"),
            (Well::Text, "#e0e8f0"),
            (Well::Accent, "#ff8040"),
            (Well::Cursor, "#80ff40"),
            (Well::Selection, "#304050"),
        ] {
            draft.set_text(well, text);
        }
        let typed = draft.look("typed-test", "Typed Test");
        let file = "background = \"#101820\"\nforeground = \"#e0e8f0\"\naccent = \"#ff8040\"\ncursor = \"#80ff40\"\nselection = \"#304050\"\n";
        let hand = by_hand::parse(file).expect("a file of five colours");
        assert_eq!(by_hand::made_of("typed-test", "Typed Test", &hand, &base), typed);
        assert_eq!(typed.family, crate::theme::Appearance::Dark, "the family follows the background");
        draft.set_text(Well::Background, "#f8f4ec");
        assert_eq!(draft.look("typed-test", "Typed Test").family, crate::theme::Appearance::Light);
    }

    #[test]
    fn the_id_of_the_colours_that_are_only_tried_is_no_look_and_no_file() {
        assert!(schemes::find(TRYING_ID).is_none());
        assert!(!import::hand_id_ok(TRYING_ID));
    }

    #[test]
    fn a_pair_that_cannot_be_read_is_told_under_its_well_and_is_not_refused() {
        let mut draft = Draft::new(&nord(), false, &looks_there_are());
        assert!(!draft.hard_to_read(), "a look of the list is asked for as it stands");
        for well in Well::ALL {
            assert_eq!(draft.worry(well), None, "{well:?}");
        }
        let background = Tokens::of(&nord()).get(Well::Background);
        draft.set_text(Well::Text, &hex(background));
        assert_eq!(draft.trouble(Well::Text), None, "a colour that is whole is no refusal");
        assert_eq!(draft.tokens().get(Well::Text), background, "it is worn all the same");
        assert_eq!(draft.worry(Well::Text), Some("Text is hard to read on this background"));
        assert!(draft.hard_to_read());
        assert_eq!(draft.worry(Well::Cursor), None, "the other wells are told on their own");
        draft.revert();
        assert!(!draft.hard_to_read());
        assert_eq!(draft.worry(Well::Text), None);
    }

    #[test]
    fn a_colour_that_only_has_to_be_seen_is_told_but_is_no_part_of_the_line_about_text() {
        let mut draft = Draft::new(&nord(), false, &looks_there_are());
        draft.set_text(Well::Cursor, &hex(Tokens::of(&nord()).get(Well::Background)));
        assert_eq!(draft.worry(Well::Cursor), Some("The cursor is hard to see on this background"));
        assert!(!draft.hard_to_read(), "a cursor is not text: the one line over Save is for words");
    }

    #[test]
    fn only_a_look_of_the_persons_own_is_changed_where_it_stands() {
        assert!(!editable("nord"), "a built-in look has no file");
        assert!(!editable("dark"));
        assert!(!editable("nothing-of-this-name"));
        let dir = crate::testkit::import::tests_folder("edit-editable");
        std::fs::write(dir.join("mine-test.toml"), "name = \"Mine\"\nextends = \"nord\"\naccent = \"#ff8040\"\n").expect("a file of a look");
        let own = OwnList::begin();
        assert!(own.reload(&dir).is_empty());
        assert!(editable("mine-test"), "a file of the person's own");
        assert!(!editable("imported-mine"), "a look that came from another terminal is not made over by hand");
        drop(own);
    }

    #[test]
    fn a_colour_of_the_sheet_is_known_by_a_word_and_by_a_name_and_there_are_twenty_one() {
        assert_eq!(Slot::all().count(), 21);
        assert_eq!(Slot::ansi().count(), 16);
        assert_eq!(Slot::of_word("bright_red"), Some(Slot::Ansi(9)));
        assert_eq!(Slot::of_word("black"), Some(Slot::Ansi(0)));
        assert_eq!(Slot::of_word("selection"), Some(Slot::Well(Well::Selection)));
        assert_eq!(Slot::of_word("nothing"), None);
        assert_eq!(Slot::Ansi(12).name(), "bright blue");
        assert_eq!(Slot::Well(Well::Text).name(), "text");
        for slot in Slot::all() {
            assert_eq!(Slot::of_word(slot.word()), Some(slot), "{slot:?}");
            if let Slot::Ansi(_) = slot {
                assert_eq!(slot.name().replace(' ', "_"), slot.word(), "the name and the word of a colour of the terminal are one");
            }
        }
    }

    #[test]
    fn the_sixteen_colours_of_the_terminal_stay_the_looks_own_until_one_is_changed_and_a_changed_one_is_worn_with_the_fifteen_that_were_not() {
        let base = nord();
        let mut draft = Draft::new(&base, false, &looks_there_are());
        for at in 0..16 {
            assert_eq!(draft.slot_colour(Slot::Ansi(at)), base.term.ansi[at], "ansi {at}");
            assert_eq!(draft.slot_text(Slot::Ansi(at)), hex(base.term.ansi[at]), "ansi {at}");
        }
        assert!(!draft.changed());
        draft.set_slot_text(Slot::Ansi(9), "#ff5555");
        assert!(draft.changed());
        let seen = draft.preview();
        assert_eq!(seen.id, TRYING_ID);
        for at in 0..16 {
            assert_eq!(seen.term.ansi[at], if at == 9 { rgb(0xff, 0x55, 0x55) } else { base.term.ansi[at] }, "ansi {at}");
        }
        assert_eq!(seen.term.bg, base.term.bg, "what was not typed is the look's");
        // Half a colour keeps the whole one before it and says why, as the well of a colour does.
        draft.set_slot_text(Slot::Ansi(9), "#ff55");
        assert_eq!(draft.slot_colour(Slot::Ansi(9)), rgb(0xff, 0x55, 0x55));
        assert_eq!(draft.slot_trouble(Slot::Ansi(9)), Some(NOT_A_COLOUR));
        assert_eq!(draft.slot_trouble(Slot::Ansi(1)), None, "the others are untouched");
        // The colour that was there, typed again, is no difference.
        draft.set_slot_text(Slot::Ansi(9), &hex(base.term.ansi[9]));
        assert!(!draft.changed());
        assert_eq!(draft.preview(), base);
        // Revert puts back the colours of the terminal as it does the five.
        draft.set_slot_text(Slot::Ansi(2), "#00ff00");
        draft.set_slot_text(Slot::Ansi(3), "#12");
        assert!(draft.changed());
        draft.revert();
        assert!(!draft.changed());
        assert_eq!(draft.slot_text(Slot::Ansi(3)), hex(base.term.ansi[3]), "a half-typed text goes too");
        assert_eq!(draft.slot_trouble(Slot::Ansi(3)), None);
    }

    #[test]
    fn two_colours_of_the_terminal_change_places_and_the_same_two_again_are_back() {
        let base = nord();
        assert_ne!(base.term.ansi[0], base.term.ansi[7], "the premise: black and white differ");
        let mut draft = Draft::new(&base, false, &looks_there_are());
        draft.swap_ansi(0, 7);
        assert!(draft.changed());
        let seen = draft.preview();
        assert_eq!((seen.term.ansi[0], seen.term.ansi[7]), (base.term.ansi[7], base.term.ansi[0]));
        for at in 1..7 {
            assert_eq!(seen.term.ansi[at], base.term.ansi[at], "ansi {at} stays");
        }
        assert_eq!(draft.slot_text(Slot::Ansi(0)), hex(base.term.ansi[7]), "the fields say it as well");
        draft.swap_ansi(7, 0);
        assert!(!draft.changed(), "the same two put back are no difference");
        draft.swap_ansi(4, 4);
        assert!(!draft.changed(), "a colour changes places with itself and nothing moves");
    }

    #[test]
    fn the_look_with_colours_of_the_terminal_typed_is_the_look_of_a_file_that_says_them() {
        let base = nord();
        let mut draft = Draft::new(&base, false, &looks_there_are());
        draft.set_slot_text(Slot::Ansi(1), "#ff0000");
        draft.set_slot_text(Slot::Ansi(12), "#0000ff");
        let typed = draft.look("typed-test", "Typed Test");
        let hand = by_hand::parse("[ansi]\nred = \"#ff0000\"\nbright_blue = \"#0000ff\"\n").expect("a file of two colours of the terminal");
        assert_eq!(by_hand::made_of("typed-test", "Typed Test", &hand, &base), typed);
    }
}
