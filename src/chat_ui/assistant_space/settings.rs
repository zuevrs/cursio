use super::*;
use crate::assistant_grants::rule_offer::{OfferRejection, StandingRuleSummary};
pub(super) fn same_owner(old: &Option<assistant_command::Target>, new: &Option<assistant_command::Target>) -> bool {
    match (old, new) {
        (Some(a), Some(b)) => a.assistant == b.assistant && a.project == b.project && a.binding == b.binding,
        (None, None) => true,
        _ => false,
    }
}

impl ChatView {
    pub(crate) fn bind_bot_settings(&mut self, lease: &Rc<()>) {
        self.assistant_page.settings = Rc::downgrade(lease);
    }

    pub(crate) fn assistant_settings_visible(&self, id: &str) -> bool {
        self.space_owner() == Some(id) && self.assistant_page.settings.upgrade().is_some()
    }

    pub(crate) fn bot_permissions(&self, cx: &App) -> (Option<usize>, [bool; 3], String) {
        let Some(plan) = self.setup(cx).access else {
            return (None, [false; 3], tr!("Unavailable").into());
        };
        let current = access::Level::ALL.iter().position(|level| Some(*level) == plan.level);
        let available = access::Level::ALL.map(|level| plan.rows.iter().any(|row| row.level == level));
        (current, available, plan.level.map_or(plan.words, |level| level.allows().to_string()))
    }

    pub(crate) fn set_bot_permission(&mut self, id: &str, index: usize, cx: &mut Context<Self>) {
        if !self.assistant_settings_visible(id) { return }
        let Some(level) = access::Level::ALL.get(index) else { return };
        let Some(plan) = self.setup(cx).access else { return };
        let Some(row) = plan.rows.iter().find(|row| &row.level == level && !row.current) else { return };
        let called = chat::setting_notes::Called { what: chat::setting_notes::WHAT_MODE, title: row.title.clone() };
        self.access_pick(plan.option, row.value.clone(), Some(called), cx);
    }

    // Late responses from a previously opened rules menu have no sheet target.
    pub(crate) fn finish_rules(&mut self, _: u64, _: Result<Vec<StandingRuleSummary>, OfferRejection>,
        _: u64, _: bool, _: &mut Context<Self>) {}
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
