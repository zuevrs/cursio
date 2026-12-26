//! Read-only details for the assistant whose settings are open.
use super::*;
use super::assistants::Of;
use std::rc::Rc;
mod location;

#[derive(Clone)]
enum Action {
    Back,
    Retry,
    Copy(String),
    Show(String),
}

struct Row(String, String, Option<Action>);

#[derive(Eq, PartialEq)]
struct Details {
    revision: u64,
    agent: String,
    folders: Vec<(String, bool)>,
}

impl Workspace {
    fn computer_details(&self, pane: PaneId, tie: &Of, cx: &gpui_kit::App) -> Option<Details> {
        if self.tabs.get(self.active)?.focused != pane {
            return None;
        }
        let people = self.assistants.store.read();
        if !people.unread().is_empty() {
            return None;
        }
        let one = people.get(&tie.assistant)?;
        if !location::local(self.machine.is_some(), &tie.host, &one.host)
            || !one.is_active() || one.talks.agent != tie.agent || self.tie_of_pane(pane, &people, cx).as_ref() != Some(tie) {
            return None;
        }
        let projects = one.allowed.iter().map(|place| &place.project).collect::<Vec<_>>();
        let order = location::ordered(&tie.project, &projects)?;
        let mut folders = Vec::new();
        // A terminal can be in a subfolder. Never invent a cwd from the active Project.
        if let Some(cwd) = self.panes.get(&pane)?.terminal.read(cx).cwd.as_ref()
            && let Ok(clear) = one.check_use("", cwd)
            && clear.project == tie.project
            && clear.folder != clear.root
            && let Some(path) = clear.folder.to_str()
        {
            folders.push((path.to_owned(), true));
        }
        for index in order {
            let place = &one.allowed[index];
            if crate::assistants::store::is_home(&place.root)
                && crate::assistants::store::owner_of_home(&place.root).as_ref() != Some(&tie.assistant) {
                return None;
            }
            let path = Path::new(&place.root);
            let valid = path.is_absolute() && one.check_use("", path).is_ok_and(|clear| clear.project == place.project);
            folders.push((place.root.clone(), valid));
        }
        Some(Details { revision: one.revision, agent: crate::assistants::lines::agent_name(&tie.agent), folders })
    }

    pub(super) fn assistant_computer(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            return self.computer_unavailable(pane, window, cx);
        };
        self.computer_page(pane, &tie, window, cx);
    }

    // A remote window has no local tie. Retry only resolves the original pane.
    fn computer_unavailable(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.entity().downgrade();
        let theme = self.theme;
        let menu = controls::build_menu(window, cx, None, move |menu, _, menu_cx| {
            let focus = menu.focus_handle(menu_cx);
            menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Computer unavailable"), Default::default(), false, theme),
                    || "assistant-computer-unavailable".to_string())
            }).disabled(true)).item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Retry"), Default::default(), true, theme),
                    || "assistant-computer-retry".to_string())
            }).on_click(move |_, window, cx| {
                owner.update(cx, |this, cx| {
                    if this.sidebar.menu_focus.as_ref() != Some(&focus) {
                        return;
                    }
                    this.close_tab_menu(window, cx);
                    if this.tabs.get(this.active).is_some_and(|tab| tab.focused == pane) {
                        this.assistant_computer(pane, window, cx);
                    }
                }).ok();
            }))
        });
        self.show_tab_menu("assistant-computer-menu", None, window.mouse_position(), menu, window, cx);
    }

    fn computer_page(&mut self, pane: PaneId, tie: &Of, window: &mut Window, cx: &mut Context<Self>) {
        let details = self.computer_details(pane, tie, cx).map(Rc::new);
        let mut rows = vec![Row(tr!("Back").into(), "back".into(), Some(Action::Back))];
        if let Some(info) = &details {
            let machine = crate::machines::this_mac();
            rows.push(Row(tr!("This computer").into(), "local".into(), None));
            if !machine.trim().is_empty() && !machine.chars().any(char::is_control) {
                rows.push(Row(crate::report::redact(&machine), "host".into(), None));
            }
            rows.push(Row(format!("{} · {}", tr!("Agent"), crate::report::redact(&info.agent)), "agent".into(), None));
            if let Ok(profile) = crate::accounts::valid_profile_name(&tie.account)
                && profile.len() <= 32 && crate::report::redact(profile) == profile {
                rows.push(Row(format!("{} · {}", tr!("Agent account"), profile), "account".into(), None));
            }
            for (index, (path, valid)) in info.folders.iter().enumerate() {
                let title = if index == 0 { tr!("Work folder") } else { tr!("Allowed folder") };
                let shown = crate::report::redact(path).replace(char::is_control, " ");
                rows.push(Row(title.into(), format!("folder-{index}"), None));
                // Keep the leaf visible even for deep paths in a narrow menu.
                for (line, part) in location::pieces(&shown).into_iter().enumerate() {
                    let key = if line == 0 { format!("path-{index}") } else { format!("path-{index}-{line}") };
                    rows.push(Row(part.to_owned(), key, None));
                }
                if !valid || shown != *path || path.chars().any(char::is_control) {
                    rows.push(Row(tr!("Folder unavailable").into(), format!("missing-{index}"), None));
                    continue;
                }
                rows.push(Row(tr!("Copy path").into(), format!("copy-{index}"), Some(Action::Copy(path.clone()))));
                let show = tr!(crate::os_words::file_words(tr_const!("Show in Finder")));
                rows.push(Row(show.into(), format!("show-{index}"), Some(Action::Show(path.clone()))));
            }
        } else {
            rows.push(Row(tr!("Project access changed").into(), "missing".into(), None));
        }
        rows.push(Row(tr!("Retry").into(), "retry".into(), Some(Action::Retry)));
        let owner = cx.entity().downgrade();
        let theme = self.theme;
        let tie = tie.clone();
        let menu = controls::build_menu(window, cx, None, move |mut menu, _, menu_cx| {
            menu = menu.min_w(px(246.0));
            for Row(label, key, action) in rows {
                if key.starts_with("folder-") || key == "retry" {
                    menu = menu.separator();
                }
                let enabled = action.is_some();
                let item = controls::menu_item(move |_, _| {
                    let line = controls::menu_line(label.clone(), Default::default(), enabled, theme).max_w(px(320.0));
                    probe::named(line, || format!("assistant-computer-{key}"))
                });
                let Some(action) = action else {
                    menu = menu.item(item.disabled(true));
                    continue;
                };
                let owner = owner.clone();
                let tie = tie.clone();
                let expected = details.clone();
                let focus = menu.focus_handle(menu_cx);
                menu = menu.item(item.on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        if this.sidebar.menu_focus.as_ref() != Some(&focus) {
                            return;
                        }
                        this.close_tab_menu(window, cx);
                        if matches!(&action, Action::Back) {
                            return;
                        }
                        if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane)
                            || this.space_tie(pane, cx).as_ref() != Some(&tie) {
                            return this.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
                        }
                        if matches!(&action, Action::Retry) {
                            return this.computer_page(pane, &tie, window, cx);
                        }
                        let now = this.computer_details(pane, &tie, cx);
                        if now.as_ref() != expected.as_deref() {
                            return this.say_here_error(tr!("Project access changed").to_string(), cx);
                        }
                        match &action {
                            Action::Copy(path) => {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(path.clone()));
                                this.say_here(tr!("Copied").to_string(), false, cx);
                            }
                            Action::Show(path) => {
                                let uri = location::address(path);
                                if crate::links::local_file(&uri).as_deref() == Some(Path::new(path)) {
                                    crate::links::open(&uri, cx);
                                } else {
                                    this.say_here_error(tr!("Folder unavailable").to_string(), cx);
                                }
                            }
                            Action::Back | Action::Retry => {}
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-computer-menu", None, window.mouse_position(), menu, window, cx);
    }
}
