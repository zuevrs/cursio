//! The native settings row carries the exact selection through a single press.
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
        let (class, actions, material) = r.scope();
        let source = match class {
            Class::Asked => tr!("On request").to_string(),
            Class::Automation { automation } => {
                let name = scrub::text(automation);
                tr_f!("Automation {id}", id = crate::graphemes::head(&name, 64)).to_string()
            }
        };
        let access = if actions.list().contains(&Action::EditInWorktree) {
            tr!("Edit in a separate Worktree")
        } else {
            tr!("Read only")
        };
        let content = match material {
            Material::Words => tr!("Brief"),
            Material::Excerpts => tr!("Brief and excerpts"),
            Material::Files => tr!("Brief, excerpts and files"),
            Material::Decisions => tr!("Brief, excerpts, files and decisions"),
        };
        let left = r.remaining;
        let uses = if left == 0 {
            tr!("No uses left · approval pending").to_string()
        } else {
            tr_n!(left, "{n} use left", "{n} uses left").to_string()
        };
        let expiry = tr_f!("Expires in {time}", time = crate::elapsed::span(r.expires - now)).to_string();
        RuleRow {
            key: format!("assistant-rule-{}", r.id()),
            scope: format!("{} · {source} · {access} · {content}", r.agent),
            status: format!("{uses} · {expiry}"),
            action: tr!("Take back").to_string(),
            revoke: r.clone(),
        }
    }).collect()
}
