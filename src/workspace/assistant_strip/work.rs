//! Only durable ids connect a worker to its conversation. A row is a navigation
//! ticket, never authority to accept an offer or answer a request.
use super::*;
use crate::assistant_space::{Need, Stand};
use crate::assistant_tasks::record::Operation;
use crate::assistants::record::Assistant;
use std::rc::Rc;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Decision(String, u64),
    Worker(String, u32, Stand, Option<(u32, String)>),
    Question(PaneId, u64, String),
}

impl Target {
    fn worker(task: &Operation, now: u64) -> Option<Self> {
        let stand = Stand::of(task);
        let request = if stand == Stand::NeedsYou(Need::Answer) {
            let ask = task.asks.iter().max_by_key(|ask| ask.seq).filter(|ask| crate::assistant_notifications::pending_request(
                matches!(ask.state, crate::assistant_tasks::record::AskState::Open), ask.until, now))?;
            Some((ask.seq, ask.request.clone()))
        } else { None };
        Some(Self::Worker(task.id.to_string(), task.round, stand, request))
    }

    fn waiting(&self) -> bool {
        match self {
            Self::Worker(_, _, stand, _) => stand.asks_you(),
            _ => true,
        }
    }
}

#[derive(Clone)]
struct Entry {
    parent: Option<String>,
    project: ProjectId,
    title: String,
    target: Target,
}

#[derive(Default)]
pub(in crate::workspace) struct Cache {
    entries: HashMap<String, (Instant, u64, u64, Rc<Vec<Entry>>)>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

// Follow only unique, same-owner parent sessions. A damaged cycle cannot
// claim another branch or make the sidebar loop.
pub(super) fn conversation(book: &crate::assistant_tasks::book::Book, task: &Operation) -> Option<String> {
    let mut current = task;
    for _ in 0..=book.all().len() {
        if let Some(binding) = &current.caller.binding {
            return Some(binding.to_string());
        }
        let caller = &current.caller;
        let mut parents = book.all().iter().filter(|parent| parent.host == caller.host && parent.executor.agent == caller.agent
            && parent.child.as_ref().is_some_and(|child| child.native == caller.thread));
        let parent = parents.next()?;
        if parents.next().is_some() || parent.owner != task.owner || parent.project != task.project || parent.depth >= current.depth {
            return None;
        }
        current = parent;
    }
    None
}

impl Workspace {
    fn branch_work(&self, one: &Assistant) -> Rc<Vec<Entry>> {
        let people = self.assistants_seen().snapshot;
        let revision = people.revision();
        let change = self.delegate.task_revision.get();
        if let Some((at, saved, tasks, entries)) = self.assistants.pages.borrow().work.entries.get(one.id.as_str())
            && *saved == revision && *tasks == change && at.elapsed() < Duration::from_secs(1) {
            return entries.clone();
        }
        let mut entries = Vec::new();
        let book = self.delegate.stores.tasks.read();
        let replaced = crate::assistant_tasks::replaced::superseded(book.all());
        let memory = self.assistants.notes.memory.read();
        let prefs = super::super::assistant_review::Preferences::for_owner(&one.id);
        let time = now();
        for grant in &one.allowed {
            let project = &grant.project;
            if !one.host.is_empty() || !one.check_use("", std::path::Path::new(&grant.root)).is_ok_and(|place| &place.project == project) {
                continue;
            }
            let mut gate = crate::assistant_find::access::history_gate(&people, &book, &crate::assistant_find::access::Disk, &one.id, project);
            for task in book.all().iter().rev().filter(|task| (task.is_active() || Stand::of(task).asks_you()) && !replaced.contains(&task.id) && gate(task)) {
                let Some(target) = Target::worker(task, time) else { continue };
                let title = crate::chat_restart::displayed_user_text(task.title.trim()).trim();
                let title = if title.is_empty() || title == task.id.as_str() || title == task.caller.thread || crate::acp::begins_with_the_note(title) {
                    tr!("A task without a name").to_owned()
                } else { crate::graphemes::on_one_line(title).into_owned() };
                entries.push(Entry { parent: conversation(&book, task), project: project.clone(), title, target });
            }
            for note in memory.of(&one.id, project).filter(|note| note.state == crate::assistant_memory::record::State::Proposed
                && !prefs.as_ref().is_some_and(|prefs| prefs.stale_offer(note, time))) {
                let parent = note.source.as_ref().and_then(|source| {
                    let (owner, binding) = people.sole_holder_of(&source.thread)?;
                    (owner.id == one.id && &binding.project == project && binding.who.agent == source.agent && binding.who.host == source.host)
                        .then(|| binding.id.to_string())
                });
                entries.push(Entry { parent, project: project.clone(), title: crate::graphemes::on_one_line(note.text.trim()).into_owned(),
                    target: Target::Decision(note.id.as_str().to_owned(), note.revision) });
            }
        }
        entries.sort_by_key(|row| !row.target.waiting());
        let entries = Rc::new(entries);
        let mut pages = self.assistants.pages.borrow_mut();
        pages.work.entries.retain(|_, (at, ..)| at.elapsed() < Duration::from_secs(1));
        pages.work.entries.insert(one.id.to_string(), (Instant::now(), revision, change, entries.clone()));
        entries
    }

    pub(super) fn group_work(&self, one: &Assistant, rows: &mut Vec<Item>, cx: &gpui_kit::App) {
        let saved = self.branch_work(one);
        let visible: std::collections::HashSet<_> = rows.iter().filter(|row| row.visible).map(|row| row.key.as_str()).collect();
        let mut children = HashMap::<String, Vec<Item>>::new();
        let mut waiting = 0;
        let mut add = |entry: &Entry| {
            let parent = entry.parent.as_ref().filter(|key| visible.contains(key.as_str()));
            let (key, status) = match &entry.target {
                Target::Worker(key, _, stand, _) => (format!("task-{key}"), stand.words()),
                Target::Decision(key, _) => (format!("decision-{key}"), tr!("Suggested")),
                Target::Question(pane, seq, _) => (format!("ask-{pane}-{seq}"), tr!("Needs you")),
            };
            let unread = entry.target.waiting();
            waiting += usize::from(unread);
            let title = if parent.is_none() && one.allowed.len() > 1 {
                let folder = one.allowed.iter().find(|place| place.project == entry.project).map(|p| self.assistant_folder_choice(one, &p.root)).unwrap_or_default();
                format!("{folder} · {}", entry.title)
            } else { entry.title.clone() };
            children.entry(parent.map_or("home", String::as_str).to_owned()).or_default().push(Item {
                number: None, pinned: false, visible: true, live: None, key, title, detail: status.to_owned(),
                selected: false, unread, action: Action::Work(entry.project.clone(), entry.target.clone()),
            });
        };
        for row in rows.iter() {
            let (Action::Thread(project, binding), Some(pane)) = (&row.action, row.live) else { continue };
            let Some(ask) = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()?.asked()) else { continue };
            add(&Entry { parent: Some(binding.clone()), project: project.clone(), title: row.title.clone(),
                target: Target::Question(pane, ask.id, binding.clone()) });
        }
        for entry in saved.iter() { add(entry) }
        if waiting > 0 {
            rows[0].detail = format!("{waiting} · {}", tr!("Needs you"));
            rows[0].unread = true;
        }
        if children.is_empty() { return }
        for row in std::mem::take(rows) {
            let nested = children.remove(&row.key);
            rows.push(row);
            rows.extend(nested.into_iter().flatten());
        }
    }

    pub(super) fn visit_work(&mut self, owner: &AssistantId, project: &ProjectId, target: &Target, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let valid = people.get(owner).is_some_and(|one| one.is_active() && one.host.is_empty() && one.allowed.iter().any(|grant|
            &grant.project == project && one.check_use("", std::path::Path::new(&grant.root)).is_ok_and(|place| &place.project == project)));
        if self.machine.is_none() && valid {
            match target {
                Target::Decision(key, revision) => return self.open_history_decision(owner, project, key, *revision, window, cx),
                Target::Question(pane, seq, binding) => {
                    if self.tie_of_pane(*pane, &people, cx).is_some_and(|tie| &tie.assistant == owner && &tie.project == project
                        && tie.binding.as_ref().is_some_and(|id| id.as_str() == binding))
                        && self.panes.get(pane).and_then(|held| held.terminal.read(cx).chat()?.asked()).is_some_and(|ask| ask.id == *seq)
                    {
                        return self.open_bound_thread(owner, project, binding, window, cx);
                    }
                }
                Target::Worker(key, ..) => {
                    let book = self.delegate.stores.tasks.read();
                    let mut gate = crate::assistant_find::access::history_gate(&people, &book, &crate::assistant_find::access::Disk, owner, project);
                    if let Some(task) = crate::assistant_tasks::id::OperationId::parse(key).and_then(|id| book.get(&id))
                        && gate(task) && Target::worker(task, now()).as_ref() == Some(target)
                        && !crate::assistant_tasks::replaced::superseded(book.all()).contains(&task.id)
                    {
                        return self.visit_branch_task(task, window, cx);
                    }
                }
            }
        }
        self.assistants.pages.borrow_mut().clear();
        self.say_here(tr!("Assistant unavailable. Try again.").to_owned(), true, cx);
    }
}

#[cfg(test)]
mod tests;
