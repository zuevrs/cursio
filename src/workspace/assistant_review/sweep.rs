use super::*;

// One pass on restore and after each timer wake. No queued jobs survive a
// window. A competing settings write invalidates the entire pending commit.
pub(super) fn sweep(store: &crate::assistants::store::Store, source: &crate::assistant_memory::store::Memory, now: u64)
    -> Vec<(PathBuf, Preferences, Preferences)>
{
    sweep_in(store, source, now, &crate::config::data_dir().join("assistant-review"))
}

pub(super) fn sweep_in(store: &crate::assistants::store::Store, source: &crate::assistant_memory::store::Memory, now: u64, directory: &Path)
    -> Vec<(PathBuf, Preferences, Preferences)>
{
    let owners_stamp = store.stamp();
    let source_stamp = source.stamp();
    let snapshot = store.inspect();
    let memory = std::cell::OnceCell::new();
    let mut updates = Vec::new();
    let scopes = std::cell::OnceCell::new();
    for owner in snapshot.all() {
        if !owner.is_active() || owner.other.get("paused").is_some_and(|flag| flag.as_bool() != Some(false)) {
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
            if !matches!(book.found(), crate::assistant_memory::file::Found::Read | crate::assistant_memory::file::Found::Nothing) {
                return Vec::new();
            }
            if prefs.pending(project, now, book.revision()) {
                // Build the index only on a due pass. Each lookup borrows only its own scope.
                let groups = scopes.get_or_init(|| {
                    let mut groups = std::collections::HashMap::new();
                    for one in book.all() {
                        groups.entry((one.owner.as_str(), one.project.as_str())).or_insert_with(Vec::new).push(one);
                    }
                    groups
                });
                let notes = groups.get(&(owner.id.as_str(), project)).cloned().unwrap_or_default();
                next.record(&at, book, now, &classify(notes, &at, &prefs, now, false));
            }
        }
        if next != prefs {
            updates.push((path, prefs, next));
        }
    }
    if owners_stamp != store.stamp() || source_stamp != source.stamp() {
        return Vec::new();
    }
    updates
}
