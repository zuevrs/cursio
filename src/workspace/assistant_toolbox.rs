//! A snapshot on demand. A launch scope is never evidence that a connector accepted it.
use super::*;
use crate::vendors::{self, customize::{Cell, Kind}};

pub(crate) mod names;
pub(crate) mod access;

#[derive(Clone)]
enum Door {
    Customize(Kind),
    Tools,
    Agent,
    Back,
    Refresh,
    Change(String, bool),
}

struct Row(String, &'static str, Option<Door>);

impl Workspace {
    fn toolbox_here(&self, pane: PaneId, expected: &super::assistants::Of, cx: &gpui_kit::App) -> bool {
        if self.tabs.get(self.active).map(|tab| tab.focused) != Some(pane) || self.machine.is_some() {
            return false;
        }
        if !self.panes.get(&pane).and_then(|held| held.chat.as_ref()).is_some_and(|chat| chat.read(cx).assistant_settings_visible(expected.assistant.as_str())) {
            return false;
        }
        let seen = self.assistants.store.read();
        self.tie_of_pane(pane, &seen, cx).as_ref() == Some(expected)
            && seen.get(&expected.assistant).is_some_and(|one| one.is_active())
    }

    pub(super) fn assistant_manage(&mut self, pane: PaneId, agent: vendors::VendorId, kind: Option<Kind>, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx).filter(|tie| self.toolbox_here(pane, tie, cx)) else {
            return self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        };
        let card = agent.spec();
        let terminal = self.panes[&pane].terminal.read(cx);
        if card.key != tie.agent || !Self::assistant_agent_matches(terminal, &tie.agent)
            || kind.is_some_and(|kind| !matches!(card.customize.cell(kind), Cell::Has(_))) {
            return self.say_here(tr!("Open the assistant’s Thread and try again").to_string(), true, cx);
        }
        match kind {
            Some(kind) => cx.emit(WorkspaceEvent::Customize(Some(kind), Some(agent))),
            None => cx.emit(WorkspaceEvent::Tools),
        }
    }

    pub(super) fn assistant_toolbox(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx).filter(|tie| self.toolbox_here(pane, tie, cx)) else {
            return self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        };
        let Some(held) = self.panes.get(&pane) else { return };
        let terminal = held.terminal.read(cx);
        let Some(log) = terminal.chat() else {
            return self.say_here(tr!("Open the assistant’s Thread and try again").to_string(), true, cx);
        };
        let agent = vendors::by_key(&tie.agent).filter(|id| id.spec().key == tie.agent && Self::assistant_agent_matches(terminal, &tie.agent));
        let Some(agent) = agent else {
            return self.say_here(tr!("Open the assistant’s Thread and try again").to_string(), true, cx);
        };
        let mut rows = Vec::new();
        let live = log.ready && !log.over && !log.asleep && !log.waking && !log.agentless;
        if let Some((health, hidden)) = self.assistant_health_of(&tie.agent) {
            if hidden {
                rows.push(Row(tr!("Agent hidden in the agent menu").to_string(), "hidden", None));
            }
            for kind in [crate::agents_health::Kind::Installed, crate::agents_health::Kind::SignedIn] {
                let fact = health.fact(kind);
                rows.push(Row(format!("{} · {}", kind.label(), fact.grade.word()), kind.key(), None));
            }
        }
        if !live {
            rows.push(Row(tr!("Thread offline or starting").to_string(), "status", None));
        }
        rows.push(Row(tr!("Agent settings affect other Threads").to_string(), "scope", None));
        let card = agent.spec();
        rows.push(Row(tr!("Account connectors · Status unknown").to_string(), "connectors", None));
        if !matches!(card.customize.cell(Kind::Servers), Cell::Has(_)) {
            rows.push(Row(tr!("MCP configuration unavailable for this agent").to_string(), "servers-unavailable", None));
        }
        if !matches!(card.customize.cell(Kind::Skills), Cell::Has(_)) {
            rows.push(Row(tr!("Skill settings unavailable for this agent").to_string(), "skills-unavailable", None));
        }
        rows.push(Row(format!("{} · {}", card.display_name, tr!("Agent settings")), "agent", Some(Door::Agent)));
        for (kind, label, key) in [
            (Kind::Servers, tr!("Manage MCP servers"), "servers"),
            (Kind::Skills, tr!("Manage skills"), "skills"),
            (Kind::Commands, tr!("Manage commands"), "commands"),
        ] {
            if matches!(card.customize.cell(kind), Cell::Has(_)) {
                rows.push(Row(label.to_string(), key, Some(Door::Customize(kind))));
            }
        }
        rows.push(Row(tr!("Cursio tools · New Threads for all agents").to_string(), "tools", Some(Door::Tools)));
        rows.push(Row(tr!("Refresh Thread report").to_string(), "refresh", Some(Door::Refresh)));
        rows.push(Row(tr!("Back to assistant").to_string(), "back", Some(Door::Back)));

        let listed = names::reported(live, !log.voices.is_empty(), log.carried_by_fork, log.brief_rows.max(log.history));
        let root = terminal.cwd.clone().or_else(|| log.folder());
        let expected_root = root.clone();
        let who = log.who.clone();
        let who_at_open = who.clone();
        let session = terminal.session().map(str::to_owned);
        let at = window.mouse_position();
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let focus = window.focused(cx);
        cx.spawn_in(window, async move |this, cx| {
            let id = tie.assistant.as_str().to_owned();
            let restrictions = cx.background_executor().spawn(async move { access::blocked(&id) });
            let skills = cx.background_executor().spawn(async move {
                let own = crate::chat_offer::own_source(&who)?;
                let home = crate::os_paths::home_var().map(std::path::PathBuf::from)?;
                let root = root.as_deref().map(crate::disk::root_of);
                let found = crate::library::discover_native(root.as_deref(), &home);
                let for_agent = found.into_iter().filter(|item| {
                    item.source == crate::library::NativeSource::Project || item.source == own
                });
                let (skills, commands): (Vec<_>, Vec<_>) = for_agent.partition(|item| item.kind == crate::library::NativeKind::Skill);
                let commands = commands.into_iter().filter(|item| item.kind == crate::library::NativeKind::Command);
                let shortcuts = names::unique(skills.iter().map(|item| item.name.clone()).chain(commands.clone().map(|item| item.name)));
                Some((
                    shortcuts,
                    names::local_files(skills.into_iter().map(|item| (item.name, item.project_scoped))),
                    names::local_files(commands.map(|item| (item.name, item.project_scoped))),
                ))
            }).await;
            let restrictions = restrictions.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.toolbox_here(pane, &tie, cx) || window.focused(cx) != focus
                    || !Self::assistant_agent_matches(this.panes[&pane].terminal.read(cx), &tie.agent)
                    || this.panes[&pane].terminal.read(cx).session() != session.as_deref() {
                    return;
                }
                let terminal = this.panes[&pane].terminal.read(cx);
                let Some(log) = terminal.chat() else { return };
                if terminal.cwd.clone().or_else(|| log.folder()) != expected_root || log.who != who_at_open {
                    return;
                }
                let still_live = log.ready && !log.over && !log.asleep && !log.waking && !log.agentless;
                if still_live != live || listed != names::reported(still_live, !log.voices.is_empty(),
                    log.carried_by_fork, log.brief_rows.max(log.history)) {
                    return;
                }
                let (servers, mounted) = if listed {
                    names::inventory(log.mounts.toolbox_entries())
                } else {
                    (Vec::new(), Vec::new())
                };
                let chat = this.panes[&pane].chat.as_ref().filter(|_| live).map(|chat| chat.read(cx));
                let tools = chat.filter(|_| listed).and_then(|chat| chat.assistant_tools(cx));
                let called = chat.filter(|_| listed).map(|chat| names::unique(chat.assistant_called_servers()));
                let commands = names::unique(log.commands.iter().filter(|_| listed).map(|command| command.name.clone()));
                let (shortcuts, local_skills, local_commands) = match skills {
                    Some((shortcuts, skills, commands)) => (shortcuts, Some(skills), Some(commands)),
                    None => (Vec::new(), None, None),
                };
                if let Some(issue) = log.quiet_of(crate::chat::QuietKey::Tools).filter(|_| listed) {
                    rows.push(Row(issue.reason.clone(), "tools-reason", None));
                    rows.push(Row(issue.what_to_do.clone(), "tools-recovery", None));
                }
                let mut choices = Vec::new();
                if let Ok(blocked) = restrictions {
                    // A denial stays reachable after a server disappears or the agent goes offline.
                    let mut keys = blocked.clone();
                    // Mounts are grouped heuristically. Only offer the exact names
                    // that the permission consumer can match.
                    if listed {
                        keys.extend(log.mounts.toolbox_wire_names().filter_map(access::tool));
                        keys.extend(log.items.iter().rev().take_while(|row| !matches!(row, crate::chat::Item::Footer { .. }))
                            .filter_map(|row| match row {
                                crate::chat::Item::Ask(ask) if ask.what == crate::chat::AskKind::Permission => access::tool(&ask.title),
                                crate::chat::Item::Tool(tool) => access::tool(&tool.title),
                                _ => None,
                            }));
                    }
                    keys.extend(commands.iter().map(|name| format!("/{name}")));
                    keys.extend(shortcuts.into_iter().map(|name| format!("/{name}")));
                    for key in keys {
                        let denied = blocked.contains(&key);
                        let action = if denied { tr!("Blocked · Unblock") } else { tr!("Block") };
                        choices.push((format!("{action} · {key}"), Door::Change(key, denied)));
                    }
                } else {
                    rows.push(Row(tr!("Assistant permissions are unavailable. Reopen to retry.").to_string(), "access-error", None));
                }
                let sections = [
                    (tr!("MCP servers reported by this Thread"), listed.then_some(servers)),
                    (tr!("MCP servers used in this Thread"), called),
                    (tr!("Reported MCP tools"), listed.then_some(mounted)),
                    (tr!("Cursio tools at launch"), tools),
                    (tr!("Agent commands"), listed.then_some(commands)),
                    (tr!("Local skill files"), local_skills),
                    (tr!("Local command files"), local_commands),
                ];
                let popup = controls::build_menu(window, cx, Some(410.0), move |menu, _, _| {
                    let mut menu = menu.min_w(px(230.0));
                    let mut actions = Vec::new();
                    if !choices.is_empty() {
                        actions.push((tr!("This assistant · Slash commands and MCP permission requests").to_string(), "limits".to_owned(), None));
                        actions.extend(choices.into_iter().enumerate().map(|(index, (label, door))| {
                            (label, format!("access-{index}"), Some(door))
                        }));
                    }
                    let scoped = actions.len();
                    actions.extend(rows.into_iter().map(|Row(label, key, door)| (label, key.to_owned(), door)));
                    for (index, (label, key, door)) in actions.into_iter().enumerate() {
                        if index == scoped && scoped > 0 {
                            menu = menu.separator();
                        }
                        let enabled = door.is_some();
                        let state = match &door {
                            Some(Door::Change(_, true)) => Some(format!("assistant-toolbox-blocked-{index}")),
                            Some(Door::Change(_, false)) => Some(format!("assistant-toolbox-open-{index}")),
                            _ => None,
                        };
                        let item = controls::menu_item(move |_, _| {
                            let line = controls::menu_line(label.clone(), Default::default(), enabled, theme);
                            let line = match state.clone() {
                                Some(name) => probe::named(line, move || name),
                                None => line,
                            };
                            probe::named(line,
                                { let key = key.clone(); move || format!("assistant-toolbox-{key}") })
                        });
                        let Some(door) = door else {
                            menu = menu.item(item.disabled(true));
                            continue;
                        };
                        let owner = owner.clone();
                        let expected = tie.clone();
                        let expected_root = expected_root.clone();
                        let session = session.clone();
                        menu = menu.item(item.on_click(move |_, window, cx| {
                            owner.update(cx, |this, cx| {
                                this.close_tab_menu(window, cx);
                                if !this.toolbox_here(pane, &expected, cx)
                                    || !Self::assistant_agent_matches(this.panes[&pane].terminal.read(cx), &expected.agent)
                                    || this.panes[&pane].terminal.read(cx).session() != session.as_deref() {
                                    return this.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
                                }
                                let terminal = this.panes[&pane].terminal.read(cx);
                                if terminal.cwd.clone().or_else(|| terminal.chat().and_then(|log| log.folder())) != expected_root {
                                    return this.say_here(tr!("Open the assistant’s Thread and try again").to_string(), true, cx);
                                }
                                match &door {
                                    Door::Refresh => this.assistant_toolbox(pane, window, cx),
                                    Door::Change(key, denied) => {
                                        let result = access::toggle(expected.assistant.as_str(), key, *denied);
                                        let message = match result {
                                            Err(_) => tr!("Reopen to check access and try again."),
                                            Ok(()) if *denied => tr!("Block removed. Existing permissions still apply."),
                                            Ok(()) => tr!("Blocked for this assistant"),
                                        };
                                        this.say_here(message.to_string(), result.is_err(), cx);
                                        cx.notify();
                                    }
                                    Door::Customize(kind) => cx.emit(WorkspaceEvent::Customize(Some(*kind), Some(agent))),
                                    Door::Tools => cx.emit(WorkspaceEvent::Tools),
                                    Door::Agent => cx.emit(WorkspaceEvent::AgentSettings(agent)),
                                    Door::Back => this.focus_current(window, cx),
                                }
                            }).ok();
                        }));
                    }
                    for (index, (heading, list)) in sections.into_iter().enumerate() {
                        let title = match &list {
                            Some(items) if items.is_empty() => format!("{heading} · {}", tr!("None seen")),
                            Some(items) => format!("{heading} · {}", items.len()),
                            _ => format!("{heading} · {}", tr!("Not listed")),
                        };
                        menu = menu.separator().item(controls::menu_item(move |_, _| {
                            probe::named(controls::menu_line(title.clone(), Default::default(), false, theme),
                                move || format!("assistant-toolbox-section-{index}"))
                        }).disabled(true));
                        for (entry, name) in list.into_iter().flatten().enumerate() {
                            menu = menu.item(controls::menu_item(move |_, _| {
                                probe::named(controls::menu_line(name.clone(), Default::default(), false, theme),
                                    move || format!("assistant-toolbox-entry-{index}-{entry}"))
                            }).disabled(true));
                        }
                    }
                    menu
                });
                this.show_tab_menu("assistant-toolbox", None, at, popup, window, cx);
            });
        }).detach();
    }
}
