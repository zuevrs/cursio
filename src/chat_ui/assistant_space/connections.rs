use super::*;
use crate::chat_ui::tools_list;
use crate::vendors::customize::{Kind, Standing};
use crate::vendors::VendorId;

mod state;
use state::Account;
pub(super) use state::activation;

#[derive(Clone, Copy)]
pub(super) enum Door {
    Toolbox,
    Restart,
    Manage(Option<Kind>),
    Notifications,
    Account,
    Thread,
}

#[derive(Clone)]
struct ConnectionPage {
    assistant: String,
    target: Option<assistant_command::Target>,
    session: Option<String>,
    agent: Option<VendorId>,
}

fn vendor(view: &ChatView, cx: &App) -> Option<VendorId> {
    let log = view.terminal.read(cx).chat()?;
    if log.agentless {
        return None;
    }
    crate::vendors::by_name(&log.who)
}

fn inventory(agent: Option<VendorId>, kind: Kind, local: bool) -> (Standing, Option<VendorId>) {
    let standing = agent.map_or(Standing::DoesNotRead, |id| id.spec().customize.cell(kind).standing());
    (standing, state::scoped(agent, agent, local, standing == Standing::Reads))
}

pub(super) fn sign_in_pending(log: &chat::ChatLog) -> bool {
    account_of(log).reconnect()
}

fn account_of(log: &chat::ChatLog) -> Account {
    let ended = log.over || log.agentless || log.asleep || log.waking;
    let signing = log.login || log.agent_signing.is_some();
    // Carried rows belong to an earlier session. Never bring a filed transcript back for this page.
    let start = log.voices.last().map_or(0, |voice| voice.0).max(log.brief_rows).max(log.history);
    let (replies, required) = if ended || log.items.is_filed() || start >= log.items.len() {
        (0, false)
    } else {
        *log.items.memo_for("assistant-account", start, move |rows| chat::sign_in_signs::of_rows(rows.get(start..).unwrap_or_default()))
    };
    // Answered cards stay in the transcript. The durable recovery hint is
    // scoped by the view, and only a live card can offer authentication.
    let waiting = required && log.asked().is_some_and(|ask| ask.shape.sign_in);
    state::account(ended, signing, waiting, replies)
}

fn tools_status(row: &tools_list::Row) -> String {
    match &row.kind {
        tools_list::Kind::Given { tools, read_only, .. } => {
            let count = tr_n!(*tools, "{n} tool", "{n} tools");
            let scope = if *read_only { tr_f!("{groups} (read only)", groups = count) } else { count };
            format!("{} · {scope}", tr!("On"))
        }
        tools_list::Kind::LeftOut(_) => tr!("Unavailable").to_string(),
        tools_list::Kind::Off => tr!("Off").to_string(),
        tools_list::Kind::Other => tr_n!(row.calls, "{n} call", "{n} calls"),
    }
}

impl ChatView {
    pub(super) fn settings_vendor(&self, space: &Space, cx: &App) -> Option<VendorId> {
        let here = space.chats.iter().find(|chat| chat.here)?;
        let target = self.assistant_page.target.as_ref();
        if target.is_some_and(|target| target.assistant != space.assistant) {
            return None;
        }
        let binding = target.and_then(|target| target.binding.as_deref());
        vendor(self, cx).filter(|id| state::belongs_to(binding, &here.binding, !here.retired)
            && id.spec().display_name == here.agent)
    }

    fn follow_connection(&mut self, door: Door, page: &ConnectionPage, window: &mut Window, cx: &mut Context<Self>) {
        let expected = page.agent;
        if !self.assistant_settings_visible(&page.assistant) || !self.focus.contains_focused(window, cx)
            || !state::same_page(&page.target, &self.assistant_page.target, page.session.as_deref(), self.terminal.read(cx).session())
            || vendor(self, cx) != expected {
            cx.notify();
            return;
        }
        match door {
            Door::Manage(kind) => {
                let allowed = expected.filter(|id| self.local
                    && kind.is_none_or(|kind| inventory(Some(*id), kind, self.local).1.is_some()));
                if let Some(id) = allowed {
                    cx.emit(ChatEvent::AssistantSpace(Act::Manage(id, kind)));
                } else {
                    cx.notify();
                }
            }
            Door::Restart => {
                if self.local && let (Some(target), Some(session)) = (&page.target, &page.session) {
                    cx.emit(ChatEvent::AssistantSpace(Act::Restart(target.clone(), session.clone())));
                }
            }
            Door::Toolbox if self.local => cx.emit(ChatEvent::AssistantSpace(Act::Toolbox)),
            Door::Toolbox => cx.notify(),
            Door::Notifications => cx.emit(ChatEvent::AssistantSpace(Act::Notifications)),
            Door::Account if expected.is_some() && self.settings_agent(cx) == expected
                && self.terminal.read(cx).chat().is_some_and(|log| account_of(log) != Account::Signing) => self.open_settings(window, cx),
            Door::Account => cx.notify(),
            Door::Thread => self.open_space_thread(window, cx),
        }
    }

    pub(super) fn connection_line(
        &self,
        label: &'static str,
        detail: String,
        action: (&'static str, Door),
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let (probe, door) = action;
        let icon = match door {
            Door::Manage(Some(Kind::Servers)) => assets::PLUG,
            Door::Manage(Some(Kind::Skills)) => assets::BOOK,
            Door::Manage(Some(_)) => assets::TERMINAL,
            Door::Manage(None) => assets::WRENCH,
            Door::Restart => assets::RELOAD,
            Door::Thread => assets::BOT,
            Door::Notifications => assets::BELL,
            Door::Account => assets::SETTINGS,
            Door::Toolbox => assets::PLUG,
        };
        let report = matches!(door, Door::Toolbox | Door::Restart);
        let page = ConnectionPage {
            assistant: self.assistant_page.preferences.as_ref().map(|prefs| prefs.id.clone()).unwrap_or_default(),
            target: self.assistant_page.target.clone(),
            session: self.terminal.read(cx).session().map(str::to_owned),
            agent: vendor(self, cx),
        };
        let key_page = page.clone();
        let button = div().w_full().flex().items_center().gap(px(S2)).px(px(S2)).min_h(px(LINE_LEAST))
            .id(probe)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.follow_connection(door, &key_page, window, cx);
                }
            }))
            .cursor_pointer()
            .shaped(Form::Control)
            .map(|control| crate::controls::fade_fill(control, design::hover(&theme, Tone::Card)))
            .child(glyph(icon, crate::controls::ICON_SMALL, dim(theme)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text).child(label))
            .when(report, |row| row.py(px(S2)).child(div().flex_1().min_w_0().flex().flex_col().items_end()
                .children(detail.lines().map(|line| div().w_full().truncate().text_right().text_size(px(WORDS))
                    .text_color(dim(theme)).child(SharedString::from(line.to_owned()))))))
            .when(!report && !detail.is_empty(), |row| row.child(div().flex_1().min_w_0().truncate().text_right()
                .text_size(px(WORDS)).text_color(dim(theme)).child(SharedString::from(detail))))
            .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.follow_connection(door, &page, window, cx);
            }));
        named(button, move || probe.to_string()).into_any_element()
    }

    pub(super) fn space_connections(&self, agent: Option<VendorId>, cx: &Context<Self>) -> Vec<AnyElement> {
        use crate::workspace::assistant_toolbox::names;
        let theme = self.theme;
        let mut sections = Vec::new();
        let log = self.terminal.read(cx).chat().filter(|_| agent.is_some());
        let account = match log.map_or(Account::Unavailable, account_of) {
            Account::Unknown | Account::Responded if self.login_pending(cx) => Account::Required,
            status => status,
        };
        let mut thread = Vec::new();
        if let Some(id) = agent.filter(|_| self.local) {
            let account_note = named(div().w_full().flex_none().px(px(S2)).text_size(px(WORDS)).text_color(dim(theme))
                .child(tr!("Check account connectors with your provider. Cursio cannot verify access.")),
                || "assistant-space-account-connectors".to_string());
            sections.push(account_note.into_any_element());
            let mut rows = Vec::new();
            for (probe, title, kind) in [
                ("assistant-space-servers", tr!("MCP servers"), Kind::Servers),
                ("assistant-space-skills", tr!("Skills"), Kind::Skills),
                ("assistant-space-commands", tr!("Commands"), Kind::Commands),
            ] {
                let (standing, readable) = inventory(agent, kind, self.local);
                if readable.is_some() {
                    rows.push(self.connection_line(title, id.spec().display_name.to_owned(), (probe, Door::Manage(Some(kind))), cx));
                } else if kind != Kind::Commands {
                    let missing = match standing {
                        Standing::HasNone => tr!("Unsupported"),
                        _ => tr!("Not readable"),
                    };
                    let row = div().w_full().px(px(S2)).min_h(px(LINE_LEAST)).flex().items_center()
                        .text_size(px(WORDS)).text_color(dim(theme)).child(format!("{title} · {missing}"));
                    rows.push(named(row, move || format!("{probe}-unavailable")).into_any_element());
                }
            }
            sections.push(div().w_full().flex_none().flex().flex_col().gap(px(S2))
                .child(part_title(theme, tr!("Shared agent settings")))
                .child(super::settings::grouped(theme, rows)).into_any_element());
            sections.push(super::settings::grouped(theme, vec![
                self.connection_line(tr!("Cursio tools"), tr!("New Threads · All agents").to_owned(),
                    ("assistant-space-tools-settings", Door::Manage(None)), cx),
            ]).flex_none().into_any_element());
            let mut detail = Vec::new();
            if let Some(log) = log.filter(|log| log.ready && !log.over && !log.asleep && !log.waking) {
                if state::current_calls(log.voices.is_empty(), log.carried_by_fork, log.brief_rows, log.history) {
                    let omitted = log.quiet_of(chat::QuietKey::Tools).map(|_| "");
                    if let Some(row) = tools_list::tool_rows(self.tools_level, &[], omitted).first() {
                        detail.push(format!("{} · {}", tr!("Cursio"), tools_status(row)));
                    }
                    let mounts = log.mounts.toolbox_entries();
                    let (servers, tools) = names::inventory(&mounts);
                    let called = names::unique(self.assistant_called_servers());
                    if !servers.is_empty() {
                        detail.push(format!("{} · {}", tr!("Reported MCP servers"), servers.len()));
                        if !tools.is_empty() {
                            detail.push(format!("{} · {}", tr!("Reported MCP tools"), tools.len()));
                        }
                    }
                    if servers.is_empty() && called.is_empty() {
                        detail.push(tr!("No MCP activity reported").to_owned());
                    }
                    if !called.is_empty() {
                        detail.push(format!("{} · {}", tr!("MCP servers used in this Thread"), called.len()));
                    }
                } else {
                    detail.push(tr!("Current inventory unknown").to_owned());
                }
            } else {
                detail.push(tr!("Thread offline or starting").to_owned());
            }

            thread.push(self.connection_line(tr!("Tools in this Thread"), detail.join("\n"),
                ("assistant-space-toolbox", Door::Toolbox), cx));
        }
        // Old adapters can have no matching vendor card. The binding, not
        // the display name or reported inventory, determines eligibility.
        if self.local && self.assistant_page.target.is_some() && self.terminal.read(cx).session().is_some() {
            thread.push(self.connection_line(tr!("Restart agent"),
                tr!("Reload tools with existing access").to_owned(),
                ("assistant-space-restart", Door::Restart), cx));
        }
        if agent.is_some() && !self.local {
            sections.push(named(div().w_full().flex_none().text_size(px(WORDS)).text_color(dim(theme))
                .child(tr!("Manage connections on the agent’s computer")), || "assistant-space-remote-tools".to_string()).into_any_element());
        }
        if let Some(id) = agent.filter(|_| account != Account::Signing && self.settings_agent(cx) == agent) {
            sections.push(super::settings::grouped(theme, vec![
                self.connection_line(tr!("Agent settings"), id.spec().display_name.to_owned(),
                    ("assistant-space-account", Door::Account), cx),
            ]).flex_none().into_any_element());
        }
        let status = match account {
            Account::Signing => tr!("Signing in…"),
            Account::Required => tr!("Not signed in"),
            Account::Unavailable => tr!("Thread offline or starting"),
            Account::Responded => tr!("Agent replied in this Thread"),
            Account::Unknown => tr!("Sign-in status unknown"),
        };
        let link = named(div().w_full().flex_none(), || "assistant-space-reconnect".to_string());
        let open = if agent.is_none() {
            tr!("Open the assistant’s Thread and try again")
        } else if account.reconnect() {
            tr!("Continue sign-in in Thread")
        } else {
            tr!("Open Thread")
        };
        let detail = if agent.is_none() { String::new() } else { status.to_owned() };
        thread.push(link.child(self.connection_line(open, detail,
            ("assistant-space-thread-tools", Door::Thread), cx)).into_any_element());
        sections.push(div().w_full().flex_none().flex().flex_col().gap(px(S2))
            .child(part_title(theme, tr!("This Thread"))).child(super::settings::grouped(theme, thread)).into_any_element());
        sections
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{AskKind, ChatLog, Event, Shape};

    #[test]
    fn old_replies_and_prompts_cannot_speak_for_the_next_agent() {
        let mut log = ChatLog::default();
        log.apply(Event::Said { text: "One".into(), fresh: true });
        assert_eq!(account_of(&log), Account::Responded);
        log.apply(Event::Ask {
            id: 1,
            what: AskKind::Question,
            title: String::new(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Shape { sign_in: true, ..Shape::default() },
        });
        assert_eq!(account_of(&log), Account::Required);
        log.apply(Event::Answered { id: 1, label: None, ok: false });
        assert!(!account_of(&log).reconnect());
        log.voices.push((log.items.len(), "Claude".into()));
        log.who = "Codex".into();
        assert_eq!(account_of(&log), Account::Unknown);
        log.apply(Event::Said { text: "Two".into(), fresh: true });
        assert_eq!(account_of(&log), Account::Responded);
        log.over = true;
        assert_eq!(account_of(&log), Account::Unavailable);
    }

    #[test]
    fn management_requires_a_local_readable_card() {
        for kind in [Kind::Skills, Kind::Servers] {
            assert_eq!(inventory(None, kind, true).1, None);
            assert_eq!(inventory(Some(VendorId::Claude), kind, false).1, None);
            assert_eq!(inventory(Some(VendorId::Claude), kind, true).1, Some(VendorId::Claude));
        }
    }
}
