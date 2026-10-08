//! Colours: one set for the window chrome and one for the terminal text, each
//! in a light and a dark version.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use gpui_kit::{Hsla, black, hsla, rgb, rgba, white};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub fn toggled(self) -> Self {
        match self {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        }
    }
}

/// How text is coloured inside a terminal pane.
#[derive(Clone, Copy)]
pub struct TermPalette {
    pub fg: Rgb,
    /// What the pane's background looks like, for programs that ask
    /// (vim and friends pick a light or dark scheme from it).
    pub bg: Rgb,
    pub cursor: Rgb,
    pub cursor_text: Rgb,
    pub selection: Hsla,
    pub ansi: [Rgb; 16],
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub appearance: Appearance,

    // Window chrome.
    pub card: Hsla,
    pub card_border: Hsla,
    pub card_focus_border: Hsla,
    pub card_shadow: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
    pub text_faint: Hsla,
    pub pill_active: Hsla,
    pub pill_active_border: Hsla,
    pub pill_hover: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    /// What is written or drawn on something that is filled with the accent
    /// (or green, or red): white on the light theme's, dark on the dark
    /// theme's, whose colours are pale.
    pub on_fill: Hsla,
    pub danger: Hsla,
    /// How an agent stands, as a dot or a ring: bright, as the rail's are.
    pub waiting: Hsla,
    pub done: Hsla,
    /// The same two as words on a card: dark enough to be read.
    pub warn: Hsla,
    pub ok: Hsla,

    // Things that float above the panes: the palette, the search box, the
    // settings. They are not see-through: what is behind them is not read.
    pub overlay: Hsla,
    pub overlay_border: Hsla,
    /// The side of a card that lists its pages, a little apart from the rest.
    pub sidebar: Hsla,
    /// Dims the window behind the palette.
    pub scrim: Hsla,
    pub row_selected: Hsla,
    /// Every match of a search, and the one the search is on.
    pub find_match: Hsla,
    pub find_current: Hsla,

    pub term: TermPalette,
}

const fn c(hex: u32) -> Rgb {
    Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    }
}

impl Theme {
    pub fn new(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::light(),
            Appearance::Dark => Self::dark(),
        }
    }

    fn light() -> Self {
        Theme {
            appearance: Appearance::Light,
            card: white().opacity(0.74),
            card_border: black().opacity(0.07),
            card_focus_border: rgba(0x0a84ff66).into(),
            card_shadow: black().opacity(0.10),
            text: rgb(0x1d1d1f).into(),
            text_dim: hsla(0.0, 0.0, 0.0, 0.60),
            text_faint: hsla(0.0, 0.0, 0.0, 0.44),
            pill_active: white().opacity(0.92),
            pill_active_border: black().opacity(0.06),
            pill_hover: black().opacity(0.055),
            chip: black().opacity(0.05),
            accent: rgb(0x0a84ff).into(),
            on_fill: white(),
            danger: rgb(0xe5352b).into(),
            waiting: hsla(28.0 / 360.0, 0.95, 0.54, 1.0),
            done: hsla(145.0 / 360.0, 0.62, 0.42, 1.0),
            warn: rgb(0xa86200).into(),
            ok: rgb(0x1a7a42).into(),
            overlay: rgb(0xfdfdfe).into(),
            overlay_border: black().opacity(0.10),
            sidebar: rgb(0xf2f3f6).into(),
            scrim: black().opacity(0.10),
            row_selected: rgba(0x0a84ff1f).into(),
            find_match: rgba(0xffd60a73).into(),
            find_current: rgba(0xff9f0acc).into(),
            term: TermPalette {
                fg: c(0x1f2328),
                bg: c(0xffffff),
                cursor: c(0x0a84ff),
                cursor_text: c(0xffffff),
                selection: rgba(0x0a84ff38).into(),
                ansi: [
                    c(0x24292f),
                    c(0xcf222e),
                    c(0x1a7f37),
                    c(0x9a6700),
                    c(0x0969da),
                    c(0x8250df),
                    c(0x1b7c83),
                    c(0x6e7781),
                    c(0x57606a),
                    c(0xa40e26),
                    c(0x2da44e),
                    c(0xbf8700),
                    c(0x218bff),
                    c(0xa475f9),
                    c(0x3192aa),
                    c(0x8c959f),
                ],
            },
        }
    }

    fn dark() -> Self {
        Theme {
            appearance: Appearance::Dark,
            card: hsla(235.0 / 360.0, 0.22, 0.10, 0.54),
            card_border: white().opacity(0.09),
            card_focus_border: rgba(0x7aa2f799).into(),
            card_shadow: black().opacity(0.35),
            text: rgb(0xf2f2f7).into(),
            text_dim: white().opacity(0.62),
            text_faint: white().opacity(0.44),
            pill_active: white().opacity(0.15),
            pill_active_border: white().opacity(0.10),
            pill_hover: white().opacity(0.08),
            chip: white().opacity(0.08),
            accent: rgb(0x7aa2f7).into(),
            on_fill: rgb(0x0e1220).into(),
            danger: rgb(0xff6b63).into(),
            waiting: hsla(28.0 / 360.0, 0.95, 0.58, 1.0),
            done: hsla(145.0 / 360.0, 0.62, 0.50, 1.0),
            warn: rgb(0xf0b45a).into(),
            ok: rgb(0x62d08c).into(),
            overlay: hsla(235.0 / 360.0, 0.24, 0.13, 1.0),
            overlay_border: white().opacity(0.12),
            sidebar: hsla(235.0 / 360.0, 0.26, 0.105, 1.0),
            scrim: black().opacity(0.30),
            row_selected: rgba(0x7aa2f730).into(),
            find_match: rgba(0xe0af6860).into(),
            find_current: rgba(0xff9e64c0).into(),
            term: TermPalette {
                fg: c(0xc0caf5),
                bg: c(0x16161e),
                cursor: c(0xc0caf5),
                cursor_text: c(0x16161e),
                selection: rgba(0x7aa2f750).into(),
                ansi: [
                    c(0x15161e),
                    c(0xf7768e),
                    c(0x9ece6a),
                    c(0xe0af68),
                    c(0x7aa2f7),
                    c(0xbb9af7),
                    c(0x7dcfff),
                    c(0xa9b1d6),
                    c(0x414868),
                    c(0xff899d),
                    c(0xb9f27c),
                    c(0xffc777),
                    c(0x8db0ff),
                    c(0xc9a8ff),
                    c(0xa4daff),
                    c(0xc0caf5),
                ],
            },
        }
    }
}

/// Points the component library at the matching theme and makes the window
/// root see-through: `Root` paints `theme.background` over the whole window,
/// which would hide the glass.
pub fn apply_component_theme(appearance: Appearance, cx: &mut gpui_kit::App) {
    use gpui_kit::component::{Theme as ComponentTheme, ThemeMode};
    let mode = match appearance {
        Appearance::Light => ThemeMode::Light,
        Appearance::Dark => ThemeMode::Dark,
    };
    ComponentTheme::change(mode, None, cx);
    ComponentTheme::update(cx, |theme| {
        theme.colors.background = gpui_kit::transparent_black();
    });
}

pub fn to_hsla(color: Rgb) -> Hsla {
    rgb(u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)).into()
}

impl TermPalette {
    /// The colour of a palette slot: 0..16 are the ANSI colours, 16..232 the
    /// 6x6x6 cube, 232..256 the grey ramp.
    pub fn indexed(&self, index: usize) -> Rgb {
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
