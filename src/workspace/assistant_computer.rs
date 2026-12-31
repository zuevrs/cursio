//! Read-only details for the assistant whose settings are open.
use super::*;
use super::assistants::Of;
use crate::assistants::agent::{self, Part, Standing, Unconfirmed};
use crate::assistants::record::{Assistant, Seat};
use crate::assistants::remote::{self, RemoteFault};
use crate::machines::Status;
use std::rc::Rc;
mod location;
pub(super) use location::{local, session_row};

/// A label for the local sidebar. A remote folder is only a grant on the
/// named computer, never a path for Finder, a local pane or a local worker.
pub(super) struct RemoteSummary<'a> {
    pub name: &'a str,
    pub status: Option<Status>,
    pub folder: Result<&'a str, RemoteFault>,
}

impl Workspace {
    pub(super) fn remote_summary<'a>(&self, one: &'a Assistant, cx: &gpui_kit::App) -> Option<RemoteSummary<'a>> {
        if one.host.is_empty() { return None }
        let machine = remote::configured_machine(&one.host, &self.config.machines);
        let status = machine.and_then(|m| self.remote_status(m, cx));
        Some(RemoteSummary { name: &one.host, status: status.ok(), folder: machine.and_then(|_| {
            if status == Err(RemoteFault::DuplicateMachine) { return Err(RemoteFault::DuplicateMachine) }
            remote::remote_folder(one)
        }) })
    }

    pub(super) fn remote_status(&self, machine: &crate::config::MachineConfig, cx: &gpui_kit::App) -> Result<Status, RemoteFault> {
        let machines = self.machines.read(cx);
        let mut named = machines.chips.iter().filter(|chip| chip.name.as_ref() == machine.name.as_str());
        let chip = named.next().ok_or(RemoteFault::Offline)?;
        if named.next().is_some() { return Err(RemoteFault::DuplicateMachine) }
        if machines.is_quiet(&machine.name) || chip.host.as_deref() != Some(machine.host.as_str()) {
            return Err(RemoteFault::Offline);
        }
        Ok(chip.status)
    }

    /// Reconnecting never carries a launch request. The next press must resolve a fresh plan.
    pub(super) fn reconnect_bot_computer(&mut self, id: &crate::assistants::id::AssistantId, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let Some(one) = people.get(id).filter(|one| one.is_active() && crate::assistants::opening::readable(&people)) else {
            return self.notice_error(RemoteFault::ChangedGrant.to_string(), cx);
        };
        let Ok(machine) = remote::configured_machine(&one.host, &self.config.machines) else {
            return cx.emit(WorkspaceEvent::AddComputer);
        };
        let machines = self.machines.read(cx);
        if let Some(ix) = machines.position(&one.host) {
            if machines.chips[ix].host.as_deref() != Some(machine.host.as_str())
                || machines.chips.iter().filter(|chip| chip.name.as_ref() == one.host.as_str()).count() != 1
            {
                return cx.emit(WorkspaceEvent::AddComputer);
            }
            self.machines.update(cx, |machines, cx| machines.reconnect(ix, cx));
        } else {
            cx.emit(WorkspaceEvent::OpenMachine(one.host.clone()));
        }
    }

    pub(super) fn remote_recovery(&mut self, id: crate::assistants::id::AssistantId, fault: RemoteFault,
        window: &mut Window, cx: &mut Context<Self>)
    {
        let people = self.assistants.store.read();
        let Some(one) = people.get(&id).filter(|one| !one.host.is_empty()) else {
            return self.notice_error(fault.to_string(), cx);
        };
        let name = crate::report::redact(&one.host).replace(char::is_control, " ");
        let mut detail = format!("{name} · {fault}");
        if fault == RemoteFault::MissingProgram {
            detail = format!("{name} · {} · {fault}", crate::assistants::lines::agent_name(&one.talks.agent));
        } else if fault == RemoteFault::MissingFolder && let Ok(root) = remote::remote_folder(one) {
            detail = format!("{name} · {} · {fault}", crate::report::redact(root));
        }
        #[derive(Clone, Copy)]
        enum Recovery { Reconnect, Computers, Projects, Retry }
        let mut choices = Vec::new();
        match fault {
            RemoteFault::Offline => choices.push((Recovery::Reconnect, "reconnect", tr!("Reconnect now"))),
            RemoteFault::DuplicateMachine | RemoteFault::UnconfiguredMachine => choices.push((Recovery::Computers, "computers", tr!("Open Computers"))),
            RemoteFault::ChangedGrant | RemoteFault::MissingFolder | RemoteFault::NoRemoteFolder if self.machine.is_none() =>
                choices.push((Recovery::Projects, "projects", tr!("Manage projects…"))),
            _ => {}
        }
        choices.push((Recovery::Retry, "retry", tr!("Retry")));
        let owner = cx.weak_entity();
        let theme = self.theme;
        let menu = controls::build_menu(window, cx, None, move |mut menu, _, menu_cx| {
            menu = menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(detail.clone(), Default::default(), false, theme),
                    || "assistant-remote-fault".into())
            }).disabled(true));
            for (action, key, label) in choices {
                let owner = owner.clone();
                let id = id.clone();
                let focus = menu.focus_handle(menu_cx);
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || format!("assistant-remote-{key}"))
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        if this.sidebar.menu_focus.as_ref() != Some(&focus) { return }
                        this.close_tab_menu(window, cx);
                        match action {
                            Recovery::Reconnect => this.reconnect_bot_computer(&id, cx),
                            Recovery::Computers => cx.emit(WorkspaceEvent::AddComputer),
                            Recovery::Projects => this.open_assistant_preferences(id.clone(), false, window, cx),
                            Recovery::Retry => this.retry_remote_bot(&id, window, cx),
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-remote-recovery", None, window.mouse_position(), menu, window, cx);
    }
}

#[derive(Clone)]
enum Action {
    Back,
    Retry,
    Projects,
    Copy(String),
    Show(String),
}

struct Row(String, String, Option<Action>);

#[derive(Eq, PartialEq)]
struct Details {
    revision: u64,
    talks: Seat,
    works: Option<Seat>,
    folders: Vec<(String, bool)>,
}

/// A named pane must still have its unique original conversation before
/// Settings can expose a folder or accept a review action.
pub(super) fn local_owner(people: &crate::assistants::snapshot::Snapshot, tie: &Of) -> bool {
    let Some(one) = people.get(&tie.assistant) else { return false };
    if !one.is_active() || !one.host.is_empty() || !tie.host.is_empty() || !tie.account.is_empty()
        || one.talks.agent != tie.agent { return false }
    let Some(id) = &tie.binding else { return true };
    let Some(binding) = one.bindings.iter().find(|binding| &binding.id == id) else { return false };
    binding.is_active() && binding.part == Part::Talks && binding.project == tie.project
        && binding.who.host == tie.host && binding.who.agent == tie.agent && binding.who.account == tie.account
        && binding.conversation.as_deref().and_then(|thread| people.sole_holder_of(thread))
            .is_some_and(|(owner, current)| owner.id == tie.assistant && current == binding)
}

impl Workspace {
    fn computer_details(&self, pane: PaneId, tie: &Of, cx: &gpui_kit::App) -> Option<Details> {
        if self.tabs.get(self.active)?.focused != pane {
            return None;
        }
        let people = self.assistants.store.read();
        if !crate::assistants::opening::readable(&people) {
            return None;
        }
        let one = people.get(&tie.assistant)?;
        if !location::local(self.machine.is_some(), &tie.host, &one.host)
            || !local_owner(&people, tie) || self.tie_of_pane(pane, &people, cx).as_ref() != Some(tie) {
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
        Some(Details { revision: one.revision, talks: one.talks.clone(), works: one.works.clone(), folders })
    }

    // Availability is a live observation, not part of the Project grant
    // compared at click time. Retry reads the window's current facts.
    fn computer_agent(&self, seat: &Seat, part: Part, rows: &mut Vec<Row>) {
        let (label, probe) = match part {
            Part::Talks => (tr!("Agent"), "agent"),
            Part::Works => (tr!("Agent that does its work"), "worker"),
        };
        let name = crate::assistants::lines::agent_name(&seat.agent);
        let safe = |text: &str| crate::report::redact(text).replace(char::is_control, " ");
        rows.push(Row(format!("{label} · {}", safe(&name)), probe.into(), None));
        match self.with_agent_facts(&seat.agent, |facts| agent::resolve(seat, part, facts)) {
            Standing::Blocked(stop) => {
                let reason = super::assistants::why_words(&stop.why, &name);
                rows.push(Row(safe(&reason), format!("{probe}-blocked"), None));
            }
            Standing::Ready(ready) if ready.unconfirmed.contains(&Unconfirmed::Health) => {
                rows.push(Row(tr!("Not checked").into(), format!("{probe}-unchecked"), None));
            }
            Standing::Ready(_) => {}
        }
    }

    // A missing root can invalidate a live tie. Its saved binding can still
    // identify the settings to repair. Only computer_details authorizes paths.
    fn computer_target(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Of> {
        if self.machine.is_some() || self.tabs.get(self.active)?.focused != pane {
            return None;
        }
        let held = self.panes.get(&pane)?;
        let people = self.assistants.store.read();
        if !crate::assistants::opening::readable(&people) {
            return None;
        }
        let terminal = held.terminal.read(cx);
        let tie = self.tie_of_pane(pane, &people, cx).or_else(|| {
            let (one, binding) = people.sole_holder_of(terminal.session()?)?;
            if !one.is_active() || self.assistant_waits_for_tie(pane)
                || !binding.is_active() || binding.part != crate::assistants::agent::Part::Talks
                || !binding.who.account.is_empty() || one.talks.agent != binding.who.agent
                || !location::local(self.machine.is_some(), &binding.who.host, &one.host)
                || !Self::assistant_agent_matches(terminal, &binding.who.agent) {
                return None;
            }
            Some(Of {
                assistant: one.id.clone(),
                project: binding.project.clone(),
                host: binding.who.host.clone(),
                agent: binding.who.agent.clone(),
                account: binding.who.account.clone(),
                binding: Some(binding.id.clone()),
            })
        })?;
        // A saved session may have been reassigned while Settings was open.
        // Even the repair route must stay with this pane's original Project.
        if !location::same_scope(terminal.draft_scope(), tie.assistant.as_str(), tie.project.as_str()) {
            return None;
        }
        held.chat.as_ref()?.read(cx).assistant_settings_visible(tie.assistant.as_str()).then_some(tie)
    }

    pub(super) fn assistant_computer(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.computer_target(pane, cx) else {
            return self.computer_unavailable(window, cx);
        };
        self.computer_page(pane, &tie, window, cx);
    }

    // Without a unique owner, reopen settings from the sidebar.
    fn computer_unavailable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let help = if self.machine.is_some() {
            tr!("Reconnect to the assistant’s original computer")
        } else {
            tr!("Open Settings from the assistant’s sidebar menu")
        }.to_string();
        let menu = controls::build_menu(window, cx, None, move |menu, _, _| {
            menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Computer unavailable"), Default::default(), false, theme),
                    || "assistant-computer-unavailable".to_string())
            }).disabled(true)).item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(help.clone(), Default::default(), false, theme),
                    || "assistant-computer-resolution".to_string())
            }).disabled(true))
        });
        self.show_tab_menu("assistant-computer-menu", None, window.mouse_position(), menu, window, cx);
    }

    fn computer_page(&mut self, pane: PaneId, tie: &Of, window: &mut Window, cx: &mut Context<Self>) {
        let details = self.computer_details(pane, tie, cx).map(Rc::new);
        let mut rows = vec![
            Row(tr!("Back").into(), "back".into(), Some(Action::Back)),
            Row(tr!("Retry").into(), "retry".into(), Some(Action::Retry)),
        ];
        if let Some(info) = &details {
            let machine = crate::machines::this_mac();
            rows.push(Row(tr!("This computer").into(), "local".into(), None));
            if !machine.trim().is_empty() && !machine.chars().any(char::is_control) {
                rows.push(Row(crate::report::redact(&machine), "host".into(), None));
            }
            self.computer_agent(&info.talks, Part::Talks, &mut rows);
            if let Ok(profile) = crate::accounts::valid_profile_name(&tie.account)
                && profile.len() <= 32 && crate::report::redact(profile) == profile {
                rows.push(Row(format!("{} · {}", tr!("Agent account"), profile), "account".into(), None));
            }
            self.computer_agent(info.works.as_ref().unwrap_or(&info.talks), Part::Works, &mut rows);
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
        rows.insert(1, Row(tr!("Projects").into(), "projects".into(), Some(Action::Projects)));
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
                        if this.computer_target(pane, cx).as_ref() != Some(&tie) {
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
                            Action::Projects => this.open_assistant_preferences(tie.assistant.clone(), false, window, cx),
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
