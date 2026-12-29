//! `animation_style`: how the panes (a split, a close, a zoom), the line round the pane that has the keyboard and the list of tabs as it comes and goes move, when the window moves at all.
//! The word is the one the file has; the springs it names are `design/springs.rs`.

use serde::Deserialize;

/// How those things move. `snappy` is quick and has no swing, which is how they always moved (the table's Soft spring); `natural` is a little slower and swings a very little past its end
/// before it settles; `off` moves none of them, they are at their places at once. The system's wish for less motion (`reduce_motion`) is stronger than all three: with it on, nothing moves
/// whatever this says.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnimationStyle {
    #[default]
    Snappy,
    Natural,
    Off,
}

impl AnimationStyle {
    /// Every style, in the order Settings lists them: what the tests walk.
    #[cfg(any(test, test_support))]
    pub const ALL: [AnimationStyle; 3] = [AnimationStyle::Snappy, AnimationStyle::Natural, AnimationStyle::Off];

    /// The word the file has for it, which the row `Animation style` of Settings writes.
    pub fn word(self) -> &'static str {
        match self {
            AnimationStyle::Snappy => "snappy",
            AnimationStyle::Natural => "natural",
            AnimationStyle::Off => "off",
        }
    }
}
