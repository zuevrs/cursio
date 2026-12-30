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
        let snapshot = self.assistants.store.read();
        let one = snapshot.get(&target.owner)?;
        let binding = &target.binding;
        if self.machine.is_some() || !search::current(target.revision, Some(one.revision), Some(binding), |b| {
            crate::assistants::reopen::eligible(&snapshot, &target.owner, b)
        }) {
            return None;
        }
        let session = binding.conversation.as_deref()?;
        let past = self.assistant_resume_row(&binding.who.agent, session).ok()?;
        let folder = one.allowed.iter().find(|f| f.project == binding.project)?;
        if past.is_some_and(|p| p.archived || p.cwd != std::path::Path::new(&folder.root)) {
            return None;
        }
        let local = self.strip_holder(binding, session, &folder.root, cx).ok()?;
        // A stopped local tab can still be renamed or restored. A running
        // copy elsewhere or an ambiguous claim must block the edit.
        if !search::can_edit(local, self.assistant_holder(session, &binding.who.agent, cx)) {
            return None;
        }
        let (key, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));
        (archived == target.archived).then_some(key)
    }

    pub(super) fn thread_menu(&mut self, target: Target, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let pin = self.checked_mark(&target, cx).map(|key| self.thread_pinned(&key));
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let popup = controls::build_menu(window, cx, Some(220.0), move |mut menu, _, _| {
            let change = if target.archived { tr!(crate::row_verbs::UNARCHIVE) } else { tr!(crate::row_verbs::ARCHIVE) };
            if let Some(pinned) = pin.filter(|_| !target.archived) {
                let owner = owner.clone();
                let target = target.clone();
                let label = if pinned { tr!("Unpin") } else { tr!("Pin to the top") };
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || "assistant-thread-pin".to_owned())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let Some(key) = this.checked_mark(&target, cx).filter(|key| this.thread_pinned(key) == pinned) else {
                            return this.notice_error(tr!("Search bots again"), cx);
                        };
                        this.toggle_session_pin(&key, cx);
                        cx.notify();
                    }).ok();
                }));
            }
            for (rename, label, name) in [
                (true, tr!("Rename\u{2026}"), "assistant-thread-rename"),
                (false, change, if target.archived { "assistant-thread-restore" } else { "assistant-thread-archive" }),
            ] {
                let owner = owner.clone();
                let target = target.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), move || name.to_string())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let Some(key) = this.checked_mark(&target, cx) else {
                            return this.notice_error(tr!("Search bots again"), cx);
                        };
                        if rename {
                            let Some(ticket) = target.state() else {
                                return this.notice_error(tr!("Search bots again"), cx);
                            };
                            let state = search::edit_state(&ticket, this.session_given(&key).as_deref());
                            let ask = crate::palette::Ask {
                                what: RENAME, state, hint: tr!("Name it").to_owned(), preset: target.title.clone(),
                            };
                            let palette = cx.new(|cx| crate::palette::Palette::asking_name(ask, theme, window, cx));
                            this.show_palette(palette, window, cx);
                        } else {
                            this.edit_thread_marks(&key, None, !target.archived, cx);
                            cx.notify();
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-thread-actions", None, at, popup, window, cx);
    }

    pub(in crate::workspace) fn assistant_thread_answered(&mut self, what: &str, state: &str, text: &str, cx: &mut Context<Self>) -> bool {
        if what != RENAME { return false }
        let key = self.assistant_destinations(cx).into_iter().filter_map(|row| row.target())
            .find_map(|target| {
                let ticket = target.state()?;
                if !state.starts_with(&ticket) { return None }
                let key = self.checked_mark(&target, cx)?;
                (search::edit_state(&ticket, self.session_given(&key).as_deref()) == state).then_some(key)
            });
        if let Some(key) = key {
            self.edit_thread_marks(&key, Some(text), false, cx);
            cx.notify();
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
