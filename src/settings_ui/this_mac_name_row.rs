//! The block of the Computers page that names this Mac (`build132_rex_small_parity` t2, b649; the key `this_mac_name`): a field, `Use`, `Reset`, and one
//! line that says what the list of tabs and this page call it now. Empty is `This Mac`, as it always was. What is typed is written as it is, trimmed
//! (`Pick::ThisMacName`); how it is shown (on one line, cut at `sidebar::THIS_MAC_NAME_MOST` letters) is `sidebar::this_mac_label`'s, where it is shown.

use super::*;

/// What the search of Settings is matched against for the block, beside its title.
pub(super) const THIS_MAC_NAME_WORDS: &str = "name this mac computer called rename label heading tab list laptop studio desktop mini hostname";

impl SettingsView {
    /// The block: its title, the field with its two buttons, and the line under them.
    pub(super) fn this_mac_name_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let field = self.text_box("this-mac-name-field", &self.this_mac_name, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(page_words::name_this_computer(), tr!("What this computer is called in the list of tabs and on this page")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("this-mac-name-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_this_mac_name(window, cx))),
                        || "this-mac-name-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("this-mac-name-clear", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_this_mac_name(window, cx))),
                        || "this-mac-name-clear".to_string(),
                    )),
            )
            .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(self.this_mac_name_words())))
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
