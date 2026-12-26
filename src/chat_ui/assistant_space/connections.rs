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
    Notifications,
    Account,
    Thread,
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
    state::account(ended, signing, required, replies)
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
    fn follow_connection(&mut self, door: Door, expected: Option<VendorId>, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(door, Door::Notifications) && vendor(self, cx) != expected {
            cx.notify();
            return;
        }
        match door {
            Door::Toolbox if self.local => cx.emit(ChatEvent::AssistantSpace(Act::Toolbox)),
            Door::Toolbox => cx.notify(),
            Door::Notifications => cx.emit(ChatEvent::AssistantSpace(Act::Notifications)),
            Door::Account if expected.is_some() && self.settings_agent(cx) == expected => self.open_settings(window, cx),
            Door::Account => cx.notify(),
            Door::Thread => self.open_space_thread(window, cx),
        }
    }

    pub(super) fn connection_line(
        &self,
        label: &'static str,
        detail: String,
        action: (&'static str, Door),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().truncate().text_size(px(WORDS)).text_color(theme.text).child(label))
            .when(!detail.is_empty(), |body| body.child(div().w_full().text_size(px(THREAD_META))
                .text_color(dim(theme)).child(SharedString::from(detail))));
        let row = div().w_full().flex().items_center().gap(px(S2)).px(px(S2)).py(px(S2)).min_h(px(LINE_LEAST)).child(body);
        let (probe, door) = action;
        let expected = vendor(self, cx);
        let button = row
            .id(probe)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.follow_connection(door, expected, window, cx);
                }
            }))
            .cursor_pointer()
            .shaped(Form::Control)
            .map(|control| crate::controls::fade_fill(control, design::hover(&theme, Tone::Raised)))
            .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.follow_connection(door, expected, window, cx);
            }));
        named(button, move || probe.to_string()).into_any_element()
    }

    pub(super) fn space_connections(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let agent = vendor(self, cx);
        let log = self.terminal.read(cx).chat();
        let name = agent.map_or(tr!("Unknown"), |id| id.spec().display_name);
        let account = log.filter(|_| agent.is_some()).map_or(Account::Unavailable, account_of);
        let status = match account {
            Account::Unknown => tr!("Unknown"),
            Account::Signing => tr!("Signing in…"),
            Account::Required => tr!("Not signed in"),
            Account::Unavailable => tr!("Unavailable"),
            Account::Responded => tr!("Agent replied in this Thread"),
        };
        let mut rows = Vec::new();
        // The local toolbox already owns the shared agent card, inventories and defaults.
        // omp also has a Thread-local sheet that the workspace menu cannot open.
        let settings = self.settings_agent(cx);
        let sheet = agent == Some(VendorId::Omp) && settings == agent;
        let reconnect = account.reconnect();
        if self.local {
            let mut summary = vec![name];
            if !reconnect {
                summary.push(status);
            }
            // Older probes follow the same menu as the visible row. Only advertise
            // a customization entry when the agent card actually exposes that item.
            let mut toolbox = div().w_full().flex_none();
            for (probe, label, kind) in [
                ("assistant-space-skills", tr!("Skills"), Kind::Skills),
                ("assistant-space-servers", tr!("MCP servers"), Kind::Servers),
                ("assistant-space-commands", tr!("Commands"), Kind::Commands),
            ] {
                if inventory(agent, kind, self.local).1.is_some() {
                    summary.push(label);
                    toolbox = named(toolbox, move || probe.to_string());
                }
            }
            if !sheet && !reconnect && agent.is_some() && settings == agent {
                toolbox = named(toolbox, || "assistant-space-account".to_string());
            }
            toolbox = named(toolbox, || "assistant-space-tools-settings".to_string());
            rows.push(toolbox.child(self.connection_line(tr!("Tools and skills"), summary.join(" · "),
                ("assistant-space-toolbox", Door::Toolbox), cx)).into_any_element());
        }
        if sheet && !reconnect {
            rows.push(self.connection_line(tr!("Agent settings"), name.to_string(), ("assistant-space-account", Door::Account), cx));
        }

        let mut details = Vec::new();
        if let Some(log) = self.terminal.read(cx).chat().filter(|log| log.ready && !log.agentless && !log.over && !log.asleep && !log.waking && agent.is_some() && self.local) {
            let omitted = log.quiet_of(chat::QuietKey::Tools).map(|_| "");
            // Calls in carried history cannot establish a connection for the new agent.
            let seen = if state::current_calls(log.voices.is_empty(), log.carried_by_fork, log.brief_rows, log.history) {
                self.tool_calls.seen()
            } else {
                &[]
            };
            for row in tools_list::tool_rows(self.tools_level, seen, omitted) {
                let status = tools_status(&row);
                if tools_list::is_cursio(&row.server) {
                    details.push(format!("{} · {status}", tr!("Cursio")));
                } else {
                    details.push(format!("{} · {status}", crate::graphemes::head(&row.server, 24)));
                }
            }
        }
        if details.is_empty() {
            details.push(format!("{} · {}", tr!("Tools in this Thread"), tr!("Unknown")));
        }
        let mut thread = div().w_full().flex_none();
        if reconnect || !self.local || settings.is_none() {
            thread = named(thread, || "assistant-space-reconnect".to_string());
        }
        if !self.local || reconnect {
            details.insert(0, format!("{name} · {status}"));
        }
        rows.push(thread.child(self.connection_line(tr!("Open Thread"), details.join("\n"),
            ("assistant-space-thread-tools", Door::Thread), cx)).into_any_element());
        rows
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
