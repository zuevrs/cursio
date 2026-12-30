use crate::assistant_notifications::{self as prefs, Kind};
use gpui_kit::component::{Sizable as _, switch::Switch};
use gpui_kit::{ClickEvent, Context, ParentElement, StatefulInteractiveElement, Styled, div};
use gpui_kit::prelude::FluentBuilder as _;
use crate::{controls, design, probe};
use crate::scale::px;

#[derive(Clone, Copy)]
pub(crate) struct Choices {
    mute: bool,
    approval: bool,
    completed: bool,
    failed: bool,
}

impl Choices {
    pub(crate) fn load(id: &str) -> Self {
        Self {
            mute: prefs::muted(id),
            approval: prefs::enabled(id, Kind::Approval),
            completed: prefs::enabled(id, Kind::Completed),
            failed: prefs::enabled(id, Kind::Failed),
        }
    }

    pub(crate) fn setting(&mut self, kind: Option<Kind>) -> &mut bool {
        match kind {
            None => &mut self.mute,
            Some(Kind::Approval) => &mut self.approval,
            Some(Kind::Completed) => &mut self.completed,
            Some(Kind::Failed) => &mut self.failed,
        }
    }

    pub(crate) fn rows<V: 'static>(
        self,
        id: &str,
        theme: crate::theme::Theme,
        visible: fn(&V, &str, &gpui_kit::App) -> bool,
        changed: fn(&mut V, &str, Self, Result<(), String>, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> gpui_kit::Div {
        let bot = id.to_owned();
        self.switches(theme, move |view, kind, next, cx| {
            if !visible(view, &bot, cx) { return; }
            let result = match kind {
                None => prefs::set_muted(&bot, next),
                Some(k) => prefs::set_enabled(&bot, k, next),
            };
            changed(view, &bot, Self::load(&bot), result, cx);
        }, cx)
    }

    pub(crate) fn switches<V: 'static>(
        self,
        theme: crate::theme::Theme,
        change: impl Fn(&mut V, Option<Kind>, bool, &mut Context<V>) + Clone + 'static,
        cx: &mut Context<V>,
    ) -> gpui_kit::Div {
        let mut group = div().flex().flex_1().min_w_0().items_center().gap(px(design::XS))
            .min_h(px(controls::ROW)).text_color(theme.text_dim).text_size(px(12.5));
        for (name, label, kind, on) in [
            ("assistant-notify-approval", tr!("Asks"), Kind::Approval, self.approval),
            ("assistant-notify-completed", tr!("Done"), Kind::Completed, self.completed),
            ("assistant-notify-failed", tr!("Failed"), Kind::Failed, self.failed),
        ] {
            let change = change.clone();
            // Reserve the dot and border in both states so toggling never moves the next target.
            let chip = controls::chip(name, label, theme).capsule(controls::ICON_BUTTON).px(px(design::SM))
                .role(gpui_kit::Role::Button).aria_label(controls::choice_spoken(label, on))
                .tint(if on { theme.text } else { theme.text_dim })
                .border_1().border_color(theme.accent.opacity(if on { 0.8 } else { 0.0 }))
                .when(on, |chip| chip.bg(theme.accent.opacity(0.18)))
                .child(crate::widgets::dot(theme.accent, 6.0).opacity(if on { 1.0 } else { 0.0 }))
                .when(self.mute, |chip| chip.opacity(controls::DISABLED).cursor_default())
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if !self.mute { change(view, Some(kind), !on, cx); }
                }));
            group = group.child(probe::named(chip, move || name.to_string()));
        }
        let name = "assistant-notify-mute";
        let mute = Switch::new(name).small().checked(self.mute).accessibility_label(tr!("Mute"))
            .on_click(cx.listener(move |view, next: &bool, _, cx| {
                cx.stop_propagation();
                change(view, None, *next, cx);
            }));
        group.child(div().flex_1()).child(tr!("Mute"))
            .child(probe::named(div().flex_none().child(mute), move || name.to_string()))
    }
}
