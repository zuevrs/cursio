//! The looks that a person writes by hand (build101 t3): `schemes/NAME.toml` beside the config, a file of a few lines that is a
//! look of the picker like the built-in ones and the ones that came from another terminal. It says only what it changes, and the rest
//! is taken from the look it `extends` (any look the picker has, one of the person's own as well, and Cursio Dark when it names none).
//!
//! ```toml
//! name = "Midnight"         # what the picker calls it; the file's name when left out
//! extends = "nord"          # the id of a look; what is not said here is that look's
//! family = "dark"           # light or dark; left out, it follows the background
//! background = "#0b1020"
//! foreground = "#c8d3f5"
//! accent = "#7aa2f7"
//! [ansi]                    # or `ansi = [` sixteen colours `]`
//! red = "#ff757f"
//! ```
//!
//! What is wrong in a file is said as the config says it, with its line and its column (`Config::mistake_in`), in the picker's row for
//! the file; a look that was good before keeps what it was until the file is mended. The colours are the person's: the lint of the
//! built-in looks (`look_rules`) is not run on them, and the window's own ink is worked out from them as it is for every look
//! (`Theme::from_scheme`).

use super::{Appearance, Chrome, Scheme, TermPalette, builtin, rgb, to_hsla};
use crate::config::{Config, place_in};
use crate::import::{self, colour};
use alacritty_terminal::vte::ansi::Rgb;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// The most files of looks that are read: a folder with a thousand files is not a list of looks.
pub(super) const MOST_FILES: usize = 64;
/// The most a file may be: a look is a few lines.
pub(super) const MOST_BYTES: u64 = 16 * 1024;
/// How much of the selection's place a derived one takes from the text: as `cursio import` makes one.
const SELECTION_MIX: f32 = 0.28;

/// The keys of a look's file, as a mistake names them.
const KEYS_SAID: &str = tr_const!("name, extends, family, background, foreground, cursor, selection, accent and ansi");

/// The names of the sixteen colours of a terminal, in the order of their numbers.
pub(super) const ANSI: [&str; 16] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white", "bright_black", "bright_red", "bright_green", "bright_yellow", "bright_blue",
    "bright_magenta", "bright_cyan", "bright_white",
];

/// The line and the column of a word of the file (bytes, from 1).
type Place = (usize, usize);

/// A mistake of a file and where it begins (the byte), so that the first one of the file is the one that is told.
type Slip = (usize, String);

/// What one file says, before it is laid on the look it extends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Hand {
    pub(super) name: Option<String>,
    /// The id of the look this one is made from, and where the file says it.
    pub(super) extends: Option<(String, Place)>,
    /// `family`: whether the window is in its light family. Not said, it follows the background that is said, or the look extended.
    pub(super) light: Option<bool>,
    pub(super) background: Option<[u8; 3]>,
    pub(super) foreground: Option<[u8; 3]>,
    pub(super) cursor: Option<[u8; 3]>,
    pub(super) selection: Option<[u8; 3]>,
    pub(super) accent: Option<[u8; 3]>,
    pub(super) ansi: [Option<[u8; 3]>; 16],
}

/// A file that has a mistake in it, as the picker's row says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mistake {
    /// The file's name without `.toml`.
    pub stem: String,
    /// The id of the look the file would be, when its name can be one: the same word that the row of a look that was good has.
    pub id: Option<&'static str>,
    /// What is wrong, with its line and column where it is one place of the file.
    pub text: String,
    /// Whether the look as it was last good is still in the list.
    pub kept: bool,
}

/// What a reading of the folder found: the looks of the files that are good (and the ones that were good before and have a mistake
/// now), and a `Mistake` for each file that has one.
#[derive(Debug, Default)]
pub(super) struct Found {
    pub(super) looks: Vec<Scheme>,
    pub(super) mistakes: Vec<Mistake>,
}

fn slip(text: &str, at: usize, why: impl std::fmt::Display) -> Slip {
    let (line, column) = place_in(text, at);
    (at, tr_f!("line {line}, column {column}: {why}", line = line, column = column, why = why))
}

/// A word of a person's file as a mistake shows it: in quotes, and cut whole at 30 letters.
fn shown(word: &str) -> String {
    format!("{:?}", crate::graphemes::head(word, 30))
}

fn put<T>(slot: &mut Option<T>, found: Result<T, Slip>, slips: &mut Vec<Slip>) {
    match found {
        Ok(value) => *slot = Some(value),
        Err(slip) => slips.push(slip),
    }
}

fn word_of<'a>(text: &str, key: &str, value: &'a Spanned<DeValue<'_>>) -> Result<&'a str, Slip> {
    match value.get_ref() {
        DeValue::String(word) => Ok(&**word),
        _ => Err(slip(text, value.span().start, tr_f!("{key} is a word in quotes", key = key))),
    }
}

fn colour_of(text: &str, key: &str, value: &Spanned<DeValue<'_>>) -> Result<[u8; 3], Slip> {
    let word = word_of(text, key, value)?;
    colour(word).ok_or_else(|| slip(text, value.span().start, tr_f!("{} is no colour for {key}; write it as \"#rrggbb\"", shown(word), key = key)))
}

fn name_of(text: &str, value: &Spanned<DeValue<'_>>) -> Result<String, Slip> {
    let word = word_of(text, "name", value)?;
    // The control characters and the marks that turn a line round (`wire::is_turning`: a file of somebody else's may carry them, and the name is drawn in the picker and the palette) go first
    // and the sixty are letters of the name; the cut is between whole clusters, so a flag or a family on the edge is kept whole or left out, never half.
    let cleaned: String = word.chars().filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch)).collect();
    let cleaned = crate::graphemes::head(&cleaned, 60).trim().to_string();
    if cleaned.is_empty() { Err(slip(text, value.span().start, "name has no letters in it")) } else { Ok(cleaned) }
}

fn extends_of(text: &str, value: &Spanned<DeValue<'_>>) -> Result<(String, Place), Slip> {
    let id = word_of(text, "extends", value)?.trim().to_ascii_lowercase();
    if id.is_empty() {
        return Err(slip(text, value.span().start, tr!("extends names no look; leave the line out to start from Cursio Dark")));
    }
    Ok((id, place_in(text, value.span().start)))
}

fn family_of(text: &str, value: &Spanned<DeValue<'_>>) -> Result<bool, Slip> {
    match word_of(text, "family", value)?.trim().to_ascii_lowercase().as_str() {
        "light" => Ok(true),
        "dark" => Ok(false),
        other => Err(slip(text, value.span().start, tr_f!("family is light or dark, and not {}", shown(other)))),
    }
}

fn ansi_of(text: &str, value: &Spanned<DeValue<'_>>, ansi: &mut [Option<[u8; 3]>; 16], slips: &mut Vec<Slip>) {
    match value.get_ref() {
        DeValue::Array(items) if items.len() == 16 => {
            for (at, item) in items.iter().enumerate() {
                put(&mut ansi[at], colour_of(text, "an ansi colour", item), slips);
            }
        }
        DeValue::Array(items) => slips.push(slip(
            text,
            value.span().start,
            tr_f!("ansi has {} colours and wants 16; or name the ones to change under [ansi], as red and bright_red", items.len()),
        )),
        DeValue::Table(names) => {
            for (name, item) in names.iter() {
                let word: &str = name.get_ref();
                match ANSI.iter().position(|known| *known == word) {
                    Some(at) => put(&mut ansi[at], colour_of(text, word, item), slips),
                    None => slips.push(slip(text, name.span().start, tr_f!("{} is no ansi colour; they are {}", shown(word), ANSI.join(", ")))),
                }
            }
        }
        _ => slips.push(slip(text, value.span().start, tr!("ansi is a list of 16 colours, or a table that names the ones to change (red, bright_red ...)"))),
    }
}

/// What a file's text says. The mistake is one line: where, and what; the first of the file, and how many are below it.
pub(super) fn parse(text: &str) -> Result<Hand, String> {
    let table = DeTable::parse(text).map_err(|error| Config::mistake_in(text, &error))?;
    let mut hand = Hand::default();
    let mut slips: Vec<Slip> = Vec::new();
    for (key, value) in table.get_ref().iter() {
        let word: &str = key.get_ref();
        match word {
            "name" => put(&mut hand.name, name_of(text, value), &mut slips),
            "extends" => put(&mut hand.extends, extends_of(text, value), &mut slips),
            "family" => put(&mut hand.light, family_of(text, value), &mut slips),
            "background" => put(&mut hand.background, colour_of(text, word, value), &mut slips),
            "foreground" => put(&mut hand.foreground, colour_of(text, word, value), &mut slips),
            "cursor" => put(&mut hand.cursor, colour_of(text, word, value), &mut slips),
            "selection" => put(&mut hand.selection, colour_of(text, word, value), &mut slips),
            "accent" => put(&mut hand.accent, colour_of(text, word, value), &mut slips),
            "ansi" => ansi_of(text, value, &mut hand.ansi, &mut slips),
            other => slips.push(slip(text, key.span().start, tr_f!("{} is not a key of a look; the keys are {keys}", shown(other), keys = tr!(KEYS_SAID)))),
        }
    }
    slips.sort_by_key(|(at, _)| *at);
    let more = slips.len().saturating_sub(1);
    match slips.into_iter().next() {
        None => Ok(hand),
        Some((_, first)) if more == 0 => Err(first),
        Some((_, first)) => Err(tr_f!("{first}; and {more} more below", first = first, more = more)),
    }
}

fn blend(from: Rgb, to: Rgb, toward: f32) -> Rgb {
    let part = |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * toward).round().clamp(0.0, 255.0) as u8;
    Rgb { r: part(from.r, to.r), g: part(from.g, to.g), b: part(from.b, to.b) }
}

/// The accent a look has: its own, and for the two that were written by hand (`Chrome::Hand`) the one of their window.
pub(super) fn accent_of(look: &Scheme) -> Rgb {
    match look.chrome {
        Chrome::Derived { accent } => accent,
        Chrome::Hand => crate::theme::to_rgb(crate::theme::Theme::from_scheme(look).accent),
    }
}

/// What the picker calls a look whose file gives no name: the file's name, as a word. `midnight-blue` is `Midnight blue`.
fn title_of(stem: &str) -> String {
    let spaced = stem.replace('-', " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The words of a file laid on the look they extend: what the file says is the look's, and what it leaves out is the base's.
pub(super) fn made_of(id: &'static str, name: &'static str, hand: &Hand, base: &Scheme) -> Scheme {
    let take = |said: Option<[u8; 3]>, own: Rgb| said.map_or(own, rgb);
    let (bg, fg) = (take(hand.background, base.term.bg), take(hand.foreground, base.term.fg));
    // A selection that was made for another background is no selection on this one: where the file moves the background or the text and
    // says nothing of the selection, it is worked out from the two, as an imported look's is.
    let selection = match hand.selection {
        Some(said) => to_hsla(rgb(said)),
        None if hand.background.is_some() || hand.foreground.is_some() => to_hsla(blend(bg, fg, SELECTION_MIX)),
        None => base.term.selection,
    };
    let family = match hand.light {
        Some(true) => Appearance::Light,
        Some(false) => Appearance::Dark,
        None if hand.background.is_some() => {
            if import::luminance([bg.r, bg.g, bg.b]) > 0.35 { Appearance::Light } else { Appearance::Dark }
        }
        None => base.family,
    };
    Scheme {
        id,
        name,
        family,
        term: TermPalette {
            fg,
            bg,
            cursor: take(hand.cursor, base.term.cursor),
            cursor_text: bg,
            extended: None,
            selection,
            // The letters of a selection are the base's: they are used only where they read on the selection that is drawn (`selection_look::verdict`).
            selection_text: base.term.selection_text,
            ansi: std::array::from_fn(|at| take(hand.ansi[at], base.term.ansi[at])),
        },
        chrome: Chrome::Derived { accent: take(hand.accent, accent_of(base)) },
    }
}

/// Whether a word is already one of the looks of Cursio's own, or of the system: a file of that name could never be chosen.
pub(super) fn reserved(id: &str) -> bool {
    builtin::find(id).is_some() || id == "auto"
}

/// One file read: the words in it, or what is wrong with them.
fn read_one(stem: &str, path: &Path) -> Result<Hand, String> {
    if !import::hand_id_ok(stem) {
        return Err(tr_f!("{} is not a name for a look: use lower-case letters, digits and dashes, as midnight-blue.toml", shown(stem)));
    }
    if reserved(stem) {
        return Err(tr_f!("{stem} is the name of a look that Cursio has already; call the file something else", stem = stem));
    }
    let bytes = import::read_limited(path, MOST_BYTES)?;
    let text = String::from_utf8_lossy(&bytes);
    let text: &str = &text;
    parse(text.strip_prefix('\u{feff}').unwrap_or(text))
}

/// The files of looks in `dir`, by name: what is not a look's file is left out (an editor's dot files, what does not end in `.toml`,
/// the files of looks that came from another terminal, which have their own reader), and no more than `MOST_FILES` are taken.
pub(super) fn files_in(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_name()?.to_str()?.strip_suffix(".toml")?.to_string();
            (!stem.starts_with('.') && !stem.to_ascii_lowercase().starts_with(import::ID_PREFIX)).then_some((stem, path))
        })
        .collect();
    files.sort();
    files.truncate(MOST_FILES);
    files
}

/// Looks the files of one reading are made into, base by base: a look that extends another of the folder waits for it.
struct Resolver<'a> {
    /// The looks that the program has apart from these: the built-in ones and those that came from another terminal.
    known: &'a [Scheme],
    parsed: &'a BTreeMap<String, Hand>,
    broken: &'a BTreeMap<String, String>,
    /// What each look of a file was when it was last good.
    good: &'a [(String, Scheme)],
    done: HashMap<String, Result<Scheme, String>>,
}

impl Resolver<'_> {
    fn look(&mut self, stem: &str, path: &mut Vec<String>) -> Result<Scheme, String> {
        if let Some(done) = self.done.get(stem) {
            return done.clone();
        }
        let made = self.make(stem, path);
        self.done.insert(stem.to_string(), made.clone());
        made
    }

    fn make(&mut self, stem: &str, path: &mut Vec<String>) -> Result<Scheme, String> {
        if let Some(text) = self.broken.get(stem) {
            return Err(text.clone());
        }
        let parsed = self.parsed;
        let hand = parsed.get(stem).ok_or_else(|| tr_f!("{stem} is no look of the folder", stem = stem))?;
        let base = match &hand.extends {
            None => *builtin::default_for(if hand.light == Some(true) { Appearance::Light } else { Appearance::Dark }),
            Some((word, place)) => self.base(stem, word, *place, path)?,
        };
        let id = import::register_hand_id(stem).ok_or_else(|| tr!("there are more looks than Cursio keeps").to_string())?;
        let name = super::interned_name(&hand.name.clone().unwrap_or_else(|| title_of(stem)));
        Ok(made_of(id, name, hand, &base))
    }

    /// The look that `stem` extends, as the word `word` that stands at `place` of its file says.
    fn base(&mut self, stem: &str, word: &str, (line, column): Place, path: &mut Vec<String>) -> Result<Scheme, String> {
        let at = |why: String| tr_f!("line {line}, column {column}: {why}", line = line, column = column, why = why);
        if let Some(found) = builtin::find(word).copied().or_else(|| self.known.iter().find(|look| look.id == word).copied()) {
            return Ok(found);
        }
        if !self.parsed.contains_key(word) && !self.broken.contains_key(word) {
            return Err(at(tr_f!("extends {}, and no look has that id; they are those of the picker, as nord or dark", shown(word))));
        }
        path.push(stem.to_string());
        if path.iter().any(|on| on == word) {
            let round: Vec<String> = path.iter().skip_while(|on| *on != word).cloned().chain(std::iter::once(word.to_string())).collect();
            path.pop();
            return Err(at(tr_f!("extends goes round in a circle: {}", round.join(" -> "))));
        }
        let made = self.look(word, path);
        path.pop();
        match made {
            Ok(base) => Ok(base),
            // The look it stands on has a mistake: the way it was when it was last good is what this one stands on.
            Err(why) => match self.good.iter().find(|(kept, _)| kept == word) {
                Some((_, kept)) => Ok(*kept),
                None => Err(at(tr_f!("extends {word}, whose file has a mistake: {why}", word = word, why = why))),
            },
        }
    }
}

/// Reads the files of looks in `dir`. `known` are the looks the program has apart from these (the built-in ones and those of another
/// terminal): what a file may extend. `good` is each look of a file as it was when it was last good, by the file's name: a file with a
/// mistake in it has that one still in the list.
pub(super) fn read_in(dir: &Path, known: &[Scheme], good: &[(String, Scheme)]) -> Found {
    let files = files_in(dir);
    let (mut parsed, mut broken) = (BTreeMap::new(), BTreeMap::new());
    for (stem, path) in &files {
        match read_one(stem, path) {
            Ok(hand) => {
                parsed.insert(stem.clone(), hand);
            }
            Err(text) => {
                broken.insert(stem.clone(), text);
            }
        }
    }
    let mut resolver = Resolver { known, parsed: &parsed, broken: &broken, good, done: HashMap::new() };
    let mut found = Found::default();
    for (stem, _) in &files {
        match resolver.look(stem, &mut Vec::new()) {
            Ok(look) => found.looks.push(look),
            Err(text) => {
                let kept = good.iter().find(|(kept, _)| kept == stem).map(|(_, look)| *look);
                found.looks.extend(kept);
                // A name that is taken is no word of the file's: the row has no id to be chosen by.
                let id = if reserved(stem) { None } else { import::register_hand_id(stem) };
                found.mistakes.push(Mistake { stem: stem.clone(), id, text, kept: kept.is_some() });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeChoice;
    use crate::theme::{Theme, contrast};

    fn c(hex: u32) -> Rgb {
        Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
    }

    fn base(id: &str) -> Scheme {
        *builtin::find(id).expect("a built-in look")
    }

    /// A folder with these files, read as the program reads it, with the built-in looks to extend.
    fn read(name: &str, files: &[(&str, &str)], good: &[(String, Scheme)]) -> (PathBuf, Found) {
        let dir = crate::testkit::import::tests_folder(name);
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let found = read_in(&dir, builtin::all(), good);
        (dir, found)
    }

    /// The one look that a file of this text makes, in a folder of its own.
    fn made(stem: &str, text: &str) -> Scheme {
        let (_, found) = read(&format!("hand-{stem}"), &[(&format!("{stem}.toml"), text)], &[]);
        assert!(found.mistakes.is_empty(), "{:?}", found.mistakes);
        assert_eq!(found.looks.len(), 1);
        found.looks[0]
    }

    #[test]
    fn a_look_says_only_what_it_changes_and_the_rest_is_the_look_it_extends() {
        let nord = base("nord");
        let look = made(
            "test-hand-night",
            "name = \"Night\"\nextends = \"nord\"\nbackground = \"#101820\"\naccent = \"#ff8800\"\n[ansi]\nred = \"#ff0000\"\nbright_red = \"#ff5555\"\n",
        );
        assert_eq!((look.id, look.name), ("test-hand-night", "Night"));
        assert_eq!(look.term.bg, c(0x101820));
        assert_eq!(look.term.cursor_text, look.term.bg, "the text under the cursor is the background, as in every look");
        assert_eq!((look.term.fg, look.term.cursor), (nord.term.fg, nord.term.cursor), "what is not said is nord's");
        assert_eq!((look.term.ansi[1], look.term.ansi[9]), (c(0xff0000), c(0xff5555)));
        for at in (0..16).filter(|at| *at != 1 && *at != 9) {
            assert_eq!(look.term.ansi[at], nord.term.ansi[at], "ansi {at}");
        }
        assert!(matches!(look.chrome, Chrome::Derived { accent } if accent == c(0xff8800)));
        assert_ne!(look.term.selection, nord.term.selection, "a selection made for another background is not kept on this one");
        let theme = Theme::from_scheme(&look);
        assert_eq!(theme.scheme, "test-hand-night");
        assert!(contrast(theme.text, theme.card) >= 4.5, "the window's own ink is worked out from the person's colours");
    }

    #[test]
    fn a_file_that_says_nothing_of_the_base_is_the_base_and_a_selection_that_is_said_is_kept() {
        let gruvbox = base("gruvbox-dark");
        let same = made("test-hand-same", "extends = \"gruvbox-dark\"\n");
        assert_eq!((same.term, same.family), (gruvbox.term, gruvbox.family));
        assert!(matches!((same.chrome, gruvbox.chrome), (Chrome::Derived { accent: a }, Chrome::Derived { accent: b }) if a == b));
        assert_eq!(same.name, "Test hand same", "the file's name, as words, when the file gives none");
        let picked = made("test-hand-picked", "extends = \"gruvbox-dark\"\nbackground = \"#000000\"\nselection = \"#336699\"\n");
        assert_eq!(picked.term.selection, to_hsla(c(0x336699)));
    }

    #[test]
    fn a_file_with_no_extends_starts_from_cursio_dark_and_from_cursio_light_when_the_family_says_so() {
        let (dark, light) = (base("dark"), base("light"));
        let plain = made("test-hand-plain", "");
        assert_eq!((plain.term.fg, plain.term.bg, plain.term.cursor, plain.term.selection, plain.term.ansi), (dark.term.fg, dark.term.bg, dark.term.cursor, dark.term.selection, dark.term.ansi));
        assert_eq!(plain.family, Appearance::Dark);
        let paper = made("test-hand-paper", "family = \"light\"\n");
        assert_eq!((paper.term.bg, paper.term.fg, paper.family), (light.term.bg, light.term.fg, Appearance::Light));
        // The accent of the two that were written by hand is the one of their window.
        let accent = crate::theme::to_rgb(Theme::dark().accent);
        assert!(matches!(plain.chrome, Chrome::Derived { accent: got } if got == accent));
    }

    #[test]
    fn the_family_follows_the_background_that_is_said_unless_the_file_says_it() {
        let family = |stem: &str, text: &str| made(stem, text).family;
        assert_eq!(family("test-hand-fam-1", "extends = \"nord\"\nbackground = \"#ffffff\"\n"), Appearance::Light);
        assert_eq!(family("test-hand-fam-2", "extends = \"solarized-light\"\nbackground = \"#001010\"\n"), Appearance::Dark);
        assert_eq!(family("test-hand-fam-3", "extends = \"nord\"\nbackground = \"#ffffff\"\nfamily = \"dark\"\n"), Appearance::Dark);
        assert_eq!(family("test-hand-fam-4", "extends = \"solarized-light\"\n"), Appearance::Light, "the base's, when the background is not said");
        assert_eq!(family("test-hand-fam-5", "family = \"LIGHT\"\n"), Appearance::Light, "any case");
    }

    #[test]
    fn the_colours_of_a_person_are_not_linted_but_the_window_stays_readable_on_any_of_them() {
        let same = made("test-hand-flat", "background = \"#000000\"\nforeground = \"#000000\"\ncursor = \"#000000\"\naccent = \"#000000\"\n");
        let theme = Theme::from_scheme(&same);
        assert!(contrast(theme.text, theme.card) >= 4.5, "text on the card");
        let white = made("test-hand-white", "family = \"light\"\nbackground = \"#ffffff\"\nforeground = \"#ffffff\"\naccent = \"#ffffff\"\n");
        let theme = Theme::from_scheme(&white);
        assert!(contrast(theme.text, theme.card) >= 4.5, "text on the card, light");
    }

    #[test]
    fn a_mistake_is_told_with_its_line_and_its_column_as_the_config_tells_its_own() {
        for (text, want) in [
            ("name = \"Midnight\"\nbackground = \"blue\"\n", "line 2, column 14: \"blue\" is no colour for background"),
            ("background = 5\n", "line 1, column 14: background is a word in quotes"),
            ("backgrund = \"#000000\"\n", "line 1, column 1: \"backgrund\" is not a key of a look; the keys are name, extends"),
            ("family = \"grey\"\n", "line 1, column 10: family is light or dark, and not \"grey\""),
            ("ansi = [\"#000000\"]\n", "line 1, column 8: ansi has 1 colours and wants 16"),
            ("[ansi]\nreed = \"#ff0000\"\n", "line 2, column 1: \"reed\" is no ansi colour"),
            ("[ansi]\nred = \"nope\"\n", "line 2, column 7: \"nope\" is no colour for red"),
            ("extends = \"\"\n", "line 1, column 11: extends names no look"),
            ("extends = 3\n", "line 1, column 11: extends is a word in quotes"),
            ("name = \"\\u0007\"\n", "line 1, column 8: name has no letters in it"),
            ("ansi = 3\n", "line 1, column 8: ansi is a list of 16 colours"),
            ("cursor = \"#12\"\n", "line 1, column 10: \"#12\" is no colour for cursor"),
        ] {
            let why = parse(text).expect_err(text);
            assert!(why.contains(want), "{text:?}\n  told: {why}\n  want: {want}");
            assert!(!why.contains('\n'), "a mistake is one line: {why}");
        }
        // Not TOML at all: the config's own words and place.
        let why = parse("name = \n").unwrap_err();
        assert!(why.starts_with("line 1, column "), "{why}");
        let why = parse("name = \"open\nbackground = \"#000000\"\n").unwrap_err();
        assert!(why.starts_with("line 1, column "), "{why}");
    }

    #[test]
    fn a_name_in_a_file_has_none_of_the_marks_that_turn_a_line_round() {
        // A look that was copied from somewhere says its name in a line of the picker: a mark of U+202A to U+202E or of U+2066 to U+2069 in it would set the rest of that line the other way.
        let look = made("turned", "name = \"Mid\\u202enight \\u2066blue\\u2069\"\n");
        assert_eq!(look.name, "Midnight blue");
        let why = parse("name = \"\\u202e\\u2066\"\n").unwrap_err();
        assert!(why.contains("name has no letters in it"), "a name of nothing but those marks is no name: {why}");
    }

    #[test]
    fn the_first_mistake_of_the_file_is_the_one_told_and_the_rest_are_counted() {
        // Written so that the order of the keys' names and the order in the file differ.
        let why = parse("zzz = 1\nbackground = \"x\"\naccent = \"y\"\n").unwrap_err();
        assert!(why.starts_with("line 1, column 1: \"zzz\" is not a key"), "{why}");
        assert!(why.ends_with("; and 2 more below"), "{why}");
        let why = parse("background = \"x\"\naccent = \"#000000\"\n").unwrap_err();
        assert!(!why.contains("more below"), "{why}");
    }

    #[test]
    fn the_sixteen_colours_may_be_a_list_and_a_wrong_one_in_it_is_placed() {
        let list: Vec<String> = (0..16).map(|at| format!("  \"#{:02x}{:02x}{:02x}\",\n", at * 16, 255 - at * 16, at)).collect();
        let text = format!("ansi = [\n{}]\n", list.concat());
        let look = made("test-hand-list", &text);
        for at in 0..16u32 {
            assert_eq!(look.term.ansi[at as usize], c(((at * 16) << 16) | ((255 - at * 16) << 8) | at), "ansi {at}");
        }
        let bad = text.replace("\"#50af05\"", "\"#50zz05\"");
        assert_ne!(bad, text, "the sixth colour was found to be changed");
        let why = parse(&bad).unwrap_err();
        assert!(why.starts_with("line 7, column 3: \"#50zz05\" is no colour for an ansi colour"), "{why}");
    }

    #[test]
    fn a_look_may_extend_one_of_the_folder_and_a_chain_a_circle_and_an_unknown_id_are_told() {
        let nord = base("nord");
        let (_, found) = read(
            "hand-extends",
            &[
                ("test-hand-a.toml", "extends = \"test-hand-b\"\naccent = \"#ff0000\"\n"),
                ("test-hand-b.toml", "extends = \"nord\"\nbackground = \"#102030\"\n"),
                ("test-hand-c.toml", "extends = \"test-hand-d\"\n"),
                ("test-hand-d.toml", "extends = \"test-hand-c\"\n"),
                ("test-hand-e.toml", "extends = \"no-such-look\"\n"),
                ("test-hand-f.toml", "extends = \"test-hand-f\"\n"),
                ("test-hand-g.toml", "extends = \"Nord\"\n"),
            ],
            &[],
        );
        let ids: Vec<&str> = found.looks.iter().map(|look| look.id).collect();
        assert_eq!(ids, ["test-hand-a", "test-hand-b", "test-hand-g"]);
        let a = &found.looks[0];
        assert_eq!((a.term.bg, a.term.fg), (c(0x102030), nord.term.fg), "a stands on b, which stands on nord");
        assert_eq!(found.looks[2].term, nord.term, "a look's id is read in any case");
        let said: Vec<(&str, &str)> = found.mistakes.iter().map(|mistake| (mistake.stem.as_str(), mistake.text.as_str())).collect();
        assert_eq!(said.len(), 4, "{said:?}");
        // Both files of the circle are told, and each says where its own `extends` is.
        for (stem, text) in &said[..2] {
            assert!(text.starts_with("line 1, column 11:"), "{stem}: {text}");
            assert!(text.contains("extends goes round in a circle: test-hand-c -> test-hand-d -> test-hand-c"), "{stem}: {text}");
        }
        assert!(said[2].1.contains("line 1, column 11: extends \"no-such-look\", and no look has that id"), "{said:?}");
        assert!(said[3].1.contains("extends goes round in a circle: test-hand-f -> test-hand-f"), "{said:?}");
        assert!(found.mistakes.iter().all(|mistake| !mistake.kept && mistake.id.is_some()));
    }

    #[test]
    fn a_look_that_was_good_is_kept_while_its_file_has_a_mistake_and_goes_with_the_file() {
        let name = "hand-kept";
        let (dir, first) = read(
            name,
            &[("test-hand-kept.toml", "background = \"#102030\"\n"), ("test-hand-child.toml", "extends = \"test-hand-kept\"\naccent = \"#00ff00\"\n")],
            &[],
        );
        assert!(first.mistakes.is_empty());
        let good: Vec<(String, Scheme)> = first.looks.iter().map(|look| (look.id.to_string(), *look)).collect();
        // A slip in the middle of an edit: the look is what it was, and the file says where.
        std::fs::write(dir.join("test-hand-kept.toml"), "background = \"#10203\"\n").unwrap();
        let second = read_in(&dir, builtin::all(), &good);
        assert_eq!(second.mistakes.len(), 1);
        assert!(second.mistakes[0].kept && second.mistakes[0].text.starts_with("line 1, column 14:"), "{:?}", second.mistakes);
        let ids: Vec<&str> = second.looks.iter().map(|look| look.id).collect();
        assert_eq!(ids, ["test-hand-child", "test-hand-kept"], "both are still in the list");
        let kept = second.looks.iter().find(|look| look.id == "test-hand-kept").unwrap();
        assert_eq!(kept.term.bg, c(0x102030), "the colours it had");
        let child = second.looks.iter().find(|look| look.id == "test-hand-child").unwrap();
        assert_eq!(child.term.bg, c(0x102030), "a look that stands on it stands on what it was");
        // The file is gone: so is the look, and what stood on it says so.
        std::fs::remove_file(dir.join("test-hand-kept.toml")).unwrap();
        let third = read_in(&dir, builtin::all(), &good);
        assert!(third.looks.iter().all(|look| look.id != "test-hand-kept"));
        assert_eq!(third.mistakes.len(), 1);
        assert!(third.mistakes[0].text.contains("no look has that id"), "{:?}", third.mistakes);
    }

    #[test]
    fn a_name_that_is_not_an_id_or_is_taken_is_no_look_and_the_row_says_why() {
        let ok = "background = \"#112233\"\n";
        let (_, found) = read(
            "hand-names",
            &[
                ("ok-one.toml", ok),
                ("Midnight.toml", ok),
                ("my look.toml", ok),
                ("midnight_blue.toml", ok),
                ("\u{43d}\u{43e}\u{447}\u{44c}.toml", ok),
                ("\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}.toml", ok),
                ("caf\u{e9}.toml", ok),
                ("nord.toml", ok),
                ("dark.toml", ok),
                ("auto.toml", ok),
                ("cursio-light.toml", ok),
                (&format!("{}.toml", "a".repeat(49)), ok),
                // Not looks' files at all, and left alone.
                (".#hidden.toml", ok),
                ("notes.txt", ok),
                ("imported-foo.toml", ok),
                ("IMPORTED-bar.toml", ok),
            ],
            &[],
        );
        let ids: Vec<&str> = found.looks.iter().map(|look| look.id).collect();
        assert_eq!(ids, ["ok-one"]);
        assert_eq!(found.mistakes.len(), 11, "{:?}", found.mistakes.iter().map(|mistake| &mistake.stem).collect::<Vec<_>>());
        for mistake in &found.mistakes {
            assert!(!mistake.text.is_empty() && !mistake.text.contains('\n'), "{mistake:?}");
            assert!(!mistake.kept);
        }
        let taken: Vec<&str> = found.mistakes.iter().filter(|mistake| mistake.text.contains("already")).map(|mistake| mistake.stem.as_str()).collect();
        assert_eq!(taken, ["auto", "cursio-light", "dark", "nord"]);
        assert_eq!(found.mistakes.iter().filter(|mistake| mistake.id.is_none()).count(), 11, "a name that is no id or is taken has no id for its row");
    }

    #[test]
    fn a_folder_of_many_files_is_read_to_sixty_four_and_a_big_file_or_a_folder_is_not_read() {
        let mut files: Vec<(String, String)> = (0..100).map(|at| (format!("test-hand-many-{at:03}.toml"), "accent = \"#123456\"\n".to_string())).collect();
        files.push(("big.toml".to_string(), format!("name = \"{}\"\n", "x".repeat(20 * 1024))));
        let dir = crate::testkit::import::tests_folder("hand-many");
        for (file, text) in &files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        std::fs::create_dir(dir.join("adir.toml")).unwrap();
        let found = read_in(&dir, builtin::all(), &[]);
        assert_eq!(found.looks.len() + found.mistakes.len(), MOST_FILES);
        let big = found.mistakes.iter().find(|mistake| mistake.stem == "big").expect("the big file is told");
        assert!(big.text.contains("bytes"), "{}", big.text);
        let folder = found.mistakes.iter().find(|mistake| mistake.stem == "adir").expect("the folder is told");
        assert!(folder.text.contains("is not a file"), "{}", folder.text);
    }

    #[test]
    fn a_name_is_cut_between_whole_clusters_and_its_controls_go_and_other_scripts_stay() {
        let name = |text: &str| made(&format!("test-hand-name-{}", text.len()), &format!("name = \"{text}\"\n")).name.to_string();
        assert_eq!(name("A\\u0007B\\u001b"), "AB");
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let cut = name(&family.repeat(70));
        assert_eq!(cut.chars().count(), 56, "eight whole families, and not a ninth cut in two");
        assert_eq!(cut, family.repeat(8));
        let flags = name(&"\u{1f1f7}\u{1f1fa}".repeat(35));
        assert_eq!(flags.chars().count(), 60, "thirty whole flags");
        let accents = name(&"e\u{301}".repeat(40));
        assert_eq!(accents.chars().count(), 60, "thirty letters with their accents");
        assert_eq!(name("\u{644}\u{64a}\u{644}"), "\u{644}\u{64a}\u{644}", "right to left text is kept as it is written");
    }

    #[test]
    fn a_file_that_begins_with_a_byte_order_mark_and_ends_its_lines_the_windows_way_is_read() {
        let (_, found) = read("hand-bom", &[("test-hand-bom.toml", "\u{feff}name = \"Bom\"\r\nbackground = \"#010203\"\r\n")], &[]);
        assert!(found.mistakes.is_empty(), "{:?}", found.mistakes);
        assert_eq!((found.looks[0].name, found.looks[0].term.bg), ("Bom", c(0x010203)));
    }

    #[test]
    fn the_name_of_a_file_is_a_theme_word_once_the_folder_has_been_met_and_not_before() {
        let word = "test-hand-word";
        assert_eq!(ThemeChoice::from_word(word), ThemeChoice::Auto, "a name with no file is no choice, as it always was");
        made(word, "accent = \"#123456\"\n");
        assert_eq!(ThemeChoice::from_word(word), ThemeChoice::Scheme(word));
        assert_eq!(ThemeChoice::from_word(&word.to_uppercase()), ThemeChoice::Scheme(word), "in any case");
        assert_eq!(ThemeChoice::from_word("test-hand-word-unknown"), ThemeChoice::Auto);
    }

    #[test]
    fn title_of_makes_words_of_a_file_name() {
        assert_eq!(title_of("midnight-blue"), "Midnight blue");
        assert_eq!(title_of("a"), "A");
        assert_eq!(title_of(""), "");
    }

    #[test]
    fn the_accent_of_one_of_the_two_looks_written_by_hand_is_taken_from_their_window() {
        let look = made("test-hand-accent", "extends = \"light\"\nbackground = \"#fafafa\"\n");
        let want = crate::theme::to_rgb(Theme::light().accent);
        assert!(matches!(look.chrome, Chrome::Derived { accent } if accent == want), "{:?}", look.chrome);
    }
}
