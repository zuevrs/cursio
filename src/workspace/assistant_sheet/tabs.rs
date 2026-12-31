//! All four pages use the same frame and bot identity. Only the active page owns focus.
use super::*;
use crate::assistants::record::Assistant;
use crate::workspace::{assistant_identity, assistant_notes::View};
use gpui_kit::component::Disableable as _;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::workspace) enum Tab { General, Memory, Automations, Access }

impl Tab {
    fn notes(self) -> Option<View> {
        match self {
            Self::Memory => Some(View::Decisions),
            Self::Automations => Some(View::Background),
            _ => None,
        }
    }
}

pub(super) struct AccessView {
    pub(super) pane: PaneId,
    pub(super) project: crate::assistants::id::ProjectId,
    pub(super) editing: Option<crate::assistant_grants::id::RuleId>,
    pub(super) binding: Option<crate::assistants::id::BindingId>,
    pub(super) rules: Option<Vec<crate::assistant_grants::rule_offer::StandingRuleSummary>>,
    pub(super) chat: Entity<ChatView>,
    _subscription: Subscription,
    _lease: Rc<()>,
}

const SWATCHES: [usize; 7] = [6, 3, 1, 5, 0, 4, 7];

thread_local! {
    static TINTS: std::cell::RefCell<BTreeMap<String, Option<u32>>> = Default::default();
}

fn tint_file(id: &AssistantId) -> PathBuf {
    crate::config::data_dir().join("assistant-colours").join(id.as_str())
}

pub(in crate::workspace) fn bot_colour(id: &AssistantId, name: &str) -> u32 {
    TINTS.with_borrow_mut(|cache| cache.entry(id.as_str().to_owned()).or_insert_with(|| {
        let saved = std::fs::read_to_string(tint_file(id)).ok()?;
        SWATCHES.into_iter().map(|n| mark::TINTS[n]).find(|(key, _)| *key == saved).map(|(_, rgb)| rgb)
    }).unwrap_or_else(|| mark::auto_rgb(name)))
}

// A provider may report its current short mode by name without mapping it to an
// access row. This fallback is for display only. Writes still require an offered row.
mod permissions {
    pub(super) fn presentation<'a>(level: Option<usize>, reported: &str, labels: [&'a str; 3]) -> Option<(usize, &'a str)> {
        let index = match level {
            Some(index) => index,
            None => [tr_const!("Ask"), tr_const!("Auto"), tr_const!("Full")].iter().zip(labels)
                .position(|(key, label)| reported.trim() == *key || reported.trim() == label)?,
        };
        labels.get(index).map(|&word| (index, word))
    }

    #[test]
    fn permissions_detail_and_choice_come_from_one_level() {
        let labels = ["ask", "automatic", "full"];
        for i in 0..3 {
            assert_eq!(presentation(Some(i), "Auto", labels), Some((i, labels[i])));
        }
        assert_eq!(presentation(None, "Auto", labels), Some((1, labels[1])));
        assert_eq!(presentation(None, labels[1], labels), Some((1, labels[1])));
        assert_eq!(presentation(None, "Auto review", labels), None);
        assert_eq!(presentation(Some(3), "Auto", labels), None);
    }
}

impl Sheet {
    /// Connector changes advance the same revision as General. Adopt only the
    /// write that just succeeded, without rebasing a stale or unrelated draft.
    pub(in crate::workspace) fn after_connector_change(&mut self, opened: &Assistant, latest: Snapshot) {
        let Which::Edit { id, seen } = &mut self.form else { return };
        if self.tab != Tab::Access || id != &opened.id || *seen != opened.revision || self.base.get(id) != Some(opened) { return }
        let Some(one) = latest.get(id).filter(|one| one.is_active() && one.revision == opened.revision + 1
            && crate::assistants::persona_save::same_owner(opened, one) && self.fields.matches_saved(one)) else { return };
        *seen = one.revision;
        self.base = Rc::new(latest);
    }
}

impl Workspace {
    /// Room participants and sidebar portraits share the saved swatch with the Thread header.
    pub(crate) fn bot_color(id: &AssistantId, name: &str) -> u32 {
        bot_colour(id, name)
    }

    pub(crate) fn bot_picture(id: &AssistantId, name: &str, size: f32, theme: Theme) -> gpui_kit::Div {
        let avatar = assistant_identity::avatar(id.as_str()).unwrap_or_default();
        let tint = widgets::Tint { rgb: Self::bot_color(id, name), chosen: true };
        let place = widgets::Place { corner: design::Form::Round.corner(), ..widgets::Place::square(size) };
        widgets::brand_card_in(place, tint, assistant_identity::face(avatar, name), None, true, theme)
    }

    pub(in crate::workspace) fn bot_heading(&self, one: &Assistant, active: Tab, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let folders: Vec<_> = one.allowed.iter().filter(|p| !crate::assistants::store::is_home(&p.root)).collect();
        let place = match folders.as_slice() {
            [] => tr!("Its own folder").to_owned(),
            [project] => self.config.project_label(std::path::Path::new(&project.root)),
            many => tr_n!(many.len(), "{n} Project", "{n} Projects"),
        };
        let details = format!("{} · {place}", agent_name(&one.talks.agent));
        let close = if active.notes().is_some() { "assistant-notes-close" } else { "assistant-sheet-cancel" };
        let button = controls::small_button(close, assets::CLOSE, theme).on(Tone::Floating)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if active.notes().is_some() { this.leave_assistant_notes(window, cx); }
                else { this.leave_assistant_sheet(window, cx); }
            }));
        let head = div().flex_none().flex().items_center().gap(px(design::SM))
            .child(Self::bot_picture(&one.id, &one.name, 28.0, theme))
            .child(anatomy::head(&theme, one.name.clone(), [anatomy::sub(theme.text_dim).truncate().child(details)]).min_w_0().flex_1())
            .child(probe::named(button, move || close.to_owned()));
        let mut tabs = controls::segmented(theme).w_full().flex_none();
        for (page, label, name) in [
            (Tab::General, tr!("General"), "assistant-sheet-general"),
            (Tab::Memory, tr!("Memory"), "assistant-notes-decisions"),
            (Tab::Automations, tr!("Automations"), "assistant-notes-background"),
            (Tab::Access, tr!("Access"), "assistant-sheet-access"),
        ] {
            let owner = one.id.clone();
            let button = controls::segment(name, label, page == active, theme).flex_1().min_w_0().justify_center()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if page != active || this.assistants.notes.card.as_ref().is_some_and(|card| card.view == View::History) {
                        this.bot_tab(&owner, page, window, cx);
                    }
                }));
            let stop = self.assistants.stop_of(name, cx);
            tabs = tabs.child(probe::named(controls::key_stop(button, &stop, name, &theme), move || name.to_owned()));
        }
        div().flex_none().flex().flex_col().gap(px(design::MD)).child(head).child(tabs)
    }

    fn bot_tab(&mut self, id: &AssistantId, page: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = &self.assistants.notes.card {
            if &card.id != id { return }
            if let Some(view) = page.notes() {
                self.notes_pick_view(view, window, cx);
                return;
            }
            if card.edit.is_some() {
                self.notes_pick_view(View::Decisions, window, cx);
                return;
            }
            let project = card.project().cloned();
            self.set_notes_aside(cx);
            self.open_assistant_sheet(Some(id.clone()), window, cx);
            if let Some(sheet) = self.assistants.sheet.as_mut() { sheet.project = project; }
        }
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        if !matches!(&sheet.form, Which::Edit { id: owner, .. } if owner == id) { return }
        if sheet.channels.has_form() {
            if let Some(sheet) = self.assistants.sheet.as_mut() {
                sheet.channels.finish_first();
                cx.notify();
            }
            return;
        }
        self.assistant_sheet_put_list_away(window, cx);
        self.commit_bot_edit(window, cx);
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        if sheet.refused.is_some() || sheet.fault.is_some() && sheet.tab == Tab::General { return }
        sheet.fault = None;
        if let Some(view) = page.notes() {
            let project = sheet.project.as_ref().filter(|p| sheet.base.get(id).is_some_and(|one| one.allowed.iter().any(|a| &a.project == *p))).cloned();
            self.open_assistant_notes_in(id.clone(), view, project.as_ref(), window, cx);
            if self.assistants.notes.card.is_some() { self.assistants.sheet = None; }
            return;
        }
        sheet.channels = Default::default();
        sheet.tab = page;
        sheet.access = None;
        sheet.connecting = None;
        sheet.body_scroll.set_offset(Default::default());
        if page == Tab::General {
            self.assistant_sheet_go(Stop::Name, window, cx);
            return;
        }
        window.focus(&sheet.focus, cx);
        if !self.attach_access(id, cx) { self.load_owned_skills(cx); }
        cx.notify();
    }

    pub(super) fn attach_access(&mut self, id: &AssistantId, cx: &mut Context<Self>) -> bool {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return false };
        if sheet.tab != Tab::Access || !matches!(&sheet.form, Which::Edit { id: current, .. } if current == id) { return false }
        let pane = self.tabs.get(self.active).map(|t| t.focused);
        if let Some(pane) = pane
            && let Some(tie) = self.space_tie(pane, cx)
            && tie.assistant == *id && tie.agent == sheet.fields.agent
            && sheet.project.as_ref().is_none_or(|project| *project == tie.project)
            && let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone())
            && chat.read(cx).space_owner() == Some(id.as_str()) {
            let rules = self.access_rules(id, &tie.project);
            let latest = Rc::new(self.assistants.store.read());
            let lease = Rc::new(());
            let subscription = cx.observe(&chat, |_, _, cx| cx.notify());
            chat.update(cx, |view, cx| {
                view.bind_bot_settings(&lease);
                view.sheet_skills(id.as_str(), false, None, cx);
            });
            if let Some(sheet) = self.assistants.sheet.as_mut() {
                // Opening a Thread can add a binding. Only adopt that revision
                // when the saved form still agrees with every editable field.
                if let Some(one) = latest.get(id).filter(|one| one.is_active() && sheet.fields.matches_saved(one)) {
                    sheet.form = Which::Edit { id: id.clone(), seen: one.revision };
                    sheet.base = latest;
                }
                sheet.project = Some(tie.project.clone());
                sheet.access = Some(AccessView { pane, project: tie.project, binding: tie.binding, editing: None, rules, chat, _subscription: subscription, _lease: lease });
                return true;
            }
        }
        false
    }

    pub(super) fn bot_identity(&self, sheet: &Sheet, id: &AssistantId, seen: u64, name: gpui_kit::AnyElement, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let owner = id.clone();
        let avatar = div().id("assistant-sheet-avatar").flex_none().shaped(design::Form::Round).cursor_pointer()
            .lit_shaped(&theme, design::Lit::Row).child(Self::bot_picture(id, &sheet.fields.name, 44.0, theme))
            .tooltip(widgets::tip(tr!("Change avatar"), None, None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.pick_avatar(owner.clone(), seen, window, cx);
            }));
        div().flex_none().flex().items_center().gap(px(design::MD))
            .child(probe::named(avatar, || "assistant-sheet-avatar".into()))
            .child(name)
            .when(sheet.host.is_empty() && sheet.fields.reach == Reach::Personal, |row| row.child(self.bot_package_buttons(true, cx)))
    }

    pub(super) fn bot_package_buttons(&self, export: bool, cx: &mut Context<Self>) -> gpui_kit::Div {
        div().flex().flex_none().items_center().gap(px(design::XS))
            .when(export, |row| row.child(self.notes_chip("bot-export-package".into(), tr!("Export…"), cx,
                |this, window, cx| {
                    this.commit_bot_edit(window, cx);
                    this.bot_package(true, window, cx);
                })))
            .child(self.notes_chip("bot-import-package".into(), tr!("Import…"), cx,
                |this, window, cx| {
                    this.commit_bot_edit(window, cx);
                    this.bot_package(false, window, cx);
                }))
    }

    pub(super) fn bot_pause_row(&self, sheet: &Sheet, id: &AssistantId, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let owner = id.clone();
        let key = "assistant-sheet-pause";
        let label = tr!("Pause bot");
        let toggle = Switch::new(key).small().checked(sheet.paused)
            .accessibility_label(if sheet.paused { tr!("Resume bot") } else { label })
            .on_click(cx.listener(move |this, next: &bool, window, cx| {
                cx.stop_propagation();
                this.commit_bot_edit(window, cx);
                let Some(sheet) = this.assistants.sheet.as_mut() else { return };
                let Which::Edit { id, seen } = &sheet.form else { return };
                if id != &owner || sheet.refused.is_some() || !sheet.base.get(id).is_some_and(|one| sheet.fields.matches_saved(one)) {
                    return;
                }
                let result = crate::assistant_availability::set_paused(id.as_str(), Some(*seen), *next);
                sheet.paused = crate::assistant_availability::paused(id.as_str());
                sheet.fault = result.err();
                if sheet.fault.is_none() {
                    this.delegate.forget();
                    this.mend_waiting_hand_offs();
                    if !*next { this.keep_triggers_stepped(window, cx); this.refresh_bot_look(owner.clone(), cx); }
                    cx.refresh_windows();
                }
                cx.notify();
            }));
        anatomy::row(&self.theme, label, None, probe::named(div().child(toggle), move || key.into())).into_any_element()
    }

    pub(in crate::workspace) fn bot_navigation(&self, row: Stateful<gpui_kit::Div>, key: &'static str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let handle = self.assistants.stop_of(key, cx);
        probe::named(controls::key_stop(row, &handle, key, &self.theme), move || key.into()).into_any_element()
    }

    pub(super) fn bot_access(&self, sheet: &Sheet, id: &AssistantId, window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let source = self.current_access(id, cx);
        let labels = [tr!("Ask"), tr!("Auto"), tr!("Full")];
        let (level, offered, reported) = source.map(|s| s.chat.read(cx).bot_permissions(cx)).unwrap_or_default();
        let selection = permissions::presentation(level, &reported, labels);
        let current = selection.map(|(index, _)| index);
        let detail = if let (Some(view), Some((_, label))) = (source, selection) {
            let project = sheet.base.get(id).and_then(|one| one.bound_folder(&view.project))
                .map(|p| if crate::assistants::store::is_home(&p.root) { tr!("Its own folder").to_owned() }
                    else { self.config.project_label(std::path::Path::new(&p.root)) }).unwrap_or_default();
            format!("{} · {project} · {label}", agent_name(&sheet.fields.agent))
        } else if source.is_some() {
            tr!("No permission level reported").to_owned()
        } else { tr!("Open the assistant’s Thread and try again").to_owned() };
        let mut permissions = controls::segmented(theme);
        for (index, label) in labels.into_iter().enumerate() {
            let key = format!("assistant-permission-{index}");
            let owner = id.clone();
            let choice = controls::segment(SharedString::from(key.clone()), label, current == Some(index), theme)
                .when(current.is_none() || !offered[index] && current != Some(index), |button| button.opacity(controls::DISABLED).cursor_default())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if current.is_some() && current != Some(index) && offered[index] && let Some(source) = this.current_access(&owner, cx) {
                        source.chat.update(cx, |view, cx| view.set_bot_permission(owner.as_str(), index, cx));
                    }
                }));
            permissions = permissions.child(probe::named(choice, move || key));
        }
        let mut permission = vec![anatomy::row(&theme, tr!("Permissions"), Some(detail),
            probe::named(permissions, || "assistant-space-access".into())).into_any_element()];
        let owner = id.clone();
        if let Some(view) = source {
            if current.is_some_and(|level| level != 0) {
                let key = "assistant-permission-ask";
                let revoke = controls::chip(key, tr!("Revoke"), theme).on(Tone::Floating)
                    .when(!offered[0], |chip| chip.opacity(controls::DISABLED).cursor_default())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if offered[0] && let Some(view) = this.current_access(&owner, cx) {
                            view.chat.update(cx, |chat, cx| chat.set_bot_permission(owner.as_str(), 0, cx));
                        }
                    }));
                permission.push(anatomy::row(&theme, tr!("Ask before making changes"), None,
                    probe::named(revoke, move || key.into())).into_any_element());
            }
            if let Some(rules) = &view.rules {
                for grant in rules {
                    if let Some(binding) = &view.binding {
                        let owner = crate::workspace::assistant_notes_background::Whose {
                            assistant: id.clone(), project: view.project.clone(), binding: binding.clone(),
                        };
                        let editor = crate::workspace::assistant_rules::RuleEditor::Access(owner, view.pane, sheet.name.entity_id());
                        permission.extend(self.standing_editor(editor, grant, view.editing.as_ref() == Some(grant.id()), cx));
                    }
                }
            } else {
                permission.push(anatomy::sub(theme.warn).p(px(design::MD)).child(tr!("Assistant permissions are unavailable. Retry")).into_any_element());
            }
        } else if sheet.connecting.is_some() {
            permission.push(anatomy::sub(theme.text_dim).p(px(design::MD)).child(tr!("Thread offline or starting")).into_any_element());
        } else {
            permission.push(div().px(px(design::MD)).py(px(design::XS))
                .child(self.notes_chip("assistant-access-open".into(), tr!("Open Thread"), cx,
                    move |this, window, cx| this.open_access_thread(&owner, window, cx))).into_any_element());
        }
        permission.extend(self.parallel_tasks_row(sheet, cx));
        let (items, busy, status) = source.and_then(|s| s.chat.read(cx).bot_skills(id.as_str()))
            .map(|(items, busy, status)| (items.to_vec(), busy, status.to_owned()))
            .or_else(|| sheet.channels.owned_skills.clone().map(|items| (items, true, String::new())))
            .unwrap_or_else(|| (Vec::new(), true, tr!("Unavailable").to_owned()));
        let owner = id.clone();
        let sync = self.notes_icon("assistant-own-skills-sync", assets::RELOAD, tr!("Sync skills"), cx).disabled(busy)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if let Some(source) = this.current_access(&owner, cx) {
                    source.chat.update(cx, |view, cx| view.sheet_skills(owner.as_str(), true, None, cx));
                }
            }));
        let owner = id.clone();
        let actions = div().flex().items_center().gap(px(design::XS))
            .when(sheet.access_owner().is_some(), |row| row.child(self.notes_chip("bot-add-skill".into(), tr!("Add skill"), cx,
                move |this, window, cx| this.pick_owned_skill(&owner, window, cx)))).child(sync);
        let heading = div().flex().flex_col()
            .child(anatomy::caption_with(&theme, tr!("Skills"), actions))
            .child(anatomy::caption(&theme, tr_f!("From {name}’s folder", name = sheet.fields.name)).text_color(theme.text_faint));
        let mut skills = Vec::new();
        if items.is_empty() || !status.is_empty() {
            let words = if status.is_empty() { tr!("No skills installed yet").to_owned() } else { status };
            skills.push(anatomy::sub(theme.text_dim).p(px(design::MD)).child(words).into_any_element());
        }
        for (slug, enabled) in items {
            let owner = id.clone();
            let key = format!("assistant-own-skill-{slug}");
            let label = crate::assistant_grants::scrub::text(&slug);
            let toggle = Switch::new(SharedString::from(key.clone())).small().checked(enabled).disabled(busy)
                .accessibility_label(SharedString::from(label.clone()))
                .on_click(cx.listener(move |this, next: &bool, _, cx| {
                    cx.stop_propagation();
                    if let Some(source) = this.current_access(&owner, cx) {
                        source.chat.update(cx, |view, cx| view.sheet_skills(owner.as_str(), true, Some((slug.clone(), *next)), cx));
                    }
                }));
            skills.push(anatomy::row(&theme, label, None, probe::named(div().child(toggle), move || key)).into_any_element());
        }
        let reported = source.and_then(|s| self.bot_servers(s, cx));
        let servers = match &reported {
            None => tr!("Not listed").to_owned(),
            Some(names) if names.is_empty() => tr!("None seen").to_owned(),
            Some(names) => names.join(", "),
        };
        let connected = match sheet.base.get(id).and_then(|one| one.bot_settings().ok()) {
            Some(settings) => {
                let config = &settings.connectors;
                if let Some(names) = &reported {
                    let count = crate::workspace::assistant_toolbox::connected_count(config, names);
                    if count == 0 { tr!("None yet").to_owned() } else { tr_f!("{n} connected", n = count) }
                } else if config.servers.is_empty() && config.host_mcp_allowlist.is_empty() {
                    tr!("None yet").to_owned()
                } else { tr!("Not listed").to_owned() }
            }
            None => tr!("Unavailable").to_owned(),
        };
        let owner = id.clone();
        let mcp = anatomy::navigation(&theme, "assistant-space-mcp", tr!("MCP servers"),
            Some(tr_f!("Reported by this Thread · {servers}", servers = servers)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if let Some(source) = this.current_access(&owner, cx) { this.assistant_toolbox(source.pane, window, cx); }
                else { this.open_access_thread(&owner, window, cx); }
            }));
        let owner = id.clone();
        let add = self.notes_chip("assistant-space-connectors".into(), tr!("Add…"), cx, move |this, window, cx| {
            if let Some(source) = this.current_access(&owner, cx) { this.bot_connectors(source.pane, window, cx); }
            else { this.open_access_thread(&owner, window, cx); }
        });
        let owner = id.clone();
        let edit = self.notes_chip("assistant-space-soul".into(), tr!("Edit"), cx, move |this, window, cx| {
            if this.assistants.sheet.as_ref().is_some_and(|sheet| sheet.tab == Tab::Access &&
                matches!(&sheet.form, Which::Edit { id, .. } if id == &owner)) {
                this.open_sheet_soul(owner.clone(), window, cx);
            }
        });
        let owner = id.clone();
        let advanced = anatomy::navigation(&theme, "assistant-space-tools", tr!("Advanced tool rules…"), None)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if let Some(source) = this.current_access(&owner, cx) { this.assistant_tool_rules(source.pane, window, cx); }
                else { this.open_access_thread(&owner, window, cx); }
            }));
        let tools = anatomy::rows(&theme, [
            self.bot_navigation(mcp, "assistant-space-mcp", cx),
            anatomy::row(&theme, tr!("Connectors"), Some(connected), add).into_any_element(),
            anatomy::row(&theme, tr!("SOUL.md"), Some(tr!("Personality and standing rules").into()), edit).into_any_element(),
            self.bot_navigation(advanced, "assistant-space-tools", cx),
        ]);
        let owner = id.clone();
        let notifications = sheet.notifications.map(|draft| draft.current.switches(theme, move |this: &mut Self, kind, on, cx| {
            let Some(sheet) = this.assistants.sheet.as_mut() else { return };
            if !matches!(&sheet.form, Which::Edit { id, .. } if id == &owner) { return }
            let mut next = notices::Draft::load(owner.as_str());
            *next.current.setting(kind) = on;
            sheet.fault = next.save(owner.as_str()).err();
            sheet.notifications = Some(notices::Draft::load(owner.as_str()));
            cx.notify();
        }, cx));
        div().flex().flex_col().w_full().flex_none().gap(px(design::LG)).text_size(px(13.0)).text_color(theme.text)
            .child(anatomy::rows(&theme, permission))
            .children(self.bot_channel_section(sheet, id, window, cx))
            .child(anatomy::section(heading, anatomy::rows(&theme, skills)))
            .child(anatomy::section(anatomy::caption(&theme, tr!("Tools & context")), tools))
            .children(notifications.map(|rows| anatomy::section(anatomy::caption(&theme, tr!("Notifications")), rows)))
    }
}
