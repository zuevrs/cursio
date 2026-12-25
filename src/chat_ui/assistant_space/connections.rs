use super::*;
use crate::chat_ui::tools_list;
use crate::vendors::customize::{Kind, Standing};
use crate::vendors::VendorId;

mod state;
use state::Account;

#[derive(Clone, Copy)]
enum Door {
    Inventory(Kind),
    Account,
    Thread,
    Defaults,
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
    fn connection_line(
        &self,
        label: &'static str,
        detail: String,
        action: Option<(&'static str, Door)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().truncate().text_size(px(WORDS)).text_color(theme.text).child(label))
            .child(div().w_full().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(detail)));
        let row = div().w_full().flex().items_center().gap(px(S2)).py(px(S2)).child(body);
        let Some((probe, door)) = action else {
            return row.into_any_element();
        };
        let expected = vendor(self, cx);
        let button = row
            .id(probe)
            .cursor_pointer()
            .shaped(Form::Control)
            .map(|control| crate::controls::fade_fill(control, design::hover(&theme, Tone::Raised)))
            .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let current = vendor(view, cx);
                if current != expected {
                    cx.notify();
                    return;
                }
                match door {
                    Door::Inventory(kind) => {
                        let readable = current.is_some_and(|id| id.spec().customize.cell(kind).standing() == Standing::Reads);
                        if let Some(id) = state::scoped(expected, current, view.local, readable) {
                            cx.emit(ChatEvent::Customize(Some(kind), Some(id)));
                        }
                    }
                    Door::Account => view.open_settings(window, cx),
                    Door::Thread => view.leave_space(cx),
                    Door::Defaults if view.local => cx.emit(ChatEvent::ToolsSettings),
                    Door::Defaults => {}
                }
            }));
        named(button, move || probe.to_string()).into_any_element()
    }

    pub(super) fn space_connections(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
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
        let settings = agent.is_some() && self.settings_agent(cx) == agent;
        let (probe, door, label) = if settings && !matches!(account, Account::Required | Account::Signing) {
            ("assistant-space-account", Door::Account, tr!("Agent settings"))
        } else {
            ("assistant-space-reconnect", Door::Thread, tr!("Open Thread"))
        };
        let mut rows = vec![self.connection_line(tr!("Account"), format!("{name} · {status} · {label}"), Some((probe, door)), cx)];
        for (probe, label, kind) in [
            ("assistant-space-skills", tr!("Skills"), Kind::Skills),
            ("assistant-space-servers", tr!("MCP servers"), Kind::Servers),
        ] {
            let (standing, target) = inventory(agent, kind, self.local);
            let detail = match standing {
                Standing::HasNone => tr!("Not available"),
                Standing::DoesNotRead => tr!("Unknown"),
                Standing::Reads if !self.local => tr!("Remote"),
                Standing::Reads => tr!("Shared agent settings"),
            };
            rows.push(self.connection_line(label, format!("{name} · {detail}"), target.map(|_| (probe, Door::Inventory(kind))), cx));
        }

        let mut details = Vec::new();
        if let Some(log) = self.terminal.read(cx).chat().filter(|log| !log.agentless && !log.over && !log.asleep && !log.waking && agent.is_some() && self.local) {
            let omitted = log.quiet_of(chat::QuietKey::Tools).map(|_| "");
            // Calls in carried history cannot establish a connection for the new agent.
            let seen = if log.voices.is_empty() && !log.carried_by_fork && log.brief_rows == 0 {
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
            details.push(tr!("Unknown").to_string());
        }
        let thread = Some(("assistant-space-thread-tools", Door::Thread));
        rows.push(self.connection_line(tr!("Tools in this Thread"), details.join("\n"), thread, cx));
        if self.local {
            let defaults = Some(("assistant-space-tools-settings", Door::Defaults));
            rows.push(self.connection_line(tr!("Tools in new Threads"), tr!("Change for new Threads").to_string(), defaults, cx));
        }
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(part_title(theme, tr!("Tools")))
            .child(lines(theme, rows))
            .into_any_element()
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
