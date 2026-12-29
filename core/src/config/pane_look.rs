//! How a pane looks when it is not the one in front (`fade_inactive`, `fade_amount`, `fade_window_inactive`: item t2 of `build107_rex_p1a_panes_focus_and_fade`).
//! The window's side is `workspace/pane_fade.rs`; this is only what the file may say and the numbers that go with the words.

use serde::Deserialize;

/// Which part of a pane that does not have the keyboard fades (`fade_inactive`). `both` is the default, as Rex Beta's is; `surface` fades the pane's frame, its head and the tone
/// it stands on; `content` fades what the program or the Thread shows; `both` does both; `none` draws every pane as it is.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FadeInactive {
    None,
    Surface,
    Content,
    #[default]
    Both,
}

impl FadeInactive {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            FadeInactive::None => "none",
            FadeInactive::Surface => "surface",
            FadeInactive::Content => "content",
            FadeInactive::Both => "both",
        }
    }

    /// Whether the pane's frame, head and tone fade.
    pub fn surface(self) -> bool {
        matches!(self, FadeInactive::Surface | FadeInactive::Both)
    }

    /// Whether what the pane holds fades.
    pub fn content(self) -> bool {
        matches!(self, FadeInactive::Content | FadeInactive::Both)
    }
}

/// The least and the most of a pane that `fade_amount` takes away: a fade of less is not seen, and one of more leaves a pane that cannot be read.
pub const FADE_LEAST: f32 = 0.1;
pub const FADE_MOST: f32 = 0.8;

/// What `fade_amount` is when the file does not say: Rex Beta's own, so that a pane that is not in front keeps seven tenths of itself.
pub const FADE_DEFAULT: f32 = 0.3;

/// The three steps that Settings offers for `fade_amount`, with their names; `Medium` is the default. The file may say any number from `FADE_LEAST` to `FADE_MOST`; the page lights
/// the step that is nearest to it (`fade_step`), as it does for the scroll speed.
pub const FADE_STEPS: [(&str, f32); 3] = [("Light", 0.2), ("Medium", 0.3), ("Strong", 0.6)];

/// What the window says for each step of `FADE_STEPS`, in the same order: the three words of the strength of the glass, which the table has in Russian. The steps keep their own names above for what
/// is pressed by name (`fade-amount-light`); the table's word for `Light` is a theme's (`Светлая`, light-coloured) and says another thing of an amount.
pub const FADE_WORDS: [&str; 3] = [tr_const!("Subtle"), tr_const!("Medium"), tr_const!("Strong")];

/// The amount that a window uses for what the file says: held to the range, and the default for what is not a number (TOML has `nan`).
pub fn fade_amount_of(said: f32) -> f32 {
    if said.is_finite() { said.clamp(FADE_LEAST, FADE_MOST) } else { FADE_DEFAULT }
}

/// The step of `FADE_STEPS` that an amount is nearest to.
pub fn fade_step(said: f32) -> f32 {
    let amount = fade_amount_of(said);
    FADE_STEPS.iter().map(|(_, step)| *step).min_by(|a, b| (amount - a).abs().total_cmp(&(amount - b).abs())).unwrap_or(FADE_DEFAULT)
}

/// What the line round the pane that has the keyboard is drawn in (`focus_border_color`). `default` is the line that has always been drawn (a faint one of
/// the theme's own, `Theme::pane_focus`); `accent` and `text` are the theme's colours of those names; the six hues are the slots of the colour scheme's
/// own palette (its red, green, yellow, blue, magenta and cyan, the normal ones, which every scheme makes readable on its own background).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FocusBorderColor {
    #[default]
    Default,
    Accent,
    Text,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

impl FocusBorderColor {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [FocusBorderColor; 9] = [
        FocusBorderColor::Default,
        FocusBorderColor::Accent,
        FocusBorderColor::Text,
        FocusBorderColor::Red,
        FocusBorderColor::Green,
        FocusBorderColor::Yellow,
        FocusBorderColor::Blue,
        FocusBorderColor::Magenta,
        FocusBorderColor::Cyan,
    ];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            FocusBorderColor::Default => "default",
            FocusBorderColor::Accent => "accent",
            FocusBorderColor::Text => "text",
            FocusBorderColor::Red => "red",
            FocusBorderColor::Green => "green",
            FocusBorderColor::Yellow => "yellow",
            FocusBorderColor::Blue => "blue",
            FocusBorderColor::Magenta => "magenta",
            FocusBorderColor::Cyan => "cyan",
        }
    }

    /// The word that Settings shows for it.
    pub fn label(self) -> &'static str {
        match self {
            FocusBorderColor::Default => tr_const!("Default"),
            FocusBorderColor::Accent => tr_const!("Accent"),
            FocusBorderColor::Text => tr_const!("Text"),
            FocusBorderColor::Red => tr_const!("Red"),
            FocusBorderColor::Green => tr_const!("Green"),
            FocusBorderColor::Yellow => tr_const!("Yellow"),
            FocusBorderColor::Blue => tr_const!("Blue"),
            FocusBorderColor::Magenta => tr_const!("Magenta"),
            FocusBorderColor::Cyan => tr_const!("Cyan"),
        }
    }

    /// The slot of the scheme's palette (`Theme::term.ansi`) that a hue names.
    pub fn palette_slot(self) -> Option<usize> {
        match self {
            FocusBorderColor::Red => Some(1),
            FocusBorderColor::Green => Some(2),
            FocusBorderColor::Yellow => Some(3),
            FocusBorderColor::Blue => Some(4),
            FocusBorderColor::Magenta => Some(5),
            FocusBorderColor::Cyan => Some(6),
            FocusBorderColor::Default | FocusBorderColor::Accent | FocusBorderColor::Text => None,
        }
    }
}

/// How thick the line round the pane that has the keyboard is (`focus_border_strength`): `normal` is two points, as it is unless the file says; `thin` is the one point that it was
/// drawn with before the thickness could be chosen, and `strong` is three.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FocusBorderStrength {
    Thin,
    #[default]
    Normal,
    Strong,
}

impl FocusBorderStrength {
    pub const ALL: [FocusBorderStrength; 3] = [FocusBorderStrength::Thin, FocusBorderStrength::Normal, FocusBorderStrength::Strong];

    pub fn word(self) -> &'static str {
        match self {
            FocusBorderStrength::Thin => "thin",
            FocusBorderStrength::Normal => "normal",
            FocusBorderStrength::Strong => "strong",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FocusBorderStrength::Thin => tr_const!("Thin"),
            FocusBorderStrength::Normal => tr_const!("Normal"),
            FocusBorderStrength::Strong => tr_const!("Strong"),
        }
    }

    /// The line's thickness in points.
    pub fn width(self) -> f32 {
        match self {
            FocusBorderStrength::Thin => 1.0,
            FocusBorderStrength::Normal => 2.0,
            FocusBorderStrength::Strong => 3.0,
        }
    }
}

/// How the line round the pane that has the keyboard goes from one pane to the next (`focus_border_animation`): `none` moves it at once, as it always
/// did; `fade` lets it go out at the old pane while it comes in at the new one; `glide` slides it from the old pane's box to the new one's.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FocusBorderAnimation {
    #[default]
    None,
    Fade,
    Glide,
}

impl FocusBorderAnimation {
    pub const ALL: [FocusBorderAnimation; 3] = [FocusBorderAnimation::None, FocusBorderAnimation::Fade, FocusBorderAnimation::Glide];

    pub fn word(self) -> &'static str {
        match self {
            FocusBorderAnimation::None => "none",
            FocusBorderAnimation::Fade => "fade",
            FocusBorderAnimation::Glide => "glide",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FocusBorderAnimation::None => tr_const!("None"),
            FocusBorderAnimation::Fade => tr_const!("Fade"),
            FocusBorderAnimation::Glide => tr_const!("Glide"),
        }
    }
}

/// The least and the most of its own colour that the line round the pane that has the keyboard is drawn with (`focus_border_opacity`): under a tenth it is not seen, and over all of it is no
/// colour at all.
pub const LINE_OPACITY_LEAST: f32 = 0.1;
pub const LINE_OPACITY_MOST: f32 = 1.0;

/// What `focus_border_opacity` is when the file does not say: all of the line's colour, as it was drawn before the opacity could be chosen.
pub const LINE_OPACITY_DEFAULT: f32 = 1.0;

/// The opacity that a window uses for what the file says: held to the range, and the default for what is not a number (TOML has `nan`; a number that is not finite is none).
pub fn line_opacity_of(said: f32) -> f32 {
    if said.is_finite() { said.clamp(LINE_OPACITY_LEAST, LINE_OPACITY_MOST) } else { LINE_OPACITY_DEFAULT }
}

/// Where a press on one of the arrows of Settings takes the opacity, from what the file says: a tenth less or more, counted from the tenth that is nearest to it (the file may say any
/// number of the range), and none past the ends, where the arrow is dimmed.
pub fn line_opacity_step(said: f32, up: bool) -> Option<f32> {
    let here = (line_opacity_of(said) * 10.0).round();
    let to = if up { here + 1.0 } else { here - 1.0 };
    (1.0..=10.0).contains(&to).then_some(to / 10.0)
}
