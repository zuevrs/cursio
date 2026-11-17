//! Whether a window sees through, and what it is drawn in where it does not: the one rule (his A979b of 2026-11-17: on Windows «у рейла бокового какие-то полупрозрачные фоны»).
//!
//! The Glass look gives its fills an alpha (`Theme::glassy`, `GlassFills`), and the Classic look gives the pane's card a part of its colour (`Theme::card`), so that what lies behind the
//! window shows through them: the system's glass on a Mac, the acrylic that Windows draws for the Glass look (`backdrop`). Where nothing is behind the window the same fills show the bare
//! desktop, and where Mica is behind it they show a grey that moves with the wallpaper: the side list that paints nothing of its own was the desktop's colour, and a card a part of it.
//! Whether a window of Windows sees through is asked HERE (`sees_through`) and nowhere else, and what is drawn where it does not is the scheme's own solid colours, the Classic look's
//! tokens (`bare`): the ground that `caption::under` lays under the window is the one, and the windows of the rail are drawn in the other (`for_the_rail`), since they are popups that the
//! program gives no material (`panel`) and so have nothing behind them on Windows, whatever look the main window wears. A Mac is not asked: its glass is the system's, and its pictures
//! and its pins are what they were. The numbers of the Glass itself are in `glass_style`.

use crate::backdrop::Backdrop;
use crate::theme::{Theme, schemes};

#[cfg(test)]
mod rule_tests;

/// Whether a window of Windows that wears `theme`, with `behind` drawn behind it by the system (`backdrop`), lets what is behind it show through what it paints.
///
/// Only the Glass look does, on the acrylic that is made for it: its fills have an alpha so that the blur shows, and a person asked for that. The Classic look never does, Mica
/// included: Mica is the plan's material for Classic on Windows 11 (`backdrop::windows_backdrop`), and what it showed through the list, the strip and the gaps was the «полупрозрачные фоны»
/// of the person who wears the window, so Classic lays its own solid ground over it (`caption::under`). Nothing behind the window is nothing to see through. A material that the environment
/// forces (`CURSIO_BACKDROP`, which is for looking at what each one does to the window) is seen whatever the look.
pub fn sees_through(theme: &Theme, behind: Backdrop) -> bool {
    rule(theme, behind, crate::backdrop::forced().is_some())
}

/// `sees_through` with the environment's word (`forced`) as an argument, so that the rule is read without asking the environment.
fn rule(theme: &Theme, behind: Backdrop, forced: bool) -> bool {
    match behind {
        Backdrop::Solid => false,
        Backdrop::Acrylic => theme.glass || forced,
        Backdrop::Mica => forced,
    }
}

/// The look as a window with nothing behind it wears it: the scheme's own solid colours, the tokens of the Classic look. A theme that is that already is given back as it is. The
/// terminal's palette is the window's (it may have the colours 16 to 255 made from the scheme) and stays; everything else is made from the scheme as `Theme::from_scheme` makes it,
/// without the alphas that the glass asks of the fills (`glassy`) and without the grey that Mica is read on (`on`).
pub fn bare(theme: Theme) -> Theme {
    if !theme.glass && theme.backdrop == Backdrop::Solid {
        return theme;
    }
    let scheme = schemes::find(theme.scheme).unwrap_or_else(|| schemes::default_for(theme.appearance));
    Theme { term: theme.term, ..Theme::from_scheme(scheme) }
}

/// What a window is drawn in, over `behind`: the theme as it is where the window sees through, and the scheme's solid colours (`bare`) where it does not.
pub fn dressed(theme: Theme, behind: Backdrop) -> Theme {
    if sees_through(&theme, behind) { theme } else { bare(theme) }
}

/// What the windows of the rail are drawn in, in a program that is `windows` or is not. On Windows they are popups with no material behind them, so they have nothing to see through
/// whatever look the main window wears, and the plate, the tiles, the card and the bubble are in the scheme's solid colours. On a Mac they are in the theme of the window, as they were:
/// the rail's own tones are solid there (`rail::plate`) and its pictures do not move.
pub fn for_the_rail(theme: Theme, windows: bool) -> Theme {
    if windows { dressed(theme, Backdrop::Solid) } else { theme }
}
