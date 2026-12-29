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

pub(crate) fn rows(rules: &[StandingRuleSummary], now: u64) -> Vec<RuleRow> {
    rules.iter().filter(|r| r.expires > now).map(|r| {
        let scope = r.authoring_scope();
        RuleRow {
            key: format!("assistant-rule-{}", r.id()),
            scope,
            status: r.editor_status(now),
            action: tr!("Revoke").to_string(),
            revoke: r.clone(),
        }
    }).collect()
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
        let source = match class {
            Class::Asked => tr!("On request").to_string(),
            Class::Automation { automation } => {
                let name = scrub::text(automation);
                tr_f!("Automation {id}", id = crate::graphemes::head(&name, 64)).to_string()
            }
        };
        let access = Self::access_label(actions.list().contains(&Action::EditInWorktree));
        let content = match material {
            Material::Words => tr!("Brief"),
            Material::Excerpts => tr!("Brief and excerpts"),
            Material::Files => tr!("Brief, excerpts and files"),
            Material::Decisions => tr!("Brief, excerpts, files and decisions"),
        };
        format!("{agent} · {source} · {access} · {content}")
    }

    fn access_label(edits: bool) -> &'static str {
        if edits { tr!("Edit in a separate Worktree") } else { tr!("Read only") }
    }

    fn editor_status(&self, now: u64) -> String {
        let left = self.remaining;
        let uses = if left == 0 {
            tr!("No uses left · approval pending").to_string()
        } else {
            tr_n!(left, "{n} use left", "{n} uses left").to_string()
        };
        let expiry = tr_f!("Expires in {time}", time = crate::elapsed::span(self.expires.saturating_sub(now))).to_string();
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
