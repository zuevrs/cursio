//! How a pane looks when it is not the one in front (`fade_inactive`, `fade_amount`, `fade_window_inactive`: item t2 of `build107_rex_p1a_panes_focus_and_fade`).
//! The window's side is `workspace/pane_fade.rs`; this is only what the file may say and the numbers that go with the words.

use serde::Deserialize;

/// Which part of a pane that does not have the keyboard fades (`fade_inactive`). `none` is the default and draws every pane as it is; `surface` fades the
/// pane's frame, its head and the tone it stands on; `content` fades what the program or the Thread shows; `both` does both.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FadeInactive {
    #[default]
    None,
    Surface,
    Content,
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

/// What `fade_amount` is when the file does not say.
pub const FADE_DEFAULT: f32 = 0.4;

/// The three steps that Settings offers for `fade_amount`, with their names. The file may say any number from `FADE_LEAST` to `FADE_MOST`; the page lights
/// the step that is nearest to it (`fade_step`), as it does for the scroll speed.
pub const FADE_STEPS: [(&str, f32); 3] = [("Light", 0.2), ("Medium", 0.4), ("Strong", 0.6)];

/// The amount that a window uses for what the file says: held to the range, and the default for what is not a number (TOML has `nan`).
pub fn fade_amount_of(said: f32) -> f32 {
    if said.is_finite() { said.clamp(FADE_LEAST, FADE_MOST) } else { FADE_DEFAULT }
}

/// The step of `FADE_STEPS` that an amount is nearest to.
pub fn fade_step(said: f32) -> f32 {
    let amount = fade_amount_of(said);
    FADE_STEPS.iter().map(|(_, step)| *step).min_by(|a, b| (amount - a).abs().total_cmp(&(amount - b).abs())).unwrap_or(FADE_DEFAULT)
}
