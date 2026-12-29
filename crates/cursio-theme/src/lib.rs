//! The built-in schemes and their terminal palettes. The first two use Cursio's original colours.
//! The others specify the sixteen ANSI colours, background, text, cursor, selection and accent
//! from which the window derives its own colours.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
pub use cursio_core::appearance::Appearance;
use gpui_kit::{Hsla, rgb, rgba};
use std::sync::OnceLock;

pub mod extended;

// Keep the translated names and their config ids together where the language tests read them.
#[path = "../../../src/theme/schemes.rs"]
mod schemes;

/// One named look of the whole window: how a terminal is coloured, and what the frame round it is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheme {
    /// What the config file calls it: `theme = "nord"`.
    pub id: &'static str,
    /// What the picker calls it.
    pub name: &'static str,
    /// Light or dark: what `Appearance` says of the window while this is in use.
    pub family: Appearance,
    pub term: TermPalette,
    pub chrome: Chrome,
}

/// Where a scheme's colours for the window (not the terminal) come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chrome {
    /// The original dark and light schemes have hand-picked window colours.
    Hand,
    /// Worked out from the terminal's background and text and this accent.
    Derived { accent: Rgb },
}

/// How text is coloured inside a terminal pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TermPalette {
    pub fg: Rgb,
    /// What the pane's background looks like, for programs that ask
    /// (vim and friends pick a light or dark scheme from it).
    pub bg: Rgb,
    pub cursor: Rgb,
    /// The letter under the block of the cursor: the background, unless the scheme says another colour (`cursor_letter_tests`).
    pub cursor_text: Rgb,
    pub selection: Hsla,
    /// The colour of the letters in a selection, where the scheme says one: none, and the letters keep their own colours. A person's `selection_fg` wins over it
    /// (`selection_look::verdict`).
    pub selection_text: Option<Hsla>,
    pub ansi: [Rgb; 16],
    /// Colours 16 to 255 as the look makes them (`extended_palette`, build118 t3); none is xterm's own cube and greys, as they always were. The table is
    /// made once, when the window is dressed (`with_extended`), and one table is shared by every theme of the same colours, so a frame never makes one
    /// and a theme stays a small value that is copied.
    pub extended: Option<&'static extended::Table>,
}

pub const fn rgb_from_hex(hex: u32) -> Rgb {
    Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    }
}

pub fn to_hsla(color: Rgb) -> Hsla {
    rgb(u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)).into()
}

/// How bright a colour is, as the web counts it (its alpha is not looked at).
pub fn luminance(color: Hsla) -> f32 {
    let rgb = color.to_rgb();
    let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    0.2126 * line(rgb.r) + 0.7152 * line(rgb.g) + 0.0722 * line(rgb.b)
}

/// How far apart two colours are to the eye, as the web counts it: 1 for one colour, 21 for black on white. Both are
/// taken as solid: lay a see-through one on what is behind it first (`over`).
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// What `top` looks like laid on the solid `base`.
pub fn over(top: Hsla, base: Hsla) -> Hsla {
    mix(Hsla { a: 1.0, ..base }, Hsla { a: 1.0, ..top }, top.a)
}

/// How much of the pane's text the outline of its cursor is while the pane does not have the keyboard: about 45 % over its background,
/// and more in a look whose text is quiet itself, until the outline reads `HOLLOW_LEAST` to 1.
pub const HOLLOW_CURSOR: f32 = 0.45;
pub const HOLLOW_LEAST: f32 = 2.0;

impl TermPalette {
    pub fn light_default() -> Self {
        Self {
            fg: rgb_from_hex(0x1f2328),
            bg: rgb_from_hex(0xffffff),
            cursor: rgb_from_hex(0x0a84ff),
            cursor_text: rgb_from_hex(0xffffff),
            selection: rgba(0x0a84ff57).into(),
            selection_text: None,
            extended: None,
            ansi: [
                0x24292f, 0xcf222e, 0x1a7f37, 0x9a6700, 0x0969da, 0x8250df, 0x1b7c83, 0x6e7781,
                0x57606a, 0xa40e26, 0x2da44e, 0xbf8700, 0x218bff, 0xa475f9, 0x3192aa, 0x8c959f,
            ].map(rgb_from_hex),
        }
    }

    pub fn dark_default() -> Self {
        Self {
            fg: rgb_from_hex(0xe4e4e4),
            bg: rgb_from_hex(0x191919),
            // A block of the accent, and not of the text's own colour, as the cursor of the focused pane is.
            cursor: rgb_from_hex(0x8fbfff),
            cursor_text: rgb_from_hex(0x191919),
            selection: rgba(0x8fbfff50).into(),
            selection_text: None,
            extended: None,
            // Red, green, yellow and blue are Cursor Dark's, and each bright one is a step lighter; the other entries are as they were.
            ansi: [
                0x151515, 0xff7f7a, 0x73d697, 0xf9b25a, 0x8fbfff, 0xbb9af7, 0x7dcfff, 0xc4c4c4,
                0x666666, 0xff918d, 0x87dca6, 0xfabd71, 0x9fc8ff, 0xc9a8ff, 0xa4daff, 0xf2f2f2,
            ].map(rgb_from_hex),
        }
    }

    /// This palette with colours 16 to 255 made from its own ground, text and ANSI colours (`extended`). What is given to the generator is what the
    /// window shows, so a look that was made legible (`legible`) makes its table from the colours that are legible. A palette that cannot have a table
    /// (the program already keeps `extended::MOST_KEPT` of them) is left as it is: xterm's colours are the safe answer, and nothing breaks.
    pub fn with_extended(self) -> TermPalette {
        TermPalette { extended: extended::shared(self.bg, self.fg, &self.ansi), ..self }
    }

    /// The outline of the block that stands where the cursor is while the pane does not have the keyboard: the terminal's own text at
    /// about 45 % over its background, solid, and no quieter than 2 to 1 (Solarized Light's text is itself soft, so its outline takes a few
    /// steps more). The block of the pane that has the keyboard is the accent (`cursor`: "type here"); one that has lost it only keeps its
    /// place, quietly, and does not shout from behind a sheet (the question of an archive shows it).
    pub fn hollow_cursor(&self) -> Hsla {
        let (ground, text) = (to_hsla(self.bg), to_hsla(self.fg));
        (0..=22)
            .map(|step| mix(ground, text, HOLLOW_CURSOR + step as f32 * 0.025))
            .find(|outline| contrast(*outline, ground) >= HOLLOW_LEAST)
            .unwrap_or(text)
    }

    /// The colour of a palette slot: 0..16 are the ANSI colours, 16..232 the
    /// 6x6x6 cube, 232..256 the grey ramp. With `extended` (the setting `extended_palette`) the cube and the greys are the look's own table.
    pub fn indexed(&self, index: usize) -> Rgb {
        if let (16..=255, Some(table)) = (index, self.extended) {
            return table[index - 16];
        }
        match index {
            0..=15 => self.ansi[index],
            16..=231 => {
                let i = index - 16;
                let level = |n: usize| if n == 0 { 0 } else { (55 + 40 * n) as u8 };
                Rgb {
                    r: level(i / 36),
                    g: level(i / 6 % 6),
                    b: level(i % 6),
                }
            }
            232..=255 => {
                let v = (8 + 10 * (index - 232)) as u8;
                Rgb { r: v, g: v, b: v }
            }
            256 | 267 => self.fg,
            257 | 268 => self.bg,
            258 => self.cursor,
            259..=266 => dim(self.ansi[index - 259]),
            _ => self.fg,
        }
    }

    pub fn named(&self, color: NamedColor) -> Rgb {
        self.indexed(color as usize)
    }

    /// Resolves a cell colour, honouring whatever the program has set itself
    /// with OSC 4/10/11 escape sequences.
    pub fn resolve(&self, color: Color, overrides: &Colors) -> Rgb {
        match color {
            Color::Spec(rgb) => rgb,
            Color::Named(name) => overrides[name].unwrap_or_else(|| self.named(name)),
            Color::Indexed(i) => overrides[i as usize].unwrap_or_else(|| self.indexed(i as usize)),
        }
    }
}

/// A colour with some of another in it: `amount` (0 to 1) of `towards`.
pub fn mix(base: Hsla, towards: Hsla, amount: f32) -> Hsla {
    let (from, to) = (base.to_rgb(), towards.to_rgb());
    let amount = amount.clamp(0.0, 1.0);
    let part = |from: f32, to: f32| from + (to - from) * amount;
    gpui_kit::Rgba { r: part(from.r, to.r), g: part(from.g, to.g), b: part(from.b, to.b), a: part(from.a, to.a) }.into()
}

fn dim(color: Rgb) -> Rgb {
    let f = |v: u8| (f32::from(v) * 0.66) as u8;
    Rgb {
        r: f(color.r),
        g: f(color.g),
        b: f(color.b),
    }
}

/// The id of the look a window has when nothing else is said, by family.
pub const CURSIO_DARK: &str = "dark";
pub const CURSIO_LIGHT: &str = "light";

/// Every scheme, in the order the picker lists them: Cursio's two first.
pub fn all() -> &'static [Scheme] {
    static CATALOG: OnceLock<Vec<Scheme>> = OnceLock::new();
    CATALOG.get_or_init(schemes::build)
}

/// The scheme with this id (the config's `theme = "..."`), as it is written, in any case.
pub fn find(id: &str) -> Option<&'static Scheme> {
    let id = id.trim().to_ascii_lowercase();
    // What the two first were called when they were the only two.
    let id = match id.as_str() {
        "cursio-dark" => CURSIO_DARK,
        "cursio-light" => CURSIO_LIGHT,
        other => other,
    };
    all().iter().find(|scheme| scheme.id == id)
}

/// The scheme a family has when none of its others was picked.
pub fn default_for(family: Appearance) -> &'static Scheme {
    &all()[match family {
        Appearance::Dark => 0,
        Appearance::Light => 1,
    }]
}

/// The terminal's side of a scheme, and the numbers the rest is worked out from.
struct Numbers {
    bg: u32,
    fg: u32,
    cursor: u32,
    selection: u32,
    accent: u32,
    ansi: [u32; 16],
}

/// What a scheme says of its letters where it has to: the colour of the letter under the block of the cursor, and the colour of the letters in a selection. Most
/// say nothing: the cursor's letter is the background, and the selected letters keep their own colours. A scheme has its own cursor letter where the background does
/// not read on its cursor (`cursor_letter_tests` names the schemes that need one, and none does), and its own selected letters where the ones that it has do not read
/// on its selection (the table of `scheme_contrast`, which every scheme passes).
#[derive(Default)]
struct Letters {
    cursor_text: Option<u32>,
    selection_text: Option<u32>,
}

fn scheme(id: &'static str, name: &'static str, family: Appearance, n: Numbers) -> Scheme {
    scheme_with(id, name, family, n, Letters::default())
}

fn scheme_with(id: &'static str, name: &'static str, family: Appearance, n: Numbers, letters: Letters) -> Scheme {
    Scheme {
        id,
        name,
        family,
        term: TermPalette {
            fg: rgb_from_hex(n.fg),
            bg: rgb_from_hex(n.bg),
            cursor: rgb_from_hex(n.cursor),
            cursor_text: rgb_from_hex(letters.cursor_text.unwrap_or(n.bg)),
            extended: None,
            selection: to_hsla(rgb_from_hex(n.selection)),
            selection_text: letters.selection_text.map(|text| to_hsla(rgb_from_hex(text))),
            ansi: n.ansi.map(rgb_from_hex),
        },
        chrome: Chrome::Derived { accent: rgb_from_hex(n.accent) },
    }
}

/// The two original schemes share their terminal palettes with the desktop defaults.
fn cursio(id: &'static str, name: &'static str, family: Appearance) -> Scheme {
    let term = match family {
        Appearance::Dark => TermPalette::dark_default(),
        Appearance::Light => TermPalette::light_default(),
    };
    Scheme { id, name, family, term, chrome: Chrome::Hand }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_scheme_made_with_letters_has_them_and_one_made_without_has_the_background_and_the_cells_own_colours() {
        let numbers = || Numbers { bg: 0x101820, fg: 0xe0e0e0, cursor: 0x80c0ff, selection: 0x304860, accent: 0x4090d0, ansi: [0x202020; 16] };
        let plain = scheme("test-plain", "Plain", Appearance::Dark, numbers());
        assert_eq!((plain.term.cursor_text, plain.term.selection_text), (plain.term.bg, None), "nothing said is the background, and the letters of a selection keep their own");
        let own = scheme_with("test-own", "Own", Appearance::Dark, numbers(), Letters { cursor_text: Some(0x000000), selection_text: Some(0xfff5d0) });
        assert_eq!((own.term.cursor_text, own.term.selection_text), (rgb_from_hex(0x000000), Some(to_hsla(rgb_from_hex(0xfff5d0)))));
        assert_eq!((own.term.bg, own.term.cursor, own.term.selection), (plain.term.bg, plain.term.cursor, plain.term.selection), "the rest is as it was");
    }

    #[test]
    fn there_are_the_two_of_cursio_and_a_dozen_more() {
        let names: Vec<&str> = all().iter().map(|scheme| scheme.name).collect();
        assert_eq!(&names[..2], ["Cursio Dark", "Cursio Light"]);
        // build118 t2 added nine looks at the end: there were 25 (the number was 14 to 16); b3359 added eight of Cursio's own after them, so there are 33 in all, and that is the new fact.
        assert_eq!(names.len(), 33, "{names:?}");
        for wanted in [
            "Solarized Dark", "Solarized Light", "Gruvbox Dark", "Gruvbox Light", "Nord", "Dracula", "Tokyo Night",
            "Catppuccin Mocha", "Catppuccin Latte", "One Dark", "Rose Pine", "Everforest Dark", "Kanagawa", "Ayu Mirage",
            "One Light", "Rose Pine Dawn", "Tokyo Night Day", "Everforest Light", "Kanagawa Lotus", "Ayu Light", "Monokai", "GitHub Dark",
            // The look of the id `material` was shown as Material and is shown as Slate (fix224); the new fact is the name.
            "Slate",
            // b3359: Cursio's own, at the end.
            "Ember", "Moss", "Graphite", "Amethyst", "Rosewood", "Lagoon", "Wisteria", "Pebble",
        ] {
            assert!(names.contains(&wanted), "{wanted} is missing from {names:?}");
        }
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "a name is repeated");
        let ids: HashSet<&str> = all().iter().map(|scheme| scheme.id).collect();
        assert_eq!(ids.len(), all().len(), "an id is repeated");
        assert!(all().iter().filter(|scheme| scheme.family == Appearance::Light).count() >= 3);
    }

    #[test]
    fn every_scheme_has_sixteen_different_ansi_colours() {
        for scheme in all() {
            let colours: HashSet<(u8, u8, u8)> = scheme.term.ansi.iter().map(|color| (color.r, color.g, color.b)).collect();
            assert_eq!(colours.len(), 16, "{} has an ANSI colour twice", scheme.name);
        }
    }

    #[test]
    fn text_is_readable_on_the_background_of_every_scheme() {
        for scheme in all() {
            let ratio = contrast(to_hsla(scheme.term.fg), to_hsla(scheme.term.bg));
            assert!(ratio >= 4.5, "{}: text on the background is {ratio:.2}:1", scheme.name);
        }
    }

    #[test]
    fn what_programs_write_quietly_can_still_be_seen() {
        // Bright black is what hints and comments are written in; on a light ground, white is what is left of it.
        for scheme in all().iter().skip(2) {
            let ground = to_hsla(scheme.term.bg);
            let seen = |at: usize| contrast(to_hsla(scheme.term.ansi[at]), ground);
            assert!(seen(8) >= 2.0, "{}: bright black is {:.2}:1", scheme.name, seen(8));
            for at in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] {
                assert!(seen(at) >= 2.0, "{}: ANSI {at} is {:.2}:1", scheme.name, seen(at));
            }
            if scheme.family == Appearance::Light {
                assert!(seen(7) >= 1.5 && seen(15) >= 1.5, "{}: white is {:.2}:1 and {:.2}:1", scheme.name, seen(7), seen(15));
            }
        }
    }

    #[test]
    fn an_id_is_found_as_it_is_written_and_a_wrong_one_is_not_found() {
        assert_eq!(find("nord").map(|scheme| scheme.name), Some("Nord"));
        assert_eq!(find("  Tokyo-Night ").map(|scheme| scheme.name), Some("Tokyo Night"));
        assert_eq!(find("cursio-dark").map(|scheme| scheme.id), Some(CURSIO_DARK));
        assert_eq!(find("cursio-light").map(|scheme| scheme.id), Some(CURSIO_LIGHT));
        assert!(find("no-such-scheme").is_none());
        assert!(find("").is_none());
    }

    #[test]
    fn each_family_begins_in_the_scheme_of_cursio() {
        assert_eq!(default_for(Appearance::Dark).id, CURSIO_DARK);
        assert_eq!(default_for(Appearance::Light).id, CURSIO_LIGHT);
        assert_eq!(default_for(Appearance::Dark).family, Appearance::Dark);
        assert_eq!(default_for(Appearance::Light).family, Appearance::Light);
    }
}
