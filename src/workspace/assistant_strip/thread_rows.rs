//! Settled history folds by age. Never bury a launch, a live question or the current draft.
#[derive(Clone, Copy, Debug, Default)]
pub struct Order {
    pub home: bool,
    pub waiting: bool,
    pub active: bool,
    pub pinned: bool,
    pub selected: bool,
    pub unread: bool,
    pub failed: bool,
    pub archived: bool,
    pub age: u64,
}

impl Order {
    pub fn sort_key(self) -> u8 {
        if self.archived { 3 }
        else if self.home { 0 }
        else if self.pinned { 1 }
        else { 2 }
    }

    pub fn older(self) -> bool {
        self.archived || (self.sort_key() == 2 && !self.active && !self.waiting && !self.unread && !self.selected && self.age >= 86_400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_folds_only_settled_threads_and_keeps_launch_order_for_ties() {
        let old = Order { age: 86_400, ..Default::default() };
        let rows = [old, Order { pinned: true, ..old }, Order { active: true, ..old }, Order { waiting: true, ..old },
            Order { home: true, ..old }, Order { selected: true, ..old }, Order { unread: true, ..old },
            Order { age: 86_399, ..old }, Order { archived: true, home: true, ..old }];
        let mut order = (0..rows.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| rows[i].sort_key());
        // Attention and age affect disclosure alone. Only Home and pins lead the launch order.
        assert_eq!(order, [4,1,0,2,3,5,6,7,8]);
        order.retain(|&i| !rows[i].older());
        assert_eq!(order, [4,1,2,3,5,6,7]);
    }
}

#[cfg(feature = "gui")]
mod ui {
    use super::super::*;
    use crate::workspace::assistants::{Act, pulse_of};

    fn identity(agent: &str, model: Option<&str>, theme: Theme) -> (&'static str, gpui_kit::Hsla, String, String) {
        let name = crate::assistants::lines::agent_name(agent);
        let (logo, ink) = crate::vendors::by_key(agent).map_or((assets::BOT, theme.text_dim), |vendor| {
            let card = vendor.spec();
            (card.logo, widgets::painted(widgets::agent_icons(), card.mark.ink, theme).on)
        });
        let (tag, detail) = match model.filter(|value| !value.is_empty()) {
            Some(model) => (crate::chat_options::model_chip_label(&crate::pricing::short_name(model), 12),
                format!("{name} · {model}")),
            None => (name.clone(), name),
        };
        (logo, ink, tag, detail)
    }

    #[cfg(all(test, feature = "offscreen"))]
    #[gpui_kit::test]
    fn thread_identity_distinguishes_providers_and_models(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::assistants_tests::scene;
        let ((_guard, _, ws, _clock), _) = scene(cx, "thread-identity", &[(71881, "test")]);
        let theme = ws.read_with(cx, |ws, _| ws.theme);
        for look in [crate::config::AgentIcons::Plain, crate::config::AgentIcons::Colour] {
            widgets::set_agent_icons(look);
            let claude = identity("claude", Some("claude-sonnet-4-6"), theme);
            let codex = identity("codex", Some("gpt-5"), theme);
            assert_ne!(claude.0, codex.0);
            assert_ne!(claude.2, codex.2);
            assert_ne!(claude.2, identity("claude", Some("claude-opus-4-6"), theme).2);
            assert!(claude.3.contains("claude-sonnet-4-6"));
            assert_ne!(identity("claude", None, theme).2, identity("codex", None, theme).2);
        }
        widgets::set_agent_icons(crate::config::AgentIcons::Plain);
    }

    impl Workspace {
        pub(in crate::workspace) fn new_bot_thread(
            &mut self, id: &AssistantId, project: Option<&ProjectId>, at: gpui_kit::Point<gpui_kit::Pixels>,
            window: &mut Window, cx: &mut Context<Self>,
        ) {
            let people = self.assistants.store.read();
            let Some(one) = people.get(id).filter(|one| one.is_active() && self.machine.is_none()) else {
                return self.notice_error(tr!("Bot unavailable. Try again."), cx);
            };
            if self.repair_from_sidebar(one, window, cx) { return }
            if self.assistant_pulses(&people, cx).get(id).is_some_and(|&pulse| !can_begin(pulse)) {
                return self.notice_error(tr!("Wait until the bot is idle and try again."), cx);
            }
            let focused = self.tabs.get(self.active).map(|tab| tab.focused);
            let held = focused.and_then(|pane| self.tie_of_pane(pane, &people, cx)).filter(|tie| &tie.assistant == id);
            let project = project.or_else(|| held.as_ref().map(|tie| &tie.project));
            if project.is_none() && one.allowed.len() > 1 {
                let owner = cx.weak_entity();
                let id = id.clone();
                let theme = self.theme;
                let choices: Vec<_> = one.allowed.iter().map(|grant| {
                    (grant.project.clone(), self.assistant_folder_choice(one, &grant.root))
                }).collect();
                let menu = controls::build_menu(window, cx, Some(260.0), move |mut menu, _, _| {
                    for (project, folder) in choices.iter().cloned() {
                        let (owner, id) = (owner.clone(), id.clone());
                        menu = menu.item(controls::menu_item(move |_, _| {
                            controls::menu_line(folder.clone(), Default::default(), true, theme)
                        }).on_click(move |_, window, cx| {
                            owner.update(cx, |this, cx| {
                                this.close_tab_menu(window, cx);
                                this.new_bot_thread(&id, Some(&project), at, window, cx);
                            }).ok();
                        }));
                    }
                    menu
                });
                return self.show_tab_menu("assistant-new-in", None, at, menu, window, cx);
            }
            let project = project.or_else(|| one.allowed.first().map(|grant| &grant.project));
            if !self.assistants.branches.open.contains(id.as_str()) { self.toggle_threads(id.as_str(), cx); }
            // While the provider has yet to assign an id, a second press returns to the
            // same unsent child even if its parent is no longer the default Thread.
            if let Some(project) = project && let Some(pane) = self.unregistered_bot_thread(id, project, cx) {
                self.visit_pending(id, project, pane, window, cx);
                return self.notice_error(tr!("Wait until the bot is idle and try again."), cx);
            }
            // Some providers issue a session at startup, before a single message.
            // Reuse a blank child just as we do while its session is pending.
            if let Some(project) = project
                && !self.assistants.branches.fresh.borrow().is_empty()
                && let Some(pane) = one.bindings.iter().rev().filter(|tie| &tie.project == project
                    && tie.part == Part::Talks && tie.is_active() && tie.generation > 1)
                    .find_map(|tie| {
                        let session = tie.conversation.as_deref()?;
                        let (key, archived) = self.thread_marks(&tie.who.agent, session, None);
                        if archived || self.thread_pinned(&key) || self.session_given(&key).is_some()
                            || one.thread_seat(tie).as_ref() != Some(&one.talks) { return None }
                        let folder = one.allowed.iter().find(|f| &f.project == project)?;
                        let (pane, _) = self.strip_holder(tie, session, &folder.root, cx).ok()??;
                        (self.empty_bot_thread(pane, tie, cx) && self.tab_of_pane(pane).is_some()
                            && self.tie_of_pane(pane, &people, cx)?.binding.as_ref() == Some(&tie.id)).then_some(pane)
                    })
            {
                return self.visit_pending(id, project, pane, window, cx);
            }
            let action = self.assistant_act_in(id.as_str(), project, cx);
            let pane = match action {
                Act::Front(pane) => pane,
                Act::Resume { binding, .. } => {
                    let snapshot = self.assistants.store.read();
                    let Some(project) = project.filter(|project| snapshot.binding_of(id, Part::Talks, project)
                        .is_some_and(|parent| parent.id == binding)) else {
                        return self.notice_error(tr!("Search bots again"), cx);
                    };
                    return self.assistant_add_chat_from(&snapshot, id, project, binding, window, cx);
                }
                Act::Back => return self.notice_error(tr!("Wait until the bot is idle and try again."), cx),
                other => return self.show_sidebar_conversation(id, other, at, window, cx),
            };
            if !self.tie_of_pane(pane, &people, cx).is_some_and(|tie| &tie.assistant == id && tie.binding.is_some()
                && Some(&tie.project) == project) || self.tab_of_pane(pane).is_none() {
                return self.notice_error(tr!("Wait until the bot is idle and try again."), cx);
            }
            self.assistant_add_chat(pane, id, window, cx);
        }

        pub(in crate::workspace::assistant_strip) fn thread_tree(
            &self, line: &Line, mut items: Vec<Item>, branch: &mut Branch, cx: &mut Context<Self>,
        ) {
            let state = &self.assistants.branches;
            let show_all = state.all.contains(line.id.as_str());
            state.fresh.borrow_mut().retain(|pane, _| self.panes.contains_key(pane));
            let mut older = 0;
            let workers = std::mem::take(&mut branch.rows);
            let parents = std::mem::take(&mut branch.parents);
            let selected = branch.selected.take();
            let mut nested = Vec::new();
            for (i, (parent, row)) in parents.into_iter().zip(workers).enumerate() {
                nested.push((parent, Some(row), selected.as_ref().filter(|(_, pos)| *pos == i).map(|(key, _)| key.clone())));
            }
            let focused = self.tabs.get(self.active).filter(|_| self.focused_room(cx).is_none()).map(|tab| tab.focused);
            for item in &mut items {
                let order = &mut item.order;
                if let Action::Pending(_, pane) | Action::Held(_, pane, _) = &item.action {
                    if let Some(name) = self.given_name(*pane) { item.title = name.to_owned(); }
                    if matches!(&item.action, Action::Pending(..) | Action::Held(_, _, None)) {
                        order.pinned = self.tab_of_pane(*pane).is_some_and(|ix| self.tabs[ix].pinned);
                    }
                }
                order.selected = focused.is_some() && item.live == focused;
                let pulse = item.live.and_then(|pane| self.panes.get(&pane)).map(|pane| pulse_of(pane, pane.terminal.read(cx)));
                order.waiting = pulse == Some(Pulse::Waiting) || branch.questions.contains(&item.key);
                order.active |= pulse == Some(Pulse::Working) || branch.busy.contains(&item.key)
                    || nested.iter().any(|(parent, _, _)| parent.as_ref() == Some(&item.key));
                order.unread = matches!(pulse, Some(Pulse::Done | Pulse::Failed));
                order.failed = pulse == Some(Pulse::Failed);
            }
            let mut lists = state.lists.borrow_mut();
            let list = lists.entry(line.id.as_str().to_owned()).or_default();
            items.sort_by(|a, b| {
                let rank = |item: &Item| (item.order.sort_key(), list.rank(&item.key));
                rank(a).cmp(&rank(b)).then_with(|| a.key.cmp(&b.key))
            });
            branch.first = None;
            let push_worker = |branch: &mut Branch, row, selected: &Option<String>| {
                if let Some(key) = selected { branch.selected = Some((key.clone(), branch.rows.len())); }
                branch.rows.push(row);
            };
            for item in items {
                let folded = item.order.archived || !list.keep_visible(&item.key, item.order.older());
                if folded {
                    older += 1;
                    if !show_all { continue }
                }
                let key = format!("branch-{}-{}", line.id.as_str(), item.key);
                let children = nested.iter().filter(|(parent, _, _)| parent.as_ref() == Some(&item.key)).count();
                let Some(row) = self.bot_thread_row(line, &item, &key, children, cx) else { continue };
                if item.order.selected { branch.selected = Some((key.clone(), branch.rows.len())); }
                branch.first.get_or_insert(key);
                branch.rows.push((THREAD, row));
                branch.height += THREAD;
                for (parent, row, selected) in &mut nested {
                    if parent.as_ref() == Some(&item.key) && let Some(row) = row.take() {
                        push_worker(branch, row, selected);
                    }
                }
            }
            for (_, row, selected) in nested {
                if let Some(row) = row { push_worker(branch, row, &selected); }
            }
            if older > 0 {
                let words = if show_all { tr!("Show less").to_owned() } else { tr_f!("Show {n} older", n = older) };
                branch.rows.push((THREAD, self.bot_thread_action(line, words, Some(show_all), cx)));
                branch.height += THREAD;
            }
            branch.rows.push((THREAD + design::XS, self.bot_thread_action(line, tr!("New Thread").to_owned(), None, cx)));
            branch.height += THREAD + design::XS;
        }

        fn bot_thread_action(&self, line: &Line, label: String, older_expanded: Option<bool>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
            let id = line.id.clone();
            let theme = self.theme;
            let new = older_expanded.is_none();
            let icon = match older_expanded {
                None => assets::PLUS,
                Some(true) => assets::CHEVRON_UP,
                Some(false) => assets::CHEVRON_DOWN,
            };
            let key = format!("assistant-{}-{}", id.as_str(), if new { "new" } else { "older" });
            let row = div().id(SharedString::from(key.clone())).w_full().h(px(THREAD)).flex_none().flex().items_center()
                .group(key.clone()).gap(px(design::SM)).rounded_by(design::row_corner(THREAD)).cursor_pointer()
                .when(new, |row| row.mb(px(design::XS)))
                .lit_shaped(&theme, Lit::Row)
                .child(tree_slot().child(glyph(icon, controls::ICON_SMALL, theme.text_faint)))
                .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint)
                    .group_hover(key.clone(), move |s| s.text_color(theme.text_dim)).child(label))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if new { return this.new_bot_thread(&id, None, event.position(), window, cx) }
                    this.assistants.branches.toggle_all(id.as_str());
                    this.save_disclosure(cx);
                    cx.notify();
                }));
            let handle = self.assistants.stop_of(&key, cx);
            probe::named(controls::key_stop(row, &handle, key.clone(), &theme), move || key).into_any_element()
        }

        fn bot_thread_row(&self, line: &Line, item: &Item, key: &str, children: usize, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
            let theme = self.theme;
            let order = item.order;
            let snapshot = self.assistants_seen().snapshot;
            let one = snapshot.get(&line.id)?;
            let held = match &item.action {
                Action::Held(project, pane, binding) => Some((project.clone(), *pane, binding.clone())),
                _ => None,
            };
            let (project, binding, pending) = match &item.action {
                Action::Held(project, _, id) => (project, id.as_ref().and_then(|id| one.bindings.iter().find(|tie| &tie.id == id)), None),
                Action::Pending(project, pane) => (project, None, Some((project.clone(), *pane))),
                Action::Thread(project, key) => (project, Some(one.bindings.iter()
                    .find(|b| b.id.as_str() == key && &b.project == project)?), None),
            };
            let terminal = item.live.and_then(|pane| self.panes.get(&pane)).map(|pane| pane.terminal.read(cx));
            let seat = binding.and_then(|tie| one.thread_seat(tie));
            let agent = binding.map(|tie| tie.who.agent.as_str()).or_else(|| terminal.and_then(Self::assistant_provider))
                .unwrap_or(&one.talks.agent);
            let model = terminal.and_then(crate::workspace::assistant_toolbox::worker::reported_model)
                .or_else(|| seat.as_ref()?.model.as_deref());
            let (logo, ink, tag, mut detail) = identity(agent, model, theme);
            if !item.detail.is_empty() { detail.push_str(&format!(" · {}", item.detail)); }
            let dest = Destination { assistant: line.id.clone(), revision: line.revision, thread: binding.cloned(), pending, work: None,
                home: false, archived: order.archived, title: item.title.clone(), context: String::new(), index: String::new() };
            let target = thread_menu::RowMenu::new(&dest, project.clone(), item.live);
            let previous = binding.is_some_and(|tie| tie.retired.is_some_and(|end|
                end.why == crate::assistants::binding::Ended::AgentChanged));
            let parent = line.id.clone();
            let key = key.to_owned();
            let pulse = if order.waiting { Pulse::Waiting } else if order.active { Pulse::Working }
                else if order.failed { Pulse::Failed } else if order.unread { Pulse::Done } else { Pulse::Quiet };
            let label = if order.archived { format!("{} · {}", tr!("Archived"), item.title) }
                else if order.home { format!("{} · {}", tr!("Home"), item.title) } else { item.title.clone() };
            let mut row = div().id(SharedString::from(key.clone())).group(key.clone()).flex_none().flex().items_center()
                .w_full().h(px(THREAD)).pr(px(design::SM)).gap(px(design::SM)).rounded_by(design::row_corner(THREAD))
                .cursor_pointer().when(order.selected, |row| row.bg(design::picked_tab(&theme)))
                .lit_shaped(&theme, Lit::Row)
                .child(tree_slot().relative().child(glyph(logo, 14.0, ink))
                    .children(assistant_mark(pulse, &key, &theme).map(|mark| div().absolute().right_0().bottom_0().child(mark))))
                .child(div().min_w_0().flex_1().truncate().text_size(px(NAME)).font_weight(gpui_kit::FontWeight::NORMAL)
                    .text_color(if order.selected || order.unread { theme.text } else { theme.text_dim }).child(label.clone()))
                .when(order.pinned, |row| row.child(glyph(assets::PINNED, controls::ICON_SMALL, theme.text_dim)))
                .children((children > 0).then(|| div().flex_none().text_color(theme.text_dim).text_size(px(WORDS))
                    .child(tr_n!(children, "{words} worker", "{words} workers", words = children.to_string()))))
                .child(div().min_w_0().max_w(px(70.0)).truncate().text_size(px(10.5)).text_color(theme.text_faint).child(tag))
                .tooltip(widgets::tip_with(label, detail, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some((project, pane, binding)) = &held {
                        let snapshot = this.assistants.store.read();
                        let allowed = this.tie_of_pane(*pane, &snapshot, cx).is_some_and(|tie|
                            tie.assistant == dest.assistant && &tie.project == project && &tie.binding == binding)
                            || this.sidebar_bot_owner(*pane, &snapshot, cx).as_ref() == Some(&dest.assistant);
                        if allowed && let Some(place) = this.tab_of_pane(*pane)
                        {
                            this.select_tab_at(place, window, cx);
                            this.space_conversation(*pane, &dest.assistant, cx);
                            this.focus_pane(*pane, window, cx);
                        } else { this.notice_error(tr!("Search bots again"), cx); }
                        return;
                    }
                    if previous && let Some(target) = dest.target() {
                        return this.thread_menu(target, window.mouse_position(), window, cx);
                    }
                    this.visit_destination(&dest, window, cx);
                }));
            let mut end = div().relative().flex_none().min_w(px(HEAD_BUTTON)).h(px(HEAD_BUTTON)).flex().items_center().justify_end()
                .child(div().text_size(px(10.5)).font_features(controls::card_kit::tabular()).text_color(theme.text_faint)
                    .group_hover(key.clone(), |s| s.opacity(0.0))
                    .child(crate::elapsed::short(order.age)));
            let target = Rc::new(target);
            let ticket = target.clone();
            let context = target.clone();
            let more = head_button(SharedString::from(format!("{key}-more")), assets::MORE, theme)
                .tooltip(widgets::tip(tr!("Thread actions"), None, None, theme))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.thread_row_menu((*ticket).clone(), event.position(), window, cx);
                }));
            end = end.child(div().absolute().right_0().top_0().opacity(0.0).group_hover(key.clone(), |s| s.opacity(1.0))
                .child(probe::named(more, || format!("{key}-more"))));
            row = row.on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.thread_row_menu((*context).clone(), event.position, window, cx);
            }));
            let row = row.child(end).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "left" {
                    cx.stop_propagation();
                    window.focus(&this.assistants.stop_of(parent.as_str(), cx), cx);
                } else if event.keystroke.key == "contextmenu" || event.keystroke.key == "f10" && event.keystroke.modifiers.shift {
                    cx.stop_propagation();
                    this.thread_row_menu((*target).clone(), window.mouse_position(), window, cx);
                }
            }));
            let handle = self.assistants.stop_of(&key, cx);
            Some(probe::named(controls::key_stop(row, &handle, key.clone(), &theme), move || key).into_any_element())
        }
    }
}
