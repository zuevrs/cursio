use crate::assistant_notifications::{self as prefs, Kind};
use gpui_kit::component::{Sizable as _, switch::Switch};
use gpui_kit::{Context, SharedString, div, ParentElement, Styled};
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
        let mut group = div().flex().flex_col().flex_1().min_w_0().text_color(theme.text_dim).text_size(px(12.5));
        for (name, label, kind, on) in [
            ("assistant-notify-mute", tr!("Mute notifications"), None, self.mute),
            ("assistant-notify-approval", tr!("Permission needed"), Some(Kind::Approval), self.approval),
            ("assistant-notify-completed", tr!("Task completed"), Some(Kind::Completed), self.completed),
            ("assistant-notify-failed", tr!("Task failed"), Some(Kind::Failed), self.failed),
        ] {
            let change = change.clone();
            let flip = cx.listener(move |view, next: &bool, _, cx| {
                cx.stop_propagation();
                change(view, kind, *next, cx);
            });
            let control = Switch::new(SharedString::from(name)).small().checked(on).accessibility_label(label).on_click(flip);
            group = group.child(
                div().flex().items_center().min_h(px(crate::controls::ROW)).gap(px(crate::design::SM))
                    .child(div().flex_1().min_w_0().child(label))
                    .child(crate::probe::named(div().flex_none().child(control), move || name.to_string())),
            );
        }
        group
    }
}
