use super::*;

use std::sync::atomic::{AtomicBool, Ordering};

static RUNNING: AtomicBool = AtomicBool::new(false);

// Shared by timer, activation and pane entry in every window. Cancellation
// releases the turn too. Preferences::replace arbitrates other processes.
pub(super) struct Turn(());

impl Turn {
    pub(super) fn begin() -> Option<Self> {
        if RUNNING.swap(true, Ordering::Acquire) { None } else { Some(Self(())) }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Release);
    }
}

impl Preferences {
    pub(super) fn preserve_scan(&mut self, old: &Self, project: &str) {
        if let Some(entries) = old.delays.get(project) {
            self.delays.insert(project.to_owned(), entries.clone());
        }
        if let Some(&scan) = old.scans.get(project) {
            self.scans.insert(project.to_owned(), scan);
        } else {
            self.scans.remove(project);
        }
    }
}

// One pass on restore and after each timer wake. No queued jobs survive a
// window. A competing settings write invalidates the entire pending commit.
pub(super) fn sweep(store: &crate::assistants::store::Store, source: &crate::assistant_memory::store::Memory, now: u64)
    -> Vec<(PathBuf, Preferences, Preferences, crate::assistants::id::AssistantId)>
{
    sweep_in(store, source, now, &crate::config::data_dir().join("assistant-review"))
}

pub(super) fn sweep_in(store: &crate::assistants::store::Store, source: &crate::assistant_memory::store::Memory, now: u64, directory: &Path)
    -> Vec<(PathBuf, Preferences, Preferences, crate::assistants::id::AssistantId)>
{
    let owners_stamp = store.stamp();
    let source_stamp = source.stamp();
    let snapshot = store.inspect();
    let memory = std::cell::OnceCell::new();
    let mut updates = Vec::new();
    let scopes = std::cell::OnceCell::new();
    for owner in snapshot.all() {
        if !owner.allows_background() {
            continue;
        }
        let path = directory.join(format!("{}.json", owner.id.as_str()));
        let Ok(prefs) = Preferences::read(&path) else { continue };
        let mut next = prefs.clone();
        for place in &owner.allowed {
            let project = place.project.as_str();
            if !prefs.setting(project).0 || next.scans.get(project) != prefs.scans.get(project) { continue }
            let Ok(at) = Anchor::check(&snapshot, &owner.id, &place.project) else { continue };
            let book = memory.get_or_init(|| source.inspect());
            if !readable(book) {
                return Vec::new();
            }
            // Index once. A change outside this scope cannot reset its clock.
            let groups = scopes.get_or_init(|| {
                let mut groups = std::collections::HashMap::new();
                for one in book.all() {
                    groups.entry((one.owner.as_str(), one.project.as_str())).or_insert_with(Vec::new).push(one);
                }
                groups
            });
            let notes = groups.get(&(owner.id.as_str(), project)).map(Vec::as_slice).unwrap_or_default();
            let version = daily::version(notes.iter().copied());
            if prefs.pending(project, now, version) {
                let rows = classify(notes.to_vec(), &at, &prefs, now, false);
                let offers = notes.iter().filter(|one| offered(one) && !prefs.asleep(one, now)).count();
                later::collect(&mut next.delays, project, now);
                next.scans.insert(project.to_owned(), (now, version, rows.iter().filter(|row| row.due).count() + offers));
            }
        }
        if next != prefs {
            updates.push((path, prefs, next, owner.id.clone()));
        }
    }
    if owners_stamp != store.stamp() || source_stamp != source.stamp() {
        return Vec::new();
    }
    updates
}
