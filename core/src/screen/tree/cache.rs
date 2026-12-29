use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize)]
pub(super) struct Entry {
    pub snapshot: TreeSnapshot,
    scene: Option<scene::Scene>,
    saved: u64,
    high: usize,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

impl Entry {
    pub fn fresh(&self, current: Option<&scene::Scene>, time: u64) -> bool {
        time.checked_sub(self.saved).is_some_and(|age| age < 120) && self.scene.as_ref() == current
    }

    pub fn new(snapshot: &TreeSnapshot) -> Result<Self, String> {
        let high = snapshot.refs.iter().map(|r| r.index).max().unwrap_or_default();
        let mut entry = Self { snapshot: snapshot.clone(), scene: None, saved: now(), high };
        #[cfg(target_os = "macos")]
        if let Some(read) = READ.take() {
            if read.scene.id != snapshot.window_id || read.scene.pid != snapshot.pid
                || scene::Scene::observe(snapshot.window_id).as_ref() != Some(&read.scene)
            {
                return Err("The window changed during the tree read".into());
            }
            entry.scene = Some(read.scene);
            entry.high = high.max(read.high);
        }
        Ok(entry)
    }

    pub fn current(&self) -> bool {
        #[cfg(target_os = "macos")]
        if let Some(scene) = &self.scene {
            return self.fresh(scene::Scene::observe(scene.id).as_ref(), now());
        }
        self.fresh(None, now())
    }
}

// Only the CLI reads and writes numbered trees. The attended protocol uses
// dense frame-local numbers and must never consult another session's file.
#[cfg(target_os = "macos")]
struct Read {
    scene: scene::Scene,
    high: usize,
}

#[cfg(target_os = "macos")]
thread_local! {
    static READ: std::cell::Cell<Option<Read>> = const { std::cell::Cell::new(None) };
}

#[cfg(target_os = "macos")]
pub(super) fn began(scene: scene::Scene) {
    READ.set(Some(Read { scene, high: 0 }));
}

#[cfg(target_os = "macos")]
pub(super) fn refresh(window: &Window, refs: &mut [TreeRef], outline: &mut String) {
    let Some(mut read) = READ.take() else { return };
    if !read.scene.matches(window) { return }
    if let Some(old) = stored_entry(Some(window.id)) {
        read.high = old.high;
        let prior = if old.fresh(Some(&read.scene), now()) && old.snapshot.pid == window.pid
            && old.snapshot.app == window.app && old.snapshot.title == window.title {
            old.snapshot.refs.as_slice()
        } else { &[] };
        renumber(prior, &mut read.high, refs, outline);
    }
    READ.set(Some(read));
}

#[cfg(target_os = "macos")]
pub(super) fn verify(snapshot: &TreeSnapshot, window: &Window) -> bool {
    let Some(read) = READ.take() else { return true };
    read.scene.matches(window) && stored_entry(Some(window.id)).is_some_and(|entry| {
        entry.snapshot == *snapshot && entry.fresh(Some(&read.scene), now())
    })
}

#[cfg(target_os = "macos")]
fn stored_entry(id: Option<u32>) -> Option<Entry> {
    let text = std::fs::read_to_string(tree_state_path()).ok()?;
    let stored: StoredTrees = serde_json::from_str(&text).ok()?;
    let wanted = id.or(stored.last_window_id)?;
    stored.snapshots.into_iter().find(|entry| entry.snapshot.window_id == wanted)
}

pub(super) fn load(id: Option<u32>) -> Option<TreeSnapshot> {
    let text = std::fs::read_to_string(tree_state_path()).ok()?;
    let mut stored: StoredTrees = serde_json::from_str(&text).ok()?;
    let wanted = id.or(stored.last_window_id)?;
    let entry = stored.snapshots.iter_mut().find(|e| e.snapshot.window_id == wanted)?;
    if entry.current() { return Some(entry.snapshot.clone()) }
    // A window that returns to the same place after a failed lookup must
    // not revive retired references. Preserve the numbering high-water mark.
    if entry.saved != 0 {
        entry.saved = 0;
        entry.snapshot.refs.clear();
        if std::fs::read_to_string(tree_state_path()).ok().as_ref() == Some(&text) {
            let _ = write_trees(&stored);
        }
    }
    None
}

/// Reuse only unambiguous semantic matches. A duplicate or unnamed control
/// also needs the same path and geometry. Retired numbers stay retired.
#[cfg(any(any(test, test_support), target_os = "macos"))]
fn renumber(old: &[TreeRef], high: &mut usize, refs: &mut [TreeRef], outline: &mut String) {
    let same = |a: &TreeRef, b: &TreeRef| a.role == b.role && a.label == b.label && a.can_press == b.can_press;
    let mut rendered = String::with_capacity(outline.len());
    let mut lines = outline.split_inclusive('\n');
    for i in 0..refs.len() {
        let current = &refs[i];
        let unique = !current.label.is_empty() && refs.iter().filter(|r| same(current, r)).count() == 1
            && old.iter().filter(|r| same(current, r)).count() == 1;
        let matched = old.iter().find(|r| same(current, r) && (unique || (r.path == current.path && r.frame == current.frame)));
        let index = matched.map_or_else(|| {
            *high = high.saturating_add(1);
            *high
        }, |r| r.index);
        refs[i].index = index;
        if let Some((indent, rest)) = lines.next().and_then(|line| line.split_once(']')) {
            let padding = &indent[..indent.len() - indent.trim_start().len()];
            rendered.push_str(&format!("{padding}[{index}]{rest}"));
        }
    }
    rendered.extend(lines);
    *outline = rendered;
}

#[cfg(test)]
mod tests;
