use super::*;
use crate::assistant_grants::rule_offer::{OfferRejection, StandingRuleSummary};
use super::connections::{Door, activation};
use crate::notify::assistant_rows::Choices;
use gpui_kit::component::switch::Switch;

// Read the preferences once on entry, never from the paint path.
pub(super) struct Preferences {
    pub(super) id: String,
    notices: Choices,
    rules: Vec<StandingRuleSummary>,
    rules_request: Option<u64>,
    rules_at: Option<(u64, std::time::Instant)>,
    rules_error: Option<&'static str>,
    active: bool,
    seen: Option<u64>,
    error: Option<String>,
    scroll: gpui_kit::ScrollHandle,
}

impl Preferences {
    fn load(id: &str) -> Self {
        Self {
            notices: Choices::load(id),
            rules: Vec::new(),
            rules_request: None,
            rules_at: None,
            rules_error: None,
            seen: crate::assistant_availability::revision(id),
            active: !crate::assistant_availability::paused(id),
            id: id.to_owned(),
            error: None,
            scroll: gpui_kit::ScrollHandle::default(),
        }
    }
}

pub(super) fn grouped(_theme: Theme, rows: Vec<AnyElement>) -> Div {
    overview::rows(rows)
}

// Renaming updates the display name but keeps the same conversation and scroll.
pub(super) fn same_owner(old: &Option<assistant_command::Target>, new: &Option<assistant_command::Target>) -> bool {
    match (old, new) {
        (Some(a), Some(b)) => a.assistant == b.assistant && a.project == b.project && a.binding == b.binding,
        (None, None) => true,
        _ => false,
    }
}

impl ChatView {
    pub(crate) fn assistant_settings_visible(&self, id: &str) -> bool {
        self.space_is_up() && self.assistant_page.settings
            && self.assistant_page.preferences.as_ref().is_some_and(|prefs| prefs.id == id)
    }

    // Settings is a temporary layer. Keep the saved tab, filters and History field alive.
    fn settings_layer(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant_page.settings = open;
        if open {
            self.request_rules(None, cx);
            if let Some(id) = self.assistant_page.preferences.as_ref().map(|p| p.id.clone()) {
                self.request_skills(&id, false, None, cx);
            }
        } else {
            self.assistant_page.preferences = None;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(crate) fn refresh_assistant_notices(&mut self, saved: Choices, cx: &mut Context<Self>) {
        if let Some(prefs) = self.assistant_page.preferences.as_mut() {
            prefs.notices = saved;
            cx.notify();
        }
    }

    fn request_rules(&mut self, revoke: Option<StandingRuleSummary>, cx: &mut Context<Self>) {
        let page = &mut self.assistant_page;
        let Some(prefs) = page.preferences.as_mut().filter(|p| p.rules_request.is_none()) else { return };
        page.request = page.request.wrapping_add(1);
        prefs.rules_request = Some(page.request);
        prefs.rules_error = None;
        cx.emit(ChatEvent::AssistantSpace(Act::Rules {
            owner: prefs.id.clone(), request: page.request, revoke: revoke.map(Box::new),
        }));
        cx.notify();
    }

    pub(crate) fn finish_rules(&mut self, request: u64, rules: Result<Vec<StandingRuleSummary>, OfferRejection>,
        now: u64, failed: bool, cx: &mut Context<Self>) {
        let Some(prefs) = self.assistant_page.preferences.as_mut().filter(|p| p.rules_request == Some(request)) else { return };
        prefs.rules_request = None;
        prefs.rules_at = Some((now, std::time::Instant::now()));
        prefs.rules_error = if rules.is_err() { Some(tr!("Standing rules did not load")) }
            else if failed { Some(tr!("The rule was not revoked. Check the refreshed list.")) } else { None };
        prefs.rules = rules.unwrap_or_default();
        cx.notify();
    }

    fn standing_rule_rows(&self, prefs: &Preferences, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let now = prefs.rules_at.map_or(0, |(now, at)| now.saturating_add(at.elapsed().as_secs()));
        let mut rows = Vec::new();
        let busy = prefs.rules_request.is_some();
        let owner = prefs.id.clone();
        let rules = rules_panel::rows(&prefs.rules, now);
        let status = if busy { tr!("Loading…") } else if let Some(error) = prefs.rules_error { error }
            else if rules.is_empty() { tr!("No standing rules") } else { tr!("Standing rules") };
        let refresh = crate::controls::small_button("assistant-rules-refresh", assets::RELOAD, theme)
            .tab_index(0).tip_said(tr!("Refresh"), None)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if view.assistant_settings_visible(&owner) && view.settings_owner(&owner, cx) {
                    view.request_rules(None, cx);
                }
            }));
        rows.push(div().px(px(S2)).min_h(px(LINE_LEAST)).flex().items_center()
            .child(div().min_w_0().flex_1().text_size(px(WORDS)).text_color(if prefs.rules_error.is_some() { theme.warn } else { dim(theme) }).child(status))
            .child(named(div().child(refresh), || "assistant-rules-refresh".to_owned())).into_any_element());
        for rule in rules {
            let owner = prefs.id.clone();
            let button = Button::new(SharedString::from(rule.key.clone())).tab_stop(true)
                .label(SharedString::from(rule.action))
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if !busy && view.assistant_settings_visible(&owner) && view.settings_owner(&owner, cx) {
                        view.request_rules(Some(rule.revoke.clone()), cx);
                    }
                }));
            rows.push(div().w_full().flex().items_center().gap(px(S2)).p(px(S2))
                .child(div().flex_1().min_w_0().flex().flex_col().text_size(px(WORDS))
                    .child(div().text_color(theme.text).child(rule.scope))
                    .child(div().text_color(dim(theme)).text_size(px(THREAD_META)).child(rule.status)))
                .child(named(div().child(button), move || rule.key)).into_any_element());
        }
        rows
    }

    pub(super) fn settings_owner(&self, id: &str, cx: &App) -> bool {
        self.space_is_up() && self.space_given(true, cx).is_some_and(|page| {
            same_owner(&self.assistant_page.target, &page.target)
                && page.space.is_some_and(|space| space.assistant == id)
        })
    }

    pub(super) fn settings_button(&self, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let id = space.assistant.clone();
        let theme = self.theme;
        let key_id = id.clone();
        let gear = crate::controls::small_button("assistant-space-settings", assets::SETTINGS, self.theme)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on(Tone::Raised)
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    if !view.settings_owner(&key_id, cx) { return; }
                    view.assistant_page.preferences = Some(Preferences::load(&key_id));
                    view.settings_layer(true, window, cx);
                }
            }))
            .tip_said(tr!("Settings"), None)
            .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if !view.settings_owner(&id, cx) { return; }
                view.assistant_page.preferences = Some(Preferences::load(&id));
                view.settings_layer(true, window, cx);
            }));
        named(div().flex_none().child(gear), || "assistant-space-settings".to_string()).into_any_element()
    }

    pub(super) fn space_settings(&self, space: &Space, margin: f32, beside: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let back = crate::controls::small_button("assistant-space-back", assets::ARROW_LEFT, theme)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on(Tone::Raised)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                    cx.stop_propagation();
                    view.settings_layer(false, window, cx);
                }
            }))
            .tip_said(tr!("Back"), None)
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                view.settings_layer(false, window, cx);
            }));
        let head = div().w_full().flex().items_center().gap(px(S2)).py(px(S3))
            .child(named(div().flex_none().child(back), || "assistant-space-back".to_string()))
            .child(div().flex_none().child(widgets::tile_painted(32.0,
                widgets::Painted { on: theme.text, ..widgets::Painted::muted(theme) },
                crate::workspace::assistant_identity::face(space.avatar, &space.name), None)))
            .child(div().min_w_0().flex().flex_col()
                .child(part_title(theme, tr!("Settings")))
                .child(div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(space.name.clone()))));
        let mut sections = Vec::new();
        let preferences = self.assistant_page.preferences.as_ref().filter(|prefs| prefs.id == space.assistant);
        // Reuse the Thread's approval picker, including its confirmation and agent-specific options.
        let setup = self.setup(cx);
        let current = self.settings_vendor(space, cx);
        let model = space.talk_model.as_deref().map(super::super::model_search::route_of)
            .map(|route| route.text()).filter(|name| !name.is_empty());
        let agent = format!("{} · {}", space.talk_agent, model.as_deref().unwrap_or(tr!("Default")));
        let memory = tr_n!(space.notes.len(), "{n} decision", "{n} decisions");
        let mut permissions = setup.access.as_ref().filter(|_| current.is_some()).map(|plan| {
            let view = cx.entity().downgrade();
            let button = Button::new("assistant-space-access").tab_stop(true)
                .label(SharedString::from(plan.words.clone()))
                .dropdown_caret(true)
                .dropdown_framed(Anchor::TopLeft, access::menu(plan, self.card_theme.clone(), &view));
            div().w_full().flex().items_center().gap(px(S2)).px(px(S2)).min_h(px(LINE_LEAST))
                .child(glyph(assets::SHIELD, crate::controls::ICON_SMALL, dim(theme)))
                .child(div().min_w_0().flex_1().truncate().text_size(px(WORDS)).text_color(theme.text).child(tr!("Agent permissions")))
                .child(named(div().min_w_0().max_w_full().child(button), || "assistant-space-access".to_string()))
                .into_any_element()
        });
        enum Group {
            General,
            Access,
            Other,
        }
        for (title, group, items) in [
            (tr!("Identity and skills"), Group::General, vec![
                ("assistant-space-edit", assets::PENCIL, tr!("Name and role"), Act::Edit),
                ("assistant-space-avatar", assets::STAR, tr!("Change avatar"), Act::Avatar),
                ("assistant-space-agent", assets::BOT, tr!("Agent and model"), Act::Agent),
                ("assistant-space-persona", assets::PENCIL, tr!("Personality"), Act::Persona),
                ("assistant-space-share", assets::COPY, tr!("Role templates"), Act::ShareRole),
            ]),
            (tr!("Project and Automations"), Group::Other, vec![
                ("assistant-space-computer", assets::DESKTOP, tr!("Computer"), Act::Computer),
                ("assistant-space-project", assets::FOLDER, tr!("Project"), Act::Project),
                ("assistant-space-files", assets::FILE, tr!("Files and changes"), Act::Files),
                ("assistant-space-decisions", assets::BOOK, tr!("Memory"), Act::Open(Go::Decisions)),
                ("assistant-space-review-memory", assets::RELOAD, tr!("Review memory"), Act::ReviewMemory),
                ("assistant-space-automations", assets::CALENDAR_CLOCK, tr!("Automations"), Act::Automations),
            ]),
            (tr!("Permissions and standing rules"), Group::Access, vec![
                ("assistant-space-grants", assets::LOCK, tr!("Requests and permissions"), Act::Access),
            ]),
        ] {
            let mut rows: Vec<AnyElement> = items.into_iter().map(|(id, icon, title, action)| {
                let detail = match &action {
                    Act::ReviewMemory => space.review_status.as_str(),
                    Act::Avatar => crate::workspace::assistant_identity::picture_label(space.avatar),
                    Act::Open(Go::Decisions) => memory.as_str(),
                    Act::Persona if space.has_rules => tr!("Custom"),
                    Act::Persona => tr!("Default"),
                    Act::Edit if space.role.is_empty() => space.name.as_str(),
                    Act::Edit => space.role.as_str(),
                    Act::Computer if self.local => tr!("This computer"),
                    Act::Computer => tr!("Remote"),
                    Act::Agent => agent.as_str(),
                    Act::Project if space.project.is_empty() => tr!("No project"),
                    Act::Project => space.project.as_str(),
                    _ => "",
                };
                let key_action = action.clone();
                let assistant = space.assistant.clone();
                let key_assistant = assistant.clone();
                let row = div().id(id).tab_index(0)
                    .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                    .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                        if view.assistant_settings_visible(&key_assistant)
                            && view.focus.contains_focused(window, cx)
                            && view.settings_owner(&key_assistant, cx)
                            && activation(&event.keystroke.key, event.keystroke.modifiers == Default::default(), event.is_held) {
                            cx.stop_propagation();
                            cx.emit(ChatEvent::AssistantSpace(key_action.clone()));
                        }
                    }))
                    .w_full().min_h(px(LINE_LEAST)).flex().items_center().gap(px(S2))
                    .px(px(S2)).cursor_pointer().shaped(Form::Control)
                    .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Card)))
                    .child(glyph(icon, crate::controls::ICON_SMALL, dim(theme)))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text).child(title))
                    .when(!detail.is_empty(), |row| row.child(div().flex_1().min_w_0().truncate().text_right()
                        .text_size(px(WORDS)).text_color(dim(theme)).child(SharedString::from(crate::assistant_grants::scrub::text(detail)))))
                    .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme)))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if view.assistant_settings_visible(&assistant) && view.settings_owner(&assistant, cx) {
                            cx.emit(ChatEvent::AssistantSpace(action.clone()));
                        }
                    }));
                named(row, move || id.to_string()).into_any_element()
            }).collect();
            if matches!(group, Group::Access) {
                if let Some(row) = permissions.take() { rows.insert(0, row); }
                if let Some(prefs) = preferences { rows.extend(self.standing_rule_rows(prefs, cx)); }
            }
            if matches!(group, Group::General) && let Some(prefs) = preferences {
                let id = prefs.id.clone();
                let active = Switch::new("assistant-active-switch").small().checked(prefs.active)
                    .accessibility_label(tr!("Active"))
                    .on_click(cx.listener(move |view, next: &bool, _, cx| {
                        cx.stop_propagation();
                        if !view.assistant_settings_visible(&id) || !view.settings_owner(&id, cx) { return; }
                        let Some(prefs) = view.assistant_page.preferences.as_mut().filter(|p| p.id == id) else { return };
                        prefs.error = crate::assistant_availability::set_paused(&id, prefs.seen, !*next).err();
                        prefs.active = !crate::assistant_availability::paused(&id);
                        cx.notify();
                    }));
                rows.push(div().flex().items_center().min_h(px(LINE_LEAST)).gap(px(S2)).px(px(S2))
                    .child(glyph(assets::PLAY, crate::controls::ICON_SMALL, dim(theme)))
                    .child(div().min_w_0().flex_1().text_size(px(WORDS)).child(tr!("Active")))
                    .child(named(div().child(active), || "assistant-active-switch".to_string())).into_any_element());
            }
            sections.push(div().w_full().flex_none().flex().flex_col().gap(px(S2))
                .child(part_title(theme, title)).child(grouped(theme, rows)).into_any_element());
            if matches!(group, Group::General) && let Some(skills) = self.skill_section(space, cx) {
                sections.push(skills);
            }
            if matches!(group, Group::Access) {
                sections.extend(self.space_connections(current, cx));
            }
        }
        if let Some(prefs) = preferences {
            let visible = |view: &Self, bot: &str, cx: &App| {
                view.assistant_settings_visible(bot) && view.settings_owner(bot, cx)
            };
            let notices = prefs.notices.rows(&prefs.id, theme, visible, |view: &mut Self, bot, saved, result, cx| {
                if let Some(prefs) = view.assistant_page.preferences.as_mut().filter(|prefs| prefs.id == bot) {
                    prefs.notices = saved;
                    prefs.error = result.err();
                }
                cx.notify();
            }, cx);
            sections.push(div().w_full().flex_none().flex().flex_col().gap(px(S2))
                .child(part_title(theme, tr!("Notifications")))
                .child(grouped(theme, vec![
                    div().px(px(S2)).child(notices).into_any_element(),
                    self.connection_line(tr!("App notifications"), String::new(),
                        ("assistant-space-notifications", Door::Notifications), cx),
                ]))
                .into_any_element());
        }
        let scroll = preferences.map(|prefs| prefs.scroll.clone()).unwrap_or_default();
        let body = div().id("assistant-space-settings-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll)
            .child(in_column(div().w_full().flex_none().px(px(margin)).pt(px(S4)).pb(px(S4 * 2.0))
                .flex().flex_col().gap(px(S3 * 2.0)).children(sections)));
        let page = div().id("assistant-settings-page").tab_group().flex_1().min_h_0().flex().flex_col()
            .when(!beside, |page| page.track_focus(&self.focus))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                if (!beside && !view.focus.contains_focused(window, cx)) || event.keystroke.modifiers != Default::default() {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if key == "escape" {
                    if event.is_held {
                        cx.stop_propagation();
                        return;
                    }
                    cx.stop_propagation();
                    view.settings_layer(false, window, cx);
                    return;
                }
                if !view.focus.is_focused(window) && matches!(key, "home" | "end") {
                    return;
                }
                let mut offset = scroll.offset();
                let end = -scroll.max_offset().y.max(px(0.0));
                let step = (scroll.bounds().size.height - px(LINE_LEAST)).max(px(LINE_LEAST));
                offset.y = match key {
                    "pageup" => offset.y + step,
                    "pagedown" => offset.y - step,
                    "home" => px(0.0),
                    "end" => end,
                    _ => return,
                }.clamp(end, px(0.0));
                cx.stop_propagation();
                scroll.set_offset(offset);
                cx.notify();
            }))
            .child(in_column(div().w_full().flex_none().px(px(margin)).child(head)))
            .when_some(preferences.and_then(|prefs| prefs.error.clone()), |page, error| {
                page.child(in_column(div().px(px(margin)).text_size(px(WORDS)).text_color(theme.warn).child(error)))
            })
            .child(named(body, || "assistant-space-settings-body".to_string()));
        named(page, || "assistant-space".to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{assistant_command::Target, same_owner};

    #[test]
    fn rename_keeps_the_layer_but_rebinding_closes_it() {
        let page = |bot: &str, project: &str, binding: &str, name: &str| Some(Target {
            assistant: bot.into(),
            project: project.into(),
            binding: Some(binding.into()),
            name: name.into(),
        });
        let old = page("a", "p", "one", "before");
        assert!(same_owner(&old, &page("a", "p", "one", "after")));
        assert!(!same_owner(&old, &page("b", "p", "one", "before")));
        assert!(!same_owner(&old, &page("a", "q", "one", "before")));
        assert!(!same_owner(&old, &page("a", "p", "two", "before")));
        assert!(!same_owner(&old, &None));
    }
}
