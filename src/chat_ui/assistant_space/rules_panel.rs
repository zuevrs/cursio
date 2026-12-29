//! Shared standing rule rows and inline authoring controls for approved handoffs.
#![cfg(feature = "gui")]

use crate::assistant_grants::rule_offer::StandingRuleSummary;
use crate::assistant_grants::scope::{Action, Class, Material};
use crate::assistant_grants::scrub;

pub(crate) struct RuleRow {
    pub key: String,
    pub scope: String,
    pub status: String,
    pub action: String,
    pub revoke: StandingRuleSummary,
}

fn source_label(class: &Class) -> String {
    match class {
        Class::Asked => tr!("On request").to_string(),
        Class::Automation { automation } => {
            let name = scrub::text(automation);
            tr_f!("Automation {id}", id = crate::graphemes::head(&name, 64))
        }
    }
}

fn shares(material: Material) -> &'static str {
    match material {
        Material::Words => tr!("Shares brief"),
        Material::Excerpts => tr!("Shares excerpts"),
        Material::Files => tr!("Shares files"),
        Material::Decisions => tr!("Shares decisions"),
    }
}

pub(crate) fn rows(rules: &[StandingRuleSummary], now: u64) -> Vec<RuleRow> {
    rules.iter().filter(|r| r.expires > now).map(|r| {
        let (class, actions, material) = r.scope();
        let access = StandingRuleSummary::access_label(actions.list().contains(&Action::EditInWorktree));
        let source = source_label(class);
        let status = r.editor_status(now);
        RuleRow {
            key: format!("assistant-rule-{}", r.id()),
            scope: format!("{} · {access} · {status}", r.agent),
            status: format!("{source} · {}", shares(material)),
            action: tr!("Revoke").to_string(),
            revoke: r.clone(),
        }
    }).collect()
}

/// Leave the action's identity and confirmation with the owner of the list.
pub(crate) fn compact_row(theme: crate::theme::Theme, key: String, title: String, detail: String,
    pending: bool, actions: Vec<gpui_kit::AnyElement>) -> gpui_kit::AnyElement {
    use crate::{design, scale::px, widgets};
    use gpui_kit::{InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div};
    let group = SharedString::from(key.clone());
    let tip = widgets::tip_with(title.clone(), detail.clone(), theme);
    let status = if pending { theme.waiting } else { theme.done };
    let line = div().id(group.clone()).group(group.clone()).w_full().min_w_0().flex().items_center().gap(px(design::SM))
        .tooltip(tip).child(widgets::dot(status, 6.0))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().truncate().text_size(px(super::WORDS)).text_color(theme.text).child(title))
            .child(crate::probe::named(div().truncate().text_size(px(super::THREAD_META)).text_color(theme.text_dim)
                .child(detail), || format!("{key}-says"))))
        .child(div().flex_none().flex().items_center().invisible().group_hover(group, |style| style.visible()).children(actions));
    crate::probe::named(line, move || key).into_any_element()
}

// Both the settings list and the inline editor describe the exact same permission.
pub(crate) trait RulePresentation {
    fn authoring_scope(&self) -> String;
    fn preset_scope(agent: &str, class: &Class, actions: crate::assistant_grants::scope::Actions, material: Material) -> String;
    fn access_label(edits: bool) -> &'static str;
    fn editor_status(&self, now: u64) -> String;
    fn authoring_panel(theme: crate::theme::Theme, add: gpui_kit::AnyElement, list: gpui_kit::AnyElement) -> gpui_kit::Div;
    fn preset_label(keep: &crate::chat_ui::DelegateKeep, scope: &str) -> String;
}

impl RulePresentation for StandingRuleSummary {
    fn authoring_scope(&self) -> String {
        let (class, actions, material) = self.scope();
        Self::preset_scope(&self.agent, class, actions, material)
    }

    fn preset_scope(agent: &str, class: &Class, actions: crate::assistant_grants::scope::Actions, material: Material) -> String {
        let source = source_label(class);
        let access = Self::access_label(actions.list().contains(&Action::EditInWorktree));
        format!("{agent} · {access} · {source} · {}", shares(material))
    }

    fn access_label(edits: bool) -> &'static str {
        if edits { tr!("Edits in Worktree") } else { tr!("Read only") }
    }

    fn editor_status(&self, now: u64) -> String {
        let expiry = crate::elapsed::span(self.expires.saturating_sub(now));
        let uses = if self.remaining == 0 { tr!("Approval pending").to_owned() }
            else { tr_f!("{n} left", n = self.remaining) };
        format!("{uses} · {expiry}")
    }

    fn authoring_panel(theme: crate::theme::Theme, add: gpui_kit::AnyElement, list: gpui_kit::AnyElement) -> gpui_kit::Div {
        use crate::design::{self, Shaped};
        use crate::scale::px;
        use gpui_kit::{ParentElement, Styled, div};
        div().flex().flex_col().gap(px(design::XS)).p(px(design::SM)).bg(design::wash(&theme)).shaped(design::Form::Control)
            .child(div().flex().flex_wrap().items_center().gap(px(design::XS))
                .child(div().text_size(px(super::WORDS)).text_color(theme.text).child(tr!("Standing rules")))
                .child(add).child(list))
    }

    fn preset_label(keep: &crate::chat_ui::DelegateKeep, scope: &str) -> String {
        let span = crate::elapsed::span(u64::from(keep.days) * 86_400);
        let uses = tr_n!(keep.uses, "{n} use left", "{n} uses left");
        format!("{} · {scope} · {uses} · {span}", keep.project)
    }
}
