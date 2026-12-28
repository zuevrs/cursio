//! Home already has visibility-filtered titles and destinations. Join only
//! the missing worker and review state, never another Thread's transcript.
use super::{Chat, Go, Rc, Space, Stand, Task, assistant_command};
use crate::assistant_tasks::{evidence::saved, phase::Phase, record::{Access, Delivery, Operation}};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Attention {
    Owner,
    Stalled,
    Review,
}

fn reason(op: &Operation) -> Option<Attention> {
    if op.replaced_by.is_some() { return None }
    match op.phase {
        _ if Stand::of(op).asks_you() => Some(Attention::Owner),
        Phase::Waiting if op.start.is_none() => Some(Attention::Stalled),
        Phase::Running if op.child.is_none() && op.stopping.is_none() => Some(Attention::Stalled),
        Phase::Interrupted => Some(Attention::Stalled),
        Phase::Ended if op.access == Access::Edit && op.tree.is_some() && op.place.is_some()
            && op.report.is_some() && !matches!(op.delivery, Delivery::Dropped { .. })
            && !saved::Proof::read(op).is_some_and(|proof| proof.reviewed(op).is_some() || proof.returned(op)) =>
            Some(Attention::Review),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Snapshot {
    page: std::rc::Weak<Space>,
    stamp: Option<(std::time::SystemTime, u64)>,
    scope: Option<assistant_command::Target>,
    reasons: HashMap<String, (u64, Stand, Option<String>, Attention)>,
}

impl Snapshot {
    pub(super) fn refresh(&mut self, space: &Rc<Space>, target: Option<&assistant_command::Target>) {
        let target = target.filter(|target| target.assistant == space.assistant);
        if self.page.ptr_eq(&Rc::downgrade(space)) && self.scope.as_ref() == target { return }
        self.page = Rc::downgrade(space);
        let stamp = std::fs::metadata(crate::assistant_tasks::file::place()).ok()
            .and_then(|meta| Some((meta.modified().ok()?, meta.len())));
        if stamp.is_some() && self.stamp == stamp && self.scope.as_ref() == target { return }
        self.stamp = stamp;
        self.scope = target.cloned();
        self.reasons.clear();
        let Some(target) = target else { return };
        if stamp.is_none() { return }
        let book = crate::assistant_tasks::store::Tasks::here().read();
        for op in book.all() {
            if op.owner.as_str() != target.assistant || op.project.as_str() != target.project { continue }
            if let Some(why) = reason(op) {
                let binding = op.caller.binding.as_ref().map(|binding| binding.as_str().to_owned());
                self.reasons.insert(op.id.as_str().to_owned(), (op.changed.max(op.made), Stand::of(op), binding, why));
            }
        }
    }

    pub(super) fn rows<'a>(&self, tasks: impl Iterator<Item = &'a Task>) -> Vec<(&'a Task, Attention)> {
        let mut seen = HashSet::new();
        let mut rows = tasks.filter_map(|item| {
            if !matches!(&item.go, Go::Task(key) if !key.is_empty() && *key == item.key) || !seen.insert(&item.key) {
                return None;
            }
            let why = if item.stand.asks_you() {
                Attention::Owner
            } else {
                let (at, stand, binding, why) = self.reasons.get(&item.key)?;
                if item.at != *at || item.stand != *stand || item.caller != *binding { return None }
                *why
            };
            Some((item, why))
        }).collect::<Vec<_>>();
        rows.sort_by_key(|(item, why)| (*why, std::cmp::Reverse(item.at)));
        rows
    }
}

pub(super) fn sibling(task: &Task, chats: &[Chat]) -> Option<Go> {
    let source = task.caller.as_ref().filter(|key| !key.is_empty())?;
    if chats.iter().any(|chat| chat.here && chat.binding == *source) { return None }
    chats.iter().any(|chat| !chat.retired && chat.binding == *source).then(|| Go::Conversation(source.clone()))
}
