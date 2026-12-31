//! A snapshot on demand. A launch scope is never evidence that a connector accepted it.
use super::*;
use crate::assistants::{connectors::{self, BotMcpServer, Change, Diagnostic, McpCheckStatus, Source, Transport}, record::Assistant};
use crate::assistants::store::Store;
use crate::vendors::{self, customize::{Cell, Kind}};

pub(crate) mod names;
pub(crate) mod access;
pub(super) mod worker;

#[derive(Clone)]
enum Door {
    Connector(ConnectorAction),
    Group(names::Group),
    Agent,
    Advanced,
    Back,
    Refresh,
    Search,
    Reset,
    Launch,
    Servers,
    Change(String, bool, names::Group),
}

#[derive(Clone)]
pub(super) enum ConnectorAction {
    Change(Change),
    Server(Option<BotMcpServer>),
    Field(BotMcpServer, ServerField),
    AllowHost,
    Paths,
}

#[derive(Clone, Copy)]
pub(super) enum ServerField { Command, Args, Variables }

impl ServerField {
    fn prompt(self, server: &BotMcpServer) -> (&'static str, String) {
        match (self, &server.transport) {
            (Self::Command, Transport::Stdio { command, .. }) => (tr!("Command"), command.clone()),
            (Self::Args, Transport::Stdio { args, .. }) => (tr!("Options"), args.join(" ")),
            (Self::Variables, Transport::StreamableHttp { .. }) => (tr!("Variable name only"), server.env_var_names.join(" ")),
            _ => (tr!("Variables it reads, like MY_API_KEY (names only)"), server.env_var_names.join(" ")),
        }
    }

    fn edit(self, mut server: BotMcpServer, text: &str) -> Change {
        let words = || text.split_whitespace().map(str::to_owned).collect();
        match (self, &mut server.transport) {
            (Self::Command, Transport::Stdio { command, .. }) => *command = text.trim().into(),
            (Self::Args, Transport::Stdio { args, .. }) => *args = words(),
            (Self::Variables, _) => server.env_var_names = words(),
            _ => {}
        }
        Change::Edit(server)
    }
}

// A saved note is replayed after restart. Keep pending changes only for
// the lifetime of the running connection and release both observers with it.
#[derive(Default)]
struct PendingServers(std::collections::HashMap<u64, PendingRun>);
impl gpui_kit::Global for PendingServers {}

struct PendingRun {
    names: std::collections::BTreeSet<String>,
    _subscriptions: [gpui_kit::Subscription; 2],
}

fn mark_pending(terminal: &gpui_kit::Entity<crate::terminal::Terminal>, names: std::collections::BTreeSet<String>,
    cx: &mut gpui_kit::App)
{
    if names.is_empty() { return }
    let id = terminal.entity_id().as_u64();
    let current = terminal.read(cx);
    let Some(log) = current.chat().filter(|log| log.ready && !log.over && !log.asleep) else { return };
    let Some(session) = current.session().map(str::to_owned) else { return };
    let replays = log.replays;
    if let Some(run) = cx.default_global::<PendingServers>().0.get_mut(&id) {
        run.names.extend(names);
        return;
    }
    let watch = cx.observe(terminal, move |terminal, cx| {
        let current = terminal.read(cx);
        if current.session() != Some(session.as_str())
            || !current.chat().is_some_and(|log| log.ready && !log.over && !log.asleep && log.replays == replays) {
            cx.default_global::<PendingServers>().0.remove(&id);
        }
    });
    let close = cx.observe_release(terminal, move |_, cx| { cx.default_global::<PendingServers>().0.remove(&id); });
    cx.default_global::<PendingServers>().0.insert(id, PendingRun { names, _subscriptions: [watch, close] });
}

/// The Thread owns these observations. Keep only the latest result for each
/// name and never put a provider's failure text into a setting or menu.
fn session_report(log: &crate::chat::ChatLog, reported: &[String]) -> std::collections::BTreeMap<String, Diagnostic> {
    use crate::chat::{Detail, Item, ToolState};
    let mut report: std::collections::BTreeMap<_, _> = reported.iter().map(|name| (name.clone(), Diagnostic::Reported)).collect();
    for row in log.items.iter().skip(log.history.max(log.brief_rows)) {
        match row {
            Item::Tool(tool) => {
                let Some((name, _)) = crate::chat_tools::server_and_tool(&tool.title) else { continue };
                let result = match tool.state {
                    ToolState::Done => Diagnostic::Succeeded,
                    ToolState::Failed if tool.details.iter().chain(&tool.whole).any(|line|
                        matches!(line, Detail::Output(text) if Diagnostic::failure(text) == Diagnostic::NeedsAuth)) => Diagnostic::NeedsAuth,
                    _ => continue,
                };
                if let Some(name) = names::identifier(name).filter(|id| id == name) {
                    report.insert(name, result);
                }
            }
            Item::Note { text, .. } => {
                if let Some((name, issue)) = Diagnostic::from_note(text) {
                    report.insert(name.to_owned(), issue);
                }
            }
            _ => {}
        }
    }
    report
}

fn connector_rows(one: &Assistant, report: &std::collections::BTreeMap<String, Diagnostic>, blocked: bool)
    -> Vec<(String, Option<ConnectorAction>)>
{
    use ConnectorAction::{AllowHost, Field, Paths, Server};
    let Ok(settings) = one.bot_settings() else {
        return vec![(tr!("Check the assistant’s tools and routing settings.").into(), None)];
    };
    let config = settings.connectors;
    let mut rows = vec![(tr!("Configured for this assistant · Local checks only").into(), None),
        (tr!("Add MCP server…").into(), Some(Server(None)))];
    let change = |action| Some(ConnectorAction::Change(action));
    for server in &config.servers {
        let status = match server.last_check {
            Some(McpCheckStatus::CommandFound) => tr!("Command found"),
            Some(McpCheckStatus::CommandMissing) => tr!("Command not found"),
            Some(McpCheckStatus::ValidUrl) => tr!("Valid URL"),
            None => tr!("Not checked"),
        };
        let name = &server.name;
        let toggle = if server.enabled { tr!("Disable") } else { tr!("Enable") };
        let collision = config.collision(name, Source::Bot);
        let mut status = if let Some(issue) = &collision {
            format!("{} · {}", tr!("Skipped"), issue.words())
        } else if blocked {
            tr!("Blocked").to_owned()
        } else if (server.enabled || server.last_check.is_some()) && let Some(issue) = server.preflight() {
            issue.words()
        } else {
            status.to_owned()
        };
        if collision.is_none() && let Some(observation) = report.get(name)
            && (server.enabled || *observation == Diagnostic::PendingRestart)
            && status != observation.words() {
            status.push_str(&format!(" · {}", observation.words()));
        }
        let edit = if collision.is_some() { tr!("Rename…") } else { tr!("Edit…") };
        rows.push((format!("{name} · {status} · {edit}"), Some(Server(Some(server.clone())))));
        let variables = match server.transport {
            Transport::Stdio { .. } => {
                rows.push((format!("{} · {name}", tr!("Command")), Some(Field(server.clone(), ServerField::Command))));
                rows.push((format!("{} · {name}", tr!("Options")), Some(Field(server.clone(), ServerField::Args))));
                tr!("Environment")
            }
            Transport::StreamableHttp { .. } => tr!("environment variables"),
        };
        rows.push((format!("{variables} · {name}"), Some(Field(server.clone(), ServerField::Variables))));
        rows.push((format!("{toggle} · {name}"), change(Change::Enable(server.id.clone(), !server.enabled))));
        rows.push((format!("{} · {name}", tr!("Re-check")), change(Change::Check(server.id.clone()))));
        rows.push((format!("{} · {name}", tr!("Remove")), change(Change::Remove(server.id.clone()))));
    }
    let on = config.inherit_host_mcp_servers;
    rows.push((if on { tr!("Host MCP servers · Turn off and clear selection") }
        else { tr!("Host MCP servers · Off · Choose servers…") }.into(), change(Change::Inherit(!on))));
    if on {
        rows.push((tr!("Allow a host server by name…").into(), Some(AllowHost)));
        for name in &config.host_mcp_allowlist {
            let suffix = if let Some(issue) = config.collision(name, Source::Host) {
                format!(" · {} · {}", tr!("Skipped"), issue.words())
            } else {
                report.get(name).map(|d| format!(" · {}", d.words())).unwrap_or_default()
            };
            rows.push((format!("{} · {name}{suffix}", tr!("Stop allowing")), change(Change::Host(name.clone(), false))));
        }
    }
    rows.push((tr!("Edit Project routing paths…").into(), Some(Paths)));
    rows
}

fn server_input(text: &str, old: Option<&BotMcpServer>) -> Option<Change> {
    let (main, vars) = text.split_once('|').unwrap_or((text, ""));
    let mut words = main.split_whitespace();
    let name = words.next()?.to_owned();
    let first = words.next()?;
    let transport = if first.contains("://") {
        if words.next().is_some() { return None }
        Transport::StreamableHttp { url: first.into() }
    } else {
        Transport::Stdio { command: first.into(), args: words.map(str::to_owned).collect() }
    };
    let row = BotMcpServer {
        id: old.map_or_else(|| name.clone(), |s| s.id.clone()), name, transport,
        enabled: old.is_some_and(|s| s.enabled), last_check: None,
        env_var_names: vars.split_whitespace().map(str::to_owned).collect(),
    };
    Some(if old.is_some() { Change::Edit(row) } else { Change::Add(row) })
}

/// Only the intersection of this bot's enabled settings and this Thread's
/// current report counts. A successful local check is not a connection.
pub(super) fn connected_count(settings: &connectors::Connectors, reported: &[String]) -> usize {
    settings.reported_count(reported)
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
    let (owner, tie) = seen.sole_holder_of(session)?;
    if &owner.id != id || !worker::model_matches(terminal, owner.thread_seat(tie)?.model.as_deref()) {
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
    pub(super) fn connector_action(&mut self, pane: PaneId, tie: super::assistants::Of, opened: Assistant,
        action: ConnectorAction, window: &mut Window, cx: &mut Context<Self>)
    {
        if !self.connector_owner(pane, &tie, &opened, cx) {
            return self.say_here(tr!("Access changed. Reopen to review and retry.").into(), true, cx);
        }
        use crate::palette::{Ask, Palette, PaletteEvent};
        let (hint, preset) = match &action {
            ConnectorAction::Change(change) => {
                let result = connectors::apply(&self.assistants.store, &opened, change.clone(), &self.update.dirs);
                return self.connector_saved(pane, &opened, result, window, cx);
            }
            ConnectorAction::Paths => (tr!("Project paths separated by commas · Use * for all"),
                opened.bot_settings().map(|settings| settings.route_paths.join(", ")).unwrap_or_default()),
            ConnectorAction::AllowHost => (tr!("Host MCP server name · Allow its signed-in account"), String::new()),
            ConnectorAction::Field(server, field) => field.prompt(server),
            ConnectorAction::Server(old) => {
                let preset = old.as_ref().map(|s| {
                    let transport = match &s.transport {
                        Transport::StreamableHttp { url } => url.clone(),
                        Transport::Stdio { command, args } => format!("{command} {}", args.join(" ")),
                    };
                    format!("{} {} | {}", s.name, transport.trim(), s.env_var_names.join(" "))
                }).unwrap_or_default();
                (tr!("Name  command and arguments or URL  |  ENV_NAMES · No secrets"), preset)
            }
        };
        let hint = if matches!(&action, ConnectorAction::Field(BotMcpServer {
            transport: Transport::StreamableHttp { .. }, ..
        }, ServerField::Variables)) {
            format!("{hint} · `Authorization=MY_TOKEN`  `X-Api-Key=API_KEY`")
        } else { hint.to_owned() };
        let ask = Ask { what: "assistant-connector", state: String::new(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette.clone(), window, cx);
        cx.subscribe_in(&palette, window, move |this, _, event: &PaletteEvent, window, cx| {
            let PaletteEvent::Answer { what: "assistant-connector", text, .. } = event else { return };
            if !this.connector_owner(pane, &tie, &opened, cx) {
                return this.say_here(tr!("Access changed. Reopen to review and retry.").into(), true, cx);
            }
            let store = &this.assistants.store;
            let result = match &action {
                ConnectorAction::Paths => {
                    let paths = if text.trim() == "*" { Vec::new() } else { text.split(',').map(|s| s.trim().to_owned()).collect() };
                    crate::assistants::routing::save_paths(store, &opened, paths)
                }
                ConnectorAction::AllowHost => connectors::apply(store, &opened, Change::Host(text.trim().into(), true), &[]),
                ConnectorAction::Field(server, field) => connectors::apply(store, &opened, field.edit(server.clone(), text), &[]),
                ConnectorAction::Server(old) => match server_input(text, old.as_ref()) {
                    Some(change) => connectors::apply(store, &opened, change, &[]),
                    None => Err(crate::assistants::Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into())),
                },
                ConnectorAction::Change(_) => return,
            };
            this.connector_saved(pane, &opened, result, window, cx);
        }).detach();
    }

    fn connector_owner(&self, pane: PaneId, tie: &super::assistants::Of, opened: &Assistant, cx: &gpui_kit::App) -> bool {
        self.toolbox_here(pane, tie, cx) && tie.assistant == opened.id && tie.binding.as_ref().is_some_and(|binding| {
            let target = (opened.id.as_str(), tie.project.as_str(), Some(binding.as_str()));
            bound_owner(&self.assistants.store, self.panes[&pane].terminal.read(cx), Some(target)).is_some()
        })
    }

    fn connector_saved(&mut self, pane: PaneId, opened: &Assistant, result: Result<(), crate::assistants::Fault>, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(fault) = result { return self.say_here(super::assistant_sheet::fault_words(&fault), true, cx) }
        if let Ok(before) = opened.bot_settings()
            && let Some(after) = self.assistants.store.inspect().get(&opened.id).and_then(|one| one.bot_settings().ok())
        {
            mark_pending(&self.panes[&pane].terminal, after.connectors.pending_since(&before.connectors), cx);
        }
        self.assistants.forget();
        if let Some(sheet) = &mut self.assistants.sheet {
            sheet.after_connector_change(opened, self.assistants.store.read());
        }
        cx.refresh_windows();
        self.bot_connectors(pane, window, cx);
    }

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

    pub(super) fn bot_connectors(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.toolbox_report(pane, Some(Rules { filter: Some(names::Group::Mcp), ..Default::default() }), window, cx);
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
                let all_blocked = snapshot.as_ref().is_none_or(|policy| policy.blocks_all_servers());
                let off = snapshot.as_ref().is_some_and(|policy| policy.blocks_launch_tools());
                let mut servers_action = None;
                let mut launch_action = None;
                let mut choices = Vec::new();
                let mut reset_action = None;
                let summary = compact.then(|| {
                    let mut actions = overview(listed.then_some(servers.as_slice()), restrictions.is_ok(), editable);
                    if all_blocked {
                        for (_, _, action) in &mut actions {
                            if matches!(action, Some(Door::Launch)) { *action = None }
                        }
                    }
                    actions
                });
                if !compact && let Ok(blocked) = restrictions {
                    // A denial stays reachable after a server disappears or the agent goes offline.
                    let mut keys = blocked.keys.clone();
                    keys.remove(access::NO_LAUNCH_TOOLS);
                    keys.remove(access::NO_SERVERS);
                    let toggle = if all_blocked { tr!("Blocked · Restore inheritance") } else { tr!("Inherited · Block") };
                    let ceiling = format!("{} · {} {} · {toggle}", tr!("Next launch"), tr!("All"), tr!("MCP servers"));
                    servers_action = Some((ceiling, "all-servers".to_owned(), editable.then_some(Door::Servers)));
                    let label = if off {
                        tr!("Next launch · Cursio tools off · Restore inheritance")
                    } else {
                        tr!("Next launch · Cursio tools inherited · Turn off")
                    };
                    let label = if all_blocked { format!("{} · {}", tr!("Cursio tools"), tr!("Blocked")) }
                        else { label.to_owned() };
                    launch_action = Some((label, "launch".to_owned(), (editable && !all_blocked).then_some(Door::Launch)));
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
                let opened = this.assistants.store.inspect().get(&tie.assistant).cloned().map(std::rc::Rc::new);
                let mut report = if !compact && live && !log.carried_by_fork && log.voices.is_empty()
                    && filter.is_none_or(|group| group == names::Group::Mcp) {
                    session_report(log, &servers)
                } else { Default::default() };
                let terminal_id = this.panes[&pane].terminal.entity_id().as_u64();
                if let Some(run) = cx.try_global::<PendingServers>().and_then(|pending| pending.0.get(&terminal_id)) {
                    report.extend(run.names.iter().map(|name| (name.clone(), Diagnostic::PendingRestart)));
                }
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
                    if !compact && filter.is_none_or(|group| group == names::Group::Mcp)
                        && let Some(one) = opened.as_ref()
                    {
                        actions.extend(connector_rows(one, &report, all_blocked).into_iter().enumerate().map(|(i, (label, action))|
                            (label, format!("connector-{i}"), action.filter(|_| editable).map(Door::Connector))));
                    }
                    actions.extend(launch_action);
                    actions.extend(servers_action);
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
                        let opened = opened.clone();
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
                                    Door::Connector(action) => {
                                        if let Some(one) = opened.as_deref() {
                                            this.connector_action(pane, expected.clone(), one.clone(), action.clone(), window, cx);
                                        }
                                    }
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
                                    Door::Launch | Door::Servers | Door::Change(..) | Door::Reset => {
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
                                            Door::Servers => Some(access::NO_SERVERS),
                                            Door::Change(key, ..) => Some(key.as_str()),
                                            _ => None,
                                        };
                                        let result = access::apply(id, policy, key, current);
                                        let message = match result {
                                            Err(_) => tr!("Access conflict or save failure. Reopen to retry."),
                                            Ok(()) if matches!(door, Door::Launch | Door::Servers) => tr!("Saved for the next assistant launch"),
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

#[cfg(test)]
mod connector_tests {
    use super::*;

    #[test]
    fn only_enabled_and_reported_connectors_count() {
        let add = server_input("docs helper", None).unwrap();
        let config = connectors::Connectors::default().changed(add, &[]).unwrap();
        let reported = ["docs".to_owned(), "other".to_owned()];
        assert_eq!(connected_count(&config, &reported), 0);
        let enabled = config.changed(Change::Enable("docs".into(), true), &[]).unwrap();
        assert_eq!(connected_count(&enabled, &[]), 0);
        assert_eq!(connected_count(&enabled, &reported), 1);
        let inherited = enabled.changed(Change::Inherit(true), &[]).unwrap()
            .changed(Change::Host("other".into(), true), &[]).unwrap();
        assert_eq!(connected_count(&inherited, &reported), 2);
    }

    #[test]
    fn field_edits_do_not_reparse_the_command_or_change_the_account() {
        let config = connectors::Connectors::default().changed(server_input("docs helper --stdio | ACCOUNT", None).unwrap(), &[]).unwrap();
        let server = config.servers[0].clone();
        let config = config.changed(ServerField::Args.edit(server, "run --stdio"), &[]).unwrap();
        let server = config.servers[0].clone();
        let config = config.changed(ServerField::Command.edit(server, "other"), &[]).unwrap();
        assert_eq!(config.servers[0].env_var_names, ["ACCOUNT"]);
        assert_eq!(config.servers[0].transport, Transport::Stdio { command: "other".into(), args: vec!["run".into(), "--stdio".into()] });
        let edit = server_input("docs https://example.invalid", Some(&config.servers[0])).unwrap();
        let config = config.changed(edit, &[]).unwrap();
        let edit = ServerField::Variables.edit(config.servers[0].clone(), "X-Api-Key=API_KEY Authorization=MY_TOKEN");
        let config = config.changed(edit, &[]).unwrap();
        assert_eq!(config.servers[0].env_var_names, ["X-Api-Key=API_KEY", "Authorization=MY_TOKEN"]);
    }

    #[test]
    fn current_thread_reports_drop_failure_text_and_clear_after_success() {
        use crate::chat::{ChatLog, Detail, Item, Tool, ToolState};
        let call = |state| Item::Tool(Tool {
            id: "call".into(), title: "mcp__docs__read".into(), kind: "other".into(), state,
            details: vec![Detail::Output("HTTP 401 Bearer canary".into())], whole: Vec::new(), parent: None,
            agent: None, args: None, purpose: None,
        });
        let mut log = ChatLog::default();
        log.put(call(ToolState::Failed));
        let report = session_report(&log, &["healthy".into()]);
        assert_eq!(report["docs"], Diagnostic::NeedsAuth);
        assert_eq!(report["healthy"], Diagnostic::Reported);
        assert!(!format!("{report:?}").contains("canary"));
        log.put(call(ToolState::Done));
        assert_eq!(session_report(&log, &[])["docs"], Diagnostic::Succeeded);
        log.history = log.items.len();
        assert!(session_report(&log, &[]).is_empty());
    }

    #[test]
    fn connector_edits_keep_identity_and_never_promote_the_live_roster() {
        let add = server_input("docs helper --stdio | SERVICE_KEY", None).unwrap();
        let config = connectors::Connectors::default().changed(add, &[]).unwrap();
        let original = &config.servers[0];
        assert!(!original.enabled && !config.inherit_host_mcp_servers);
        assert_eq!(original.env_var_names, ["SERVICE_KEY"]);
        let edit = server_input("renamed https://example.invalid/mcp", Some(original)).unwrap();
        let next = config.changed(edit, &[]).unwrap();
        assert_eq!(next.servers[0].id, "docs");
        assert_eq!(next.servers[0].name, "renamed");
        assert!(next.servers[0].env_var_names.is_empty());
        let unsafe_input = server_input("docs helper | SERVICE_KEY=canary", None).unwrap();
        assert!(connectors::Connectors::default().changed(unsafe_input, &[]).is_err());
        let live = overview(Some(&["observed".into()]), true, true);
        assert!(live.iter().any(|(label, _, action)| label == "observed" && action.is_none()));
        assert!(!next.allows_host("observed"));
    }
}
