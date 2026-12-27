//! What a yes and a standing rule are held to while they stand: the assistant as it was when they were given, and whether it still is.
//!
//! A yes is to one assistant in one state, and a rule is kept under the tie (`BindingId`) of that assistant's working part to the project, the agent and the account: both carry `standing_of`, a
//! short fingerprint of what the assistant is (who it is, what it is for, where it lives, which agent and model do its work) and of the places that it may be used in. Whatever of that is
//! changed afterwards, the yes and the rule were not given to what it is now, and they end: a role that was rewritten, another agent, another Computer, a project that was added or taken away, a
//! tie that was replaced or closed. Nothing here takes anything back by itself: it says whether what was given still holds, and whoever asks takes it back and says why.

use super::book::Book;
use super::record::{By, Grant, Rule, RuleState, State, Why};
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::{Assistant, Scope};
use crate::assistants::snapshot::Snapshot;

/// The first sixteen hexadecimal digits of the digest of `text`: enough to tell two states of an assistant apart, and nothing from which one could be read back.
fn short(text: &str) -> String {
    crate::sha256::hex(text.as_bytes()).chars().take(16).collect()
}

/// What an assistant is now, for a yes or a rule to be held to. Its name is not part of it (a rename gives nothing), its role, Computer, scope, agent and model are, and so is the list of
/// projects that it may be used in.
pub fn standing_of(one: &Assistant) -> String {
    let works = one.seat_for(Part::Works);
    let scope = match &one.scope {
        Scope::Personal => "personal".to_string(),
        Scope::Project { project } => format!("project:{}", project.as_str()),
    };
    let mut who = [one.id.as_str(), one.role.as_str(), one.host.as_str(), scope.as_str(), works.agent.as_str(), works.model.as_deref().unwrap_or("")].join("\0");
    // Existing approvals keep their exact identity until the person changes this assistant's instructions.
    if !one.conversation_rules.is_empty() {
        who.push('\0');
        who.push_str(&one.conversation_rules);
    }
    // A restore keeps the profile and bindings, but starts a new approval history.
    if let Some(revision) = one.restored_revision {
        who.push_str(&format!("\0restored:{revision}"));
    }
    if let Some(revision) = one.last_withdrawal() {
        who.push_str(&format!("\0withdrawal:{revision}"));
    }
    let mut allowed: Vec<&str> = one.allowed.iter().map(|allowed| allowed.project.as_str()).collect();
    allowed.sort_unstable();
    format!("v1|who:{}|allowed:{}", short(&who), short(&allowed.join("\0")))
}

/// What of the assistant is not what `old` says it was, or none where nothing is. The projects are named apart from the rest: that is what a person widened or narrowed.
pub fn changed(old: &str, now: &str) -> Option<Why> {
    if old == now {
        return None;
    }
    let part = |text: &str, key: &str| text.split('|').find_map(|one| one.strip_prefix(key).map(str::to_string));
    let known = |text: &str| text.starts_with("v1|");
    if !known(old) || !known(now) || part(old, "who:") != part(now, "who:") {
        return Some(Why::Owner);
    }
    Some(Why::Scope)
}

/// Whether the assistant `owner` is still what `standing` says, in use, and still has `project`: the reason where it does not. Nothing is changed.
pub fn held<'a>(people: &'a Snapshot, owner: &AssistantId, project: &ProjectId, standing: &str) -> Result<&'a Assistant, Why> {
    let one = people.get(owner).filter(|one| one.is_active()).ok_or(Why::Owner)?;
    if !one.allowed.iter().any(|allowed| &allowed.project == project) {
        return Err(Why::Project);
    }
    match changed(standing, &standing_of(one)) {
        Some(why) => Err(why),
        None => Ok(one),
    }
}

/// `held`, for a task that was made at `made`, and for the preview and the yes that were made for it: an allowance of the project that is newer than the task is a decision of its own. The first
/// one was taken back, or replaced because the folder had to be looked at again, and a new one gives back nothing that the first one covered, as it gives back no result of a task (`Assistant::answers_for`).
/// Where the allowance is not newer this is `held`.
pub fn held_since<'a>(people: &'a Snapshot, owner: &AssistantId, project: &ProjectId, standing: &str, made: u64) -> Result<&'a Assistant, Why> {
    let one = held(people, owner, project, standing)?;
    if !crate::assistant_availability::current(owner.as_str(), made) {
        return Err(Why::Owner);
    }
    if one.allowed.iter().any(|allowed| &allowed.project == project && made < allowed.since) {
        return Err(Why::Project);
    }
    Ok(one)
}

/// Whether the assistant `owner` has lost the access that any yes for `project` needs of it: it was put away or is not there, or the project is not one of its places any more. Nothing else is
/// asked: a role, an agent, or another place that was added or taken away is what `held` says, and a press on the preview makes it again. Nothing is changed.
pub fn access_lost(people: &Snapshot, owner: &AssistantId, project: &ProjectId) -> Option<Why> {
    match people.get(owner).filter(|one| one.is_active()) {
        None => Some(Why::Owner),
        Some(one) if !one.allowed.iter().any(|allowed| &allowed.project == project) => Some(Why::Project),
        Some(_) => None,
    }
}

/// Whether the rule still holds: what `held` asks of the assistant, and the tie that the rule is kept under is still in use, for this very identity and project, and is the working part's.
pub fn health(people: &Snapshot, rule: &Rule) -> Result<(), Why> {
    let one = held_since(people, &rule.owner, &rule.project, &rule.standing, rule.made)?;
    let who = Identity { host: rule.host.clone(), agent: one.seat_for(Part::Works).agent.clone(), account: rule.account.clone() };
    let tied = one.bindings.iter().find(|have| have.id == rule.binding).is_some_and(|have| have.part == Part::Works && have.holds_for(&who, &rule.project).is_ok());
    if tied { Ok(()) } else { Err(Why::Binding) }
}

/// Spending the last use stops new offers. Only the handoffs already charged
/// to the rule may still start, while its time and binding hold.
pub(super) fn reserved(book: &Book, people: &Snapshot, grant: &Grant, now: u64) -> Result<(), Why> {
    let rule = match &grant.by {
        Some(By::Rule { rule }) => rule,
        Some(By::Person) => return Ok(()),
        None if matches!(grant.state, State::Offered) => return Ok(()),
        None => return Err(Why::Rule),
    };
    let issuer = book.rule(rule).ok_or(Why::Rule)?;
    if now < issuer.made || issuer.until <= now
        || !matches!(issuer.state, RuleState::Active | RuleState::Spent { .. })
        || issuer.used == 0 || issuer.used > issuer.uses
        || Book::within_scope(issuer, grant).is_err()
    {
        return Err(Why::Rule);
    }
    health(people, issuer).map_err(|_| Why::Rule)
}
