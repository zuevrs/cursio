use super::*;
use crate::assistants::binding::Binding;

const RENAME: &str = "assistant-thread-name";

#[derive(Clone)]
pub(super) struct Target {
    owner: AssistantId,
    revision: u64,
    binding: Binding,
    title: String,
    archived: bool,
}

impl Target {
    fn state(&self) -> Option<String> {
        search::ticket(self.owner.as_str(), self.revision, self.binding.id.as_str(), self.binding.generation,
            self.binding.conversation.as_deref()?, self.archived)
    }
}

#[derive(Clone)]
pub(super) struct RowMenu {
    owner: AssistantId,
    revision: u64,
    project: ProjectId,
    pane: Option<PaneId>,
    saved: Option<Target>,
}

impl RowMenu {
    pub(super) fn new(row: &Destination, project: ProjectId, pane: Option<PaneId>) -> Self {
        Self {
            owner: row.assistant.clone(), revision: row.revision, project, pane,
            saved: row.target(),
        }
    }
}

#[derive(Clone, Copy)]
enum Pick {
    Open, Rename, Pin(bool), Home, Close, Archive, Remove,
}

#[derive(PartialEq)]
struct Checked {
    pane: Option<PaneId>,
    mark: Option<String>,
    can_resume: bool,
    home: bool,
}

impl Workspace {
    /// Native rows handle secondary presses inside the tab before the outer
    /// Thread sees them. Keep tab operations and share the saved Thread menu.
    pub(in crate::workspace) fn assistant_tab_actions(
        &self, pane: PaneId, cx: &mut Context<Self>,
    ) -> Option<gpui_kit::component::menu::PopupMenuItem> {
        let snapshot = self.assistants_seen().snapshot;
        let tie = self.tie_of_pane(pane, &snapshot, cx)?;
        let one = snapshot.get(&tie.assistant)?;
        let key = tie.binding?;
        let binding = one.bindings.iter().find(|b| b.id == key)?;
        let session = binding.conversation.as_deref()?;
        let past = self.assistant_resume_row(&binding.who.agent, session).ok()?;
        let (mark, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));
        let title = self.session_given(&mark).or_else(|| {
            self.panes.get(&pane)?.terminal.read(cx).chat()?.title.clone()
        }).or_else(|| past.map(|p| p.title.clone())).unwrap_or_default();
        let target = Target {
            owner: tie.assistant, revision: one.revision, binding: binding.clone(), title, archived,
        };
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        Some(controls::menu_item(move |_, _| {
            probe::named(controls::menu_line(tr!("Thread actions"), Default::default(), true, theme),
                || "tab-menu-assistant-thread".to_string())
        }).on_click(move |_, window, cx| {
            owner.update(cx, |this, cx| {
                this.close_tab_menu(window, cx);
                let at = window.mouse_position();
                if this.checked_mark(&target, cx).is_some() {
                    this.thread_menu(target.clone(), at, window, cx);
                } else {
                    this.notice_error(tr!("Search bots again"), cx);
                }
            }).ok();
        }))
    }

    /// Task links may offer the existing archive action. Only a separate
    /// menu press can change the mark, after checking the binding again.
    pub(in crate::workspace) fn offer_archived_source(&mut self, owner: &AssistantId, revision: u64,
        binding: &Binding, window: &mut Window, cx: &mut Context<Self>) -> bool
    {
        let mut target = Target {
            owner: owner.clone(), revision, binding: binding.clone(), title: String::new(), archived: true,
        };
        let Some(key) = self.checked_mark(&target, cx) else { return false };
        let Some(session) = binding.conversation.as_deref() else { return false };
        target.title = self.session_given(&key)
            .or_else(|| self.assistant_session_row(&binding.who.agent, session).map(|row| row.title.clone()))
            .unwrap_or_default();
        self.thread_menu(target, window.mouse_position(), window, cx);
        true
    }

    pub(super) fn checked_mark(&self, target: &Target, cx: &gpui_kit::App) -> Option<String> {
        let checked = self.saved_thread(target, cx)?;
        if checked.can_resume { checked.mark } else { None }
    }

    fn saved_thread(&self, target: &Target, cx: &gpui_kit::App) -> Option<Checked> {
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(&target.owner)?;
        let binding = &target.binding;
        if self.machine.is_some() || !snapshot.can_manage_thread(&target.owner, target.revision, binding) { return None }
        let session = binding.conversation.as_deref()?;
        let past = self.assistant_resume_row(&binding.who.agent, session).ok()?;
        let folder = one.allowed.iter().find(|f| f.project == binding.project)?;
        if past.is_some_and(|p| p.archived || p.cwd != std::path::Path::new(&folder.root)) { return None }
        let local = self.strip_holder(binding, session, &folder.root, cx).ok()?;
        if !search::can_edit(local, self.assistant_holder(session, &binding.who.agent, cx)) { return None }
        let (key, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));
        (archived == target.archived).then(|| Checked {
            mark: Some(key), pane: local.map(|(pane, _)| pane),
            can_resume: binding.retired.is_none_or(|end| end.why == crate::assistants::binding::Ended::Closed),
            home: self.sidebar_home(one, &binding.project).is_some_and(|home| home.id == binding.id),
        })
    }

    /// A pane can precede its session, or outlive an ambiguous history entry.
    /// In either case it can be closed without guessing which saved session to edit.
    fn checked_row(&self, row: &RowMenu, cx: &gpui_kit::App) -> Option<Checked> {
        if let Some(target) = &row.saved && let Some(checked) = self.saved_thread(target, cx)
            && row.pane.is_none_or(|pane| Some(pane) == checked.pane)
        {
            return Some(checked);
        }
        let pane = row.pane?;
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(&row.owner)?;
        let tie = self.tie_of_pane(pane, &snapshot, cx)?;
        if one.revision != row.revision || tie.assistant != row.owner || tie.project != row.project
            || tie.binding.as_ref() != row.saved.as_ref().map(|t| &t.binding.id) || self.tab_of_pane(pane).is_none()
        {
            return None;
        }
        Some(Checked { pane: Some(pane), mark: None, can_resume: false, home: false })
    }

    pub(super) fn thread_menu(&mut self, target: Target, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.thread_row_menu(RowMenu {
            owner: target.owner.clone(), revision: target.revision, project: target.binding.project.clone(),
            pane: None, saved: Some(target),
        }, at, window, cx);
    }

    pub(super) fn thread_row_menu(&mut self, row: RowMenu, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(checked) = self.checked_row(&row, cx) else { return self.notice_error(tr!("Search bots again"), cx) };
        let archived = row.saved.as_ref().is_some_and(|target| target.archived);
        let mut actions = Vec::new();
        if checked.pane.is_some() || checked.can_resume && !archived {
            actions.push((Pick::Open, tr!("Open"), "assistant-thread-open"));
        }
        actions.push((Pick::Rename, tr!("Rename\u{2026}"), "assistant-thread-rename"));
        if let Some(key) = &checked.mark {
            if !archived {
                let pinned = self.thread_pinned(key);
                let label = if pinned { tr!("Unpin") } else { tr!("Pin to the top") };
                actions.push((Pick::Pin(pinned), label, "assistant-thread-pin"));
                if !checked.home && checked.can_resume {
                    actions.push((Pick::Home, tr!("Set as Home"), "assistant-thread-home"));
                }
            }
        } else if let Some(ix) = checked.pane.and_then(|pane| self.tab_of_pane(pane)) {
            let pinned = self.tabs[ix].pinned;
            let label = if pinned { tr!("Unpin tab") } else { tr!("Pin tab") };
            actions.push((Pick::Pin(pinned), label, "assistant-thread-pin"));
        }
        if checked.pane.is_some() {
            actions.push((Pick::Close, tr!("Close"), "assistant-thread-close"));
        }
        if checked.mark.is_some() {
            let change = if archived { tr!(crate::row_verbs::UNARCHIVE) } else { tr!(crate::row_verbs::ARCHIVE) };
            actions.push((Pick::Archive, change, if archived { "assistant-thread-restore" } else { "assistant-thread-archive" }));
            actions.push((Pick::Remove, tr!("Remove from list"), "assistant-thread-remove"));
        }
        let theme = self.theme;
        let owner = cx.weak_entity();
        let popup = controls::build_menu(window, cx, Some(260.0), move |mut menu, _, _| {
            let ticket = Rc::new((row, checked));
            for (pick, label, name) in actions {
                let (owner, ticket) = (owner.clone(), ticket.clone());
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), move || name.to_string())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.pick_thread(&ticket.0, &ticket.1, pick, window, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-thread-actions", None, at, popup, window, cx);
    }

    fn pick_thread(&mut self, row: &RowMenu, checked: &Checked, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if self.checked_row(row, cx).as_ref() != Some(checked) {
            return self.notice_error(tr!("Search bots again"), cx);
        }
        if let Some(pane) = checked.pane && let Some(ix) = self.tab_of_pane(pane) {
            if matches!(pick, Pick::Open) || checked.mark.is_none() && matches!(pick, Pick::Rename) {
                self.select_tab_at(ix, window, cx);
                self.space_conversation(pane, &row.owner, cx);
                self.focus_pane(pane, window, cx);
                if matches!(pick, Pick::Rename) { self.start_pane_rename(pane, window, cx); }
                return;
            }
            if checked.mark.is_none() {
                match pick {
                    Pick::Pin(was) if self.tabs[ix].pinned == was => self.set_pinned(self.tabs[ix].id, !was, cx),
                    Pick::Close => self.request_close_pane(pane, false, window, cx),
                    _ => self.notice_error(tr!("Search bots again"), cx),
                }
                return;
            }
        }
        let (Some(target), Some(key)) = (&row.saved, &checked.mark) else {
            return self.notice_error(tr!("Search bots again"), cx);
        };
        let binding = &target.binding;
        match pick {
            Pick::Open => self.open_bound_thread(&row.owner, &row.project, binding.id.as_str(), window, cx),
            Pick::Pin(was) if self.thread_pinned(key) == was => self.toggle_session_pin(key, cx),
            Pick::Pin(_) => self.notice_error(tr!("Search bots again"), cx),
            Pick::Home => {
                match self.assistants.store.change(|snapshot, _| snapshot.set_thread_home(&row.owner, row.revision, binding)) {
                    Ok(()) => { self.assistants.forget(); cx.notify(); }
                    Err(fault) => self.say_here(fault.to_string(), true, cx),
                }
            }
            Pick::Rename => {
                let Some(ticket) = target.state() else { return self.notice_error(tr!("Search bots again"), cx) };
                let state = search::edit_state(&ticket, self.session_given(key).as_deref());
                let ask = crate::palette::Ask {
                    what: RENAME, state, hint: tr!("Name it").to_owned(), preset: target.title.clone(),
                };
                // Previous-agent panes do not appear in the searchable destinations.
                self.assistants.branches.renaming = (!checked.can_resume).then(|| target.clone());
                let theme = self.theme;
                let palette = cx.new(|cx| crate::palette::Palette::asking_name(ask, theme, window, cx));
                self.show_palette(palette, window, cx);
            }
            Pick::Archive if target.archived => self.edit_thread_marks(key, None, false, cx),
            Pick::Close | Pick::Archive | Pick::Remove => {
                let empty = !self.thread_pinned(key) && self.session_given(key).is_none()
                    && checked.pane.is_some_and(|pane| self.empty_bot_thread(pane, binding, cx));
                if matches!(pick, Pick::Close) && (!empty || target.archived) {
                    if let Some(pane) = checked.pane { self.request_close_pane(pane, false, window, cx); }
                    return;
                }
                self.put_bot_thread_away(target, key, checked.pane, !matches!(pick, Pick::Archive), window, cx);
            }
        }
    }

    pub(super) fn empty_bot_thread(&self, pane: PaneId, binding: &Binding, cx: &gpui_kit::App) -> bool {
        let Some(held) = self.panes.get(&pane) else { return false };
        let terminal = held.terminal.read(cx);
        let Some(session) = binding.conversation.as_deref() else { return false };
        self.assistants.branches.fresh.borrow().get(&pane).is_some_and(|id| id == binding.id.as_str())
            && binding.is_active() && binding.tasks.is_empty() && terminal.resumed_from().is_none()
            && terminal.session() == Some(session) && terminal.chat().is_some_and(|log|
                !crate::workspace::agent_switch::said_something(log) && !crate::workspace::agent_switch::is_at_work(log))
            && !held.chat.as_ref().is_some_and(|chat| chat.read(cx).has_draft(cx))
            && matches!(self.assistant_resume_row(&binding.who.agent, session), Ok(None))
    }

    fn put_bot_thread_away(&mut self, target: &Target, key: &str, pane: Option<PaneId>, remove: bool,
        window: &mut Window, cx: &mut Context<Self>)
    {
        // A close question can outlive the menu. Wait for the answer before
        // changing history, including when a busy background pane asks first.
        let marked = !target.archived && self.config.ask_before_archive;
        if marked {
            self.edit_thread_marks(key, None, true, cx);
            let Some(session) = target.binding.conversation.as_deref() else { return };
            let at = self.assistant_session_row(&target.binding.who.agent, session).map_or(UNIX_EPOCH, |row| row.at);
            if !self.session_archived(key, at) { return }
        }
        if let Some(pane) = pane {
            self.request_close_pane(pane, false, window, cx);
            if self.panes.contains_key(&pane) {
                let (target, key) = (target.clone(), key.to_owned());
                let tab = self.tab_of_pane(pane).map(|ix| self.tabs[ix].id);
                if tab.is_some() && self.close_ask_tab() == tab {
                    self.assistants.branches.closing = Some(cx.observe_self(move |this, cx| {
                        if this.close_ask_tab() == tab { return }
                        this.assistants.branches.closing = None;
                        if !this.panes.contains_key(&pane) {
                            this.finish_put_away(&target, &key, marked, remove, cx);
                        } else if marked {
                            this.undo_session_archive(&key, Default::default(), cx);
                        }
                    }));
                } else if marked {
                    self.undo_session_archive(&key, Default::default(), cx);
                }
                return;
            }
        }
        self.finish_put_away(target, key, marked, remove, cx);
    }

    fn finish_put_away(&mut self, target: &Target, key: &str, marked: bool, remove: bool, cx: &mut Context<Self>) {
        let result = self.assistants.store.change(|snapshot, now| {
            snapshot.put_thread_away(&target.owner, target.revision, &target.binding, remove, now)
        });
        match result {
            Ok(()) => {
                self.assistants.forget();
                if !target.archived && !marked { self.edit_thread_marks(key, None, true, cx); }
                cx.notify();
            }
            Err(fault) => {
                if marked { self.undo_session_archive(key, Default::default(), cx); }
                self.say_here(fault.to_string(), true, cx);
            }
        }
    }

    pub(in crate::workspace) fn assistant_thread_answered(&mut self, what: &str, state: &str, text: &str, cx: &mut Context<Self>) -> bool {
        if what != RENAME { return false }
        let target = self.assistants.branches.renaming.take().or_else(|| {
            self.assistant_destinations(cx).into_iter().filter_map(|row| row.target())
                .find(|target| target.state().is_some_and(|ticket| state.starts_with(&ticket)))
        });
        let key = target.and_then(|target| {
            let ticket = target.state()?;
            let key = self.saved_thread(&target, cx)?.mark?;
            (search::edit_state(&ticket, self.session_given(&key).as_deref()) == state).then_some(key)
        });
        if let Some(key) = key {
            self.edit_thread_marks(&key, Some(text), false, cx);
        } else {
            self.notice_error(tr!("Search bots again"), cx);
        }
        true
    }
}

impl Destination {
    pub(super) fn target(&self) -> Option<Target> {
        if self.home { return None }
        Some(Target {
            owner: self.assistant.clone(), revision: self.revision, binding: self.thread.clone()?,
            title: self.title.clone(), archived: self.archived,
        })
    }
}

impl Workspace {
    /// The selection belongs to this launch. Opening the menu neither changes
    /// the assistant nor creates a placeholder pane outside its Project.
    pub(in crate::workspace) fn pick_bot_thread(&mut self, one: &crate::assistants::record::Assistant, source: &Binding,
        window: &mut Window, cx: &mut Context<Self>)
    {
        use crate::assistants::record::Seat;
        let id = one.id.clone();
        let revision = one.revision;
        let mut choices = vec![(format!("{} · {}", tr!("Default"), crate::assistants::lines::agent_name(&one.talks.agent)), None)];
        for vendor in crate::vendors::all() {
            let spec = vendor.spec();
            if !self.offers_shared_agent(spec.key) || self.assistant_entry(spec.key).is_none() { continue }
            let seat = Seat { agent: spec.key.into(), model: None };
            if !self.with_agent_facts(spec.key, |facts| crate::assistants::agent::resolve(&seat, Part::Talks, facts).blocked().is_none()) {
                continue;
            }
            if seat != one.talks { choices.push((spec.display_name.to_owned(), Some(seat.clone()))); }
            use crate::workspace::assistant_models as models;
            let listed = crate::small_jobs::listed(spec.key);
            let source = models::Source { name: spec.display_name, listed: &listed, ago: None };
            for row in models::offer(&source, "", "").available(spec.key).rows {
                let models::Entry::Listed { value, title } = row.entry else { continue };
                let model = Seat { model: Some(value), ..seat.clone() };
                if model != one.talks { choices.push((format!("{} · {title}", spec.display_name), Some(model))); }
            }
        }
        if choices.len() == 1 { return self.launch_bot_thread(&id, revision, source, None, window, cx) }
        let owner = cx.weak_entity();
        let source = source.clone();
        let theme = self.theme;
        let at = window.mouse_position();
        let popup = controls::build_menu(window, cx, Some(288.0), move |mut menu, _, _| {
            for (i, (name, seat)) in choices.iter().cloned().enumerate() {
                let (owner, id, parent) = (owner.clone(), id.clone(), source.clone());
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(name.clone(), Default::default(), true, theme),
                        move || format!("assistant-new-thread-seat-{i}"))
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.launch_bot_thread(&id, revision, &parent, seat.clone(), window, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-new-thread-seat", None, at, popup, window, cx);
    }
}
