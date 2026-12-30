use crate::assistant_notifications::{self as prefs, Kind};
use gpui_kit::component::{Sizable as _, switch::Switch};
use gpui_kit::{ClickEvent, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use gpui_kit::prelude::FluentBuilder as _;
use crate::{assets, controls, design::{self, Tone, card}, probe};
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
        let mut group = div().flex().items_center().gap(px(design::XS))
            .min_h(px(controls::ROW)).text_color(theme.text_dim).text_size(px(12.5));
        for (name, label, kind, on) in [
            ("assistant-notify-approval", tr!("Asks"), Kind::Approval, self.approval),
            ("assistant-notify-completed", tr!("Done"), Kind::Completed, self.completed),
            ("assistant-notify-failed", tr!("Failed"), Kind::Failed, self.failed),
        ] {
            let change = change.clone();
            // room_for stabilises the label. Reserve the check and its gap in the off state too.
            let chip = controls::chip(name, label, theme).on(Tone::Floating).selected(on).room_for(&[label])
                .role(gpui_kit::Role::Button).aria_label(controls::choice_spoken(label, on))
                .when(on, |chip| chip.icon(assets::CHECK))
                .when(!on, |chip| chip.pl(px(design::SM + controls::ICON_SMALL + design::XS)))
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
        card::rows(&theme, [
            card::row(&theme, tr!("Notify me"), None, group).into_any_element(),
            card::row(&theme, tr!("Mute"), None, probe::named(div().child(mute), move || name.to_string())).into_any_element(),
        ])
    }
}
