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
    suggestion: Option<suggestions::Kind>,
    active: bool,
    worker: Option<(String, String, String)>,
    completed: Option<u64>,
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
            for task in book.all().iter().rev().filter(|task| {
                (task.is_active() || Stand::of(task).asks_you()
                    || (Stand::of(task) == Stand::Done && Branch::recent(time.checked_sub(task.changed))))
                    && !replaced.contains(&task.id) && gate(task)
            }) {
                let Some(target) = Target::worker(task, time) else { continue };
                let title = crate::chat_restart::displayed_user_text(task.title.trim()).trim();
                let title = if title.is_empty() || title == task.id.as_str() || title == task.caller.thread || crate::acp::begins_with_the_note(title) {
                    tr!("A task without a name").to_owned()
                } else { crate::graphemes::on_one_line(title).into_owned() };
                let worker = task.child.as_ref().map(|child| {
                    let folder = task.place.as_ref().map_or(&task.folder, |place| &place.cwd);
                    (task.executor.agent.clone(), child.native.clone(), folder.clone())
                });
                entries.push(Entry {
                    parent: conversation(&book, task),
                    suggestion: suggestions::pending(false, task.origin.scheduled_key().is_some(),
                        Stand::of(task) == Stand::NeedsYou(Need::Yes)),
                    active: task.is_active(), worker, completed: (Stand::of(task) == Stand::Done).then_some(task.changed),
                    project: project.clone(), title, target,
                });
            }
            for note in memory.of(&one.id, project) {
                let proposed = note.state == crate::assistant_memory::record::State::Proposed
                    && !prefs.as_ref().is_some_and(|prefs| prefs.stale_offer(note, time));
                let Some(kind) = suggestions::pending(proposed, false, false) else { continue };
                entries.push(Entry { parent: None, suggestion: Some(kind),
                    active: false, worker: None, completed: None, project: project.clone(),
                    title: crate::graphemes::on_one_line(note.text.trim()).into_owned(),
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

    pub(super) fn pending_offers(&self, one: &Assistant) -> Vec<suggestions::Offer> {
        self.branch_work(one).iter().filter_map(|entry| {
            let kind = entry.suggestion?;
            let label = if one.allowed.len() > 1 {
                let folder = one.allowed.iter().find(|grant| grant.project == entry.project)
                    .map(|grant| self.assistant_folder_choice(one, &grant.root)).unwrap_or_default();
                format!("{folder} · {}", entry.title)
            } else { entry.title.clone() };
            Some((kind, label, entry.project.clone(), entry.target.clone()))
        }).collect()
    }

    /// Decisions and proposed work are search destinations, not running workers.
    pub(super) fn work_choices(&self, id: &AssistantId) -> Vec<(String, String, ProjectId, Target)> {
        let snapshot = self.assistants_seen().snapshot;
        let Some(one) = snapshot.get(id) else { return Vec::new() };
        self.branch_work(one).iter().filter(|entry| !entry.active && entry.target.waiting()).map(|entry| {
            let key = match &entry.target {
                Target::Worker(key, ..) => format!("task-{key}"),
                Target::Decision(key, _) => format!("decision-{key}"),
            };
            (key, entry.title.clone(), entry.project.clone(), entry.target.clone())
        }).collect()
    }

    pub(super) fn group_work(&self, one: &Assistant, line: &Line, branch: &mut Branch, live_row: &mut LiveRow<'_>, cx: &mut Context<Self>) {
        let theme = self.theme;
        let time = now();
        let slug = branch_slug(line);
        for entry in self.branch_work(one).iter() {
            let waiting = entry.target.waiting();
            branch.waiting |= waiting;
            if entry.suggestion.is_some() { branch.suggestions += 1; }
            if waiting || entry.active { branch.activity_text.get_or_insert_with(|| entry.title.clone()); }
            if let Some(key) = &entry.parent {
                if waiting { branch.questions.insert(key.clone()); }
                if entry.active { branch.busy.insert(key.clone()); }
            }
            let mut selected = false;
            if let Some((agent, session, root)) = &entry.worker
                && let Some(pane) = self.delegate_pane_of(session, agent, cx)
                && self.is_a_task_thread(pane)
                && self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()?.folder())
                    .is_some_and(|folder| folder == std::path::Path::new(root))
            {
                branch.tasks.insert(pane);
                live_row(Claim::Worker(pane), branch, cx);
                selected = self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane);
            }
            if let Some(at) = entry.completed {
                branch.completed(time.checked_sub(at));
                continue;
            }
            if !entry.active { continue }
            if !branch.open { branch.active += 1; continue }
            let Target::Worker(task, _, stand, _) = &entry.target else { continue };
            let key = format!("branch-{}-task-{task}", one.id.as_str());
            let name = format!("assistant-{slug}-task-{task}");
            let title = if one.allowed.len() > 1 {
                let folder = one.allowed.iter().find(|place| place.project == entry.project)
                    .map(|p| self.assistant_folder_choice(one, &p.root)).unwrap_or_default();
                format!("{folder} · {}", entry.title)
            } else { entry.title.clone() };
            let (id, parent) = (line.id.clone(), line.id.clone());
            let (project, target) = (entry.project.clone(), entry.target.clone());
            let pulse = if waiting { Pulse::Waiting } else { Pulse::Working };
            let row = div().id(SharedString::from(key.clone())).w_full().h(px(LINE)).flex_none().flex().items_center()
                .pl(px(if entry.parent.is_some() { 60.0 } else { 44.0 })).pr(px(design::SM)).gap(px(design::SM))
                .shaped(Form::Control).cursor_pointer()
                .map(|row| if selected { row.bg(design::picked_tab(&theme)) } else { controls::fade_fill(row, design::hover(&theme, Tone::Ground)) })
                .child(div().w(px(1.0)).h_full().flex_none().bg(design::row_rule(&theme, Tone::Ground)))
                .child(self.assistant_mark(pulse, &key))
                .child(div().flex_1().min_w_0().truncate().text_size(px(NAME)).text_color(theme.text_dim).child(title.clone()))
                .tooltip(widgets::tip_with(title, stand.words().to_owned(), theme))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "left" {
                        cx.stop_propagation();
                        let handle = this.assistants.stop_of(parent.as_str(), cx);
                        window.focus(&handle, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.visit_work(&id, &project, &target, window, cx);
                }));
            let handle = self.assistants.stop_of(&key, cx);
            let row = controls::key_stop(row, &handle, name.clone(), &theme);
            let row = probe::named(row, || key.clone());
            branch.worker_parent.clone_from(&entry.parent);
            branch.worker(waiting, selected, key, LINE, probe::named(row, move || name).into_any_element());
            branch.worker_parent = None;
        }
    }

    pub(super) fn visit_work(&mut self, owner: &AssistantId, project: &ProjectId, target: &Target, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let valid = people.get(owner).is_some_and(|one| one.is_active() && one.host.is_empty() && one.allowed.iter().any(|grant|
            &grant.project == project && one.check_use("", std::path::Path::new(&grant.root)).is_ok_and(|place| &place.project == project)));
        if self.machine.is_none() && valid {
            match target {
                Target::Decision(key, revision) => return self.open_history_decision(owner, project, key, *revision, window, cx),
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
        self.say_here(tr!("Bot unavailable. Try again.").to_owned(), true, cx);
    }
}

#[cfg(test)]
mod tests;
