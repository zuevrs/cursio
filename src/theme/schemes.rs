//! The built-in schemes and their terminal palettes. The first two use Cursio's original colours.
//! The others specify the sixteen ANSI colours, background, text, cursor, selection and accent
//! from which the window derives its own colours.
//!
//! Where a published palette gives the same colour twice (its bright row repeats the normal one), the bright one here
//! is that colour made a little lighter (a little darker on a light background), so that the sixteen are all different
//! and a program that tells them apart still can. Where it gives a colour that cannot be seen on its own background
//! (Solarized's bright black on its dark ground), or one that is hardly there (Nord's, Tokyo Night's), the colour is
//! moved until it can be read: it is the one that shells and editors write their hints and comments in.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
pub use cursio_core::appearance::Appearance;
use cursio_core::tr;
use gpui_kit::{Hsla, rgb, rgba};
use std::sync::OnceLock;

#[path = "extended.rs"]
pub mod extended;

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
    CATALOG.get_or_init(build)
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

fn build() -> Vec<Scheme> {
    use Appearance::{Dark, Light};
    vec![
        cursio(CURSIO_DARK, tr!("Cursio Dark"), Dark),
        cursio(CURSIO_LIGHT, tr!("Cursio Light"), Light),
        // Ethan Schoonover's palette, with the ANSI colours placed as terminals place them, but for bright black, which
        // is base03 there: the colour of the background itself, so that what a program writes in it (a comment, a hint)
        // cannot be seen. Here it is a step towards base01.
        // The accent is Solarized's blue lifted to 0x5face2, in lightness only (0x268bd2 read 4.1 to 1 as a link on the pane, 3.8 on the sheet and 3.3 as the word of the
        // Board's chip, which is that blue over its own tint); the ANSI blue stays the published one (`fix14_themes_contrast`, `scheme_contrast`).
        scheme("solarized-dark", tr!("Solarized Dark"), Dark, Numbers {
            bg: 0x002b36, fg: 0x839496, cursor: 0x93a1a1, selection: 0x0b4552, accent: 0x5face2,
            ansi: [
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x4a6a74, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
            ],
        }),
        // Its text is base01, the emphasised one: base00 on this paper is only 4.1 to 1. The accent is the blue a little
        // deeper, so that white can be written on it. White and bright white are base2 and base3 in the original: the
        // paper itself, and so not to be seen; here they are two greys that can be.
        // And a hair deeper again, 0x1c669a, for the word of the Board's chip, which is the accent over its own tint (0x1e6fa8 read 4.0 to 1 there).
        scheme("solarized-light", tr!("Solarized Light"), Light, Numbers {
            bg: 0xfdf6e3, fg: 0x586e75, cursor: 0x586e75, selection: 0xe6dfc8, accent: 0x1c669a,
            ansi: [
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xa6b1ae,
                0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xc1c8c4,
            ],
        }),
        // The accent is the bright blue a step lighter, 0x8eada1: the word of the Board's chip read 4.2 to 1 on 0x83a598.
        scheme("gruvbox-dark", tr!("Gruvbox Dark"), Dark, Numbers {
            bg: 0x282828, fg: 0xebdbb2, cursor: 0xebdbb2, selection: 0x504945, accent: 0x8eada1,
            ansi: [
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
            ],
        }),
        // Black is Gruvbox's dark0 here, and not its paper, which a light window cannot print on.
        scheme("gruvbox-light", tr!("Gruvbox Light"), Light, Numbers {
            bg: 0xfbf1c7, fg: 0x3c3836, cursor: 0x3c3836, selection: 0xd5c4a1, accent: 0x076678,
            ansi: [
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0x7c6f64,
                0x928374, 0x9d0006, 0x79740e, 0xb57614, 0x076678, 0x8f3f71, 0x427b58, 0x3c3836,
            ],
        }),
        scheme("nord", tr!("Nord"), Dark, Numbers {
            bg: 0x2e3440, fg: 0xd8dee9, cursor: 0xd8dee9, selection: 0x434c5e, accent: 0x88c0d0,
            ansi: [
                0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
                0x616e88, 0xcd848b, 0xb7cca5, 0xefd6a5, 0x9db6cf, 0xc4a7bf, 0x8fbcbb, 0xeceff4,
            ],
        }),
        // The accent is the purple two points lighter, 0xbf97f9: the word of the Board's chip read 4.4 to 1 on 0xbd93f9.
        scheme("dracula", tr!("Dracula"), Dark, Numbers {
            bg: 0x282a36, fg: 0xf8f8f2, cursor: 0xf8f8f2, selection: 0x44475a, accent: 0xbf97f9,
            ansi: [
                0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
                0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
            ],
        }),
        scheme("tokyo-night", tr!("Tokyo Night"), Dark, Numbers {
            bg: 0x1a1b26, fg: 0xc0caf5, cursor: 0xc0caf5, selection: 0x283457, accent: 0x7aa2f7,
            ansi: [
                0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
                0x565f89, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
            ],
        }),
        scheme("catppuccin-mocha", tr!("Catppuccin Mocha"), Dark, Numbers {
            bg: 0x1e1e2e, fg: 0xcdd6f4, cursor: 0xf5e0dc, selection: 0x45475a, accent: 0xcba6f7,
            ansi: [
                0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                0x585b70, 0xf6a5bb, 0xbae9b6, 0xfae8c1, 0xa3c4fb, 0xf7cfec, 0xace8de, 0xa6adc8,
            ],
        }),
        // The accent is the mauve a little deeper, 0x7519ec, so that it reads as a word on the sidebar and on the Board's chip (0x8839ef read 4.4 and 3.8 to 1).
        // The cursor is the rosewater 0xdc8a78 a step deeper, 0xd36c56: the block was 2.3 to 1 on this paper, and the letter that stands in it is the paper's own colour.
        scheme("catppuccin-latte", tr!("Catppuccin Latte"), Light, Numbers {
            bg: 0xeff1f5, fg: 0x4c4f69, cursor: 0xd36c56, selection: 0xccd0da, accent: 0x7519ec,
            ansi: [
                0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xacb0be,
                0x6c6f85, 0xac0c2f, 0x348323, 0xb77418, 0x1954c9, 0xc061a6, 0x13787d, 0xbcc0cc,
            ],
        }),
        // The accent is the blue a hair lighter, 0x67b2f0: the word of the Board's chip read 4.4 to 1 on 0x61afef.
        scheme("one-dark", tr!("One Dark"), Dark, Numbers {
            bg: 0x282c34, fg: 0xabb2bf, cursor: 0x528bff, selection: 0x3e4451, accent: 0x67b2f0,
            ansi: [
                0x1e2127, 0xe06c75, 0x98c379, 0xd19a66, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                0x5c6370, 0xe78c93, 0xafd096, 0xdbb088, 0x84c1f3, 0xd396e4, 0x7bc6cf, 0xffffff,
            ],
        }),
        scheme("rose-pine", tr!("Rose Pine"), Dark, Numbers {
            bg: 0x191724, fg: 0xe0def4, cursor: 0xe0def4, selection: 0x403d52, accent: 0xc4a7e7,
            ansi: [
                0x26233a, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4,
                0x6e6a86, 0xef8faa, 0x5e93a8, 0xf8cf95, 0xb2dae1, 0xd1baec, 0xefcbc9, 0xe7e5f6,
            ],
        }),
        // The accent is the aqua a step lighter, 0x8cc2bb: the word of the Board's chip read 4.2 to 1 on 0x7fbbb3.
        scheme("everforest-dark", tr!("Everforest Dark"), Dark, Numbers {
            bg: 0x2d353b, fg: 0xd3c6aa, cursor: 0xd3c6aa, selection: 0x475258, accent: 0x8cc2bb,
            ansi: [
                0x343f44, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
                0x859289, 0xec9a9c, 0xbace9c, 0xe3cb9b, 0x9bcac4, 0xdfafc6, 0x9eceaa, 0xddd3bd,
            ],
        }),
        scheme("kanagawa", tr!("Kanagawa"), Dark, Numbers {
            bg: 0x1f1f28, fg: 0xdcd7ba, cursor: 0xc8c093, selection: 0x2d4f67, accent: 0x7e9cd8,
            ansi: [
                0x090618, 0xc34043, 0x76946a, 0xc0a36e, 0x7e9cd8, 0x957fb8, 0x6a9589, 0xc8c093,
                0x727169, 0xe82424, 0x98bb6c, 0xe6c384, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xdcd7ba,
            ],
        }),
        scheme("ayu-mirage", tr!("Ayu Mirage"), Dark, Numbers {
            bg: 0x1f2430, fg: 0xcccac2, cursor: 0xffcc66, selection: 0x34455a, accent: 0x73d0ff,
            ansi: [
                0x171b24, 0xed8274, 0x87d96c, 0xfacc6e, 0x6dcbfa, 0xdabafa, 0x90e1c6, 0xc7c7c7,
                0x686868, 0xf28779, 0xd5ff80, 0xffd173, 0x73d0ff, 0xdfbfff, 0x95e6cb, 0xffffff,
            ],
        }),
        // Nine looks more (build118 t2), after the older sixteen so that their order in the picker and in the file stays. Each is the
        // published palette written out; a colour that read under the floor of its rule on its own ground was moved the least that
        // passes, in lightness only, and the comment of its look says by how much.
        // Atom's One Light (MIT). The bright row is the normal one a step deeper, so that the sixteen differ and read on
        // this paper. Moved in lightness: the accent 0x4078f2 read 3.55 to 1 as a link on the sidebar (3.88 on the pane), 4.05
        // under the white of a button and 3.2 as words on the Board's chip, and 0x1055e9 reads 5.3, 6.0 and 4.5; the text
        // 0x383a42 is 0x363840, since the faint words in the middle of the picked tab's pill read 4.43 (least 4.5).
        scheme("one-light", tr!("One Light"), Light, Numbers {
            bg: 0xfafafa, fg: 0x363840, cursor: 0x526fff, selection: 0xe5e5e6, accent: 0x1055e9,
            ansi: [
                0x383a42, 0xe45649, 0x50a14f, 0xc18401, 0x4078f2, 0xa626a4, 0x0184bc, 0xa0a1a7,
                0x696c77, 0xca1243, 0x3e8a3d, 0x986801, 0x2c5fd1, 0x8a1f88, 0x016a97, 0x8a8c93,
            ],
        }),
        // Rose Pine Dawn (MIT, the same family as Rose Pine above). Its black is the overlay colour 0xf2e9e1; the bright
        // row is the normal one a step deeper. Moved in lightness: the accent 0x907aa9 read 3.18 to 1 as a link on the
        // sidebar, 4.06 under a button's white (so the dark ink was taken, which reads 1.8 on the danger red) and 2.9 on the
        // Board's chip; 0x6f5888 reads 5.1, 6.1 under white and 4.5.
        scheme("rose-pine-dawn", tr!("Rose Pine Dawn"), Light, Numbers {
            bg: 0xfaf4ed, fg: 0x575279, cursor: 0x575279, selection: 0xdfdad9, accent: 0x6f5888,
            ansi: [
                0xf2e9e1, 0xb4637a, 0x286983, 0xea9d34, 0x56949f, 0x907aa9, 0xd7827e, 0x575279,
                0x9893a5, 0x9a4f65, 0x1d5167, 0xd18010, 0x417a85, 0x78628f, 0xbf6764, 0x433e60,
            ],
        }),
        // Tokyo Night Day, the day style of folke's tokyonight.nvim (Apache-2.0), after enkia's Tokyo Night (MIT). The rest of
        // the bright row is the normal one a step deeper; bright black is the published 0xa1a6c5 (2.07 to 1 on this paper,
        // the colour that hints and comments are written in). Moved in lightness: the paper 0xe1e2e7 is 0xeeeef2. On the
        // glass a card of 0xe1e2e7 over a black desktop is 0.365 bright, and the glass window takes white for the words under
        // 0.4, so they read 1.2 to 1 on a white desktop and the outline, the tile and the box that is pointed at lost their
        // step; 0xededf1 still failed the picked tab's pill lit from above over a white desktop, and 0xeeeef2 passes both.
        // The accent 0x2e7de9 read 2.85 as a link on the sidebar, 4.02 under white and 2.6 on the Board's chip; 0x1459b9
        // reads 5.3, 6.7 and 4.5.
        scheme("tokyo-night-day", tr!("Tokyo Night Day"), Light, Numbers {
            bg: 0xeeeef2, fg: 0x3760bf, cursor: 0x3760bf, selection: 0xb7c1e3, accent: 0x1459b9,
            ansi: [
                0xb4b5b9, 0xf52a65, 0x587539, 0x8c6c3e, 0x2e7de9, 0x9854f1, 0x007197, 0x6172b0,
                0xa1a6c5, 0xe0155a, 0x4a6a2f, 0x7a5d31, 0x1e6bd6, 0x8340dc, 0x006086, 0x3760bf,
            ],
        }),
        // Everforest Light, medium contrast (MIT). The bright row is the normal one a step deeper. Moved in lightness: the
        // accent 0x8da101 read 2.47 to 1 as a link on the sidebar (the dark ink was taken under it, which reads 1.8 on the
        // danger red); 0x5b6801 reads 5.2, 6.1 under white and 4.6 on the Board's chip. The text 0x5c6a72 is 0x5a6870: the
        // faint words in the middle of the picked tab's pill read 4.43 (least 4.5).
        scheme("everforest-light", tr!("Everforest Light"), Light, Numbers {
            bg: 0xfdf6e3, fg: 0x5a6870, cursor: 0x5c6a72, selection: 0xeaedc8, accent: 0x5b6801,
            ansi: [
                0x5c6a72, 0xf85552, 0x8da101, 0xdfa000, 0x3a94c5, 0xdf69ba, 0x35a77c, 0xa6b0a0,
                0x829181, 0xe0423f, 0x738600, 0xc28900, 0x2c7ba8, 0xc4559f, 0x2b8c66, 0x939f91,
            ],
        }),
        // Kanagawa Lotus (MIT). The bright row is the normal one a step deeper where the palette has no brighter colour.
        // Moved in lightness: the paper 0xf2ecbc is 0xf4efc4 (a card of it over a black desktop is 0.395 bright, under the
        // 0.4 where the words turn white on the glass, and 0xf3efc3 failed the picked tab's pill lit from above); the text
        // 0x545464 is 0x505060 (the faint words in that pill read 4.44, least 4.5); the accent 0x4d699b read 4.21 as a link on
        // the sidebar and 3.8 on the Board's chip, and 0x455d8a reads 5.2 and 4.5.
        scheme("kanagawa-lotus", tr!("Kanagawa Lotus"), Light, Numbers {
            bg: 0xf4efc4, fg: 0x505060, cursor: 0x43436c, selection: 0xc9cbd1, accent: 0x455d8a,
            ansi: [
                0x43436c, 0xc84053, 0x6f894e, 0x77713f, 0x4d699b, 0xb35b79, 0x597b75, 0x8a8980,
                0x716e61, 0xd7474b, 0x6e915f, 0x836f4a, 0x6693bf, 0x766b90, 0x5e857a, 0x625f56,
            ],
        }),
        // Ayu Light (MIT). ANSI 3 is 0xe6a542, the published 0xeca944 a step deeper (1.95 to 1 on this paper, 2.05 now);
        // bright yellow 0xe6a545 for 0xf2ae49 (1.84, 2.05) and bright white 0xcccccc for 0xd1d1d1 (1.46, 1.54). Also moved in
        // lightness: the accent 0xe6791b read 2.59 to 1 as a link on the sidebar (the dark ink was taken under it, which reads
        // 1.8 on the danger red), 0x995011 reads 5.3 and 6.0 under white; the cursor 0xff6a00 read 2.75 on the paper (least 3),
        // 0xf26500 reads 3.03.
        scheme("ayu-light", tr!("Ayu Light"), Light, Numbers {
            bg: 0xfafafa, fg: 0x5c6166, cursor: 0xf26500, selection: 0xd1e4f4, accent: 0x995011,
            ansi: [
                0x000000, 0xea6c6d, 0x6cbf43, 0xe6a542, 0x3199e1, 0x9e75c7, 0x46ba94, 0xbababa,
                0x686868, 0xf07171, 0x86b300, 0xe6a545, 0x399ee6, 0xa37acc, 0x4cbf99, 0xcccccc,
            ],
        }),
        // Monokai, Wimer Hazenberg's colours as Base16 has them (MIT). Its black is a shade darker than the ground, so
        // that it is told from it; the bright row is the normal one a step lighter (the published row repeats it).
        scheme("monokai", tr!("Monokai"), Dark, Numbers {
            bg: 0x272822, fg: 0xf8f8f2, cursor: 0xf8f8f0, selection: 0x49483e, accent: 0xa6e22e,
            ansi: [
                0x1e1f1c, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf8f8f2,
                0x75715e, 0xfb5f93, 0xbdea5d, 0xf7cf94, 0x8be4f3, 0xc2a2ff, 0xbaf4ec, 0xf9f8f5,
            ],
        }),
        // GitHub Dark, the default dark of the Primer palette as primer/github-vscode-theme has it (MIT). The ground is 0x0e1319
        // for the published 0x0d1117: Ground and Sunken were 1.0275 apart (least 1.03) and are 1.031.
        scheme("github-dark", tr!("GitHub Dark"), Dark, Numbers {
            bg: 0x0e1319, fg: 0xe6edf3, cursor: 0x2f81f7, selection: 0x1f3d66, accent: 0x58a6ff,
            ansi: [
                0x484f58, 0xff7b72, 0x3fb950, 0xd29922, 0x58a6ff, 0xbc8cff, 0x39c5cf, 0xb1bac4,
                0x6e7681, 0xffa198, 0x56d364, 0xe3b341, 0x79c0ff, 0xd2a8ff, 0x56d4dd, 0xf0f6fc,
            ],
        }),
        // Slate: the dark palette of Material Theme (Apache License 2.0, by Mattia Astorino), as kept in `antfu/vsc-material-theme`
        // (`NOTICES.md` says why that copy). The look is not named for it on purpose; its id stays `material`, so that a file that says
        // `theme = "material"` still names it (`config::SCHEME_IDS`). The Palenight, Darker and Ocean variants of that theme are not here.
        scheme("material", tr!("Slate"), Dark, Numbers {
            bg: 0x263238, fg: 0xeeffff, cursor: 0xffcc00, selection: 0x3a4d56, accent: 0x80cbc4,
            ansi: [
                0x000000, 0xff5370, 0xc3e88d, 0xffcb6b, 0x82aaff, 0xc792ea, 0x89ddff, 0xeeffff,
                0x546e7a, 0xff7a90, 0xd2f0a8, 0xffd98c, 0xa3c0ff, 0xd5aaf0, 0xa6e8ff, 0xffffff,
            ],
        }),
        // Eight looks of Cursio's own (b3359), after the others so that the order of the picker and of the file stays. They come from no published palette: the colours
        // and the names are Cursio's, one for each of the families that the picker had fewest looks of (a warm, a green, a neutral, a violet and a rose dark look, and a teal, a
        // violet and a neutral light one). Each text reads 12 to 1 or better on its ground, each accent 6 to 1 or better, and the twelve hues of the sixteen 4.9 to 1 or better.
        // Ember: a dark look with a warm ground, brown with a red in it, and an amber accent. Cursio's own colours (no published palette).
        scheme("ember", tr!("Ember"), Dark, Numbers {
            bg: 0x1d1510, fg: 0xebdeca, cursor: 0xfe9d4a, selection: 0x533929, accent: 0xfe9d4a,
            ansi: [
                0x2c231b, 0xe67b70, 0x86ae4c, 0xc1981f, 0x3ea8e9, 0xd57bb9, 0x10b6af, 0xd0c9c3,
                0x877f77, 0xfea196, 0xa3cf64, 0xe4b73a, 0x77c7fe, 0xfb97db, 0x0dd9d1, 0xf5efe9,
            ],
        }),
        // Moss: a dark look with a green ground and a lime accent. The accent is not the green of the window's own `ok`: in that green the keywords and the strings of a block of code
        // would be one colour (`highlight::colors`). Cursio's own colours.
        scheme("moss", tr!("Moss"), Dark, Numbers {
            bg: 0x0f1d15, fg: 0xd7e4d1, cursor: 0xa6cf5c, selection: 0x1f4932, accent: 0xa6cf5c,
            ansi: [
                0x1c2c20, 0xe67b6e, 0x58b670, 0xb29f25, 0x4ba6ec, 0xd17cc0, 0x00b4bb, 0xc5cdc6,
                0x7a837c, 0xfea195, 0x72d88b, 0xd4bf3e, 0x81c5fe, 0xf798e3, 0x0cd7e0, 0xecf2ed,
            ],
        }),
        // Graphite: a dark look with a neutral ground, a grey with no hue to speak of, and a quiet steel accent. Cursio's own colours.
        scheme("graphite", tr!("Graphite"), Dark, Numbers {
            bg: 0x18191c, fg: 0xe1e3e7, cursor: 0x58c7ef, selection: 0x3b4151, accent: 0x58c7ef,
            ansi: [
                0x26282b, 0xe67a73, 0x64b468, 0xbd9b20, 0x61a1f0, 0xcd7ec6, 0x00b4bb, 0xc7cad3,
                0x7d808a, 0xfea199, 0x7ed682, 0xdfba3b, 0x91c1fe, 0xf29aea, 0x0cd7e0, 0xedf0f7,
            ],
        }),
        // Amethyst: a dark look with a violet ground and a lilac accent. Cursio's own colours.
        scheme("amethyst", tr!("Amethyst"), Dark, Numbers {
            bg: 0x1e142a, fg: 0xe7dff1, cursor: 0xd59cf8, selection: 0x4f356a, accent: 0xd59cf8,
            ansi: [
                0x2e203d, 0xe67978, 0x58b670, 0xb99d21, 0x57a3ef, 0xd57bb9, 0x05b3c1, 0xccc9d1,
                0x827e88, 0xfea09d, 0x72d88b, 0xdbbc3b, 0x8ac3fe, 0xfb97db, 0x11d6e7, 0xf2eff6,
            ],
        }),
        // Rosewood: a dark look with a rose ground and a pink accent. Cursio's own colours.
        scheme("rosewood", tr!("Rosewood"), Dark, Numbers {
            bg: 0x251317, fg: 0xf2dddf, cursor: 0xfa94ae, selection: 0x60323b, accent: 0xfa94ae,
            ansi: [
                0x372024, 0xe67978, 0x58b670, 0xb99d21, 0x57a3ef, 0xcd7ec6, 0x05b3c1, 0xd2c7c9,
                0x897d7e, 0xfea09d, 0x72d88b, 0xdbbc3b, 0x8ac3fe, 0xf29aea, 0x11d6e7, 0xf7edee,
            ],
        }),
        // Lagoon: a light look with a teal paper and a deep teal accent. Cursio's own colours.
        scheme("lagoon", tr!("Lagoon"), Light, Numbers {
            bg: 0xe7f6f6, fg: 0x0a3341, cursor: 0x0a3341, selection: 0x99c4c4, accent: 0x076464,
            ansi: [
                0x1b3237, 0xa63931, 0x027835, 0x7d5e04, 0x0165af, 0x933d83, 0x007176, 0xb1b9bb,
                0x5a6669, 0x8f1714, 0x015e28, 0x624902, 0x004f8b, 0x7c1f6e, 0x01585c, 0x99a0a1,
            ],
        }),
        // Wisteria: a light look with a violet paper and a deep violet accent. Cursio's own colours.
        scheme("wisteria", tr!("Wisteria"), Light, Numbers {
            bg: 0xf4f0fc, fg: 0x2d2544, cursor: 0x2d2544, selection: 0xc0b6d5, accent: 0x6741b1,
            ansi: [
                0x2f2b3b, 0xa63836, 0x05782e, 0x825b02, 0x1c62b3, 0x933d83, 0x06707e, 0xb8b6bd,
                0x64626b, 0x8f151c, 0x015e22, 0x664700, 0x024b95, 0x7c1f6e, 0x055762, 0x9e9da3,
            ],
        }),
        // Pebble: a light look with a neutral paper and a slate accent. Cursio's own colours.
        scheme("pebble", tr!("Pebble"), Light, Numbers {
            bg: 0xf1f0ed, fg: 0x2c2a26, cursor: 0x2c2a26, selection: 0xc0b9a7, accent: 0x015d8a,
            ansi: [
                0x342d1c, 0xa63931, 0x05782e, 0x7d5e04, 0x1c62b3, 0x933d83, 0x02717a, 0xbab7b0,
                0x66635a, 0x8f1714, 0x015e22, 0x624902, 0x024b95, 0x7c1f6e, 0x02585f, 0xa09e99,
            ],
        }),
    ]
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
