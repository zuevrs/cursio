use super::{NAMES, Scope, Target, locked};
use std::sync::Mutex;

// A pending Thread already has schemas. Its first binding also changes
// readiness, even when the same names were present at startup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::mcp) struct Visible {
    ready: bool,
    allowed: [bool; NAMES.len()],
}

impl Visible {
    fn of(scope: Option<&Scope>) -> Self {
        let Some(scope) = scope else { return Self::default() };
        let allowed = NAMES.map(|name| scope.offered.iter().any(|entry| entry == name));
        Self { ready: scope.binding.is_some() && allowed.contains(&true), allowed }
    }

    pub(super) fn allows(self, name: &str) -> bool {
        NAMES.iter().position(|known| *known == name).is_some_and(|index| self.allowed[index])
    }
}

#[derive(Default)]
struct State {
    pinned: Option<Scope>,
    // A watcher can pin a late binding but cannot stand in for discovery.
    // Once listed, the same Thread may retry after a transient lookup loss.
    discovered: bool,
    listed: Option<(u64, Visible)>,
}

/// One cursor per event stream. A reconnect starts with the last list,
/// even if an earlier stream received a notice and went away before relisting.
#[derive(Default, Debug)]
pub(crate) struct Watch {
    generation: u64,
    told: Visible,
}

impl Watch {
    /// Schema presence in the last notification. This says nothing about permission to call a tool.
    pub(crate) fn offered(&self) -> Option<[bool; NAMES.len()]> {
        (self.generation != 0).then_some(self.told.allowed)
    }
}

pub(in crate::mcp) struct Session {
    state: Mutex<State>,
    pub(in crate::mcp) lookup: Box<dyn Fn(u32) -> Option<Scope> + Send + Sync>,
}

impl Default for Session {
    fn default() -> Self {
        Self { state: Mutex::default(), lookup: Box::new(Scope::here) }
    }
}

impl Session {
    // Serialize the window round trip with pinning. An older response must
    // never overwrite a later policy or claim the first binding after it.
    fn observe(&self, state: &mut State, pane: u32) -> Option<Scope> {
        let current = (self.lookup)(pane)?;
        if !Scope::pin(&mut state.pinned, current) { return None }
        state.pinned.clone()
    }

    pub(super) fn list(&self, pane: u32) -> Visible {
        let mut state = locked(&self.state);
        let mut current = self.observe(&mut state, pane);
        // During restore the window can report a session before committing
        // its tie. Some clients cache the first list for the entire session.
        // Retry only an unresolved initial lookup, never an empty policy,
        // a pin mismatch or a call. Keep discovery serialized with watchers.
        if current.is_none() && state.listed.is_none() && state.pinned.is_none() {
            current = self.observe(&mut state, pane);
        }
        state.discovered |= current.is_some();
        let visible = Visible::of(current.as_ref());
        let generation = state.listed.map_or(1, |(prior, _)| prior.wrapping_add(1));
        state.listed = Some((generation, visible));
        visible
    }

    pub(in crate::mcp) fn changed(&self, pane: u32, watch: &mut Watch) -> bool {
        let mut state = locked(&self.state);
        let Some((generation, listed)) = state.listed else { return false };
        if generation != watch.generation {
            watch.generation = generation;
            watch.told = listed;
        }
        let now = Visible::of(self.observe(&mut state, pane).as_ref());
        let changed = now != watch.told;
        watch.told = now;
        changed
    }

    pub(in crate::mcp) fn target(&self, pane: u32, name: &str) -> Result<Target, String> {
        let mut state = locked(&self.state);
        if !state.discovered {
            return Err("List the tools in the assistant's Thread first".into());
        }
        let live = self.observe(&mut state, pane).ok_or("The assistant or Project changed. Reopen the original Thread.")?;
        if !Visible::of(Some(&live)).allows(name) {
            return Err("The user has blocked this tool for this assistant".into());
        }
        let binding = live.binding.ok_or("Wait for this Thread to connect, then retry the same request.")?;
        Ok(Target { assistant: live.assistant, binding })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::id::{AssistantId, BindingId, ProjectId};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn first_list_survives_a_missing_tie_without_a_change_subscription() {
        let original = Scope {
            assistant: AssistantId::fresh(|_| false).unwrap(),
            project: ProjectId::of("", std::path::Path::new("local")),
            binding: Some(BindingId::fresh(|_| false).unwrap()),
            offered: vec![NAMES[0].to_owned()],
        };
        let mut other = original.clone();
        other.assistant = AssistantId::fresh(|id| id == &original.assistant).unwrap();
        let mut blocked = original.clone();
        blocked.offered.clear();
        let replies = Mutex::new([None, Some(original.clone()), Some(other), Some(blocked), None, Some(original.clone())].into_iter());
        let mut session = Session::default();
        session.lookup = Box::new(move |_| locked(&replies).next().unwrap());
        let pane = 47;
        let first = session.list(pane);
        assert!(first.allows(NAMES[0]));
        assert!(!first.allows(NAMES[1]));
        for _ in 0..3 {
            assert!(session.target(pane, NAMES[0]).is_err());
        }
        assert_eq!(session.target(pane, NAMES[0]).unwrap().assistant, original.assistant);
    }

    #[test]
    fn absent_window_has_bounded_discovery_and_no_call_authority() {
        let calls = AtomicUsize::new(0);
        let mut session = Session::default();
        session.lookup = Box::new(move |_| {
            assert!(calls.fetch_add(1, Ordering::Relaxed) < 3);
            None
        });
        assert_eq!(session.list(19), Visible::default());
        assert_eq!(session.list(19), Visible::default());
        assert!(session.target(19, NAMES[0]).is_err());
    }
}
