//! Local presentation only. The file contains opaque assistant IDs, numbers and their display names.
//! A destination is checked against the snapshot that supplied the menu.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Groups(BTreeMap<String, u64>, BTreeMap<u64, String>, BTreeMap<u64, u64>, BTreeSet<u64>);

#[derive(Clone, Copy)]
pub(super) enum Target {
    New,
    Existing(u64),
    Child(u64),
    Up,
    Remove,
}

const CLOSED: &str = "closed";

impl Groups {
    pub(super) fn same_layout(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 == other.1 && self.2 == other.2
    }

    // Undo placement while preserving subsequent disclosure changes on surviving groups.
    pub(super) fn copy_folds(&mut self, before: &Self, after: &Self) {
        let live = self.occupied();
        for n in before.3.symmetric_difference(&after.3) {
            if live.contains(n) {
                if after.folded(*n) {
                    self.3.insert(*n);
                } else {
                    self.3.remove(n);
                }
            }
        }
    }

    pub(super) fn folded(&self, n: u64) -> bool {
        self.3.contains(&n)
    }

    pub(super) fn closed(&self, mut n: u64) -> bool {
        loop {
            if self.folded(n) {
                return true;
            }
            let Some(parent) = self.parent(n) else { return false };
            n = parent;
        }
    }

    pub(super) fn toggle(&mut self, n: u64) -> bool {
        if !self.occupied().contains(&n) {
            return false;
        }
        // A pinned member can expose a header inside a collapsed ancestor.
        // Opening that header must also make its children reachable.
        if self.closed(n) {
            let mut cursor = Some(n);
            while let Some(number) = cursor {
                self.3.remove(&number);
                cursor = self.parent(number);
            }
        } else {
            self.3.insert(n);
        }
        true
    }

    pub(super) fn group(&self, id: &str) -> Option<u64> {
        self.0.get(id).copied()
    }

    pub(super) fn apply(&mut self, picked: &BTreeSet<String>, active: &BTreeSet<String>, target: Target) -> bool {
        if picked.is_empty() || !picked.is_subset(active) {
            return false;
        }
        let visible = self.visible(active);
        let destination = match target {
            Target::New | Target::Child(_) => {
                let Some(next) = self
                    .0
                    .values()
                    .chain(self.2.values())
                    .max()
                    .copied()
                    .unwrap_or(0)
                    .checked_add(1)
                else {
                    return false;
                };
                if let Target::Child(parent) = target {
                    if !visible.contains(&parent) {
                        return false;
                    }
                    self.2.insert(next, parent);
                }
                Some(next)
            }
            Target::Existing(group) if visible.contains(&group) => Some(group),
            Target::Existing(_) => return false,
            Target::Remove | Target::Up => None,
        };
        for id in picked {
            let to = if matches!(target, Target::Up) {
                self.group(id).map(|n| self.parent(n).unwrap_or(n))
            } else {
                destination
            };
            if let Some(number) = to {
                self.0.insert(id.clone(), number);
            } else {
                self.0.remove(id);
            }
        }
        self.prune();
        true
    }

    pub(super) fn parent(&self, n: u64) -> Option<u64> {
        self.2.get(&n).copied()
    }

    fn extend_path(&self, mut n: u64, seen: &mut BTreeSet<u64>) {
        while seen.insert(n) {
            let Some(parent) = self.parent(n) else { break };
            n = parent;
        }
    }

    pub(super) fn visible(&self, active: &BTreeSet<String>) -> BTreeSet<u64> {
        let mut seen = BTreeSet::new();
        for id in active {
            if let Some(n) = self.group(id) {
                self.extend_path(n, &mut seen);
            }
        }
        seen
    }

    fn occupied(&self) -> BTreeSet<u64> {
        let mut seen = BTreeSet::new();
        for &n in self.0.values() {
            self.extend_path(n, &mut seen);
        }
        seen
    }

    fn prune(&mut self) {
        let live = self.occupied();
        self.3.retain(|n| live.contains(n));
        self.1.retain(|n, _| live.contains(n));
        self.2.retain(|n, _| live.contains(n));
    }

    pub(super) fn title(&self, n: u64, default: &str) -> String {
        self.name(n)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{default} {n}"))
    }

    pub(super) fn path(&self, mut n: u64, default: &str) -> String {
        let mut parts = vec![self.title(n, default)];
        while let Some(parent) = self.parent(n) {
            n = parent;
            parts.push(self.title(n, default));
        }
        parts.reverse();
        parts.join(" › ")
    }

    fn unique(&self, n: u64, parent: Option<u64>, name: &str, default: &str) -> bool {
        let key = name.to_lowercase();
        !self
            .occupied()
            .into_iter()
            .any(|other| other != n && self.parent(other) == parent && self.title(other, default).to_lowercase() == key)
    }

    pub(super) fn move_branch(&mut self, n: u64, to: Option<u64>, active: &BTreeSet<String>, default: &str) -> bool {
        let visible = self.visible(active);
        if !visible.contains(&n) || to == self.parent(n) || to.is_some_and(|p| !visible.contains(&p)) {
            return false;
        }
        let mut cursor = to;
        while let Some(p) = cursor {
            if p == n {
                return false;
            }
            cursor = self.parent(p);
        }
        if !self.unique(n, to, &self.title(n, default), default) {
            return false;
        }
        if let Some(parent) = to {
            self.2.insert(n, parent);
        } else {
            self.2.remove(&n);
        }
        self.prune();
        true
    }

    pub(super) fn dissolve(&mut self, n: u64, active: &BTreeSet<String>, default: &str) -> bool {
        if !self.visible(active).contains(&n) {
            return false;
        }
        let parent = self.parent(n);
        let mut next = self.clone();
        next.2.remove(&n);
        next.1.remove(&n);
        next.3.remove(&n);
        next.0.retain(|_, group| {
            if *group != n {
                return true;
            }
            if let Some(p) = parent {
                *group = p;
            }
            parent.is_some()
        });
        for (&child, &p) in &self.2 {
            if p == n {
                next.2.remove(&child);
                if let Some(dest) = parent {
                    next.2.insert(child, dest);
                }
                if !next.unique(child, parent, &next.title(child, default), default) {
                    return false;
                }
            }
        }
        *self = next;
        true
    }

    pub(super) fn name(&self, number: u64) -> Option<&str> {
        self.1.get(&number).map(String::as_str)
    }

    pub(super) fn rename(&mut self, number: u64, name: &str) -> bool {
        self.rename_with_default(number, name, tr!("Group"))
    }

    pub(super) fn rename_with_default(&mut self, number: u64, name: &str, default: &str) -> bool {
        if !self.occupied().contains(&number)
            || !valid_name(name)
            || !self.unique(number, self.parent(number), name, default)
        {
            return false;
        }
        self.1.insert(number, name.to_owned());
        true
    }

    pub(super) fn read(text: &str, valid: impl Fn(&str) -> bool) -> Option<Self> {
        let mut groups = Self::default();
        for row in text.lines() {
            let (id, value) = row.split_once('\t')?;
            if let Some(key) = id.strip_prefix('!') {
                let number = key.parse::<u64>().ok()?;
                if value != CLOSED || !groups.3.insert(number) {
                    return None;
                }
                continue;
            }
            if let Some(key) = id.strip_prefix('>') {
                let child = key.parse::<u64>().ok()?;
                let parent = value.parse::<u64>().ok()?;
                if child == 0 || parent == 0 || groups.2.insert(child, parent).is_some() {
                    return None;
                }
                continue;
            }
            if let Some(key) = id.strip_prefix('#') {
                let number = key.parse::<u64>().ok()?;
                if !valid_name(value) || groups.1.insert(number, value.to_owned()).is_some() {
                    return None;
                }
                continue;
            }
            let number = value.parse::<u64>().ok()?;
            if !valid(id) || number == 0 || groups.0.insert(id.to_owned(), number).is_some() {
                return None;
            }
        }
        let live = groups.occupied();
        if groups.1.keys().chain(groups.2.keys()).chain(groups.3.iter()).any(|n| !live.contains(n)) {
            return None;
        }
        let mut done = BTreeSet::new();
        for &start in groups.2.keys() {
            let mut path = BTreeSet::new();
            let mut n = start;
            while !done.contains(&n) {
                if !path.insert(n) {
                    return None;
                }
                let Some(parent) = groups.parent(n) else { break };
                n = parent;
            }
            done.extend(path);
        }
        Some(groups)
    }

    pub(super) fn encode(&self) -> String {
        use std::fmt::Write as _;
        let mut rows = String::new();
        for (id, number) in &self.0 {
            let _ = writeln!(rows, "{id}\t{number}");
        }
        for (child, parent) in &self.2 {
            let _ = writeln!(rows, ">{child}\t{parent}");
        }
        for (number, name) in &self.1 {
            let _ = writeln!(rows, "#{number}\t{name}");
        }
        for number in &self.3 {
            let _ = writeln!(rows, "!{number}\t{CLOSED}");
        }
        rows
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.len() <= 192 && !name.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn move_across_groups_and_back_by_identity() {
        let active = ids(&["a", "b", "c"]);
        let mut groups = Groups::default();
        assert!(groups.apply(&ids(&["a", "b"]), &active, Target::New));
        assert!(groups.apply(&ids(&["c"]), &active, Target::New));
        let other = groups.group("c").unwrap();
        assert!(groups.apply(&ids(&["b"]), &active, Target::Existing(other)));
        assert_ne!(groups.group("a"), groups.group("b"));
        assert_eq!(groups.group("b"), groups.group("c"));
        let mut restored = Groups::read(&groups.encode(), |_| true).unwrap();
        assert!(restored == groups);
        assert!(restored.apply(&ids(&["b", "c"]), &active, Target::Remove));
        assert_eq!(restored.group("a"), groups.group("a"));
        assert_eq!(restored.group("b"), None);
        assert_eq!(restored.group("c"), None);
    }

    #[test]
    fn stale_selection_or_hidden_destination_refuses_the_whole_move() {
        let active = ids(&["a", "b"]);
        let mut groups = Groups::read("c\t1\n", |_| true).unwrap();
        let before = groups.clone();
        assert!(!groups.apply(&ids(&["a", "c"]), &active, Target::New));
        assert!(!groups.apply(&active, &active, Target::Existing(1)));
        assert!(!groups.apply(&BTreeSet::new(), &active, Target::Remove));
        assert!(groups == before);
    }

    #[test]
    fn names_stay_with_their_group_only_as_long_as_it_has_members() {
        let active = ids(&["a", "b"]);
        let mut groups = Groups::default();
        assert!(groups.apply(&active, &active, Target::New));
        let g = groups.group("a").unwrap();
        assert!(groups.rename(g, "Проверка"));
        assert!(!groups.rename(g, "wrong\tname"));
        assert!(!groups.rename(g + 1, "wrong group"));
        let mut restored = Groups::read(&groups.encode(), |_| true).unwrap();
        assert_eq!(restored.name(g), Some("Проверка"));
        assert!(restored.apply(&ids(&["a"]), &active, Target::Remove));
        assert_eq!(restored.name(g), Some("Проверка"));
        assert!(restored.apply(&ids(&["b"]), &active, Target::Remove));
        assert!(restored.encode().is_empty());
    }

    #[test]
    fn never_rewrite_partial_or_ambiguous_data() {
        for text in ["a\t1\nb", "a\t1\na\t2", "a\t0", "bad\t2"] {
            assert!(Groups::read(text, |id| id == "a").is_none());
        }
    }
    #[test]
    fn migrate_move_nested_branch_and_promote_members() {
        let active = ids(&["a", "b", "c"]);
        let mut g = Groups::read("a\t1\nb\t1\nc\t2\n#1\tAlpha\n#2\tBeta\n", |_| true).unwrap();
        assert!(g.apply(&ids(&["a", "b"]), &active, Target::Child(1)));
        assert!(g.rename(3, "Gamma"));
        assert!(g.apply(&ids(&["a"]), &active, Target::Child(3)));
        assert!(g.rename(4, "Delta"));
        assert!(g.rename(1, "Root"));
        let before = g.clone();
        assert!(!g.move_branch(1, Some(4), &active, "Group"));
        assert!(!g.move_branch(3, Some(3), &active, "Group"));
        assert!(!g.rename(2, "root"));
        assert!(g == before);
        assert!(g.move_branch(3, Some(2), &active, "Group"));
        assert!(g.name(1).is_none());
        let mut restored = Groups::read(&g.encode(), |_| true).unwrap();
        assert!(restored == g);
        assert_ne!(restored.path(4, "Group"), restored.path(3, "Group"));
        assert_eq!(restored.parent(4), Some(3));
        assert_eq!(restored.parent(3), Some(2));
        assert!(restored.dissolve(3, &active, "Group"));
        assert_eq!(restored.group("b"), Some(2));
        assert_eq!(restored.parent(4), Some(2));
        assert!(restored.apply(&active, &active, Target::Up));
        assert_eq!(restored.group("a"), Some(2));
        assert_eq!(restored.group("b"), Some(2));
        assert_eq!(restored.group("c"), Some(2));
    }

    #[test]
    fn hidden_members_survive_and_collisions_are_atomic() {
        let mut g = Groups::read("a\t1\nb\t2\nc\t3\nd\t4\n>2\t1\n>4\t2\n#2\tBlue\n#3\tblue\n", |_| true).unwrap();
        let active = ids(&["a", "b", "c"]);
        let before = g.clone();
        assert!(!g.move_branch(2, None, &active, "Group"));
        assert!(!g.dissolve(1, &active, "Group"));
        assert!(!g.apply(&ids(&["b", "d"]), &active, Target::Child(1)));
        assert!(g == before);
        assert!(g.move_branch(2, Some(3), &active, "Group"));
        assert_eq!(g.group("d"), Some(4));
        assert_eq!(g.parent(4), Some(2));
        assert!(!g.visible(&active).contains(&4));
        assert!(g.dissolve(2, &active, "Group"));
        assert_eq!(g.parent(4), Some(3));
    }

    #[test]
    fn folds_follow_moves_without_overwriting_undo_or_leaking_into_reused_ids() {
        let active = ids(&["p", "q"]);
        let mut old = Groups::read("p\t8\nq\t2\n", |_| true).unwrap();
        let mut moved = old.clone();
        assert!(moved.move_branch(8, Some(2), &active, "Group"));
        let mut folded = moved.clone();
        assert!(folded.toggle(8));
        assert!(folded.same_layout(&moved));
        old.copy_folds(&moved, &folded);
        assert!(old.folded(8));
        assert_eq!(old.parent(8), None);
        assert!(folded.dissolve(8, &active, "Group"));
        assert!(!folded.folded(8));
        assert!(!folded.toggle(8));
        assert!(Groups::read(&folded.encode(), |_| true).is_some());
        for corrupt in ["!8\tclosed", "p\t8\n!8\tclosed\n!8\tclosed", "p\t8\n!8\tunknown"] {
            assert!(Groups::read(corrupt, |_| true).is_none());
        }
    }

    #[test]
    fn reject_invalid_edges_and_overflow() {
        for rows in [
            "a\t1\n>1\t2\n>2\t1",
            "a\t1\n>1\t1",
            "a\t1\n>2\t1",
            "a\t1\n>1\t0",
            "a\t1\n>1\t2\n>1\t3",
        ] {
            assert!(Groups::read(rows, |_| true).is_none());
        }
        let mut g = Groups::read(&format!("a\t1\n>1\t{}", u64::MAX), |_| true).unwrap();
        let active = ids(&["a"]);
        assert!(!g.apply(&active, &active, Target::Child(1)));
        assert_eq!(g.group("a"), Some(1));
    }
}

/// The second member sits in the opposite corner and cuts a narrow gap through the first.
fn room_pair(members: &[super::AssistantId], count: usize, people: &crate::assistants::snapshot::Snapshot, theme: super::Theme) -> gpui_kit::Div {
    use super::*;
    const MINI: f32 = crate::sidebar::fan::MARK;
    div().relative().flex_none().size(px(tile())).children((0..2).map(|i| {
        let person = members.get(i).and_then(|id| people.get(id)).filter(|one| one.is_active());
        let face = match person {
            Some(one) => Workspace::bot_picture(&one.id, &one.name, MINI, theme),
            None if i >= count => portrait(tr!("You"), tr!("You"), None, MINI, 7.0, theme),
            None => portrait(tr!("Bot"), tr!("Bot"), Some(assets::BOT), MINI, 7.0, theme),
        }.absolute();
        if i == 0 { face.top_0().left_0() } else {
            face.bottom_0().right_0().child(sidebar::cutout_ring(MINI, theme))
        }
    }))
}

// Rooms own conversations. Folder disclosure and placement never hide them.
impl super::Workspace {
    pub(super) fn room_rows(&self, cx: &mut super::Context<Self>) -> Vec<(f32, gpui_kit::AnyElement, Option<String>)> {
        use super::*;
        let theme = self.theme;
        let rooms = self.room_summaries(cx);
        if rooms.is_empty() { return Vec::new() }
        let people = self.assistants_seen().snapshot;
        let mut rows = Vec::new();
        for room in rooms {
            let super::super::assistant_room_host::SidebarRoom {
                id, title, count, faces, preview, age, unread, archived, threads, focused,
            } = room;
            let expanded = self.assistants.branches.rooms.contains(id.as_str());
            let selected = focused.is_some() && !expanded;
            let key = format!("side-{}", id.as_str());
            let faces = room_pair(&faces, count, &people, theme);
            let name = format!("{key}-toggle");
            let toggle = id.clone();
            let icon = if expanded { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT };
            let button = head_button(SharedString::from(name.clone()), icon, theme)
                .tooltip(widgets::tip(if expanded { tr!("Show less") } else { tr!("Expand") }, None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    conversations::toggle(&mut this.assistants.branches.rooms, toggle.as_str());
                    cx.notify();
                }));
            let open = id.clone();
            let row = div().id(SharedString::from(key.clone())).flex().w_full().min_w_0().flex_none()
                .role(gpui_kit::Role::Button)
                .aria_label(SharedString::from(format!("{} · {title} · {count} · {preview}", tr!("Room"))))
                .h(px(card())).mb(px(CARD_GAP)).items_center().gap(px(design::SM)).pl(px(design::XS + 1.0)).pr(px(design::SM))
                .rounded_by(design::row_corner(card())).cursor_pointer()
                .when(selected, |row| row.bg(design::picked_tab(&theme)))
                .lit_shaped(&theme, Lit::Row)
                .child(faces)
                .child(div().flex().flex_col().min_w_0().flex_1()
                    .child(div().flex().items_center().gap(px(design::XS)).h(px(20.0))
                        .child(div().min_w_0().flex_1().truncate().text_size(px(NAME)).line_height(px(20.0))
                            .font_weight(crate::theme::medium()).text_color(theme.text).child(title))
                        .child(div().flex_none().font_features(controls::card_kit::tabular()).text_size(px(10.5)).text_color(theme.text_faint).child(age)))
                    .child(div().flex().items_center().gap(px(design::XS)).h(px(16.0))
                        .child(div().min_w_0().flex_1().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(theme.text_dim).child(preview))
                        .when(unread > 0, |row| row.child(div().flex_none().rounded(px(design::SM)).px(px(design::XS))
                            .text_size(px(WORDS)).line_height(px(16.0)).font_weight(crate::theme::medium())
                            .bg(theme.accent).text_color(theme.on_fill)
                            .child(if unread > 99 { "99+".to_owned() } else { unread.to_string() })))))
                .child(probe::named(button, || name))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_room(Some(open.clone()), window, cx);
                }));
            let handle = self.assistants.stop_of(&key, cx);
            let row = probe::named(controls::key_stop(row, &handle, key.clone(), &theme), || key.clone());
            rows.push((card() + CARD_GAP, row.into_any_element(), selected.then_some(key.clone())));
            if !expanded { continue }
            let new = (!archived).then_some(None);
            for (i, thread) in threads.into_iter().map(Some).chain(new).enumerate() {
                let target = thread.as_ref().map(|t| t.id.clone());
                let selected = target.is_some() && target == focused;
                let name = format!("{key}-{}", target.as_ref().map_or("new", |t| t.as_str()));
                let title = thread.as_ref().map(|t| t.title.as_str()).filter(|s| !s.is_empty()).unwrap_or(tr!("New Thread"));
                let unread = thread.as_ref().map_or(0, |t| t.unread);
                let lead = if thread.is_some() {
                    tree_slot().text_size(px(WORDS)).text_color(theme.text_faint).child((i + 1).to_string())
                } else { tree_slot().child(glyph(assets::PLUS, controls::ICON_SMALL, theme.text_faint)) };
                let room = id.clone();
                let row = div().id(SharedString::from(name.clone())).flex_none().flex().items_center()
                    .w_full().h(px(THREAD)).pr(px(design::SM)).gap(px(design::SM)).rounded_by(design::row_corner(THREAD))
                    .cursor_pointer().when(selected, |row| row.bg(design::picked_tab(&theme))).lit_shaped(&theme, Lit::Row)
                    .child(lead)
                    .child(div().min_w_0().flex_1().truncate().text_size(px(NAME))
                        .text_color(if selected || unread > 0 { theme.text } else { theme.text_dim }).child(title.to_owned()))
                    .when(unread > 0, |row| row.child(div().flex_none().rounded(px(design::SM)).px(px(design::XS))
                        .text_size(px(WORDS)).line_height(px(16.0)).bg(theme.accent).text_color(theme.on_fill)
                        .child(unread.to_string())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.visit_room_thread(&room, target.as_ref(), window, cx);
                    }));
                let handle = self.assistants.stop_of(&name, cx);
                let row = probe::named(controls::key_stop(row, &handle, name.clone(), &theme), || name.clone());
                rows.push((THREAD, row.into_any_element(), selected.then_some(name)));
            }
        }
        rows
    }
}
