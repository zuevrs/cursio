//! The row `Scheme editor` of the Appearance page (`build185_rex_theme_editor`, e1): two buttons that put the settings away and open the sheet that edits
//! the colours of the scheme in use (`theme_editor_ui.rs`). `Edit...` changes the scheme where it stands when it is the person's own, and
//! starts a copy of it when it is a built-in one, which no press changes; `New scheme...` always starts a copy. The row stands in the card `Window style`,
//! right after `Buttons` (two buttons that open their lists over the window the same way) and before the import, so that no row a script clicks without
//! scrolling in a window 700 high has moved, and no card of the page is a card with no head but the import's (`LATER_CARDS`).
//!
//! The labels are short because no control at the right of a title is wider than 260 points (`row_kit`, build169): the pair that this row began with,
//! `Edit this scheme...` and `New scheme...`, was 300. The sheet that opens still wears the long words in its head (`Edit this scheme`, `New scheme`).

use super::*;

/// What the row says under its title.
pub(super) const ABOUT: &str = tr_const!("Change the colours of the scheme in use, or start one of your own from it");

/// What the search finds the row by, besides its title: the colours it edits, the words of a person who wants their own scheme, and the two buttons.
pub(super) const WORDS: &str = "colour color scheme theme editor edit new make create custom own your hex palette background text accent cursor selection swatch \
    live preview revert save copy";

impl SettingsView {
    /// The row: `Edit...` (`edit-scheme`) and `New scheme...` (`new-scheme`), each asking the window for the sheet.
    pub(super) fn scheme_editor_item(&self, cx: &mut Context<Self>) -> Item {
        let buttons = div().flex().items_center().gap(px(controls::SM)).children(
            [("edit-scheme", tr!("Edit\u{2026}"), false), ("new-scheme", tr!("New scheme\u{2026}"), true)].map(|(name, label, new)| {
                named(
                    widgets::button(name, label, Kind::Secondary, self.theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::EditLook { new }))),
                    move || name.to_string(),
                )
            }),
        );
        self.row(tr!("Scheme editor"), tr!(ABOUT), WORDS, buttons)
    }
}
