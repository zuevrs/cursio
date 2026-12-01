//! The row `Scheme editor` of the Appearance page (`build185_rex_theme_editor`, e1): one button that puts the settings away and opens the sheet that edits
//! the colours of the scheme in use (`theme_editor_ui.rs`). `Edit...` changes the scheme where it stands when it is the person's own, and
//! starts a copy of it when it is a built-in one, which no press changes. The row stood with a second button, `New scheme...`, beside the `+ New` over each strip of
//! looks: two doors to one sheet (his A1163d). The one door for a new scheme is `+ New`, which starts from Cursio's own look of that mode, and the row's sentence says so.
//! The row stands in the card `Window style`, right after `Buttons` (two buttons that open their lists over the window the same way) and before the import, so that
//! no row a script clicks without scrolling in a window 700 high has moved, and no card of the page is a card with no head but the import's (`LATER_CARDS`).
//! The sheet that opens wears the long words in its head (`Edit this scheme`, `New scheme`).

use super::*;

/// What the row says under its title.
pub(super) const ABOUT: &str = tr_const!("The colours of the scheme in use; a new scheme starts with + New below");

/// What the search finds the row by, besides its title: the colours it edits, the words of a person who wants their own scheme, and the button.
pub(super) const WORDS: &str = "colour color scheme theme editor edit new make create custom own your hex palette background text accent cursor selection swatch \
    live preview revert save copy";

impl SettingsView {
    /// The row: `Edit...` (`edit-scheme`), asking the window for the sheet on the scheme in use.
    pub(super) fn scheme_editor_item(&self, cx: &mut Context<Self>) -> Item {
        let edit = named(
            widgets::button("edit-scheme", tr!("Edit\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::EditLook { new: false }))),
            || "edit-scheme".to_string(),
        );
        self.row(tr!("Scheme editor"), tr!(ABOUT), WORDS, edit)
    }
}
