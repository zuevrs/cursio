//! What the Thread says when the ground under it moves: a context that was cut down, a model that changed, an agent that left programs running, a cache that went
//! cold, a limit that is waited out. The small things that those rows share; each of them has its own file, by its topic (`notes/compaction.rs`, `model_change.rs`,
//! `leaving.rs`, the cold chip of `foot_row.rs`, the limit line of `cards.rs`).

use super::*;

/// The warm ink of words that say something did not go as asked while nothing is lost (a compaction that failed, a model that the agent changed by itself): the
/// theme's warning, read on the pane, which is deeper in a light look and paler in a dark one and keeps its hue as far as the pane lets it. Red is for what failed
/// and cannot be undone; these are words that a person may want to know and need not act on.
pub(super) fn warm(theme: Theme) -> gpui_kit::Hsla {
    legible_on(theme.warn, pane(theme), theme)
}

/// The middle dot that stands between the parts of one line of small words (`Context compacted · 84k → 22k tokens · 14:02`).
pub(super) const DOT: &str = " \u{b7} ";

/// The arrow that says a thing went from one value to another (`84k → 22k tokens`, `Model One → Model Two`).
pub(super) const ARROW: char = '\u{2192}';

#[cfg(test)]
mod tests {
    use super::*;

    /// The warm ink is readable on the pane in every look, and is not the red of a failure.
    #[test]
    fn the_warm_ink_reads_on_the_pane_in_both_looks_and_is_not_the_red_of_a_failure() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            let (warm, red) = (warm(theme), red(theme));
            assert!(contrast(warm, pane(theme)) >= READABLE, "{appearance:?}: {warm:?} on {:?}", pane(theme));
            assert_ne!(warm, red, "{appearance:?}: warm is not the red of a failure");
        }
    }
}
