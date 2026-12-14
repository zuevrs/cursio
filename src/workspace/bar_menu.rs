//! The bar's one menu: what the bar has no button of its own for. The schedules, the computers and the
//! settings are here and in the palette (so are the usage and limits: what each agent says of its plan, `build280_subscriptions_place`); the bar keeps what a person does all day (the tabs, the search, the two panels).
//! The browser is no line of it: it is a tab like the Terminal's (`browser_view/pane.rs`), made from the new tab's page and the palette's `New Browser tab`.
//! A button that a person hid, or that a narrow bar had no room for, is a line at the top with its key, under its own name
//! (`bar-board`, `files`), so nothing that is hidden is lost. `Customize View` is no line of this menu (fix417, his A852): the settings hold what it holds, and the View menu and the
//! palette open the two lists of buttons that they do not.
//!
//! The lines keep the names their buttons had (`bar-schedules`, `settings`), so a script that clicked
//! one opens the menu first (`ctl bar-more`) and then clicks it as before.

use super::*;

/// The size of the number that stands at the lower corner of the menu's button while the bar has no room for all its buttons (`more_button_in`).
const TOOK_BADGE: f32 = 14.0;

/// What a line of the bar's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MoreDo {
    Schedules,
    Computers,
    Settings,
    /// A button of the bar that is not drawn: the line does what the button did (`press_bar_button`).
    Button(&'static str),
    /// Opens the page of the settings that says what the agents' plans allow and what the agents used (`build280_subscriptions_place`; `Usage and limits` in words).
    Subscriptions,
    /// Opens the list of what has a newer version (`toggle_update_list`): the line of the window's menu in one row, which has no bar to hold the update mark.
    Updates,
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
    /// The list at the side shows only what the agents do (the eye is lit): the filter's line has a check at its right, and its words stay (`build201_tabs_calm` t5, A671).
    pub activity: bool,
    /// The panel of files and changes stands at the left of the panes (the list is at the right, `tabs_side::FilesAt`): the line of its button wears the sign of a panel at that edge, as the button does.
    pub files_left: bool,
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

/// The picture of a bar button in the line that stands for it: the button's own.
fn away_icon(id: &str) -> &'static str {
    match id {
        "sessions" => assets::HISTORY,
        // The eye's own picture is Customize View's line in this menu, and no two lines share one: the eye's line wears the funnel (it filters the list).
        "side-eye" => assets::FILTER,
        // The eye of the tabs along the top (b3344) wears its own picture.
        "bar-activity" => assets::EYE,
        "new-tab" => assets::PLUS,
        "projects-chip" => assets::FOLDER,
        "palette" => assets::SEARCH,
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
        // The filter is a switch and keeps ONE word, `Only what the agents do`, whichever way it
        // stands: a check at the right says that it is on (A671: the flip to `Every tab` read as a second row, and nothing said which of the two the list was in).
        let label = match id {
            "side-eye" => sidebar::eye_words(false),
            _ => button.words,
        };
        // The funnel is no choice and has no key in the table of buttons: its line names the key that turns the filter over, as its tip does.
        let key = if id == "side-eye" { "toggle-activity" } else { button.key };
        let keys = if key.is_empty() { None } else { crate::keymap::live::hint(key) };
        // The files' button wears the sign of the edge its panel stands at (build314): a panel at the left of the panes is the left panel's sign.
        let icon = if id == "files" { super::bar::files_sign(facts.files_left) } else { away_icon(id) };
        let mut made = line(label, id, MoreDo::Button(id), icon, true, None, keys);
        made.checked = id == "side-eye" && facts.activity;
        lines.push(made);
    }
    let mut rest = vec![
        line(tr!("Automations"), "bar-schedules", MoreDo::Schedules, assets::CALENDAR_CLOCK, true, Some(facts.schedules.clone()), None),
        // Where the Usage foot of the Sessions panel went: what each agent says of its plan, and what the agents used (called `Usage and limits` since fix417, his A852: he did not
        // know what `Subscriptions` was for). The probe name stays.
        line(tr!("Usage and limits"), "bar-subscriptions", MoreDo::Subscriptions, assets::SPARKLES, true, None, None),
    ];
    if facts.computers {
        rest.push(line(tr!("Computers\u{2026}"), "bar-computers", MoreDo::Computers, assets::SERVER, true, None, None));
    }
    // Where the window's settings are. Customize view is no line of this menu (fix417, his A852: the settings have all of it); the View menu and the palette open it.
    let mut own = vec![
        line(tr!("Settings"), "settings", MoreDo::Settings, assets::SETTINGS, true, None, crate::keymap::live::hint("open-settings")),
    ];
    // The buttons that are not on the bar stand in groups of at most four, and a lone one stands with the lines that follow it where those have room: one line between two hairlines is a stripe.
    let mut start = 0;
    for size in controls::balanced(lines.len(), controls::MOST_IN_A_GROUP) {
        if start > 0 {
            lines[start].rule = true;
        }
        start += size;
    }
    rest[0].rule = !lines.is_empty() && !(lines.len() == 1 && rest.len() < controls::MOST_IN_A_GROUP);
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
            activity: self.sidebar.activity,
            files_left: self.files.at.get().left(),
        }
    }

    /// The button of the one menu, `...`, with the quiet dot that says the automations have news. `name` is its probe name in the place that draws it: `bar-more` at the right end
    /// of the bar, `side-more` in the foot of the list while the list stands in the layout (`chrome_buttons::plan`, his A858). A press opens the same menu under the bar's button
    /// along the top and over it at the foot, as it does over the button in the foot of the list.
    pub(super) fn more_button(&self, name: &'static str, cx: &mut Context<Self>) -> gpui_kit::Div {
        self.more_button_in(name, false, cx)
    }

    /// `more_button`, and whether it stands in a capsule of the bar's right end (`bar_capsules.rs`).
    pub(super) fn more_button_in(&self, name: &'static str, in_plate: bool, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let menu_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "bar-menu");
        // What the schedules have to say is one quiet dot on the menu's button: the menu has the number.
        let news = self.run_news();
        let news_dot = (!news.is_empty()).then(|| widgets::dot(schedules_view::news_fill(theme, news), 6.0).absolute().top(px(3.0)).right(px(3.0)));
        // The buttons that did not fit in the bar are lines of this menu, and a bar that is narrow has no sign of it: a small number at the button's lower corner says how many are behind it (a person's own hiding
        // is not counted, they know it), where the dot of the news stands at the upper one.
        let took = self.bar_took.get();
        let took_badge = (took > 0).then(|| {
            div()
                .absolute()
                .bottom(px(-5.0))
                .right(px(-5.0))
                .h(px(TOOK_BADGE))
                .min_w(px(TOOK_BADGE))
                .px(px(3.0))
                .flex()
                .items_center()
                .justify_center()
                .shaped(crate::design::Form::Round)
                .bg(theme.text_dim)
                .text_size(px(9.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.ground)
                .child(SharedString::from(took.to_string()))
        });
        let tip = if took > 0 { tr!("More: the bar has no room for all its buttons") } else { tr!("More") };
        let in_foot = name == "side-more";
        div().relative().flex_none().child(probe::named(
            controls::bar_button(name, assets::MORE, theme)
                .in_plate(in_plate)
                .selected(menu_open)
                .opens_list(menu_open)
                .tooltip(widgets::tip(tip, Some(tr!("Automations, usage and limits, settings")), None, theme))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if in_foot {
                        this.open_foot_menu(event.position(), window, cx);
                    } else {
                        this.open_more_menu(event.position(), window, cx);
                    }
                })),
            move || name.to_string(),
        ))
        .children(news_dot)
        .children(took_badge)
    }

    /// Opens the menu under the bar's button for it, and over the button where the bar stands at the foot (`bar_menu_y`, `menu_stands`).
    pub(super) fn open_more_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // Under the bar, at the button.
        let at = gpui_kit::point(at.x, self.bar_menu_y(window));
        let popup = self.more_popup(at, window, cx);
        self.show_tab_menu("bar-menu", None, at, popup, window, cx);
    }

    /// Opens the menu from the button in the foot of the list: the foot is the last row of the window, so the menu stands on the button and rises from it (its lower corner `FOOT_MENU_RISE`
    /// over the window's bottom edge, at the pointer's side of the button; the window keeps it inside), at the left of the pointer where the list is at the right edge.
    pub(super) fn open_foot_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let height = f32::from(crate::scale::viewport(window).height);
        // The layer of a menu is given design points (`controls::popup_layer_from`): the pointer's place is in real ones.
        let at = gpui_kit::point(gpui_kit::px(crate::scale::design(f32::from(at.x))), gpui_kit::px(height - super::sidebar::FOOT_MENU_RISE));
        let corner = if self.list_at_right() { gpui_kit::Anchor::BottomRight } else { gpui_kit::Anchor::BottomLeft };
        let popup = self.more_popup(at, window, cx);
        self.show_tab_menu("bar-menu", None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.rises = Some(corner);
        }
    }

    /// The menu itself, made from the lines of the window now, for whichever button opened it (`at` is what `more_do` is told).
    fn more_popup(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Entity<PopupMenu> {
        let lines = more_lines(&self.more_facts(cx));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(260.0));
            for line in lines.iter().cloned() {
                let (what, enabled, key) = (line.what, line.enabled, line.key);
                let this = this.clone();
                if line.rule {
                    menu = menu.separator();
                }
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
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
        })
    }

    /// Does what the button of the bar that is not drawn did.
    fn press_bar_button(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "sessions" => self.toggle_sessions(window, cx),
            "side-eye" => self.toggle_activity(cx),
            // The eye of the strip, from its line of the menu: a line has no button to hang the card from, so it opens at the right end (b3344).
            "bar-activity" => self.toggle_activity_card(None, window, cx),
            "new-tab" => self.open_new_tab(window, cx),
            "projects-chip" => self.open_projects(window, cx),
            "palette" => self.toggle_palette(window, cx),
            "bar-board" => self.toggle_overview(window, cx),
            "files" => self.toggle_files(window, cx),
            _ => {}
        }
    }

    /// Does what was picked in the bar's menu, and closes it. A line of the first head's `...` in a window
    /// in one row does the same (`LineDo::Bar`).
    pub(super) fn more_do(&mut self, what: MoreDo, _at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            MoreDo::Button(id) => self.press_bar_button(id, window, cx),
            MoreDo::Schedules => self.toggle_schedules(window, cx),
            MoreDo::Computers => {
                let machines = self.machines.clone();
                machines.update(cx, |machines, cx| machines.browse(cx));
            }
            MoreDo::Settings => cx.emit(WorkspaceEvent::Settings),
            MoreDo::Subscriptions => cx.emit(WorkspaceEvent::Subscriptions),
            MoreDo::Updates => self.toggle_update_list(window, cx),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> MoreFacts {
        MoreFacts { schedules: "2 automations".to_string(), computers: false, away: Vec::new(), activity: false, files_left: false }
    }

    fn keys(lines: &[MoreLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.key).collect()
    }

    #[test]
    fn the_menu_has_what_the_bar_has_no_button_for_in_the_names_the_buttons_had() {
        // Mended to the new fact (fix417, his A852, rule 8): `Customize view...` is no line of this menu any more (the settings hold what it holds; the View menu and the palette
        // open it), so the menu is the automations, the usage and limits and the settings, in that order, with no screen pointer. The old lines keep their names, and the
        // line of the plan's limits keeps `bar-subscriptions` (build280_subscriptions_place) and says `Usage and limits`.
        // Mended to the new fact (`build294_browser_is_a_tab`): `Browser` (`bar-browser`) is no line of it either: the browser is a tab of its own, and no card over the panes is left to open.
        let plain = more_lines(&facts());
        assert_eq!(keys(&plain), ["bar-schedules", "bar-subscriptions", "settings"]);
        assert!(plain.iter().all(|line| line.key != "point-screen" && !line.label.to_ascii_lowercase().contains("screen")));
        // The line to the computers is there only when there are computers to go to.
        let with = more_lines(&MoreFacts { computers: true, ..facts() });
        assert_eq!(keys(&with), ["bar-schedules", "bar-subscriptions", "bar-computers", "settings"]);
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

    /// fix417 (his A852: "I did not understand what Subscriptions is, and why"): the line of the plans' limits and the page it opens are `Usage and limits`.
    #[test]
    fn the_line_of_the_plans_limits_says_usage_and_limits_and_keeps_its_name() {
        let line = more_lines(&facts()).into_iter().find(|line| line.key == "bar-subscriptions").expect("the line is there");
        assert_eq!((line.label, line.what), ("Usage and limits", MoreDo::Subscriptions));
        assert!(more_lines(&facts()).iter().all(|line| !line.label.contains("Subscriptions")), "the old word is on no line");
    }

    /// fix417 (his A852: "Customize view looks redundant: it is all in the settings"): no line of the menu opens it, with or without buttons away.
    #[test]
    fn the_menu_has_no_customize_view_line() {
        for away in [Vec::new(), vec!["bar-board", "files"]] {
            let lines = more_lines(&MoreFacts { away, computers: true, ..facts() });
            assert!(lines.iter().all(|line| line.key != "bar-customize" && !line.label.starts_with("Customize")), "{:?}", keys(&lines));
        }
    }

    /// fix417 (his A852: "New task does not seem needed there at all"): a new task is no button of the bar, so a saved list that names it brings no line either.
    #[test]
    fn a_new_task_and_the_layout_have_no_line_even_when_they_are_named() {
        let lines = more_lines(&MoreFacts { away: vec!["bar-new-task", "tabs-layout"], ..facts() });
        assert_eq!(keys(&lines), keys(&more_lines(&facts())));
    }

    #[test]
    fn every_line_can_be_used() {
        let here = more_lines(&facts());
        let of = |key: &str| here.iter().find(|line| line.key == key).unwrap().clone();
        for key in ["bar-schedules", "bar-subscriptions", "settings"] {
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
        let away = MoreFacts { away: vec!["bar-board", "files"], computers: true, ..facts() };
        let lines = more_lines(&away);
        assert_eq!(keys(&lines)[..2], ["bar-board", "files"], "the hidden buttons come first, in the order of the table");
        // Mended to the new fact (`build294_browser_is_a_tab`): the first line under the buttons is the automations', where it was the browser's.
        assert_eq!(lines[2].key, "bar-schedules");
        let rules: Vec<&str> = lines.iter().filter(|line| line.rule).map(|line| line.key).collect();
        assert_eq!(rules, ["bar-schedules", "settings"], "one hairline under the buttons and one over the settings");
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

    /// The buttons that are not on the bar are groups of one to four: a lone one stands with the automations' group (no hairline between them), and a long run of them is cut into groups of about the same size.
    #[test]
    fn a_lone_hidden_button_stands_with_the_lines_after_it_and_a_long_run_of_them_is_groups_of_four_or_fewer() {
        let lone = more_lines(&MoreFacts { away: vec!["bar-board"], ..facts() });
        let rules: Vec<&str> = lone.iter().filter(|line| line.rule).map(|line| line.key).collect();
        assert_eq!(rules, ["settings"], "the button and the automations are one group, and the settings stand last");
        let many = more_lines(&MoreFacts { away: vec!["sessions", "side-eye", "bar-activity", "new-tab", "projects-chip", "palette", "bar-board", "files"], computers: true, ..facts() });
        let mut sizes = vec![0usize];
        for line in &many {
            if line.rule {
                sizes.push(0);
            }
            *sizes.last_mut().expect("a group is open") += 1;
        }
        assert!(sizes.iter().all(|size| (1..=controls::MOST_IN_A_GROUP).contains(size)), "{sizes:?}");
        assert_eq!(sizes.last(), Some(&1), "the settings stand last, alone: {sizes:?}");
    }

    /// b3344: the eye of the tabs along the top is a line of the menu when it is not drawn, under its own name and with the eye's own picture, that no other line of the menu has.
    #[test]
    fn the_eye_of_the_strip_is_a_line_with_its_own_picture_when_it_is_not_drawn() {
        let lines = more_lines(&MoreFacts { away: vec!["bar-activity", "bar-board", "files"], computers: true, ..facts() });
        let eye = lines.iter().find(|line| line.key == "bar-activity").expect("the line is there");
        assert_eq!((eye.label, eye.what, eye.icon), ("Activity", MoreDo::Button("bar-activity"), assets::EYE));
        let mut icons: Vec<&str> = lines.iter().map(|line| line.icon).collect();
        let all = icons.len();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), all, "no two lines share a picture, the eye's included");
    }

    // Mended to the new fact (`build201_tabs_calm` t5, A671): the filter's line keeps its one word and a check says that it is on; it was `Every tab` while the list was filtered.
    #[test]
    fn the_eye_line_keeps_its_one_word_and_shares_no_picture_with_another_line() {
        let line = |activity| more_lines(&MoreFacts { away: vec!["side-eye"], activity, ..facts() })[0].clone();
        assert_eq!((line(false).label, line(false).what), ("Only what the agents do", MoreDo::Button("side-eye")));
        assert_eq!((line(true).label, line(true).what), ("Only what the agents do", MoreDo::Button("side-eye")));
        // The eye's own picture is the funnel, and no two lines of this menu share one.
        let all = more_lines(&MoreFacts { away: vec!["side-eye", "new-tab"], computers: true, ..facts() });
        let mut icons: Vec<&str> = all.iter().map(|line| line.icon).collect();
        let count = icons.len();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), count, "no two lines share a picture: {all:?}");
    }

    /// A press on the filter's line flips the list, and the line does not change its words with it (A671, `build201_tabs_calm` t5): `Only what the agents do` before and after.
    #[test]
    fn the_filter_line_keeps_one_word_whether_the_list_is_filtered_or_not() {
        let eye = |activity| more_lines(&MoreFacts { away: vec!["side-eye"], activity, ..facts() })[0].clone();
        assert_eq!(eye(false).label, "Only what the agents do");
        assert_eq!(eye(true).label, "Only what the agents do", "the words stay, and a check at the right of the line says that the list is filtered");
        assert!(!eye(false).checked && eye(true).checked, "the check is there exactly while the list is filtered");
    }

    /// build314 (his A914e): the line of the files' button wears the sign of the edge its panel stands at, as the button does (`bar::files_sign`): the panel is at the left of the panes
    /// while the list is at the right. Its name and what it does are the same at either edge.
    #[test]
    fn the_files_line_wears_the_sign_of_the_edge_its_panel_stands_at() {
        let line = |files_left| more_lines(&MoreFacts { away: vec!["files"], files_left, ..facts() })[0].clone();
        assert_eq!(line(false).icon, assets::PANEL_RIGHT);
        assert_eq!(line(true).icon, assets::PANEL_LEFT);
        assert_eq!((line(true).key, line(true).what), (line(false).key, line(false).what));
        assert_eq!(line(true).key, "files");
    }
}
