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
        let head = div().flex().items_center().gap(px(design::SM))
            .child(Self::bot_picture(&one.id, &one.name, 28.0, theme))
            .child(anatomy::head(&theme, one.name.clone(), [anatomy::sub(theme.text_dim).truncate().child(details)]).min_w_0().flex_1())
            .child(probe::named(button, move || close.to_owned()));
        let mut tabs = controls::segmented(theme).w_full();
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
            tabs = tabs.child(probe::named(button, move || name.to_owned()));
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
        sheet.tab = page;
        sheet.access = None;
        sheet.connecting = None;
        sheet.body_scroll.set_offset(Default::default());
        if page == Tab::General {
            self.assistant_sheet_go(Stop::Name, window, cx);
            return;
        }
        window.focus(&sheet.focus, cx);
        self.attach_access(id, cx);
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
                sheet.access = Some(AccessView { pane, project: tie.project, rules, chat, _subscription: subscription, _lease: lease });
                return true;
            }
        }
        false
    }

    pub(super) fn bot_identity(&self, sheet: &Sheet, id: &AssistantId, seen: u64, name: gpui_kit::AnyElement, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let owner = id.clone();
        let avatar = Self::bot_picture(id, &sheet.fields.name, 44.0, theme).id("assistant-sheet-avatar").cursor_pointer()
            .tooltip(widgets::tip(tr!("Change avatar"), None, None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.pick_avatar(owner.clone(), seen, window, cx);
            }));
        let mut colours = div().flex().gap(px(design::SM));
        let selected = Self::bot_color(id, &sheet.fields.name);
        for at in SWATCHES {
            let (key, rgb) = mark::TINTS[at];
            let owner = id.clone();
            let dot = div().id(("assistant-tint", at)).size(px(18.0)).rounded_full().cursor_pointer()
                .border_1().border_color(if selected == rgb { theme.text } else { theme.card_border })
                .p(px(2.0)).child(div().size_full().rounded_full().bg(gpui_kit::rgb(rgb)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let Some(sheet) = this.assistants.sheet.as_mut() else { return };
                    if !matches!(&sheet.form, Which::Edit { id, .. } if id == &owner) { return }
                    let file = tint_file(&owner);
                    let result = crate::atomic_file::make_private_folders(file.parent().unwrap())
                        .and_then(|_| crate::atomic_file::write_quick(&file, key.as_bytes(), crate::atomic_file::PRIVATE));
                    if let Err(error) = result {
                        sheet.fault = Some(crate::io_words::why(&error));
                    } else {
                        TINTS.with_borrow_mut(|cache| cache.insert(owner.as_str().to_owned(), Some(rgb)));
                        cx.refresh_windows();
                    }
                    cx.notify();
                }));
            colours = colours.child(probe::named(dot, move || format!("assistant-tint-{key}")));
        }
        div().flex_none().flex().items_center().gap(px(design::MD))
            .child(probe::named(avatar, || "assistant-sheet-avatar".into()))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(design::SM))
                .child(div().flex().items_center().gap(px(design::SM)).child(anatomy::label(&theme, tr!("Name"))).child(name))
                .child(colours))
    }

    pub(super) fn bot_access(&self, sheet: &Sheet, id: &AssistantId, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let row = || div().w_full().flex_none().min_h(px(controls::ROW)).flex().items_center().gap(px(design::SM));
        let divider = || div().w_full().h(px(1.0)).flex_none().bg(theme.card_border);
        let source = self.current_access(id, cx);
        let (current, offered, detail) = source.map(|s| s.chat.read(cx).bot_permissions(cx))
            .unwrap_or_else(|| (None, [false; 3], tr!("Open the assistant’s Thread and try again").into()));
        let mut permissions = controls::segmented(theme);
        for (index, label) in [tr!("Ask"), tr!("Auto"), tr!("Full")].into_iter().enumerate() {
            let key = format!("assistant-permission-{index}");
            let owner = id.clone();
            let choice = controls::segment(SharedString::from(key.clone()), label, current == Some(index), theme)
                .when(!offered[index], |button| button.opacity(controls::DISABLED).cursor_default())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if offered[index] && let Some(source) = this.current_access(&owner, cx) {
                        source.chat.update(cx, |view, cx| view.set_bot_permission(owner.as_str(), index, cx));
                    }
                }));
            permissions = permissions.child(probe::named(choice, move || key));
        }
        let title = |label, detail: String| div().min_w_0().flex_1().flex().flex_col()
            .child(anatomy::label(&theme, label)).child(anatomy::sub(theme.text_dim).child(detail));
        let detail = source.map_or(detail.clone(), |s| {
            let project = sheet.base.get(id).and_then(|one| one.bound_folder(&s.project))
                .map(|p| self.config.project_label(std::path::Path::new(&p.root))).unwrap_or_default();
            format!("{} · {project} · {detail}", agent_name(&sheet.fields.agent))
        });
        let mut permission = div().w_full().flex_none().flex().flex_col().gap(px(design::XS))
            .child(row().child(title(tr!("Permissions"), detail)).child(probe::named(permissions, || "assistant-space-access".into())));
        let owner = id.clone();
        if let Some(view) = source {
            if current.is_some_and(|level| level != 0) && offered[0] {
                permission = permission.child(row().child(anatomy::sub(theme.text_dim).flex_1().child(tr!("Ask before making changes")))
                    .child(self.notes_button("assistant-permission-ask".into(), tr!("Revoke"), widgets::Kind::Quiet, cx, move |this, _, cx| {
                        if let Some(view) = this.current_access(&owner, cx) {
                            view.chat.update(cx, |chat, cx| chat.set_bot_permission(owner.as_str(), 0, cx));
                        }
                    })));
            }
            if let Some(rules) = &view.rules {
                for grant in rules {
                    permission = permission.child(self.bot_grant(id, &view.project, grant, cx));
                }
            } else {
                permission = permission.child(anatomy::sub(theme.warn).child(tr!("Assistant permissions are unavailable. Retry")));
            }
        } else if sheet.connecting.is_some() {
            permission = permission.child(anatomy::sub(theme.text_dim).child(tr!("Thread offline or starting")));
        } else {
            permission = permission.child(row().child(self.notes_button("assistant-access-open".into(), tr!("Open Thread"),
                widgets::Kind::Secondary, cx, move |this, window, cx| this.open_access_thread(&owner, window, cx))));
        }
        let (items, busy, status) = source.and_then(|s| s.chat.read(cx).bot_skills(id.as_str()))
            .map(|(items, busy, status)| (items.to_vec(), busy, status.to_owned()))
            .unwrap_or_else(|| (Vec::new(), true, tr!("Unavailable").to_owned()));
        let owner = id.clone();
        let sync = controls::icon_button("assistant-own-skills-sync", assets::RELOAD, theme).disabled(busy).tip_said(tr!("Sync skills"), None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if let Some(source) = this.current_access(&owner, cx) {
                    source.chat.update(cx, |view, cx| view.sheet_skills(owner.as_str(), true, None, cx));
                }
            }));
        let mut skills = div().w_full().flex_none().flex().flex_col().child(row().justify_between()
            .child(title(tr!("Skills"), tr_f!("From {name}’s folder", name = sheet.fields.name))).child(probe::named(sync, || "assistant-own-skills-sync".into())));
        if items.is_empty() || !status.is_empty() {
            skills = skills.child(anatomy::sub(theme.text_dim).child(if status.is_empty() { tr!("No skills installed yet").to_owned() } else { status }));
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
            skills = skills.child(row().child(div().min_w_0().flex_1().truncate().child(label))
                .child(probe::named(div().child(toggle), move || key)));
        }
        let servers = match source.and_then(|s| self.bot_servers(s, cx)) {
            None => tr!("Not listed").to_owned(),
            Some(names) if names.is_empty() => tr!("None seen").to_owned(),
            Some(names) => names.join(", "),
        };
        let report = format!("{} · {servers}", tr!("MCP servers reported by this Thread"));
        let owner = id.clone();
        let tools = row().id("assistant-space-tools").when(source.is_some(), |row| row.cursor_pointer())
            .child(title(tr!("Tools"), report))
            .child(anatomy::sub(theme.text_dim).child(tr!("Advanced tool rules…")))
            .child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_dim))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if let Some(source) = this.current_access(&owner, cx) {
                    this.assistant_tool_rules(source.pane, window, cx);
                } else {
                    this.open_access_thread(&owner, window, cx);
                }
            }));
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
        div().flex().flex_col().w_full().flex_none().gap(px(design::MD)).text_size(px(13.0)).text_color(theme.text)
            .child(permission).child(divider()).child(skills).child(divider())
            .child(probe::named(tools, || "assistant-space-tools".into())).child(divider())
            .child(row().child(anatomy::label(&theme, tr!("Notifications"))).children(notifications))
    }
}
