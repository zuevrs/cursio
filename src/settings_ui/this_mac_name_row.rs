//! The row of the Computers page that names this Mac (`build132_rex_small_parity` t2, b649; the key `this_mac_name`): a field with `Use` and `Reset` inside it, and one
//! line that says what the list of tabs and this page call it now. Empty is `This Mac`, as it always was. What is typed is written as it is, trimmed
//! (`Pick::ThisMacName`); how it is shown (on one line, cut at `sidebar::THIS_MAC_NAME_MOST` letters) is `sidebar::this_mac_label`'s, where it is shown.

use super::*;

/// What the search of Settings is matched against for the row, beside its title.
pub(super) const THIS_MAC_NAME_WORDS: &str = "name this mac computer called rename label heading tab list laptop studio desktop mini hostname";

impl SettingsView {
    /// The row: its name, what this Mac is called now as the one line under it, and the field with `Reset` and `Use` inside it.
    pub(super) fn this_mac_name_row(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let live = self.typed_differs(&self.this_mac_name, &self.config.this_mac_name, cx);
        let acts = vec![
            self.form_act("this-mac-name-clear", tr!("Reset"), form::Act::Reset, false, Self::clear_this_mac_name, cx),
            self.form_act("this-mac-name-use", tr!("Use"), form::Act::Use, live, Self::use_this_mac_name, cx),
        ];
        let well = self.form_well("this-mac-name-field", &self.this_mac_name, false, acts, window, cx);
        self.field_row(page_words::name_this_computer(), Some((self.this_mac_name_words(), self.theme.text_dim)), THIS_MAC_NAME_WORDS, well)
    }

    /// What this Mac is called now, as the list of tabs and the line of this page show it: the name that the file gives (`This Mac` while it gives none).
    pub(super) fn this_mac_shown(&self) -> String {
        crate::sidebar::this_mac_label(&self.config.this_mac_name)
    }

    /// What this Mac is called now, in one line under the field.
    pub(super) fn this_mac_name_words(&self) -> String {
        if self.config.this_mac_name.trim().is_empty() {
            return page_words::this_computer_has_no_name().to_string();
        }
        tr_f!("It is called {}.", self.this_mac_shown())
    }

    /// What was typed is the name of this Mac.
    pub(super) fn use_this_mac_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.this_mac_name.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::ThisMacName(typed), cx);
    }

    /// Back to `This Mac`.
    pub(super) fn clear_this_mac_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.this_mac_name.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::ThisMacName(String::new()), cx);
    }

    /// Types into the field of the name, in place of what was there. Only the window tests type into it: no script step names this field, so
    /// it is not built into the app (a method nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_this_mac_name(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.this_mac_name.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
