//! The sheet borrows the active Thread's permissions and tool report. A
//! profile or a launch configuration alone cannot vouch for a connection.
use super::*;
use crate::workspace::{assistant_rules, assistant_toolbox, assistants::Act, delegate};
use crate::assistant_grants::rule_offer::StandingRuleSummary;
use crate::assistants::id::ProjectId;
use crate::workspace::assistant_notes_background::Whose;
use crate::assistant_grants::id::RuleId;

impl Sheet {
    pub(in crate::workspace) fn package_owner(&self) -> Option<Option<(AssistantId, u64)>> {
        if self.tab != Tab::General { return None }
        match &self.form {
            Which::New => Some(None),
            Which::Edit { id, seen } if self.host.is_empty() && self.fields.reach == Reach::Personal
                && self.fault.is_none() && self.base.get(id).is_some_and(|one| one.host.is_empty() && self.fields.matches_saved(one))
                => Some(Some((id.clone(), *seen))),
            _ => None,
        }
    }

    pub(super) fn destination_changed(&self) -> bool {
        matches!(&self.form, Which::Edit { id, .. } if self.base.get(id).is_some_and(|one|
            self.host != one.host || !self.host.is_empty() && Fields::of(one).folders != self.fields.folders))
    }
}

impl Workspace {
    pub(super) fn bot_computer(&self, sheet: &Sheet, fixed: bool, ring: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = if sheet.host.is_empty() { tr!("On this computer").to_owned() }
            else { crate::report::redact(&sheet.host).replace(char::is_control, " ") };
        if fixed {
            return anatomy::row(&theme, tr!("Computer"), None, anatomy::sub(theme.text_dim).truncate().child(name)).into_any_element();
        }
        let pick = controls::chip("bot-computer-pick", name, theme).chevron().on(Tone::Floating)
            .when(ring, |chip| chip.shadow(controls::focus_ring(&theme)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.bot_computer_menu(window, cx);
            }));
        anatomy::row(&theme, tr!("Computer"), None, probe::named(pick, || "bot-computer-pick".into())).into_any_element()
    }

    pub(super) fn bot_computer_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        if !sheet.ring().contains(&Stop::Computer) { return }
        let editor = sheet.name.entity_id();
        let hosts: Vec<_> = std::iter::once(String::new()).chain(self.config.machines.iter().map(|m| m.name.clone())).collect();
        let theme = self.theme;
        let owner = cx.weak_entity();
        self.assistant_sheet_go(Stop::Computer, window, cx);
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let mut menu = menu.min_w(px(192.0));
            for (index, host) in hosts.into_iter().enumerate() {
                let owner = owner.clone();
                let label = if host.is_empty() { tr!("On this computer").to_owned() } else { crate::report::redact(&host) };
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), || format!("bot-computer-{index}"))
                }).on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| s.name.entity_id() == editor) else { return };
                        if sheet.host == host { return }
                        let saved = match &sheet.form {
                            Which::Edit { id, .. } => sheet.base.get(id),
                            Which::New => None,
                        };
                        sheet.folder_request.invalidate();
                        sheet.selection = Default::default();
                        sheet.fields.folders = draft::folders_for(&host, saved);
                        sheet.host = host.clone();
                        sheet.fault = None;
                        sheet.refused = None;
                        sheet.pending = None;
                        if host.is_empty() {
                            this.commit_bot_edit(window, cx);
                        } else {
                            let path = sheet.fields.folders.first().and_then(|path| path.to_str()).unwrap_or_default();
                            sheet.remote_folder.update(cx, |field, cx| field.preset(path, window, cx));
                            this.assistant_sheet_go(Stop::RemoteFolder, window, cx);
                        }
                        cx.notify();
                    });
                }));
            }
            menu
        });
        self.show_tab_menu("bot-computers", None, window.mouse_position(), popup, window, cx);
    }

    pub(super) fn access_rules(&self, owner: &AssistantId, project: &ProjectId) -> Option<Vec<StandingRuleSummary>> {
        delegate::rule_door(&self.delegate.stores, |door| assistant_rules::standing_rules(door, owner, project)).ok()
    }

    pub(in crate::workspace) fn access_rule_owner(&self, owner: &Whose, pane: PaneId, editor: gpui_kit::EntityId,
        cx: &gpui_kit::App) -> bool
    {
        let Some(sheet) = self.assistants.sheet.as_ref().filter(|s| s.name.entity_id() == editor) else { return false };
        let Some(opened) = sheet.access_owner().filter(|one| one.id == owner.assistant) else { return false };
        let Some(view) = self.current_access(&owner.assistant, cx) else { return false };
        let people = self.assistants.store.inspect();
        let grant = crate::assistant_space::look_around::grant(&people, &owner.assistant, &owner.project);
        view.pane == pane && view.project == owner.project && grant.is_some() && grant == opened.bound_folder(&owner.project)
            && people.get(&owner.assistant) == Some(opened)
            && self.tie_of_pane(pane, &people, cx).is_some_and(|tie| tie.assistant == owner.assistant
                && tie.project == owner.project && tie.binding.as_ref() == Some(&owner.binding))
    }

    pub(in crate::workspace) fn edit_access_rule(&mut self, next: Option<RuleId>) {
        if let Some(view) = self.assistants.sheet.as_mut().and_then(|sheet| sheet.access.as_mut()) { view.editing = next; }
    }

    pub(in crate::workspace) fn reload_access_rules(&mut self, owner: &Whose, error: Option<&'static str>) {
        let rules = self.access_rules(&owner.assistant, &owner.project);
        if let Some(sheet) = self.assistants.sheet.as_mut() && let Some(view) = &mut sheet.access {
            view.rules = rules;
            view.editing = None;
            sheet.fault = error.map(str::to_owned);
        }
    }

    pub(super) fn parallel_tasks_row(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let one = sheet.access_owner()?;
        let limit = one.parallel_tasks();
        let mut buttons = div().flex().items_center().gap(px(design::SM));
        for (key, label, next) in [("bot-parallel-less", "−", limit - 1), ("bot-parallel-more", "+", limit + 1)] {
            if next > limit { buttons = buttons.child(anatomy::sub(self.theme.text).child(limit.to_string())); }
            let (id, seen, editor) = (one.id.clone(), one.revision, sheet.name.entity_id());
            let chip = self.notes_chip(key.into(), label, cx, move |this, _, cx| {
                let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| s.name.entity_id() == editor) else { return };
                let Some(opened) = sheet.access_owner().filter(|one| one.id == id && one.revision == seen).cloned() else { return };
                if !(1..=12).contains(&next) { return }
                let store = &this.assistants.store;
                match opened.save_parallel_tasks(store, next) {
                    Ok(()) => {
                        sheet.after_connector_change(&opened, store.inspect());
                        sheet.fault = (sheet.base.get(&id) == Some(&opened))
                            .then(|| tr!("It was changed somewhere else meanwhile: close this and open it again").into());
                        this.assistants.forget();
                        cx.refresh_windows();
                    }
                    Err(why) => sheet.fault = Some(fault_words(&why)),
                }
                cx.notify();
            });
            buttons = buttons.child(div().when(!(1..=12).contains(&next), |row| row.opacity(controls::DISABLED)).child(chip));
        }
        Some(anatomy::row(&self.theme, tr!("Parallel tasks"), None, buttons).into_any_element())
    }

    pub(super) fn current_access(&self, id: &AssistantId, cx: &gpui_kit::App) -> Option<&tabs::AccessView> {
        let sheet = self.assistants.sheet.as_ref()?;
        let source = sheet.access.as_ref()?;
        let pane = self.tabs.get(self.active)?.focused;
        if source.pane != pane || self.panes.get(&pane)?.chat.as_ref()? != &source.chat { return None }
        let tie = self.space_tie(pane, cx)?;
        (tie.assistant == *id && tie.agent == sheet.fields.agent && tie.project == source.project
            && source.chat.read(cx).assistant_settings_visible(id.as_str())).then_some(source)
    }

    pub(super) fn bot_servers(&self, source: &tabs::AccessView, cx: &gpui_kit::App) -> Option<Vec<String>> {
        let log = self.panes.get(&source.pane)?.terminal.read(cx).chat()?;
        let live = log.ready && !log.over && !log.asleep && !log.waking && !log.agentless;
        assistant_toolbox::names::reported(live, !log.voices.is_empty(), log.carried_by_fork, log.brief_rows.max(log.history))
            .then(|| assistant_toolbox::names::inventory(&log.mounts.toolbox_entries()).0)
    }

    pub(super) fn open_access_thread(&mut self, owner: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        use crate::open_door::Said;
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        if !matches!(&sheet.form, Which::Edit { id, .. } if id == owner) || sheet.tab != Tab::Access || sheet.connecting.is_some() { return }
        let project = sheet.project.clone();
        let act = self.assistant_act_in(owner.as_str(), project.as_ref(), cx);
        if let Act::Refuse(words) | Act::Repair { words, .. } = act {
            if let Some(sheet) = &mut self.assistants.sheet { sheet.fault = Some(words); }
            cx.notify();
            return;
        }
        let opened = match act {
            Act::Back => true,
            Act::Front(_) | Act::Begin { .. } | Act::Resume { .. } =>
                matches!(self.assistant_do(act, window, cx), Said::Opened | Said::Went),
            _ => false,
        };
        if self.assistants.sheet.is_none() { self.open_assistant_sheet(Some(owner.clone()), window, cx); }
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        sheet.tab = Tab::Access;
        sheet.project = project;
        sheet.fault = None;
        window.focus(&sheet.focus, cx);
        if !opened {
            sheet.fault = Some(tr!("Open the assistant’s Thread and try again").into());
        } else if !self.attach_access(owner, cx) {
            // Startup can publish the ChatView after the pane. Stop waiting on
            // navigation or close, and never retry the launch itself.
            let id = owner.clone();
            let pending = cx.spawn_in(window, async move |this, cx| {
                for attempt in 1..=40 {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let done = this.update_in(cx, |this, _, cx| {
                        if !this.attach_access(&id, cx) && attempt < 40 { return false }
                        if let Some(sheet) = &mut this.assistants.sheet {
                            sheet.connecting = None;
                            if sheet.access.is_none() { sheet.fault = Some(tr!("Thread offline or starting").into()); }
                        }
                        cx.notify();
                        true
                    });
                    if done.unwrap_or(true) { break }
                }
            });
            if let Some(sheet) = self.assistants.sheet.as_mut() { sheet.connecting = Some(pending); }
        }
        cx.notify();
    }
}

use crate::assistants::channels::{self, ChannelConfig, ChannelEndpoint, ChannelKind, ReplyPolicy, WhoCanAsk};
use crate::workspace::assistant_share::{can_poll, channel_name, poll_channels};
use gpui_kit::component::Disableable as _;

#[derive(Default)]
pub(super) struct ChannelPanel {
    pub(super) owned_skills: Option<Vec<(String, bool)>>,
    editor: Option<ChannelEditor>,
    checking: bool,
    notice: Option<Result<String, String>>,
}

impl ChannelPanel {
    pub(super) fn has_form(&self) -> bool { self.editor.is_some() }

    pub(super) fn finish_first(&mut self) {
        self.notice = Some(Err(tr!("Save or cancel the channel changes first.").into()));
    }
}

struct ChannelEditor {
    original: ChannelConfig,
    kind: ChannelKind,
    label: Entity<Field>,
    variable: Entity<Field>,
    endpoint: Entity<Field>,
    bearer: Entity<Field>,
    senders: Entity<TextareaState>,
    chats: Entity<TextareaState>,
    policy: ReplyPolicy,
    enabled: bool,
}

fn identifiers(text: &str) -> Vec<String> {
    text.split([',', '\r', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

pub(super) fn channel_fields(mut row: ChannelConfig, label: &str, variable: &str, endpoint: &str,
    senders: &str, chats: &str, policy: ReplyPolicy) -> Result<ChannelConfig, crate::assistants::Fault> {
    let optional = |text: &str| (!text.trim().is_empty()).then(|| text.trim().to_owned());
    row.label = label.trim().to_owned();
    row.token_env_var = optional(variable);
    row.endpoint_url = optional(endpoint).map(|url| if row.kind == ChannelKind::Webhook {
        ChannelEndpoint::Callback { callback_url: url, bearer_env_var: None }
    } else { ChannelEndpoint::Url(url) });
    row.who_can_ask = WhoCanAsk { default_deny: true, allow_senders: identifiers(senders),
        allow_chats: identifiers(chats), reply_policy: policy };
    row.validate()?;
    Ok(row)
}

impl ChannelEditor {
    fn new(row: ChannelConfig, theme: Theme, window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut field = |hint: &'static str, text: &str| {
            let field = cx.new(|cx| Field::new(hint, theme, 13.0, window, cx));
            field.update(cx, |f, cx| f.preset(text, window, cx));
            field
        };
        let label = field(tr!("Label"), &row.label);
        let variable = field(tr!("Variable name only"), row.token_env_var.as_deref().unwrap_or_default());
        let url = if row.kind == ChannelKind::Webhook { row.callback().map(|(url, _)| url) }
            else { row.endpoint_url.as_ref().map(ChannelEndpoint::url) };
        let endpoint = field(tr!("Optional"), url.unwrap_or_default());
        let bearer = field(tr!("Optional"), row.callback().and_then(|(_, name)| name).unwrap_or_default());
        let mut ids = |values: &[String]| {
            let area = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, 3)
                .submit_on_enter(false).placeholder(tr!("IDs separated by commas or new lines")));
            area.update(cx, |input, cx| input.set_value(values.join(", "), window, cx));
            area
        };
        Self { label, variable, endpoint, bearer, kind: row.kind, enabled: row.enabled, policy: row.who_can_ask.reply_policy,
            senders: ids(&row.who_can_ask.allow_senders), chats: ids(&row.who_can_ask.allow_chats), original: row }
    }

    fn select_kind(&mut self, kind: ChannelKind, window: &mut Window, cx: &mut Context<Workspace>) {
        if self.kind != kind && (self.kind == ChannelKind::Webhook || kind == ChannelKind::Webhook) {
            // Different services can use the same IDs for unrelated people.
            self.enabled = false;
            self.policy = ReplyPolicy::Ask;
            for field in [&self.variable, &self.endpoint, &self.bearer] {
                field.update(cx, |f, cx| f.clear(window, cx));
            }
            for area in [&self.senders, &self.chats] {
                area.update(cx, |input, cx| input.set_value(String::new(), window, cx));
            }
        }
        self.kind = kind;
    }

    fn config(&self, cx: &gpui_kit::App) -> Result<ChannelConfig, crate::assistants::Fault> {
        let mut row = self.original.clone();
        row.kind = self.kind;
        row.enabled = self.enabled;
        let mut row = channel_fields(row, self.label.read(cx).text(), self.variable.read(cx).text(), self.endpoint.read(cx).text(),
            &self.senders.read(cx).value(), &self.chats.read(cx).value(), self.policy)?;
        let name = self.bearer.read(cx).text().trim();
        if self.kind == ChannelKind::Webhook && !name.is_empty() {
            let Some(ChannelEndpoint::Callback { bearer_env_var, .. }) = &mut row.endpoint_url else {
                return Err(crate::assistants::Fault::Text(tr!("Check the server name, command or URL. Use variable names only.").into()));
            };
            *bearer_env_var = Some(name.to_owned());
            row.validate()?;
        }
        Ok(row)
    }
}

impl Sheet {
    pub(super) fn access_owner(&self) -> Option<&crate::assistants::record::Assistant> {
        let Which::Edit { id, seen } = &self.form else { return None };
        self.base.get(id).filter(|one| self.tab == Tab::Access && one.is_active() && one.host.is_empty() && *seen == one.revision)
    }

    pub(super) fn close_channel_form(&mut self, window: &mut Window, cx: &mut Context<Workspace>) -> bool {
        if self.channels.editor.take().is_none() { return false }
        self.channels.notice = None;
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    pub(super) fn channel_tab(&self, backwards: bool, window: &mut Window, cx: &mut Context<Workspace>) {
        let Some(form) = &self.channels.editor else { return };
        let mut fields = vec![form.label.read(cx).focus.clone(), form.variable.read(cx).focus.clone(), form.endpoint.read(cx).focus.clone()];
        if form.kind == ChannelKind::Webhook { fields.push(form.bearer.read(cx).focus.clone()); }
        fields.extend([form.senders.focus_handle(cx), form.chats.focus_handle(cx)]);
        let next = fields.iter().position(|f| f.is_focused(window)).map_or(0, |i|
            (i + if backwards { fields.len() - 1 } else { 1 }) % fields.len());
        window.focus(&fields[next], cx);
    }

    pub(super) fn channel_type(&self, text: &str, window: &mut Window, cx: &mut Context<Workspace>) -> bool {
        let Some(form) = &self.channels.editor else { return false };
        for field in [&form.label, &form.variable, &form.endpoint, &form.bearer] {
            if field.read(cx).focus.is_focused(window) {
                field.update(cx, |f, cx| f.type_text(text, window, cx));
                return true;
            }
        }
        for area in [&form.senders, &form.chats] {
            if area.focus_handle(cx).is_focused(window) {
                area.update(cx, |f, cx| f.replace(text.to_owned(), window, cx));
                return true;
            }
        }
        false
    }
}

pub(super) enum ChannelAction { Save, Enable(String, bool), Remove(String) }

impl Workspace {
    pub(super) fn edit_channel(&mut self, row: Option<ChannelConfig>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut().filter(|s| s.access_owner().is_some()) else { return };
        let row = if let Some(row) = row { row } else {
            // Never reuse a removed channel's inbox identities or polling cursor.
            let mut nonce = [0; 16];
            if crate::os_fs::random_bytes(&mut nonce).is_none() {
                sheet.channels.notice = Some(Err(tr!("Unavailable").into()));
                cx.notify();
                return;
            }
            ChannelConfig { id: crate::sha256::hex(&nonce), kind: ChannelKind::Telegram, label: String::new(), enabled: false,
                token_env_var: None, endpoint_url: None, who_can_ask: WhoCanAsk::default() }
        };
        let form = ChannelEditor::new(row, self.theme, window, cx);
        window.focus(&form.label.read(cx).focus.clone(), cx);
        sheet.channels.editor = Some(form);
        sheet.channels.notice = None;
        cx.notify();
    }

    pub(super) fn change_channel(&mut self, action: ChannelAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        let Some(opened) = sheet.access_owner().cloned() else { return };
        let result = (|| {
            let mut rows = channels::read(&opened)?;
            match action {
                ChannelAction::Save => {
                    let Some(editor) = &sheet.channels.editor else { return Ok(()) };
                    let row = editor.config(cx)?;
                    // Match by the original binding. channels::save rotates it
                    // if the provider, endpoint or account changed.
                    if let Some(old) = rows.iter_mut().find(|old| old.id == editor.original.id) { *old = row; }
                    else { rows.push(row); }
                }
                ChannelAction::Enable(id, on) => {
                    let Some(row) = rows.iter_mut().find(|row| row.id == id) else { return Ok(()) };
                    row.enabled = on;
                }
                ChannelAction::Remove(id) => rows.retain(|row| row.id != id),
            }
            channels::save(&self.assistants.store, &opened, &rows)
        })();
        match result {
            Ok(()) => {
                sheet.close_channel_form(window, cx);
                sheet.channels.notice = None;
                sheet.after_connector_change(&opened, self.assistants.store.inspect());
                if sheet.base.get(&opened.id) == Some(&opened) {
                    sheet.channels.notice = Some(Err(tr!("It was changed somewhere else meanwhile: close this and open it again").into()));
                }
                self.assistants.forget();
                cx.refresh_windows();
            }
            Err(why) => sheet.channels.notice = Some(Err(fault_words(&why))),
        }
        cx.notify();
    }

    fn check_bot_channels(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_mut().filter(|s| !s.channels.checking) else { return };
        let Some(one) = sheet.access_owner() else { return };
        let Ok(rows) = channels::read(one) else { return };
        let (id, editor) = (one.id.clone(), sheet.name.entity_id());
        sheet.channels.checking = true;
        sheet.channels.notice = None;
        let store = self.assistants.store.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { poll_channels(&store, &id, &rows) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| s.name.entity_id() == editor && s.channels.checking) {
                    sheet.channels.checking = false;
                    sheet.channels.notice = Some(result);
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
    }

    pub(super) fn bot_channel_section(&self, sheet: &Sheet, id: &AssistantId, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::Div> {
        let theme = self.theme;
        let one = sheet.access_owner().filter(|one| &one.id == id)?;
        let panel = &sheet.channels;
        let mut heading = div().flex().items_center().gap(px(design::XS));
        let mut content = div().flex().flex_col().gap(px(design::SM));
        if let Some(form) = &panel.editor {
            content = content.child(self.channel_form(form, window, cx));
        } else if let Ok(rows) = channels::read(one) {
            if panel.checking {
                heading = heading.child(anatomy::sub(theme.text_dim).child(tr!("Checking…")));
            } else if rows.iter().any(can_poll) {
                heading = heading.child(self.notes_chip("bot-channel-check".into(), tr!("Check now"), cx,
                    |this, _, cx| this.check_bot_channels(cx)));
            }
            heading = heading.child(self.notes_chip("bot-channel-add".into(), tr!("Add…"), cx,
                |this, window, cx| this.edit_channel(None, window, cx)));
            let mut items = Vec::new();
            for (i, row) in rows.into_iter().enumerate() {
                let key = format!("bot-channel-enable-{i}");
                let id = row.id.clone();
                let webhook = row.kind == ChannelKind::Webhook;
                let toggle = Switch::new(SharedString::from(key.clone())).small().checked(row.enabled)
                    .accessibility_label(SharedString::from(row.label.clone()))
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        cx.stop_propagation();
                        this.change_channel(ChannelAction::Enable(id.clone(), *on), window, cx);
                    }));
                let remove = row.id.clone();
                let title = row.label.clone();
                let policy = if row.who_can_ask.reply_policy == ReplyPolicy::Ask { tr!("Ask") } else { tr!("Auto") };
                let detail = if webhook && row.callback().is_none() {
                    format!("{} · {}", channel_name(row.kind), tr!("Messages"))
                } else { format!("{} · {policy}", channel_name(row.kind)) };
                let listen = (webhook && row.enabled).then(|| format!(
                    "cursio assistant webhook listen --assistant {} --channel {} --port 8080", one.id, row.id));
                let actions = div().flex().items_center().gap(px(design::SM))
                    .child(probe::named(div().child(toggle), move || key))
                    .child(self.notes_chip(format!("bot-channel-edit-{i}"), tr!("Edit"), cx,
                        move |this, window, cx| this.edit_channel(Some(row.clone()), window, cx)))
                    .child(self.notes_chip(format!("bot-channel-remove-{i}"), tr!("Remove"), cx,
                        move |this, window, cx| this.change_channel(ChannelAction::Remove(remove.clone()), window, cx)));
                items.push(anatomy::row(&theme, title, Some(detail), actions).into_any_element());
                if let Some(command) = listen {
                    let hint = command.clone();
                    let copy = self.notes_chip(format!("bot-channel-copy-{i}"), tr!("Copy"), cx, move |this, _, cx| {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(command.clone()));
                        this.say_here(tr!("Copied").to_string(), false, cx);
                    });
                    items.push(anatomy::row(&theme, tr!("Command"), Some(hint), copy).into_any_element());
                }
            }
            if items.is_empty() {
                content = content.child(anatomy::footnote(&theme, tr!("Both the sender and the group or DM must be listed.")));
            } else { content = content.child(anatomy::rows(&theme, items)); }
        } else {
            content = content.child(anatomy::sub(theme.warn).child(tr!("Check the server name, command or URL. Use variable names only.")));
        }
        if let Some(result) = &panel.notice {
            let (words, ink) = match result { Ok(words) => (words, theme.text_dim), Err(why) => (why, theme.warn) };
            content = content.child(anatomy::sub(ink).child(words.clone()));
        }
        Some(anatomy::section(anatomy::caption_with(&theme, tr!("Channels"), heading), content))
    }

    fn channel_form(&self, form: &ChannelEditor, window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let mut kinds = div().flex().flex_wrap().gap(px(design::XS)).p(px(design::SM));
        for (i, kind) in [ChannelKind::Telegram, ChannelKind::Slack, ChannelKind::Discord,
            ChannelKind::GitHub, ChannelKind::Linear, ChannelKind::Webhook].into_iter().enumerate() {
            let key = format!("bot-channel-kind-{i}");
            let chip = controls::chip(SharedString::from(key.clone()), channel_name(kind), theme).on(Tone::Floating)
                .selected(form.kind == kind).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(form) = this.assistants.sheet.as_mut().and_then(|s| s.channels.editor.as_mut()) {
                        form.select_kind(kind, window, cx);
                        cx.notify();
                    }
                }));
            kinds = kinds.child(probe::named(chip, move || key));
        }
        let webhook = form.kind == ChannelKind::Webhook;
        let toggle = Switch::new("bot-channel-enabled").small().checked(form.enabled)
            .accessibility_label(tr!("Enabled"))
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                cx.stop_propagation();
                if let Some(form) = this.assistants.sheet.as_mut().and_then(|s| s.channels.editor.as_mut()) {
                    form.enabled = *on;
                    cx.notify();
                }
            }));
        let mut rows = vec![kinds.into_any_element(),
            anatomy::row(&theme, tr!("Enabled"), None, probe::named(div().child(toggle), || "bot-channel-enabled".into())).into_any_element()];
        let mut fields = vec![(tr!("Label").to_owned(), &form.label, "bot-channel-label")];
        if webhook {
            fields.extend([
                (format!("{} · {}", tr!("Messages"), tr!("Token variable")), &form.variable, "bot-channel-variable"),
                (format!("{} · {}", tr!("Reply"), tr!("URL")), &form.endpoint, "bot-channel-endpoint"),
                (format!("{} · {}", tr!("Reply"), tr!("Token variable")), &form.bearer, "bot-channel-bearer"),
            ]);
        } else {
            fields.extend([(tr!("Token variable").to_owned(), &form.variable, "bot-channel-variable"),
                (tr!("Endpoint URL").to_owned(), &form.endpoint, "bot-channel-endpoint")]);
        }
        for (label, field, key) in fields {
            rows.push(anatomy::field_row(&theme, label, div().flex_1().min_w_0().child(self.notes_well(field, key, window, cx))).into_any_element());
        }
        if webhook {
            rows.push(anatomy::footnote(&theme, format!(
                "cursio assistant webhook listen · POST http://127.0.0.1:8080/ · X-Cursio-Secret\n{} · HTTPS / http://127.0.0.1 · Bearer ({})",
                tr!("Reply"), tr!("Optional"))).into_any_element());
        }
        rows.push(div().px(px(design::MD)).py(px(design::SM)).child(anatomy::row_title(&theme, tr!("Who can ask")))
            .child(anatomy::sub(theme.text_dim).child(tr!("Both the sender and the group or DM must be listed."))).into_any_element());
        for (label, area, key) in [(tr!("Sender IDs"), &form.senders, "bot-channel-senders"), (tr!("Group or DM IDs"), &form.chats, "bot-channel-chats")] {
            let state = if area.focus_handle(cx).is_focused(window) { FieldState::Focused } else { FieldState::Rest };
            let well = controls::field_well(&theme, state).id(key).flex_1().min_w_0().h_auto().py(px(design::XS))
                .child(div().min_w_0().flex_1().whole_letters_of(area)
                    .child(Textarea::new(area).xsmall().appearance(false).bordered(false).text_size(px(13.0)).line_height(px(18.0))));
            rows.push(anatomy::field_row(&theme, label, probe::named(well, move || key.into())).into_any_element());
        }
        let mut policies = controls::segmented(theme);
        for (policy, label, key) in [(ReplyPolicy::Ask, tr!("Ask"), "bot-channel-ask"), (ReplyPolicy::Auto, tr!("Auto"), "bot-channel-auto")] {
            let button = controls::segment(key, label, form.policy == policy, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(form) = this.assistants.sheet.as_mut().and_then(|s| s.channels.editor.as_mut()) {
                        form.policy = policy;
                        cx.notify();
                    }
                }));
            policies = policies.child(probe::named(button, move || key.into()));
        }
        rows.push(anatomy::row(&theme, tr!("Reply policy"), None, policies).into_any_element());
        let actions = div().flex().justify_end().items_center().gap(px(design::SM)).p(px(design::SM))
            .child(self.notes_chip("bot-channel-cancel".into(), tr!("Cancel"), cx, |this, window, cx| {
                if let Some(sheet) = this.assistants.sheet.as_mut() { sheet.close_channel_form(window, cx); }
            }))
            .child(self.notes_button("bot-channel-save".into(), tr!("Save"), widgets::Kind::Primary, cx,
                |this, window, cx| this.change_channel(ChannelAction::Save, window, cx)));
        rows.push(actions.into_any_element());
        anatomy::rows(&theme, rows)
    }
}

use crate::assistant_skills::{catalog, home::Home, projects::SkillFolders};
use crate::assistants::{package::catalog_skill, record::Assistant, soul, store::Store};
use crate::library::Library;
use std::io::{self, ErrorKind};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum SkillSource {
    Catalog,
    Library(PathBuf),
}

impl SkillSource {
    fn label(&self) -> &'static str {
        match self { Self::Catalog => tr!("Catalog"), Self::Library(_) => tr!("Library") }
    }

    fn body(&self, slug: &str) -> io::Result<String> {
        match self {
            Self::Catalog => catalog_skill(slug).map(|(_, skill)| skill.markdown()).ok_or(ErrorKind::NotFound.into()),
            Self::Library(root) => {
                crate::library::check_name(slug).map_err(|_| ErrorKind::InvalidInput)?;
                let folder = root.join(slug);
                if !root.symlink_metadata()?.is_dir() || !folder.symlink_metadata()?.is_dir()
                    || std::fs::read_dir(&folder)?.count() != 1 { return Err(ErrorKind::InvalidData.into()) }
                let (bytes, version) = soul::read(&folder.join("SKILL.md"), soul::LIMIT)?;
                if version.is_none() || bytes.is_empty() { return Err(ErrorKind::InvalidData.into()) }
                String::from_utf8(bytes).map_err(|_| ErrorKind::InvalidData.into())
            }
        }
    }
}

fn skill_choices(library: &Library) -> Vec<(String, SkillSource)> {
    let slugs: std::collections::BTreeSet<_> = catalog::TEMPLATES.iter().flat_map(|t| t.skills).map(|s| s.slug).collect();
    let mut choices: Vec<_> = slugs.into_iter().map(|slug| (slug.to_owned(), SkillSource::Catalog)).collect();
    let source = SkillSource::Library(library.skills_dir());
    // A bot owns one document per skill. Never silently omit a script or an asset.
    if let Ok(entries) = std::fs::read_dir(library.skills_dir()) {
        for entry in entries.flatten() {
            if let Ok(slug) = entry.file_name().into_string() && source.body(&slug).is_ok() {
                choices.push((slug, source.clone()));
            }
        }
    }
    choices.sort_by(|a, b| a.0.cmp(&b.0));
    choices
}

fn skill_home(store: &Store, one: &Assistant) -> io::Result<(Home, PathBuf)> {
    if !one.is_active() || !one.host.is_empty() { return Err(ErrorKind::PermissionDenied.into()) }
    let root = if one.allowed.iter().any(|a| crate::assistants::store::is_home(&a.root)) {
        soul::home(store, one)?
    } else { store.home_of(&one.id, &one.name) };
    let name = root.file_name().and_then(|s| s.to_str()).ok_or(ErrorKind::InvalidData)?;
    let dir = store.home_of(&one.id, name).join("skills");
    if SkillFolders::open(store, one)?.exists()? && !dir.try_exists()? { return Err(ErrorKind::InvalidData.into()) }
    Ok((Home::new(store, &one.id, name), dir))
}

pub(super) fn add_owned_skill(store: &Store, opened: &Assistant, project: Option<&ProjectId>,
    source: &SkillSource, slug: &str, body: &str, destination: &std::path::Path) -> io::Result<()>
{
    let people = store.inspect();
    if people.get(&opened.id) != Some(opened) || project.is_some_and(|id|
        crate::assistant_space::look_around::grant(&people, &opened.id, id).is_none()) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let (home, dir) = skill_home(store, opened)?;
    if dir != destination || source.body(slug)? != body { return Err(ErrorKind::InvalidData.into()) }
    let folders = SkillFolders::open(store, opened)?;
    // Home validates every ancestor. Hold the same folder lock as toggle
    // through both the paused-name check and the exclusive file creation.
    home.list(0)?;
    let turn = crate::install::hold(&dir.join("SKILL.md"));
    if turn.gave_up() { return Err(ErrorKind::WouldBlock.into()) }
    if folders.rows()?.iter().any(|(name, _)| name.eq_ignore_ascii_case(slug)) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    if *source == SkillSource::Catalog {
        let (template, skill) = catalog_skill(slug).ok_or(ErrorKind::NotFound)?;
        return home.seed(template, &[skill.slug]);
    }
    let folder = dir.join(slug);
    if folder.try_exists()? { return Err(ErrorKind::AlreadyExists.into()) }
    crate::atomic_file::private_folder(&folder)?;
    if !crate::atomic_file::write_new(&folder.join("SKILL.md"), body.as_bytes(), crate::atomic_file::PRIVATE)? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

#[derive(Clone)]
struct SkillTarget {
    editor: gpui_kit::EntityId,
    one: Assistant,
    project: Option<ProjectId>,
    dir: PathBuf,
}

impl SkillTarget {
    fn matches(&self, sheet: &Sheet) -> bool {
        sheet.name.entity_id() == self.editor && sheet.access_owner() == Some(&self.one) && sheet.project == self.project
    }
}

impl Workspace {
    pub(super) fn load_owned_skills(&self, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        let Some(one) = sheet.access_owner().cloned() else { return };
        let editor = sheet.name.entity_id();
        let store = self.assistants.store.clone();
        cx.spawn(async move |this, cx| {
            let rows = cx.background_executor().spawn(async move {
                SkillFolders::open(&store, &one).and_then(|folders| folders.rows())
            }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| s.name.entity_id() == editor
                    && s.tab == Tab::Access && s.channels.owned_skills.is_none()) {
                    sheet.channels.owned_skills = rows.ok();
                    cx.notify();
                }
            });
        }).detach();
    }

    fn confirm_owned_skill(&mut self, target: SkillTarget, source: SkillSource, slug: String,
        window: &mut Window, cx: &mut Context<Self>)
    {
        use gpui_kit::{PromptLevel, PromptButton};
        let Some(sheet) = self.assistants.sheet.as_mut().filter(|s| target.matches(s)) else { return };
        let body = match source.body(&slug) {
            Ok(text) => text,
            Err(error) => { sheet.fault = Some(crate::io_words::why(&error)); cx.notify(); return }
        };
        let detail = format!("{} · {} · {}\n{}\n{}", target.one.name, agent_name(&target.one.talks.agent), source.label(),
            target.dir.join(&slug).join("SKILL.md").display(), crate::graphemes::head(&body, 500));
        let answer = window.prompt(PromptLevel::Info, tr!("Add skill"), Some(&detail),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(tr!("Install"))], cx);
        cx.spawn(async move |this, cx| {
            if !matches!(answer.await, Ok(1)) { return }
            let store = this.update(cx, |this, _| {
                this.assistants.sheet.as_ref().filter(|s| target.matches(s)).map(|_| this.assistants.store.clone())
            }).ok().flatten();
            let Some(store) = store else { return };
            let checked = target.clone();
            let result = cx.background_executor().spawn(async move {
                add_owned_skill(&store, &checked.one, checked.project.as_ref(), &source, &slug, &body, &checked.dir)?;
                SkillFolders::open(&store, &checked.one)?.rows()
            }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| target.matches(s)) else { return };
                match result {
                    Ok(rows) => {
                        sheet.fault = None;
                        sheet.channels.owned_skills = Some(rows);
                        if let Some(view) = this.current_access(&target.one.id, cx) {
                            view.chat.update(cx, |chat, cx| chat.sheet_skills(target.one.id.as_str(), false, None, cx));
                        }
                    }
                    Err(error) => sheet.fault = Some(crate::io_words::why(&error)),
                }
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn pick_owned_skill(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        let Some(one) = sheet.access_owner().filter(|one| &one.id == id).cloned() else { return };
        let (editor, project) = (sheet.name.entity_id(), sheet.project.clone());
        let store = self.assistants.store.clone();
        let work = cx.background_executor().spawn(async move {
            let (_, dir) = skill_home(&store, &one)?;
            let installed = SkillFolders::open(&store, &one)?.rows()?;
            Ok::<_, io::Error>((one, dir, installed, skill_choices(&Library::current())))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(sheet) = this.assistants.sheet.as_mut().filter(|s| s.name.entity_id() == editor
                    && s.tab == Tab::Access && s.project == project) else { return };
                let (one, dir, installed, choices) = match result {
                    Ok(data) => data,
                    Err(error) => { sheet.fault = Some(crate::io_words::why(&error)); cx.notify(); return }
                };
                if sheet.access_owner() != Some(&one) { return }
                let target = SkillTarget { editor, one, project, dir };
                let here = cx.weak_entity();
                let theme = this.theme;
                let popup = controls::build_menu(window, cx, Some(360.0), move |mut menu, _, _| {
                    for (i, (slug, source)) in choices.into_iter().enumerate() {
                        let exists = installed.iter().any(|(name, _)| name.eq_ignore_ascii_case(&slug));
                        let mut label = format!("{slug} · {}", source.label());
                        if exists { label.push_str(&format!(" · {}", tr!("Installed"))); }
                        let (here, target) = (here.clone(), target.clone());
                        menu = menu.item(controls::menu_item(move |_, _| {
                            probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), || format!("bot-skill-pick-{i}"))
                        }).disabled(exists).on_click(move |_, window, cx| {
                            if !exists {
                                let _ = here.update(cx, |this, cx| {
                                    this.confirm_owned_skill(target.clone(), source.clone(), slug.clone(), window, cx);
                                });
                            }
                        }));
                    }
                    menu
                });
                this.show_tab_menu("bot-add-skill", None, window.mouse_position(), popup, window, cx);
            });
        }).detach();
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod webhook_tests {
    use super::*;
    use crate::testkit::assistants::personal;
    use crate::workspace::{assistants_tests::{scene, with}, profile_tab::NoProgramsOnPath};

    #[gpui_kit::test]
    fn webhook_setup_starts_disabled_and_keeps_rejected_credentials_editable(cx: &mut gpui_kit::TestAppContext) {
        let _no_programs = NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "webhook-form", &[(98972, "one")]);
        let (_guard, handle, ws, _clock) = opened;
        let id = store.create(personal("Elm")).unwrap();
        with(cx, handle, &ws, |ws, window, cx| {
            ws.open_assistant_sheet(Some(id.clone()), window, cx);
            ws.assistants.sheet.as_mut().unwrap().tab = Tab::Access;
            ws.edit_channel(None, window, cx);
            let form = ws.assistants.sheet.as_mut().unwrap().channels.editor.as_mut().unwrap();
            form.enabled = true;
            form.variable.update(cx, |field, cx| field.preset("OLD_TOKEN", window, cx));
            form.select_kind(ChannelKind::Webhook, window, cx);
            assert!(!form.enabled && form.variable.read(cx).text().is_empty());
            for (field, text) in [(&form.label, "Office"), (&form.variable, "INBOUND"),
                (&form.endpoint, "https://example.test/reply"), (&form.bearer, "INBOUND")] {
                field.update(cx, |field, cx| field.preset(text, window, cx));
            }
            ws.change_channel(ChannelAction::Save, window, cx);
            assert!(channels::read(store.inspect().get(&id).unwrap()).unwrap().is_empty());
            let form = ws.assistants.sheet.as_ref().unwrap().channels.editor.as_ref().unwrap();
            form.bearer.update(cx, |field, cx| field.preset("OUTBOUND", window, cx));
            ws.change_channel(ChannelAction::Save, window, cx);
            let row = channels::read(store.inspect().get(&id).unwrap()).unwrap().remove(0);
            assert!(!row.enabled);
            assert_eq!(row.callback(), Some(("https://example.test/reply", Some("OUTBOUND"))));
            ws.change_channel(ChannelAction::Enable(row.id.clone(), true), window, cx);
            let saved = channels::read(store.inspect().get(&id).unwrap()).unwrap().remove(0);
            assert!(saved.enabled && !can_poll(&saved));
            ws.edit_channel(Some(saved.clone()), window, cx);
            let form = ws.assistants.sheet.as_ref().unwrap().channels.editor.as_ref().unwrap();
            assert_eq!(form.config(cx).unwrap(), saved);
        });
    }
}
