//! Disclosure by stable assistant id survives assistant snapshots and title changes.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Changes {
    section: bool,
    open: BTreeSet<String>,
    all: BTreeSet<String>,
    order: BTreeSet<String>,
}

pub struct Branches {
    pub collapsed: bool,
    // A missing history file alone does not prove that an old Thread is blank.
    pub(super) fresh: std::cell::RefCell<BTreeMap<u32, String>>,
    pub(super) closing: Option<gpui_kit::Subscription>,
    pub(super) renaming: Option<super::thread_menu::Target>,
    pub(in crate::workspace) width: std::cell::Cell<f32>,
    pub(in crate::workspace) cover: std::cell::Cell<crate::workspace::sidebar::Cover>,
    pub(super) previews: std::cell::RefCell<BTreeMap<u32, (crate::chat::RowsMark, Option<String>)>>,
    pub(super) conflicts: std::cell::RefCell<Option<(u64, std::collections::HashSet<String>)>>,
    dirty: std::cell::RefCell<Changes>,
    // Pending pane numbers are local to this window. Only committed ids go to disk.
    history: std::cell::RefCell<BTreeMap<String, Vec<String>>>,
    pub queued: std::cell::Cell<bool>,
    pub lists: std::cell::RefCell<BTreeMap<String, ThreadList>>,
    pub scroll: super::ScrollHandle,
    pub revealed: std::cell::RefCell<Option<(String, usize)>>,
    pub drawn: std::cell::Cell<f32>,
    pub limit: std::cell::Cell<Option<f32>>,
    pub(super) room_faces: std::cell::RefCell<BTreeMap<std::path::PathBuf, (usize, Vec<super::AssistantId>)>>,
    workers_closed: BTreeSet<String>,
    pub(in crate::workspace) rooms: BTreeSet<String>,
    pub open: BTreeSet<String>,
    pub all: BTreeSet<String>,
}

impl Default for Branches {
    fn default() -> Self {
        #[cfg(not(test))]
        if let Ok(text) = std::fs::read_to_string(path()) {
            return Self::decode(&text, |id| crate::assistants::id::AssistantId::parse(id).is_some());
        }
        Self::decode("", |_| false)
    }
}

#[cfg(not(test))]
fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-disclosure.tsv")
}

impl Branches {
    fn decode(text: &str, valid: impl Fn(&str) -> bool) -> Self {
        let mut state = Self {
            fresh: Default::default(), closing: None, renaming: None, collapsed: false, width: Default::default(), cover: Default::default(),
            previews: Default::default(), conflicts: Default::default(),
            room_faces: Default::default(),
            workers_closed: Default::default(),
            rooms: Default::default(),
            dirty: Default::default(),
            history: Default::default(),
            queued: Default::default(),
            lists: Default::default(),
            scroll: Default::default(),
            revealed: Default::default(),
            drawn: Default::default(), limit: Default::default(), open: BTreeSet::new(), all: BTreeSet::new(),
        };
        for row in text.lines() {
            if row == "collapsed" { state.collapsed = true; continue }
            if let Some(rest) = row.strip_prefix("order\t") {
                if let Some((owner, ids)) = rest.split_once('\t').filter(|(owner, _)| valid(owner)) {
                    let keys: Vec<_> = ids.split('\t').collect();
                    if keys.iter().all(|key| crate::assistants::id::BindingId::parse(key).is_some()) && keys.iter().collect::<BTreeSet<_>>().len() == keys.len() {
                        let list = ThreadList {
                            order: keys.iter().enumerate().map(|(i, key)| (key.to_string(), i)).collect(),
                            ..Default::default()
                        };
                        state.lists.get_mut().insert(owner.into(), list);
                        state.history.get_mut().insert(owner.into(), keys.into_iter().map(str::to_owned).collect());
                    }
                }
                continue;
            }
            if let Some((kind, id)) = row.split_once('\t').filter(|(_, id)| valid(id)) {
                match kind {
                    "open" => { state.open.insert(id.into()); }
                    "all" => { state.all.insert(id.into()); }
                    _ => {}
                }
            }
        }
        state
    }

    fn encode(&self) -> String {
        let mut text = String::new();
        if self.collapsed { text.push_str("collapsed\n"); }
        for (kind, set) in [("open", &self.open), ("all", &self.all)] {
            for id in set {
                text.push_str(&format!("{kind}\t{id}\n"));
            }
        }
        for (owner, keys) in self.history.borrow().iter() {
            text.push_str(&format!("order\t{owner}\t{}\n", keys.join("\t")));
        }
        text
    }

    // Register the exact pane before the provider can reply, even when
    // this branch is off screen. Only a successful store write supplies an id.
    pub fn launched(&self, owner: &str, pane: u32) {
        let mut lists = self.lists.borrow_mut();
        let list = lists.entry(owner.to_owned()).or_default();
        let key = format!("pending-{pane}");
        if list.order.contains_key(&key) { return }
        for rank in list.order.values_mut() {
            *rank += 1;
        }
        list.order.insert(key, 0);
        list.pending_count += 1;
    }

    pub fn attached(&self, owner: &str, pane: u32, binding: &str) {
        self.fresh.borrow_mut().insert(pane, binding.to_owned());
        let mut lists = self.lists.borrow_mut();
        if let Some(list) = lists.get_mut(owner) {
            list.bind(pane, binding);
            self.remember(owner, list);
        }
    }

    pub fn remember(&self, owner: &str, list: &mut ThreadList) -> bool {
        if !std::mem::take(&mut list.changed) {
            return false;
        }
        let mut keys: Vec<_> = list.order.keys().filter(|key| crate::assistants::id::BindingId::parse(key).is_some()).cloned().collect();
        keys.sort_by_key(|key| list.rank(key));
        let mut history = self.history.borrow_mut();
        if keys.is_empty() || history.get(owner) == Some(&keys) {
            return false;
        }
        history.insert(owner.to_owned(), keys);
        self.dirty.borrow_mut().order.insert(owner.to_owned());
        self.queued.set(true);
        true
    }

    // A disclosure click can move the same selection across the viewport.
    // Invalidate only that branch, never a sibling the reader is browsing.
    fn invalidate_reveal(&mut self, owner: &str) {
        let target = self.revealed.get_mut();
        if target.as_ref().is_some_and(|(key, _)| {
            key == owner || key.strip_prefix(owner).is_some_and(|suffix| suffix.starts_with('-'))
        }) {
            *target = None;
        }
    }

    // A previous decision to hide conversation history must not hide a new worker.
    pub fn workers_open(&self, owner: &str) -> bool {
        !self.workers_closed.contains(owner)
    }

    pub fn toggle_workers(&mut self, owner: &str) {
        self.invalidate_reveal(owner);
        toggle(&mut self.workers_closed, owner);
    }

    pub fn toggle_section(&mut self) {
        self.collapsed = !self.collapsed;
        self.dirty.get_mut().section = true;
        self.scroll.set_offset(Default::default());
        self.revealed.take();
    }

    pub fn toggle_open(&mut self, owner: &str) {
        self.invalidate_reveal(owner);
        if let Some(list) = self.lists.get_mut().get_mut(owner) { list.exposed.clear(); }
        toggle(&mut self.open, owner);
        self.dirty.get_mut().open.insert(owner.to_owned());
    }

    pub fn toggle_all(&mut self, owner: &str) {
        self.invalidate_reveal(owner);
        if let Some(list) = self.lists.get_mut().get_mut(owner) { list.exposed.clear(); }
        toggle(&mut self.all, owner);
        self.dirty.get_mut().all.insert(owner.to_owned());
    }

    // Each window has its own view. A deferred order write must never replay
    // an old disclosure choice from before another window changed it.
    fn commit(&self, mut latest: Self, write: impl FnOnce(&str) -> std::io::Result<()>) -> std::io::Result<()> {
        let changes = self.dirty.borrow();
        if changes.section { latest.collapsed = self.collapsed; }
        for (owners, local, disk) in [
            (&changes.open, &self.open, &mut latest.open),
            (&changes.all, &self.all, &mut latest.all),
        ] {
            for id in owners {
                if local.contains(id) {
                    disk.insert(id.clone());
                } else {
                    disk.remove(id);
                }
            }
        }
        let history = self.history.borrow();
        for id in &changes.order {
            if let Some(keys) = history.get(id) {
                // Another window may have launched a sibling since this
                // snapshot. Keep its slots even if our store has not caught up.
                let disk = latest.history.get_mut().entry(id.clone()).or_default();
                // An older pending pane can finish after a younger sibling
                // has reached disk. Insert after its nearest known predecessor.
                let known: BTreeMap<_, _> = disk.iter().enumerate().map(|(i, key)| (key, i + 1)).collect();
                let mut additions = BTreeMap::<usize, Vec<String>>::new();
                let mut position = 0;
                for key in keys {
                    if let Some(&next) = known.get(key) {
                        position = next;
                    } else {
                        additions.entry(position).or_default().push(key.clone());
                    }
                }
                let mut merged = Vec::new();
                for (i, key) in disk.drain(..).enumerate() {
                    merged.extend(additions.remove(&i).unwrap_or_default());
                    merged.push(key);
                }
                merged.extend(additions.into_values().flatten());
                *disk = merged;
            }
        }
        write(&latest.encode())?;
        drop(changes);
        self.dirty.take();
        Ok(())
    }

    pub fn save(&self) -> std::io::Result<()> {
        #[cfg(not(test))]
        {
            let file = path();
            crate::atomic_file::make_private_folders(file.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
            let turn = crate::install::hold(&file);
            if turn.gave_up() {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            let text = match std::fs::read_to_string(&file) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(error),
            };
            let latest = Self::decode(&text, |id| crate::assistants::id::AssistantId::parse(id).is_some());
            self.commit(latest, |text| crate::atomic_file::write(&file, text.as_bytes(), crate::atomic_file::PRIVATE))?;
        }
        Ok(())
    }
}

/// A late reply or a pin can change the offset while the reader is elsewhere.
pub fn reveal_index(before: Option<&(String, usize)>, after: Option<&(String, usize)>) -> Option<usize> {
    let (key, offset) = after?;
    before.is_none_or(|(old, _)| old != key).then_some(*offset)
}

pub fn toggle(set: &mut BTreeSet<String>, key: &str) {
    if !set.remove(key) {
        set.insert(key.to_owned());
    }
}

pub const RECENT: usize = 3;

pub fn visible(count: usize, all: bool, selected: Option<usize>) -> Vec<usize> {
    let mut indices: Vec<_> = (0..if all { count } else { count.min(RECENT) }).collect();
    if let Some(index) = selected.filter(|&index| index >= indices.len() && index < count) {
        indices[RECENT - 1] = index;
    }
    indices
}

// A manually marked current pane stays unread until the reader leaves it.
// Its selected slot already keeps it visible.
pub fn next_unread(mut rows: impl Iterator<Item = (bool, bool)>) -> Option<usize> {
    rows.position(|(selected, unread)| unread && !selected)
}

/// Keep the current Thread and an actionable unread row in a folded list.
/// Preserve time order and leave overflow reachable for all other results.
pub fn recent_indices(count: usize, all: bool, selected: Option<usize>, unread: Option<usize>) -> Vec<usize> {
    let mut indices = visible(count, all, selected);
    if let Some(index) = unread.filter(|&index| index < count && !indices.contains(&index))
        && let Some(place) = indices.iter_mut().rev().find(|i| Some(**i) != selected)
    {
        *place = index;
        indices.sort_unstable();
    }
    indices
}

/// Visits change the store's resume order. Keep a separate order for each
/// assistant, including closed bindings while their history is unavailable.
#[derive(Default)]
pub struct ThreadList {
    order: BTreeMap<String, usize>,
    page: Vec<String>,
    exposed: BTreeSet<String>,
    pins: Vec<String>,
    changed: bool,
    pending_count: usize,
}

impl ThreadList {
    pub fn update(&mut self, mut saved: Vec<(u64, u64, String)>, pending: &[String]) {
        if self.pending_count == pending.len()
            && pending.iter().all(|key| self.order.contains_key(key))
            && saved.iter().all(|(_, _, key)| self.order.contains_key(key))
        {
            return;
        }
        self.pending_count = pending.len();
        self.changed = true;
        saved.sort_unstable_by(|a, b| b.cmp(a));
        let keys = pending.iter().chain(saved.iter().map(|(_, _, key)| key));
        let mut next: Vec<_> = keys.collect();
        // A partial snapshot must not turn a returning saved Thread into
        // a new launch. Keep only durable ids, never missing pending panes.
        let present: BTreeSet<_> = next.iter().copied().collect();
        next.extend(self.order.keys().filter(|key| {
            !present.contains(key) && crate::assistants::id::BindingId::parse(key).is_some()
        }));
        // New ids precede existing ones. Preserve the first observed order when
        // several providers finish starting in a different order.
        next.sort_by_key(|key| self.order.get(*key).copied());
        self.order = next.into_iter().cloned().enumerate().map(|(i, key)| (key, i)).collect();
    }

    pub fn bind(&mut self, pane: u32, key: &str) {
        let pending = format!("pending-{pane}");
        if let Some(rank) = self.order.remove(&pending) {
            self.pending_count -= 1;
            // A provider can return an already known session on retry.
            if self.order.contains_key(key) {
                for slot in self.order.values_mut() {
                    if *slot > rank {
                        *slot -= 1;
                    }
                }
                return;
            }
            self.changed = true;
            self.order.insert(key.to_owned(), rank);
            if let Some(slot) = self.page.iter_mut().find(|id| **id == pending) {
                *slot = key.to_owned();
            }
        }
    }

    /// Reading an old reply or leaving a selected draft must not remove
    /// a visible row until the reader changes disclosure.
    pub fn keep_visible(&mut self, key: &str, older: bool) -> bool {
        if older { return self.exposed.contains(key) }
        if !self.exposed.contains(key) { self.exposed.insert(key.to_owned()); }
        true
    }

    pub fn rank(&self, key: &str) -> usize {
        self.order.get(key).copied().unwrap_or(usize::MAX)
    }

    pub fn display_rank(&self, key: &str, pinned: bool) -> (bool, usize) {
        (!pinned, self.rank(key))
    }

    // A promoted unread row is sticky after reading, but a change to the
    // pinned prefix must recompute the compact page even if its first row stays.
    pub fn sync_pins(&mut self, pins: &[&str]) {
        if self.pins.iter().map(String::as_str).ne(pins.iter().copied()) {
            self.page.clear();
            self.pins = pins.iter().map(|key| (*key).to_owned()).collect();
        }
    }

    pub fn indices(&mut self, keys: &[&str], open: bool, all: bool, selected: Option<usize>, unread: Option<usize>) -> Vec<usize> {
        let rows = projection(keys.len(), open, all, selected, unread);
        if !open || all {
            self.page.clear();
            return rows;
        }
        // Reading a promoted row must not evict the row under the pointer.
        let previous: Vec<_> = keys.iter().enumerate().filter_map(|(i, key)|
            self.page.iter().any(|old| old == key).then_some(i)).collect();
        if previous.len() == rows.len() && previous.first() == Some(&0)
            && [selected, unread].into_iter().flatten().all(|i| previous.contains(&i))
        {
            return previous;
        }
        self.page = rows.iter().map(|&i| keys[i].to_owned()).collect();
        rows
    }
}

/// Measure the same stack the sidebar paints. Keep room for project navigation
/// even while a family is open or a long history is being browsed.
pub fn budget(available: f32, reserve: f32) -> f32 {
    let room = available.max(0.0);
    (room - reserve).min(room * 0.72).max(room * 0.5)
}

/// Keep the leading pinned or recent row while making room for the selection
/// and unread work. Project defaults are determined by the store.
pub fn projection(count: usize, open: bool, all: bool, selected: Option<usize>, unread: Option<usize>) -> Vec<usize> {
    if !open || count == 0 {
        return selected.filter(|&index| index < count).into_iter().collect();
    }
    recent_indices(count, all, selected, unread)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_sibling_commits_before_the_next_frame_and_the_older_reply() {
        let read = |text: &str| Branches::decode(text, |_| true);
        let [main, older, newer] = [91, 23, 55].map(|n| format!("bind-{n:032x}"));
        let mut disk = format!("order\twest\t{main}\n");
        let state = read(&disk);
        state.launched("west", 71);
        state.launched("west", 53);
        state.launched("west", 71);
        state.attached("east", 71, &older);
        assert!(!state.queued.get());
        let flush = |disk: &mut String| state.commit(read(disk), |text| {
            assert!(!text.contains("pending-"));
            *disk = text.to_owned();
            Ok(())
        }).unwrap();
        state.attached("west", 53, &newer);
        flush(&mut disk);
        state.attached("west", 71, &older);
        state.attached("west", 71, &main);
        assert!(state.commit(read(&disk), |_| Err(std::io::ErrorKind::WouldBlock.into())).is_err());
        flush(&mut disk);
        let recovered = read(&disk);
        assert_eq!(recovered.history.borrow()["west"], [newer, older, main]);
        assert!(!recovered.lists.borrow().contains_key("east"));
    }

    #[test]
    fn missing_siblings_and_stale_windows_survive_retry_and_restart() {
        let read = |text: &str| Branches::decode(text, |_| true);
        let [a, b, c, d] = [31, 82, 47, 126].map(|n| format!("bind-{n:032x}"));
        let mut disk = format!("order\tnorth\t{a}\t{b}\norder\tsouth\t{d}\n");
        let first = read(&disk);
        let stale = read(&disk);
        let update = |state: &Branches, ids: &[&String]| {
            let mut lists = state.lists.borrow_mut();
            let list = lists.get_mut("north").unwrap();
            list.update(ids.iter().map(|id| (0, 0, (*id).clone())).collect(), &[]);
            state.remember("north", list)
        };
        assert!(!update(&first, &[&b]));
        assert!(update(&first, &[&b, &c]));
        first.commit(read(&disk), |text| {
            disk = text.into();
            Ok(())
        }).unwrap();
        assert!(update(&stale, &[&a, &b, &d]));
        assert!(stale.commit(read(&disk), |_| Err(std::io::ErrorKind::WouldBlock.into())).is_err());
        stale.commit(read(&disk), |text| {
            disk = text.into();
            Ok(())
        }).unwrap();
        let recovered = read(&disk);
        assert!(!update(&recovered, &[&b, &a, &c, &d]));
        let lists = recovered.lists.borrow();
        let north = &lists["north"];
        assert!(north.rank(&a) < north.rank(&b));
        assert!(north.rank(&c) < north.rank(&a));
        assert_eq!(lists["south"].rank(&a), usize::MAX);
        assert_eq!(lists["south"].rank(&d), 0);
    }

    #[test]
    fn section_and_thread_disclosure_merge_across_windows() {
        let mut first = Branches::decode("", |_| true);
        let mut second = Branches::decode("", |_| true);
        first.toggle_section();
        second.toggle_open("bot");
        let mut text = String::new();
        second.commit(first, |saved| { text = saved.to_owned(); Ok(()) }).unwrap();
        let restored = Branches::decode(&text, |_| true);
        assert!(restored.collapsed && restored.open.contains("bot"));
    }

    #[test]
    fn concurrent_windows_merge_disclosure_and_retry_failed_writes() {
        let read = |text: &str| Branches::decode(text, |id| matches!(id, "east" | "west"));
        let mut disk = String::new();
        let mut east = read(&disk);
        let mut west = read(&disk);
        east.toggle_open("east");
        east.toggle_all("east");
        let save = |state: &Branches, disk: &mut String| {
            state.commit(read(disk), |text| {
                *disk = text.to_owned();
                Ok(())
            }).unwrap();
        };
        save(&east, &mut disk);
        west.toggle_open("west");
        let mut list = ThreadList::default();
        let key = "bind-3b01ea0aa328bc7462f123eae1728844";
        list.update(vec![(19, 7, key.into())], &["pending-42".into()]);
        assert!(west.remember("west", &mut list));
        assert!(west.commit(read(&disk), |_| Err(std::io::ErrorKind::PermissionDenied.into())).is_err());
        east.toggle_open("east");
        save(&east, &mut disk);
        save(&west, &mut disk);
        let mut restarted = read(&disk);
        assert_eq!(restarted.open, BTreeSet::from(["west".into()]));
        assert_eq!(restarted.all, BTreeSet::from(["east".into()]));
        assert_eq!(restarted.lists.borrow()["west"].rank(key), 0);
        assert!(!disk.contains("pending-"));
        restarted.toggle_open("west");
        save(&restarted, &mut disk);
        save(&west, &mut disk);
        assert!(read(&disk).open.is_empty());
    }

    #[test]
    fn only_a_change_of_focus_scrolls_the_stack() {
        let focused = ("a-thread".to_string(), 2);
        let shifted = (focused.0.clone(), 5);
        let other = ("b-thread".to_string(), 5);
        assert_eq!(reveal_index(None, Some(&focused)), Some(2));
        assert_eq!(reveal_index(Some(&focused), Some(&shifted)), None);
        assert_eq!(reveal_index(Some(&shifted), Some(&other)), Some(5));
        assert_eq!(reveal_index(Some(&other), None), None);
    }

    #[test]
    fn pin_archive_and_restart_keep_the_original_launch_slots() {
        let first = "bind-00000000000000000000000000000001";
        let second = "bind-00000000000000000000000000000002";
        let third = "bind-00000000000000000000000000000003";
        let state = Branches::decode("open\ta\nall\tb\norder\tb\tinvalid", |_| true);
        let mut list = ThreadList::default();
        list.update(vec![], &["pending-2".into(), "pending-1".into()]);
        list.bind(1, second);
        list.bind(2, first);
        let saved = vec![(3, 1, second.into()), (1, 1, first.into()), (2, 1, third.into())];
        list.update(saved.clone(), &[]);
        assert!(state.remember("a", &mut list));
        assert!(!state.remember("a", &mut list));
        let disk = state.encode();
        assert!(!disk.contains("pending-"));
        let restored = Branches::decode(&disk, |_| true);
        let mut lists = restored.lists.borrow_mut();
        assert!(!lists.contains_key("b"));
        let a = lists.get_mut("a").unwrap();
        a.update(saved, &[]);
        let mut rows = [second, first, third];
        rows.sort_by_key(|key| a.display_rank(key, *key == second));
        assert_eq!(rows, [second, third, first]);
        let archived: Vec<_> = rows.iter().copied().filter(|key| *key != second).collect();
        assert_eq!(archived, [third, first]);
        rows.sort_by_key(|key| a.display_rank(key, false));
        assert_eq!(rows, [third, first, second]);
        assert!(restored.open.contains("a") && !restored.open.contains("b") && restored.all.contains("b"));
    }

    #[test]
    fn visits_and_recovery_keep_same_second_sessions_in_place() {
        let mut list = ThreadList::default();
        let mut saved = vec![(3, 1, "b".into()), (3, 1, "a".into()), (3, 2, "c".into()), (2, 9, "d".into())];
        for _ in 0..8 {
            saved.rotate_left(1);
            list.update(saved.clone(), &[]);
            let mut shown = vec!["a", "c", "d", "b"];
            shown.sort_by_key(|key| list.rank(key));
            assert_eq!(shown, ["c", "b", "a", "d"]);
            shown.remove(1);
            assert_eq!(list.rank("b"), 1);
            let mut restarted = ThreadList::default();
            restarted.update(saved.clone(), &[]);
            assert_eq!(list.order, restarted.order);
        }
        saved.push((3, 1, "0".into()));
        list.update(saved, &[]);
        assert_eq!(list.rank("0"), 0);
        assert_eq!(list.rank("c"), 1);
    }

    #[test]
    fn out_of_order_replies_inherit_only_their_own_pending_slot() {
        let state = Branches::default();
        let mut lists = state.lists.borrow_mut();
        let a = lists.entry("a".into()).or_default();
        let mut saved = vec![(8, 2, "old".into())];
        a.update(saved.clone(), &[]);
        a.update(saved.clone(), &["pending-9".into(), "pending-7".into()]);
        lists.entry("b".into()).or_default().update(vec![(1, 1, "pending-7".into())], &[]);
        let a = lists.get_mut("a").unwrap();
        a.bind(99, "old");
        a.bind(7, "second");
        saved.push((9, 1, "second".into()));
        a.update(saved.clone(), &["pending-9".into()]);
        a.bind(9, "first");
        saved.push((9, 1, "first".into()));
        a.update(saved, &[]);
        assert_eq!(["first", "second", "old"].map(|key| a.rank(key)), [0, 1, 2]);
        assert_eq!(lists["b"].rank("pending-7"), 0);
        assert_eq!(lists["b"].rank("second"), usize::MAX);
    }

    #[test]
    fn failed_launch_can_disappear_or_recover_an_existing_session() {
        let mut list = ThreadList::default();
        let saved = vec![(3, 1, "new".into()), (1, 1, "paused".into())];
        list.update(saved.clone(), &[]);
        for retry in [false, true] {
            list.update(saved.clone(), &["pending-8".into()]);
            if retry {
                list.bind(8, "paused");
            }
            list.update(saved.clone(), &[]);
            assert_eq!(list.rank("pending-8"), usize::MAX);
            assert!(list.rank("new") < list.rank("paused"));
        }
    }

    #[test]
    fn worker_disclosure_is_independent_of_old_history_folds() {
        let mut state = Branches::decode("open\ta\nall\ta\n", |_| true);
        assert!(state.workers_open("a") && state.workers_open("b"));
        state.toggle_workers("a");
        assert!(!state.workers_open("a") && state.workers_open("b"));
        state.toggle_workers("a");
        assert!(state.workers_open("a"));
        assert!(state.open.contains("a") && state.all.contains("a"));
    }

    #[test]
    fn folding_retargets_only_the_selected_owner_and_survives_restart() {
        let mut state = Branches::default();
        let owner = "asst-abc";
        let target = (format!("{owner}-pending-17"), 18);
        state.toggle_open(owner);
        state.revealed.replace(Some(target.clone()));
        state.toggle_open("asst-ab");
        assert_eq!(state.revealed.borrow().as_ref(), Some(&target));
        state.toggle_open(owner);
        let folded = (target.0.clone(), 2);
        assert_eq!(reveal_index(state.revealed.borrow().as_ref(), Some(&folded)), Some(2));
        state.revealed.replace(Some(folded.clone()));
        assert_eq!(reveal_index(Some(&folded), Some(&target)), None);
        let restored = Branches::decode(&state.encode(), |_| true);
        assert!(!restored.open.contains(owner));
        assert_eq!(projection(21, false, false, Some(17), Some(9)), [17]);
    }

    #[test]
    fn pin_changes_refresh_a_sticky_page_with_the_same_leader() {
        let mut list = ThreadList::default();
        let keys = ["q", "r", "s", "t", "u"];
        list.sync_pins(&keys[..1]);
        list.indices(&keys, true, false, Some(3), Some(4));
        let changed = ["q", "s", "r", "t", "u"];
        list.sync_pins(&changed[..2]);
        assert_eq!(list.indices(&changed, true, false, Some(3), None), [0, 1, 3]);
        list.sync_pins(&keys[..1]);
        assert_eq!(list.indices(&keys, true, false, Some(3), None), [0, 1, 3]);
    }

    #[test]
    fn reading_a_promoted_thread_keeps_the_same_click_targets() {
        let mut list = ThreadList::default();
        let keys = ["a", "b", "c", "d", "e", "f"];
        let page = list.indices(&keys, true, false, Some(4), Some(5));
        assert_eq!(page, [0, 4, 5]);
        for selected in [5, 0, 4, 5] {
            assert_eq!(list.indices(&keys, true, false, Some(selected), None), page);
        }
        assert_eq!(list.indices(&keys, false, false, Some(4), Some(3)), [4]);
        assert_eq!(list.indices(&keys, true, true, Some(4), Some(3)), [0, 1, 2, 3, 4, 5]);
        assert_eq!(list.indices(&keys, true, false, Some(4), Some(3)), [0, 3, 4]);
    }

    #[test]
    fn workers_do_not_disclose_a_branch_or_displace_its_primary() {
        for count in 1..50 {
            for all in [true, false] {
                assert_eq!(projection(count, false, all, Some(count - 1), Some(0)), [count - 1]);
                assert!(projection(count, false, all, None, Some(0)).is_empty());
                let rows = projection(count, true, all, Some(count - 1), Some(count / 2));
                assert_eq!(rows.first(), Some(&0));
                assert!(rows.contains(&(count - 1)) && rows.contains(&(count / 2)));
                assert_eq!(rows.len(), if all { count } else { count.min(RECENT) });
            }
        }
        assert!(projection(0, true, true, Some(99), None).is_empty());
    }

    #[test]
    fn updating_one_history_does_not_change_another_owners_choice() {
        let mut state = Branches::decode("open\ta\nall\ta\nopen\tb\nall\tbad", |id| matches!(id, "a" | "b"));
        let project = |state: &Branches, id: &str, count| {
            projection(count, state.open.contains(id), state.all.contains(id), None, Some(7))
        };
        let other = project(&state, "b", 9);
        for count in [0, 8, 1, 21, 0, 3] {
            toggle(&mut state.open, "a");
            state = Branches::decode(&state.encode(), |id| matches!(id, "a" | "b"));
            assert_eq!(project(&state, "b", 9), other);
            assert_eq!(project(&state, "a", count).len(), if state.open.contains("a") { count } else { 0 });
        }
    }

    #[test]
    fn resizing_returns_space_to_both_lists() {
        assert_eq!(budget(-10.0, 100.0), 0.0);
        for size in 1..2000 {
            let room = size as f32;
            assert!(budget(room, 100.0) > 0.0 && budget(room, 100.0) < room);
            assert!(budget(room, 100.0) <= budget(room + 1.0, 100.0));
        }
    }

    #[test]
    fn marking_the_current_pane_does_not_hide_other_activity() {
        let mut activity = vec![(false, false); RECENT + 4];
        let other = activity.len() - 1;
        activity[0] = (true, true);
        activity[other].1 = true;
        let next = |rows: &[(bool, bool)]| next_unread(rows.iter().copied());
        let rows = projection(activity.len(), true, false, Some(0), next(&activity));
        assert!(rows.contains(&0) && rows.contains(&other));
        activity[other].1 = false;
        assert_eq!(next(&activity), None);
        activity[0].0 = false;
        assert_eq!(next(&activity), Some(0));
    }

    #[test]
    fn unread_and_current_survive_recency_changes_together() {
        for selected in 0..10 {
            for unread in 0..10 {
                let rows = recent_indices(10, false, Some(selected), Some(unread));
                assert!(rows.contains(&selected) && rows.contains(&unread));
                assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
                assert_eq!(rows.len(), RECENT);
            }
        }
        assert_eq!(recent_indices(1, false, Some(4), Some(7)), vec![0]);
    }

    #[test]
    fn restart_preserves_collapsed_overflow_and_ignores_invalid_ids() {
        let state = Branches::decode("open\ta\nall\tb\nopen\tbad\nunknown\tb", |id| matches!(id, "a" | "b"));
        let restored = Branches::decode(&state.encode(), |_| true);
        assert_eq!(restored.open, BTreeSet::from(["a".into()]));
        assert_eq!(restored.all, BTreeSet::from(["b".into()]));
    }

    #[test]
    fn folding_one_keeps_other_branches_and_overflow_choices() {
        let mut state = Branches::default();
        toggle(&mut state.open, "a");
        toggle(&mut state.open, "b");
        toggle(&mut state.all, "a");
        toggle(&mut state.open, "a");
        assert!(state.open.contains("b") && !state.open.contains("a"));
        toggle(&mut state.open, "a");
        assert!(state.all.contains("a"));
    }

    #[test]
    fn recent_keeps_selection_once_and_handles_removed_threads() {
        for count in 0..20 {
            for selected in 0..22 {
                let rows = visible(count, false, Some(selected));
                assert_eq!(rows.len(), count.min(RECENT));
                assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
                assert_eq!(rows.contains(&selected), selected < count);
                assert_eq!(visible(count, true, Some(selected)), (0..count).collect::<Vec<_>>());
            }
        }
    }
}
