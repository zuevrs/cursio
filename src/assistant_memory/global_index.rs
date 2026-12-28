//! A read-only view for one delivery. Personal assistants can work in several
//! Projects, but their decisions still belong to the Project of approval.
//! A decision has no account field. Keep the binding and revision from the
//! designation, never infer ownership from whoever happens to be signed in now.

use super::{book::Book, context::Use, id::DecisionId, record::{Decision, Reach}, scope::Anchor, words};
use crate::assistants::{binding::Identity, id::{AssistantId, BindingId}, snapshot::Snapshot};
use std::collections::BTreeSet;

pub(crate) struct StandingPreference<'a> {
    pub decision: &'a DecisionId,
    pub revision: u64,
    pub binding: &'a BindingId,
}

#[derive(Default)]
pub(crate) struct GlobalMemoryIndex<'a> {
    inherited: Vec<&'a str>,
}

fn applies(row: &Decision, agent: &str) -> bool {
    row.is_accepted() && match &row.reach {
        Reach::Project => true,
        Reach::Agent { agent: only } => only == agent,
    }
}

impl<'a> GlobalMemoryIndex<'a> {
    /// Supply the same preference key for conflicting values (e.g. two reply
    /// languages). Live and local values reserve their keys before inheritance.
    /// Only words are projected, never sources, grants, or required status.
    pub(crate) fn project(
        book: &'a Book, all: &Snapshot, personal: &AssistantId, target: &Use<'_>,
        standing: &[StandingPreference<'_>], live: &[&str], key: impl Fn(&str) -> String,
    ) -> Self {
        let mut result = Self::default();
        let Some(binding) = target.binding else { return result };
        if target.account.trim().is_empty()
            || !all.get(personal).is_some_and(|one| one.scope.project().is_none())
            || all.get(target.assistant).and_then(|one| one.scope.project()) != Some(target.project)
            || Anchor::check(all, personal, target.project).is_err()
            || Anchor::check(all, target.assistant, target.project).is_err()
        {
            return result;
        }
        let identity = Identity { host: target.host.into(), agent: target.agent.into(), account: target.account.into() };
        if all.binding_for_use(target.assistant, binding, &identity, target.project).is_err() {
            return result;
        }
        let mut occupied = BTreeSet::new();
        for text in live.iter().copied().chain(book.of(target.assistant, target.project)
            .filter(|row| applies(row, target.agent)).map(|row| row.text.as_str()))
        {
            occupied.insert(words::key(&key(text)));
        }
        for item in standing {
            let Some(row) = book.get(item.decision) else { continue };
            if &row.owner != personal || &row.project != target.project || row.revision != item.revision
                || !applies(row, target.agent)
                || all.binding_for_use(personal, item.binding, &identity, target.project).is_err()
                || words::sensitive(&row.text)
            {
                continue;
            }
            let slot = words::key(&key(&row.text));
            if !slot.is_empty() && occupied.insert(slot) {
                result.inherited.push(&row.text);
            }
        }
        result
    }

    pub(crate) fn inherited(&self) -> &[&'a str] { &self.inherited }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::fixtures::{empty, on, people, work};
    use crate::assistants::agent::Part;

    fn topic(text: &str) -> String {
        text.split_whitespace().next().unwrap_or_default().into()
    }

    #[test]
    fn only_approved_current_preferences_fill_unclaimed_topics() {
        let mut world = people();
        let dest = world.conversation_of_mira("dest", "work");
        let src = world.all.bind(&world.ola, Part::Talks, &world.app, &on("work"), 1).unwrap();
        let target = Use { binding: Some(&dest), ..work(&world, "dest") };
        let mut book = empty();
        let at = world.anchor(&world.ola, &world.app);
        let local = world.anchor(&world.mira, &world.app);
        book.save(&local, "Editor local", None, 1).unwrap();
        for text in ["Editor default", "Language English", "Tone concise", "Style plain", "Layout compact"] {
            book.save(&at, text, None, 1).unwrap();
        }
        let retired = book.save(&at, "Archived rule", None, 1).unwrap();
        let shown = book.get(&retired).unwrap().clone();
        book.set_retired(&at, &shown, true, 2).unwrap();
        book.put_forward(&at, "Pending rule", None, 1).unwrap();
        let narrow = book.save(&at, "Format plain", None, 1).unwrap();
        book.narrow(&at, &narrow, book.get(&narrow).unwrap().revision, Reach::Agent { agent: "codex".into() }, 2).unwrap();
        let other = world.anchor(&world.ola, &world.other_app);
        book.save(&other, "Private elsewhere", None, 1).unwrap();
        let entries = book.all().iter().filter(|row| row.text != "Layout compact").map(|row| StandingPreference {
            decision: &row.id, revision: row.revision + u64::from(row.text == "Style plain"), binding: &src,
        }).collect::<Vec<_>>();
        let view = GlobalMemoryIndex::project(&book, &world.all, &world.ola, &target, &entries, &["language French"], topic);
        assert_eq!(view.inherited(), &["Tone concise"]);
        assert_eq!(book.of(&world.mira, &world.app).count(), 1);
    }

    #[test]
    fn both_live_bindings_must_match_the_same_nonempty_account() {
        let mut world = people();
        let dest = world.conversation_of_mira("dest", "work");
        let src = world.all.bind(&world.ola, Part::Talks, &world.app, &on("personal"), 1).unwrap();
        let mut book = empty();
        let at = world.anchor(&world.ola, &world.app);
        let id = book.save(&at, "Tone concise", None, 1).unwrap();
        let entries = [StandingPreference { decision: &id, revision: book.get(&id).unwrap().revision, binding: &src }];
        for account in ["work", "personal", ""] {
            let target = Use { binding: Some(&dest), account, ..work(&world, "dest") };
            assert!(GlobalMemoryIndex::project(&book, &world.all, &world.ola, &target, &entries, &[], topic).inherited().is_empty());
        }
        let target = work(&world, "unbound");
        assert!(GlobalMemoryIndex::project(&book, &world.all, &world.ola, &target, &entries, &[], topic).inherited().is_empty());
    }
}
