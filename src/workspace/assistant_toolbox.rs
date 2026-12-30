//! A snapshot on demand. A launch scope is never evidence that a connector accepted it.
use super::*;
use crate::assistants::store::Store;
use crate::vendors::{self, customize::{Cell, Kind}};

pub(crate) mod names;
pub(crate) mod access;
pub(super) mod worker;

#[derive(Clone)]
enum Door {
    Group(names::Group),
    Agent,
    Advanced,
    Back,
    Refresh,
    Search,
    Reset,
    Launch,
    Change(String, bool, names::Group),
}

struct Row(String, &'static str, Option<Door>);

#[derive(Default)]
struct Rules {
    query: String,
    filter: Option<names::Group>,
    reset: Option<(u64, access::Policy)>,
}

// Only the current Thread's mount report describes its servers. Configured tools
// and earlier calls are useful in the detailed report, never a connection status.
fn overview(servers: Option<&[String]>, available: bool, editable: bool) -> Vec<(String, String, Option<Door>)> {
    let mut actions = Vec::new();
    if available {
        actions.push((tr!("Cursio tools").to_owned(), "launch".to_owned(), editable.then_some(Door::Launch)));
        if !editable {
            actions.push((tr!("Reopen the saved Thread to verify the assistant and Project.").to_owned(), "unbound".into(), None));
        }
    } else {
        actions.push((tr!("Assistant permissions are unavailable. Retry").to_owned(), "access-error".into(), Some(Door::Refresh)));
    }
    let status = match servers {
        None => Some(tr!("Not listed")),
        Some([]) => Some(tr!("None seen")),
        Some(_) => None,
    };
    let heading = match status {
        Some(status) => format!("{} · {status}", tr!("MCP servers")),
        None => tr!("MCP servers").to_owned(),
    };
    actions.push((heading, "section-0".into(), None));
    for (index, server) in servers.into_iter().flatten().enumerate() {
        actions.push((server.clone(), format!("entry-0-{index}"), None));
    }
    actions.push((tr!("Advanced tool rules…").to_owned(), "advanced".into(), Some(Door::Advanced)));
    actions
}

// Do not re-enter Workspace during a queued send. The persisted conversation
// must still identify exactly the same local assistant, provider and project.
pub(crate) fn bound_owner(store: &Store, terminal: &crate::terminal::Terminal, shown: Option<(&str, &str, Option<&str>)>) -> Option<String> {
    if let Some(task) = &terminal.assistant_worker {
        return shown.is_none().then(|| worker::owner(terminal, task)).flatten();
    }
    let scope = terminal.draft_scope()?;
    let session = terminal.session()?;
    let provider = Workspace::assistant_provider(terminal)?;
    let folder = terminal.chat()?.folder()?;
    let seen = store.read();
    let (id, project) = crate::assistants::reopen::draft_owner(&seen, session, provider, &folder)?;
    if !worker::model_matches(terminal, seen.get(id)?.talks.model.as_deref()) {
        return None;
    }
    if scope != format!("{}:{}", id.as_str(), project.as_str()) {
        return None;
    }
    if let Some((owner, place, binding)) = shown {
        let active = seen.get(id)?.bindings.iter().find(|tie| tie.is_active() && tie.who.agent == provider
            && tie.who.host.is_empty() && tie.conversation.as_deref() == Some(session))?;
        if owner != id.as_str() || place != project.as_str() || binding != Some(active.id.as_str()) {
            return None;
        }
    }
    Some(id.as_str().to_owned())
}

// Include the permission requests and configured launch scope in the same
// snapshot as the roster. An open menu cannot authorize an edit for a stale row.
fn reported_tools(log: &crate::chat::ChatLog, configured: Option<&[String]>) -> std::collections::BTreeSet<String> {
    let mounted = log.mounts.toolbox_wire_names().filter_map(access::tool);
    let local = configured.into_iter().flatten().filter_map(|name| access::named_tool(crate::mcp_setup::NAME, name));
    // A completed call is historical evidence. A pending permission can
    // still be blocked even if the adapter has withdrawn the tool meanwhile.
    let withdrawn = log.mounts.toolbox_withdrawn().filter_map(access::tool).collect();
    let requested = log.items.iter().rev().take_while(|row| !matches!(row, crate::chat::Item::Footer { .. }))
        .filter_map(|row| match row {
            crate::chat::Item::Ask(ask) if ask.what == crate::chat::AskKind::Permission => access::tool(&ask.title)
                .filter(|key| ask.answer.is_none() || access::blocking_key(&withdrawn, key).is_none()),
            crate::chat::Item::Tool(tool) => access::tool(&tool.title)
                .filter(|key| access::blocking_key(&withdrawn, key).is_none()),
            _ => None,
        });
    mounted.chain(local).chain(requested).collect()
}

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

    pub(super) fn assistant_manage(&mut self, pane: PaneId, agent: vendors::VendorId, kind: Option<Kind>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx).filter(|tie| self.toolbox_here(pane, tie, cx)) else {
            return self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        };
        let card = agent.spec();
        let terminal = self.panes[&pane].terminal.read(cx);
        if card.key != tie.agent || !Self::assistant_agent_matches(terminal, &tie.agent)
            || kind.is_some_and(|kind| !matches!(card.customize.cell(kind), Cell::Has(_))) {
            return self.say_here(tr!("Open the assistant’s Thread and try again").to_string(), true, cx);
        }
        let group = match kind {
            Some(Kind::Skills) => names::Group::Skill,
            Some(Kind::Commands) => names::Group::Command,
            _ => names::Group::Mcp,
        };
        self.toolbox_report(pane, Some(Rules { filter: Some(group), ..Default::default() }), window, cx);
    }

    pub(super) fn assistant_toolbox(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.toolbox_report(pane, None, window, cx);
    }

    pub(super) fn assistant_tool_rules(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.toolbox_report(pane, Some(Rules::default()), window, cx);
    }

    fn toolbox_report(&mut self, pane: PaneId, rules: Option<Rules>, window: &mut Window, cx: &mut Context<Self>) {
        let compact = rules.is_none();
        let Rules { query, filter, reset } = rules.unwrap_or_default();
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
        let card = agent.spec();
        rows.push(Row(tr!("Account connectors · Status unknown").to_string(), "connectors", None));
        if !matches!(card.customize.cell(Kind::Servers), Cell::Has(_)) {
            rows.push(Row(tr!("MCP configuration unavailable for this agent").to_string(), "servers-unavailable", None));
        }
        if !matches!(card.customize.cell(Kind::Skills), Cell::Has(_)) {
            rows.push(Row(tr!("Skill settings unavailable for this agent").to_string(), "skills-unavailable", None));
        }
        rows.push(Row(format!("{} · {}", card.display_name, tr!("Agent settings")), "agent", Some(Door::Agent)));
        let owner_name = self.assistants_seen().snapshot.get(&tie.assistant).map(|one| one.name.clone()).unwrap_or_default();
        for (group, label, key) in [
            (names::Group::Mcp, tr!("Manage MCP servers"), "servers"),
            (names::Group::Skill, tr!("Manage skills"), "skills"),
            (names::Group::Command, tr!("Manage commands"), "commands"),
        ] {
            rows.push(Row(format!("{label} · {}", owner_name), key, Some(Door::Group(group))));
        }
        // Global defaults are context only. No assistant action opens a vendor editor.
        rows.push(Row(tr!("Agent settings affect other Threads").to_string(), "scope", None));
        rows.push(Row(tr!("Cursio tools · New Threads for all agents").to_string(), "tools", None));
        rows.push(Row(tr!("Refresh Thread report").to_string(), "refresh", Some(Door::Refresh)));
        rows.push(Row(tr!("Back to assistant").to_string(), "back", Some(Door::Back)));

        let listed = names::reported(live, !log.voices.is_empty(), log.carried_by_fork, log.brief_rows.max(log.history));
        let root = terminal.cwd.clone().or_else(|| log.folder());
        let expected_root = root.clone();
        let who = log.who.clone();
        let who_at_open = who.clone();
        let session = terminal.session().map(str::to_owned);
        let revision = self.assistants.store.read().revision();
        let at = window.mouse_position();
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let focus = window.focused(cx);
        cx.spawn_in(window, async move |this, cx| {
            let id = tie.assistant.as_str().to_owned();
            let restrictions = cx.background_executor().spawn(async move { access::blocked(&id) });
            let skills = cx.background_executor().spawn(async move {
                if compact { return None }
                let own = crate::chat_offer::own_source(&who);
                let home = crate::os_paths::home_var().map(std::path::PathBuf::from)?;
                let root = root.as_deref().map(crate::disk::root_of);
                let found = crate::library::discover_native(root.as_deref(), &home);
                // The composer can also attach a shortcut from a different
                // agent. Use its visibility rules and retain only the name.
                let attachments = names::unique(crate::chat_offer::skills(&found, &who).into_iter()
                    .filter(|skill| skill.foreign).map(|skill| skill.name));
                let for_agent = found.into_iter().filter(|item| {
                    item.source == crate::library::NativeSource::Project || Some(item.source) == own
                });
                let (skills, commands): (Vec<_>, Vec<_>) = for_agent.partition(|item| item.kind == crate::library::NativeKind::Skill);
                let commands = commands.into_iter().filter(|item| item.kind == crate::library::NativeKind::Command);
                let shortcuts = names::unique(skills.iter().map(|item| item.name.clone()).chain(commands.clone().map(|item| item.name)));
                Some((
                    shortcuts, attachments,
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
                    names::inventory(&log.mounts.toolbox_entries())
                } else {
                    (Vec::new(), Vec::new())
                };
                let chat = this.panes[&pane].chat.as_ref().filter(|_| live).map(|chat| chat.read(cx));
                let configured = chat.filter(|_| listed).and_then(|chat| chat.assistant_tools(cx));

                let called = chat.filter(|_| listed).map(|chat| names::unique(chat.assistant_called_servers()));
                let commands = names::unique(log.commands.iter().filter(|_| listed).map(|command| command.name.clone()));
                let (shortcuts, attachments, local_skills, local_commands) = match skills {
                    Some((shortcuts, attachments, skills, commands)) => (shortcuts, Some(attachments), Some(skills), Some(commands)),
                    None => (Vec::new(), None, None, None),
                };
                if let Some(issue) = log.quiet_of(crate::chat::QuietKey::Tools).filter(|_| listed) {
                    rows.push(Row(issue.reason.clone(), "tools-reason", None));
                    rows.push(Row(issue.what_to_do.clone(), "tools-recovery", None));
                }
                let snapshot = restrictions.as_ref().ok().cloned().map(std::rc::Rc::new);
                let confirm = reset.is_some();
                if let Some((before, policy)) = &reset
                    && (*before != revision || snapshot.as_deref() != Some(policy)) {
                    return this.say_here(tr!("Access changed. Reopen to review and retry.").to_string(), true, cx);
                }
                let editable = tie.binding.as_ref().is_some_and(|binding| {
                    let owner = (tie.assistant.as_str(), tie.project.as_str(), Some(binding.as_str()));
                    bound_owner(&this.assistants.store, terminal, Some(owner)).is_some()
                });
                let advertised = std::rc::Rc::new((
                    commands.clone(),
                    reported_tools(log, configured.as_deref()),
                ));
                let off = snapshot.as_ref().is_some_and(|policy| policy.blocks_launch_tools());
                let mut launch_action = None;
                let mut choices = Vec::new();
                let mut reset_action = None;
                let summary = compact.then(|| overview(listed.then_some(servers.as_slice()), restrictions.is_ok(), editable));
                if !compact && let Ok(blocked) = restrictions {
                    // A denial stays reachable after a server disappears or the agent goes offline.
                    let mut keys = blocked.keys.clone();
                    keys.remove(access::NO_LAUNCH_TOOLS);
                    let label = if off {
                        tr!("Next launch · Cursio tools off · Restore inheritance")
                    } else {
                        tr!("Next launch · Cursio tools inherited · Turn off")
                    };
                    launch_action = Some((label.to_string(), "launch".to_owned(), editable.then_some(Door::Launch)));
                    // Mounts are grouped heuristically. Only offer the exact names
                    // that the permission consumer can match.
                    if listed {
                        keys.extend(advertised.1.iter().cloned());
                    }
                    keys.extend(commands.iter().map(|name| format!("/{name}")));
                    keys.extend(attachments.iter().flatten().map(|name| format!("/{name}")));
                    keys.extend(shortcuts.into_iter().map(|name| format!("/{name}")));
                    if !editable {
                        rows.insert(0, Row(tr!("Reopen the saved Thread to verify the assistant and Project.").to_string(), "unbound", None));
                    }
                    let mut skills = local_skills.clone().unwrap_or_default();
                    skills.extend(attachments.iter().flatten().cloned());
                    for group in [names::Group::Mcp, names::Group::Skill, names::Group::Command] {
                        if filter.is_some_and(|wanted| wanted != group) { continue }
                        let mut heading = true;
                        for key in &keys {
                            if names::group(key, &skills) != group || !names::matches_query(key, &query) {
                                continue;
                            }
                            let saved = access::blocking_key(&blocked.keys, key);
                            let denied = saved.is_some();
                            // Show the stored row once. A filtered alias must still
                            // lead to the specific block the person can remove.
                            if saved.is_some_and(|original| original != key && names::matches_query(original, &query)) {
                                continue;
                            }
                            if heading {
                                let label = match group {
                                    names::Group::Mcp => tr!("MCP permission requests"),
                                    names::Group::Skill => tr!("Skill shortcuts"),
                                    names::Group::Command => tr!("Slash commands"),
                                };
                                choices.push((label.to_string(), None));
                                heading = false;
                            }
                            let action = match (denied, editable) {
                                (true, true) => tr!("Blocked · Restore inheritance"),
                                (false, true) => tr!("Inherited · Block"),
                                (true, false) => tr!("Blocked"),
                                (false, false) => tr!("Inherited"),
                            };
                            let original = saved.unwrap_or(key);
                            let label = if original == key { key.clone() } else { format!("{key} ({original})") };
                            choices.push((format!("{action} · {label}"), editable.then(|| Door::Change(original.to_owned(), denied, group))));
                        }
                    }
                    if choices.is_empty() && (!query.is_empty() || filter.is_some()) {
                        rows.insert(0, Row(tr!("No matching shortcuts or requests").to_string(), "no-match", None));
                    }
                    if editable && !blocked.keys.is_empty() {
                        let label = if confirm { tr!("Confirm removing all assistant blocks") } else { tr!("Reset to inherited access…") };
                        reset_action = Some((label.to_string(), "reset".to_owned(), Some(Door::Reset)));
                    }
                } else if !compact {
                    rows.insert(0, Row(tr!("Assistant permissions are unavailable. Retry").to_string(), "access-error", Some(Door::Refresh)));
                }
                rows.push(Row(tr!("Running Threads keep their launch tools. Skill blocks apply to slash commands.").to_string(), "read-only", None));
                let sections = [
                    (tr!("MCP servers reported by this Thread"), listed.then_some(servers)),
                    (tr!("MCP servers used in this Thread"), called),
                    (tr!("Reported MCP tools"), listed.then_some(mounted)),
                    (tr!("Cursio tools configured for this Thread · Connection unverified"), configured),
                    (tr!("Agent commands"), listed.then_some(commands)),
                    (tr!("Local skill files"), local_skills),
                    (tr!("Local command files"), local_commands),
                    (tr!("Shortcuts that attach a file"), attachments),
                ];
                let popup = controls::build_menu(window, cx, Some(410.0), move |menu, _, _| {
                    let mut menu = menu.min_w(px(230.0));
                    let mut actions = summary.unwrap_or_else(|| vec![
                        (tr!("Search tools and shortcuts…").to_string(), "search".to_owned(), Some(Door::Search)),
                        (tr!("Inherited access follows agent rules and approvals").to_string(), "inherit".to_owned(), None),
                    ]);
                    if filter.is_some() || !query.is_empty() {
                        actions.push((tr!("Show all").to_string(), "clear".to_owned(), Some(Door::Refresh)));
                    }
                    if confirm {
                        actions.push((tr!("Back to assistant").to_string(), "cancel".to_owned(), Some(Door::Back)));
                    }
                    actions.extend(launch_action);
                    actions.extend(reset_action);
                    if !choices.is_empty() {
                        actions.push((tr!("This assistant · Slash commands and MCP permission requests").to_string(), "limits".to_owned(), None));
                        actions.extend(choices.into_iter().enumerate().map(|(index, (label, door))| {
                            (label, format!("access-{index}"), door)
                        }));
                    }
                    let scoped = actions.len();
                    if !compact {
                        actions.extend(rows.into_iter().map(|Row(label, key, door)| (label, key.to_owned(), door)));
                    }
                    let mut probed = std::collections::BTreeSet::new();
                    for (index, (label, key, door)) in actions.into_iter().enumerate() {
                        if (index == scoped && scoped > 0) || (compact && matches!(key.as_str(), "section-0" | "advanced")) {
                            menu = menu.separator();
                        }
                        let enabled = door.is_some();
                        let state = match &door {
                            Some(Door::Launch) if off => Some("assistant-toolbox-launch-off".to_owned()),
                            Some(Door::Launch) => Some("assistant-toolbox-launch-inherited".to_owned()),
                            Some(Door::Reset) if confirm => Some("assistant-toolbox-confirm-reset".to_owned()),
                            Some(Door::Change(_, true, _)) => Some(format!("assistant-toolbox-blocked-{index}")),
                            Some(Door::Change(_, false, _)) => Some(format!("assistant-toolbox-open-{index}")),
                            _ => None,
                        };
                        let target = if let Some(Door::Change(_, denied, group)) = &door {
                            let kind = match group {
                                names::Group::Mcp => "tool",
                                names::Group::Skill => "skill",
                                names::Group::Command => "command",
                            };
                            let status = if *denied { "blocked" } else { "open" };
                            probed.insert((kind, status)).then(|| format!("assistant-toolbox-{kind}-{status}"))
                        } else { None };
                        let look = if compact && key == "launch" {
                            let status = if off { tr!("Off") } else { tr!("Enabled") };
                            controls::MenuLook {
                                icon: Some(if off { assets::BLANK } else { assets::CHECK }),
                                note: Some(format!("{} · {status}", tr!("Next launch")).into()),
                                ..Default::default()
                            }
                        } else if compact && key.starts_with("entry-0-") {
                            controls::MenuLook { note: Some(tr!("Reported by Thread").into()), ..Default::default() }
                        } else if matches!(door, Some(Door::Advanced)) {
                            controls::MenuLook { icon: Some(assets::CHEVRON_RIGHT), ..Default::default() }
                        } else {
                            controls::MenuLook::default()
                        };
                        let item = controls::menu_item(move |_, _| {
                            let line = controls::menu_line(label.clone(), look.clone(), enabled, theme);
                            let line = match state.clone() {
                                Some(name) => probe::named(line, move || name),
                                None => line,
                            };
                            let line = match target.clone() {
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
                        let snapshot = snapshot.clone();
                        let advertised = advertised.clone();
                        let query = query.clone();
                        let who = who_at_open.clone();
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
                                    Door::Refresh if compact => this.assistant_toolbox(pane, window, cx),
                                    Door::Refresh | Door::Advanced => this.toolbox_report(pane, Some(Rules::default()), window, cx),
                                    Door::Search => {
                                        use crate::palette::{Ask, Palette, PaletteEvent};
                                        let ask = Ask {
                                            what: "assistant-toolbox-filter",
                                            state: String::new(),
                                            hint: tr!("Filter by name or server").to_string(),
                                            preset: query.clone(),
                                        };
                                        let theme = this.theme;
                                        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
                                        let tie = expected.clone();
                                        this.show_palette(palette.clone(), window, cx);
                                        cx.subscribe_in(&palette, window, move |this, _, event: &PaletteEvent, window, cx| {
                                            if let PaletteEvent::Answer { what: "assistant-toolbox-filter", text, .. } = event
                                                && this.toolbox_here(pane, &tie, cx) {
                                                let rules = Rules { query: text.trim().to_lowercase(), filter, reset: None };
                                                this.toolbox_report(pane, Some(rules), window, cx);
                                            }
                                        }).detach();
                                    }
                                    Door::Launch | Door::Change(..) | Door::Reset => {
                                        let Some(policy) = snapshot.as_deref() else { return };
                                        let id = expected.assistant.as_str();
                                        let current = || {
                                            this.toolbox_here(pane, &expected, cx)
                                                && this.assistants.store.read().revision() == revision
                                                && expected.binding.as_ref().is_some_and(|binding| {
                                                    bound_owner(&this.assistants.store, terminal, Some((id, expected.project.as_str(), Some(binding.as_str())))).is_some()
                                                })
                                                && terminal.chat().is_some_and(|log| log.who == who
                                                    && (!listed || (names::unique(log.commands.iter().map(|command| command.name.clone())) == advertised.0
                                                        && reported_tools(log, this.panes[&pane].chat.as_ref()
                                                            .and_then(|chat| chat.read(cx).assistant_tools(cx)).as_deref()) == advertised.1))
                                                    && (log.ready && !log.over && !log.asleep && !log.waking && !log.agentless) == live
                                                    && names::reported(live,
                                                        !log.voices.is_empty(), log.carried_by_fork, log.brief_rows.max(log.history)) == listed)
                                        };
                                        if matches!(door, Door::Reset) && !confirm {
                                            if current() && access::blocked(id).as_ref() == Ok(policy) {
                                                let rules = Rules { reset: Some((revision, policy.clone())), ..Default::default() };
                                                return this.toolbox_report(pane, Some(rules), window, cx);
                                            }
                                            return this.say_here(tr!("Access changed. Reopen to review and retry.").to_string(), true, cx);
                                        }
                                        let key = match &door {
                                            Door::Launch => Some(access::NO_LAUNCH_TOOLS),
                                            Door::Change(key, ..) => Some(key.as_str()),
                                            _ => None,
                                        };
                                        let result = access::apply(id, policy, key, current);
                                        let message = match result {
                                            Err(_) => tr!("Access conflict or save failure. Reopen to retry."),
                                            Ok(()) if matches!(door, Door::Launch) => tr!("Saved for the next assistant launch"),
                                            Ok(()) if matches!(door, Door::Change(_, false, _)) => tr!("Blocked for this assistant"),
                                            Ok(()) => tr!("Block removed. Existing permissions still apply."),
                                        };
                                        this.say_here(message.to_string(), result.is_err(), cx);
                                        cx.notify();
                                    }
                                    Door::Group(group) => {
                                        let rules = Rules { filter: Some(*group), ..Default::default() };
                                        this.toolbox_report(pane, Some(rules), window, cx);
                                    }
                                    Door::Agent => this.open_assistant_preferences(expected.assistant.clone(), true, window, cx),
                                    Door::Back => this.focus_current(window, cx),
                                }
                            }).ok();
                        }));
                    }
                    if compact { return menu }
                    for (index, (heading, mut list)) in sections.into_iter().enumerate() {
                        if let Some(items) = &mut list {
                            items.retain(|name| names::matches_query(name, &query));
                        }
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

#[test]
fn overview_keeps_individual_rules_behind_advanced_and_requires_a_bound_owner() {
    let (servers, _) = names::inventory(&[("docs".into(), vec!["search".into(), "fetch".into()])]);
    let actions = overview(Some(&servers), true, true);
    assert_eq!(actions.iter().filter(|(label, _, _)| label == "docs").count(), 1);
    let mut doors = actions.iter().filter_map(|(_, _, door)| door.as_ref());
    assert!(matches!(doors.next(), Some(Door::Launch)));
    assert!(matches!(doors.next(), Some(Door::Advanced)));
    assert!(doors.next().is_none());
    for (available, editable) in [(false, true), (true, false)] {
        let actions = overview(None, available, editable);
        assert!(!actions.iter().any(|(_, _, door)| matches!(door, Some(Door::Launch | Door::Change(..) | Door::Reset))));
        assert!(actions.iter().any(|(_, _, door)| matches!(door, Some(Door::Advanced))));
    }
}

#[cfg(test)]
mod isolation_tests;
