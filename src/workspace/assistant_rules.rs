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

// AssistantSpace events can be logged. Never format a ledger record into the event.
impl std::fmt::Debug for StandingRuleSummary {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_tuple(stringify!(StandingRuleSummary)).field(self.id()).finish()
    }
}

use super::*;
use super::assistant_notes_background::Whose;
use crate::assistant_grants::{refusal::Refused, rule};
use crate::chat_ui::{DelegateAct, DelegateKeep};
use crate::design;

#[derive(Default)]
pub(super) struct Panel {
    owner: Option<Whose>,
    rows: Vec<StandingRuleSummary>,
    form: Option<Form>,
    error: Option<&'static str>,
}

#[derive(Clone, PartialEq)]
enum Form {
    Add { edits: bool, selected: Option<(PaneId, DelegateKeep)> },
    Edit(StandingRuleSummary, Bounds),
    Revoke(StandingRuleSummary),
    Confirm(Box<Form>),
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

impl Workspace {
    fn rule_owner(&self) -> Option<Whose> {
        self.assistants.notes.card.as_ref()?.whose_lines()
    }

    fn load_rule_panel(&mut self, owner: Whose, form: Option<Form>, cx: &mut Context<Self>) {
        if self.rule_owner().as_ref() != Some(&owner) { return }
        let result = super::delegate::rule_door(&self.delegate.stores, |door| standing_rules(door, &owner.assistant, &owner.project));
        let error = result.is_err().then(|| tr!("Standing rules did not load"));
        self.assistants.notes.unsent.rules = Panel { owner: Some(owner), rows: result.unwrap_or_default(), form, error };
        cx.notify();
    }

    fn rule_preset(&self, owner: &Whose, pane: PaneId, cx: &gpui_kit::App) -> Option<(DelegateKeep, String)> {
        let keep = self.delegation_of(pane, cx).keep.clone()?;
        let source = GrantId::parse(&keep.grant)?;
        let book = self.delegate.stores.grants.read();
        let grant = book.grant(&source)?;
        if grant.owner != owner.assistant || grant.project != owner.project || grant.until <= self.delegate.stores.grants.now()
            || grant.state != crate::assistant_grants::record::State::Given { return None }
        let scope = StandingRuleSummary::preset_scope(&keep.agent, &grant.class, grant.actions, grant.material);
        Some((keep, scope))
    }

    fn confirm_rule(&mut self, owner: Whose, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        if self.rule_owner().as_ref() != Some(&owner) || self.assistants.notes.unsent.rules.form.as_ref() != Some(form) { return }
        let Form::Confirm(action) = form else { return };
        let saved = match action.as_ref() {
            Form::Add { edits, selected: Some((pane, keep)) } => {
                if keep.edits != *edits || !self.rule_preset(&owner, *pane, cx).is_some_and(|(current, _)| current == *keep) { false }
                else {
                    // Only the original executor can re-attest the sandbox and consume the pending offer.
                    self.delegate_event(*pane, DelegateAct::Keep { grant: keep.grant.clone() }, window, cx);
                    self.delegate.stores.grants.read().rules().iter().any(|r| r.from.as_str() == keep.grant && r.is_active())
                }
            }
            Form::Edit(row, choice) => super::delegate::rule_door(&self.delegate.stores, |door| shorten(door, &owner, row, *choice)).is_ok(),
            Form::Revoke(row) => super::delegate::rule_door(&self.delegate.stores, |door| revoke(door, &owner.assistant, &owner.project, row)).is_ok(),
            _ => return,
        };
        self.delegate.forget();
        self.load_rule_panel(owner, None, cx);
        if !saved { self.assistants.notes.unsent.rules.error = Some(tr!("The rule could not be saved")); }
    }

    pub(super) fn standing_editor(&self, owner: Whose, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let panel = &self.assistants.notes.unsent.rules;
        let open = panel.owner.as_ref() == Some(&owner);
        let now = self.delegate.stores.grants.now();
        let row = || div().flex().items_center().flex_wrap().gap(px(design::XS));
        let text = |s: String| Self::notes_line(s, self.theme.text);
        let button = |id: String, label: &'static str, form: Option<Form>, active: bool, cx: &mut Context<Self>| {
            let at = owner.clone();
            self.notes_button(id, label, if active { widgets::Kind::Secondary } else { widgets::Kind::Quiet }, cx, move |this, _, cx| {
                if this.rule_owner().as_ref() != Some(&at) { return }
                if this.assistants.notes.unsent.rules.owner.as_ref() != Some(&at) || form.is_none() {
                    this.load_rule_panel(at.clone(), form.clone(), cx);
                } else {
                    this.assistants.notes.unsent.rules.form = form.clone();
                    cx.notify();
                }
            })
        };
        let add = |edits| Some(Form::Add { edits, selected: None });
        let mut block = StandingRuleSummary::authoring_panel(self.theme,
            button("assistant-rule-add".into(), tr!("Add standing rule"), add(false), true, cx),
            button("assistant-rule-list".into(), if open { tr!("Refresh") } else { tr!("Show rules") }, None, false, cx));
        if !open { return block.into_any_element() }
        if let Some(error) = panel.error { block = block.child(Self::notes_line(error.into(), self.theme.warn)); }
        for r in &panel.rows {
            if r.expires <= now { continue }
            let status = r.editor_status(now);
            let mut actions = row().child(Self::notes_line(status, self.theme.text_dim));
            if r.remaining > 0 && r.expires.saturating_sub(now) > 60 {
                let choice = Bounds { uses: 1, seconds: 60 };
                actions = actions.child(button(format!("assistant-rule-edit-{}", r.id()), tr!("Edit"), Some(Form::Edit(r.clone(), choice)), false, cx));
            }
            block = block.child(text(r.authoring_scope())).child(actions.child(button(format!("assistant-rule-remove-{}", r.id()),
                tr!("Revoke"), Some(Form::Confirm(Box::new(Form::Revoke(r.clone())))), false, cx)));
        }
        let Some(form) = &panel.form else { return block.into_any_element() };
        let confirming = matches!(form, Form::Confirm(_));
        let draft = match form { Form::Confirm(action) => action.as_ref(), other => other };
        let mut valid = false;
        match draft {
            Form::Add { edits, selected } => {
                if !confirming {
                    block = block.child(row().child(button("assistant-rule-read".into(), StandingRuleSummary::access_label(false), add(false), !edits, cx))
                        .child(button("assistant-rule-edit".into(), StandingRuleSummary::access_label(true), add(true), *edits, cx)));
                }
                let mut found = false;
                for &pane in self.panes.keys() {
                    let Some((keep, scope)) = self.rule_preset(&owner, pane, cx).filter(|(k, _)| k.edits == *edits) else { continue };
                    let chosen = selected.as_ref().is_some_and(|(id, k)| *id == pane && *k == keep);
                    if confirming && !chosen { continue }
                    found = true;
                    valid |= chosen;
                    let mut line = row().child(text(StandingRuleSummary::preset_label(&keep, &scope)));
                    if !confirming {
                        let pick = Form::Add { edits: *edits, selected: Some((pane, keep)) };
                        line = line.child(button(format!("assistant-rule-preset-{pane}"), if chosen { tr!("Selected") } else { tr!("Select") }, Some(pick), chosen, cx));
                    }
                    block = block.child(line);
                }
                if !found { block = block.child(text(tr!("Approve a matching handoff in the Thread first. Leave its rule offer open.").into())); }
                if valid { block = block.child(text(tr!("Saving also starts the approved handoff.").into())); }
            }
            Form::Edit(r, bounds) => {
                block = block.child(text(r.authoring_scope())).child(text(tr!("Limit the rule to one more use. Pending approvals will be withdrawn.").into()));
                let mut choices = row();
                for seconds in [60, 3600, 86400] {
                    let choice = Bounds { uses: 1, seconds };
                    if !reduced(r.remaining, r.expires, now, choice) { continue }
                    let selected = choice == *bounds;
                    valid |= selected;
                    if confirming {
                        if selected { choices = choices.child(text(crate::elapsed::span(seconds).to_string())); }
                    } else {
                        let next = Form::Edit(r.clone(), choice);
                        let label = match seconds { 60 => tr!("1 minute"), 3600 => tr!("1 hour"), _ => tr!("1 day") };
                        choices = choices.child(button(format!("assistant-rule-expiry-{seconds}"), label, Some(next), selected, cx));
                    }
                }
                block = block.child(choices);
            }
            Form::Revoke(r) => {
                block = block.child(text(format!("{} · {}", tr!("Confirm revocation"), r.authoring_scope())));
                valid = true;
            }
            Form::Confirm(_) => {}
        }
        let mut actions = row().child(button("assistant-rule-cancel".into(), tr!("Cancel"), None, false, cx));
        if valid && confirming {
            let action = form.clone();
            actions = actions.child(self.notes_button("assistant-rule-confirm".into(), tr!("Confirm"), widgets::Kind::Primary, cx,
                move |this, window, cx| this.confirm_rule(owner.clone(), &action, window, cx)));
        } else if valid {
            actions = actions.child(button("assistant-rule-save".into(), tr!("Save"), Some(Form::Confirm(Box::new(form.clone()))), true, cx));
        }
        block.child(actions).into_any_element()
    }
}

#[cfg(test)]
mod authoring_tests {
    use super::*;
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
