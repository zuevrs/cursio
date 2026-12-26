//! Only the worker resolves a session or opens a transcript. Recheck the grant and account before returning text.
use super::{Hit, Search, Target, matches};
use crate::assistant_find::access::{Disk, Ground};
use crate::assistants::{agent::Part, binding::{Ended, Identity}, id::{AssistantId, ProjectId}, snapshot::Snapshot, store::Store};
use crate::session_index::{self, Words};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{SystemTime, UNIX_EPOCH};

const THREADS: usize = 32;
const MAX_FILE: u64 = 16 * 1024 * 1024;
const TOTAL: u64 = 48 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub assistant: AssistantId,
    pub project: ProjectId,
    pub who: Identity,
    pub revision: u64,
    pub root: PathBuf,
    pub current: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thread {
    pub binding: String,
    pub session: String,
    pub pane: crate::layout::PaneId,
    pub file: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub scope: Scope,
    pub threads: Vec<Thread>,
    pub words: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub key: Arc<Key>,
    thread: Thread,
    pub file: PathBuf,
    seen: (u64, SystemTime),
    position: matches::Position,
    fingerprint: u64,
}

#[derive(Default)]
pub(crate) struct Answer {
    pub hits: Vec<Hit>,
    pub missing: bool,
    pub next: Option<usize>,
}

impl Answer {
    pub fn unavailable() -> Self {
        Self { missing: true, ..Self::default() }
    }
}

pub(crate) struct Request {
    pub hits: Vec<Hit>,
    pub job: Job,
}

pub(crate) struct Job {
    pub store: Store,
    pub key: Arc<Key>,
    pub stop: Arc<AtomicBool>,
}

impl Scope {
    pub fn permits(&self, snapshot: &Snapshot, thread: &Thread) -> bool {
        if !crate::assistants::opening::readable(snapshot) || snapshot.revision() != self.revision || !self.who.host.is_empty() || !crate::sessions::valid_session_id(&thread.session) {
            return false;
        }
        let Some(one) = snapshot.get(&self.assistant).filter(|one| one.is_active()) else { return false };
        if !one.allowed.iter().any(|place| place.project == self.project && self.root == std::path::Path::new(&place.root))
            || one.seat_for(Part::Talks).agent != self.who.agent {
            return false;
        }
        // Include ended ties in the ambiguity check. Resuming by native id alone cannot distinguish them.
        let mut owners = snapshot.all().iter().flat_map(|one| one.bindings.iter().map(move |tie| (one, tie)))
            .filter(|(_, tie)| tie.conversation.as_deref() == Some(thread.session.as_str()));
        let Some((owner, tie)) = owners.next() else { return false };
        owners.next().is_none() && owner.id == self.assistant && tie.id.as_str() == thread.binding
            && matches!(tie.part, Part::Talks) && tie.project == self.project && tie.who == self.who
            && tie.retired.is_none_or(|end| matches!(end.why, Ended::Closed))
    }

    fn allowed(&self, snapshot: &Snapshot) -> bool {
        let Some(one) = snapshot.get(&self.assistant) else { return false };
        let who = &self.who;
        crate::assistants::opening::readable(snapshot) && snapshot.revision() == self.revision && one.is_active() && who.host.is_empty()
            && one.check_use(&who.host, &self.root).is_ok_and(|place| place.project == self.project)
            && Disk.account(&who.host, &who.agent, &self.root).as_ref() == Some(&who.account)
    }
}

fn stamp(file: &std::path::Path) -> Option<(u64, SystemTime)> {
    let meta = file.symlink_metadata().ok()?;
    (meta.is_file() && (1..=MAX_FILE).contains(&meta.len())).then_some((meta.len(), meta.modified().ok()?))
}

impl Place {
    pub(crate) fn unchanged(&self) -> bool {
        stamp(&self.file) == Some(self.seen)
    }
}

impl Job {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn still_allowed(&self) -> bool {
        !self.stopped() && self.key.scope.allowed(&self.store.read())
    }

    #[cfg(test)]
    pub fn run(&self) -> Answer {
        self.run_from(0)
    }

    pub fn run_from(&self, start: usize) -> Answer {
        let mut answer = Answer::default();
        if self.stopped() || Search::new(&self.key.words).done() || Words::parse(&self.key.words.join(" ")).is_none() {
            return answer;
        }
        let snapshot = self.store.read();
        if !self.key.scope.allowed(&snapshot) {
            return Answer::unavailable();
        }
        let mut bytes = TOTAL;
        let started = std::time::Instant::now();
        for (index, thread) in self.key.threads.iter().enumerate().skip(start) {
            if self.stopped() {
                return Answer::unavailable();
            }
            if index - start >= THREADS || answer.hits.len() >= super::MAX_HITS || bytes < MAX_FILE
                || (index > start && started.elapsed() > std::time::Duration::from_secs(3)) {
                answer.next = Some(index);
                break;
            }
            if let Some(record) = self.read(&snapshot, thread, &mut bytes) {
                // Keep all of this Thread's bounded preview together on one page.
                let mut batch = Vec::new();
                self.collect(thread, &record, &mut batch);
                if answer.hits.len() + batch.len() > super::MAX_HITS {
                    answer.next = Some(index);
                    break;
                }
                answer.hits.extend(batch);
            } else {
                answer.missing = true;
            }
        }
        if self.still_allowed() { answer } else { Answer::unavailable() }
    }

    fn read(&self, snapshot: &Snapshot, thread: &Thread, bytes: &mut u64) -> Option<session_index::Record> {
        let scope = &self.key.scope;
        if !scope.permits(snapshot, thread) {
            return None;
        }
        let who = &scope.who;
        let product = crate::sessions::Product::try_from(crate::vendors::by_key(&who.agent)?).ok()?;
        product.resume_as_chat(&thread.session)?;
        let kept = Disk.kept(&who.host, &who.agent, &who.account)?;
        // A cached path may now name another conversation in the same account.
        let past = crate::sessions::past_here(product, &scope.root, &thread.session)?;
        let file = past.file?;
        if past.product != product || past.id != thread.session || past.cwd != scope.root
            || thread.file.as_ref().is_some_and(|cached| cached != &file) {
            return None;
        }
        if self.stopped() || !self.key.scope.allowed(snapshot) || !kept.holds(&file) || !kept.holds(&file.canonicalize().ok()?) {
            return None;
        }
        let seen = stamp(&file)?;
        if !matches::charge(bytes, seen.0, MAX_FILE) {
            return None;
        }
        let messages = session_index::read_messages(product, &file)?;
        if self.stopped() || stamp(&file)? != seen {
            return None;
        }
        let at = seen.1.duration_since(UNIX_EPOCH).ok()?;
        Some(session_index::Record {
            product, file, messages, id: thread.session.clone(), cwd: scope.root.to_str()?.to_owned(),
            title: thread.session.clone(), at: at.as_secs(), len: seen.0, stamp: at.as_nanos() as u64,
        })
    }

    pub(crate) fn collect(&self, thread: &Thread, record: &session_index::Record, hits: &mut Vec<Hit>) {
        if self.stopped() || Search::new(&self.key.words).done() || hits.len() >= super::MAX_HITS {
            return;
        }
        let Some(words) = Words::parse(&self.key.words.join(" ")) else { return };
        if record.id != thread.session || !self.key.threads.contains(thread) {
            return;
        }
        let visible = |row: usize| {
            let said = &record.messages[row];
            if matches!(said.who, session_index::Who::You) {
                super::visible_user(&said.text)
            } else {
                &said.text
            }
        };
        // Replay counts every matching row, including those outside the preview window.
        let first = record.messages.len().saturating_sub(super::MAX_ROWS);
        let rows = record.messages.iter().enumerate().take_while(|_| !self.stopped()).filter_map(|(row, said)| {
            if !words.say(&said.text) {
                return None;
            }
            let wanted = row >= first && matches::match_at(&crate::fold::lower(visible(row)), &self.key.words).is_some();
            Some((row, session_index::anchor_of(&said.text), wanted))
        });
        for position in matches::newest(rows, super::MAX_HITS - hits.len()) {
            if self.stopped() {
                return;
            }
            let text = visible(position.row);
            let folded = crate::fold::lower(text);
            let Some(at) = folded.find(&self.key.words[0]) else { continue };
            let snippet = super::snippet(text, &folded, at, &self.key.words[0]);
            let saved = Place {
                key: self.key.clone(), thread: thread.clone(), file: record.file.clone(),
                seen: (record.len, UNIX_EPOCH + std::time::Duration::from_nanos(record.stamp)),
                fingerprint: fingerprint(&record.messages[position.row].text), position,
            };
            hits.push(Hit {
                from_user: matches!(record.messages[saved.position.row].who, session_index::Who::You),
                snippet,
                target: Target { pane: thread.pane, binding: thread.binding.clone(), row: saved.position.row, mark: None, saved: Some(Box::new(saved)) },
            });
        }
    }

    pub fn open(&self, place: &Place) -> Option<session_index::Hit> {
        if !matches::same_read(&self.key, &place.key) || self.stopped() {
            return None;
        }
        let snapshot = self.store.read();
        // A late hit belongs to the exact binding and pane that were
        // searched. Never substitute the first row with a matching native id.
        let thread = &place.thread;
        if self.stopped() || !self.key.scope.allowed(&snapshot) || stamp(&place.file)? != place.seen {
            return None;
        }
        let mut bytes = TOTAL;
        let record = self.read(&snapshot, thread, &mut bytes)?;
        let pos = &place.position;
        let text = &record.messages.get(pos.row)?.text;
        let words = Words::parse(&self.key.words.join(" "))?;
        let same = record.messages[..pos.row].iter().filter(|said| session_index::anchor_of(&said.text) == pos.anchor
            && words.say(&said.text)).count();
        if same != pos.occurrence || session_index::anchor_of(text) != pos.anchor {
            return None;
        }
        if record.file != place.file || stamp(&record.file)? != place.seen || fingerprint(text) != place.fingerprint || !words.say(text)
            || !self.key.scope.allowed(&self.store.read()) || self.stopped() {
            return None;
        }
        Some(session_index::Hit::new(&record, pos.row, pos.nth, String::new(), Vec::new(), words))
    }
}

fn fingerprint(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hash);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::assistant_find::fixtures::{World, thread};
    use crate::session_index::Who;

    #[test]
    fn saved_matches_keep_the_replay_index_and_reject_another_binding() {
        let world = World::new("history-evidence");
        let project = world.folder("app");
        let scope = Scope {
            assistant: world.personal("Ada", &[&project]), project: project.project.clone(), root: project.root().into(),
            who: Identity { host: String::new(), agent: "codex".into(), account: "work".into() },
            revision: world.people().read().revision(), current: None,
        };
        let source = Thread { binding: "first".into(), session: "saved-1".into(), pane: 1, file: None };
        let key = Key { scope, threads: vec![source.clone()], words: vec!["маяк".into(), "север".into()] };
        let job = Job { key: key.into(), store: world.people(), stop: Default::default() };
        let long = format!("{} МАЯК Север", "я ".repeat(11_900));
        let mut rows = vec![(Who::Agent, "маяк север")];
        rows.resize(super::super::MAX_ROWS + 1, (Who::Agent, "юг"));
        rows.push((Who::Agent, "маяк"));
        rows.push((Who::Agent, "север"));
        rows.push((Who::Agent, &long));
        let record = thread(crate::sessions::Product::Codex, &source.session, &rows);
        let mut hits = Vec::new();
        let mut other = source.clone();
        other.binding = "second".into();
        job.collect(&other, &record, &mut hits);
        assert!(hits.is_empty());
        let foreign = thread(crate::sessions::Product::Codex, "saved-2", &rows);
        job.collect(&source, &foreign, &mut hits);
        assert!(hits.is_empty());
        job.collect(&source, &record, &mut hits);
        assert_eq!(hits.len(), 1);
        assert!(!hits[0].from_user);
        let place = hits[0].target.saved.as_ref().unwrap();
        assert_eq!(place.thread, source);
        assert_ne!(place.thread, other);
        assert_eq!((place.position.row, place.position.nth), (rows.len() - 1, 1));
        assert!(hits[0].snippet.contains("МАЯК"));
        let repeated = Job { key: Arc::new((*job.key).clone()), store: world.people(), stop: Default::default() };
        assert!(repeated.open(place).is_none());
    }
}
