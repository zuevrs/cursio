//! A helper has no Talks binding. The window pins the operation at creation,
//! then verifies its recorded child before applying the owner's live blocks.
use crate::assistant_tasks::record::Operation;
use crate::assistants::agent::Part;
use crate::terminal::Terminal;
use super::{Workspace, access};

pub(in crate::workspace) fn model_matches(terminal: &Terminal, requested: Option<&str>) -> bool {
    let Some(model) = requested else { return true };
    let Some(log) = terminal.chat() else { return false };
    let values = log.settings.iter().filter(|setting| setting.category == "model" || setting.id == "model")
        .map(|setting| setting.current.as_str());
    confirmed(model, values)
}

fn confirmed<'a>(model: &str, mut reported: impl Iterator<Item = &'a str>) -> bool {
    super::super::assistant_models::usable(model) && reported.next() == Some(model) && reported.next().is_none()
}

pub(in crate::workspace) fn current(task: &Operation, people: &crate::assistants::snapshot::Snapshot) -> bool {
    if !crate::assistants::opening::readable(people) || !task.host.is_empty() || !task.account.is_empty()
        || !crate::assistant_availability::current(task.owner.as_str(), task.made)
    {
        return false;
    }
    let Some(one) = people.get(&task.owner) else { return false };
    let seat = one.seat_for(Part::Works);
    seat.agent == task.executor.agent && seat.model == task.executor.model
        && seat.model.as_deref().is_none_or(super::super::assistant_models::usable)
        && one.answers_for(&task.project, "", task.made).is_ok()
        && one.check_use("", std::path::Path::new(&task.folder)).is_ok_and(|place| place.project == task.project)
        && (task.caller.binding.is_none() || people.sole_holder_of(&task.caller.thread)
            .is_some_and(|(owner, tie)| crate::assistant_tasks::recover::supervised_by(task, &owner.id, tie)))
}

pub(in crate::workspace) fn location(task: &Operation, folder: &std::path::Path) -> bool {
    use crate::assistant_tasks::record::Access;
    let cwd = match (&task.place, task.access) {
        (None, Access::Read) => &task.folder,
        (Some(place), Access::Edit) => &place.cwd,
        _ => return false,
    };
    folder == std::path::Path::new(cwd)
}

pub(super) fn owner(terminal: &Terminal, id: &crate::assistant_tasks::id::OperationId) -> Option<String> {
    use crate::assistant_tasks::phase::Phase;
    let session = terminal.session()?;
    let provider = Workspace::assistant_provider(terminal)?;
    let folder = terminal.chat()?.folder()?;
    let tasks = crate::assistant_tasks::store::Tasks::here().read();
    let task = tasks.get(id)?;
    let people = crate::assistants::store::Store::here().read();
    if !matches!(tasks.found(), crate::assistant_tasks::file::Found::Read) || !tasks.unread().is_empty()
        || !matches!(task.phase, Phase::Running | Phase::NeedsAnswer) || task.stopping.is_some()
        || task.executor.agent != provider || task.child.as_ref()?.native != session
        || !location(task, &folder) || !model_matches(terminal, task.executor.model.as_deref())
        || !current(task, &people) || people.sole_holder_of(session).is_some()
        || tasks.all().iter().any(|other| other.id != task.id && other.host.is_empty()
            && other.executor.agent == provider && other.child.as_ref().is_some_and(|child| child.native == session))
    {
        return None;
    }
    let grants = crate::assistant_grants::ledger::Grants::here();
    if !authorized(task, &people, &grants, None) {
        return None;
    }
    Some(task.owner.as_str().to_owned())
}

/// A successful start releases the retained preview. The recorded native
/// child must then be covered by that very grant, even on a delayed first send.
pub(in crate::workspace) fn authorized(
    task: &Operation,
    people: &crate::assistants::snapshot::Snapshot,
    grants: &crate::assistant_grants::ledger::Grants,
    pending: Option<(&str, &str)>,
) -> bool {
    use crate::assistant_grants::{confine::Cards, guard, record::State, rule};
    let book = grants.read();
    let Ok(grant) = book.grant_for(&task.id) else { return false };
    if task.grant.as_deref() != Some(grant.id.as_str()) || grant.owner != task.owner || grant.project != task.project {
        return false;
    }
    if let (None, Some((key, run))) = (&task.child, pending) {
        return matches!(&grant.state, State::Starting { key: claim, run: instance, .. } if claim == key && instance == run)
            && guard::bound(grant, task, people, &Cards).is_ok();
    }
    task.child.is_some() && grant.covers(task, grants.now()).is_ok()
        && rule::held_since(people, &grant.owner, &grant.project, &grant.standing, task.made).is_ok()
}

pub(in crate::workspace) fn prepare(owner: &str, line: String) -> Result<(String, access::Policy), String> {
    access::worker(owner, line).ok_or_else(|| tr!("The assistant tool restrictions did not take effect").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_exact_report_can_release_a_pinned_model() {
        let expected = "provider/compact";
        assert!(!confirmed(expected, std::iter::empty()));
        for other in ["compact", "provider/Compact", "another/compact", ""] {
            assert!(!confirmed(expected, [other].into_iter()));
            assert!(!confirmed(expected, [expected, other].into_iter()));
            assert!(!confirmed(expected, [other, expected].into_iter()));
            assert!(confirmed(expected, [expected].into_iter()));
        }
    }
}
