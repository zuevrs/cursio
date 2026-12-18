//! The General page of the settings (`build242_settings_names_icons_general`, item 3): what Cursio does when the Mac starts it and what a new tab is.
//!
//! It is the first page of the list and the one that the settings open on. Its four rows stood at the end of Appearance, under `Startup` and among the
//! rows about the list of the tabs, and a person who looked for them by what they do (open at login, keep the Mac awake, the icon in the menu bar, what
//! ⌘T opens) did not look on the page of how Cursio looks. Nothing is new here: the rows, their words, their probe names and the keys they write are
//! the ones they were, and the search finds them by the same words. (Except the row of the icon, which is `Show app icon` on a Mac since b3176: a choice of three words in place of a switch.)

use super::*;

/// The line under `Show app icon`: what the third word does, which the other two do not say.
pub(super) const APP_ICON_ABOUT: &str = tr_const!("Menu bar only hides the Dock icon while the window is closed");
/// The line under `Use trackpad gestures` (b3489): what the one switch holds.
pub(super) const GESTURES_ABOUT: &str = tr_const!("Pinch to zoom a pane, swipe to hide the tab list");
/// What finds the row `Use trackpad gestures`, beside its title.
pub(super) const GESTURES_WORDS: &str = "trackpad gestures pinch zoom swipe sidebar tab list touchpad two fingers";
/// The line under `Show window on launch` (b3493): what off does, and what brings the window back. One short line, so that it stays on one in a language with longer words.
pub(super) const LAUNCH_ABOUT: &str = tr_const!("Off starts without a window; the icon or shortcut opens it");
/// What finds the row `Show window on launch`, beside its title.
pub(super) const LAUNCH_WORDS: &str = "show window on launch startup start open background hidden hide no window quiet login";

/// What finds the row `Show app icon`, beside its title. `tray` and `status` are what the row was found by when it was the switch of the menu bar icon.
pub(super) const APP_ICON_WORDS: &str = "show app icon dock menu bar tray status hide hidden only both background accessory";
/// Whether the row `Menu bar click` (the Keyboard page) is for this window: only where there is an icon in the menu bar to click. `Show app icon: Dock only` takes that icon away
/// (`ShowAppIcon::DockOnly`), so a choice on the row could never do anything: it is not drawn there, not found by the search and has no door. The page, the table of the search and the doors ask this
/// one answer.
pub(super) fn menu_bar_click_applies(config: &Config) -> bool {
    config.menubar.app_icon() != config::ShowAppIcon::DockOnly
}

/// The room the line under `Show app icon` needs before its three words may stand beside it: the line is 103 characters, which is two lines of the app in about 300 points. In the settings window as it
/// opens (a row's line of 540) the three words left it 164 and it was five lines; under the words, where the choice goes when it would leave them less (`Row::words_least`), it is two (his A1013d).
const APP_ICON_ROOM: f32 = 300.0;

/// The line under `App icon artwork` for an app that does not take the choice on its own file (`app_icon_art_about` says which): where the choice is seen and what the first word follows. The choice is the Dock
/// tile of the running app and nothing more there: the icon of the app's file stays the one it was built with, because a custom icon on the file of an app that is signed with a Developer ID breaks its
/// signature (`codesign --verify --strict`), so the line does not say that the choice stays. A Mac's row alone, as the Dock is (`mac_only::ABSENT`).
pub(super) const APP_ICON_ART_ABOUT: &str = tr_const!("Shown in the Dock while Cursio is open. Automatic follows the Mac's look");
/// The same line for an app that does take the choice on its own file (`dock_icon::on_the_bundle`): the picture stays in Finder and Launchpad and on a tile that is pinned to the Dock after Cursio is closed, so the
/// line does not say "while Cursio is open".
pub(super) const APP_ICON_ART_ABOUT_ON_FILE: &str = tr_const!("Shown in the Dock, Finder and Launchpad. Automatic follows the Mac's look");
/// What finds the row `App icon artwork`, beside its title.
pub(super) const APP_ICON_ART_WORDS: &str =
    "app icon artwork art picture logo image dock finder launchpad light dark appearance look automatic follow mac theme colourway colorway colour color ember moss slate orange red green grey gray blue creature mascot";

// Whether the choice of artwork stays on the app's own file. The Dock and the file of an app are the Mac's, and a page of Windows has no row for the artwork (`mac_only`), so there the line is never asked.
#[cfg(target_os = "macos")]
use crate::dock_icon::on_the_bundle;
#[cfg(not(target_os = "macos"))]
fn on_the_bundle() -> bool {
    false
}

/// The line under `App icon artwork` that is true of this copy of the app: the Dock alone for one that is signed with a Developer ID (and where the app's folder cannot take a picture), the Dock, Finder and
/// Launchpad for one that takes the picture on its own file. The row and the entry of its search both read this, so that a row is not found by one line and shown with another.
pub(super) fn app_icon_art_about() -> &'static str {
    if on_the_bundle() { tr!(APP_ICON_ART_ABOUT_ON_FILE) } else { tr!(APP_ICON_ART_ABOUT) }
}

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

/// The line under `Add another agent`, the row that opens the first steps again (`welcome_ui`): what the three steps are. Nothing is changed until the last of them is confirmed, and the review says so.
pub(super) const SETUP_ABOUT: &str = tr_const!("Start with an agent and a project folder.");
/// What finds the row `Add another agent`, beside its title.
pub(super) const SETUP_WORDS: &str = "set up setup first steps welcome wizard onboarding start another agent project folder choose pick open again reopen first run";
/// The line under `When Cursio opens`, the row beside the one above in `More`: what the next start brings back. The tabs and panes come back whatever is set (`Workspace::restore`); an agent that was running in one starts again in its
/// session only where `Resume agents` is on (`Config::resume_agents`, and only when the session server is a new one), and `Window on launch` only shows or hides the window.
pub(super) const COMES_BACK_ABOUT: &str = tr_const!("Tabs and panes come back. Agents start again in their sessions only with Resume agents on.");

/// The name of the fold of General (`settings-advanced-general-more`): the rows that a person sets once and does not come back to (the trackpad and the artwork of the icon).
pub(super) const MORE_ID: &str = "general-more";
/// The name of the fold of the questions that a press asks first and of the mask for a screen share (`settings-advanced-general-privacy`).
pub(super) const PRIVACY_ID: &str = "general-privacy";
/// What the line of that fold is called, with the number of its rows after it.
const PRIVACY_TITLE: &str = tr_const!("Confirmations & privacy");
/// The words over the groups, in the order the page reads them: what Cursio does when the Mac starts it (and keeps the Mac awake), whether its window shows then, what a new tab is, and the
/// words and the icon of the app. A group has one thing to say, so a person who looks for the start does not read about the language on the way.
pub(super) const STARTUP_HEAD: &str = tr_const!("Startup");
const WINDOW_HEAD: &str = tr_const!("Window");
const TAB_HEAD: &str = tr_const!("New tab");
const LOOK_HEAD: &str = tr_const!("Language & icon");

impl SettingsView {
    /// The rows of General, in the order they are read: the one line that says how Cursio stands and opens the Updates page (`updates_pointer`), then a group for each thing that a person looks
    /// for: `Startup` (the login item and the sleep of the Mac), `Window` (whether the window is shown when Cursio starts, a Mac's own), `New tab` and `Language & icon`. Behind folds stand
    /// what is asked first and the mask for a screen share (`Confirmations & privacy`, `ask_first.rs`) and what is set once, the trackpad and the artwork of the icon (`More`).
    ///
    /// The page holds the seven rows that the calm shape allows before a fold, on a Mac, so the action that opens the first steps again (it belongs to the first steps, `welcome_ui.rs`) and the
    /// line that says what the next start brings back stand in `More`, with the rows that a person comes back to seldom.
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
        // Rex Beta's page opens with its app card; ours is one line that says how Cursio stands and opens the Updates page, where every update is (`updates_page.rs`). The rows that follow its
        // heading are the page's own.
        let mut items = vec![self.updates_pointer(cx)];
        // The lines that say something the name cannot (what the login item waits for, what `Off` does, the key of the other kind of tab, when a language is seen) are drawn;
        // the line of the sleep of the Mac stays a tip, since its two words say it, and so does the line of the icon on a Mac: three words are as wide as the row lets them be, and a line cut
        // in the middle of a word was worse than none (on a PC the row is a switch, and its line says why the window may close while the program stays).
        items.push(Item::Heading(tr!(STARTUP_HEAD)));
        items.extend(calm::drawn(vec![self.login_item_item(cx)]));
        items.extend(self.keep_awake_items(keep_awake));
        // Whether the window shows when Cursio starts is a Mac's own (`mac_only::ABSENT`: a PC always shows it), so on a PC the group is not drawn, and no word stands over nothing.
        let windows = mac_only::hides_rows();
        if !windows {
            items.push(Item::Heading(tr!(WINDOW_HEAD)));
            items.extend(calm::drawn(vec![self.row(tr!("Window on launch"), tr!(LAUNCH_ABOUT), LAUNCH_WORDS, launch)]));
        }
        items.push(Item::Heading(tr!(TAB_HEAD)));
        items.extend(calm::drawn(vec![self.new_tab_item(cx)]));
        items.push(Item::Heading(tr!(LOOK_HEAD)));
        items.extend(calm::drawn(vec![self.row(tr!(page_words::LANGUAGE), tr!(page_words::LANGUAGE_ABOUT), page_words::LANGUAGE_WORDS, language)]));
        let icon = vec![self.app_icon_item(cx)];
        items.extend(if mac_only::windows_here() { calm::drawn(icon) } else { calm::calmed_all(icon) });
        // What asks first (`ask_first.rs`: what takes something away asks first, where the person wants it to) and the mask for a screen share (`hide_private`, off until the file says
        // otherwise) are behind a fold of their own: a person who looks for the start does not read them. The questions come first and the mask last, as the line of the fold names them.
        let mut sure = self.ask_first_rows(cx);
        sure.push(self.row(tr!("Hide private info"), tr!(HIDE_PRIVATE_ABOUT), HIDE_PRIVATE_WORDS, self.switch("hide-private", config.hide_private, Pick::HidePrivate, cx)));
        items.push(self.calm_fold(calm::MoreFold { id: PRIVACY_ID }, PRIVACY_TITLE, calm::drawn(sure), cx));
        // What is set once and seldom is behind `More`. The artwork of the icon is the Dock's, so a PC has no row for it, and the number on the fold counts what is there.
        let mut more = vec![self.row(tr!("Trackpad gestures"), tr!(GESTURES_ABOUT), GESTURES_WORDS, gestures)];
        if !windows {
            more.push(self.app_icon_art_item(cx));
        }
        // The first steps again: the one action that belongs to them, and the line that says what the next start brings back, with the way to the switch that decides it.
        more.push(self.setup_item(cx));
        // The settings that may go to another computer, or come from one: saved to a file and read from one, with what would change shown before anything is.
        more.push(self.transfer_item(cx));
        more.extend(self.comes_back_pointer(cx));
        items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, calm::drawn(more), cx));
        items
    }

    /// The one row that opens the first steps again (`SettingsEvent::OpenSetup`). Pressing it opens nothing but the card: it changes no setting, closes no pane and starts no agent.
    fn setup_item(&self, cx: &mut Context<Self>) -> Item {
        self.row(
            tr!("Add another agent"),
            tr!(SETUP_ABOUT),
            SETUP_WORDS,
            named(
                widgets::button("general-open-setup", tr!("Open setup"), Kind::Secondary, self.theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenSetup))),
                || "general-open-setup".to_string(),
            ),
        )
    }

    /// The line that says what the next start brings back, and a button to the existing switch `Resume agents` that decides whether the agents do. It is a pointer and not a switch of its own: the
    /// setting is found, and changed, where it is.
    fn comes_back_pointer(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let open = named(
            widgets::button("general-open-resume", tr!(catalogue_page::more::RESUME_AGENTS), Kind::Quiet, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.show_row(Page::Agents, tr!(catalogue_page::more::RESUME_AGENTS), window, cx))),
            || "general-open-resume".to_string(),
        );
        let told = Some((SharedString::from(tr!(COMES_BACK_ABOUT)), self.theme.text_dim));
        calm::drawn(vec![self.row_told(tr!("When Cursio opens"), told, "", open)])
            .into_iter()
            .map(|item| match item {
                Item::Row(row) => Item::Pointer(row),
                other => other,
            })
            .collect()
    }

    /// The row of the sleep of the Mac. Its two words say what it does, and the line of what it holds is a tip. While the hold is let go of a Mac that is nearly out of charge or critically hot
    /// (`this_computer::power`), that line is drawn in its place: it says why, which no word of the choice can, and it is gone with the reason.
    fn keep_awake_items(&self, control: impl IntoElement + 'static) -> Vec<Item> {
        let letting_go = self.config.keep_awake.while_working().then(crate::this_computer::power::letting_go).flatten();
        match letting_go {
            Some(why) => calm::drawn(vec![self.row_told(page_words::keep_awake(), Some((SharedString::from(why.words()), self.theme.warn)), page_words::KEEP_AWAKE_WORDS, control)]),
            None => calm::calmed_all(vec![self.row(page_words::keep_awake(), page_words::keep_awake_about(), page_words::KEEP_AWAKE_WORDS, control)]),
        }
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
        // Three tiles, each the picture of its artwork with its name under it, the one in use raised (`presets.rs`), as the cards of the theme are. The tiles are wider than the words they would
        // leave a wide row, so they go under the words and the line of the hint is whole.
        words_room(self.row_tall(tr!("App icon artwork"), app_icon_art_about(), APP_ICON_ART_WORDS, self.app_icon_presets(cx)), APP_ICON_ROOM)
    }
}

/// What the row `Hide private info` says under its title: what stands where emails and custom model names were.
pub(super) const HIDE_PRIVATE_ABOUT: &str = tr_const!("Masks emails and custom model names while you share the screen");

/// The words that find the row besides its title.
pub(super) const HIDE_PRIVATE_WORDS: &str =
    "hide private privacy emails email addresses custom model names models screen share sharing screenshare record recording stream streaming demo presentation mask secret hide-private";
