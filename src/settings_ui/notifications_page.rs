//! The Notifications page of the settings, in the calm shape (`calm.rs`): the card of what tells you (Banners, Dock badge, the volume of the sounds, a Focus, where the line of the window stands,
//! and a test), the grid of events with the ways each is told, and three folds that name what is behind them: the sound of each state, the rows about programs in a terminal, and the rows about
//! agents and their limits. Under a switch that is off nothing stands: the rows of the banners are left out while Banners is off (`calm::dependents`), and the grid has no column for a way that is off
//! (`notify_grid.rs`).

use super::*;

/// The three folds of the page, by the names that the scripts and the search know them by (`settings-advanced-ID`).
pub(super) const SOUNDS_ID: &str = "notifications-sounds";
pub(super) const TERMINAL_ID: &str = "notifications-terminal";
pub(super) const AGENTS_ID: &str = "notifications-agents";

/// What the lines of the folds say.
pub(super) const SOUNDS_TITLE: &str = tr_const!("Sounds");
pub(super) const TERMINAL_TITLE: &str = tr_const!("Terminal");
pub(super) const AGENTS_TITLE: &str = tr_const!("Agents");

/// The rows of this page whose names cannot say what each of their states does, so that the line under the name is drawn and not left as a tip: the two switches that master a column of the grid and
/// a Focus, a number of seconds that says neither what it times nor what happens at it, what a banner adds, and the two rows about a limit that name an event and not what follows it. The rows that
/// name what they do (`Bell flash`, `Buttons on banners`) keep their line as a tip. A test holds each name to a row (`window_tests/drawn_lines.rs`).
pub(super) const DRAWN_ROWS: [&str; 8] = [
    tr_const!("Banners"),
    tr_const!("Dock badge"),
    tr_const!("Mute in Focus"),
    tr_const!("Long commands"),
    tr_const!("Exit code banner"),
    tr_const!("Agent goes quiet"),
    tr_const!("Continue after reset"),
    page_words::LIMIT_NEAR,
];

impl SettingsView {
    /// The page, in the order it is read: the first card, the grid under its head, and the folds.
    pub(super) fn notification_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        use config::project::Key;
        // What the page shows of the five that a project may say: the project's own where `This project` is chosen.
        let view = self.shown();
        let told = &view.notifications;
        let notifications = self.switch("notifications", told.enabled, Pick::Notifications, cx);
        let dim = |words: &'static str| (!words.is_empty()).then(|| (SharedString::from(words), self.theme.text_dim));
        // How loud the tones of the grid's Sound column are (`notifications.sound_volume`): one volume for the window and not a key that a project may say, so no `differing`. It stands whether
        // the banners are on or not, since a tone is played with them off as well.
        let sound_volume = self.segments(
            "sound-volume",
            &[(tr!("Quiet"), config::SoundVolume::Quiet), (tr!("Normal"), config::SoundVolume::Normal), (tr!("Loud"), config::SoundVolume::Loud)],
            self.config.notifications.sound_volume,
            Pick::SoundVolume,
            cx,
        );
        // Where the line that says what the window just did stands over the panes (`notifications.position`): a small screen with the six places to press, in the order a person reads them
        // (`notify_grid::notice_places`). One place for the window and not a key that a project may say, so no `differing`.
        let notice_position = self.notice_places(self.config.notifications.position, cx);
        // The tone is the grid's Sound column, which has no master: its Focus row stands with the rows of the sound and not with the banners' rows. A Mac's own thing (`mac_only::ABSENT`).
        let focus = self.switch("told-focus-mute", told.focus_mute, Pick::NotifyFocusMute, cx);
        let mut rows = vec![
            self.differing(
                &view,
                Key::NotifyEnabled,
                self.row(tr!("Banners"), tr!("All banners at once, while you are elsewhere"), "notifications alerts banner", notifications),
                cx,
            ),
            // The number on the Dock icon is its own switch, the master of the Badge column of the grid (the asks that wait stand ticked there as they always counted): it does not depend on the
            // banners. Both rows work on every system: on Windows the number is laid over the button of the window on the taskbar (`os_taskbar`), so neither is a Mac's alone (`mac_only`).
            self.row_told(
                tr!("Dock badge"),
                dim(tr!(crate::os_words::system_words(tr_const!("The number on the Dock icon, for the states ticked under Badge")))),
                "badge dock icon count number red asks waiting not in front",
                self.switch("dock-badge", self.config.dock_badge(), Pick::DockBadge, cx),
            ),
            self.row(tr!("Sound volume"), notify_grid::sound_volume_about(), notify_grid::SOUND_VOLUME_WORDS, sound_volume),
            self.row(tr!("Mute in Focus"), tr!(page_words::FOCUS_MUTE_ABOUT), page_words::FOCUS_MUTE_WORDS, focus),
            self.row_tall(tr!("Notification position"), notify_grid::notice_position_about(), notify_grid::NOTICE_POSITION_WORDS, notice_position),
            // The button that tries the banner and the tone as they are set comes last, since it tries what the rows over it say.
            self.test_notification_row(cx),
        ];
        // Banners that macOS has refused: the switch says yes and nothing is shown, so the line that says why, and has the button to the pane where they are switched on, stands under it.
        rows.splice(1..1, self.banners_refused_row(cx));
        let mut items = calm::calmed_all(rows);
        // The grid of events and ways stands under the two switches that are the masters of its banner and badge columns.
        items.extend(self.notify_grid_items(told, cx));
        items.push(self.calm_fold(calm::MoreFold { id: SOUNDS_ID }, SOUNDS_TITLE, calm::calmed_all(self.tone_rows(cx)), cx));
        let programs = self.notification_program_rows(&view, cx);
        items.push(self.calm_fold(calm::MoreFold { id: TERMINAL_ID }, TERMINAL_TITLE, programs, cx));
        let agents = self.notification_agent_rows(&view, cx);
        items.push(self.calm_fold(calm::MoreFold { id: AGENTS_ID }, AGENTS_TITLE, agents, cx));
        calm::drawn_named(items, &DRAWN_ROWS)
    }

    /// The rows about what a program in a terminal does: its bell, its own messages, a command that ran long and how it ended. The flash of a pane when a program rings the bell stands beside the
    /// banner for the same bell (it was a row of the Terminal page, a page about panes); it needs no banner, so it is drawn while Banners are off too, where the others are not.
    fn notification_program_rows(&self, view: &config::project::View, cx: &mut Context<Self>) -> Vec<Item> {
        use config::project::Key;
        let told = &view.notifications;
        let visual_bell_switch = self.switch("visual-bell", self.config.terminal.visual_bell, Pick::VisualBell, cx);
        let visual_bell = self.row(tr!("Bell flash"), tr!(page_words::VISUAL_BELL_ABOUT), page_words::VISUAL_BELL_WORDS, visual_bell_switch);
        let on = told.enabled;
        let mut rows = calm::dependents(on, || {
            let told_bell = self.switch("told-bell", told.bell, Pick::NotifyBell, cx);
            vec![self.differing(view, Key::NotifyBell, self.row(tr!("Bell banner"), tr!("A program\u{2019}s bell, while you are elsewhere"), "beep sound", told_bell), cx)]
        });
        rows.push(visual_bell);
        rows.extend(calm::dependents(on, || {
            let told_programs = self.switch("told-programs", told.programs, Pick::NotifyPrograms, cx);
            let told_finished = self.stepper_walk(
                "told-finished",
                seconds_shown(told.finished_after),
                Some(Pick::NotifyFinished(told.finished_after)),
                shorter(told.finished_after).map(Pick::NotifyFinished),
                longer(told.finished_after).map(Pick::NotifyFinished),
                Some(number_drag::Walk::new(
                    told.finished_after as f64,
                    number_drag::Step::whole(QUIET_STEP as f64),
                    (QUIET_SECONDS.0 as f64, QUIET_SECONDS.1 as f64),
                    |seconds| Pick::NotifyFinished(seconds as u64),
                )),
                cx,
            );
            // How a command that ends is told is this page's: the time it has to run (above) and what the banner adds (here). The Terminal page points here, and has no control of its own for either.
            let told_how = self.switch("notify-commands", self.config.terminal.notify_commands, Pick::NotifyCommands, cx);
            vec![
                self.differing(
                    view,
                    Key::NotifyPrograms,
                    self.row(tr!("Messages from programs"), tr!("A program\u{2019}s own notifications, while you are elsewhere"), "osc escape sequence", told_programs),
                    cx,
                ),
                self.differing(
                    view,
                    Key::NotifyFinishedAfter,
                    self.row(tr!("Long commands"), tr!("Tells you if it ran this long"), "finished long running command", told_finished),
                    cx,
                ),
                self.row(
                    tr!("Exit code banner"),
                    tr!("Adds the exit code, in shells that say where commands are"),
                    "notify notification tell exit status code failed failure worked command banner shell marks terminal background",
                    told_how,
                ),
            ]
        }));
        calm::calmed_all(rows)
    }

    /// The rows about the agents: one that goes quiet, the buttons on a banner, and the limit of the plan (when it resets, going on by itself, and the earlier line). Going on by itself and the
    /// earlier line need no banner, so they stand while Banners are off.
    fn notification_agent_rows(&self, view: &config::project::View, cx: &mut Context<Self>) -> Vec<Item> {
        use config::project::Key;
        let told = &view.notifications;
        let mut rows = calm::dependents(told.enabled, || {
            let told_quiet = self.stepper_walk(
                "told-quiet",
                seconds_shown(told.agent_idle),
                Some(Pick::NotifyQuiet(told.agent_idle)),
                shorter(told.agent_idle).map(Pick::NotifyQuiet),
                longer(told.agent_idle).map(Pick::NotifyQuiet),
                Some(number_drag::Walk::new(
                    told.agent_idle as f64,
                    number_drag::Step::whole(QUIET_STEP as f64),
                    (QUIET_SECONDS.0 as f64, QUIET_SECONDS.1 as f64),
                    |seconds| Pick::NotifyQuiet(seconds as u64),
                )),
                cx,
            );
            let told_buttons = self.switch("told-buttons", told.banner_buttons, Pick::NotifyButtons, cx);
            let told_limit = self.switch("told-limit-reset", told.limit_reset, Pick::NotifyLimitReset, cx);
            vec![
                self.differing(view, Key::NotifyAgentIdle, self.row(tr!("Agent goes quiet"), tr!("Done or waiting, after this long"), "idle waiting silent", told_quiet), cx),
                self.row(tr!("Buttons on banners"), tr!(page_words::BANNER_BUTTONS_ABOUT), page_words::BANNER_BUTTONS_WORDS, told_buttons),
                self.row(tr!("Limit reset banner"), tr!(page_words::LIMIT_RESET_ABOUT), page_words::LIMIT_RESET_WORDS, told_limit),
            ]
        });
        let go_on = self.switch("settings-limit-go-on", self.config.limit_go_on, Pick::LimitGoOn, cx);
        rows.push(self.row(tr!("Continue after reset"), tr!(page_words::LIMIT_GO_ON_ABOUT), page_words::LIMIT_GO_ON_WORDS, go_on));
        let near = self.switch("settings-limit-near", self.config.limit_near, Pick::LimitNear, cx);
        rows.push(self.row(tr!(page_words::LIMIT_NEAR), tr!(page_words::LIMIT_NEAR_ABOUT), page_words::LIMIT_NEAR_WORDS, near));
        calm::calmed_all(rows)
    }
}
