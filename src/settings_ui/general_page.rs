//! The General page of the settings (`build242_settings_names_icons_general`, item 3): what Cursio does when the Mac starts it and what a new tab is.
//!
//! It is the first page of the list and the one that the settings open on. Its four rows stood at the end of Appearance, under `Startup` and among the
//! rows about the list of the tabs, and a person who looked for them by what they do (open at login, keep the Mac awake, the icon in the menu bar, what
//! ⌘T opens) did not look on the page of how Cursio looks. Nothing is new here: the rows, their words, their probe names and the keys they write are
//! the ones they were, and the search finds them by the same words.

use super::*;

impl SettingsView {
    /// The rows of General, in the order they are read: what a new tab is, then the icon in the Mac's menu bar, the login item, the sleep of the Mac and the language of the words.
    pub(super) fn general_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let keep_awake = self.segments(
            "keep-awake",
            &[("Off", config::KeepAwake::Off), ("While agents work", config::KeepAwake::WhileWorking)],
            config.keep_awake,
            Pick::KeepAwake,
            cx,
        );
        // The words of the window, in a track of three: the two languages that the window has, each named in its own words (whatever the window speaks now), and the system's list. The
        // choice is written and read when Cursio opens (`i18n.rs`), and the line under the row says so. `Automatic` says what it follows when it is rested on.
        let language = self.segments_tipped(
            "language",
            &[(tr!("English"), config::Language::En), (tr!("Русский"), config::Language::Ru), (tr!("Automatic"), config::Language::Auto)],
            config.language,
            Pick::Language,
            &[(2, tr!(page_words::LANGUAGE_AUTO_TIP))],
            cx,
        );
        vec![
            Item::Heading("Startup"),
            self.new_tab_item(cx),
            // The icon is the Mac's menu bar's, and the tray's on a PC (`tray.rs`): the same switch writes `[menubar] icon` on both, and on a PC it is also what lets the close button of
            // the window leave the program running (`shell/place.rs`). The row has been titled and told in the words of the system since `build300_win_long_tail_window_place`.
            self.row(
                terminal_page::menu_bar_title(),
                terminal_page::menu_bar_about(),
                terminal_page::menu_bar_words(),
                self.switch("menubar-icon", config.menubar.icon, Pick::MenuBarIcon, cx),
            ),
            self.login_item_item(cx),
            self.row(page_words::keep_awake(), page_words::keep_awake_about(), page_words::KEEP_AWAKE_WORDS, keep_awake),
            self.row(tr!(page_words::LANGUAGE), tr!(page_words::LANGUAGE_ABOUT), page_words::LANGUAGE_WORDS, language),
        ]
    }
}
