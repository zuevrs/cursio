//! The bar's one menu: what the bar has no button of its own for. The browser, the schedules, the computers and the
//! settings are here and in the palette (so are the subscriptions: what each agent says of its plan, `build280_subscriptions_place`); the bar keeps what a person does all day (the tabs, the search, the two panels).
//! A button that a person hid, or that a narrow bar had no room for, is a line at the top with its key, under its own name
//! (`bar-new-task`, `bar-board`, `files`), so nothing that is hidden is lost; `Customize View` is the line that dresses the bar.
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
    /// A button of the bar that is not drawn: the line does what the button did (`press_bar_button`).
    Button(&'static str),
    /// Opens Customize View where the menu was.
    Customize,
    /// Opens the Subscriptions page of the settings (`build280_subscriptions_place`).
    Subscriptions,
}

/// What the lines are made from: how things stand in the window.
#[derive(Default)]
pub(super) struct MoreFacts {
    /// What the schedules have to say, in a line.
    pub schedules: String,
    /// There are computers that are known and not open: a line to go to them.
    pub computers: bool,
    /// The buttons of the bar that are not drawn now, in the order of `chrome_buttons::BUTTONS`.
    pub away: Vec<&'static str>,
    /// The window is on another computer: a new task is made on this Mac.
    pub remote: bool,
    /// The tabs are in the list at the left (the layout button's line says where it goes).
    pub vertical: bool,
    /// The list at the side shows only what the agents do (the eye is lit): the filter's line has a check at its right, and its words stay (`build201_tabs_calm` t5, A671).
    pub activity: bool,
}

/// A line of the menu: its words, the name a script knows it by, what it does, its picture, whether that can be done now, the
/// faint words after its label (why it cannot be done, or how things stand) and the keys that do the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MoreLine {
    /// A hairline stands before this line.
    pub rule: bool,
    pub label: &'static str,
    pub key: &'static str,
    pub what: MoreDo,
    pub icon: &'static str,
    pub enabled: bool,
    pub detail: Option<String>,
    /// The keys that do the same, as the keymap says them now (a line of a pane's menu takes the same words, `one_row.rs`).
    pub keys: Option<&'static str>,
    /// A check stands at the right of the line: it is a switch, and it is on (the filter's line while the list shows only what the agents do). The words of such a line do
    /// not change with it; the layout's line is not a switch but a place to go to, and its words say where.
    pub checked: bool,
}

/// Why a new task is greyed in a window that is on another computer: said beside the line here, and as the tip of the line when a pane's menu has it.
pub(super) const TASKS_ON_THIS_MAC: &str = "Tasks are made on this Mac";

/// The picture of a bar button in the line that stands for it: the button's own.
fn away_icon(id: &str, vertical: bool) -> &'static str {
    match id {
        "sessions" => assets::HISTORY,
        "tabs-layout" => bar::layout_button_face(vertical).0,
        // The eye's own picture is Customize View's line in this menu, and no two lines share one: the eye's line wears the funnel (it filters the list).
        "side-eye" => assets::FILTER,
        "new-tab" => assets::PLUS,
        "projects-chip" => assets::FOLDER,
        "palette" => assets::SEARCH,
        "bar-new-task" => assets::SQUARE_PEN,
        "bar-board" => assets::KANBAN,
        "files" => assets::PANEL_RIGHT,
        _ => assets::BLANK,
    }
}

/// The lines of the menu, in the order they are shown: the buttons that are not on the bar, then what the bar has no button for, then
/// Customize View and the settings.
pub(super) fn more_lines(facts: &MoreFacts) -> Vec<MoreLine> {
    let line = |label, key, what, icon, enabled: bool, detail: Option<String>, keys: Option<&'static str>| MoreLine {
        rule: false,
        label,
        key,
        what,
        icon,
        enabled,
        detail,
        keys,
        checked: false,
    };
    let mut lines = Vec::new();
    for id in facts.away.iter().copied() {
        let Some(button) = crate::chrome_buttons::button(id) else { continue };
        // The layout says where a press takes the list, in the words of its button's tip. The filter is a switch and keeps ONE word, `Only what the agents do`, whichever way it
        // stands: a check at the right says that it is on (A671: the flip to `Every tab` read as a second row, and nothing said which of the two the list was in).
        let label = match id {
            "tabs-layout" => bar::layout_button_face(facts.vertical).1,
            "side-eye" => sidebar::eye_words(false),
            _ => button.words,
        };
        let blocked = id == "bar-new-task" && facts.remote;
        let keys = if button.key.is_empty() { None } else { crate::keymap::live::hint(button.key) };
        let detail = blocked.then(|| TASKS_ON_THIS_MAC.to_string());
        let mut made = line(label, id, MoreDo::Button(id), away_icon(id, facts.vertical), !blocked, detail, keys);
        made.checked = id == "side-eye" && facts.activity;
        lines.push(made);
    }
    let mut rest = vec![
        line("Browser", "bar-browser", MoreDo::Browser, assets::GLOBE, true, None, None),
        line("Automations", "bar-schedules", MoreDo::Schedules, assets::CALENDAR_CLOCK, true, Some(facts.schedules.clone()), None),
        // Where the Usage foot of the Sessions panel went: what each agent says of its plan, and what the agents used.
        line("Subscriptions", "bar-subscriptions", MoreDo::Subscriptions, assets::SPARKLES, true, None, None),
    ];
    if facts.computers {
        rest.push(line("Computers\u{2026}", "bar-computers", MoreDo::Computers, assets::SERVER, true, None, None));
    }
    // Where the bar is dressed, and where the window's settings are.
    let mut own = vec![
        line("Customize view\u{2026}", "bar-customize", MoreDo::Customize, assets::EYE, true, None, None),
        line("Settings", "settings", MoreDo::Settings, assets::SETTINGS, true, None, crate::keymap::live::hint("open-settings")),
    ];
    rest[0].rule = !lines.is_empty();
    own[0].rule = true;
    lines.extend(rest);
    lines.extend(own);
    lines
}

impl Workspace {
    /// What the lines of the menu are made from, as the window stands now and as the last frame left the buttons that are not drawn (`bar_away`). The head of
    /// the first pane of a window in one row makes the same lines for its `...` (`one_row.rs`).
    pub(super) fn more_facts(&self, cx: &gpui_kit::App) -> MoreFacts {
        MoreFacts {
            schedules: schedules_view::bar_words(self.config.schedules.list.len(), self.run_news()),
            computers: self.machines.read(cx).unopened().next().is_some(),
            away: self.bar_away.borrow().clone(),
            remote: self.machine.is_some(),
            vertical: self.vertical() && !self.sidebar.away,
            activity: self.sidebar.activity,
        }
    }

    /// Opens the menu under the bar's button for it.
    pub(super) fn open_more_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let lines = more_lines(&self.more_facts(cx));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // Under the bar, at the button.
        let at = gpui_kit::point(at.x, crate::scale::px(self.bar_menu_top()));
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(260.0));
            for line in lines.iter().cloned() {
                let (what, enabled, key) = (line.what, line.enabled, line.key);
                let this = this.clone();
                if line.rule {
                    menu = menu.separator();
                }
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let look = controls::MenuLook { icon: Some(line.icon), keys: line.keys.map(Into::into), ..Default::default() };
                        let row = controls::menu_line(line.label, look, enabled, theme)
                            .children(line.detail.clone().map(|detail| {
                                div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(detail))
                            }))
                            // The check of a switch that is on, at the right end as the check of a choice in a list (`select-NAME-tick`).
                            .children(line.checked.then(|| probe::named(div().flex_none().child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text)), move || format!("{key}-check"))));
                        probe::named(row, move || key.to_string())
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.more_do(what, at, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.show_tab_menu("bar-menu", None, at, popup, window, cx);
    }

    /// Does what the button of the bar that is not drawn did.
    fn press_bar_button(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "sessions" => self.toggle_sessions(window, cx),
            "tabs-layout" => self.on_toggle_tab_layout(&ToggleTabLayout, window, cx),
            "side-eye" => self.toggle_activity(cx),
            "new-tab" => self.open_new_tab(window, cx),
            "projects-chip" => self.open_projects(window, cx),
            "palette" => self.toggle_palette(window, cx),
            "bar-new-task" => self.new_task_thread(window, cx),
            "bar-board" => self.toggle_overview(window, cx),
            "files" => self.toggle_files(window, cx),
            _ => {}
        }
    }

    /// Does what was picked in the bar's menu, and closes it (Customize View opens in its place, where the menu was). A line of the first head's `...` in a window
    /// in one row does the same (`LineDo::Bar`).
    pub(super) fn more_do(&mut self, what: MoreDo, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            MoreDo::Button(id) => self.press_bar_button(id, window, cx),
            MoreDo::Customize => self.open_customize_view(at, window, cx),
            MoreDo::Browser => self.toggle_browser_window(window, cx),
            MoreDo::Schedules => self.toggle_schedules(window, cx),
            MoreDo::Computers => {
                let machines = self.machines.clone();
                machines.update(cx, |machines, cx| machines.browse(cx));
            }
            MoreDo::Settings => cx.emit(WorkspaceEvent::Settings),
            MoreDo::Subscriptions => cx.emit(WorkspaceEvent::Subscriptions),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> MoreFacts {
        MoreFacts { schedules: "2 automations".to_string(), computers: false, away: Vec::new(), remote: false, vertical: false, activity: false }
    }

    fn keys(lines: &[MoreLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.key).collect()
    }

    #[test]
    fn the_menu_has_what_the_bar_has_no_button_for_in_the_names_the_buttons_had() {
        // The browser, the schedules, the subscriptions and the settings: one menu, in that order, with no screen pointer. Since build127 Customize View stands
        // before the settings, and the old lines keep their names; the Subscriptions line is new in `build280_subscriptions_place` (the Usage foot of the Sessions panel is gone).
        let plain = more_lines(&facts());
        assert_eq!(keys(&plain), ["bar-browser", "bar-schedules", "bar-subscriptions", "bar-customize", "settings"]);
        assert!(plain.iter().all(|line| line.key != "point-screen" && !line.label.to_ascii_lowercase().contains("screen")));
        // The line to the computers is there only when there are computers to go to.
        let with = more_lines(&MoreFacts { computers: true, ..facts() });
        assert_eq!(keys(&with), ["bar-browser", "bar-schedules", "bar-subscriptions", "bar-computers", "bar-customize", "settings"]);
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
        for key in ["bar-browser", "bar-schedules", "bar-subscriptions", "settings"] {
            assert!(of(key).enabled, "{key}");
        }
        assert!(here.iter().all(|line| line.enabled));
    }

    #[test]
    fn the_screen_and_settings_lines_have_their_keys() {
        let on = more_lines(&facts());
        assert_eq!(on.last().unwrap().keys, Some("\u{2318},"));
    }

    #[test]
    fn a_button_that_is_not_drawn_is_a_line_at_the_top_under_its_own_name_with_its_key() {
        let away = MoreFacts { away: vec!["bar-new-task", "bar-board", "files"], computers: true, ..facts() };
        let lines = more_lines(&away);
        assert_eq!(keys(&lines)[..3], ["bar-new-task", "bar-board", "files"], "the hidden buttons come first, in the order of the table");
        assert_eq!(lines[3].key, "bar-browser");
        let rules: Vec<&str> = lines.iter().filter(|line| line.rule).map(|line| line.key).collect();
        assert_eq!(rules, ["bar-browser", "bar-customize"], "one hairline under the buttons and one over Customize View");
        let mut icons: Vec<&str> = lines.iter().map(|line| line.icon).collect();
        let all = icons.len();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), all, "no two lines share a picture, the buttons' own included");
        let files = lines.iter().find(|line| line.key == "files").unwrap();
        assert_eq!((files.label, files.what), ("Files and changes", MoreDo::Button("files")));
        assert!(files.keys.is_some_and(|keys| keys.contains('B')), "the line says the key of the button: {:?}", files.keys);
        // With nothing away the menu has no hairline above its first line.
        assert!(!more_lines(&facts())[0].rule);
        // A name that is none of the bar's buttons is no line.
        let stray = more_lines(&MoreFacts { away: vec!["no-such-button"], ..facts() });
        assert_eq!(keys(&stray), keys(&more_lines(&facts())));
    }

    #[test]
    fn a_new_task_on_another_computer_is_a_grey_line_that_says_why() {
        let lines = more_lines(&MoreFacts { away: vec!["bar-new-task", "bar-board"], remote: true, ..facts() });
        assert!(!lines[0].enabled && lines[0].detail.as_deref() == Some("Tasks are made on this Mac"));
        assert!(lines[1].enabled && lines[1].detail.is_none(), "the board is seen from any computer");
        let here = more_lines(&MoreFacts { away: vec!["bar-new-task"], ..facts() });
        assert!(here[0].enabled && here[0].detail.is_none());
    }

    #[test]
    fn the_layout_line_says_where_it_goes_as_the_button_does() {
        let line = |vertical| more_lines(&MoreFacts { away: vec!["tabs-layout"], vertical, ..facts() })[0].clone();
        assert_eq!((line(false).label, line(false).icon), ("Vertical tabs", bar::layout_button_face(false).0));
        assert_eq!((line(true).label, line(true).icon), ("Horizontal tabs", bar::layout_button_face(true).0));
    }

    // Mended to the new fact (`build201_tabs_calm` t5, A671): the filter's line keeps its one word and a check says that it is on; it was `Every tab` while the list was filtered.
    #[test]
    fn the_eye_line_keeps_its_one_word_and_shares_no_picture_with_customize_view() {
        let line = |activity| more_lines(&MoreFacts { away: vec!["side-eye"], activity, ..facts() })[0].clone();
        assert_eq!((line(false).label, line(false).what), ("Only what the agents do", MoreDo::Button("side-eye")));
        assert_eq!((line(true).label, line(true).what), ("Only what the agents do", MoreDo::Button("side-eye")));
        // The eye's own picture is Customize View's line, and no two lines of this menu share one.
        let all = more_lines(&MoreFacts { away: vec!["tabs-layout", "side-eye", "new-tab"], computers: true, ..facts() });
        let mut icons: Vec<&str> = all.iter().map(|line| line.icon).collect();
        let count = icons.len();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), count, "no two lines share a picture: {all:?}");
    }

    /// A press on the filter's line flips the list, and the line does not change its words with it (A671, `build201_tabs_calm` t5): `Only what the agents do` before and after,
    /// and the layout line, whose words say where a press goes, keeps its flip.
    #[test]
    fn the_filter_line_keeps_one_word_whether_the_list_is_filtered_or_not_and_the_layout_line_keeps_its_flip() {
        let eye = |activity| more_lines(&MoreFacts { away: vec!["side-eye"], activity, ..facts() })[0].clone();
        assert_eq!(eye(false).label, "Only what the agents do");
        assert_eq!(eye(true).label, "Only what the agents do", "the words stay, and a check at the right of the line says that the list is filtered");
        assert!(!eye(false).checked && eye(true).checked, "the check is there exactly while the list is filtered");
        let layout = |vertical| more_lines(&MoreFacts { away: vec!["tabs-layout"], vertical, ..facts() })[0].clone();
        assert_ne!(layout(false).label, layout(true).label, "the layout line says where a press goes, so it flips");
        assert!(!layout(false).checked && !layout(true).checked, "and it is no switch: no check");
    }
}
