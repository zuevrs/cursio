#![cfg(feature = "gui")]

use crate::assistant_rooms::delivery::RoomCoordinator;
use crate::assistants::id::AssistantId;
use crate::theme::Theme;
use gpui_kit::Hsla;

pub struct MemberBadge {
    pub id: AssistantId,
    pub speaking: bool,
    pub foreground: Hsla,
}

pub struct RoomViewModel {
    pub members: Vec<MemberBadge>,
    pub can_stop_all: bool,
}

impl RoomViewModel {
    pub fn from_room(room: &RoomCoordinator, theme: &Theme) -> Self {
        let active = room.active().map(|lease| &lease.speaker);
        let members = room.room().members.iter().map(|id| {
            let speaking = active == Some(id);
            MemberBadge {
                id: id.clone(),
                speaking,
                foreground: if speaking { theme.accent } else { theme.text_dim },
            }
        }).collect();
        Self { members, can_stop_all: active.is_some() || room.pending() != 0 }
    }
}

use crate::assistant_rooms::{mentions, transcript::Sender};
use crate::assistants::snapshot::Snapshot;
use crate::assistants::lines::Pulse;
use crate::design::{self, Form, Shaped, Surface, Tone, MD, SM, XS};
use super::{PILL, THREAD_META, THREAD_ROW, THREAD_SMALL};
use crate::field::Field;
use crate::scale::px;
use crate::workspace::Workspace;
use crate::{assets, controls, probe, widgets};
use gpui_kit::{AnyElement, ClickEvent, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, div};

#[derive(Clone)]
pub(crate) enum Action {
    Close, Edit, Save, Archive, Restore, Delete, Send, Toggle(AssistantId), Mention(String),
}

pub(crate) struct Panel<'a> {
    pub room: Option<&'a RoomCoordinator>,
    pub pulses: &'a std::collections::HashMap<AssistantId, Pulse>,
    pub people: &'a Snapshot,
    pub choices: &'a [AssistantId],
    pub editing: Option<&'a [AssistantId]>,
    pub field: Entity<Field>,
    pub scroll: &'a ScrollHandle,
    pub managing: bool,
    pub deleting: bool,
    pub error: Option<&'a str>,
    pub theme: Theme,
}

impl Panel<'_> {
    fn name(&self, id: &AssistantId) -> String {
        self.people.get(id).map(|one| one.name.clone()).unwrap_or_else(|| id.as_str().to_owned())
    }

    fn button(&self, key: &str, label: &str, action: Action, selected: bool, ink: Hsla, cx: &Context<Workspace>) -> AnyElement {
        let key = format!("room-{key}");
        let button = controls::chip(SharedString::from(key.clone()), label.to_owned(), self.theme)
            .selected(selected).tint(ink).on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(action.clone(), window, cx);
            }));
        probe::named(button, || key).into_any_element()
    }

    fn icon(&self, key: &'static str, icon: &'static str, label: &'static str, action: Action, selected: bool,
        cx: &Context<Workspace>) -> AnyElement {
        let button = controls::icon_button(key, icon, self.theme).selected(selected).tip_said(label, None)
            .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                ws.room_action(action.clone(), window, cx);
            }));
        probe::named(button, || key.into()).into_any_element()
    }

    pub(super) fn content(&self, model: Option<RoomViewModel>, cx: &mut Context<Workspace>) -> AnyElement {
        let theme = self.theme;
        let mut header = div().flex().flex_none().items_center().gap(px(XS)).min_h(px(PILL))
            .child(div().min_w(px(PILL)).max_w(gpui_kit::relative(0.45)).truncate().font_weight(crate::theme::medium())
                .child(self.room.map_or_else(|| tr!("New room").to_owned(), |r| r.room().title.clone())));
        let mut stream = div().id("room-stream").flex_1().min_h_0().overflow_y_scroll();
        let mut management = None;
        let mut body = div().flex().flex_col().size_full().p(px(MD)).gap(px(SM))
            .text_size(px(THREAD_META)).text_color(theme.text).bg(theme.raised);
        let mut footer = div().flex().flex_none().items_center().gap(px(SM));
        let mut members = div().flex().flex_wrap().gap(px(XS));
        let mut submit = None;
        let mut completion = None;
        let mut helper = None;
        if let Some(selected) = self.editing {
            header = header.child(div().flex_1().min_w_0().child(self.field.clone()));
            stream = stream.child(div().text_color(theme.text_dim).child(tr!("Choose at least two assistants in this Project")));
            for id in self.choices {
                let picked = selected.contains(id);
                members = members.child(self.button(id.as_str(), &self.name(id), Action::Toggle(id.clone()),
                    picked, if picked { theme.accent } else { theme.text_dim }, cx));
            }
            stream = stream.child(members);
            footer = footer.child(self.button("save", tr!("Create"), Action::Save, false, theme.accent, cx));
            submit = Some(Action::Save);
        } else if let (Some(room), Some(model)) = (self.room, model) {
            if room.room().archived {
                footer = footer.child(self.button("restore", tr!("Restore"), Action::Restore, false, theme.accent, cx))
                    .child(self.button("delete", if self.deleting { tr!("Delete room permanently") } else { tr!("Delete") },
                        Action::Delete, self.deleting, theme.warn, cx));
            } else {
                let mut strip = div().id("room-people").flex_1().min_w_0().flex().items_center().gap(px(XS)).overflow_x_scroll();
                let draft = self.field.read(cx);
                let query = draft.text().get(..draft.caret(cx)).and_then(mentions::query);
                let mut suggestions = div().id("room-mentions").flex_none().flex().gap(px(XS)).overflow_x_scroll();
                for badge in model.members {
                    let name = self.name(&badge.id);
                    if query.is_some_and(|token| mentions::matches(&name, token)) {
                        let action = Action::Mention(name.clone());
                        let first = completion.is_none();
                        if first { completion = Some(action.clone()); }
                        suggestions = suggestions.child(self.button(&format!("suggest-{}", badge.id.as_str()),
                            &format!("@{name}"), action, first, if first { theme.text } else { theme.text_dim }, cx));
                    }
                    if self.managing { continue; }
                    let (status, dot) = match self.pulses.get(&badge.id) {
                        Some(Pulse::Waiting) => (tr!("Waiting"), theme.waiting),
                        Some(Pulse::Working) => (tr!("Working"), theme.accent),
                        _ if badge.speaking => (tr!("Working"), theme.accent),
                        Some(Pulse::Done) => (tr!("Done"), theme.done),
                        Some(Pulse::Failed) => (tr!("Failed"), theme.danger),
                        _ => (tr!("Idle"), theme.text_dim),
                    };
                    let key = format!("room-{}", badge.id.as_str());
                    let member = controls::chip(SharedString::from(key.clone()), name.clone(), theme)
                        .capsule(PILL).tint(badge.foreground).selected(badge.speaking)
                        .child(widgets::dot(dot, 6.0))
                        .tooltip(widgets::tip_with(format!("@{name} · {status}"), String::new(), theme))
                        .on_click(cx.listener(move |ws, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            ws.room_action(Action::Mention(name.clone()), window, cx);
                        }));
                    strip = strip.child(probe::named(member, || key));
                }
                header = header.child(strip).child(self.icon("room-members", assets::PLUS, tr!("Members"), Action::Edit, self.managing, cx));
                if completion.is_some() { helper = Some(suggestions); }
                if self.managing {
                    for id in self.choices {
                        let picked = room.room().members.contains(id);
                        let sign = if picked { "−" } else { "+" };
                        members = members.child(self.button(id.as_str(), &format!("{sign} {}", self.name(id)),
                            Action::Toggle(id.clone()), picked, if picked { theme.accent } else { theme.text_dim }, cx));
                    }
                    if !model.can_stop_all {
                        members = members.child(self.button("archive", tr!("Archive"), Action::Archive, false, theme.text_dim, cx));
                    }
                    management = Some(div().id("room-management").max_h(px(PILL * 4.0)).overflow_y_scroll().child(members));
                }
                let send = controls::icon_button("room-send", assets::SEND, theme).tip_said(tr!("Send"), None)
                    .disabled(model.can_stop_all).on_click(cx.listener(|ws, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        ws.room_action(Action::Send, window, cx);
                    }));
                footer = footer.shaped(Form::Press).edged(design::line(&theme, Tone::Raised)).pl(px(MD)).pr(px(SM)).py(px(SM))
                    .child(div().flex_1().min_w_0().child(self.field.clone()))
                    .child(probe::named(send, || "room-send".into()));
                if !model.can_stop_all { submit = Some(Action::Send); }
            }
            stream = stream.track_scroll(self.scroll);
            for entry in room.history().entries() {
                let (name, dot) = match &entry.sender {
                    Sender::User => (tr!("You").to_owned(), None),
                    Sender::Assistant(id) => (self.name(id), Some(widgets::dot(theme.accent, 6.0))),
                };
                let byline = div().flex().items_center().gap(px(XS)).children(dot)
                    .text_size(px(THREAD_SMALL)).text_color(theme.text_dim).font_weight(crate::theme::medium())
                    .child(div().min_w_0().truncate().child(name));
                stream = stream.child(super::in_column(div().py(px(SM)).flex().flex_col().gap(px(XS))
                    .child(byline).child(div().w_full().text_size(px(THREAD_ROW)).line_height(px(PILL)).child(entry.text.clone()))));
            }
        }
        let close = self.icon("room-close", assets::CLOSE, tr!("Close"), Action::Close, false, cx);
        header = header.child(div().ml_auto().flex_none().child(close));
        body = body.child(header).children(management).child(design::divider(&theme, Tone::Raised)).child(stream);
        if let Some(error) = self.error { body = body.child(div().text_color(theme.warn).child(error.to_owned())); }
        if let Some(helper) = helper { body = body.child(super::in_column(div().child(helper))); }
        if let Some(action) = completion {
            body = body.capture_key_down(cx.listener(move |ws, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" && !event.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    ws.room_action(action.clone(), window, cx);
                }
            }));
        }
        body.child(super::in_column(footer)).on_key_down(cx.listener(move |ws, event: &KeyDownEvent, window, cx| {
            let action = match event.keystroke.key.as_str() {
                "escape" => Some(Action::Close),
                "enter" => submit.clone(),
                _ => None,
            };
            if let Some(action) = action {
                cx.stop_propagation();
                ws.room_action(action, window, cx);
            }
        })).into_any_element()
    }
}
