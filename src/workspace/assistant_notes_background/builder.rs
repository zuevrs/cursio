//! Only a saved and previously tried rule may be armed from the compact list.
use super::*;
use crate::assistant_triggers::event::{WHEN_DAILY, WHEN_MINUTE};
use crate::controls;
use crate::design::{Tone, card as anatomy};
use gpui_kit::component::{Disableable as _, Sizable as _, switch::Switch};

fn caption(when: &str) -> &str {
    match when {
        WHEN_WEEKDAYS => tr!("Weekdays 09:00"),
        WHEN_MINUTE => tr!("Every minute"),
        WHEN_HOURLY => tr!("Hourly"),
        WHEN_FOUR_HOURS => tr!("Every 4 hours"),
        WHEN_DAILY => tr!("Daily 09:00"),
        WHEN_FILES => tr!("When src/** changes"),
        custom => custom,
    }
}

#[derive(Clone, Copy)]
enum Pick {
    Time(&'static str),
    Custom,
    Template(&'static str),
    Check(&'static str, bool),
    Watch(gates::Kind),
}

impl Workspace {
    pub(in crate::workspace) fn memory_suggestions(&self, card: &Card, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        // Consent follows the actual Thread, including a non-default sibling.
        // Never attach a switch to an unrelated Project or a background draft.
        let key = self.tabs.get(self.active).and_then(|tab| self.space_tie(tab.focused, cx))
            .filter(|tie| tie.assistant == card.id && card.project() == Some(&tie.project))
            .and_then(|tie| tie.binding)
            .filter(|key| card.base.get(&card.id).is_some_and(|one| one.bindings.iter().any(|binding|
                binding.id == *key && binding.part == Part::Talks && binding.is_active()
                    && binding.who.host.is_empty() && binding.conversation.is_some())));
        let enabled = key.as_ref().and_then(|id| self.assistants.notes.unsent.captures.get(id)).is_some_and(capture::CaptureState::enabled);
        let label = tr!("Suggest memories from this Thread");
        let subtitle = if key.is_some() { tr_f!("{name} asks before it saves one", name = card.name) }
            else { tr!("Open the assistant’s Thread and try again").to_owned() };
        let switch = Switch::new("assistant-memory-capture").small().checked(enabled).disabled(key.is_none())
            .accessibility_label(label).on_click(cx.listener(move |this, next: &bool, window, cx| {
                cx.stop_propagation();
                let Some(key) = &key else { return };
                let Some(card) = this.assistants.notes.card.as_ref() else { return };
                let current = this.assistants.store.read();
                let Some(tie) = this.tabs.get(this.active).and_then(|tab| this.tie_of_pane(tab.focused, &current, cx)) else { return };
                if card.id != tie.assistant || card.project() != Some(&tie.project) || tie.binding.as_ref() != Some(key)
                    || !tie.host.is_empty() { return }
                let states = &mut this.assistants.notes.unsent.captures;
                if *next {
                    states.entry(key.clone()).or_default().set_enabled(true);
                    this.capture_settled(true, cx);
                    this.keep_triggers_stepped(window, cx);
                } else {
                    states.remove(key);
                }
                cx.notify();
            }));
        div().flex_none().w_full().border_t_1().border_color(self.theme.card_border).pt(px(design::MD))
            .flex().items_center().gap(px(design::SM))
            .child(div().flex_1().min_w_0().flex().flex_col().child(anatomy::label(&self.theme, label))
                .child(anatomy::sub(self.theme.text_dim).truncate().child(subtitle)))
            .child(probe::named(div().child(switch), || "assistant-memory-capture".into())).into_any_element()
    }

    pub(super) fn automation_row(&self, wake: &Wakes, at: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = wake.status.id.clone();
        let show = id.clone();
        let actions = acts_of(wake);
        let changed = wake.preview.as_ref().is_ok_and(|p| p.differs.is_some() || p.first == First::Paused(Pause::Changed));
        let action = actions.into_iter().find(|action| *action == Do::Pause || !changed && matches!(action, Do::TurnOn | Do::Resume));
        let active = matches!(wake.status.next, crate::assistant_triggers::status::Next::At(_) |
            crate::assistant_triggers::status::Next::Files { .. } | crate::assistant_triggers::status::Next::News);
        let revision = wake.status.revision;
        let seen = wake.status.last_run.as_ref().map(|run| run.n);
        let missed = wake.status.missed.clone();
        let held = wake.status.counts.held;
        let identity = wake.preview.as_ref().ok().map(|preview| preview.who.clone());
        let key = format!("assistant-notes-wake-{at}");
        let button = div().id(SharedString::from(format!("assistant-notes-wake-details-{at}"))).flex_1().min_w_0()
            .flex().items_center().gap(px(design::SM)).cursor_pointer()
            .child(glyph(assets::CALENDAR_CLOCK, controls::ICON_SMALL, theme.text_dim))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text).child(wake.status.name.clone()))
            .child(div().max_w(px(180.0)).truncate().rounded_full().px(px(design::SM)).py(px(2.0))
                .bg(design::wash(&theme)).text_size(px(12.0)).text_color(theme.text_dim).child(caption(&wake.status.when).to_owned()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.expand_automation(&show, revision, cx);
            }));
        let switch_key = format!("{key}-switch");
        let toggle = Switch::new(SharedString::from(switch_key.clone())).small().checked(active)
            .accessibility_label(SharedString::from(wake.status.name.clone()))
            .on_click(cx.listener(move |this, next: &bool, window, cx| {
                cx.stop_propagation();
                let Some(action) = action.filter(|a| (*a == Do::Pause) != *next) else {
                    // A trial or a changed permission requires an explicit review.
                    this.expand_automation(&id, revision, cx);
                    return;
                };
                this.notes_reload();
                let current = this.assistants.notes.card.as_ref().and_then(|card| card.wakes.iter()
                    .find(|item| item.status.id == id && item.status.assistant == card.id));
                if current.is_some_and(|item| item.status.revision == revision
                    && review::same_run(seen, item.status.last_run.as_ref().map(|run| run.n))
                    && item.status.missed == missed && item.status.counts.held == held
                    && item.preview.as_ref().ok().map(|preview| &preview.who) == identity.as_ref()
                    && acts_of(item).contains(&action)) {
                    this.notes_wake_do(id.clone(), action, window, cx);
                } else {
                    if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.fault = Some(tr!("The rule or its permissions changed. Review it again.").into());
                    }
                    cx.notify();
                }
            }));
        let mut facts = vec![wake.status.last_run.as_ref().map_or_else(|| tr!("No runs yet").to_owned(), last_words)];
        if let Some((why, _)) = wake.status.paused.as_ref() { facts.push(pause_words(*why)); }
        if let Some((missed, _)) = missed_notice(&wake.status) { facts.push(missed); }
        if let Some((_, count)) = wake.status.counts.held && let Some(last) = &wake.status.last {
            facts.push(tr_f!("Skipped: {count} · {reason}", count = count, reason = last_words(last)));
        }
        let row = div().flex_none().w_full().flex().flex_col().border_b_1().border_color(theme.card_border).pb(px(design::XS))
            .child(div().flex().items_center().gap(px(design::SM)).min_h(px(controls::ROW))
                .child(probe::named(button, move || format!("assistant-notes-wake-details-{at}")))
                .child(probe::named(div().child(toggle), move || switch_key)))
            .child(div().flex().items_center().gap(px(design::SM))
                .child(anatomy::sub(theme.text_dim).flex_1().min_w_0().child(facts.join(" · ")))
                .child(self.automation_target(wake, at, cx)));
        probe::named(row, move || key).into_any_element()
    }

    pub(super) fn expand_automation(&mut self, id: &TriggerId, revision: u64, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.notes.card.as_mut()
            && card.wakes.iter().any(|w| &w.status.id == id && w.status.revision == revision) {
            card.expanded_wake = Some(id.clone());
            card.inspected_rule = self.assistants.notes.wake.original(id);
            cx.notify();
        }
    }

    fn trigger_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let editor = card.when.entity_id();
        let binding = card.whose_lines();
        let theme = self.theme;
        let owner = cx.weak_entity();
        let mut items = vec![
            ("when-4h", tr!("Every 4 hours"), Pick::Time(WHEN_FOUR_HOURS)),
            ("when-weekdays", tr!("Weekdays 09:00"), Pick::Time(WHEN_WEEKDAYS)),
            ("when-daily", tr!("Daily 09:00"), Pick::Time(WHEN_DAILY)),
            ("when-hourly", tr!("Hourly"), Pick::Time(WHEN_HOURLY)),
            ("when-minute", tr!("Every minute"), Pick::Time(WHEN_MINUTE)),
            ("when-files", tr!("When src/** changes"), Pick::Time(WHEN_FILES)),
            ("when-custom", tr!("Custom…"), Pick::Custom),
            ("check-in", tr!("Project check-in every 4 hours"), Pick::Check(WHEN_FOUR_HOURS, false)),
            ("sweep", tr!("Review active work every 4 hours"), Pick::Check(WHEN_FOUR_HOURS, true)),
            ("changes", tr!("Only when src/** changes"), Pick::Check(WHEN_FILES, false)),
            ("task-inspect", tr!("Inspect changes"), Pick::Template(tr!(INSPECT))),
            ("task-memory", tr!("Review memory"), Pick::Template(tr!("Review saved decisions for outdated or conflicting guidance. Suggest corrections without changing memory or files."))),
        ];
        for kind in gates::KINDS {
            let (key, _, label, _) = kind.spec();
            items.push((key, label, Pick::Watch(kind)));
        }
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let mut menu = menu.min_w(px(200.0)).max_h(px(340.0)).scrollable(true);
            for &(key, label, pick) in &items {
                if matches!(key, "check-in" | "pr") { menu = menu.separator(); }
                let name = if matches!(pick, Pick::Watch(_)) { format!("assistant-watch-{key}") } else { format!("assistant-notes-wake-{key}") };
                let owner = owner.clone();
                let binding = binding.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || name.clone())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let Some(card) = this.assistants.notes.card.as_mut().filter(|c| c.builder && c.when.entity_id() == editor
                            && c.whose_lines() == binding) else { return };
                        match pick {
                            Pick::Time(when) => {
                                card.custom_time = false;
                                if when == WHEN_FILES { this.choose_gate(None, window, cx); }
                                this.notes_preset_when(when, window, cx);
                            }
                            Pick::Custom => {
                                card.custom_time = true;
                                window.focus(&card.when.read(cx).focus.clone(), cx);
                            }
                            Pick::Template(text) => this.notes_task_template(text, window, cx),
                            Pick::Check(when, sweep) => this.notes_check_in(when, sweep, window, cx),
                            Pick::Watch(kind) => this.choose_gate(Some((kind, "")), window, cx),
                        }
                        cx.notify();
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-trigger-menu", None, window.mouse_position(), popup, window, cx);
    }

    pub(super) fn automation_builder(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let new = div().id("assistant-notes-wake-new").flex().items_center().gap(px(design::SM)).min_h(px(controls::ROW))
            .cursor_pointer().text_color(theme.text_dim).text_size(px(13.0))
            .child(glyph(assets::PLUS, controls::ICON_SMALL, theme.text_dim)).child(tr!("New automation")).child(div().flex_1())
            .child(glyph(if card.builder { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_dim))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if let Some(card) = this.assistants.notes.card.as_mut() {
                    card.builder = !card.builder;
                    if card.builder { window.focus(&card.what.read(cx).focus.clone(), cx); }
                    cx.notify();
                }
            }));
        let block = div().w_full().flex_none().flex().flex_col().gap(px(design::SM))
            .child(probe::named(new, || "assistant-notes-wake-new".into()));
        if !card.builder { return block.into_any_element() }
        if !matches!(card.making(), Making::Ready(_)) {
            return block.child(Self::notes_line(first_talk_words(card.works_in_its_own_folder()).into(), theme.text_dim)).into_any_element();
        }
        let when = editor::schedule(card.when.read(cx).text(), (!card.custom_time).then_some(WHEN_FOUR_HOURS));
        let trigger = controls::select_chip("assistant-trigger", caption(when).to_owned(), false, &theme)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.trigger_menu(window, cx);
            }));
        let mut first = div().flex().items_center().gap(px(design::SM))
            .child(probe::named(trigger, || "assistant-trigger".into()));
        let gate = self.gate(card);
        let only = gate.is_some() || when == WHEN_FILES;
        let gate_chip = controls::chip("assistant-watch-toggle", tr!("Only if something changed"), theme)
            .on(Tone::Floating).selected(only)
            .tooltip(widgets::tip(tr!("Checked without a model. Wakes on change."), Some("git status"), None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if only {
                    this.choose_gate(None, window, cx);
                    if this.assistants.notes.card.as_ref().is_some_and(|c| c.when.read(cx).text() == WHEN_FILES) {
                        this.notes_preset_when(WHEN_FOUR_HOURS, window, cx);
                    }
                } else {
                    this.choose_gate(Some((gates::Kind::Patrol, "git status")), window, cx);
                }
                if let Some(card) = &this.assistants.notes.card { window.focus(&card.what.read(cx).focus.clone(), cx); }
            }));
        first = first.child(probe::named(gate_chip, || "assistant-watch-toggle".into()));
        let custom = card.custom_time.then(|| self.notes_well(&card.when, "assistant-notes-wake-when", window, cx));
        let watch = gate.filter(|g| !g.standard(cx)).map(|_| self.gate_editor(card, window, cx));
        let what = self.notes_well(&card.what, "assistant-notes-wake-what", window, cx);
        let add = self.notes_button("assistant-notes-wake-add".into(), tr!("Add"), widgets::Kind::Primary, cx,
            |this, window, cx| this.notes_make_wake(window, cx));
        let second = div().flex().items_center().gap(px(design::SM)).child(div().flex_1().min_w_0().child(what)).child(add);
        let quota = crate::assistant_triggers::record::Quota::default();
        let limits = tr_f!("Starts switched off · read only · up to {runs} runs a day", runs = quota.per_day);
        block.child(first).children(custom).children(watch).child(second).child(anatomy::sub(theme.text_dim).child(limits)).into_any_element()
    }
}
