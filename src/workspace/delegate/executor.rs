//! A temporary refusal must leave the durable preview available for the next press.
//! The worker can wait in the window queue, so look again there before opening a pane.

use super::{AssistantId, Context, Facts, Part, Where, Workspace};
use crate::assistant_tasks::record::Executor;
use crate::assistants::record::Seat;

/// Compare ids as stored, including the distinction between an explicit model
/// and letting the agent choose. Never resolve a display label across providers.
pub(super) fn matches(executor: &Executor, agent: &str, model: Option<&str>) -> bool {
    executor.agent == agent && executor.model.as_deref() == model
}

/// The executor can differ from the Bot's conversation provider. An edit
/// worker scans its own verified checkout, never the source checkout.
pub(super) fn prepare_skills(stores: &super::Stores, run: &str, job: &super::StartJob) -> Result<(), String> {
    use super::super::assistant_toolbox::worker;
    let tasks = stores.tasks.read();
    let people = stores.people.read();
    let unavailable = || tr!("This task is unavailable").to_string();
    let task = tasks.get(&job.id).ok_or_else(unavailable)?;
    if !worker::location(task, &job.folder) || !worker::current(task, &people)
        || !matches(&task.executor, &job.agent, job.model.as_deref())
        || !crate::assistant_tasks::dispatch::awaiting_prompt(task, &task.digest, &job.key, run, None)
        || !worker::authorized(task, &people, &stores.grants, Some((&job.key, run)))
    {
        return Err(unavailable());
    }
    let one = people.get(&task.owner).ok_or_else(unavailable)?;
    let cleared = one.check_use("", std::path::Path::new(&task.folder)).map_err(|_| unavailable())?;
    if cleared.project != task.project { return Err(unavailable()) }
    let root = if task.place.is_some() { &job.folder } else { &cleared.root };
    super::super::assistant_space::install_skills(&stores.people, one, root, &job.agent)
        .map_err(|why| format!("{} · {why}", tr!("Check skills in assistant settings")))
}

fn check(
    seat: &Seat, expected: Option<&Executor>, facts: &Facts, listed: impl FnOnce(&str, &str) -> Option<bool>,
) -> Result<(), String> {
    if expected.is_some_and(|approved| !matches(approved, &seat.agent, seat.model.as_deref())) {
        return Err(tr!("This task is unavailable").to_string());
    }
    if facts.health.is_none_or(|health| health.vendor.spec().key != seat.agent) {
        return Err(tr_f!("{agent} cannot be started as a Thread here", agent = &seat.agent));
    }
    if let Some(stop) = crate::assistants::agent::resolve(seat, Part::Works, facts).blocked() {
        return Err(super::super::assistants::why_words(&stop.why, &seat.agent));
    }
    // A cached menu or a partial probe cannot rule out a custom id. Only
    // a Thread of the selected agent can contradict an explicit choice.
    if let Some(model) = &seat.model
        && (!super::super::assistant_models::usable(model) || listed(&seat.agent, model) == Some(false))
    {
        let why = crate::assistants::agent::Why::ModelNotOffered { model: model.clone() };
        return Err(super::super::assistants::why_words(&why, &seat.agent));
    }
    Ok(())
}

impl Workspace {
    fn executor_here(&self, owner: &AssistantId, expected: Option<&Executor>) -> Result<Where, String> {
        let people = self.delegate.stores.people.read();
        let one = people.get(owner).filter(|one| one.is_active()).ok_or_else(|| tr!("That assistant is not there any more").to_string())?;
        let seat = one.seat_for(Part::Works);
        let place = self.executor_place(Some(&seat.agent));
        check(seat, expected, &place.here().facts, crate::small_jobs::is_listed)?;
        Ok(place)
    }

    /// Re-read the owner after the worker yields to the window. A queued
    /// start may no longer agree with either the card or the local agent.
    pub(in crate::workspace) fn recheck_executor(&self, owner: &AssistantId, approved: &Executor) -> Result<(), String> {
        crate::assistant_availability::check(owner.as_str())?;
        self.executor_here(owner, Some(approved)).map(|_| ())
    }

    pub(super) fn ready_for_work(&mut self, owner: &AssistantId, cx: &mut Context<Self>) -> Option<Where> {
        match self.executor_here(owner, None) {
            Ok(place) => Some(place),
            Err(why) => {
                self.say_here(why, true, cx);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::assistants::{health, signed_in};

    #[test]
    fn queued_work_rechecks_the_exact_seat_and_current_availability() {
        let seat = Seat { agent: "codex".into(), model: Some("route/branch".into()) };
        let approved = Executor { agent: seat.agent.clone(), model: seat.model.clone() };
        let installed = health("codex", signed_in());
        let facts = Facts { health: Some(&installed), ..Facts::default() };
        let retry = |facts: &Facts, known| check(&seat, Some(&approved), facts, |agent, model| {
            assert_eq!(agent, seat.agent);
            assert_eq!(Some(model), seat.model.as_deref());
            known
        });
        assert!(retry(&facts, None).is_ok());
        assert!(retry(&facts, Some(false)).is_err());
        assert!(retry(&facts, Some(true)).is_ok());
        assert!(!matches(&approved, "claude", seat.model.as_deref()));
        let own = Seat { model: None, ..seat.clone() };
        assert!(check(&own, None, &facts, |_, _| unreachable!()).is_ok());
        for other in [None, Some("route/Branch"), Some("branch"), Some("")] {
            assert!(!matches(&approved, &seat.agent, other));
            let changed = Seat { model: other.map(str::to_owned), ..seat.clone() };
            assert!(check(&changed, Some(&approved), &facts, |_, _| unreachable!()).is_err());
        }
        for id in ["", "--mode", "route -- option", "route\nextra"] {
            let invalid = Seat { model: Some(id.to_owned()), ..seat.clone() };
            assert!(check(&invalid, None, &facts, |_, _| Some(true)).is_err());
        }
        assert!(retry(&Facts::default(), Some(true)).is_err());
        assert!(retry(&Facts { switched_off: true, ..facts }, Some(true)).is_err());
        assert!(retry(&facts, Some(true)).is_ok());
    }
}
