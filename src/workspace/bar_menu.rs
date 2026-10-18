//! The bar's one menu: what the bar has no button of its own for. The browser, the checkpoints, the schedules, the frame for pointing
//! at the screen, the computers and the settings are here and in the palette; the bar keeps what a person does all day (the tabs, the
//! search, a new task, the board, the two panels).
//!
//! The lines keep the names their buttons had (`bar-browser`, `bar-checkpoints`, `bar-schedules`, `point-screen`, `settings`), so a
//! script that clicked one opens the menu first (`ctl bar-more`) and then clicks it as before.

use super::*;

/// What a line of the bar's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MoreDo {
    Browser,
    Checkpoints,
    Schedules,
    PointScreen,
    Computers,
    Settings,
}

/// What the lines are made from: how things stand in the window.
pub(super) struct MoreFacts {
    /// The tab in front is on another computer: what reads the folders or the screen of this Mac cannot be done there.
    pub remote: bool,
    /// Checkpoints are kept (the config's key).
    pub keeps_checkpoints: bool,
    /// What the schedules have to say, in a line.
    pub schedules: String,
    /// The keys of the frame for pointing at the screen, when that is on.
    pub region_key: Option<String>,
    /// There are computers that are known and not open: a line to go to them.
    pub computers: bool,
}

/// A line of the menu: its words, the name a script knows it by, what it does, its picture, whether that can be done now, the
/// faint words after its label (why it cannot be done, or how things stand) and the keys that do the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MoreLine {
    pub label: &'static str,
    pub key: &'static str,
    pub what: MoreDo,
    pub icon: &'static str,
    pub enabled: bool,
    pub detail: Option<String>,
    pub keys: Option<String>,
}

/// What the checkpoints line says of how they stand, when there is something to say.
fn checkpoints_state(keeps: bool, remote: bool) -> Option<&'static str> {
    match (remote, keeps) {
        (true, _) => Some("this Mac only"),
        (false, false) => Some("off"),
        (false, true) => None,
    }
}

/// The lines of the menu, in the order they are shown.
pub(super) fn more_lines(facts: &MoreFacts) -> Vec<MoreLine> {
    let line = |label, key, what, icon, enabled: bool, detail: Option<String>, keys: Option<String>| MoreLine {
        label,
        key,
        what,
        icon,
        enabled,
        detail,
        keys,
    };
    let mac_only = || facts.remote.then(|| "this Mac only".to_string());
    let mut lines = vec![
        line("Browser", "bar-browser", MoreDo::Browser, assets::GLOBE, true, None, None),
        line(
            "Checkpoints",
            "bar-checkpoints",
            MoreDo::Checkpoints,
            assets::HISTORY,
            !facts.remote,
            checkpoints_state(facts.keeps_checkpoints, facts.remote).map(str::to_string),
            None,
        ),
        line("Automations", "bar-schedules", MoreDo::Schedules, assets::CALENDAR_CLOCK, true, Some(facts.schedules.clone()), None),
        line("Show the Agent the Screen", "point-screen", MoreDo::PointScreen, assets::SCAN, !facts.remote, mac_only(), facts.region_key.clone()),
    ];
    if facts.computers {
        lines.push(line("Computers\u{2026}", "bar-computers", MoreDo::Computers, assets::SERVER, true, None, None));
    }
    lines.push(line("Settings", "settings", MoreDo::Settings, assets::SETTINGS, true, None, Some("\u{2318},".to_string())));
    lines
}

impl Workspace {
    /// Opens the menu under the bar's button for it.
    pub(super) fn open_more_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let facts = MoreFacts {
            remote: self.machine.is_some(),
            keeps_checkpoints: self.config.checkpoints_in_chats(),
            schedules: schedules_view::bar_words(self.config.schedules.list.len(), self.run_news()),
            region_key: self.config.region.enabled.then(|| crate::settings_ui::describe_key(true, &self.config.region.key)),
            computers: self.machines.read(cx).unopened().next().is_some(),
        };
        let lines = more_lines(&facts);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(260.0));
            for line in lines.iter().cloned() {
                let (what, enabled, key) = (line.what, line.enabled, line.key);
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let look = controls::MenuLook { icon: Some(line.icon), keys: line.keys.clone().map(Into::into), ..Default::default() };
                        let row = controls::menu_line(line.label, look, enabled, theme).children(line.detail.clone().map(|detail| {
                            div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(detail))
                        }));
                        probe::named(row, move || key.to_string())
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.more_do(what, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        // Under the bar, at the button.
        let at = gpui_kit::point(at.x, crate::scale::px(BAR_HEIGHT - 6.0));
        self.show_tab_menu("bar-menu", None, at, popup, window, cx);
    }

    /// Does what was picked in the bar's menu, and closes it.
    fn more_do(&mut self, what: MoreDo, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            MoreDo::Browser => self.toggle_browser_window(window, cx),
            MoreDo::Checkpoints => self.toggle_checkpoints(window, cx),
            MoreDo::Schedules => self.toggle_schedules(window, cx),
            MoreDo::PointScreen => cx.emit(WorkspaceEvent::PointAtScreen),
            MoreDo::Computers => {
                let machines = self.machines.clone();
                machines.update(cx, |machines, cx| machines.browse(cx));
            }
            MoreDo::Settings => cx.emit(WorkspaceEvent::Settings),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> MoreFacts {
        MoreFacts { remote: false, keeps_checkpoints: true, schedules: "2 automations".to_string(), region_key: None, computers: false }
    }

    fn keys(lines: &[MoreLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.key).collect()
    }

    #[test]
    fn the_menu_has_what_the_bar_has_no_button_for_in_the_names_the_buttons_had() {
        // The browser, the checkpoints, the schedules, the frame for the screen and the settings: one menu, in that order.
        assert_eq!(keys(&more_lines(&facts())), ["bar-browser", "bar-checkpoints", "bar-schedules", "point-screen", "settings"]);
        // The line to the computers is there only when there are computers to go to.
        let with = more_lines(&MoreFacts { computers: true, ..facts() });
        assert_eq!(keys(&with), ["bar-browser", "bar-checkpoints", "bar-schedules", "point-screen", "bar-computers", "settings"]);
        // Each has its own picture, and no name is given twice.
        let mut names = keys(&with);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), with.len());
        let mut icons: Vec<&str> = with.iter().map(|line| line.icon).collect();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), with.len(), "no two lines share a picture");
    }

    #[test]
    fn what_reads_this_macs_folders_or_screen_cannot_be_done_from_another_computer_and_the_line_says_so() {
        let lines = more_lines(&MoreFacts { remote: true, ..facts() });
        let of = |key: &str| lines.iter().find(|line| line.key == key).unwrap().clone();
        for key in ["bar-checkpoints", "point-screen"] {
            assert!(!of(key).enabled, "{key}");
            assert_eq!(of(key).detail.as_deref(), Some("this Mac only"), "{key}");
        }
        for key in ["bar-browser", "bar-schedules", "settings"] {
            assert!(of(key).enabled, "{key}");
        }
        // Here they can be done.
        let here = more_lines(&facts());
        assert!(here.iter().all(|line| line.enabled));
    }

    #[test]
    fn the_checkpoints_line_says_when_they_are_off_and_the_settings_line_has_its_keys() {
        let off = more_lines(&MoreFacts { keeps_checkpoints: false, ..facts() });
        assert_eq!(off.iter().find(|line| line.key == "bar-checkpoints").unwrap().detail.as_deref(), Some("off"));
        let on = more_lines(&facts());
        assert_eq!(on.iter().find(|line| line.key == "bar-checkpoints").unwrap().detail, None);
        assert_eq!(on.last().unwrap().keys.as_deref(), Some("\u{2318},"));
        // The frame's keys are shown when the frame is on, and nothing is said when it is off.
        let framed = more_lines(&MoreFacts { region_key: Some("\u{2325}\u{2318}P".to_string()), ..facts() });
        assert_eq!(framed.iter().find(|line| line.key == "point-screen").unwrap().keys.as_deref(), Some("\u{2325}\u{2318}P"));
        assert_eq!(on.iter().find(|line| line.key == "point-screen").unwrap().keys, None);
    }
}
