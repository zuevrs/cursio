//! What a look is, said as values, for the tests that follow it from one window to another: what a window draws with by where it is drawn (the Terminal, the code, the chrome), and what the component
//! library of the process paints with (the ground of a menu and its words, the selection and the caret of a field, the colours of a warning, a failure and a success). Two moments or two windows are compared
//! with `==`, so that a test names no colour and pins no look.

use crate::theme::Theme;
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::{Hsla, TestAppContext};

/// What a window draws with, by where it is drawn.
#[derive(Debug, PartialEq)]
pub struct Surfaces {
    /// The Terminal: the ground, the text, the cursor, the letter under it and the sixteen colours of a pane.
    pub terminal: (Rgb, Rgb, Rgb, Rgb, [Rgb; 16]),
    /// The code that a Thread's blocks and a file's view are written in, on a pane.
    pub code: crate::highlight::Palette,
    /// The chrome: what the words and the cards stand on, and the words: ground, pane, well, card, text, quiet text, accent, what floats.
    pub chrome: [Hsla; 8],
}

/// What `theme` draws the Terminal, the code and the chrome with.
pub fn surfaces(theme: &Theme) -> Surfaces {
    let term = &theme.term;
    Surfaces {
        terminal: (term.bg, term.fg, term.cursor, term.cursor_text, term.ansi),
        code: crate::highlight::palette_on(theme, theme.raised),
        chrome: [theme.ground, theme.raised, theme.sunken, theme.card, theme.text, theme.text_dim, theme.accent, theme.overlay],
    }
}

/// What the component library of the process paints with, as far as it is looked at: the ground of a menu and its words, the selection and the caret of a field, and the colours of a warning, a failure and a
/// success.
#[derive(Debug, PartialEq)]
pub struct Library {
    pub dark: bool,
    pub menu: (Hsla, Hsla),
    pub field: (Hsla, Hsla),
    pub marks: (Hsla, Hsla, Hsla),
}

/// What the library paints with now.
pub fn library(cx: &mut TestAppContext) -> Library {
    cx.read(|cx| {
        let library = gpui_kit::component::Theme::global(cx);
        Library {
            dark: library.is_dark(),
            menu: (library.popover, library.popover_foreground),
            field: (library.selection, library.caret),
            marks: (library.warning, library.danger, library.success),
        }
    })
}

/// What the library paints with when `theme` is the window's, which is said by painting it and putting back what was there: the test names no colour of its own, and the library is as it was after.
pub fn library_of(cx: &mut TestAppContext, theme: &Theme) -> Library {
    let was = cx.read(|cx| gpui_kit::component::Theme::global(cx).clone());
    cx.update(|cx| crate::theme::apply_component_theme(theme, cx));
    let said = library(cx);
    cx.update(|cx| cx.set_global(was));
    said
}

/// The library is painted with `theme`, as a window that is dressed in it does (`Workspace::set_scheme`), for a test that begins from a library that a window has dressed.
pub fn paint_library(cx: &mut TestAppContext, theme: &Theme) {
    cx.update(|cx| crate::theme::apply_component_theme(theme, cx));
}
