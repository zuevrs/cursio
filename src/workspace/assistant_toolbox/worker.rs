//! A helper has no Talks binding. The window pins the operation at creation,
//! then verifies its recorded child before applying the owner's live blocks.
use crate::assistant_tasks::record::Operation;
use crate::assistants::agent::Part;
use crate::terminal::Terminal;
use super::{Workspace, access};

pub(in crate::workspace) fn model_matches(terminal: &Terminal, requested: Option<&str>) -> bool {
    let Some(model) = requested else { return true };
    reported_model(terminal) == Some(model)
}

pub(in crate::workspace) fn reported_model(terminal: &Terminal) -> Option<&str> {
    let log = terminal.chat()?;
    let values = log.settings.iter().filter(|setting| setting.category == "model" || setting.id == "model")
        .map(|setting| setting.current.as_str());
    single_model(values)
}

fn single_model<'a>(mut reported: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let value = reported.next()?;
    (reported.next().is_none() && super::super::assistant_models::usable(value)).then_some(value)
}

pub(in crate::workspace) fn current(task: &Operation, people: &crate::assistants::snapshot::Snapshot) -> bool {
    if !crate::assistants::opening::readable(people) || !task.host.is_empty() || !task.account.is_empty()
        || !crate::assistant_availability::current(task.owner.as_str(), task.made)
    {
        return false;
    }
    let Some(one) = people.get(&task.owner) else { return false };
    if !one.host.is_empty() { return false }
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

/// The first message can be ready before dispatch records the child.
/// A missing or ambiguous holder is not evidence that a session is free.
pub(in crate::workspace) fn exclusive(
    task: &Operation,
    session: &str,
    people: &crate::assistants::snapshot::Snapshot,
    tasks: &crate::assistant_tasks::book::Book,
) -> bool {
    use crate::assistant_tasks::file::Found;
    if !matches!(tasks.found(), Found::Read) || !tasks.unread().is_empty()
        || !crate::assistants::binding::valid_session(session) || session == task.caller.thread
        || task.child.as_ref().is_some_and(|child| child.native != session)
        || tasks.all().iter().any(|other| other.id != task.id && other.host == task.host
            && other.child.as_ref().is_some_and(|child| child.native == session))
    {
        return false;
    }
    for one in people.all() {
        for binding in &one.bindings {
            if binding.conversation.as_deref() == Some(session) {
                return false;
            }
            for given in &binding.tasks {
                if given.id != task.id.as_str() && given.native.as_deref() != Some(session) {
                    continue;
                }
                if given.id != task.id.as_str() || given.native.as_deref() != Some(session)
                    || one.id != task.owner || binding.project != task.project || binding.part != Part::Works
                    || !binding.is_active() || binding.who.agent != task.executor.agent
                    || binding.who.host != task.host || binding.who.account != task.account
                {
                    return false;
                }
            }
        }
    }
    true
}

pub(super) fn owner(terminal: &Terminal, id: &crate::assistant_tasks::id::OperationId) -> Option<String> {
    use crate::assistant_tasks::phase::Phase;
    let session = terminal.session()?;
    let provider = Workspace::assistant_provider(terminal)?;
    let folder = terminal.chat()?.folder()?;
    let tasks = crate::assistant_tasks::store::Tasks::here().read();
    let task = tasks.get(id)?;
    let people = crate::assistants::store::Store::here().read();
    if !matches!(task.phase, Phase::Running | Phase::NeedsAnswer) || task.stopping.is_some()
        || task.executor.agent != provider || task.child.is_none() || !exclusive(task, session, &people, &tasks)
        || !location(task, &folder) || !model_matches(terminal, task.executor.model.as_deref())
        || !current(task, &people)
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
    // A grant can predate an owner moving to another computer.
    if !task.host.is_empty() || people.get(&task.owner).is_none_or(|one| !one.host.is_empty()) { return false }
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
        assert_eq!(single_model(std::iter::empty()), None);
        assert_eq!(single_model([expected, expected].into_iter()), None);
        assert_eq!(single_model(["--mode"].into_iter()), None);
        for other in ["compact", "provider/Compact", "another/compact", ""] {
            assert_ne!(single_model([other].into_iter()), Some(expected));
            assert_eq!(single_model([expected, other].into_iter()), None);
            assert_eq!(single_model([other, expected].into_iter()), None);
            assert_eq!(single_model([expected].into_iter()), Some(expected));
        }
    }
}
