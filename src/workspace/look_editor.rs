//! The window as the editor of a colour scheme sees it (`build185_rex_theme_editor`, e1): the window is the live preview, so the editor puts it in the
//! colours it is typing and, when it is closed, puts it back. It goes the way the picker of schemes goes (`look.rs`): the scheme that was worn is
//! kept for the first colour that is tried (`Look::try_on`), nothing is written while it tries, and what `kept_scheme` says, which is what a save of
//! the config would write, stays the scheme that was worn. The colours it tries are in no list of looks and have no id of a look, so what the picker's
//! `put_back` would find by the id is found here from the id that was kept.

use super::*;
use crate::theme::schemes;

impl Workspace {
    /// The look that is the window's own: the one it wears, or, while the picker or the editor is only trying colours on, the one it began with.
    /// The editor starts from this and never from what is on the window at the moment, which can be a colour typed a keystroke ago.
    pub(crate) fn kept_look(&self) -> Scheme {
        schemes::find(self.kept_scheme()).copied().unwrap_or_else(|| *schemes::default_for(self.theme.appearance))
    }

    /// The editor asks the window to wear these colours. Nothing is written, and the first time the look that was worn is kept for the way back. The colours are kept as well, so that
    /// a window that is dressed again while they are on it (the settings were taken up, the system's transparency changed) is dressed in them and not in Cursio's own look.
    pub(crate) fn try_colours(&mut self, scheme: &Scheme, window: &mut Window, cx: &mut Context<Self>) {
        self.look.try_colours_on(self.theme.scheme, scheme);
        self.look.hold_library(cx.entity_id(), &self.theme, cx);
        self.set_scheme(scheme, window, cx);
    }

    /// The editor was closed without keeping its colours: the window goes back to the look it began with. Where that look is gone (its file was taken
    /// away while the editor was open) it goes to Cursio's own look of the system's family, as a window does when the look it wears is taken away
    /// (`relook`), and not to colours that nobody chose. Nothing when no colour was tried.
    pub(crate) fn put_colours_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(began) = self.look.began_with() else { return };
        self.look.settle();
        self.return_library(cx);
        let back = schemes::find(began).unwrap_or_else(|| schemes::default_for(super::theme_pair::system_appearance(cx)));
        self.set_scheme(back, window, cx);
    }

    /// The sheet wrote a look and it is kept. A window that follows the system keeps it for the side of its own kind (`keep_pair_side`), is put back in the look it wore, and goes on
    /// following the system: saving a look does not take the window off Auto. Any other window wears the look and keeps it as its own (`keep_scheme`). A look that is gone by now puts the
    /// window back.
    pub(crate) fn keep_saved_look(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scheme) = schemes::find(id) else {
            self.put_colours_back(window, cx);
            return;
        };
        if self.follows_the_system() {
            self.put_colours_back(window, cx);
            self.keep_pair_side(scheme.family, scheme.id, cx);
        } else {
            self.keep_scheme(scheme.id, window, cx);
        }
    }
}
