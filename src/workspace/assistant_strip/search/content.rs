//! Only durable addresses cross the worker boundary. A name is never a grant.
use crate::assistant_find::{access::{Disk, Gated}, engine};
use crate::assistant_memory::{book::Book, record::Decision, scope::Anchor, store::Memory};
use crate::assistant_rooms::{record::{Room, RoomId}, store::RoomStore, transcript::Sender};
use crate::assistant_space::messages::saved;
use crate::assistant_tasks::{id::OperationId, record::Operation, store::Tasks};
use crate::assistants::{id::{AssistantId, ProjectId}, opening::readable, snapshot::Snapshot, store::Store};
use crate::{session_index::{Index, Words}, task_find};
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

// A common word in one channel must leave room for every other channel.
pub(super) const EACH: usize = 12;
const FILES: usize = 48;
const ROOM_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone)]
pub(super) struct Sources {
    pub people: Store,
    pub tasks: Tasks,
    pub memory: Memory,
    pub data: PathBuf,
    pub here: ProjectId,
    pub revision: u64,
    pub enabled: bool,
}

pub(super) struct Request {
    pub sources: Sources,
    pub keys: Vec<Arc<saved::Key>>,
    pub index: Option<Arc<Index>>,
    pub words: Vec<String>,
    pub stop: Arc<AtomicBool>,
    pub limited: bool,
}

#[derive(Clone)]
pub(super) enum Target {
    Thread(Box<saved::Place>),
    Task(Box<task_find::hit::Hit>),
    Room { id: RoomId, revision: u64, turn: String, entry: usize },
    Memory { id: String, revision: u64 },
}

#[derive(Clone)]
pub(super) struct Hit {
    pub project: ProjectId,
    pub name: String,
    pub snippet: String,
    pub target: Target,
    pub owner: Option<AssistantId>,
}

#[derive(Default)]
pub(super) struct Page {
    pub hits: Vec<Hit>,
    pub partial: bool,
}

fn granted(people: &Snapshot, owner: &AssistantId, project: &ProjectId, made: u64) -> bool {
    people.get(owner).is_some_and(|one| one.answers_for(project, "", made).is_ok()
        && one.bound_folder(project).is_some_and(|place| one.opening_clearance(Path::new(&place.root)).is_some()))
}

fn approved(people: &Snapshot, note: &Decision) -> bool {
    note.is_accepted() && granted(people, &note.owner, &note.project, note.made)
        && Anchor::check(people, &note.owner, &note.project).is_ok()
}

fn accessible(room: &Room, people: &Snapshot) -> bool {
    !room.members.is_empty() && room.members.iter().all(|member| {
        room.member_project(people, member).is_some_and(|project| granted(people, member, project, u64::MAX))
    })
}

impl Sources {
    pub fn snapshot(&self) -> Option<Snapshot> {
        let people = self.people.inspect();
        (readable(&people) && people.revision() == self.revision).then_some(people)
    }

    fn room(&self, project: &ProjectId, id: &RoomId, people: &Snapshot) -> Option<RoomStore> {
        let home = Room::home_project();
        let path = |key| RoomStore::folder(&self.data, key).join(id.as_str()).with_extension("json");
        // The host prefers personal rooms. Never let a shadowing id redirect a Project result.
        if project != home && (project != &self.here || path(home).try_exists().ok()?) { return None }
        let file = path(project);
        if !file.symlink_metadata().ok()?.is_file() || !file.parent()?.symlink_metadata().ok()?.is_dir() { return None }
        let store = RoomStore::open(file).ok()?;
        let room = store.room();
        (&room.id == id && &room.project_id == project && accessible(room, people)).then_some(store)
    }

    pub fn room_current(&self, hit: &Hit, people: &Snapshot) -> bool {
        let Target::Room { id, .. } = &hit.target else { return false };
        self.room(&hit.project, id, people).is_some_and(|store| Self::same_turn(store.room(), hit))
    }

    fn same_turn(room: &Room, hit: &Hit) -> bool {
        let Target::Room { id, revision, turn, entry } = &hit.target else { return false };
        room.id == *id && room.project_id == hit.project && room.revision == *revision
            && room.history.search("").nth(*entry).is_some_and(|(_, row)| {
            row.turn_id == *turn && match &row.sender {
                Sender::Assistant(bot) => room.members.contains(bot),
                Sender::User => true,
            }
        })
    }

    pub fn note_current(&self, hit: &Hit, people: &Snapshot) -> bool {
        let Some(owner) = &hit.owner else { return false };
        if !granted(people, owner, &hit.project, u64::MAX) { return false }
        Self::same_note(&self.memory.inspect(), hit, people)
    }

    fn same_note(book: &Book, hit: &Hit, people: &Snapshot) -> bool {
        let Target::Memory { id, revision } = &hit.target else { return false };
        let Some(owner) = &hit.owner else { return false };
        !book.has_unread_rows() && book.of(owner, &hit.project).any(|note| {
            note.id.as_str() == id && note.revision == *revision && approved(people, note)
        })
    }

    pub fn task(&self, hit: &task_find::hit::Hit) -> Option<Operation> {
        let id = OperationId::parse(&hit.task)?;
        let gated = Gated::read_one(&self.people, &self.tasks, &Disk, &id).ok()?;
        let view = gated.views().into_iter().next()?;
        self.same_task(gated.people(), view.op, hit).then(|| view.op.clone())
    }

    fn same_task(&self, people: &Snapshot, task: &Operation, hit: &task_find::hit::Hit) -> bool {
        people.revision() == self.revision && task.id.as_str() == hit.task && task.phase.is_ended() && task.changed == hit.at
            && task.owner.as_str() == hit.owner.id && task.project.as_str() == hit.project.id
            && task.executor.agent == hit.executor.agent
            && people.get(&task.owner).and_then(|one| one.bound_folder(&task.project)).is_some_and(|p| p.root == hit.project.root)
            && task.host.is_empty() && task.caller.host.is_empty()
            && granted(people, &task.owner, &task.project, task.made)
    }
}

impl Request {
    #[cfg(test)]
    pub fn run(self) -> Option<Page> { self.run_in(None) }

    pub fn run_in(self, scope: Option<&AssistantId>) -> Option<Page> {
        if self.stopped() { return None }
        let people = self.sources.snapshot()?;
        let mut page = Page { partial: self.limited, ..Page::default() };
        let parsed = Words::parse(&self.words.join(" "))?;
        self.memory(scope, &people, &mut page);
        if self.stopped() { return None }
        if scope.is_none() {
            self.rooms(&people, &mut page);
            if self.stopped() { return None }
            let gated = Gated::of(people, self.sources.tasks.read(), &Disk);
            let found = engine::completed(&gated, self.index.as_deref(), parsed,
                &engine::Limits { rows: EACH, looked: 24_000 }, &self.stop,
                |op| granted(gated.people(), &op.owner, &op.project, op.made));
            page.partial |= found.more != 0 || found.stopped.is_some() || found.skipped.not_read != 0
                || found.skipped.not_kept != 0 || gated.unreadable().is_some();
            for hit in found.hits {
                let project = ProjectId::parse(&hit.project.id)?;
                page.hits.push(Hit {
                    project, name: hit.owner.name.clone(), snippet: hit.sentence.clone(),
                    owner: Some(AssistantId::parse(&hit.owner.id)?), target: Target::Task(Box::new(hit)),
                });
            }
            if self.sources.enabled { self.threads(scope, gated.people(), &mut page) }
        } else if self.sources.enabled {
            self.threads(scope, &people, &mut page);
        }
        if self.stopped() { return None }
        // Grants may have changed while another channel was being read.
        // Reopen each store once per page, even for a dozen matches in one Room.
        let now = self.sources.snapshot()?;
        let tasks = page.hits.iter().any(|row| matches!(row.target, Target::Task(_)))
            .then(|| Gated::read(&self.sources.people, &self.sources.tasks, &Disk));
        let views = tasks.as_ref().filter(|gate| gate.unreadable().is_none()).map(Gated::views).unwrap_or_default();
        let mut book = None;
        let mut room: Option<RoomStore> = None;
        page.hits.retain(|row| !self.stopped() && match &row.target {
            Target::Thread(place) => place.key.scope.allowed(&now) && place.key.scope.permits(&now, place.thread()) && place.unchanged(),
            Target::Memory { .. } => Sources::same_note(book.get_or_insert_with(|| self.sources.memory.inspect()), row, &now),
            Target::Task(hit) => views.iter().any(|view| self.sources.same_task(&now, view.op, hit)),
            Target::Room { id, .. } => {
                if room.as_ref().is_none_or(|store| store.room().id != *id || store.room().project_id != row.project) {
                    room = self.sources.room(&row.project, id, &now);
                }
                room.as_ref().is_some_and(|store| Sources::same_turn(store.room(), row))
            }
        });
        (!self.stopped()).then_some(page)
    }

    fn stopped(&self) -> bool { self.stop.load(Ordering::Acquire) }

    fn memory(&self, scope: Option<&AssistantId>, people: &Snapshot, page: &mut Page) {
        let book = self.sources.memory.inspect();
        if book.has_unread_rows() || book.found().forbids_writing().is_some() {
            page.partial = true;
            return;
        }
        for note in book.all().iter().rev() {
            if self.stopped() { return }
            if !super::in_scope(scope, &note.owner) || !approved(people, note) { continue }
            let Some(snippet) = saved::excerpt(&note.text, &self.words) else { continue };
            if page.hits.len() == EACH { page.partial = true; break }
            let Some(one) = people.get(&note.owner) else { continue };
            page.hits.push(Hit {
                owner: Some(one.id.clone()), name: one.name.clone(), project: note.project.clone(), snippet,
                target: Target::Memory { id: note.id.as_str().to_owned(), revision: note.revision },
            });
        }
    }

    fn rooms(&self, people: &Snapshot, page: &mut Page) {
        let mut bytes = ROOM_BYTES;
        let mut files = FILES;
        let mut left = EACH;
        for project in [&self.sources.here, Room::home_project()] {
            if project != Room::home_project() && !people.active().any(|one| granted(people, &one.id, project, u64::MAX)) { continue }
            let dir = RoomStore::folder(&self.sources.data, project);
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                if self.stopped() { return }
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") { continue }
                let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(RoomId::parse) else { continue };
                let Ok(meta) = path.symlink_metadata() else { continue };
                if !meta.is_file() { continue }
                if files == 0 || bytes < meta.len() { page.partial = true; return }
                files -= 1;
                bytes -= meta.len();
                let Some(store) = self.sources.room(project, &id, people) else { continue };
                let room = store.room();
                // Empty needle enumerates all topics and lets cancellation interrupt long misses.
                for (entry, row) in room.history.search("") {
                    if self.stopped() { return }
                    if matches!(&row.sender, Sender::Assistant(bot) if !room.members.contains(bot)) { continue }
                    let Some(snippet) = saved::excerpt(&row.text, &self.words) else { continue };
                    if left == 0 { page.partial = true; return }
                    left -= 1;
                    page.hits.push(Hit {
                        owner: None, name: room.title.clone(), project: project.clone(), snippet,
                        target: Target::Room { id: id.clone(), revision: room.revision, turn: row.turn_id.clone(), entry },
                    });
                }
            }
        }
    }

    fn threads(&self, scope: Option<&AssistantId>, people: &Snapshot, page: &mut Page) {
        let start = Instant::now();
        let mut left = EACH;
        for key in &self.keys {
            if !super::in_scope(scope, &key.scope.assistant) { continue }
            if self.stopped() { return }
            if left == 0 || start.elapsed() > Duration::from_secs(3) { page.partial = true; break }
            let Some(one) = people.get(&key.scope.assistant) else { continue };
            let job = saved::Job { key: key.clone(), store: self.sources.people.clone(), stop: self.stop.clone() };
            if !job.still_allowed() { continue }
            let answer = job.run_from(saved::Cursor::default());
            page.partial |= answer.next.is_some() || answer.missing || answer.hits.len() > left;
            for hit in answer.hits.into_iter().take(left) {
                let Some(place) = hit.target.saved else { continue };
                page.hits.push(Hit {
                    owner: Some(one.id.clone()), name: one.name.clone(), project: key.scope.project.clone(),
                    snippet: hit.snippet, target: Target::Thread(place),
                });
                left -= 1;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn scoped_memory_filters_before_the_limit_even_for_same_named_bots() {
    use crate::testkit::assistant_find::fixtures::World;
    let world = World::new("bot-scoped-memory");
    let a = world.folder("north/app");
    let b = world.folder("south/app");
    let first = world.of_project("River", &a);
    let other = world.of_project("River", &b);
    let people = world.people().read();
    let sources = Sources {
        people: world.people(), tasks: world.tasks(), memory: Memory::at(world.top.join("memory.json")),
        here: a.project.clone(), data: world.top.clone(), revision: people.revision(), enabled: false,
    };
    for (owner, project, count) in [(&first, &a.project, 1), (&other, &b.project, EACH + 1)] {
        let anchor = Anchor::check(&people, owner, project).unwrap();
        for i in 0..count {
            sources.memory.change(|book, now| book.save(&anchor, &format!("Harbour decision {i}"), None, now)).unwrap();
        }
    }
    let request = Request { sources, keys: Vec::new(), index: None, words: vec!["harbour".into()], stop: Default::default(), limited: false };
    let page = request.run_in(Some(&first)).unwrap();
    assert_eq!(page.hits.len(), 1);
    assert_eq!(page.hits[0].owner.as_ref(), Some(&first));
    assert!(matches!(page.hits[0].target, Target::Memory { .. }));
}

#[cfg(test)]
mod tests;
