//! A standing rule needs its own press after the person approved a single handoff.
use super::book::{Book, Bounds};
use super::handoffs::Handoffs;
use super::id::{GrantId, RuleId};
use super::record::{By, Grant, Rule, RuleState, State};
use super::refusal::Refused;
use super::scope::{Actions, Class, Material};
use super::{guard, rule, scrub};
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::id::{AssistantId, ProjectId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferRejection {
    Unconfined,
    UnsafeTarget,
    Ineligible,
    Changed,
    Storage,
}

/// Only the executor can attest to the effective sandbox and absence of extra permissions.
/// Unknown requests, network escalations and sandbox overrides must fail closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Execution {
    ProjectOnly,
    SandboxBypassed,
    Unconfined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleOffer {
    source: GrantId,
    owner: AssistantId,
    project: ProjectId,
    action_digest: String,
    bounds: Bounds,
    revision: u64,
}

fn private(path: &str) -> bool {
    path.split(['/', '\\']).any(|name| {
        let name = name.to_ascii_lowercase();
        name.starts_with(".env") || name == ".ssh" || name.contains("keychain") || name.contains("token")
            || name.contains("credential") || name.contains("secret") || name.contains("password")
            || name.contains("api_key") || name.contains("api-key") || name.contains("apikey")
    })
}

/// Also check each future candidate before automatic use. A rule can cover different files.
pub fn eligible(grant: &Grant, execution: Execution) -> Result<(), OfferRejection> {
    if execution != Execution::ProjectOnly {
        return Err(OfferRejection::Unconfined);
    }
    let shown = grant.shown.as_ref().ok_or(OfferRejection::Ineligible)?;
    if !shown.intact() || shown.digest() != grant.preview || shown.held().trim().is_empty() {
        return Err(OfferRejection::Changed);
    }
    if !shown.omitted().is_empty() || shown.files().iter().any(|file| private(&file.path) || private(&file.real))
        || shown.targets_hold().is_err()
    {
        return Err(OfferRejection::UnsafeTarget);
    }
    Ok(())
}

impl RuleOffer {
    pub fn prepare(door: &Handoffs<'_>, source: &GrantId, bounds: Bounds, execution: Execution) -> Result<Self, OfferRejection> {
        let book = door.grants.read();
        let grant = book.rule_source(source, bounds).map_err(|_| OfferRejection::Ineligible)?;
        if grant.state != State::Given || grant.until <= door.grants.now() || grant.task.is_empty()
            || book.rules().iter().any(|r| &r.from == source) || !book.unread().is_empty()
        {
            return Err(OfferRejection::Ineligible);
        }
        eligible(grant, execution)?;
        let tasks = door.tasks.read();
        let task = tasks.get(&grant.operation).ok_or(OfferRejection::Changed)?;
        guard::bound(grant, task, &door.people.read(), door.confinement).map_err(|_| OfferRejection::Unconfined)?;
        Ok(Self {
            source: source.clone(), owner: grant.owner.clone(), project: grant.project.clone(),
            action_digest: grant.task.clone(), bounds, revision: book.revision(),
        })
    }

    /// Consume the displayed offer only in the native button callback. Supply the live selection
    /// and executor policy again, never an id, digest or instruction parsed from a message.
    pub fn press(self, door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId, action_digest: &str,
        bounds: Bounds, execution: Execution) -> Result<RuleId, OfferRejection>
    {
        if owner != &self.owner || project != &self.project || action_digest != self.action_digest || bounds != self.bounds
            || Self::prepare(door, &self.source, bounds, execution)? != self
        {
            return Err(OfferRejection::Changed);
        }
        let book = door.grants.read();
        let grant = book.grant(&self.source).ok_or(OfferRejection::Changed)?;
        if book.revision() != self.revision {
            return Err(OfferRejection::Changed);
        }
        let people = door.people.read();
        let assistant = rule::held_since(&people, owner, project, &grant.standing, grant.made).map_err(|_| OfferRejection::Changed)?;
        let who = Identity { host: grant.host.clone(), agent: assistant.seat_for(Part::Works).agent.clone(), account: grant.account.clone() };
        let binding = door.people.bind(owner, Part::Works, project, &who).map_err(|_| OfferRejection::Changed)?;
        door.grants.change(|book, now| {
            let current = book.rule_source(&self.source, bounds)?;
            if book.revision() != self.revision || current != grant || current.until <= now || now.checked_add(bounds.seconds).is_none() {
                return Err(Refused::Standing);
            }
            let tasks = door.tasks.read();
            let task = tasks.get(&current.operation).ok_or(Refused::NoGrant)?;
            guard::bound(current, task, &door.people.read(), door.confinement)?;
            let id = book.make_rule(&self.source, bounds, binding, now)?;
            let made = book.rule(&id).ok_or(Refused::NoRule)?;
            // make_rule can return an older rule with a matching scope but different limits.
            if made.from != self.source || rule::health(&door.people.read(), made).is_err() {
                return Err(Refused::Standing);
            }
            Ok(id)
        }).map_err(rejection)
    }
}

fn rejection(error: Refused) -> OfferRejection {
    match error {
        Refused::Disk(_) | Refused::Unreadable(_) | Refused::TooBig | Refused::Newer(_) => OfferRejection::Storage,
        _ => OfferRejection::Changed,
    }
}

#[derive(Clone, PartialEq)]
pub struct StandingRuleSummary {
    rule: Rule,
    revision: u64,
    pub agent: String,
    pub remaining: u32,
    pub expires: u64,
}

fn reserved(grant: &Grant, rule: &Rule) -> bool {
    grant.state == State::Given && matches!(&grant.by, Some(By::Rule { rule: id }) if id == &rule.id)
}

// AssistantSpace events can be logged. Never format a ledger record into the event.
impl std::fmt::Debug for StandingRuleSummary {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_tuple(stringify!(StandingRuleSummary)).field(self.id()).finish()
    }
}

impl StandingRuleSummary {
    pub fn list(book: &Book, owner: &AssistantId, project: &ProjectId, now: u64) -> Vec<Self> {
        book.rules().iter().filter(|r| &r.owner == owner && &r.project == project && now < r.until
            && (r.is_active() || matches!(r.state, RuleState::Spent { .. })
                && book.grants().iter().any(|g| reserved(g, r) && g.until > now)))
            .map(|r| Self {
                rule: r.clone(), revision: book.revision(),
                agent: crate::graphemes::head(&scrub::text(&r.executor.agent), 64).to_owned(),
                remaining: r.uses.saturating_sub(r.used), expires: r.until,
            }).collect()
    }

    pub fn scope(&self) -> (&Class, Actions, Material) {
        (&self.rule.class, self.rule.actions, self.rule.material)
    }

    pub fn id(&self) -> &RuleId {
        &self.rule.id
    }

    /// The ledger holds the file lock through revision comparison and atomic_file::write.
    pub fn revoke(&self, door: &Handoffs<'_>, owner: &AssistantId, project: &ProjectId) -> Result<(), OfferRejection> {
        let r = &self.rule;
        door.grants.change(|book, now| {
            if &r.owner != owner || &r.project != project || now >= r.until || book.revision() != self.revision
                || book.rule(&r.id) != Some(r) || !book.unread().is_empty()
            {
                return Err(Refused::Standing);
            }
            let mut unused = Vec::new();
            for grant in book.grants().iter().filter(|g| reserved(g, r)) {
                if grant.owner != r.owner || grant.project != r.project {
                    return Err(Refused::Standing);
                }
                unused.push(grant.operation.clone());
            }
            for operation in unused {
                book.give_back(&operation, now)?;
            }
            book.revoke_rule(&r.id, now)
        }).map_err(rejection)?;
        door.withdraw_orphans();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::rig::{Rig, Wants, offered, say_yes};

    const LIMIT: Bounds = Bounds { uses: 1, seconds: 600 };

    fn approved(rig: &Rig) -> Grant {
        let door = rig.door("run");
        let first = offered(rig, &door, "first");
        assert!(RuleOffer::prepare(&door, &first.grant, LIMIT, Execution::ProjectOnly).is_err());
        say_yes(rig, &door, &first).unwrap();
        door.grant_of(&first.operation).unwrap()
    }

    #[test]
    fn checks_both_spellings_of_sensitive_names() {
        for name in [".env.local", "a/.SSH/config", "Library/Keychains/login.keychain-db", "dir\\Token.txt", "api_key"] {
            assert!(private(name));
        }
        assert!(!private("src/lib.rs"));
    }

    #[test]
    fn omitted_paths_cannot_silently_become_an_offer_for_a_smaller_brief() {
        let rig = Rig::new("omitted-paths");
        let door = rig.door("run");
        let mut ask = Wants::read(&rig, "files");
        ask.files = vec!["../outside".into(), ".env".into(), ".ssh/id_rsa".into()];
        let first = ask.offer(&rig, &door).unwrap();
        say_yes(&rig, &door, &first).unwrap();
        assert_eq!(RuleOffer::prepare(&door, &first.grant, LIMIT, Execution::ProjectOnly), Err(OfferRejection::UnsafeTarget));
    }

    #[test]
    fn another_assistant_or_project_cannot_accept_the_displayed_offer() {
        let rig = Rig::new("bound-offer");
        let other = Rig::new("different-offer");
        let g = approved(&rig);
        let another = approved(&other);
        let door = rig.door("run");
        let offer = RuleOffer::prepare(&door, &g.id, LIMIT, Execution::ProjectOnly).unwrap();
        assert!(offer.clone().press(&door, &another.owner, &g.project, &g.task, LIMIT, Execution::ProjectOnly).is_err());
        assert!(offer.press(&door, &g.owner, &another.project, &g.task, LIMIT, Execution::ProjectOnly).is_err());
        assert!(door.grants.read().rules().is_empty());
    }

    #[test]
    fn a_persons_single_approval_does_not_opt_in_or_survive_loss_of_confinement() {
        let rig = Rig::new("opt-in");
        let g = approved(&rig);
        let door = rig.door("run");
        for mode in [Execution::SandboxBypassed, Execution::Unconfined] {
            assert_eq!(RuleOffer::prepare(&door, &g.id, LIMIT, mode), Err(OfferRejection::Unconfined));
        }
        let offer = RuleOffer::prepare(&door, &g.id, LIMIT, Execution::ProjectOnly).unwrap();
        assert!(offer.clone().press(&door, &g.owner, &g.project, "other", LIMIT, Execution::ProjectOnly).is_err());
        assert!(offer.clone().press(&door, &g.owner, &g.project, &g.task, Bounds { uses: 2, ..LIMIT }, Execution::ProjectOnly).is_err());
        rig.held.cannot("offline");
        assert!(offer.press(&door, &g.owner, &g.project, &g.task, LIMIT, Execution::ProjectOnly).is_err());
        assert!(door.grants.read().rules().is_empty());
    }

    #[test]
    fn stale_revoke_cannot_spend_or_restore_a_reservation() {
        let rig = Rig::new("rule-cas");
        let g = approved(&rig);
        let door = rig.door("run");
        let offer = RuleOffer::prepare(&door, &g.id, LIMIT, Execution::ProjectOnly).unwrap();
        let id = offer.clone().press(&door, &g.owner, &g.project, &g.task, LIMIT, Execution::ProjectOnly).unwrap();
        assert!(offer.press(&door, &g.owner, &g.project, &g.task, LIMIT, Execution::ProjectOnly).is_err());
        let rows = |now| StandingRuleSummary::list(&door.grants.read(), &g.owner, &g.project, now);
        let old = rows(door.grants.now()).pop().unwrap();
        assert!(rows(old.expires).is_empty());
        let next = offered(&rig, &door, "next");
        assert_eq!(next.by_rule.as_ref(), Some(&id));
        assert_eq!(old.revoke(&door, &g.owner, &g.project), Err(OfferRejection::Changed));
        let current = rows(door.grants.now()).pop().unwrap();
        assert_eq!(current.remaining, 0);
        current.revoke(&door, &g.owner, &g.project).unwrap();
        let book = door.grants.read();
        assert_eq!(book.rule(&id).unwrap().used, 0);
        assert!(matches!(book.rule(&id).unwrap().state, RuleState::Revoked { .. }));
        assert!(rows(door.grants.now()).is_empty());
        assert!(door.start(&next.operation, &rig.here()).is_err());
    }
}
