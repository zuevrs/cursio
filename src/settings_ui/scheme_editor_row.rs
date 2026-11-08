//! The row `Scheme editor` of the Appearance page (`build185_rex_theme_editor`, e1): two buttons that put the settings away and open the sheet that edits
//! the colours of the scheme in use (`theme_editor_ui.rs`). `Edit this scheme...` changes the scheme where it stands when it is the person's own, and
//! starts a copy of it when it is a built-in one, which no press changes; `New scheme...` always starts a copy. The row stands at the end of the page,
//! in the group of the actions after the import, so that no row a script clicks without scrolling in a window 700 high has moved.

use super::*;

/// What the row says under its title.
pub(super) const ABOUT: &str = "Change the colours of the scheme in use, or start one of your own from it";

/// What the search finds the row by, besides its title: the colours it edits, the words of a person who wants their own scheme, and the two buttons.
pub(super) const WORDS: &str = "colour color scheme theme editor edit new make create custom own your hex palette background text accent cursor selection swatch \
    live preview revert save copy";

impl SettingsView {
    /// The row: `Edit this scheme...` (`edit-scheme`) and `New scheme...` (`new-scheme`), each asking the window for the sheet.
    pub(super) fn scheme_editor_item(&self, cx: &mut Context<Self>) -> Item {
        let buttons = div().flex().items_center().gap(px(controls::SM)).children(
            [("edit-scheme", "Edit this scheme\u{2026}", false), ("new-scheme", "New scheme\u{2026}", true)].map(|(name, label, new)| {
                named(
                    widgets::button(name, label, Kind::Secondary, self.theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::EditLook { new }))),
                    move || name.to_string(),
                )
            }),
        );
        self.row("Scheme editor", ABOUT, WORDS, buttons)
    }
}
