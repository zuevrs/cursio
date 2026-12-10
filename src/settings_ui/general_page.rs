//! The General page of the settings (`build242_settings_names_icons_general`, item 3): what Cursio does when the Mac starts it and what a new tab is.
//!
//! It is the first page of the list and the one that the settings open on. Its four rows stood at the end of Appearance, under `Startup` and among the
//! rows about the list of the tabs, and a person who looked for them by what they do (open at login, keep the Mac awake, the icon in the menu bar, what
//! ⌘T opens) did not look on the page of how Cursio looks. Nothing is new here: the rows, their words, their probe names and the keys they write are
//! the ones they were, and the search finds them by the same words. (Except the row of the icon, which is `Show app icon` on a Mac since b3176: a choice of three words in place of a switch.)

use super::*;

/// The line under `Show app icon`: what the third word does, which the other two do not say.
pub(super) const APP_ICON_ABOUT: &str = tr_const!("Menu bar only takes the Dock icon away while the window is closed; Cursio is then found in the menu bar");
/// The line under `Use trackpad gestures` (b3489): what the one switch holds.
pub(super) const GESTURES_ABOUT: &str = tr_const!("Pinch to zoom a pane, swipe to put the tab list away");
/// What finds the row `Use trackpad gestures`, beside its title.
pub(super) const GESTURES_WORDS: &str = "trackpad gestures pinch zoom swipe sidebar tab list touchpad two fingers";
/// The line under `Show window on launch` (b3493): what off does, and what brings the window back.
pub(super) const LAUNCH_ABOUT: &str = tr_const!("Off starts Cursio in the background; its icon or its shortcut brings the window");
/// What finds the row `Show window on launch`, beside its title.
pub(super) const LAUNCH_WORDS: &str = "show window on launch startup start open background hidden hide no window quiet login";

/// What finds the row `Show app icon`, beside its title. `tray` and `status` are what the row was found by when it was the switch of the menu bar icon.
pub(super) const APP_ICON_WORDS: &str = "show app icon dock menu bar tray status hide hidden only both background accessory";
/// Whether the row `Click on the menu bar icon` (the Keyboard page) is for this window: only where there is an icon in the menu bar to click. `Show app icon: Dock only` takes that icon away
/// (`ShowAppIcon::DockOnly`), so a choice on the row could never do anything: it is not drawn there, not found by the search and has no door. The page, the table of the search and the doors ask this
/// one answer.
pub(super) fn menu_bar_click_applies(config: &Config) -> bool {
    config.menubar.app_icon() != config::ShowAppIcon::DockOnly
}

/// The room the line under `Show app icon` needs before its three words may stand beside it: the line is 103 characters, which is two lines of the app in about 300 points. In the settings window as it
/// opens (a row's line of 540) the three words left it 164 and it was five lines; under the words, where the choice goes when it would leave them less (`Row::words_least`), it is two (his A1013d).
const APP_ICON_ROOM: f32 = 300.0;

/// The line under `App icon artwork`: where the choice is seen and what the first word follows. The choice is the Dock tile of the running app and nothing more: the icon of the app's file stays
/// the one it was built with, because a custom icon on the bundle breaks its signature (`codesign --verify --strict`), so the line does not say that the choice stays. A Mac's row alone, as the Dock is
/// (`mac_only::ABSENT`).
pub(super) const APP_ICON_ART_ABOUT: &str = tr_const!("Shown in the Dock while Cursio is open. Automatic follows the Mac's look");
/// What finds the row `App icon artwork`, beside its title.
pub(super) const APP_ICON_ART_WORDS: &str =
    "app icon artwork art picture logo image dock light dark appearance look automatic follow mac theme colourway colorway colour color ember moss slate orange red green grey gray blue creature mascot";

/// The title, the line under it and the words that find the row of Cursio's icon, in the words of the system the page is drawn for: a Mac has the Dock and the menu bar, so its
/// row is `Show app icon`; a PC has the tray alone, so its row is the `Tray icon` that it has always been (`terminal_page::menu_bar_title`). The page and the index of its search both read
/// this, so that a row is not found by one line and shown with another.
pub(super) fn icon_row_words() -> (&'static str, &'static str, &'static str) {
    if mac_only::windows_here() {
        (terminal_page::menu_bar_title(), terminal_page::menu_bar_about(), terminal_page::menu_bar_words())
    } else {
        (tr!("Show app icon"), tr!(APP_ICON_ABOUT), APP_ICON_WORDS)
    }
}

impl SettingsView {
    /// The rows of General, in the order they are read: the one line that says how Cursio stands and opens the Updates page, then what a new tab is, the icon of the app and its artwork, the login
    /// item, whether the window is shown when Cursio starts, the sleep of the Mac, the trackpad and the language of the words.
    pub(super) fn general_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let keep_awake = self.segments(
            "keep-awake",
            &[(tr!("Off"), config::KeepAwake::Off), (tr!("While agents work"), config::KeepAwake::WhileWorking)],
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
        let gestures = self.switch("trackpad-gestures", config.trackpad_gestures, Pick::TrackpadGestures, cx);
        let launch = self.switch("show-window-on-launch", config.show_window_on_launch, Pick::ShowWindowOnLaunch, cx);
        // Rex Beta's page opens with its app card; ours is one line that says how Cursio stands and opens the Updates page, where every update is (`updates_page.rs`). The rows that follow its heading
        // are the page's own.
        let mut items = vec![self.updates_pointer(cx)];
        items.extend([
            Item::Heading(tr!("Startup")),
            self.new_tab_item(cx),
            self.app_icon_item(cx),
            self.app_icon_art_item(cx),
            self.login_item_item(cx),
            self.row(tr!("Show window on launch"), tr!(LAUNCH_ABOUT), LAUNCH_WORDS, launch),
            self.row(page_words::keep_awake(), page_words::keep_awake_about(), page_words::KEEP_AWAKE_WORDS, keep_awake),
            self.row(tr!("Use trackpad gestures"), tr!(GESTURES_ABOUT), GESTURES_WORDS, gestures),
            self.row(tr!(page_words::LANGUAGE), tr!(page_words::LANGUAGE_ABOUT), page_words::LANGUAGE_WORDS, language),
            // For a screen share (`hide_private`): the last row of the first card, after the language. A card is two to eight rows under a head (`settings_kit_rules::CARD_ROWS`), so the one row of
            // a card of its own is not a card; the card `Ask first` that follows holds what takes something away. Off until the file says otherwise.
            self.row(tr!("Hide emails and custom model names"), tr!(HIDE_PRIVATE_ABOUT), HIDE_PRIVATE_WORDS, self.switch("hide-private", config.hide_private, Pick::HidePrivate, cx)),
        ]);
        // The card after the four: what takes something away asks first, where the person wants it to (`ask_first.rs`).
        items.extend(self.ask_first_items(cx));
        items
    }

    /// Where Cursio's icon is. On a Mac a choice of three words, the Dock and the menu bar, the Dock alone, or the menu bar alone (b3176, his A1065a): the third takes the Dock icon away
    /// through the app's kind (`shell/app_icon.rs`), and the menu bar icon is then all that is left to find the app by. On a PC the row is the switch of the icon in the tray (`tray.rs`), which
    /// writes `[menubar] icon` as it always did, and on a PC it is also what lets the close button of the window leave the program running (`shell/place.rs`): the words of the row are the
    /// system's (`icon_row_words`).
    fn app_icon_item(&self, cx: &mut Context<Self>) -> Item {
        let (title, about, words) = icon_row_words();
        if mac_only::windows_here() {
            return self.row(title, about, words, self.switch("menubar-icon", self.config.menubar.icon, Pick::MenuBarIcon, cx));
        }
        let choice = self.segments(
            "app-icon",
            &[
                (tr!("Dock and menu bar"), config::ShowAppIcon::DockAndMenuBar),
                (tr!("Dock only"), config::ShowAppIcon::DockOnly),
                (tr!("Menu bar only"), config::ShowAppIcon::MenuBarOnly),
            ],
            self.config.menubar.app_icon(),
            Pick::AppIcon,
            cx,
        );
        words_room(self.row(title, about, words, choice), APP_ICON_ROOM)
    }
}

impl SettingsView {
    /// Which artwork the app's icon has in the Dock: the Mac's own look, the light one or the dark one (`app_icon_art`, `dock_icon.rs`). It stands right after the row of where the icon
    /// is. A Mac's alone, so a Windows page does not draw it (`mac_only::ABSENT`).
    fn app_icon_art_item(&self, cx: &mut Context<Self>) -> Item {
        // Three tiles, each the picture of its artwork with its name under it, the one in use raised (`presets.rs`), as the cards of the theme are.
        self.row_tall(tr!("App icon artwork"), tr!(APP_ICON_ART_ABOUT), APP_ICON_ART_WORDS, self.app_icon_presets(cx))
    }
}

/// What the row `Hide emails and custom model names` says under its title: what stands where they were.
pub(super) const HIDE_PRIVATE_ABOUT: &str = tr_const!("A mask stands in their place while you share your screen");

/// The words that find the row besides its title.
pub(super) const HIDE_PRIVATE_WORDS: &str =
    "hide private privacy emails email addresses custom model names models screen share sharing screenshare record recording stream streaming demo presentation mask secret hide-private";
