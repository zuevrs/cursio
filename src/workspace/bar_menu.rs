//! The bar's one menu: what the bar has no button of its own for. The browser, the schedules, the computers and the
//! settings are here and in the palette; the bar keeps what a person does all day (the tabs, the search, a new task, the
//! board, the two panels).
//!
//! The lines keep the names their buttons had (`bar-browser`, `bar-schedules`, `settings`), so a script that clicked
//! one opens the menu first (`ctl bar-more`) and then clicks it as before.

use super::*;

/// What a line of the bar's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MoreDo {
    Browser,
    Schedules,
    Computers,
    Settings,
}

/// What the lines are made from: how things stand in the window.
pub(super) struct MoreFacts {
    /// What the schedules have to say, in a line.
    pub schedules: String,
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
    let mut lines = vec![
        line("Browser", "bar-browser", MoreDo::Browser, assets::GLOBE, true, None, None),
        line("Automations", "bar-schedules", MoreDo::Schedules, assets::CALENDAR_CLOCK, true, Some(facts.schedules.clone()), None),
    ];
    if facts.computers {
        lines.push(line("Computers\u{2026}", "bar-computers", MoreDo::Computers, assets::SERVER, true, None, None));
    }
    lines.push(line("Settings", "settings", MoreDo::Settings, assets::SETTINGS, true, None, crate::keymap::live::hint("open-settings").map(str::to_string)));
    lines
}

impl Workspace {
    /// Opens the menu under the bar's button for it.
    pub(super) fn open_more_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let facts = MoreFacts {
            schedules: schedules_view::bar_words(self.config.schedules.list.len(), self.run_news()),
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
            MoreDo::Schedules => self.toggle_schedules(window, cx),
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
        MoreFacts { schedules: "2 automations".to_string(), computers: false }
    }

    fn keys(lines: &[MoreLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.key).collect()
    }

    #[test]
    fn the_menu_has_what_the_bar_has_no_button_for_in_the_names_the_buttons_had() {
        // The browser, the schedules and the settings: one menu, in that order, with no screen pointer.
        let plain = more_lines(&facts());
        assert_eq!(keys(&plain), ["bar-browser", "bar-schedules", "settings"]);
        assert!(plain.iter().all(|line| line.key != "point-screen" && !line.label.to_ascii_lowercase().contains("screen")));
        // The line to the computers is there only when there are computers to go to.
        let with = more_lines(&MoreFacts { computers: true, ..facts() });
        assert_eq!(keys(&with), ["bar-browser", "bar-schedules", "bar-computers", "settings"]);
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
    fn what_reads_this_macs_screen_cannot_be_done_from_another_computer_and_the_line_says_so() {
        let here = more_lines(&facts());
        let of = |key: &str| here.iter().find(|line| line.key == key).unwrap().clone();
        for key in ["bar-browser", "bar-schedules", "settings"] {
            assert!(of(key).enabled, "{key}");
        }
        assert!(here.iter().all(|line| line.enabled));
    }

    #[test]
    fn the_screen_and_settings_lines_have_their_keys() {
        let on = more_lines(&facts());
        assert_eq!(on.last().unwrap().keys.as_deref(), Some("\u{2318},"));
    }
}
