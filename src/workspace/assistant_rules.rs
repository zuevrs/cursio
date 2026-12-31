//! Keep disk reads and the revocation transaction outside ChatView.
#![cfg(feature = "gui")]

use crate::assistant_grants::handoffs::Handoffs;
use crate::assistant_grants::rule_offer::{OfferRejection, StandingRuleSummary};
use crate::assistant_tasks::file::Found;
use crate::assistants::id::{AssistantId, ProjectId};

pub(super) fn standing_rules(door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId)
    -> Result<Vec<StandingRuleSummary>, OfferRejection>
{
    let book = door.grants.read();
    if !matches!(book.found(), Found::Read | Found::Nothing) || !book.unread().is_empty() {
        return Err(OfferRejection::Storage);
    }
    Ok(StandingRuleSummary::list(&book, owner, project, door.grants.now()))
}

/// Pass the original row and the current pane identity. Refresh after either outcome.
/// Replaying a failed press against a newer revision would bypass the comparison.
pub(super) fn revoke(door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId, row: &StandingRuleSummary)
    -> Result<(), OfferRejection>
{
    row.revoke(door, owner, project)
}

use crate::assistant_grants::book::Bounds;
use crate::assistant_grants::id::{GrantId, RuleId};
use crate::assistant_grants::rule_offer::{Execution, RuleOffer};

pub(super) fn prepare(door: &Handoffs<'_>, source: &GrantId, bounds: Bounds, execution: Execution)
    -> Result<RuleOffer, OfferRejection>
{
    RuleOffer::prepare(door, source, bounds, execution)
}

pub(super) fn press(door: &Handoffs<'_>, offer: RuleOffer, source: &GrantId, owner: &AssistantId,
    project: &ProjectId, bounds: Bounds, execution: Execution) -> Result<RuleId, OfferRejection>
{
    let book = door.grants.read();
    let grant = book.grant(source).ok_or(OfferRejection::Changed)?;
    if grant.owner != *owner || grant.project != *project || prepare(door, source, bounds, execution)? != offer {
        return Err(OfferRejection::Changed);
    }
    offer.press(door, owner, project, &grant.task, bounds, execution)
}

use crate::chat_ui::RulePresentation;
use super::*;
use super::assistant_notes_background::Whose;
use crate::assistant_grants::{refusal::Refused, rule};
use crate::design::{self, card as anatomy};
use gpui_kit::{PromptButton, PromptLevel};

#[derive(Default)]
pub(super) struct Panel {
    owner: Option<Whose>,
    rows: Vec<StandingRuleSummary>,
    editing: Option<RuleId>,
    error: Option<&'static str>,
}

// A change can only narrow an existing approval. A broader scope needs a new personal approval.
fn reduced(remaining: u32, expires: u64, now: u64, choice: Bounds) -> bool {
    choice.uses > 0 && choice.uses <= remaining && choice.seconds >= 60
        && choice.seconds <= expires.saturating_sub(now)
        && (choice.uses < remaining || choice.seconds < expires.saturating_sub(now))
}

fn shorten(door: &Handoffs<'_>, owner: &Whose, row: &StandingRuleSummary, choice: Bounds) -> Result<(), OfferRejection> {
    door.grants.change(|book, now| {
        if !book.unread().is_empty() || !StandingRuleSummary::list(book, &owner.assistant, &owner.project, now).contains(row)
            || !reduced(row.remaining, row.expires, now, choice) {
            return Err(Refused::Standing);
        }
        let old = book.rule(row.id()).cloned().ok_or(Refused::NoRule)?;
        rule::health(&door.people.read(), &old).map_err(Refused::Ended)?;
        let source = book.grant(&old.from).ok_or(Refused::NoGrant)?;
        if source.owner != old.owner || source.project != old.project || source.folder != old.folder
            || source.host != old.host || source.account != old.account || source.executor != old.executor
            || source.class != old.class || source.actions != old.actions || source.material != old.material
            || source.standing != old.standing { return Err(Refused::Standing) }
        book.revoke_rule(&old.id, now)?;
        let id = book.make_rule(&old.from, choice, old.binding, now)?;
        let new = book.rule(&id).ok_or(Refused::NoRule)?;
        if new.from != old.from || new.uses != choice.uses || new.until != now + choice.seconds { return Err(Refused::Standing) }
        rule::health(&door.people.read(), new).map_err(Refused::Ended)
    }).map_err(|_| OfferRejection::Changed)?;
    door.withdraw_orphans();
    Ok(())
}

#[derive(Clone)]
pub(super) enum RuleEditor {
    Notes(Whose),
    Access(Whose, PaneId, gpui_kit::EntityId),
}

impl RuleEditor {
    fn owner(&self) -> &Whose {
        match self { Self::Notes(owner) | Self::Access(owner, ..) => owner }
    }

    fn current(&self, workspace: &Workspace, cx: &gpui_kit::App) -> bool {
        match self {
            Self::Notes(owner) => workspace.rule_owner().as_ref() == Some(owner),
            Self::Access(owner, pane, editor) => workspace.access_rule_owner(owner, *pane, *editor, cx),
        }
    }

    fn reload(&self, workspace: &mut Workspace, error: Option<&'static str>) {
        match self {
            Self::Notes(_) => {
                workspace.load_notes_access();
                if error.is_some() { workspace.assistants.notes.unsent.rules.error = error; }
            }
            Self::Access(owner, ..) => workspace.reload_access_rules(owner, error),
        }
    }
}

fn presets(remaining: u32, expires: u64, now: u64) -> impl Iterator<Item = (Bounds, &'static str)> {
    [(60, tr!("1 minute")), (3600, tr!("1 hour")), (86400, tr!("1 day"))].into_iter()
        .map(|(seconds, label)| (Bounds { uses: 1, seconds }, label))
        .filter(move |(choice, _)| reduced(remaining, expires, now, *choice))
}

impl Workspace {
    fn rule_owner(&self) -> Option<Whose> {
        let card = self.assistants.notes.card.as_ref()?;
        if self.machine.is_some() || card.view != super::assistant_notes::View::Background { return None }
        let people = self.assistants.store.inspect();
        let owner = super::assistant_notes_background::whose_of(&people, &card.id, card.project())?;
        let grant = crate::assistant_space::look_around::grant(&people, &owner.assistant, &owner.project)?;
        let original = card.base.get(&owner.assistant)?.allowed.iter().find(|p| p.project == owner.project)?;
        (grant == original).then_some(owner)
    }

    pub(super) fn load_notes_access(&mut self) {
        let mut panel = Panel::default();
        if let Some(owner) = self.rule_owner() {
            match super::delegate::rule_door(&self.delegate.stores, |door| standing_rules(door, &owner.assistant, &owner.project)) {
                Ok(rows) => panel.rows = rows,
                Err(_) => panel.error = Some(tr!("Standing rules did not load")),
            }
            panel.owner = Some(owner);
        }
        self.assistants.notes.unsent.rules = panel;
    }

    fn confirm_rule_change(&mut self, editor: RuleEditor, row: StandingRuleSummary, choice: Option<Bounds>,
        window: &mut Window, cx: &mut Context<Self>)
    {
        use crate::assistant_grants::record::{By, State};
        if !editor.current(self, cx) { return }
        let owner = editor.owner();
        let book = self.delegate.stores.grants.read();
        let now = self.delegate.stores.grants.now();
        if !StandingRuleSummary::list(&book, &owner.assistant, &owner.project, now).contains(&row)
            || choice.is_some_and(|bounds| !reduced(row.remaining, row.expires, now, bounds)) {
            editor.reload(self, Some(tr!("The rule or its permissions changed. Review it again.")));
            cx.notify();
            return;
        }
        let pending = book.grants().iter().filter(|g| g.state == State::Given
            && matches!(&g.by, Some(By::Rule { rule }) if rule == row.id())).count();
        let (heading, label, detail) = if let Some(bounds) = choice {
            let limit = tr!("Limit the rule to one more use. Pending approvals will be withdrawn.");
            (tr!("Confirm edit"), tr!("Confirm"), format!("{}\n{limit} · {}", row.authoring_scope(), crate::elapsed::span(bounds.seconds)))
        } else {
            let warning = tr_f!("Pending approvals to withdraw: {count}", count = pending);
            (tr!("Confirm revocation"), tr!("Revoke"), format!("{}\n{warning}", row.authoring_scope()))
        };
        let answer = window.prompt(PromptLevel::Warning, heading, Some(&detail),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(label)], cx);
        cx.spawn_in(window, async move |this, cx| {
            if !matches!(answer.await, Ok(1)) { return }
            let _ = this.update_in(cx, |this, _, cx| {
                if !editor.current(this, cx) { return }
                let owner = editor.owner();
                let saved = super::delegate::rule_door(&this.delegate.stores, |door| match choice {
                    Some(bounds) => shorten(door, owner, &row, bounds),
                    None => revoke(door, &owner.assistant, &owner.project, &row),
                });
                this.delegate.forget();
                editor.reload(this, saved.is_err().then(|| tr!("The rule or its permissions changed. Review it again.")));
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn standing_editor(&self, editor: RuleEditor, r: &StandingRuleSummary, editing: bool,
        cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement>
    {
        let theme = self.theme;
        let now = self.delegate.stores.grants.now();
        let mut rows = Vec::new();
        if r.expires <= now { return rows }
        let mut actions = div().flex().flex_wrap().items_center().gap(px(design::XS));
        if presets(r.remaining, r.expires, now).next().is_some() {
            let key = r.id().clone();
            let at = editor.clone();
            let label = if editing { tr!("Cancel") } else { tr!("Edit") };
            actions = actions.child(self.notes_chip(format!("assistant-rule-edit-{key}"), label, cx, move |this, _, cx| {
                if !at.current(this, cx) { return }
                let next = (!editing).then(|| key.clone());
                match &at {
                    RuleEditor::Notes(_) => this.assistants.notes.unsent.rules.editing = next,
                    RuleEditor::Access(..) => this.edit_access_rule(next),
                }
                cx.notify();
            }));
        }
        let (at, row) = (editor.clone(), r.clone());
        let remove = match &editor {
            RuleEditor::Notes(_) => format!("assistant-rule-remove-{}", r.id()),
            RuleEditor::Access(..) => format!("assistant-permission-revoke-{}", r.id()),
        };
        actions = actions.child(self.notes_chip(remove, tr!("Revoke"), cx,
            move |this, window, cx| this.confirm_rule_change(at.clone(), row.clone(), None, window, cx)));
        rows.push(anatomy::row(&theme, r.authoring_scope(), Some(r.editor_status(now)), actions).into_any_element());
        if !editing { return rows }
        let mut choices = div().flex().flex_wrap().gap(px(design::XS));
        for (bounds, label) in presets(r.remaining, r.expires, now) {
            let seconds = bounds.seconds;
            let (at, row) = (editor.clone(), r.clone());
            choices = choices.child(self.notes_chip(format!("assistant-rule-expiry-{seconds}"), label, cx,
                move |this, window, cx| this.confirm_rule_change(at.clone(), row.clone(), Some(bounds), window, cx)));
        }
        rows.push(anatomy::row(&theme, tr!("Limit the rule to one more use. Pending approvals will be withdrawn."),
            None, choices).into_any_element());
        rows
    }

    pub(super) fn notes_access(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let panel = &self.assistants.notes.unsent.rules;
        let owner = panel.owner.as_ref()?;
        let card = self.assistants.notes.card.as_ref()?;
        if card.id != owner.assistant || card.project() != Some(&owner.project) { return None }
        let theme = self.theme;
        let now = self.delegate.stores.grants.now();
        let mut rows = Vec::new();
        if let Some(error) = panel.error { rows.push(Self::notes_line(error.into(), theme.warn)); }
        for r in panel.rows.iter().filter(|r| r.expires > now) {
            rows.extend(self.standing_editor(RuleEditor::Notes(owner.clone()), r, panel.editing.as_ref() == Some(r.id()), cx));
        }
        if rows.is_empty() { return None }
        let refresh = self.notes_chip("assistant-rule-list".into(), tr!("Refresh"), cx, |this, _, cx| {
            this.load_notes_access();
            cx.notify();
        });
        let heading = anatomy::caption_with(&theme, tr!("Access"), refresh);
        Some(anatomy::section(heading, anatomy::rows(&theme, rows)).into_any_element())
    }
}

#[cfg(test)]
mod authoring_tests {
    use super::*;
    #[test]
    fn a_preset_that_aged_out_during_confirmation_is_refused() {
        let choice = presets(2, 3700, 100).last().unwrap().0;
        assert_eq!(choice.seconds, 3600);
        assert!(!reduced(2, 3700, 101, choice));
        assert!(presets(2, 3700, 3700).next().is_none());
        assert!(presets(0, 3700, 100).next().is_none());
    }

    #[test]
    fn editing_cannot_extend_or_replenish_a_grant() {
        let choice = Bounds { uses: 1, seconds: 60 };
        assert!(reduced(2, 160, 100, choice));
        assert!(reduced(1, 161, 100, choice));
        assert!(!reduced(1, 160, 100, choice));
        assert!(!reduced(0, 200, 100, choice));
        assert!(!reduced(2, 159, 100, choice));
        assert!(!reduced(2, 200, 100, Bounds { uses: 0, seconds: 60 }));
        assert!(!reduced(2, 200, 100, Bounds { uses: 1, seconds: 59 }));
    }
}
