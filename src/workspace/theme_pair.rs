//! A window in `auto` moves with the system as it turns light and dark, while it is open and with no restart: between the looks of the
//! person's own for the two sides (`theme_light`, `theme_dark`) where either is said, and between Cursio's own two where neither is. The
//! system is watched by `system_look.rs` and told to the window by `Shell::system_look_changed`; here is what one window does with it.

use super::*;
use crate::theme::{Appearance, SchemeOf};

/// What the system is in now: dark for its dark looks, light for every other.
pub(crate) fn system_appearance(cx: &gpui_kit::App) -> Appearance {
    appearance_of(cx.window_appearance())
}

/// The side of light and dark that what the platform says of its look is on: dark for its two dark words, light for every other. The one reading of that word, for the
/// app (`system_appearance`) and for a window that is told the word when the system turns (`Shell::follow_the_system_look`), so that a test says each of the words to it.
pub(crate) fn appearance_of(said: gpui_kit::WindowAppearance) -> Appearance {
    match said {
        gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark => Appearance::Dark,
        _ => Appearance::Light,
    }
}

impl Workspace {
    /// Whether the window moves with the system: `theme` is `auto` and no look was picked by hand since (a pick is the person's word and
    /// holds until Auto is chosen again). A side that is not said is Cursio's own look of it, so plain `auto` with no side said follows too,
    /// between Cursio's own two (fix157 t2: build104 left it as the system's look when Cursio opened, read once).
    pub fn follows_the_system(&self) -> bool {
        !self.appearance_chosen && self.config.theme == ThemeChoice::Auto
    }

    /// The system is `system` now (it turned, or the pair in the file was edited): a window that follows it wears the look of that
    /// side; any other window is left as it is. Nothing is written, the file says `auto` and goes on saying it. Whether the look changed.
    pub fn follow_system(&mut self, system: Appearance, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.follows_the_system() {
            return false;
        }
        let scheme = self.config.theme_pair().scheme(system);
        // A look that the picker only tries on is not the look the window is in, even when it is the very look of this side: Escape would put back the look of the side that was left.
        if self.theme.scheme == scheme.id && !self.look.trying_on() {
            self.look.remember(scheme);
            return false;
        }
        // A look that the picker was trying on is not put back over this one.
        self.look.settle();
        self.set_scheme(scheme, window, cx);
        self.look.remember(scheme);
        true
    }
}
