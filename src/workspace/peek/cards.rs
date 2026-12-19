//! The review's list as the window works it: opening it at a file, going from card to card, keeping the cards up to date with the Changes list and the disk, and keeping the place when
//! the person goes away. What the list is made of, and the logic that needs no window, is in `pile`; what it looks like is in `cards_view`.
//!
//! One card's `Peek` is in `Card::peek` (the current card's), where the keys, the notes and the find have always looked for it. The others that were read are in their entries; a card
//! that is drawn or read while it is not the current one is put in `Card::peek` for the length of that one call (`with_peek_at`, `peek_card`), so that every method that knows one change
//! works on whichever card it is asked about, and an answer that comes from the disk finds its card again by its folder and its key and not by being the one in front.

use super::pile::{self, Entry, Key, Of, Pile, Src};
use super::*;
use std::ops::Range;
use crate::workspace::card::ReviewScope;
use crate::workspace::ship::{self, Group, Row};

/// How often the list is made again from the Changes list while it is open: the Changes list itself follows the disk by its own timer, this only follows the Changes list.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);
/// The most files that are cards of one list.
const MOST_CARDS: usize = 500;
/// What is said of a change that cannot be read now: an older turn whose trees are gone, or git that could not be asked.
const CANNOT_READ: &str = tr_const!("This change cannot be read now.");

/// A card's change that is not read yet, or is being read.
fn peek_of(root: PathBuf, path: String, mark: files::Mark, state: Looked, reading: Option<Task<()>>, scope: Option<gitops::Scope>, from: Option<String>) -> Peek {
    Peek {
        root,
        path,
        mark,
        state,
        _reading: reading,
        read_at: Instant::now(),
        again: None,
        stale: false,
        updated: None,
        _flash: None,
        writing: None,
        scope,
        turn: None,
        commit: None,
        compare: None,
        print: None,
        more: More::default(),
        find: find::Find::default(),
        all: false,
        from,
        draw: rows::Draw::default(),
        way: submodule::Way::default(),
    }
}

/// The change that a row of the Changes list is looked at as, when the tree of the project has none for it: the group of the row says whether git knows the file, and where a file that
/// was renamed was from goes along, so that the head of the card says "old to new".
fn change_of(row: &Row) -> crate::disk::Change {
    let renamed = row.kind() == Some(gitops::Kind::Renamed);
    crate::disk::Change {
        path: row.file.path.clone(),
        mark: match (renamed, row.group == Group::Untracked) {
            (true, _) => files::Mark::Renamed,
            (false, true) => files::Mark::Untracked,
            (false, false) => files::Mark::Modified,
        },
        from: row.file.from.clone().filter(|_| renamed),
    }
}

impl Card {
    /// The list is put away, with nothing looked at: where the person was in it and which cards they folded are kept for as long as the window runs, so that the same review opens
    /// where it was left.
    pub(in crate::workspace) fn put_pile_away(&mut self) {
        if let Some(pile) = self.pile.take()
            && pile.of != Of::Alone
        {
            self.peek_places.put(pile.root.clone(), pile.of.clone(), pile.kept());
        }
        self.peek = None;
    }
}

impl Workspace {
    // ---- which cards there are ------------------------------------------------------------------------------------

    /// The cards of the working tree's review: the files of the Changes list, in the order that it shows them and the keys walk them, each with the part of it that its row stands
    /// for. A group that the panel folded to its head is still in the review: folding a group of the list is a way to read the list, not to leave files out of the review.
    pub(in crate::workspace) fn pile_changes_entries(&self) -> Vec<Entry> {
        let scope = self.files.card.changes_scope;
        let paged = scope == ReviewScope::BranchVsBase && self.files.tree.as_ref().is_some_and(|tree| self.branch_commit_shown(tree.root()));
        if self.branch_line_of().is_some() || paged {
            return Vec::new();
        }
        let ship = &self.files.card.ship;
        let rows: Vec<Row> = match scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        };
        let (rows, _) = self.changes_filtered(rows, scope);
        let turn = match self.files.tree.as_ref() {
            Some(tree) if scope == ReviewScope::Uncommitted => self.turn_paths(tree.root()),
            _ => &[],
        };
        let lookup = self.files.card.changes_lookup.borrow();
        let mut entries = Vec::new();
        for (_, places) in super::super::card::turn_group::sections(&rows, turn) {
            for place in places {
                if entries.len() >= MOST_CARDS {
                    return entries;
                }
                let row = &rows[place];
                let found = lookup.as_ref().and_then(|lookup| lookup.by_path.get(&row.file.path));
                let change = found.map(|(change, _)| change.clone()).unwrap_or_else(|| change_of(row));
                let part = if scope == ReviewScope::BranchVsBase && row.group != Group::Untracked { Some(gitops::Scope::BranchBase) } else { ship::scope_of(row.group) };
                entries.push(Entry::new(Src::Change(change, part), found.and_then(|(_, count)| *count)));
            }
        }
        entries
    }

    // ---- opening ----------------------------------------------------------------------------------------------------

    /// Opens a file of the working tree in the panel, on its Changes tab: the review of the project, with the card of this file at the top.
    /// `scope`: the part of it that is looked at, staged or unstaged alone (see `ship_hunk`); none for the whole change.
    pub(in crate::workspace) fn card_peek(&mut self, change: crate::disk::Change, scope: Option<gitops::Scope>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        self.card_peek_in(root, change, scope, window, cx);
    }

    /// `card_peek` for a change that is read in `root`: the project's own folder, or the folder of a submodule (`submodule`).
    pub(in crate::workspace) fn card_peek_in(&mut self, root: PathBuf, change: crate::disk::Change, scope: Option<gitops::Scope>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            let path = root.join(change.path.trim_end_matches('/'));
            self.show_changes(&path, window, cx);
            return;
        }
        let key = Key { path: change.path.clone(), part: pile::part_of(scope) };
        if self.files.tree.as_ref().is_some_and(|tree| tree.root() == root.as_path()) {
            let entries = self.pile_changes_entries();
            if entries.iter().any(|entry| entry.key() == key) {
                self.pile_open(root, Of::Changes, entries, Some(key), window, cx);
                return;
            }
        }
        // A file that is not among the changes that are listed (one inside a submodule, one asked for by its name) is a list of its own, of one card.
        self.pile_open(root, Of::Alone, vec![Entry::new(Src::Change(change, scope), None)], None, window, cx);
    }

    /// The whole change of a file of the folder `root` as the one card of a list of its own, whatever the Changes list of the panel holds: a file pressed in the list that puts the repositories together is the file of the folder
    /// it was pressed in, and one of the same name in the panel's list is another repository's.
    pub(in crate::workspace) fn card_peek_alone(&mut self, root: PathBuf, change: crate::disk::Change, window: &mut Window, cx: &mut Context<Self>) {
        self.pile_open(root, Of::Alone, vec![Entry::new(Src::Change(change, None), None)], None, window, cx);
    }

    /// Opens one file of an older turn in the panel, from the rows of the picker: the review of THAT turn, with the card of this file at the top. What that turn did to each file is read from
    /// the turn's two trees out of the way of the window. It is only looked at (see `Peek::turn`).
    pub(in crate::workspace) fn card_peek_past(&mut self, number: u32, file: super::super::card::turn_pick::TurnFile, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        let key = Key { path: file.change.path.clone(), part: 0 };
        let mut entries: Vec<Entry> = self.turn_files(number).map(|files| files.iter().map(|one| Entry::new(Src::Turn(number, one.clone()), None)).collect()).unwrap_or_default();
        if !entries.iter().any(|entry| entry.key() == key) {
            entries = vec![Entry::new(Src::Turn(number, file), None)];
        }
        self.pile_open(root, Of::Turn(number), entries, Some(key), window, cx);
    }

    /// Opens one file of a commit in the panel, from the page of that commit in the Branch view: the review of THAT commit, with the card of this file at the top. What the commit did to each
    /// file is read from git out of the way of the window. It is only looked at (see `Peek::commit`).
    pub(in crate::workspace) fn card_peek_commit(&mut self, root: &Path, oid: &str, path: &str, kind: crate::gitops::Kind, window: &mut Window, cx: &mut Context<Self>) {
        let key = Key { path: path.to_string(), part: 0 };
        let mut entries: Vec<Entry> = self
            .commit_files(root, oid)
            .map(|files| files.iter().map(|one| Entry::new(Src::Commit { oid: oid.to_string(), path: one.path.clone(), kind: one.kind }, None)).collect())
            .unwrap_or_default();
        if !entries.iter().any(|entry| entry.key() == key) {
            entries = vec![Entry::new(Src::Commit { oid: oid.to_string(), path: path.to_string(), kind }, None)];
        }
        self.pile_open(root.to_path_buf(), Of::Commit(oid.to_string()), entries, Some(key), window, cx);
    }

    /// Opens one file of a comparison in the panel, from the page of that comparison in the Branch view: the review of what separates the two commits in each file, with the card of this file
    /// at the top. It is read from git out of the way of the window, from the first commit's tree to the second's, and the folder is never touched. It is only looked at (see `Peek::compare`).
    pub(in crate::workspace) fn card_peek_compare(&mut self, root: &Path, from: &str, to: &str, path: &str, kind: crate::gitops::Kind, window: &mut Window, cx: &mut Context<Self>) {
        let key = Key { path: path.to_string(), part: 0 };
        let entry_of = |path: &str, kind: crate::gitops::Kind, before: Option<String>| {
            Entry::new(Src::Compare { from: from.to_string(), to: to.to_string(), path: path.to_string(), kind, before }, None)
        };
        let mut entries: Vec<Entry> = self.compare_files(root, from, to).map(|files| files.iter().map(|one| entry_of(&one.path, one.kind, one.from.clone())).collect()).unwrap_or_default();
        if !entries.iter().any(|entry| entry.key() == key) {
            entries = vec![entry_of(path, kind, None)];
        }
        self.pile_open(root.to_path_buf(), Of::Compare(from.to_string(), to.to_string()), entries, Some(key), window, cx);
    }

    /// Opens the list `of` the project `root` with these cards, at the card with the key `target` or, with none, where the person was in it last. A list that is open already for the same
    /// project and kind is not made again: the card is only gone to. Every way into a change ends here, and the panel is where a change is looked at, so the panel is shown on its Changes tab first
    /// (`files_for_change`): a panel that is shut opens, one that shows the files turns to the changes, and the Thread beside it is covered by nothing.
    pub(in crate::workspace) fn pile_open(&mut self, root: PathBuf, of: Of, entries: Vec<Entry>, target: Option<Key>, window: &mut Window, cx: &mut Context<Self>) {
        if entries.is_empty() {
            return;
        }
        self.files_for_change(window, cx);
        let open = self.files.card.pile.as_ref().is_some_and(|pile| pile.root == root && pile.of == of && of != Of::Alone);
        if open && let Some(ix) = target.as_ref().and_then(|key| self.files.card.pile.as_ref().and_then(|pile| pile.position(key))) {
            self.pile_go(ix, window, cx);
            return;
        }
        self.files.card.put_pile_away();
        let kept = self.files.card.peek_places.get(&root, &of).cloned();
        let mut entries = entries;
        if let Some(kept) = &kept {
            for entry in entries.iter_mut() {
                entry.folded = kept.folded.contains(&entry.key());
            }
        }
        let aimed = target.as_ref().and_then(|key| entries.iter().position(|entry| entry.key() == *key));
        let mut pile = Pile::new(root.clone(), of, entries, aimed.unwrap_or(0));
        match (aimed, kept.as_ref().and_then(|kept| kept.place.as_ref())) {
            // The file asked for is the card where the person was: they come back to the very line.
            (Some(ix), Some(place)) if pile.entries[ix].key() == place.key => {
                pile.go_to_place(place);
            }
            (Some(ix), _) => pile.go_to(ix),
            (None, Some(place)) => {
                if pile.go_to_place(place) {
                    pile.at = pile.position(&place.key).unwrap_or(0);
                }
            }
            (None, None) => {}
        }
        pile.asked = aimed;
        let weak = cx.weak_entity();
        pile.list.set_scroll_handler({
            let weak = weak.clone();
            move |_, _, cx| {
                let weak = weak.clone();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |this, cx| this.pile_settle(cx));
                });
            }
        });
        // A card whose change is being read is not measured for good: the list keeps the place it was given (where the person was) instead of drawing it back up to fill a room that the
        // unread cards are too short to fill, and takes it up again when the cards are read.
        pile.list.set_item_measurement_readiness(move |ix, cx| weak.read_with(cx, |this, _| this.pile_card_ready(ix)).unwrap_or(true));
        let src = pile.entries[pile.at].src.clone();
        self.files.card.close_preview();
        self.files.card.pile = Some(pile);
        let peek = self.peek_start(&src, &root, cx);
        self.files.card.peek = Some(peek);
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        self.pile_warm_near(cx);
        cx.notify();
    }

    /// The change that a card shows is read, out of the way of the window, and its `Peek` is made. The answer finds its card again by its folder and its key (`peek_read_done`).
    fn peek_start(&mut self, src: &Src, root: &Path, cx: &mut Context<Self>) -> Peek {
        match src {
            Src::Change(change, scope) => {
                let far = self.far.clone();
                let place = self.ship_target().ok().map(|(place, _)| place);
                let picked = self.files.card.ship.picked_base(root);
                let (path, mark, from, scope) = (change.path.clone(), change.mark, change.from.clone(), *scope);
                let (state, reading) = if path.ends_with('/') {
                    (Looked::Said(tr!("A folder that git does not know yet: what is in it is not compared with anything.").to_string()), None)
                } else {
                    let (asked_root, asked_path) = (root.to_path_buf(), path.clone());
                    let (kept_root, key) = (root.to_path_buf(), Key { path: path.clone(), part: pile::part_of(scope) });
                    let task = cx.spawn(async move |this, cx| {
                        let looked = cx
                            .background_executor()
                            .spawn(async move { look_part(far.as_ref(), place.as_ref(), &asked_root, &asked_path, mark, scope, picked.as_deref()) })
                            .await;
                        let _ = this.update(cx, |this, cx| this.peek_read_done(&kept_root, &key, looked, cx));
                    });
                    (Looked::Reading, Some(task))
                };
                peek_of(root.to_path_buf(), path, mark, state, reading, scope, from)
            }
            Src::Turn(number, file) => {
                let (path, kind) = (file.change.path.clone(), file.change.kind);
                let mark = super::super::card::turn_group::mark_of(kind);
                let (state, reading) = match self.turn_patcher(*number, file) {
                    Some(job) => {
                        let (kept_root, key) = (root.to_path_buf(), Key { path: path.clone(), part: 0 });
                        let task = cx.spawn(async move |this, cx| {
                            let said = cx.background_executor().spawn(async move { job() }).await;
                            let looked = looked_of_past(kind, said);
                            let _ = this.update(cx, |this, cx| this.peek_read_done(&kept_root, &key, looked, cx));
                        });
                        (Looked::Reading, Some(task))
                    }
                    None => (Looked::Said(tr!(CANNOT_READ).to_string()), None),
                };
                let mut peek = peek_of(root.to_path_buf(), path, mark, state, reading, None, file.change.from.clone());
                peek.turn = Some(*number);
                peek
            }
            Src::Commit { oid, path, kind } => {
                let mark = super::super::card::commit_page::mark(*kind);
                let (state, reading) = match self.ship_target() {
                    Ok((place, _)) => {
                        let (asked_root, asked_oid, asked_path) = (root.to_path_buf(), oid.clone(), path.clone());
                        let (kept_root, key) = (root.to_path_buf(), Key { path: path.clone(), part: 0 });
                        let task = cx.spawn(async move |this, cx| {
                            let looked = cx.background_executor().spawn(async move { look_commit(&place, &asked_root, &asked_oid, &asked_path) }).await;
                            let _ = this.update(cx, |this, cx| this.peek_read_done(&kept_root, &key, looked, cx));
                        });
                        (Looked::Reading, Some(task))
                    }
                    Err(_) => (Looked::Said(tr!(CANNOT_READ).to_string()), None),
                };
                let mut peek = peek_of(root.to_path_buf(), path.clone(), mark, state, reading, None, None);
                peek.commit = Some(oid.clone());
                peek
            }
            Src::Compare { from, to, path, kind, before } => {
                let mark = super::super::card::commit_page::mark(*kind);
                let (state, reading) = match self.ship_target() {
                    Ok((place, _)) => {
                        let (asked_root, asked_from, asked_to, asked_path) = (root.to_path_buf(), from.clone(), to.clone(), path.clone());
                        let (kept_root, key) = (root.to_path_buf(), Key { path: path.clone(), part: 0 });
                        let task = cx.spawn(async move |this, cx| {
                            let looked = cx.background_executor().spawn(async move { look_compare(&place, &asked_root, &asked_from, &asked_to, &asked_path) }).await;
                            let _ = this.update(cx, |this, cx| this.peek_read_done(&kept_root, &key, looked, cx));
                        });
                        (Looked::Reading, Some(task))
                    }
                    Err(_) => (Looked::Said(tr!(CANNOT_READ).to_string()), None),
                };
                let mut peek = peek_of(root.to_path_buf(), path.clone(), mark, state, reading, None, before.clone());
                peek.compare = Some((from.clone(), to.clone()));
                peek
            }
        }
    }

    /// A card's change was read: the card that asked takes it, wherever that card is by now (the current one, or one that was put aside), and is drawn from the next frame. A card that is
    /// not in the list any more, or a list of another project, takes nothing.
    fn peek_read_done(&mut self, root: &Path, key: &Key, looked: Looked, cx: &mut Context<Self>) {
        let Some(ix) = self.pile_find(root, key) else { return };
        self.with_peek_at(ix, |this| {
            if let Some(peek) = this.files.card.peek.as_mut() {
                peek.see(looked);
            }
            this.files.card.follow_comments();
            this.peek_submodule_read(cx);
            this.card_peek_catch_up(cx);
        });
        self.pile_remeasure(ix);
        cx.notify();
    }

    // ---- which card is which ------------------------------------------------------------------------------------------

    /// The place in the list of the card of this folder and key.
    pub(in crate::workspace) fn pile_find(&self, root: &Path, key: &Key) -> Option<usize> {
        let pile = self.files.card.pile.as_ref().filter(|pile| pile.root == root)?;
        pile.position(key)
    }

    /// Runs `run` with the `Peek` of the card `ix` where every method that knows one change looks for it (`Card::peek`), and puts it back after. None where the card has none (it was never read).
    pub(in crate::workspace) fn with_peek_at<R>(&mut self, ix: usize, run: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let at = self.files.card.pile.as_ref()?.at;
        if ix == at {
            return self.files.card.peek.is_some().then(|| run(self));
        }
        {
            let pile = self.files.card.pile.as_mut()?;
            let entry = pile.entries.get_mut(ix)?;
            entry.peek.as_ref()?;
            std::mem::swap(&mut self.files.card.peek, &mut entry.peek);
        }
        let out = run(self);
        if let Some(entry) = self.files.card.pile.as_mut().and_then(|pile| pile.entries.get_mut(ix)) {
            std::mem::swap(&mut self.files.card.peek, &mut entry.peek);
        }
        Some(out)
    }

    /// The list element is told that the card `ix` may be another height than it was measured at.
    pub(in crate::workspace) fn pile_remeasure(&self, ix: usize) {
        if let Some(pile) = self.files.card.pile.as_ref() {
            pile.list.remeasure_items(ix..ix + 1);
        }
    }

    /// The `Peek` of the card `ix`, whether it is the current one or one that was put aside.
    pub(in crate::workspace) fn card_peek_ref(&self, ix: usize) -> Option<&Peek> {
        let pile = self.files.card.pile.as_ref()?;
        if ix == pile.at { self.files.card.peek.as_ref() } else { pile.entries.get(ix)?.peek.as_ref() }
    }

    // ---- moving ---------------------------------------------------------------------------------------------------------

    /// The card `ix` is made the current one: the keys, the notes, the find and the buttons of the head are about it from now on. A note that was being written in the card that is left is let go of.
    pub(in crate::workspace) fn pile_make_current(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        if ix >= pile.entries.len() || ix == pile.at {
            return;
        }
        let was = pile.at;
        let mut left = self.files.card.peek.take();
        if let Some(peek) = left.as_mut() {
            peek.writing = None;
        }
        pile.entries[was].peek = left;
        pile.at = ix;
        self.files.card.peek = pile.entries[ix].peek.take();
        if self.files.card.peek.is_none() {
            let (src, root) = (pile.entries[ix].src.clone(), pile.root.clone());
            let peek = self.peek_start(&src, &root, cx);
            self.files.card.peek = Some(peek);
        }
        self.pile_remeasure(was);
        self.pile_remeasure(ix);
        cx.notify();
    }

    /// The card `ix` is brought to the top of the list and made the current one, and the keyboard is the review's.
    pub(in crate::workspace) fn pile_go(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        pile.go_to(ix);
        pile.asked = Some(ix);
        self.pile_make_current(ix, cx);
        window.focus(&self.peek_focus, cx);
        self.pile_warm_near(cx);
        cx.notify();
    }

    /// `[` and `]`, and the two buttons of the head: the card before the current one or the card after it. An end stays an end.
    pub(in crate::workspace) fn peek_file(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_ref() else { return };
        let to = if forward { pile.at.checked_add(1).filter(|to| *to < pile.entries.len()) } else { pile.at.checked_sub(1) };
        if let Some(to) = to {
            self.pile_go(to, window, cx);
        }
    }

    /// A card is folded to its head, or opened again.
    pub(in crate::workspace) fn pile_fold(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        let Some(entry) = pile.entries.get_mut(ix) else { return };
        entry.folded = !entry.folded;
        pile.list.remeasure_items(ix..ix + 1);
        self.pile_warm_near(cx);
        cx.notify();
    }

    /// The keys that scroll: by `by` design points, down where it is more than nothing.
    pub(in crate::workspace) fn pile_scroll(&mut self, by: f32, cx: &mut Context<Self>) {
        if let Some(pile) = self.files.card.pile.as_ref() {
            pile.list.scroll_by(crate::scale::px(by));
            self.pile_settle(cx);
        }
    }

    /// Home and End: the first card at its top, or the end of the last one.
    pub(in crate::workspace) fn pile_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        if end {
            // The end of the list is the end of its last card, which is the card that is gone to.
            pile.list.scroll_to_end();
            let last = pile.entries.len().saturating_sub(1);
            pile.asked = Some(last);
            self.pile_make_current(last, cx);
        } else {
            pile.go_to(0);
        }
        self.pile_settle(cx);
    }

    /// How far a page is: what the list shows, less a little that stays in sight.
    pub(in crate::workspace) fn pile_page(&self) -> f32 {
        let seen = self.files.card.pile.as_ref().map_or(0.0, |pile| pile.view.get().height);
        (seen - 60.0).max(120.0)
    }

    /// After the list moved: the card at its top is the current one (the head that stays at the top is the file the person is in), unless a note is being written or the find is open in the
    /// current one; the cards that came near the eye are read, and those that are far from it let go of when too many are.
    pub(in crate::workspace) fn pile_settle(&mut self, cx: &mut Context<Self>) {
        let held = self.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some() || peek.find.is_open());
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        let top = pile.top();
        // A card that was chosen and cannot be brought to the top, because the list ends first, stays the current one while the list stays at its end.
        let stays = pile::asked_stays(pile.asked, pile.at, &pile.visible(), pile.at_end());
        if !stays {
            pile.asked = None;
        }
        if top != pile.at && !held && !stays {
            self.pile_make_current(top, cx);
        }
        self.pile_warm_near(cx);
        cx.notify();
    }

    /// The person chose the card `ix` (a press in it): it is the current one, and stays so where the list ends before it can be brought to the top.
    pub(in crate::workspace) fn pile_choose(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(pile) = self.files.card.pile.as_mut() {
            pile.asked = Some(ix);
        }
        self.pile_make_current(ix, cx);
    }

    /// Whether the height of the card `ix` is what it will be: its change was read, or it is not read at all (a card far from the eye is a few words that stay so until it is near).
    pub(in crate::workspace) fn pile_card_ready(&self, ix: usize) -> bool {
        self.card_peek_ref(ix).is_none_or(|peek| !matches!(peek.state, Looked::Reading))
    }

    // ---- reading ----------------------------------------------------------------------------------------------------------

    /// Whether a card that is on the screen, or next to it, has not been read.
    pub(in crate::workspace) fn pile_has_cold_near(&self) -> bool {
        let Some(pile) = self.files.card.pile.as_ref() else { return false };
        let range = Self::pile_near(pile);
        range.into_iter().any(|ix| ix != pile.at && !pile.entries[ix].folded && pile.entries[ix].peek.is_none())
    }

    /// The cards that are on the screen and the one before and the one after them.
    fn pile_near(pile: &Pile) -> Range<usize> {
        let seen = pile.visible();
        seen.start.saturating_sub(1)..(seen.end + 1).min(pile.entries.len())
    }

    /// The cards on the screen and those just beside them are read when they were not; when more than `pile::MOST_WARM` are read, the ones farthest from the eye are let go of (read again if
    /// the person goes back to them).
    pub(in crate::workspace) fn pile_warm_near(&mut self, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_ref() else { return };
        let cold: Vec<usize> = Self::pile_near(pile).filter(|ix| *ix != pile.at && !pile.entries[*ix].folded && pile.entries[*ix].peek.is_none()).collect();
        for ix in cold {
            let Some(pile) = self.files.card.pile.as_ref() else { return };
            let (src, root) = (pile.entries[ix].src.clone(), pile.root.clone());
            let peek = self.peek_start(&src, &root, cx);
            if let Some(entry) = self.files.card.pile.as_mut().and_then(|pile| pile.entries.get_mut(ix)) {
                entry.peek = Some(peek);
            }
        }
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        let warm: Vec<usize> = (0..pile.entries.len()).filter(|ix| *ix != pile.at && pile.entries[*ix].peek.is_some()).collect();
        let top = pile.top();
        for ix in pile::let_go(&warm, top, |_| false) {
            pile.entries[ix].peek = None;
        }
    }

    // ---- following ----------------------------------------------------------------------------------------------------------

    /// A change that is looked at is read again now and then: what an agent writes while it is looked at is in it. Called with every frame; it does something only when it is time. `seen`: a file
    /// was seen to change, so it is time whenever each was last read. The cards that are on the screen are read again, and the current one, and the list is made again from the Changes list.
    pub(in crate::workspace) fn card_refresh_peek(&mut self, seen: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        self.pile_follow(cx);
        let Some(pile) = self.files.card.pile.as_ref() else { return };
        let mut asked: Vec<usize> = pile.visible().collect();
        if !asked.contains(&pile.at) {
            asked.push(pile.at);
        }
        for ix in asked {
            self.with_peek_at(ix, |this| this.peek_refresh_one(seen, cx));
        }
    }

    /// The list is made again from the Changes list when that is other than it was: files that came are cards, files that went are not, and the card that the person is in stays while they are in it
    /// (a file of which nothing is left to stage is still looked at until they go on). The place is kept where the cards before it changed.
    fn pile_follow(&mut self, cx: &mut Context<Self>) {
        let Some(pile) = self.files.card.pile.as_ref() else { return };
        if pile.of != Of::Changes || pile.followed.get().is_some_and(|at| at.elapsed() < FOLLOW_EVERY) {
            return;
        }
        pile.followed.set(Some(Instant::now()));
        if !self.files.tree.as_ref().is_some_and(|tree| tree.root() == pile.root.as_path()) {
            return;
        }
        let mut fresh = self.pile_changes_entries();
        if fresh.is_empty() {
            // Nothing is listed: the Changes list is empty, or is not read, or says a sentence in its place. What is looked at stays as it is.
            return;
        }
        // A note that is being written, or the find that is open, holds the card that the person is in where it is (`pile_settle`).
        let held = self.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some() || peek.find.is_open());
        let Some(pile) = self.files.card.pile.as_mut() else { return };
        let old_keys = pile.keys();
        let current = pile.entries[pile.at].key();
        let mut chosen = pile.asked.and_then(|ix| pile.entries.get(ix)).map(Entry::key);
        let mut place = pile.place();
        // The card that the person is in has no card of its own in the list now. Where its file is in the list by another part (what was left to stage is staged: the Staged card is the file now), the person
        // goes on in that card, and the file does not stand twice; where the file is not in it (it was committed), the card stays, as it always did.
        let mut heir: Option<Key> = None;
        if !fresh.iter().any(|entry| entry.key() == current) {
            let keys: Vec<Key> = fresh.iter().map(Entry::key).collect();
            match pile::heir_of(&current, &keys).filter(|_| !held) {
                Some(ix) => heir = Some(keys[ix].clone()),
                None => fresh.insert(pile.at.min(fresh.len()), pile.entries[pile.at].bare()),
            }
        }
        let new_keys: Vec<Key> = fresh.iter().map(Entry::key).collect();
        let plan = pile::splice_plan(&old_keys, &new_keys);
        let old = std::mem::take(&mut pile.entries);
        pile.entries = pile::carry_over(old, fresh);
        let stands = heir.clone().unwrap_or_else(|| current.clone());
        pile.at = pile.position(&stands).unwrap_or(0);
        if heir.is_some() {
            // What the person chose and where the list was scrolled to were the card that went: they are the heir's now.
            if chosen.as_ref() == Some(&current) {
                chosen = heir.clone();
            }
            if let Some(place) = place.as_mut().filter(|place| place.key == current) {
                place.key = stands.clone();
            }
        }
        pile.asked = chosen.and_then(|key| pile.position(&key));
        if let Some((range, count)) = plan {
            pile.list.splice(range, count);
            // The cards moved, so what each had of the findings when it was measured is not known for the card that stands there now: every card that has one is measured again.
            pile.found.borrow_mut().clear();
            if let Some(place) = place {
                pile.go_to_place(&place);
            }
            cx.notify();
        }
        if heir.is_some() {
            // The read that stood in the place of the current card was the card that went: the card that takes its place is read, or its read is taken out of its entry, as in `pile_make_current`.
            let Some(pile) = self.files.card.pile.as_mut() else { return };
            let at = pile.at;
            self.files.card.peek = pile.entries.get_mut(at).and_then(|entry| entry.peek.take());
            if self.files.card.peek.is_none() && at < pile.entries.len() {
                let (src, root) = (pile.entries[at].src.clone(), pile.root.clone());
                let peek = self.peek_start(&src, &root, cx);
                self.files.card.peek = Some(peek);
            }
            self.pile_remeasure(at);
            cx.notify();
        }
    }

    /// The review is closed: the keyboard goes back to the pane, and where the person was in the list is kept.
    pub(in crate::workspace) fn pile_close(&mut self) {
        self.files.card.put_pile_away();
    }

    // ---- the place a block of a change begins at -------------------------------------------------------------------

    /// How tall the head of the card that stays at the top is: the head itself, and the row under it that tells a file that was renamed.
    pub(in crate::workspace) fn card_head_height(entry: &Entry) -> f32 {
        HEAD + if entry.from.as_deref().is_some_and(|old| old != entry.path) { controls::ROW } else { 0.0 }
    }

    /// `n` and `p` in the body that Cursio draws: the view goes to the start of the next piece of the change, or of the one that is read and then of the one before it (`piece_hop`). The starts are
    /// where the pieces' blocks stood when the card was painted (`rows::Draw::tops`), under the head that stays at the top.
    pub(in crate::workspace) fn peek_hop(&self, forward: bool) {
        let (Some(pile), Some(peek)) = (self.files.card.pile.as_ref(), self.files.card.peek.as_ref()) else { return };
        let Looked::Shown(_) = &peek.state else { return };
        if !pile.visible().contains(&pile.at) {
            return;
        }
        let tops: Vec<f32> = peek.draw.tops.borrow().iter().copied().take_while(|top| !top.is_nan()).collect();
        let head = crate::scale::px(Self::card_head_height(&pile.entries[pile.at]));
        let under = f32::from(pile.list.viewport_bounds().top() + head);
        let (top, into) = block_at(&tops, under);
        if let Some(to) = piece_hop(top, into, tops.len().saturating_sub(1), forward) {
            pile.list.scroll_by(gpui_kit::px(tops[to] - under));
        }
    }

    /// Which piece is at the top of what the current card shows, for `z`: the one whose start is at or above the top of the view under the head.
    pub(in crate::workspace) fn pile_piece_in_view(&self, pieces: usize) -> usize {
        let (Some(pile), Some(peek)) = (self.files.card.pile.as_ref(), self.files.card.peek.as_ref()) else { return 0 };
        let tops: Vec<f32> = peek.draw.tops.borrow().iter().copied().take_while(|top| !top.is_nan()).collect();
        let head = crate::scale::px(Self::card_head_height(&pile.entries[pile.at]));
        let under = f32::from(pile.list.viewport_bounds().top() + head);
        let mut at = 0;
        for ix in 0..pieces {
            if tops.get(ix).is_some_and(|top| *top <= under + 1.0) {
                at = ix;
            } else {
                break;
            }
        }
        at
    }
}
